//! One test per catalogue action (A4, A6): state before → event → state after. `name`
//! is an exhaustive `match`: a new variant does not compile until it has its case here.

mod common;

use std::collections::BTreeSet;

use common::*;
use table_engine::action::*;
use table_engine::model::*;
use table_engine::sparring::{Decision, Intensity};
use table_engine::{CardId, Log, PlayerId, Rejection, Rng, UndoMode};

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

fn name(a: &Action) -> &'static str {
    match a {
        Action::Move { .. } => "Mover",
        Action::Tap { .. } => "Girar",
        Action::FaceDown { .. } => "BocaAbajo",
        Action::SwitchFace { .. } => "CambiarCara",
        Action::Counter { .. } => "Contador",
        Action::SetCounter { .. } => "FijarContador",
        Action::MultiplyCounters { .. } => "MultiplicarContadores",
        Action::KeywordCounter { .. } => "ContadorClave",
        Action::Pt { .. } => "Pt",
        Action::PlusXPlusY { .. } => "MasXMasY",
        Action::Label { .. } => "Etiqueta",
        Action::PutMarker { .. } => "PonerBolita",
        Action::MoveMarker { .. } => "MoverBolita",
        Action::RemoveMarker { .. } => "QuitarBolita",
        Action::Attach { .. } => "Adjuntar",
        Action::PhaseOut { .. } => "FaseFuera",
        Action::DoesNotUntap { .. } => "NoEndereza",
        Action::Highlight { .. } => "Resaltar",
        Action::TokenCopy { .. } => "CopiaFicha",
        Action::GiveControl { .. } => "DarControl",
        Action::TakeControl { .. } => "TomarControl",
        Action::PerPlayer { .. } => "PorJugador",
        Action::LookAtHand { .. } => "MirarMano",
        Action::AbilityOnStack { .. } => "HabilidadEnPila",
        Action::Arrow { .. } => "Flecha",
        Action::RemoveArrows { .. } => "QuitarFlechas",
        Action::RemoveArrow { .. } => "QuitarFlecha",
        Action::Draw { .. } => "Robar",
        Action::Mill { .. } => "Moler",
        Action::Manifest { .. } => "Manifestar",
        Action::ExileFromTop { .. } => "ExiliarDeArriba",
        Action::Look { .. } => "Mirar",
        Action::Reorder { .. } => "Ordenar",
        Action::RevealTop { .. } => "RevelarArriba",
        Action::HideTop { .. } => "OcultarArriba",
        Action::Dig { .. } => "Excavar",
        Action::ResolveDig { .. } => "ResolverExcavacion",
        Action::Search { .. } => "Buscar",
        Action::StopLooking { .. } => "DejarDeMirar",
        Action::PlayWithTopRevealed { .. } => "DeArribaRevelada",
        Action::Shuffle => "Barajar",
        Action::Wheel { .. } => "Rueda",
        Action::UntapAll => "EnderezarTodo",
        Action::Arrange => "Organizar",
        Action::CreateToken { .. } => "CrearFicha",
        Action::Mulligan => "Mulligan",
        Action::KeepHand { .. } => "QuedarseCon",
        Action::Life { .. } => "Vida",
        Action::LifeToAll { .. } => "VidaATodos",
        Action::Drain { .. } => "Drenar",
        Action::Extort { .. } => "Extorsion",
        Action::Poison { .. } => "Veneno",
        Action::CommanderDamage { .. } => "DanoComandante",
        Action::PlayerCounter { .. } => "ContadorJugador",
        Action::Designate { .. } => "Designar",
        Action::DayNight { .. } => "DiaNoche",
        Action::CastCount { .. } => "Lanzamientos",
        Action::NoExtraCost { .. } => "SinCosteExtra",
        Action::RevealHand { .. } => "RevelarMano",
        Action::RevealTo { .. } => "RevelarA",
        Action::ShowEveryone { .. } => "MostrarATodos",
        Action::StopShowing { .. } => "DejarDeMostrar",
        Action::PlayFaceDown { .. } => "JugarBocaAbajo",
        Action::Discard { .. } => "Descartar",
        Action::Eliminate { .. } => "Eliminar",
        Action::Concede => "Conceder",
        Action::GhostLife { .. } => "VidaFantasma",
        Action::GhostCommanderDamage { .. } => "DanoComandanteFantasma",
        Action::ShowGhost { .. } => "VerFantasma",
        Action::AddGhost => "AnadirFantasma",
        Action::RemoveGhost { .. } => "QuitarFantasma",
        Action::OtherGhostLife { .. } => "VidaOtroFantasma",
        Action::OtherGhostCommanderDamage { .. } => "DanoComandanteOtroFantasma",
        Action::OtherGhostPoison { .. } => "VenenoOtroFantasma",
        Action::Signal { .. } => "Senal",
        Action::PassTurn => "PasarTurno",
        Action::ExtraTurn { .. } => "TurnoExtra",
        Action::Pause { .. } => "Pausar",
        Action::SkipTurn { .. } => "SaltarTurno",
        Action::Restart => "Reiniciar",
        Action::RollDice { .. } => "TirarDados",
        Action::Coin { .. } => "Moneda",
        Action::PlanarDie => "DadoPlanar",
        Action::Planeswalk => "Planeswalk",
        Action::SetInMotion => "PonerEnMarcha",
        Action::AbandonScheme { .. } => "AbandonarPlan",
        Action::Resolve { .. } => "Resolver",
        Action::StackAfter { .. } => "ApilarDespues",
        Action::Pile { .. } => "Amontonar",
        Action::TakeFromPile { .. } => "SacarDelMonton",
        Action::SwapPile { .. } => "CambiarMonton",
        Action::Detach { .. } => "Separar",
        Action::Group { .. } => "Agrupar",
        Action::RandomFrom { .. } => "AlAzarDe",
        Action::AllToBottomRandom { .. } => "TodoAlFondoAlAzar",
        Action::ShuffleAllIn { .. } => "BarajarTodoDentro",
        Action::ExileAll { .. } => "ExiliarTodo",
        Action::SparringIntensity { .. } => "IntensidadSparring",
        Action::DecideSparring { .. } => "DecidirSparring",
        Action::Chat { .. } => "Chat",
        Action::QuickNotice { .. } => "Aviso",
        Action::AddNote { .. } => "PonerNota",
        Action::EditNote { .. } => "EditarNota",
        Action::RemoveNote { .. } => "QuitarNota",
        Action::Place { .. } => "Colocar",
        Action::NoteOnCard { .. } => "NotaEnCarta",
        Action::AttachNote { .. } => "AtarNota",
        Action::ChangePlaymat { .. } => "CambiarTapete",
        Action::SetStep { .. } => "FijarPaso",
        Action::Reminder { .. } => "Recordatorio",
        Action::Proliferate { .. } => "Proliferar",
        Action::PileLands => "AmontonarTierras",
        Action::ControlTurn { .. } => "ControlarTurno",
        Action::ResolveCombat { .. } => "ResolverCombate",
        Action::CombatEffect { .. } => "EfectoDeCombate",
        Action::Link { .. } => "Link",
        Action::LinkTargets { .. } => "LinkTargets",
        Action::LinkPause { .. } => "LinkPause",
        Action::LinkEdit { .. } => "LinkEdit",
        Action::Unlink { .. } => "Unlink",
        Action::HoldCards { .. } => "HoldCards",
        Action::ReleaseHold { .. } => "ReleaseHold",
        Action::SetPt { .. } => "SetPt",
        Action::AttackFromPile { .. } => "AttackFromPile",
        Action::Pair { .. } => "Pair",
        Action::Unpair { .. } => "Unpair",
        Action::GhostPoison { .. } => "VenenoFantasma",
        Action::GhostBlocks { .. } => "GhostBlocks",
        Action::GhostMana { .. } => "GhostMana",
        Action::Loyalty { .. } => "Loyalty",
        Action::Finish { .. } => "Terminar",
        Action::Undo { .. } => "Deshacer",
        Action::Redo => "Rehacer",
    }
}

/// A table of 2 already started, with what the tests need.
struct Table {
    r: Log,
    random: Rng,
    made: BTreeSet<&'static str>,
}

impl Table {
    fn is_new(n: usize) -> Self {
        let (r, random) = started(n, UndoMode::Unlimited);
        Table {
            r,
            random,
            made: BTreeSet::new(),
        }
    }
    /// A table of `n` created with the optional phases.
    fn with_steps(n: usize) -> Self {
        let (r, random) = started_with_steps(n, UndoMode::Unlimited);
        Table {
            r,
            random,
            made: BTreeSet::new(),
        }
    }
    fn p(&self) -> &Game {
        self.r.game()
    }
    fn how(&mut self, actor: PlayerId, a: Action) -> Result<(), Rejection> {
        let n = name(&a);
        let t = 10_000 + self.p().seq;
        self.r
            .process(&Intent { actor, action: a }, &mut self.random, t)?;
        self.made.insert(n);
        Ok(())
    }
    fn do_it(&mut self, a: Action) {
        let n = name(&a);
        if let Err(e) = self.how(ME, a) {
            panic!("{n}: {e:?}");
        }
    }
    fn zone(&self, j: PlayerId, z: Zone) -> Vec<CardId> {
        self.p().zone(&ZoneRef::from(j, z)).to_vec()
    }
    fn c(&self, id: CardId) -> &Card {
        &self.p().cards[&id]
    }
    /// A card from my hand to the battlefield.
    fn put_on_battlefield(&mut self, name: &str) -> CardId {
        let id = *self
            .zone(ME, Zone::Hand)
            .iter()
            .chain(self.zone(ME, Zone::Library).iter())
            .find(|id| self.c(**id).origin.name.starts_with(name))
            .unwrap_or_else(|| panic!("there is no {name}"));
        self.do_it(Action::Move {
            cards: vec![id],
            to: battlefield(None),
            how: None,
        });
        id
    }
}

