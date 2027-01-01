//! **The ghosts that fight** (catalogue 18): only in solo games with `Variants.ghosts`.
//!
//! Without them a ghost is a life counter. With them each one has a battlefield of its own that
//! grows with the turns like that of a real deck: at most one land per turn, mana rocks and mana
//! creatures paid with that mana, and simple creatures that stay on the table and block.
//!
//! - `curve`: what each one draws and plays, from a composition measured in real decks.
//! - `creatures`: the bodies, by cost.
//! - `policy`: what they block with, and why.
//! - `attack`: whom they attack and with what, and why.
//!
//! **Their turn is one for all of them**, when the player passes theirs and before the player
//! untaps (`Action::PassTurn`). If any attacks the player the turn stops there (`Turn::ghosts`):
//! with the attack drawn the player answers with whatever they want, blocks and confirms the
//! combat, and a second `PassTurn` starts their turn. If nobody does, it goes on by itself. What
//! they do to each other (`GhostClash`) is already decided in the event: nobody has to play it.
//!
//! 🛑 **`resolve` decides and the event carries everything** (`Change::Action::ghosts`): `apply`
//! never looks at the curve, the creatures or the policy, so all of it may be adjusted without
//! changing games already played.
//!
//! 🛑 **The randomness comes from the game** (`GhostBoard::seed`, the turn and the seat), not from
//! the event: undoing and redoing gives the same ghosts, and nobody can undo until they get
//! better ones.
//!
//! Their creatures are real cards, owned by a seat that is not a player's (`FIRST_GHOST_SEAT` on):
//! destroying, exiling, stealing, tapping or putting counters on them is what is done with any
//! other card. `Game::player` still says no for that seat, on purpose; `Game::has_seat` is what a
//! card asks before going to a battlefield, a graveyard or exile.

pub mod attack;
pub mod creatures;
pub mod curve;
pub mod policy;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CardId, PlayerId};
use crate::model::{CardInfo, Endpoint, Game, GhostLife};

/// The first seat of a ghost: far from the players' (`MAX_PLAYERS`).
pub const FIRST_GHOST_SEAT: u8 = 200;

/// The most creatures a ghost can play in one turn (what arrives from outside is checked).
pub const MAX_PLAYED: usize = 20;

/// The most mana a ghost can say it has, and the most cards of a kind.
pub const MAX_KIND: u8 = 99;

/// How the ghosts of this game play. Chosen when it is created and fixed for all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostRules {
    pub pressure: Pressure,
    /// With more than one, whether what they do to each other takes life off them. Without it
    /// they attack each other all the same, but nobody loses anything.
    #[serde(default = "yes")]
    pub hurt_each_other: bool,
}

fn yes() -> bool {
    true
}

impl Default for GhostRules {
    fn default() -> Self {
        GhostRules {
            pressure: Pressure::default(),
            hurt_each_other: true,
        }
    }
}

/// What deck each ghost plays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Pressure {
    /// Fewer creatures and less mana.
    Gentle,
    /// The average of real decks (`assets/ghosts/curve.json`).
    #[default]
    Realistic,
    /// More creatures, bigger, and more mana.
    Ruthless,
}

/// How many cards of each kind: never which ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Kinds {
    pub lands: u8,
    pub rocks: u8,
    pub mana_creatures: u8,
    /// By cost: 1 to 7 (the last one, 7 or more).
    pub creatures: [u8; 7],
    pub other: u8,
}

impl Kinds {
    pub fn total(&self) -> u32 {
        [self.lands, self.rocks, self.mana_creatures, self.other]
            .iter()
            .chain(&self.creatures)
            .map(|n| u32::from(*n))
            .sum()
    }

    /// A card that goes back to it from the table: its creatures, and whatever else it may own.
    pub fn put_back(&mut self, info: &CardInfo) {
        let cost = usize::from(info.cmc()).clamp(1, self.creatures.len());
        let n = if !info.is_creature {
            Some(&mut self.other)
        } else if !info.mana.is_empty() {
            Some(&mut self.mana_creatures)
        } else {
            self.creatures.get_mut(cost - 1)
        };
        if let Some(n) = n {
            *n = n.saturating_add(1).min(MAX_KIND);
        }
    }

    fn is_sound(&self) -> bool {
        [self.lands, self.rocks, self.mana_creatures, self.other]
            .iter()
            .chain(&self.creatures)
            .all(|n| *n <= MAX_KIND)
    }
}

/// What a ghost that fights has besides its life. Its creatures are cards on the battlefield of
/// `seat`; its lands and rocks, only a number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostBoard {
    /// The owner of its creatures. 🛑 Not its position among the ghosts, which changes when one
    /// is removed.
    pub seat: PlayerId,
    /// The turns it has played: its lands are never more.
    pub turns: u32,
    pub lands: u8,
    pub rocks: u8,
    /// The mana spent in its last turn.
    pub spent: u8,
    pub hand: Kinds,
    pub library: Kinds,
    pub seed: u32,
    /// The life the player has taken off it in combat since its last turn: it is likelier to
    /// answer whoever attacked it.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<i32>", optional)]
    pub hurt: i32,
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

