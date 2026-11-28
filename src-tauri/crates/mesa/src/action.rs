//! **El catálogo de acciones**: cada cosa que se puede hacer en la mesa,
//! como un dato.
//!
//! - `Intencion` = lo que pide un jugador (`Accion`).
//! - `Evento` = lo ya resuelto por el host (`Cambio`): con el orden del
//!   barajado, el resultado del dado, las cartas que salieron… Es lo que se
//!   guarda en el registro, se manda a los demás y se repite.
//!
//! 🛑 Las variantes nunca se cambian ni se quitan: una variante nueva sube
//! `VERSION_CATALOGO` (un enum de serde no acepta una etiqueta que no
//! conoce; la red y las repeticiones guardadas comparan la versión).
//!
//! | Acción | De dónde sale (Playgroup) |
//! |---|---|
//! | `Mover` (con `Destino` y `ComoMover`) | jugar, «Move to…», exiliar (`capturas/pablo/12–13`), lanzar o poner el comandante (§4) |
//! | `Girar`, `BocaAbajo`, `CambiarCara` | «Tap», «Turn face down», transformar |
//! | `Contador`, `FijarContador`, `MultiplicarContadores` | «Add counter», «Set counter», «+X/+X counters» |
//! | `ContadorClave` | «Keyword counters» |
//! | `Pt`, `MasXMasY` | «Power / Toughness» (§2.2) |
//! | `Etiqueta` | «Add label» |
//! | `PonerBolita`, `MoverBolita`, `QuitarBolita` | «Place marker» (§2.2) |
//! | `Adjuntar` | «Attach to» |
//! | `FaseFuera`, `NoEndereza`, `Resaltar` | «Phase out», «Doesn't untap», «Highlight» |
//! | `PorJugador`, `MirarMano` | hacer algo por otro jugador (que robe, muela, descarte…) y mirar su mano (v2) |
//! | `CopiaFicha`, `DarControl`, `TomarControl` | «Create token copy», «Give to player», quitar el control (Control Magic, Threaten…; v2) |
//! | `HabilidadEnPila` | «Put ability on stack» |
//! | `Flecha`, `QuitarFlechas` | «Attack / Target» (`capturas/pablo/12`, `18`); `QuitarFlecha`, una sola (v7) |
//! | `Robar`, `Moler`, `Manifestar`, `ExiliarDeArriba` | menú de la biblioteca (`capturas/pablo/10–11`) |
//! | `Mirar` + `Ordenar` | «Look at top/bottom», «Scry», «Surveil» |
//! | `RevelarArriba`, `Excavar` + `ResolverExcavacion` | «Reveal», «Cascade», «Discover», «Reveal until» (§3) |
//! | `Buscar`, `DejarDeMirar` | «Tutor», «Fetch land», «View library» (`capturas/pablo/14–15`) |
//! | `DeArribaRevelada`, `Barajar`, `Rueda` | «Play with top revealed», «Shuffle», «Wheel» |
//! | `EnderezarTodo`, `Organizar`, `CrearFicha` | menú del campo (`capturas/pablo/18`) |
//! | `Mulligan`, `QuedarseCon` | `capturas/pablo/02` |
//! | `Vida`, `VidaATodos`, `Drenar`, `Extorsion`, `Veneno`, `DanoComandante` | vida (`capturas/pablo/05`) |
//! | `ContadorJugador`, `Designar`, `DiaNoche` | «Trackers» (`capturas/pablo/06–07`) |
//! | `Lanzamientos`, `SinCosteExtra` | «Cast count» del comandante (§4) |
//! | `RevelarMano`, `RevelarA`, `JugarBocaAbajo`, `Descartar` | mano (§2.3) |
//! | `Eliminar`, `Conceder` | muerte (§6) |
//! | `VidaFantasma`, `DanoComandanteFantasma`, `VerFantasma`, `VenenoFantasma` | «Phantom life» (§6); el veneno, v4 |
//! | `AnadirFantasma`, `QuitarFantasma`, `VidaOtroFantasma`, `DanoComandanteOtroFantasma`, `VenenoOtroFantasma` | más rivales imaginados en solitario (v6) |
//! | `Senal` | señales de prioridad (§7) |
//! | `PasarTurno`, `TurnoExtra`, `Pausar`, `SaltarTurno` | turno (`capturas/pablo/00`, `03`) |
//! | `Reiniciar`, `Deshacer`, `Rehacer` | los hace la sesión (`registro.rs`) |
//! | `TirarDados`, `Moneda`, `DadoPlanar` | azar (`capturas/pablo/01`) |
//! | `Planeswalk`, `PonerEnMarcha`, `AbandonarPlan` | Planechase y Archenemy |
//! | `Resolver`, `ApilarDespues` | panel de la pila, «Stack it» (§8) |
//! | `Amontonar`, `SacarDelMonton`, `CambiarMonton`, `Separar` | montones, «Pile these» (§2.5) |
//! | `Agrupar` | exilio agrupado (§2.6) |
//! | `AlAzarDe`, `TodoAlFondoAlAzar`, `BarajarTodoDentro`, `ExiliarTodo` | cementerio y exilio (§4) |
//! | `IntensidadSparring`, `DecidirSparring` | sparring (Fase D) |
//! | `Chat`, `Aviso` | Fase H; los avisos amigables («¡Buena partida!», «¡Gracias!»…), v5 |
//! | `PonerNota`, `EditarNota`, `QuitarNota` | notas de cada jugador, públicas o privadas, fijas o temporales (v3) |
//! | `Colocar` | soltar varias cartas del campo a la vez, cada una en su sitio: un solo evento y un solo «deshacer» (v4) |
//! | `NotaEnCarta`, `AtarNota` | una nota atada a una carta del campo, y atarla o soltarla (v4) |
//! | `CambiarTapete` | cambiar el tapete propio a media partida: no es del juego y no se deshace (v8) |
//! | `Terminar` | «¿Quién ganó?» (`capturas/pablo/21`) |

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CardId, PlayerId};
use crate::model::{
    ArrowKind, CardOrigin, DayNight, Endpoint, Game, ImageRef, Label, Outcome, Pos, SharedZone,
    Signal, Size, Zone,
};
use crate::sparring::{Decision, Intensity, SparringReaction};

