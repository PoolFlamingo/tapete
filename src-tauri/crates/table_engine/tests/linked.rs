//! **Linked effects** (catalogue 13): what a card gives goes away with it, by any way out; what
//! it holds comes back; and nothing is ever written on the cards.

mod common;

use common::*;
use table_engine::action::{Action, Destination, DestinationZone, Intent, Position, TokenSource};
use table_engine::combat::propose;
use table_engine::linked::{
    self, Amount, CardFilter, Condition, Count, EffectOffer, Gives, HoldKind, Lasts, NewEffect,
    OfferDoes, OfferWhen, Targets, Whose,
};
use table_engine::model::{ArrowKind, Endpoint, Game, Zone, ZoneRef};
use table_engine::setup::{initialize, Config, TableCard, TableSection};
use table_engine::view::view;
use table_engine::{CardId, Log, PlayerId, Rejection, Rng, UndoMode, Viewer};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn card(name: &str, kind: &str, pt: Option<(&str, &str)>) -> TableCard {
    let mut o = origin(name, kind, 2);
    o.info.power = pt.map(|(p, _)| p.into());
    o.info.toughness = pt.map(|(_, t)| t.into());
    TableCard {
        deck_card: format!("deck-{name}"),
        section: TableSection::Deck,
        origin: o,
    }
}

fn elf(name: &str) -> TableCard {
    card(name, "Creature — Elf Druid", Some(("1", "1")))
}

struct T {
    r: Log,
    random: Rng,
    t: u64,
}

fn table_with(mut c: Config, extra: Vec<Vec<TableCard>>) -> T {
    c.variants.combat = true;
    for (j, cards) in c.players.iter_mut().zip(extra) {
        j.player_deck.cards.extend(cards);
    }
    let n = c.players.len();
    let mut t = T {
        r: Log::new_card(
            initialize("l".into(), c, 7, 1_000).unwrap(),
            UndoMode::Unlimited,
        ),
        random: Rng::new(5),
        t: 2_000,
    };
    for j in 0..n {
        t.ok(PlayerId(j as u8), Action::KeepHand { to_bottom: vec![] });
    }
    t
}

fn table(a: Vec<TableCard>, b: Vec<TableCard>) -> T {
    table_with(config(2), vec![a, b])
}

fn online(a: Vec<TableCard>, b: Vec<TableCard>) -> T {
    let mut c = config(2);
    c.options.others_battlefield_protected = true;
    c.options.everyone_touches_everything = false;
    table_with(c, vec![a, b])
}

fn to(zone: Zone) -> Destination {
    Destination {
        zone: DestinationZone::Owned(zone),
        player: None,
        position: Position::Top,
    }
}

impl T {
    fn p(&self) -> &Game {
        self.r.game()
    }

    fn act(&mut self, actor: PlayerId, action: Action) -> Result<(), Rejection> {
        self.t += 1;
        self.r
            .process(&Intent { actor, action }, &mut self.random, self.t)
            .map(|_| ())
    }

    fn ok(&mut self, actor: PlayerId, action: Action) {
        let what = format!("{action:?}");
        if let Err(e) = self.act(actor, action) {
            panic!("{what}: {e:?}");
        }
    }

    fn id(&self, name: &str) -> CardId {
        *self
            .p()
            .cards
            .iter()
            .find(|(_, c)| c.origin.name == name)
            .unwrap_or_else(|| panic!("there is no {name}"))
            .0
    }

    fn send(&mut self, id: CardId, zone: Zone) {
        let owner = self.p().cards[&id].owner;
        self.ok(
            owner,
            Action::Move {
                cards: vec![id],
                to: to(zone),
                how: None,
            },
        );
    }

    fn play(&mut self, name: &str) -> CardId {
        let id = self.id(name);
        self.send(id, Zone::Battlefield);
        id
    }

    fn link(&mut self, who: PlayerId, e: NewEffect) -> u32 {
        self.ok(who, Action::Link { effect: e });
        self.p().linked.last().unwrap().id
    }

    fn pt(&self, id: CardId) -> (i32, i32) {
        linked::pt(&self.p().cards[&id], &linked::applied(self.p())).unwrap()
    }

    fn undo(&mut self, who: PlayerId) {
        self.ok(who, Action::Undo { until: None });
    }

    fn zone_of(&self, id: CardId) -> ZoneRef {
        self.p().location(id).unwrap().0
    }
}

fn plus(p: i32, t: i32) -> Gives {
    Gives {
        power: Some(Amount::fixed(p)),
        toughness: Some(Amount::fixed(t)),
        ..Gives::default()
    }
}

fn group(filter: CardFilter) -> Targets {
    Targets::Group {
        filter,
        except: vec![],
    }
}

fn other_elves() -> CardFilter {
    CardFilter {
        other: true,
        types: vec!["Elf".into(), "Creature".into()],
        ..CardFilter::default()
    }
}

fn while_there(source: CardId, gives: Gives, to: Targets) -> NewEffect {
    NewEffect {
        source: Some(source),
        gives,
        to,
        lasts: Lasts::WhileSource,
        condition: None,
        offer: None,
        snapshot: false,
    }
}

/// An Archdruid with its effect and an elf: `(table, archdruid, elf, effect)`.
fn archdruid() -> (T, CardId, CardId, u32) {
    let mut t = table(
        vec![elf("Archdruid"), elf("One"), elf("Two")],
        vec![elf("Theirs")],
    );
    let a = t.play("Archdruid");
    let one = t.play("One");
    let e = t.link(A, while_there(a, plus(1, 1), group(other_elves())));
    (t, a, one, e)
}

// ── The group is alive ──

