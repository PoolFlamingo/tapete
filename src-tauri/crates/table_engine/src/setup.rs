//! **From the app's deck to the table.**
//!
//! The app builds the `TableDeck` (it knows how to paint the images: Phase B); the
//! engine only decides which section each card goes in (`table_sections`, by the written
//! list and the marks) and deals the game (`initialize`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tapete_core::decklist::{section_of, sections_of, Section};
use tapete_core::model::{counted, CardMarker, CardSource, Deck, DeckCard};
use ts_rs::TS;

use crate::error::Rejection;
use crate::format::{Format, Options, TeamMode, Variants, ARCHENEMY_LIFE};
use crate::ghosts;
use crate::ids::{CardId, PlayerId, TeamId};
use crate::list::GameList;
use crate::model::{
    Card, CardOrigin, Designations, Game, GhostLife, ImageRef, MulliganState, Player, SharedZone,
    Team, Turn, Zone, ZoneRef, MAX_GHOSTS,
};
use crate::random::Rng;
use crate::sparring::SparringState;

pub const MAX_PLAYERS: usize = 10;

/// In which part of the game a card starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TableSection {
    #[serde(alias = "mazo")]
    Deck,
    #[serde(alias = "comandante")]
    Commander,
    #[serde(alias = "companero")]
    Companion,
    /// Never made since 4.3 (there is no sideboard at the table): only read, in decks of
    /// games saved by earlier versions. 🛑 The engine still deals it to `Zone::Sideboard`
    /// (the fingerprint of a new game depends on it, `tests/fingerprints.rs`); the app
    /// removes it from every deck before it reaches a game (`table::session::playable`).
    #[serde(alias = "banquillo")]
    Sideboard,
    /// Tokens at hand to create them (they are not cards of the game).
    #[serde(alias = "ficha")]
    Token,
    #[serde(alias = "plano")]
    Plane,
    #[serde(alias = "plan")]
    Scheme,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableCard {
    #[serde(alias = "cartaDeck")]
    pub deck_card: String,
    #[serde(alias = "seccion")]
    pub section: TableSection,
    #[serde(alias = "origen")]
    pub origin: CardOrigin,
}

/// A deck ready for the table (with its images already prepared by the app).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableDeck {
    #[serde(alias = "nombre")]
    pub name: String,
    #[serde(alias = "cartas")]
    pub cards: Vec<TableCard>,
    #[serde(alias = "tapete")]
    pub playmat: Option<ImageRef>,
    #[serde(alias = "dorso")]
    pub back: ImageRef,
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

/// The section of each deck card at the table. Optional ones, the maybeboard and the
/// sideboard (marked or in the written list) are left out: what is played is the list and
/// nothing else (Pablo, 2026-12-09); of the variants, one (as in `counted`); blank slots,
/// out.
///
/// Tokens, emblems, dungeons and helper cards (`DeckCard::is_game_piece`) go separately, like
/// those marked as "copy": they come out with the card that creates them, they are not drawn and
/// do not even count towards the size.
pub fn table_sections<'a>(
    deck: &'a Deck,
    list: Option<&GameList>,
) -> Vec<(&'a DeckCard, TableSection)> {
    let sections = sections_of(&deck.decklist_text);
    let (valid, _) = counted(&deck.cards);
    let count: std::collections::BTreeSet<&str> = valid.iter().map(|c| c.id.as_str()).collect();
    // With a game list, only what was chosen (and what is not part of the main deck:
    // tokens, planes and schemes).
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
        let s = if c.is_game_piece()
            || list_section == Section::Tokens
            || c.mark == Some(CardMarker::Copies)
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
                // The companion keeps going separately, as without a list.
                if list_section == Section::Companion {
                    TableSection::Companion
                } else {
                    TableSection::Deck
                }
            } else {
                continue;
            }
        } else {
            match c.mark {
                Some(CardMarker::Optional | CardMarker::Sideboard) => continue,
                Some(CardMarker::Variant) if !count.contains(c.id.as_str()) => continue,
                _ => match list_section {
                    Section::Main | Section::Tokens => TableSection::Deck,
                    Section::Commander => TableSection::Commander,
                    Section::Companion => TableSection::Companion,
                    Section::Sideboard | Section::Maybeboard => continue,
                },
            }
        };
        out.push((c, s));
    }
    out
}

