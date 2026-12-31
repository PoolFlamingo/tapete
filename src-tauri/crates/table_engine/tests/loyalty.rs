//! The loyalty abilities: what using one does, once per planeswalker and turn.

mod common;

use common::*;
use table_engine::action::*;
use table_engine::loyalty::{loyalty_of, LoyaltyText, TokenSpec};
use table_engine::{CardId, Log, PlayerId, Rejection, Rng, UndoMode};

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

struct Bench {
    r: Log,
    random: Rng,
}

impl Bench {
    fn new_table() -> Self {
        let (r, random) = started(2, UndoMode::Unlimited);
        Bench { r, random }
    }

    fn how(&mut self, actor: PlayerId, action: Action) -> Result<(), Rejection> {
        let t = 10_000 + self.r.game().seq;
        self.r
            .process(&Intent { actor, action }, &mut self.random, t)
            .map(|_| ())
    }

    fn ok(&mut self, action: Action) {
        let shown = format!("{action:?}");
        if let Err(e) = self.how(ME, action) {
            panic!("{shown}: {e:?}");
        }
    }

    /// Creates a planeswalker of `loyalty` for `player`, with something in its text.
    fn walker(&mut self, player: PlayerId, loyalty: &str, text: Option<LoyaltyText>) -> CardId {
        let mut o = origin("Nahiri", "Legendary Planeswalker — Nahiri", 5);
        o.info.loyalty = Some(loyalty.into());
        o.info.loyalty_text = text;
        self.how(
            player,
            Action::CreateToken {
                from: TokenSource::Card { origin: o },
                amount: 1,
                pile: false,
                pos: None,
            },
        )
        .unwrap();
        *self.r.game().cards.keys().next_back().unwrap()
    }

    fn loyalty(&self, id: CardId) -> i32 {
        loyalty_of(&self.r.game().cards[&id])
    }

    fn life(&self, j: PlayerId) -> i32 {
        self.r.game().player(j).unwrap().life
    }

    fn tokens(&self) -> usize {
        self.r
            .game()
            .cards
            .values()
            .filter(|c| c.origin.name == "Kor Soldier")
            .count()
    }
}

fn soldier() -> TokenSpec {
    TokenSpec {
        name: "Kor Soldier".into(),
        kind: "Token Creature — Kor Soldier".into(),
        power: Some("1".into()),
        toughness: Some("1".into()),
        colors: vec!['W'],
        ..TokenSpec::default()
    }
}

fn use_it(card: CardId, change: i32, does: Vec<Action>) -> Action {
    Action::Loyalty {
        card,
        change,
        text: "Something.".into(),
        does,
        anyway: false,
    }
}

fn anyway(a: Action) -> Action {
    match a {
        Action::Loyalty {
            card,
            change,
            text,
            does,
            ..
        } => Action::Loyalty {
            card,
            change,
            text,
            does,
            anyway: true,
        },
        a => a,
    }
}

const PASS: Action = Action::PassTurn;
const UNDO: Action = Action::Undo { until: None };

#[test]
fn everything_an_ability_does_is_one_event_and_one_undo() {
    let mut b = Bench::new_table();
    let n = b.walker(ME, "3", None);
    let before = (b.life(ME), b.life(OTHER));
    b.ok(use_it(
        n,
        2,
        vec![
            Action::CreateToken {
                from: TokenSource::Card {
                    origin: soldier().plain(),
                },
                amount: 1,
                pile: false,
                pos: None,
            },
            Action::LifeToAll {
                delta: -1,
                opponents_only: true,
            },
            Action::Life {
                player: ME,
                delta: 1,
            },
        ],
    ));
    assert_eq!((b.loyalty(n), b.tokens()), (5, 1));
    assert_eq!((b.life(ME), b.life(OTHER)), (before.0 + 1, before.1 - 1));
    b.ok(UNDO);
    assert_eq!((b.loyalty(n), b.tokens()), (3, 0));
    assert_eq!((b.life(ME), b.life(OTHER)), before);
    // Undone, it can be used again.
    b.ok(use_it(n, 2, vec![]));
}

