//! **Piles keep what each token has** (catalogue 21): alike, they are one card that counts for
//! several; if not, each one stays under the base just as it is, and comes out of the pile the
//! same way it went in.

mod common;

use common::*;
use table_engine::action::{Action, Actor, Change, Event, Intent, PtRow, TokenSource};
use table_engine::linked::{self, Amount, Gives, Lasts, NewEffect, Targets};
use table_engine::model::{Card, Endpoint, Game, Zone, ZoneRef};
use table_engine::setup::initialize;
use table_engine::{apply, CardId, Log, PlayerId, Rejection, Rng, UndoMode};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

struct T {
    r: Log,
    random: Rng,
    t: u64,
}

fn table() -> T {
    let r = Log::new_card(
        initialize("p".into(), config(3), 7, 1_000).unwrap(),
        UndoMode::Unlimited,
    );
    let mut t = T {
        r,
        random: Rng::new(5),
        t: 2_000,
    };
    for j in 0..3 {
        t.ok(PlayerId(j), Action::KeepHand { to_bottom: vec![] });
    }
    t
}

impl T {
    fn p(&self) -> &Game {
        self.r.game()
    }

    fn act(&mut self, action: Action) -> Result<(), Rejection> {
        self.as_player(A, action)
    }

    fn as_player(&mut self, actor: PlayerId, action: Action) -> Result<(), Rejection> {
        self.t += 1;
        self.r
            .process(&Intent { actor, action }, &mut self.random, self.t)
            .map(|_| ())
    }

    fn ok(&mut self, actor: PlayerId, action: Action) {
        let what = format!("{action:?}");
        if let Err(e) = self.as_player(actor, action) {
            panic!("{what}: {e:?}");
        }
    }

    /// Cats on the battlefield, one by one or as a pile.
    fn cats(&mut self, amount: u32, pile: bool) -> Vec<CardId> {
        let before = self.field();
        self.ok(
            A,
            Action::CreateToken {
                from: TokenSource::Free {
                    name: "Cat".into(),
                    power: Some("2".into()),
                    toughness: Some("2".into()),
                    colors: vec!['W'],
                },
                amount,
                pile,
                pos: None,
            },
        );
        let mut now = self.field();
        now.retain(|id| !before.contains(id));
        now
    }

    fn field(&self) -> Vec<CardId> {
        self.p().zone(&ZoneRef::from(A, Zone::Battlefield)).to_vec()
    }

    fn c(&self, id: CardId) -> &Card {
        &self.p().cards[&id]
    }

    fn counters(&mut self, card: CardId, n: i32) {
        self.ok(
            A,
            Action::Counter {
                cards: vec![card],
                kind: "+1/+1".into(),
                delta: n,
            },
        );
    }

    fn flying(&mut self, card: CardId) {
        self.ok(
            A,
            Action::KeywordCounter {
                cards: vec![card],
                keyword: "Flying".into(),
                value: true,
            },
        );
    }

    fn pile(&mut self, cards: &[CardId]) {
        self.ok(
            A,
            Action::Pile {
                cards: cards.to_vec(),
                as_they_are: false,
            },
        );
    }

    fn take(&mut self, pile: CardId, n: u32) -> Result<(), Rejection> {
        self.act(Action::TakeFromPile {
            pile,
            n,
            as_they_are: false,
        })
    }

    fn split(&mut self, pile: CardId) {
        self.ok(
            A,
            Action::Detach {
                pile,
                as_they_are: false,
            },
        );
    }

    /// What the loose cards of the battlefield have, one per token: counters and keywords.
    fn has(&self) -> Vec<(i32, usize)> {
        let mut all: Vec<(i32, usize)> = self
            .field()
            .iter()
            .map(|id| self.c(*id))
            .filter(|c| c.is_token)
            .flat_map(|c| {
                let n = c.counters.get("+1/+1").copied().unwrap_or(0);
                vec![(n, c.keywords.len()); c.amount as usize]
            })
            .collect();
        all.sort_unstable();
        all
    }

    fn under(&self, pile: CardId) -> Vec<CardId> {
        let mut ids = self.field();
        ids.retain(|id| self.c(*id).grouped_under == Some(pile));
        ids
    }
}

