//! What the engine tests share: sample decks and games.
#![allow(dead_code)]

use table_engine::action::Intent;
use table_engine::format::{Format, Options, Variants};
use table_engine::model::{CardInfo, CardOrigin, Game, ImageRef};
use table_engine::setup::{initialize, Config, NewPlayer, TableCard, TableDeck, TableSection};
use table_engine::{Action, Log, PlayerId, Rng};

pub fn origin(name: &str, kind: &str, cmc: u16) -> CardOrigin {
    let t = kind.to_lowercase();
    CardOrigin {
        deck_card: format!("deck-{name}"),
        name: name.into(),
        faces: vec![ImageRef::Custom {
            sha256: format!("{name:0>64}"),
            width: 745,
            height: 1040,
        }],
        back: ImageRef::Generic,
        scryfall_id: Some(format!("sf-{name}")),
        info: CardInfo {
            kind: Some(kind.into()),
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

fn card(name: &str, kind: &str, cmc: u16, section: TableSection) -> TableCard {
    TableCard {
        deck_card: format!("deck-{name}"),
        section,
        origin: origin(name, kind, cmc),
    }
}

/// A 40-card deck: 16 lands, 14 creatures, 6 instants, 2 artifacts, 1 planeswalker,
/// 1 saga; a commander and a token.
pub fn deck(name: &str) -> TableDeck {
    let mut cards = Vec::new();
    for i in 0..16 {
        cards.push(card(
            &format!("Forest {i}"),
            "Basic Land — Forest",
            0,
            TableSection::Deck,
        ));
    }
    for i in 0..14 {
        cards.push(card(
            &format!("Bear {i}"),
            "Creature — Bear",
            2,
            TableSection::Deck,
        ));
    }
    for i in 0..6 {
        cards.push(card(
            &format!("Shock {i}"),
            "Instant",
            1,
            TableSection::Deck,
        ));
    }
    for i in 0..2 {
        cards.push(card(
            &format!("Ring {i}"),
            "Artifact",
            1,
            TableSection::Deck,
        ));
    }
    cards.push(card(
        "Garruk",
        "Legendary Planeswalker — Garruk",
        4,
        TableSection::Deck,
    ));
    cards.push(card("Saga", "Enchantment — Saga", 3, TableSection::Deck));
    cards.push(card(
        "Yusri",
        "Legendary Creature — Efreet",
        3,
        TableSection::Commander,
    ));
    cards.push(card("Pyroblast", "Instant", 1, TableSection::Sideboard));
    cards.push(card(
        "Treasure",
        "Token Artifact — Treasure",
        0,
        TableSection::Token,
    ));
    TableDeck {
        name: name.into(),
        cards,
        playmat: None,
        back: ImageRef::Generic,
    }
}

pub fn config(players: usize) -> Config {
    let variants = Variants::default();
    Config {
        extra_ghosts: None,
        format: Format::Commander,
        options: Options::factory_default(Format::Commander, &variants, players),
        variants,
        players: (0..players)
            .map(|i| NewPlayer {
                name: format!("J{i}"),
                color: "#e11d48".into(),
                team: None,
                player_deck: deck(&format!("D{i}")),
            })
            .collect(),
        teams: Vec::new(),
        first: Some(PlayerId(0)),
    }
}

pub fn game(players: usize) -> Game {
    initialize("p".into(), config(players), 1234, 1_000).unwrap()
}

/// A game already started (everyone keeps their hand).
pub fn started(players: usize, mode: table_engine::UndoMode) -> (Log, Rng) {
    started_with(game(players), players, mode)
}

/// The same with the table's optional phases chosen when it was created.
pub fn started_with_steps(players: usize, mode: table_engine::UndoMode) -> (Log, Rng) {
    let mut c = config(players);
    c.variants.steps = true;
    started_with(
        initialize("p".into(), c, 1234, 1_000).unwrap(),
        players,
        mode,
    )
}

/// The same with the combat assistance chosen when it was created (catalogue 12).
/// `protected`: the others' battlefields closed (online).
pub fn started_with_combat(
    players: usize,
    protected: bool,
    mode: table_engine::UndoMode,
) -> (Log, Rng) {
    let mut c = config(players);
    c.variants.combat = true;
    c.options.others_battlefield_protected = protected;
    started_with(
        initialize("p".into(), c, 1234, 1_000).unwrap(),
        players,
        mode,
    )
}

/// A solo game where the ghosts fight, with that many more than the first one.
pub fn started_with_ghosts(extra: u8) -> (Log, Rng) {
    let mut c = config(1);
    c.extra_ghosts = Some(extra);
    c.variants.ghosts = Some(table_engine::ghosts::GhostRules::default());
    started_with(
        initialize("p".into(), c, 1234, 1_000).unwrap(),
        1,
        table_engine::UndoMode::Unlimited,
    )
}

/// A game where everyone plays two commanders (Yusri and Sam), except the last player, who has
/// one; `shared_tax`: the variant of the same name.
pub fn started_with_two_commanders(players: usize, shared_tax: bool) -> (Log, Rng) {
    let mut c = config(players);
    c.variants.shared_tax = shared_tax;
    for j in c.players.iter_mut().take(players - 1) {
        j.player_deck.cards.push(card(
            "Sam",
            "Legendary Creature — Halfling Peasant",
            2,
            TableSection::Commander,
        ));
    }
    started_with(
        initialize("p".into(), c, 1234, 1_000).unwrap(),
        players,
        table_engine::UndoMode::Unlimited,
    )
}

/// The same with lands that make mana (`CardInfo::mana`): the even ones green and the odd
/// ones red, for piling them by colour. `protected`: the others' battlefields closed (online).
pub fn started_with_mana(
    players: usize,
    protected: bool,
    mode: table_engine::UndoMode,
) -> (Log, Rng) {
    let mut c = config(players);
    c.options.others_battlefield_protected = protected;
    for j in &mut c.players {
        let lands = j
            .player_deck
            .cards
            .iter_mut()
            .filter(|c| c.origin.info.is_land);
        for (i, card) in lands.enumerate() {
            card.origin.info.mana = vec![if i % 2 == 0 { 'G' } else { 'R' }];
        }
    }
    started_with(
        initialize("p".into(), c, 1234, 1_000).unwrap(),
        players,
        mode,
    )
}

pub fn started_with(game: Game, players: usize, mode: table_engine::UndoMode) -> (Log, Rng) {
    let mut r = Log::new_card(game, mode);
    let mut random = Rng::new(99);
    for j in 0..players {
        r.process(
            &Intent {
                actor: PlayerId(j as u8),
                action: Action::KeepHand { to_bottom: vec![] },
            },
            &mut random,
            2_000,
        )
        .unwrap();
    }
    (r, random)
}

use table_engine::action::{
    Destination, DestinationZone, DigMode, DigRest, DiscardMode, ExileMode, Filter, Position, Side,
    TokenSource,
};
use table_engine::model::{ArrowKind, Endpoint, Pos, SharedZone, Zone, ZoneRef};
use table_engine::CardId;

fn one_of<T: Clone>(random: &mut Rng, v: &[T]) -> Option<T> {
    if v.is_empty() {
        None
    } else {
        v.get(random.below(v.len() as u64) as usize).cloned()
    }
}

fn random_card(p: &Game, random: &mut Rng) -> CardId {
    // Sometimes one that does not exist.
    if random.below(20) == 0 {
        return CardId(99_999);
    }
    let ids: Vec<CardId> = p.cards.keys().copied().collect();
    one_of(random, &ids).unwrap_or(CardId(1))
}

fn of_zone(p: &Game, random: &mut Rng, z: ZoneRef) -> CardId {
    let v = p.zone(&z).to_vec();
    one_of(random, &v).unwrap_or(CardId(99_998))
}

fn random_zone(random: &mut Rng) -> DestinationZone {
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
    one_of(random, &zs).unwrap_or(DestinationZone::Owned(Zone::Battlefield))
}

fn random_position(random: &mut Rng) -> Position {
    match random.below(7) {
        0 => Position::Top,
        1 => Position::Bottom,
        2 => Position::Index(random.below(5) as u32),
        3 => Position::XFromTop(random.below(4) as u32 + 1),
        4 => Position::Random,
        5 => Position::ShuffleIn,
        _ => Position::OnBattlefield(Pos::is_new(
            random.below(10_001) as u16,
            random.below(10_001) as u16,
        )),
    }
}

/// A random intent (valid or not) for `n` players.
pub fn random_intent(p: &Game, random: &mut Rng, n: usize) -> Intent {
    // Almost always the active one, so that there is a game.
    let actor = if random.below(3) == 0 {
        PlayerId(random.below(n as u64) as u8)
    } else {
        p.turn.active
    };
    let battlefield = ZoneRef::from(actor, Zone::Battlefield);
    let hand = ZoneRef::from(actor, Zone::Hand);
    let lib = ZoneRef::from(actor, Zone::Library);
    let action = match random.below(81) {
        0..=3 => Action::Move {
            cards: vec![if random.coin() {
                of_zone(p, random, hand)
            } else {
                random_card(p, random)
            }],
            to: Destination {
                zone: random_zone(random),
                player: None,
                position: random_position(random),
            },
            how: None,
        },
        4 => Action::Tap {
            cards: vec![of_zone(p, random, battlefield)],
            tapped: random.coin(),
        },
        5 => Action::FaceDown {
            cards: vec![of_zone(p, random, battlefield)],
            value: random.coin(),
        },
        6 => Action::SwitchFace {
            card: of_zone(p, random, battlefield),
        },
        7 => Action::Counter {
            cards: vec![of_zone(p, random, battlefield)],
            kind: "+1/+1".into(),
            delta: random.below(5) as i32 - 2,
        },
        8 => Action::Draw {
            n: random.below(4) as u32,
        },
        9 => Action::Mill {
            n: random.below(3) as u32 + 1,
        },
        10 => Action::Look {
            from: actor,
            n: 3,
            from_side: if random.coin() {
                Side::Top
            } else {
                Side::Bottom
            },
        },
        11 => {
            let v: Vec<CardId> = p.zone(&lib).iter().take(3).copied().collect();
            let (a, b) = v.split_at(v.len().min(random.below(4) as usize));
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
            player: PlayerId(random.below(n as u64) as u8),
            delta: random.below(11) as i32 - 5,
        },
        17 => Action::CreateToken {
            from: if random.coin() {
                TokenSource::FromDeck { index: 0 }
            } else {
                TokenSource::Free {
                    name: "Soldier".into(),
                    power: Some("1".into()),
                    toughness: Some("1".into()),
                    colors: vec!['W'],
                }
            },
            amount: random.below(3) as u32 + 1,
            pile: random.coin(),
            pos: None,
        },
        18 => Action::Dig {
            mode: if random.coin() {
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
            let revealed: Vec<CardId> = p
                .zone(&lib)
                .iter()
                .copied()
                .filter(|id| p.cards[id].view_for == table_engine::model::Visibility::Everyone)
                .collect();
            let (a, b) = revealed.split_at(revealed.len().min(1));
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
                to: if random.coin() {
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
            cards: vec![
                of_zone(p, random, battlefield),
                of_zone(p, random, battlefield),
            ],
            as_they_are: false,
        },
        25 => Action::Detach {
            pile: of_zone(p, random, battlefield),
            as_they_are: false,
        },
        26 => Action::Attach {
            card: of_zone(p, random, battlefield),
            to: Some(of_zone(p, random, battlefield)),
        },
        27 => Action::GiveControl {
            cards: vec![of_zone(p, random, battlefield)],
            to: PlayerId(random.below(n as u64) as u8),
        },
        28 => Action::Arrow {
            from: Endpoint::Card(of_zone(p, random, battlefield)),
            to: Endpoint::Player(PlayerId(random.below(n as u64) as u8)),
            kind: ArrowKind::Attack,
        },
        29 => Action::RollDice {
            dice: vec![(20, 2), (6, 1)],
        },
        30 => Action::Coin {
            count: 2,
            until_lost: random.coin(),
            thumbs: random.below(2) as u8,
        },
        31 => Action::Resolve {
            card: of_zone(p, random, ZoneRef::common(SharedZone::Stack)),
            how: table_engine::action::ResolveMode::Auto,
        },
        32 => Action::StackAfter {
            card: of_zone(p, random, hand),
        },
        33 => Action::PlayFaceDown {
            card: of_zone(p, random, hand),
            pos: None,
        },
        34 => Action::ExileFromTop {
            n: 1,
            mode: match random.below(3) {
                0 => ExileMode::Normal,
                1 => ExileMode::FaceDown,
                _ => ExileMode::Hidden,
            },
        },
        35 => Action::Manifest { n: 1 },
        36 => Action::RevealHand {
            value: random.coin(),
        },
        37 => Action::PlayWithTopRevealed {
            value: random.coin(),
        },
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
            card: of_zone(p, random, battlefield),
            text: "Draw a card".into(),
        },
        47 => {
            let player = PlayerId(random.below(n as u64) as u8);
            // Mill for them or, if this turn is under someone's control, play their hand.
            let action = if random.coin() {
                Action::Mill { n: 1 }
            } else {
                Action::Move {
                    cards: vec![of_zone(p, random, ZoneRef::from(player, Zone::Hand))],
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Battlefield),
                        player: Some(player),
                        position: Position::Top,
                    },
                    how: None,
                }
            };
            Action::PerPlayer {
                player,
                action: Box::new(action),
            }
        }
        49 => Action::HideTop { n: 1 },
        50 => Action::ShowEveryone {
            cards: vec![of_zone(p, random, hand)],
        },
        52 => Action::SetStep {
            step: *[
                table_engine::model::TableStep::Beginning,
                table_engine::model::TableStep::Main1,
                table_engine::model::TableStep::Combat,
                table_engine::model::TableStep::Main2,
                table_engine::model::TableStep::End,
            ]
            .get(random.below(5) as usize)
            .unwrap_or(&table_engine::model::TableStep::Main1),
        },
        53 => Action::Reminder {
            card: random_card(p, random),
            text: "Ping".into(),
            at: match random.below(3) {
                0 => table_engine::model::ReminderMoment::TurnStart,
                1 => table_engine::model::ReminderMoment::Attack,
                _ => table_engine::model::ReminderMoment::TurnEnd,
            },
        },
        54 => Action::Proliferate {
            cards: vec![random_card(p, random)],
            players: vec![PlayerId(random.below(n as u64) as u8)],
        },
        55 => Action::ControlTurn {
            player: PlayerId(random.below(n as u64) as u8),
            mode: match random.below(3) {
                0 => table_engine::model::TurnControlMode::Next,
                1 => table_engine::model::TurnControlMode::Current,
                _ => table_engine::model::TurnControlMode::End,
            },
        },
        56 => Action::PileLands,
        // Catalogue 12: blocking, confirming a combat (the engine's proposal or an empty one)
        // and an effect on a player.
        57 => Action::Arrow {
            from: Endpoint::Card(of_zone(p, random, battlefield)),
            to: Endpoint::Card(random_card(p, random)),
            kind: ArrowKind::Block,
        },
        58 => {
            let fight = table_engine::combat::propose(p).and_then(|v| one_of(random, &v.fights));
            match fight {
                Some(f) => Action::ResolveCombat {
                    against: f.defender,
                    outcome: f.outcome,
                },
                None => Action::ResolveCombat {
                    against: Endpoint::Player(PlayerId(random.below(n as u64) as u8)),
                    outcome: Default::default(),
                },
            }
        }
        59 => Action::CombatEffect {
            player: PlayerId(random.below(n as u64) as u8),
            effect: one_of(
                random,
                &[
                    "~Prevent combat damage",
                    "Double damage",
                    "Creatures can't block",
                    "Nonsense",
                ],
            )
            .unwrap_or_default()
            .into(),
            value: random.coin(),
        },
        // Catalogue 13: the linked effects and what cards hold.
        60..=64 => Action::Link {
            effect: random_effect(p, random, battlefield, n),
        },
        65 => Action::LinkTargets {
            id: random.below(6) as u32 + 1,
            add: vec![random_card(p, random)],
            remove: vec![random_card(p, random)],
        },
        66 => Action::LinkPause {
            id: random.below(6) as u32 + 1,
            value: random.coin(),
        },
        67 => Action::Unlink {
            ids: vec![random.below(6) as u32 + 1],
        },
        68..=70 => Action::HoldCards {
            source: Some(of_zone(p, random, battlefield)),
            cards: vec![random_card(p, random)],
            kind: if random.coin() {
                HoldKind::Exile
            } else {
                HoldKind::Control
            },
            lasts: random_lasts(random, n),
        },
        71 => Action::ReleaseHold {
            id: random.below(4) as u32 + 1,
            back: random.coin(),
        },
        72 => Action::SetPt {
            cards: vec![random_card(p, random), of_zone(p, random, battlefield)],
            row: table_engine::action::PtRow::Fixed,
            value: random.coin().then_some((4, 4)),
        },
        73 => Action::AttackFromPile {
            pile: of_zone(p, random, battlefield),
            parts: vec![(
                Endpoint::Player(PlayerId(random.below(n as u64) as u8)),
                random.below(3) as u32,
            )],
            tap: random.coin(),
        },
        // Catalogue 17: the paired creatures.
        74..=76 => Action::Pair {
            card: of_zone(p, random, battlefield),
            with: of_zone(p, random, battlefield),
        },
        77 => Action::Unpair {
            card: of_zone(p, random, battlefield),
        },
        51 => Action::StopShowing {
            cards: vec![of_zone(p, random, hand)],
        },
        48 => Action::LookAtHand {
            from: PlayerId(random.below(n as u64) as u8),
            value: random.coin(),
        },
        46 => Action::TakeControl {
            cards: vec![random_card(p, random)],
            until_end_of_turn: random.coin(),
        },
        79 => Action::LinkEdit {
            id: random.below(6) as u32 + 1,
            effect: random_effect(p, random, battlefield, n),
        },
        78 => Action::Loyalty {
            card: of_zone(p, random, battlefield),
            change: random.below(4) as i32 - 1,
            text: "Draw a card.".into(),
            does: vec![
                Action::Draw { n: 1 },
                Action::LifeToAll {
                    delta: -1,
                    opponents_only: true,
                },
            ],
            anyway: random.coin(),
        },
        _ => Action::TokenCopy {
            cards: vec![of_zone(p, random, battlefield)],
        },
    };
    Intent { actor, action }
}

use table_engine::linked::{
    Amount, CardFilter, Condition, Count, Gives, HoldKind, Lasts, NewEffect, Targets, Whose,
};

fn random_lasts(random: &mut Rng, n: usize) -> Lasts {
    match random.below(9) {
        0 => Lasts::WhileSourceTapped,
        1 => Lasts::WhileControlled,
        2 => Lasts::EndOfTurn,
        3 => Lasts::UntilTurnOf {
            player: PlayerId(random.below(n as u64) as u8),
        },
        4 => Lasts::NextUntap,
        5 => Lasts::Manual,
        _ => Lasts::WhileSource,
    }
}

fn random_filter(random: &mut Rng) -> CardFilter {
    CardFilter {
        whose: one_of(random, &[Whose::Mine, Whose::Opponents, Whose::All]).unwrap(),
        other: random.coin(),
        types: vec![one_of(random, &["Creature", "Bear", "Land"])
            .unwrap()
            .into()],
        tapped: one_of(random, &[None, None, Some(true)]).unwrap(),
        attacking: random.below(8) == 0,
        ..CardFilter::default()
    }
}

/// A linked effect: P/T, a count, a keyword, no untap…, for some cards or for a group.
pub fn random_effect(p: &Game, random: &mut Rng, battlefield: ZoneRef, n: usize) -> NewEffect {
    let gives = match random.below(5) {
        0 => Gives {
            power: Some(Amount::fixed(random.below(5) as i32 - 2)),
            toughness: Some(Amount::fixed(random.below(5) as i32 - 3)),
            ..Gives::default()
        },
        1 => Gives {
            power: Some(Amount::Per {
                each: 1,
                plus: 0,
                count: one_of(
                    random,
                    &[
                        Count::Hand { whose: Whose::Mine },
                        Count::Cards {
                            zone: Zone::Graveyard,
                            filter: CardFilter::default(),
                        },
                        Count::Cards {
                            zone: Zone::Battlefield,
                            filter: CardFilter::default(),
                        },
                        Count::Counters {
                            kind: "+1/+1".into(),
                        },
                    ],
                )
                .unwrap(),
            }),
            ..Gives::default()
        },
        2 => Gives {
            traits: vec!["Flying".into()],
            counters: [("shield".to_string(), 1)].into(),
            ..Gives::default()
        },
        3 => Gives {
            no_untap: true,
            ..Gives::default()
        },
        _ => Gives {
            base: Some((Amount::fixed(1), Amount::fixed(1))),
            loses_abilities: true,
            ..Gives::default()
        },
    };
    NewEffect {
        source: (random.below(5) > 0).then(|| of_zone(p, random, battlefield)),
        gives,
        to: match random.below(5) {
            0 => Targets::Source,
            1 => Targets::AttachedTo,
            2 => Targets::Cards {
                cards: vec![of_zone(p, random, battlefield)],
            },
            _ => Targets::Group {
                filter: random_filter(random),
                except: vec![],
            },
        },
        lasts: random_lasts(random, n),
        condition: match random.below(6) {
            0 => Some(Condition::MyTurn),
            1 => Some(Condition::SourceUntapped),
            2 => Some(Condition::AtLeast {
                n: 2,
                filter: random_filter(random),
            }),
            _ => None,
        },
        offer: None,
        snapshot: random.below(4) == 0,
    }
}

use table_engine::view::TableView;
use table_engine::visibility::Viewer;

/// The team rule written again by hand: teammates (same team and a different player) and
/// the hand has not been made private.
fn are_teammates_with_open_hands(p: &Game, me: Option<PlayerId>, owner: PlayerId) -> bool {
    let Some(me) = me else { return false };
    if me == owner || p.variants.private_hands_in_team {
        return false;
    }
    let (a, b) = (p.player(me).unwrap().team, p.player(owner).unwrap().team);
    a.is_some() && a == b
}

/// The player whose turn `me` controls now, written again by hand: the active one, if `me` is
/// the controller and not that player.
fn controlled_by_hand(p: &Game, me: Option<PlayerId>) -> Option<PlayerId> {
    let me = me?;
    (p.turn.controller == Some(me) && p.turn.active != me).then_some(p.turn.active)
}

/// Checks, with the rules written again by hand, that the view shows nothing the viewer
/// should not see. Whoever controls someone's turn also sees what that player sees.
pub fn no_leaks(p: &Game, v: &TableView, m: Viewer) {
    let me = m.player();
    // Private notes belong to their author and no one else (not even "everything in sight").
    for n in &v.general.notes {
        assert!(
            !n.private || Some(n.author) == me,
            "private note of {:?} for {:?}",
            n.author,
            m
        );
    }
    let as_them = controlled_by_hand(p, me);
    for z in &v.zones {
        let public = z.zone.is_public();
        let open_for = |me: Option<PlayerId>| match z.zone {
            ZoneRef::Owned { player, zone } => {
                (zone == Zone::Hand || zone == Zone::Sideboard)
                    && (Some(player) == me
                        || (zone == Zone::Hand
                            && (p.player(player).unwrap().hand_revealed
                                || are_teammates_with_open_hands(p, me, player))))
            }
            _ => false,
        };
        let mine = open_for(me) || as_them.is_some_and(|x| open_for(Some(x)));
        if !public && !mine {
            assert!(z.cards.is_none(), "hidden zone with ids: {:?}", z.zone);
        }
        assert_eq!(z.count as usize, p.zone(&z.zone).len());
    }
    for c in &v.cards {
        let actual = &p.cards[&c.id];
        let (zone, i) = p.location(c.id).unwrap();
        if c.origin.is_none() {
            continue;
        }
        let sees = |me: Option<PlayerId>| {
            let shown = actual.view_for.includes(me, actual.owner);
            match zone {
                z if z.is_public() => !actual.face_down || shown,
                ZoneRef::Owned {
                    player,
                    zone: Zone::Hand,
                } => {
                    shown
                        || Some(player) == me
                        || p.player(player).unwrap().hand_revealed
                        || are_teammates_with_open_hands(p, me, player)
                }
                ZoneRef::Owned {
                    player,
                    zone: Zone::Sideboard,
                } => shown || Some(player) == me,
                ZoneRef::Owned {
                    player,
                    zone: Zone::Library,
                } => shown || (i == 0 && p.player(player).unwrap().top_revealed),
                _ => shown,
            }
        };
        let ok = sees(me) || as_them.is_some_and(|x| sees(Some(x)));
        assert!(ok, "leak: {:?} in {:?} for {:?}", c.id, zone, m);
    }
}
