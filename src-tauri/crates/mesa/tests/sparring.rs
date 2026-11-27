//! El sparring con partidas simuladas: un guion de jugadas (una tierra por
//! ronda, los hechizos que dé el maná, pasar el turno) y el fantasma
//! reaccionando con cada intensidad.

mod common;

use common::origin;
use mesa::action::{Destination, DestinationZone, MoveStyle, Position};
use mesa::format::{Format, Options, Variants};
use mesa::model::{CardInfo, Game, Pos, SharedZone, Zone, ZoneRef};
use mesa::setup::{initialize, Config, NewPlayer, TableCard, TableDeck, TableSection};
use mesa::sparring::cards::by_name;
use mesa::sparring::threat::{protected, types, weight};
use mesa::sparring::{react, Decision, Intensity, ReactionKind, SparringReaction};
use mesa::{Action, CardId, Change, Intent, Log, PlayerId, Rng, UndoMode};

const J: PlayerId = PlayerId(0);
const ROUNDS: u32 = 10;
const GAMES: u64 = 500;

fn card(nombre: &str, tipo: &str, cmc: u16, extra: impl Fn(&mut CardInfo)) -> TableCard {
    let mut o = origin(nombre, tipo, cmc);
    extra(&mut o.info);
    TableCard {
        deck_card: format!("deck-{nombre}"),
        section: TableSection::Deck,
        origin: o,
    }
}

/// Un deck de Commander de 99 + comandante, con curva y de todo un poco:
/// rocas y elfos (que no se quitan), una criatura con antimaleficio y otra
/// indestructible.
fn deck() -> TableDeck {
    let mut c = Vec::new();
    // Una tierra legendaria muy fuerte, que sí se puede quitar.
    c.push(card("Gaea's Cradle", "Legendary Land", 0, |inf| {
        inf.is_legendary = true
    }));
    for i in 0..36 {
        c.push(card(
            &format!("Island {i}"),
            "Basic Land — Island",
            0,
            |_| {},
        ));
    }
    for (k, (cmc, n)) in [(1u16, 4), (2, 8), (3, 7), (4, 5), (5, 4), (6, 2)]
        .into_iter()
        .enumerate()
    {
        for i in 0..n {
            c.push(card(
                &format!("Criatura {k}-{i}"),
                "Creature — Beast",
                cmc,
                |inf| {
                    if i % 3 == 0 {
                        inf.roles = vec!["draw".into()];
                    }
                },
            ));
        }
    }
    for i in 0..3 {
        c.push(card(
            &format!("Elfo {i}"),
            "Creature — Elf Druid",
            1,
            |inf| inf.roles = vec!["ramp".into()],
        ));
        c.push(card(&format!("Roca {i}"), "Artifact", 2, |inf| {
            inf.roles = vec!["ramp".into()]
        }));
    }
    for i in 0..4 {
        c.push(card(&format!("Artefacto {i}"), "Artifact", 2 + i, |_| {}));
        c.push(card(
            &format!("Encantamiento {i}"),
            "Enchantment",
            2 + i,
            |_| {},
        ));
    }
    for i in 0..10 {
        c.push(card(
            &format!("Instantáneo {i}"),
            "Instant",
            1 + i % 3,
            |inf| inf.roles = vec![if i % 2 == 0 { "removal" } else { "draw" }.into()],
        ));
    }
    for i in 0..8 {
        c.push(card(&format!("Conjuro {i}"), "Sorcery", 2 + i % 4, |inf| {
            if i % 4 == 0 {
                inf.roles = vec!["tutor".into()]
            }
        }));
    }
    c.push(card(
        "Planeswalker",
        "Legendary Planeswalker — Jace",
        4,
        |_| {},
    ));
    c.push(card("Invisible", "Creature — Faerie", 3, |inf| {
        inf.keywords = vec!["Hexproof".into()]
    }));
    c.push(card("Eterno", "Creature — God", 4, |inf| {
        inf.keywords = vec!["Indestructible".into()]
    }));
    let mut jefe = card("Jefe", "Legendary Creature — Human", 4, |inf| {
        inf.is_commander = true;
        inf.roles = vec!["draw".into()];
    });
    jefe.section = TableSection::Commander;
    c.push(jefe);
    TableDeck {
        name: "Prueba".into(),
        cards: c,
        playmat: None,
        back: mesa::model::ImageRef::Generic,
    }
}

