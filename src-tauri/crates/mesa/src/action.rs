//! **The action catalogue**: each thing that can be done at the table, as a piece of
//! data.
//!
//! - `Intent` = what a player asks for (`Action`).
//! - `Event` = what the host has already resolved (`Change`): with the shuffle order,
//!   the die result, the cards that came out… It is what is stored in the log, sent to
//!   the others and replayed.
//!
//! 🛑 Variants are never changed or removed: a new variant bumps `CATALOG_VERSION` (a
//! serde enum does not accept a tag it does not know; the network and saved replays
//! compare the version).
//!
//! | Action | Where it comes from (Playgroup) |
//! |---|---|
//! | `Move` (with `Destination` and `MoveStyle`) | play, "Move to…", exile (`capturas/pablo/12–13`), cast or place the commander (§4) |
//! | `Tap`, `FaceDown`, `SwitchFace` | "Tap", "Turn face down", transform |
//! | `Counter`, `SetCounter`, `MultiplyCounters` | "Add counter", "Set counter", "+X/+X counters" |
//! | `KeywordCounter` | "Keyword counters" |
//! | `Pt`, `PlusXPlusY` | "Power / Toughness" (§2.2) |
//! | `Label` | "Add label" |
//! | `PutMarker`, `MoveMarker`, `RemoveMarker` | "Place marker" (§2.2) |
//! | `Attach` | "Attach to" |
//! | `PhaseOut`, `DoesNotUntap`, `Highlight` | "Phase out", "Doesn't untap", "Highlight" |
//! | `PerPlayer`, `LookAtHand` | doing something for another player (make them draw, mill, discard…) and looking at their hand (v2) |
//! | `TokenCopy`, `GiveControl`, `TakeControl` | "Create token copy", "Give to player", taking away control (Control Magic, Threaten…; v2) |
//! | `AbilityOnStack` | "Put ability on stack" |
//! | `Arrow`, `RemoveArrows` | "Attack / Target" (`capturas/pablo/12`, `18`); `RemoveArrow`, just one (v7) |
//! | `Draw`, `Mill`, `Manifest`, `ExileFromTop` | library menu (`capturas/pablo/10–11`) |
//! | `Look` + `Reorder` | "Look at top/bottom", "Scry", "Surveil" |
//! | `RevealTop`, `Dig` + `ResolveDig` | "Reveal", "Cascade", "Discover", "Reveal until" (§3) |
//! | `Search`, `StopLooking` | "Tutor", "Fetch land", "View library" (`capturas/pablo/14–15`) |
//! | `PlayWithTopRevealed`, `Shuffle`, `Wheel` | "Play with top revealed", "Shuffle", "Wheel" |
//! | `UntapAll`, `Arrange`, `CreateToken` | battlefield menu (`capturas/pablo/18`) |
//! | `Mulligan`, `KeepHand` | `capturas/pablo/02` |
//! | `Life`, `LifeToAll`, `Drain`, `Extort`, `Poison`, `CommanderDamage` | life (`capturas/pablo/05`) |
//! | `PlayerCounter`, `Designate`, `DayNight` | "Trackers" (`capturas/pablo/06–07`) |
//! | `CastCount`, `NoExtraCost` | the commander's "Cast count" (§4) |
//! | `RevealHand`, `RevealTo`, `PlayFaceDown`, `Discard` | hand (§2.3) |
//! | `Eliminate`, `Concede` | death (§6) |
//! | `GhostLife`, `GhostCommanderDamage`, `ShowGhost`, `GhostPoison` | "Phantom life" (§6); poison, v4 |
//! | `AddGhost`, `RemoveGhost`, `OtherGhostLife`, `OtherGhostCommanderDamage`, `OtherGhostPoison` | more imagined opponents in solo play (v6) |
//! | `Signal` | priority signals (§7) |
//! | `PassTurn`, `ExtraTurn`, `Pause`, `SkipTurn` | turn (`capturas/pablo/00`, `03`) |
//! | `Restart`, `Undo`, `Redo` | done by the session (`log.rs`) |
//! | `RollDice`, `Coin`, `PlanarDie` | randomness (`capturas/pablo/01`) |
//! | `Planeswalk`, `SetInMotion`, `AbandonScheme` | Planechase and Archenemy |
//! | `Resolve`, `StackAfter` | stack panel, "Stack it" (§8) |
//! | `Pile`, `TakeFromPile`, `SwapPile`, `Detach` | piles, "Pile these" (§2.5) |
//! | `Group` | grouped exile (§2.6) |
//! | `RandomFrom`, `AllToBottomRandom`, `ShuffleAllIn`, `ExileAll` | graveyard and exile (§4) |
//! | `SparringIntensity`, `DecideSparring` | sparring (Phase D) |
//! | `Chat`, `QuickNotice` | Phase H; the friendly notices ("Good game!", "Thanks!"…), v5 |
//! | `AddNote`, `EditNote`, `RemoveNote` | each player's notes, public or private, permanent or temporary (v3) |
//! | `Place` | dropping several battlefield cards at once, each in its spot: a single event and a single "undo" (v4) |
//! | `NoteOnCard`, `AttachNote` | a note attached to a battlefield card, and attaching or detaching it (v4) |
//! | `ChangePlaymat` | changing your own playmat mid-game: it is not part of the game and is not undone (v8) |
//! | `Finish` | "Who won?" (`capturas/pablo/21`) |

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CardId, PlayerId};
use crate::model::{
    ArrowKind, CardOrigin, DayNight, Endpoint, Game, ImageRef, Label, Outcome, Pos, SharedZone,
    Signal, Size, Zone,
};
use crate::sparring::{Decision, Intensity, SparringReaction};