/// Any card from your own battlefield (to place it).
fn note_to_place(m: &Table) -> CardId {
    m.zone(ME, Zone::Battlefield)[0]
}

fn battlefield(pos: Option<Pos>) -> Destination {
    Destination {
        zone: DestinationZone::Owned(Zone::Battlefield),
        player: None,
        position: pos.map_or(Position::Top, Position::OnBattlefield),
    }
}

fn a(z: Zone, position: Position) -> Destination {
    Destination {
        zone: DestinationZone::Owned(z),
        player: None,
        position,
    }
}

#[test]
fn every_catalog_action() {
    let mut m = Table::is_new(2);
    // Move: from hand to battlefield, with position.
    let bear = m.put_on_battlefield("Bear");
    assert!(m.zone(ME, Zone::Battlefield).contains(&bear));
    assert!(m.c(bear).pos.is_some());
    m.do_it(Action::Move {
        cards: vec![bear],
        to: battlefield(Some(Pos::is_new(5_000, 5_000))),
        how: None,
    });
    assert_eq!(m.c(bear).pos, Some(Pos::is_new(5_000, 5_000)));
    // Tap, face down, switch face.
    m.do_it(Action::Tap {
        cards: vec![bear],
        tapped: true,
    });
    assert!(m.c(bear).tapped);
    m.do_it(Action::FaceDown {
        cards: vec![bear],
        value: true,
    });
    assert!(m.c(bear).face_down);
    m.do_it(Action::FaceDown {
        cards: vec![bear],
        value: false,
    });
    m.do_it(Action::SwitchFace { card: bear });
    assert_eq!(m.c(bear).face, 0, "a single face: it stays on 0");
    // Counters.
    m.do_it(Action::Counter {
        cards: vec![bear],
        kind: "+1/+1".into(),
        delta: 2,
    });
    m.do_it(Action::MultiplyCounters { card: bear, by: 2 });
    assert_eq!(m.c(bear).counters["+1/+1"], 4);
    m.do_it(Action::SetCounter {
        card: bear,
        kind: "+1/+1".into(),
        value: 0,
    });
    assert!(m.c(bear).counters.is_empty());
    m.do_it(Action::KeywordCounter {
        cards: vec![bear],
        keyword: "Flying".into(),
        value: true,
    });
    assert!(m.c(bear).keywords.contains("Flying"));
    m.do_it(Action::Pt {
        card: bear,
        row: PtRow::Fixed,
        value: Some((5, 5)),
    });
    m.do_it(Action::SetPt {
        cards: vec![bear],
        row: PtRow::Fixed,
        value: Some((4, 4)),
    });
    assert_eq!(m.c(bear).pt.fixed, Some((4, 4)));
    m.do_it(Action::PlusXPlusY {
        cards: vec![bear],
        x: 2,
        y: 2,
        row: PtRow::UntilEndOfTurn,
    });
    assert_eq!(m.c(bear).pt.until_end_of_turn, (2, 2));
    m.do_it(Action::Label {
        card: bear,
        label: Label {
            text: "Copia".into(),
            color: 2,
        },
        add: true,
    });
    assert_eq!(m.c(bear).labels.len(), 1);
    // Markers.
    m.do_it(Action::PutMarker {
        battlefield_of: ME,
        pos: Pos::is_new(10, 10),
        color: 3,
        size: Size::M,
    });
    let b = m.p().markers[0].id;
    m.do_it(Action::MoveMarker {
        id: b,
        pos: Pos::is_new(20, 20),
    });
    m.do_it(Action::RemoveMarker { id: b });
    assert!(m.p().markers.is_empty());
    // Notes.
    m.do_it(Action::AddNote {
        text: "2 de maná".into(),
        temporary: true,
        private: true,
    });
    let note = m.p().notes[0].id;
    m.do_it(Action::EditNote {
        id: note,
        text: "3 de maná".into(),
        temporary: false,
        private: false,
    });
    assert_eq!(m.p().notes[0].text, "3 de maná");
    m.do_it(Action::RemoveNote { id: note });
    assert!(m.p().notes.is_empty());
    // Dropping several at once: a single event, each at its point.
    let before = m.p().seq;
    let another = m.put_on_battlefield("Bear");
    m.do_it(Action::Place {
        cards: vec![
            (note_to_place(&m), Pos::is_new(100, 100)),
            (another, Pos::is_new(900, 900)),
        ],
        player: None,
    });
    assert_eq!(
        m.p().seq,
        before + 2,
        "one event to bring the bear and another to place"
    );
    assert_eq!(m.c(another).pos, Some(Pos::is_new(900, 900)));
    // Notes attached to a battlefield card: they come loose and are attached again, and
    // they come loose by themselves when the card leaves the battlefield.
    let attached = m.put_on_battlefield("Ring");
    m.do_it(Action::NoteOnCard {
        text: "+2/+0".into(),
        temporary: false,
        private: false,
        card: Some(attached),
    });
    let note = m.p().notes[0].id;
    assert_eq!(m.p().notes[0].card, Some(attached));
    m.do_it(Action::AttachNote {
        id: note,
        card: None,
    });
    assert_eq!(m.p().notes[0].card, None);
    m.do_it(Action::AttachNote {
        id: note,
        card: Some(attached),
    });
    assert_eq!(
        m.how(
            ME,
            Action::AttachNote {
                id: note,
                card: Some(m.zone(ME, Zone::Library)[0]),
            }
        ),
        Err(Rejection::NotAllowed),
        "only to battlefield cards"
    );
    m.do_it(Action::Move {
        cards: vec![attached],
        to: a(Zone::Graveyard, Position::Top),
        how: None,
    });
    assert_eq!(
        m.p().notes[0].card,
        None,
        "comes loose when leaving the battlefield"
    );
    m.do_it(Action::RemoveNote { id: note });
    m.do_it(Action::Move {
        cards: vec![attached],
        to: battlefield(None),
        how: None,
    });
    // Attach.
    let ring = m.put_on_battlefield("Ring");
    m.do_it(Action::Attach {
        card: ring,
        to: Some(bear),
    });
    assert_eq!(m.c(ring).attached_to, Some(bear));
    assert_eq!(
        m.how(
            ME,
            Action::Attach {
                card: bear,
                to: Some(ring)
            }
        ),
        Err(Rejection::NotAllowed),
        "no cycles"
    );
    m.do_it(Action::PhaseOut {
        cards: vec![bear],
        value: true,
    });
    m.do_it(Action::DoesNotUntap {
        cards: vec![bear],
        value: true,
    });
    m.do_it(Action::Highlight {
        cards: vec![bear],
        color: Some(1),
    });
    assert!(m.c(bear).phased_out && m.c(bear).does_not_untap && m.c(bear).highlighted == Some(1));
    // Token copy.
    let before = m.zone(ME, Zone::Battlefield).len();
    m.do_it(Action::TokenCopy { cards: vec![bear] });
    let copy = *m.zone(ME, Zone::Battlefield).last().unwrap();
    assert_eq!(m.zone(ME, Zone::Battlefield).len(), before + 1);
    assert!(m.c(copy).is_token && m.c(copy).copy_of == Some(bear));
    // Ability to the stack and resolving it: it disappears.
    m.do_it(Action::AbilityOnStack {
        card: bear,
        text: "Tap: draw".into(),
    });
    let h = *m
        .p()
        .zone(&ZoneRef::common(SharedZone::Stack))
        .last()
        .unwrap();
    m.do_it(Action::Resolve {
        card: h,
        how: ResolveMode::Auto,
    });
    assert!(!m.p().cards.contains_key(&h));
    // Arrows.
    m.do_it(Action::Arrow {
        from: Endpoint::Card(bear),
        to: Endpoint::Player(OTHER),
        kind: ArrowKind::Attack,
    });
    assert_eq!(m.p().arrows.len(), 1);
    m.do_it(Action::RemoveArrows { from: None });
    assert!(m.p().arrows.is_empty());
    // Removing just one (v7): the attack arrow at the other goes and the target one stays.
    for kind in [ArrowKind::Attack, ArrowKind::Target] {
        m.do_it(Action::Arrow {
            from: Endpoint::Card(bear),
            to: Endpoint::Player(OTHER),
            kind,
        });
    }
    m.do_it(Action::RemoveArrow {
        from: Endpoint::Card(bear),
        to: Endpoint::Player(OTHER),
        kind: ArrowKind::Attack,
    });
    assert_eq!(m.p().arrows.len(), 1);
    assert_eq!(m.p().arrows[0].kind, ArrowKind::Target);
    // Someone else's is not touched, and one that is gone is rejected without changing anything.
    let foreign = Action::RemoveArrow {
        from: Endpoint::Card(bear),
        to: Endpoint::Player(OTHER),
        kind: ArrowKind::Target,
    };
    assert_eq!(m.how(OTHER, foreign), Err(Rejection::NotFound));
    assert_eq!(m.p().arrows.len(), 1);
    m.do_it(Action::RemoveArrows { from: None });
    // The playmat (v8): its whole test is separate.
    m.do_it(Action::ChangePlaymat { playmat: None });
    // Giving control: to the other's battlefield, it is still mine.
    m.do_it(Action::GiveControl {
        cards: vec![copy],
        to: OTHER,
    });
    assert!(m.zone(OTHER, Zone::Battlefield).contains(&copy));
    assert_eq!(m.c(copy).controller, OTHER);
    // Taking control: it goes back to the taker's battlefield.
    m.do_it(Action::TakeControl {
        cards: vec![copy],
        until_end_of_turn: false,
    });
    assert!(m.zone(ME, Zone::Battlefield).contains(&copy));
    assert_eq!(m.c(copy).controller, ME);
    // For another player: make them draw one; and look at their hand.
    let theirs = m.zone(OTHER, Zone::Hand).len();
    m.do_it(Action::PerPlayer {
        player: OTHER,
        action: Box::new(Action::Draw { n: 1 }),
    });
    assert_eq!(m.zone(OTHER, Zone::Hand).len(), theirs + 1);
    m.do_it(Action::LookAtHand {
        from: OTHER,
        value: true,
    });
    m.do_it(Action::LookAtHand {
        from: OTHER,
        value: false,
    });
    // Showing a card from hand to everyone and covering it.
    let shown = m.zone(ME, Zone::Hand)[0];
    m.do_it(Action::ShowEveryone { cards: vec![shown] });
    m.do_it(Action::StopShowing { cards: vec![shown] });

    // ── Library ──
    let hand = m.zone(ME, Zone::Hand).len();
    m.do_it(Action::Draw { n: 2 });
    assert_eq!(m.zone(ME, Zone::Hand).len(), hand + 2);
    m.do_it(Action::Mill { n: 2 });
    assert_eq!(m.zone(ME, Zone::Graveyard).len(), 2);
    m.do_it(Action::Manifest { n: 1 });
    let man = *m.zone(ME, Zone::Battlefield).last().unwrap();
    assert!(m.c(man).face_down);
    m.do_it(Action::ExileFromTop {
        n: 1,
        mode: ExileMode::Hidden,
    });
    let ex = *m.zone(ME, Zone::Exile).last().unwrap();
    assert!(m.c(ex).face_down && m.c(ex).view_for == Visibility::Nobody);
    m.do_it(Action::Look {
        from: ME,
        n: 3,
        from_side: Side::Top,
    });
    let three: Vec<CardId> = m.zone(ME, Zone::Library)[..3].to_vec();
    assert!(three
        .iter()
        .all(|c| m.c(*c).view_for.includes(Some(ME), ME)));
    m.do_it(Action::Reorder {
        from: ME,
        top: vec![three[2], three[1]],
        bottom: vec![three[0]],
        graveyard: vec![],
        exile: vec![],
    });
    let lib = m.zone(ME, Zone::Library);
    assert_eq!(&lib[..2], &[three[2], three[1]]);
    assert_eq!(*lib.last().unwrap(), three[0]);
    m.do_it(Action::RevealTop { n: 1 });
    let top = m.zone(ME, Zone::Library)[0];
    assert_eq!(m.c(top).view_for, Visibility::Everyone);
    m.do_it(Action::HideTop { n: 1 });
    assert_eq!(
        m.c(top).view_for,
        Visibility::Nobody,
        "stops being revealed"
    );
    m.do_it(Action::RevealTop { n: 1 });
    assert_eq!(m.c(lib[0]).view_for, Visibility::Everyone);
    m.do_it(Action::Dig {
        mode: DigMode::UntilMatch,
        filter: Filter {
            non_land: true,
            ..Filter::default()
        },
        stop_after: 1,
    });
    let revealed: Vec<CardId> = m
        .zone(ME, Zone::Library)
        .into_iter()
        .take_while(|c| m.c(*c).view_for == Visibility::Everyone)
        .collect();
    assert!(!m.c(*revealed.last().unwrap()).origin.info.is_land);
    let (last, rest) = revealed.split_last().unwrap();
    m.do_it(Action::ResolveDig {
        chosen: vec![(*last, a(Zone::Hand, Position::Top))],
        rest: rest.to_vec(),
        to: DigRest::BottomRandom,
    });
    assert!(m.zone(ME, Zone::Hand).contains(last));
    m.do_it(Action::Search { from: ME });
    assert!(m
        .zone(ME, Zone::Library)
        .iter()
        .all(|c| m.c(*c).view_for.includes(Some(ME), ME)));
    m.do_it(Action::StopLooking { from: ME });
    m.do_it(Action::PlayWithTopRevealed { value: true });
    m.do_it(Action::Shuffle);
    assert!(m
        .zone(ME, Zone::Library)
        .iter()
        .all(|c| m.c(*c).view_for == Visibility::Nobody));
    let hand = m.zone(ME, Zone::Hand).len();
    m.do_it(Action::Wheel { draw: None });
    assert_eq!(m.zone(ME, Zone::Hand).len(), hand);

    // ── Whole battlefield ──
    m.do_it(Action::UntapAll);
    m.do_it(Action::Arrange);
    m.do_it(Action::CreateToken {
        from: TokenSource::FromDeck { index: 0 },
        amount: 5,
        pile: true,
        pos: None,
    });
    let pile = *m.zone(ME, Zone::Battlefield).last().unwrap();
    assert_eq!(m.c(pile).amount, 5);
    m.do_it(Action::TakeFromPile {
        pile,
        n: 2,
        as_they_are: false,
    });
    assert_eq!(m.c(pile).amount, 3);
    m.do_it(Action::SwapPile { pile, delta: 4 });
    assert_eq!(m.c(pile).amount, 7);
    m.do_it(Action::AttackFromPile {
        pile,
        parts: vec![(Endpoint::Player(OTHER), 2)],
        tap: false,
    });
    assert_eq!(m.c(pile).amount, 5);
    let attacker = *m.zone(ME, Zone::Battlefield).last().unwrap();
    m.do_it(Action::SetPt {
        cards: vec![pile, attacker],
        row: PtRow::Fixed,
        value: Some((1, 1)),
    });
    m.do_it(Action::Pair {
        card: pile,
        with: attacker,
    });
    // One of each pile, set apart.
    assert_eq!((m.c(pile).amount, m.c(attacker).amount), (4, 1));
    let (one, _) = m.p().pairs[0];
    m.do_it(Action::Unpair { card: one });
    assert!(m.p().pairs.is_empty());
    m.do_it(Action::SwapPile { pile, delta: 1 });
    m.do_it(Action::CreateToken {
        from: TokenSource::Free {
            name: "Soldier".into(),
            power: Some("1".into()),
            toughness: Some("1".into()),
            colors: vec!['W'],
        },
        amount: 2,
        pile: false,
        pos: None,
    });
    let soldiers: Vec<CardId> = m
        .zone(ME, Zone::Battlefield)
        .into_iter()
        .rev()
        .take(2)
        .collect();
    m.do_it(Action::Pile {
        cards: soldiers.clone(),
        as_they_are: false,
    });
    assert_eq!(m.c(soldiers[0]).amount, 2);
    assert!(!m.p().cards.contains_key(&soldiers[1]));
    m.do_it(Action::Detach {
        pile: soldiers[0],
        as_they_are: false,
    });
    assert_eq!(m.c(soldiers[0]).amount, 1);

    // ── Players ──
    m.do_it(Action::Life {
        player: OTHER,
        delta: -3,
    });
    assert_eq!(m.p().player(OTHER).unwrap().life, 37);
    m.do_it(Action::LifeToAll {
        delta: -1,
        opponents_only: true,
    });
    m.do_it(Action::Drain { n: 2 });
    m.do_it(Action::Extort { n: 1 });
    assert_eq!(m.p().player(OTHER).unwrap().life, 37 - 1 - 2 - 1);
    assert_eq!(m.p().player(ME).unwrap().life, 40 + 2 + 1);
    m.do_it(Action::Poison {
        player: OTHER,
        delta: 3,
    });
    let yusri_other = m.zone(OTHER, Zone::Command)[0];
    m.do_it(Action::CommanderDamage {
        player: ME,
        commander: yusri_other,
        delta: 5,
    });
    assert_eq!(m.p().player(ME).unwrap().commander_damage[&yusri_other], 5);
    assert_eq!(m.p().player(ME).unwrap().life, 38);
    m.do_it(Action::PlayerCounter {
        player: ME,
        kind: "speed".into(),
        delta: 9,
    });
    assert_eq!(m.p().player(ME).unwrap().counters["speed"], 4);
    m.do_it(Action::Designate {
        kind: Designation::Monarch,
        to: Some(ME),
    });
    m.do_it(Action::DayNight {
        value: Some(DayNight::Night),
    });
    let yusri = m.zone(ME, Zone::Command)[0];
    m.do_it(Action::Move {
        cards: vec![yusri],
        to: Destination {
            zone: DestinationZone::Common(SharedZone::Stack),
            player: None,
            position: Position::Top,
        },
        how: Some(MoveStyle::Cast),
    });
    assert_eq!(m.p().player(ME).unwrap().cast_count[&yusri], 1);
    m.do_it(Action::Resolve {
        card: yusri,
        how: ResolveMode::Auto,
    });
    assert!(
        m.zone(ME, Zone::Battlefield).contains(&yusri),
        "creature to the battlefield"
    );
    m.do_it(Action::CastCount {
        commander: yusri,
        delta: 2,
    });
    m.do_it(Action::NoExtraCost {
        commander: yusri,
        value: true,
    });
    m.do_it(Action::RevealHand { value: true });
    let in_hand = m.zone(ME, Zone::Hand)[0];
    m.do_it(Action::RevealTo {
        cards: vec![in_hand],
        to: vec![OTHER],
    });
    m.do_it(Action::PlayFaceDown {
        card: in_hand,
        pos: None,
    });
    assert!(m.c(in_hand).face_down);
    m.do_it(Action::Discard {
        mode: DiscardMode::Random(1),
    });
    assert_eq!(
        m.how(ME, Action::GhostLife { delta: -1 }),
        Err(Rejection::NotFound),
        "no ghost with two players"
    );
    assert_eq!(
        m.how(ME, Action::AddGhost),
        Err(Rejection::NotFound),
        "ghosts are for solo play"
    );
    m.do_it(Action::Signal {
        signal: Some(Signal::Wait),
    });
    m.do_it(Action::Pause {
        value: true,
        clock: false,
    });
    m.do_it(Action::Pause {
        value: false,
        clock: false,
    });
    m.do_it(Action::ExtraTurn { player: ME });
    m.do_it(Action::PassTurn);
    assert_eq!(m.p().turn.active, ME, "extra turn");
    m.do_it(Action::PassTurn);
    assert_eq!(m.p().turn.active, OTHER);
    assert_eq!(m.how(ME, Action::PassTurn), Err(Rejection::OutOfTurn));
    m.do_it(Action::SkipTurn { player: OTHER });
    assert_eq!(m.p().turn.active, ME);
    // ── Randomness ──
    m.do_it(Action::RollDice {
        dice: vec![(20, 3), (6, 1)],
    });
    m.do_it(Action::Coin {
        count: 2,
        until_lost: false,
        thumbs: 1,
    });
    m.do_it(Action::PlanarDie);
    assert_eq!(m.p().turn.planar_rolls, 1);
    // ── Stack ──
    let inst = *m
        .zone(ME, Zone::Hand)
        .iter()
        .chain(m.zone(ME, Zone::Library).iter())
        .find(|c| m.c(**c).origin.name.starts_with("Shock"))
        .unwrap();
    m.do_it(Action::StackAfter { card: inst });
    m.do_it(Action::Resolve {
        card: inst,
        how: ResolveMode::Auto,
    });
    assert!(
        m.zone(ME, Zone::Graveyard).contains(&inst),
        "instant to the graveyard"
    );
    // ── Exile, graveyard ──
    m.do_it(Action::Group {
        cards: vec![ex],
        under: Some(bear),
    });
    m.do_it(Action::RandomFrom {
        zone: Zone::Graveyard,
        filter: Filter::default(),
        to: Zone::Exile,
    });
    m.do_it(Action::AllToBottomRandom {
        zone: Zone::Graveyard,
    });
    assert!(m.zone(ME, Zone::Graveyard).is_empty());
    m.do_it(Action::Mill { n: 3 });
    m.do_it(Action::ShuffleAllIn {
        zone: Zone::Graveyard,
    });
    m.do_it(Action::Mill { n: 1 });
    m.do_it(Action::ExileAll {
        zone: Zone::Graveyard,
    });
    // ── Communication and end ──
    m.do_it(Action::Chat {
        text: "hola".into(),
    });
    assert_eq!(
        m.how(
            ME,
            Action::Chat {
                text: "x".repeat(501)
            }
        ),
        Err(Rejection::Limit)
    );
    m.do_it(Action::QuickNotice {
        kind: QuickMessage::Ok,
    });
    m.do_it(Action::Eliminate {
        player: OTHER,
        by: Some(ME),
    });
    assert!(m.p().player(OTHER).unwrap().eliminated.is_some());
    m.do_it(Action::Undo { until: None });
    m.do_it(Action::Redo);
    m.do_it(Action::Finish {
        outcome: Outcome {
            winners: vec![ME],
            how: WinMethod::Combat,
            note: String::new(),
        },
    });
    assert!(m.p().end.is_some());
    let mut made = m.made.clone();

    // v10: reminder, proliferate and, at a table created with phases, the step indicator.
    let mut v = Table::is_new(2);
    let wolf = v.put_on_battlefield("Bear");
    v.do_it(Action::Reminder {
        card: wolf,
        text: "Draw a card".into(),
        at: table_engine::model::ReminderMoment::TurnStart,
    });
    assert!(v
        .p()
        .notes
        .iter()
        .any(|n| n.reminder.is_some() && n.private && n.card == Some(wolf)));
    v.do_it(Action::Counter {
        cards: vec![wolf],
        kind: "+1/+1".into(),
        delta: 1,
    });
    v.do_it(Action::Proliferate {
        cards: vec![wolf],
        players: vec![ME],
    });
    assert_eq!(v.c(wolf).counters["+1/+1"], 2);
    made.extend(v.made.clone());
    let mut ph = Table::with_steps(2);
    ph.do_it(Action::SetStep {
        step: table_engine::model::TableStep::Combat,
    });
    assert_eq!(
        ph.p().turn.step,
        Some(table_engine::model::TableStep::Combat)
    );
    made.extend(ph.made.clone());

    // v11: piling lands by colour and controlling another player's turn.
    let (r, random) = started_with_mana(2, false, UndoMode::Unlimited);
    let mut l = Table {
        r,
        random,
        made: BTreeSet::new(),
    };
    let lands: Vec<CardId> = l
        .zone(ME, Zone::Library)
        .into_iter()
        .chain(l.zone(ME, Zone::Hand))
        .filter(|id| l.c(*id).origin.info.is_land)
        .take(4)
        .collect();
    for id in &lands {
        l.do_it(Action::Move {
            cards: vec![*id],
            to: battlefield(None),
            how: None,
        });
    }
    l.do_it(Action::PileLands);
    let piled = lands
        .iter()
        .filter(|id| l.c(**id).grouped_under.is_some())
        .count();
    assert_eq!(piled, 2, "two green and two red: one under each");
    l.do_it(Action::ControlTurn {
        player: OTHER,
        mode: TurnControlMode::Next,
    });
    assert_eq!(l.p().turn.next_controllers, vec![(OTHER, ME)]);
    made.extend(l.made.clone());

    // v12: the combat assistance (blocking, confirming a combat, an effect on a player).
    let (r, random) = started_with_combat(2, false, UndoMode::Unlimited);
    let mut k = Table {
        r,
        random,
        made: BTreeSet::new(),
    };
    let mine = k.put_on_battlefield("Bear");
    let theirs = *k
        .zone(OTHER, Zone::Hand)
        .iter()
        .chain(k.zone(OTHER, Zone::Library).iter())
        .find(|id| k.c(**id).origin.name.starts_with("Bear"))
        .unwrap();
    k.how(
        OTHER,
        Action::Move {
            cards: vec![theirs],
            to: battlefield(None),
            how: None,
        },
    )
    .unwrap();
    k.do_it(Action::Arrow {
        from: Endpoint::Card(mine),
        to: Endpoint::Player(OTHER),
        kind: ArrowKind::Attack,
    });
    k.how(
        OTHER,
        Action::Arrow {
            from: Endpoint::Card(theirs),
            to: Endpoint::Card(mine),
            kind: ArrowKind::Block,
        },
    )
    .unwrap();
    let fight = table_engine::combat::propose(k.p()).unwrap().fights[0].clone();
    assert_eq!(fight.confirmer, OTHER);
    k.how(
        OTHER,
        Action::ResolveCombat {
            against: Endpoint::Player(OTHER),
            outcome: fight.outcome,
        },
    )
    .unwrap();
    assert!(k.p().arrows.is_empty(), "the combat closes");
    assert_eq!(k.p().combat_deaths, vec![mine, theirs], "two 2/2 trade");
    k.do_it(Action::CombatEffect {
        player: ME,
        effect: "~Prevent combat damage".into(),
        value: true,
    });
    assert!(k
        .p()
        .player(ME)
        .unwrap()
        .combat_effects
        .contains("~Prevent combat damage"));
    made.extend(k.made.clone());

    // The linked effects and what a card holds (their rules, in `linked.rs`).
    let mut l = Table::is_new(2);
    let (source, other) = (l.put_on_battlefield("Bear"), l.put_on_battlefield("Garruk"));
    l.do_it(Action::Link {
        effect: table_engine::linked::NewEffect {
            source: Some(source),
            gives: table_engine::linked::Gives {
                traits: vec!["Flying".into()],
                ..Default::default()
            },
            to: table_engine::linked::Targets::Cards {
                cards: vec![source],
            },
            lasts: table_engine::linked::Lasts::WhileSource,
            condition: None,
            offer: None,
            snapshot: false,
        },
    });
    l.do_it(Action::LinkTargets {
        id: 1,
        add: vec![other],
        remove: vec![source],
    });
    let changed = table_engine::linked::NewEffect {
        source: Some(source),
        gives: table_engine::linked::Gives {
            traits: vec!["Haste".into()],
            ..Default::default()
        },
        to: table_engine::linked::Targets::Cards { cards: vec![other] },
        lasts: table_engine::linked::Lasts::EndOfTurn,
        condition: None,
        offer: None,
        snapshot: false,
    };
    l.do_it(Action::LinkEdit {
        id: 1,
        effect: changed,
    });
    assert_eq!(l.p().linked[0].gives.traits, ["Haste"]);
    l.do_it(Action::LinkPause { id: 1, value: true });
    assert!(l.p().linked[0].paused);
    l.do_it(Action::Unlink { ids: vec![1] });
    assert!(l.p().linked.is_empty());
    l.do_it(Action::HoldCards {
        source: Some(source),
        cards: vec![other],
        kind: table_engine::linked::HoldKind::Exile,
        lasts: table_engine::linked::Lasts::WhileSource,
    });
    assert!(l.zone(ME, Zone::Exile).contains(&other));
    l.do_it(Action::ReleaseHold { id: 1, back: true });
    assert!(l.zone(ME, Zone::Battlefield).contains(&other));
    made.extend(l.made.clone());

    // The solo and Planechase/Archenemy things, at their own table.
    let mut s = Table::is_new(1);
    s.do_it(Action::GhostLife { delta: -5 });
    let yusri = s.zone(ME, Zone::Command)[0];
    s.do_it(Action::GhostCommanderDamage {
        commander: yusri,
        delta: 3,
    });
    assert_eq!(s.p().ghost.as_ref().unwrap().life, 32);
    s.do_it(Action::GhostPoison { delta: 3 });
    s.do_it(Action::GhostPoison { delta: -5 });
    assert_eq!(s.p().ghost.as_ref().unwrap().poison, 0, "never negative");
    s.do_it(Action::GhostPoison { delta: 2 });
    let attacker = s.zone(ME, Zone::Command)[0];
    s.do_it(Action::Arrow {
        from: Endpoint::Card(attacker),
        to: Endpoint::Ghost,
        kind: ArrowKind::Attack,
    });
    assert_eq!(s.p().arrows.last().unwrap().to, Endpoint::Ghost);
    // The other imagined opponents: each with its own count, apart from the first one.
    let first = s.p().ghost.clone();
    s.do_it(Action::AddGhost);
    s.do_it(Action::AddGhost);
    let initial = s.p().options.starting_life;
    assert_eq!(s.p().extra_ghosts[1].life, initial);
    s.do_it(Action::OtherGhostLife {
        ghost: 1,
        delta: -4,
    });
    s.do_it(Action::OtherGhostPoison { ghost: 1, delta: 2 });
    s.do_it(Action::OtherGhostCommanderDamage {
        ghost: 1,
        commander: attacker,
        delta: 3,
    });
    let f = &s.p().extra_ghosts[1];
    assert_eq!((f.life, f.poison), (initial - 7, 2));
    assert_eq!(s.p().extra_ghosts[0].life, initial);
    assert_eq!(s.p().ghost, first, "the first one is not affected");
    assert_eq!(
        s.how(
            ME,
            Action::OtherGhostLife {
                ghost: 2,
                delta: -1
            }
        ),
        Err(Rejection::NotFound)
    );
    // Removing one takes its arrows away and those of the ones behind keep following whom they pointed at.
    s.do_it(Action::Arrow {
        from: Endpoint::Card(attacker),
        to: Endpoint::OtherGhost(0),
        kind: ArrowKind::Attack,
    });
    s.do_it(Action::Arrow {
        from: Endpoint::Card(attacker),
        to: Endpoint::OtherGhost(1),
        kind: ArrowKind::Attack,
    });
    s.do_it(Action::RemoveGhost { ghost: 0 });
    assert_eq!(s.p().extra_ghosts.len(), 1);
    assert_eq!(s.p().extra_ghosts[0].poison, 2);
    let to_others: Vec<Endpoint> = s
        .p()
        .arrows
        .iter()
        .map(|f| f.to)
        .filter(|a| matches!(a, Endpoint::OtherGhost(_)))
        .collect();
    assert_eq!(to_others, [Endpoint::OtherGhost(0)]);
    assert_eq!(
        s.how(ME, Action::RemoveGhost { ghost: 1 }),
        Err(Rejection::NotFound)
    );
    // Up to nine in total.
    for _ in 0..7 {
        s.do_it(Action::AddGhost);
    }
    assert_eq!(
        s.p().extra_ghosts.len(),
        table_engine::model::MAX_GHOSTS - 1
    );
    assert_eq!(s.how(ME, Action::AddGhost), Err(Rejection::Limit));
    s.do_it(Action::ShowGhost { value: false });
    s.do_it(Action::SparringIntensity {
        intensity: Intensity::Realistic,
    });
    assert_eq!(
        s.how(
            ME,
            Action::DecideSparring {
                reaction: 1,
                decision: Decision::Accept,
                choice: None
            }
        ),
        Err(Rejection::NotFound)
    );
    s.made.insert("DecidirSparring");
    let own = s.zone(ME, Zone::Command)[0];
    s.do_it(Action::Move {
        cards: vec![own],
        to: Destination {
            zone: DestinationZone::Owned(Zone::Battlefield),
            player: None,
            position: Position::Top,
        },
        how: None,
    });
    s.do_it(Action::Loyalty {
        card: own,
        change: 1,
        text: String::new(),
        does: vec![Action::Draw { n: 1 }],
        anyway: false,
    });
    s.do_it(Action::Concede);
    made.extend(s.made);
    // The ghosts that fight, at their own table: they block and their mana is corrected by hand.
    let (r, random) = started_with_ghosts(0);
    let mut g = Table {
        r,
        random,
        made: BTreeSet::new(),
    };
    g.do_it(Action::GhostMana {
        ghost: Endpoint::Ghost,
        lands: 2,
        rocks: 1,
    });
    let board = g.p().ghost.as_ref().unwrap().board.as_ref().unwrap();
    assert_eq!((board.lands, board.rocks), (2, 1));
    let attacks = Action::GhostBlocks {
        ghost: Endpoint::Ghost,
    };
    assert_eq!(g.how(ME, attacks.clone()), Err(Rejection::NotAllowed));
    let yusri = g.zone(ME, Zone::Command)[0];
    g.do_it(Action::Move {
        cards: vec![yusri],
        to: Destination {
            zone: DestinationZone::Owned(Zone::Battlefield),
            player: None,
            position: Position::Top,
        },
        how: None,
    });
    g.do_it(Action::Arrow {
        from: Endpoint::Card(yusri),
        to: Endpoint::Ghost,
        kind: ArrowKind::Attack,
    });
    g.do_it(attacks);
    made.extend(g.made);
    // Planes and schemes: a game with them.
    let mut cfg = config(1);
    cfg.variants.planechase = true;
    for (i, name_text) in ["Plano A", "Plano B"].iter().enumerate() {
        let mut o = origin(name_text, "Plane — X", 0);
        o.deck_card = format!("pl{i}");
        cfg.players[0]
            .player_deck
            .cards
            .push(table_engine::setup::TableCard {
                deck_card: o.deck_card.clone(),
                section: table_engine::setup::TableSection::Plane,
                origin: o,
            });
    }
    let plan = origin("Plan", "Scheme", 0);
    cfg.players[0]
        .player_deck
        .cards
        .push(table_engine::setup::TableCard {
            deck_card: "plan".into(),
            section: table_engine::setup::TableSection::Scheme,
            origin: plan,
        });
    let p = table_engine::setup::initialize("x".into(), cfg, 1, 0).unwrap();
    let mut pc = Table {
        r: Log::new_card(p, UndoMode::Unlimited),
        random: Rng::new(3),
        made: BTreeSet::new(),
    };
    pc.do_it(Action::Mulligan);
    assert_eq!(pc.p().player(ME).unwrap().mulligans, 1);
    pc.do_it(Action::KeepHand { to_bottom: vec![] });
    let active = pc
        .p()
        .zone(&ZoneRef::common(SharedZone::ActivePlane))
        .to_vec();
    assert_eq!(active.len(), 1);
    pc.do_it(Action::Planeswalk);
    assert_ne!(
        pc.p().zone(&ZoneRef::common(SharedZone::ActivePlane)),
        active
    );
    pc.do_it(Action::SetInMotion);
    let plan = pc.zone(ME, Zone::OngoingSchemes)[0];
    pc.do_it(Action::AbandonScheme { card: plan });
    made.extend(pc.made.clone());
    // The session does the restart: the engine rejects it.
    assert_eq!(pc.how(ME, Action::Restart), Err(Rejection::NotAllowed));
    made.insert("Reiniciar");

    let all: BTreeSet<&str> = ALL.iter().copied().collect();
    let missing: Vec<_> = all.difference(&made).collect();
    assert!(missing.is_empty(), "untested actions: {missing:?}");
}