/// The copies of a deck that can be chosen for a game list: all except blank slots,
/// tokens, planes and schemes (those go into the game on their own), marked or not.
pub fn list_candidates(deck: &Deck) -> Vec<&DeckCard> {
    let sections = sections_of(&deck.decklist_text);
    deck.cards
        .iter()
        .filter(|c| !matches!(c.source, CardSource::Blank))
        .filter(|c| {
            !c.is_game_piece()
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

/// A player who sits down at the table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPlayer {
    #[serde(alias = "nombre")]
    pub name: String,
    pub color: String,
    #[serde(alias = "equipo")]
    pub team: Option<TeamId>,
    /// The player's whole deck: every zone starts from it.
    #[serde(alias = "mazo")]
    pub player_deck: TableDeck,
}

/// Everything needed to start a game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(alias = "formato")]
    pub format: Format,
    #[serde(alias = "variantes")]
    pub variants: Variants,
    #[serde(alias = "opciones")]
    pub options: Options,
    #[serde(alias = "jugadores")]
    pub players: Vec<NewPlayer>,
    #[serde(alias = "equipos")]
    pub teams: Vec<Team>,
    /// Who starts; `None` = at random.
    #[serde(alias = "primero")]
    pub first: Option<PlayerId>,
    /// The extra imagined opponents in solo play (catalogue v6), apart from the first one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "fantasmasExtra")]
    pub extra_ghosts: Option<u8>,
}

/// Deals the game: ids, commanders to the command zone, planes into the
/// shared deck and schemes into their player's, shuffled libraries and everyone's
/// opening hand (all are left "deciding" the mulligan).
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
        // By pairs of seats, with shared life.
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
    let mut variants = config.variants.clone();
    // The ghosts only fight in solo play, and with the account of the combat assistance.
    variants.ghosts = variants.ghosts.filter(|_| n == 1);
    variants.combat |= variants.ghosts.is_some();
    let mut p = Game {
        id,
        format: config.format,
        variants,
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
            paused_at: None,
            paused_ms: 0,
            step: None,
            controller: None,
            next_controllers: Vec::new(),
            ghosts: None,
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
            board: None,
        }),
        extra_ghosts: if n == 1 {
            let count = usize::from(config.extra_ghosts.unwrap_or(0));
            vec![
                GhostLife {
                    life: options.starting_life,
                    commander_damage: BTreeMap::new(),
                    visible: true,
                    poison: 0,
                    board: None,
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
        combat_deaths: Vec::new(),
        linked: Vec::new(),
        holds: Vec::new(),
        pairs: Vec::new(),
        faced: Vec::new(),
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
        for c in &j.player_deck.cards {
            if c.section == TableSection::Token {
                // Identical copies come out once; variants (another image with the same name) each
                // come out.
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
                TableSection::Scheme => Zone::Schemes,
                TableSection::Plane => {
                    p.cards.insert(cid, card);
                    planes.push(cid);
                    continue;
                }
                TableSection::Sideboard => Zone::Sideboard,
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
            playmat: j.player_deck.playmat.clone(),
            mulligans: 0,
            eliminated: None,
            hand_revealed: false,
            top_revealed: false,
            signal: None,
            tokens,
            back: j.player_deck.back.clone(),
            combat_effects: Default::default(),
        });
    }
    // Planechase: everyone's planes in a shared deck and the first one, face up.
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
    // Everyone's opening hand.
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
    // After every other draw, so that the same seed deals the same game with them or without.
    if p.variants.ghosts.is_some() {
        let seed = random.next_u64() as u32;
        for (i, g) in p.ghost.iter_mut().chain(&mut p.extra_ghosts).enumerate() {
            let seat = PlayerId(ghosts::FIRST_GHOST_SEAT + i as u8);
            let own = if i == 0 {
                seed
            } else {
                ghosts::seed_for(seed, seat)
            };
            g.board = Some(ghosts::GhostBoard::new_seat(seat, own));
        }
    }
    Ok(p)
}
