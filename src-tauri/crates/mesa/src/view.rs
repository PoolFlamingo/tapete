//! **Lo que ve cada uno**: la vista de la mesa para la pantalla y sus
//! parches.
//!
//! 🛑 Es lo que guarda lo oculto. De una zona que el mirador no ve solo va
//! **el número** de cartas (ni ids ni orden: no se puede seguir una carta
//! conocida por su id después de barajar), más las que conozca (la de
//! arriba revelada, las que está mirando), con su sitio. Una carta boca
//! abajo que no conoce va sin `origen`, solo con su dorso.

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
    /// El `seq` del último evento.
    #[ts(type = "number")]
    pub version: u64,
    /// Quién mira (`None` = espectador o repetición).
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
    /// Ordenadas por id.
    #[serde(rename = "cartas")]
    pub cards: Vec<CardView>,
    /// Ordenadas por zona.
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
    /// Las notas que este mirador puede leer (las privadas, solo su autor).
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
    /// Ha llegado a un límite (vida, veneno, comandante) y no ha sido
    /// eliminado: la mesa lo avisa y la persona lo confirma (G8).
    #[serde(rename = "fueraDeJuego")]
    pub out_of_game: Option<Cause>,
    #[serde(rename = "manoRevelada")]
    pub hand_revealed: bool,
    #[serde(rename = "deArribaRevelada")]
    pub top_revealed: bool,
    #[serde(rename = "senal")]
    pub signal: Option<Signal>,
    /// Las fichas de su deck (solo las del que mira).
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
    /// `None`: boca abajo y no la conoce.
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
    /// Con el control robado hasta el final del turno: a quién vuelve.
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
    /// La está mirando el que mira (escrutar, buscar): para que la
    /// pantalla sepa qué enseñar en el diálogo.
    #[serde(rename = "mirada")]
    pub gaze: bool,
    /// Revelada a todos (en una zona oculta).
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
    /// Las cartas en orden, si el que mira ve la zona.
    #[serde(rename = "cartas")]
    pub cards: Option<Vec<CardId>>,
    /// En una zona oculta, las que conoce y su sitio.
    #[serde(rename = "visibles")]
    pub visible: Vec<(u32, CardId)>,
}

/// Solo lo que cambió.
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

fn card_view(c: &Card, zona: ZoneRef, conocida: bool, m: Viewer) -> CardView {
    let yo = m.player();
    CardView {
        id: c.id,
        zone: zona,
        owner: c.owner,
        controller: c.controller,
        origin: conocida.then(|| c.origin.clone()),
        back: c.origin.back.clone(),
        face: if conocida { c.face } else { 0 },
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
        gaze: yo.is_some()
            && !zona.is_public()
            && match &c.view_for {
                crate::model::Visibility::Players(v) => yo.is_some_and(|y| v.contains(&y)),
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
    let visibles = ids
        .iter()
        .enumerate()
        .filter(|(i, id)| p.cards.get(id).is_some_and(|c| sees(p, c, z, *i, m)))
        .map(|(i, id)| (i as u32, *id))
        .collect();
    ZoneView {
        zone: *z,
        count: ids.len() as u32,
        cards: None,
        visible: visibles,
    }
}

/// La carta tal como la ve el mirador, si la ve en algo (si está en una
/// zona oculta y no la conoce, `None`: para él no existe).
fn card_for(p: &Game, id: CardId, m: Viewer) -> Option<CardView> {
    let c = p.cards.get(&id)?;
    let (z, i) = p.location(id)?;
    let conocida = sees(p, c, &z, i, m);
    if !open_zone(p, &z, m) && !conocida {
        return None;
    }
    Some(card_view(c, z, conocida, m))
}

pub fn view(p: &Game, m: Viewer) -> TableView {
    let mut cartas = Vec::new();
    let mut zonas = Vec::new();
    for (z, ids) in &p.zones {
        let vz = zone_view(p, z, m);
        let abierta = vz.cards.is_some();
        for (i, id) in ids.iter().enumerate() {
            let Some(c) = p.cards.get(id) else { continue };
            let conocida = sees(p, c, z, i, m);
            if abierta || conocida {
                cartas.push(card_view(c, *z, conocida, m));
            }
        }
        zonas.push(vz);
    }
    cartas.sort_by_key(|c| c.id);
    TableView {
        version: p.seq,
        me: m.player(),
        format: p.format,
        variants: p.variants.clone(),
        options: p.options.clone(),
        players: p.players.iter().map(|j| player_view(p, j, m)).collect(),
        cards: cartas,
        zones: zonas,
        general: general_view(p, m),
    }
}

/// El parche de lo tocado por un evento, para un mirador.
pub fn patch(p: &Game, t: &Touched, m: Viewer) -> ViewPatch {
    let mut zonas: BTreeSet<ZoneRef> = t.zones.clone();
    // Lo que ve uno de las zonas de un jugador depende de él (mano
    // revelada, la de arriba revelada).
    for j in &t.players {
        for z in [Zone::Hand, Zone::Library, Zone::Sideboard] {
            zonas.insert(ZoneRef::from(*j, z));
        }
    }
    // Lo que se sabe de una zona oculta (`visibles`) cambia con sus cartas.
    for id in &t.cards {
        if let Some((z, _)) = p.location(*id) {
            zonas.insert(z);
        }
    }
    let mut ids: BTreeSet<CardId> = t.cards.clone();
    for z in &zonas {
        ids.extend(p.zone(z).iter().copied());
    }
    let mut cartas = Vec::new();
    let mut quitadas = Vec::new();
    for id in ids {
        match card_for(p, id, m) {
            Some(c) => cartas.push(c),
            None => quitadas.push(id),
        }
    }
    ViewPatch {
        version: p.seq,
        cards: cartas,
        removed: quitadas,
        zones: zonas
            .iter()
            .filter(|z| p.zones.contains_key(z))
            .map(|z| zone_view(p, z, m))
            .collect(),
        players: p
            .players
            .iter()
            // La vida compartida de un equipo está en `general`, no en el jugador.
            .filter(|j| t.players.contains(&j.id) || (t.general && j.team.is_some()))
            .map(|j| player_view(p, j, m))
            .collect(),
        general: t.general.then(|| general_view(p, m)),
    }
}

/// Aplica un parche sobre una vista (lo mismo que hace `mesa-store` en la
/// pantalla; aquí, para los tests).
pub fn apply_patch(v: &mut TableView, pa: &ViewPatch) {
    let mut cartas: BTreeMap<CardId, CardView> = v.cards.drain(..).map(|c| (c.id, c)).collect();
    for id in &pa.removed {
        cartas.remove(id);
    }
    for c in &pa.cards {
        cartas.insert(c.id, c.clone());
    }
    v.cards = cartas.into_values().collect();
    let mut zonas: BTreeMap<ZoneRef, ZoneView> = v.zones.drain(..).map(|z| (z.zone, z)).collect();
    for z in &pa.zones {
        zonas.insert(z.zone, z.clone());
    }
    v.zones = zonas.into_values().collect();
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
