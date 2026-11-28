//! **El protocolo de la partida en red** (`proxy-builder/mesa/1`).
//!
//! Un stream bidireccional fiable por jugador con el host, con tramas de
//! `u32` (big endian) de longitud + JSON. JSON y no binario: los mensajes
//! son pequeños y pocos, se depuran a simple vista y son las mismas formas
//! que los ejemplos de `fixtures/` (decisión D-E5 del plan).
//!
//! Topes (lo que pasa se corta y la conexión se cierra):
//! - 64 KiB por trama, en general;
//! - `Preparacion` (el deck con el que entra un jugador): 2 MiB y como mucho
//!   500 cartas;
//! - `Bienvenida` (con la partida entera) y `Evento` (un `Restaurar` lleva la
//!   partida entera): 4 MiB.
//!
//! Aparte, datagramas (no fiables, ≤ 1.200 bytes) para lo que no importa si
//! se pierde: latidos, el arrastre en vivo y las señales.
//!
//! 🛑 Todo lo que llega de otro equipo es entrada no confiable: tramas con
//! tope antes de leerlas, JSON tipado, decks validados (`validar_deck`) y
//! las intenciones, por `mesa::resolver` en el host (permisos y que existan
//! las cartas). El actor de una intención nunca viaja: lo pone el host según
//! la conexión.

use mesa::action::{Action, Event};
use mesa::matches::Match;
use mesa::model::{Game, ImageRef};
use mesa::setup::TableDeck;
use mesa::view::{TableView, ViewPatch};
use mesa::{CardId, PlayerId};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use ts_rs::TS;

use crate::table::matches::SideboardView;

/// La versión del protocolo (sube con cualquier cambio incompatible).
/// 5: catálogo v4 (veneno y flechas al fantasma, notas atadas a cartas).
/// 6: catálogo v5 (frases amigables del chat).
/// 7: catálogo v6 (más rivales imaginados en solitario).
/// 8: catálogo v7 (quitar una sola flecha).
/// 9: catálogo v8 (cambiar el tapete a media partida).
pub const PROTOCOL: u32 = 9;
pub const GENERAL_CAP: usize = 64 * 1024;
pub const PREPARATION_CAP: usize = 2 * 1024 * 1024;
pub const GAME_CAP: usize = 4 * 1024 * 1024;
pub const DATAGRAM_CAP: usize = 1_200;
pub const MAX_DECK_CARDS: usize = 500;
/// Lo más que puede leer el host de un `Hola` antes de admitir a alguien.
pub const HELLO_CAP: usize = 4 * 1024;

pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "RolEnSala")]
pub enum RoomRole {
    #[serde(rename = "jugador")]
    Player,
    #[serde(rename = "espectador")]
    Spectator,
}

