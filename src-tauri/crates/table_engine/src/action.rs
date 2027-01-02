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
//! | `SetStep` | the active player moves the step indicator, only in games with `Variants.steps` (v10) |
//! | `Reminder` | a private reminder attached to a battlefield card, with the moment it goes off (v10) |
//! | `Proliferate` | +1 to every kind of counter that the chosen cards and players already have (v10) |
//! | `Loyalty` | a loyalty ability of a planeswalker, with what it does (v19) |
//! | `PileLands` | "Pile lands by colour": the battlefield lands, piled by the mana they make (v11) |
//! | `ControlTurn` | controlling another player's next turn (Mindslaver, Emrakul), or ending it (v11) |
//! | `ResolveCombat` | the defender confirms a combat of the combat assistance (v12; blocking is `ArrowKind::Block`) |
//! | `CombatEffect` | an effect on combat marked on a player: a Fog, Falter… (v12) |
//! | `Link`, `LinkTargets`, `LinkPause`, `Unlink` | what a card gives to others while it is there (v13); `LinkEdit` changes it (v19) |
//! | `HoldCards`, `ReleaseHold` | what a card exiles or steals while it is there (v13) |
//! | `SetPt` | a row of the "Power / Toughness" dialog on several cards at once (v14) |
//! | `AttackFromPile` | attacking with a pile split between several targets (v15) |
//! | (`dealt_damage` in `Change::Action`) | what was diving has dealt its combat damage (v16) |
//! | `Pair`, `Unpair` | two creatures paired with each other (Soulbond) (v17) |
//! | `GhostBlocks`, `GhostMana` | a ghost that fights blocks what attacks it; its lands and rocks by hand (v18) |
//! | `Finish` | "Who won?" (`capturas/pablo/21`) |

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::combat::CombatOutcome;
use crate::ghosts::GhostsDo;
use crate::ids::{CardId, PlayerId};
use crate::linked::{HoldKind, Lasts, NewEffect};
use crate::model::{
    ArrowKind, CardOrigin, DayNight, Endpoint, Game, ImageRef, Label, Outcome, Pos, ReminderMoment,
    SharedZone, Signal, Size, TableStep, TurnControlMode, Zone,
};
use crate::sparring::{Decision, Intensity, SparringReaction};

/// Bumped with each new or changed variant of `Action` or `Change`.
/// 9: the same catalogue as 8 under English names (4.1.2). Events written by earlier
/// versions are still read through aliases (`tests/catalogo/v1.json` to `v8.json`).
/// 10: `SetStep` (the step indicator of the optional phases), `Reminder` (a private reminder on
/// a card with its moment) and `Proliferate` (+1 to each kind of counter already there).
/// 11: `PileLands` (the lands, piled by the colours of mana they make) and `ControlTurn`
/// (controlling another player's turn: Mindslaver, Emrakul, the Promised End).
/// 12: the combat assistance: `ArrowKind::Block` (who blocks whom), `ResolveCombat` (the
/// defender confirms a combat) and `CombatEffect` (a Fog, Falter… marked on a player).
/// 13: the linked effects: `Link`, `LinkTargets`, `LinkPause`, `Unlink`, `HoldCards` and
/// `ReleaseHold`.
/// 14: `SetPt` (a row of the power and toughness of several cards, as one event).
/// 15: `AttackFromPile` (a pile that attacks several targets, as one event).
/// 16: `Lasts::CombatDamage` and `Change::Action::dealt_damage` (diving: what lasts until a
/// creature deals combat damage while attacking).
/// 17: the paired creatures (Soulbond): `Pair`, `Unpair` and `Targets::Pair`.
/// 18: the ghosts that fight (`ghosts`): `GhostBlocks`, `GhostMana` and `Change::Action::ghosts`.
/// 19: the loyalty abilities (`loyalty`): `Loyalty`; and `CardFilter` by toughness, or by either
/// of the two (`power_or_toughness`); `LinkEdit` (changing an effect in force).
/// 20: a pause stops the clock of the turn (`Pause::clock`), the creatures that die when a ghost
/// attacks another (`GhostClash::dead`) and «empower Jace» (`OfferDoes::Empower`,
/// `LoyaltyStep::Empower`).
/// 21: what is piled keeps what it has (`as_they_are` in `Pile`, `TakeFromPile` and `Detach`).
pub const CATALOG_VERSION: u32 = 21;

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
                | Action::PileLands
        )
    }

    /// What can also be done for a ghost that fights (`PerPlayer` with its seat): the token that
    /// the text of a spell gives to its controller. Catalogue v19.
    pub fn done_for_a_ghost(&self) -> bool {
        matches!(self, Action::CreateToken { from, .. }
            if !matches!(from, TokenSource::FromDeck { .. }))
    }
}

/// What a player asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Intent {
    pub actor: PlayerId,
    #[serde(alias = "accion")]
    pub action: Action,
}

/// Who generates an event: a player or the table itself (the sparring reaction, the
/// turn helpers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    content = "id",
    rename_all = "camelCase"
)]
#[ts(export)]
pub enum Actor {
    #[serde(alias = "jugador")]
    Player(PlayerId),
    #[serde(alias = "mesa")]
    Table,
}
crate::legacy_tags!(Actor, [("tipo", "type")]);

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
    #[serde(alias = "cambio")]
    pub change: Change,
}

