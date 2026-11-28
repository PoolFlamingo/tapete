//! **Amigos y mensajes** con el servidor de Tapete (plan Tapete, Fase D): solicitudes de
//! amistad, mensajes cifrados de extremo a extremo e invitaciones a partidas. La partida sigue
//! siendo P2P con iroh: el servidor solo guarda quién es amigo de quién y bytes que no puede leer.
//!
//! - `firma.rs`: la firma de cada petición (`X-Tapete-*`), con los vectores del servidor.
//! - `cifrado.rs`: la clave de cifrado derivada de la identidad, cada mensaje y el número de
//!   seguridad.
//! - `cliente.rs`: las rutas del API.
//! - `sincronizar.rs`: el bucle de `sync` y lo que hace con cada respuesta.
//! - `directo.rs`: los avisos en directo del servidor (`/events`, SSE), que despiertan ese bucle.
//! - `avisar.rs`: el aviso del sistema con la app abierta; `fondo.rs`, con la app cerrada
//!   (Android, WorkManager).
//!
//! 🛑 **Nada sale hacia el servidor sin consentimiento** (D0): hasta que la persona entra en
//! «Amigos» y acepta (`amigos_activar`), la app no lo llama; al salir (`amigos_desactivar`) deja
//! de hacerlo y puede pedir que borre su clave. La identidad es la de la red (iroh): no hay otra
//! clave que guardar.

pub mod background;
pub mod client;
pub mod encryption;
pub mod live;
pub mod notifications;
pub mod signature;
pub mod sync_now;

#[cfg(test)]
mod server_tests;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tokio::sync::Notify;
use ts_rs::TS;

use crate::error::{AppError, AppResult};

/// Ajustes guardados (`app_settings`).
pub(crate) const ACTIVE: &str = "amigos.activo";
pub(crate) const CURSOR: &str = "amigos.cursor";
pub(crate) const HELLO: &str = "amigos.hola";
pub(crate) const CODE: &str = "amigos.codigo";

/// Un amigo, como lo pinta la pantalla.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FriendView {
    /// Su identidad (clave ed25519 en hex).
    #[serde(rename = "clave")]
    pub key: String,
    /// El nombre con el que se presenta (el suyo, igual para todos).
    #[serde(rename = "apodo")]
    pub nickname: String,
    /// El que le puse yo, solo para mí (`amigos_alias`). La pantalla lo enseña antes que `apodo`.
    pub alias: Option<String>,
    /// Una nota mía sobre él (como en el LoL), solo para mí.
    #[serde(rename = "nota")]
    pub note: Option<String>,
    /// Visto hace menos de 2,5 minutos, o con la app abierta ahora mismo.
    #[serde(rename = "enLinea")]
    pub online: bool,
    /// Cuándo se le vio por última vez (ISO), si se sabe.
    #[serde(rename = "visto")]
    pub seen: Option<String>,
    /// Su clave de cifrado viene firmada por su identidad: se le puede escribir.
    #[serde(rename = "claveValida")]
    pub key_valid: bool,
    /// Se comprobó el número de seguridad.
    #[serde(rename = "verificado")]
    pub verified: bool,
    /// Su clave cambió desde la última vez: se avisa hasta que se mira (plan D3).
    #[serde(rename = "claveCambio")]
    pub key_changed: bool,
    /// 12 cifras, iguales en los dos equipos («1234 5678 9012»).
    #[serde(rename = "numeroSeguridad")]
    pub safety_number: String,
    #[serde(rename = "sinLeer")]
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RequestView {
    pub id: String,
    #[serde(rename = "clave")]
    pub key: String,
    #[serde(rename = "apodo")]
    pub nickname: String,
    #[serde(rename = "creada")]
    pub created: Option<String>,
}

/// Un aviso del servidor («hay versión nueva», «mantenimiento el sábado»).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoticeView {
    pub id: String,
    /// `info` · `warning` · `critical`.
    #[serde(rename = "nivel")]
    pub level: String,
    /// Por idioma (`es`, `en`): la pantalla elige.
    #[serde(rename = "textos")]
    pub texts: BTreeMap<String, String>,
}

/// Todo lo de amigos que enseña la pantalla. Llega entero con el evento `amigos://estado`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FriendsState {
    /// La persona aceptó usar el servidor (D0).
    #[serde(rename = "activo")]
    pub active: bool,
    /// Mi código de amigo (`TAP-XXXX-XXXX`), si ya se dio de alta.
    #[serde(rename = "codigo")]
    pub code: Option<String>,
    /// Mi identidad (para el QR y el número de seguridad).
    #[serde(rename = "clave")]
    pub key: String,
    #[serde(rename = "amigos")]
    pub friends: Vec<FriendView>,
    #[serde(rename = "recibidas")]
    pub incoming: Vec<RequestView>,
    #[serde(rename = "enviadas")]
    pub outgoing: Vec<RequestView>,
    #[serde(rename = "bloqueados")]
    pub blocked: Vec<String>,
    #[serde(rename = "avisos")]
    pub notices: Vec<NoticeView>,
    /// El último fallo al hablar con el servidor (se limpia con la siguiente que vaya bien).
    pub error: Option<AppError>,
    /// Cuándo fue la última sincronización buena (ms).
    #[ts(type = "number | null")]
    #[serde(rename = "sincronizado")]
    pub synced_at: Option<i64>,
}

/// El estado de amigos de la app (en `AppState`).
#[derive(Default)]
pub struct Friends {
    client: OnceLock<client::FriendsClient>,
    pub(crate) state: Mutex<FriendsState>,
    /// Lo último que dijo el servidor de cada amigo (para escribirles y descifrar).
    pub(crate) friends: Mutex<BTreeMap<String, client::ServerFriend>>,
    pub(crate) chat_open: AtomicBool,
    pub(crate) in_background: AtomicBool,
    pub(crate) running: AtomicBool,
    pub(crate) wake: Notify,
    /// La escucha de `/events` está en marcha (`directo.rs`).
    pub(crate) listening: AtomicBool,
    /// …y conectada ahora mismo: el `sync` no necesita ir más deprisa con un chat abierto.
    pub(crate) live_connected: AtomicBool,
    /// Corta la conexión de `/events` (segundo plano, salir, otra identidad) o la despierta. Con
    /// `notify_waiters`, que no deja avisos guardados: un aviso viejo cortaría la siguiente
    /// conexión nada más abrirse. Lo que se pierda lo ve la propia conexión con cada latido.
    pub(crate) cut_off: Notify,
    /// Una sincronización a la vez (el servidor admite 3 peticiones a la vez por clave).
    pub(crate) turn: tokio::sync::Mutex<()>,
}

impl Friends {
    pub fn client(&self) -> AppResult<&client::FriendsClient> {
        if let Some(c) = self.client.get() {
            return Ok(c);
        }
        let c = client::FriendsClient::create(client::base())?;
        Ok(self.client.get_or_init(|| c))
    }

    pub fn state(&self) -> FriendsState {
        self.state.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// Pide una sincronización ya (al abrir un chat, al volver, tras mandar algo).
    pub fn now_please(&self) {
        self.wake.notify_one();
    }

    pub fn pace(&self, chat_open: bool) {
        let before = self.chat_open.swap(chat_open, Ordering::SeqCst);
        if chat_open && !before {
            self.now_please();
        }
    }

    pub fn set_background(&self, on: bool) {
        self.in_background.store(on, Ordering::SeqCst);
        // En segundo plano se cierra `/events`; al volver, se abre otra vez.
        self.cut_off.notify_waiters();
        if !on {
            self.now_please();
        }
    }
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
