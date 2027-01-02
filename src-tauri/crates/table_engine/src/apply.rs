//! **Applying an event**: from a resolved event to the new game.
//!
//! 🛑 It is total: over the network, a guest applies whatever the host sends, and that is
//! outside input too. Nothing is indexed with `[]` and everything named is checked. Work
//! is done on a copy and the game is only changed if everything went well: an `Err`
//! leaves it as it was (the guest then asks for a new snapshot).
//!
//! No clock or outside randomness: the time arrives in the event and the randomness
//! comes from its seed (`Change::Action::random`).

use std::collections::{BTreeMap, BTreeSet};

use crate::action::{
    Action, Change, Designation, Destination, DestinationZone, DigMode, DigRest, DiscardMode,
    Event, ExileMode, MoveStyle, PlanarFace, Position, PtRow, ResolveMode, Side, TokenSource,
};
use crate::combat::effects;
use crate::error::Rejection;
use crate::ghosts::{
    self, FacedTurn, GhostAttack, GhostBlock, GhostBoard, GhostClash, GhostTurn, GhostsDo,
    GhostsStep,
};
use crate::ids::{CardId, PlayerId};
use crate::linked::{
    self, settle, HeldCard, Hold, HoldKind, Lasts, LinkedEffect, NewEffect, OfferDoes, Targets,
};
use crate::loyalty;
use crate::model::{
    Arrow, ArrowKind, Card, CardInfo, CardOrigin, Elimination, Endpoint, Game, GhostLife, ImageRef,
    Marker, Note, Player, Pos, ReminderMoment, SharedZone, Signal, TableStep, TurnControlMode,
    Visibility, Zone, ZoneRef, MAX_GHOSTS, MAX_POS, TEMP_PREFIX,
};
use crate::random::Rng;
use crate::sparring::{Decision, LoggedReaction, ReactionKind};

/// Caps: anything beyond this is not a game, it is a mistake or abuse.
pub const MAX_AMOUNT: u32 = 1_000;
pub const MAX_LOOSE_TOKENS: u32 = 100;
/// How many cards taken out of a pile are looked a free spot for; more would not fit in a row.
const MAX_SIDE_BY_SIDE: usize = 8;
pub const MAX_CHAT_LENGTH: usize = 500;
pub const MAX_LABEL: usize = 20;
pub const MAX_LABELS: usize = 4;
/// How many colors the labels have (the first 7 are the original ones).
pub const LABEL_COLORS: u8 = 16;
pub const MAX_ARROWS: usize = 200;
pub const MAX_MARKERS: usize = 200;
pub const MAX_NOTE_LENGTH: usize = 200;
/// Notes per player.
pub const MAX_NOTES: usize = 30;
pub(crate) const MAX_DELTA: i32 = 1_000_000;
const MAX_TEXT_LENGTH: usize = 200;

/// What changed with an event: the screen only receives that (`view.rs`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    pub cards: BTreeSet<CardId>,
    pub zones: BTreeSet<ZoneRef>,
    pub players: BTreeSet<PlayerId>,
    /// Turn, arrows, markers, notes, designations, ghost, sparring, end…
    pub general: bool,
}

impl Touched {
    /// Everything changed (a restored game).
    pub fn everything(p: &Game) -> Touched {
        Touched {
            cards: p.cards.keys().copied().collect(),
            zones: p.zones.keys().copied().collect(),
            players: p.players.iter().map(|j| j.id).collect(),
            general: true,
        }
    }
}

/// Applies the event. If it does not fit, `Err` and the game does not change.
pub fn apply(p: &mut Game, ev: &Event) -> Result<Touched, Rejection> {
    if ev.seq != p.seq.saturating_add(1) {
        return Err(Rejection::NotAllowed);
    }
    let mut q = p.clone();
    execute(&mut q, ev)?;
    // What each card has from the linked effects, before and after: a source that leaves changes
    // cards that the event does not name. A restored game already comes settled.
    let before = linked::applied(p);
    if !matches!(ev.change, Change::Restore { .. }) {
        settle::settle(&mut q, move_to_battlefield_of)?;
    }
    let after = linked::applied(&q);
    if !matches!(ev.change, Change::Restore { .. }) {
        settle::note_deaths(p, &before, &mut q, &after);
    }
    q.seq = ev.seq;
    let t = differences(p, &before, &q, &after);
    *p = q;
    Ok(t)
}

fn differences(a: &Game, a_has: &linked::Applied, b: &Game, b_has: &linked::Applied) -> Touched {
    let mut t = Touched::default();
    if !(a.linked.is_empty() && b.linked.is_empty()) {
        for id in a_has.cards().chain(b_has.cards()) {
            if a_has.of(*id) != b_has.of(*id) {
                t.cards.insert(*id);
            }
        }
    }
    if b.variants.combat {
        let (was, is) = (effects::given(a, a_has), effects::given(b, b_has));
        for id in was.keys().chain(is.keys()) {
            if was.get(id) != is.get(id) {
                t.cards.insert(*id);
            }
        }
    }
    for (id, c) in &b.cards {
        if a.cards.get(id) != Some(c) {
            t.cards.insert(*id);
        }
    }
    for id in a.cards.keys() {
        if !b.cards.contains_key(id) {
            t.cards.insert(*id);
        }
    }
    for (z, v) in &b.zones {
        if a.zones.get(z) != Some(v) {
            t.zones.insert(*z);
        }
    }
    for z in a.zones.keys() {
        if !b.zones.contains_key(z) {
            t.zones.insert(*z);
        }
    }
    for j in &b.players {
        if a.player(j.id) != Some(j) {
            t.players.insert(j.id);
        }
    }
    t.general = a.turn != b.turn
        || a.arrows != b.arrows
        || a.markers != b.markers
        || a.notes != b.notes
        || a.designations != b.designations
        || a.paused != b.paused
        || a.ghost != b.ghost
        || a.extra_ghosts != b.extra_ghosts
        || a.sparring != b.sparring
        || a.mulligan != b.mulligan
        || a.end != b.end
        || a.teams != b.teams
        || a.combat_deaths != b.combat_deaths
        || a.linked != b.linked
        || a.holds != b.holds
        || a.pairs != b.pairs
        || a.faced != b.faced
        // Whether each effect counts now (`GeneralView.linked`) depends on the rest of the table.
        || a.linked
            .iter()
            .zip(&b.linked)
            .any(|(x, y)| linked::is_active(a, x) != linked::is_active(b, y))
        || a.players.len() != b.players.len();
    // With the combat assistance and a combat going on, the proposal (in `general`) depends on
    // the cards and the players' effects: anything that changes them changes it.
    let fighting = b.variants.combat && b.arrows.iter().any(|f| f.kind == ArrowKind::Attack);
    if fighting && (!t.cards.is_empty() || !t.players.is_empty()) {
        t.general = true;
    }
    // Whoever controls a turn sees that player's hand and face-down cards: when control starts
    // or ends, what each viewer knows of those zones changes without the cards changing.
    let control = |g: &Game| g.turn.controller.map(|c| (c, g.turn.active));
    if control(a) != control(b) {
        for (_, j) in [control(a), control(b)].into_iter().flatten() {
            t.players.insert(j);
            t.zones.insert(ZoneRef::from(j, Zone::Battlefield));
        }
    }
    t
}

struct Ctx {
    /// What the ghosts that fight do with this action (`Change::Action::ghosts`).
    ghosts: Option<GhostsDo>,
    actor: Option<PlayerId>,
    t_ms: u64,
    random: Option<Rng>,
}

impl Ctx {
    fn actor(&self) -> Result<PlayerId, Rejection> {
        self.actor.ok_or(Rejection::NotAllowed)
    }

    fn random(&mut self) -> Result<&mut Rng, Rejection> {
        self.random.as_mut().ok_or(Rejection::NotAllowed)
    }
}

fn execute(q: &mut Game, ev: &Event) -> Result<(), Rejection> {
    match &ev.change {
        Change::Action {
            action,
            random,
            dealt_damage,
            ghosts,
        } => {
            if ghosts.as_ref().is_some_and(|g| !g.is_sound()) {
                return Err(Rejection::Limit);
            }
            let mut ctx = Ctx {
                ghosts: ghosts.as_deref().cloned(),
                actor: ev.actor.player(),
                t_ms: ev.t_ms,
                random: random.map(Rng::new),
            };
            action_(q, action, &mut ctx, ev.seq)?;
            if !dealt_damage.is_empty() {
                settle::dealt_damage(q, dealt_damage);
                // Their combat is over: with the phases, the turn goes on and the arrow would
                // count again when it ends.
                q.arrows.retain(|f| {
                    f.kind != ArrowKind::Attack
                        || !matches!(f.from, Endpoint::Card(c) if dealt_damage.contains(&c))
                });
            }
            Ok(())
        }
        Change::Dice { rolls, .. } => {
            if rolls.is_empty()
                || rolls.len() > 200
                || rolls
                    .iter()
                    .any(|t| t.value == 0 || t.faces == 0 || t.value > t.faces)
            {
                return Err(Rejection::Limit);
            }
            Ok(())
        }
        Change::Coins { coin_flips, .. } => {
            if coin_flips.is_empty() || coin_flips.len() > 200 {
                return Err(Rejection::Limit);
            }
            Ok(())
        }
        Change::PlanarDie { cost, .. } => {
            if *cost != q.turn.planar_rolls {
                return Err(Rejection::NotAllowed);
            }
            q.turn.planar_rolls = q.turn.planar_rolls.saturating_add(1);
            Ok(())
        }
        Change::Restore { game, .. } => {
            *q = (**game).clone();
            Ok(())
        }
        Change::Sparring { reaction } => {
            if reaction.id != ev.seq || reaction.target.iter().any(|c| !q.cards.contains_key(c)) {
                return Err(Rejection::NotFound);
            }
            let round = q.turn.round;
            // A ghost that fights pays for it with the mana it had left.
            if let Some(seat) = reaction.seat {
                let b = board_at(q, seat)?;
                b.spent = b.spent.saturating_add(reaction.paid);
            }
            q.sparring.reactions.push(LoggedReaction {
                round,
                reaction: reaction.clone(),
                decision: None,
            });
            Ok(())
        }
    }
}

// ── Helpers ─────────────────────────────────────────────────────────────────

fn card(q: &Game, id: CardId) -> Result<&Card, Rejection> {
    q.cards.get(&id).ok_or(Rejection::NotFound)
}

fn card_mut(q: &mut Game, id: CardId) -> Result<&mut Card, Rejection> {
    q.cards.get_mut(&id).ok_or(Rejection::NotFound)
}

/// A new note by whoever asks, loose or attached to a battlefield card.
fn add_note(
    q: &mut Game,
    author: PlayerId,
    text: &str,
    temporary: bool,
    private: bool,
    card: Option<CardId>,
    reminder: Option<ReminderMoment>,
) -> Result<(), Rejection> {
    let text = note_text(text)?;
    if let Some(c) = card {
        on_the_battlefield(q, c)?;
    }
    if q.notes.iter().filter(|n| n.author == author).count() >= MAX_NOTES {
        return Err(Rejection::Limit);
    }
    let id = q.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
    q.notes.push(Note {
        id,
        author,
        text,
        temporary,
        private,
        card,
        reminder,
    });
    Ok(())
}

/// Notes are only attached to battlefield cards: those in hidden zones cannot be
/// pointed at without saying which card it is.
fn on_the_battlefield(q: &Game, c: CardId) -> Result<(), Rejection> {
    match q.location(c) {
        Some((z, _)) if z.is_battlefield() => Ok(()),
        Some(_) => Err(Rejection::NotAllowed),
        None => Err(Rejection::NotFound),
    }
}

/// A note's text, without leading and trailing spaces.
fn note_text(text: &str) -> Result<String, Rejection> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > MAX_NOTE_LENGTH {
        return Err(Rejection::Limit);
    }
    Ok(t.to_string())
}

fn player_exists(q: &Game, j: PlayerId) -> Result<(), Rejection> {
    q.player(j).map(|_| ()).ok_or(Rejection::NotFound)
}

/// Like `player_exists`, also for a ghost that fights: where a card may be put.
fn seat_exists(q: &Game, j: PlayerId) -> Result<(), Rejection> {
    q.has_seat(j).then_some(()).ok_or(Rejection::NotFound)
}

/// Whose name an action is done in: a player's or, only for what `Action::done_for_a_ghost` says,
/// a ghost's, which is not in `players`.
fn may_act(q: &Game, j: PlayerId, a: &Action) -> Result<(), Rejection> {
    if a.done_for_a_ghost() && q.is_ghost_seat(j) {
        return Ok(());
    }
    player_exists(q, j)
}

fn check_delta(d: i32) -> Result<i32, Rejection> {
    if d.abs() > MAX_DELTA {
        Err(Rejection::Limit)
    } else {
        Ok(d)
    }
}

fn without_repeats(cards: &[CardId]) -> Result<(), Rejection> {
    let s: BTreeSet<_> = cards.iter().collect();
    if s.len() != cards.len() || cards.is_empty() || cards.len() > 1_000 {
        return Err(Rejection::NotAllowed);
    }
    Ok(())
}

fn library(j: PlayerId) -> ZoneRef {
    ZoneRef::from(j, Zone::Library)
}

/// In the library and the decks, "top" is the start of the list; in the rest
/// (graveyard, stack…), the end.
fn top_is_start(z: &ZoneRef) -> bool {
    matches!(
        z,
        ZoneRef::Owned {
            zone: Zone::Library | Zone::Schemes,
            ..
        } | ZoneRef::Common {
            zone: SharedZone::Planes
        }
    )
}

fn on_battlefield(q: &Game, id: CardId) -> Result<PlayerId, Rejection> {
    match q.location(id) {
        Some((
            ZoneRef::Owned {
                player,
                zone: Zone::Battlefield,
            },
            _,
        )) => Ok(player),
        Some(_) => Err(Rejection::NotAllowed),
        None => Err(Rejection::NotFound),
    }
}

fn in_zone(q: &Game, id: CardId, z: &ZoneRef) -> Result<usize, Rejection> {
    match q.location(id) {
        Some((zz, i)) if zz == *z => Ok(i),
        Some(_) => Err(Rejection::NotAllowed),
        None => Err(Rejection::NotFound),
    }
}

