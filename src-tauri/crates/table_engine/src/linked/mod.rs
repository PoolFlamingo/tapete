//! **Linked effects** (catalogue 13): what a card gives to others, and what it holds, for as
//! long as it is there.
//!
//! A `+1/+1` counter does not know who put it, and by the rules it stays when that card dies.
//! What goes away with its source ("Other Elf creatures you control get +1/+1") is something
//! else, and that is a [`LinkedEffect`]: a source, what it gives, to whom and until when. 🛑 It
//! is never written on the cards: [`applied`] computes it every time, so a creature that enters
//! later gets it, one that changes controller loses it, and nothing has to be subtracted when
//! it ends. That is also why proliferating or doubling counters does not touch it.
//!
//! A [`Hold`] is what a card keeps while it is there: cards it exiled or stole.
//!
//! - `filter`: which cards a group is.
//! - `amount`: a number, fixed or counted ("for each artifact you control").
//! - `pairs`: the creatures paired with each other (Soulbond).
//! - `settle`: after each event, what is over goes away.

pub mod amount;
pub mod filter;
pub mod pairs;
pub mod settle;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::combat::traits::{traits_of_strings, PlayerEffect, Trait};
use crate::combat::{on_battlefield, printed_pt};
use crate::ids::{CardId, PlayerId};
use crate::model::{Card, Game, ZoneRef};

pub use amount::{Amount, Count};
pub use filter::{CardFilter, Whose};

/// The most effects (and the most holds) of a game.
pub const MAX_LINKED: usize = 100;
/// The most cards named by one effect.
pub const MAX_TARGETS: usize = 200;
/// The longest sentence kept from a card's text.
pub const MAX_OFFER_TEXT: usize = 300;
/// The most keywords, counters or player effects that one effect gives.
pub const MAX_GIVEN: usize = 20;

/// What an effect gives. Everything empty is a plain link that says nothing: it is rejected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Gives {
    pub power: Option<Amount>,
    pub toughness: Option<Amount>,
    /// Base power and toughness ("becomes a 4/4"): it takes the place of the printed one.
    pub base: Option<(Amount, Amount)>,
    /// Keywords and combat marks, like the keyword counters (`Flying`, `Can't block`…).
    pub traits: Vec<String>,
    /// Counters by name (`everything`, `mana-R`…), never a `+X/+Y`: that is `power` and
    /// `toughness`.
    pub counters: BTreeMap<String, i32>,
    pub loses_abilities: bool,
    /// It does not untap by itself.
    pub no_untap: bool,
    /// Effects on combat of the players in `players` (`combat::traits::PlayerEffect`).
    pub player_effects: Vec<String>,
    pub players: Whose,
}

impl Gives {
    pub fn is_empty(&self) -> bool {
        self.power.is_none()
            && self.toughness.is_none()
            && self.base.is_none()
            && self.traits.is_empty()
            && self.counters.is_empty()
            && !self.loses_abilities
            && !self.no_untap
            && self.player_effects.is_empty()
    }

    /// Whether it changes power or toughness (what a filter that looks at them cannot do).
    fn changes_pt(&self) -> bool {
        self.power.is_some() || self.toughness.is_some() || self.base.is_some()
    }
}

/// Whom an effect reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Targets {
    /// These cards and no others.
    Cards { cards: Vec<CardId> },
    /// A **living** group: whoever meets the filter at each moment, except the ones taken out
    /// by hand.
    Group {
        filter: CardFilter,
        #[serde(default)]
        except: Vec<CardId>,
    },
    /// What the source is attached to (an Aura, an Equipment): it follows it.
    AttachedTo,
    /// The source itself.
    Source,
    /// The source and the creature it is paired with (`pairs`, Soulbond), while they are.
    /// Catalogue 17.
    Pair,
    /// No card: only the effects on players.
    Nobody,
}

/// Until when. All those that speak of the source end when it leaves the battlefield.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Lasts {
    WhileSource,
    /// Until it untaps or leaves.
    WhileSourceTapped,
    /// Until it changes controller or leaves.
    WhileControlled,
    EndOfTurn,
    /// Until that player's next turn starts.
    UntilTurnOf {
        player: PlayerId,
    },
    /// Until each card has skipped its controller's next untap ("doesn't untap during its
    /// controller's next untap step").
    NextUntap,
    /// Until each card deals combat damage while attacking ("it dives"). Each one for itself, so
    /// only for what is known card by card: a list, the source or what it is attached to.
    CombatDamage,
    /// Until someone ends it.
    Manual,
}