/// Lo que manda un jugador (o un espectador) al host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "tipo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[allow(clippy::large_enum_variant)]
pub enum ToHost {
    /// Lo primero, siempre. Si la versión de la app o del catálogo de
    /// acciones no es la del host, se rechaza: una acción nueva rompería a
    /// quien no la conoce.
    #[serde(rename = "hola")]
    Hello {
        #[serde(rename = "protocolo")]
        protocol: u32,
        #[serde(rename = "versionApp")]
        app_version: String,
        #[serde(rename = "versionCatalogo")]
        catalog_version: u32,
        #[serde(rename = "rol")]
        role: RoomRole,
        #[serde(rename = "apodo")]
        nickname: String,
        /// El secreto del código directo (en hexadecimal), si se entra con uno.
        #[serde(rename = "secreto")]
        secret: Option<String>,
        /// Al volver: el último evento que tiene y la época.
        #[serde(rename = "ultimoSeq")]
        last_seq: Option<u64>,
        epoch: u32,
        /// Su `EndpointAddr` en JSON, para que los demás puedan llegar a él
        /// si pasa a ser anfitrión (Fase K). El host lo comprueba con el
        /// nodo de la conexión.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[serde(rename = "direccion")]
        address: Option<String>,
        /// Entra solo si este anfitrión ya tiene la mayoría (quien era
        /// anfitrión y se une al nuevo, Fase K): si no, `no_activo`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[serde(rename = "soloSiActivo")]
        only_if_active: bool,
    },
    /// El deck con el que entra (en la sala de espera). Mandarlo otra vez
    /// lo cambia por el nuevo.
    #[serde(rename = "preparacion")]
    Preparation { deck: TableDeck },
    /// Cómo se llama en la sala de espera: lo cambió a mano. El host lo
    /// limpia (`limpiar_apodo`) y se lo cuenta a todos.
    #[serde(rename = "apodo")]
    Nickname {
        #[serde(rename = "apodo")]
        nickname: String,
    },
    /// Una intención: el host pone el actor según la conexión.
    #[serde(rename = "intencion")]
    Intent {
        id: u64,
        #[serde(rename = "accion")]
        action: Action,
    },
    /// Le faltan eventos (un hueco): que se los mande desde `seq`.
    #[serde(rename = "pide")]
    Ask {
        #[serde(rename = "desdeSeq")]
        from_seq: u64,
    },
    /// Entre dos partidas de un encuentro: su mazo y su banquillo.
    #[serde(rename = "pideBanquillo")]
    AskSideboard,
    /// Entre dos partidas de un encuentro: cambia cartas de su mazo por
    /// cartas de su banquillo (salen tantas como entran). Solo toca el suyo.
    #[serde(rename = "cambiaBanquillo")]
    SwapSideboard {
        #[serde(rename = "sale")]
        leaves: Vec<String>,
        #[serde(rename = "entra")]
        enters: Vec<String>,
    },
    #[serde(rename = "adios")]
    Goodbye,
}

/// Quien está en la sala de espera.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RoomMember {
    /// Para señalarlo al elegir asientos y equipos: el de su conexión (el
    /// anfitrión, 0). Solo vale mientras dure la sala.
    #[serde(default)]
    #[ts(type = "number")]
    pub id: u64,
    #[serde(rename = "apodo")]
    pub nickname: String,
    #[serde(rename = "rol")]
    pub role: RoomRole,
    /// El deck que trae (su nombre), si ya lo mandó.
    pub deck: Option<String>,
}

/// El nodo (clave pública) de cada jugador: cualquiera puede seguir de
/// anfitrión si el de ahora se va.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerNode {
    #[serde(rename = "jugador")]
    pub player: PlayerId,
    #[serde(rename = "nodo")]
    pub node: String,
    /// Su `EndpointAddr` en JSON, si se sabe (Fase K: para buscarlo sin
    /// servidor si el anfitrión se va).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "direccion")]
    pub address: Option<String>,
}