fn next_z(q: &Game) -> u32 {
    q.cards
        .values()
        .map(|c| c.z)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn new_id(q: &mut Game) -> Result<CardId, Rejection> {
    let id = CardId(q.next_id);
    q.next_id = q.next_id.checked_add(1).ok_or(Rejection::Limit)?;
    Ok(id)
}

/// Battlefield row for a card (at the center of the card).
fn row(info: &CardInfo) -> u16 {
    if info.is_land {
        8_000
    } else if info.is_creature || info.has_type("creature") {
        1_600
    } else {
        4_800
    }
}

/// A spot on `j`'s battlefield for such a card, without covering anyone.
fn free_pos(q: &Game, j: PlayerId, info: &CardInfo) -> Pos {
    let y = row(info);
    let taken: Vec<Pos> = q
        .zone(&ZoneRef::from(j, Zone::Battlefield))
        .iter()
        .filter_map(|id| q.cards.get(id).and_then(|c| c.pos))
        .collect();
    // Spots 9 % wide, the first one away from the edge: on a wide screen a card takes up
    // 8 % and against the edge it would be cut off.
    for k in 0..11u16 {
        let x = 600 + k * 900;
        let free = taken
            .iter()
            .all(|p| p.x.abs_diff(x) >= 450 || p.y.abs_diff(y) >= 1_200);
        if free {
            return Pos::is_new(x, y);
        }
    }
    // All full: on top of the last one, slightly moved.
    let n = taken.len() as u16;
    Pos::is_new(600 + (n % 40) * 220, y.saturating_add(300))
}

/// Takes a card out of its zone.
fn take(q: &mut Game, id: CardId) -> Result<(ZoneRef, usize), Rejection> {
    let (z, i) = q.location(id).ok_or(Rejection::NotFound)?;
    if let Some(v) = q.zones.get_mut(&z) {
        if i < v.len() {
            v.remove(i);
        }
    }
    Ok((z, i))
}

/// Where a card is put in its new zone.
#[derive(Debug, Clone, Copy)]
enum Spot {
    Top,
    Bottom,
    Index(usize),
    Battlefield(Option<Pos>),
}

/// Moves a card to `a`, with everything that happens when changing zones.
fn move_card(q: &mut Game, id: CardId, a: ZoneRef, spot: Spot) -> Result<(), Rejection> {
    let c = card(q, id)?.clone();
    if a.player().is_some_and(|j| !q.has_seat(j)) {
        return Err(Rejection::NotFound);
    }
    let (from_side, _) = take(q, id)?;
    let same = from_side == a;
    // A commander going back to the command zone, wherever from, has been lost: with the shared
    // tax that is what counts, for all of them (casting one while another lives costs nothing more).
    if !same
        && a.is(Zone::Command)
        && c.is_a_commander()
        && q.options.assists.automatic_tax
        && q.shares_tax(c.owner)
    {
        add_shared_tax(q, c.owner, 1)?;
    }
    let mut c = c;
    if from_side.is_battlefield() && !a.is_battlefield() {
        c.clear_battlefield_state();
        release_from_battlefield(q, id);
    }
    if !same {
        c.view_for = Visibility::Nobody;
        c.face_down = false;
        c.grouped_under = None;
        c.entered_round = q.turn.round;
        for o in q.cards.values_mut() {
            if o.grouped_under == Some(id) && !from_side.is_battlefield() {
                o.grouped_under = None;
            }
        }
        if from_side.is_battlefield() && a.is_battlefield() {
            // From one battlefield to another: it changes controller, it stays in play.
            c.attached_to = None;
        }
    }
    // Tokens and abilities only exist on the battlefield and on the stack.
    let stack = ZoneRef::common(SharedZone::Stack);
    if (c.is_token && !a.is_battlefield() && a != stack) || (c.ability.is_some() && a != stack) {
        q.cards.remove(&id);
        q.arrows.retain(|f| !touches_card(f, id));
        q.combat_deaths.retain(|x| *x != id);
        return Ok(());
    }
    // A ghost has neither hand nor library of cards: only how many of each kind.
    if let ZoneRef::Owned { player, zone } = a {
        let kept = matches!(zone, Zone::Battlefield | Zone::Graveyard | Zone::Exile);
        if !kept && q.is_ghost_seat(player) {
            if let Some(b) = ghost_at(q, player).and_then(|g| g.board.as_mut()) {
                let kinds = if zone == Zone::Hand {
                    &mut b.hand
                } else {
                    &mut b.library
                };
                kinds.put_back(&c.origin.info);
            }
            q.cards.remove(&id);
            q.arrows.retain(|f| !touches_card(f, id));
            q.combat_deaths.retain(|x| *x != id);
            return Ok(());
        }
    }
    if a.is_battlefield() {
        let Some(new_card) = a.player() else {
            return Err(Rejection::NotFound);
        };
        let before = c.pos;
        let pos = match spot {
            Spot::Battlefield(Some(p)) => p,
            _ if same => before.unwrap_or_else(|| free_pos(q, new_card, &c.origin.info)),
            _ => free_pos(q, new_card, &c.origin.info),
        };
        c.controller = new_card;
        c.pos = Some(pos);
        c.z = next_z(q);
        if !from_side.is_battlefield() && q.options.assists.counters_on_enter && !c.face_down {
            counters_on_enter(&mut c);
        }
        // What is grouped under it (a pile of cards) goes with it.
        if same {
            for o in q.cards.values_mut() {
                if o.grouped_under == Some(id) {
                    o.pos = Some(pos);
                }
            }
        }
    } else {
        c.pos = None;
        c.controller = c.owner;
    }
    let v = q.zones.entry(a).or_default();
    let i = match spot {
        Spot::Index(i) => i.min(v.len()),
        Spot::Top if top_is_start(&a) => 0,
        Spot::Bottom if !top_is_start(&a) => 0,
        _ => v.len(),
    };
    v.insert(i, id);
    q.cards.insert(id, c);
    Ok(())
}

/// Adds to the times a commander counts for its tax; it never goes below 0.
fn add_cast_count(j: &mut Player, commander: CardId, d: i32) {
    let v = j.cast_count.entry(commander).or_insert(0);
    *v = (i64::from(*v) + i64::from(d)).clamp(0, 1_000) as u32;
    if *v == 0 {
        j.cast_count.remove(&commander);
    }
}

/// The shared tax: the same change for each of the player's commanders.
fn add_shared_tax(q: &mut Game, owner: PlayerId, d: i32) -> Result<(), Rejection> {
    let commanders = q.commanders_of(owner);
    let j = q.player_mut(owner).ok_or(Rejection::NotFound)?;
    for id in commanders {
        add_cast_count(j, id, d);
    }
    Ok(())
}

/// A battlefield card moves to `new_card`'s battlefield (changes controller) with its own
/// things on it: its counters, and whatever is attached to or piled on it and was
/// controlled by whoever controlled it (equipment, auras, a pile), which stays attached
/// or piled. Other people's things stay where they are, attached from their
/// battlefield. Face down stays face down, and only its new controller sees it.
fn move_to_battlefield_of(q: &mut Game, id: CardId, new_card: PlayerId) -> Result<(), Rejection> {
    let before = on_battlefield(q, id)?;
    if before == new_card {
        return Ok(());
    }
    // It leaves the combat (506.4). Only with the ghosts that fight: games already played keep
    // their arrows as they were.
    if q.variants.ghosts.is_some() {
        q.arrows
            .retain(|f| f.kind == ArrowKind::Target || !touches_card(f, id));
    }
    let c = card(q, id)?;
    let (pos, face_down) = (c.pos, c.face_down);
    let theirs = q.zone(&ZoneRef::from(before, Zone::Battlefield)).to_vec();
    let with: Vec<(CardId, Option<CardId>, Option<CardId>)> = theirs
        .into_iter()
        .filter_map(|h| {
            let o = q.cards.get(&h)?;
            ((o.attached_to == Some(id) || o.grouped_under == Some(id)) && h != id).then_some((
                h,
                o.attached_to,
                o.grouped_under,
            ))
        })
        .collect();
    move_card(
        q,
        id,
        ZoneRef::from(new_card, Zone::Battlefield),
        Spot::Battlefield(pos),
    )?;
    if face_down {
        let c = card_mut(q, id)?;
        c.face_down = true;
        c.view_for = Visibility::Players(vec![new_card]);
    }
    for (h, attached_to, grouped_under) in with {
        let p = card(q, h)?.pos;
        move_card(
            q,
            h,
            ZoneRef::from(new_card, Zone::Battlefield),
            Spot::Battlefield(p),
        )?;
        let o = card_mut(q, h)?;
        o.attached_to = attached_to;
        o.grouped_under = grouped_under;
    }
    Ok(())
}

/// What happens to the rest of the table when a card leaves the battlefield.
fn release_from_battlefield(q: &mut Game, id: CardId) {
    // The base of a pile of tokens that are not alike: the next one takes its place, or those left
    // would be one on top of another with nothing to say so.
    let next = q.cards.get(&id).filter(|c| c.is_token).and_then(|gone| {
        q.cards
            .values()
            .find(|o| o.grouped_under == Some(id) && is_same_token(gone, o))
            .map(|o| o.id)
    });
    for o in q.cards.values_mut() {
        if o.attached_to == Some(id) {
            o.attached_to = None;
        }
        if o.grouped_under == Some(id) {
            o.grouped_under = next.filter(|n| *n != o.id);
        }
    }
    q.arrows.retain(|f| !touches_card(f, id));
    q.combat_deaths.retain(|x| *x != id);
    // A note attached to the card stays, loose.
    for n in q.notes.iter_mut() {
        if n.card == Some(id) {
            n.card = None;
        }
    }
}

fn touches_card(f: &Arrow, id: CardId) -> bool {
    f.from == Endpoint::Card(id) || f.to == Endpoint::Card(id)
}

fn counters_on_enter(c: &mut Card) {
    if let Some(l) = c
        .origin
        .info
        .loyalty
        .as_deref()
        .and_then(|l| l.trim().parse::<i32>().ok())
    {
        c.counters.insert("loyalty".into(), l);
    }
    if c.origin.info.is_saga() {
        c.counters.insert("lore".into(), 1);
    }
}

/// The zone of a destination for this card: the battlefield can be someone else's; the
/// rest, always the owner's.
fn destination_zone(c: &Card, d: &Destination, actor: PlayerId) -> ZoneRef {
    match d.zone {
        DestinationZone::Owned(Zone::Battlefield) => {
            ZoneRef::from(d.player.unwrap_or(actor), Zone::Battlefield)
        }
        DestinationZone::Owned(z) => ZoneRef::from(c.owner, z),
        DestinationZone::Common(z) => ZoneRef::common(z),
    }
}

fn shuffle_zone(q: &mut Game, z: &ZoneRef, random: &mut Rng) {
    if let Some(v) = q.zones.get_mut(z) {
        random.shuffle(v);
        let ids = v.clone();
        for id in ids {
            if let Some(c) = q.cards.get_mut(&id) {
                c.view_for = Visibility::Nobody;
            }
        }
    }
}

fn top_of(q: &Game, z: &ZoneRef) -> Option<CardId> {
    let v = q.zone(z);
    if top_is_start(z) {
        v.first().copied()
    } else {
        v.last().copied()
    }
}

fn draw(q: &mut Game, j: PlayerId, n: u32) -> Result<u32, Rejection> {
    let mut drawn = 0;
    for _ in 0..n {
        let Some(id) = top_of(q, &library(j)) else {
            break;
        };
        // To the hand, at the end (its "top").
        move_card(q, id, ZoneRef::from(j, Zone::Hand), Spot::Top)?;
        drawn += 1;
    }
    Ok(drawn)
}

/// What the actor may touch about a card (their permissions are checked by
/// `resolve.rs`; here only that it exists).
fn every<F>(q: &mut Game, cards: &[CardId], mut f: F) -> Result<(), Rejection>
where
    F: FnMut(&mut Card) -> Result<(), Rejection>,
{
    without_repeats(cards)?;
    for id in cards {
        f(card_mut(q, *id)?)?;
    }
    Ok(())
}

fn check_pt(value: Option<(i32, i32)>) -> Result<(), Rejection> {
    if let Some((x, y)) = value {
        check_delta(x)?;
        check_delta(y)?;
    }
    Ok(())
}

/// Puts a row of the power and toughness; without a value, it is cleared.
fn set_pt(c: &mut Card, row: PtRow, value: Option<(i32, i32)>) {
    match row {
        PtRow::Others => c.pt.others = value.unwrap_or((0, 0)),
        PtRow::UntilEndOfTurn => c.pt.until_end_of_turn = value.unwrap_or((0, 0)),
        PtRow::Fixed => c.pt.fixed = value,
    }
}

fn life(q: &mut Game, j: PlayerId, delta: i32) -> Result<(), Rejection> {
    let delta = check_delta(delta)?;
    // The lifelink of a ghost's creature.
    if let Some(g) = ghost_at(q, j) {
        g.life = g.life.saturating_add(delta);
        return Ok(());
    }
    let team = q.team_of(j);
    if let Some(e) = team.and_then(|e| q.teams.iter_mut().find(|x| x.id == e)) {
        if let Some(v) = e.shared_life.as_mut() {
            *v = v.saturating_add(delta);
            return Ok(());
        }
    }
    let x = q.player_mut(j).ok_or(Rejection::NotFound)?;
    x.life = x.life.saturating_add(delta);
    Ok(())
}

/// The next living seat after `from_side` and whether that starts a new round: the round
/// changes when passing the first player's seat (alive or not), not seat 0, which is
/// just the first in the list.
fn next_seat(q: &Game, from_side: PlayerId) -> Option<(PlayerId, bool)> {
    let n = q.players.len();
    let i = q.players.iter().position(|j| j.id == from_side)?;
    let first = q.players.iter().position(|j| j.id == q.turn.first);
    let mut lap = false;
    for k in 1..=n {
        let pos = (i + k) % n;
        let jj = q.players.get(pos)?;
        lap |= Some(pos) == first;
        if jj.eliminated.is_none() {
            return Some((jj.id, lap));
        }
    }
    None
}

/// One more of every kind of counter that each card and each player already has (not the
/// temporary ones, nor speed, which is not a counter). A negative amount is the net of opposite
/// counters (a «+1/+1» at −1 is one −1/−1), so it grows away from zero.
fn one_more(v: i32) -> i32 {
    let next = if v < 0 {
        v.saturating_sub(1)
    } else {
        v.saturating_add(1)
    };
    next.clamp(-MAX_DELTA, MAX_DELTA)
}

fn proliferate(q: &mut Game, cards: &[CardId], players: &[PlayerId]) -> Result<(), Rejection> {
    for id in cards {
        card_mut(q, *id)?;
    }
    for j in players {
        player_exists(q, *j)?;
    }
    for id in cards {
        let c = card_mut(q, *id)?;
        for (kind, v) in c.counters.iter_mut() {
            if !kind.starts_with(TEMP_PREFIX) {
                *v = one_more(*v);
            }
        }
    }
    for j in players {
        let p = q.player_mut(*j).ok_or(Rejection::NotFound)?;
        if p.poison > 0 {
            p.poison = p.poison.saturating_add(1);
        }
        for (kind, v) in p.counters.iter_mut() {
            if kind != "speed" {
                *v = one_more(*v);
            }
        }
    }
    Ok(())
}

/// Untaps what `j` controls, except what does not untap (by hand or by a linked effect).
fn untap_battlefield(q: &mut Game, j: PlayerId) {
    let applied = linked::applied(q);
    for id in q.zone(&ZoneRef::from(j, Zone::Battlefield)).to_vec() {
        if let Some(c) = q.cards.get_mut(&id) {
            if !c.does_not_untap && c.controller == j && !applied.no_untap(id) {
                c.tapped = false;
            }
        }
    }
}

/// The helpers at the start of the turn.
fn start_turn(q: &mut Game, j: PlayerId) -> Result<(), Rejection> {
    // Whoever was promised this player's turn (Mindslaver, Emrakul) controls it now, if they
    // are still playing; nobody else's control goes on into another turn.
    q.turn.controller = None;
    // A new turn, whoever's: every planeswalker can use a loyalty ability again.
    for c in q.cards.values_mut() {
        c.loyalty_used = false;
    }
    if let Some(i) = q.turn.next_controllers.iter().position(|(p, _)| *p == j) {
        let (_, c) = q.turn.next_controllers.remove(i);
        if q.player(c).is_some_and(|x| x.eliminated.is_none()) {
            q.turn.controller = Some(c);
        }
    }
    // With the optional phases, each turn starts at the first step (the first one too and the
    // first of "Another game").
    if q.variants.steps {
        q.turn.step = Some(TableStep::Beginning);
    }
    settle::turn_starts(q, j, move_to_battlefield_of)?;
    if q.options.assists.untap_at_start {
        untap_battlefield(q, j);
        settle::untapped(q, j);
    }
    let first_turn = q.turn.number == 1;
    if q.options.assists.draw_at_start && !(first_turn && q.options.first_player_skips_draw) {
        draw(q, j, 1)?;
    }
    Ok(())
}

/// The end of the player's turn: what lasted until now is over.
fn turn_ends(q: &mut Game) -> Result<(), Rejection> {
    // What was stolen "until end of turn" goes back (if whoever had it is still at the table).
    let borrowed: Vec<(CardId, PlayerId)> = q
        .cards
        .values()
        .filter_map(|c| c.return_to.map(|j| (c.id, j)))
        .collect();
    for (id, j) in borrowed {
        if q.has_seat(j) && on_battlefield(q, id).is_ok() {
            move_to_battlefield_of(q, id, j)?;
        }
        card_mut(q, id)?.return_to = None;
    }
    for c in q.cards.values_mut() {
        c.pt.until_end_of_turn = (0, 0);
        c.counters.retain(|kind, _| !kind.starts_with(TEMP_PREFIX));
        c.keywords
            .retain(|keyword| !keyword.starts_with(TEMP_PREFIX));
    }
    for j in q.players.iter_mut() {
        j.combat_effects.retain(|e| !e.starts_with(TEMP_PREFIX));
    }
    settle::end_of_turn(q, move_to_battlefield_of)?;
    q.notes.retain(|n| !n.temporary);
    q.arrows.clear();
    q.combat_deaths.clear();
    Ok(())
}

/// The player's turn ends and the ghosts play their cards. Returns the cards that were there
/// before: the creatures among them can attack. `ghosts::turn` uses it on a copy to decide the
/// attack, so that it sees exactly what there will be.
pub(crate) fn ghosts_play(
    q: &mut Game,
    turns: &[GhostTurn],
) -> Result<BTreeSet<CardId>, Rejection> {
    turn_ends(q)?;
    let since_before = q.cards.keys().copied().collect();
    for t in turns {
        ghost_turn(q, t)?;
    }
    Ok(since_before)
}

fn pass_turn(q: &mut Game, t_ms: u64, ghosts: Option<GhostsDo>) -> Result<(), Rejection> {
    if q.mulligan.is_some() {
        return Err(Rejection::NotAllowed);
    }
    match ghosts {
        Some(GhostsDo::Turn {
            turns,
            attacks,
            clashes,
            tapped,
        }) => {
            // They play once per turn: the second time it is only the player's that starts.
            if q.turn.ghosts.is_some() {
                return Err(Rejection::NotAllowed);
            }
            ghosts_play(q, &turns)?;
            ghosts_attack(q, attacks, clashes, &tapped)?;
            if q.turn.ghosts.is_some() {
                return Ok(());
            }
        }
        _ => turn_ends(q)?,
    }
    q.turn.ghosts = None;
    let (next, lap) = if q.turn.extra.is_empty() {
        next_seat(q, q.turn.active).ok_or(Rejection::NotAllowed)?
    } else {
        (q.turn.extra.remove(0), false)
    };
    if lap {
        q.turn.round = q.turn.round.saturating_add(1);
    }
    q.turn.number = q.turn.number.saturating_add(1);
    q.turn.active = next;
    q.turn.since_ms = t_ms;
    q.turn.paused_ms = 0;
    q.turn.planar_rolls = 0;
    start_turn(q, next)
}

/// The attack of the ghosts, as the event says it (`ghosts::attack` decided it). With somebody
/// attacking the player, the turn waits (`Turn::ghosts`).
fn ghosts_attack(
    q: &mut Game,
    attacks: Vec<GhostAttack>,
    clashes: Vec<GhostClash>,
    tapped: &[CardId],
) -> Result<(), Rejection> {
    for id in tapped {
        if !q.is_ghost_seat(on_battlefield(q, *id)?) {
            return Err(Rejection::NotPermitted);
        }
        card_mut(q, *id)?.tapped = true;
    }
    for c in &clashes {
        board_at(q, c.from)?;
        let damage = check_delta(c.damage)?.max(0);
        let g = ghost_at(q, c.to).ok_or(Rejection::NotFound)?;
        if c.hurts {
            g.life = g.life.saturating_sub(damage);
        }
        for id in &c.dead {
            let at = on_battlefield(q, *id)?;
            if at != c.from && at != c.to {
                return Err(Rejection::NotPermitted);
            }
            let c = card_mut(q, *id)?;
            if c.amount > 1 {
                // A pile of tokens stands for all of them: only one dies.
                c.amount -= 1;
                continue;
            }
            let owner = c.owner;
            move_card(q, *id, ZoneRef::from(owner, Zone::Graveyard), Spot::Top)?;
        }
    }
    let me = q.turn.active;
    let mut coming = 0i32;
    for a in &attacks {
        if !q.is_ghost_seat(on_battlefield(q, a.card)?) {
            return Err(Rejection::NotPermitted);
        }
        match a.to {
            Endpoint::Player(j) => {
                player_exists(q, j)?;
                coming = coming.saturating_add(check_delta(a.damage)?.max(0));
            }
            Endpoint::Card(c) => {
                on_battlefield(q, c)?;
            }
            Endpoint::Ghost | Endpoint::OtherGhost(_) => return Err(Rejection::NotPermitted),
        }
        q.arrows.push(Arrow {
            from: Endpoint::Card(a.card),
            to: a.to,
            kind: ArrowKind::Attack,
            // The player corrects it like their own: no one else is at the table.
            of_player: me,
        });
    }
    for g in q.ghost.iter_mut().chain(&mut q.extra_ghosts) {
        if let Some(b) = g.board.as_mut() {
            b.hurt = 0;
        }
    }
    if q.faced.len() < MAX_FACED {
        q.faced.push(FacedTurn {
            turn: q.turn.number,
            coming,
            taken: 0,
        });
    }
    if !attacks.is_empty() {
        if q.variants.steps {
            q.turn.step = Some(TableStep::End);
        }
        q.turn.ghosts = Some(GhostsStep { attacks, clashes });
    }
    Ok(())
}

/// The ghost that sits there, if it fights.
fn ghost_at(q: &mut Game, seat: PlayerId) -> Option<&mut GhostLife> {
    q.ghost
        .iter_mut()
        .chain(&mut q.extra_ghosts)
        .find(|g| g.board.as_ref().is_some_and(|b| b.seat == seat))
}

fn board_at(q: &mut Game, seat: PlayerId) -> Result<&mut GhostBoard, Rejection> {
    ghost_at(q, seat)
        .and_then(|g| g.board.as_mut())
        .ok_or(Rejection::NotFound)
}

/// The turn of a ghost that fights, as the event says it (`ghosts::turn` decided it).
fn ghost_turn(q: &mut Game, t: &GhostTurn) -> Result<(), Rejection> {
    board_at(q, t.seat)?;
    if t.out {
        return ghost_leaves(q, t.seat);
    }
    settle::turn_starts(q, t.seat, move_to_battlefield_of)?;
    untap_battlefield(q, t.seat);
    settle::untapped(q, t.seat);
    for id in &t.tapped {
        // What is no longer there taps for nothing.
        if let Some(c) = q.cards.get_mut(id).filter(|c| c.controller == t.seat) {
            c.tapped = true;
        }
    }
    let b = board_at(q, t.seat)?;
    b.turns = b.turns.saturating_add(1);
    b.lands = b
        .lands
        .saturating_add(u8::from(t.land))
        .min(ghosts::MAX_KIND);
    b.rocks = b.rocks.saturating_add(t.rocks).min(ghosts::MAX_KIND);
    b.spent = t.spent;
    b.hand = t.hand;
    b.library = t.library;
    for c in &t.creatures {
        let id = new_id(q)?;
        let origin = ghosts::creatures::origin(c);
        enter_from_outside(q, Card::is_new(id, t.seat, origin), t.seat, None)?;
    }
    Ok(())
}

/// A ghost that is out or is removed: what it owned leaves the game with it, and what it had of
/// others goes back to them.
fn ghost_leaves(q: &mut Game, seat: PlayerId) -> Result<(), Rejection> {
    for id in q.zone(&ZoneRef::from(seat, Zone::Battlefield)).to_vec() {
        let owner = card(q, id)?.owner;
        if owner != seat && q.has_seat(owner) {
            move_to_battlefield_of(q, id, owner)?;
        }
    }
    let gone: BTreeSet<CardId> = q
        .cards
        .values()
        .filter(|c| c.owner == seat || c.controller == seat)
        .map(|c| c.id)
        .collect();
    for id in &gone {
        release_from_battlefield(q, *id);
        q.cards.remove(id);
    }
    // Its zones stay, empty: a patch only says what a zone has, never that there is no zone.
    for v in q.zones.values_mut() {
        v.retain(|id| !gone.contains(id));
    }
    Ok(())
}

/// `Action::GhostBlocks`: the blocks the event brings, instead of the ones it had.
fn ghost_blocks(
    q: &mut Game,
    me: PlayerId,
    ghost: Endpoint,
    blocks: &[GhostBlock],
) -> Result<(), Rejection> {
    let seat = ghosts::seat_of(q, ghost).ok_or(Rejection::NotFound)?;
    for b in blocks {
        on_battlefield(q, b.attacker)?;
        if on_battlefield(q, b.blocker)? != seat {
            return Err(Rejection::NotPermitted);
        }
    }
    let theirs = q.zone(&ZoneRef::from(seat, Zone::Battlefield)).to_vec();
    q.arrows.retain(|f| {
        f.kind != ArrowKind::Block || !matches!(f.from, Endpoint::Card(c) if theirs.contains(&c))
    });
    if q.arrows.len() + blocks.len() > MAX_ARROWS {
        return Err(Rejection::Limit);
    }
    for b in blocks {
        q.arrows.push(Arrow {
            from: Endpoint::Card(b.blocker),
            to: Endpoint::Card(b.attacker),
            kind: ArrowKind::Block,
            of_player: me,
        });
    }
    Ok(())
}

fn free_origin(
    name: &str,
    power: &Option<String>,
    toughness: &Option<String>,
    colors: &[char],
) -> CardOrigin {
    let creature = power.is_some() || toughness.is_some();
    CardOrigin {
        deck_card: String::new(),
        name: name.to_string(),
        faces: vec![ImageRef::Generic],
        back: ImageRef::Generic,
        scryfall_id: None,
        info: CardInfo {
            kind: Some(if creature {
                "Token Creature".into()
            } else {
                "Token".into()
            }),
            colors: colors.to_vec(),
            is_creature: creature,
            power: power.clone(),
            toughness: toughness.clone(),
            ..CardInfo::default()
        },
    }
}

/// Creates a token on `j`'s battlefield.
fn create_token(
    q: &mut Game,
    j: PlayerId,
    origin: CardOrigin,
    amount: u32,
    pos: Option<Pos>,
    copy_of: Option<CardId>,
) -> Result<CardId, Rejection> {
    let id = new_id(q)?;
    let mut c = Card::is_new(id, j, origin);
    c.is_token = true;
    c.amount = amount;
    c.copy_of = copy_of;
    enter_from_outside(q, c, j, pos)
}

/// Puts on `j`'s battlefield a card that was not in the game.
fn enter_from_outside(
    q: &mut Game,
    c: Card,
    j: PlayerId,
    pos: Option<Pos>,
) -> Result<CardId, Rejection> {
    let id = c.id;
    q.cards.insert(id, c);
    q.zones
        .entry(ZoneRef::from(j, Zone::Battlefield))
        .or_default();
    // It is put on the battlefield as if arriving from outside (pos, z, counters).
    q.zones
        .entry(ZoneRef::common(SharedZone::Stack))
        .or_default()
        .push(id);
    move_card(
        q,
        id,
        ZoneRef::from(j, Zone::Battlefield),
        Spot::Battlefield(pos),
    )?;
    Ok(id)
}

fn offset_by(p: Option<Pos>, k: u32) -> Option<Pos> {
    p.map(|p| {
        let d = (k.min(40) as u16) * 160;
        Pos::is_new(p.x.saturating_add(d).min(MAX_POS), p.y)
    })
}

fn endpoint_exists(q: &Game, e: Endpoint) -> Result<(), Rejection> {
    match e {
        Endpoint::Card(c) => card(q, c).map(|_| ()),
        Endpoint::Player(j) => player_exists(q, j),
        Endpoint::Ghost => q.ghost.as_ref().map(|_| ()).ok_or(Rejection::NotFound),
        Endpoint::OtherGhost(i) => q
            .extra_ghosts
            .get(usize::from(i))
            .map(|_| ())
            .ok_or(Rejection::NotFound),
    }
}

/// The nearest free spot at the sides of `p` on `j`'s battlefield, in its same row; with none
/// free, slightly moved, like what is taken out of a pile.
fn beside(q: &Game, j: PlayerId, p: Pos) -> Pos {
    let sides = (1..=10).flat_map(|k| [k, -k]);
    free_spot(q, j, p, sides).unwrap_or_else(|| offset_by(Some(p), 1).unwrap_or(p))
}

/// The first free spot in the row of `p`, at so many steps to the right of it (to the left if
/// negative).
fn free_spot(q: &Game, j: PlayerId, p: Pos, steps: impl IntoIterator<Item = i32>) -> Option<Pos> {
    let taken: Vec<Pos> = q
        .zone(&ZoneRef::from(j, Zone::Battlefield))
        .iter()
        .filter_map(|id| q.cards.get(id).and_then(|c| c.pos))
        .collect();
    // A little more than a tapped card is wide; at the edge it would be cut off.
    let edges = 400..=i32::from(MAX_POS) - 400;
    steps
        .into_iter()
        .map(|k| i32::from(p.x) + k * 1_000)
        .find(|x| {
            edges.contains(x)
                && taken
                    .iter()
                    .all(|o| (i32::from(o.x) - x).abs() >= 900 || p.y.abs_diff(o.y) >= 1_200)
        })
        .map(|x| Pos::is_new(x as u16, p.y))
}

/// What comes out of a pile, next to it: side by side, so that what each card has can be read, or
/// one partly over the other if there is no room for so many. To the right, and to the left only if
/// there is no room there: on a narrow screen, one put at the left edge would cover the pile.
fn place_apart(
    q: &mut Game,
    battlefield: PlayerId,
    start: Option<Pos>,
    cards: &[CardId],
) -> Result<(), Rejection> {
    // While they are placed they take no spot.
    for id in cards {
        card_mut(q, *id)?.pos = None;
    }
    let few = cards.len() <= MAX_SIDE_BY_SIDE;
    for (k, id) in cards.iter().enumerate() {
        let free = start
            .filter(|_| few)
            .and_then(|p| free_spot(q, battlefield, p, (1..=10).chain((1..=10).map(|k| -k))));
        let z = next_z(q);
        let c = card_mut(q, *id)?;
        c.pos = free.or_else(|| offset_by(start, k as u32 + 1));
        c.z = z;
    }
    Ok(())
}

/// Sets `n` tokens of a pile apart (whoever calls has already taken them from it), just as they
/// are: with their counters, their traits and their power and toughness.
fn same_token(
    q: &mut Game,
    battlefield: PlayerId,
    pile: &Card,
    n: u32,
    pos: Option<Pos>,
) -> Result<CardId, Rejection> {
    let id = create_token(q, battlefield, pile.origin.clone(), n, pos, pile.copy_of)?;
    let made = card(q, id)?;
    let (pos, z) = (made.pos, made.z);
    q.cards.insert(
        id,
        Card {
            id,
            amount: n,
            pos,
            z,
            attached_to: None,
            ..pile.clone()
        },
    );
    settle::split(q, pile.id, id);
    Ok(id)
}

/// Two tokens of the same thing, whatever each one has on it.
fn is_same_token(a: &Card, b: &Card) -> bool {
    a.is_token && b.is_token && a.origin.name == b.origin.name
}

/// What is piled under a card, in order.
fn under_pile(q: &Game, battlefield: PlayerId, pile: CardId) -> Vec<CardId> {
    q.zone(&ZoneRef::from(battlefield, Zone::Battlefield))
        .iter()
        .copied()
        .filter(|id| {
            q.cards
                .get(id)
                .is_some_and(|c| c.grouped_under == Some(pile))
        })
        .collect()
}

/// The cards that something else of the game points at (an Equipment on it, an arrow, a note, its
/// pair, an effect that comes from it…): they cannot be counted as one more of a pile.
fn pointed_at(q: &Game) -> BTreeSet<CardId> {
    let of = |e: &Endpoint| match e {
        Endpoint::Card(c) => Some(*c),
        Endpoint::Player(_) | Endpoint::Ghost | Endpoint::OtherGhost(_) => None,
    };
    let mut ids: BTreeSet<CardId> = q.cards.values().filter_map(|c| c.attached_to).collect();
    ids.extend(
        q.arrows
            .iter()
            .flat_map(|f| [of(&f.from), of(&f.to)])
            .flatten(),
    );
    ids.extend(&q.combat_deaths);
    ids.extend(q.notes.iter().filter_map(|n| n.card));
    ids.extend(q.linked.iter().filter_map(|e| e.source));
    for h in &q.holds {
        ids.extend(h.source);
        ids.extend(h.cards.iter().map(|c| c.card));
    }
    ids.extend(q.pairs.iter().flat_map(|(a, b)| [*a, *b]));
    ids
}

/// Whether two tokens are exactly alike, so that one card with an `amount` says all there is to
/// say of both.
fn are_alike(q: &Game, pointed: &BTreeSet<CardId>, a: CardId, b: CardId) -> bool {
    let (Some(x), Some(y)) = (q.cards.get(&a), q.cards.get(&b)) else {
        return false;
    };
    if !is_same_token(x, y) || pointed.contains(&a) || pointed.contains(&b) {
        return false;
    }
    let only_what_it_has = |c: &Card| Card {
        id: a,
        pos: None,
        z: 0,
        amount: 1,
        grouped_under: None,
        entered_round: 0,
        ..c.clone()
    };
    only_what_it_has(x) == only_what_it_has(y)
        && q.linked.iter().all(|e| match &e.to {
            Targets::Cards { cards: v } | Targets::Group { except: v, .. } => {
                v.contains(&a) == v.contains(&b)
            }
            Targets::AttachedTo | Targets::Source | Targets::Pair | Targets::Nobody => true,
        })
}

/// `Action::Pile`: everything onto the first one, with what each already had under it. Tokens that
/// are alike are counted in one card; the rest stay under it just as they are.
fn pile_up(q: &mut Game, cards: &[CardId]) -> Result<(), Rejection> {
    let base = *cards.first().ok_or(Rejection::NotAllowed)?;
    let battlefield = on_battlefield(q, base)?;
    let mut members: Vec<CardId> = Vec::new();
    for id in cards {
        if on_battlefield(q, *id)? != battlefield {
            return Err(Rejection::NotAllowed);
        }
        for m in std::iter::once(*id).chain(under_pile(q, battlefield, *id)) {
            if !members.contains(&m) {
                members.push(m);
            }
        }
    }
    let pointed = pointed_at(q);
    card_mut(q, base)?.grouped_under = None;
    let pos = card(q, base)?.pos;
    let mut kept = vec![base];
    for id in members.into_iter().filter(|id| *id != base) {
        let alike = kept
            .iter()
            .copied()
            .find(|k| are_alike(q, &pointed, *k, id));
        let Some(same) = alike else {
            let m = card_mut(q, id)?;
            m.grouped_under = Some(base);
            m.pos = pos;
            kept.push(id);
            continue;
        };
        let total = b_amount(q, same)?.saturating_add(b_amount(q, id)?);
        if total > MAX_AMOUNT {
            return Err(Rejection::Limit);
        }
        card_mut(q, same)?.amount = total;
        q.cards.remove(&id);
        if let Some(v) = q
            .zones
            .get_mut(&ZoneRef::from(battlefield, Zone::Battlefield))
        {
            v.retain(|x| *x != id);
        }
    }
    Ok(())
}

/// Takes `n` out of a pile, from the last one to its base, which always stays: whole cards or, of
/// a card that counts for several tokens, as many as needed. Each one is left as it was, loose and
/// in the same place.
fn take_out(
    q: &mut Game,
    battlefield: PlayerId,
    pile: CardId,
    n: u32,
) -> Result<Vec<CardId>, Rejection> {
    let mut left = n;
    let mut out = Vec::new();
    let under = under_pile(q, battlefield, pile);
    for id in under.into_iter().rev().chain([pile]) {
        let c = card(q, id)?.clone();
        let k = left.min(if id == pile {
            c.amount.saturating_sub(1)
        } else {
            c.amount
        });
        if k == 0 {
            continue;
        }
        left -= k;
        let taken = if k == c.amount {
            id
        } else {
            card_mut(q, id)?.amount -= k;
            same_token(q, battlefield, &c, k, c.pos)?
        };
        card_mut(q, taken)?.grouped_under = None;
        out.push(taken);
    }
    Ok(out)
}

/// `Action::Detach`: every card of the pile by itself, in order, and of those that count for
/// several tokens, each token.
fn split_pile(q: &mut Game, pile: CardId) -> Result<(), Rejection> {
    let battlefield = on_battlefield(q, pile)?;
    let start = card(q, pile)?.pos;
    let mut members = vec![pile];
    members.extend(under_pile(q, battlefield, pile));
    let mut total = 0u32;
    for id in &members {
        total = total.saturating_add(b_amount(q, *id)?);
    }
    if total > MAX_LOOSE_TOKENS {
        return Err(Rejection::Limit);
    }
    let mut out = Vec::new();
    for id in members {
        let c = card(q, id)?.clone();
        let m = card_mut(q, id)?;
        m.grouped_under = None;
        m.amount = 1;
        if id != pile {
            out.push(id);
        }
        for _ in 1..c.amount {
            let one = same_token(q, battlefield, &c, 1, start)?;
            card_mut(q, one)?.grouped_under = None;
            out.push(one);
        }
    }
    place_apart(q, battlefield, start, &out)
}

/// `attack_from_pile` for a pile of tokens that are not all alike: each part takes its own, just as
/// they are, and each card has its arrow. If the whole pile attacks, the first part is what stays.
fn attack_from_mixed_pile(
    q: &mut Game,
    me: PlayerId,
    pile: CardId,
    parts: &[(Endpoint, u32)],
    tap: bool,
) -> Result<(), Rejection> {
    let battlefield = on_battlefield(q, pile)?;
    let start = card(q, pile)?.pos;
    let mut members = vec![pile];
    members.extend(under_pile(q, battlefield, pile));
    let mut size = 0u64;
    for id in &members {
        size += u64::from(b_amount(q, *id)?);
    }
    let sent: u64 = parts.iter().map(|(_, n)| u64::from(*n)).sum();
    if sent > size {
        return Err(Rejection::Limit);
    }
    q.arrows.retain(|f| {
        f.kind != ArrowKind::Attack || !matches!(f.from, Endpoint::Card(c) if members.contains(&c))
    });
    let stays = usize::from(sent == size);
    let mut attack: Vec<(Endpoint, Vec<CardId>)> = Vec::new();
    for (to, n) in parts.iter().skip(stays) {
        let ids = take_out(q, battlefield, pile, *n)?;
        let head = *ids.first().ok_or(Rejection::Limit)?;
        let pos = start.map(|p| beside(q, battlefield, p));
        for id in &ids {
            let c = card_mut(q, *id)?;
            c.grouped_under = (*id != head).then_some(head);
            c.pos = pos;
        }
        attack.push((*to, ids));
    }
    if let Some((to, _)) = parts.first().filter(|_| stays == 1) {
        let mut ids = vec![pile];
        ids.extend(under_pile(q, battlefield, pile));
        attack.insert(0, (*to, ids));
    }
    for (to, ids) in attack {
        for id in ids {
            if tap {
                card_mut(q, id)?.tapped = true;
            }
            q.arrows.push(Arrow {
                from: Endpoint::Card(id),
                to,
                kind: ArrowKind::Attack,
                of_player: me,
            });
        }
    }
    if q.arrows.len() > MAX_ARROWS {
        return Err(Rejection::Limit);
    }
    Ok(())
}

/// `Action::AttackFromPile`. A pile of tokens is one card with an `amount`; one of real cards,
/// its base and those `grouped_under` it, and there each card has its own arrow. If the whole
/// pile attacks, the first part is the pile itself.
fn attack_from_pile(
    q: &mut Game,
    me: PlayerId,
    pile: CardId,
    parts: &[(Endpoint, u32)],
    tap: bool,
) -> Result<(), Rejection> {
    let battlefield = on_battlefield(q, pile)?;
    let base = card(q, pile)?.clone();
    if base.grouped_under.is_some() || parts.is_empty() || parts.len() > MAX_ARROWS {
        return Err(Rejection::NotAllowed);
    }
    let tokens = base.is_token && base.amount > 1;
    let mut under: Vec<CardId> = q
        .zone(&ZoneRef::from(battlefield, Zone::Battlefield))
        .iter()
        .copied()
        .filter(|id| {
            q.cards
                .get(id)
                .is_some_and(|c| c.grouped_under == Some(pile))
        })
        .collect();
    let size = if tokens {
        u64::from(base.amount)
    } else {
        under.len() as u64 + 1
    };
    for (i, (to, n)) in parts.iter().enumerate() {
        endpoint_exists(q, *to)?;
        let itself = matches!(to, Endpoint::Card(c) if *c == pile || under.contains(c));
        if *n == 0 || itself || parts.iter().take(i).any(|(other, _)| other == to) {
            return Err(Rejection::NotAllowed);
        }
    }
    let sent: u64 = parts.iter().map(|(_, n)| u64::from(*n)).sum();
    // Tokens that are not alike, or also other cards under them (then, only if the tokens of the
    // base are not enough: the events of earlier catalogues did it with those).
    let mixed = under
        .iter()
        .any(|id| q.cards.get(id).is_some_and(|c| is_same_token(&base, c)))
        || (tokens && !under.is_empty() && sent > size);
    if mixed {
        return attack_from_mixed_pile(q, me, pile, parts, tap);
    }
    if sent > size {
        return Err(Rejection::Limit);
    }
    // It is split again from the start: what was already attacking no longer does.
    q.arrows.retain(|f| {
        f.kind != ArrowKind::Attack
            || !matches!(f.from, Endpoint::Card(c) if c == pile || (!tokens && under.contains(&c)))
    });
    let new_arrows = if tokens { parts.len() as u64 } else { sent };
    if q.arrows.len() as u64 + new_arrows > MAX_ARROWS as u64 {
        return Err(Rejection::Limit);
    }
    let mut keeps_base = sent == size;
    if tokens && !keeps_base {
        card_mut(q, pile)?.amount = (size - sent) as u32;
    }
    for (to, n) in parts {
        let first = std::mem::take(&mut keeps_base);
        let attackers: Vec<CardId> = if tokens {
            if first {
                card_mut(q, pile)?.amount = *n;
                vec![pile]
            } else {
                let pos = base.pos.map(|p| beside(q, battlefield, p));
                vec![same_token(q, battlefield, &base, *n, pos)?]
            }
        } else {
            let mut ids = if first { vec![pile] } else { Vec::new() };
            while (ids.len() as u64) < u64::from(*n) {
                ids.push(under.pop().ok_or(Rejection::Limit)?);
            }
            let head = *ids.first().ok_or(Rejection::Limit)?;
            if !first {
                let pos = base.pos.map(|p| beside(q, battlefield, p));
                for id in &ids {
                    let c = card_mut(q, *id)?;
                    c.grouped_under = (*id != head).then_some(head);
                    c.pos = pos;
                }
            }
            ids
        };
        for id in attackers {
            if tap {
                card_mut(q, id)?.tapped = true;
            }
            q.arrows.push(Arrow {
                from: Endpoint::Card(id),
                to: *to,
                kind: ArrowKind::Attack,
                of_player: me,
            });
        }
    }
    Ok(())
}

/// The cards in one of the actor's zones (for "the whole graveyard…").
fn zone_of(q: &Game, j: PlayerId, z: Zone) -> Result<ZoneRef, Rejection> {
    if matches!(z, Zone::Battlefield) {
        return Err(Rejection::NotAllowed);
    }
    player_exists(q, j)?;
    Ok(ZoneRef::from(j, z))
}

// ── Each action ─────────────────────────────────────────────────────────────

fn action_(q: &mut Game, a: &Action, ctx: &mut Ctx, seq: u64) -> Result<(), Rejection> {
    let me = ctx.actor()?;
    may_act(q, me, a)?;
    if q.mulligan.is_some()
        && !matches!(
            a,
            Action::Mulligan
                | Action::KeepHand { .. }
                | Action::Chat { .. }
                | Action::QuickNotice { .. }
                | Action::Signal { .. }
                | Action::Concede
                | Action::Eliminate { .. }
                | Action::Finish { .. }
                | Action::SparringIntensity { .. }
                | Action::ShowGhost { .. }
                | Action::AddGhost
                | Action::RemoveGhost { .. }
                | Action::Pause { .. }
        )
    {
        return Err(Rejection::NotAllowed);
    }
    match a {
        Action::Move { cards, to: a, how } => {
            without_repeats(cards)?;
            if let (DestinationZone::Owned(Zone::Battlefield), Some(j)) = (a.zone, a.player) {
                seat_exists(q, j)?;
            }
            let mut empty_slots: Vec<(CardId, ZoneRef, Spot)> = Vec::new();
            let mut shuffle: BTreeSet<ZoneRef> = BTreeSet::new();
            for (k, id) in cards.iter().enumerate() {
                let c = card(q, *id)?;
                let z = destination_zone(c, a, me);
                let spot = match a.position {
                    Position::Top => Spot::Top,
                    Position::Bottom => Spot::Bottom,
                    Position::Index(i) => Spot::Index(i as usize),
                    Position::XFromTop(n) => {
                        let len = q.zone(&z).len();
                        let from_top = (n.max(1) - 1) as usize;
                        if top_is_start(&z) {
                            Spot::Index(from_top.min(len))
                        } else {
                            Spot::Index(len.saturating_sub(from_top))
                        }
                    }
                    Position::OnBattlefield(p) => Spot::Battlefield(offset_by(Some(p), k as u32)),
                    Position::Random => {
                        let len = q.zone(&z).len() as u64;
                        Spot::Index(ctx.random()?.below(len + 1) as usize)
                    }
                    Position::ShuffleIn => {
                        shuffle.insert(z);
                        Spot::Top
                    }
                };
                if z.is_battlefield() && !matches!(spot, Spot::Battlefield(_)) {
                    empty_slots.push((*id, z, Spot::Battlefield(None)));
                } else {
                    empty_slots.push((*id, z, spot));
                }
            }
            for (id, z, spot) in empty_slots {
                let from_command = matches!(q.location(id), Some((zz, _)) if zz.is(Zone::Command));
                let owner = card(q, id)?.owner;
                move_card(q, id, z, spot)?;
                if *how == Some(MoveStyle::Cast)
                    && from_command
                    && q.options.assists.automatic_tax
                    && !q.shares_tax(owner)
                {
                    let j = q.player_mut(owner).ok_or(Rejection::NotFound)?;
                    let n = j.cast_count.entry(id).or_insert(0);
                    *n = n.saturating_add(1);
                }
            }
            for z in shuffle {
                let random = ctx.random()?;
                shuffle_zone(q, &z, random);
            }
            Ok(())
        }
        Action::Tap { cards, tapped } => every(q, cards, |c| {
            c.tapped = *tapped;
            Ok(())
        }),
        Action::FaceDown { cards, value } => every(q, cards, |c| {
            c.face_down = *value;
            c.view_for = if *value {
                Visibility::Players(vec![c.controller])
            } else {
                Visibility::Nobody
            };
            Ok(())
        }),
        Action::SwitchFace { card: id } => {
            let c = card_mut(q, *id)?;
            let n = c.origin.faces.len().max(1) as u8;
            c.face = (c.face + 1) % n;
            Ok(())
        }
        Action::Counter { cards, kind, delta } => {
            let kind = short_name(kind)?;
            let d = check_delta(*delta)?;
            every(q, cards, |c| {
                let v = c.counters.entry(kind.clone()).or_insert(0);
                *v = v.saturating_add(d);
                if *v == 0 {
                    c.counters.remove(&kind);
                }
                Ok(())
            })
        }
        Action::SetCounter {
            card: id,
            kind,
            value,
        } => {
            let kind = short_name(kind)?;
            let v = check_delta(*value)?;
            let c = card_mut(q, *id)?;
            if v == 0 {
                c.counters.remove(&kind);
            } else {
                c.counters.insert(kind, v);
            }
            Ok(())
        }
        Action::MultiplyCounters { card: id, by } => {
            if *by > 10 {
                return Err(Rejection::Limit);
            }
            let c = card_mut(q, *id)?;
            for v in c.counters.values_mut() {
                *v = v
                    .saturating_mul(i32::from(*by))
                    .clamp(-MAX_DELTA, MAX_DELTA);
            }
            c.counters.retain(|_, v| *v != 0);
            Ok(())
        }
        Action::KeywordCounter {
            cards,
            keyword,
            value,
        } => {
            let p = short_name(keyword)?;
            every(q, cards, |c| {
                if *value {
                    c.keywords.insert(p.clone());
                } else {
                    c.keywords.remove(&p);
                }
                Ok(())
            })
        }
        Action::Pt {
            card: id,
            row,
            value,
        } => {
            check_pt(*value)?;
            set_pt(card_mut(q, *id)?, *row, *value);
            Ok(())
        }
        Action::SetPt { cards, row, value } => {
            check_pt(*value)?;
            every(q, cards, |c| {
                set_pt(c, *row, *value);
                Ok(())
            })
        }
        Action::PlusXPlusY { cards, x, y, row } => {
            let (x, y) = (check_delta(*x)?, check_delta(*y)?);
            let sum = |a: (i32, i32)| {
                (
                    a.0.saturating_add(x).clamp(-MAX_DELTA, MAX_DELTA),
                    a.1.saturating_add(y).clamp(-MAX_DELTA, MAX_DELTA),
                )
            };
            every(q, cards, |c| {
                match row {
                    PtRow::Others => c.pt.others = sum(c.pt.others),
                    PtRow::UntilEndOfTurn => c.pt.until_end_of_turn = sum(c.pt.until_end_of_turn),
                    PtRow::Fixed => c.pt.fixed = Some(sum(c.pt.fixed.unwrap_or((0, 0)))),
                }
                Ok(())
            })
        }
        Action::Label {
            card: id,
            label,
            add,
        } => {
            let text = label.text.trim().to_string();
            if text.is_empty() || text.chars().count() > MAX_LABEL || label.color >= LABEL_COLORS {
                return Err(Rejection::Limit);
            }
            let c = card_mut(q, *id)?;
            if *add {
                if c.labels.len() >= MAX_LABELS {
                    return Err(Rejection::Limit);
                }
                c.labels.push(crate::model::Label {
                    text,
                    color: label.color,
                });
            } else {
                c.labels.retain(|e| e.text != text);
            }
            Ok(())
        }
        Action::PutMarker {
            battlefield_of,
            pos,
            color,
            size,
        } => {
            player_exists(q, *battlefield_of)?;
            if *color >= 16 || q.markers.len() >= MAX_MARKERS {
                return Err(Rejection::Limit);
            }
            let id = q.markers.iter().map(|b| b.id).max().unwrap_or(0) + 1;
            q.markers.push(Marker {
                id,
                battlefield_of: *battlefield_of,
                pos: Pos::is_new(pos.x, pos.y),
                color: *color,
                size: *size,
            });
            Ok(())
        }
        Action::MoveMarker { id, pos } => {
            let b = q
                .markers
                .iter_mut()
                .find(|b| b.id == *id)
                .ok_or(Rejection::NotFound)?;
            b.pos = Pos::is_new(pos.x, pos.y);
            Ok(())
        }
        Action::RemoveMarker { id } => {
            let before = q.markers.len();
            q.markers.retain(|b| b.id != *id);
            if q.markers.len() == before {
                return Err(Rejection::NotFound);
            }
            Ok(())
        }
        Action::Attach { card: id, to: a } => {
            on_battlefield(q, *id)?;
            if let Some(a) = a {
                on_battlefield(q, *a)?;
                // No cycles: what `a` carries on it cannot be `id`.
                let mut x = Some(*a);
                let mut steps = 0;
                while let Some(y) = x {
                    if y == *id || steps > 1_000 {
                        return Err(Rejection::NotAllowed);
                    }
                    x = q.cards.get(&y).and_then(|c| c.attached_to);
                    steps += 1;
                }
            }
            card_mut(q, *id)?.attached_to = *a;
            Ok(())
        }
        Action::PhaseOut { cards, value } => every(q, cards, |c| {
            c.phased_out = *value;
            Ok(())
        }),
        Action::DoesNotUntap { cards, value } => every(q, cards, |c| {
            c.does_not_untap = *value;
            Ok(())
        }),
        Action::Highlight { cards, color } => {
            if color.is_some_and(|c| c >= 16) {
                return Err(Rejection::Limit);
            }
            every(q, cards, |c| {
                c.highlighted = *color;
                Ok(())
            })
        }
        Action::TokenCopy { cards } => {
            without_repeats(cards)?;
            for (k, id) in cards.iter().enumerate() {
                let c = card(q, *id)?.clone();
                let pos = offset_by(c.pos, k as u32 + 1);
                // The copy belongs to whoever makes it (Clone of someone else's creature).
                let is_new = create_token(q, me, c.origin, 1, pos, Some(*id))?;
                card_mut(q, is_new)?.face = c.face;
            }
            Ok(())
        }
        Action::GiveControl { cards, to: a } => {
            seat_exists(q, *a)?;
            without_repeats(cards)?;
            for id in cards {
                on_battlefield(q, *id)?;
                move_to_battlefield_of(q, *id, *a)?;
                // Giving it to someone else is not a loan.
                card_mut(q, *id)?.return_to = None;
            }
            Ok(())
        }
        Action::TakeControl {
            cards,
            until_end_of_turn,
        } => {
            without_repeats(cards)?;
            let mut any = false;
            for id in cards {
                let previous = on_battlefield(q, *id)?;
                if previous == me {
                    continue;
                }
                move_to_battlefield_of(q, *id, me)?;
                card_mut(q, *id)?.return_to = until_end_of_turn.then_some(previous);
                any = true;
            }
            if any {
                Ok(())
            } else {
                Err(Rejection::NotAllowed)
            }
        }
        Action::Place { cards, player } => {
            let ids: Vec<CardId> = cards.iter().map(|(c, _)| *c).collect();
            without_repeats(&ids)?;
            for (id, pos) in cards {
                let move_card = Action::Move {
                    cards: vec![*id],
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Battlefield),
                        player: *player,
                        position: Position::OnBattlefield(*pos),
                    },
                    how: None,
                };
                action_(q, &move_card, ctx, seq)?;
            }
            Ok(())
        }
        Action::PerPlayer { player, action } => {
            may_act(q, *player, action)?;
            // Whoever controls this player's turn does anything in their name (v11); the rest,
            // only what is done for another.
            let controls = ctx.actor.is_some_and(|c| q.turn.controlled_by(c, *player))
                && !matches!(
                    **action,
                    Action::PerPlayer { .. }
                        | Action::Undo { .. }
                        | Action::Redo
                        | Action::Restart
                        | Action::Finish { .. }
                        | Action::ControlTurn { .. }
                );
            if !action.done_on_behalf() && !controls {
                return Err(Rejection::NotAllowed);
            }
            let who = ctx.actor;
            ctx.actor = Some(*player);
            let r = action_(q, action, ctx, seq);
            ctx.actor = who;
            r
        }
        Action::LookAtHand { from, value } => {
            player_exists(q, *from)?;
            if *from == me {
                return Err(Rejection::NotAllowed);
            }
            let hand = q.zone(&ZoneRef::from(*from, Zone::Hand)).to_vec();
            for id in hand {
                let c = card_mut(q, id)?;
                c.view_for = if *value {
                    c.view_for.with(me, c.owner)
                } else {
                    c.view_for.without(me, c.owner)
                };
            }
            Ok(())
        }
        Action::AbilityOnStack { card: id, text } => {
            if text.chars().count() > MAX_TEXT_LENGTH {
                return Err(Rejection::Limit);
            }
            let c = card(q, *id)?.clone();
            let is_new = new_id(q)?;
            let mut h = Card::is_new(is_new, c.controller, c.origin);
            h.is_token = true;
            h.face = c.face;
            h.ability = Some(text.clone());
            h.entered_round = q.turn.round;
            q.cards.insert(is_new, h);
            q.zones
                .entry(ZoneRef::common(SharedZone::Stack))
                .or_default()
                .push(is_new);
            Ok(())
        }
        Action::Arrow { from, to: a, kind } => {
            for e in [from, a] {
                endpoint_exists(q, *e)?;
            }
            if q.arrows.len() >= MAX_ARROWS {
                return Err(Rejection::Limit);
            }
            // A block goes from a creature on the battlefield to one that attacks.
            if *kind == ArrowKind::Block {
                let (Endpoint::Card(b), Endpoint::Card(t)) = (from, a) else {
                    return Err(Rejection::NotAllowed);
                };
                on_battlefield(q, *b)?;
                let attacks = q
                    .arrows
                    .iter()
                    .any(|f| f.kind == ArrowKind::Attack && f.from == Endpoint::Card(*t));
                if !attacks || b == t {
                    return Err(Rejection::NotAllowed);
                }
            }
            q.arrows.push(Arrow {
                from: *from,
                to: *a,
                kind: *kind,
                of_player: me,
            });
            Ok(())
        }
        Action::RemoveArrows { from } => {
            q.arrows
                .retain(|f| f.of_player != me || from.is_some_and(|d| f.from != d));
            Ok(())
        }
        Action::RemoveArrow { from, to: a, kind } => {
            // Only one, even if there are two identical ones: each was placed separately.
            let i = q
                .arrows
                .iter()
                .position(|f| f.of_player == me && f.from == *from && f.to == *a && f.kind == *kind)
                .ok_or(Rejection::NotFound)?;
            q.arrows.remove(i);
            Ok(())
        }
        // ── Library ──
        Action::Draw { n } => {
            limit(*n)?;
            if draw(q, me, *n)? == 0 {
                return Err(Rejection::EmptyZone);
            }
            Ok(())
        }
        Action::Mill { n } => {
            limit(*n)?;
            from_top(q, me, *n, |q, id| {
                move_card(q, id, ZoneRef::from(me, Zone::Graveyard), Spot::Top)
            })
        }
        Action::Manifest { n } => {
            limit(*n)?;
            from_top(q, me, *n, |q, id| {
                move_card(
                    q,
                    id,
                    ZoneRef::from(me, Zone::Battlefield),
                    Spot::Battlefield(None),
                )?;
                let c = card_mut(q, id)?;
                c.face_down = true;
                c.view_for = Visibility::Players(vec![me]);
                c.counters.clear();
                Ok(())
            })
        }
        Action::ExileFromTop { n, mode } => {
            limit(*n)?;
            from_top(q, me, *n, |q, id| {
                move_card(q, id, ZoneRef::from(me, Zone::Exile), Spot::Top)?;
                let c = card_mut(q, id)?;
                match mode {
                    ExileMode::Normal => {}
                    ExileMode::FaceDown => {
                        c.face_down = true;
                        c.view_for = Visibility::Players(vec![me]);
                    }
                    ExileMode::Hidden => {
                        c.face_down = true;
                        c.view_for = Visibility::Nobody;
                    }
                }
                Ok(())
            })
        }
        Action::Look { from, n, from_side } => {
            limit(*n)?;
            player_exists(q, *from)?;
            let lib = q.zone(&library(*from)).to_vec();
            if lib.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            let n = (*n as usize).min(lib.len());
            let chosen: Vec<CardId> = match from_side {
                Side::Top => lib.iter().take(n).copied().collect(),
                Side::Bottom => lib.iter().rev().take(n).copied().collect(),
            };
            for id in chosen {
                let c = card_mut(q, id)?;
                c.view_for = c.view_for.with(me, c.owner);
            }
            Ok(())
        }
        Action::Reorder {
            from,
            top,
            bottom,
            graveyard,
            exile,
        } => {
            let lib = library(*from);
            let all: Vec<CardId> = top
                .iter()
                .chain(bottom)
                .chain(graveyard)
                .chain(exile)
                .copied()
                .collect();
            without_repeats(&all)?;
            for id in &all {
                in_zone(q, *id, &lib)?;
            }
            for id in top.iter().rev() {
                move_card(q, *id, lib, Spot::Top)?;
                card_mut(q, *id)?.view_for = Visibility::Nobody;
            }
            for id in bottom {
                move_card(q, *id, lib, Spot::Bottom)?;
                card_mut(q, *id)?.view_for = Visibility::Nobody;
            }
            for id in graveyard {
                let d = card(q, *id)?.owner;
                move_card(q, *id, ZoneRef::from(d, Zone::Graveyard), Spot::Top)?;
            }
            for id in exile {
                let d = card(q, *id)?.owner;
                move_card(q, *id, ZoneRef::from(d, Zone::Exile), Spot::Top)?;
            }
            Ok(())
        }
        Action::RevealTop { n } => {
            limit(*n)?;
            let lib = q.zone(&library(me)).to_vec();
            if lib.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            for id in lib.into_iter().take(*n as usize) {
                card_mut(q, id)?.view_for = Visibility::Everyone;
            }
            Ok(())
        }
        Action::HideTop { n } => {
            limit(*n)?;
            let lib = q.zone(&library(me)).to_vec();
            if lib.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            for id in lib.into_iter().take(*n as usize) {
                let c = card_mut(q, id)?;
                if c.view_for == Visibility::Everyone {
                    c.view_for = Visibility::Nobody;
                }
            }
            Ok(())
        }
        Action::Dig {
            mode,
            filter,
            stop_after,
        } => {
            let lib = q.zone(&library(me)).to_vec();
            if lib.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            let target = u32::from((*stop_after).max(1));
            let mut hits = 0u32;
            for (k, id) in lib.into_iter().enumerate() {
                if let DigMode::RevealN(n) = mode {
                    if k >= usize::from(*n) {
                        break;
                    }
                }
                let c = card_mut(q, id)?;
                c.view_for = Visibility::Everyone;
                if filter.meets(&c.origin) {
                    hits += 1;
                    if matches!(mode, DigMode::UntilMatch) && hits >= target {
                        break;
                    }
                }
            }
            Ok(())
        }
        Action::ResolveDig {
            chosen,
            rest,
            to: a,
        } => {
            let lib = library(me);
            let ids: Vec<CardId> = chosen
                .iter()
                .map(|(c, _)| *c)
                .chain(rest.iter().copied())
                .collect();
            if !ids.is_empty() {
                without_repeats(&ids)?;
            }
            for id in &ids {
                in_zone(q, *id, &lib)?;
            }
            for (id, d) in chosen {
                let z = destination_zone(card(q, *id)?, d, me);
                let spot = match d.position {
                    Position::OnBattlefield(p) => Spot::Battlefield(Some(p)),
                    Position::Bottom => Spot::Bottom,
                    _ if z.is_battlefield() => Spot::Battlefield(None),
                    _ => Spot::Top,
                };
                move_card(q, *id, z, spot)?;
            }
            let mut rest = rest.clone();
            if *a == DigRest::BottomRandom {
                ctx.random()?.shuffle(&mut rest);
            }
            for id in rest {
                match a {
                    DigRest::Bottom | DigRest::BottomRandom => {
                        move_card(q, id, lib, Spot::Bottom)?;
                    }
                    DigRest::Graveyard => {
                        move_card(q, id, ZoneRef::from(me, Zone::Graveyard), Spot::Top)?;
                    }
                    DigRest::Exile => {
                        move_card(q, id, ZoneRef::from(me, Zone::Exile), Spot::Top)?;
                    }
                    DigRest::Top => {}
                }
                card_mut(q, id)?.view_for = Visibility::Nobody;
            }
            Ok(())
        }
        Action::Search { from } => {
            player_exists(q, *from)?;
            let lib = q.zone(&library(*from)).to_vec();
            for id in lib {
                let c = card_mut(q, id)?;
                c.view_for = c.view_for.with(me, c.owner);
            }
            Ok(())
        }
        Action::StopLooking { from } => {
            player_exists(q, *from)?;
            let lib = q.zone(&library(*from)).to_vec();
            for id in lib {
                let c = card_mut(q, id)?;
                c.view_for = c.view_for.without(me, c.owner);
            }
            Ok(())
        }
        Action::PlayWithTopRevealed { value } => {
            q.player_mut(me).ok_or(Rejection::NotFound)?.top_revealed = *value;
            Ok(())
        }
        Action::Shuffle => {
            let random = ctx.random()?;
            shuffle_zone(q, &library(me), random);
            Ok(())
        }
        Action::Wheel { draw: n } => {
            let hand = ZoneRef::from(me, Zone::Hand);
            let ids = q.zone(&hand).to_vec();
            let n = n.unwrap_or(ids.len() as u32);
            limit(n)?;
            for id in ids {
                move_card(q, id, library(me), Spot::Bottom)?;
            }
            let random = ctx.random()?;
            shuffle_zone(q, &library(me), random);
            draw(q, me, n)?;
            Ok(())
        }
        // ── Whole battlefield ──
        Action::UntapAll => {
            untap_battlefield(q, me);
            // Untapping by hand is the untap step only when the table does not do it by itself.
            if !q.options.assists.untap_at_start && q.turn.active == me {
                settle::untapped(q, me);
            }
            Ok(())
        }
        Action::Arrange => {
            arrange(q, me);
            Ok(())
        }
        Action::CreateToken {
            from,
            amount,
            pile,
            pos,
        } => {
            let cap = if *pile { MAX_AMOUNT } else { MAX_LOOSE_TOKENS };
            if *amount == 0 || *amount > cap {
                return Err(Rejection::Limit);
            }
            let origin = match from {
                TokenSource::FromDeck { index } => q
                    .player(me)
                    .and_then(|j| j.tokens.get(*index as usize))
                    .cloned()
                    .ok_or(Rejection::NotFound)?,
                TokenSource::Card { origin } => origin.clone(),
                TokenSource::Free {
                    name,
                    power,
                    toughness,
                    colors,
                } => {
                    let n = name.trim();
                    if n.is_empty() || n.chars().count() > 60 || colors.len() > 6 {
                        return Err(Rejection::Limit);
                    }
                    free_origin(n, power, toughness, colors)
                }
            };
            if *pile {
                create_token(q, me, origin, *amount, *pos, None)?;
            } else {
                for k in 0..*amount {
                    let p = if pos.is_some() {
                        offset_by(*pos, k)
                    } else {
                        None
                    };
                    create_token(q, me, origin.clone(), 1, p, None)?;
                }
            }
            Ok(())
        }
        // ── Mulligan ──
        Action::Mulligan => {
            let m = q.mulligan.as_ref().ok_or(Rejection::NotAllowed)?;
            if m.decided.contains(&me) {
                return Err(Rejection::NotAllowed);
            }
            let hand = ZoneRef::from(me, Zone::Hand);
            let ids = q.zone(&hand).to_vec();
            for id in ids {
                move_card(q, id, library(me), Spot::Bottom)?;
            }
            let random = ctx.random()?;
            shuffle_zone(q, &library(me), random);
            let n = u32::from(q.options.starting_hand);
            draw(q, me, n)?;
            let j = q.player_mut(me).ok_or(Rejection::NotFound)?;
            if j.mulligans >= 20 {
                return Err(Rejection::Limit);
            }
            j.mulligans += 1;
            Ok(())
        }
        Action::KeepHand { to_bottom } => {
            let decided = q
                .mulligan
                .as_ref()
                .ok_or(Rejection::NotAllowed)?
                .decided
                .clone();
            if decided.contains(&me) {
                return Err(Rejection::NotAllowed);
            }
            let mulligans = q.player(me).ok_or(Rejection::NotFound)?.mulligans;
            let touches = crate::absence::bottoms_owed(q.options.mulligan, mulligans);
            let hand = ZoneRef::from(me, Zone::Hand);
            let in_hand = q.zone(&hand).len();
            let touches = touches.map(|t| t.min(in_hand));
            if touches.is_some_and(|t| t != to_bottom.len()) {
                return Err(Rejection::Limit);
            }
            if !to_bottom.is_empty() {
                without_repeats(to_bottom)?;
            }
            for id in to_bottom {
                in_zone(q, *id, &hand)?;
                move_card(q, *id, library(me), Spot::Bottom)?;
            }
            let mut decided = decided;
            decided.push(me);
            let missing = q
                .players
                .iter()
                .any(|j| j.eliminated.is_none() && !decided.contains(&j.id));
            if missing {
                if let Some(m) = q.mulligan.as_mut() {
                    m.decided = decided;
                }
            } else {
                q.mulligan = None;
                q.turn.number = 1;
                q.turn.round = 1;
                q.turn.since_ms = ctx.t_ms;
                q.turn.paused_ms = 0;
                let first = q.turn.first;
                q.turn.active = first;
                start_turn(q, first)?;
            }
            Ok(())
        }
        // ── Players ──
        Action::Life { player, delta } => life(q, *player, *delta),
        Action::LifeToAll {
            delta,
            opponents_only,
        } => {
            let d = check_delta(*delta)?;
            let who: Vec<PlayerId> = if *opponents_only {
                q.opponents(me)
            } else {
                q.players
                    .iter()
                    .filter(|j| j.eliminated.is_none())
                    .map(|j| j.id)
                    .collect()
            };
            for j in who {
                life(q, j, d)?;
            }
            for f in q.ghost.iter_mut().chain(q.extra_ghosts.iter_mut()) {
                f.life = f.life.saturating_add(d);
            }
            Ok(())
        }
        Action::Drain { n } | Action::Extort { n } => {
            let n = check_delta(*n)?;
            if n < 0 {
                return Err(Rejection::Limit);
            }
            let opponents = q.opponents(me);
            let mut won = 0i32;
            for j in opponents {
                life(q, j, -n)?;
                won = won.saturating_add(n);
            }
            for f in q.ghost.iter_mut().chain(q.extra_ghosts.iter_mut()) {
                f.life = f.life.saturating_sub(n);
                won = won.saturating_add(n);
            }
            life(q, me, won.min(MAX_DELTA))
        }
        Action::Poison { player, delta } => poison(q, *player, *delta),
        Action::CommanderDamage {
            player,
            commander,
            delta,
        } => commander_damage(q, *player, *commander, *delta, true),
        Action::PlayerCounter {
            player,
            kind,
            delta,
        } => {
            let kind = short_name(kind)?;
            let d = check_delta(*delta)?;
            let j = q.player_mut(*player).ok_or(Rejection::NotFound)?;
            let v = j.counters.entry(kind.clone()).or_insert(0);
            *v = v.saturating_add(d);
            if kind == "speed" {
                *v = (*v).clamp(0, 4);
            }
            if *v == 0 {
                j.counters.remove(&kind);
            }
            Ok(())
        }
        Action::Designate { kind, to: a } => {
            if let Some(j) = a {
                player_exists(q, *j)?;
            }
            let d = &mut q.designations;
            match kind {
                Designation::Monarch => d.monarch = *a,
                Designation::Initiative => d.initiative = *a,
                Designation::Blessing => match a {
                    Some(j) if d.blessing.contains(j) => d.blessing.retain(|x| x != j),
                    Some(j) => {
                        d.blessing.push(*j);
                        d.blessing.sort();
                    }
                    None => d.blessing.clear(),
                },
            }
            Ok(())
        }
        Action::DayNight { value } => {
            q.designations.day_night = *value;
            Ok(())
        }
        Action::CastCount { commander, delta } => {
            let d = check_delta(*delta)?;
            let c = card(q, *commander)?;
            let owner = c.owner;
            if c.is_a_commander() && q.shares_tax(owner) {
                return add_shared_tax(q, owner, d);
            }
            let j = q.player_mut(owner).ok_or(Rejection::NotFound)?;
            add_cast_count(j, *commander, d);
            Ok(())
        }
        Action::NoExtraCost { commander, value } => {
            let owner = card(q, *commander)?.owner;
            let j = q.player_mut(owner).ok_or(Rejection::NotFound)?;
            if *value {
                j.no_extra_cost.insert(*commander);
            } else {
                j.no_extra_cost.remove(commander);
            }
            Ok(())
        }
        Action::RevealHand { value } => {
            q.player_mut(me).ok_or(Rejection::NotFound)?.hand_revealed = *value;
            Ok(())
        }
        Action::ShowEveryone { cards } => {
            without_repeats(cards)?;
            every(q, cards, |c| {
                c.view_for = Visibility::Everyone;
                Ok(())
            })
        }
        Action::StopShowing { cards } => {
            without_repeats(cards)?;
            every(q, cards, |c| {
                c.view_for = Visibility::Nobody;
                Ok(())
            })
        }
        Action::RevealTo { cards, to: a } => {
            for j in a {
                player_exists(q, *j)?;
            }
            every(q, cards, |c| {
                for j in a {
                    c.view_for = c.view_for.with(*j, c.owner);
                }
                Ok(())
            })
        }
        Action::PlayFaceDown { card: id, pos } => {
            in_zone(q, *id, &ZoneRef::from(me, Zone::Hand))?;
            move_card(
                q,
                *id,
                ZoneRef::from(me, Zone::Battlefield),
                Spot::Battlefield(*pos),
            )?;
            let c = card_mut(q, *id)?;
            c.face_down = true;
            c.view_for = Visibility::Players(vec![me]);
            c.counters.clear();
            Ok(())
        }
        Action::Discard { mode } => {
            let hand = ZoneRef::from(me, Zone::Hand);
            let in_hand = q.zone(&hand).to_vec();
            let ids: Vec<CardId> = match mode {
                DiscardMode::All => in_hand,
                DiscardMode::Random(n) => {
                    limit(*n)?;
                    let idx = ctx.random()?.choose(in_hand.len(), *n as usize);
                    idx.into_iter()
                        .filter_map(|i| in_hand.get(i).copied())
                        .collect()
                }
                DiscardMode::Chosen(v) => {
                    without_repeats(v)?;
                    for id in v {
                        in_zone(q, *id, &hand)?;
                    }
                    v.clone()
                }
            };
            if ids.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            for id in ids {
                move_card(q, id, ZoneRef::from(me, Zone::Graveyard), Spot::Top)?;
            }
            Ok(())
        }
        Action::Eliminate { player, by } => eliminate(q, *player, *by, ctx.t_ms),
        Action::Concede => eliminate(q, me, None, ctx.t_ms),
        Action::GhostLife { delta } => {
            let d = check_delta(*delta)?;
            let f = q.ghost.as_mut().ok_or(Rejection::NotFound)?;
            f.life = f.life.saturating_add(d);
            Ok(())
        }
        Action::GhostCommanderDamage { commander, delta } => {
            let d = check_delta(*delta)?;
            card(q, *commander)?;
            let f = q.ghost.as_mut().ok_or(Rejection::NotFound)?;
            commander_damage_to(f, *commander, d, true);
            Ok(())
        }
        Action::GhostPoison { delta } => {
            let d = check_delta(*delta)?;
            let f = q.ghost.as_mut().ok_or(Rejection::NotFound)?;
            f.poison = f.poison.saturating_add(d).max(0);
            Ok(())
        }
        Action::AddGhost => {
            q.ghost.as_ref().ok_or(Rejection::NotFound)?;
            if q.extra_ghosts.len() + 1 >= MAX_GHOSTS {
                return Err(Rejection::Limit);
            }
            let life = q.options.starting_life;
            // One more that fights: from zero, on its first turn.
            let seat = ghosts::next_seat(q);
            let first = q.ghost.as_ref().and_then(|g| g.board.as_ref());
            let board = first.map(|b| GhostBoard::new_seat(seat, ghosts::seed_for(b.seed, seat)));
            q.extra_ghosts.push(GhostLife {
                life,
                commander_damage: BTreeMap::new(),
                visible: true,
                poison: 0,
                board,
            });
            Ok(())
        }
        Action::RemoveGhost { ghost } => {
            let removed = *ghost;
            let seat = other_ghost(q, removed)?.board.as_ref().map(|b| b.seat);
            if let Some(seat) = seat {
                ghost_leaves(q, seat)?;
            }
            q.extra_ghosts.remove(usize::from(removed));
            // Their arrows go with them and those of the ones behind keep following whom they pointed at.
            q.arrows.retain(|f| {
                f.from != Endpoint::OtherGhost(removed) && f.to != Endpoint::OtherGhost(removed)
            });
            for f in &mut q.arrows {
                for e in [&mut f.from, &mut f.to] {
                    if let Endpoint::OtherGhost(i) = e {
                        if *i > removed {
                            *i -= 1;
                        }
                    }
                }
            }
            Ok(())
        }
        Action::OtherGhostLife { ghost, delta } => {
            let d = check_delta(*delta)?;
            let f = other_ghost(q, *ghost)?;
            f.life = f.life.saturating_add(d);
            Ok(())
        }
        Action::OtherGhostCommanderDamage {
            ghost,
            commander,
            delta,
        } => {
            let d = check_delta(*delta)?;
            card(q, *commander)?;
            commander_damage_to(other_ghost(q, *ghost)?, *commander, d, true);
            Ok(())
        }
        Action::OtherGhostPoison { ghost, delta } => {
            let d = check_delta(*delta)?;
            let f = other_ghost(q, *ghost)?;
            f.poison = f.poison.saturating_add(d).max(0);
            Ok(())
        }
        Action::GhostBlocks { ghost } => match ctx.ghosts.take() {
            Some(GhostsDo::Blocks { blocks }) => ghost_blocks(q, me, *ghost, &blocks),
            _ => Err(Rejection::NotAllowed),
        },
        Action::GhostMana {
            ghost,
            lands,
            rocks,
        } => {
            let (lands, rocks) = (check_delta(*lands)?, check_delta(*rocks)?);
            let b = ghost_mut(q, *ghost)?
                .board
                .as_mut()
                .ok_or(Rejection::NotFound)?;
            let sum = |n: u8, d: i32| {
                i32::from(n)
                    .saturating_add(d)
                    .clamp(0, i32::from(ghosts::MAX_KIND)) as u8
            };
            b.lands = sum(b.lands, lands);
            b.rocks = sum(b.rocks, rocks);
            Ok(())
        }
        Action::ResolveCombat { against, outcome } => resolve_combat(q, *against, outcome),
        Action::CombatEffect {
            player,
            effect,
            value,
        } => {
            let e = short_name(effect)?;
            if crate::combat::traits::PlayerEffect::parse(&e).is_none() {
                return Err(Rejection::Limit);
            }
            let j = q.player_mut(*player).ok_or(Rejection::NotFound)?;
            if *value {
                j.combat_effects.insert(e);
            } else {
                j.combat_effects.remove(&e);
            }
            Ok(())
        }
        Action::ShowGhost { value } => {
            q.ghost.as_mut().ok_or(Rejection::NotFound)?.visible = *value;
            Ok(())
        }
        Action::Signal { signal } => {
            q.player_mut(me).ok_or(Rejection::NotFound)?.signal = *signal;
            Ok(())
        }
        // ── Turn ──
        Action::PassTurn => pass_turn(q, ctx.t_ms, ctx.ghosts.take()),
        Action::SkipTurn { player } => {
            if *player != q.turn.active {
                return Err(Rejection::NotAllowed);
            }
            pass_turn(q, ctx.t_ms, ctx.ghosts.take())
        }
        Action::ExtraTurn { player } => {
            player_exists(q, *player)?;
            if q.turn.extra.len() >= 20 {
                return Err(Rejection::Limit);
            }
            q.turn.extra.push(*player);
            Ok(())
        }
        Action::Pause { value, clock } => {
            if *clock && *value && !q.paused {
                q.turn.paused_at = Some(ctx.t_ms);
            } else if !*value {
                if let Some(at) = q.turn.paused_at.take() {
                    // The turn may have started during the pause (the one the mulligan was waiting
                    // for left).
                    let lasted = ctx.t_ms.saturating_sub(at.max(q.turn.since_ms));
                    q.turn.paused_ms = q.turn.paused_ms.saturating_add(lasted);
                }
            }
            q.paused = *value;
            Ok(())
        }
        // ── Planechase / Archenemy ──
        Action::Planeswalk => {
            let active = ZoneRef::common(SharedZone::ActivePlane);
            let planes = ZoneRef::common(SharedZone::Planes);
            let before = q.zone(&active).to_vec();
            let next = q.zone(&planes).first().copied();
            if before.is_empty() && next.is_none() {
                return Err(Rejection::EmptyZone);
            }
            for id in before {
                move_card(q, id, planes, Spot::Bottom)?;
            }
            if let Some(id) = q.zone(&planes).first().copied() {
                move_card(q, id, active, Spot::Top)?;
            }
            Ok(())
        }
        Action::SetInMotion => {
            let schemes = ZoneRef::from(me, Zone::Schemes);
            let id = q
                .zone(&schemes)
                .first()
                .copied()
                .ok_or(Rejection::EmptyZone)?;
            move_card(q, id, ZoneRef::from(me, Zone::OngoingSchemes), Spot::Top)
        }
        Action::AbandonScheme { card: id } => {
            in_zone(q, *id, &ZoneRef::from(me, Zone::OngoingSchemes))?;
            move_card(q, *id, ZoneRef::from(me, Zone::Schemes), Spot::Bottom)
        }
        // ── Stack ──
        Action::Resolve { card: id, how } => {
            let stack = ZoneRef::common(SharedZone::Stack);
            in_zone(q, *id, &stack)?;
            let c = card(q, *id)?.clone();
            if c.ability.is_some() {
                q.cards.remove(id);
                if let Some(v) = q.zones.get_mut(&stack) {
                    v.retain(|x| x != id);
                }
                q.arrows.retain(|f| !touches_card(f, *id));
            } else {
                let how = match how {
                    ResolveMode::Auto
                        if c.origin.info.is_permanent() || c.origin.info.unidentified =>
                    {
                        ResolveMode::Permanent
                    }
                    ResolveMode::Auto => ResolveMode::Spell,
                    other => *other,
                };
                match how {
                    ResolveMode::Permanent => move_card(
                        q,
                        *id,
                        ZoneRef::from(c.controller, Zone::Battlefield),
                        Spot::Battlefield(None),
                    )?,
                    ResolveMode::AdventureHalf => {
                        move_card(q, *id, ZoneRef::from(c.owner, Zone::Exile), Spot::Top)?
                    }
                    ResolveMode::OmenHalf => {
                        move_card(q, *id, library(c.owner), Spot::Top)?;
                        let random = ctx.random()?;
                        shuffle_zone(q, &library(c.owner), random);
                    }
                    _ => move_card(q, *id, ZoneRef::from(c.owner, Zone::Graveyard), Spot::Top)?,
                }
            }
            // When the stack resolves, the holds are removed.
            for j in &mut q.players {
                if j.signal == Some(Signal::Wait) {
                    j.signal = None;
                }
            }
            Ok(())
        }
        Action::StackAfter { card: id } => {
            card(q, *id)?;
            move_card(q, *id, ZoneRef::common(SharedZone::Stack), Spot::Top)
        }
        // ── Piles ──
        Action::Pile { cards, as_they_are } => {
            without_repeats(cards)?;
            if cards.len() < 2 {
                return Err(Rejection::NotAllowed);
            }
            if *as_they_are {
                return pile_up(q, cards);
            }
            // Catalogue 20 and earlier.
            let (base, rest) = cards.split_first().ok_or(Rejection::NotAllowed)?;
            let battlefield = on_battlefield(q, *base)?;
            let b = card(q, *base)?.clone();
            for id in rest {
                if on_battlefield(q, *id)? != battlefield {
                    return Err(Rejection::NotAllowed);
                }
                let c = card(q, *id)?.clone();
                if b.is_token && c.is_token && c.origin.name == b.origin.name {
                    let total = b_amount(q, *base)?.saturating_add(c.amount);
                    if total > MAX_AMOUNT {
                        return Err(Rejection::Limit);
                    }
                    card_mut(q, *base)?.amount = total;
                    q.cards.remove(id);
                    if let Some(v) = q
                        .zones
                        .get_mut(&ZoneRef::from(battlefield, Zone::Battlefield))
                    {
                        v.retain(|x| x != id);
                    }
                    q.arrows.retain(|f| !touches_card(f, *id));
                    q.combat_deaths.retain(|x| x != id);
                    for o in q.cards.values_mut() {
                        if o.attached_to == Some(*id) {
                            o.attached_to = None;
                        }
                    }
                } else {
                    let m = card_mut(q, *id)?;
                    m.grouped_under = Some(*base);
                    m.pos = b.pos;
                }
            }
            Ok(())
        }
        Action::TakeFromPile {
            pile,
            n,
            as_they_are,
        } => {
            let battlefield = on_battlefield(q, *pile)?;
            let b = card(q, *pile)?.clone();
            if *n == 0 {
                return Err(Rejection::Limit);
            }
            if *as_they_are {
                if under_pile(q, battlefield, *pile).is_empty() {
                    if b.amount < 2 {
                        return Err(Rejection::EmptyZone);
                    }
                    if *n >= b.amount {
                        return Err(Rejection::Limit);
                    }
                }
                let out = take_out(q, battlefield, *pile, *n)?;
                return place_apart(q, battlefield, b.pos, &out);
            }
            // Catalogue 20 and earlier.
            let pos = offset_by(b.pos, 1);
            if b.is_token && b.amount > 1 {
                if *n >= b.amount {
                    return Err(Rejection::Limit);
                }
                card_mut(q, *pile)?.amount -= *n;
                let is_new = create_token(q, battlefield, b.origin.clone(), *n, pos, b.copy_of)?;
                card_mut(q, is_new)?.face = b.face;
                settle::split(q, *pile, is_new);
            } else {
                let under: Vec<CardId> = q
                    .zone(&ZoneRef::from(battlefield, Zone::Battlefield))
                    .iter()
                    .copied()
                    .filter(|id| {
                        q.cards
                            .get(id)
                            .is_some_and(|c| c.grouped_under == Some(*pile))
                    })
                    .collect();
                if under.is_empty() {
                    return Err(Rejection::EmptyZone);
                }
                for (k, id) in under.into_iter().rev().take(*n as usize).enumerate() {
                    let c = card_mut(q, id)?;
                    c.grouped_under = None;
                    c.pos = offset_by(b.pos, k as u32 + 1);
                }
            }
            Ok(())
        }
        Action::SwapPile { pile, delta } => {
            let battlefield = on_battlefield(q, *pile)?;
            let c = card(q, *pile)?;
            if !c.is_token {
                return Err(Rejection::NotAllowed);
            }
            let is_new = i64::from(c.amount) + i64::from(check_delta(*delta)?);
            if is_new > i64::from(MAX_AMOUNT) {
                return Err(Rejection::Limit);
            }
            if is_new <= 0 {
                release_from_battlefield(q, *pile);
                q.cards.remove(pile);
                if let Some(v) = q
                    .zones
                    .get_mut(&ZoneRef::from(battlefield, Zone::Battlefield))
                {
                    v.retain(|x| x != pile);
                }
            } else {
                card_mut(q, *pile)?.amount = is_new as u32;
            }
            Ok(())
        }
        Action::Detach { pile, as_they_are } => {
            if *as_they_are {
                return split_pile(q, *pile);
            }
            // Catalogue 20 and earlier.
            let battlefield = on_battlefield(q, *pile)?;
            let b = card(q, *pile)?.clone();
            if b.is_token && b.amount > 1 {
                if b.amount > MAX_LOOSE_TOKENS {
                    return Err(Rejection::Limit);
                }
                card_mut(q, *pile)?.amount = 1;
                for k in 1..b.amount {
                    let is_new = create_token(
                        q,
                        battlefield,
                        b.origin.clone(),
                        1,
                        offset_by(b.pos, k),
                        b.copy_of,
                    )?;
                    card_mut(q, is_new)?.face = b.face;
                    settle::split(q, *pile, is_new);
                }
            } else {
                let under: Vec<CardId> = q
                    .cards
                    .values()
                    .filter(|c| c.grouped_under == Some(*pile))
                    .map(|c| c.id)
                    .collect();
                for (k, id) in under.into_iter().enumerate() {
                    let c = card_mut(q, id)?;
                    c.grouped_under = None;
                    if c.pos.is_some() {
                        c.pos = offset_by(b.pos, k as u32 + 1);
                    }
                }
            }
            Ok(())
        }
        Action::AttackFromPile { pile, parts, tap } => attack_from_pile(q, me, *pile, parts, *tap),
        // ── Exile, graveyard ──
        Action::Group { cards, under } => {
            if let Some(b) = under {
                card(q, *b)?;
                if cards.contains(b) {
                    return Err(Rejection::NotAllowed);
                }
            }
            every(q, cards, |c| {
                c.grouped_under = *under;
                Ok(())
            })
        }
        Action::RandomFrom {
            zone,
            filter,
            to: a,
        } => {
            let z = zone_of(q, me, *zone)?;
            let candidates: Vec<CardId> = q
                .zone(&z)
                .iter()
                .copied()
                .filter(|id| q.cards.get(id).is_some_and(|c| filter.meets(&c.origin)))
                .collect();
            if candidates.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            let i = ctx.random()?.below(candidates.len() as u64) as usize;
            let id = *candidates.get(i).ok_or(Rejection::NotFound)?;
            let destination = ZoneRef::from(me, *a);
            let spot = if destination.is_battlefield() {
                Spot::Battlefield(None)
            } else {
                Spot::Top
            };
            move_card(q, id, destination, spot)
        }
        Action::AllToBottomRandom { zone } => {
            let z = zone_of(q, me, *zone)?;
            let mut ids = q.zone(&z).to_vec();
            if ids.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            ctx.random()?.shuffle(&mut ids);
            for id in ids {
                move_card(q, id, library(me), Spot::Bottom)?;
            }
            Ok(())
        }
        Action::ShuffleAllIn { zone } => {
            let z = zone_of(q, me, *zone)?;
            let ids = q.zone(&z).to_vec();
            for id in ids {
                move_card(q, id, library(me), Spot::Top)?;
            }
            let random = ctx.random()?;
            shuffle_zone(q, &library(me), random);
            Ok(())
        }
        Action::ExileAll { zone } => {
            let z = zone_of(q, me, *zone)?;
            let ids = q.zone(&z).to_vec();
            if ids.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            for id in ids {
                move_card(q, id, ZoneRef::from(me, Zone::Exile), Spot::Top)?;
            }
            Ok(())
        }
        // ── Sparring ──
        Action::SparringIntensity { intensity } => {
            q.sparring.intensity = *intensity;
            Ok(())
        }
        Action::DecideSparring {
            reaction,
            decision,
            choice,
        } => decide_sparring(q, *reaction, *decision, *choice),
        // ── Communication ──
        Action::Chat { text } => {
            if text.trim().is_empty() || text.chars().count() > MAX_CHAT_LENGTH {
                return Err(Rejection::Limit);
            }
            Ok(())
        }
        Action::QuickNotice { .. } => Ok(()),
        // ── Notes ──
        Action::AddNote {
            text,
            temporary,
            private,
        } => add_note(q, ctx.actor()?, text, *temporary, *private, None, None),
        Action::NoteOnCard {
            text,
            temporary,
            private,
            card,
        } => add_note(q, ctx.actor()?, text, *temporary, *private, *card, None),
        // ── Optional phases, reminders and proliferate ──
        Action::SetStep { step } => {
            if !q.variants.steps || q.mulligan.is_some() {
                return Err(Rejection::NotAllowed);
            }
            q.turn.step = Some(*step);
            Ok(())
        }
        // Always private and attached to a battlefield card: only its author sees it.
        Action::Reminder { card, text, at } => {
            add_note(q, ctx.actor()?, text, false, true, Some(*card), Some(*at))
        }
        Action::Proliferate { cards, players } => proliferate(q, cards, players),
        Action::PileLands => pile_lands(q, me),
        // ── Linked effects ──
        Action::Link { effect } => link(q, me, effect),
        Action::LinkEdit { id, effect } => link_edit(q, *id, effect),
        Action::LinkTargets { id, add, remove } => link_targets(q, *id, add, remove),
        Action::LinkPause { id, value } => {
            linked_mut(q, *id)?.paused = *value;
            Ok(())
        }
        Action::Unlink { ids } => {
            if ids.is_empty() {
                return Err(Rejection::NotAllowed);
            }
            for id in ids {
                linked_mut(q, *id)?;
            }
            q.linked.retain(|e| !ids.contains(&e.id));
            Ok(())
        }
        Action::HoldCards {
            source,
            cards,
            kind,
            lasts,
        } => hold_cards(q, me, *source, cards, *kind, *lasts),
        Action::ReleaseHold { id, back } => release_hold(q, *id, *back),
        Action::Pair { card, with } => pair(q, me, *card, *with),
        Action::Loyalty {
            card: id,
            change,
            text,
            does,
            ..
        } => {
            if text.chars().count() > MAX_TEXT_LENGTH || does.len() > loyalty::MAX_STEPS {
                return Err(Rejection::Limit);
            }
            let controller = on_battlefield(q, *id)?;
            let change = check_delta(*change)?;
            let c = card_mut(q, *id)?;
            let now = loyalty::loyalty_of(c).saturating_add(change);
            if now < 0 {
                return Err(Rejection::NotAllowed);
            }
            c.loyalty_used = true;
            if now == 0 {
                c.counters.remove(loyalty::LOYALTY);
            } else {
                c.counters.insert(loyalty::LOYALTY.into(), now);
            }
            for a in does {
                if !loyalty::may_do(a) {
                    return Err(Rejection::NotAllowed);
                }
                match action_(q, a, ctx, seq) {
                    // An empty library does not stop the rest of the ability.
                    Err(Rejection::EmptyZone) => {}
                    r => r?,
                }
            }
            // Without loyalty it waits for its controller, like a creature that would die.
            if now == 0
                && change < 0
                && !loyalty::survive_at_zero(q, controller)
                && !q.combat_deaths.contains(id)
            {
                q.combat_deaths.push(*id);
            }
            Ok(())
        }
        Action::Unpair { card } => {
            linked::pairs::partner(q, *card).ok_or(Rejection::NotFound)?;
            // What the pair gave goes away in `settle`.
            q.pairs.retain(|(a, b)| a != card && b != card);
            Ok(())
        }
        Action::ControlTurn { player, mode } => control_turn(q, me, *player, *mode),
        // ── Looks ──
        Action::ChangePlaymat { playmat } => {
            if playmat.as_ref().is_some_and(|t| !valid_playmat(t)) {
                return Err(Rejection::NotAllowed);
            }
            q.player_mut(ctx.actor()?)
                .ok_or(Rejection::NotFound)?
                .playmat = playmat.clone();
            Ok(())
        }
        Action::AttachNote { id, card } => {
            if let Some(c) = card {
                on_the_battlefield(q, *c)?;
            }
            q.notes
                .iter_mut()
                .find(|n| n.id == *id)
                .ok_or(Rejection::NotFound)?
                .card = *card;
            Ok(())
        }
        Action::EditNote {
            id,
            text,
            temporary,
            private,
        } => {
            let text = note_text(text)?;
            let n = q
                .notes
                .iter_mut()
                .find(|n| n.id == *id)
                .ok_or(Rejection::NotFound)?;
            n.text = text;
            n.temporary = *temporary;
            // A reminder is only for its author: editing it does not make it public.
            n.private = *private || n.reminder.is_some();
            Ok(())
        }
        Action::RemoveNote { id } => {
            let before = q.notes.len();
            q.notes.retain(|n| n.id != *id);
            if q.notes.len() == before {
                return Err(Rejection::NotFound);
            }
            Ok(())
        }
        // ── End ──
        Action::Finish { outcome } => {
            for j in &outcome.winners {
                player_exists(q, *j)?;
            }
            if outcome.note.chars().count() > MAX_CHAT_LENGTH {
                return Err(Rejection::Limit);
            }
            q.end = Some(outcome.clone());
            Ok(())
        }
        // The session does these (`log.rs`).
        Action::Restart | Action::Undo { .. } | Action::Redo => {
            let _ = seq;
            Err(Rejection::NotAllowed)
        }
        Action::RollDice { .. } | Action::Coin { .. } | Action::PlanarDie => {
            // They arrive resolved as `Change::Dice`, `Coins`, `PlanarDie`.
            Err(Rejection::NotAllowed)
        }
    }
}