fn game(semilla: u64) -> Game {
    let variantes = Variants::default();
    let config = Config {
        extra_ghosts: None,
        format: Format::Commander,
        options: Options::factory_default(Format::Commander, &variantes, 1),
        variants: variantes,
        players: vec![NewPlayer {
            name: "Yo".into(),
            color: "#e11d48".into(),
            team: None,
            library_zone: deck(),
        }],
        teams: Vec::new(),
        first: Some(J),
    };
    initialize("p".into(), config, semilla, 0).unwrap()
}

fn destination(zona: DestinationZone) -> Destination {
    Destination {
        zone: zona,
        player: Some(J),
        position: match zona {
            DestinationZone::Owned(Zone::Battlefield) => {
                Position::OnBattlefield(Pos::is_new(5_000, 5_000))
            }
            _ => Position::Top,
        },
    }
}

fn move_card(id: CardId, z: DestinationZone, como: Option<MoveStyle>) -> Action {
    Action::Move {
        cards: vec![id],
        to: destination(z),
        how: como,
    }
}

const STACK: DestinationZone = DestinationZone::Common(SharedZone::Stack);
const BATTLEFIELD: DestinationZone = DestinationZone::Owned(Zone::Battlefield);
const GRAVEYARD: DestinationZone = DestinationZone::Owned(Zone::Graveyard);

struct Harness {
    r: Log,
    random: Rng,
    ghost: Rng,
    reactions: Vec<SparringReaction>,
}

impl Harness {
    fn new_card(semilla: u64, intensidad: Intensity) -> Self {
        let mut j = Harness {
            r: Log::new_card(game(semilla), UndoMode::Unlimited),
            random: Rng::new(semilla ^ 0xa5a5),
            ghost: Rng::new(semilla.wrapping_mul(31).wrapping_add(7)),
            reactions: Vec::new(),
        };
        j.perform(Action::KeepHand { to_bottom: vec![] });
        j.perform(Action::SparringIntensity {
            intensity: intensidad,
        });
        j
    }

    fn p(&self) -> &Game {
        self.r.game()
    }

    /// Hace una jugada y, si el fantasma reacciona, la resuelve.
    fn perform(&mut self, accion: Action) {
        let antes = self.p().clone();
        let Ok(h) = self.r.process(
            &Intent {
                actor: J,
                action: accion,
            },
            &mut self.random,
            0,
        ) else {
            return;
        };
        let Some(re) = react(&antes, self.r.game(), &h.event, &mut self.ghost) else {
            return;
        };
        check(self.p(), &re);
        self.r
            .from_table(
                Change::Sparring {
                    reaction: re.clone(),
                },
                0,
            )
            .unwrap();
        let eleccion = (re.kind == ReactionKind::Sacrifice).then(|| {
            self.p()
                .zone(&ZoneRef::from(J, Zone::Battlefield))
                .iter()
                .copied()
                .find(|c| types(&self.p().cards[c].origin.info).creature)
                .unwrap()
        });
        self.r
            .process(
                &Intent {
                    actor: J,
                    action: Action::DecideSparring {
                        reaction: re.id,
                        decision: Decision::Accept,
                        choice: eleccion,
                    },
                },
                &mut self.random,
                0,
            )
            .unwrap();
        self.reactions.push(re);
    }

    fn within(&self, z: Zone) -> Vec<CardId> {
        self.p().zone(&ZoneRef::from(J, z)).to_vec()
    }