impl Lasts {
    /// Whether it ends when the source leaves (so it needs one).
    pub fn needs_source(&self) -> bool {
        matches!(
            self,
            Lasts::WhileSource | Lasts::WhileSourceTapped | Lasts::WhileControlled
        )
    }
}

/// "As long as…": while it is not met the effect is **suspended**, not over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Condition {
    SourceTapped,
    SourceUntapped,
    /// During the turn of whoever controls the effect.
    MyTurn,
    /// They have the city's blessing.
    Blessing,
    Monarch,
    /// Their commander is on the battlefield under their control.
    CommanderInPlay,
    /// There are at least `n` cards on the battlefield that meet the filter.
    AtLeast {
        n: u32,
        filter: CardFilter,
    },
    /// The source has at least `n` counters of a kind ("seven or more quest counters").
    SourceCounters {
        kind: String,
        n: u32,
    },
}

/// What a player asks to link (`Action::Link`): the engine adds the id, the author and how the
/// source is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewEffect {
    /// The battlefield card it comes from; none for what comes from no permanent (a spell).
    pub source: Option<CardId>,
    pub gives: Gives,
    pub to: Targets,
    pub lasts: Lasts,
    pub condition: Option<Condition>,
    /// The place in the source's `CardInfo.offers` it comes from, so it is not offered twice.
    pub offer: Option<u32>,
    /// Of a group, only the cards it reaches at this moment, with the amounts counted now: what
    /// a spell or an ability does when it resolves.
    #[serde(default)]
    pub snapshot: bool,
}

/// When an effect read from a card's text is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OfferWhen {
    /// When it enters the battlefield (or is attached, if it is for what it is attached to).
    Enters,
    /// An ability of the card: only from its menu.
    Ability,
    /// A spell: when it resolves.
    Spell,
}

/// A sentence of a card's rules text that the table understands, ready to link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EffectOffer {
    /// The sentence, in English, as the card says it.
    pub text: String,
    /// The face of the card it is on.
    pub face: u8,
    pub when: OfferWhen,
    pub does: OfferDoes,
    /// The creature type is chosen when it is applied ("of the chosen type").
    #[serde(default)]
    pub choose_type: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
// A handful per card, and always read by reference: boxing it would only get in the way.
#[allow(clippy::large_enum_variant)]
pub enum OfferDoes {
    /// `to` is a group: with `snapshot`, the cards it reaches at that moment and no others, as
    /// the rules say of what a spell or an ability does.
    Effect {
        gives: Gives,
        to: Targets,
        lasts: Lasts,
        condition: Option<Condition>,
        #[serde(default)]
        snapshot: bool,
    },
    /// The same, for the cards that are chosen at that moment ("target creature").
    Chosen { gives: Gives, lasts: Lasts },
    /// It exiles or steals what is chosen.
    Hold { kind: HoldKind, lasts: Lasts },
    /// «Empower Jace 2»: that many loyalty counters on a Jace token of whoever does it, which is
    /// created if there is none (`loyalty::TokenSpec::jace`). `None`: an X that the player counts.
    /// Catalogue v20.
    Empower { n: Option<u32> },
}

impl EffectOffer {
    /// Whether it makes sense (it may come from another player's deck).
    pub fn is_sound(&self) -> bool {
        let as_effect = |gives: &Gives, to: Targets, lasts: Lasts, condition: Option<Condition>| {
            is_sound(&NewEffect {
                source: Some(CardId(0)),
                gives: gives.clone(),
                to,
                lasts,
                condition,
                offer: None,
                snapshot: false,
            })
        };
        !self.text.trim().is_empty()
            && self.text.chars().count() <= MAX_OFFER_TEXT
            && match &self.does {
                OfferDoes::Effect {
                    gives,
                    to,
                    lasts,
                    condition,
                    ..
                } => as_effect(gives, to.clone(), *lasts, condition.clone()),
                OfferDoes::Chosen { gives, lasts } => {
                    as_effect(gives, Targets::Source, *lasts, None)
                }
                OfferDoes::Hold { .. } => true,
                OfferDoes::Empower { n } => n.is_none_or(|n| (1..=100).contains(&n)),
            }
    }
}

