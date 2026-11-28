//! **Pasar decks entre equipos** (plan del móvil, Fase M5): enviar un deck a
//! otro equipo —del ordenador al móvil y al revés, o a un amigo— por iroh,
//! sin cuenta y sin servidor.
//!
//! - `protocolo.rs`: el ALPN `proxy-builder/deck/1`, sus tramas y topes.
//! - `encontrar.rs`: equipos cerca (mDNS, con su pase), el código de 8 cifras,
//!   el código en texto `PBD1-…` y su QR.
//! - `recibir.rs` / `enviar.rs`: los dos lados de un intercambio.
//! - `imagenes.rs`: bajar las imágenes que faltan tras recibir «solo
//!   originales».
//! - `tipos.rs`: lo que ve la pantalla (`ts-rs`).
//!
//! 🛑 **Un solo nodo por instalación** (`red::Red::nodo`): el mismo `Endpoint`
//! que la mesa, con el ALPN `deck/1` entre los suyos. Quien atiende lo que
//! entra se reparte así: mientras hay una partida en red, lo hacen sus bucles
//! de `accept` (el del anfitrión o el de la sucesión), que mandan
//! `deck/1` a [`atender`]; el resto del tiempo, el bucle propio de aquí
//! (`Registro`). Nunca dos a la vez: dos bucles de `accept` se repartirían las
//! conexiones al azar. [`ceder`] los coordina.
//!
//! 🛑 Todo lo que llega del otro equipo es entrada no confiable: tramas con
//! tope, oferta validada, paquete con tamaño y huella, y `package::import`,
//! que no se fía de nada. Nada llega a la biblioteca a medias.
//!
//! Vale en cualquier sitio: con el código, dos equipos se encuentran por internet
//! (también con datos móviles) y, si no consiguen hablarse directamente, los datos
//! pasan por un relé, cifrados de punta a punta (el relé no puede leerlos).

pub mod discover;
#[cfg(test)]
pub(crate) mod extra_tests;
pub mod images;
pub mod protocol;
pub mod receive;
pub mod send;
pub mod types;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointId};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

use crate::red::node::ALPN_DECK;
use crate::state::AppState;
use discover::Search;
use types::{Decision, NearbyDevice, ReceiverState, SenderState};

/// Con qué código se cierra una conexión `deck/1` que no se espera.
pub const CLOSE_UNEXPECTED: u32 = 40;
/// Con qué código se cancela un intercambio.
pub const CLOSE_CANCELLED: u32 = 41;
/// Con qué código se cierra uno que se acaba bien.
pub const CLOSE_DONE: u32 = 0;
/// Con qué código corta quien recibe si el deck no le cabe en el disco.
pub const CLOSE_NO_SPACE: u32 = 42;

/// Lo que necesita un intercambio de la app, detrás de un trait para poder
/// probarlo sin Tauri (como `red::mesa::Mesa`).
pub trait TransferEnv: Clone + Send + Sync + 'static {
    fn app_state(&self) -> &AppState;
    /// Lo que cambia en «Recibir».
    fn emit_receiver(&self, e: &ReceiverState);
    /// Lo que cambia en «Enviar».
    fn emit_sender(&self, e: &SenderState);
    /// La lista de equipos cerca.
    fn emit_nearby(&self, c: &[NearbyDevice]);
    /// El `MulticastLock` de la Wi-Fi (Android): sin él se tira el mDNS.
    /// Cada uso lo pide y lo suelta por su cuenta (`android::multicast` cuenta).
    fn multicast(&self, _usage: crate::android::UsoMulticast, _on: bool) {}
    /// Que el móvil no apague la pantalla durante un intercambio: con la
    /// pantalla apagada, Android acaba cortando la red de la app.
    fn keep_screen_on(&self, _on: bool) {}
    /// El nombre del equipo según el sistema, para quien no ha elegido uno.
    fn system_name(&self) -> Option<String> {
        None
    }
    /// Si hay una partida en red que pueda esperar conexiones
    /// de la mesa en este nodo (la sucesión del anfitrión, Fase K).
    fn online_game(&self) -> bool {
        self.app_state().red.busy()
    }
}

impl<Rt: Runtime> TransferEnv for AppHandle<Rt> {
    fn app_state(&self) -> &AppState {
        self.state::<AppState>().inner()
    }

    fn emit_receiver(&self, e: &ReceiverState) {
        if let Err(err) = self.emit("pasar://receptor", e) {
            tracing::warn!(error = %err, "pasar: no se pudo avisar a la pantalla");
        }
    }

    fn emit_sender(&self, e: &SenderState) {
        if let Err(err) = self.emit("pasar://emisor", e) {
            tracing::warn!(error = %err, "pasar: no se pudo avisar a la pantalla");
        }
    }