fn linked_mut(q: &mut Game, id: u32) -> Result<&mut LinkedEffect, Rejection> {
    q.linked
        .iter_mut()
        .find(|e| e.id == id)
        .ok_or(Rejection::NotFound)
}

/// A name as it is kept: without leading and trailing spaces (`linked::is_sound` has already
/// checked the length).
fn trimmed(v: &[String]) -> Vec<String> {
    v.iter().map(|x| x.trim().to_string()).collect()
}

/// Links an effect (`Action::Link`).
fn link(q: &mut Game, me: PlayerId, e: &NewEffect) -> Result<(), Rejection> {
    if q.linked.len() >= linked::MAX_LINKED {
        return Err(Rejection::Limit);
    }
    let (gives, to) = checked(q, me, e)?;
    let source = e.source.map(|id| card(q, id)).transpose()?;
    let (source_face, source_face_down, controller) =
        source.map_or((0, false, me), |c| (c.face, c.face_down, c.controller));
    let id = q.linked.iter().map(|x| x.id).max().unwrap_or(0) + 1;
    q.linked.push(LinkedEffect {
        id,
        author: me,
        source: e.source,
        source_face,
        source_face_down,
        controller,
        gives,
        to,
        lasts: e.lasts,
        condition: e.condition.clone(),
        paused: false,
        offer: e.offer,
    });
    Ok(())
}

