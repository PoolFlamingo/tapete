//! **Avisos en directo** del servidor (`GET /events`, SSE): mientras la app está delante, una
//! conexión abierta por la que llega `cambio` (una solicitud, una aceptación, un mensaje, un acuse,
//! un amigo que se conecta…) y `escribiendo`. Con `cambio` (y `hola`, al conectar) se despierta el
//! bucle de `sincronizar.rs`, que hace el `sync` de siempre: aquí no se lee ni se guarda nada más.
//!
//! El `sync` cada 60 s sigue debajo como red de seguridad; mientras esto está conectado, abrir un
//! chat ya no lo acelera a 10 s. Si se corta, se reconecta con espera creciente (2 s… 2 min). Con
//! un servidor sin `/events` (404), se deja y queda solo el `sync` periódico. En segundo plano (el
//! móvil) se cierra, y al volver se abre otra vez (`Amigos::segundo_plano`).

use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use super::client::{LiveEvent, SseReader};
use super::sync_now::is_active;
use crate::error::{AppResult, ErrorCode};
use crate::state::AppState;

const MIN_WAIT: Duration = Duration::from_secs(2);
const MAX_WAIT: Duration = Duration::from_secs(120);

/// Arranca la escucha si la persona aceptó usar el servidor y no está ya en marcha.
pub fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    if !is_active(&st) || st.amigos.listening.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut wait = MIN_WAIT;
        loop {
            let st = app.state::<AppState>();
            if !is_active(&st) {
                break;
            }
            if st.amigos.in_background.load(Ordering::SeqCst) {
                // Hasta que vuelva: `segundo_plano(false)` avisa por `cortar` y, por si el aviso
                // llega justo antes de esperarlo, se mira otra vez cada pocos segundos.
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(5)) => {}
                    _ = st.amigos.cut_off.notified() => {}
                }
                continue;
            }
            let connect_started = std::time::Instant::now();
            match listen(&app).await {
                Ok(()) => {}
                Err(e) if e.code == ErrorCode::NotFound => {
                    tracing::info!("amigos: el servidor no tiene /events; solo el sync periódico");
                    break;
                }
                Err(e) => tracing::info!(codigo = ?e.code, "amigos: /events se cortó"),
            }
            st.amigos.live_connected.store(false, Ordering::SeqCst);
            // Una conexión que aguantó un rato no cuenta como fallo.
            if connect_started.elapsed() > Duration::from_secs(60) {
                wait = MIN_WAIT;
            }
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = st.amigos.cut_off.notified() => {}
            }
            wait = (wait * 2).min(MAX_WAIT);
        }
        let st = app.state::<AppState>();
        st.amigos.live_connected.store(false, Ordering::SeqCst);
        st.amigos.listening.store(false, Ordering::SeqCst);
    });
}

/// Una conexión, hasta que se corte o se pida cortarla (segundo plano, salir, otra identidad).
async fn listen(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    let key = st.net.key();
    let mut r = st.amigos.client()?.open_live(&key).await?;
    // Mientras esté abierta, sigue valiendo si la app sigue delante, con amigos y con esta clave
    // (se mira con cada trozo; el latido llega cada 20 s).
    let still_on = || {
        is_active(&st)
            && !st.amigos.in_background.load(Ordering::SeqCst)
            && st.net.key().public() == key.public()
    };
    st.amigos.live_connected.store(true, Ordering::SeqCst);
    let mut reader = SseReader::default();
    loop {
        let chunk = tokio::select! {
            t = r.chunk() => t.map_err(crate::error::network_error)?,
            _ = st.amigos.cut_off.notified() => return Ok(()),
        };
        let Some(chunk) = chunk else {
            return Ok(());
        };
        if !still_on() {
            return Ok(());
        }
        for e in reader.read(&chunk) {
            match e {
                LiveEvent::Hello | LiveEvent::Change => st.amigos.now_please(),
                LiveEvent::Typing(from) => {
                    let _ = app.emit("amigos://escribiendo", from);
                }
            }
        }
    }
}