#[test]
fn a_group_reaches_who_enters_later_and_loses_who_changes_controller() {
    let (mut t, a, one, _) = archdruid();
    assert_eq!(t.pt(one), (2, 2));
    assert_eq!(t.pt(a), (1, 1), "«other»: not itself");
    let two = t.play("Two");
    assert_eq!(t.pt(two), (2, 2), "entered later");
    let theirs = t.play("Theirs");
    assert_eq!(t.pt(theirs), (1, 1));
    t.ok(
        A,
        Action::GiveControl {
            cards: vec![two],
            to: B,
        },
    );
    assert_eq!(t.pt(two), (1, 1), "it is no longer mine");
    // Whoever takes the source takes the effect with it.
    t.ok(
        A,
        Action::GiveControl {
            cards: vec![a],
            to: B,
        },
    );
    assert_eq!(t.pt(one), (1, 1));
    assert_eq!(t.pt(two), (2, 2));
}

#[test]
fn two_sources_add_up_and_nothing_is_written_on_the_cards() {
    let (mut t, _, one, _) = archdruid();
    let two = t.play("Two");
    t.link(A, while_there(two, plus(2, 0), group(other_elves())));
    assert_eq!(t.pt(one), (4, 2));
    let c = &t.p().cards[&one];
    assert!(c.counters.is_empty() && c.keywords.is_empty());
    assert_eq!(c.pt, Default::default());
}

#[test]
fn counters_and_proliferate_do_not_mix_with_it() {
    let (mut t, a, one, _) = archdruid();
    t.ok(
        A,
        Action::Counter {
            cards: vec![one],
            kind: "+1/+1".into(),
            delta: 1,
        },
    );
    t.ok(
        A,
        Action::Proliferate {
            cards: vec![one],
            players: vec![],
        },
    );
    t.ok(A, Action::MultiplyCounters { card: one, by: 2 });
    assert_eq!(t.p().cards[&one].counters["+1/+1"], 4);
    assert_eq!(t.pt(one), (6, 6));
    t.send(a, Zone::Graveyard);
    assert_eq!(t.pt(one), (5, 5), "its real counters stay");
}

// ── It goes away with its source ──

#[test]
fn it_ends_by_every_way_out_and_one_undo_brings_it_back() {
    for zone in [
        Zone::Graveyard,
        Zone::Exile,
        Zone::Hand,
        Zone::Library,
        Zone::Command,
    ] {
        let (mut t, a, one, _) = archdruid();
        t.send(a, zone);
        assert!(t.p().linked.is_empty(), "{zone:?}");
        assert_eq!(t.pt(one), (1, 1));
        t.undo(A);
        assert_eq!(t.p().linked.len(), 1);
        assert_eq!(t.pt(one), (2, 2));
    }
}

#[test]
fn a_source_that_comes_back_is_another_object() {
    let (mut t, a, one, _) = archdruid();
    t.send(a, Zone::Exile);
    t.send(a, Zone::Battlefield);
    assert_eq!(t.pt(one), (1, 1));
}

#[test]
fn a_chosen_card_that_leaves_and_comes_back_no_longer_has_it() {
    let mut t = table(vec![elf("Archdruid"), elf("One"), elf("Two")], vec![]);
    let (a, one, two) = (t.play("Archdruid"), t.play("One"), t.play("Two"));
    let cards = vec![one, two];
    t.link(A, while_there(a, plus(1, 1), Targets::Cards { cards }));
    t.send(one, Zone::Hand);
    t.send(one, Zone::Battlefield);
    assert_eq!(t.pt(one), (1, 1));
    assert_eq!(t.pt(two), (2, 2));
    // With nobody left, the effect is gone.
    t.send(two, Zone::Graveyard);
    assert!(t.p().linked.is_empty());
}

#[test]
fn a_token_source_that_joins_a_pile_goes_on() {
    let mut t = table(vec![elf("One")], vec![]);
    let one = t.play("One");
    for _ in 0..2 {
        t.ok(A, Action::TokenCopy { cards: vec![one] });
    }
    let tokens: Vec<CardId> = t
        .p()
        .cards
        .values()
        .filter(|c| c.is_token)
        .map(|c| c.id)
        .collect();
    t.link(A, while_there(tokens[1], plus(1, 1), group(other_elves())));
    assert_eq!(t.pt(one), (2, 2));
    // It is not one more of the pile: it stays under it, as the card it is.
    t.ok(
        A,
        Action::Pile {
            cards: tokens.clone(),
            as_they_are: false,
        },
    );
    assert_eq!(t.p().cards[&tokens[1]].grouped_under, Some(tokens[0]));
    assert_eq!(t.pt(one), (2, 2));
    t.send(tokens[1], Zone::Graveyard);
    assert!(t.p().linked.is_empty());
}

#[test]
fn phased_out_paused_or_turned_over_it_is_only_suspended() {
    let (mut t, a, one, e) = archdruid();
    let out = |t: &mut T, value| {
        t.ok(
            A,
            Action::PhaseOut {
                cards: vec![a],
                value,
            },
        )
    };
    out(&mut t, true);
    assert_eq!(t.pt(one), (1, 1));
    out(&mut t, false);
    assert_eq!(t.pt(one), (2, 2));
    t.ok(A, Action::LinkPause { id: e, value: true });
    assert_eq!(t.pt(one), (1, 1));
    t.ok(
        A,
        Action::LinkPause {
            id: e,
            value: false,
        },
    );
    let down = |t: &mut T, value| {
        t.ok(
            A,
            Action::FaceDown {
                cards: vec![a],
                value,
            },
        )
    };
    down(&mut t, true);
    assert_eq!(t.pt(one), (1, 1));
    down(&mut t, false);
    assert_eq!(t.pt(one), (2, 2));
}

#[test]
fn it_can_be_ended_or_taken_off_one_card_with_the_source_there() {
    let (mut t, a, one, e) = archdruid();
    let two = t.play("Two");
    let targets =
        |add: Vec<CardId>, remove: Vec<CardId>| Action::LinkTargets { id: e, add, remove };
    t.ok(A, targets(vec![], vec![one]));
    assert_eq!((t.pt(one), t.pt(two)), ((1, 1), (2, 2)));
    t.ok(A, targets(vec![one], vec![]));
    assert_eq!(t.pt(one), (2, 2));
    t.ok(A, Action::Unlink { ids: vec![e] });
    assert_eq!((t.pt(one), t.pt(two)), ((1, 1), (1, 1)));
    assert!(t.zone_of(a).is_battlefield());
}