/// Changes an effect in force (`Action::LinkEdit`). It is worked out as if it were not there yet:
/// what it gives now does not count for whom it reaches.
fn link_edit(q: &mut Game, id: u32, e: &NewEffect) -> Result<(), Rejection> {
    let i = q
        .linked
        .iter()
        .position(|x| x.id == id)
        .ok_or(Rejection::NotFound)?;
    let old = q.linked.remove(i);
    if e.source != old.source {
        return Err(Rejection::NotAllowed);
    }
    // What lasts until end of turn outlives its source: then it can no longer ask for it.
    let source = linked::source_there(q, &old);
    let asked = NewEffect {
        source,
        ..e.clone()
    };
    let (gives, to) = checked(q, old.controller, &asked)?;
    let controller = match source {
        Some(id) => card(q, id)?.controller,
        None => old.controller,
    };
    let new = LinkedEffect {
        controller,
        gives,
        to,
        lasts: e.lasts,
        condition: e.condition.clone(),
        ..old
    };
    q.linked.insert(i, new);
    Ok(())
}

/// What an effect that is asked for gives and to whom, once checked.
fn checked(q: &Game, me: PlayerId, e: &NewEffect) -> Result<(linked::Gives, Targets), Rejection> {
    if !linked::is_sound(e) {
        return Err(Rejection::NotAllowed);
    }
    if let Some(id) = e.source {
        on_the_battlefield(q, id)?;
        let c = card(q, id)?;
        if e.lasts == Lasts::WhileSourceTapped && !c.tapped {
            return Err(Rejection::NotAllowed);
        }
    }
    if let Lasts::UntilTurnOf { player } = e.lasts {
        player_exists(q, player)?;
    }
    match &e.to {
        Targets::Cards { cards } | Targets::Group { except: cards, .. } => {
            // An empty list is only refused where it says who has the effect (`is_sound`).
            if !cards.is_empty() {
                without_repeats(cards)?;
            }
            for id in cards {
                on_the_battlefield(q, *id)?;
            }
        }
        Targets::AttachedTo | Targets::Source | Targets::Pair | Targets::Nobody => {}
    }
    if e.to == Targets::Pair {
        let source = e.source.ok_or(Rejection::NotFound)?;
        linked::pairs::partner(q, source).ok_or(Rejection::NotAllowed)?;
    }
    // Only a list of cards can say which of them have already skipped their untap; a group taken
    // as it is now (`snapshot`) becomes one below.
    let is_list = matches!(e.to, Targets::Cards { .. })
        || (e.snapshot && matches!(e.to, Targets::Group { .. }));
    if e.lasts == Lasts::NextUntap && !is_list {
        return Err(Rejection::NotAllowed);
    }
    // Nor can a living group say which of its creatures have already dealt their damage.
    if e.lasts == Lasts::CombatDamage
        && (matches!(e.to, Targets::Nobody)
            || (matches!(e.to, Targets::Group { .. }) && !e.snapshot))
    {
        return Err(Rejection::NotAllowed);
    }
    let (mut gives, mut to) = (e.gives.clone(), e.to.clone());
    if e.snapshot {
        gives = linked::counted_now(q, me, e);
        if matches!(to, Targets::Group { .. }) {
            let cards = linked::reach_of(q, me, e);
            if cards.is_empty() {
                return Err(Rejection::NotFound);
            }
            to = Targets::Cards { cards };
        }
    }
    gives.traits = trimmed(&gives.traits);
    gives.player_effects = trimmed(&gives.player_effects);
    Ok((gives, to))
}