/// The pile of the case that was lost: +4, +2 and one that flies.
fn three_cats() -> (T, Vec<CardId>) {
    let mut t = table();
    let cats = t.cats(3, false);
    t.counters(cats[0], 4);
    t.counters(cats[1], 2);
    t.flying(cats[2]);
    (t, cats)
}

const THREE: [(i32, usize); 3] = [(0, 1), (2, 0), (4, 0)];

#[test]
fn each_token_comes_out_of_the_pile_with_what_it_had() {
    let (mut t, cats) = three_cats();
    t.pile(&cats);
    assert_eq!(t.under(cats[0]), vec![cats[1], cats[2]]);
    assert_eq!(t.has(), THREE);
    t.split(cats[0]);
    assert_eq!(t.has(), THREE);
    assert!(t.field().iter().all(|id| t.c(*id).grouped_under.is_none()));
    let spots: Vec<_> = cats.iter().map(|id| t.c(*id).pos.unwrap().x).collect();
    assert!(
        spots.windows(2).all(|w| w[1] >= w[0] + 900),
        "side by side and in order, without covering what each one has: {spots:?}"
    );
}

#[test]
fn alike_ones_are_one_card_and_keep_their_counters_when_split() {
    let mut t = table();
    let cats = t.cats(3, false);
    for id in &cats {
        t.counters(*id, 2);
    }
    t.pile(&cats);
    assert_eq!(t.c(cats[0]).amount, 3);
    assert_eq!(t.field().len(), 1);
    t.take(cats[0], 1).unwrap();
    assert_eq!(t.has(), [(2, 0); 3]);
    t.split(cats[0]);
    assert_eq!(t.has(), [(2, 0); 3]);
    assert_eq!(t.field().len(), 3);
}

#[test]
fn two_piles_of_different_ones_join_and_split_whole() {
    let mut t = table();
    let many = t.cats(5, true)[0];
    let others = t.cats(4, true)[0];
    t.counters(others, 1);
    let one = t.cats(1, false)[0];
    t.pile(&[many, others, one]);
    // The loose one is like the five.
    assert_eq!(t.c(many).amount, 6);
    assert_eq!(t.under(many), vec![others]);
    // First, from the ones under it; then, from the base, which always stays.
    t.take(many, 1).unwrap();
    assert_eq!((t.c(many).amount, t.c(others).amount), (6, 3));
    t.take(many, 5).unwrap();
    assert_eq!(t.c(many).amount, 4);
    assert!(t.under(many).is_empty());
    assert_eq!(t.has().iter().filter(|x| x.0 == 1).count(), 4);
    assert_eq!(t.take(many, 4), Err(Rejection::Limit));
    t.split(many);
    assert_eq!(t.take(many, 1), Err(Rejection::EmptyZone));
    assert_eq!(t.has().len(), 10);
}

#[test]
fn a_pile_onto_another_leaves_a_single_one() {
    let (mut t, cats) = three_cats();
    t.pile(&[cats[1], cats[2]]);
    t.pile(&[cats[0], cats[1]]);
    assert_eq!(t.under(cats[0]), vec![cats[1], cats[2]]);
    assert!(t.under(cats[1]).is_empty());
    // And one of those under it can be the base of a new one.
    t.pile(&[cats[2], cats[0]]);
    assert_eq!(t.under(cats[2]), vec![cats[0], cats[1]]);
    assert_eq!(t.has(), THREE);
}

#[test]
fn what_something_points_at_is_not_counted_as_one_more() {
    let mut t = table();
    let cats = t.cats(4, false);
    t.ok(
        A,
        Action::NoteOnCard {
            text: "this one".into(),
            temporary: false,
            private: false,
            card: Some(cats[1]),
        },
    );
    let bond = NewEffect {
        source: None,
        gives: Gives {
            power: Some(Amount::fixed(3)),
            ..Gives::default()
        },
        to: Targets::Cards {
            cards: vec![cats[2]],
        },
        lasts: Lasts::Manual,
        condition: None,
        offer: None,
        snapshot: false,
    };
    t.ok(A, Action::Link { effect: bond });
    t.pile(&cats);
    assert_eq!(t.under(cats[0]), vec![cats[1], cats[2]]);
    assert_eq!(t.c(cats[0]).amount, 2);
    assert_eq!(t.p().notes[0].card, Some(cats[1]));
    let power = |t: &T, id| linked::pt(t.c(id), &linked::applied(t.p())).unwrap().0;
    assert_eq!((power(&t, cats[0]), power(&t, cats[2])), (2, 5));
}