/// An effect in force.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkedEffect {
    pub id: u32,
    pub author: PlayerId,
    pub source: Option<CardId>,
    /// How the source was: turned to another face or face down, the effect is suspended.
    pub source_face: u8,
    pub source_face_down: bool,
    /// Who controlled it when it was made: "mine" when there is no source, and what
    /// `Lasts::WhileControlled` compares.
    pub controller: PlayerId,
    pub gives: Gives,
    pub to: Targets,
    pub lasts: Lasts,
    pub condition: Option<Condition>,
    pub paused: bool,
    pub offer: Option<u32>,
}

/// What a card keeps while it is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HoldKind {
    /// Exiled until it leaves (Banisher Priest). When it is over the cards are **offered** back
    /// (`Hold.released`): coming back may trigger things.
    Exile,
    /// Controlled for as long as it is there. When it is over they go back by themselves, like
    /// what is stolen until end of turn (`Card.return_to`).
    Control,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HeldCard {
    pub card: CardId,
    /// Where it was: where it goes back.
    pub from: ZoneRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Hold {
    pub id: u32,
    pub author: PlayerId,
    pub source: Option<CardId>,
    pub controller: PlayerId,
    pub kind: HoldKind,
    pub cards: Vec<HeldCard>,
    pub lasts: Lasts,
    /// It is over and its exiled cards wait for someone to say whether they go back.
    pub released: bool,
}

/// What one effect gives to one card, with the numbers already counted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppliedEffect {
    pub effect: u32,
    pub source: Option<CardId>,
    pub power: i32,
    pub toughness: i32,
    pub base: Option<(i32, i32)>,
    pub traits: Vec<String>,
    pub counters: BTreeMap<String, i32>,
    pub loses_abilities: bool,
    pub no_untap: bool,
    /// Only for a while (not for as long as the source is there): the screen shows the clock.
    pub temporary: bool,
}

impl AppliedEffect {
    fn is_empty(&self) -> bool {
        self.power == 0
            && self.toughness == 0
            && self.base.is_none()
            && self.traits.is_empty()
            && self.counters.is_empty()
            && !self.loses_abilities
            && !self.no_untap
    }
}

/// What a card gets from all the effects.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied(BTreeMap<CardId, Vec<AppliedEffect>>);

impl Applied {
    pub fn of(&self, id: CardId) -> &[AppliedEffect] {
        self.0.get(&id).map_or(&[], |v| v.as_slice())
    }

    pub fn cards(&self) -> impl Iterator<Item = &CardId> {
        self.0.keys()
    }

    /// The power and toughness they add.
    pub fn bonus(&self, id: CardId) -> (i32, i32) {
        self.of(id).iter().fold((0i32, 0i32), |(p, t), a| {
            (p.saturating_add(a.power), t.saturating_add(a.toughness))
        })
    }

    /// The base they set: the last effect made wins.
    pub fn base(&self, id: CardId) -> Option<(i32, i32)> {
        self.of(id).iter().rev().find_map(|a| a.base)
    }

    pub fn loses_abilities(&self, id: CardId) -> bool {
        self.of(id).iter().any(|a| a.loses_abilities)
    }

    pub fn no_untap(&self, id: CardId) -> bool {
        self.of(id).iter().any(|a| a.no_untap)
    }

    pub fn traits(&self, id: CardId) -> BTreeSet<Trait> {
        traits_of_strings(
            self.of(id)
                .iter()
                .flat_map(|a| a.traits.iter().map(String::as_str)),
        )
    }
}

/// Who "I" am for an effect: whoever controls its source now or, without one, whoever made it.
pub fn controller_of(p: &Game, source: Option<CardId>, made_by: PlayerId) -> PlayerId {
    source
        .filter(|id| on_battlefield(p, *id))
        .and_then(|id| p.cards.get(&id))
        .map_or(made_by, |c| c.controller)
}

fn meets_condition(p: &Game, e: &LinkedEffect, me: PlayerId) -> bool {
    let tapped = || {
        e.source
            .and_then(|id| p.cards.get(&id))
            .is_some_and(|c| c.tapped)
    };
    match &e.condition {
        None => true,
        Some(Condition::SourceTapped) => tapped(),
        Some(Condition::SourceUntapped) => !tapped(),
        Some(Condition::MyTurn) => p.turn.active == me,
        Some(Condition::Blessing) => p.designations.blessing.contains(&me),
        Some(Condition::Monarch) => p.designations.monarch == Some(me),
        Some(Condition::CommanderInPlay) => p.cards.values().any(|c| {
            c.is_a_commander() && c.owner == me && c.controller == me && on_battlefield(p, c.id)
        }),
        Some(Condition::AtLeast { n, filter }) => {
            filter::count_on_battlefield(p, filter, me, e.source) >= u64::from(*n)
        }
        Some(Condition::SourceCounters { kind, n }) => e
            .source
            .and_then(|id| p.cards.get(&id))
            .and_then(|c| c.counters.get(kind))
            .is_some_and(|x| i64::from(*x) >= i64::from(*n)),
    }
}