/// Pairs two creatures (`Action::Pair`) and links what either says it gives to both.
fn pair(q: &mut Game, me: PlayerId, x: CardId, y: CardId) -> Result<(), Rejection> {
    linked::pairs::check(q, x, y)?;
    let members = [one_of_the_pile(q, x)?, one_of_the_pile(q, y)?];
    q.pairs.push((members[0], members[1]));
    for id in members {
        let c = card(q, id)?;
        for i in linked::pairs::offers_of(c) {
            let offer = card(q, id)?.origin.info.offers.get(i as usize);
            let Some(OfferDoes::Effect {
                gives,
                to,
                lasts,
                condition,
                snapshot,
            }) = offer.map(|o| o.does.clone())
            else {
                continue;
            };
            let e = NewEffect {
                source: Some(id),
                gives,
                to,
                lasts,
                condition,
                offer: Some(i),
                snapshot,
            };
            link(q, me, &e)?;
        }
    }
    Ok(())
}

/// A single creature: of a pile of tokens, one of them, set apart as it is.
fn one_of_the_pile(q: &mut Game, pile: CardId) -> Result<CardId, Rejection> {
    let base = card(q, pile)?.clone();
    if !(base.is_token && base.amount > 1) {
        return Ok(pile);
    }
    let battlefield = on_battlefield(q, pile)?;
    card_mut(q, pile)?.amount -= 1;
    let pos = base.pos.map(|p| beside(q, battlefield, p));
    same_token(q, battlefield, &base, 1, pos)
}