const ALL: &[&str] = &[
    "ResolverCombate",
    "EfectoDeCombate",
    "Link",
    "LinkTargets",
    "LinkPause",
    "LinkEdit",
    "Unlink",
    "HoldCards",
    "ReleaseHold",
    "SetPt",
    "AttackFromPile",
    "Pair",
    "Unpair",
    "GhostBlocks",
    "GhostMana",
    "Loyalty",
    "AmontonarTierras",
    "ControlarTurno",
    "FijarPaso",
    "Recordatorio",
    "Proliferar",
    "Mover",
    "Girar",
    "BocaAbajo",
    "CambiarCara",
    "Contador",
    "FijarContador",
    "MultiplicarContadores",
    "ContadorClave",
    "Pt",
    "MasXMasY",
    "Etiqueta",
    "PonerBolita",
    "MoverBolita",
    "QuitarBolita",
    "Adjuntar",
    "FaseFuera",
    "NoEndereza",
    "Resaltar",
    "CopiaFicha",
    "DarControl",
    "TomarControl",
    "PorJugador",
    "MirarMano",
    "HabilidadEnPila",
    "Flecha",
    "QuitarFlechas",
    "QuitarFlecha",
    "Robar",
    "Moler",
    "Manifestar",
    "ExiliarDeArriba",
    "Mirar",
    "Ordenar",
    "RevelarArriba",
    "OcultarArriba",
    "Excavar",
    "ResolverExcavacion",
    "Buscar",
    "DejarDeMirar",
    "DeArribaRevelada",
    "Barajar",
    "Rueda",
    "EnderezarTodo",
    "Organizar",
    "CrearFicha",
    "Mulligan",
    "QuedarseCon",
    "Vida",
    "VidaATodos",
    "Drenar",
    "Extorsion",
    "Veneno",
    "DanoComandante",
    "ContadorJugador",
    "Designar",
    "DiaNoche",
    "Lanzamientos",
    "SinCosteExtra",
    "RevelarMano",
    "RevelarA",
    "MostrarATodos",
    "DejarDeMostrar",
    "JugarBocaAbajo",
    "Descartar",
    "Eliminar",
    "Conceder",
    "VidaFantasma",
    "DanoComandanteFantasma",
    "VerFantasma",
    "AnadirFantasma",
    "QuitarFantasma",
    "VidaOtroFantasma",
    "DanoComandanteOtroFantasma",
    "VenenoOtroFantasma",
    "Senal",
    "PasarTurno",
    "TurnoExtra",
    "Pausar",
    "SaltarTurno",
    "Reiniciar",
    "TirarDados",
    "Moneda",
    "DadoPlanar",
    "Planeswalk",
    "PonerEnMarcha",
    "AbandonarPlan",
    "Resolver",
    "ApilarDespues",
    "Amontonar",
    "SacarDelMonton",
    "CambiarMonton",
    "Separar",
    "Agrupar",
    "AlAzarDe",
    "TodoAlFondoAlAzar",
    "BarajarTodoDentro",
    "ExiliarTodo",
    "IntensidadSparring",
    "DecidirSparring",
    "Chat",
    "Aviso",
    "PonerNota",
    "EditarNota",
    "QuitarNota",
    "Colocar",
    "NotaEnCarta",
    "AtarNota",
    "CambiarTapete",
    "VenenoFantasma",
    "Terminar",
    "Deshacer",
    "Rehacer",
];

