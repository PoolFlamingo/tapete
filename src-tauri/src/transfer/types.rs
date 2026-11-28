//! **What the screen sees of deck transfers** and what travels in the offer.
//! All with `ts-rs` (`pnpm bindings`): the screen only paints these states,
//! never decides anything about the exchange.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppError;

/// A deck of the offer (what the sender says about it, and what the
/// receiver shows). Outside input: it is validated and cleaned on receiving it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OfferedDeck {
    #[serde(alias = "nombre")]
    pub name: String,
    #[serde(alias = "cartas")]
    pub cards: u32,
    /// Has custom images, designs or own backs.
    pub proxies: bool,
    /// What the package weighs as it would be sent (bytes).
    #[ts(type = "number")]
    #[serde(alias = "tamano")]
    pub size: u64,
    /// What it would weigh with the original cards only (bytes).
    #[ts(type = "number")]
    #[serde(alias = "tamanoOriginales")]
    pub originals_size: u64,
    #[serde(alias = "linaje")]
    pub lineage: Option<String>,
    /// The time (ms) of this version of the deck, on the device where it was changed.
    #[ts(type = "number | null")]
    #[serde(alias = "actualizado")]
    pub updated_at: Option<i64>,
    /// The cover: a small JPEG in base64 (without the `data:` prefix).
    #[serde(alias = "portada")]
    pub cover: Option<String>,
    /// Its images are compressed (`package::Mode::Optimized`) and `size`
    /// is an estimate. A device with an older version does not say it.
    #[serde(default)]
    #[serde(alias = "optimizado")]
    pub optimized: bool,
}

/// Which of the two copies is more recent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Newer {
    /// The local one.
    #[serde(alias = "aqui")]
    Here,
    /// The incoming one.
    #[serde(alias = "llega")]
    Incoming,
    /// The same version.
    #[serde(alias = "igual")]
    Same,
    /// Unknown (the incoming one does not say when it was changed).
    #[serde(alias = "desconocido")]
    Unknown,
}

/// The local deck that is already the same as the incoming one (same lineage).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ConflictoPasar")]
pub struct Conflict {
    pub deck_id: String,
    pub name: String,
    /// The time (ms) of the local version.
    #[ts(type = "number")]
    pub updated_at: i64,
    pub newer: Newer,
}

/// A deck of the offer with what is already here of the same lineage.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewedDeck {
    pub deck: OfferedDeck,
    pub conflict: Option<Conflict>,
}

/// What the receiver wants from each deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "EleccionPasar")]
pub enum Choice {
    No,
    #[serde(alias = "conProxies")]
    WithProxies,
    #[serde(alias = "soloOriginales")]
    OriginalsOnly,
}

/// What to do with a deck that already exists here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ResolucionPasar")]
pub enum Resolution {
    /// "Replace the one here".
    #[serde(alias = "reemplazar")]
    Replace,
    /// "Keep both".
    #[serde(alias = "guardarLosDos")]
    KeepBoth,
}

/// The receiver's decision on a deck of the offer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "DecisionPasar")]
pub struct Decision {
    #[serde(alias = "indice")]
    pub index: u32,
    #[serde(alias = "eleccion")]
    pub choice: Choice,
    /// Mandatory if the deck has a `conflict` and it is not `No`.
    #[serde(default)]
    #[serde(alias = "resolucion")]
    pub resolution: Option<Resolution>,
}

/// The other device.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "RemotoPasar")]
pub struct RemoteDevice {
    pub nickname: String,
    /// The first characters of its key, to tell it apart.
    pub fingerprint: String,
}

