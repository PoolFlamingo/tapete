//! **Aplicar un evento**: de un evento resuelto a la partida nueva.
//!
//! 🛑 Es total: en red, un invitado aplica lo que le manda el host, y eso
//! también es entrada de fuera. Nada se indexa con `[]` y todo lo nombrado
//! se comprueba. Se trabaja sobre una copia y solo se cambia la partida si
//! todo ha ido bien: un `Err` la deja como estaba (el invitado pide entonces
//! una instantánea nueva).
//!
//! Sin reloj ni azar de fuera: la hora llega en el evento y el azar sale de
//! su semilla (`Cambio::Accion::azar`).

use std::collections::{BTreeMap, BTreeSet};

use crate::action::{
    Action, Change, Designation, Destination, DestinationZone, DigMode, DigRest, DiscardMode,
    Event, ExileMode, MoveStyle, PlanarFace, Position, PtRow, ResolveMode, Side, TokenSource,
};
use crate::error::Rejection;
use crate::ids::{CardId, PlayerId};
use crate::model::{
    Arrow, Card, CardInfo, CardOrigin, Elimination, Endpoint, Game, GhostLife, ImageRef, Marker,
    Note, Pos, SharedZone, Signal, Visibility, Zone, ZoneRef, MAX_GHOSTS, MAX_POS, TEMP_PREFIX,
};
use crate::random::Rng;
use crate::sparring::{Decision, LoggedReaction, ReactionKind};

/// Topes: lo que pase de aquí no es una partida, es un error o un abuso.
pub const MAX_AMOUNT: u32 = 1_000;
pub const MAX_LOOSE_TOKENS: u32 = 100;
pub const MAX_CHAT_LENGTH: usize = 500;
pub const MAX_LABEL: usize = 20;
pub const MAX_LABELS: usize = 4;
/// Cuántos colores tienen las etiquetas (los 7 primeros son los de siempre).
pub const LABEL_COLORS: u8 = 16;
pub const MAX_ARROWS: usize = 200;
pub const MAX_MARKERS: usize = 200;
pub const MAX_NOTE_LENGTH: usize = 200;
/// Notas de cada jugador.
pub const MAX_NOTES: usize = 30;
const MAX_DELTA: i32 = 1_000_000;
const MAX_TEXT_LENGTH: usize = 200;

/// Lo que cambió con un evento: la pantalla solo recibe eso (`vista.rs`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    pub cards: BTreeSet<CardId>,
    pub zones: BTreeSet<ZoneRef>,
    pub players: BTreeSet<PlayerId>,
    /// Turno, flechas, bolitas, notas, designaciones, fantasma, sparring, fin…
    pub general: bool,
}

impl Touched {
    /// Todo cambió (una partida restaurada).
    pub fn everything(p: &Game) -> Touched {
        Touched {
            cards: p.cards.keys().copied().collect(),
            zones: p.zones.keys().copied().collect(),
            players: p.players.iter().map(|j| j.id).collect(),
            general: true,
        }
    }
}

/// Aplica el evento. Si no encaja, `Err` y la partida no cambia.
pub fn apply(p: &mut Game, ev: &Event) -> Result<Touched, Rejection> {
    if ev.seq != p.seq.saturating_add(1) {
        return Err(Rejection::NotAllowed);
    }
    let mut q = p.clone();
    execute(&mut q, ev)?;
    q.seq = ev.seq;
    let t = differences(p, &q);
    *p = q;
    Ok(t)
}

fn differences(a: &Game, b: &Game) -> Touched {
    let mut t = Touched::default();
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
        || a.players.len() != b.players.len();
    t
}

struct Ctx {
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
            action: accion,
            random: azar,
        } => {
            let mut ctx = Ctx {
                actor: ev.actor.player(),
                t_ms: ev.t_ms,
                random: azar.map(Rng::new),
            };
            action_(q, accion, &mut ctx, ev.seq)
        }
        Change::Dice { rolls: tiradas, .. } => {
            if tiradas.is_empty()
                || tiradas.len() > 200
                || tiradas
                    .iter()
                    .any(|t| t.value == 0 || t.faces == 0 || t.value > t.faces)
            {
                return Err(Rejection::Limit);
            }
            Ok(())
        }
        Change::Coins {
            cast_count: lanzamientos,
            ..
        } => {
            if lanzamientos.is_empty() || lanzamientos.len() > 200 {
                return Err(Rejection::Limit);
            }
            Ok(())
        }
        Change::PlanarDie { cost: coste, .. } => {
            if *coste != q.turn.planar_rolls {
                return Err(Rejection::NotAllowed);
            }
            q.turn.planar_rolls = q.turn.planar_rolls.saturating_add(1);
            Ok(())
        }
        Change::Restore { game: partida, .. } => {
            *q = (**partida).clone();
            Ok(())
        }
        Change::Sparring { reaction: reaccion } => {
            if reaccion.id != ev.seq || reaccion.target.iter().any(|c| !q.cards.contains_key(c)) {
                return Err(Rejection::NotFound);
            }
            let ronda = q.turn.round;
            q.sparring.reactions.push(LoggedReaction {
                round: ronda,
                reaction: reaccion.clone(),
                decision: None,
            });
            Ok(())
        }
    }
}

// ── Ayudas ──────────────────────────────────────────────────────────────────

fn card(q: &Game, id: CardId) -> Result<&Card, Rejection> {
    q.cards.get(&id).ok_or(Rejection::NotFound)
}

fn card_mut(q: &mut Game, id: CardId) -> Result<&mut Card, Rejection> {
    q.cards.get_mut(&id).ok_or(Rejection::NotFound)
}

/// Una nota nueva del que la pide, suelta o atada a una carta del campo.
fn add_note(
    q: &mut Game,
    autor: PlayerId,
    texto: &str,
    temporal: bool,
    privada: bool,
    carta: Option<CardId>,
) -> Result<(), Rejection> {
    let texto = note_text(texto)?;
    if let Some(c) = carta {
        on_the_battlefield(q, c)?;
    }
    if q.notes.iter().filter(|n| n.author == autor).count() >= MAX_NOTES {
        return Err(Rejection::Limit);
    }
    let id = q.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
    q.notes.push(Note {
        id,
        author: autor,
        text: texto,
        temporary: temporal,
        private: privada,
        card: carta,
    });
    Ok(())
}

/// Solo se atan notas a cartas del campo: las de las zonas ocultas no se
/// pueden señalar sin decir qué carta es.
fn on_the_battlefield(q: &Game, c: CardId) -> Result<(), Rejection> {
    match q.location(c) {
        Some((z, _)) if z.is_battlefield() => Ok(()),
        Some(_) => Err(Rejection::NotAllowed),
        None => Err(Rejection::NotFound),
    }
}

/// El texto de una nota, sin los espacios de los lados.
fn note_text(texto: &str) -> Result<String, Rejection> {
    let t = texto.trim();
    if t.is_empty() || t.chars().count() > MAX_NOTE_LENGTH {
        return Err(Rejection::Limit);
    }
    Ok(t.to_string())
}

fn player_exists(q: &Game, j: PlayerId) -> Result<(), Rejection> {
    q.player(j).map(|_| ()).ok_or(Rejection::NotFound)
}

fn check_delta(d: i32) -> Result<i32, Rejection> {
    if d.abs() > MAX_DELTA {
        Err(Rejection::Limit)
    } else {
        Ok(d)
    }
}

fn without_repeats(cartas: &[CardId]) -> Result<(), Rejection> {
    let s: BTreeSet<_> = cartas.iter().collect();
    if s.len() != cartas.len() || cartas.is_empty() || cartas.len() > 1_000 {
        return Err(Rejection::NotAllowed);
    }
    Ok(())
}

fn library(j: PlayerId) -> ZoneRef {
    ZoneRef::from(j, Zone::Library)
}

/// En la biblioteca y los mazos, «arriba» es el principio de la lista; en
/// el resto (cementerio, pila…), el final.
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
                player: jugador,
                zone: Zone::Battlefield,
            },
            _,
        )) => Ok(jugador),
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

/// Fila del campo para una carta (en el centro de la carta).
fn row(info: &CardInfo) -> u16 {
    if info.is_land {
        8_000
    } else if info.is_creature || info.has_type("creature") {
        1_600
    } else {
        4_800
    }
}

/// Un hueco en el campo de `j` para una carta así, sin pisar a nadie.
fn free_pos(q: &Game, j: PlayerId, info: &CardInfo) -> Pos {
    let y = row(info);
    let ocupadas: Vec<Pos> = q
        .zone(&ZoneRef::from(j, Zone::Battlefield))
        .iter()
        .filter_map(|id| q.cards.get(id).and_then(|c| c.pos))
        .collect();
    // Huecos de 9 % de ancho, el primero lejos del borde: en una pantalla
    // ancha una carta ocupa un 8 % y pegada al borde se cortaría.
    for k in 0..11u16 {
        let x = 600 + k * 900;
        let libre = ocupadas
            .iter()
            .all(|p| p.x.abs_diff(x) >= 450 || p.y.abs_diff(y) >= 1_200);
        if libre {
            return Pos::is_new(x, y);
        }
    }
    // Todo lleno: encima de lo último, un poco movida.
    let n = ocupadas.len() as u16;
    Pos::is_new(600 + (n % 40) * 220, y.saturating_add(300))
}

