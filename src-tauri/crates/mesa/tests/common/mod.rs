//! Lo que comparten los tests del motor: decks y partidas de ejemplo.
#![allow(dead_code)]

use mesa::action::Intent;
use mesa::format::{Format, Options, Variants};
use mesa::model::{CardInfo, CardOrigin, Game, ImageRef};
use mesa::setup::{initialize, Config, NewPlayer, TableCard, TableDeck, TableSection};
use mesa::{Action, Log, PlayerId, Rng};

pub fn origin(nombre: &str, tipo: &str, cmc: u16) -> CardOrigin {
    let t = tipo.to_lowercase();
    CardOrigin {
        deck_card: format!("deck-{nombre}"),
        name: nombre.into(),
        faces: vec![ImageRef::Custom {
            sha256: format!("{nombre:0>64}"),
            width: 745,
            height: 1040,
        }],
        back: ImageRef::Generic,
        scryfall_id: Some(format!("sf-{nombre}")),
        info: CardInfo {
            kind: Some(tipo.into()),
            cmc_tenths: Some(cmc * 10),
            is_land: t.contains("land"),
            is_creature: t.contains("creature"),
            is_legendary: t.contains("legendary"),
            power: t.contains("creature").then(|| "2".into()),
            toughness: t.contains("creature").then(|| "2".into()),
            loyalty: t.contains("planeswalker").then(|| "3".into()),
            ..CardInfo::default()
        },
    }
}

fn card(nombre: &str, tipo: &str, cmc: u16, seccion: TableSection) -> TableCard {
    TableCard {
        deck_card: format!("deck-{nombre}"),
        section: seccion,
        origin: origin(nombre, tipo, cmc),
    }
}

/// Un deck de 40 cartas: 16 tierras, 14 criaturas, 6 instantáneos, 2
/// artefactos, 1 planeswalker, 1 saga; un comandante y una ficha.
pub fn deck(nombre: &str) -> TableDeck {
    let mut cartas = Vec::new();
    for i in 0..16 {
        cartas.push(card(
            &format!("Forest {i}"),
            "Basic Land — Forest",
            0,
            TableSection::Deck,
        ));
    }
    for i in 0..14 {
        cartas.push(card(
            &format!("Bear {i}"),
            "Creature — Bear",
            2,
            TableSection::Deck,
        ));
    }
    for i in 0..6 {
        cartas.push(card(
            &format!("Shock {i}"),
            "Instant",
            1,
            TableSection::Deck,
        ));
    }
    for i in 0..2 {
        cartas.push(card(
            &format!("Ring {i}"),
            "Artifact",
            1,
            TableSection::Deck,
        ));
    }
    cartas.push(card(
        "Garruk",
        "Legendary Planeswalker — Garruk",
        4,
        TableSection::Deck,
    ));
    cartas.push(card("Saga", "Enchantment — Saga", 3, TableSection::Deck));
    cartas.push(card(
        "Yusri",
        "Legendary Creature — Efreet",
        3,
        TableSection::Commander,
    ));
    cartas.push(card("Pyroblast", "Instant", 1, TableSection::Sideboard));
    cartas.push(card(
        "Treasure",
        "Token Artifact — Treasure",
        0,
        TableSection::Token,
    ));
    TableDeck {
        name: nombre.into(),
        cards: cartas,
        playmat: None,
        back: ImageRef::Generic,
    }
}

pub fn config(jugadores: usize) -> Config {
    let variantes = Variants::default();
    Config {
        extra_ghosts: None,
        format: Format::Commander,
        options: Options::factory_default(Format::Commander, &variantes, jugadores),
        variants: variantes,
        players: (0..jugadores)
            .map(|i| NewPlayer {
                name: format!("J{i}"),
                color: "#e11d48".into(),
                team: None,
                library_zone: deck(&format!("D{i}")),
            })
            .collect(),
        teams: Vec::new(),
        first: Some(PlayerId(0)),
    }
}

pub fn game(jugadores: usize) -> Game {
    initialize("p".into(), config(jugadores), 1234, 1_000).unwrap()
}