    fn emit_nearby(&self, c: &[NearbyDevice]) {
        if let Err(err) = self.emit("pasar://cerca", c) {
            tracing::warn!(error = %err, "pasar: no se pudo avisar a la pantalla");
        }
    }

    fn system_name(&self) -> Option<String> {
        // `android::nombre_equipo` es de la app con el runtime de siempre.
        let any_ref: &dyn std::any::Any = self;
        any_ref
            .downcast_ref::<AppHandle>()
            .and_then(crate::android::nombre_equipo)
    }

    fn multicast(&self, usage: crate::android::UsoMulticast, on: bool) {
        // `android::multicast` es de la app con el runtime de siempre.
        let any_ref: &dyn std::any::Any = self;
        if let Some(app) = any_ref.downcast_ref::<AppHandle>() {
            if let Err(e) = crate::android::multicast(app, usage, on) {
                tracing::warn!(codigo = ?e.code, "no se pudo cambiar el MulticastLock");
            }
        }
    }

    fn keep_screen_on(&self, on: bool) {
        let any_ref: &dyn std::any::Any = self;
        if let Some(app) = any_ref.downcast_ref::<AppHandle>() {
            let usage = crate::android::UsoPantalla::Pasar;
            if let Err(e) = crate::android::pantalla_encendida(app, usage, on) {
                tracing::warn!(codigo = ?e.code, "no se pudo cambiar la pantalla encendida");
            }
        }
    }
}

/// El nombre con el que este equipo se presenta a los demás: el que eligió la
/// persona («Recibir») o, si no, el que le da el sistema.
pub fn device_name<E: TransferEnv>(e: &E) -> String {
    let st = e.app_state();
    crate::red::identity::read(&st.db, &st.red.key())
        .map(|i| i.nickname)
        .ok()
        .filter(|a| !a.is_empty())
        .or_else(|| e.system_name())
        .map(|n| protocol::clean_nickname(&n))
        .unwrap_or_default()
}

// ── El estado de la app ─────────────────────────────────────────────────

/// Lo que la app tiene en marcha de pasar decks.
#[derive(Default)]
pub struct Transfer {
    pub(crate) receiver: Mutex<Option<receive::DeckReceiver>>,
    pub(crate) sender: Mutex<Option<send::DeckSender>>,
    pub(crate) search: Mutex<Option<Search>>,
    generation: AtomicU64,
    /// Sube cada vez que se pide abrir o cerrar «Recibir»: un `abrir` que aún
    /// espera a tener relé sabe así que ya no lo quiere nadie.
    receive_request: AtomicU64,
    /// Lo mismo para «Equipos cerca»: al abrir y cerrar «Enviar» seguido (React lo
    /// monta dos veces en desarrollo), un `buscar` lento no debe guardar su
    /// búsqueda después de un `parar` o de otro `buscar` más nuevo.
    search_request: AtomicU64,
}