/// Lo que manda el host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "tipo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[allow(clippy::large_enum_variant)]
pub enum FromHost {
    /// Quién hay en la sala de espera (antes de empezar).
    #[serde(rename = "sala")]
    Room {
        #[serde(rename = "jugadores")]
        players: Vec<RoomMember>,
    },
    /// A un jugador: la partida entera (empieza o vuelve) y quién es en ella.
    #[serde(rename = "bienvenida")]
    Welcome {
        epoch: u32,
        #[serde(rename = "yo")]
        me: PlayerId,
        #[serde(rename = "partida")]
        game: Box<Game>,
        #[serde(rename = "nodos")]
        nodes: Vec<PlayerNode>,
    },
    /// Un evento, en orden de `seq`. `confirma` es el `id` de la intención de
    /// quien lo recibe que lo trajo; `huella`, cada 50 eventos, la de la
    /// partida del host tras aplicarlo.
    #[serde(rename = "evento")]
    Event {
        epoch: u32,
        #[serde(rename = "evento")]
        event: Box<Event>,
        #[serde(rename = "confirma")]
        confirms: Option<u64>,
        #[serde(rename = "huella")]
        fingerprint: Option<String>,
    },
    /// La intención `id` no se pudo hacer (o el `Hola`, sin `id`).
    #[serde(rename = "rechazo")]
    Rejection {
        id: Option<u64>,
        #[serde(rename = "motivo")]
        reason: String,
    },
    /// A un espectador: su vista (nunca la partida: lo oculto no viaja).
    #[serde(rename = "vistaEspectador")]
    SpectatorView {
        epoch: u32,
        #[serde(rename = "vista")]
        view: Box<TableView>,
        /// Los jugadores, para seguir mirando si el anfitrión se va (Fase K).
        #[serde(default)]
        #[serde(rename = "nodos")]
        nodes: Vec<PlayerNode>,
    },
    /// A un espectador: lo que cambió y, si se puede contar, el evento.
    #[serde(rename = "parcheEspectador")]
    SpectatorPatch {
        epoch: u32,
        #[serde(rename = "parche")]
        patch: Box<ViewPatch>,
        #[serde(rename = "evento")]
        event: Option<Box<Event>>,
    },
    /// El host cierra la partida.
    #[serde(rename = "cerrada")]
    Closed,
    /// A un jugador: su mazo y su banquillo (lo pidió, o lo acaba de cambiar).
    #[serde(rename = "banquillo")]
    Sideboard {
        #[serde(rename = "vista")]
        view: SideboardView,
    },
    /// A un jugador: no se pudo hacer lo del banquillo (`motivo`, el del motor).
    #[serde(rename = "banquilloNo")]
    SideboardRefused {
        #[serde(rename = "motivo")]
        reason: String,
    },
    /// A un jugador: cómo va el encuentro (al mejor de varias). Cada uno lleva
    /// el marcador por su cuenta con esto y el resultado de su partida.
    #[serde(rename = "encuentro")]
    Match {
        #[serde(rename = "encuentro")]
        current_match: Option<Match>,
        /// Quién se eligió para empezar la primera partida, si se eligió.
        #[serde(rename = "primero")]
        first: Option<PlayerId>,
    },
    /// El host se va a propósito y la partida sigue: `jugador` es su asiento
    /// y `sucesor` quien sigue de anfitrión (el primero de los conectados,
    /// por asiento). No hace falta esperar a que se note que falta.
    #[serde(rename = "traspaso")]
    Handover {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "sucesor")]
        successor: PlayerId,
    },
}

impl FromHost {
    /// El tope de esta trama al escribirla (y lo que se le consiente al leer).
    fn cap(&self) -> usize {
        match self {
            FromHost::Welcome { .. } | FromHost::Event { .. } | FromHost::SpectatorView { .. } => {
                GAME_CAP
            }
            FromHost::SpectatorPatch { .. } => GAME_CAP,
            _ => GENERAL_CAP,
        }
    }
}

impl ToHost {
    fn cap(&self) -> usize {
        match self {
            ToHost::Preparation { .. } => PREPARATION_CAP,
            _ => GENERAL_CAP,
        }
    }
}

/// Cómo va el enlace de un jugador con el anfitrión.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayerLink {
    #[serde(rename = "jugador")]
    pub player: PlayerId,
    /// Ida y vuelta, en milisegundos (0 en el propio anfitrión).
    pub rtt_ms: u32,
    /// Camino directo (`true`) o por el relé (`false`).
    #[serde(rename = "directo")]
    pub direct: bool,
}

/// Un jugador de la partida que no está conectado con el anfitrión (G8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AbsentPlayer {
    #[serde(rename = "jugador")]
    pub player: PlayerId,
    /// Desde hace cuánto, en milisegundos (en el reloj del anfitrión).
    #[serde(rename = "haceMs")]
    pub ago_ms: u32,
}

/// Cuántas cartas más de la primera se cuentan de un arrastre de varias.
pub const MAX_MORE: usize = 8;

/// Las coordenadas de un `Fantasma` van de 0 a este valor (como `Pos`).
pub const COORD_MAX: u16 = 10_000;