/// Una partida ya empezada (todos se quedan con su mano).
pub fn started(jugadores: usize, modo: mesa::UndoMode) -> (Log, Rng) {
    let mut r = Log::new_card(game(jugadores), modo);
    let mut azar = Rng::new(99);
    for j in 0..jugadores {
        r.process(
            &Intent {
                actor: PlayerId(j as u8),
                action: Action::KeepHand { to_bottom: vec![] },
            },
            &mut azar,
            2_000,
        )
        .unwrap();
    }
    (r, azar)
}

use mesa::action::{
    Destination, DestinationZone, DigMode, DigRest, DiscardMode, ExileMode, Filter, Position, Side,
    TokenSource,
};
use mesa::model::{ArrowKind, Endpoint, Pos, SharedZone, Zone, ZoneRef};
use mesa::CardId;

fn one_of<T: Clone>(azar: &mut Rng, v: &[T]) -> Option<T> {
    if v.is_empty() {
        None
    } else {
        v.get(azar.below(v.len() as u64) as usize).cloned()
    }
}

fn random_card(p: &Game, azar: &mut Rng) -> CardId {
    // A veces una que no existe.
    if azar.below(20) == 0 {
        return CardId(99_999);
    }
    let ids: Vec<CardId> = p.cards.keys().copied().collect();
    one_of(azar, &ids).unwrap_or(CardId(1))
}

fn of_zone(p: &Game, azar: &mut Rng, z: ZoneRef) -> CardId {
    let v = p.zone(&z).to_vec();
    one_of(azar, &v).unwrap_or(CardId(99_998))
}

fn random_zone(azar: &mut Rng) -> DestinationZone {
    let zs = [
        DestinationZone::Owned(Zone::Library),
        DestinationZone::Owned(Zone::Hand),
        DestinationZone::Owned(Zone::Battlefield),
        DestinationZone::Owned(Zone::Battlefield),
        DestinationZone::Owned(Zone::Graveyard),
        DestinationZone::Owned(Zone::Exile),
        DestinationZone::Owned(Zone::Command),
        DestinationZone::Common(SharedZone::Stack),
    ];
    one_of(azar, &zs).unwrap_or(DestinationZone::Owned(Zone::Battlefield))
}

fn random_position(azar: &mut Rng) -> Position {
    match azar.below(7) {
        0 => Position::Top,
        1 => Position::Bottom,
        2 => Position::Index(azar.below(5) as u32),
        3 => Position::XFromTop(azar.below(4) as u32 + 1),
        4 => Position::Random,
        5 => Position::ShuffleIn,
        _ => Position::OnBattlefield(Pos::is_new(
            azar.below(10_001) as u16,
            azar.below(10_001) as u16,
        )),
    }
}