impl Transfer {
    pub(crate) fn next_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(crate) fn new_receive_request(&self) -> u64 {
        self.receive_request.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(crate) fn receive_request(&self) -> u64 {
        self.receive_request.load(Ordering::SeqCst)
    }

    pub(crate) fn new_search_request(&self) -> u64 {
        self.search_request.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(crate) fn search_request(&self) -> u64 {
        self.search_request.load(Ordering::SeqCst)
    }
}

/// Lo que ocupan estos bytes mientras se reciben: el paquete en la caché y sus
/// imágenes en el almacén, a la vez hasta que se borra el paquete.
pub(crate) fn fits_when_receiving(current_state: &AppState, bytes: u64) -> bool {
    crate::store::blobs::hay_espacio(&current_state.paths.cache, bytes.saturating_mul(2))
}

/// Por qué se ha caído de verdad una conexión, si no ha sido porque alguien
/// cancelase: `cortado` si se ha ido la red, `otro_sin_espacio` si al otro no le
/// cabe. Sin esto, un corte de cobertura se vería como «Se ha cancelado».
pub(crate) fn cut_reason(conn: &Connection) -> Option<&'static str> {
    use iroh::endpoint::ConnectionError as C;
    match conn.close_reason()? {
        C::TimedOut | C::Reset | C::TransportError(_) => Some("cortado"),
        C::ApplicationClosed(c) if c.error_code == CLOSE_NO_SPACE.into() => {
            Some("otro_sin_espacio")
        }
        _ => None,
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// La carpeta de los paquetes en tránsito (caché: se puede borrar).
pub(crate) fn temp_folder(current_state: &AppState) -> PathBuf {
    current_state.paths.cache.join("pasar")
}

/// Una carpeta nueva dentro de la de paquetes en tránsito, que se borra al
/// soltarla (también si se cancela el intercambio y la tarea se aborta).
pub(crate) struct TempFolder(pub PathBuf);

impl TempFolder {
    pub fn create(current_state: &AppState) -> std::io::Result<TempFolder> {
        let d = temp_folder(current_state).join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&d)?;
        Ok(TempFolder(d))
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Ejecuta algo que bloquea (disco, SQLite) sin parar al resto de tareas del
/// runtime de varios hilos; en el de un hilo (los tests) lo hace sin más.
pub(crate) fn blocking<R>(f: impl FnOnce() -> R) -> R {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current() {
        Ok(h) if h.runtime_flavor() == RuntimeFlavor::MultiThread => tokio::task::block_in_place(f),
        _ => f(),
    }
}

// ── Quién atiende lo que entra ──────────────────────────────────────────

type StartLoop = Arc<dyn Fn() -> AbortHandle + Send + Sync>;

#[derive(Default)]
struct NodeEntry {
    /// Cómo arrancar el bucle de aquí; `None` si no se está recibiendo.
    start_loop: Option<StartLoop>,
    /// El bucle de aquí, si está corriendo.
    own: Option<AbortHandle>,
    /// Cuántos bucles de la partida tienen el nodo ahora.
    yielded: usize,
}

impl NodeEntry {
    fn is_empty(&self) -> bool {
        self.start_loop.is_none() && self.yielded == 0
    }

    /// Arranca el bucle de aquí si nadie más atiende el nodo.
    fn resume_loop(&mut self) {
        if self.yielded == 0 && self.own.is_none() {
            self.own = self.start_loop.as_ref().map(|a| a());
        }
    }
}

static REGISTRY: Mutex<BTreeMap<EndpointId, NodeEntry>> = Mutex::new(BTreeMap::new());

/// Empieza a atender `deck/1` en este nodo (si no lo atiende ya una
/// partida). Se llama al abrir «Recibir».
pub(crate) fn register<E: TransferEnv>(e: &E, ep: Endpoint) {
    let id = ep.id();
    let e = e.clone();
    let h = tokio::runtime::Handle::current();
    let start_loop: StartLoop = Arc::new(move || {
        let (e, ep) = (e.clone(), ep.clone());
        h.spawn(accept_loop(e, ep)).abort_handle()
    });
    let mut r = lock(&REGISTRY);
    let en = r.entry(id).or_default();
    // Ya se atiende (o lo atiende una partida): no se reinicia el bucle.
    if en.start_loop.is_some() {
        return;
    }
    en.start_loop = Some(start_loop);
    en.resume_loop();
}

/// Deja de atender `deck/1` aquí (el nodo se cerró o se cerró «Recibir»).
pub(crate) fn unregister(id: EndpointId) {
    let mut r = lock(&REGISTRY);
    if let Some(en) = r.get_mut(&id) {
        en.start_loop = None;
        if let Some(a) = en.own.take() {
            a.abort();
        }
        if en.is_empty() {
            r.remove(&id);
        }
    }
}

/// El nodo `id` pasa a ser atendido por un bucle de la partida: el de aquí se
/// para mientras la guardia viva (y, si no se está recibiendo nada, solo se
/// apunta, por si se abre «Recibir» con la partida en marcha).
pub fn yield_node(id: EndpointId) -> YieldGuard {
    let mut r = lock(&REGISTRY);
    let en = r.entry(id).or_default();
    en.yielded += 1;
    if let Some(a) = en.own.take() {
        a.abort();
    }
    YieldGuard(id)
}

/// Mientras vive, el bucle de la partida atiende `deck/1`; al soltarla, si
/// se sigue esperando un deck, vuelve el de aquí.
pub struct YieldGuard(EndpointId);

impl Drop for YieldGuard {
    fn drop(&mut self) {
        let mut r = lock(&REGISTRY);
        if let Some(en) = r.get_mut(&self.0) {
            en.yielded = en.yielded.saturating_sub(1);
            // Fuera de un runtime (al cerrar la app) no hay nada que reanudar.
            if tokio::runtime::Handle::try_current().is_ok() {
                en.resume_loop();
            }
            if en.is_empty() {
                r.remove(&self.0);
            }
        }
    }
}

/// Lo que se retiene una conexión de otro ALPN con una partida en red.
const HOLD_FOR: std::time::Duration = std::time::Duration::from_secs(10);

/// El bucle de `accept` de aquí: solo `deck/1`. Vive mientras «Recibir» está
/// abierto (`recibir::cerrar` y `cancelar` lo retiran): con él vivo, nadie
/// más atiende el nodo. Lo de otro ALPN se cierra al momento, salvo con una
/// partida en red en marcha: puede ser otro jugador que busca anfitrión
/// (`red/sucesion.rs`) y cerrarla le haría creer que aquí no hay nadie; se
/// retiene sin contestar, como si nadie atendiera todavía, hasta que el otro
/// desista (su intento dura `ESPERA_INTENTO`) y vuelva a probar, ya con el
/// bucle del anfitrión si este nodo lo es (`ceder` para el de aquí).
async fn accept_loop<E: TransferEnv>(e: E, ep: Endpoint) {
    let id = ep.id();
    inner_accept_loop(e, ep).await;
    unregister(id);
}

async fn inner_accept_loop<E: TransferEnv>(e: E, ep: Endpoint) {
    while let Some(incoming) = ep.accept().await {
        let e = e.clone();
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            if conn.alpn() == ALPN_DECK {
                handle(e, conn).await;
            } else if e.online_game() {
                let _ = tokio::time::timeout(HOLD_FOR, conn.closed()).await;
            } else {
                conn.close(CLOSE_UNEXPECTED.into(), b"no se espera");
            }
        });
    }
}

/// Atiende una conexión `deck/1` que llega. Sin «Recibir» abierto, se cierra
/// al momento sin leer nada.
pub async fn handle<E: TransferEnv>(e: E, conn: Connection) {
    if !receive::is_waiting(&e) {
        conn.close(CLOSE_UNEXPECTED.into(), b"no espero un deck");
        return;
    }
    receive::session(e, conn).await;
}

// ── Lo que hacen los comandos ───────────────────────────────────────────

/// Acepta o rechaza al equipo que quiere enviar (el código de 8 cifras).
pub fn answer_request<E: TransferEnv>(e: &E, on: bool) {
    let tx = lock(&e.app_state().pasar.receiver)
        .as_mut()
        .and_then(|r| r.request.take());
    if let Some(tx) = tx {
        let _ = tx.send(on);
    }
}

/// Lo que dice quien recibe de la oferta.
pub fn respond<E: TransferEnv>(e: &E, decisions: Vec<Decision>) -> crate::error::AppResult<()> {
    receive::respond(e, decisions)
}

pub(crate) type Reply<T> = oneshot::Sender<T>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Un bucle de mentira: cuenta cuántas veces se arranca y cuántos viven.
    fn fake(starts: Arc<AtomicUsize>, alive: Arc<AtomicUsize>) -> StartLoop {
        Arc::new(move || {
            starts.fetch_add(1, Ordering::SeqCst);
            let v = alive.clone();
            tokio::spawn(async move {
                struct DropCounter(Arc<AtomicUsize>);
                impl Drop for DropCounter {
                    fn drop(&mut self) {
                        self.0.fetch_sub(1, Ordering::SeqCst);
                    }
                }
                v.fetch_add(1, Ordering::SeqCst);
                let _b = DropCounter(v);
                std::future::pending::<()>().await;
            })
            .abort_handle()
        })
    }

    async fn let_run() {
        for _ in 0..5 {
            tokio::task::yield_now().await;
        }
    }

    /// Nunca dos bucles de `accept` a la vez en el mismo nodo: mientras una
    /// partida lo tiene, el de `pasar/` está parado, y cuando la partida lo
    /// suelta, vuelve (si se sigue esperando un deck).
    #[tokio::test]
    async fn transfer_loop_yields_node_to_game_and_takes_it_back() {
        let id = iroh::SecretKey::generate().public();
        let (starts, alive) = (
            Arc::new(AtomicUsize::default()),
            Arc::new(AtomicUsize::default()),
        );
        {
            let mut r = lock(&REGISTRY);
            let en = r.entry(id).or_default();
            en.start_loop = Some(fake(starts.clone(), alive.clone()));
            en.resume_loop();
        }
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 1);

        // Llega una partida: el de aquí se para.
        let g1 = yield_node(id);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        // Dos a la vez: sigue parado al soltar una.
        let g2 = yield_node(id);
        drop(g1);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        // Al soltar la última, vuelve (uno solo).
        drop(g2);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 1);
        assert_eq!(starts.load(Ordering::SeqCst), 2);

        // Sin «Recibir» (nadie pidió el bucle), una partida solo se apunta y
        // al acabar no queda nada que arrancar.
        unregister(id);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        let g = yield_node(id);
        drop(g);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        assert_eq!(starts.load(Ordering::SeqCst), 2);
        assert!(lock(&REGISTRY).get(&id).is_none(), "no queda la entrada");
    }

    #[test]
    fn temp_folder_is_deleted_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let t = TempFolder(dir.path().join("x"));
        std::fs::create_dir_all(&t.0).unwrap();
        std::fs::write(t.0.join("a"), b"1").unwrap();
        let path = t.0.clone();
        drop(t);
        assert!(!path.exists());
    }
}
