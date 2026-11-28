//! Un test por acción del catálogo (A4, A6): estado antes → evento →
//! estado después. `nombre` es un `match` exhaustivo: una variante nueva no
//! compila hasta que tenga su caso aquí.

mod common;

use std::collections::BTreeSet;

use common::*;
use mesa::action::*;
use mesa::model::*;
use mesa::sparring::{Decision, Intensity};
use mesa::{CardId, Log, PlayerId, Rejection, Rng, UndoMode};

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
        Action::GhostPoison { .. } => "VenenoFantasma",
        Action::Finish { .. } => "Terminar",
        Action::Undo { .. } => "Deshacer",
        Action::Redo => "Rehacer",
    }
}

/// Una mesa de 2 ya empezada, con lo que hace falta para los tests.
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
    /// Una carta de mi mano al campo.
    fn put_on_battlefield(&mut self, que: &str) -> CardId {
        let id = *self
            .zone(ME, Zone::Hand)
            .iter()
            .chain(self.zone(ME, Zone::Library).iter())
            .find(|id| self.c(**id).origin.name.starts_with(que))
            .unwrap_or_else(|| panic!("no hay {que}"));
        self.do_it(Action::Move {
            cards: vec![id],
            to: battlefield(None),
            how: None,
        });
        id
    }
}