    fn info(&self, id: CardId) -> &CardInfo {
        &self.p().cards[&id].origin.info
    }

    /// Lanza una carta y, si sigue en la pila, la resuelve.
    fn cast(&mut self, id: CardId, como: Option<MoveStyle>) {
        self.perform(move_card(id, STACK, como));
        let pila = ZoneRef::common(SharedZone::Stack);
        if !self.p().zone(&pila).contains(&id) {
            return;
        }
        let t = types(self.info(id));
        self.perform(move_card(
            id,
            if t.instant || t.sorcery {
                GRAVEYARD
            } else {
                BATTLEFIELD
            },
            None,
        ));
    }

    /// Una ronda del guion.
    fn round(&mut self) {
        let ronda = self.p().turn.round;
        if let Some(t) = self
            .within(Zone::Hand)
            .into_iter()
            .find(|c| self.info(*c).is_land)
        {
            self.perform(move_card(t, BATTLEFIELD, None));
        }
        let mut mana = u32::try_from(
            self.within(Zone::Battlefield)
                .iter()
                .filter(|c| self.info(**c).is_land)
                .count(),
        )
        .unwrap();
        if ronda >= 4 && mana >= 4 {
            if let Some(&jefe) = self.within(Zone::Command).first() {
                self.cast(jefe, Some(MoveStyle::Cast));
                mana -= 4;
            }
        }
        let mut mano = self.within(Zone::Hand);
        mano.sort_by_key(|c| std::cmp::Reverse(self.info(*c).cmc()));
        for c in mano {
            let cmc = u32::from(self.info(c).cmc());
            if !self.info(c).is_land && cmc <= mana {
                mana -= cmc;
                self.cast(c, None);
            }
        }
        self.perform(Action::PassTurn);
    }
}

/// Los límites del fantasma, en cada reacción.
fn check(p: &Game, re: &SparringReaction) {
    let f = by_name(&re.card.name).expect("una carta de la lista");
    assert_eq!(f.kind, re.kind);
    assert!(
        f.can_pay(p.turn.round),
        "{} en la ronda {}",
        f.name,
        p.turn.round
    );
    let campo = ZoneRef::from(J, Zone::Battlefield);
    let pila = ZoneRef::common(SharedZone::Stack);
    for id in &re.target {
        let c = &p.cards[id];
        let info = &c.origin.info;
        assert!(
            !types(info).land || weight(info, &c.origin.name, false) > 0.0,
            "de las tierras, solo las fuertes"
        );
        assert!(!c.origin.name.starts_with("Island"), "nunca a una básica");
        let (z, _) = p.location(*id).expect("está en la mesa");
        match re.kind {
            ReactionKind::CounterSpell => assert!(z == pila || z == campo),
            _ => assert_eq!(z, campo, "lo que quita está en el campo"),
        }
        if matches!(re.kind, ReactionKind::Eliminate | ReactionKind::Bounce) {
            assert!(
                !protected(info, Some(c)) || f.not_logged,
                "respeta el antimaleficio"
            );
            assert!(f.valid_for(info));
        }
    }
    if re.kind == ReactionKind::Sacrifice {
        assert!(re.target.is_empty());
    }
}

fn play(semilla: u64, intensidad: Intensity) -> Vec<SparringReaction> {
    let mut j = Harness::new_card(semilla, intensidad);
    for _ in 0..ROUNDS {
        j.round();
    }
    j.reactions
}

struct Summary {
    average: f64,
    spread: [f64; 5],
}

fn summary(intensidad: Intensity) -> Summary {
    let mut n = [0u32; 5];
    let mut total = 0u32;
    for s in 0..GAMES {
        for re in play(1_000 + s, intensidad) {
            let i = match re.kind {
                ReactionKind::Eliminate => 0,
                ReactionKind::CounterSpell => 1,
                ReactionKind::Wipe => 2,
                ReactionKind::Bounce => 3,
                ReactionKind::Sacrifice => 4,
            };
            n[i] += 1;
            total += 1;
        }
    }
    let t = f64::from(total.max(1));
    Summary {
        average: f64::from(total) / GAMES as f64,
        spread: n.map(|x| f64::from(x) * 100.0 / t),
    }
}