/// Sube con cada variante nueva o cambiada de `Accion` o `Cambio`.
pub const CATALOG_VERSION: u32 = 8;

impl Action {
    /// Lo que se puede hacer por otro jugador (`PorJugador`): lo que afecta a
    /// sus zonas como si lo hiciera él. Lo de cartas concretas no hace falta
    /// (se tocan directamente) y lo del turno no se hace por nadie.
    pub fn done_on_behalf(&self) -> bool {
        matches!(
            self,
            Action::Draw { .. }
                | Action::Mill { .. }
                | Action::Manifest { .. }
                | Action::ExileFromTop { .. }
                | Action::RevealTop { .. }
                | Action::HideTop { .. }
                | Action::PlayWithTopRevealed { .. }
                | Action::Shuffle
                | Action::Wheel { .. }
                | Action::Discard { .. }
                | Action::RevealHand { .. }
                | Action::CreateToken { .. }
                | Action::UntapAll
                | Action::AllToBottomRandom { .. }
                | Action::ShuffleAllIn { .. }
                | Action::ExileAll { .. }
                | Action::RandomFrom { .. }
                | Action::Arrange
        )
    }
}

/// Lo que pide un jugador.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Intent {
    pub actor: PlayerId,
    #[serde(rename = "accion")]
    pub action: Action,
}

/// Quién genera un evento: un jugador o la propia mesa (la reacción del
/// sparring, las ayudas del turno).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", content = "id", rename_all = "camelCase")]
#[ts(export)]
pub enum Actor {
    #[serde(rename = "jugador")]
    Player(PlayerId),
    #[serde(rename = "mesa")]
    Table,
}

impl Actor {
    pub fn player(&self) -> Option<PlayerId> {
        match self {
            Actor::Player(j) => Some(*j),
            Actor::Table => None,
        }
    }
}

/// Un cambio ya resuelto, con su número de orden.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Event {
    #[ts(type = "number")]
    pub seq: u64,
    pub actor: Actor,
    /// La hora del host.
    #[ts(type = "number")]
    pub t_ms: u64,
    #[serde(rename = "cambio")]
    pub change: Change,
}

/// Una tirada de un dado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Roll {
    #[serde(rename = "caras")]
    pub faces: u8,
    #[serde(rename = "valor")]
    pub value: u8,
}

/// La cara del dado planar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlanarFace {
    Planeswalk,
    #[serde(rename = "caos")]
    Chaos,
    #[serde(rename = "nada")]
    Blank,
}

// Son mensajes que se crean, se mandan y se aplican una vez: no vale la
// pena meter en una caja las variantes grandes.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "tipo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum Change {
    /// Una acción del catálogo con lo que haya decidido el host.
    ///
    /// Si la acción necesita azar (barajar, al azar…), el host pone una
    /// semilla nueva en `azar` y `aplicar` saca de ella todo lo que haga
    /// falta, en orden: el mismo evento da lo mismo en cualquier equipo.
    #[serde(rename = "accion")]
    Action {
        #[serde(rename = "accion")]
        action: Action,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "number")]
        #[serde(rename = "azar")]
        random: Option<u64>,
    },
    #[serde(rename = "dados")]
    Dice {
        #[serde(rename = "tiradas")]
        rolls: Vec<Roll>,
        #[serde(rename = "semillaAnimacion")]
        animation_seed: u32,
    },
    /// Cada lanzamiento son las monedas lanzadas a la vez (con pulgares de
    /// Krark, varias y se elige); `true` = cara.
    #[serde(rename = "monedas")]
    Coins {
        #[serde(rename = "lanzamientos")]
        cast_count: Vec<Vec<bool>>,
        #[serde(rename = "hastaPerder")]
        until_lost: bool,
        #[serde(rename = "semillaAnimacion")]
        animation_seed: u32,
    },
    #[serde(rename = "dadoPlanar")]
    PlanarDie {
        #[serde(rename = "cara")]
        face: PlanarFace,
        /// Lo que costó esta tirada (las anteriores del turno).
        #[serde(rename = "coste")]
        cost: u32,
        #[serde(rename = "semillaAnimacion")]
        animation_seed: u32,
    },
    /// Deshacer: la partida entera tal como estaba antes de `deshecho`.
    #[serde(rename = "restaurar")]
    Restore {
        #[ts(type = "number | null")]
        #[serde(rename = "deshecho")]
        undone: Option<u64>,
        #[ts(skip)]
        #[serde(rename = "partida")]
        game: Box<Game>,
    },
    /// La reacción del fantasma (Fase D).
    Sparring {
        #[serde(rename = "reaccion")]
        reaction: SparringReaction,
    },
}

