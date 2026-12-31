//! **What each one sees**: the table view for the screen and its patches.
//!
//! 🛑 It is what protects the hidden. Of a zone the viewer cannot see, only **the
//! number** of cards goes (no ids and no order: a known card cannot be tracked by its id
//! after shuffling), plus the ones they know (the revealed top one, those they are
//! looking at), with their place. A face-down card they do not know goes without
//! `origin`, only with its back.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::apply::Touched;
use crate::combat::effects::{given, GivenTraits};
use crate::combat::CombatView;
use crate::death::{out_of_game, Cause};
use crate::format::{Format, Options, Variants};
use crate::ghosts::GhostBoard;
use crate::ids::{CardId, PlayerId, TeamId};
use crate::linked::{self, Applied, AppliedEffect, Hold, LinkedEffect};
use crate::model::{
    Arrow, Card, CardOrigin, Designations, Elimination, Game, GhostLife, ImageRef, Label, Marker,
    MulliganState, Note, Outcome, Player, Pos, Pt, Signal, Team, Turn, Zone, ZoneRef,
};
use crate::sparring::SparringState;
use crate::visibility::{open_zone, sees, Viewer};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableView {
    /// The `seq` of the last event.
    #[ts(type = "number")]
    pub version: u64,
    /// Who is looking (`None` = spectator or replay).
    #[serde(alias = "yo")]
    pub me: Option<PlayerId>,
    #[serde(alias = "formato")]
    pub format: Format,
    #[serde(alias = "variantes")]
    pub variants: Variants,
    #[serde(alias = "opciones")]
    pub options: Options,
    #[serde(alias = "jugadores")]
    pub players: Vec<PlayerView>,
    /// Sorted by id.
    #[serde(alias = "cartas")]
    pub cards: Vec<CardView>,
    /// Sorted by zone.
    #[serde(alias = "zonas")]
    pub zones: Vec<ZoneView>,
    pub general: GeneralView,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GeneralView {
    #[serde(alias = "turno")]
    pub turn: Turn,
    #[serde(alias = "equipos")]
    pub teams: Vec<Team>,
    #[serde(alias = "flechas")]
    pub arrows: Vec<Arrow>,
    #[serde(alias = "bolitas")]
    pub markers: Vec<Marker>,
    /// The notes this viewer can read (private ones, only their author).
    #[serde(alias = "notas")]
    pub notes: Vec<Note>,
    #[serde(alias = "designaciones")]
    pub designations: Designations,
    #[serde(alias = "pausada")]
    pub paused: bool,
    #[serde(alias = "fantasma")]
    pub ghost: Option<GhostLife>,
    #[serde(alias = "fantasmasExtra")]
    pub extra_ghosts: Vec<GhostLife>,
    pub sparring: SparringState,
    pub mulligan: Option<MulliganState>,
    #[serde(alias = "fin")]
    pub end: Option<Outcome>,
    /// The combat assistance's proposal of each combat going on (`combat::propose`; only with
    /// `Variants.combat`). It only uses the battlefield, so it is the same for everyone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub combat: Option<CombatView>,
    /// What the last confirmed combat says would die (`Game.combat_deaths`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<CardId>>", optional)]
    pub combat_deaths: Vec<CardId>,
    /// The linked effects in force (catalogue 13). They only name cards of the battlefield, so
    /// they are the same for everyone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<LinkedView>>", optional)]
    pub linked: Vec<LinkedView>,
    /// What cards hold: exiled or stolen (catalogue 13).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Hold>>", optional)]
    pub holds: Vec<Hold>,
    /// The creatures paired with each other (Soulbond, catalogue 17).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<(CardId, CardId)>>", optional)]
    pub pairs: Vec<(CardId, CardId)>,
}

/// A linked effect and whether it counts now (paused, its condition not met, its source phased
/// out or turned over: it does not).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkedView {
    pub effect: LinkedEffect,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayerView {
    pub id: PlayerId,
    #[serde(alias = "nombre")]
    pub name: String,
    pub color: String,
    #[serde(alias = "equipo")]
    pub team: Option<TeamId>,
    #[serde(alias = "vida")]
    pub life: i32,
    #[serde(alias = "veneno")]
    pub poison: i32,
    #[serde(alias = "contadores")]
    pub counters: BTreeMap<String, i32>,
    #[serde(alias = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    #[serde(alias = "lanzamientos")]
    pub cast_count: BTreeMap<CardId, u32>,
    #[serde(alias = "sinCosteExtra")]
    pub no_extra_cost: Vec<CardId>,
    #[serde(alias = "tapete")]
    pub playmat: Option<ImageRef>,
    pub mulligans: u8,
    #[serde(alias = "eliminado")]
    pub eliminated: Option<Elimination>,
    /// Has reached a limit (life, poison, commander) and has not been eliminated: the table
    /// warns and the person confirms it (G8).
    #[serde(alias = "fueraDeJuego")]
    pub out_of_game: Option<Cause>,
    #[serde(alias = "manoRevelada")]
    pub hand_revealed: bool,
    #[serde(alias = "deArribaRevelada")]
    pub top_revealed: bool,
    #[serde(alias = "senal")]
    pub signal: Option<Signal>,
    /// The tokens of their deck (only the viewer's).
    #[serde(alias = "fichas")]
    pub tokens: Vec<CardOrigin>,
    #[serde(alias = "dorso")]
    pub back: ImageRef,
    /// The effects on combat marked on them (`Player.combat_effects`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub combat_effects: Vec<String>,
    /// Their commanders share the tax (`Game::shares_tax`): `cast_count` is then the times
    /// any of them has been lost.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shares_tax: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardView {
    pub id: CardId,
    #[serde(alias = "zona")]
    pub zone: ZoneRef,
    #[serde(alias = "dueno")]
    pub owner: PlayerId,
    #[serde(alias = "controlador")]
    pub controller: PlayerId,
    /// `None`: face down and not known to them.
    #[serde(alias = "origen")]
    pub origin: Option<CardOrigin>,
    #[serde(alias = "dorso")]
    pub back: ImageRef,
    #[serde(alias = "cara")]
    pub face: u8,
    #[serde(alias = "girada")]
    pub tapped: bool,
    #[serde(alias = "bocaAbajo")]
    pub face_down: bool,
    #[serde(alias = "faseFuera")]
    pub phased_out: bool,
    #[serde(alias = "noEndereza")]
    pub does_not_untap: bool,
    #[serde(alias = "contadores")]
    pub counters: BTreeMap<String, i32>,
    #[serde(alias = "palabrasClave")]
    pub keywords: Vec<String>,
    #[serde(alias = "etiquetas")]
    pub labels: Vec<Label>,
    pub pt: Pt,
    #[serde(alias = "adjuntaA")]
    pub attached_to: Option<CardId>,
    /// With control stolen until end of turn: whom it goes back to.
    #[serde(alias = "devolverA")]
    pub return_to: Option<PlayerId>,
    pub pos: Option<Pos>,
    pub z: u32,
    #[serde(alias = "resaltada")]
    pub highlighted: Option<u8>,
    #[serde(alias = "esFicha")]
    pub is_token: bool,
    #[serde(alias = "copiaDe")]
    pub copy_of: Option<CardId>,
    #[serde(alias = "cantidad")]
    pub amount: u32,
    #[serde(alias = "agrupadaBajo")]
    pub grouped_under: Option<CardId>,
    #[serde(alias = "llegoEnRonda")]
    pub entered_round: u32,
    #[serde(alias = "habilidad")]
    pub ability: Option<String>,
    /// The viewer is looking at it (scry, search): so the screen knows what to show in the
    /// dialog.
    #[serde(alias = "mirada")]
    pub being_viewed: bool,
    /// Revealed to everyone (in a hidden zone).
    #[serde(alias = "revelada")]
    pub revealed: bool,
    /// What the linked effects give it now, one by one (catalogue 13).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AppliedEffect>>", optional)]
    pub linked: Vec<AppliedEffect>,
    /// The abilities that the combat assistance already counts for it because of another card,
    /// without anybody linking them (`combat::effects::given`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<GivenTraits>>", optional)]
    pub given: Vec<GivenTraits>,
    /// It has already used a loyalty ability this turn (catalogue 19).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub loyalty_used: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ZoneView {
    #[serde(alias = "zona")]
    pub zone: ZoneRef,
    #[serde(alias = "cuantas")]
    pub count: u32,
    /// The cards in order, if the viewer sees the zone.
    #[serde(alias = "cartas")]
    pub cards: Option<Vec<CardId>>,
    /// In a hidden zone, the ones they know and their place.
    #[serde(alias = "visibles")]
    pub visible: Vec<(u32, CardId)>,
}

/// Only what changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ViewPatch {
    #[ts(type = "number")]
    pub version: u64,
    #[serde(alias = "cartas")]
    pub cards: Vec<CardView>,
    #[serde(alias = "quitadas")]
    pub removed: Vec<CardId>,
    #[serde(alias = "zonas")]
    pub zones: Vec<ZoneView>,
    #[serde(alias = "jugadores")]
    pub players: Vec<PlayerView>,
    pub general: Option<GeneralView>,
}