/// Una intención al azar (válida o no) para `n` jugadores.
pub fn random_intent(p: &Game, azar: &mut Rng, n: usize) -> Intent {
    // Casi siempre el activo, para que haya partida.
    let actor = if azar.below(3) == 0 {
        PlayerId(azar.below(n as u64) as u8)
    } else {
        p.turn.active
    };
    let campo = ZoneRef::from(actor, Zone::Battlefield);
    let mano = ZoneRef::from(actor, Zone::Hand);
    let lib = ZoneRef::from(actor, Zone::Library);
    let accion = match azar.below(52) {
        0..=3 => Action::Move {
            cards: vec![if azar.coin() {
                of_zone(p, azar, mano)
            } else {
                random_card(p, azar)
            }],
            to: Destination {
                zone: random_zone(azar),
                player: None,
                position: random_position(azar),
            },
            how: None,
        },
        4 => Action::Tap {
            cards: vec![of_zone(p, azar, campo)],
            tapped: azar.coin(),
        },
        5 => Action::FaceDown {
            cards: vec![of_zone(p, azar, campo)],
            value: azar.coin(),
        },
        6 => Action::SwitchFace {
            card: of_zone(p, azar, campo),
        },
        7 => Action::Counter {
            cards: vec![of_zone(p, azar, campo)],
            kind: "+1/+1".into(),
            delta: azar.below(5) as i32 - 2,
        },
        8 => Action::Draw {
            n: azar.below(4) as u32,
        },
        9 => Action::Mill {
            n: azar.below(3) as u32 + 1,
        },
        10 => Action::Look {
            from: actor,
            n: 3,
            from_side: if azar.coin() { Side::Top } else { Side::Bottom },
        },
        11 => {
            let v: Vec<CardId> = p.zone(&lib).iter().take(3).copied().collect();
            let (a, b) = v.split_at(v.len().min(azar.below(4) as usize));
            Action::Reorder {
                from: actor,
                top: b.to_vec(),
                bottom: Vec::new(),
                graveyard: a.to_vec(),
                exile: Vec::new(),
            }
        }
        12 => Action::Shuffle,
        13..=15 => Action::PassTurn,
        16 => Action::Life {
            player: PlayerId(azar.below(n as u64) as u8),
            delta: azar.below(11) as i32 - 5,
        },
        17 => Action::CreateToken {
            from: if azar.coin() {
                TokenSource::FromDeck { index: 0 }
            } else {
                TokenSource::Free {
                    name: "Soldier".into(),
                    power: Some("1".into()),
                    toughness: Some("1".into()),
                    colors: vec!['W'],
                }
            },
            amount: azar.below(3) as u32 + 1,
            pile: azar.coin(),
            pos: None,
        },
        18 => Action::Dig {
            mode: if azar.coin() {
                DigMode::UntilMatch
            } else {
                DigMode::RevealN(3)
            },
            filter: Filter {
                non_land: true,
                ..Filter::default()
            },
            stop_after: 1,
        },
        19 => {
            let reveladas: Vec<CardId> = p
                .zone(&lib)
                .iter()
                .copied()
                .filter(|id| p.cards[id].view_for == mesa::model::Visibility::Everyone)
                .collect();
            let (a, b) = reveladas.split_at(reveladas.len().min(1));
            Action::ResolveDig {
                chosen: a
                    .iter()
                    .map(|c| {
                        (
                            *c,
                            Destination {
                                zone: DestinationZone::Owned(Zone::Hand),
                                player: None,
                                position: Position::Top,
                            },
                        )
                    })
                    .collect(),
                rest: b.to_vec(),
                to: if azar.coin() {
                    DigRest::BottomRandom
                } else {
                    DigRest::Graveyard
                },
            }
        }
        20 => Action::Search { from: actor },
        21 => Action::StopLooking { from: actor },
        22 => Action::RevealTop { n: 2 },
        23 => Action::Discard {
            mode: DiscardMode::Random(1),
        },
        24 => Action::Pile {
            cards: vec![of_zone(p, azar, campo), of_zone(p, azar, campo)],
        },
        25 => Action::Detach {
            pile: of_zone(p, azar, campo),
        },
        26 => Action::Attach {
            card: of_zone(p, azar, campo),
            to: Some(of_zone(p, azar, campo)),
        },
        27 => Action::GiveControl {
            cards: vec![of_zone(p, azar, campo)],
            to: PlayerId(azar.below(n as u64) as u8),
        },
        28 => Action::Arrow {
            from: Endpoint::Card(of_zone(p, azar, campo)),
            to: Endpoint::Player(PlayerId(azar.below(n as u64) as u8)),
            kind: ArrowKind::Attack,
        },
        29 => Action::RollDice {
            dice: vec![(20, 2), (6, 1)],
        },
        30 => Action::Coin {
            count: 2,
            until_lost: azar.coin(),
            thumbs: azar.below(2) as u8,
        },
        31 => Action::Resolve {
            card: of_zone(p, azar, ZoneRef::common(SharedZone::Stack)),
            how: mesa::action::ResolveMode::Auto,
        },
        32 => Action::StackAfter {
            card: of_zone(p, azar, mano),
        },
        33 => Action::PlayFaceDown {
            card: of_zone(p, azar, mano),
            pos: None,
        },
        34 => Action::ExileFromTop {
            n: 1,
            mode: match azar.below(3) {
                0 => ExileMode::Normal,
                1 => ExileMode::FaceDown,
                _ => ExileMode::Hidden,
            },
        },
        35 => Action::Manifest { n: 1 },
        36 => Action::RevealHand { value: azar.coin() },
        37 => Action::PlayWithTopRevealed { value: azar.coin() },
        38 => Action::Arrange,
        39 => Action::UntapAll,
        40 => Action::Drain { n: 1 },
        41 => Action::Wheel { draw: Some(3) },
        42 => Action::RandomFrom {
            zone: Zone::Graveyard,
            filter: Filter::default(),
            to: Zone::Hand,
        },
        43 => Action::ShuffleAllIn {
            zone: Zone::Graveyard,
        },
        44 => Action::AbilityOnStack {
            card: of_zone(p, azar, campo),
            text: "Draw a card".into(),
        },
        47 => Action::PerPlayer {
            player: PlayerId(azar.below(n as u64) as u8),
            action: Box::new(Action::Mill { n: 1 }),
        },
        49 => Action::HideTop { n: 1 },
        50 => Action::ShowEveryone {
            cards: vec![of_zone(p, azar, mano)],
        },
        51 => Action::StopShowing {
            cards: vec![of_zone(p, azar, mano)],
        },
        48 => Action::LookAtHand {
            from: PlayerId(azar.below(n as u64) as u8),
            value: azar.coin(),
        },
        46 => Action::TakeControl {
            cards: vec![random_card(p, azar)],
            until_end_of_turn: azar.coin(),
        },
        _ => Action::TokenCopy {
            cards: vec![of_zone(p, azar, campo)],
        },
    };
    Intent {
        actor,
        action: accion,
    }
}

