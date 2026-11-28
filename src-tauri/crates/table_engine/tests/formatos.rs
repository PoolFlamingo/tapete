//! Multiplayer formats (G5): default values, Archenemy, Planechase and commander damage.

mod common;

use common::*;
use table_engine::action::Intent;
use table_engine::format::{Format, Options, TeamMode, Variants, ARCHENEMY_LIFE};
use table_engine::model::{SharedZone, Team, Zone, ZoneRef};
use table_engine::setup::{initialize, Config, TableCard, TableSection};
use table_engine::{Action, CardId, Log, PlayerId, Rejection, Rng, TeamId, UndoMode};

fn plano(config: &mut Config, player: usize, name: &str, kind: &str, section: TableSection) {
    let mut o = origin(name, kind, 0);
    o.deck_card = format!("x-{name}");
    config.players[player].library_zone.cards.push(TableCard {
        deck_card: o.deck_card.clone(),
        section,
        origin: o,
    });
}

fn start(config: Config) -> (Log, Rng) {
    let n = config.players.len();
    let mut r = Log::new_card(
        initialize("p".into(), config, 5, 1_000).unwrap(),
        UndoMode::Unlimited,
    );
    let mut random = Rng::new(8);
    for j in 0..n as u8 {
        do_it(
            &mut r,
            &mut random,
            j,
            Action::KeepHand { to_bottom: vec![] },
        )
        .unwrap();
    }
    (r, random)
}

fn do_it(r: &mut Log, random: &mut Rng, actor: u8, action: Action) -> Result<(), Rejection> {
    r.process(
        &Intent {
            actor: PlayerId(actor),
            action,
        },
        random,
        3_000,
    )
    .map(|_| ())
}

fn active(r: &Log) -> Vec<CardId> {
    r.game()
        .zone(&ZoneRef::common(SharedZone::ActivePlane))
        .to_vec()
}

fn name(r: &Log, id: CardId) -> String {
    r.game().cards[&id].origin.name.clone()
}

#[test]
fn factory_values_per_format() {
    let none = Variants::default();
    let o = |f, v: &Variants, n| Options::factory_default(f, v, n);
    assert_eq!(o(Format::Commander, &none, 4).starting_life, 40);
    assert_eq!(o(Format::Constructed, &none, 2).starting_life, 20);
    let two = Variants {
        teams: TeamMode::TwoHeadedGiant,
        ..Variants::default()
    };
    assert_eq!(o(Format::Constructed, &two, 4).starting_life, 30);
    // With 3 or more the first player draws; in a duel, not.
    assert!(!o(Format::Commander, &none, 4).first_player_skips_draw);
    assert!(o(Format::Constructed, &none, 2).first_player_skips_draw);
    assert_eq!(ARCHENEMY_LIFE, 40);
}

#[test]
fn archenemy_starts_at_40_others_at_default() {
    let variants = Variants {
        teams: TeamMode::Teams {
            friendly_fire: false,
        },
        archenemy: Some(PlayerId(0)),
        planechase: false,
        ..Variants::default()
    };
    let mut c = config(4);
    c.format = Format::Constructed;
    c.options = Options::factory_default(Format::Constructed, &variants, 4);
    c.variants = variants;
    let p = initialize("p".into(), c, 1, 0).unwrap();
    let life = |j: u8| p.player(PlayerId(j)).unwrap().life;
    assert_eq!([life(0), life(1), life(2), life(3)], [40, 20, 20, 20]);
}

#[test]
fn against_archenemy_the_rest_are_one_team() {
    let variants = Variants {
        teams: TeamMode::Teams {
            friendly_fire: false,
        },
        archenemy: Some(PlayerId(0)),
        planechase: false,
        ..Variants::default()
    };
    let mut c = config(4);
    c.options = Options::factory_default(Format::Commander, &variants, 4);
    c.variants = variants;
    c.teams = vec![Team {
        id: TeamId(0),
        name: "Héroes".into(),
        color: "#3b82f6".into(),
        shared_life: None,
    }];
    for j in c.players.iter_mut().skip(1) {
        j.team = Some(TeamId(0));
    }
    let p = initialize("p".into(), c, 1, 0).unwrap();
    assert_eq!(
        p.opponents(PlayerId(0)),
        vec![PlayerId(1), PlayerId(2), PlayerId(3)]
    );
    for j in 1..4u8 {
        assert_eq!(p.opponents(PlayerId(j)), vec![PlayerId(0)]);
    }
}