fn player_view(p: &Game, j: &Player, m: Viewer) -> PlayerView {
    PlayerView {
        id: j.id,
        name: j.name.clone(),
        color: j.color.clone(),
        team: j.team,
        life: j.life,
        poison: j.poison,
        counters: j.counters.clone(),
        commander_damage: j.commander_damage.clone(),
        cast_count: j.cast_count.clone(),
        no_extra_cost: j.no_extra_cost.iter().copied().collect(),
        playmat: j.playmat.clone(),
        mulligans: j.mulligans,
        eliminated: j.eliminated.clone(),
        out_of_game: out_of_game(p, j.id),
        hand_revealed: j.hand_revealed,
        top_revealed: j.top_revealed,
        signal: j.signal,
        tokens: if m.player() == Some(j.id) || m == Viewer::Everything {
            j.tokens.clone()
        } else {
            Vec::new()
        },
        back: j.back.clone(),
        combat_effects: j.combat_effects.iter().cloned().collect(),
        shares_tax: p.shares_tax(j.id),
    }
}

/// A ghost as it is seen: of its hand and its library, only how many cards.
fn ghost_view(g: &GhostLife) -> GhostLife {
    GhostLife {
        board: g.board.as_ref().map(GhostBoard::public),
        ..g.clone()
    }
}