#[test]
fn every_action_round_trips_through_json() {
    let examples = vec![
        Action::Move {
            cards: vec![CardId(1)],
            to: battlefield(Some(Pos::is_new(1, 2))),
            how: Some(MoveStyle::Cast),
        },
        Action::Dig {
            mode: DigMode::RevealN(3),
            filter: Filter {
                cmc: Some((Comparison::Less, 4)),
                ..Filter::default()
            },
            stop_after: 1,
        },
        Action::Discard {
            mode: DiscardMode::Chosen(vec![CardId(3)]),
        },
        Action::CreateToken {
            from: TokenSource::Free {
                name: "X".into(),
                power: None,
                toughness: None,
                colors: vec![],
            },
            amount: 1,
            pile: false,
            pos: None,
        },
        Action::Undo { until: Some(4) },
    ];
    for a in examples {
        let j = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Action>(&j).unwrap(), a, "{j}");
    }
    assert_eq!(ALL.len(), ALL.iter().collect::<BTreeSet<_>>().len());
}

#[test]
fn cards_controlled_by_others_return_to_owner_when_drawn() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    m.do_it(Action::GiveControl {
        cards: vec![bear],
        to: OTHER,
    });
    m.do_it(Action::PassTurn);
    // The other sends it "to their hand": it goes to mine.
    m.how(
        OTHER,
        Action::Move {
            cards: vec![bear],
            to: a(Zone::Hand, Position::Top),
            how: None,
        },
    )
    .unwrap();
    assert!(m.zone(ME, Zone::Hand).contains(&bear));
    assert_eq!(m.c(bear).controller, ME);
}

