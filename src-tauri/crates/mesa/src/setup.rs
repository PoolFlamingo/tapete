//! **Del deck de la app a la mesa.**
//!
//! La app construye el `DeckDeMesa` (sabe pintar las imágenes: Fase B); el
//! motor solo decide en qué sección va cada carta (`secciones_de_mesa`, por
//! la lista escrita y las marcas) y reparte la partida (`iniciar`).

use std::collections::BTreeMap;

use proxy_core::decklist::{section_of, sections_of, Section};
use proxy_core::model::{counted, CardMarker, CardSource, Deck, DeckCard};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::Rejection;
use crate::format::{Format, Options, TeamMode, Variants, ARCHENEMY_LIFE};
use crate::ids::{CardId, PlayerId, TeamId};
use crate::list::GameList;
use crate::model::{
    Card, CardOrigin, Designations, Game, GhostLife, ImageRef, MulliganState, Player, SharedZone,
    Team, Turn, Zone, ZoneRef, MAX_GHOSTS,
};
use crate::random::Rng;
use crate::sparring::SparringState;

pub const MAX_PLAYERS: usize = 10;

/// En qué parte de la partida empieza una carta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TableSection {
    #[serde(rename = "mazo")]
    Deck,
    #[serde(rename = "comandante")]
    Commander,
    #[serde(rename = "companero")]
    Companion,
    #[serde(rename = "banquillo")]
    Sideboard,
    /// Fichas a mano para crearlas (no son cartas de la partida).
    #[serde(rename = "ficha")]
    Token,
    #[serde(rename = "plano")]
    Plane,
    #[serde(rename = "plan")]
    Scheme,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableCard {
    #[serde(rename = "cartaDeck")]
    pub deck_card: String,
    #[serde(rename = "seccion")]
    pub section: TableSection,
    #[serde(rename = "origen")]
    pub origin: CardOrigin,
}

/// Un deck listo para la mesa (con sus imágenes ya preparadas por la app).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableDeck {
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "cartas")]
    pub cards: Vec<TableCard>,
    #[serde(rename = "tapete")]
    pub playmat: Option<ImageRef>,
    #[serde(rename = "dorso")]
    pub back: ImageRef,
}

/// Si una carta del deck no es del mazo sino una ficha (las marcadas como
/// «copia» van aparte, en `secciones_de_mesa`): las fichas y
/// emblemas, las mazmorras (salen con la carta que las activa, no se
/// roban: ni cuentan para el tamaño) y las cartas propias, incluso las
/// diseñadas como ficha, con sus variantes.
fn is_token(c: &DeckCard) -> bool {
    let token_kind = c.meta.type_line.as_deref().is_some_and(|t| {
        let t = t.to_lowercase();
        t.starts_with("token")
            || t.contains(" token")
            || t.starts_with("emblem")
            || t.starts_with("dungeon")
    });
    let designed = c.design.as_ref().is_some_and(|d| d.card.is_token());
    match &c.source {
        CardSource::Token { .. } => true,
        CardSource::Custom { external, .. } => external.is_some() || token_kind || designed,
        _ => token_kind || designed,
    }
}

fn layout_of(c: &DeckCard) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Some(l) = &c.meta.layout {
        v.push(l.to_lowercase());
    }
    if let Some(d) = &c.design {
        v.push(d.card.layout.to_lowercase());
    }
    v
}

/// La sección de cada carta del deck en la mesa. Las opcionales y la
/// maybeboard se quedan fuera; de las variantes, una (como `cuentan`); el
/// banquillo marcado va al banquillo; los huecos en blanco, fuera.
pub fn table_sections<'a>(
    deck: &'a Deck,
    list: Option<&GameList>,
) -> Vec<(&'a DeckCard, TableSection)> {
    let sections = sections_of(&deck.decklist_text);
    let (valid, _) = counted(&deck.cards);
    let count: std::collections::BTreeSet<&str> = valid.iter().map(|c| c.id.as_str()).collect();
    // Con una lista para jugar, solo lo elegido (y lo que no es del mazo:
    // fichas, planos, planes y el banquillo marcado).
    let chosen = list.map(|l| {
        let commanders: std::collections::BTreeSet<&str> =
            l.commanders.iter().map(String::as_str).collect();
        let cards: std::collections::BTreeSet<&str> = l.cards.iter().map(String::as_str).collect();
        (commanders, cards)
    });
    let mut out = Vec::new();
    for c in &deck.cards {
        if matches!(c.source, CardSource::Blank) {
            continue;
        }
        let layouts = layout_of(c);
        let list_section = section_of(&sections, &c.meta.name);
        let s =
            if is_token(c) || list_section == Section::Tokens || c.mark == Some(CardMarker::Copies)
            {
                TableSection::Token
            } else if layouts.iter().any(|l| l == "planar" || l == "phenomenon") {
                TableSection::Plane
            } else if layouts.iter().any(|l| l == "scheme") {
                TableSection::Scheme
            } else if let Some((commanders, cards)) = &chosen {
                if commanders.contains(c.id.as_str()) {
                    TableSection::Commander
                } else if cards.contains(c.id.as_str()) {
                    // El compañero sigue yendo aparte, como sin lista.
                    if list_section == Section::Companion {
                        TableSection::Companion
                    } else {
                        TableSection::Deck
                    }
                } else if c.mark == Some(CardMarker::Sideboard) {
                    TableSection::Sideboard
                } else {
                    continue;
                }
            } else {
                match c.mark {
                    Some(CardMarker::Optional) => continue,
                    Some(CardMarker::Sideboard) => TableSection::Sideboard,
                    Some(CardMarker::Variant) if !count.contains(c.id.as_str()) => continue,
                    _ => match list_section {
                        Section::Main | Section::Tokens => TableSection::Deck,
                        Section::Commander => TableSection::Commander,
                        Section::Companion => TableSection::Companion,
                        Section::Sideboard => TableSection::Sideboard,
                        Section::Maybeboard => continue,
                    },
                }
            };
        out.push((c, s));
    }
    out
}