/// Las bandas de reacciones por partida (10 rondas) de cada intensidad.
const BANDS: [(Intensity, f64, f64); 3] = [
    (Intensity::Gentle, 1.0, 3.0),
    (Intensity::Realistic, 2.5, 5.0),
    (Intensity::Ruthless, 4.5, 8.5),
];
const PLAYGROUP: [f64; 5] = [58.0, 19.0, 13.0, 7.0, 3.0];

#[test]
fn each_intensity_stays_in_band_with_playgroup_spread() {
    let todos: Vec<_> = BANDS.iter().map(|b| (b, summary(b.0))).collect();
    for ((intensidad, _, _), r) in &todos {
        eprintln!(
            "{intensidad:?}: {:.2} por partida, reparto {:?}",
            r.average,
            r.spread.map(|x| (x * 10.0).round() / 10.0)
        );
    }
    for (&(intensidad, min, max), r) in todos {
        assert!(
            (min..=max).contains(&r.average),
            "{intensidad:?}: {:.2} reacciones por partida",
            r.average
        );
        for (k, (real, objetivo)) in r.spread.iter().zip(PLAYGROUP).enumerate() {
            assert!(
                (real - objetivo).abs() <= 5.0,
                "{intensidad:?}: tipo {k} al {real:.1} % (Playgroup, {objetivo} %)"
            );
        }
    }
}

#[test]
fn off_never_reacts() {
    for s in 0..50 {
        assert!(play(s, Intensity::Off).is_empty());
    }
}

#[test]
fn same_seed_gives_same_reactions() {
    for s in 0..20 {
        assert_eq!(play(s, Intensity::Ruthless), play(s, Intensity::Ruthless));
    }
}

#[test]
fn resolving_a_reaction_then_undo_restores_all() {
    // Hasta que una partida «Despiadada» traiga una eliminación.
    for s in 0..200 {
        let mut j = Harness::new_card(s, Intensity::Ruthless);
        for _ in 0..ROUNDS {
            let ya = j.reactions.len();
            j.round();
            let Some(re) = j.reactions.get(ya).cloned() else {
                continue;
            };
            if re.kind != ReactionKind::Eliminate {
                continue;
            }
            // Resuelta, la carta ya no está en el campo.
            let id = re.target[0];
            let (z, _) = j.p().location(id).unwrap();
            assert_ne!(z, ZoneRef::from(J, Zone::Battlefield));
            // Deshacer hasta antes de la reacción la deja como estaba.
            j.r.process(
                &Intent {
                    actor: J,
                    action: Action::Undo { until: Some(re.id) },
                },
                &mut j.random,
                0,
            )
            .unwrap();
            assert!(j
                .p()
                .sparring
                .reactions
                .iter()
                .all(|r| r.reaction.id != re.id));
            assert_eq!(
                j.p().location(id).map(|(z, _)| z),
                Some(ZoneRef::from(J, Zone::Battlefield))
            );
            return;
        }
    }
    panic!("ninguna eliminación en 200 partidas");
}

#[test]
fn removes_strong_lands_but_never_basics() {
    let mut cuna = 0;
    for s in 0..200 {
        let mut j = Harness::new_card(s, Intensity::Ruthless);
        for _ in 0..ROUNDS {
            j.round();
        }
        for re in &j.reactions {
            for id in &re.target {
                let nombre = &j.p().cards[id].origin.name;
                assert!(!nombre.starts_with("Island"));
                if nombre == "Gaea's Cradle" {
                    cuna += 1;
                }
            }
        }
    }
    assert!(cuna > 0, "Gaea's Cradle nunca fue objetivo");
}

