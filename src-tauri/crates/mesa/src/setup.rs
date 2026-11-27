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
    let tipo_ficha = c.meta.type_line.as_deref().is_some_and(|t| {
        let t = t.to_lowercase();
        t.starts_with("token")
            || t.contains(" token")
            || t.starts_with("emblem")
            || t.starts_with("dungeon")
    });
    let disenada = c.design.as_ref().is_some_and(|d| d.card.es_ficha());
    match &c.source {
        CardSource::Token { .. } => true,
        CardSource::Custom {
            external: externa, ..
        } => externa.is_some() || tipo_ficha || disenada,
        _ => tipo_ficha || disenada,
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
    lista: Option<&GameList>,
) -> Vec<(&'a DeckCard, TableSection)> {
    let secciones = sections_of(&deck.decklist_text);
    let (validas, _) = counted(&deck.cards);
    let cuenta: std::collections::BTreeSet<&str> = validas.iter().map(|c| c.id.as_str()).collect();
    // Con una lista para jugar, solo lo elegido (y lo que no es del mazo:
    // fichas, planos, planes y el banquillo marcado).
    let elegidas = lista.map(|l| {
        let comandantes: std::collections::BTreeSet<&str> =
            l.commanders.iter().map(String::as_str).collect();
        let cartas: std::collections::BTreeSet<&str> = l.cards.iter().map(String::as_str).collect();
        (comandantes, cartas)
    });
    let mut out = Vec::new();
    for c in &deck.cards {
        if matches!(c.source, CardSource::Blank) {
            continue;
        }
        let layouts = layout_of(c);
        let seccion_lista = section_of(&secciones, &c.meta.name);
        let s = if is_token(c)
            || seccion_lista == Section::Tokens
            || c.mark == Some(CardMarker::Copies)
        {
            TableSection::Token
        } else if layouts.iter().any(|l| l == "planar" || l == "phenomenon") {
            TableSection::Plane
        } else if layouts.iter().any(|l| l == "scheme") {
            TableSection::Scheme
        } else if let Some((comandantes, cartas)) = &elegidas {
            if comandantes.contains(c.id.as_str()) {
                TableSection::Commander
            } else if cartas.contains(c.id.as_str()) {
                // El compañero sigue yendo aparte, como sin lista.
                if seccion_lista == Section::Companion {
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
                Some(CardMarker::Variant) if !cuenta.contains(c.id.as_str()) => continue,
                _ => match seccion_lista {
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
    let secciones = sections_of(&deck.decklist_text);
    deck.cards
        .iter()
        .filter(|c| !matches!(c.source, CardSource::Blank))
        .filter(|c| {
            !is_token(c)
                && section_of(&secciones, &c.meta.name) != Section::Tokens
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
pub fn initialize(
    id: String,
    config: Config,
    semilla: u64,
    ahora_ms: u64,
) -> Result<Game, Rejection> {
    let n = config.players.len();
    if n == 0 || n > MAX_PLAYERS {
        return Err(Rejection::Limit);
    }
    let mut azar = Rng::new(semilla);
    let opciones = config.options.clone();
    let mut equipos = config.teams.clone();
    let mut equipo_de: Vec<Option<TeamId>> = config.players.iter().map(|j| j.team).collect();
    if config.variants.teams == TeamMode::TwoHeadedGiant && equipos.is_empty() {
        // Por parejas de asientos, con la vida compartida.
        for k in 0..n.div_ceil(2) {
            let e = TeamId(k as u8);
            equipos.push(Team {
                id: e,
                name: String::new(),
                color: String::new(),
                shared_life: Some(opciones.starting_life),
            });
            for (i, slot) in equipo_de.iter_mut().enumerate() {
                if i / 2 == k {
                    *slot = Some(e);
                }
            }
        }
    }
    for e in equipo_de.iter().flatten() {
        if !equipos.iter().any(|x| x.id == *e) {
            return Err(Rejection::NotFound);
        }
    }
    let mut p = Game {
        id,
        format: config.format,
        variants: config.variants.clone(),
        options: opciones.clone(),
        players: Vec::new(),
        teams: equipos,
        cards: BTreeMap::new(),
        zones: BTreeMap::new(),
        turn: Turn {
            number: 0,
            round: 0,
            active: PlayerId(0),
            first: PlayerId(0),
            since_ms: ahora_ms,
            extra: Vec::new(),
            planar_rolls: 0,
        },
        arrows: Vec::new(),
        markers: Vec::new(),
        notes: Vec::new(),
        designations: Designations::default(),
        paused: false,
        ghost: (n == 1).then(|| GhostLife {
            life: opciones.starting_life,
            commander_damage: BTreeMap::new(),
            visible: true,
            poison: 0,
        }),
        extra_ghosts: if n == 1 {
            let cuantos = usize::from(config.extra_ghosts.unwrap_or(0));
            vec![
                GhostLife {
                    life: opciones.starting_life,
                    commander_damage: BTreeMap::new(),
                    visible: true,
                    poison: 0,
                };
                cuantos.min(MAX_GHOSTS - 1)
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
    let mut planos: Vec<CardId> = Vec::new();
    for (i, j) in config.players.iter().enumerate() {
        let yo = PlayerId(i as u8);
        let vida = if config.variants.archenemy == Some(yo) {
            ARCHENEMY_LIFE
        } else {
            opciones.starting_life
        };
        for z in [
            Zone::Library,
            Zone::Hand,
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Exile,
            Zone::Command,
        ] {
            p.zones.insert(ZoneRef::from(yo, z), Vec::new());
        }
        let mut fichas: Vec<CardOrigin> = Vec::new();
        for c in &j.library_zone.cards {
            if c.section == TableSection::Token {
                // Las copias iguales salen una vez; las variantes (otra
                // imagen con el mismo nombre) salen cada una.
                let igual = |f: &CardOrigin| {
                    f.name == c.origin.name && f.faces == c.origin.faces && f.back == c.origin.back
                };
                if !fichas.iter().any(igual) {
                    fichas.push(c.origin.clone());
                }
                continue;
            }
            let cid = CardId(p.next_id);
            p.next_id += 1;
            let mut carta = Card::is_new(cid, yo, c.origin.clone());
            let zona = match c.section {
                TableSection::Deck => Zone::Library,
                TableSection::Commander => {
                    carta.origin.info.is_commander = true;
                    Zone::Command
                }
                TableSection::Companion => Zone::Command,
                TableSection::Sideboard => Zone::Sideboard,
                TableSection::Scheme => Zone::Schemes,
                TableSection::Plane => {
                    p.cards.insert(cid, carta);
                    planos.push(cid);
                    continue;
                }
                TableSection::Token => continue,
            };
            p.cards.insert(cid, carta);
            p.zones
                .entry(ZoneRef::from(yo, zona))
                .or_default()
                .push(cid);
        }
        if let Some(lib) = p.zones.get_mut(&ZoneRef::from(yo, Zone::Library)) {
            azar.shuffle(lib);
        }
        if let Some(planes) = p.zones.get_mut(&ZoneRef::from(yo, Zone::Schemes)) {
            azar.shuffle(planes);
        }
        p.players.push(Player {
            id: yo,
            name: j.name.clone(),
            color: j.color.clone(),
            team: equipo_de.get(i).copied().flatten(),
            life: vida,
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
            tokens: fichas,
            back: j.library_zone.back.clone(),
        });
    }
    // Planechase: los planos de todos en un mazo común y el primero, boca
    // arriba.
    if !planos.is_empty() {
        azar.shuffle(&mut planos);
        if config.variants.planechase {
            let primero = planos.remove(0);
            p.zones
                .insert(ZoneRef::common(SharedZone::ActivePlane), vec![primero]);
        }
        p.zones.insert(ZoneRef::common(SharedZone::Planes), planos);
    }
    p.zones
        .entry(ZoneRef::common(SharedZone::Stack))
        .or_default();
    let primero = match config.first {
        Some(j) if (j.0 as usize) < n => j,
        Some(_) => return Err(Rejection::NotFound),
        None => PlayerId(azar.below(n as u64) as u8),
    };
    p.turn.active = primero;
    p.turn.first = primero;
    // La mano inicial de cada uno.
    let mano = usize::from(opciones.starting_hand);
    for i in 0..n {
        let yo = PlayerId(i as u8);
        let lib = p.zones.entry(ZoneRef::from(yo, Zone::Library)).or_default();
        let k = mano.min(lib.len());
        let robadas: Vec<CardId> = lib.drain(..k).collect();
        p.zones
            .entry(ZoneRef::from(yo, Zone::Hand))
            .or_default()
            .extend(robadas);
    }
    Ok(p)
}