/// Las copias de un deck que se pueden elegir para una lista para jugar:
/// todas menos los huecos en blanco, las fichas, los planos y los planes
/// (esos van a la partida por su cuenta), marcadas o no.
pub fn list_candidates(deck: &Deck) -> Vec<&DeckCard> {
    let sections = sections_of(&deck.decklist_text);
    deck.cards
        .iter()
        .filter(|c| !matches!(c.source, CardSource::Blank))
        .filter(|c| {
            !is_token(c)
                && section_of(&sections, &c.meta.name) != Section::Tokens
                && c.mark != Some(CardMarker::Copies)
        })
        .filter(|c| {
            !layout_of(c)
                .iter()
                .any(|l| l == "planar" || l == "phenomenon" || l == "scheme")
        })
        .collect()
}

/// Un jugador que se sienta a la mesa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPlayer {
    #[serde(rename = "nombre")]
    pub name: String,
    pub color: String,
    #[serde(rename = "equipo")]
    pub team: Option<TeamId>,
    #[serde(rename = "mazo")]
    pub library_zone: TableDeck,
}

/// Todo lo que hace falta para empezar una partida.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(rename = "formato")]
    pub format: Format,
    #[serde(rename = "variantes")]
    pub variants: Variants,
    #[serde(rename = "opciones")]
    pub options: Options,
    #[serde(rename = "jugadores")]
    pub players: Vec<NewPlayer>,
    #[serde(rename = "equipos")]
    pub teams: Vec<Team>,
    /// Quién empieza; `None` = al azar.
    #[serde(rename = "primero")]
    pub first: Option<PlayerId>,
    /// Los rivales imaginados de más en solitario (catálogo v6), aparte del primero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "fantasmasExtra")]
    pub extra_ghosts: Option<u8>,
}