/// Una carta cualquiera del campo propio (para colocarla).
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
    // Mover: de la mano al campo, con posición.
    let bear = m.put_on_battlefield("Bear");
    assert!(m.zone(ME, Zone::Battlefield).contains(&bear));
    assert!(m.c(bear).pos.is_some());
    m.do_it(Action::Move {
        cards: vec![bear],
        to: battlefield(Some(Pos::is_new(5_000, 5_000))),
        how: None,
    });
    assert_eq!(m.c(bear).pos, Some(Pos::is_new(5_000, 5_000)));
    // Girar, boca abajo, cambiar de cara.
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
    assert_eq!(m.c(bear).face, 0, "una sola cara: se queda en la 0");
    // Contadores.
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
    // Bolitas.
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
    // Notas.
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
    // Soltar varias a la vez: un solo evento, cada una en su punto.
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
        "un evento para traer el oso y otro para colocar"
    );
    assert_eq!(m.c(another).pos, Some(Pos::is_new(900, 900)));
    // Notas atadas a una carta del campo: se sueltan y se vuelven a atar, y
    // se sueltan solas cuando la carta sale del campo.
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
        "solo a cartas del campo"
    );
    m.do_it(Action::Move {
        cards: vec![attached],
        to: a(Zone::Graveyard, Position::Top),
        how: None,
    });
    assert_eq!(m.p().notes[0].card, None, "se suelta al salir del campo");
    m.do_it(Action::RemoveNote { id: note });
    m.do_it(Action::Move {
        cards: vec![attached],
        to: battlefield(None),
        how: None,
    });
    // Adjuntar.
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
        "sin ciclos"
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
    // Copia ficha.
    let before = m.zone(ME, Zone::Battlefield).len();
    m.do_it(Action::TokenCopy { cards: vec![bear] });
    let copy = *m.zone(ME, Zone::Battlefield).last().unwrap();
    assert_eq!(m.zone(ME, Zone::Battlefield).len(), before + 1);
    assert!(m.c(copy).is_token && m.c(copy).copy_of == Some(bear));
    // Habilidad a la pila y resolverla: desaparece.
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
    // Flechas.
    m.do_it(Action::Arrow {
        from: Endpoint::Card(bear),
        to: Endpoint::Player(OTHER),
        kind: ArrowKind::Attack,
    });
    assert_eq!(m.p().arrows.len(), 1);
    m.do_it(Action::RemoveArrows { from: None });
    assert!(m.p().arrows.is_empty());
    // Quitar una sola (v7): la de ataque al otro se va y la de objetivo se queda.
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
    // La de otro no se toca, y una que ya no está se rechaza sin cambiar nada.
    let foreign = Action::RemoveArrow {
        from: Endpoint::Card(bear),
        to: Endpoint::Player(OTHER),
        kind: ArrowKind::Target,
    };
    assert_eq!(m.how(OTHER, foreign), Err(Rejection::NotFound));
    assert_eq!(m.p().arrows.len(), 1);
    m.do_it(Action::RemoveArrows { from: None });
    // El tapete (v8): su prueba entera va aparte.
    m.do_it(Action::ChangePlaymat { playmat: None });
    // Dar el control: al campo del otro, sigue siendo mía.
    m.do_it(Action::GiveControl {
        cards: vec![copy],
        to: OTHER,
    });
    assert!(m.zone(OTHER, Zone::Battlefield).contains(&copy));
    assert_eq!(m.c(copy).controller, OTHER);
    // Tomar el control: vuelve al campo de quien la toma.
    m.do_it(Action::TakeControl {
        cards: vec![copy],
        until_end_of_turn: false,
    });
    assert!(m.zone(ME, Zone::Battlefield).contains(&copy));
    assert_eq!(m.c(copy).controller, ME);
    // Por otro jugador: que robe una; y mirar su mano.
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
    // Enseñar una carta de la mano a todos y taparla.
    let shown = m.zone(ME, Zone::Hand)[0];
    m.do_it(Action::ShowEveryone { cards: vec![shown] });
    m.do_it(Action::StopShowing { cards: vec![shown] });

    // ── Biblioteca ──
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
        "deja de estar revelada"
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

    // ── Campo entero ──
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
    m.do_it(Action::TakeFromPile { pile, n: 2 });
    assert_eq!(m.c(pile).amount, 3);
    m.do_it(Action::SwapPile { pile, delta: 4 });
    assert_eq!(m.c(pile).amount, 7);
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
    });
    assert_eq!(m.c(soldiers[0]).amount, 2);
    assert!(!m.p().cards.contains_key(&soldiers[1]));
    m.do_it(Action::Detach { pile: soldiers[0] });
    assert_eq!(m.c(soldiers[0]).amount, 1);

    // ── Jugadores ──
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
        "criatura al campo"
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
        "sin fantasma con dos jugadores"
    );
    assert_eq!(
        m.how(ME, Action::AddGhost),
        Err(Rejection::NotFound),
        "los fantasmas son del solitario"
    );
    m.do_it(Action::Signal {
        signal: Some(Signal::Wait),
    });
    m.do_it(Action::Pause { value: true });
    m.do_it(Action::Pause { value: false });
    m.do_it(Action::ExtraTurn { player: ME });
    m.do_it(Action::PassTurn);
    assert_eq!(m.p().turn.active, ME, "turno extra");
    m.do_it(Action::PassTurn);
    assert_eq!(m.p().turn.active, OTHER);
    assert_eq!(m.how(ME, Action::PassTurn), Err(Rejection::OutOfTurn));
    m.do_it(Action::SkipTurn { player: OTHER });
    assert_eq!(m.p().turn.active, ME);
    // ── Azar ──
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
    // ── Pila ──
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
        "instantáneo al cementerio"
    );
    // ── Exilio, cementerio ──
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
    // ── Comunicación y fin ──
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

    // Lo del solitario y Planechase/Archenemy, en su mesa.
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
    assert_eq!(s.p().ghost.as_ref().unwrap().poison, 0, "nunca negativo");
    s.do_it(Action::GhostPoison { delta: 2 });
    let attacker = s.zone(ME, Zone::Command)[0];
    s.do_it(Action::Arrow {
        from: Endpoint::Card(attacker),
        to: Endpoint::Ghost,
        kind: ArrowKind::Attack,
    });
    assert_eq!(s.p().arrows.last().unwrap().to, Endpoint::Ghost);
    // Los otros rivales imaginados: cada uno con su cuenta, aparte del primero.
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
    assert_eq!(s.p().ghost, first, "el primero no se entera");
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
    // Quitar uno se lleva sus flechas y las de los de detrás siguen a quien apuntaban.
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
    // Hasta nueve en total.
    for _ in 0..7 {
        s.do_it(Action::AddGhost);
    }
    assert_eq!(s.p().extra_ghosts.len(), mesa::model::MAX_GHOSTS - 1);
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
    s.do_it(Action::Concede);
    made.extend(s.made);
    // Planos y planes: una partida con ellos.
    let mut cfg = config(1);
    cfg.variants.planechase = true;
    for (i, name_text) in ["Plano A", "Plano B"].iter().enumerate() {
        let mut o = origin(name_text, "Plane — X", 0);
        o.deck_card = format!("pl{i}");
        cfg.players[0]
            .library_zone
            .cards
            .push(mesa::setup::TableCard {
                deck_card: o.deck_card.clone(),
                section: mesa::setup::TableSection::Plane,
                origin: o,
            });
    }
    let plan = origin("Plan", "Scheme", 0);
    cfg.players[0]
        .library_zone
        .cards
        .push(mesa::setup::TableCard {
            deck_card: "plan".into(),
            section: mesa::setup::TableSection::Scheme,
            origin: plan,
        });
    let p = mesa::setup::initialize("x".into(), cfg, 1, 0).unwrap();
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
    // Reiniciar lo hace la sesión: el motor lo rechaza.
    assert_eq!(pc.how(ME, Action::Restart), Err(Rejection::NotAllowed));
    made.insert("Reiniciar");

    let all: BTreeSet<&str> = ALL.iter().copied().collect();
    let missing: Vec<_> = all.difference(&made).collect();
    assert!(missing.is_empty(), "acciones sin probar: {missing:?}");
}