// ── Until when ──

#[test]
fn each_duration_ends_when_it_says() {
    let mut t = table(vec![elf("Archdruid"), elf("One")], vec![]);
    let (a, one) = (t.play("Archdruid"), t.play("One"));
    let cards = || Targets::Cards { cards: vec![one] };
    let e = |lasts| NewEffect {
        lasts,
        ..while_there(a, plus(1, 1), cards())
    };
    // Until end of turn: it does not need its source.
    t.link(A, e(Lasts::EndOfTurn));
    t.send(a, Zone::Graveyard);
    assert_eq!(t.pt(one), (2, 2));
    t.ok(A, Action::PassTurn);
    assert_eq!(t.pt(one), (1, 1));
    t.send(a, Zone::Battlefield);
    // Until my next turn.
    t.link(A, e(Lasts::UntilTurnOf { player: A }));
    assert_eq!(t.pt(one), (2, 2));
    t.ok(B, Action::PassTurn);
    assert_eq!(t.pt(one), (1, 1));
    // While it is tapped: untapping it is the end, not a pause.
    let tap = |tapped| Action::Tap {
        cards: vec![a],
        tapped,
    };
    assert_eq!(
        t.act(
            A,
            Action::Link {
                effect: e(Lasts::WhileSourceTapped)
            }
        ),
        Err(Rejection::NotAllowed)
    );
    t.ok(A, tap(true));
    t.link(A, e(Lasts::WhileSourceTapped));
    assert_eq!(t.pt(one), (2, 2));
    t.ok(A, tap(false));
    t.ok(A, tap(true));
    assert_eq!(t.pt(one), (1, 1));
}

#[test]
fn a_snapshot_keeps_who_is_there_and_the_count_of_that_moment() {
    let mut t = table(vec![elf("Hoof"), elf("One"), elf("Two")], vec![]);
    let (h, one) = (t.play("Hoof"), t.play("One"));
    let creatures = CardFilter {
        types: vec!["Creature".into()],
        ..CardFilter::default()
    };
    let x = Amount::Per {
        each: 1,
        plus: 0,
        count: Count::Cards {
            zone: Zone::Battlefield,
            filter: creatures.clone(),
        },
    };
    let e = NewEffect {
        snapshot: true,
        lasts: Lasts::EndOfTurn,
        ..while_there(
            h,
            Gives {
                power: Some(x.clone()),
                toughness: Some(x),
                ..Gives::default()
            },
            group(creatures),
        )
    };
    assert_eq!(linked::reach_of(t.p(), A, &e), vec![h, one]);
    t.link(A, e);
    assert_eq!(t.pt(one), (3, 3));
    let two = t.play("Two");
    assert_eq!(t.pt(two), (1, 1), "it was not there");
    assert_eq!(t.pt(one), (3, 3), "X was counted then");
}

#[test]
fn a_condition_turns_it_on_and_off() {
    let (mut t, a, one, e) = archdruid();
    t.ok(A, Action::Unlink { ids: vec![e] });
    t.link(
        A,
        NewEffect {
            condition: Some(Condition::AtLeast {
                n: 2,
                filter: other_elves(),
            }),
            ..while_there(a, plus(1, 1), Targets::Source)
        },
    );
    assert_eq!(t.pt(a), (1, 1));
    let two = t.play("Two");
    assert_eq!(t.pt(a), (2, 2));
    t.send(two, Zone::Hand);
    assert_eq!(t.pt(a), (1, 1));
    t.link(
        A,
        NewEffect {
            condition: Some(Condition::MyTurn),
            ..while_there(a, plus(3, 3), group(other_elves()))
        },
    );
    assert_eq!(t.pt(one), (4, 4));
    t.ok(A, Action::PassTurn);
    assert_eq!(t.pt(one), (1, 1));
}

// ── Equipment, counting, filters ──

#[test]
fn an_equipment_follows_whoever_carries_it() {
    let mut t = table(
        vec![
            card("Sledge", "Artifact — Equipment", None),
            elf("One"),
            elf("Two"),
        ],
        vec![],
    );
    let (s, one, two) = (t.play("Sledge"), t.play("One"), t.play("Two"));
    t.link(A, while_there(s, plus(2, 2), Targets::AttachedTo));
    let attach = |to| Action::Attach { card: s, to };
    t.ok(A, attach(Some(one)));
    assert_eq!((t.pt(one), t.pt(two)), ((3, 3), (1, 1)));
    t.ok(A, attach(Some(two)));
    assert_eq!((t.pt(one), t.pt(two)), ((1, 1), (3, 3)));
    t.ok(A, attach(None));
    assert_eq!(t.pt(two), (1, 1));
    assert_eq!(t.p().linked.len(), 1, "loose, it waits for the next one");
    t.send(s, Zone::Graveyard);
    assert!(t.p().linked.is_empty());
}