impl GhostBoard {
    /// The mana it kept in its last turn: what the sparring answers with.
    pub fn free_mana(&self) -> u8 {
        self.lands
            .saturating_add(self.rocks)
            .saturating_sub(self.spent)
    }

    /// The seat at the start of the game: it draws its hand on its first turn (`curve`), so that
    /// what `apply` does never depends on the curve.
    pub fn new_seat(seat: PlayerId, seed: u32) -> Self {
        GhostBoard {
            seat,
            turns: 0,
            lands: 0,
            rocks: 0,
            spent: 0,
            hand: Kinds::default(),
            library: Kinds::default(),
            seed,
            hurt: 0,
        }
    }

    /// What the player may know of it: how many cards it holds, not of what kind.
    pub fn public(&self) -> Self {
        let hidden = |k: &Kinds| Kinds {
            other: k.total().min(u32::from(u8::MAX)) as u8,
            ..Kinds::default()
        };
        GhostBoard {
            hand: hidden(&self.hand),
            library: hidden(&self.library),
            seed: 0,
            ..self.clone()
        }
    }
}

/// A creature that a ghost plays, whole: the event does not depend on the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostCreature {
    /// Its creature type, in English: it is also its name.
    pub name: String,
    pub cost: u8,
    pub power: u8,
    pub toughness: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<char>,
    /// The keyword it has, one at most (`combat::traits::Trait`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "trait")]
    pub keyword: Option<String>,
    /// It makes one mana.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub mana: bool,
}

/// What a ghost does in its turn: how everything is left, and what it plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostTurn {
    pub seat: PlayerId,
    /// It is out (life, poison or a commander): its creatures leave with it and it plays nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub out: bool,
    /// It has played a land.
    pub land: bool,
    /// The rocks it has played.
    pub rocks: u8,
    pub spent: u8,
    pub hand: Kinds,
    pub library: Kinds,
    pub creatures: Vec<GhostCreature>,
    /// Its creatures that it taps for mana: they do not block until it untaps.
    pub tapped: Vec<CardId>,
}

/// Why a creature of a ghost blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BlockReason {
    /// It has to (Lure).
    Forced,
    /// It kills the attacker and lives.
    Wins,
    /// Both die, and what the ghost loses is worth no more.
    Trades,
    /// Together with another one, they kill it.
    Gang,
    /// Nobody dies: it only stops the damage.
    Holds,
    /// It gives itself up because the ghost would be left out or almost.
    Chump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostBlock {
    pub blocker: CardId,
    pub attacker: CardId,
    pub why: BlockReason,
}

/// Why a creature of a ghost attacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AttackReason {
    /// Nothing there can block it.
    Open,
    /// Nothing that can block it kills it.
    Safe,
    /// What would kill it dies too, and is worth as much.
    Trades,
    /// There are more of them than creatures to block with.
    Swarm,
    /// All together would finish whoever they attack.
    Lethal,
}

/// A creature of a ghost that attacks the player or a planeswalker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostAttack {
    pub card: CardId,
    pub to: Endpoint,
    /// What it would deal if nothing is done.
    pub damage: i32,
    pub why: AttackReason,
    /// What it was called, for the log: a token that dies later is no longer anywhere. Empty if it
    /// is face down or in an event from before catalogue 20.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub name: String,
    /// The ghost it attacks for, for the same reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<PlayerId>,
}

/// A ghost that attacks another one: decided whole in the event, without drawing it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostClash {
    pub from: PlayerId,
    pub to: PlayerId,
    pub with: Vec<CardId>,
    /// What gets through the creatures it had untapped.
    pub damage: i32,
    /// Whether that takes life off it (`GhostRules::hurt_each_other`).
    pub hurts: bool,
    /// The creatures that die in it, of both: they go to the graveyard with the event. Catalogue 20.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<CardId>>", optional)]
    pub dead: Vec<CardId>,
    /// What those were called, in the same order (see `GhostAttack::name`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub dead_names: Vec<String>,
}

/// The attack of the ghosts, while the player answers it (`Turn::ghosts`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostsStep {
    pub attacks: Vec<GhostAttack>,
    pub clashes: Vec<GhostClash>,
}

/// What the player has faced from the ghosts, turn by turn (`Game::faced`): the summary of the
/// game is counted from here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FacedTurn {
    /// The number of the turn that was ending.
    pub turn: u32,
    /// The damage that was coming at the player.
    pub coming: i32,
    /// The life lost in the combat that was confirmed.
    pub taken: i32,
}

/// What the ghosts do with an action of the player: it travels in its event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum GhostsDo {
    /// With `PassTurn`: their turn, before the player untaps.
    Turn {
        turns: Vec<GhostTurn>,
        /// Who attacks the player: with any, the turn waits for the answer.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<GhostAttack>>", optional)]
        attacks: Vec<GhostAttack>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<GhostClash>>", optional)]
        clashes: Vec<GhostClash>,
        /// The attackers that tap.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<CardId>>", optional)]
        tapped: Vec<CardId>,
    },
    /// With `GhostBlocks`: who blocks whom (empty: nobody).
    Blocks { blocks: Vec<GhostBlock> },
}