const ALL: &[&str] = &[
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
    // El otro lo manda «a su mano»: va a la mía.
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
    // Lo oculto de otro (su mano) no se toca mientras no se ve.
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
    // Mirada (Thoughtseize), sí: la descarto y va a su cementerio.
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
    // Mirar su biblioteca también se puede (Gonti, Bribery…).
    m.do_it(Action::Look {
        from: OTHER,
        n: 1,
        from_side: Side::Top,
    });
    // Y su vida, siempre.
    m.do_it(Action::Life {
        player: OTHER,
        delta: -2,
    });
}

#[test]
fn what_is_visible_is_for_everyone() {
    let mut m = Table::is_new(2);
    let bear = m.put_on_battlefield("Bear");
    // El otro gira mi criatura, le pone contadores y la manda a mi mano.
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
    // Y la copia que hace de ella es suya (Clone).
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
        "a la mano de su dueño"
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
    // Bojuka Bog: exiliar su cementerio.
    m.do_it(by(Action::ExileAll {
        zone: Zone::Graveyard,
    }));
    assert!(m.zone(OTHER, Zone::Graveyard).is_empty());
    // Una ficha para él (Beast Within, Forbidden Orchard…).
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
    // Descarte al azar (Hymn to Tourach).
    let hand = m.zone(OTHER, Zone::Hand).len();
    m.do_it(by(Action::Discard {
        mode: DiscardMode::Random(1),
    }));
    assert_eq!(m.zone(OTHER, Zone::Hand).len(), hand - 1);
    // Lo del turno no se hace por nadie.
    assert_eq!(m.how(ME, by(Action::PassTurn)), Err(Rejection::NotAllowed));
    // Revelar la de arriba de otro, sí; taparle la que él enseña, no.
    m.do_it(by(Action::RevealTop { n: 1 }));
    assert_eq!(
        m.how(ME, by(Action::HideTop { n: 1 })),
        Err(Rejection::NotPermitted)
    );
    // Su dueño sí la deja de revelar.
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
    assert_eq!(me.life, life, "recupera los 3 que había, no 5");
    // Sin nada apuntado, quitar no cambia la vida.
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
    // Un tutor: una carta cualquiera de la biblioteca, arriba.
    let chosen = m.zone(ME, Zone::Library)[7];
    m.do_it(Action::Move {
        cards: vec![chosen],
        to: a(Zone::Library, Position::Top),
        how: None,
    });
    assert_eq!(m.zone(ME, Zone::Library)[0], chosen);
    m.do_it(Action::Draw { n: 1 });
    assert_eq!(m.zone(ME, Zone::Hand).last(), Some(&chosen));
    // Robada por error: vuelve arriba y es la que se roba otra vez.
    m.do_it(Action::Move {
        cards: vec![chosen],
        to: a(Zone::Library, Position::Top),
        how: None,
    });
    assert_eq!(m.zone(ME, Zone::Library)[0], chosen);
    m.do_it(Action::Draw { n: 1 });
    assert_eq!(m.zone(ME, Zone::Hand).last(), Some(&chosen));
    // Con varias a la vez, la última de la lista queda arriba del todo.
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
        "roba al empezar"
    );
    assert!(m.c(bear).tapped, "lo mío no se endereza en su turno");
    m.how(OTHER, Action::PassTurn).unwrap();
    assert!(!m.c(bear).tapped, "se endereza en el mío");
    assert_eq!(m.p().turn.round, 2);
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
    // Se editan como cualquier otro: fijar el valor y dejarlo en 0 lo quita.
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
        "el temporal no sobrevive al fin del turno"
    );
    assert_eq!(m.c(bear).counters["+1/+1"], 3, "el permanente sí");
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
    });
    m.do_it(Action::GiveControl {
        cards: vec![bear],
        to: OTHER,
    });
    for id in [bear, sword, critter] {
        assert!(
            m.zone(OTHER, Zone::Battlefield).contains(&id),
            "{id:?} en su campo"
        );
        assert!(!m.zone(ME, Zone::Battlefield).contains(&id));
        assert_eq!(m.c(id).controller, OTHER);
    }
    assert_eq!(
        m.c(bear).counters["+1/+1"],
        3,
        "sus contadores van con ella"
    );
    assert_eq!(m.c(sword).counters["oil"], 2, "y los del equipo");
    assert_eq!(m.c(sword).attached_to, Some(bear), "sigue adjunto");
    assert_eq!(m.c(critter).grouped_under, Some(bear), "y amontonado");
    // El dueño sigue siendo el mismo.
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
    // Mi aura, en mi campo, sobre la criatura que ahora controla el otro.
    m.do_it(Action::Attach {
        card: aura,
        to: Some(bear),
    });
    // Cuando el otro me la devuelve, lo mío ya estaba aquí: no se mueve ni se suelta.
    m.how(
        OTHER,
        Action::GiveControl {
            cards: vec![bear],
            to: ME,
        },
    )
    .unwrap();
    assert_eq!(m.c(aura).attached_to, Some(bear), "sigue adjunta");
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
    // Tomar lo que ya es mío no hace nada.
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
    assert_eq!(m.c(bear).controller, OTHER, "vuelve al pasar el turno");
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
    // A mi campo: sí (reanimar lo del otro).
    m.do_it(Action::Move {
        cards: vec![id],
        to: battlefield(None),
        how: None,
    });
    assert!(m.zone(ME, Zone::Battlefield).contains(&id));
    assert_eq!(m.c(id).controller, ME);
    assert_eq!(m.c(id).owner, OTHER, "sigue siendo del otro");
    // Y si va a la mano, vuelve a la del dueño.
    m.do_it(Action::Move {
        cards: vec![id],
        to: a(Zone::Hand, Position::Top),
        how: None,
    });
    assert!(m.zone(OTHER, Zone::Hand).contains(&id));
}