/// Puts cards in an effect or takes them out (`Action::LinkTargets`).
fn link_targets(q: &mut Game, id: u32, add: &[CardId], remove: &[CardId]) -> Result<(), Rejection> {
    for c in add.iter().chain(remove) {
        on_the_battlefield(q, *c)?;
    }
    let e = linked_mut(q, id)?;
    // In a group what is listed is what is left out: the other way round.
    let (list, enter, leave) = match &mut e.to {
        Targets::Cards { cards } => (cards, add, remove),
        Targets::Group { except, .. } => (except, remove, add),
        Targets::AttachedTo | Targets::Source | Targets::Pair | Targets::Nobody => {
            return Err(Rejection::NotAllowed)
        }
    };
    list.retain(|c| !leave.contains(c));
    for c in enter {
        if !list.contains(c) {
            list.push(*c);
        }
    }
    if list.len() > linked::MAX_TARGETS {
        return Err(Rejection::Limit);
    }
    Ok(())
}

/// Exiles or steals cards while something lasts (`Action::HoldCards`).
fn hold_cards(
    q: &mut Game,
    me: PlayerId,
    source: Option<CardId>,
    cards: &[CardId],
    kind: HoldKind,
    lasts: Lasts,
) -> Result<(), Rejection> {
    without_repeats(cards)?;
    if q.holds.len() >= linked::MAX_LINKED || cards.len() > linked::MAX_TARGETS {
        return Err(Rejection::Limit);
    }
    if cards.is_empty()
        || matches!(lasts, Lasts::NextUntap | Lasts::CombatDamage)
        || (lasts.needs_source() && source.is_none())
        || source.is_some_and(|s| cards.contains(&s))
    {
        return Err(Rejection::NotAllowed);
    }
    let mut controller = me;
    if let Some(id) = source {
        on_the_battlefield(q, id)?;
        let c = card(q, id)?;
        if lasts == Lasts::WhileSourceTapped && !c.tapped {
            return Err(Rejection::NotAllowed);
        }
        controller = c.controller;
    }
    if let Lasts::UntilTurnOf { player } = lasts {
        player_exists(q, player)?;
    }
    let mut held = Vec::new();
    for id in cards {
        let (from, _) = q.location(*id).ok_or(Rejection::NotFound)?;
        match kind {
            HoldKind::Exile => {
                if from.is(Zone::Exile) {
                    return Err(Rejection::NotAllowed);
                }
                let owner = card(q, *id)?.owner;
                move_card(q, *id, ZoneRef::from(owner, Zone::Exile), Spot::Top)?;
                // A token ceases to exist: there is nothing to give back.
                if !q.cards.contains_key(id) {
                    continue;
                }
            }
            HoldKind::Control => {
                if on_battlefield(q, *id)? == me {
                    return Err(Rejection::NotAllowed);
                }
                move_to_battlefield_of(q, *id, me)?;
                card_mut(q, *id)?.return_to = None;
            }
        }
        held.push(HeldCard { card: *id, from });
    }
    if held.is_empty() {
        return Ok(());
    }
    let id = q.holds.iter().map(|h| h.id).max().unwrap_or(0) + 1;
    q.holds.push(Hold {
        id,
        author: me,
        source,
        controller,
        kind,
        cards: held,
        lasts,
        released: false,
    });
    Ok(())
}