/// Los datagramas: se tiran si llegan viejos (`t`, el reloj de quien los
/// manda: se compara solo con los anteriores del mismo jugador).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "tipo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Datagram {
    /// Jugador → host, cada 2 s.
    #[serde(rename = "latido")]
    Heartbeat { t: u64 },
    /// Host → jugador: el latido de vuelta, con la hora del host.
    #[serde(rename = "eco")]
    Echo { t: u64, t_host: u64 },
    /// Por dónde va una carta que se arrastra (o el cursor, sin carta), en
    /// coordenadas del `tablero` sobre el que está (0–10.000). `jugador` es
    /// quien arrastra: lo pone el anfitrión según la conexión, nunca se fía
    /// de lo que dice quien lo manda.
    #[serde(rename = "fantasma")]
    Ghost {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "tablero")]
        board: PlayerId,
        #[serde(rename = "carta")]
        card: Option<CardId>,
        /// Las demás cartas que arrastra con `carta` (hasta `MAX_MAS`): salen
        /// en pila junto a ella.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[serde(rename = "mas")]
        more: Vec<CardId>,
        x: u16,
        y: u16,
        t: u64,
    },
    /// Un aro sobre una carta o un jugador.
    #[serde(rename = "senal")]
    Signal {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "carta")]
        card: Option<CardId>,
        #[serde(rename = "a")]
        to: Option<PlayerId>,
        t: u64,
    },
    /// Anfitrión → jugador, cada 2 s: cómo va el enlace de cada uno con él y
    /// quién falta (`ausentes`, para saltar su turno si hace falta).
    #[serde(rename = "enlaces")]
    Links {
        #[serde(rename = "filas")]
        rows: Vec<PlayerLink>,
        #[serde(default)]
        #[serde(rename = "ausentes")]
        absent_players: Vec<AbsentPlayer>,
        t: u64,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("la trama mide {0} bytes, más de lo permitido")]
    TooLarge(usize),
    #[error("JSON roto: {0}")]
    Json(#[from] serde_json::Error),
    #[error("conexión: {0}")]
    Io(#[from] std::io::Error),
    #[error("mensaje no válido: {0}")]
    Invalid(&'static str),
}

pub(crate) async fn write_frame<W: AsyncWrite + Unpin>(
    w: &mut W,
    bytes: &[u8],
    cap: usize,
) -> Result<(), FrameError> {
    if bytes.len() > cap {
        return Err(FrameError::TooLarge(bytes.len()));
    }
    let n = u32::try_from(bytes.len()).map_err(|_| FrameError::TooLarge(bytes.len()))?;
    w.write_all(&n.to_be_bytes()).await?;
    w.write_all(bytes).await?;
    w.flush().await?;
    Ok(())
}

/// Lee una trama de como mucho `tope` bytes: si dice ser mayor, ni se lee.
pub(crate) async fn read_frame<R: AsyncRead + Unpin>(
    r: &mut R,
    cap: usize,
) -> Result<Vec<u8>, FrameError> {
    let mut length = [0u8; 4];
    r.read_exact(&mut length).await?;
    let n = u32::from_be_bytes(length) as usize;
    if n > cap {
        return Err(FrameError::TooLarge(n));
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).await?;
    Ok(buf)
}

async fn read_json<T: DeserializeOwned, R: AsyncRead + Unpin>(
    r: &mut R,
    cap: usize,
) -> Result<(T, usize), FrameError> {
    let b = read_frame(r, cap).await?;
    Ok((serde_json::from_slice(&b)?, b.len()))
}

pub async fn write_to_host<W: AsyncWrite + Unpin>(w: &mut W, m: &ToHost) -> Result<(), FrameError> {
    write_frame(w, &serde_json::to_vec(m)?, m.cap()).await
}

pub async fn write_from_host<W: AsyncWrite + Unpin>(
    w: &mut W,
    m: &FromHost,
) -> Result<(), FrameError> {
    write_frame(w, &serde_json::to_vec(m)?, m.cap()).await
}

/// Lo que lee el host de un jugador: cada mensaje con su tope (una trama
/// de más de 64 KiB solo vale si es una `Preparacion`), y el deck validado.
pub async fn read_to_host<R: AsyncRead + Unpin>(r: &mut R) -> Result<ToHost, FrameError> {
    let (m, n): (ToHost, usize) = read_json(r, PREPARATION_CAP).await?;
    if n > m.cap() {
        return Err(FrameError::TooLarge(n));
    }
    if let ToHost::Preparation { deck } = &m {
        validate_deck(deck).map_err(FrameError::Invalid)?;
    }
    Ok(m)
}

/// El primer mensaje, antes de admitir a nadie: como mucho `TOPE_HOLA`
/// bytes, y tiene que ser un `Hola`.
pub async fn read_hello<R: AsyncRead + Unpin>(r: &mut R) -> Result<ToHost, FrameError> {
    let (m, _): (ToHost, usize) = read_json(r, HELLO_CAP).await?;
    match m {
        ToHost::Hello { .. } => Ok(m),
        _ => Err(FrameError::Invalid("se esperaba un Hola")),
    }
}

/// Lo que lee un jugador del host (con el tope de cada mensaje).
pub async fn read_from_host<R: AsyncRead + Unpin>(r: &mut R) -> Result<FromHost, FrameError> {
    let (m, n): (FromHost, usize) = read_json(r, GAME_CAP).await?;
    if n > m.cap() {
        return Err(FrameError::TooLarge(n));
    }
    Ok(m)
}

pub fn datagram_to_bytes(d: &Datagram) -> Option<Vec<u8>> {
    serde_json::to_vec(d)
        .ok()
        .filter(|b| b.len() <= DATAGRAM_CAP)
}

pub fn datagram_from_bytes(b: &[u8]) -> Option<Datagram> {
    if b.len() > DATAGRAM_CAP {
        return None;
    }
    serde_json::from_slice(b).ok()
}

fn short_text(s: &str, max: usize) -> bool {
    s.chars().count() <= max
}

fn valid_image(r: &ImageRef) -> bool {
    match r {
        ImageRef::Generic => true,
        ImageRef::Custom {
            sha256,
            width,
            height,
        } => {
            sha256.len() == 64
                && sha256.chars().all(|c| c.is_ascii_hexdigit())
                && *width > 0
                && *height > 0
                && *width <= 4096
                && *height <= 4096
        }
        // Las de Scryfall las baja cada uno, y solo de cards.scryfall.io (E9).
        ImageRef::Scryfall { id, url, face } => {
            short_text(id, 64)
                && *face <= 1
                && url.starts_with("https://cards.scryfall.io/")
                && short_text(url, 300)
        }
    }
}

/// Lo que se le consiente al deck que trae un jugador.
pub fn validate_deck(d: &TableDeck) -> Result<(), &'static str> {
    if d.cards.len() > MAX_DECK_CARDS {
        return Err("demasiadas cartas");
    }
    if !short_text(&d.name, 200) || !valid_image(&d.back) {
        return Err("deck");
    }
    if d.playmat.as_ref().is_some_and(|t| !valid_image(t)) {
        return Err("tapete");
    }
    for c in &d.cards {
        let o = &c.origin;
        let info = &o.info;
        let ok = short_text(&o.name, 200)
            && short_text(&c.deck_card, 100)
            && o.faces.len() <= 4
            && o.faces.iter().all(valid_image)
            && valid_image(&o.back)
            && info.kind.as_deref().is_none_or(|t| short_text(t, 200))
            && info.cost.as_deref().is_none_or(|t| short_text(t, 100))
            && info.keywords.len() <= 30
            && info.roles.len() <= 30
            && info.colors.len() <= 6;
        if !ok {
            return Err("carta");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::matches::SideboardCard;
    use mesa::action::{Actor, Change};
    use mesa::model::{CardInfo, CardOrigin};
    use mesa::setup::{TableCard, TableSection};

    fn deck(n: usize) -> TableDeck {
        TableDeck {
            name: "Prueba".into(),
            cards: (0..n)
                .map(|i| TableCard {
                    deck_card: format!("c{i}"),
                    section: TableSection::Deck,
                    origin: CardOrigin {
                        deck_card: format!("c{i}"),
                        name: format!("Carta {i}"),
                        faces: vec![ImageRef::Custom {
                            sha256: "a".repeat(64),
                            width: 745,
                            height: 1040,
                        }],
                        back: ImageRef::Generic,
                        scryfall_id: None,
                        info: CardInfo::default(),
                    },
                })
                .collect(),
            playmat: None,
            back: ImageRef::Generic,
        }
    }

    fn hello() -> ToHost {
        ToHost::Hello {
            protocol: PROTOCOL,
            app_version: app_version(),
            catalog_version: mesa::CATALOG_VERSION,
            role: RoomRole::Player,
            nickname: "Pablo".into(),
            secret: Some("00".repeat(16)),
            last_seq: None,
            epoch: 1,
            address: None,
            only_if_active: false,
        }
    }

    /// Cada mensaje de ejemplo (`fixtures/`) se lee y se vuelve a escribir igual.
    #[tokio::test]
    async fn every_message_round_trips() {
        let to_host = vec![
            hello(),
            ToHost::Preparation { deck: deck(3) },
            ToHost::Nickname {
                nickname: "Ana".into(),
            },
            ToHost::Intent {
                id: 7,
                action: Action::Draw { n: 1 },
            },
            ToHost::Ask { from_seq: 40 },
            ToHost::AskSideboard,
            ToHost::SwapSideboard {
                leaves: vec!["c1".into()],
                enters: vec!["b1".into()],
            },
            ToHost::Goodbye,
        ];
        let event = Event {
            seq: 41,
            actor: Actor::Player(PlayerId(1)),
            t_ms: 5,
            change: Change::Action {
                action: Action::Draw { n: 1 },
                random: None,
            },
        };
        let from_host = vec![
            FromHost::Room {
                players: vec![RoomMember {
                    id: 0,
                    nickname: "Pablo".into(),
                    role: RoomRole::Player,
                    deck: Some("Prueba".into()),
                }],
            },
            FromHost::Event {
                epoch: 1,
                event: Box::new(event.clone()),
                confirms: Some(7),
                fingerprint: Some("abc".into()),
            },
            FromHost::Rejection {
                id: Some(8),
                reason: "ritmo".into(),
            },
            // Con cartas: sus ids son claves de un mapa dentro de un enum
            // etiquetado (llegan como texto).
            FromHost::Welcome {
                epoch: 1,
                me: PlayerId(1),
                game: Box::new(
                    mesa::setup::initialize(
                        "p".into(),
                        mesa::setup::Config {
                            extra_ghosts: None,
                            format: mesa::format::Format::Constructed,
                            variants: Default::default(),
                            options: mesa::format::Options::factory_default(
                                mesa::format::Format::Constructed,
                                &Default::default(),
                                2,
                            ),
                            players: (0..2)
                                .map(|i| mesa::setup::NewPlayer {
                                    name: format!("J{i}"),
                                    color: "#fff".into(),
                                    team: None,
                                    library_zone: deck(40),
                                })
                                .collect(),
                            teams: vec![],
                            first: None,
                        },
                        1,
                        0,
                    )
                    .unwrap(),
                ),
                nodes: vec![],
            },
            FromHost::Closed,
            FromHost::Handover {
                player: PlayerId(0),
                successor: PlayerId(1),
            },
            FromHost::Sideboard {
                view: SideboardView {
                    deck: vec![SideboardCard {
                        id: "c1".into(),
                        name: "Isla".into(),
                    }],
                    sideboard: vec![],
                },
            },
            FromHost::SideboardRefused {
                reason: "sin_terminar".into(),
            },
            FromHost::Match {
                current_match: Some(Match::new_card(3).unwrap()),
                first: Some(PlayerId(1)),
            },
        ];
        let (mut a, mut b) = tokio::io::duplex(8 * 1024 * 1024);
        for m in &to_host {
            write_to_host(&mut a, m).await.unwrap();
            assert_eq!(&read_to_host(&mut b).await.unwrap(), m);
        }
        for m in &from_host {
            write_from_host(&mut a, m).await.unwrap();
            assert_eq!(&read_from_host(&mut b).await.unwrap(), m);
        }
        for d in [
            Datagram::Heartbeat { t: 1 },
            Datagram::Echo { t: 1, t_host: 2 },
            Datagram::Ghost {
                player: PlayerId(1),
                board: PlayerId(0),
                card: Some(CardId(3)),
                more: vec![CardId(4)],
                x: 5_000,
                y: 2_000,
                t: 9,
            },
            Datagram::Signal {
                player: PlayerId(0),
                card: None,
                to: Some(PlayerId(1)),
                t: 9,
            },
            Datagram::Links {
                rows: vec![PlayerLink {
                    player: PlayerId(1),
                    rtt_ms: 23,
                    direct: true,
                }],
                absent_players: vec![AbsentPlayer {
                    player: PlayerId(2),
                    ago_ms: 31_000,
                }],
                t: 9,
            },
        ] {
            let b = datagram_to_bytes(&d).unwrap();
            assert_eq!(datagram_from_bytes(&b), Some(d));
        }
    }

    /// Escribe los ejemplos de `fixtures/` (`PB_FIXTURES=1 cargo test --lib escribir_fixtures`).
    #[tokio::test]
    async fn write_fixtures() {
        if std::env::var("PB_FIXTURES").is_err() {
            return;
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/red/fixtures");
        let to_host = vec![
            hello(),
            ToHost::Preparation { deck: deck(1) },
            ToHost::Intent {
                id: 7,
                action: Action::Draw { n: 1 },
            },
            ToHost::Ask { from_seq: 40 },
            ToHost::AskSideboard,
            ToHost::SwapSideboard {
                leaves: vec!["c1".into()],
                enters: vec!["b1".into()],
            },
            ToHost::Goodbye,
        ];
        let from_host = vec![
            FromHost::Room {
                players: vec![RoomMember {
                    id: 0,
                    nickname: "Pablo".into(),
                    role: RoomRole::Player,
                    deck: Some("Prueba".into()),
                }],
            },
            FromHost::Event {
                epoch: 1,
                event: Box::new(Event {
                    seq: 41,
                    actor: Actor::Player(PlayerId(1)),
                    t_ms: 5,
                    change: Change::Action {
                        action: Action::Draw { n: 1 },
                        random: None,
                    },
                }),
                confirms: Some(7),
                fingerprint: None,
            },
            FromHost::Rejection {
                id: Some(8),
                reason: "ritmo".into(),
            },
            FromHost::Closed,
            FromHost::Handover {
                player: PlayerId(0),
                successor: PlayerId(1),
            },
            FromHost::Sideboard {
                view: SideboardView {
                    deck: vec![SideboardCard {
                        id: "c1".into(),
                        name: "Isla".into(),
                    }],
                    sideboard: vec![],
                },
            },
            FromHost::SideboardRefused {
                reason: "sin_terminar".into(),
            },
            FromHost::Match {
                current_match: Some(Match::new_card(3).unwrap()),
                first: Some(PlayerId(1)),
            },
        ];
        let dg = vec![
            Datagram::Heartbeat { t: 1 },
            Datagram::Echo { t: 1, t_host: 2 },
            Datagram::Ghost {
                player: PlayerId(1),
                board: PlayerId(0),
                card: Some(CardId(3)),
                more: vec![CardId(4)],
                x: 5_000,
                y: 2_000,
                t: 9,
            },
            Datagram::Signal {
                player: PlayerId(0),
                card: None,
                to: Some(PlayerId(1)),
                t: 9,
            },
            Datagram::Links {
                rows: vec![
                    PlayerLink {
                        player: PlayerId(0),
                        rtt_ms: 0,
                        direct: true,
                    },
                    PlayerLink {
                        player: PlayerId(1),
                        rtt_ms: 42,
                        direct: false,
                    },
                ],
                absent_players: vec![AbsentPlayer {
                    player: PlayerId(2),
                    ago_ms: 31_000,
                }],
                t: 10,
            },
        ];
        let write_file = |n: &str, j: String| std::fs::write(dir.join(n), j + "\n").unwrap();
        write_file(
            "al-host.json",
            serde_json::to_string_pretty(&to_host).unwrap(),
        );
        write_file(
            "del-host.json",
            serde_json::to_string_pretty(&from_host).unwrap(),
        );
        write_file(
            "datagramas.json",
            serde_json::to_string_pretty(&dg).unwrap(),
        );
    }

    #[test]
    fn fixture_examples_are_read() {
        let to_host: Vec<ToHost> =
            serde_json::from_str(include_str!("fixtures/al-host.json")).unwrap();
        assert!(matches!(to_host[0], ToHost::Hello { .. }));
        let from_host: Vec<FromHost> =
            serde_json::from_str(include_str!("fixtures/del-host.json")).unwrap();
        assert!(!from_host.is_empty());
        let dg: Vec<Datagram> =
            serde_json::from_str(include_str!("fixtures/datagramas.json")).unwrap();
        assert_eq!(dg.len(), 5);
    }

    #[tokio::test]
    async fn a_huge_frame_is_not_even_read() {
        let (mut a, mut b) = tokio::io::duplex(1024);
        // Dice medir 5 MiB.
        a.write_all(&(5u32 * 1024 * 1024).to_be_bytes())
            .await
            .unwrap();
        assert!(matches!(
            read_to_host(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
        let (mut a, mut b) = tokio::io::duplex(1024);
        a.write_all(&(5u32 * 1024 * 1024).to_be_bytes())
            .await
            .unwrap();
        assert!(matches!(
            read_from_host(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
    }

    #[tokio::test]
    async fn over_64_kib_only_for_preparation() {
        let (mut a, mut b) = tokio::io::duplex(8 * 1024 * 1024);
        // Una intención inflada con un texto enorme.
        let big_message = ToHost::Intent {
            id: 1,
            action: Action::Chat {
                text: "x".repeat(100 * 1024),
            },
        };
        let bytes = serde_json::to_vec(&big_message).unwrap();
        a.write_all(&(bytes.len() as u32).to_be_bytes())
            .await
            .unwrap();
        a.write_all(&bytes).await.unwrap();
        assert!(matches!(
            read_to_host(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
        // Un deck de 300 cartas sí (y escribirlo la gorda, no).
        assert!(write_to_host(&mut a, &big_message).await.is_err());
        let prep = ToHost::Preparation { deck: deck(300) };
        write_to_host(&mut a, &prep).await.unwrap();
        assert_eq!(read_to_host(&mut b).await.unwrap(), prep);
    }

    #[tokio::test]
    async fn broken_json_and_bad_decks() {
        let (mut a, mut b) = tokio::io::duplex(1024 * 1024);
        a.write_all(&5u32.to_be_bytes()).await.unwrap();
        a.write_all(b"{nope").await.unwrap();
        assert!(matches!(
            read_to_host(&mut b).await,
            Err(FrameError::Json(_))
        ));
        // 501 cartas.
        assert_eq!(validate_deck(&deck(501)), Err("demasiadas cartas"));
        // Una imagen de Scryfall de otro sitio.
        let mut d = deck(1);
        d.cards[0].origin.faces = vec![ImageRef::Scryfall {
            id: "x".into(),
            face: 0,
            url: "https://malo.example/x.jpg".into(),
        }];
        assert_eq!(validate_deck(&d), Err("carta"));
        // Una huella que no lo es.
        let mut d = deck(1);
        d.cards[0].origin.faces = vec![ImageRef::Custom {
            sha256: "../../etc".into(),
            width: 1,
            height: 1,
        }];
        assert_eq!(validate_deck(&d), Err("carta"));
        assert_eq!(validate_deck(&deck(10)), Ok(()));
    }

    #[tokio::test]
    async fn hello_is_capped_and_goes_first() {
        let (mut a, mut b) = tokio::io::duplex(64 * 1024);
        write_to_host(&mut a, &hello()).await.unwrap();
        assert!(matches!(read_hello(&mut b).await, Ok(ToHost::Hello { .. })));
        // Algo que no es un Hola.
        write_to_host(&mut a, &ToHost::Goodbye).await.unwrap();
        assert!(read_hello(&mut b).await.is_err());
        // Un Hola de más de 4 KiB.
        let big_hello = ToHost::Hello {
            protocol: 1,
            app_version: "x".repeat(5_000),
            catalog_version: 1,
            role: RoomRole::Player,
            nickname: String::new(),
            secret: None,
            last_seq: None,
            epoch: 1,
            address: None,
            only_if_active: false,
        };
        write_to_host(&mut a, &big_hello).await.unwrap();
        assert!(matches!(
            read_hello(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
    }

    #[test]
    fn a_big_or_broken_datagram_is_dropped() {
        assert_eq!(datagram_from_bytes(&[b'x'; 1_300]), None);
        assert_eq!(datagram_from_bytes(b"{roto"), None);
    }
}