/// "Other Merfolk you control get +1/+1": a kindred Equipment is a Merfolk, but not a creature.
#[test]
fn a_group_gives_power_and_toughness_only_to_what_can_have_them() {
    let mut t = table(
        vec![
            card("Lord", "Creature — Merfolk", Some(("2", "2"))),
            card("One", "Creature — Merfolk", Some(("1", "1"))),
            card("Blade", "Kindred Artifact — Merfolk Equipment", None),
            card("Boat", "Artifact — Merfolk Vehicle", Some(("3", "3"))),
        ],
        vec![],
    );
    let (lord, one) = (t.play("Lord"), t.play("One"));
    let (blade, boat) = (t.play("Blade"), t.play("Boat"));
    let others = CardFilter {
        other: true,
        types: vec!["Merfolk".into()],
        ..CardFilter::default()
    };
    let numbers = while_there(lord, plus(1, 1), group(others.clone()));
    assert_eq!(linked::would_reach(t.p(), A, &numbers), vec![one, boat]);
    t.link(A, numbers);
    let has = |t: &T, id| linked::applied(t.p()).of(id).to_vec();
    let pt = |t: &T, id| linked::pt(&t.p().cards[&id], &linked::applied(t.p()));
    assert_eq!((t.pt(one), t.pt(boat)), ((2, 2), (4, 4)));
    assert!(has(&t, blade).is_empty());
    assert_eq!(pt(&t, blade), None);

    // What is not a number does reach it.
    let both = Gives {
        traits: vec!["Hexproof".into()],
        ..plus(1, 1)
    };
    let e = while_there(lord, both.clone(), group(others.clone()));
    assert!(linked::would_reach(t.p(), A, &e).contains(&blade));
    let e = t.link(A, e);
    assert_eq!(has(&t, blade)[0].traits, vec!["Hexproof".to_string()]);
    assert_eq!(pt(&t, blade), None);
    t.ok(A, Action::Unlink { ids: vec![e] });

    // A spell keeps a list of cards: it is not in it.
    let e = NewEffect {
        snapshot: true,
        lasts: Lasts::EndOfTurn,
        ..while_there(lord, both, group(others))
    };
    let e = t.link(A, e);
    assert!(has(&t, blade).is_empty());
    assert_eq!(t.pt(one), (3, 3));
    t.ok(A, Action::Unlink { ids: vec![e] });

    // Turned into a creature it has them, and so does what is chosen by hand.
    let animated = Gives {
        base: Some((Amount::fixed(4), Amount::fixed(4))),
        ..Gives::default()
    };
    let only = || Targets::Cards { cards: vec![blade] };
    let e = t.link(A, while_there(lord, animated, only()));
    assert_eq!(t.pt(blade), (5, 5));
    t.ok(A, Action::Unlink { ids: vec![e] });
    t.link(A, while_there(lord, plus(2, 2), only()));
    assert_eq!(t.pt(blade), (2, 2));
}

#[test]
fn a_counted_amount_changes_by_itself() {
    let mut t = table(
        vec![
            card("Artist", "Creature — Dwarf", Some(("2", "2"))),
            card("Avatar", "Creature — Avatar", Some(("*", "*"))),
            card("Relic", "Artifact", None),
        ],
        vec![],
    );
    let (artist, avatar) = (t.play("Artist"), t.play("Avatar"));
    let per = |count| Amount::Per {
        each: 1,
        plus: 0,
        count,
    };
    let artifacts = Count::Cards {
        zone: Zone::Battlefield,
        filter: CardFilter {
            types: vec!["Artifact".into()],
            ..CardFilter::default()
        },
    };
    t.link(
        A,
        while_there(
            artist,
            Gives {
                power: Some(per(artifacts)),
                ..Gives::default()
            },
            Targets::Source,
        ),
    );
    assert_eq!(t.pt(artist), (2, 2));
    let relic = t.play("Relic");
    assert_eq!(t.pt(artist), (3, 2));
    t.send(relic, Zone::Graveyard);
    assert_eq!(t.pt(artist), (2, 2));
    // Power and toughness equal to the cards in hand, as a base.
    let hand = || per(Count::Hand { whose: Whose::Mine });
    t.link(
        A,
        while_there(
            avatar,
            Gives {
                base: Some((hand(), hand())),
                ..Gives::default()
            },
            Targets::Source,
        ),
    );
    let n = t.p().zone(&ZoneRef::from(A, Zone::Hand)).len() as i32;
    assert_eq!(t.pt(avatar), (n, n));
    t.ok(A, Action::Draw { n: 2 });
    assert_eq!(t.pt(avatar), (n + 2, n + 2));
}

#[test]
fn a_filter_on_power_sees_the_other_effects_and_cannot_change_it() {
    let (mut t, _, one, _) = archdruid();
    let strong = CardFilter {
        whose: Whose::All,
        types: vec!["Creature".into()],
        min_power: Some(2),
        ..CardFilter::default()
    };
    // Meekstone: it holds the elf because of the Archdruid's +1/+1.
    t.link(
        A,
        NewEffect {
            source: None,
            lasts: Lasts::Manual,
            gives: Gives {
                no_untap: true,
                ..Gives::default()
            },
            ..while_there(one, Gives::default(), group(strong.clone()))
        },
    );
    t.ok(
        A,
        Action::Tap {
            cards: vec![one],
            tapped: true,
        },
    );
    t.ok(A, Action::UntapAll);
    assert!(t.p().cards[&one].tapped);
    let bad = while_there(one, plus(1, 1), group(strong));
    assert_eq!(
        t.act(A, Action::Link { effect: bad }),
        Err(Rejection::NotAllowed)
    );
}

#[test]
fn a_face_down_card_is_a_creature_without_types() {
    let (mut t, a, _, _) = archdruid();
    let two = t.id("Two");
    t.send(two, Zone::Hand);
    t.ok(
        A,
        Action::PlayFaceDown {
            card: two,
            pos: None,
        },
    );
    assert_eq!(t.pt(two), (2, 2), "a group of elves does not give it away");
    let creatures = CardFilter {
        types: vec!["Creature".into()],
        ..CardFilter::default()
    };
    t.link(A, while_there(a, plus(1, 1), group(creatures)));
    assert_eq!(t.pt(two), (3, 3));
}

// ── Not untapping ──