/// Whether the effect counts now: not paused, with its condition met and its source as it was
/// (on the battlefield, phased in, on the same face).
pub fn is_active(p: &Game, e: &LinkedEffect) -> bool {
    if e.paused {
        return false;
    }
    // One that lasts by itself (until end of turn…) no longer needs its source.
    if e.lasts.needs_source()
        || matches!(e.to, Targets::AttachedTo | Targets::Source | Targets::Pair)
    {
        let Some(c) = e.source.and_then(|id| p.cards.get(&id)) else {
            return false;
        };
        if c.phased_out
            || c.face_down != e.source_face_down
            || c.face != e.source_face
            || !on_battlefield(p, c.id)
        {
            return false;
        }
    }
    meets_condition(p, e, controller_of(p, e.source, e.controller))
}

/// The cards an effect reaches now. `first` is what the effects of the first pass give, for the
/// filters that look at power and toughness.
fn reached(p: &Game, e: &LinkedEffect, first: &Applied) -> Vec<CardId> {
    let there =
        |id: &CardId| on_battlefield(p, *id) && p.cards.get(id).is_some_and(|c| !c.phased_out);
    match &e.to {
        Targets::Cards { cards } => cards.iter().copied().filter(there).collect(),
        Targets::Group { filter, except } => {
            let me = controller_of(p, e.source, e.controller);
            filter::on_battlefield(p, filter, me, e.source, first)
                .into_iter()
                .filter(|id| !except.contains(id) && there(id))
                .collect()
        }
        Targets::AttachedTo => e
            .source
            .and_then(|id| p.cards.get(&id))
            .and_then(|c| c.attached_to)
            .into_iter()
            .filter(there)
            .collect(),
        Targets::Source => e.source.into_iter().filter(there).collect(),
        Targets::Pair => e
            .source
            .and_then(|id| pairs::partner(p, id).map(|other| [id, other]))
            .into_iter()
            .flatten()
            .filter(there)
            .collect(),
        Targets::Nobody => Vec::new(),
    }
}

fn add(p: &Game, out: &mut Applied, e: &LinkedEffect, first: &Applied) {
    let me = controller_of(p, e.source, e.controller);
    let n = |a: &Amount| a.value(p, me, e.source);
    let given = AppliedEffect {
        effect: e.id,
        source: e.source,
        power: e.gives.power.as_ref().map_or(0, n),
        toughness: e.gives.toughness.as_ref().map_or(0, n),
        base: e.gives.base.as_ref().map(|(a, b)| (n(a), n(b))),
        traits: e.gives.traits.clone(),
        counters: e.gives.counters.clone(),
        loses_abilities: e.gives.loses_abilities,
        no_untap: e.gives.no_untap,
        temporary: !matches!(e.lasts, Lasts::WhileSource | Lasts::Manual),
    };
    for id in reached(p, e, first) {
        out.0.entry(id).or_default().push(given.clone());
    }
}

/// **What each card has from the linked effects now.** In two passes, so that there are no
/// loops: first the effects whose filter does not look at power and toughness (a filter and a
/// count only look at what is printed, put by hand and attached, never at another linked
/// effect); then those that do (Meekstone: "creatures with power 3 or greater"), which see what
/// the first ones give and cannot change power or toughness themselves (`check`).
pub fn applied(p: &Game) -> Applied {
    let mut first = Applied::default();
    if p.linked.is_empty() {
        return first;
    }
    let active: Vec<&LinkedEffect> = p.linked.iter().filter(|e| is_active(p, e)).collect();
    let nothing = Applied::default();
    for e in active.iter().filter(|e| !looks_at_pt(&e.to)) {
        add(p, &mut first, e, &nothing);
    }
    only_with_pt(p, &active, &mut first);
    let mut out = first.clone();
    for e in active.iter().filter(|e| looks_at_pt(&e.to)) {
        add(p, &mut out, e, &first);
    }
    // In the order they were made, whichever pass they came from.
    for v in out.0.values_mut() {
        v.sort_by_key(|a| a.effect);
    }
    out
}