fn general_view(p: &Game, m: Viewer) -> GeneralView {
    GeneralView {
        turn: p.turn.clone(),
        teams: p.teams.clone(),
        arrows: p.arrows.clone(),
        markers: p.markers.clone(),
        notes: p
            .notes
            .iter()
            .filter(|n| n.sees_it(m.player()))
            .cloned()
            .collect(),
        designations: p.designations.clone(),
        paused: p.paused,
        ghost: p.ghost.as_ref().map(ghost_view),
        extra_ghosts: p.extra_ghosts.iter().map(ghost_view).collect(),
        sparring: p.sparring.clone(),
        mulligan: p.mulligan.clone(),
        end: p.end.clone(),
        combat: crate::combat::propose(p),
        combat_deaths: p.combat_deaths.clone(),
        linked: p
            .linked
            .iter()
            .map(|e| LinkedView {
                effect: e.clone(),
                active: linked::is_active(p, e),
            })
            .collect(),
        holds: p.holds.clone(),
        pairs: p.pairs.clone(),
    }
}

/// What the cards have from others now: linked and counted by itself.
struct FromOthers {
    applied: Applied,
    given: BTreeMap<CardId, Vec<GivenTraits>>,
}

impl FromOthers {
    fn of(p: &Game) -> FromOthers {
        let applied = linked::applied(p);
        FromOthers {
            given: given(p, &applied),
            applied,
        }
    }
}

fn card_view(c: &Card, zone: ZoneRef, known: bool, m: Viewer, others: &FromOthers) -> CardView {
    let me = m.player();
    CardView {
        id: c.id,
        zone,
        owner: c.owner,
        controller: c.controller,
        origin: known.then(|| c.origin.clone()),
        back: c.origin.back.clone(),
        face: if known { c.face } else { 0 },
        tapped: c.tapped,
        face_down: c.face_down,
        phased_out: c.phased_out,
        does_not_untap: c.does_not_untap,
        counters: c.counters.clone(),
        keywords: c.keywords.iter().cloned().collect(),
        labels: c.labels.clone(),
        pt: c.pt.clone(),
        attached_to: c.attached_to,
        return_to: c.return_to,
        loyalty_used: c.loyalty_used,
        pos: c.pos,
        z: c.z,
        highlighted: c.highlighted,
        is_token: c.is_token,
        copy_of: c.copy_of,
        amount: c.amount,
        grouped_under: c.grouped_under,
        entered_round: c.entered_round,
        ability: c.ability.clone(),
        being_viewed: me.is_some()
            && !zone.is_public()
            && match &c.view_for {
                crate::model::Visibility::Players(v) => me.is_some_and(|y| v.contains(&y)),
                _ => false,
            },
        revealed: c.view_for == crate::model::Visibility::Everyone,
        linked: others.applied.of(c.id).to_vec(),
        given: others.given.get(&c.id).cloned().unwrap_or_default(),
    }
}