#[test]
fn next_untap_is_skipped_once() {
    let mut t = table(vec![elf("Wall")], vec![elf("Theirs")]);
    let (w, x) = (t.play("Wall"), t.play("Theirs"));
    t.ok(
        A,
        Action::Tap {
            cards: vec![x],
            tapped: true,
        },
    );
    t.link(
        A,
        NewEffect {
            lasts: Lasts::NextUntap,
            ..while_there(
                w,
                Gives {
                    no_untap: true,
                    ..Gives::default()
                },
                Targets::Cards { cards: vec![x] },
            )
        },
    );
    t.send(w, Zone::Graveyard);
    t.ok(A, Action::PassTurn);
    assert!(t.p().cards[&x].tapped, "it skips this one");
    assert!(t.p().linked.is_empty());
    t.ok(B, Action::PassTurn);
    t.ok(A, Action::PassTurn);
    assert!(!t.p().cards[&x].tapped, "and only this one");
}

#[test]
fn a_group_chosen_by_its_power_can_change_it_only_as_it_is_now() {
    let mut t = table(vec![elf("Lord"), elf("Small")], vec![]);
    let (lord, small) = (t.play("Lord"), t.play("Small"));
    let weak = CardFilter {
        other: true,
        max_power: Some(1),
        ..CardFilter::default()
    };
    let effect = NewEffect {
        lasts: Lasts::EndOfTurn,
        ..while_there(lord, plus(2, 2), group(weak))
    };
    let living = Action::Link {
        effect: effect.clone(),
    };
    assert!(t.act(A, living).is_err());
    t.link(
        A,
        NewEffect {
            snapshot: true,
            ..effect
        },
    );
    assert_eq!(t.pt(small), (3, 3));
}

#[test]
fn an_effect_in_force_is_changed_without_ending_it() {
    let mut t = table(
        vec![elf("Lord"), elf("One"), elf("Two")],
        vec![elf("Theirs")],
    );
    let (lord, one, two) = (t.play("Lord"), t.play("One"), t.play("Two"));
    let given = NewEffect {
        offer: Some(0),
        ..while_there(lord, plus(1, 1), group(other_elves()))
    };
    let first = t.link(A, given.clone());
    let second = t.link(A, while_there(lord, plus(1, 0), group(other_elves())));
    t.ok(
        A,
        Action::LinkPause {
            id: first,
            value: true,
        },
    );
    // Only the ones with power 2 or less now, counted without what this same effect gives.
    let weak = CardFilter {
        max_power: Some(2),
        ..other_elves()
    };
    let changed = NewEffect {
        offer: None,
        snapshot: true,
        ..while_there(lord, plus(3, 3), group(weak))
    };
    let edit = |effect: &NewEffect| Action::LinkEdit {
        id: first,
        effect: effect.clone(),
    };
    t.ok(A, edit(&changed));
    let e = t.p().linked[0].clone();
    assert_eq!((e.id, e.paused, e.offer), (first, true, Some(0)));
    assert_eq!(t.p().linked[1].id, second, "it keeps its place");
    assert_eq!(
        e.to,
        Targets::Cards {
            cards: vec![one, two]
        }
    );
    t.ok(
        A,
        Action::LinkPause {
            id: first,
            value: false,
        },
    );
    assert_eq!(t.pt(one), (5, 4));
    // Changed again while it counts: its own +3/+3 leaves nobody out.
    let again = edit(&changed);
    t.ok(A, again.clone());
    assert_eq!(t.pt(two), (5, 4));
    // It does not change where it comes from, nor is it asked for something that makes no sense.
    let elsewhere = NewEffect {
        source: Some(one),
        ..given.clone()
    };
    let nothing = NewEffect {
        gives: Gives::default(),
        ..given.clone()
    };
    for bad in [&elsewhere, &nothing] {
        assert_eq!(t.act(A, edit(bad)).err(), Some(Rejection::NotAllowed));
    }
    t.undo(A);
    t.undo(A);
    t.ok(A, edit(&given));
    assert_eq!(t.p().linked[0].to, group(other_elves()));
}

#[test]
fn what_outlives_its_source_can_still_be_changed() {
    let mut t = table(vec![elf("Mage"), elf("One")], vec![]);
    let (mage, one) = (t.play("Mage"), t.play("One"));
    let until_end = NewEffect {
        lasts: Lasts::EndOfTurn,
        ..while_there(mage, plus(2, 2), Targets::Cards { cards: vec![one] })
    };
    let id = t.link(A, until_end.clone());
    t.send(mage, Zone::Graveyard);
    let edit = |effect: NewEffect| Action::LinkEdit { id, effect };
    t.ok(
        A,
        edit(NewEffect {
            gives: plus(4, 4),
            ..until_end.clone()
        }),
    );
    assert_eq!(t.pt(one), (5, 5));
    let while_source = NewEffect {
        lasts: Lasts::WhileSource,
        ..until_end
    };
    assert!(t.act(A, edit(while_source)).is_err(), "it is gone");
}

#[test]
fn a_group_is_chosen_by_its_power_or_its_toughness() {
    let mut t = table(vec![elf("Lord"), elf("Wall"), elf("Ogre")], vec![]);
    let (lord, wall, ogre) = (t.play("Lord"), t.play("Wall"), t.play("Ogre"));
    for (card, value) in [(wall, (0, 4)), (ogre, (4, 4))] {
        t.ok(
            A,
            Action::SetPt {
                cards: vec![card],
                row: table_engine::action::PtRow::Fixed,
                value: Some(value),
            },
        );
    }
    let reach = |t: &T, f: CardFilter| {
        let e = while_there(lord, plus(0, 0), group(CardFilter { other: true, ..f }));
        linked::would_reach(t.p(), A, &e)
    };
    let small = CardFilter {
        max_power: Some(1),
        max_toughness: Some(1),
        ..CardFilter::default()
    };
    // Tetsuko: a 0/4 has power 1 or less, and that is enough.
    let either = CardFilter {
        power_or_toughness: true,
        ..small.clone()
    };
    assert_eq!(reach(&t, either), [wall]);
    assert!(reach(&t, small).is_empty(), "both at once, none");
    let tough = CardFilter {
        min_toughness: Some(4),
        ..CardFilter::default()
    };
    assert_eq!(reach(&t, tough.clone()), [wall, ogre]);
    // «One is enough» with only one asked for is that one.
    let alone = CardFilter {
        power_or_toughness: true,
        ..tough
    };
    assert_eq!(reach(&t, alone), [wall, ogre]);
}