/// One roll of a die.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Roll {
    #[serde(alias = "caras")]
    pub faces: u8,
    #[serde(alias = "valor")]
    pub value: u8,
}

/// The face of the planar die.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlanarFace {
    Planeswalk,
    #[serde(alias = "caos")]
    Chaos,
    #[serde(alias = "nada")]
    Blank,
}

// These are messages that are created, sent and applied once: it is not worth boxing
// the large variants.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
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
    #[serde(alias = "accion")]
    Action {
        #[serde(alias = "accion")]
        action: Action,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "number")]
        #[serde(alias = "azar")]
        random: Option<u64>,
        /// The attackers whose combat ends with this event having dealt their combat damage, of
        /// those with something that lasts until then (`Trait::Diving`, `Lasts::CombatDamage`).
        /// 🛑 `resolve` works it out and `apply` only believes it: improving the account of a
        /// combat must not change games already played.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<CardId>>", optional)]
        dealt_damage: Vec<CardId>,
        /// What the ghosts that fight do with it: their turn when the player passes theirs, their
        /// blocks when asked for. 🛑 Like `dealt_damage`, `resolve` decides it and `apply` only
        /// obeys. Catalogue 18.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        ghosts: Option<Box<GhostsDo>>,
    },
    #[serde(alias = "dados")]
    Dice {
        #[serde(alias = "tiradas")]
        rolls: Vec<Roll>,
        #[serde(alias = "semillaAnimacion")]
        animation_seed: u32,
    },
    /// Each flip is the coins flipped at once (with Krark's Thumbs, several and one is
    /// chosen); `true` = heads.
    #[serde(alias = "monedas")]
    Coins {
        /// One list per series of coins.
        #[serde(alias = "lanzamientos")]
        coin_flips: Vec<Vec<bool>>,
        #[serde(alias = "hastaPerder")]
        until_lost: bool,
        #[serde(alias = "semillaAnimacion")]
        animation_seed: u32,
    },
    #[serde(alias = "dadoPlanar")]
    PlanarDie {
        #[serde(alias = "cara")]
        face: PlanarFace,
        /// What this roll cost (the previous ones this turn).
        #[serde(alias = "coste")]
        cost: u32,
        #[serde(alias = "semillaAnimacion")]
        animation_seed: u32,
    },
    /// Undo: the whole game as it was before `undone`.
    #[serde(alias = "restaurar")]
    Restore {
        #[ts(type = "number | null")]
        #[serde(alias = "deshecho")]
        undone: Option<u64>,
        #[ts(skip)]
        #[serde(alias = "partida")]
        game: Box<Game>,
    },
    /// The ghost's reaction (Phase D).
    Sparring {
        #[serde(alias = "reaccion")]
        reaction: SparringReaction,
    },
}
crate::legacy_tags!(Change, [("tipo", "type")]);

/// Where a card goes when moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Destination {
    #[serde(alias = "zona")]
    pub zone: DestinationZone,
    /// Whose zone it is. It only matters on the battlefield (the new controller); the other
    /// zones are always the owner's.
    #[serde(alias = "jugador")]
    pub player: Option<PlayerId>,
    #[serde(alias = "sitio")]
    pub position: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    content = "zone",
    rename_all = "camelCase"
)]
#[ts(export)]
pub enum DestinationZone {
    #[serde(alias = "de")]
    Owned(Zone),
    #[serde(alias = "comun")]
    Common(SharedZone),
}
crate::legacy_tags!(DestinationZone, [("tipo", "type"), ("zona", "zone")]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    content = "value",
    rename_all = "camelCase"
)]
#[ts(export)]
pub enum Position {
    #[serde(alias = "arriba")]
    Top,
    #[serde(alias = "abajo")]
    Bottom,
    #[serde(alias = "indice")]
    Index(u32),
    /// The Nth from the top (1 = top).
    #[serde(alias = "xDesdeArriba")]
    XFromTop(u32),
    #[serde(alias = "enCampo")]
    OnBattlefield(Pos),
    #[serde(alias = "alAzar")]
    Random,
    #[serde(alias = "barajarDentro")]
    ShuffleIn,
}
crate::legacy_tags!(Position, [("tipo", "type"), ("valor", "value")]);