#[test]
fn hand_card_shown_to_all_and_hidden_again() {
    use mesa::visibility::{sees, Viewer};
    let mut m = Table::is_new(2);
    let id = m.zone(ME, Zone::Hand)[0];
    let would_see = |m: &Table, viewer| {
        let p = m.p();
        let (zone, i) = p.location(id).unwrap();
        sees(p, &p.cards[&id], &zone, i, viewer)
    };
    assert!(!would_see(&m, Viewer::Player(OTHER)), "oculta");
    m.do_it(Action::ShowEveryone { cards: vec![id] });
    assert!(would_see(&m, Viewer::Player(OTHER)), "la ve el otro");
    assert!(would_see(&m, Viewer::Spectator), "y quien solo mira");
    m.do_it(Action::StopShowing { cards: vec![id] });
    assert!(!would_see(&m, Viewer::Player(OTHER)), "tapada otra vez");
    assert!(would_see(&m, Viewer::Player(ME)), "yo la sigo viendo");
    // No se muestra lo ajeno que no se ve.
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
    // La veo, pero no es mía: ni a todos, ni a un tercero, ni volver a taparla.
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
                to: vec![mesa::PlayerId(2)],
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
    // Su dueño sí.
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
    // Telepathy, Lantern of Insight: que lo enseñe, sí.
    assert!(m.how(ME, by(Action::RevealHand { value: true })).is_ok());
    assert!(m
        .how(ME, by(Action::PlayWithTopRevealed { value: true }))
        .is_ok());
    // Taparlo es suyo.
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

/// El tapete se cambia a media partida (v8): cada uno el suyo, solo una imagen
/// propia bien formada, y deshacer no se lo lleva.
#[test]
fn playmat_changes_mid_game_and_undo_keeps_it() {
    use mesa::model::ImageRef;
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
    // Deshacer se salta el tapete: deshace lo de antes y el tapete se queda.
    m.do_it(Action::Undo { until: None });
    assert!(!m.zone(ME, Zone::Battlefield).contains(&put_on_battlefield));
    assert_eq!(m.p().player(ME).unwrap().playmat, Some(new_card.clone()));
    // Lo que no es una imagen propia con sentido se rechaza sin cambiar nada.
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
