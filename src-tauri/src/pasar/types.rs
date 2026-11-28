//! **Lo que la pantalla ve de pasar decks** y lo que viaja en la oferta.
//! Todo con `ts-rs` (`pnpm bindings`): la pantalla solo pinta estos estados,
//! nunca decide nada del intercambio.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppError;

/// Un deck de la oferta (lo que quien envía cuenta de él, y lo que quien
/// recibe enseña). Entrada de fuera: se valida y se limpia al recibirla.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferedDeck {
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "cartas")]
    pub cards: u32,
    /// Lleva imágenes propias, diseños o reversos propios.
    pub proxies: bool,
    /// Lo que pesa el paquete tal como se enviaría (bytes).
    #[ts(type = "number")]
    #[serde(rename = "tamano")]
    pub size: u64,
    /// Lo que pesaría solo con las cartas originales (bytes).
    #[ts(type = "number")]
    #[serde(rename = "tamanoOriginales")]
    pub originals_size: u64,
    #[serde(rename = "linaje")]
    pub lineage: Option<String>,
    /// La hora (ms) de esta versión del deck, en el equipo donde se cambió.
    #[ts(type = "number | null")]
    #[serde(rename = "actualizado")]
    pub updated_at: Option<i64>,
    /// La portada: un JPEG pequeño en base64 (sin prefijo `data:`).
    #[serde(rename = "portada")]
    pub cover: Option<String>,
    /// Sus imágenes van comprimidas (`package::Modo::Optimizado`) y `tamano`
    /// es una estimación. Un equipo con una versión anterior no lo dice.
    #[serde(default)]
    #[serde(rename = "optimizado")]
    pub optimized: bool,
}

/// Cuál de las dos copias es más reciente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Newer {
    /// El deck de aquí.
    #[serde(rename = "aqui")]
    Here,
    /// El que llega.
    #[serde(rename = "llega")]
    Incoming,
    /// La misma versión.
    #[serde(rename = "igual")]
    Same,
    /// No se sabe (el que llega no dice cuándo se cambió).
    #[serde(rename = "desconocido")]
    Unknown,
}

/// El deck de aquí que ya es el mismo que el que llega (mismo linaje).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ConflictoPasar")]
pub struct Conflict {
    pub deck_id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// La hora (ms) de la versión de aquí.
    #[ts(type = "number")]
    #[serde(rename = "actualizado")]
    pub updated_at: i64,
    #[serde(rename = "masReciente")]
    pub newer: Newer,
}

/// Un deck de la oferta con lo que ya hay aquí del mismo linaje.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewedDeck {
    pub deck: OfferedDeck,
    #[serde(rename = "conflicto")]
    pub conflict: Option<Conflict>,
}

/// Qué quiere quien recibe de cada deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "EleccionPasar")]
pub enum Choice {
    No,
    #[serde(rename = "conProxies")]
    WithProxies,
    #[serde(rename = "soloOriginales")]
    OriginalsOnly,
}

/// Qué hacer con un deck que ya existe aquí.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ResolucionPasar")]
pub enum Resolution {
    /// «Reemplazar el de aquí».
    #[serde(rename = "reemplazar")]
    Replace,
    /// «Guardar los dos».
    #[serde(rename = "guardarLosDos")]
    KeepBoth,
}

/// La decisión de quien recibe sobre un deck de la oferta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "DecisionPasar")]
pub struct Decision {
    #[serde(rename = "indice")]
    pub index: u32,
    #[serde(rename = "eleccion")]
    pub choice: Choice,
    /// Obligatoria si el deck tiene `conflicto` y no es `No`.
    #[serde(default)]
    #[serde(rename = "resolucion")]
    pub resolution: Option<Resolution>,
}

/// El otro equipo.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "RemotoPasar")]
pub struct RemoteDevice {
    #[serde(rename = "apodo")]
    pub nickname: String,
    /// Los primeros caracteres de su clave, para distinguirlo.
    #[serde(rename = "huella")]
    pub fingerprint: String,
}

