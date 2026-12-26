//! Events saved with earlier catalogue versions are still read (A4): old replays and
//! saved games depend on it. `catalogo/v<N>.json` is written once with its version
//! (`TAPETE_CATALOGO_ESCRIBIR=1 cargo test -p table_engine --test catalog`) and is never touched
//! again.

mod common;

use common::*;
use table_engine::action::{Action, Event, Intent, PtRow};
use table_engine::linked::{
    Amount, CardFilter, Condition, Count, Gives, HoldKind, Lasts, NewEffect, Targets, Whose,
};
use table_engine::model::Zone;
use table_engine::{PlayerId, Rng, UndoMode, CATALOG_VERSION};

fn sample_events() -> Vec<Event> {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(77);
    let mut t = 0;
    while r.events.len() < 120 {
        t += 1;
        let i = random_intent(r.game(), &mut gen, 2);
        let _ = r.process(&i, &mut random, t);
    }
    r.process(
        &Intent {
            actor: PlayerId(0),
            action: Action::Chat { text: "gg".into() },
        },
        &mut random,
        t,
    )
    .unwrap();
    // Without the restores (they carry the whole game).
    let mut events: Vec<Event> = r
        .events
        .into_iter()
        .filter(|e| !matches!(e.change, table_engine::Change::Restore { .. }))
        .collect();
    // What each version added, by hand, in case randomness did not generate it (v2: `TakeControl`).
    let last = events.last().cloned().unwrap();
    events.push(Event {
        seq: last.seq + 1,
        change: table_engine::Change::Action {
            action: Action::TakeControl {
                cards: vec![table_engine::CardId(1)],
                until_end_of_turn: true,
            },
            random: None,
            dealt_damage: Vec::new(),
        },
        ..last
    });
    // v3: notes.
    for (k, action) in [
        Action::AddNote {
            text: "2 de maná rojo".into(),
            temporary: true,
            private: true,
        },
        Action::EditNote {
            id: 1,
            text: "3 de maná".into(),
            temporary: false,
            private: false,
        },
        Action::RemoveNote { id: 1 },
        // v4: the ghost as one more player and notes attached to cards.
        Action::GhostPoison { delta: 2 },
        Action::Place {
            cards: vec![(
                table_engine::CardId(1),
                table_engine::model::Pos::is_new(10, 20),
            )],
            player: None,
        },
        Action::Arrow {
            from: table_engine::model::Endpoint::Card(table_engine::CardId(1)),
            to: table_engine::model::Endpoint::Ghost,
            kind: table_engine::model::ArrowKind::Attack,
        },
        Action::NoteOnCard {
            text: "+2/+0 hasta el final del turno".into(),
            temporary: true,
            private: false,
            card: Some(table_engine::CardId(1)),
        },
        Action::AttachNote { id: 2, card: None },
        // v5: the friendly chat phrases.
        Action::QuickNotice {
            kind: table_engine::action::QuickMessage::GoodGame,
        },
        Action::QuickNotice {
            kind: table_engine::action::QuickMessage::BeRightBack,
        },
        // v6: more imagined opponents in solo play.
        Action::AddGhost,
        Action::OtherGhostLife {
            ghost: 0,
            delta: -3,
        },
        Action::OtherGhostPoison { ghost: 0, delta: 1 },
        Action::OtherGhostCommanderDamage {
            ghost: 0,
            commander: table_engine::CardId(1),
            delta: 2,
        },
        Action::Arrow {
            from: table_engine::model::Endpoint::Card(table_engine::CardId(1)),
            to: table_engine::model::Endpoint::OtherGhost(0),
            kind: table_engine::model::ArrowKind::Attack,
        },
        Action::RemoveGhost { ghost: 0 },
        // v7: removing a single arrow.
        Action::RemoveArrow {
            from: table_engine::model::Endpoint::Card(table_engine::CardId(1)),
            to: table_engine::model::Endpoint::Ghost,
            kind: table_engine::model::ArrowKind::Attack,
        },
        // v8: changing the playmat mid-game.
        Action::ChangePlaymat {
            playmat: Some(table_engine::model::ImageRef::Custom {
                sha256: "ab".repeat(32),
                width: 1920,
                height: 1080,
            }),
        },
        // v10: the step indicator of the optional phases, a reminder and proliferate.
        Action::SetStep {
            step: table_engine::model::TableStep::Combat,
        },
        Action::Reminder {
            card: table_engine::CardId(1),
            text: "Trigger of the saga".into(),
            at: table_engine::model::ReminderMoment::Attack,
        },
        Action::Proliferate {
            cards: vec![table_engine::CardId(1)],
            players: vec![PlayerId(0)],
        },
        // v11: lands piled by colour and controlling another player's turn.
        Action::PileLands,
        Action::ControlTurn {
            player: PlayerId(1),
            mode: table_engine::model::TurnControlMode::Next,
        },
        Action::ControlTurn {
            player: PlayerId(1),
            mode: table_engine::model::TurnControlMode::End,
        },
        // v12: the combat assistance: a block, a confirmed combat and an effect on a player.
        Action::Arrow {
            from: table_engine::model::Endpoint::Card(table_engine::CardId(2)),
            to: table_engine::model::Endpoint::Card(table_engine::CardId(1)),
            kind: table_engine::model::ArrowKind::Block,
        },
        Action::ResolveCombat {
            against: table_engine::model::Endpoint::Player(PlayerId(1)),
            outcome: table_engine::combat::CombatOutcome {
                hits: vec![table_engine::combat::Hit {
                    to: table_engine::model::Endpoint::Player(PlayerId(1)),
                    life: 3,
                    poison: 1,
                    commander: vec![table_engine::combat::CommanderHit {
                        card: table_engine::CardId(1),
                        damage: 2,
                        takes_life: true,
                    }],
                }],
                gains: vec![(PlayerId(0), 3)],
                counters: vec![(table_engine::CardId(2), "-1/-1".into(), 1)],
                dies: vec![table_engine::CardId(2)],
            },
        },
        Action::CombatEffect {
            player: PlayerId(0),
            effect: "~Prevent combat damage".into(),
            value: true,
        },
        // v13: the linked effects, with every kind of member.
        Action::Link {
            effect: NewEffect {
                source: Some(table_engine::CardId(1)),
                gives: Gives {
                    power: Some(Amount::fixed(1)),
                    toughness: Some(Amount::Per {
                        each: 1,
                        plus: 1,
                        count: Count::Cards {
                            zone: Zone::Battlefield,
                            filter: CardFilter {
                                types: vec!["Artifact".into()],
                                ..CardFilter::default()
                            },
                        },
                    }),
                    base: Some((Amount::fixed(4), Amount::fixed(4))),
                    traits: vec!["Flying".into()],
                    counters: [("everything".to_string(), 1)].into(),
                    loses_abilities: true,
                    no_untap: true,
                    player_effects: vec!["Double damage".into()],
                    players: Whose::All,
                },
                to: Targets::Group {
                    filter: CardFilter {
                        whose: Whose::Opponents,
                        other: true,
                        any_type: vec!["Elf".into(), "Bear".into()],
                        not_types: vec!["Land".into()],
                        color: Some('G'),
                        keyword: Some("Defender".into()),
                        token: Some(false),
                        tapped: Some(true),
                        ..CardFilter::default()
                    },
                    except: vec![table_engine::CardId(2)],
                },
                lasts: Lasts::WhileSource,
                condition: Some(Condition::AtLeast {
                    n: 2,
                    filter: CardFilter::default(),
                }),
                offer: Some(0),
                snapshot: false,
            },
        },
        Action::Link {
            effect: NewEffect {
                source: None,
                gives: Gives {
                    power: Some(Amount::Per {
                        each: 1,
                        plus: 0,
                        count: Count::Hand { whose: Whose::Mine },
                    }),
                    toughness: Some(Amount::Per {
                        each: 1,
                        plus: 0,
                        count: Count::Counters {
                            kind: "charge".into(),
                        },
                    }),
                    ..Gives::default()
                },
                to: Targets::Cards {
                    cards: vec![table_engine::CardId(3)],
                },
                lasts: Lasts::UntilTurnOf {
                    player: PlayerId(1),
                },
                condition: None,
                offer: None,
                snapshot: true,
            },
        },
        Action::LinkTargets {
            id: 1,
            add: vec![table_engine::CardId(1)],
            remove: vec![table_engine::CardId(2)],
        },
        Action::LinkPause { id: 1, value: true },
        Action::Unlink { ids: vec![1, 2] },
        Action::HoldCards {
            source: Some(table_engine::CardId(1)),
            cards: vec![table_engine::CardId(2)],
            kind: HoldKind::Exile,
            lasts: Lasts::WhileControlled,
        },
        Action::HoldCards {
            source: None,
            cards: vec![table_engine::CardId(2)],
            kind: HoldKind::Control,
            lasts: Lasts::EndOfTurn,
        },
        Action::ReleaseHold { id: 1, back: true },
        // v14: the power and toughness of several cards.
        Action::SetPt {
            cards: vec![table_engine::CardId(1), table_engine::CardId(2)],
            row: PtRow::Fixed,
            value: Some((4, 4)),
        },
        Action::SetPt {
            cards: vec![table_engine::CardId(1)],
            row: PtRow::UntilEndOfTurn,
            value: None,
        },
        // v15: a pile that attacks several targets.
        Action::AttackFromPile {
            pile: table_engine::CardId(1),
            parts: vec![
                (table_engine::model::Endpoint::Player(PlayerId(1)), 2),
                (table_engine::model::Endpoint::Ghost, 1),
            ],
            tap: true,
        },
    ]
    .into_iter()
    .enumerate()
    {
        events.push(Event {
            seq: last.seq + 2 + k as u64,
            change: table_engine::Change::Action {
                action,
                random: None,
                dealt_damage: Vec::new(),
            },
            ..last.clone()
        });
    }
    // v16: what was diving has dealt its combat damage.
    events.push(Event {
        seq: last.seq + 200,
        change: table_engine::Change::Action {
            action: Action::PassTurn,
            random: None,
            dealt_damage: vec![table_engine::CardId(1)],
        },
        ..last.clone()
    });
    events
}

#[test]
fn events_of_every_version_still_read() {
    let dir = format!("{}/tests/catalogo", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("TAPETE_CATALOGO_ESCRIBIR").is_ok() {
        let j = serde_json::to_string_pretty(&sample_events()).unwrap();
        std::fs::write(format!("{dir}/v{CATALOG_VERSION}.json"), j).unwrap();
    }
    for v in 1..=CATALOG_VERSION {
        let txt = std::fs::read_to_string(format!("{dir}/v{v}.json"))
            .unwrap_or_else(|_| panic!("missing catalogo/v{v}.json"));
        let evs: Vec<Event> = serde_json::from_str(&txt).unwrap();
        assert!(!evs.is_empty());
    }
}