/// The ghosts of the game with their endpoint, in order.
pub fn all(p: &Game) -> impl Iterator<Item = (Endpoint, &GhostLife)> {
    p.ghost.iter().map(|g| (Endpoint::Ghost, g)).chain(
        p.extra_ghosts
            .iter()
            .enumerate()
            .map(|(i, g)| (Endpoint::OtherGhost(i as u8), g)),
    )
}

/// The ghost of an endpoint.
pub fn of(p: &Game, e: Endpoint) -> Option<&GhostLife> {
    match e {
        Endpoint::Ghost => p.ghost.as_ref(),
        Endpoint::OtherGhost(i) => p.extra_ghosts.get(usize::from(i)),
        Endpoint::Player(_) | Endpoint::Card(_) => None,
    }
}

/// The seat of a ghost that fights.
pub fn seat_of(p: &Game, e: Endpoint) -> Option<PlayerId> {
    of(p, e).and_then(|g| g.board.as_ref()).map(|b| b.seat)
}

/// The seats of the ghosts that fight.
pub fn seats(p: &Game) -> impl Iterator<Item = PlayerId> + '_ {
    all(p).filter_map(|(_, g)| g.board.as_ref()).map(|b| b.seat)
}

/// The next free seat. The one of a ghost that was removed is only used again if it was the last.
pub fn next_seat(p: &Game) -> PlayerId {
    PlayerId(
        seats(p)
            .map(|j| j.0.saturating_add(1))
            .max()
            .unwrap_or(FIRST_GHOST_SEAT),
    )
}

/// Whether it has reached a limit: life, poison or the damage of a commander.
pub fn is_out(p: &Game, g: &GhostLife) -> bool {
    g.life <= 0
        || g.poison >= p.options.poison_limit
        || g.commander_damage
            .values()
            .any(|n| *n >= p.options.commander_damage_limit)
}

/// The seed of one more ghost, from the first one's.
pub fn seed_for(first: u32, seat: PlayerId) -> u32 {
    crate::random::SplitMix64::new(u64::from(first) << 8 | u64::from(seat.0)).next_u64() as u32
}

/// The turn of every ghost that fights, when the player passes theirs. Nothing on an extra turn
/// (it is still the player's) nor when they have already played it (`Turn::ghosts`).
pub fn turn(p: &Game) -> Option<GhostsDo> {
    let rules = p.variants.ghosts?;
    if p.mulligan.is_some() || p.turn.ghosts.is_some() || !p.turn.extra.is_empty() {
        return None;
    }
    let turns: Vec<GhostTurn> = all(p)
        .filter_map(|(_, g)| {
            let b = g.board.as_ref()?;
            if is_out(p, g) {
                let has_cards = p
                    .cards
                    .values()
                    .any(|c| c.owner == b.seat || c.controller == b.seat);
                return has_cards.then(|| curve::is_gone(b));
            }
            Some(curve::turn(p, b, rules.pressure))
        })
        .collect();
    if turns.is_empty() {
        return None;
    }
    // Whom they attack is decided with everything already played, on a copy.
    let mut after = p.clone();
    let plan = match crate::apply::ghosts_play(&mut after, &turns) {
        Ok(since_before) => attack::plan(&after, &since_before, rules),
        Err(_) => attack::Plan::default(),
    };
    Some(GhostsDo::Turn {
        turns,
        attacks: plan.attacks,
        clashes: plan.clashes,
        tapped: plan.tapped,
    })
}

impl GhostsDo {
    /// What arrives in an event has sensible sizes (`apply` is total).
    pub fn is_sound(&self) -> bool {
        match self {
            GhostsDo::Turn {
                turns,
                attacks,
                clashes,
                tapped,
            } => {
                turns.len() <= crate::model::MAX_GHOSTS
                    && attacks.len() <= attack::MAX_ATTACKS
                    && clashes.len() <= crate::model::MAX_GHOSTS
                    && clashes.iter().all(|c| {
                        c.dead.len() <= attack::MAX_ATTACKS * 2
                            && c.dead_names.len() <= c.dead.len()
                            && c.dead_names.iter().all(|n| attack::is_short(n))
                    })
                    && attacks.iter().all(|a| attack::is_short(&a.name))
                    && tapped.len() <= attack::MAX_ATTACKS * crate::model::MAX_GHOSTS
                    && turns.iter().all(|t| {
                        t.creatures.len() <= MAX_PLAYED
                            && t.rocks <= MAX_KIND
                            && t.hand.is_sound()
                            && t.library.is_sound()
                            && t.creatures.iter().all(|c| c.name.len() <= 40)
                    })
            }
            GhostsDo::Blocks { blocks } => blocks.len() <= crate::apply::MAX_ARROWS,
        }
    }
}