#[test]
fn once_per_planeswalker_and_turn_unless_the_player_insists() {
    let mut b = Bench::new_table();
    let (n, m) = (b.walker(ME, "3", None), b.walker(ME, "4", None));
    b.ok(use_it(n, 2, vec![]));
    assert_eq!(b.how(ME, use_it(n, 2, vec![])), Err(Rejection::LoyaltyUsed));
    // Another one of mine has its own.
    b.ok(use_it(m, -1, vec![]));
    // The Chain Veil.
    b.ok(anyway(use_it(n, 2, vec![])));
    assert_eq!((b.loyalty(n), b.loyalty(m)), (7, 3));
    // By hand it is only a counter: always.
    b.ok(Action::Counter {
        cards: vec![n],
        kind: "loyalty".into(),
        delta: 1,
    });
    // In someone else's turn, only insisting; in mine again, as always.
    b.ok(PASS);
    assert_eq!(b.how(ME, use_it(n, 1, vec![])), Err(Rejection::OutOfTurn));
    b.ok(anyway(use_it(n, 1, vec![])));
    b.how(OTHER, PASS).unwrap();
    b.ok(use_it(n, 1, vec![]));
    assert_eq!(b.loyalty(n), 10);
}

#[test]
fn its_cost_is_paid_whole_or_it_is_not_used() {
    let mut b = Bench::new_table();
    let n = b.walker(ME, "3", None);
    assert_eq!(b.how(ME, use_it(n, -4, vec![])), Err(Rejection::NotAllowed));
    assert_eq!(
        b.how(ME, anyway(use_it(n, -4, vec![]))),
        Err(Rejection::NotAllowed)
    );
    // Down to 0 it waits for its controller, who sends it to the graveyard.
    b.ok(use_it(n, -3, vec![]));
    assert_eq!(b.r.game().combat_deaths, [n]);
}

#[test]
fn with_sanctum_lurker_it_stays_at_zero() {
    let mut b = Bench::new_table();
    let n = b.walker(ME, "3", None);
    b.walker(
        ME,
        "1",
        Some(LoyaltyText {
            survive_at_zero: true,
            ..LoyaltyText::default()
        }),
    );
    b.ok(use_it(n, -3, vec![]));
    assert!(b.r.game().combat_deaths.is_empty());
    assert_eq!(b.loyalty(n), 0);
    // That of the other player helps only theirs.
    let mut b = Bench::new_table();
    let n = b.walker(ME, "3", None);
    b.walker(
        OTHER,
        "1",
        Some(LoyaltyText {
            survive_at_zero: true,
            ..LoyaltyText::default()
        }),
    );
    b.ok(use_it(n, -3, vec![]));
    assert_eq!(b.r.game().combat_deaths, [n]);
}

#[test]
fn an_ability_is_made_only_of_what_it_may_do() {
    let mut b = Bench::new_table();
    let n = b.walker(ME, "3", None);
    for a in [
        Action::Shuffle,
        Action::PassTurn,
        Action::Undo { until: None },
        use_it(n, 1, vec![]),
        Action::PerPlayer {
            player: OTHER,
            action: Box::new(Action::Draw { n: 1 }),
        },
    ] {
        assert_eq!(b.how(ME, use_it(n, 1, vec![a])), Err(Rejection::NotAllowed));
    }
    assert_eq!(b.loyalty(n), 3);
}

#[test]
fn nobody_uses_someone_elses_planeswalker() {
    let mut b = Bench::new_table();
    let n = b.walker(OTHER, "3", None);
    for a in [use_it(n, 1, vec![]), anyway(use_it(n, 1, vec![]))] {
        assert_eq!(b.how(ME, a), Err(Rejection::NotPermitted));
    }
}

#[test]
fn the_token_of_the_deck_is_known_by_what_it_is() {
    let spec = soldier();
    let mut o = spec.plain();
    // A printed name in another language.
    o.name = "Soldado kor".into();
    assert!(spec.is(&o));
    let mut black = o.clone();
    black.info.colors = vec!['B'];
    assert!(!spec.is(&black));
    let mut flying = o.clone();
    flying.info.keywords = vec!["Flying".into()];
    assert!(!spec.is(&flying));
    let mut large = o;
    large.info.power = Some("2".into());
    assert!(!spec.is(&large));
}
