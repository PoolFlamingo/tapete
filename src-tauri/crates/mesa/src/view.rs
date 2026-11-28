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
use crate::death::{out_of_game, Cause};
use crate::format::{Format, Options, Variants};
use crate::ids::{CardId, PlayerId, TeamId};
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
    #[serde(rename = "yo")]
    pub me: Option<PlayerId>,
    #[serde(rename = "formato")]
    pub format: Format,
    #[serde(rename = "variantes")]
    pub variants: Variants,
    #[serde(rename = "opciones")]
    pub options: Options,
    #[serde(rename = "jugadores")]
    pub players: Vec<PlayerView>,
    /// Sorted by id.
    #[serde(rename = "cartas")]
    pub cards: Vec<CardView>,
    /// Sorted by zone.
    #[serde(rename = "zonas")]
    pub zones: Vec<ZoneView>,
    pub general: GeneralView,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GeneralView {
    #[serde(rename = "turno")]
    pub turn: Turn,
    #[serde(rename = "equipos")]
    pub teams: Vec<Team>,
    #[serde(rename = "flechas")]
    pub arrows: Vec<Arrow>,
    #[serde(rename = "bolitas")]
    pub markers: Vec<Marker>,
    /// The notes this viewer can read (private ones, only their author).
    #[serde(rename = "notas")]
    pub notes: Vec<Note>,
    #[serde(rename = "designaciones")]
    pub designations: Designations,
    #[serde(rename = "pausada")]
    pub paused: bool,
    #[serde(rename = "fantasma")]
    pub ghost: Option<GhostLife>,
    #[serde(rename = "fantasmasExtra")]
    pub extra_ghosts: Vec<GhostLife>,
    pub sparring: SparringState,
    pub mulligan: Option<MulliganState>,
    #[serde(rename = "fin")]
    pub end: Option<Outcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayerView {
    pub id: PlayerId,
    #[serde(rename = "nombre")]
    pub name: String,
    pub color: String,
    #[serde(rename = "equipo")]
    pub team: Option<TeamId>,
    #[serde(rename = "vida")]
    pub life: i32,
    #[serde(rename = "veneno")]
    pub poison: i32,
    #[serde(rename = "contadores")]
    pub counters: BTreeMap<String, i32>,
    #[serde(rename = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    #[serde(rename = "lanzamientos")]
    pub cast_count: BTreeMap<CardId, u32>,
    #[serde(rename = "sinCosteExtra")]
    pub no_extra_cost: Vec<CardId>,
    #[serde(rename = "tapete")]
    pub playmat: Option<ImageRef>,
    pub mulligans: u8,
    #[serde(rename = "eliminado")]
    pub eliminated: Option<Elimination>,
    /// Has reached a limit (life, poison, commander) and has not been eliminated: the table
    /// warns and the person confirms it (G8).
    #[serde(rename = "fueraDeJuego")]
    pub out_of_game: Option<Cause>,
    #[serde(rename = "manoRevelada")]
    pub hand_revealed: bool,
    #[serde(rename = "deArribaRevelada")]
    pub top_revealed: bool,
    #[serde(rename = "senal")]
    pub signal: Option<Signal>,
    /// The tokens of their deck (only the viewer's).
    #[serde(rename = "fichas")]
    pub tokens: Vec<CardOrigin>,
    #[serde(rename = "dorso")]
    pub back: ImageRef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardView {
    pub id: CardId,
    #[serde(rename = "zona")]
    pub zone: ZoneRef,
    #[serde(rename = "dueno")]
    pub owner: PlayerId,
    #[serde(rename = "controlador")]
    pub controller: PlayerId,
    /// `None`: face down and not known to them.
    #[serde(rename = "origen")]
    pub origin: Option<CardOrigin>,
    #[serde(rename = "dorso")]
    pub back: ImageRef,
    #[serde(rename = "cara")]
    pub face: u8,
    #[serde(rename = "girada")]
    pub tapped: bool,
    #[serde(rename = "bocaAbajo")]
    pub face_down: bool,
    #[serde(rename = "faseFuera")]
    pub phased_out: bool,
    #[serde(rename = "noEndereza")]
    pub does_not_untap: bool,
    #[serde(rename = "contadores")]
    pub counters: BTreeMap<String, i32>,
    #[serde(rename = "palabrasClave")]
    pub keywords: Vec<String>,
    #[serde(rename = "etiquetas")]
    pub labels: Vec<Label>,
    pub pt: Pt,
    #[serde(rename = "adjuntaA")]
    pub attached_to: Option<CardId>,
    /// With control stolen until end of turn: whom it goes back to.
    #[serde(rename = "devolverA")]
    pub return_to: Option<PlayerId>,
    pub pos: Option<Pos>,
    pub z: u32,
    #[serde(rename = "resaltada")]
    pub highlighted: Option<u8>,
    #[serde(rename = "esFicha")]
    pub is_token: bool,
    #[serde(rename = "copiaDe")]
    pub copy_of: Option<CardId>,
    #[serde(rename = "cantidad")]
    pub amount: u32,
    #[serde(rename = "agrupadaBajo")]
    pub grouped_under: Option<CardId>,
    #[serde(rename = "llegoEnRonda")]
    pub entered_round: u32,
    #[serde(rename = "habilidad")]
    pub ability: Option<String>,
    /// The viewer is looking at it (scry, search): so the screen knows what to show in the
    /// dialog.
    #[serde(rename = "mirada")]
    pub gaze: bool,
    /// Revealed to everyone (in a hidden zone).
    #[serde(rename = "revelada")]
    pub revealed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ZoneView {
    #[serde(rename = "zona")]
    pub zone: ZoneRef,
    #[serde(rename = "cuantas")]
    pub count: u32,
    /// The cards in order, if the viewer sees the zone.
    #[serde(rename = "cartas")]
    pub cards: Option<Vec<CardId>>,
    /// In a hidden zone, the ones they know and their place.
    #[serde(rename = "visibles")]
    pub visible: Vec<(u32, CardId)>,
}

/// Only what changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ViewPatch {
    #[ts(type = "number")]
    pub version: u64,
    #[serde(rename = "cartas")]
    pub cards: Vec<CardView>,
    #[serde(rename = "quitadas")]
    pub removed: Vec<CardId>,
    #[serde(rename = "zonas")]
    pub zones: Vec<ZoneView>,
    #[serde(rename = "jugadores")]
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
        ghost: p.ghost.clone(),
        extra_ghosts: p.extra_ghosts.clone(),
        sparring: p.sparring.clone(),
        mulligan: p.mulligan.clone(),
        end: p.end.clone(),
    }
}

fn card_view(c: &Card, zone: ZoneRef, known: bool, m: Viewer) -> CardView {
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
        pos: c.pos,
        z: c.z,
        highlighted: c.highlighted,
        is_token: c.is_token,
        copy_of: c.copy_of,
        amount: c.amount,
        grouped_under: c.grouped_under,
        entered_round: c.entered_round,
        ability: c.ability.clone(),
        gaze: me.is_some()
            && !zone.is_public()
            && match &c.view_for {
                crate::model::Visibility::Players(v) => me.is_some_and(|y| v.contains(&y)),
                _ => false,
            },
        revealed: c.view_for == crate::model::Visibility::Everyone,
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
fn card_for(p: &Game, id: CardId, m: Viewer) -> Option<CardView> {
    let c = p.cards.get(&id)?;
    let (z, i) = p.location(id)?;
    let known = sees(p, c, &z, i, m);
    if !open_zone(p, &z, m) && !known {
        return None;
    }
    Some(card_view(c, z, known, m))
}

pub fn view(p: &Game, m: Viewer) -> TableView {
    let mut cards = Vec::new();
    let mut zones = Vec::new();
    for (z, ids) in &p.zones {
        let vz = zone_view(p, z, m);
        let open = vz.cards.is_some();
        for (i, id) in ids.iter().enumerate() {
            let Some(c) = p.cards.get(id) else { continue };
            let known = sees(p, c, z, i, m);
            if open || known {
                cards.push(card_view(c, *z, known, m));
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
    for id in ids {
        match card_for(p, id, m) {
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