/// Bumped with each new or changed variant of `Action` or `Change`.
pub const CATALOG_VERSION: u32 = 8;

impl Action {
    /// What can be done for another player (`PerPlayer`): what affects their zones as if
    /// they did it themselves. Things about specific cards are not needed (they are touched
    /// directly) and turn matters are not done for anyone.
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

/// What a player asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Intent {
    pub actor: PlayerId,
    #[serde(rename = "accion")]
    pub action: Action,
}

/// Who generates an event: a player or the table itself (the sparring reaction, the
/// turn helpers).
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

/// An already resolved change, with its sequence number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Event {
    #[ts(type = "number")]
    pub seq: u64,
    pub actor: Actor,
    /// The host's time.
    #[ts(type = "number")]
    pub t_ms: u64,
    #[serde(rename = "cambio")]
    pub change: Change,
}

/// One roll of a die.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Roll {
    #[serde(rename = "caras")]
    pub faces: u8,
    #[serde(rename = "valor")]
    pub value: u8,
}

/// The face of the planar die.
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

// These are messages that are created, sent and applied once: it is not worth boxing
// the large variants.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "tipo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum Change {
    /// A catalogue action with whatever the host has decided.
    ///
    /// If the action needs randomness (shuffling, at random…), the host puts a new seed in
    /// `random` and `apply` draws from it everything it needs, in order: the same event gives
    /// the same result on any machine.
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
    /// Each flip is the coins flipped at once (with Krark's Thumbs, several and one is
    /// chosen); `true` = heads.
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
        /// What this roll cost (the previous ones this turn).
        #[serde(rename = "coste")]
        cost: u32,
        #[serde(rename = "semillaAnimacion")]
        animation_seed: u32,
    },
    /// Undo: the whole game as it was before `undone`.
    #[serde(rename = "restaurar")]
    Restore {
        #[ts(type = "number | null")]
        #[serde(rename = "deshecho")]
        undone: Option<u64>,
        #[ts(skip)]
        #[serde(rename = "partida")]
        game: Box<Game>,
    },
    /// The ghost's reaction (Phase D).
    Sparring {
        #[serde(rename = "reaccion")]
        reaction: SparringReaction,
    },
}

/// Where a card goes when moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Destination {
    #[serde(rename = "zona")]
    pub zone: DestinationZone,
    /// Whose zone it is. It only matters on the battlefield (the new controller); the other
    /// zones are always the owner's.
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
    /// The Nth from the top (1 = top).
    #[serde(rename = "xDesdeArriba")]
    XFromTop(u32),
    #[serde(rename = "enCampo")]
    OnBattlefield(Pos),
    #[serde(rename = "alAzar")]
    Random,
    #[serde(rename = "barajarDentro")]
    ShuffleIn,
}

/// How the commander leaves the command zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MoveStyle {
    /// Counts towards the tax.
    #[serde(rename = "lanzar")]
    Cast,
    /// Does not count.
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
    /// Face down and without even the one exiling it looking at it.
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