#[test]
fn schemes_go_to_archenemy_deck_and_get_set_in_motion() {
    let mut c = config(3);
    c.variants.archenemy = Some(PlayerId(0));
    for i in 0..3 {
        plano(
            &mut c,
            0,
            &format!("Plan {i}"),
            "Scheme",
            TableSection::Scheme,
        );
    }
    let (mut r, mut random) = start(c);
    let schemes = ZoneRef::from(PlayerId(0), Zone::Schemes);
    let in_motion = ZoneRef::from(PlayerId(0), Zone::OngoingSchemes);
    assert_eq!(r.game().zone(&schemes).len(), 3);
    // Without schemes, nothing to set in motion.
    assert_eq!(
        do_it(&mut r, &mut random, 1, Action::SetInMotion),
        Err(Rejection::EmptyZone)
    );
    do_it(&mut r, &mut random, 0, Action::SetInMotion).unwrap();
    assert_eq!(r.game().zone(&schemes).len(), 2);
    let plan = r.game().zone(&in_motion)[0];
    // Abandoning: it goes back to the bottom of the scheme deck.
    do_it(&mut r, &mut random, 0, Action::AbandonScheme { card: plan }).unwrap();
    assert!(r.game().zone(&in_motion).is_empty());
    assert_eq!(r.game().zone(&schemes).last(), Some(&plan));
}

#[test]
fn planechase_starts_with_a_plane_and_planeswalk_rotates() {
    let mut c = config(2);
    c.variants.planechase = true;
    for i in 0..3 {
        plano(
            &mut c,
            (i % 2) as usize,
            &format!("Plano {i}"),
            "Plane — X",
            TableSection::Plane,
        );
    }
    let (mut r, mut random) = start(c);
    let common = ZoneRef::common(SharedZone::Planes);
    assert_eq!(active(&r).len(), 1);
    assert_eq!(r.game().zone(&common).len(), 2);
    let first = active(&r)[0];
    let mut seen = vec![name(&r, first)];
    for _ in 0..2 {
        do_it(&mut r, &mut random, 0, Action::Planeswalk).unwrap();
        assert_eq!(active(&r).len(), 1);
        seen.push(name(&r, active(&r)[0]));
    }
    // All three pass, and on the fourth skip the first one comes back.
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 3);
    do_it(&mut r, &mut random, 1, Action::Planeswalk).unwrap();
    assert_eq!(active(&r), vec![first]);
}

#[test]
fn without_planechase_planes_wait_in_shared_deck() {
    let mut c = config(2);
    for i in 0..2 {
        plano(
            &mut c,
            0,
            &format!("Plano {i}"),
            "Plane — X",
            TableSection::Plane,
        );
    }
    let (r, _) = start(c);
    assert!(active(&r).is_empty());
    assert_eq!(r.game().zone(&ZoneRef::common(SharedZone::Planes)).len(), 2);
}

#[test]
fn planeswalk_without_planes_is_rejected() {
    let (mut r, mut random) = start(config(2));
    assert_eq!(
        do_it(&mut r, &mut random, 0, Action::Planeswalk),
        Err(Rejection::EmptyZone)
    );
}

#[test]
fn planar_die_costs_one_more_each_time_and_resets_per_turn() {
    let (mut r, mut random) = start(config(2));
    assert_eq!(r.game().turn.planar_rolls, 0);
    do_it(&mut r, &mut random, 0, Action::PlanarDie).unwrap();
    do_it(&mut r, &mut random, 0, Action::PlanarDie).unwrap();
    assert_eq!(r.game().turn.planar_rolls, 2);
    do_it(&mut r, &mut random, 0, Action::PassTurn).unwrap();
    assert_eq!(r.game().turn.planar_rolls, 0);
}

#[test]
fn planar_die_faces_are_one_walk_one_chaos_four_blank() {
    let mut counts = [0u32; 3];
    for v in 0..6 {
        match table_engine::apply::planar_face(v) {
            table_engine::action::PlanarFace::Planeswalk => counts[0] += 1,
            table_engine::action::PlanarFace::Chaos => counts[1] += 1,
            table_engine::action::PlanarFace::Blank => counts[2] += 1,
        }
    }
    assert_eq!(counts, [1, 1, 4]);
}

#[test]
fn commander_damage_lowers_life_and_counts_per_commander() {
    let (mut r, mut random) = start(config(3));
    let yusri = |j: u8| r.game().zone(&ZoneRef::from(PlayerId(j), Zone::Command))[0];
    let (c0, c2) = (yusri(0), yusri(2));
    for _ in 0..3 {
        do_it(
            &mut r,
            &mut random,
            0,
            Action::CommanderDamage {
                player: PlayerId(1),
                commander: c0,
                delta: 7,
            },
        )
        .unwrap();
    }
    do_it(
        &mut r,
        &mut random,
        2,
        Action::CommanderDamage {
            player: PlayerId(1),
            commander: c2,
            delta: 4,
        },
    )
    .unwrap();
    let j1 = r.game().player(PlayerId(1)).unwrap().clone();
    assert_eq!(j1.commander_damage[&c0], 21);
    assert_eq!(j1.commander_damage[&c2], 4);
    assert_eq!(j1.life, 40 - 21 - 4);
    // Removing exactly what there was gives back the life and deletes the entry. (Asking
    // for more than there is would give back too much life; the screen never asks for it.)
    do_it(
        &mut r,
        &mut random,
        0,
        Action::CommanderDamage {
            player: PlayerId(1),
            commander: c0,
            delta: -21,
        },
    )
    .unwrap();
    let j1 = r.game().player(PlayerId(1)).unwrap();
    assert!(!j1.commander_damage.contains_key(&c0));
    assert_eq!(j1.life, 40 - 4);
}
