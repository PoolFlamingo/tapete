//! `Opciones::campo_ajeno_protegido` (red): en el campo solo se toca lo que se
//! controla; lo de otro se coge con `TomarControl` y, ya suyo, no lo toca su
//! dueño. Cementerio, exilio y pila siguen abiertos. Apagado, todo igual.

mod common;

use common::*;
use mesa::action::*;
use mesa::model::*;
use mesa::setup::initialize;
use mesa::{CardId, Log, PlayerId, Rejection, Rng, UndoMode};

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

struct Bench {
    r: Log,
    random: Rng,
}

impl Bench {
    /// Dos jugadores con su mano, con la protección encendida o no.
    fn new_card(protegido: bool) -> Self {
        let mut cfg = config(2);
        cfg.options.others_battlefield_protected = protegido;
        let mut r = Log::new_card(
            initialize("p".into(), cfg, 1234, 1_000).unwrap(),
            UndoMode::Unlimited,
        );
        let mut random = Rng::new(99);
        for j in [ME, OTHER] {
            r.process(
                &Intent {
                    actor: j,
                    action: Action::KeepHand { to_bottom: vec![] },
                },
                &mut random,
                2_000,
            )
            .unwrap();
        }
        Bench { r, random }
    }

    fn how(&mut self, actor: PlayerId, accion: Action) -> Result<(), Rejection> {
        let t = 10_000 + self.r.game().seq;
        self.r
            .process(
                &Intent {
                    actor,
                    action: accion,
                },
                &mut self.random,
                t,
            )
            .map(|_| ())
    }

    /// Una carta de la mano de `j` al campo de `j`.
    fn put_on_battlefield(&mut self, j: PlayerId) -> CardId {
        let id = self.r.game().zone(&ZoneRef::from(j, Zone::Hand))[0];
        self.move_card(j, id, Zone::Battlefield).unwrap();
        id
    }

    fn move_card(&mut self, actor: PlayerId, id: CardId, a: Zone) -> Result<(), Rejection> {
        self.how(
            actor,
            Action::Move {
                cards: vec![id],
                to: Destination {
                    zone: DestinationZone::Owned(a),
                    player: None,
                    position: Position::Top,
                },
                how: None,
            },
        )
    }

    fn tap(&mut self, actor: PlayerId, id: CardId) -> Result<(), Rejection> {
        self.how(
            actor,
            Action::Tap {
                cards: vec![id],
                tapped: true,
            },
        )
    }

    fn controls(&self, id: CardId) -> PlayerId {
        self.r.game().cards[&id].controller
    }
}

#[test]
fn others_battlefield_is_closed_online() {
    let mut b = Bench::new_card(true);
    let suya = b.put_on_battlefield(OTHER);
    assert_eq!(b.tap(ME, suya), Err(Rejection::NotPermitted));
    assert_eq!(
        b.move_card(ME, suya, Zone::Graveyard),
        Err(Rejection::NotPermitted)
    );
    // Lo suyo, sí.
    b.tap(OTHER, suya).unwrap();
    // Y lo mío, también.
    let mia = b.put_on_battlefield(ME);
    b.tap(ME, mia).unwrap();
}

#[test]
fn taking_control_opens_card_and_closes_owner() {
    let mut b = Bench::new_card(true);
    let suya = b.put_on_battlefield(OTHER);
    b.how(
        ME,
        Action::TakeControl {
            cards: vec![suya],
            until_end_of_turn: false,
        },
    )
    .unwrap();
    assert_eq!(b.controls(suya), ME);
    // Ya es mía: la toco yo y su dueño no.
    b.tap(ME, suya).unwrap();
    assert_eq!(b.tap(OTHER, suya), Err(Rejection::NotPermitted));
    // Para recuperarla, el dueño la toma de vuelta (queda en el registro).
    b.how(
        OTHER,
        Action::TakeControl {
            cards: vec![suya],
            until_end_of_turn: false,
        },
    )
    .unwrap();
    assert_eq!(b.controls(suya), OTHER);
}

#[test]
fn graveyard_and_exile_stay_open() {
    let mut b = Bench::new_card(true);
    let suya = b.put_on_battlefield(OTHER);
    b.move_card(OTHER, suya, Zone::Graveyard).unwrap();
    // Reanimarla desde su cementerio, a mi campo.
    b.move_card(ME, suya, Zone::Battlefield).unwrap();
    assert_eq!(b.controls(suya), ME);
    // Y exiliar la de su cementerio.
    let otra = b.put_on_battlefield(OTHER);
    b.move_card(OTHER, otra, Zone::Graveyard).unwrap();
    b.move_card(ME, otra, Zone::Exile).unwrap();
}

#[test]
fn off_keeps_previous_behavior() {
    let mut b = Bench::new_card(false);
    let suya = b.put_on_battlefield(OTHER);
    b.tap(ME, suya).unwrap();
    b.move_card(ME, suya, Zone::Graveyard).unwrap();
}

#[test]
fn saved_game_without_option_loads_it_off() {
    let mut v = serde_json::to_value(config(2).options).unwrap();
    v.as_object_mut().unwrap().remove("campoAjenoProtegido");
    let o: mesa::format::Options = serde_json::from_value(v).unwrap();
    assert!(!o.others_battlefield_protected);
}

#[test]
fn cannot_untap_or_arrange_a_closed_battlefield() {
    let por = |accion: Action| Action::PerPlayer {
        player: OTHER,
        action: Box::new(accion),
    };
    let mut b = Bench::new_card(true);
    b.put_on_battlefield(OTHER);
    assert_eq!(
        b.how(ME, por(Action::UntapAll)),
        Err(Rejection::NotPermitted)
    );
    assert_eq!(
        b.how(ME, por(Action::Arrange)),
        Err(Rejection::NotPermitted)
    );
    // Lo suyo, su dueño sí; y sin la protección, cualquiera (una mesa local).
    assert!(b.how(OTHER, Action::UntapAll).is_ok());
    let mut b = Bench::new_card(false);
    b.put_on_battlefield(OTHER);
    assert!(b.how(ME, por(Action::UntapAll)).is_ok());
    assert!(b.how(ME, por(Action::Arrange)).is_ok());
}