/// A card filter (search, dig, at random from the graveyard).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Filter {
    #[serde(rename = "noTierra")]
    pub non_land: bool,
    /// `Legendary`, `Basic`, `Snow`…
    #[serde(rename = "supertipo")]
    pub supertype: Option<String>,
    /// Type or subtype (`Creature`, `Forest`, `Equipment`…).
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    pub cmc: Option<(Comparison, u8)>,
    /// Any of these colors (`W`, `U`, `B`, `R`, `G`; `C` = colorless).
    #[serde(rename = "colores")]
    pub colors: Vec<char>,
    /// That the name contains this.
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
    /// They stay on top (just reveal N).
    #[serde(rename = "arriba")]
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ResolveMode {
    /// Permanents to the battlefield; instants and sorceries to the graveyard; abilities,
    /// gone.
    Auto,
    #[serde(rename = "permanente")]
    Permanent,
    #[serde(rename = "hechizo")]
    Spell,
    /// The adventure half: to exile.
    #[serde(rename = "mitadAventura")]
    AdventureHalf,
    /// The omen half: shuffled into the library.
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

/// Where a new token comes from.
// These are messages that are created, sent and applied once: it is not worth boxing
// the large variants.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "tipo",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum TokenSource {
    /// One of the tokens of the actor's deck (by its position in the list).
    #[serde(rename = "delDeck")]
    FromDeck {
        #[serde(rename = "indice")]
        index: u32,
    },
    /// A Scryfall card or token that the app has already prepared.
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
    // ── Friendly phrases (v5): each screen writes them in its own language. ──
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

// These are messages that are created, sent and applied once: it is not worth boxing
// the large variants.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "que", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Action {
    // ── Move ──
    #[serde(rename = "mover")]
    Move {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "a")]
        to: Destination,
        #[serde(rename = "como")]
        how: Option<MoveStyle>,
    },
    // ── Card ──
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
    /// Takes control of permanents another player controls (Control Magic, Threaten,
    /// Treachery…), along with whatever of theirs they carry. With `until_end_of_turn`
    /// they go back to whoever controlled them when the turn passes.
    /// Catalogue v2.
    #[serde(rename = "tomarControl")]
    TakeControl {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
        #[serde(rename = "hastaFinDeTurno")]
        until_end_of_turn: bool,
    },
    /// Does something **for another player**, as if they did it: make them draw, mill,
    /// discard (at random or the ones that have been seen), shuffle, exile their graveyard,
    /// show their hand, create a token for them… Only the actions accepted by `done_on_behalf`.
    /// Catalogue v2.
    #[serde(rename = "porJugador")]
    PerPlayer {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "accion")]
        action: Box<Action>,
    },
    /// Looks (or stops looking) at another player's hand (Peek, Thoughtseize, Telepathy):
    /// whoever looks knows their cards, and since they see them, they can move them
    /// (discard the chosen one). Catalogue v2.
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
    /// Removes my arrows (or only the ones starting at `from`).
    #[serde(rename = "quitarFlechas")]
    RemoveArrows {
        #[serde(rename = "de")]
        from: Option<Endpoint>,
    },
    /// Removes one specific arrow of mine (v7): the first one going from `from` to `to` with that `kind`.
    #[serde(rename = "quitarFlecha")]
    RemoveArrow {
        #[serde(rename = "de")]
        from: Endpoint,
        #[serde(rename = "a")]
        to: Endpoint,
        #[serde(rename = "tipo")]
        kind: ArrowKind,
    },
    // ── Library ──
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
    /// After `Look`: what was looked at, to its place (top in this order, bottom,
    /// graveyard or exile).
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
    /// What is on top of the library stops being revealed (the opposite of `RevealTop`):
    /// only what had been seen by everyone; what someone looks at on their own does not
    /// change. Catalogue v2.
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
    /// After `Dig`: the chosen ones to their place and the rest, all together.
    #[serde(rename = "resolverExcavacion")]
    ResolveDig {
        #[serde(rename = "elegidas")]
        chosen: Vec<(CardId, Destination)>,
        #[serde(rename = "resto")]
        rest: Vec<CardId>,
        #[serde(rename = "a")]
        to: DigRest,
    },
    /// Shows the actor the whole library (`from`).
    #[serde(rename = "buscar")]
    Search {
        #[serde(rename = "de")]
        from: PlayerId,
    },
    /// Forgets what was looked at in a library without shuffling it.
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
    /// The hand to the bottom, shuffle and draw as many (or `draw`).
    #[serde(rename = "rueda")]
    Wheel {
        #[serde(rename = "robar")]
        draw: Option<u32>,
    },
    // ── Whole battlefield ──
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
        /// As a pile (a single card with `amount`).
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
    // ── Players ──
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
    /// Shows these cards to everyone, including those only watching (a card from the hand:
    /// Duress, Reveal; or because someone asks to see it). Catalogue v2.
    #[serde(rename = "mostrarATodos")]
    ShowEveryone {
        #[serde(rename = "cartas")]
        cards: Vec<CardId>,
    },
    /// Covers them again: no one sees them anymore other than those who see them because of
    /// their zone. Catalogue v2.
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
    /// Catalogue v4.
    #[serde(rename = "venenoFantasma")]
    GhostPoison {
        delta: i32,
    },
    /// Catalogue v6: another imagined opponent, with the game's starting life.
    #[serde(rename = "anadirFantasma")]
    AddGhost,
    /// Catalogue v6. `ghost` is its position in `extra_ghosts`; the first one is not removed.
    #[serde(rename = "quitarFantasma")]
    RemoveGhost {
        #[serde(rename = "fantasma")]
        ghost: u8,
    },
    /// Catalogue v6.
    #[serde(rename = "vidaOtroFantasma")]
    OtherGhostLife {
        #[serde(rename = "fantasma")]
        ghost: u8,
        delta: i32,
    },
    /// Catalogue v6.
    #[serde(rename = "danoComandanteOtroFantasma")]
    OtherGhostCommanderDamage {
        #[serde(rename = "fantasma")]
        ghost: u8,
        #[serde(rename = "comandante")]
        commander: CardId,
        delta: i32,
    },
    /// Catalogue v6.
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
    // ── Turn ──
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
    // ── Randomness ──
    #[serde(rename = "tirarDados")]
    RollDice {
        /// (faces, count)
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
    // ── Stack ──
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
    // ── Piles ──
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
    // ── Exile, graveyard ──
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
        /// In a sacrifice, the one the player chooses.
        #[serde(rename = "eleccion")]
        choice: Option<CardId>,
    },
    // ── Communication ──
    Chat {
        #[serde(rename = "texto")]
        text: String,
    },
    #[serde(rename = "aviso")]
    QuickNotice {
        #[serde(rename = "tipo")]
        kind: QuickMessage,
    },
    // ── Notes (v3) ──
    /// Writes down a note by whoever asks.
    #[serde(rename = "ponerNota")]
    AddNote {
        #[serde(rename = "texto")]
        text: String,
        #[serde(rename = "temporal")]
        temporary: bool,
        #[serde(rename = "privada")]
        private: bool,
    },
    /// Changes one of your own notes (the text, whether it is temporary or private).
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
    /// Several cards to the battlefield of `player` (the actor's otherwise), each at its
    /// point: what is dropped after dragging several. Like one `Move` per card, but in a
    /// single event (they arrive together and are undone together). v4.
    #[serde(rename = "colocar")]
    Place {
        #[serde(rename = "cartas")]
        cards: Vec<(CardId, Pos)>,
        #[serde(rename = "jugador")]
        player: Option<PlayerId>,
    },
    /// Like `AddNote`, already attached to a battlefield card (catalogue v4).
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
    /// Attaches one of your own notes to a battlefield card, or detaches it (`None`). v4.
    #[serde(rename = "atarNota")]
    AttachNote {
        id: u32,
        #[serde(rename = "carta")]
        card: Option<CardId>,
    },
    /// Changes the playmat of whoever asks (or removes it with `None`) mid-game: that way
    /// the others see it. Only an own image (catalogue v8).
    #[serde(rename = "cambiarTapete")]
    ChangePlaymat {
        #[serde(rename = "tapete")]
        playmat: Option<ImageRef>,
    },
    // ── End ──
    #[serde(rename = "terminar")]
    Finish {
        #[serde(rename = "resultado")]
        outcome: Outcome,
    },
    // ── Undo ──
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
    /// What does not change the game and is not undone (it goes into the log all the same).
    pub fn is_communication(&self) -> bool {
        matches!(self, Action::Chat { .. } | Action::QuickNotice { .. })
    }

    /// Notes: they change the game but are not part of play, so they are not undone and do
    /// not count as "the last action" (`log.rs`).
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

    /// What changes the look of the table and not the game (the playmat): like notes, it is
    /// not undone and does not count as "the last action".
    pub fn is_cosmetic(&self) -> bool {
        matches!(self, Action::ChangePlaymat { .. })
    }

    /// What undo skips over: communication, notes and looks.
    pub fn outside_game_rules(&self) -> bool {
        self.is_communication() || self.is_note() || self.is_cosmetic()
    }
}