/// Cuánto va un deck.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ProgresoPasar")]
pub struct Progress {
    #[serde(rename = "indice")]
    pub index: u32,
    #[serde(rename = "nombre")]
    pub name: String,
    #[ts(type = "number")]
    #[serde(rename = "hechos")]
    pub done_count: u64,
    #[ts(type = "number")]
    pub total: u64,
    /// Decks ya terminados y cuántos son en total.
    #[serde(rename = "decksHechos")]
    pub decks_done: u32,
    pub decks_total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OpStatus {
    #[serde(rename = "hecho")]
    Done,
    /// Quien recibe dijo que no a este deck.
    #[serde(rename = "rechazado")]
    Rejected,
    #[serde(rename = "fallo")]
    Failed,
}

/// Qué pasó con cada deck.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ResultadoPasar")]
pub struct OpResult {
    #[serde(rename = "nombre")]
    pub name: String,
    /// El deck recién guardado (quien recibe).
    pub deck_id: Option<String>,
    #[serde(rename = "estado")]
    pub state: OpStatus,
    pub error: Option<AppError>,
    /// Cartas a las que aún les falta bajar la imagen (solo originales).
    #[serde(rename = "faltanImagenes")]
    pub missing_images: u32,
    /// Se reemplazó uno que ya estaba.
    #[serde(rename = "reemplazado")]
    pub replaced: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReceiverPhase {
    /// Enseñando el QR y el código, esperando a que llegue alguien.
    #[serde(rename = "esperando")]
    Waiting,
    /// Alguien de la red local quiere enviar y hay que aceptarlo (por el
    /// código de 8 cifras).
    #[serde(rename = "peticion")]
    PendingRequest,
    /// Ya hay alguien conectado; falta que llegue la oferta.
    #[serde(rename = "conectado")]
    Connected,
    /// Llegó la oferta: elegir qué se quiere.
    #[serde(rename = "oferta")]
    Offer,
    #[serde(rename = "recibiendo")]
    Receiving,
    #[serde(rename = "terminado")]
    Finished,
    #[serde(rename = "cancelado")]
    Cancelled,
    /// Caducó el código sin que nadie llegara.
    #[serde(rename = "caducado")]
    Expired,
    Error,
}

/// Todo lo que la pantalla de «Recibir» necesita saber.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReceiverState {
    #[serde(rename = "fase")]
    pub phase: ReceiverPhase,
    /// El código del QR (`PBD1-…`): con las IP, para quien está delante.
    #[serde(rename = "codigo")]
    pub code: String,
    pub qr: String,
    /// El mismo código sin las IP, solo con el relé: el que se enseña, se copia y
    /// se manda por mensaje.
    #[serde(rename = "codigoMensaje")]
    pub message_code: String,
    /// Cuándo caduca el código (ms desde 1970).
    #[ts(type = "number")]
    #[serde(rename = "caduca")]
    pub expires: i64,
    /// Se anuncia en la red local (los que están cerca lo ven).
    #[serde(rename = "cerca")]
    pub nearby: bool,
    /// El código lleva un relé: vale desde cualquier sitio con internet. Mientras
    /// es `false`, este equipo aún no ha llegado a internet; cuando llegue, el
    /// código y el QR se ponen al día solos.
    #[serde(rename = "distancia")]
    pub remote_capable: bool,
    #[serde(rename = "remoto")]
    pub remote: Option<RemoteDevice>,
    /// El código de 8 cifras de este encuentro (los dos lo ven igual).
    #[serde(rename = "cifras")]
    pub digits: Option<String>,
    #[serde(rename = "oferta")]
    pub offer: Vec<ReviewedDeck>,
    #[serde(rename = "progreso")]
    pub progress: Option<Progress>,
    #[serde(rename = "resultados")]
    pub results: Vec<OpResult>,
    pub error: Option<AppError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SenderPhase {
    #[serde(rename = "conectando")]
    Connecting,
    /// Esperando a que el otro equipo acepte (por el código de 8 cifras).
    #[serde(rename = "esperandoAceptacion")]
    AwaitingAcceptance,
    /// Esperando a que el otro elija qué quiere.
    #[serde(rename = "esperandoRespuesta")]
    AwaitingReply,
    /// Haciendo el paquete de un deck (`progreso` cuenta sus imágenes).
    #[serde(rename = "preparando")]
    Preparing,
    #[serde(rename = "enviando")]
    Sending,
    #[serde(rename = "terminado")]
    Finished,
    #[serde(rename = "cancelado")]
    Cancelled,
    Error,
}

/// Lo que la pantalla de «Enviar» sabe del envío en marcha.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SenderState {
    #[serde(rename = "fase")]
    pub phase: SenderPhase,
    #[serde(rename = "remoto")]
    pub remote: Option<RemoteDevice>,
    #[serde(rename = "cifras")]
    pub digits: Option<String>,
    pub decks: Vec<OfferedDeck>,
    #[serde(rename = "progreso")]
    pub progress: Option<Progress>,
    #[serde(rename = "resultados")]
    pub results: Vec<OpResult>,
    pub error: Option<AppError>,
}

/// Un equipo de la red local que está esperando un deck.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "EquipoCerca")]
pub struct NearbyDevice {
    /// Su clave completa.
    pub id: String,
    #[serde(rename = "apodo")]
    pub nickname: String,
    #[serde(rename = "huella")]
    pub fingerprint: String,
}

/// A quién se envía.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export, rename = "DestinoPasar")]
pub enum SendTarget {
    /// Uno de la lista de equipos cerca.
    #[serde(rename = "cerca")]
    Nearby { id: String },
    /// El código en texto o leído de un QR.
    #[serde(rename = "codigo")]
    Code {
        #[serde(rename = "texto")]
        text: String,
    },
}

/// Un paquete leído de un fichero, antes de importarlo.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadPackage {
    pub deck: OfferedDeck,
    #[serde(rename = "conflicto")]
    pub conflict: Option<Conflict>,
}

/// Lo que se hizo al importar un paquete.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportedPackage {
    pub deck_id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "faltanImagenes")]
    pub missing_images: u32,
    #[serde(rename = "reemplazado")]
    pub replaced: bool,
}

/// Lo que pesa el paquete de un deck y si lleva proxies (para elegir al
/// compartirlo).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackageInfo {
    pub proxies: bool,
    #[ts(type = "number")]
    #[serde(rename = "tamano")]
    pub size: u64,
    /// Lo que pesaría optimizado (una estimación).
    #[ts(type = "number")]
    #[serde(rename = "tamanoOptimizado")]
    pub optimized_size: u64,
    #[ts(type = "number")]
    #[serde(rename = "tamanoOriginales")]
    pub originals_size: u64,
}

/// El avance de bajar las imágenes que faltan tras recibir «solo originales».
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImagesProgress {
    pub job_id: u32,
    #[serde(rename = "hechas")]
    pub done_count: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImagesDone {
    pub job_id: u32,
    /// El deck con sus imágenes ya puestas.
    #[serde(rename = "bajadas")]
    pub downloaded: u32,
    /// Las que no se pudieron bajar.
    #[serde(rename = "fallidas")]
    pub failed: u32,
    #[serde(rename = "cancelado")]
    pub cancelled: bool,
    pub error: Option<AppError>,
}