#[test]
fn without_permission_others_things_are_untouched() {
    // Someone else's hidden things (their hand) are not touched while not seen.
    let mut m = Table::is_new(2);
    let theirs = m.zone(OTHER, Zone::Hand)[0];
    assert_eq!(
        m.how(
            ME,
            Action::Move {
                cards: vec![theirs],
                to: battlefield(None),
                how: None
            }
        ),
        Err(Rejection::NotPermitted)
    );
    // Looked at (Thoughtseize), yes: I discard it and it goes to their graveyard.
    m.do_it(Action::LookAtHand {
        from: OTHER,
        value: true,
    });
    m.do_it(Action::Move {
        cards: vec![theirs],
        to: a(Zone::Graveyard, Position::Top),
        how: None,
    });
    assert!(m.zone(OTHER, Zone::Graveyard).contains(&theirs));
    // Looking at their library is also possible (Gonti, Bribery…).
    m.do_it(Action::Look {
        from: OTHER,
        n: 1,
        from_side: Side::Top,
    });
    // And their life, always.
    m.do_it(Action::Life {
        player: OTHER,
        delta: -2,
    });
}

#[test]
fn what_is_visible_is_for_everyone() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    // The other taps my creature, puts counters on it and sends it to my hand.
    for action in [
        Action::Tap {
            cards: vec![bear],
            tapped: true,
        },
        Action::Counter {
            cards: vec![bear],
            kind: "-1/-1".into(),
            delta: 1,
        },
    ] {
        m.how(OTHER, action).unwrap();
    }
    assert!(m.c(bear).tapped);
    // And the copy they make of it is theirs (Clone).
    m.how(OTHER, Action::TokenCopy { cards: vec![bear] })
        .unwrap();
    let copy = *m.zone(OTHER, Zone::Battlefield).last().unwrap();
    assert_eq!(m.c(copy).controller, OTHER);
    m.how(
        OTHER,
        Action::Move {
            cards: vec![bear],
            to: a(Zone::Hand, Position::Top),
            how: None,
        },
    )
    .unwrap();
    assert!(
        m.zone(ME, Zone::Hand).contains(&bear),
        "to its owner's hand"
    );
}