#[test]
fn next_untap_of_a_group_is_of_the_ones_there_now() {
    let mut t = table(
        vec![elf("Wall")],
        vec![elf("First"), elf("Second"), elf("Later")],
    );
    let w = t.play("Wall");
    let theirs = [t.play("First"), t.play("Second")];
    let filter = CardFilter {
        whose: table_engine::linked::Whose::Opponents,
        types: vec!["Creature".into()],
        ..CardFilter::default()
    };
    let gives = Gives {
        no_untap: true,
        ..Gives::default()
    };
    let effect = NewEffect {
        lasts: Lasts::NextUntap,
        ..while_there(w, gives, group(filter))
    };
    // A living group cannot say who has already skipped it.
    let living = Action::Link {
        effect: effect.clone(),
    };
    assert!(t.act(A, living).is_err());
    t.link(
        A,
        NewEffect {
            snapshot: true,
            ..effect
        },
    );
    let later = t.play("Later");
    let mut cards = theirs.to_vec();
    cards.push(later);
    t.ok(
        A,
        Action::Tap {
            cards,
            tapped: true,
        },
    );
    t.ok(A, Action::PassTurn);
    assert!(theirs.iter().all(|c| t.p().cards[c].tapped));
    assert!(!t.p().cards[&later].tapped, "it was not there");
}

// ── What it holds ──

fn hold(source: CardId, card: CardId, kind: HoldKind) -> Action {
    Action::HoldCards {
        source: Some(source),
        cards: vec![card],
        kind,
        lasts: Lasts::WhileSource,
    }
}

#[test]
fn what_is_exiled_until_it_leaves_is_offered_back() {
    let mut t = online(vec![elf("Priest")], vec![elf("Theirs")]);
    let (p, x) = (t.play("Priest"), t.play("Theirs"));
    t.ok(A, hold(p, x, HoldKind::Exile));
    assert!(t.zone_of(x).is(Zone::Exile));
    t.undo(A);
    assert!(t.zone_of(x).is_battlefield(), "one event, one undo");
    assert!(t.p().holds.is_empty());
    t.ok(A, hold(p, x, HoldKind::Exile));
    t.send(p, Zone::Graveyard);
    let h = t.p().holds[0].clone();
    assert!(h.released);
    assert!(t.zone_of(x).is(Zone::Exile), "nothing moves by itself");
    // Its owner may take it back, also online.
    t.ok(
        B,
        Action::ReleaseHold {
            id: h.id,
            back: true,
        },
    );
    assert_eq!(t.zone_of(x), ZoneRef::from(B, Zone::Battlefield));
    assert!(t.p().holds.is_empty());
}

#[test]
fn an_exiled_card_that_goes_elsewhere_is_no_longer_held_and_a_token_never_is() {
    let mut t = table(vec![elf("Priest")], vec![elf("Theirs")]);
    let (p, x) = (t.play("Priest"), t.play("Theirs"));
    t.ok(A, hold(p, x, HoldKind::Exile));
    t.send(x, Zone::Hand);
    assert!(t.p().holds.is_empty());
    t.send(x, Zone::Battlefield);
    t.ok(B, Action::TokenCopy { cards: vec![x] });
    let token = t.p().cards.values().find(|c| c.is_token).unwrap().id;
    t.ok(A, hold(p, token, HoldKind::Exile));
    assert!(t.p().holds.is_empty() && !t.p().cards.contains_key(&token));
}

#[test]
fn what_is_controlled_while_it_is_there_goes_back_by_itself() {
    let mut t = online(vec![elf("Thief")], vec![elf("Theirs")]);
    let (p, x) = (t.play("Thief"), t.play("Theirs"));
    t.ok(A, hold(p, x, HoldKind::Control));
    assert_eq!(t.p().cards[&x].controller, A);
    // It does not go back at the end of the turn.
    t.ok(A, Action::PassTurn);
    assert_eq!(t.p().cards[&x].controller, A);
    t.send(p, Zone::Graveyard);
    assert_eq!(t.p().cards[&x].controller, B);
    assert!(t.p().holds.is_empty());
}

#[test]
fn stealing_what_was_stolen_goes_back_in_a_chain() {
    let three = || {
        let mut c = config(3);
        c.options.others_battlefield_protected = false;
        let mut t = table_with(
            c,
            vec![vec![elf("X")], vec![elf("Thief1")], vec![elf("Thief2")]],
        );
        let (x, t1, t2) = (t.play("X"), t.play("Thief1"), t.play("Thief2"));
        t.ok(B, hold(t1, x, HoldKind::Control));
        t.ok(PlayerId(2), hold(t2, x, HoldKind::Control));
        assert_eq!(t.p().cards[&x].controller, PlayerId(2));
        (t, x, t1, t2)
    };
    // The last one ends first: back to the first thief, and then to its owner.
    let (mut t, x, t1, t2) = three();
    t.send(t2, Zone::Graveyard);
    assert_eq!(t.p().cards[&x].controller, B);
    t.send(t1, Zone::Graveyard);
    assert_eq!(t.p().cards[&x].controller, A);
    // The first one ends first: nothing moves, and then straight to its owner.
    let (mut t, x, t1, t2) = three();
    t.send(t1, Zone::Graveyard);
    assert_eq!(t.p().cards[&x].controller, PlayerId(2));
    t.send(t2, Zone::Graveyard);
    assert_eq!(t.p().cards[&x].controller, A);
}

// ── Deaths, combat, permissions ──