/// Ends a hold (`Action::ReleaseHold`).
fn release_hold(q: &mut Game, id: u32, back: bool) -> Result<(), Rejection> {
    let h = q
        .holds
        .iter()
        .find(|h| h.id == id)
        .cloned()
        .ok_or(Rejection::NotFound)?;
    if !back {
        q.holds.retain(|x| x.id != id);
        return Ok(());
    }
    match h.kind {
        HoldKind::Control => settle::end_control(q, &h, move_to_battlefield_of),
        HoldKind::Exile => {
            q.holds.retain(|x| x.id != id);
            for held in &h.cards {
                if let Some(z) = settle::way_back(q, held) {
                    move_card(q, held.card, z, Spot::Top)?;
                }
            }
            Ok(())
        }
    }
}

fn b_amount(q: &Game, id: CardId) -> Result<u32, Rejection> {
    Ok(card(q, id)?.amount)
}

fn limit(n: u32) -> Result<(), Rejection> {
    if n == 0 || n > 1_000 {
        Err(Rejection::Limit)
    } else {
        Ok(())
    }
}

/// A counter or keyword name: without leading and trailing spaces, 1 to 30 characters.
fn short_name(s: &str) -> Result<String, Rejection> {
    let t = s.trim();
    if t.is_empty() || t.chars().count() > 30 {
        return Err(Rejection::Limit);
    }
    Ok(t.to_string())
}