#[test]
fn on_behalf_of_another_player() {
    let mut m = Table::is_new(2);
    let by = |action: Action| Action::PerPlayer {
        player: OTHER,
        action: Box::new(action),
    };
    let lib = m.zone(OTHER, Zone::Library).len();
    m.do_it(by(Action::Mill { n: 2 }));
    assert_eq!(m.zone(OTHER, Zone::Library).len(), lib - 2);
    assert_eq!(m.zone(OTHER, Zone::Graveyard).len(), 2);
    // Bojuka Bog: exiling their graveyard.
    m.do_it(by(Action::ExileAll {
        zone: Zone::Graveyard,
    }));
    assert!(m.zone(OTHER, Zone::Graveyard).is_empty());
    // A token for them (Beast Within, Forbidden Orchard…).
    m.do_it(by(Action::CreateToken {
        from: TokenSource::Free {
            name: "Beast".into(),
            power: Some("3".into()),
            toughness: Some("3".into()),
            colors: vec!['G'],
        },
        amount: 1,
        pile: false,
        pos: None,
    }));
    let token = *m.zone(OTHER, Zone::Battlefield).last().unwrap();
    assert_eq!(m.c(token).controller, OTHER);
    // Random discard (Hymn to Tourach).
    let hand = m.zone(OTHER, Zone::Hand).len();
    m.do_it(by(Action::Discard {
        mode: DiscardMode::Random(1),
    }));
    assert_eq!(m.zone(OTHER, Zone::Hand).len(), hand - 1);
    // Turn matters are not done for anyone.
    assert_eq!(m.how(ME, by(Action::PassTurn)), Err(Rejection::NotAllowed));
    // Revealing the top card of someone else's library, yes; covering the one they show, no.
    m.do_it(by(Action::RevealTop { n: 1 }));
    assert_eq!(
        m.how(ME, by(Action::HideTop { n: 1 })),
        Err(Rejection::NotPermitted)
    );
    // Its owner can stop revealing it.
    assert!(m.how(OTHER, Action::HideTop { n: 1 }).is_ok());
}