/// How far along a deck is.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ProgresoPasar")]
pub struct Progress {
    pub index: u32,
    pub name: String,
    #[ts(type = "number")]
    pub done_count: u64,
    #[ts(type = "number")]
    pub total: u64,
    /// Decks already finished and how many there are in total.
    pub decks_done: u32,
    pub decks_total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OpStatus {
    Done,
    /// The receiver said no to this deck.
    Rejected,
    Failed,
}

/// What happened with each deck.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ResultadoPasar")]
pub struct OpResult {
    pub name: String,
    /// The just saved deck (receiver).
    pub deck_id: Option<String>,
    pub state: OpStatus,
    pub error: Option<AppError>,
    /// Cards still missing their image download (originals only).
    pub missing_images: u32,
    /// One that already existed was replaced.
    pub replaced: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReceiverPhase {
    /// Showing the QR and the code, waiting for someone to arrive.
    Waiting,
    /// Someone on the local network wants to send and has to be accepted (by the
    /// 8-digit code).
    PendingRequest,
    /// Someone is already connected; the offer has yet to arrive.
    Connected,
    /// The offer arrived: choose what is wanted.
    Offer,
    Receiving,
    Finished,
    Cancelled,
    /// The code expired without anyone arriving.
    Expired,
    Error,
}

/// Everything the "Receive" screen needs to know.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReceiverState {
    pub phase: ReceiverPhase,
    /// The QR code (`PBD1-…`): with the IPs, for whoever is in front.
    pub code: String,
    pub qr: String,
    /// The same code without the IPs, with the relay only: the one shown, copied and
    /// sent by message.
    pub message_code: String,
    /// When the code expires (ms since 1970).
    #[ts(type = "number")]
    pub expires: i64,
    /// It is announced on the local network (those nearby see it).
    pub nearby: bool,
    /// The code carries a relay: it works from anywhere with internet. While
    /// it is `false`, this device has not reached the internet yet; when it does, the
    /// code and the QR update on their own.
    pub remote_capable: bool,
    pub remote: Option<RemoteDevice>,
    /// The 8-digit code of this meeting (both see it the same).
    pub digits: Option<String>,
    pub offer: Vec<ReviewedDeck>,
    pub progress: Option<Progress>,
    pub results: Vec<OpResult>,
    pub error: Option<AppError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SenderPhase {
    Connecting,
    /// Waiting for the other device to accept (by the 8-digit code).
    AwaitingAcceptance,
    /// Waiting for the other one to choose what they want.
    AwaitingReply,
    /// Making a deck's package (`progress` counts its images).
    Preparing,
    Sending,
    Finished,
    Cancelled,
    Error,
}

/// What the "Send" screen knows about the send in progress.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SenderState {
    pub phase: SenderPhase,
    pub remote: Option<RemoteDevice>,
    pub digits: Option<String>,
    pub decks: Vec<OfferedDeck>,
    pub progress: Option<Progress>,
    pub results: Vec<OpResult>,
    pub error: Option<AppError>,
}

/// A device on the local network that is waiting for a deck.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "EquipoCerca")]
pub struct NearbyDevice {
    /// Its full key.
    pub id: String,
    pub nickname: String,
    pub fingerprint: String,
}

/// Who it is sent to.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export, rename = "DestinoPasar")]
pub enum SendTarget {
    /// One from the list of devices nearby.
    Nearby { id: String },
    /// The code as text or read from a QR.
    Code { text: String },
}

/// A package read from a file, before importing it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadPackage {
    pub deck: OfferedDeck,
    pub conflict: Option<Conflict>,
}

/// What was done on importing a package.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportedPackage {
    pub deck_id: String,
    pub name: String,
    pub missing_images: u32,
    pub replaced: bool,
}

/// What a deck package weighs and whether it has proxies (to choose when
/// sharing it).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackageInfo {
    pub proxies: bool,
    #[ts(type = "number")]
    pub size: u64,
    /// What it would weigh optimized (an estimate).
    #[ts(type = "number")]
    pub optimized_size: u64,
    #[ts(type = "number")]
    pub originals_size: u64,
}

/// The progress of downloading the missing images after receiving "originals only".
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImagesProgress {
    pub job_id: u32,
    pub done_count: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImagesDone {
    pub job_id: u32,
    /// The deck with its images already in place.
    pub downloaded: u32,
    /// Those that could not be downloaded.
    pub failed: u32,
    pub cancelled: bool,
    pub error: Option<AppError>,
}