/// A dónde va una carta al moverla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Destination {
    #[serde(rename = "zona")]
    pub zone: DestinationZone,
    /// De quién es la zona. Solo cuenta en el campo (el nuevo
    /// controlador); el resto de zonas son siempre las del dueño.
    #[serde(rename = "jugador")]
    pub player: Option<PlayerId>,
    #[serde(rename = "sitio")]
    pub position: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", content = "zona", rename_all = "camelCase")]
#[ts(export)]
pub enum DestinationZone {
    #[serde(rename = "de")]
    Owned(Zone),
    #[serde(rename = "comun")]
    Common(SharedZone),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", content = "valor", rename_all = "camelCase")]
#[ts(export)]
pub enum Position {
    #[serde(rename = "arriba")]
    Top,
    #[serde(rename = "abajo")]
    Bottom,
    #[serde(rename = "indice")]
    Index(u32),
    /// La N-ésima desde arriba (1 = arriba).
    #[serde(rename = "xDesdeArriba")]
    XFromTop(u32),
    #[serde(rename = "enCampo")]
    OnBattlefield(Pos),
    #[serde(rename = "alAzar")]
    Random,
    #[serde(rename = "barajarDentro")]
    ShuffleIn,
}

/// Cómo sale el comandante del mando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MoveStyle {
    /// Cuenta para el impuesto.
    #[serde(rename = "lanzar")]
    Cast,
    /// No cuenta.
    #[serde(rename = "poner")]
    Put,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ExileMode {
    Normal,
    #[serde(rename = "bocaAbajo")]
    FaceDown,
    /// Boca abajo y sin que la mire ni el que la exilia.
    #[serde(rename = "oculta")]
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Side {
    #[serde(rename = "arriba")]
    Top,
    #[serde(rename = "abajo")]
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PtRow {
    #[serde(rename = "otros")]
    Others,
    #[serde(rename = "hastaFinDeTurno")]
    UntilEndOfTurn,
    #[serde(rename = "fijo")]
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Comparison {
    #[serde(rename = "menor")]
    Less,
    #[serde(rename = "menorOIgual")]
    LessOrEqual,
    #[serde(rename = "igual")]
    Equal,
    #[serde(rename = "mayorOIgual")]
    GreaterOrEqual,
    #[serde(rename = "mayor")]
    Greater,
}

impl Comparison {
    pub fn meets(self, a: u16, b: u16) -> bool {
        match self {
            Comparison::Less => a < b,
            Comparison::LessOrEqual => a <= b,
            Comparison::Equal => a == b,
            Comparison::GreaterOrEqual => a >= b,
            Comparison::Greater => a > b,
        }
    }
}

/// Un filtro de cartas (buscar, excavar, al azar del cementerio).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Filter {
    #[serde(rename = "noTierra")]
    pub non_land: bool,
    /// `Legendary`, `Basic`, `Snow`…
    #[serde(rename = "supertipo")]
    pub supertype: Option<String>,
    /// Tipo o subtipo (`Creature`, `Forest`, `Equipment`…).
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    pub cmc: Option<(Comparison, u8)>,
    /// Alguno de estos colores (`W`, `U`, `B`, `R`, `G`; `C` = incoloro).
    #[serde(rename = "colores")]
    pub colors: Vec<char>,
    /// Que el nombre contenga esto.
    #[serde(rename = "nombre")]
    pub name: Option<String>,
}

impl Filter {
    pub fn meets(&self, o: &CardOrigin) -> bool {
        let i = &o.info;
        if self.non_land && i.is_land {
            return false;
        }
        if let Some(s) = &self.supertype {
            if !i.has_type(s) {
                return false;
            }
        }
        if let Some(t) = &self.kind {
            if !i.has_type(t) {
                return false;
            }
        }
        if let Some((c, n)) = self.cmc {
            if !c.meets(i.cmc(), u16::from(n)) {
                return false;
            }
        }
        if !self.colors.is_empty() {
            let colorless = i.colors.is_empty();
            let ok = self.colors.iter().any(|c| {
                (*c == 'C' && colorless) || i.colors.iter().any(|x| x.eq_ignore_ascii_case(c))
            });
            if !ok {
                return false;
            }
        }
        if let Some(n) = &self.name {
            if !o.name.to_lowercase().contains(&n.to_lowercase()) {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", content = "n", rename_all = "camelCase")]
#[ts(export)]
pub enum DigMode {
    #[serde(rename = "hastaQueCoincida")]
    UntilMatch,
    #[serde(rename = "revelarN")]
    RevealN(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DigRest {
    #[serde(rename = "abajo")]
    Bottom,
    #[serde(rename = "abajoAlAzar")]
    BottomRandom,
    #[serde(rename = "cementerio")]
    Graveyard,
    #[serde(rename = "exilio")]
    Exile,
    /// Se quedan arriba (revelar N sin más).
    #[serde(rename = "arriba")]
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ResolveMode {
    /// Permanentes al campo; instantáneos y conjuros al cementerio;
    /// habilidades, fuera.
    Auto,
    #[serde(rename = "permanente")]
    Permanent,
    #[serde(rename = "hechizo")]
    Spell,
    /// La mitad aventura: al exilio.
    #[serde(rename = "mitadAventura")]
    AdventureHalf,
    /// La mitad omen: se baraja en la biblioteca.
    #[serde(rename = "mitadOmen")]
    OmenHalf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", content = "valor", rename_all = "camelCase")]
#[ts(export)]
pub enum DiscardMode {
    #[serde(rename = "todas")]
    All,
    #[serde(rename = "alAzar")]
    Random(u32),
    #[serde(rename = "elegidas")]
    Chosen(Vec<CardId>),
}

/// De dónde sale una ficha nueva.
// Son mensajes que se crean, se mandan y se aplican una vez: no vale la
// pena meter en una caja las variantes grandes.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "tipo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum TokenSource {
    /// Una de las fichas del deck del actor (por su sitio en la lista).
    #[serde(rename = "delDeck")]
    FromDeck {
        #[serde(rename = "indice")]
        index: u32,
    },
    /// Una carta o ficha de Scryfall que la app ya ha preparado.
    #[serde(rename = "carta")]
    Card {
        #[serde(rename = "origen")]
        origin: CardOrigin,
    },
    #[serde(rename = "libre")]
    Free {
        #[serde(rename = "nombre")]
        name: String,
        #[serde(rename = "fuerza")]
        power: Option<String>,
        #[serde(rename = "resistencia")]
        toughness: Option<String>,
        #[serde(rename = "colores")]
        colors: Vec<char>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Designation {
    #[serde(rename = "monarca")]
    Monarch,
    #[serde(rename = "iniciativa")]
    Initiative,
    #[serde(rename = "bendicion")]
    Blessing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum QuickMessage {
    #[serde(rename = "espera")]
    Wait,
    #[serde(rename = "respondo")]
    Responding,
    Ok,
    #[serde(rename = "paso")]
    Pass,
    #[serde(rename = "tuTurno")]
    YourTurn,
    #[serde(rename = "pienso")]
    LetMeThink,
    // ── Frases amigables (v5): cada pantalla las escribe en su idioma. ──
    #[serde(rename = "holaATodos")]
    HelloEveryone,
    #[serde(rename = "buenaPartida")]
    GoodGame,
    #[serde(rename = "buenaJugada")]
    NicePlay,
    #[serde(rename = "jugadon")]
    GreatPlay,
    #[serde(rename = "quePasada")]
    Awesome,
    #[serde(rename = "gracias")]
    Thanks,
    #[serde(rename = "suerte")]
    GoodLuck,
    #[serde(rename = "animo")]
    CheerUp,
    #[serde(rename = "buenMazo")]
    NiceDeck,
    #[serde(rename = "malaSuerte")]
    BadLuck,
    #[serde(rename = "meHasPillado")]
    YouGotMe,
    #[serde(rename = "perdon")]
    Sorry,
    #[serde(rename = "vuelvoEnseguida")]
    BeRightBack,
    #[serde(rename = "otraMas")]
    OneMore,
}

// Son mensajes que se crean, se mandan y se aplican una vez: no vale la
// pena meter en una caja las variantes grandes.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "que", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Action {
    // ── Mover ──
    #[serde(rename = "mover")]
    Move {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "a")]
        to: Destination,
        #[serde(rename = "como")]
        how: Option<MoveStyle>,
    },
    // ── Carta ──
    #[serde(rename = "girar")]
    Tap {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "girada")]
        tapped: bool,
    },
    #[serde(rename = "bocaAbajo")]
    FaceDown {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "si")]
        value: bool,
    },
    #[serde(rename = "cambiarCara")]
    SwitchFace {
        #[serde(rename = "carta")]
        card: CardId,
    },
    #[serde(rename = "contador")]
    Counter {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "tipo")]
        kind: String,
        delta: i32,
    },
    #[serde(rename = "fijarContador")]
    SetCounter {
        #[serde(rename = "carta")]
        card: CardId,
        #[serde(rename = "tipo")]
        kind: String,
        #[serde(rename = "valor")]
        value: i32,
    },
    #[serde(rename = "multiplicarContadores")]
    MultiplyCounters {
        #[serde(rename = "carta")]
        card: CardId,
        #[serde(rename = "por")]
        by: u8,
    },
    #[serde(rename = "contadorClave")]
    KeywordCounter {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "palabra")]
        keyword: String,
        #[serde(rename = "si")]
        value: bool,
    },
    Pt {
        #[serde(rename = "carta")]
        card: CardId,
        #[serde(rename = "fila")]
        row: PtRow,
        #[serde(rename = "valor")]
        value: Option<(i32, i32)>,
    },
    #[serde(rename = "masXMasY")]
    PlusXPlusY {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        x: i32,
        y: i32,
        #[serde(rename = "fila")]
        row: PtRow,
    },
    #[serde(rename = "etiqueta")]
    Label {
        #[serde(rename = "carta")]
        card: CardId,
        #[serde(rename = "etiqueta")]
        label: Label,
        #[serde(rename = "poner")]
        add: bool,
    },
    #[serde(rename = "ponerBolita")]
    PutMarker {
        #[serde(rename = "campoDe")]
        battlefield_of: PlayerId,
        pos: Pos,
        color: u8,
        #[serde(rename = "tamano")]
        size: Size,
    },
    #[serde(rename = "moverBolita")]
    MoveMarker {
        id: u32,
        pos: Pos,
    },
    #[serde(rename = "quitarBolita")]
    RemoveMarker {
        id: u32,
    },
    #[serde(rename = "adjuntar")]
    Attach {
        #[serde(rename = "carta")]
        card: CardId,
        #[serde(rename = "a")]
        to: Option<CardId>,
    },
    #[serde(rename = "faseFuera")]
    PhaseOut {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "si")]
        value: bool,
    },
    #[serde(rename = "noEndereza")]
    DoesNotUntap {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "si")]
        value: bool,
    },
    #[serde(rename = "resaltar")]
    Highlight {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        color: Option<u8>,
    },
    #[serde(rename = "copiaFicha")]
    TokenCopy {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
    },
    #[serde(rename = "darControl")]
    GiveControl {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "a")]
        to: PlayerId,
    },
    /// Toma el control de permanentes que controla otro (Control Magic,
    /// Threaten, Treachery…), con lo suyo que lleven encima. Con
    /// `hasta_fin_de_turno` vuelven a quien las controlaba al pasar el turno.
    /// Catálogo v2.
    #[serde(rename = "tomarControl")]
    TakeControl {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "hastaFinDeTurno")]
        until_end_of_turn: bool,
    },
    /// Hace algo **por otro jugador**, como si lo hiciera él: que robe, muela,
    /// descarte (al azar o las que se le han visto), baraje, exilie su
    /// cementerio, enseñe su mano, crear una ficha para él… Solo las acciones
    /// de `se_hace_por_otro`. Catálogo v2.
    #[serde(rename = "porJugador")]
    PerPlayer {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "accion")]
        action: Box<Action>,
    },
    /// Mira (o deja de mirar) la mano de otro jugador (Peek, Thoughtseize,
    /// Telepathy): sus cartas las conoce quien mira, y como las ve, las puede
    /// mover (descartar la elegida). Catálogo v2.
    #[serde(rename = "mirarMano")]
    LookAtHand {
        #[serde(rename = "de")]
        from: PlayerId,
        #[serde(rename = "si")]
        value: bool,
    },
    #[serde(rename = "habilidadEnPila")]
    AbilityOnStack {
        #[serde(rename = "carta")]
        card: CardId,
        #[serde(rename = "texto")]
        text: String,
    },
    #[serde(rename = "flecha")]
    Arrow {
        #[serde(rename = "de")]
        from: Endpoint,
        #[serde(rename = "a")]
        to: Endpoint,
        #[serde(rename = "tipo")]
        kind: ArrowKind,
    },
    /// Quita mis flechas (o solo las que salen de `de`).
    #[serde(rename = "quitarFlechas")]
    RemoveArrows {
        #[serde(rename = "de")]
        from: Option<Endpoint>,
    },
    /// Quita una flecha mía concreta (v7): la primera que va de `de` a `a` con ese `tipo`.
    #[serde(rename = "quitarFlecha")]
    RemoveArrow {
        #[serde(rename = "de")]
        from: Endpoint,
        #[serde(rename = "a")]
        to: Endpoint,
        #[serde(rename = "tipo")]
        kind: ArrowKind,
    },
    // ── Biblioteca ──
    #[serde(rename = "robar")]
    Draw {
        n: u32,
    },
    #[serde(rename = "moler")]
    Mill {
        n: u32,
    },
    #[serde(rename = "manifestar")]
    Manifest {
        n: u32,
    },
    #[serde(rename = "exiliarDeArriba")]
    ExileFromTop {
        n: u32,
        #[serde(rename = "modo")]
        mode: ExileMode,
    },
    #[serde(rename = "mirar")]
    Look {
        #[serde(rename = "de")]
        from: PlayerId,
        n: u32,
        #[serde(rename = "desde")]
        from_side: Side,
    },
    /// Después de `Mirar`: lo mirado, a su sitio (arriba en este orden,
    /// abajo, cementerio o exilio).
    #[serde(rename = "ordenar")]
    Reorder {
        #[serde(rename = "de")]
        from: PlayerId,
        #[serde(rename = "arriba")]
        top: Vec<CardId>,
        #[serde(rename = "abajo")]
        bottom: Vec<CardId>,
        #[serde(rename = "cementerio")]
        graveyard: Vec<CardId>,
        #[serde(rename = "exilio")]
        exile: Vec<CardId>,
    },
    #[serde(rename = "revelarArriba")]
    RevealTop {
        n: u32,
    },
    /// Deja de estar revelado lo de arriba de la biblioteca (lo contrario de
    /// `RevelarArriba`): solo lo que estaba visto por todos; lo que alguien
    /// mira por su cuenta no cambia. Catálogo v2.
    #[serde(rename = "ocultarArriba")]
    HideTop {
        n: u32,
    },
    #[serde(rename = "excavar")]
    Dig {
        #[serde(rename = "forma")]
        mode: DigMode,
        #[serde(rename = "filtro")]
        filter: Filter,
        #[serde(rename = "pararTras")]
        stop_after: u8,
    },
    /// Después de `Excavar`: las elegidas a su sitio y el resto, todas juntas.
    #[serde(rename = "resolverExcavacion")]
    ResolveDig {
        #[serde(rename = "elegidas")]
        chosen: Vec<(CardId, Destination)>,
        #[serde(rename = "resto")]
        rest: Vec<CardId>,
        #[serde(rename = "a")]
        to: DigRest,
    },
    /// Enseña al actor la biblioteca (`de`) entera.
    #[serde(rename = "buscar")]
    Search {
        #[serde(rename = "de")]
        from: PlayerId,
    },
    /// Olvida lo mirado de una biblioteca sin barajarla.
    #[serde(rename = "dejarDeMirar")]
    StopLooking {
        #[serde(rename = "de")]
        from: PlayerId,
    },
    #[serde(rename = "deArribaRevelada")]
    PlayWithTopRevealed {
        #[serde(rename = "si")]
        value: bool,
    },
    #[serde(rename = "barajar")]
    Shuffle,
    /// La mano al fondo, barajar y robar las mismas (o `robar`).
    #[serde(rename = "rueda")]
    Wheel {
        #[serde(rename = "robar")]
        draw: Option<u32>,
    },
    // ── Campo entero ──
    #[serde(rename = "enderezarTodo")]
    UntapAll,
    #[serde(rename = "organizar")]
    Arrange,
    #[serde(rename = "crearFicha")]
    CreateToken {
        #[serde(rename = "de")]
        from: TokenSource,
        #[serde(rename = "cantidad")]
        amount: u32,
        /// Como un montón (una sola carta con `cantidad`).
        #[serde(rename = "monton")]
        pile: bool,
        pos: Option<Pos>,
    },
    // ── Mulligan ──
    Mulligan,
    #[serde(rename = "quedarseCon")]
    KeepHand {
        #[serde(rename = "alFondo")]
        to_bottom: Vec<CardId>,
    },
    // ── Jugadores ──
    #[serde(rename = "vida")]
    Life {
        #[serde(rename = "jugador")]
        player: PlayerId,
        delta: i32,
    },
    #[serde(rename = "vidaATodos")]
    LifeToAll {
        delta: i32,
        #[serde(rename = "soloOponentes")]
        opponents_only: bool,
    },
    #[serde(rename = "drenar")]
    Drain {
        n: i32,
    },
    #[serde(rename = "extorsion")]
    Extort {
        n: i32,
    },
    #[serde(rename = "veneno")]
    Poison {
        #[serde(rename = "jugador")]
        player: PlayerId,
        delta: i32,
    },
    #[serde(rename = "danoComandante")]
    CommanderDamage {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "comandante")]
        commander: CardId,
        delta: i32,
    },
    #[serde(rename = "contadorJugador")]
    PlayerCounter {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "tipo")]
        kind: String,
        delta: i32,
    },
    #[serde(rename = "designar")]
    Designate {
        #[serde(rename = "tipo")]
        kind: Designation,
        #[serde(rename = "a")]
        to: Option<PlayerId>,
    },
    #[serde(rename = "diaNoche")]
    DayNight {
        #[serde(rename = "valor")]
        value: Option<DayNight>,
    },
    #[serde(rename = "lanzamientos")]
    CastCount {
        #[serde(rename = "comandante")]
        commander: CardId,
        delta: i32,
    },
    #[serde(rename = "sinCosteExtra")]
    NoExtraCost {
        #[serde(rename = "comandante")]
        commander: CardId,
        #[serde(rename = "si")]
        value: bool,
    },
    #[serde(rename = "revelarMano")]
    RevealHand {
        #[serde(rename = "si")]
        value: bool,
    },
    /// Enseña estas cartas a todos, también a quien solo mira (una carta de la
    /// mano: Duress, Reveal; o que se pide ver). Catálogo v2.
    #[serde(rename = "mostrarATodos")]
    ShowEveryone {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
    },
    /// Vuelve a taparlas: ya no las ve nadie más que quien las ve por su zona.
    /// Catálogo v2.
    #[serde(rename = "dejarDeMostrar")]
    StopShowing {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
    },
    #[serde(rename = "revelarA")]
    RevealTo {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "a")]
        to: Vec<PlayerId>,
    },
    #[serde(rename = "jugarBocaAbajo")]
    PlayFaceDown {
        #[serde(rename = "carta")]
        card: CardId,
        pos: Option<Pos>,
    },
    #[serde(rename = "descartar")]
    Discard {
        #[serde(rename = "modo")]
        mode: DiscardMode,
    },
    #[serde(rename = "eliminar")]
    Eliminate {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "por")]
        by: Option<PlayerId>,
    },
    #[serde(rename = "conceder")]
    Concede,
    #[serde(rename = "vidaFantasma")]
    GhostLife {
        delta: i32,
    },
    #[serde(rename = "danoComandanteFantasma")]
    GhostCommanderDamage {
        #[serde(rename = "comandante")]
        commander: CardId,
        delta: i32,
    },
    #[serde(rename = "verFantasma")]
    ShowGhost {
        #[serde(rename = "si")]
        value: bool,
    },
    /// Catálogo v4.
    #[serde(rename = "venenoFantasma")]
    GhostPoison {
        delta: i32,
    },
    /// Catálogo v6: otro rival imaginado, con la vida inicial de la partida.
    #[serde(rename = "anadirFantasma")]
    AddGhost,
    /// Catálogo v6. `fantasma` es su sitio en `fantasmas_extra`; el primero no se quita.
    #[serde(rename = "quitarFantasma")]
    RemoveGhost {
        #[serde(rename = "fantasma")]
        ghost: u8,
    },
    /// Catálogo v6.
    #[serde(rename = "vidaOtroFantasma")]
    OtherGhostLife {
        #[serde(rename = "fantasma")]
        ghost: u8,
        delta: i32,
    },
    /// Catálogo v6.
    #[serde(rename = "danoComandanteOtroFantasma")]
    OtherGhostCommanderDamage {
        #[serde(rename = "fantasma")]
        ghost: u8,
        #[serde(rename = "comandante")]
        commander: CardId,
        delta: i32,
    },
    /// Catálogo v6.
    #[serde(rename = "venenoOtroFantasma")]
    OtherGhostPoison {
        #[serde(rename = "fantasma")]
        ghost: u8,
        delta: i32,
    },
    #[serde(rename = "senal")]
    Signal {
        #[serde(rename = "senal")]
        signal: Option<Signal>,
    },
    // ── Turno ──
    #[serde(rename = "pasarTurno")]
    PassTurn,
    #[serde(rename = "turnoExtra")]
    ExtraTurn {
        #[serde(rename = "jugador")]
        player: PlayerId,
    },
    #[serde(rename = "pausar")]
    Pause {
        #[serde(rename = "si")]
        value: bool,
    },
    #[serde(rename = "saltarTurno")]
    SkipTurn {
        #[serde(rename = "jugador")]
        player: PlayerId,
    },
    #[serde(rename = "reiniciar")]
    Restart,
    // ── Azar ──
    #[serde(rename = "tirarDados")]
    RollDice {
        /// (caras, cantidad)
        #[serde(rename = "dados")]
        dice: Vec<(u8, u8)>,
    },
    #[serde(rename = "moneda")]
    Coin {
        #[serde(rename = "cuantas")]
        count: u8,
        #[serde(rename = "hastaPerder")]
        until_lost: bool,
        #[serde(rename = "pulgares")]
        thumbs: u8,
    },
    #[serde(rename = "dadoPlanar")]
    PlanarDie,
    // ── Planechase / Archenemy ──
    Planeswalk,
    #[serde(rename = "ponerEnMarcha")]
    SetInMotion,
    #[serde(rename = "abandonarPlan")]
    AbandonScheme {
        #[serde(rename = "carta")]
        card: CardId,
    },
    // ── Pila ──
    #[serde(rename = "resolver")]
    Resolve {
        #[serde(rename = "carta")]
        card: CardId,
        #[serde(rename = "como")]
        how: ResolveMode,
    },
    #[serde(rename = "apilarDespues")]
    StackAfter {
        #[serde(rename = "carta")]
        card: CardId,
    },
    // ── Montones ──
    #[serde(rename = "amontonar")]
    Pile {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
    },
    #[serde(rename = "sacarDelMonton")]
    TakeFromPile {
        #[serde(rename = "monton")]
        pile: CardId,
        n: u32,
    },
    #[serde(rename = "cambiarMonton")]
    SwapPile {
        #[serde(rename = "monton")]
        pile: CardId,
        delta: i32,
    },
    #[serde(rename = "separar")]
    Detach {
        #[serde(rename = "monton")]
        pile: CardId,
    },
    // ── Exilio, cementerio ──
    #[serde(rename = "agrupar")]
    Group {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "bajo")]
        under: Option<CardId>,
    },
    #[serde(rename = "alAzarDe")]
    RandomFrom {
        #[serde(rename = "zona")]
        zone: Zone,
        #[serde(rename = "filtro")]
        filter: Filter,
        #[serde(rename = "a")]
        to: Zone,
    },
    #[serde(rename = "todoAlFondoAlAzar")]
    AllToBottomRandom {
        #[serde(rename = "zona")]
        zone: Zone,
    },
    #[serde(rename = "barajarTodoDentro")]
    ShuffleAllIn {
        #[serde(rename = "zona")]
        zone: Zone,
    },
    #[serde(rename = "exiliarTodo")]
    ExileAll {
        #[serde(rename = "zona")]
        zone: Zone,
    },
    // ── Sparring ──
    #[serde(rename = "intensidadSparring")]
    SparringIntensity {
        #[serde(rename = "intensidad")]
        intensity: Intensity,
    },
    #[serde(rename = "decidirSparring")]
    DecideSparring {
        #[ts(type = "number")]
        #[serde(rename = "reaccion")]
        reaction: u64,
        decision: Decision,
        /// En un sacrificio, la que elige el jugador.
        #[serde(rename = "eleccion")]
        choice: Option<CardId>,
    },
    // ── Comunicación ──
    Chat {
        #[serde(rename = "texto")]
        text: String,
    },
    #[serde(rename = "aviso")]
    QuickNotice {
        #[serde(rename = "tipo")]
        kind: QuickMessage,
    },
    // ── Notas (v3) ──
    /// Apunta una nota del que la pide.
    #[serde(rename = "ponerNota")]
    AddNote {
        #[serde(rename = "texto")]
        text: String,
        #[serde(rename = "temporal")]
        temporary: bool,
        #[serde(rename = "privada")]
        private: bool,
    },
    /// Cambia una nota propia (el texto, si es temporal o si es privada).
    #[serde(rename = "editarNota")]
    EditNote {
        id: u32,
        #[serde(rename = "texto")]
        text: String,
        #[serde(rename = "temporal")]
        temporary: bool,
        #[serde(rename = "privada")]
        private: bool,
    },
    #[serde(rename = "quitarNota")]
    RemoveNote {
        id: u32,
    },
    /// Varias cartas al campo de `jugador` (el del actor si no), cada una en
    /// su punto: lo que se suelta tras arrastrar varias. Como un `Mover` por
    /// carta, pero en un solo evento (llegan juntas y se deshacen juntas). v4.
    #[serde(rename = "colocar")]
    Place {
        #[serde(rename = "cartas")]
        cards: Vec<(CardId, Pos)>,
        #[serde(rename = "jugador")]
        player: Option<PlayerId>,
    },
    /// Como `PonerNota`, ya atada a una carta del campo (catálogo v4).
    #[serde(rename = "notaEnCarta")]
    NoteOnCard {
        #[serde(rename = "texto")]
        text: String,
        #[serde(rename = "temporal")]
        temporary: bool,
        #[serde(rename = "privada")]
        private: bool,
        #[serde(rename = "carta")]
        card: Option<CardId>,
    },
    /// Ata una nota propia a una carta del campo, o la suelta (`None`). v4.
    #[serde(rename = "atarNota")]
    AttachNote {
        id: u32,
        #[serde(rename = "carta")]
        card: Option<CardId>,
    },
    /// Cambia el tapete de quien lo pide (o lo quita con `None`) a media
    /// partida: así lo ven los demás. Solo una imagen propia (catálogo v8).
    #[serde(rename = "cambiarTapete")]
    ChangePlaymat {
        #[serde(rename = "tapete")]
        playmat: Option<ImageRef>,
    },
    // ── Fin ──
    #[serde(rename = "terminar")]
    Finish {
        #[serde(rename = "resultado")]
        outcome: Outcome,
    },
    // ── Deshacer ──
    #[serde(rename = "deshacer")]
    Undo {
        #[ts(type = "number | null")]
        #[serde(rename = "hasta")]
        until: Option<u64>,
    },
    #[serde(rename = "rehacer")]
    Redo,
}

impl Action {
    /// Lo que no cambia la partida ni se deshace (va al registro igual).
    pub fn is_communication(&self) -> bool {
        matches!(self, Action::Chat { .. } | Action::QuickNotice { .. })
    }

    /// Las notas: cambian la partida pero no son parte del juego, así que no
    /// se deshacen ni cuentan como «la última acción» (`registro.rs`).
    pub fn is_note(&self) -> bool {
        matches!(
            self,
            Action::AddNote { .. }
                | Action::EditNote { .. }
                | Action::RemoveNote { .. }
                | Action::NoteOnCard { .. }
                | Action::AttachNote { .. }
        )
    }

    /// Lo que cambia el aspecto de la mesa y no el juego (el tapete): como las
    /// notas, no se deshace ni cuenta como «la última acción».
    pub fn is_cosmetic(&self) -> bool {
        matches!(self, Action::ChangePlaymat { .. })
    }

    /// Lo que deshacer se salta: la comunicación, las notas y el aspecto.
    pub fn outside_game_rules(&self) -> bool {
        self.is_communication() || self.is_note() || self.is_cosmetic()
    }
}