#[test]
fn leaving_the_battlefield_clears_state_and_tokens_vanish() {
    let mut m = Table::is_new(1);
    let bear = m.put_on_battlefield("Bear");
    m.do_it(Action::Counter {
        cards: vec![bear],
        kind: "+1/+1".into(),
        delta: 1,
    });
    m.do_it(Action::Tap {
        cards: vec![bear],
        tapped: true,
    });
    m.do_it(Action::TokenCopy { cards: vec![bear] });
    let token = *m.zone(ME, Zone::Battlefield).last().unwrap();
    m.do_it(Action::Move {
        cards: vec![bear, token],
        to: a(Zone::Graveyard, Position::Top),
        how: None,
    });
    let c = m.c(bear);
    assert!(!c.tapped && c.counters.is_empty() && c.pos.is_none());
    assert!(!m.p().cards.contains_key(&token));
    assert_eq!(m.zone(ME, Zone::Graveyard), vec![bear]);
}

#[test]
fn removing_extra_commander_damage_only_restores_logged() {
    let mut m = Table::is_new(2);
    let of_other = m.zone(OTHER, Zone::Command)[0];
    let life = m.p().player(ME).unwrap().life;
    m.do_it(Action::CommanderDamage {
        player: ME,
        commander: of_other,
        delta: 3,
    });
    assert_eq!(m.p().player(ME).unwrap().life, life - 3);
    m.do_it(Action::CommanderDamage {
        player: ME,
        commander: of_other,
        delta: -5,
    });
    let me = m.p().player(ME).unwrap();
    assert!(me.commander_damage.is_empty());
    assert_eq!(me.life, life, "recovers the 3 there were, not 5");
    // With nothing recorded, removing does not change life.
    m.do_it(Action::CommanderDamage {
        player: ME,
        commander: of_other,
        delta: -4,
    });
    assert_eq!(m.p().player(ME).unwrap().life, life);
}

#[test]
fn same_for_ghost_commander_damage() {
    let mut m = Table::is_new(1);
    let yusri = m.zone(ME, Zone::Command)[0];
    let life = m.p().ghost.as_ref().unwrap().life;
    m.do_it(Action::GhostCommanderDamage {
        commander: yusri,
        delta: 3,
    });
    m.do_it(Action::GhostCommanderDamage {
        commander: yusri,
        delta: -5,
    });
    let f = m.p().ghost.as_ref().unwrap();
    assert!(f.commander_damage.is_empty());
    assert_eq!(f.life, life);
}

#[test]
fn card_put_on_top_is_drawn_next_until_shuffle() {
    let mut m = Table::is_new(1);
    // A tutor: any card from the library, on top.
    let chosen = m.zone(ME, Zone::Library)[7];
    m.do_it(Action::Move {
        cards: vec![chosen],
        to: a(Zone::Library, Position::Top),
        how: None,
    });
    assert_eq!(m.zone(ME, Zone::Library)[0], chosen);
    m.do_it(Action::Draw { n: 1 });
    assert_eq!(m.zone(ME, Zone::Hand).last(), Some(&chosen));
    // Drawn by mistake: it goes back on top and is the one drawn again.
    m.do_it(Action::Move {
        cards: vec![chosen],
        to: a(Zone::Library, Position::Top),
        how: None,
    });
    assert_eq!(m.zone(ME, Zone::Library)[0], chosen);
    m.do_it(Action::Draw { n: 1 });
    assert_eq!(m.zone(ME, Zone::Hand).last(), Some(&chosen));
    // With several at once, the last one in the list ends up on the very top.
    let lib = m.zone(ME, Zone::Library);
    let (x, y) = (lib[3], lib[4]);
    m.do_it(Action::Move {
        cards: vec![x, y],
        to: a(Zone::Library, Position::Top),
        how: None,
    });
    assert_eq!(&m.zone(ME, Zone::Library)[..2], &[y, x]);
}

#[test]
fn assists_on_pass_turn_and_counters_on_enter() {
    let mut m = Table::is_new(2);
    let pw = m.put_on_battlefield("Garruk");
    assert_eq!(m.c(pw).counters.get("loyalty"), Some(&3));
    let saga = m.put_on_battlefield("Saga");
    assert_eq!(m.c(saga).counters.get("lore"), Some(&1));
    let bear = m.put_on_battlefield("Bear");
    m.do_it(Action::Tap {
        cards: vec![bear],
        tapped: true,
    });
    m.do_it(Action::PlusXPlusY {
        cards: vec![bear],
        x: 1,
        y: 1,
        row: PtRow::UntilEndOfTurn,
    });
    let other_hand = m.zone(OTHER, Zone::Hand).len();
    m.do_it(Action::PassTurn);
    assert_eq!(m.c(bear).pt.until_end_of_turn, (0, 0));
    assert_eq!(
        m.zone(OTHER, Zone::Hand).len(),
        other_hand + 1,
        "draws at the start"
    );
    assert!(m.c(bear).tapped, "mine does not untap on their turn");
    m.how(OTHER, Action::PassTurn).unwrap();
    assert!(!m.c(bear).tapped, "untaps on mine");
    assert_eq!(m.p().turn.round, 2);
}

#[test]
fn power_and_toughness_of_several_cards_is_one_event() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    let saga = m.put_on_battlefield("Saga");
    let set = |row, value| Action::SetPt {
        cards: vec![bear, saga],
        row,
        value,
    };
    m.do_it(set(PtRow::Fixed, Some((4, 4))));
    assert_eq!(m.c(bear).pt.fixed, Some((4, 4)));
    assert_eq!(m.c(saga).pt.fixed, Some((4, 4)), "not only creatures");
    m.do_it(set(PtRow::UntilEndOfTurn, Some((1, 0))));
    assert_eq!(m.c(saga).pt.until_end_of_turn, (1, 0));
    m.do_it(set(PtRow::Fixed, None));
    assert_eq!((m.c(bear).pt.fixed, m.c(saga).pt.fixed), (None, None));
    // A single undo gives it back to all of them.
    m.do_it(Action::Undo { until: None });
    assert_eq!(m.c(bear).pt.fixed, Some((4, 4)));
    assert_eq!(m.c(saga).pt.fixed, Some((4, 4)));
    // All or nothing: a card that is not there leaves the rest as they were.
    let missing = Action::SetPt {
        cards: vec![bear, table_engine::CardId(9_999)],
        row: PtRow::Fixed,
        value: Some((1, 1)),
    };
    assert!(m.how(ME, missing).is_err());
    assert_eq!(m.c(bear).pt.fixed, Some((4, 4)));
}

#[test]
fn temporary_counters_are_lost_on_pass_turn() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    for kind in ["~mana-R", "+1/+1", "~lealtad"] {
        m.do_it(Action::Counter {
            cards: vec![bear],
            kind: kind.into(),
            delta: 3,
        });
    }
    // They are edited like any other: setting the value and leaving it at 0 removes it.
    m.do_it(Action::SetCounter {
        card: bear,
        kind: "~mana-R".into(),
        value: 1,
    });
    assert_eq!(m.c(bear).counters["~mana-R"], 1);
    m.do_it(Action::SetCounter {
        card: bear,
        kind: "~lealtad".into(),
        value: 0,
    });
    assert!(!m.c(bear).counters.contains_key("~lealtad"));
    for keyword in ["~Flying", "Haste"] {
        m.do_it(Action::KeywordCounter {
            cards: vec![bear],
            keyword: keyword.into(),
            value: true,
        });
    }
    m.do_it(Action::PassTurn);
    assert!(
        !m.c(bear).counters.contains_key("~mana-R"),
        "the temporary one does not survive the end of turn"
    );
    assert_eq!(m.c(bear).counters["+1/+1"], 3, "the permanent one does");
    assert!(!m.c(bear).keywords.contains("~Flying"));
    assert!(m.c(bear).keywords.contains("Haste"));
}

fn with_counter(m: &mut Table, id: CardId, kind: &str, delta: i32) {
    m.do_it(Action::Counter {
        cards: vec![id],
        kind: kind.into(),
        delta,
    });
}

#[test]
fn giving_control_keeps_counters_and_attachments() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    let sword = m.put_on_battlefield("Forest");
    let critter = m.put_on_battlefield("Bear");
    with_counter(&mut m, bear, "+1/+1", 3);
    with_counter(&mut m, sword, "oil", 2);
    m.do_it(Action::Attach {
        card: sword,
        to: Some(bear),
    });
    m.do_it(Action::Pile {
        cards: vec![bear, critter],
        as_they_are: false,
    });
    m.do_it(Action::GiveControl {
        cards: vec![bear],
        to: OTHER,
    });
    for id in [bear, sword, critter] {
        assert!(
            m.zone(OTHER, Zone::Battlefield).contains(&id),
            "{id:?} on their battlefield"
        );
        assert!(!m.zone(ME, Zone::Battlefield).contains(&id));
        assert_eq!(m.c(id).controller, OTHER);
    }
    assert_eq!(m.c(bear).counters["+1/+1"], 3, "its counters go with it");
    assert_eq!(m.c(sword).counters["oil"], 2, "and the equipment's");
    assert_eq!(m.c(sword).attached_to, Some(bear), "still attached");
    assert_eq!(m.c(critter).grouped_under, Some(bear), "y amontonado");
    // The owner is still the same.
    assert_eq!(m.c(bear).owner, ME);
}