#[test]
fn without_its_base_the_rest_go_on_being_a_pile() {
    let (mut t, cats) = three_cats();
    t.pile(&cats);
    t.ok(
        A,
        Action::SwapPile {
            pile: cats[0],
            delta: -1,
        },
    );
    assert_eq!(t.under(cats[1]), vec![cats[2]]);
    assert_eq!(t.c(cats[1]).grouped_under, None);
}

#[test]
fn a_mixed_pile_attacks_whole_or_in_parts() {
    let (mut t, cats) = three_cats();
    let more = t.cats(2, true)[0];
    t.pile(&[cats[0], cats[1], cats[2], more]);
    let attack = |t: &mut T, parts: &[(Endpoint, u32)]| {
        t.act(Action::AttackFromPile {
            pile: cats[0],
            parts: parts.to_vec(),
            tap: false,
        })
    };
    let (b, c) = (Endpoint::Player(B), Endpoint::Player(PlayerId(2)));
    assert_eq!(attack(&mut t, &[(b, 6)]), Err(Rejection::Limit));
    let sent = |t: &T, e: Endpoint| -> u32 {
        t.p()
            .arrows
            .iter()
            .filter(|f| f.to == e)
            .map(|f| match f.from {
                Endpoint::Card(id) => t.c(id).amount,
                _ => 0,
            })
            .sum()
    };
    attack(&mut t, &[(b, 4), (c, 1)]).unwrap();
    assert_eq!((sent(&t, b), sent(&t, c)), (4, 1));
    attack(&mut t, &[(c, 2)]).unwrap();
    assert_eq!((sent(&t, b), sent(&t, c)), (0, 3));
    let mut all = THREE.to_vec();
    all.extend([(0, 0), (0, 0)]);
    all.sort_unstable();
    assert_eq!(t.has(), all);
}

#[test]
fn a_fixed_size_and_being_tapped_are_kept_and_undo_puts_it_back() {
    let mut t = table();
    let cats = t.cats(3, false);
    t.ok(
        A,
        Action::SetPt {
            cards: vec![cats[1]],
            row: PtRow::Fixed,
            value: Some((7, 7)),
        },
    );
    t.ok(
        A,
        Action::Tap {
            cards: vec![cats[2]],
            tapped: true,
        },
    );
    let before = t.p().cards.clone();
    t.pile(&cats);
    t.split(cats[0]);
    assert_eq!(t.c(cats[1]).pt.fixed, Some((7, 7)));
    assert!(t.c(cats[2]).tapped && !t.c(cats[0]).tapped);
    for _ in 0..2 {
        t.ok(A, Action::Undo { until: None });
    }
    assert_eq!(t.p().cards, before);
}

/// The events of earlier catalogues say nothing of it and do what they did, or the saved games
/// would stop matching.
#[test]
fn an_event_of_an_earlier_catalogue_still_counts_them_as_the_first_one() {
    let (t, cats) = three_cats();
    let event = |p: &Game, action: &str| -> Event {
        Event {
            seq: p.seq + 1,
            actor: Actor::Player(A),
            t_ms: 9_000,
            change: Change::Action {
                action: serde_json::from_str(action).unwrap(),
                random: None,
                dealt_damage: Vec::new(),
                ghosts: None,
            },
        }
    };
    let pile = format!(
        r#"{{"type":"pile","cards":[{},{},{}]}}"#,
        cats[0].0, cats[1].0, cats[2].0
    );
    let mut p = t.p().clone();
    let ev = event(&p, &pile);
    apply(&mut p, &ev).unwrap();
    assert_eq!(p.cards[&cats[0]].amount, 3);
    assert!(!p.cards.contains_key(&cats[1]));
    let split = format!(r#"{{"type":"detach","pile":{}}}"#, cats[0].0);
    let ev = event(&p, &split);
    apply(&mut p, &ev).unwrap();
    let with: Vec<i32> = p
        .cards
        .values()
        .filter(|c| c.is_token)
        .map(|c| c.counters.get("+1/+1").copied().unwrap_or(0))
        .collect();
    assert_eq!(with, [4, 0, 0]);
}