/// Takes the power and toughness that a **group** gives away from what cannot have them (a
/// kindred Equipment among "other Merfolk you control"); the rest of what it gives stays. What an
/// effect turns into a creature (it sets its base) does have them, and so does a card that
/// someone chose by hand: they know what it is now.
fn only_with_pt(p: &Game, active: &[&LinkedEffect], given: &mut Applied) {
    let groups: BTreeSet<u32> = active
        .iter()
        .filter(|e| matches!(e.to, Targets::Group { .. }) && e.gives.changes_pt())
        .map(|e| e.id)
        .collect();
    given.0.retain(|id, effects| {
        let without = p.cards.get(id).is_some_and(|c| !filter::can_have_pt(c))
            && effects.iter().all(|a| a.base.is_none());
        if without {
            effects.retain_mut(|a| {
                if !groups.contains(&a.effect) {
                    return true;
                }
                (a.power, a.toughness) = (0, 0);
                !a.is_empty()
            });
        }
        !effects.is_empty()
    });
}

fn looks_at_pt(to: &Targets) -> bool {
    matches!(to, Targets::Group { filter, .. } if filter.looks_at_pt())
}

/// The effects on combat that a player has from the linked effects now.
pub fn player_effects(p: &Game, player: PlayerId) -> Vec<PlayerEffect> {
    p.linked
        .iter()
        .filter(|e| !e.gives.player_effects.is_empty() && is_active(p, e))
        .filter(|e| {
            let me = controller_of(p, e.source, e.controller);
            e.gives.players.reaches(p, me, player)
        })
        .flat_map(|e| {
            e.gives
                .player_effects
                .iter()
                .filter_map(|x| PlayerEffect::parse(x))
        })
        .collect()
}

/// The power and toughness of a card with everything on it: the printed one or the base a
/// linked effect sets, plus its counters, its bonuses and the linked ones; the one fixed by hand
/// overrides it all.
pub fn pt(c: &Card, applied: &Applied) -> Option<(i32, i32)> {
    if applied.of(c.id).is_empty() {
        return printed_pt(c, None, (0, 0));
    }
    printed_pt(c, applied.base(c.id), applied.bonus(c.id))
}

/// The effect that a request would be if it were linked now by `me` (without checking it).
fn as_if_linked(p: &Game, me: PlayerId, e: &NewEffect) -> LinkedEffect {
    let source = e.source.and_then(|id| p.cards.get(&id));
    LinkedEffect {
        // The last one: it does not get ahead of the ones there are.
        id: u32::MAX,
        author: me,
        source: e.source,
        source_face: source.map_or(0, |c| c.face),
        source_face_down: source.is_some_and(|c| c.face_down),
        controller: source.map_or(me, |c| c.controller),
        gives: e.gives.clone(),
        to: e.to.clone(),
        lasts: e.lasts,
        condition: e.condition.clone(),
        paused: false,
        offer: e.offer,
    }
}

/// The cards that a new effect would reach now, whether or not its condition is met: what
/// `NewEffect.snapshot` keeps. 🛑 `apply` uses it, so what it answers for an event already saved
/// cannot change: what is left out is decided before (`left_out`, in `resolve`).
pub fn reach_of(p: &Game, me: PlayerId, e: &NewEffect) -> Vec<CardId> {
    reached(p, &as_if_linked(p, me, e), &applied(p))
}

/// The cards of its group that a new effect does nothing to, because it gives power and toughness
/// and they cannot have them. A snapshot leaves them out even if it also gives something else:
/// from then on it is a list of cards, and the numbers would reach them.
pub fn left_out(p: &Game, me: PlayerId, e: &NewEffect) -> Vec<CardId> {
    let g = &e.gives;
    let only_pt = Gives {
        power: None,
        toughness: None,
        ..g.clone()
    }
    .is_empty();
    if !matches!(e.to, Targets::Group { .. })
        || g.base.is_some()
        || !g.changes_pt()
        || !(only_pt || e.snapshot)
    {
        return Vec::new();
    }
    let now = applied(p);
    reached(p, &as_if_linked(p, me, e), &now)
        .into_iter()
        .filter(|id| {
            now.base(*id).is_none() && p.cards.get(id).is_some_and(|c| !filter::can_have_pt(c))
        })
        .collect()
}