#[test]
fn who_is_left_without_toughness_waits_for_the_graveyard() {
    let (mut t, a, one, e) = archdruid();
    t.ok(
        A,
        Action::Counter {
            cards: vec![one],
            kind: "-1/-1".into(),
            delta: 1,
        },
    );
    assert_eq!(t.pt(one), (1, 1));
    assert!(t.p().combat_deaths.is_empty());
    t.ok(A, Action::LinkPause { id: e, value: true });
    assert_eq!(t.p().combat_deaths, vec![one]);
    t.ok(
        A,
        Action::LinkPause {
            id: e,
            value: false,
        },
    );
    assert!(t.p().combat_deaths.is_empty(), "it was only paused");
    t.send(a, Zone::Graveyard);
    assert_eq!(t.p().combat_deaths, vec![one]);
    assert!(t.zone_of(one).is_battlefield(), "nothing moves by itself");
    t.undo(A);
    assert!(t.p().combat_deaths.is_empty());
}

#[test]
fn an_unknown_toughness_is_not_a_death() {
    let mut t = table(
        vec![
            elf("Lord"),
            card("Star", "Creature — Elf", Some(("*", "*"))),
        ],
        vec![],
    );
    let (l, star) = (t.play("Lord"), t.play("Star"));
    let e = t.link(
        A,
        while_there(l, plus(1, 1), Targets::Cards { cards: vec![star] }),
    );
    t.ok(A, Action::Unlink { ids: vec![e] });
    assert!(t.p().combat_deaths.is_empty());
}

#[test]
fn combat_counts_what_is_linked() {
    let (mut t, a, one, _) = archdruid();
    t.link(
        A,
        while_there(
            a,
            Gives {
                traits: vec!["Lifelink".into()],
                player_effects: vec!["Double damage".into()],
                ..Gives::default()
            },
            group(other_elves()),
        ),
    );
    t.ok(
        A,
        Action::Arrow {
            from: Endpoint::Card(one),
            to: Endpoint::Player(B),
            kind: ArrowKind::Attack,
        },
    );
    let f = propose(t.p()).unwrap().fights.remove(0);
    assert_eq!(f.outcome.hits[0].life, 4, "(1 + 1) doubled");
    assert_eq!(f.outcome.gains, vec![(A, 4)]);
    t.send(a, Zone::Graveyard);
    let f = propose(t.p()).unwrap().fights.remove(0);
    assert_eq!(f.outcome.hits[0].life, 1);
    assert!(f.outcome.gains.is_empty());
}

#[test]
fn online_each_one_manages_their_own() {
    let mut t = online(vec![elf("Lord")], vec![elf("Theirs"), elf("Lord2")]);
    let (l, x) = (t.play("Lord"), t.play("Theirs"));
    let l2 = t.play("Lord2");
    let theirs = || Targets::Cards { cards: vec![x] };
    // From someone else's card, no; onto someone else's card, yes.
    assert_eq!(
        t.act(
            A,
            Action::Link {
                effect: while_there(l2, plus(1, 1), theirs())
            }
        ),
        Err(Rejection::NotPermitted)
    );
    let e = t.link(A, while_there(l, plus(-1, -1), theirs()));
    assert_eq!(t.pt(x), (0, 0));
    for a in [
        Action::Unlink { ids: vec![e] },
        Action::LinkPause { id: e, value: true },
        Action::LinkTargets {
            id: e,
            add: vec![l2],
            remove: vec![],
        },
    ] {
        assert_eq!(t.act(B, a), Err(Rejection::NotPermitted));
    }
    // Their own card they may always take out.
    t.ok(
        B,
        Action::LinkTargets {
            id: e,
            add: vec![],
            remove: vec![x],
        },
    );
    assert_eq!(t.pt(x), (1, 1));
}

#[test]
fn what_makes_no_sense_is_refused() {
    let mut t = table(vec![elf("Lord")], vec![]);
    let l = t.play("Lord");
    let mine = || group(CardFilter::default());
    let counter = |kind: &str| Gives {
        counters: [(kind.to_string(), 1)].into(),
        ..Gives::default()
    };
    for bad in [
        while_there(l, Gives::default(), mine()),
        while_there(l, counter("+1/+1"), mine()),
        while_there(l, plus(1, 1), Targets::Cards { cards: vec![] }),
        while_there(l, plus(1, 1), Targets::Nobody),
        NewEffect {
            source: None,
            ..while_there(l, plus(1, 1), mine())
        },
        NewEffect {
            lasts: Lasts::NextUntap,
            ..while_there(l, plus(1, 1), mine())
        },
    ] {
        let what = format!("{bad:?}");
        assert!(t.act(A, Action::Link { effect: bad }).is_err(), "{what}");
    }
    t.link(A, while_there(l, counter("everything"), mine()));
    let hand = t.p().zone(&ZoneRef::from(A, Zone::Hand))[0];
    assert!(t
        .act(
            A,
            Action::Link {
                effect: while_there(hand, plus(1, 1), mine())
            }
        )
        .is_err());
}

#[test]
fn the_view_says_what_each_card_has_and_from_whom() {
    let (mut t, a, one, e) = archdruid();
    let v = view(t.p(), Viewer::Player(B));
    let c = v.cards.iter().find(|c| c.id == one).unwrap();
    assert_eq!(c.linked.len(), 1);
    assert_eq!((c.linked[0].source, c.linked[0].power), (Some(a), 1));
    assert!(v.general.linked[0].active);
    t.ok(A, Action::LinkPause { id: e, value: true });
    let v = view(t.p(), Viewer::Player(B));
    assert!(!v.general.linked[0].active);
}

// ── Paired creatures (Soulbond, catalogue 17) ──

/// A creature with Soulbond that gives +N/+N to both.
fn bonded(name: &str, n: i32) -> TableCard {
    let mut c = card(name, "Creature — Human Soldier", Some(("2", "2")));
    c.origin.info.offers = vec![EffectOffer {
        text: "As long as this creature is paired…".into(),
        face: 0,
        when: OfferWhen::Enters,
        does: OfferDoes::Effect {
            gives: Gives {
                power: Some(Amount::fixed(n)),
                toughness: Some(Amount::fixed(n)),
                ..Gives::default()
            },
            to: Targets::Pair,
            lasts: Lasts::WhileSource,
            condition: None,
            snapshot: false,
        },
        choose_type: false,
    }];
    c
}