/// Saca una carta de su zona.
fn take(q: &mut Game, id: CardId) -> Result<(ZoneRef, usize), Rejection> {
    let (z, i) = q.location(id).ok_or(Rejection::NotFound)?;
    if let Some(v) = q.zones.get_mut(&z) {
        if i < v.len() {
            v.remove(i);
        }
    }
    Ok((z, i))
}

/// Dónde se mete una carta en su zona nueva.
#[derive(Debug, Clone, Copy)]
enum Spot {
    Top,
    Bottom,
    Index(usize),
    Battlefield(Option<Pos>),
}

/// Mueve una carta a `a`, con todo lo que pasa al cambiar de zona.
fn move_card(q: &mut Game, id: CardId, a: ZoneRef, hueco: Spot) -> Result<(), Rejection> {
    let c = card(q, id)?.clone();
    if a.player().is_some_and(|j| q.player(j).is_none()) {
        return Err(Rejection::NotFound);
    }
    let (desde, _) = take(q, id)?;
    let misma = desde == a;
    let mut c = c;
    if desde.is_battlefield() && !a.is_battlefield() {
        c.clear_battlefield_state();
        release_from_battlefield(q, id);
    }
    if !misma {
        c.view_for = Visibility::Nobody;
        c.face_down = false;
        c.grouped_under = None;
        c.entered_round = q.turn.round;
        for o in q.cards.values_mut() {
            if o.grouped_under == Some(id) && !desde.is_battlefield() {
                o.grouped_under = None;
            }
        }
        if desde.is_battlefield() && a.is_battlefield() {
            // De un campo a otro: cambia de controlador, sigue en juego.
            c.attached_to = None;
        }
    }
    // Las fichas y las habilidades solo existen en el campo y en la pila.
    let pila = ZoneRef::common(SharedZone::Stack);
    if (c.is_token && !a.is_battlefield() && a != pila) || (c.ability.is_some() && a != pila) {
        q.cards.remove(&id);
        q.arrows.retain(|f| !touches_card(f, id));
        return Ok(());
    }
    if a.is_battlefield() {
        let Some(nuevo) = a.player() else {
            return Err(Rejection::NotFound);
        };
        let antes = c.pos;
        let pos = match hueco {
            Spot::Battlefield(Some(p)) => p,
            _ if misma => antes.unwrap_or_else(|| free_pos(q, nuevo, &c.origin.info)),
            _ => free_pos(q, nuevo, &c.origin.info),
        };
        c.controller = nuevo;
        c.pos = Some(pos);
        c.z = next_z(q);
        if !desde.is_battlefield() && q.options.assists.counters_on_enter && !c.face_down {
            counters_on_enter(&mut c);
        }
        // Lo agrupado bajo ella (un montón de cartas) va con ella.
        if misma {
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
    let i = match hueco {
        Spot::Index(i) => i.min(v.len()),
        Spot::Top if top_is_start(&a) => 0,
        Spot::Bottom if !top_is_start(&a) => 0,
        _ => v.len(),
    };
    v.insert(i, id);
    q.cards.insert(id, c);
    Ok(())
}

/// Una carta del campo pasa al campo de `nuevo` (cambia de controlador) con lo
/// suyo que lleva encima: sus contadores, y lo que tiene adjunto o amontonado
/// y controlaba quien la controlaba (equipos, auras, un montón), que sigue
/// adjunto o amontonado. Lo de otros se queda donde está, adjunto desde su
/// campo. Boca abajo sigue boca abajo, y solo la ve su nuevo controlador.
fn move_to_battlefield_of(q: &mut Game, id: CardId, nuevo: PlayerId) -> Result<(), Rejection> {
    let antes = on_battlefield(q, id)?;
    if antes == nuevo {
        return Ok(());
    }
    let c = card(q, id)?;
    let (pos, boca_abajo) = (c.pos, c.face_down);
    let suyo = q.zone(&ZoneRef::from(antes, Zone::Battlefield)).to_vec();
    let con: Vec<(CardId, Option<CardId>, Option<CardId>)> = suyo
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
        ZoneRef::from(nuevo, Zone::Battlefield),
        Spot::Battlefield(pos),
    )?;
    if boca_abajo {
        let c = card_mut(q, id)?;
        c.face_down = true;
        c.view_for = Visibility::Players(vec![nuevo]);
    }
    for (h, adjunta_a, agrupada_bajo) in con {
        let p = card(q, h)?.pos;
        move_card(
            q,
            h,
            ZoneRef::from(nuevo, Zone::Battlefield),
            Spot::Battlefield(p),
        )?;
        let o = card_mut(q, h)?;
        o.attached_to = adjunta_a;
        o.grouped_under = agrupada_bajo;
    }
    Ok(())
}

/// Lo que pasa al resto de la mesa cuando una carta deja el campo.
fn release_from_battlefield(q: &mut Game, id: CardId) {
    for o in q.cards.values_mut() {
        if o.attached_to == Some(id) {
            o.attached_to = None;
        }
        if o.grouped_under == Some(id) {
            o.grouped_under = None;
        }
    }
    q.arrows.retain(|f| !touches_card(f, id));
    // Una nota atada a la carta se queda, suelta.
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

/// La zona de un destino para esta carta: el campo puede ser de otro; el
/// resto, siempre del dueño.
fn destination_zone(c: &Card, d: &Destination, actor: PlayerId) -> ZoneRef {
    match d.zone {
        DestinationZone::Owned(Zone::Battlefield) => {
            ZoneRef::from(d.player.unwrap_or(actor), Zone::Battlefield)
        }
        DestinationZone::Owned(z) => ZoneRef::from(c.owner, z),
        DestinationZone::Common(z) => ZoneRef::common(z),
    }
}

fn shuffle_zone(q: &mut Game, z: &ZoneRef, azar: &mut Rng) {
    if let Some(v) = q.zones.get_mut(z) {
        azar.shuffle(v);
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
    let mut robadas = 0;
    for _ in 0..n {
        let Some(id) = top_of(q, &library(j)) else {
            break;
        };
        // A la mano, al final (su «arriba»).
        move_card(q, id, ZoneRef::from(j, Zone::Hand), Spot::Top)?;
        robadas += 1;
    }
    Ok(robadas)
}

/// Lo que puede tocar una carta del actor (sus permisos los mira
/// `resolver.rs`; aquí solo que exista).
fn every<F>(q: &mut Game, cartas: &[CardId], mut f: F) -> Result<(), Rejection>
where
    F: FnMut(&mut Card) -> Result<(), Rejection>,
{
    without_repeats(cartas)?;
    for id in cartas {
        f(card_mut(q, *id)?)?;
    }
    Ok(())
}

fn life(q: &mut Game, j: PlayerId, delta: i32) -> Result<(), Rejection> {
    let delta = check_delta(delta)?;
    let equipo = q.team_of(j);
    if let Some(e) = equipo.and_then(|e| q.teams.iter_mut().find(|x| x.id == e)) {
        if let Some(v) = e.shared_life.as_mut() {
            *v = v.saturating_add(delta);
            return Ok(());
        }
    }
    let x = q.player_mut(j).ok_or(Rejection::NotFound)?;
    x.life = x.life.saturating_add(delta);
    Ok(())
}

/// El siguiente asiento vivo después de `desde` y si con eso empieza una
/// ronda nueva: la ronda cambia al pasar por el asiento del primer jugador
/// (esté vivo o no), no por el asiento 0, que es solo el primero de la lista.
fn next_seat(q: &Game, desde: PlayerId) -> Option<(PlayerId, bool)> {
    let n = q.players.len();
    let i = q.players.iter().position(|j| j.id == desde)?;
    let primero = q.players.iter().position(|j| j.id == q.turn.first);
    let mut vuelta = false;
    for k in 1..=n {
        let pos = (i + k) % n;
        let jj = q.players.get(pos)?;
        vuelta |= Some(pos) == primero;
        if jj.eliminated.is_none() {
            return Some((jj.id, vuelta));
        }
    }
    None
}

/// Las ayudas del principio del turno.
fn start_turn(q: &mut Game, j: PlayerId) -> Result<(), Rejection> {
    if q.options.assists.untap_at_start {
        let ids: Vec<CardId> = q.zone(&ZoneRef::from(j, Zone::Battlefield)).to_vec();
        for id in ids {
            if let Some(c) = q.cards.get_mut(&id) {
                if !c.does_not_untap && c.controller == j {
                    c.tapped = false;
                }
            }
        }
    }
    let primer_turno = q.turn.number == 1;
    if q.options.assists.draw_at_start && !(primer_turno && q.options.first_player_skips_draw) {
        draw(q, j, 1)?;
    }
    Ok(())
}

fn pass_turn(q: &mut Game, t_ms: u64) -> Result<(), Rejection> {
    if q.mulligan.is_some() {
        return Err(Rejection::NotAllowed);
    }
    // Lo que se robó «hasta el final del turno» vuelve (si quien lo tenía sigue en la mesa).
    let prestadas: Vec<(CardId, PlayerId)> = q
        .cards
        .values()
        .filter_map(|c| c.return_to.map(|j| (c.id, j)))
        .collect();
    for (id, j) in prestadas {
        if q.player(j).is_some() && on_battlefield(q, id).is_ok() {
            move_to_battlefield_of(q, id, j)?;
        }
        card_mut(q, id)?.return_to = None;
    }
    for c in q.cards.values_mut() {
        c.pt.until_end_of_turn = (0, 0);
        c.counters.retain(|tipo, _| !tipo.starts_with(TEMP_PREFIX));
        c.keywords
            .retain(|palabra| !palabra.starts_with(TEMP_PREFIX));
    }
    q.notes.retain(|n| !n.temporary);
    q.arrows.clear();
    let (siguiente, vuelta) = if q.turn.extra.is_empty() {
        next_seat(q, q.turn.active).ok_or(Rejection::NotAllowed)?
    } else {
        (q.turn.extra.remove(0), false)
    };
    if vuelta {
        q.turn.round = q.turn.round.saturating_add(1);
    }
    q.turn.number = q.turn.number.saturating_add(1);
    q.turn.active = siguiente;
    q.turn.since_ms = t_ms;
    q.turn.planar_rolls = 0;
    start_turn(q, siguiente)
}

fn free_origin(
    nombre: &str,
    fuerza: &Option<String>,
    resistencia: &Option<String>,
    colores: &[char],
) -> CardOrigin {
    let criatura = fuerza.is_some() || resistencia.is_some();
    CardOrigin {
        deck_card: String::new(),
        name: nombre.to_string(),
        faces: vec![ImageRef::Generic],
        back: ImageRef::Generic,
        scryfall_id: None,
        info: CardInfo {
            kind: Some(if criatura {
                "Token Creature".into()
            } else {
                "Token".into()
            }),
            colors: colores.to_vec(),
            is_creature: criatura,
            power: fuerza.clone(),
            toughness: resistencia.clone(),
            ..CardInfo::default()
        },
    }
}

/// Crea una ficha en el campo de `j`.
fn create_token(
    q: &mut Game,
    j: PlayerId,
    origen: CardOrigin,
    cantidad: u32,
    pos: Option<Pos>,
    copia_de: Option<CardId>,
) -> Result<CardId, Rejection> {
    let id = new_id(q)?;
    let mut c = Card::is_new(id, j, origen);
    c.is_token = true;
    c.amount = cantidad;
    c.copy_of = copia_de;
    q.cards.insert(id, c);
    q.zones
        .entry(ZoneRef::from(j, Zone::Battlefield))
        .or_default();
    // Se mete en el campo como si llegara de fuera (pos, z, contadores).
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

/// Las cartas de una zona del actor (para «todo el cementerio…»).
fn zone_of(q: &Game, j: PlayerId, z: Zone) -> Result<ZoneRef, Rejection> {
    if matches!(z, Zone::Battlefield) {
        return Err(Rejection::NotAllowed);
    }
    player_exists(q, j)?;
    Ok(ZoneRef::from(j, z))
}

// ── Cada acción ─────────────────────────────────────────────────────────────

fn action_(q: &mut Game, a: &Action, ctx: &mut Ctx, seq: u64) -> Result<(), Rejection> {
    let yo = ctx.actor()?;
    player_exists(q, yo)?;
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
        Action::Move {
            cards: cartas,
            to: a,
            how: como,
        } => {
            without_repeats(cartas)?;
            if let (DestinationZone::Owned(Zone::Battlefield), Some(j)) = (a.zone, a.player) {
                player_exists(q, j)?;
            }
            let mut huecos: Vec<(CardId, ZoneRef, Spot)> = Vec::new();
            let mut barajar: BTreeSet<ZoneRef> = BTreeSet::new();
            for (k, id) in cartas.iter().enumerate() {
                let c = card(q, *id)?;
                let z = destination_zone(c, a, yo);
                let hueco = match a.position {
                    Position::Top => Spot::Top,
                    Position::Bottom => Spot::Bottom,
                    Position::Index(i) => Spot::Index(i as usize),
                    Position::XFromTop(n) => {
                        let len = q.zone(&z).len();
                        let desde_arriba = (n.max(1) - 1) as usize;
                        if top_is_start(&z) {
                            Spot::Index(desde_arriba.min(len))
                        } else {
                            Spot::Index(len.saturating_sub(desde_arriba))
                        }
                    }
                    Position::OnBattlefield(p) => Spot::Battlefield(offset_by(Some(p), k as u32)),
                    Position::Random => {
                        let len = q.zone(&z).len() as u64;
                        Spot::Index(ctx.random()?.below(len + 1) as usize)
                    }
                    Position::ShuffleIn => {
                        barajar.insert(z);
                        Spot::Top
                    }
                };
                if z.is_battlefield() && !matches!(hueco, Spot::Battlefield(_)) {
                    huecos.push((*id, z, Spot::Battlefield(None)));
                } else {
                    huecos.push((*id, z, hueco));
                }
            }
            for (id, z, hueco) in huecos {
                let del_mando = matches!(q.location(id), Some((zz, _)) if zz.is(Zone::Command));
                let dueno = card(q, id)?.owner;
                move_card(q, id, z, hueco)?;
                if *como == Some(MoveStyle::Cast) && del_mando && q.options.assists.automatic_tax {
                    let j = q.player_mut(dueno).ok_or(Rejection::NotFound)?;
                    let n = j.cast_count.entry(id).or_insert(0);
                    *n = n.saturating_add(1);
                }
            }
            for z in barajar {
                let azar = ctx.random()?;
                shuffle_zone(q, &z, azar);
            }
            Ok(())
        }
        Action::Tap {
            cards: cartas,
            tapped: girada,
        } => every(q, cartas, |c| {
            c.tapped = *girada;
            Ok(())
        }),
        Action::FaceDown {
            cards: cartas,
            value: si,
        } => every(q, cartas, |c| {
            c.face_down = *si;
            c.view_for = if *si {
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
        Action::Counter {
            cards: cartas,
            kind: tipo,
            delta,
        } => {
            let tipo = short_name(tipo)?;
            let d = check_delta(*delta)?;
            every(q, cartas, |c| {
                let v = c.counters.entry(tipo.clone()).or_insert(0);
                *v = v.saturating_add(d);
                if *v == 0 {
                    c.counters.remove(&tipo);
                }
                Ok(())
            })
        }
        Action::SetCounter {
            card: id,
            kind: tipo,
            value: valor,
        } => {
            let tipo = short_name(tipo)?;
            let v = check_delta(*valor)?;
            let c = card_mut(q, *id)?;
            if v == 0 {
                c.counters.remove(&tipo);
            } else {
                c.counters.insert(tipo, v);
            }
            Ok(())
        }
        Action::MultiplyCounters { card: id, by: por } => {
            if *por > 10 {
                return Err(Rejection::Limit);
            }
            let c = card_mut(q, *id)?;
            for v in c.counters.values_mut() {
                *v = v
                    .saturating_mul(i32::from(*por))
                    .clamp(-MAX_DELTA, MAX_DELTA);
            }
            c.counters.retain(|_, v| *v != 0);
            Ok(())
        }
        Action::KeywordCounter {
            cards: cartas,
            keyword: palabra,
            value: si,
        } => {
            let p = short_name(palabra)?;
            every(q, cartas, |c| {
                if *si {
                    c.keywords.insert(p.clone());
                } else {
                    c.keywords.remove(&p);
                }
                Ok(())
            })
        }
        Action::Pt {
            card: id,
            row: fila,
            value: valor,
        } => {
            if let Some((x, y)) = valor {
                check_delta(*x)?;
                check_delta(*y)?;
            }
            let c = card_mut(q, *id)?;
            match fila {
                PtRow::Others => c.pt.others = valor.unwrap_or((0, 0)),
                PtRow::UntilEndOfTurn => c.pt.until_end_of_turn = valor.unwrap_or((0, 0)),
                PtRow::Fixed => c.pt.fixed = *valor,
            }
            Ok(())
        }
        Action::PlusXPlusY {
            cards: cartas,
            x,
            y,
            row: fila,
        } => {
            let (x, y) = (check_delta(*x)?, check_delta(*y)?);
            let suma = |a: (i32, i32)| {
                (
                    a.0.saturating_add(x).clamp(-MAX_DELTA, MAX_DELTA),
                    a.1.saturating_add(y).clamp(-MAX_DELTA, MAX_DELTA),
                )
            };
            every(q, cartas, |c| {
                match fila {
                    PtRow::Others => c.pt.others = suma(c.pt.others),
                    PtRow::UntilEndOfTurn => c.pt.until_end_of_turn = suma(c.pt.until_end_of_turn),
                    PtRow::Fixed => c.pt.fixed = Some(suma(c.pt.fixed.unwrap_or((0, 0)))),
                }
                Ok(())
            })
        }
        Action::Label {
            card: id,
            label: etiqueta,
            add: poner,
        } => {
            let texto = etiqueta.text.trim().to_string();
            if texto.is_empty()
                || texto.chars().count() > MAX_LABEL
                || etiqueta.color >= LABEL_COLORS
            {
                return Err(Rejection::Limit);
            }
            let c = card_mut(q, *id)?;
            if *poner {
                if c.labels.len() >= MAX_LABELS {
                    return Err(Rejection::Limit);
                }
                c.labels.push(crate::model::Label {
                    text: texto,
                    color: etiqueta.color,
                });
            } else {
                c.labels.retain(|e| e.text != texto);
            }
            Ok(())
        }
        Action::PutMarker {
            battlefield_of: campo_de,
            pos,
            color,
            size: tamano,
        } => {
            player_exists(q, *campo_de)?;
            if *color >= 16 || q.markers.len() >= MAX_MARKERS {
                return Err(Rejection::Limit);
            }
            let id = q.markers.iter().map(|b| b.id).max().unwrap_or(0) + 1;
            q.markers.push(Marker {
                id,
                battlefield_of: *campo_de,
                pos: Pos::is_new(pos.x, pos.y),
                color: *color,
                size: *tamano,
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
            let antes = q.markers.len();
            q.markers.retain(|b| b.id != *id);
            if q.markers.len() == antes {
                return Err(Rejection::NotFound);
            }
            Ok(())
        }
        Action::Attach { card: id, to: a } => {
            on_battlefield(q, *id)?;
            if let Some(a) = a {
                on_battlefield(q, *a)?;
                // Sin ciclos: lo que lleva `a` encima no puede ser `id`.
                let mut x = Some(*a);
                let mut pasos = 0;
                while let Some(y) = x {
                    if y == *id || pasos > 1_000 {
                        return Err(Rejection::NotAllowed);
                    }
                    x = q.cards.get(&y).and_then(|c| c.attached_to);
                    pasos += 1;
                }
            }
            card_mut(q, *id)?.attached_to = *a;
            Ok(())
        }
        Action::PhaseOut {
            cards: cartas,
            value: si,
        } => every(q, cartas, |c| {
            c.phased_out = *si;
            Ok(())
        }),
        Action::DoesNotUntap {
            cards: cartas,
            value: si,
        } => every(q, cartas, |c| {
            c.does_not_untap = *si;
            Ok(())
        }),
        Action::Highlight {
            cards: cartas,
            color,
        } => {
            if color.is_some_and(|c| c >= 16) {
                return Err(Rejection::Limit);
            }
            every(q, cartas, |c| {
                c.highlighted = *color;
                Ok(())
            })
        }
        Action::TokenCopy { cards: cartas } => {
            without_repeats(cartas)?;
            for (k, id) in cartas.iter().enumerate() {
                let c = card(q, *id)?.clone();
                let pos = offset_by(c.pos, k as u32 + 1);
                // La copia es de quien la hace (Clone de la criatura de otro).
                let nueva = create_token(q, yo, c.origin, 1, pos, Some(*id))?;
                card_mut(q, nueva)?.face = c.face;
            }
            Ok(())
        }
        Action::GiveControl {
            cards: cartas,
            to: a,
        } => {
            player_exists(q, *a)?;
            without_repeats(cartas)?;
            for id in cartas {
                on_battlefield(q, *id)?;
                move_to_battlefield_of(q, *id, *a)?;
                // Dárselo a otro no es un préstamo.
                card_mut(q, *id)?.return_to = None;
            }
            Ok(())
        }
        Action::TakeControl {
            cards: cartas,
            until_end_of_turn: hasta_fin_de_turno,
        } => {
            without_repeats(cartas)?;
            let mut alguna = false;
            for id in cartas {
                let anterior = on_battlefield(q, *id)?;
                if anterior == yo {
                    continue;
                }
                move_to_battlefield_of(q, *id, yo)?;
                card_mut(q, *id)?.return_to = hasta_fin_de_turno.then_some(anterior);
                alguna = true;
            }
            if alguna {
                Ok(())
            } else {
                Err(Rejection::NotAllowed)
            }
        }
        Action::Place {
            cards: cartas,
            player: jugador,
        } => {
            let ids: Vec<CardId> = cartas.iter().map(|(c, _)| *c).collect();
            without_repeats(&ids)?;
            for (id, pos) in cartas {
                let mover = Action::Move {
                    cards: vec![*id],
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Battlefield),
                        player: *jugador,
                        position: Position::OnBattlefield(*pos),
                    },
                    how: None,
                };
                action_(q, &mover, ctx, seq)?;
            }
            Ok(())
        }
        Action::PerPlayer {
            player: jugador,
            action: accion,
        } => {
            player_exists(q, *jugador)?;
            if !accion.done_on_behalf() {
                return Err(Rejection::NotAllowed);
            }
            let quien = ctx.actor;
            ctx.actor = Some(*jugador);
            let r = action_(q, accion, ctx, seq);
            ctx.actor = quien;
            r
        }
        Action::LookAtHand {
            from: de,
            value: si,
        } => {
            player_exists(q, *de)?;
            if *de == yo {
                return Err(Rejection::NotAllowed);
            }
            let mano = q.zone(&ZoneRef::from(*de, Zone::Hand)).to_vec();
            for id in mano {
                let c = card_mut(q, id)?;
                c.view_for = if *si {
                    c.view_for.with(yo, c.owner)
                } else {
                    c.view_for.without(yo, c.owner)
                };
            }
            Ok(())
        }
        Action::AbilityOnStack {
            card: id,
            text: texto,
        } => {
            if texto.chars().count() > MAX_TEXT_LENGTH {
                return Err(Rejection::Limit);
            }
            let c = card(q, *id)?.clone();
            let nueva = new_id(q)?;
            let mut h = Card::is_new(nueva, c.controller, c.origin);
            h.is_token = true;
            h.face = c.face;
            h.ability = Some(texto.clone());
            h.entered_round = q.turn.round;
            q.cards.insert(nueva, h);
            q.zones
                .entry(ZoneRef::common(SharedZone::Stack))
                .or_default()
                .push(nueva);
            Ok(())
        }
        Action::Arrow {
            from: de,
            to: a,
            kind: tipo,
        } => {
            for e in [de, a] {
                match e {
                    Endpoint::Card(c) => {
                        card(q, *c)?;
                    }
                    Endpoint::Player(j) => player_exists(q, *j)?,
                    Endpoint::Ghost => {
                        q.ghost.as_ref().ok_or(Rejection::NotFound)?;
                    }
                    Endpoint::OtherGhost(i) => {
                        q.extra_ghosts
                            .get(usize::from(*i))
                            .ok_or(Rejection::NotFound)?;
                    }
                }
            }
            if q.arrows.len() >= MAX_ARROWS {
                return Err(Rejection::Limit);
            }
            q.arrows.push(Arrow {
                from: *de,
                to: *a,
                kind: *tipo,
                of_player: yo,
            });
            Ok(())
        }
        Action::RemoveArrows { from: de } => {
            q.arrows
                .retain(|f| f.of_player != yo || de.is_some_and(|d| f.from != d));
            Ok(())
        }
        Action::RemoveArrow {
            from: de,
            to: a,
            kind: tipo,
        } => {
            // Solo una, aunque haya dos iguales: cada una se puso por separado.
            let i = q
                .arrows
                .iter()
                .position(|f| f.of_player == yo && f.from == *de && f.to == *a && f.kind == *tipo)
                .ok_or(Rejection::NotFound)?;
            q.arrows.remove(i);
            Ok(())
        }
        // ── Biblioteca ──
        Action::Draw { n } => {
            limit(*n)?;
            if draw(q, yo, *n)? == 0 {
                return Err(Rejection::EmptyZone);
            }
            Ok(())
        }
        Action::Mill { n } => {
            limit(*n)?;
            from_top(q, yo, *n, |q, id| {
                move_card(q, id, ZoneRef::from(yo, Zone::Graveyard), Spot::Top)
            })
        }
        Action::Manifest { n } => {
            limit(*n)?;
            from_top(q, yo, *n, |q, id| {
                move_card(
                    q,
                    id,
                    ZoneRef::from(yo, Zone::Battlefield),
                    Spot::Battlefield(None),
                )?;
                let c = card_mut(q, id)?;
                c.face_down = true;
                c.view_for = Visibility::Players(vec![yo]);
                c.counters.clear();
                Ok(())
            })
        }
        Action::ExileFromTop { n, mode: modo } => {
            limit(*n)?;
            from_top(q, yo, *n, |q, id| {
                move_card(q, id, ZoneRef::from(yo, Zone::Exile), Spot::Top)?;
                let c = card_mut(q, id)?;
                match modo {
                    ExileMode::Normal => {}
                    ExileMode::FaceDown => {
                        c.face_down = true;
                        c.view_for = Visibility::Players(vec![yo]);
                    }
                    ExileMode::Hidden => {
                        c.face_down = true;
                        c.view_for = Visibility::Nobody;
                    }
                }
                Ok(())
            })
        }
        Action::Look {
            from: de,
            n,
            from_side: desde,
        } => {
            limit(*n)?;
            player_exists(q, *de)?;
            let lib = q.zone(&library(*de)).to_vec();
            if lib.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            let n = (*n as usize).min(lib.len());
            let elegidas: Vec<CardId> = match desde {
                Side::Top => lib.iter().take(n).copied().collect(),
                Side::Bottom => lib.iter().rev().take(n).copied().collect(),
            };
            for id in elegidas {
                let c = card_mut(q, id)?;
                c.view_for = c.view_for.with(yo, c.owner);
            }
            Ok(())
        }
        Action::Reorder {
            from: de,
            top: arriba,
            bottom: abajo,
            graveyard: cementerio,
            exile: exilio,
        } => {
            let lib = library(*de);
            let todas: Vec<CardId> = arriba
                .iter()
                .chain(abajo)
                .chain(cementerio)
                .chain(exilio)
                .copied()
                .collect();
            without_repeats(&todas)?;
            for id in &todas {
                in_zone(q, *id, &lib)?;
            }
            for id in arriba.iter().rev() {
                move_card(q, *id, lib, Spot::Top)?;
                card_mut(q, *id)?.view_for = Visibility::Nobody;
            }
            for id in abajo {
                move_card(q, *id, lib, Spot::Bottom)?;
                card_mut(q, *id)?.view_for = Visibility::Nobody;
            }
            for id in cementerio {
                let d = card(q, *id)?.owner;
                move_card(q, *id, ZoneRef::from(d, Zone::Graveyard), Spot::Top)?;
            }
            for id in exilio {
                let d = card(q, *id)?.owner;
                move_card(q, *id, ZoneRef::from(d, Zone::Exile), Spot::Top)?;
            }
            Ok(())
        }
        Action::RevealTop { n } => {
            limit(*n)?;
            let lib = q.zone(&library(yo)).to_vec();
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
            let lib = q.zone(&library(yo)).to_vec();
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
            mode: forma,
            filter: filtro,
            stop_after: parar_tras,
        } => {
            let lib = q.zone(&library(yo)).to_vec();
            if lib.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            let objetivo = u32::from((*parar_tras).max(1));
            let mut aciertos = 0u32;
            for (k, id) in lib.into_iter().enumerate() {
                if let DigMode::RevealN(n) = forma {
                    if k >= usize::from(*n) {
                        break;
                    }
                }
                let c = card_mut(q, id)?;
                c.view_for = Visibility::Everyone;
                if filtro.meets(&c.origin) {
                    aciertos += 1;
                    if matches!(forma, DigMode::UntilMatch) && aciertos >= objetivo {
                        break;
                    }
                }
            }
            Ok(())
        }
        Action::ResolveDig {
            chosen: elegidas,
            rest: resto,
            to: a,
        } => {
            let lib = library(yo);
            let ids: Vec<CardId> = elegidas
                .iter()
                .map(|(c, _)| *c)
                .chain(resto.iter().copied())
                .collect();
            if !ids.is_empty() {
                without_repeats(&ids)?;
            }
            for id in &ids {
                in_zone(q, *id, &lib)?;
            }
            for (id, d) in elegidas {
                let z = destination_zone(card(q, *id)?, d, yo);
                let hueco = match d.position {
                    Position::OnBattlefield(p) => Spot::Battlefield(Some(p)),
                    Position::Bottom => Spot::Bottom,
                    _ if z.is_battlefield() => Spot::Battlefield(None),
                    _ => Spot::Top,
                };
                move_card(q, *id, z, hueco)?;
            }
            let mut resto = resto.clone();
            if *a == DigRest::BottomRandom {
                ctx.random()?.shuffle(&mut resto);
            }
            for id in resto {
                match a {
                    DigRest::Bottom | DigRest::BottomRandom => {
                        move_card(q, id, lib, Spot::Bottom)?;
                    }
                    DigRest::Graveyard => {
                        move_card(q, id, ZoneRef::from(yo, Zone::Graveyard), Spot::Top)?;
                    }
                    DigRest::Exile => {
                        move_card(q, id, ZoneRef::from(yo, Zone::Exile), Spot::Top)?;
                    }
                    DigRest::Top => {}
                }
                card_mut(q, id)?.view_for = Visibility::Nobody;
            }
            Ok(())
        }
        Action::Search { from: de } => {
            player_exists(q, *de)?;
            let lib = q.zone(&library(*de)).to_vec();
            for id in lib {
                let c = card_mut(q, id)?;
                c.view_for = c.view_for.with(yo, c.owner);
            }
            Ok(())
        }
        Action::StopLooking { from: de } => {
            player_exists(q, *de)?;
            let lib = q.zone(&library(*de)).to_vec();
            for id in lib {
                let c = card_mut(q, id)?;
                c.view_for = c.view_for.without(yo, c.owner);
            }
            Ok(())
        }
        Action::PlayWithTopRevealed { value: si } => {
            q.player_mut(yo).ok_or(Rejection::NotFound)?.top_revealed = *si;
            Ok(())
        }
        Action::Shuffle => {
            let azar = ctx.random()?;
            shuffle_zone(q, &library(yo), azar);
            Ok(())
        }
        Action::Wheel { draw: n } => {
            let mano = ZoneRef::from(yo, Zone::Hand);
            let ids = q.zone(&mano).to_vec();
            let n = n.unwrap_or(ids.len() as u32);
            limit(n)?;
            for id in ids {
                move_card(q, id, library(yo), Spot::Bottom)?;
            }
            let azar = ctx.random()?;
            shuffle_zone(q, &library(yo), azar);
            draw(q, yo, n)?;
            Ok(())
        }
        // ── Campo entero ──
        Action::UntapAll => {
            let ids = q.zone(&ZoneRef::from(yo, Zone::Battlefield)).to_vec();
            for id in ids {
                let c = card_mut(q, id)?;
                if !c.does_not_untap {
                    c.tapped = false;
                }
            }
            Ok(())
        }
        Action::Arrange => {
            arrange(q, yo);
            Ok(())
        }
        Action::CreateToken {
            from: de,
            amount: cantidad,
            pile: monton,
            pos,
        } => {
            let tope = if *monton {
                MAX_AMOUNT
            } else {
                MAX_LOOSE_TOKENS
            };
            if *cantidad == 0 || *cantidad > tope {
                return Err(Rejection::Limit);
            }
            let origen = match de {
                TokenSource::FromDeck { index: indice } => q
                    .player(yo)
                    .and_then(|j| j.tokens.get(*indice as usize))
                    .cloned()
                    .ok_or(Rejection::NotFound)?,
                TokenSource::Card { origin: origen } => origen.clone(),
                TokenSource::Free {
                    name: nombre,
                    power: fuerza,
                    toughness: resistencia,
                    colors: colores,
                } => {
                    let n = nombre.trim();
                    if n.is_empty() || n.chars().count() > 60 || colores.len() > 6 {
                        return Err(Rejection::Limit);
                    }
                    free_origin(n, fuerza, resistencia, colores)
                }
            };
            if *monton {
                create_token(q, yo, origen, *cantidad, *pos, None)?;
            } else {
                for k in 0..*cantidad {
                    let p = if pos.is_some() {
                        offset_by(*pos, k)
                    } else {
                        None
                    };
                    create_token(q, yo, origen.clone(), 1, p, None)?;
                }
            }
            Ok(())
        }
        // ── Mulligan ──
        Action::Mulligan => {
            let m = q.mulligan.as_ref().ok_or(Rejection::NotAllowed)?;
            if m.decided.contains(&yo) {
                return Err(Rejection::NotAllowed);
            }
            let mano = ZoneRef::from(yo, Zone::Hand);
            let ids = q.zone(&mano).to_vec();
            for id in ids {
                move_card(q, id, library(yo), Spot::Bottom)?;
            }
            let azar = ctx.random()?;
            shuffle_zone(q, &library(yo), azar);
            let n = u32::from(q.options.starting_hand);
            draw(q, yo, n)?;
            let j = q.player_mut(yo).ok_or(Rejection::NotFound)?;
            if j.mulligans >= 20 {
                return Err(Rejection::Limit);
            }
            j.mulligans += 1;
            Ok(())
        }
        Action::KeepHand {
            to_bottom: al_fondo,
        } => {
            let decididos = q
                .mulligan
                .as_ref()
                .ok_or(Rejection::NotAllowed)?
                .decided
                .clone();
            if decididos.contains(&yo) {
                return Err(Rejection::NotAllowed);
            }
            let mulligans = q.player(yo).ok_or(Rejection::NotFound)?.mulligans;
            let toca = crate::absence::bottoms_owed(q.options.mulligan, mulligans);
            let mano = ZoneRef::from(yo, Zone::Hand);
            let en_mano = q.zone(&mano).len();
            let toca = toca.map(|t| t.min(en_mano));
            if toca.is_some_and(|t| t != al_fondo.len()) {
                return Err(Rejection::Limit);
            }
            if !al_fondo.is_empty() {
                without_repeats(al_fondo)?;
            }
            for id in al_fondo {
                in_zone(q, *id, &mano)?;
                move_card(q, *id, library(yo), Spot::Bottom)?;
            }
            let mut decididos = decididos;
            decididos.push(yo);
            let faltan = q
                .players
                .iter()
                .any(|j| j.eliminated.is_none() && !decididos.contains(&j.id));
            if faltan {
                if let Some(m) = q.mulligan.as_mut() {
                    m.decided = decididos;
                }
            } else {
                q.mulligan = None;
                q.turn.number = 1;
                q.turn.round = 1;
                q.turn.since_ms = ctx.t_ms;
                let primero = q.turn.first;
                q.turn.active = primero;
                start_turn(q, primero)?;
            }
            Ok(())
        }
        // ── Jugadores ──
        Action::Life {
            player: jugador,
            delta,
        } => life(q, *jugador, *delta),
        Action::LifeToAll {
            delta,
            opponents_only: solo_oponentes,
        } => {
            let d = check_delta(*delta)?;
            let quienes: Vec<PlayerId> = if *solo_oponentes {
                q.opponents(yo)
            } else {
                q.players
                    .iter()
                    .filter(|j| j.eliminated.is_none())
                    .map(|j| j.id)
                    .collect()
            };
            for j in quienes {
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
            let rivales = q.opponents(yo);
            let mut ganado = 0i32;
            for j in rivales {
                life(q, j, -n)?;
                ganado = ganado.saturating_add(n);
            }
            for f in q.ghost.iter_mut().chain(q.extra_ghosts.iter_mut()) {
                f.life = f.life.saturating_sub(n);
                ganado = ganado.saturating_add(n);
            }
            life(q, yo, ganado.min(MAX_DELTA))
        }
        Action::Poison {
            player: jugador,
            delta,
        } => {
            let d = check_delta(*delta)?;
            let j = q.player_mut(*jugador).ok_or(Rejection::NotFound)?;
            j.poison = j.poison.saturating_add(d).max(0);
            Ok(())
        }
        Action::CommanderDamage {
            player: jugador,
            commander: comandante,
            delta,
        } => {
            let d = check_delta(*delta)?;
            card(q, *comandante)?;
            let j = q.player_mut(*jugador).ok_or(Rejection::NotFound)?;
            let v = j.commander_damage.entry(*comandante).or_insert(0);
            let antes = *v;
            *v = v.saturating_add(d).max(0);
            // Quitar más de lo apuntado deja el contador en 0, y la vida solo
            // recupera lo que de verdad se quitó.
            let aplicado = *v - antes;
            if *v == 0 {
                j.commander_damage.remove(comandante);
            }
            life(q, *jugador, -aplicado)
        }
        Action::PlayerCounter {
            player: jugador,
            kind: tipo,
            delta,
        } => {
            let tipo = short_name(tipo)?;
            let d = check_delta(*delta)?;
            let j = q.player_mut(*jugador).ok_or(Rejection::NotFound)?;
            let v = j.counters.entry(tipo.clone()).or_insert(0);
            *v = v.saturating_add(d);
            if tipo == "speed" {
                *v = (*v).clamp(0, 4);
            }
            if *v == 0 {
                j.counters.remove(&tipo);
            }
            Ok(())
        }
        Action::Designate { kind: tipo, to: a } => {
            if let Some(j) = a {
                player_exists(q, *j)?;
            }
            let d = &mut q.designations;
            match tipo {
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
        Action::DayNight { value: valor } => {
            q.designations.day_night = *valor;
            Ok(())
        }
        Action::CastCount {
            commander: comandante,
            delta,
        } => {
            let d = check_delta(*delta)?;
            let dueno = card(q, *comandante)?.owner;
            let j = q.player_mut(dueno).ok_or(Rejection::NotFound)?;
            let v = j.cast_count.entry(*comandante).or_insert(0);
            *v = (i64::from(*v) + i64::from(d)).clamp(0, 1_000) as u32;
            if *v == 0 {
                j.cast_count.remove(comandante);
            }
            Ok(())
        }
        Action::NoExtraCost {
            commander: comandante,
            value: si,
        } => {
            let dueno = card(q, *comandante)?.owner;
            let j = q.player_mut(dueno).ok_or(Rejection::NotFound)?;
            if *si {
                j.no_extra_cost.insert(*comandante);
            } else {
                j.no_extra_cost.remove(comandante);
            }
            Ok(())
        }
        Action::RevealHand { value: si } => {
            q.player_mut(yo).ok_or(Rejection::NotFound)?.hand_revealed = *si;
            Ok(())
        }
        Action::ShowEveryone { cards: cartas } => {
            without_repeats(cartas)?;
            every(q, cartas, |c| {
                c.view_for = Visibility::Everyone;
                Ok(())
            })
        }
        Action::StopShowing { cards: cartas } => {
            without_repeats(cartas)?;
            every(q, cartas, |c| {
                c.view_for = Visibility::Nobody;
                Ok(())
            })
        }
        Action::RevealTo {
            cards: cartas,
            to: a,
        } => {
            for j in a {
                player_exists(q, *j)?;
            }
            every(q, cartas, |c| {
                for j in a {
                    c.view_for = c.view_for.with(*j, c.owner);
                }
                Ok(())
            })
        }
        Action::PlayFaceDown { card: id, pos } => {
            in_zone(q, *id, &ZoneRef::from(yo, Zone::Hand))?;
            move_card(
                q,
                *id,
                ZoneRef::from(yo, Zone::Battlefield),
                Spot::Battlefield(*pos),
            )?;
            let c = card_mut(q, *id)?;
            c.face_down = true;
            c.view_for = Visibility::Players(vec![yo]);
            c.counters.clear();
            Ok(())
        }
        Action::Discard { mode: modo } => {
            let mano = ZoneRef::from(yo, Zone::Hand);
            let en_mano = q.zone(&mano).to_vec();
            let ids: Vec<CardId> = match modo {
                DiscardMode::All => en_mano,
                DiscardMode::Random(n) => {
                    limit(*n)?;
                    let idx = ctx.random()?.choose(en_mano.len(), *n as usize);
                    idx.into_iter()
                        .filter_map(|i| en_mano.get(i).copied())
                        .collect()
                }
                DiscardMode::Chosen(v) => {
                    without_repeats(v)?;
                    for id in v {
                        in_zone(q, *id, &mano)?;
                    }
                    v.clone()
                }
            };
            if ids.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            for id in ids {
                move_card(q, id, ZoneRef::from(yo, Zone::Graveyard), Spot::Top)?;
            }
            Ok(())
        }
        Action::Eliminate {
            player: jugador,
            by: por,
        } => eliminate(q, *jugador, *por, ctx.t_ms),
        Action::Concede => eliminate(q, yo, None, ctx.t_ms),
        Action::GhostLife { delta } => {
            let d = check_delta(*delta)?;
            let f = q.ghost.as_mut().ok_or(Rejection::NotFound)?;
            f.life = f.life.saturating_add(d);
            Ok(())
        }
        Action::GhostCommanderDamage {
            commander: comandante,
            delta,
        } => {
            let d = check_delta(*delta)?;
            card(q, *comandante)?;
            let f = q.ghost.as_mut().ok_or(Rejection::NotFound)?;
            commander_damage_to(f, *comandante, d);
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
            let vida = q.options.starting_life;
            q.extra_ghosts.push(GhostLife {
                life: vida,
                commander_damage: BTreeMap::new(),
                visible: true,
                poison: 0,
            });
            Ok(())
        }
        Action::RemoveGhost { ghost: fantasma } => {
            let quitado = *fantasma;
            other_ghost(q, quitado)?;
            q.extra_ghosts.remove(usize::from(quitado));
            // Sus flechas se van con él y las de los de detrás siguen a quien apuntaban.
            q.arrows.retain(|f| {
                f.from != Endpoint::OtherGhost(quitado) && f.to != Endpoint::OtherGhost(quitado)
            });
            for f in &mut q.arrows {
                for e in [&mut f.from, &mut f.to] {
                    if let Endpoint::OtherGhost(i) = e {
                        if *i > quitado {
                            *i -= 1;
                        }
                    }
                }
            }
            Ok(())
        }
        Action::OtherGhostLife {
            ghost: fantasma,
            delta,
        } => {
            let d = check_delta(*delta)?;
            let f = other_ghost(q, *fantasma)?;
            f.life = f.life.saturating_add(d);
            Ok(())
        }
        Action::OtherGhostCommanderDamage {
            ghost: fantasma,
            commander: comandante,
            delta,
        } => {
            let d = check_delta(*delta)?;
            card(q, *comandante)?;
            commander_damage_to(other_ghost(q, *fantasma)?, *comandante, d);
            Ok(())
        }
        Action::OtherGhostPoison {
            ghost: fantasma,
            delta,
        } => {
            let d = check_delta(*delta)?;
            let f = other_ghost(q, *fantasma)?;
            f.poison = f.poison.saturating_add(d).max(0);
            Ok(())
        }
        Action::ShowGhost { value: si } => {
            q.ghost.as_mut().ok_or(Rejection::NotFound)?.visible = *si;
            Ok(())
        }
        Action::Signal { signal: senal } => {
            q.player_mut(yo).ok_or(Rejection::NotFound)?.signal = *senal;
            Ok(())
        }
        // ── Turno ──
        Action::PassTurn => pass_turn(q, ctx.t_ms),
        Action::SkipTurn { player: jugador } => {
            if *jugador != q.turn.active {
                return Err(Rejection::NotAllowed);
            }
            pass_turn(q, ctx.t_ms)
        }
        Action::ExtraTurn { player: jugador } => {
            player_exists(q, *jugador)?;
            if q.turn.extra.len() >= 20 {
                return Err(Rejection::Limit);
            }
            q.turn.extra.push(*jugador);
            Ok(())
        }
        Action::Pause { value: si } => {
            q.paused = *si;
            Ok(())
        }
        // ── Planechase / Archenemy ──
        Action::Planeswalk => {
            let activo = ZoneRef::common(SharedZone::ActivePlane);
            let mazo = ZoneRef::common(SharedZone::Planes);
            let antes = q.zone(&activo).to_vec();
            let siguiente = q.zone(&mazo).first().copied();
            if antes.is_empty() && siguiente.is_none() {
                return Err(Rejection::EmptyZone);
            }
            for id in antes {
                move_card(q, id, mazo, Spot::Bottom)?;
            }
            if let Some(id) = q.zone(&mazo).first().copied() {
                move_card(q, id, activo, Spot::Top)?;
            }
            Ok(())
        }
        Action::SetInMotion => {
            let planes = ZoneRef::from(yo, Zone::Schemes);
            let id = q
                .zone(&planes)
                .first()
                .copied()
                .ok_or(Rejection::EmptyZone)?;
            move_card(q, id, ZoneRef::from(yo, Zone::OngoingSchemes), Spot::Top)
        }
        Action::AbandonScheme { card: id } => {
            in_zone(q, *id, &ZoneRef::from(yo, Zone::OngoingSchemes))?;
            move_card(q, *id, ZoneRef::from(yo, Zone::Schemes), Spot::Bottom)
        }
        // ── Pila ──
        Action::Resolve {
            card: id,
            how: como,
        } => {
            let pila = ZoneRef::common(SharedZone::Stack);
            in_zone(q, *id, &pila)?;
            let c = card(q, *id)?.clone();
            if c.ability.is_some() {
                q.cards.remove(id);
                if let Some(v) = q.zones.get_mut(&pila) {
                    v.retain(|x| x != id);
                }
                q.arrows.retain(|f| !touches_card(f, *id));
            } else {
                let como = match como {
                    ResolveMode::Auto if c.origin.info.is_permanent() => ResolveMode::Permanent,
                    ResolveMode::Auto => ResolveMode::Spell,
                    otro => *otro,
                };
                match como {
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
                        let azar = ctx.random()?;
                        shuffle_zone(q, &library(c.owner), azar);
                    }
                    _ => move_card(q, *id, ZoneRef::from(c.owner, Zone::Graveyard), Spot::Top)?,
                }
            }
            // Al resolverse la pila se quitan las esperas.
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
        // ── Montones ──
        Action::Pile { cards: cartas } => {
            without_repeats(cartas)?;
            if cartas.len() < 2 {
                return Err(Rejection::NotAllowed);
            }
            let (base, resto) = cartas.split_first().ok_or(Rejection::NotAllowed)?;
            let campo = on_battlefield(q, *base)?;
            let b = card(q, *base)?.clone();
            for id in resto {
                if on_battlefield(q, *id)? != campo {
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
                    if let Some(v) = q.zones.get_mut(&ZoneRef::from(campo, Zone::Battlefield)) {
                        v.retain(|x| x != id);
                    }
                    q.arrows.retain(|f| !touches_card(f, *id));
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
        Action::TakeFromPile { pile: monton, n } => {
            let campo = on_battlefield(q, *monton)?;
            let b = card(q, *monton)?.clone();
            if *n == 0 {
                return Err(Rejection::Limit);
            }
            let pos = offset_by(b.pos, 1);
            if b.is_token && b.amount > 1 {
                if *n >= b.amount {
                    return Err(Rejection::Limit);
                }
                card_mut(q, *monton)?.amount -= *n;
                let nueva = create_token(q, campo, b.origin.clone(), *n, pos, b.copy_of)?;
                card_mut(q, nueva)?.face = b.face;
            } else {
                let bajo: Vec<CardId> = q
                    .zone(&ZoneRef::from(campo, Zone::Battlefield))
                    .iter()
                    .copied()
                    .filter(|id| {
                        q.cards
                            .get(id)
                            .is_some_and(|c| c.grouped_under == Some(*monton))
                    })
                    .collect();
                if bajo.is_empty() {
                    return Err(Rejection::EmptyZone);
                }
                for (k, id) in bajo.into_iter().rev().take(*n as usize).enumerate() {
                    let c = card_mut(q, id)?;
                    c.grouped_under = None;
                    c.pos = offset_by(b.pos, k as u32 + 1);
                }
            }
            Ok(())
        }
        Action::SwapPile {
            pile: monton,
            delta,
        } => {
            let campo = on_battlefield(q, *monton)?;
            let c = card(q, *monton)?;
            if !c.is_token {
                return Err(Rejection::NotAllowed);
            }
            let nueva = i64::from(c.amount) + i64::from(check_delta(*delta)?);
            if nueva > i64::from(MAX_AMOUNT) {
                return Err(Rejection::Limit);
            }
            if nueva <= 0 {
                q.cards.remove(monton);
                if let Some(v) = q.zones.get_mut(&ZoneRef::from(campo, Zone::Battlefield)) {
                    v.retain(|x| x != monton);
                }
                release_from_battlefield(q, *monton);
            } else {
                card_mut(q, *monton)?.amount = nueva as u32;
            }
            Ok(())
        }
        Action::Detach { pile: monton } => {
            let campo = on_battlefield(q, *monton)?;
            let b = card(q, *monton)?.clone();
            if b.is_token && b.amount > 1 {
                if b.amount > MAX_LOOSE_TOKENS {
                    return Err(Rejection::Limit);
                }
                card_mut(q, *monton)?.amount = 1;
                for k in 1..b.amount {
                    let nueva = create_token(
                        q,
                        campo,
                        b.origin.clone(),
                        1,
                        offset_by(b.pos, k),
                        b.copy_of,
                    )?;
                    card_mut(q, nueva)?.face = b.face;
                }
            } else {
                let bajo: Vec<CardId> = q
                    .cards
                    .values()
                    .filter(|c| c.grouped_under == Some(*monton))
                    .map(|c| c.id)
                    .collect();
                for (k, id) in bajo.into_iter().enumerate() {
                    let c = card_mut(q, id)?;
                    c.grouped_under = None;
                    if c.pos.is_some() {
                        c.pos = offset_by(b.pos, k as u32 + 1);
                    }
                }
            }
            Ok(())
        }
        // ── Exilio, cementerio ──
        Action::Group {
            cards: cartas,
            under: bajo,
        } => {
            if let Some(b) = bajo {
                card(q, *b)?;
                if cartas.contains(b) {
                    return Err(Rejection::NotAllowed);
                }
            }
            every(q, cartas, |c| {
                c.grouped_under = *bajo;
                Ok(())
            })
        }
        Action::RandomFrom {
            zone: zona,
            filter: filtro,
            to: a,
        } => {
            let z = zone_of(q, yo, *zona)?;
            let candidatas: Vec<CardId> = q
                .zone(&z)
                .iter()
                .copied()
                .filter(|id| q.cards.get(id).is_some_and(|c| filtro.meets(&c.origin)))
                .collect();
            if candidatas.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            let i = ctx.random()?.below(candidatas.len() as u64) as usize;
            let id = *candidatas.get(i).ok_or(Rejection::NotFound)?;
            let destino = ZoneRef::from(yo, *a);
            let hueco = if destino.is_battlefield() {
                Spot::Battlefield(None)
            } else {
                Spot::Top
            };
            move_card(q, id, destino, hueco)
        }
        Action::AllToBottomRandom { zone: zona } => {
            let z = zone_of(q, yo, *zona)?;
            let mut ids = q.zone(&z).to_vec();
            if ids.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            ctx.random()?.shuffle(&mut ids);
            for id in ids {
                move_card(q, id, library(yo), Spot::Bottom)?;
            }
            Ok(())
        }
        Action::ShuffleAllIn { zone: zona } => {
            let z = zone_of(q, yo, *zona)?;
            let ids = q.zone(&z).to_vec();
            for id in ids {
                move_card(q, id, library(yo), Spot::Top)?;
            }
            let azar = ctx.random()?;
            shuffle_zone(q, &library(yo), azar);
            Ok(())
        }
        Action::ExileAll { zone: zona } => {
            let z = zone_of(q, yo, *zona)?;
            let ids = q.zone(&z).to_vec();
            if ids.is_empty() {
                return Err(Rejection::EmptyZone);
            }
            for id in ids {
                move_card(q, id, ZoneRef::from(yo, Zone::Exile), Spot::Top)?;
            }
            Ok(())
        }
        // ── Sparring ──
        Action::SparringIntensity {
            intensity: intensidad,
        } => {
            q.sparring.intensity = *intensidad;
            Ok(())
        }
        Action::DecideSparring {
            reaction: reaccion,
            decision,
            choice: eleccion,
        } => decide_sparring(q, *reaccion, *decision, *eleccion),
        // ── Comunicación ──
        Action::Chat { text: texto } => {
            if texto.trim().is_empty() || texto.chars().count() > MAX_CHAT_LENGTH {
                return Err(Rejection::Limit);
            }
            Ok(())
        }
        Action::QuickNotice { .. } => Ok(()),
        // ── Notas ──
        Action::AddNote {
            text: texto,
            temporary: temporal,
            private: privada,
        } => add_note(q, ctx.actor()?, texto, *temporal, *privada, None),
        Action::NoteOnCard {
            text: texto,
            temporary: temporal,
            private: privada,
            card: carta,
        } => add_note(q, ctx.actor()?, texto, *temporal, *privada, *carta),
        // ── Aspecto ──
        Action::ChangePlaymat { playmat: tapete } => {
            if tapete.as_ref().is_some_and(|t| !valid_playmat(t)) {
                return Err(Rejection::NotAllowed);
            }
            q.player_mut(ctx.actor()?)
                .ok_or(Rejection::NotFound)?
                .playmat = tapete.clone();
            Ok(())
        }
        Action::AttachNote { id, card: carta } => {
            if let Some(c) = carta {
                on_the_battlefield(q, *c)?;
            }
            q.notes
                .iter_mut()
                .find(|n| n.id == *id)
                .ok_or(Rejection::NotFound)?
                .card = *carta;
            Ok(())
        }
        Action::EditNote {
            id,
            text: texto,
            temporary: temporal,
            private: privada,
        } => {
            let texto = note_text(texto)?;
            let n = q
                .notes
                .iter_mut()
                .find(|n| n.id == *id)
                .ok_or(Rejection::NotFound)?;
            n.text = texto;
            n.temporary = *temporal;
            n.private = *privada;
            Ok(())
        }
        Action::RemoveNote { id } => {
            let antes = q.notes.len();
            q.notes.retain(|n| n.id != *id);
            if q.notes.len() == antes {
                return Err(Rejection::NotFound);
            }
            Ok(())
        }
        // ── Fin ──
        Action::Finish { outcome: resultado } => {
            for j in &resultado.winners {
                player_exists(q, *j)?;
            }
            if resultado.note.chars().count() > MAX_CHAT_LENGTH {
                return Err(Rejection::Limit);
            }
            q.end = Some(resultado.clone());
            Ok(())
        }
        // Los hace la sesión (`registro.rs`).
        Action::Restart | Action::Undo { .. } | Action::Redo => {
            let _ = seq;
            Err(Rejection::NotAllowed)
        }
        Action::RollDice { .. } | Action::Coin { .. } | Action::PlanarDie => {
            // Llegan resueltos como `Cambio::Dados`, `Monedas`, `DadoPlanar`.
            Err(Rejection::NotAllowed)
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

/// Un nombre de contador o palabra clave: sin espacios a los lados, de 1 a
/// 30 caracteres.
fn short_name(s: &str) -> Result<String, Rejection> {
    let t = s.trim();
    if t.is_empty() || t.chars().count() > 30 {
        return Err(Rejection::Limit);
    }
    Ok(t.to_string())
}

/// Hace `f` con las `n` de arriba de la biblioteca del actor.
fn from_top<F>(q: &mut Game, yo: PlayerId, n: u32, mut f: F) -> Result<(), Rejection>
where
    F: FnMut(&mut Game, CardId) -> Result<(), Rejection>,
{
    let ids: Vec<CardId> = q
        .zone(&library(yo))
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

fn eliminate(q: &mut Game, j: PlayerId, por: Option<PlayerId>, t_ms: u64) -> Result<(), Rejection> {
    if let Some(p) = por {
        player_exists(q, p)?;
    }
    let ronda = q.turn.round;
    let x = q.player_mut(j).ok_or(Rejection::NotFound)?;
    if x.eliminated.is_some() {
        return Err(Rejection::NotAllowed);
    }
    x.eliminated = Some(Elimination {
        round: ronda,
        by: por,
    });
    // En el mulligan, el que se va ya no hace falta para empezar.
    if let Some(m) = q.mulligan.clone() {
        let faltan = q
            .players
            .iter()
            .any(|x| x.eliminated.is_none() && !m.decided.contains(&x.id));
        if !faltan && q.players.iter().any(|x| x.eliminated.is_none()) {
            q.mulligan = None;
            q.turn.number = 1;
            q.turn.round = 1;
            q.turn.since_ms = t_ms;
            let primero = if q
                .player(q.turn.first)
                .is_some_and(|x| x.eliminated.is_none())
            {
                q.turn.first
            } else {
                next_seat(q, q.turn.first)
                    .map(|x| x.0)
                    .ok_or(Rejection::NotAllowed)?
            };
            q.turn.first = primero;
            q.turn.active = primero;
            start_turn(q, primero)?;
        }
        return Ok(());
    }
    // Si el que muere es el activo, el turno pasa solo.
    if q.turn.active == j && q.players.iter().any(|x| x.eliminated.is_none()) {
        pass_turn(q, t_ms)?;
    }
    Ok(())
}

fn arrange(q: &mut Game, j: PlayerId) {
    let campo = ZoneRef::from(j, Zone::Battlefield);
    let ids: Vec<CardId> = q.zone(&campo).to_vec();
    let mut filas: [Vec<(String, CardId)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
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
        // Boca abajo no se sabe qué es: con las criaturas.
        let i = if c.face_down { 0 } else { i };
        if let Some(f) = filas.get_mut(i) {
            f.push((c.origin.name.to_lowercase(), *id));
        }
    }
    let ys = [1_600u16, 4_800, 8_000];
    for (f, y) in filas.iter_mut().zip(ys) {
        f.sort();
        let n = f.len() as u32;
        if n == 0 {
            continue;
        }
        let paso = (9_200 / n).min(720);
        for (k, (_, id)) in f.iter().enumerate() {
            let x = (400 + k as u32 * paso).min(u32::from(MAX_POS)) as u16;
            if let Some(c) = q.cards.get_mut(id) {
                c.pos = Some(Pos::is_new(x, y));
            }
        }
    }
    let ids_campo: Vec<CardId> = ids;
    for id in ids_campo {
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
    reaccion: u64,
    decision: Decision,
    eleccion: Option<CardId>,
) -> Result<(), Rejection> {
    let i = q
        .sparring
        .reactions
        .iter()
        .position(|r| r.reaction.id == reaccion)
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
        let objetivos: Vec<CardId> = match r.reaction.kind {
            ReactionKind::Sacrifice => {
                let e = eleccion.ok_or(Rejection::NotAllowed)?;
                on_battlefield(q, e)?;
                vec![e]
            }
            _ => r.reaction.target.clone(),
        };
        for id in objetivos {
            // Lo que ya no está donde estaba se salta (lo movió el jugador).
            let Some((z, _)) = q.location(id) else {
                continue;
            };
            let Some(c) = q.cards.get(&id).cloned() else {
                continue;
            };
            let destino = match r.reaction.kind {
                ReactionKind::CounterSpell => {
                    // En la pila, o ya en el campo si se jugó sin pasar por ella.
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
            move_card(q, id, destino, Spot::Top)?;
        }
    }
    if let Some(x) = q.sparring.reactions.get_mut(i) {
        x.decision = Some(decision);
    }
    Ok(())
}

/// La cara del dado planar (1 = planeswalk, 2 = caos, el resto nada).
pub fn planar_face(valor: u32) -> PlanarFace {
    match valor {
        1 => PlanarFace::Planeswalk,
        2 => PlanarFace::Chaos,
        _ => PlanarFace::Blank,
    }
}

/// Uno de los otros rivales imaginados, por su sitio en `fantasmas_extra`.
fn other_ghost(q: &mut Game, i: u8) -> Result<&mut GhostLife, Rejection> {
    q.extra_ghosts
        .get_mut(usize::from(i))
        .ok_or(Rejection::NotFound)
}

/// El daño de comandante también quita vida; nunca baja de 0.
fn commander_damage_to(f: &mut GhostLife, comandante: CardId, d: i32) {
    let v = f.commander_damage.entry(comandante).or_insert(0);
    let antes = *v;
    *v = v.saturating_add(d).max(0);
    let aplicado = *v - antes;
    if *v == 0 {
        f.commander_damage.remove(&comandante);
    }
    f.life = f.life.saturating_sub(aplicado);
}

/// Un tapete que llega de otro jugador: solo una imagen propia (viaja por la
/// red pedida por su huella) con una huella y unas medidas que tengan sentido.
fn valid_playmat(r: &ImageRef) -> bool {
    match r {
        ImageRef::Custom {
            sha256,
            width: ancho,
            height: alto,
        } => {
            sha256.len() == 64
                && sha256.chars().all(|c| c.is_ascii_hexdigit())
                && (1..=4096).contains(ancho)
                && (1..=4096).contains(alto)
        }
        ImageRef::Scryfall { .. } | ImageRef::Generic => false,
    }
}