/// The cards that a new effect would do something to now: what the screen says before linking it.
pub fn would_reach(p: &Game, me: PlayerId, e: &NewEffect) -> Vec<CardId> {
    let out = left_out(p, me, e);
    let mut cards = reach_of(p, me, e);
    cards.retain(|id| !out.contains(id));
    cards
}

/// Asks something of the table as a request finds it: one that changes an effect in force
/// (`Action::LinkEdit`), as if that effect were not there yet and in the name of whoever
/// controls it.
pub fn asked_over<T>(
    p: &Game,
    me: PlayerId,
    editing: Option<u32>,
    ask: impl FnOnce(&Game, PlayerId) -> T,
) -> T {
    let Some(old) = editing.and_then(|id| p.linked.iter().find(|e| e.id == id)) else {
        return ask(p, me);
    };
    let mut without = p.clone();
    without.linked.retain(|e| e.id != old.id);
    ask(&without, old.controller)
}

/// Whether a card can have power and toughness as it is now: what a group effect on creatures
/// is about.
pub fn can_fight(c: &Card) -> bool {
    filter::can_have_pt(c)
}

/// The source of an effect, if it is still on the battlefield.
pub fn source_there(p: &Game, e: &LinkedEffect) -> Option<CardId> {
    e.source
        .filter(|id| p.location(*id).is_some_and(|(z, _)| z.is_battlefield()))
}

/// What it gives with every amount already counted.
pub fn counted_now(p: &Game, me: PlayerId, e: &NewEffect) -> Gives {
    let me = controller_of(p, e.source, me);
    let now = |a: &Amount| Amount::fixed(a.value(p, me, e.source));
    let g = &e.gives;
    Gives {
        power: g.power.as_ref().map(now),
        toughness: g.toughness.as_ref().map(now),
        base: g.base.as_ref().map(|(a, b)| (now(a), now(b))),
        ..g.clone()
    }
}

/// Whether what a new effect asks for makes sense (the engine's `apply` also checks that the
/// cards exist).
pub fn is_sound(e: &NewEffect) -> bool {
    let g = &e.gives;
    let name = |s: &String| {
        let n = s.trim().chars().count();
        n > 0 && n <= 30
    };
    let amounts = [&g.power, &g.toughness]
        .into_iter()
        .flatten()
        .chain(g.base.iter().flat_map(|(a, b)| [a, b]))
        .all(Amount::is_sound);
    let needs_source = e.lasts.needs_source()
        || matches!(e.to, Targets::AttachedTo | Targets::Source | Targets::Pair)
        || matches!(
            e.condition,
            Some(
                Condition::SourceTapped
                    | Condition::SourceUntapped
                    | Condition::SourceCounters { .. }
            )
        );
    let targets = match &e.to {
        Targets::Cards { cards } => !cards.is_empty() && cards.len() <= MAX_TARGETS,
        Targets::Group { filter, except } => filter.is_sound() && except.len() <= MAX_TARGETS,
        Targets::AttachedTo | Targets::Source | Targets::Pair => true,
        Targets::Nobody => !g.player_effects.is_empty(),
    };
    let condition = match &e.condition {
        Some(Condition::AtLeast { n, filter }) => *n <= 1_000 && filter.is_sound(),
        Some(Condition::SourceCounters { kind, n }) => *n <= 1_000 && name(kind),
        _ => true,
    };
    !g.is_empty()
        && amounts
        && targets
        && condition
        && (!needs_source || e.source.is_some())
        // A living group chosen by its power cannot change it; one taken as it is now can.
        && (e.snapshot || !(looks_at_pt(&e.to) && g.changes_pt()))
        && g.traits.len() <= MAX_GIVEN
        && g.traits.iter().all(name)
        && g.counters.len() <= MAX_GIVEN
        && g.counters
            .iter()
            .all(|(k, v)| name(k) && !is_pt_kind(k) && *v != 0 && v.unsigned_abs() <= 1_000_000)
        && g.player_effects.len() <= MAX_GIVEN
        && g.player_effects
            .iter()
            .all(|x| name(x) && PlayerEffect::parse(x).is_some())
}

/// A power and toughness kind (`+1/+1`, `-0/-1`…).
fn is_pt_kind(kind: &str) -> bool {
    crate::combat::signed_pair(kind).is_some()
}