fn zone_view(p: &Game, z: &ZoneRef, m: Viewer) -> ZoneView {
    let ids = p.zone(z);
    if open_zone(p, z, m) {
        return ZoneView {
            zone: *z,
            count: ids.len() as u32,
            cards: Some(ids.to_vec()),
            visible: Vec::new(),
        };
    }
    let visible = ids
        .iter()
        .enumerate()
        .filter(|(i, id)| p.cards.get(id).is_some_and(|c| sees(p, c, z, *i, m)))
        .map(|(i, id)| (i as u32, *id))
        .collect();
    ZoneView {
        zone: *z,
        count: ids.len() as u32,
        cards: None,
        visible,
    }
}

/// The card as the viewer sees it, if they see any of it (if it is in a hidden zone and
/// they do not know it, `None`: for them it does not exist).
fn card_for(p: &Game, id: CardId, m: Viewer, others: &FromOthers) -> Option<CardView> {
    let c = p.cards.get(&id)?;
    let (z, i) = p.location(id)?;
    let known = sees(p, c, &z, i, m);
    if !open_zone(p, &z, m) && !known {
        return None;
    }
    Some(card_view(c, z, known, m, others))
}

pub fn view(p: &Game, m: Viewer) -> TableView {
    let mut cards = Vec::new();
    let mut zones = Vec::new();
    let others = FromOthers::of(p);
    for (z, ids) in &p.zones {
        let vz = zone_view(p, z, m);
        let open = vz.cards.is_some();
        for (i, id) in ids.iter().enumerate() {
            let Some(c) = p.cards.get(id) else { continue };
            let known = sees(p, c, z, i, m);
            if open || known {
                cards.push(card_view(c, *z, known, m, &others));
            }
        }
        zones.push(vz);
    }
    cards.sort_by_key(|c| c.id);
    TableView {
        version: p.seq,
        me: m.player(),
        format: p.format,
        variants: p.variants.clone(),
        options: p.options.clone(),
        players: p.players.iter().map(|j| player_view(p, j, m)).collect(),
        cards,
        zones,
        general: general_view(p, m),
    }
}

/// The patch of what an event touched, for one viewer.
pub fn patch(p: &Game, t: &Touched, m: Viewer) -> ViewPatch {
    let mut zones: BTreeSet<ZoneRef> = t.zones.clone();
    // What one sees of a player's zones depends on that player (revealed hand, revealed top
    // card).
    for j in &t.players {
        for z in [Zone::Hand, Zone::Library, Zone::Sideboard] {
            zones.insert(ZoneRef::from(*j, z));
        }
    }
    // What is known about a hidden zone (`visible`) changes with its cards.
    for id in &t.cards {
        if let Some((z, _)) = p.location(*id) {
            zones.insert(z);
        }
    }
    let mut ids: BTreeSet<CardId> = t.cards.clone();
    for z in &zones {
        ids.extend(p.zone(z).iter().copied());
    }
    let mut cards = Vec::new();
    let mut removed = Vec::new();
    let others = FromOthers::of(p);
    for id in ids {
        match card_for(p, id, m, &others) {
            Some(c) => cards.push(c),
            None => removed.push(id),
        }
    }
    ViewPatch {
        version: p.seq,
        cards,
        removed,
        zones: zones
            .iter()
            .filter(|z| p.zones.contains_key(z))
            .map(|z| zone_view(p, z, m))
            .collect(),
        players: p
            .players
            .iter()
            // A team's shared life is in `general`, not in the player.
            .filter(|j| t.players.contains(&j.id) || (t.general && j.team.is_some()))
            .map(|j| player_view(p, j, m))
            .collect(),
        general: t.general.then(|| general_view(p, m)),
    }
}

/// Applies a patch to a view (the same thing `table-store` does on the screen; here, for
/// the tests).
pub fn apply_patch(v: &mut TableView, pa: &ViewPatch) {
    let mut cards: BTreeMap<CardId, CardView> = v.cards.drain(..).map(|c| (c.id, c)).collect();
    for id in &pa.removed {
        cards.remove(id);
    }
    for c in &pa.cards {
        cards.insert(c.id, c.clone());
    }
    v.cards = cards.into_values().collect();
    let mut zones: BTreeMap<ZoneRef, ZoneView> = v.zones.drain(..).map(|z| (z.zone, z)).collect();
    for z in &pa.zones {
        zones.insert(z.zone, z.clone());
    }
    v.zones = zones.into_values().collect();
    for j in &pa.players {
        if let Some(x) = v.players.iter_mut().find(|x| x.id == j.id) {
            *x = j.clone();
        }
    }
    if let Some(g) = &pa.general {
        v.general = g.clone();
    }
    v.version = pa.version;
}