use mesa::view::TableView;
use mesa::visibility::Viewer;

/// La regla de los equipos escrita otra vez a mano: compañeros (mismo equipo
/// y distinto jugador) y la mano no se ha hecho privada.
fn are_teammates_with_open_hands(p: &Game, yo: Option<PlayerId>, dueno: PlayerId) -> bool {
    let Some(yo) = yo else { return false };
    if yo == dueno || p.variants.private_hands_in_team {
        return false;
    }
    let (a, b) = (p.player(yo).unwrap().team, p.player(dueno).unwrap().team);
    a.is_some() && a == b
}

/// Comprueba, con las reglas escritas otra vez a mano, que la vista no
/// enseña nada que el mirador no deba ver.
pub fn no_leaks(p: &Game, v: &TableView, m: Viewer) {
    let yo = m.player();
    // Las notas privadas son de su autor y de nadie más (tampoco de «todo a la vista»).
    for n in &v.general.notes {
        assert!(
            !n.private || Some(n.author) == yo,
            "nota privada de {:?} para {:?}",
            n.author,
            m
        );
    }
    for z in &v.zones {
        let publica = z.zone.is_public();
        let mia = match z.zone {
            ZoneRef::Owned {
                player: jugador,
                zone: zona,
            } => {
                (zona == Zone::Hand || zona == Zone::Sideboard)
                    && (Some(jugador) == yo
                        || (zona == Zone::Hand
                            && (p.player(jugador).unwrap().hand_revealed
                                || are_teammates_with_open_hands(p, yo, jugador))))
            }
            _ => false,
        };
        if !publica && !mia {
            assert!(z.cards.is_none(), "zona oculta con ids: {:?}", z.zone);
        }
        assert_eq!(z.count as usize, p.zone(&z.zone).len());
    }
    for c in &v.cards {
        let real = &p.cards[&c.id];
        let (zona, i) = p.location(c.id).unwrap();
        if c.origin.is_none() {
            continue;
        }
        let ensenada = real.view_for.includes(yo, real.owner);
        let ok = match zona {
            z if z.is_public() => !real.face_down || ensenada,
            ZoneRef::Owned {
                player: jugador,
                zone: Zone::Hand,
            } => {
                ensenada
                    || Some(jugador) == yo
                    || p.player(jugador).unwrap().hand_revealed
                    || are_teammates_with_open_hands(p, yo, jugador)
            }
            ZoneRef::Owned {
                player: jugador,
                zone: Zone::Sideboard,
            } => ensenada || Some(jugador) == yo,
            ZoneRef::Owned {
                player: jugador,
                zone: Zone::Library,
            } => ensenada || (i == 0 && p.player(jugador).unwrap().top_revealed),
            _ => ensenada,
        };
        assert!(ok, "fuga: {:?} en {:?} para {:?}", c.id, zona, m);
    }
}