fn pair(card: CardId, with: CardId) -> Action {
    Action::Pair { card, with }
}

#[test]
fn a_pair_gets_what_either_gives_and_loses_it_when_one_leaves() {
    let mut t = table(
        vec![bonded("Soul", 2), bonded("Mate", 1), elf("Third")],
        vec![],
    );
    let (soul, mate, third) = (t.play("Soul"), t.play("Mate"), t.play("Third"));
    assert_eq!(t.pt(soul), (2, 2), "alone it gets nothing");
    t.ok(A, pair(soul, mate));
    assert_eq!(linked::pairs::partner(t.p(), mate), Some(soul));
    // What each of the two gives reaches both.
    assert_eq!((t.pt(soul), t.pt(mate)), ((5, 5), (5, 5)));
    // Only one partner, never itself.
    assert_eq!(t.act(A, pair(soul, third)), Err(Rejection::NotAllowed));
    assert_eq!(t.act(A, pair(third, third)), Err(Rejection::NotAllowed));
    t.send(mate, Zone::Graveyard);
    assert!(t.p().pairs.is_empty() && t.p().linked.is_empty());
    assert_eq!(t.pt(soul), (2, 2));
    // It comes back: it is another object, not paired until someone says so.
    t.send(mate, Zone::Battlefield);
    assert_eq!(linked::pairs::partner(t.p(), soul), None);
    t.ok(A, pair(soul, third));
    assert_eq!(t.pt(third), (3, 3));
    t.ok(A, Action::Unpair { card: third });
    assert_eq!((t.pt(soul), t.pt(third)), ((2, 2), (1, 1)));
    assert_eq!(
        t.act(A, Action::Unpair { card: third }),
        Err(Rejection::NotFound)
    );
}

#[test]
fn a_pair_ends_when_control_changes_or_one_is_not_a_creature_or_phases_out() {
    let forest = || card("Forest", "Land — Forest", None);
    let mut t = table(vec![bonded("Soul", 1), elf("Mate"), forest()], vec![]);
    let (soul, mate, land) = (t.play("Soul"), t.play("Mate"), t.play("Forest"));
    assert_eq!(t.act(A, pair(soul, land)), Err(Rejection::NotAllowed));
    t.ok(A, pair(soul, mate));
    t.ok(
        B,
        Action::TakeControl {
            cards: vec![mate],
            until_end_of_turn: true,
        },
    );
    assert!(t.p().pairs.is_empty());
    assert_eq!(t.act(A, pair(soul, mate)), Err(Rejection::NotAllowed));
    // An animated land is a creature while it is one.
    let fixed = |value| Action::SetPt {
        cards: vec![land],
        row: table_engine::action::PtRow::Fixed,
        value,
    };
    t.ok(A, fixed(Some((3, 3))));
    t.ok(A, pair(soul, land));
    assert_eq!(t.p().pairs, vec![(soul, land)]);
    t.ok(A, fixed(None));
    assert!(t.p().pairs.is_empty() && t.p().linked.is_empty());
}

#[test]
fn the_toughness_a_pair_gave_is_missed() {
    let mut t = table(vec![bonded("Soul", 2), elf("Mate")], vec![]);
    let (soul, mate) = (t.play("Soul"), t.play("Mate"));
    t.ok(A, pair(soul, mate));
    t.ok(
        A,
        Action::Counter {
            cards: vec![mate],
            kind: "-1/-1".into(),
            delta: 2,
        },
    );
    assert!(t.p().combat_deaths.is_empty());
    t.send(soul, Zone::Exile);
    assert_eq!(t.p().combat_deaths, vec![mate]);
}

#[test]
fn undoing_a_pair_undoes_all_of_it() {
    let mut t = table(vec![bonded("Soul", 2), elf("Mate")], vec![]);
    let (soul, mate) = (t.play("Soul"), t.play("Mate"));
    t.ok(A, pair(soul, mate));
    t.ok(A, Action::Undo { until: None });
    assert!(t.p().pairs.is_empty() && t.p().linked.is_empty());
}

#[test]
fn online_only_ones_own_creatures_are_paired() {
    let mut t = online(vec![bonded("Soul", 2), elf("Mate")], vec![elf("Theirs")]);
    let (soul, mate, theirs) = (t.play("Soul"), t.play("Mate"), t.play("Theirs"));
    assert_eq!(t.act(B, pair(soul, mate)), Err(Rejection::NotPermitted));
    assert!(t.act(A, pair(soul, theirs)).is_err());
    t.ok(A, pair(soul, mate));
    // Everyone sees it.
    for v in [Viewer::Player(B), Viewer::Spectator] {
        assert_eq!(view(t.p(), v).general.pairs, vec![(soul, mate)]);
    }
}

#[test]
fn of_a_pile_of_tokens_one_is_paired() {
    let mut t = table(vec![bonded("Soul", 2)], vec![]);
    let soul = t.play("Soul");
    t.ok(
        A,
        Action::CreateToken {
            from: TokenSource::Free {
                name: "Elf".into(),
                power: Some("1".into()),
                toughness: Some("1".into()),
                colors: vec!['G'],
            },
            amount: 4,
            pile: true,
            pos: None,
        },
    );
    let pile = t.p().cards.values().find(|c| c.amount == 4).unwrap().id;
    t.ok(A, pair(soul, pile));
    let one = linked::pairs::partner(t.p(), soul).unwrap();
    assert_ne!(one, pile);
    assert_eq!(
        (t.p().cards[&pile].amount, t.p().cards[&one].amount),
        (3, 1)
    );
    assert_eq!((t.pt(pile), t.pt(one)), ((1, 1), (3, 3)));
}