/// How the commander leaves the command zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MoveStyle {
    /// Counts towards the tax.
    #[serde(alias = "lanzar")]
    Cast,
    /// Does not count.
    #[serde(alias = "poner")]
    Put,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ExileMode {
    Normal,
    #[serde(alias = "bocaAbajo")]
    FaceDown,
    /// Face down and without even the one exiling it looking at it.
    #[serde(alias = "oculta")]
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Side {
    #[serde(alias = "arriba")]
    Top,
    #[serde(alias = "abajo")]
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PtRow {
    #[serde(alias = "otros")]
    Others,
    #[serde(alias = "hastaFinDeTurno")]
    UntilEndOfTurn,
    #[serde(alias = "fijo")]
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Comparison {
    #[serde(alias = "menor")]
    Less,
    #[serde(alias = "menorOIgual")]
    LessOrEqual,
    #[serde(alias = "igual")]
    Equal,
    #[serde(alias = "mayorOIgual")]
    GreaterOrEqual,
    #[serde(alias = "mayor")]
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
    #[serde(alias = "noTierra")]
    pub non_land: bool,
    /// `Legendary`, `Basic`, `Snow`…
    #[serde(alias = "supertipo")]
    pub supertype: Option<String>,
    /// Type or subtype (`Creature`, `Forest`, `Equipment`…).
    #[serde(alias = "tipo")]
    pub kind: Option<String>,
    pub cmc: Option<(Comparison, u8)>,
    /// Any of these colors (`W`, `U`, `B`, `R`, `G`; `C` = colorless).
    #[serde(alias = "colores")]
    pub colors: Vec<char>,
    /// That the name contains this.
    #[serde(alias = "nombre")]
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
#[serde(remote = "Self", tag = "type", content = "n", rename_all = "camelCase")]
#[ts(export)]
pub enum DigMode {
    #[serde(alias = "hastaQueCoincida")]
    UntilMatch,
    #[serde(alias = "revelarN")]
    RevealN(u8),
}
crate::legacy_tags!(DigMode, [("tipo", "type")]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DigRest {
    #[serde(alias = "abajo")]
    Bottom,
    #[serde(alias = "abajoAlAzar")]
    BottomRandom,
    #[serde(alias = "cementerio")]
    Graveyard,
    #[serde(alias = "exilio")]
    Exile,
    /// They stay on top (just reveal N).
    #[serde(alias = "arriba")]
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ResolveMode {
    /// Permanents to the battlefield; instants and sorceries to the graveyard; abilities,
    /// gone.
    Auto,
    #[serde(alias = "permanente")]
    Permanent,
    #[serde(alias = "hechizo")]
    Spell,
    /// The adventure half: to exile.
    #[serde(alias = "mitadAventura")]
    AdventureHalf,
    /// The omen half: shuffled into the library.
    #[serde(alias = "mitadOmen")]
    OmenHalf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    content = "value",
    rename_all = "camelCase"
)]
#[ts(export)]
pub enum DiscardMode {
    #[serde(alias = "todas")]
    All,
    #[serde(alias = "alAzar")]
    Random(u32),
    #[serde(alias = "elegidas")]
    Chosen(Vec<CardId>),
}
crate::legacy_tags!(DiscardMode, [("tipo", "type"), ("valor", "value")]);

/// Where a new token comes from.
// These are messages that are created, sent and applied once: it is not worth boxing
// the large variants.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum TokenSource {
    /// One of the tokens of the actor's deck (by its position in the list).
    #[serde(alias = "delDeck")]
    FromDeck {
        #[serde(alias = "indice")]
        index: u32,
    },
    /// A Scryfall card or token that the app has already prepared.
    #[serde(alias = "carta")]
    Card {
        #[serde(alias = "origen")]
        origin: CardOrigin,
    },
    #[serde(alias = "libre")]
    Free {
        #[serde(alias = "nombre")]
        name: String,
        #[serde(alias = "fuerza")]
        power: Option<String>,
        #[serde(alias = "resistencia")]
        toughness: Option<String>,
        #[serde(alias = "colores")]
        colors: Vec<char>,
    },
}
crate::legacy_tags!(TokenSource, [("tipo", "type")]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Designation {
    #[serde(alias = "monarca")]
    Monarch,
    #[serde(alias = "iniciativa")]
    Initiative,
    #[serde(alias = "bendicion")]
    Blessing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum QuickMessage {
    #[serde(alias = "espera")]
    Wait,
    #[serde(alias = "respondo")]
    Responding,
    Ok,
    #[serde(alias = "paso")]
    Pass,
    #[serde(alias = "tuTurno")]
    YourTurn,
    #[serde(alias = "pienso")]
    LetMeThink,
    // ── Friendly phrases (v5): each screen writes them in its own language. ──
    #[serde(alias = "holaATodos")]
    HelloEveryone,
    #[serde(alias = "buenaPartida")]
    GoodGame,
    #[serde(alias = "buenaJugada")]
    NicePlay,
    #[serde(alias = "jugadon")]
    GreatPlay,
    #[serde(alias = "quePasada")]
    Awesome,
    #[serde(alias = "gracias")]
    Thanks,
    #[serde(alias = "suerte")]
    GoodLuck,
    #[serde(alias = "animo")]
    CheerUp,
    #[serde(alias = "buenMazo")]
    NiceDeck,
    #[serde(alias = "malaSuerte")]
    BadLuck,
    #[serde(alias = "meHasPillado")]
    YouGotMe,
    #[serde(alias = "perdon")]
    Sorry,
    #[serde(alias = "vuelvoEnseguida")]
    BeRightBack,
    #[serde(alias = "otraMas")]
    OneMore,
}

// These are messages that are created, sent and applied once: it is not worth boxing
// the large variants.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum Action {
    // ── Move ──
    #[serde(alias = "mover")]
    Move {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "a")]
        to: Destination,
        #[serde(alias = "como")]
        how: Option<MoveStyle>,
    },
    // ── Card ──
    #[serde(alias = "girar")]
    Tap {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "girada")]
        tapped: bool,
    },
    #[serde(alias = "bocaAbajo")]
    FaceDown {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "si")]
        value: bool,
    },
    #[serde(alias = "cambiarCara")]
    SwitchFace {
        #[serde(alias = "carta")]
        card: CardId,
    },
    #[serde(alias = "contador")]
    Counter {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "tipo")]
        kind: String,
        delta: i32,
    },
    #[serde(alias = "fijarContador")]
    SetCounter {
        #[serde(alias = "carta")]
        card: CardId,
        #[serde(alias = "tipo")]
        kind: String,
        #[serde(alias = "valor")]
        value: i32,
    },
    #[serde(alias = "multiplicarContadores")]
    MultiplyCounters {
        #[serde(alias = "carta")]
        card: CardId,
        #[serde(alias = "por")]
        by: u8,
    },
    #[serde(alias = "contadorClave")]
    KeywordCounter {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "palabra")]
        keyword: String,
        #[serde(alias = "si")]
        value: bool,
    },
    Pt {
        #[serde(alias = "carta")]
        card: CardId,
        #[serde(alias = "fila")]
        row: PtRow,
        #[serde(alias = "valor")]
        value: Option<(i32, i32)>,
    },
    #[serde(alias = "masXMasY")]
    PlusXPlusY {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        x: i32,
        y: i32,
        #[serde(alias = "fila")]
        row: PtRow,
    },
    #[serde(alias = "etiqueta")]
    Label {
        #[serde(alias = "carta")]
        card: CardId,
        #[serde(alias = "etiqueta")]
        label: Label,
        #[serde(alias = "poner")]
        add: bool,
    },
    #[serde(alias = "ponerBolita")]
    PutMarker {
        #[serde(alias = "campoDe")]
        battlefield_of: PlayerId,
        pos: Pos,
        color: u8,
        #[serde(alias = "tamano")]
        size: Size,
    },
    #[serde(alias = "moverBolita")]
    MoveMarker {
        id: u32,
        pos: Pos,
    },
    #[serde(alias = "quitarBolita")]
    RemoveMarker {
        id: u32,
    },
    #[serde(alias = "adjuntar")]
    Attach {
        #[serde(alias = "carta")]
        card: CardId,
        #[serde(alias = "a")]
        to: Option<CardId>,
    },
    #[serde(alias = "faseFuera")]
    PhaseOut {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "si")]
        value: bool,
    },
    #[serde(alias = "noEndereza")]
    DoesNotUntap {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "si")]
        value: bool,
    },
    #[serde(alias = "resaltar")]
    Highlight {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        color: Option<u8>,
    },
    #[serde(alias = "copiaFicha")]
    TokenCopy {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
    },
    #[serde(alias = "darControl")]
    GiveControl {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "a")]
        to: PlayerId,
    },
    /// Takes control of permanents another player controls (Control Magic, Threaten,
    /// Treachery…), along with whatever of theirs they carry. With `until_end_of_turn`
    /// they go back to whoever controlled them when the turn passes.
    /// Catalogue v2.
    #[serde(alias = "tomarControl")]
    TakeControl {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "hastaFinDeTurno")]
        until_end_of_turn: bool,
    },
    /// Does something **for another player**, as if they did it: make them draw, mill,
    /// discard (at random or the ones that have been seen), shuffle, exile their graveyard,
    /// show their hand, create a token for them… Only the actions accepted by `done_on_behalf`.
    /// Catalogue v2.
    #[serde(alias = "porJugador")]
    PerPlayer {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "accion")]
        action: Box<Action>,
    },
    /// Looks (or stops looking) at another player's hand (Peek, Thoughtseize, Telepathy):
    /// whoever looks knows their cards, and since they see them, they can move them
    /// (discard the chosen one). Catalogue v2.
    #[serde(alias = "mirarMano")]
    LookAtHand {
        #[serde(alias = "de")]
        from: PlayerId,
        #[serde(alias = "si")]
        value: bool,
    },
    #[serde(alias = "habilidadEnPila")]
    AbilityOnStack {
        #[serde(alias = "carta")]
        card: CardId,
        #[serde(alias = "texto")]
        text: String,
    },
    #[serde(alias = "flecha")]
    Arrow {
        #[serde(alias = "de")]
        from: Endpoint,
        #[serde(alias = "a")]
        to: Endpoint,
        #[serde(alias = "tipo")]
        kind: ArrowKind,
    },
    /// Removes my arrows (or only the ones starting at `from`).
    #[serde(alias = "quitarFlechas")]
    RemoveArrows {
        #[serde(alias = "de")]
        from: Option<Endpoint>,
    },
    /// Removes one specific arrow of mine (v7): the first one going from `from` to `to` with that `kind`.
    #[serde(alias = "quitarFlecha")]
    RemoveArrow {
        #[serde(alias = "de")]
        from: Endpoint,
        #[serde(alias = "a")]
        to: Endpoint,
        #[serde(alias = "tipo")]
        kind: ArrowKind,
    },
    // ── Library ──
    #[serde(alias = "robar")]
    Draw {
        n: u32,
    },
    #[serde(alias = "moler")]
    Mill {
        n: u32,
    },
    #[serde(alias = "manifestar")]
    Manifest {
        n: u32,
    },
    #[serde(alias = "exiliarDeArriba")]
    ExileFromTop {
        n: u32,
        #[serde(alias = "modo")]
        mode: ExileMode,
    },
    #[serde(alias = "mirar")]
    Look {
        #[serde(alias = "de")]
        from: PlayerId,
        n: u32,
        #[serde(alias = "desde")]
        from_side: Side,
    },
    /// After `Look`: what was looked at, to its place (top in this order, bottom,
    /// graveyard or exile).
    #[serde(alias = "ordenar")]
    Reorder {
        #[serde(alias = "de")]
        from: PlayerId,
        #[serde(alias = "arriba")]
        top: Vec<CardId>,
        #[serde(alias = "abajo")]
        bottom: Vec<CardId>,
        #[serde(alias = "cementerio")]
        graveyard: Vec<CardId>,
        #[serde(alias = "exilio")]
        exile: Vec<CardId>,
    },
    #[serde(alias = "revelarArriba")]
    RevealTop {
        n: u32,
    },
    /// What is on top of the library stops being revealed (the opposite of `RevealTop`):
    /// only what had been seen by everyone; what someone looks at on their own does not
    /// change. Catalogue v2.
    #[serde(alias = "ocultarArriba")]
    HideTop {
        n: u32,
    },
    #[serde(alias = "excavar")]
    Dig {
        #[serde(alias = "forma")]
        mode: DigMode,
        #[serde(alias = "filtro")]
        filter: Filter,
        #[serde(alias = "pararTras")]
        stop_after: u8,
    },
    /// After `Dig`: the chosen ones to their place and the rest, all together.
    #[serde(alias = "resolverExcavacion")]
    ResolveDig {
        #[serde(alias = "elegidas")]
        chosen: Vec<(CardId, Destination)>,
        #[serde(alias = "resto")]
        rest: Vec<CardId>,
        #[serde(alias = "a")]
        to: DigRest,
    },
    /// Shows the actor the whole library (`from`).
    #[serde(alias = "buscar")]
    Search {
        #[serde(alias = "de")]
        from: PlayerId,
    },
    /// Forgets what was looked at in a library without shuffling it.
    #[serde(alias = "dejarDeMirar")]
    StopLooking {
        #[serde(alias = "de")]
        from: PlayerId,
    },
    #[serde(alias = "deArribaRevelada")]
    PlayWithTopRevealed {
        #[serde(alias = "si")]
        value: bool,
    },
    #[serde(alias = "barajar")]
    Shuffle,
    /// The hand to the bottom, shuffle and draw as many (or `draw`).
    #[serde(alias = "rueda")]
    Wheel {
        #[serde(alias = "robar")]
        draw: Option<u32>,
    },
    // ── Whole battlefield ──
    #[serde(alias = "enderezarTodo")]
    UntapAll,
    #[serde(alias = "organizar")]
    Arrange,
    #[serde(alias = "crearFicha")]
    CreateToken {
        #[serde(alias = "de")]
        from: TokenSource,
        #[serde(alias = "cantidad")]
        amount: u32,
        /// As a pile (a single card with `amount`).
        #[serde(alias = "monton")]
        pile: bool,
        pos: Option<Pos>,
    },
    // ── Mulligan ──
    Mulligan,
    #[serde(alias = "quedarseCon")]
    KeepHand {
        #[serde(alias = "alFondo")]
        to_bottom: Vec<CardId>,
    },
    // ── Players ──
    #[serde(alias = "vida")]
    Life {
        #[serde(alias = "jugador")]
        player: PlayerId,
        delta: i32,
    },
    #[serde(alias = "vidaATodos")]
    LifeToAll {
        delta: i32,
        #[serde(alias = "soloOponentes")]
        opponents_only: bool,
    },
    #[serde(alias = "drenar")]
    Drain {
        n: i32,
    },
    #[serde(alias = "extorsion")]
    Extort {
        n: i32,
    },
    #[serde(alias = "veneno")]
    Poison {
        #[serde(alias = "jugador")]
        player: PlayerId,
        delta: i32,
    },
    #[serde(alias = "danoComandante")]
    CommanderDamage {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "comandante")]
        commander: CardId,
        delta: i32,
    },
    #[serde(alias = "contadorJugador")]
    PlayerCounter {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "tipo")]
        kind: String,
        delta: i32,
    },
    #[serde(alias = "designar")]
    Designate {
        #[serde(alias = "tipo")]
        kind: Designation,
        #[serde(alias = "a")]
        to: Option<PlayerId>,
    },
    #[serde(alias = "diaNoche")]
    DayNight {
        #[serde(alias = "valor")]
        value: Option<DayNight>,
    },
    /// With the shared tax (`Game::shares_tax`), it changes the count of all their commanders.
    #[serde(alias = "lanzamientos")]
    CastCount {
        #[serde(alias = "comandante")]
        commander: CardId,
        delta: i32,
    },
    #[serde(alias = "sinCosteExtra")]
    NoExtraCost {
        #[serde(alias = "comandante")]
        commander: CardId,
        #[serde(alias = "si")]
        value: bool,
    },
    #[serde(alias = "revelarMano")]
    RevealHand {
        #[serde(alias = "si")]
        value: bool,
    },
    /// Shows these cards to everyone, including those only watching (a card from the hand:
    /// Duress, Reveal; or because someone asks to see it). Catalogue v2.
    #[serde(alias = "mostrarATodos")]
    ShowEveryone {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
    },
    /// Covers them again: no one sees them anymore other than those who see them because of
    /// their zone. Catalogue v2.
    #[serde(alias = "dejarDeMostrar")]
    StopShowing {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
    },
    #[serde(alias = "revelarA")]
    RevealTo {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "a")]
        to: Vec<PlayerId>,
    },
    #[serde(alias = "jugarBocaAbajo")]
    PlayFaceDown {
        #[serde(alias = "carta")]
        card: CardId,
        pos: Option<Pos>,
    },
    #[serde(alias = "descartar")]
    Discard {
        #[serde(alias = "modo")]
        mode: DiscardMode,
    },
    #[serde(alias = "eliminar")]
    Eliminate {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "por")]
        by: Option<PlayerId>,
    },
    #[serde(alias = "conceder")]
    Concede,
    #[serde(alias = "vidaFantasma")]
    GhostLife {
        delta: i32,
    },
    #[serde(alias = "danoComandanteFantasma")]
    GhostCommanderDamage {
        #[serde(alias = "comandante")]
        commander: CardId,
        delta: i32,
    },
    #[serde(alias = "verFantasma")]
    ShowGhost {
        #[serde(alias = "si")]
        value: bool,
    },
    /// Catalogue v4.
    #[serde(alias = "venenoFantasma")]
    GhostPoison {
        delta: i32,
    },
    /// Catalogue v6: another imagined opponent, with the game's starting life.
    #[serde(alias = "anadirFantasma")]
    AddGhost,
    /// Catalogue v6. `ghost` is its position in `extra_ghosts`; the first one is not removed.
    #[serde(alias = "quitarFantasma")]
    RemoveGhost {
        #[serde(alias = "fantasma")]
        ghost: u8,
    },
    /// Catalogue v6.
    #[serde(alias = "vidaOtroFantasma")]
    OtherGhostLife {
        #[serde(alias = "fantasma")]
        ghost: u8,
        delta: i32,
    },
    /// Catalogue v6.
    #[serde(alias = "danoComandanteOtroFantasma")]
    OtherGhostCommanderDamage {
        #[serde(alias = "fantasma")]
        ghost: u8,
        #[serde(alias = "comandante")]
        commander: CardId,
        delta: i32,
    },
    /// Catalogue v6.
    #[serde(alias = "venenoOtroFantasma")]
    OtherGhostPoison {
        #[serde(alias = "fantasma")]
        ghost: u8,
        delta: i32,
    },
    #[serde(alias = "senal")]
    Signal {
        #[serde(alias = "senal")]
        signal: Option<Signal>,
    },
    // ── Turn ──
    #[serde(alias = "pasarTurno")]
    PassTurn,
    #[serde(alias = "turnoExtra")]
    ExtraTurn {
        #[serde(alias = "jugador")]
        player: PlayerId,
    },
    #[serde(alias = "pausar")]
    Pause {
        #[serde(alias = "si")]
        value: bool,
        /// The clock of the turn stops with it (`Turn::paused_at`). 🛑 `resolve` always sets it; an
        /// event without it is of catalogue 19 or earlier, when the clock went on. Catalogue v20.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        clock: bool,
    },
    #[serde(alias = "saltarTurno")]
    SkipTurn {
        #[serde(alias = "jugador")]
        player: PlayerId,
    },
    #[serde(alias = "reiniciar")]
    Restart,
    // ── Randomness ──
    #[serde(alias = "tirarDados")]
    RollDice {
        /// (faces, count)
        #[serde(alias = "dados")]
        dice: Vec<(u8, u8)>,
    },
    #[serde(alias = "moneda")]
    Coin {
        #[serde(alias = "cuantas")]
        count: u8,
        #[serde(alias = "hastaPerder")]
        until_lost: bool,
        #[serde(alias = "pulgares")]
        thumbs: u8,
    },
    #[serde(alias = "dadoPlanar")]
    PlanarDie,
    // ── Planechase / Archenemy ──
    Planeswalk,
    #[serde(alias = "ponerEnMarcha")]
    SetInMotion,
    #[serde(alias = "abandonarPlan")]
    AbandonScheme {
        #[serde(alias = "carta")]
        card: CardId,
    },
    // ── Stack ──
    #[serde(alias = "resolver")]
    Resolve {
        #[serde(alias = "carta")]
        card: CardId,
        #[serde(alias = "como")]
        how: ResolveMode,
    },
    #[serde(alias = "apilarDespues")]
    StackAfter {
        #[serde(alias = "carta")]
        card: CardId,
    },
    // ── Piles ──
    #[serde(alias = "amontonar")]
    Pile {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        /// Only the tokens that are exactly alike become one card with an `amount`; the others
        /// stay under it as the cards they are, with their counters. 🛑 `resolve` always sets it;
        /// an event without it is of catalogue 20 or earlier, when every token of the same name
        /// was counted as the first one and lost its own. Catalogue v21.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        as_they_are: bool,
    },
    #[serde(alias = "sacarDelMonton")]
    TakeFromPile {
        #[serde(alias = "monton")]
        pile: CardId,
        n: u32,
        /// Each token keeps what it has. 🛑 `resolve` always sets it; an event without it is of
        /// catalogue 20 or earlier (see `Pile`). Catalogue v21.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        as_they_are: bool,
    },
    #[serde(alias = "cambiarMonton")]
    SwapPile {
        #[serde(alias = "monton")]
        pile: CardId,
        delta: i32,
    },
    #[serde(alias = "separar")]
    Detach {
        #[serde(alias = "monton")]
        pile: CardId,
        /// Each token keeps what it has. 🛑 `resolve` always sets it; an event without it is of
        /// catalogue 20 or earlier (see `Pile`). Catalogue v21.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        as_they_are: bool,
    },
    // ── Exile, graveyard ──
    #[serde(alias = "agrupar")]
    Group {
        #[serde(alias = "cartas")]
        cards: Vec<CardId>,
        #[serde(alias = "bajo")]
        under: Option<CardId>,
    },
    #[serde(alias = "alAzarDe")]
    RandomFrom {
        #[serde(alias = "zona")]
        zone: Zone,
        #[serde(alias = "filtro")]
        filter: Filter,
        #[serde(alias = "a")]
        to: Zone,
    },
    #[serde(alias = "todoAlFondoAlAzar")]
    AllToBottomRandom {
        #[serde(alias = "zona")]
        zone: Zone,
    },
    #[serde(alias = "barajarTodoDentro")]
    ShuffleAllIn {
        #[serde(alias = "zona")]
        zone: Zone,
    },
    #[serde(alias = "exiliarTodo")]
    ExileAll {
        #[serde(alias = "zona")]
        zone: Zone,
    },
    // ── Sparring ──
    #[serde(alias = "intensidadSparring")]
    SparringIntensity {
        #[serde(alias = "intensidad")]
        intensity: Intensity,
    },
    #[serde(alias = "decidirSparring")]
    DecideSparring {
        #[ts(type = "number")]
        #[serde(alias = "reaccion")]
        reaction: u64,
        decision: Decision,
        /// In a sacrifice, the one the player chooses.
        #[serde(alias = "eleccion")]
        choice: Option<CardId>,
    },
    // ── Communication ──
    Chat {
        #[serde(alias = "texto")]
        text: String,
    },
    #[serde(alias = "aviso")]
    QuickNotice {
        #[serde(alias = "tipo")]
        kind: QuickMessage,
    },
    // ── Notes (v3) ──
    /// Writes down a note by whoever asks.
    #[serde(alias = "ponerNota")]
    AddNote {
        #[serde(alias = "texto")]
        text: String,
        #[serde(alias = "temporal")]
        temporary: bool,
        #[serde(alias = "privada")]
        private: bool,
    },
    /// Changes one of your own notes (the text, whether it is temporary or private).
    #[serde(alias = "editarNota")]
    EditNote {
        id: u32,
        #[serde(alias = "texto")]
        text: String,
        #[serde(alias = "temporal")]
        temporary: bool,
        #[serde(alias = "privada")]
        private: bool,
    },
    #[serde(alias = "quitarNota")]
    RemoveNote {
        id: u32,
    },
    /// Several cards to the battlefield of `player` (the actor's otherwise), each at its
    /// point: what is dropped after dragging several. Like one `Move` per card, but in a
    /// single event (they arrive together and are undone together). v4.
    #[serde(alias = "colocar")]
    Place {
        #[serde(alias = "cartas")]
        cards: Vec<(CardId, Pos)>,
        #[serde(alias = "jugador")]
        player: Option<PlayerId>,
    },
    /// Like `AddNote`, already attached to a battlefield card (catalogue v4).
    #[serde(alias = "notaEnCarta")]
    NoteOnCard {
        #[serde(alias = "texto")]
        text: String,
        #[serde(alias = "temporal")]
        temporary: bool,
        #[serde(alias = "privada")]
        private: bool,
        #[serde(alias = "carta")]
        card: Option<CardId>,
    },
    /// Attaches one of your own notes to a battlefield card, or detaches it (`None`). v4.
    #[serde(alias = "atarNota")]
    AttachNote {
        id: u32,
        #[serde(alias = "carta")]
        card: Option<CardId>,
    },
    /// Changes the playmat of whoever asks (or removes it with `None`) mid-game: that way
    /// the others see it. Only an own image (catalogue v8).
    #[serde(alias = "cambiarTapete")]
    ChangePlaymat {
        #[serde(alias = "tapete")]
        playmat: Option<ImageRef>,
    },
    // ── Optional phases, reminders and proliferate (v10) ──
    /// The active player moves the step indicator. Only in games created with
    /// `Variants.steps`; it blocks no other action.
    SetStep {
        step: TableStep,
    },
    /// A private reminder of whoever asks, attached to one of the battlefield cards and with the
    /// moment of the turn when it goes off. Like `NoteOnCard` (private, not undone) but in a
    /// single action, so that the screen does not need the id of a note it does not know yet.
    /// Removed with the usual `RemoveNote`.
    Reminder {
        card: CardId,
        text: String,
        at: ReminderMoment,
    },
    /// +1 to every kind of counter (not the temporary ones) that each of the cards already has
    /// and to the poison and each player counter that each of the players already has. The
    /// ghosts do not count.
    Proliferate {
        cards: Vec<CardId>,
        players: Vec<PlayerId>,
    },
    /// Piles the actor's battlefield lands by the colours of mana they make (`CardInfo::mana`),
    /// the tapped ones apart from the untapped ones: each group onto a single pile, the one
    /// already there if there is one. Lands that make no mana, face-down ones and whatever is
    /// attached (or has something attached) stay as they are. Catalogue v11.
    PileLands,
    /// Controlling another player's turn (Mindslaver, Emrakul, the Promised End): during it
    /// the controller sees their hand and acts in their name (`PerPlayer` with any action)
    /// and, online, that player only ends it. `End` is for the player or whoever controls it.
    /// Catalogue v11.
    ControlTurn {
        player: PlayerId,
        mode: TurnControlMode,
    },
    /// The combat assistance (only with `Variants.combat`): whoever confirms the combat against
    /// `against` (the defending player; against a ghost or one's own battle, the attacker;
    /// `combat::propose::Fight`) applies its outcome, the engine's proposal or the one they
    /// corrected, as one event: life, poison, commander damage, lifelink and counters. What
    /// would die is kept in `Game.combat_deaths` and the combat closes (its attack and block
    /// arrows go), so it cannot be confirmed twice. Catalogue v12.
    ResolveCombat {
        against: Endpoint,
        outcome: CombatOutcome,
    },
    /// An effect on combat marked on a player (`combat::traits::PlayerEffect`: a Fog, Falter,
    /// double damage…), on or off; with `~` in front, only this turn. Catalogue v12.
    CombatEffect {
        player: PlayerId,
        effect: String,
        value: bool,
    },
    /// Links an effect to a card (`linked::LinkedEffect`): it goes away with it, or before if
    /// someone ends it. Catalogue v13.
    Link {
        effect: NewEffect,
    },
    /// Puts cards in or takes them out of an effect. In a group, the ones taken out are an
    /// exception that lasts while they are on the battlefield. Catalogue v13.
    LinkTargets {
        id: u32,
        add: Vec<CardId>,
        remove: Vec<CardId>,
    },
    /// Suspends an effect or puts it back. Catalogue v13.
    LinkPause {
        id: u32,
        value: bool,
    },
    /// Ends effects without their source going anywhere. Catalogue v13.
    Unlink {
        ids: Vec<u32>,
    },
    /// Changes an effect in force without ending it: it keeps its number, who made it, where it
    /// comes from and whether it is paused. Catalogue v19.
    LinkEdit {
        id: u32,
        effect: NewEffect,
    },
    /// Exiles or takes control of these cards for as long as `source` is there (or until the
    /// moment `lasts` says), as one event. Catalogue v13.
    HoldCards {
        source: Option<CardId>,
        cards: Vec<CardId>,
        kind: HoldKind,
        lasts: Lasts,
    },
    /// Ends a hold: with `back`, its cards go back to where they were; without it they stay as
    /// they are and are no longer held. Catalogue v13.
    ReleaseHold {
        id: u32,
        back: bool,
    },
    /// Sets the same row of the power and toughness on all these cards, or clears it: like `Pt`,
    /// as one event (Bello turning artifacts and enchantments into 4/4). Catalogue v14.
    SetPt {
        cards: Vec<CardId>,
        row: PtRow,
        value: Option<(i32, i32)>,
    },
    /// Attacks with a pile split between targets: so many of them to each one. Each part
    /// becomes a pile of its own with its attack arrow, and what is left stays where it was,
    /// without attacking. `tap` taps the ones that attack. Catalogue v15.
    AttackFromPile {
        pile: CardId,
        parts: Vec<(Endpoint, u32)>,
        tap: bool,
    },
    /// Pairs two creatures under the same control (Soulbond, `linked::pairs`), with what the text
    /// of either gives to both; of a pile of tokens, one of them. The pair is over by itself when
    /// one leaves, changes controller or stops being a creature. Catalogue v17.
    Pair {
        card: CardId,
        with: CardId,
    },
    /// Undoes the pair this creature is in. Catalogue v17.
    Unpair {
        card: CardId,
    },
    /// Catalogue v18: a ghost that fights blocks the creatures that attack it now. Whom with is
    /// decided by `ghosts::policy` and travels in the event (`Change::Action::ghosts`); asking
    /// again thinks it again.
    GhostBlocks {
        ghost: Endpoint,
    },
    /// Catalogue v18: the lands and rocks of a ghost that fights, by hand (they are only a number:
    /// destroying one is taking it off here).
    GhostMana {
        ghost: Endpoint,
        lands: i32,
        rocks: i32,
    },
    /// Uses a loyalty ability of a planeswalker: its loyalty changes and what the table knows how
    /// to do of its text is done, as one event (`loyalty::may_do`). Once per turn and in its
    /// controller's one, unless `anyway`. `text`: the ability in English, for the log.
    /// Catalogue v19.
    Loyalty {
        card: CardId,
        change: i32,
        text: String,
        does: Vec<Action>,
        anyway: bool,
    },
    // ── End ──
    #[serde(alias = "terminar")]
    Finish {
        #[serde(alias = "resultado")]
        outcome: Outcome,
    },
    // ── Undo ──
    #[serde(alias = "deshacer")]
    Undo {
        #[ts(type = "number | null")]
        #[serde(alias = "hasta")]
        until: Option<u64>,
    },
    #[serde(alias = "rehacer")]
    Redo,
}
crate::legacy_tags!(Action, [("que", "type")]);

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
                | Action::Reminder { .. }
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

    /// Pausing or resuming. It is not a play either: undoing it would pause again a game that had
    /// just been resumed, and nothing could be undone past it.
    pub fn is_pause(&self) -> bool {
        match self {
            Action::PerPlayer { action, .. } => action.is_pause(),
            _ => matches!(self, Action::Pause { .. }),
        }
    }

    /// What can still be done with the game paused: resume it, what is not play (talking, notes,
    /// the playmat), putting away a library that was being searched (nothing moves) and leaving,
    /// ending or restarting the game. Everything else waits, undo and redo included.
    pub fn goes_on_paused(&self) -> bool {
        match self {
            Action::PerPlayer { action, .. } => action.goes_on_paused(),
            _ => {
                self.is_pause()
                    || self.outside_game_rules()
                    || matches!(
                        self,
                        Action::StopLooking { .. }
                            | Action::Concede
                            | Action::Finish { .. }
                            | Action::Restart
                    )
            }
        }
    }
}