/// Más fantasmas no traen más reacciones: son solo más marcadores.
#[test]
fn more_ghosts_do_not_change_reactions() {
    let mut hubo = 0;
    for semilla in 0..20 {
        let solo = play(semilla, Intensity::Realistic);
        let mut j = Harness::new_card(semilla, Intensity::Realistic);
        for _ in 0..4 {
            // Con un azar aparte: añadirlos no debe mover el de la partida.
            j.r.process(
                &Intent {
                    actor: J,
                    action: Action::AddGhost,
                },
                &mut Rng::new(0),
                0,
            )
            .unwrap();
        }
        assert_eq!(j.p().extra_ghosts.len(), 4);
        for _ in 0..ROUNDS {
            j.round();
        }
        // Las mismas, salvo su `id`: es el `seq` del evento, y añadirlos fue un evento más.
        let sin_id = |v: Vec<SparringReaction>| {
            v.into_iter()
                .map(|r| SparringReaction { id: 0, ..r })
                .collect::<Vec<_>>()
        };
        hubo += solo.len();
        assert_eq!(sin_id(solo), sin_id(j.reactions), "semilla {semilla}");
    }
    assert!(hubo > 0, "sin reacciones no se ha comprobado nada");
}

#[test]
fn wipes_lose_no_cards_and_damage_wipes_check_toughness() {
    let (mut barridos, mut de_dano) = (0, 0);
    for s in 0..300 {
        let mut j = Harness::new_card(s, Intensity::Ruthless);
        for _ in 0..ROUNDS {
            let ya = j.reactions.len();
            j.round();
            for re in &j.reactions[ya..] {
                if re.kind != ReactionKind::Wipe {
                    continue;
                }
                barridos += 1;
                let f = by_name(&re.card.name).unwrap();
                assert_eq!(
                    re.reason.params.get("dano").cloned(),
                    f.damage.map(|n| n.to_string())
                );
                for id in &re.target {
                    // Resuelto, cada carta sigue en la mesa (en el cementerio o el exilio).
                    let (z, _) = j.p().location(*id).expect("la carta sigue en la partida");
                    assert_eq!(
                        z,
                        ZoneRef::from(
                            J,
                            if re.exiles {
                                Zone::Exile
                            } else {
                                Zone::Graveyard
                            }
                        )
                    );
                    if let Some(n) = f.damage {
                        de_dano += 1;
                        let r: i32 = j.info(*id).toughness.as_deref().unwrap().parse().unwrap();
                        assert!(r <= n, "{} no mata una de resistencia {r}", f.name);
                    }
                }
            }
        }
    }
    assert!(
        barridos > 0 && de_dano > 0,
        "{barridos} barridos, {de_dano} de daño"
    );
}

#[test]
fn toughness_of_a_battlefield_card() {
    use mesa::sparring::threat::toughness;
    let p = game(1);
    let mut c = p
        .cards
        .values()
        .find(|c| c.origin.info.is_creature)
        .unwrap()
        .clone();
    assert_eq!(toughness(&c), Some(2));
    c.counters.insert("+1/+1".into(), 2);
    c.counters.insert("~-0/-1".into(), 1);
    c.counters.insert("carga".into(), 7);
    c.pt.until_end_of_turn = (0, 3);
    assert_eq!(toughness(&c), Some(2 + 2 - 1 + 3));
    c.pt.fixed = Some((1, 1));
    assert_eq!(toughness(&c), Some(1));
    c.pt.fixed = None;
    c.counters.clear();
    c.pt.until_end_of_turn = (0, 0);
    c.origin.info.toughness = Some("*".into());
    assert_eq!(toughness(&c), None, "una resistencia * no se sabe");
    c.origin.info.toughness = Some("1+*".into());
    assert_eq!(toughness(&c), None);
    c.face_down = true;
    assert_eq!(toughness(&c), Some(2), "boca abajo, 2/2");
}