/// Runs `f` with the top `n` of the actor's library.
fn from_top<F>(q: &mut Game, me: PlayerId, n: u32, mut f: F) -> Result<(), Rejection>
where
    F: FnMut(&mut Game, CardId) -> Result<(), Rejection>,
{
    let ids: Vec<CardId> = q
        .zone(&library(me))
        .iter()
        .take(n as usize)
        .copied()
        .collect();
    if ids.is_empty() {
        return Err(Rejection::EmptyZone);
    }
    for id in ids {
        f(q, id)?;
    }
    Ok(())
}

fn eliminate(q: &mut Game, j: PlayerId, by: Option<PlayerId>, t_ms: u64) -> Result<(), Rejection> {
    if let Some(p) = by {
        player_exists(q, p)?;
    }
    let round = q.turn.round;
    let x = q.player_mut(j).ok_or(Rejection::NotFound)?;
    if x.eliminated.is_some() {
        return Err(Rejection::NotAllowed);
    }
    x.eliminated = Some(Elimination { round, by });
    // Whoever leaves neither controls anyone's turn nor has theirs controlled.
    q.turn.next_controllers.retain(|(p, c)| *p != j && *c != j);
    if q.turn.controller == Some(j) {
        q.turn.controller = None;
    }
    // In the mulligan, whoever leaves is no longer needed to start.
    if let Some(m) = q.mulligan.clone() {
        let missing = q
            .players
            .iter()
            .any(|x| x.eliminated.is_none() && !m.decided.contains(&x.id));
        if !missing && q.players.iter().any(|x| x.eliminated.is_none()) {
            q.mulligan = None;
            q.turn.number = 1;
            q.turn.round = 1;
            q.turn.since_ms = t_ms;
            q.turn.paused_ms = 0;
            let first = if q
                .player(q.turn.first)
                .is_some_and(|x| x.eliminated.is_none())
            {
                q.turn.first
            } else {
                next_seat(q, q.turn.first)
                    .map(|x| x.0)
                    .ok_or(Rejection::NotAllowed)?
            };
            q.turn.first = first;
            q.turn.active = first;
            start_turn(q, first)?;
        }
        return Ok(());
    }
    // If the one who dies is the active one, the turn passes by itself.
    if q.turn.active == j && q.players.iter().any(|x| x.eliminated.is_none()) {
        pass_turn(q, t_ms, None)?;
    }
    Ok(())
}

/// `Action::PileLands`: `j`'s lands, piled by the colours of mana they make and by whether they
/// are tapped. Each group goes onto the pile it already has (the first one, if there are
/// several: they join) or onto the first land of the group. Only what moves changes.
fn pile_lands(q: &mut Game, j: PlayerId) -> Result<(), Rejection> {
    let battlefield = ZoneRef::from(j, Zone::Battlefield);
    let ids: Vec<CardId> = q.zone(&battlefield).to_vec();
    // What something is attached to is not piled: it would drag the aura or equipment under.
    let carries: BTreeSet<CardId> = q.cards.values().filter_map(|c| c.attached_to).collect();
    let has_pile: BTreeSet<CardId> = q.cards.values().filter_map(|c| c.grouped_under).collect();
    let mut groups: BTreeMap<(String, bool), Vec<CardId>> = BTreeMap::new();
    for id in &ids {
        let Some(c) = q.cards.get(id) else { continue };
        let i = &c.origin.info;
        if !i.is_land
            || i.mana.is_empty()
            || c.is_token
            || c.face_down
            || c.controller != j
            || c.attached_to.is_some()
            || c.grouped_under.is_some()
            || carries.contains(id)
        {
            continue;
        }
        let key: String = i.mana.iter().collect();
        groups.entry((key, c.tapped)).or_default().push(*id);
    }
    let mut changed = false;
    for heads in groups.values() {
        if heads.len() < 2 {
            continue;
        }
        let base = heads
            .iter()
            .copied()
            .find(|id| has_pile.contains(id))
            .or_else(|| heads.first().copied())
            .ok_or(Rejection::NotFound)?;
        let pos = card(q, base)?.pos;
        for id in heads.iter().copied().filter(|id| *id != base) {
            for c in q.cards.values_mut() {
                if c.id == id || c.grouped_under == Some(id) {
                    c.grouped_under = Some(base);
                    c.pos = pos;
                }
            }
            changed = true;
        }
    }
    if changed {
        Ok(())
    } else {
        Err(Rejection::NotAllowed)
    }
}

/// `Action::ControlTurn`: `me` takes control of `player`'s next turn or of the one under way,
/// or ends it. Who may end it is checked by `resolve`.
fn control_turn(
    q: &mut Game,
    me: PlayerId,
    player: PlayerId,
    mode: TurnControlMode,
) -> Result<(), Rejection> {
    let x = q.player(player).ok_or(Rejection::NotFound)?;
    match mode {
        TurnControlMode::Next | TurnControlMode::Current => {
            if player == me || x.eliminated.is_some() {
                return Err(Rejection::NotAllowed);
            }
            if mode == TurnControlMode::Current {
                if q.turn.active != player || q.mulligan.is_some() {
                    return Err(Rejection::NotAllowed);
                }
                q.turn.controller = Some(me);
            } else {
                q.turn.next_controllers.retain(|(p, _)| *p != player);
                q.turn.next_controllers.push((player, me));
            }
        }
        TurnControlMode::End => {
            let before = q.turn.next_controllers.len();
            q.turn.next_controllers.retain(|(p, _)| *p != player);
            let mut ended = before != q.turn.next_controllers.len();
            if q.turn.active == player && q.turn.controller.is_some() {
                q.turn.controller = None;
                ended = true;
            }
            if !ended {
                return Err(Rejection::NotAllowed);
            }
        }
    }
    Ok(())
}

fn arrange(q: &mut Game, j: PlayerId) {
    let battlefield = ZoneRef::from(j, Zone::Battlefield);
    let ids: Vec<CardId> = q.zone(&battlefield).to_vec();
    let mut rows: [Vec<(String, CardId)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for id in &ids {
        let Some(c) = q.cards.get(id) else { continue };
        if c.attached_to.is_some() || c.grouped_under.is_some() {
            continue;
        }
        let i = match row(&c.origin.info) {
            1_600 => 0,
            8_000 => 2,
            _ => 1,
        };
        // Face down there is no knowing what it is: with the creatures.
        let i = if c.face_down { 0 } else { i };
        if let Some(f) = rows.get_mut(i) {
            f.push((c.origin.name.to_lowercase(), *id));
        }
    }
    let ys = [1_600u16, 4_800, 8_000];
    for (f, y) in rows.iter_mut().zip(ys) {
        f.sort();
        let n = f.len() as u32;
        if n == 0 {
            continue;
        }
        let step = (9_200 / n).min(720);
        for (k, (_, id)) in f.iter().enumerate() {
            let x = (400 + k as u32 * step).min(u32::from(MAX_POS)) as u16;
            if let Some(c) = q.cards.get_mut(id) {
                c.pos = Some(Pos::is_new(x, y));
            }
        }
    }
    let battlefield_ids: Vec<CardId> = ids;
    for id in battlefield_ids {
        let base = q.cards.get(&id).and_then(|c| c.grouped_under);
        if let Some(b) = base {
            let pos = q.cards.get(&b).and_then(|c| c.pos);
            if let Some(c) = q.cards.get_mut(&id) {
                c.pos = pos;
            }
        }
    }
}

fn decide_sparring(
    q: &mut Game,
    reaction: u64,
    decision: Decision,
    choice: Option<CardId>,
) -> Result<(), Rejection> {
    let i = q
        .sparring
        .reactions
        .iter()
        .position(|r| r.reaction.id == reaction)
        .ok_or(Rejection::NotFound)?;
    let r = q
        .sparring
        .reactions
        .get(i)
        .cloned()
        .ok_or(Rejection::NotFound)?;
    if r.decision.is_some() {
        return Err(Rejection::NotAllowed);
    }
    if decision == Decision::Accept {
        let targets: Vec<CardId> = match r.reaction.kind {
            ReactionKind::Sacrifice => {
                let e = choice.ok_or(Rejection::NotAllowed)?;
                on_battlefield(q, e)?;
                vec![e]
            }
            _ => r.reaction.target.clone(),
        };
        for id in targets {
            // What is no longer where it was is skipped (the player moved it).
            let Some((z, _)) = q.location(id) else {
                continue;
            };
            let Some(c) = q.cards.get(&id).cloned() else {
                continue;
            };
            let destination = match r.reaction.kind {
                ReactionKind::CounterSpell => {
                    // On the stack, or already on the battlefield if it was played without going through it.
                    if z != ZoneRef::common(SharedZone::Stack) && !z.is_battlefield() {
                        continue;
                    }
                    ZoneRef::from(c.owner, Zone::Graveyard)
                }
                ReactionKind::Bounce => {
                    if !z.is_battlefield() {
                        continue;
                    }
                    ZoneRef::from(c.owner, Zone::Hand)
                }
                _ => {
                    if !z.is_battlefield() {
                        continue;
                    }
                    if r.reaction.exiles {
                        ZoneRef::from(c.owner, Zone::Exile)
                    } else {
                        ZoneRef::from(c.owner, Zone::Graveyard)
                    }
                }
            };
            move_card(q, id, destination, Spot::Top)?;
        }
    }
    if let Some(x) = q.sparring.reactions.get_mut(i) {
        x.decision = Some(decision);
    }
    Ok(())
}

/// The face of the planar die (1 = planeswalk, 2 = chaos, the rest nothing).
pub fn planar_face(value: u32) -> PlanarFace {
    match value {
        1 => PlanarFace::Planeswalk,
        2 => PlanarFace::Chaos,
        _ => PlanarFace::Blank,
    }
}

/// One of the other imagined opponents, by its position in `extra_ghosts`.
fn other_ghost(q: &mut Game, i: u8) -> Result<&mut GhostLife, Rejection> {
    q.extra_ghosts
        .get_mut(usize::from(i))
        .ok_or(Rejection::NotFound)
}

/// Commander damage also takes away life (unless it is infect damage, `takes_life` false,
/// from the combat assistance); it never goes below 0.
fn commander_damage_to(f: &mut GhostLife, commander: CardId, d: i32, takes_life: bool) {
    let v = f.commander_damage.entry(commander).or_insert(0);
    let before = *v;
    *v = v.saturating_add(d).max(0);
    let applied = *v - before;
    if *v == 0 {
        f.commander_damage.remove(&commander);
    }
    if takes_life {
        f.life = f.life.saturating_sub(applied);
    }
}

fn poison(q: &mut Game, player: PlayerId, delta: i32) -> Result<(), Rejection> {
    let d = check_delta(delta)?;
    let j = q.player_mut(player).ok_or(Rejection::NotFound)?;
    j.poison = j.poison.saturating_add(d).max(0);
    Ok(())
}

/// A commander's damage to a player: its counter and, unless it is infect damage (`takes_life`
/// false, from the combat assistance), as much life.
fn commander_damage(
    q: &mut Game,
    player: PlayerId,
    commander: CardId,
    delta: i32,
    takes_life: bool,
) -> Result<(), Rejection> {
    let d = check_delta(delta)?;
    card(q, commander)?;
    let j = q.player_mut(player).ok_or(Rejection::NotFound)?;
    let v = j.commander_damage.entry(commander).or_insert(0);
    let before = *v;
    *v = v.saturating_add(d).max(0);
    // Removing more than was recorded leaves the counter at 0, and life only recovers what was
    // really removed.
    let applied = *v - before;
    if *v == 0 {
        j.commander_damage.remove(&commander);
    }
    if takes_life {
        life(q, player, -applied)
    } else {
        Ok(())
    }
}

/// The ghost of an endpoint (the first or one of the others).
fn ghost_mut(q: &mut Game, e: Endpoint) -> Result<&mut GhostLife, Rejection> {
    match e {
        Endpoint::Ghost => q.ghost.as_mut().ok_or(Rejection::NotFound),
        Endpoint::OtherGhost(i) => other_ghost(q, i),
        Endpoint::Player(_) | Endpoint::Card(_) => Err(Rejection::NotFound),
    }
}

/// The most turns of the ghosts that are counted for the summary.
const MAX_FACED: usize = 2_000;

/// The most entries of each list of a confirmed combat.
const MAX_COMBAT_ENTRIES: usize = 200;

/// A combat of the combat assistance, confirmed (`Action::ResolveCombat`).
fn resolve_combat(
    q: &mut Game,
    against: Endpoint,
    o: &crate::combat::CombatOutcome,
) -> Result<(), Rejection> {
    if !q.variants.combat {
        return Err(Rejection::NotAllowed);
    }
    let m = crate::combat::fight_of(q, against);
    if m.attackers.is_empty() {
        return Err(Rejection::NotAllowed);
    }
    if [o.hits.len(), o.gains.len(), o.counters.len(), o.dies.len()]
        .iter()
        .any(|n| *n > MAX_COMBAT_ENTRIES)
    {
        return Err(Rejection::Limit);
    }
    let in_fight =
        |id: &CardId| m.attackers.contains(id) || m.blockers.contains(id) || m.targets.contains(id);
    let positive = |n: i32| -> Result<i32, Rejection> {
        let n = check_delta(n)?;
        if n < 0 {
            Err(Rejection::Limit)
        } else {
            Ok(n)
        }
    };
    for h in &o.hits {
        if h.to != against {
            return Err(Rejection::NotPermitted);
        }
        let lost = positive(h.life)?;
        let poisoned = positive(h.poison)?;
        for c in &h.commander {
            if !m.attackers.contains(&c.card) {
                return Err(Rejection::NotPermitted);
            }
            positive(c.damage)?;
        }
        let from_commanders: i32 = h
            .commander
            .iter()
            .filter(|c| c.takes_life)
            .map(|c| c.damage)
            .sum();
        let taken = lost.saturating_add(from_commanders);
        match against {
            Endpoint::Player(j) => {
                if q.turn.ghosts.is_some() {
                    if let Some(f) = q.faced.last_mut() {
                        f.taken = f.taken.saturating_add(taken);
                    }
                }
                life(q, j, -lost)?;
                poison(q, j, poisoned)?;
                for c in &h.commander {
                    commander_damage(q, j, c.card, c.damage, c.takes_life)?;
                }
            }
            Endpoint::Ghost | Endpoint::OtherGhost(_) => {
                for c in &h.commander {
                    card(q, c.card)?;
                }
                let f = ghost_mut(q, against)?;
                f.life = f.life.saturating_sub(lost);
                f.poison = f.poison.saturating_add(poisoned);
                if let Some(b) = f.board.as_mut() {
                    b.hurt = b.hurt.saturating_add(taken);
                }
                for c in &h.commander {
                    commander_damage_to(f, c.card, c.damage, c.takes_life);
                }
            }
            Endpoint::Card(_) => return Err(Rejection::NotPermitted),
        }
    }
    for (j, n) in &o.gains {
        if !m.players.contains(j) {
            return Err(Rejection::NotPermitted);
        }
        let n = positive(*n)?;
        life(q, *j, n)?;
    }
    for (id, kind, n) in &o.counters {
        if !in_fight(id) {
            return Err(Rejection::NotPermitted);
        }
        let kind = short_name(kind)?;
        let n = check_delta(*n)?;
        let c = card_mut(q, *id)?;
        let v = c.counters.entry(kind.clone()).or_insert(0);
        *v = v.saturating_add(n);
        if *v == 0 {
            c.counters.remove(&kind);
        }
    }
    for id in &o.dies {
        if in_fight(id) && on_battlefield(q, *id).is_ok() && !q.combat_deaths.contains(id) {
            q.combat_deaths.push(*id);
        }
    }
    // The combat closes: its attacks and the blocks of its attackers go (also the attack arrows
    // drawn to an attacker, which count as blocks).
    q.arrows.retain(|f| {
        let Endpoint::Card(from) = f.from else {
            return true;
        };
        let attacks = f.kind == ArrowKind::Attack && m.attackers.contains(&from);
        let blocks = matches!(f.kind, ArrowKind::Block | ArrowKind::Attack)
            && matches!(f.to, Endpoint::Card(to) if m.attackers.contains(&to));
        !(attacks || blocks)
    });
    Ok(())
}

/// A playmat coming from another player: only an own image (it travels over the
/// network requested by its fingerprint) with a fingerprint and sizes that make sense.
fn valid_playmat(r: &ImageRef) -> bool {
    match r {
        ImageRef::Custom {
            sha256,
            width,
            height,
        } => {
            sha256.len() == 64
                && sha256.chars().all(|c| c.is_ascii_hexdigit())
                && (1..=4096).contains(width)
                && (1..=4096).contains(height)
        }
        ImageRef::Scryfall { .. } | ImageRef::Generic => false,
    }
}