#[test]
fn others_attachments_stay_on_their_side_on_control_change() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    let aura = m.put_on_battlefield("Forest");
    m.do_it(Action::GiveControl {
        cards: vec![bear],
        to: OTHER,
    });
    // My aura, on my battlefield, on the creature the other now controls.
    m.do_it(Action::Attach {
        card: aura,
        to: Some(bear),
    });
    // When the other gives it back to me, my things were already here: they neither move nor come loose.
    m.how(
        OTHER,
        Action::GiveControl {
            cards: vec![bear],
            to: ME,
        },
    )
    .unwrap();
    assert_eq!(m.c(aura).attached_to, Some(bear), "still attached");
    assert_eq!(m.c(aura).controller, ME);
    assert!(m.zone(ME, Zone::Battlefield).contains(&aura));
}

#[test]
fn temporary_control_returns_on_pass_turn() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    m.do_it(Action::GiveControl {
        cards: vec![bear],
        to: OTHER,
    });
    m.do_it(Action::TakeControl {
        cards: vec![bear],
        until_end_of_turn: true,
    });
    assert_eq!(m.c(bear).controller, ME);
    assert_eq!(m.c(bear).return_to, Some(OTHER));
    // Taking what is already mine does nothing.
    assert_eq!(
        m.how(
            ME,
            Action::TakeControl {
                cards: vec![bear],
                until_end_of_turn: false
            }
        ),
        Err(Rejection::NotAllowed)
    );
    m.do_it(Action::PassTurn);
    assert_eq!(
        m.c(bear).controller,
        OTHER,
        "goes back when the turn passes"
    );
    assert!(m.zone(OTHER, Zone::Battlefield).contains(&bear));
    assert_eq!(m.c(bear).return_to, None);
}

#[test]
fn permanent_control_is_not_returned() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    m.do_it(Action::GiveControl {
        cards: vec![bear],
        to: OTHER,
    });
    m.do_it(Action::TakeControl {
        cards: vec![bear],
        until_end_of_turn: false,
    });
    m.do_it(Action::PassTurn);
    assert_eq!(m.c(bear).controller, ME);
    assert_eq!(m.c(bear).return_to, None);
}

#[test]
fn stealing_from_graveyard_and_hand_returns_to_owner() {
    let mut m = Table::is_new(2);
    let id = *m.zone(OTHER, Zone::Library).first().unwrap();
    m.how(
        OTHER,
        Action::Move {
            cards: vec![id],
            to: a(Zone::Graveyard, Position::Top),
            how: None,
        },
    )
    .unwrap();
    // To my battlefield: yes (reanimating the other's thing).
    m.do_it(Action::Move {
        cards: vec![id],
        to: battlefield(None),
        how: None,
    });
    assert!(m.zone(ME, Zone::Battlefield).contains(&id));
    assert_eq!(m.c(id).controller, ME);
    assert_eq!(m.c(id).owner, OTHER, "still belongs to the other");
    // And if it goes to hand, it goes back to the owner's.
    m.do_it(Action::Move {
        cards: vec![id],
        to: a(Zone::Hand, Position::Top),
        how: None,
    });
    assert!(m.zone(OTHER, Zone::Hand).contains(&id));
}

#[test]
fn hand_card_shown_to_all_and_hidden_again() {
    use table_engine::visibility::{sees, Viewer};
    let mut m = Table::is_new(2);
    let id = m.zone(ME, Zone::Hand)[0];
    let would_see = |m: &Table, viewer| {
        let p = m.p();
        let (zone, i) = p.location(id).unwrap();
        sees(p, &p.cards[&id], &zone, i, viewer)
    };
    assert!(!would_see(&m, Viewer::Player(OTHER)), "oculta");
    m.do_it(Action::ShowEveryone { cards: vec![id] });
    assert!(would_see(&m, Viewer::Player(OTHER)), "the other sees it");
    assert!(would_see(&m, Viewer::Spectator), "and whoever only watches");
    m.do_it(Action::StopShowing { cards: vec![id] });
    assert!(!would_see(&m, Viewer::Player(OTHER)), "covered again");
    assert!(would_see(&m, Viewer::Player(ME)), "I still see it");
    // Other people's things that are not seen are not shown.
    let theirs = m.zone(OTHER, Zone::Hand)[0];
    assert_eq!(
        m.how(
            ME,
            Action::ShowEveryone {
                cards: vec![theirs]
            }
        ),
        Err(Rejection::NotPermitted)
    );
}

#[test]
fn what_others_show_you_cannot_be_passed_or_hidden() {
    let mut m = Table::is_new(3);
    let theirs = m.zone(OTHER, Zone::Hand)[0];
    m.how(
        OTHER,
        Action::RevealTo {
            cards: vec![theirs],
            to: vec![ME],
        },
    )
    .unwrap();
    // I see it, but it is not mine: neither to everyone, nor to a third party, nor covering it again.
    assert_eq!(
        m.how(
            ME,
            Action::ShowEveryone {
                cards: vec![theirs]
            }
        ),
        Err(Rejection::NotPermitted)
    );
    assert_eq!(
        m.how(
            ME,
            Action::RevealTo {
                cards: vec![theirs],
                to: vec![table_engine::PlayerId(2)],
            }
        ),
        Err(Rejection::NotPermitted)
    );
    assert_eq!(
        m.how(
            ME,
            Action::StopShowing {
                cards: vec![theirs]
            }
        ),
        Err(Rejection::NotPermitted)
    );
    // Its owner, yes.
    assert!(m
        .how(
            OTHER,
            Action::StopShowing {
                cards: vec![theirs]
            }
        )
        .is_ok());
}

#[test]
fn others_may_show_and_only_they_stop() {
    let mut m = Table::is_new(2);
    let by = |action: Action| Action::PerPlayer {
        player: OTHER,
        action: Box::new(action),
    };
    // Telepathy, Lantern of Insight: making them show it, yes.
    assert!(m.how(ME, by(Action::RevealHand { value: true })).is_ok());
    assert!(m
        .how(ME, by(Action::PlayWithTopRevealed { value: true }))
        .is_ok());
    // Covering it is up to them.
    assert_eq!(
        m.how(ME, by(Action::RevealHand { value: false })),
        Err(Rejection::NotPermitted)
    );
    assert_eq!(
        m.how(ME, by(Action::PlayWithTopRevealed { value: false })),
        Err(Rejection::NotPermitted)
    );
    assert!(m.how(OTHER, Action::RevealHand { value: false }).is_ok());
    assert!(m
        .how(OTHER, Action::PlayWithTopRevealed { value: false })
        .is_ok());
}

/// The playmat is changed mid-game (v8): each their own, only a well-formed own image,
/// and undo does not take it away.
#[test]
fn playmat_changes_mid_game_and_undo_keeps_it() {
    use table_engine::model::ImageRef;
    let mut m = Table::is_new(2);
    let new_card = ImageRef::Custom {
        sha256: "ab".repeat(32),
        width: 1920,
        height: 1080,
    };
    let put_on_battlefield = m.put_on_battlefield("Bear");
    m.do_it(Action::ChangePlaymat {
        playmat: Some(new_card.clone()),
    });
    assert_eq!(m.p().player(ME).unwrap().playmat, Some(new_card.clone()));
    assert_ne!(m.p().player(OTHER).unwrap().playmat, Some(new_card.clone()));
    // Undo skips the playmat: it undoes what came before and the playmat stays.
    m.do_it(Action::Undo { until: None });
    assert!(!m.zone(ME, Zone::Battlefield).contains(&put_on_battlefield));
    assert_eq!(m.p().player(ME).unwrap().playmat, Some(new_card.clone()));
    // Anything that is not a sensible own image is rejected without changing anything.
    for bad in [
        ImageRef::Generic,
        ImageRef::Scryfall {
            id: "x".into(),
            face: 0,
            url: "https://cards.scryfall.io/x.jpg".into(),
        },
        ImageRef::Custom {
            sha256: "zz".repeat(32),
            width: 10,
            height: 10,
        },
        ImageRef::Custom {
            sha256: "ab".repeat(32),
            width: 0,
            height: 10,
        },
    ] {
        assert_eq!(
            m.how(ME, Action::ChangePlaymat { playmat: Some(bad) }),
            Err(Rejection::NotAllowed)
        );
    }
    assert_eq!(m.p().player(ME).unwrap().playmat, Some(new_card));
    m.do_it(Action::ChangePlaymat { playmat: None });
    assert_eq!(m.p().player(ME).unwrap().playmat, None);
}