/// Reparte la partida: ids, comandantes al mando, banquillo aparte, planos
/// al mazo común y planes al de su jugador, bibliotecas barajadas y la mano
/// inicial de cada uno (todos quedan «decidiendo» el mulligan).
pub fn initialize(id: String, config: Config, seed: u64, now_ms: u64) -> Result<Game, Rejection> {
    let n = config.players.len();
    if n == 0 || n > MAX_PLAYERS {
        return Err(Rejection::Limit);
    }
    let mut random = Rng::new(seed);
    let options = config.options.clone();
    let mut teams = config.teams.clone();
    let mut team_of: Vec<Option<TeamId>> = config.players.iter().map(|j| j.team).collect();
    if config.variants.teams == TeamMode::TwoHeadedGiant && teams.is_empty() {
        // Por parejas de asientos, con la vida compartida.
        for k in 0..n.div_ceil(2) {
            let e = TeamId(k as u8);
            teams.push(Team {
                id: e,
                name: String::new(),
                color: String::new(),
                shared_life: Some(options.starting_life),
            });
            for (i, slot) in team_of.iter_mut().enumerate() {
                if i / 2 == k {
                    *slot = Some(e);
                }
            }
        }
    }
    for e in team_of.iter().flatten() {
        if !teams.iter().any(|x| x.id == *e) {
            return Err(Rejection::NotFound);
        }
    }
    let mut p = Game {
        id,
        format: config.format,
        variants: config.variants.clone(),
        options: options.clone(),
        players: Vec::new(),
        teams,
        cards: BTreeMap::new(),
        zones: BTreeMap::new(),
        turn: Turn {
            number: 0,
            round: 0,
            active: PlayerId(0),
            first: PlayerId(0),
            since_ms: now_ms,
            extra: Vec::new(),
            planar_rolls: 0,
        },
        arrows: Vec::new(),
        markers: Vec::new(),
        notes: Vec::new(),
        designations: Designations::default(),
        paused: false,
        ghost: (n == 1).then(|| GhostLife {
            life: options.starting_life,
            commander_damage: BTreeMap::new(),
            visible: true,
            poison: 0,
        }),
        extra_ghosts: if n == 1 {
            let count = usize::from(config.extra_ghosts.unwrap_or(0));
            vec![
                GhostLife {
                    life: options.starting_life,
                    commander_damage: BTreeMap::new(),
                    visible: true,
                    poison: 0,
                };
                count.min(MAX_GHOSTS - 1)
            ]
        } else {
            Vec::new()
        },
        sparring: SparringState::default(),
        mulligan: Some(MulliganState::default()),
        seq: 0,
        next_id: 1,
        end: None,
    };
    let mut planes: Vec<CardId> = Vec::new();
    for (i, j) in config.players.iter().enumerate() {
        let me = PlayerId(i as u8);
        let life = if config.variants.archenemy == Some(me) {
            ARCHENEMY_LIFE
        } else {
            options.starting_life
        };
        for z in [
            Zone::Library,
            Zone::Hand,
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Exile,
            Zone::Command,
        ] {
            p.zones.insert(ZoneRef::from(me, z), Vec::new());
        }
        let mut tokens: Vec<CardOrigin> = Vec::new();
        for c in &j.library_zone.cards {
            if c.section == TableSection::Token {
                // Las copias iguales salen una vez; las variantes (otra
                // imagen con el mismo nombre) salen cada una.
                let same = |f: &CardOrigin| {
                    f.name == c.origin.name && f.faces == c.origin.faces && f.back == c.origin.back
                };
                if !tokens.iter().any(same) {
                    tokens.push(c.origin.clone());
                }
                continue;
            }
            let cid = CardId(p.next_id);
            p.next_id += 1;
            let mut card = Card::is_new(cid, me, c.origin.clone());
            let zone = match c.section {
                TableSection::Deck => Zone::Library,
                TableSection::Commander => {
                    card.origin.info.is_commander = true;
                    Zone::Command
                }
                TableSection::Companion => Zone::Command,
                TableSection::Sideboard => Zone::Sideboard,
                TableSection::Scheme => Zone::Schemes,
                TableSection::Plane => {
                    p.cards.insert(cid, card);
                    planes.push(cid);
                    continue;
                }
                TableSection::Token => continue,
            };
            p.cards.insert(cid, card);
            p.zones
                .entry(ZoneRef::from(me, zone))
                .or_default()
                .push(cid);
        }
        if let Some(lib) = p.zones.get_mut(&ZoneRef::from(me, Zone::Library)) {
            random.shuffle(lib);
        }
        if let Some(schemes) = p.zones.get_mut(&ZoneRef::from(me, Zone::Schemes)) {
            random.shuffle(schemes);
        }
        p.players.push(Player {
            id: me,
            name: j.name.clone(),
            color: j.color.clone(),
            team: team_of.get(i).copied().flatten(),
            life,
            poison: 0,
            counters: BTreeMap::new(),
            commander_damage: BTreeMap::new(),
            cast_count: BTreeMap::new(),
            no_extra_cost: Default::default(),
            playmat: j.library_zone.playmat.clone(),
            mulligans: 0,
            eliminated: None,
            hand_revealed: false,
            top_revealed: false,
            signal: None,
            tokens,
            back: j.library_zone.back.clone(),
        });
    }
    // Planechase: los planos de todos en un mazo común y el primero, boca
    // arriba.
    if !planes.is_empty() {
        random.shuffle(&mut planes);
        if config.variants.planechase {
            let first = planes.remove(0);
            p.zones
                .insert(ZoneRef::common(SharedZone::ActivePlane), vec![first]);
        }
        p.zones.insert(ZoneRef::common(SharedZone::Planes), planes);
    }
    p.zones
        .entry(ZoneRef::common(SharedZone::Stack))
        .or_default();
    let first = match config.first {
        Some(j) if (j.0 as usize) < n => j,
        Some(_) => return Err(Rejection::NotFound),
        None => PlayerId(random.below(n as u64) as u8),
    };
    p.turn.active = first;
    p.turn.first = first;
    // La mano inicial de cada uno.
    let hand = usize::from(options.starting_hand);
    for i in 0..n {
        let me = PlayerId(i as u8);
        let lib = p.zones.entry(ZoneRef::from(me, Zone::Library)).or_default();
        let k = hand.min(lib.len());
        let drawn: Vec<CardId> = lib.drain(..k).collect();
        p.zones
            .entry(ZoneRef::from(me, Zone::Hand))
            .or_default()
            .extend(drawn);
    }
    Ok(p)
}
