//! Pruebas de la partida en red en el mismo proceso: nodos de iroh sin relé
//! (direcciones locales), un anfitrión y sus invitados, cada uno con su
//! sesión en memoria (`MesaEnMemoria`).

use std::sync::Arc;
use std::time::Duration;

use iroh::{Endpoint, SecretKey};
use mesa::action::{Action, Destination, DestinationZone, Position};
use mesa::model::{Outcome, Pos, Team, WinMethod, Zone, ZoneRef};
use mesa::{PlayerId, Rng, TeamId};

use super::code::{new_secret, Code};
use super::guest::{join_game, GuestLink, JoinInfo};
use super::host::{handle, start_game, watch_absent, Host};
use super::images::{fetch_custom, have_it, raw_path, ImageSource};
use super::latency;
use super::node::{create, Relay, ALPN_TABLE};
use super::protocol::{datagram_from_bytes, Datagram, PlayerLink, RoomRole, ToHost};
use super::table::{MemoryTable, NetNotice, Table};
use crate::table::images::custom_path_in;
use crate::table::matches::SideboardView;
use crate::table::session::tests::test_deck;
use crate::table::session::{NetSession, TableConfig, TablePlayer};
use mesa::format::{Format, TeamMode, Variants};
use mesa::model::ImageRef;
use mesa::setup::{TableDeck, TableSection};
use mesa::sparring::Intensity;

struct TestPlayer {
    table: MemoryTable,
    ep: Endpoint,
    connection: Option<GuestLink>,
}

struct TestGame {
    host_state: Arc<Host>,
    host: TestPlayer,
    guests: Vec<TestPlayer>,
    code: Code,
    /// La tarea que atiende a los que llegan al anfitrión.
    acceptor: tokio::task::JoinHandle<()>,
}

pub(super) async fn wait_for(what: &str, cond: impl Fn() -> bool) {
    for _ in 0..500 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no llegó: {what}");
}

pub(super) fn seq(m: &MemoryTable) -> Option<u64> {
    m.with_session(|s| s.as_ref().map(|s| s.game().seq))
}

pub(super) fn fingerprint(m: &MemoryTable) -> Option<String> {
    m.with_session(|s| s.as_ref().map(|s| mesa::fingerprint(s.game())))
}

pub(super) fn pending(m: &MemoryTable) -> usize {
    m.with_session(|s| match s.as_ref().and_then(|s| s.net.as_ref()) {
        Some(NetSession::Guest(i)) => i.pending.len(),
        _ => 0,
    })
}

/// Un anfitrión y `n` invitados en la sala, y la partida empezada.
async fn game(n: usize) -> TestGame {
    game_with((0..n).map(|_| test_deck()).collect()).await
}

/// Lo mismo, con el deck de cada invitado.
async fn game_with(decks: Vec<TableDeck>) -> TestGame {
    adjusted_game(decks, test_deck(), &[], |_| {}).await
}

/// Lo mismo, con el deck del anfitrión, el orden de los asientos de los
/// invitados (índices por orden de llegada; vacío, el de llegada) y lo que
/// el anfitrión cambie de la configuración (equipos, al mejor de…). Los
/// invitados de `config.jugadores` tras el anfitrión son lo que eligió de
/// cada uno, por asiento.
async fn adjusted_game(
    decks: Vec<TableDeck>,
    host_deck: TableDeck,
    order: &[usize],
    adjust: impl FnOnce(&mut TableConfig),
) -> TestGame {
    let n = decks.len();
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_max_level(tracing::Level::INFO)
        .try_init();
    let host = TestPlayer {
        table: MemoryTable::default(),
        ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
        connection: None,
    };
    let host_state = Host::create("Host".into(), new_secret().unwrap());
    *host_state.deck.lock().unwrap() = Some("Prueba".into());
    let acceptor = tokio::spawn(handle(
        host.ep.clone(),
        host_state.clone(),
        host.table.clone(),
    ));
    let code = Code {
        addr: host.ep.addr(),
        secret: host_state.secret().to_string(),
    };
    let mut guests = Vec::new();
    for (i, deck) in decks.into_iter().enumerate() {
        let mut j = TestPlayer {
            table: MemoryTable::default(),
            ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
            connection: None,
        };
        let c = join_game(
            j.ep.clone(),
            JoinInfo {
                code: code.clone(),
                nickname: format!("Invitado {i}"),
                role: RoomRole::Player,
                deck: Some(deck),
            },
            j.table.clone(),
        )
        .await
        .unwrap();
        j.connection = Some(c);
        guests.push(j);
        // Que lleguen en orden (el asiento es el orden de llegada).
        wait_for("el deck en la sala", || {
            host_state.ready_to_start().len() == i + 1
        })
        .await;
    }
    wait_for("los decks de la sala", || {
        host_state.ready_to_start().len() == n
    })
    .await;
    let mut config = TableConfig {
        extra_ghosts: None,
        players: vec![TablePlayer {
            deck_id: "d".into(),
            name: "Host".into(),
            color: "#e11d48".into(),
            list: None,
            team: None,
        }],
        format: Format::Constructed,
        variants: Variants::default(),
        options: None,
        intensity: Intensity::Off,
        teams: Vec::new(),
        best_of: None,
        first: None,
    };
    adjust(&mut config);
    // Las conexiones de la sala son 1, 2, 3… por orden de llegada.
    let arrival: Vec<u64> = host_state
        .ready_to_start()
        .into_iter()
        .map(|(c, ..)| c)
        .collect();
    let by_seat: Vec<u64> = order.iter().map(|i| arrival[*i]).collect();
    start_game(
        &host_state,
        &host.table,
        host.ep.id(),
        config,
        host_deck,
        &by_seat,
    )
    .unwrap();
    for j in &guests {
        wait_for("la bienvenida", || seq(&j.table).is_some()).await;
    }
    TestGame {
        host_state,
        host,
        guests,
        code,
        acceptor,
    }
}

/// Una jugada al azar del jugador `j` sobre su copia.
pub(super) fn played_session(m: &MemoryTable, j: PlayerId, random: &mut Rng) {
    m.with_session(|s| {
        let Some(s) = s.as_mut() else { return };
        let hand = s.game().zone(&ZoneRef::from(j, Zone::Hand)).to_vec();
        let action = match random.below(6) {
            0 => Action::Draw { n: 1 },
            1 => Action::Mill { n: 1 },
            2 => Action::Life {
                player: j,
                delta: if random.coin() { 1 } else { -1 },
            },
            3 => Action::PassTurn,
            4 if !hand.is_empty() => Action::Move {
                cards: vec![hand[random.below(hand.len() as u64) as usize]],
                to: Destination {
                    zone: DestinationZone::Owned(Zone::Battlefield),
                    player: Some(j),
                    position: Position::OnBattlefield(Pos::is_new(
                        random.below(10_001) as u16,
                        random.below(10_001) as u16,
                    )),
                },
                how: None,
            },
            _ => Action::Shuffle,
        };
        // Lo que el motor rechace (no es su turno…) no importa aquí.
        let _ = s.action(action, None);
    });
}

async fn all_equal(p: &TestGame) {
    for j in &p.guests {
        wait_for("la misma partida en todos", || {
            pending(&j.table) == 0 && seq(&j.table) == seq(&p.host.table)
        })
        .await;
        assert_eq!(fingerprint(&j.table), fingerprint(&p.host.table));
    }
}

async fn everyone_keeps(p: &TestGame) {
    for m in std::iter::once(&p.host.table).chain(p.guests.iter().map(|j| &j.table)) {
        m.with_session(|s| {
            s.as_mut()
                .unwrap()
                .action(Action::KeepHand { to_bottom: vec![] }, None)
                .unwrap()
        });
    }
    all_equal(p).await;
}

#[tokio::test]
async fn three_players_200_plays_end_with_same_game() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let mut random = Rng::new(7);
    for k in 0..200 {
        let who = random.below(3) as usize;
        let m = if who == 0 {
            &p.host.table
        } else {
            &p.guests[who - 1].table
        };
        played_session(m, PlayerId(who as u8), &mut random);
        // De vez en cuando se deja respirar a la red.
        if k % 10 == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    all_equal(&p).await;
    let n = seq(&p.host.table).unwrap();
    // Las que el motor rechaza (no es su turno…) no cuentan.
    assert!(n > 80, "solo {n} eventos");
    // La sala avisó a la pantalla del invitado al empezar.
    assert!(p.guests[0]
        .table
        .notices
        .lock()
        .unwrap()
        .contains(&NetNotice::Started));
}

#[tokio::test]
async fn a_dropped_guest_returns_to_the_same_game() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    p.host_state.cut_off(PlayerId(2));
    // Mientras vuelve, los otros juegan.
    let mut random = Rng::new(11);
    for _ in 0..40 {
        let who = random.below(2) as usize;
        let m = if who == 0 {
            &p.host.table
        } else {
            &p.guests[0].table
        };
        played_session(m, PlayerId(who as u8), &mut random);
    }
    wait_for("que intente volver", || {
        p.guests[1]
            .table
            .notices
            .lock()
            .unwrap()
            .iter()
            .any(|a| matches!(a, NetNotice::Reconnecting { .. }))
    })
    .await;
    wait_for("que vuelva", || {
        p.guests[1]
            .table
            .notices
            .lock()
            .unwrap()
            .contains(&NetNotice::Connected)
    })
    .await;
    // Y sigue jugando.
    played_session(&p.guests[1].table, PlayerId(2), &mut random);
    all_equal(&p).await;
}

#[tokio::test]
async fn wrong_secret_or_version_cannot_join() {
    let p = game(1).await;
    let ep = create(SecretKey::generate(), Relay::None).await.unwrap();
    let bad = Code {
        addr: p.code.addr.clone(),
        secret: new_secret().unwrap(),
    };
    let e = join_game(
        ep.clone(),
        JoinInfo {
            code: bad,
            nickname: "Intruso".into(),
            role: RoomRole::Player,
            deck: Some(test_deck()),
        },
        MemoryTable::default(),
    )
    .await
    .unwrap_err();
    assert_eq!(e.params["motivo"], "codigo");
    // Con el código bueno pero la partida ya empezada, como jugador no.
    let e = join_game(
        ep,
        JoinInfo {
            code: p.code.clone(),
            nickname: "Tarde".into(),
            role: RoomRole::Player,
            deck: Some(test_deck()),
        },
        MemoryTable::default(),
    )
    .await
    .unwrap_err();
    assert_eq!(e.params["motivo"], "empezada");
}

pub(super) fn is_host(m: &MemoryTable) -> bool {
    m.with_session(|s| {
        matches!(
            s.as_ref().and_then(|s| s.net.as_ref()),
            Some(NetSession::Host(_))
        )
    })
}

pub(super) fn guest_epoch(m: &MemoryTable) -> Option<u32> {
    m.with_session(|s| match s.as_ref().and_then(|s| s.net.as_ref()) {
        Some(NetSession::Guest(i)) => Some(i.epoch),
        _ => None,
    })
}

pub(super) fn is_active(m: &MemoryTable) -> bool {
    m.with_session(|s| match s.as_ref().and_then(|s| s.net.as_ref()) {
        Some(NetSession::Host(a)) => a.is_active(),
        _ => false,
    })
}

fn act(m: &MemoryTable, action: Action) -> Result<(), String> {
    m.with_session(|s| s.as_mut().unwrap().action(action, None))
        .map_err(|e| e.params.get("motivo").cloned().unwrap_or_default())
}

#[tokio::test]
async fn another_player_continues_when_host_leaves() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let mut random = Rng::new(3);
    for _ in 0..100 {
        let who = random.below(3) as usize;
        let m = if who == 0 {
            &p.host.table
        } else {
            &p.guests[who - 1].table
        };
        played_session(m, PlayerId(who as u8), &mut random);
    }
    all_equal(&p).await;
    let before = seq(&p.guests[0].table).unwrap();
    // Todos saben quién es quién, con su dirección.
    let nodes = p.guests[1]
        .table
        .with_session(|s| match s.as_ref().and_then(|s| s.net.as_ref()) {
            Some(NetSession::Guest(i)) => i.nodes.clone(),
            _ => Vec::new(),
        });
    assert_eq!(nodes.len(), 3);
    assert!(nodes.iter().all(|n| n.address.is_some()), "{nodes:?}");
    // Se va el anfitrión (se cierra su app).
    p.host.ep.close().await;
    // B (el jugador 1) sigue de anfitrión solo, con su copia; C lo encuentra.
    let b = &p.guests[0];
    let c = &p.guests[1];
    wait_for("que B sea el anfitrión", || is_host(&b.table)).await;
    wait_for("que C se una a B", || guest_epoch(&c.table) == Some(2)).await;
    // Con 2 de 3, B tiene la mayoría y deja jugar.
    wait_for("que B juegue", || is_active(&b.table)).await;
    assert!(notices(&c.table).contains(&NetNotice::NewHost {
        player: PlayerId(1),
        is_me: false
    }));
    assert!(notices(&b.table).contains(&NetNotice::NewHost {
        player: PlayerId(1),
        is_me: true
    }));
    // Otras 100 jugadas entre B y C.
    for _ in 0..100 {
        let who = 1 + random.below(2) as usize;
        let m = &p.guests[who - 1].table;
        played_session(m, PlayerId(who as u8), &mut random);
    }
    wait_for("la misma partida en B y C", || {
        pending(&c.table) == 0 && seq(&c.table) == seq(&b.table)
    })
    .await;
    assert_eq!(fingerprint(&c.table), fingerprint(&b.table));
    let after = seq(&b.table).unwrap();
    assert!(after > before + 50, "{before} → {after}");
}

#[tokio::test]
async fn with_two_players_the_survivor_waits() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    p.host.ep.close().await;
    let b = &p.guests[0];
    wait_for("que B herede la partida", || is_host(&b.table)).await;
    // 1 de 2 no es la mayoría: no se juega.
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!is_active(&b.table));
    assert_eq!(
        act(&b.table, Action::Draw { n: 1 }),
        Err("sin_mayoria".into())
    );
    assert!(notices(&b.table).contains(&NetNotice::Majority {
        active: false,
        connected: 1,
        total: 2
    }));
}

#[tokio::test]
async fn spectator_keeps_watching_with_new_host() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let watcher = TestPlayer {
        table: MemoryTable::default(),
        ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
        connection: None,
    };
    let _c = join_game(
        watcher.ep.clone(),
        JoinInfo {
            code: p.code.clone(),
            nickname: "Mira".into(),
            role: RoomRole::Spectator,
            deck: None,
        },
        watcher.table.clone(),
    )
    .await
    .unwrap();
    let epoch =
        |m: &MemoryTable| m.spectator_view(|v| v.as_ref().map(|v| (v.epoch, v.nodes.len())));
    wait_for("la vista con los nodos", || {
        epoch(&watcher.table) == Some((1, 3))
    })
    .await;
    p.host.ep.close().await;
    let b = &p.guests[0];
    wait_for("que B juegue", || is_active(&b.table)).await;
    wait_for("que el espectador mire a B", || {
        epoch(&watcher.table).map(|e| e.0) == Some(2)
    })
    .await;
    // Lo que se juega con B le llega.
    let before = watcher
        .table
        .spectator_view(|v| v.as_ref().map(|v| v.view.version));
    act(&b.table, Action::Draw { n: 1 }).unwrap();
    wait_for("el parche de B", || {
        watcher
            .table
            .spectator_view(|v| v.as_ref().map(|v| v.view.version))
            > before
    })
    .await;
}

#[tokio::test]
async fn lonely_host_pauses_then_joins_the_new_one() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    // El anfitrión pierde la red: ya no atiende a nadie y se le cortan los
    // dos, pero su app sigue abierta.
    p.acceptor.abort();
    p.host_state.cut_off(PlayerId(1));
    p.host_state.cut_off(PlayerId(2));
    let (b, c) = (&p.guests[0], &p.guests[1]);
    // Con 1 de 3, se para: no puede seguir mientras los otros dos eligen.
    wait_for("que el anfitrión se pare", || !p.host_state.is_active()).await;
    assert_eq!(
        act(&p.host.table, Action::Draw { n: 1 }),
        Err("sin_mayoria".into())
    );
    wait_for("que B sea el anfitrión", || is_host(&b.table)).await;
    wait_for("que C se una a B", || guest_epoch(&c.table) == Some(2)).await;
    wait_for("que B juegue", || is_active(&b.table)).await;
    // El de antes se une a B como invitado.
    wait_for("que el anfitrión de antes se una a B", || {
        guest_epoch(&p.host.table) == Some(2)
    })
    .await;
    assert!(p.host_state.is_finished());
    act(&b.table, Action::Draw { n: 1 }).unwrap();
    act(&p.host.table, Action::Draw { n: 1 }).unwrap();
    for m in [&c.table, &p.host.table] {
        wait_for("todos con la partida de B", || {
            pending(m) == 0 && seq(m) == seq(&b.table)
        })
        .await;
        assert_eq!(fingerprint(m), fingerprint(&b.table));
    }
}

#[tokio::test]
async fn host_leaving_passes_game_to_first_remaining() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let (b, c) = (&p.guests[0], &p.guests[1]);
    // Se va por su pie (salir de la mesa): cede, no cierra.
    assert!(p.host_state.leave().await);
    wait_for("que B sea el anfitrión", || is_host(&b.table)).await;
    wait_for("que C se una a B", || guest_epoch(&c.table) == Some(2)).await;
    // Con 2 de 2 (el que se fue no cuenta), B deja jugar.
    wait_for("que B juegue", || is_active(&b.table)).await;
    assert!(notices(&c.table).contains(&NetNotice::NewHost {
        player: PlayerId(1),
        is_me: false
    }));
    // Nadie ha visto la partida cerrada.
    assert!(!notices(&b.table).contains(&NetNotice::Closed));
    assert!(!notices(&c.table).contains(&NetNotice::Closed));
    let mut random = Rng::new(11);
    for _ in 0..60 {
        let who = 1 + random.below(2) as usize;
        played_session(&p.guests[who - 1].table, PlayerId(who as u8), &mut random);
    }
    wait_for("la misma partida en B y C", || {
        pending(&c.table) == 0 && seq(&c.table) == seq(&b.table)
    })
    .await;
    assert_eq!(fingerprint(&c.table), fingerprint(&b.table));
}

#[tokio::test]
async fn with_two_players_survivor_continues_when_host_leaves() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    let b = &p.guests[0];
    assert!(p.host_state.leave().await);
    wait_for("que B herede la partida", || is_host(&b.table)).await;
    // El que se fue a propósito no cuenta: 1 de 1 es mayoría (si se hubiera
    // caído, B esperaría a que volviera).
    wait_for("que B juegue", || is_active(&b.table)).await;
    act(&b.table, Action::Draw { n: 1 }).unwrap();
}

#[tokio::test]
async fn host_yields_to_named_successor_despite_lower_seat_down() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let (b, c) = (&p.guests[0], &p.guests[1]);
    // B (asiento 1) se cae; el anfitrión se va y deja la partida a C, el único
    // conectado, sin que C pierda tiempo probando con B.
    b.ep.close().await;
    wait_for("que se note que falta B", || {
        p.host_state
            .absent_players()
            .iter()
            .any(|a| a.player == PlayerId(1))
    })
    .await;
    assert!(p.host_state.leave().await);
    wait_for("que C sea el anfitrión", || is_host(&c.table)).await;
}

#[tokio::test]
async fn with_no_successor_host_closes_the_game() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    let b = &p.guests[0];
    p.host_state.cut_off(PlayerId(1));
    wait_for("que se note que falta", || {
        p.host_state
            .absent_players()
            .iter()
            .any(|a| a.player == PlayerId(1))
    })
    .await;
    assert!(!p.host_state.leave().await);
    assert!(p.host_state.is_finished());
    // B no llega a enterarse (ya no estaba): sigue como estaba.
    assert!(!is_host(&b.table));
}

#[tokio::test]
async fn spectator_keeps_watching_when_host_leaves() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let watcher = TestPlayer {
        table: MemoryTable::default(),
        ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
        connection: None,
    };
    let _c = join_game(
        watcher.ep.clone(),
        JoinInfo {
            code: p.code.clone(),
            nickname: "Mira".into(),
            role: RoomRole::Spectator,
            deck: None,
        },
        watcher.table.clone(),
    )
    .await
    .unwrap();
    let epoch =
        |m: &MemoryTable| m.spectator_view(|v| v.as_ref().map(|v| (v.epoch, v.nodes.len())));
    wait_for("la vista con los nodos", || {
        epoch(&watcher.table) == Some((1, 3))
    })
    .await;
    assert!(p.host_state.leave().await);
    let b = &p.guests[0];
    wait_for("que B juegue", || is_active(&b.table)).await;
    wait_for("que el espectador mire a B", || {
        epoch(&watcher.table).map(|e| e.0) == Some(2)
    })
    .await;
}

#[tokio::test]
async fn spectator_sees_hidden_only_once_revealed() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    let watcher = TestPlayer {
        table: MemoryTable::default(),
        ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
        connection: None,
    };
    join_game(
        watcher.ep.clone(),
        JoinInfo {
            code: p.code.clone(),
            nickname: "Mira".into(),
            role: RoomRole::Spectator,
            deck: None,
        },
        watcher.table.clone(),
    )
    .await
    .unwrap();
    let version = |m: &MemoryTable| m.spectator_view(|v| v.as_ref().map(|v| v.view.version));
    wait_for("la vista del espectador", || {
        version(&watcher.table).is_some()
    })
    .await;
    // Nada de una mano ni de una biblioteca lleva su identidad.
    let hidden_ones = |m: &MemoryTable| {
        m.spectator_view(|v| {
            v.as_ref().map_or(0, |v| {
                v.view
                    .cards
                    .iter()
                    .filter(|c| {
                        matches!(
                            c.zone,
                            ZoneRef::Owned {
                                zone: Zone::Hand | Zone::Library,
                                ..
                            }
                        ) && c.origin.is_some()
                    })
                    .count()
            })
        })
    };
    assert_eq!(hidden_ones(&watcher.table), 0);
    // El anfitrión baja una carta de la mano: el espectador la ve entonces.
    let card = p.host.table.with_session(|s| {
        let s = s.as_mut().unwrap();
        let c = s.game().zone(&ZoneRef::from(PlayerId(0), Zone::Hand))[0];
        s.action(
            Action::Move {
                cards: vec![c],
                to: Destination {
                    zone: DestinationZone::Owned(Zone::Battlefield),
                    player: Some(PlayerId(0)),
                    position: Position::OnBattlefield(Pos::is_new(5_000, 5_000)),
                },
                how: None,
            },
            None,
        )
        .unwrap();
        c
    });
    let last = seq(&p.host.table);
    wait_for("el parche del espectador", || {
        version(&watcher.table) == last
    })
    .await;
    let view = watcher.table.spectator_view(|v| {
        v.as_ref()
            .and_then(|v| v.view.cards.iter().find(|c| c.id == card).cloned())
    });
    assert!(view.and_then(|c| c.origin).is_some());
    assert_eq!(hidden_ones(&watcher.table), 0);
    // Y no puede jugar.
    let r = watcher.table.with_session(|s| s.is_none());
    assert!(r, "el espectador no tiene partida");
}

#[tokio::test]
async fn custom_images_arrive_via_host_with_their_hash() {
    use sha2::{Digest, Sha256};
    let fingerprint = |b: &[u8]| -> String {
        Sha256::digest(b)
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect()
    };
    let img = image::RgbaImage::from_pixel(100, 140, image::Rgba([200, 30, 30, 255]));
    let jpg = proxy_core::imaging::encode::jpeg(&img, 85).unwrap();
    let good_hash = fingerprint(&jpg);
    // Una que dice ser otra cosa: su fichero no tiene esa huella.
    let fake_hash = fingerprint(b"otra cosa");
    let mut deck = test_deck();
    deck.cards[0].origin.faces[0] = ImageRef::Custom {
        sha256: good_hash.clone(),
        width: 100,
        height: 140,
    };
    deck.cards[1].origin.faces[0] = ImageRef::Custom {
        sha256: fake_hash.clone(),
        width: 100,
        height: 140,
    };
    let p = game_with(vec![deck, test_deck()]).await;
    let b = &p.guests[0];
    let c = &p.guests[1];
    let write_file = |path: std::path::PathBuf, bytes: &[u8]| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    };
    write_file(custom_path_in(&b.table.folder, &good_hash), &jpg);
    write_file(custom_path_in(&b.table.folder, &fake_hash), &jpg);
    // C se la pide al anfitrión, que se la pide a B.
    let conn = c.connection.as_ref().unwrap().connection().unwrap();
    fetch_custom(&c.table, ImageSource::Guest(conn.clone()), &good_hash)
        .await
        .unwrap();
    assert!(have_it(&c.table.folder, &good_hash));
    assert_eq!(
        std::fs::read(raw_path(&c.table.folder, &good_hash)).unwrap(),
        jpg
    );
    // El anfitrión se quedó con una copia (para el siguiente que la pida).
    assert!(have_it(&p.host.table.folder, &good_hash));
    // La falsa no llega a nadie.
    assert!(fetch_custom(&c.table, ImageSource::Guest(conn), &fake_hash)
        .await
        .is_err());
    assert!(!have_it(&c.table.folder, &fake_hash));
    // Y lo que no es de la partida no se sirve.
    assert!(fetch_custom(
        &c.table,
        ImageSource::Host(p.host_state.clone()),
        &fingerprint(b"nada")
    )
    .await
    .is_err());
    for m in [&p.host.table, &b.table, &c.table] {
        let _ = std::fs::remove_dir_all(&m.folder);
    }
}

pub(super) fn notices(m: &MemoryTable) -> Vec<NetNotice> {
    m.notices.lock().map(|v| v.clone()).unwrap_or_default()
}

/// La última tabla de enlaces que apuntó una mesa, con su desfase.
fn latest_links(m: &MemoryTable) -> Option<(i32, Vec<PlayerLink>)> {
    notices(m).into_iter().rev().find_map(|a| match a {
        NetNotice::Links { offset_ms, rows } => Some((offset_ms, rows)),
        _ => None,
    })
}

#[tokio::test]
async fn each_player_knows_latency_and_directness() {
    let p = game(2).await;
    for j in &p.guests {
        wait_for("la tabla de enlaces con los tres", || {
            latest_links(&j.table).is_some_and(|(_, f)| f.len() == 3)
        })
        .await;
        let (offset, rows) = latest_links(&j.table).unwrap();
        // Mismo reloj, misma máquina: el desfase es casi nada.
        assert!(offset.abs() < 200, "desfase {offset}");
        for f in &rows {
            assert!(f.direct, "{f:?} debería ir directo");
            // En la misma máquina; con la máquina cargada (el compilador, el
            // escritorio) un latido tarda más de 50 ms en un runtime de un
            // solo hilo: lo que se comprueba es que se mide y es del orden local.
            assert!(f.rtt_ms < 500, "{f:?}");
        }
    }
    wait_for("la tabla del anfitrión", || {
        latest_links(&p.host.table).is_some_and(|(d, f)| d == 0 && f.len() == 3)
    })
    .await;
}

#[tokio::test]
async fn host_clock_is_computed_even_if_local_is_behind() {
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_max_level(tracing::Level::INFO)
        .try_init();
    let host = create(SecretKey::generate(), Relay::None).await.unwrap();
    let guest = create(SecretKey::generate(), Relay::None).await.unwrap();
    // Un anfitrión de mentira: su reloj va 5 s por delante.
    let ep = host.clone();
    tokio::spawn(async move {
        while let Some(i) = ep.accept().await {
            let Ok(conn) = i.await else { continue };
            tokio::spawn(async move {
                while let Ok(b) = conn.read_datagram().await {
                    if let Some(Datagram::Heartbeat { t }) = datagram_from_bytes(&b) {
                        let t_host = latency::now_ms() + 5_000;
                        latency::send(&conn, &Datagram::Echo { t, t_host });
                    }
                }
            });
        }
    });
    let conn = guest.connect(host.addr(), ALPN_TABLE).await.unwrap();
    let table = MemoryTable::default();
    let task = tokio::spawn(latency::handle_guest(
        conn,
        table.clone(),
        Arc::new(latency::now_ms),
        Duration::from_millis(50),
    ));
    wait_for("diez ecos", || {
        notices(&table)
            .iter()
            .filter(|a| matches!(a, NetNotice::Links { .. }))
            .count()
            >= 10
    })
    .await;
    let (offset, rows) = latest_links(&table).unwrap();
    assert!((offset - 5_000).abs() <= 200, "desfase {offset}");
    let mine = rows.iter().find(|f| f.player == PlayerId(0)).unwrap();
    assert!(mine.direct && mine.rtt_ms < 50, "{mine:?}");
    task.abort();
}

fn ghosts(m: &MemoryTable) -> Vec<(PlayerId, PlayerId, Option<mesa::CardId>, u16, u16)> {
    notices(m)
        .into_iter()
        .filter_map(|a| match a {
            NetNotice::Ghost {
                player,
                board,
                card,
                x,
                y,
                ..
            } => Some((player, board, card, x, y)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn guest_ghost_reaches_host_and_others_with_name() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let conn = p.guests[0]
        .connection
        .as_ref()
        .unwrap()
        .connection()
        .unwrap();
    // Dice ser el jugador 7 y se sale del tablero: el anfitrión lo corrige.
    latency::send(
        &conn,
        &Datagram::Ghost {
            player: PlayerId(7),
            board: PlayerId(1),
            card: None,
            more: vec![],
            x: 60_000,
            y: 2_000,
            t: 1,
        },
    );
    let expected = (PlayerId(1), PlayerId(1), None, 10_000, 2_000);
    wait_for("el fantasma en el anfitrión", || {
        ghosts(&p.host.table).contains(&expected)
    })
    .await;
    wait_for("el fantasma en el otro invitado", || {
        ghosts(&p.guests[1].table).contains(&expected)
    })
    .await;
    // A quien lo mueve no se le devuelve.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(ghosts(&p.guests[0].table).is_empty());
    // Uno repetido o más viejo se tira.
    latency::send(
        &conn,
        &Datagram::Ghost {
            player: PlayerId(1),
            board: PlayerId(1),
            card: None,
            more: vec![],
            x: 1,
            y: 1,
            t: 1,
        },
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(ghosts(&p.host.table).len(), 1);
}

#[tokio::test]
async fn spectator_only_gets_movement_of_visible_cards() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    let watcher = TestPlayer {
        table: MemoryTable::default(),
        ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
        connection: None,
    };
    join_game(
        watcher.ep.clone(),
        JoinInfo {
            code: p.code.clone(),
            nickname: "Mira".into(),
            role: RoomRole::Spectator,
            deck: None,
        },
        watcher.table.clone(),
    )
    .await
    .unwrap();
    wait_for("la vista del espectador", || {
        watcher.table.spectator_view(|v| v.is_some())
    })
    .await;
    // Una carta de la mano del invitado (oculta) y otra del campo del anfitrión.
    let hidden = p.guests[0].table.with_session(|s| {
        s.as_ref()
            .unwrap()
            .game()
            .zone(&ZoneRef::from(PlayerId(1), Zone::Hand))[0]
    });
    let visible = p.host.table.with_session(|s| {
        let s = s.as_mut().unwrap();
        let c = s.game().zone(&ZoneRef::from(PlayerId(0), Zone::Hand))[0];
        s.action(
            Action::Move {
                cards: vec![c],
                to: Destination {
                    zone: DestinationZone::Owned(Zone::Battlefield),
                    player: Some(PlayerId(0)),
                    position: Position::OnBattlefield(Pos::is_new(5_000, 5_000)),
                },
                how: None,
            },
            None,
        )
        .unwrap();
        c
    });
    all_equal(&p).await;
    let conn = p.guests[0]
        .connection
        .as_ref()
        .unwrap()
        .connection()
        .unwrap();
    let move_card = |card, t| {
        latency::send(
            &conn,
            &Datagram::Ghost {
                player: PlayerId(1),
                board: PlayerId(1),
                card: Some(card),
                more: vec![],
                x: 100,
                y: 100,
                t,
            },
        )
    };
    move_card(hidden, 1);
    move_card(visible, 2);
    // Varias a la vez: si una no la ve, no le llega ninguna del grupo.
    latency::send(
        &conn,
        &Datagram::Ghost {
            player: PlayerId(1),
            board: PlayerId(1),
            card: Some(visible),
            more: vec![hidden],
            x: 200,
            y: 200,
            t: 3,
        },
    );
    wait_for("el grupo en el anfitrión", || {
        ghosts(&p.host.table).iter().any(|f| f.3 == 200)
    })
    .await;
    wait_for("el fantasma de la carta visible", || {
        ghosts(&watcher.table).iter().any(|f| f.2 == Some(visible))
    })
    .await;
    assert!(
        !ghosts(&watcher.table).iter().any(|f| f.2 == Some(hidden)),
        "al espectador no se le cuenta lo que no ve"
    );
    assert!(
        !ghosts(&watcher.table).iter().any(|f| f.3 == 200),
        "ni un grupo del que no ve una carta"
    );
    // Los jugadores sí ven el movimiento de la oculta (desde su lado, un dorso).
    wait_for("la oculta en el anfitrión", || {
        ghosts(&p.host.table).iter().any(|f| f.2 == Some(hidden))
    })
    .await;
}

#[tokio::test]
async fn leaver_shows_absent_until_return() {
    let mut p = game(2).await;
    everyone_keeps(&p).await;
    // El jugador 2 se va (cierra su conexión).
    p.guests[1].connection.take().unwrap().leave_game().await;
    wait_for("que el anfitrión lo apunte", || {
        p.host_state
            .absent_players()
            .iter()
            .any(|a| a.player == PlayerId(2))
    })
    .await;
    let sees_it = |m: &MemoryTable| {
        m.notices.lock().unwrap().iter().any(|a| match a {
            NetNotice::AbsentPlayers { rows } => rows.iter().any(|f| f.player == PlayerId(2)),
            _ => false,
        })
    };
    // La pantalla del anfitrión (su vigía) y la del otro jugador (el latido).
    wait_for("que lo vea el anfitrión", || sees_it(&p.host.table)).await;
    wait_for("que lo vea el otro jugador", || sees_it(&p.guests[0].table)).await;
    // Vuelve (por su nodo, con el mismo secreto): ya no falta.
    let j = &p.guests[1];
    join_game(
        j.ep.clone(),
        JoinInfo {
            code: p.code.clone(),
            nickname: "Invitado 1".into(),
            role: RoomRole::Player,
            deck: None,
        },
        j.table.clone(),
    )
    .await
    .unwrap();
    wait_for("que ya no falte", || {
        p.host_state.absent_players().is_empty()
    })
    .await;
}

#[tokio::test]
async fn host_keeps_hand_for_absent_player() {
    let mut p = game(2).await;
    // Un vigía con prisa (el de verdad espera un minuto).
    watch_absent(
        &p.host_state,
        p.host.table.clone(),
        Duration::from_millis(1_200),
    );
    p.guests[1].connection.take().unwrap().leave_game().await;
    // Los otros dos deciden; falta el que se fue.
    for m in [&p.host.table, &p.guests[0].table] {
        m.with_session(|s| {
            s.as_mut()
                .unwrap()
                .action(Action::KeepHand { to_bottom: vec![] }, None)
                .unwrap()
        });
    }
    wait_for("que empiece la partida sin él", || {
        p.host
            .table
            .with_session(|s| s.as_ref().is_some_and(|s| s.game().mulligan.is_none()))
    })
    .await;
    wait_for("que el otro jugador también la vea empezada", || {
        p.guests[0]
            .table
            .with_session(|s| s.as_ref().is_some_and(|s| s.game().mulligan.is_none()))
    })
    .await;
}

#[tokio::test]
async fn kicked_player_is_eliminated_cut_and_locked_out() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let node = p.guests[1].ep.id();
    let player = p.host_state.kick(node);
    assert_eq!(player, Some(PlayerId(2)));
    p.host.table.with_session(|s| {
        let s = s.as_mut().unwrap();
        s.act_for(
            PlayerId(0),
            Action::Eliminate {
                player: PlayerId(2),
                by: None,
            },
        )
        .unwrap()
    });
    // Los que quedan ven que está fuera.
    wait_for("que lo vea el otro jugador", || {
        p.guests[0].table.with_session(|s| {
            s.as_ref().is_some_and(|s| {
                s.game()
                    .player(PlayerId(2))
                    .is_some_and(|j| j.eliminated.is_some())
            })
        })
    })
    .await;
    // No cuenta como ausente (ya está eliminado) y no puede volver.
    assert!(p.host_state.absent_players().is_empty());
    let j = &p.guests[1];
    let r = join_game(
        j.ep.clone(),
        JoinInfo {
            code: p.code.clone(),
            nickname: "Invitado 1".into(),
            role: RoomRole::Player,
            deck: None,
        },
        MemoryTable::default(),
    )
    .await;
    assert!(r.is_err(), "el expulsado no debería poder volver");
    // Solo el anfitrión puede suplir: un invitado, no.
    let e = p.guests[0].table.with_session(|s| {
        s.as_mut().unwrap().act_for(
            PlayerId(1),
            Action::Eliminate {
                player: PlayerId(0),
                by: None,
            },
        )
    });
    assert!(e.is_err());
}

/// Un mazo de 60 con tres cartas de banquillo (`banq0`…).
fn deck_with_sideboard() -> TableDeck {
    let mut m = test_deck();
    for i in 0..3 {
        let mut extra = m.cards[i].clone();
        extra.deck_card = format!("banq{i}");
        extra.origin.deck_card = format!("banq{i}");
        extra.origin.name = format!("Del banquillo {i}");
        extra.section = TableSection::Sideboard;
        m.cards.push(extra);
    }
    m
}

/// Lo que un invitado le pide al anfitrión del banquillo y lo que contesta.
async fn guest_sideboard(m: &MemoryTable, question: ToHost) -> Result<SideboardView, String> {
    let rx = m
        .with_session(|s| match s.as_mut().map(|s| &mut s.net) {
            Some(Some(NetSession::Guest(i))) => i.ask_sideboard(question).ok(),
            _ => None,
        })
        .expect("es un invitado");
    tokio::time::timeout(Duration::from_secs(5), rx)
        .await
        .expect("el anfitrión contesta")
        .expect("el canal sigue abierto")
}

fn host_wins() -> Action {
    Action::Finish {
        outcome: Outcome {
            winners: vec![PlayerId(0)],
            how: WinMethod::Combat,
            note: String::new(),
        },
    }
}

fn names(m: &MemoryTable) -> Vec<String> {
    m.with_session(|s| {
        s.as_ref()
            .unwrap()
            .game()
            .players
            .iter()
            .map(|j| j.name.clone())
            .collect()
    })
}

#[tokio::test]
async fn host_chooses_seats_teams_and_starter() {
    let new_player = |color: &str, team| TablePlayer {
        deck_id: String::new(),
        name: String::new(),
        color: color.into(),
        list: None,
        team,
    };
    // Llegan Invitado 0, 1 y 2; se sientan 2, 0 y 1, en dos equipos.
    let p = adjusted_game(
        vec![test_deck(), test_deck(), test_deck()],
        test_deck(),
        &[2, 0, 1],
        |c| {
            c.variants.teams = TeamMode::Teams {
                friendly_fire: false,
            };
            c.teams = vec![
                Team {
                    id: TeamId(0),
                    name: "A".into(),
                    color: "#111111".into(),
                    shared_life: None,
                },
                Team {
                    id: TeamId(1),
                    name: "B".into(),
                    color: "#222222".into(),
                    shared_life: None,
                },
            ];
            c.players[0].team = Some(TeamId(0));
            c.players.extend([
                new_player("#aa0000", Some(TeamId(0))),
                new_player("#00bb00", Some(TeamId(1))),
                new_player("#0000cc", Some(TeamId(1))),
            ]);
            c.first = Some(PlayerId(2));
        },
    )
    .await;
    let expected = ["Host", "Invitado 2", "Invitado 0", "Invitado 1"];
    for m in std::iter::once(&p.host.table).chain(p.guests.iter().map(|j| &j.table)) {
        assert_eq!(names(m), expected);
    }
    // Cada uno sabe en qué asiento está.
    let seat = |m: &MemoryTable| m.with_session(|s| s.as_ref().unwrap().me.0);
    assert_eq!(seat(&p.guests[0].table), 2);
    assert_eq!(seat(&p.guests[1].table), 3);
    assert_eq!(seat(&p.guests[2].table), 1);
    p.host.table.with_session(|s| {
        let game = s.as_ref().unwrap().game();
        let teams: Vec<_> = game.players.iter().map(|j| j.team).collect();
        assert_eq!(
            teams,
            vec![
                Some(TeamId(0)),
                Some(TeamId(0)),
                Some(TeamId(1)),
                Some(TeamId(1))
            ]
        );
        let colors: Vec<_> = game.players.iter().map(|j| j.color.as_str()).collect();
        assert_eq!(&colors[1..], ["#aa0000", "#00bb00", "#0000cc"]);
        assert_eq!(game.turn.active, PlayerId(2));
    });
    // Los invitados reciben lo mismo.
    all_equal(&p).await;
    // Y saben que se eligió: en su pantalla no se sortea (partida suelta, sin encuentro).
    for j in &p.guests {
        wait_for("quién empieza en el invitado", || {
            j.table.with_session(|s| {
                s.as_ref()
                    .and_then(|s| s.match_view().starter)
                    .is_some_and(|e| e.player == PlayerId(2))
            })
        })
        .await;
    }
}

#[tokio::test]
async fn room_change_midway_starts_nothing() {
    let host = TestPlayer {
        table: MemoryTable::default(),
        ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
        connection: None,
    };
    let host_state = Host::create("Host".into(), new_secret().unwrap());
    let config = TableConfig {
        extra_ghosts: None,
        players: vec![TablePlayer {
            deck_id: "d".into(),
            name: "Host".into(),
            color: "#e11d48".into(),
            list: None,
            team: None,
        }],
        format: Format::Constructed,
        variants: Variants::default(),
        options: None,
        intensity: Intensity::Off,
        teams: Vec::new(),
        best_of: None,
        first: None,
    };
    // Se eligió un asiento para alguien que ya no está.
    let e = start_game(
        &host_state,
        &host.table,
        host.ep.id(),
        config,
        test_deck(),
        &[7],
    )
    .unwrap_err();
    assert_eq!(e.params["motivo"], "sala_cambio");
    assert!(!host_state.started());
    assert!(host.table.with_session(|s| s.is_none()));
}

#[tokio::test]
async fn guest_swaps_sideboard_and_host_opens_next_game() {
    let p = adjusted_game(
        vec![deck_with_sideboard()],
        deck_with_sideboard(),
        &[],
        |c| c.best_of = Some(3),
    )
    .await;
    everyone_keeps(&p).await;
    let b = &p.guests[0];
    // El invitado también lleva el marcador del encuentro.
    wait_for("el encuentro en el invitado", || {
        b.table
            .with_session(|s| s.as_ref().is_some_and(|s| s.current_match.is_some()))
    })
    .await;
    // Sin terminar la partida no se toca.
    assert_eq!(
        guest_sideboard(&b.table, ToHost::AskSideboard).await,
        Err("sin_terminar".into())
    );
    act(&p.host.table, host_wins()).unwrap();
    wait_for("el fin en el invitado", || {
        b.table
            .with_session(|s| s.as_ref().unwrap().game().end.is_some())
    })
    .await;
    let v = guest_sideboard(&b.table, ToHost::AskSideboard)
        .await
        .unwrap();
    assert_eq!((v.deck.len(), v.sideboard.len()), (60, 3));
    // Un cambio que no encaja no toca nada.
    let bad = guest_sideboard(
        &b.table,
        ToHost::SwapSideboard {
            leaves: vec![v.deck[0].id.clone()],
            enters: vec![v.deck[1].id.clone()],
        },
    )
    .await;
    assert_eq!(bad, Err("cambio".into()));
    // Uno bueno: lo que devuelve es su mazo ya cambiado.
    let (leaves, enters) = (v.deck[0].id.clone(), v.sideboard[0].id.clone());
    let fresh = guest_sideboard(
        &b.table,
        ToHost::SwapSideboard {
            leaves: vec![leaves.clone()],
            enters: vec![enters.clone()],
        },
    )
    .await
    .unwrap();
    assert!(fresh.deck.iter().any(|c| c.id == enters));
    assert!(!fresh.deck.iter().any(|c| c.id == leaves));
    // Cada uno toca solo el suyo: el anfitrión no el del invitado, ni este el
    // suyo por la sesión (lo hace por el anfitrión).
    let foreign = p
        .host
        .table
        .with_session(|s| s.as_ref().unwrap().sideboard(PlayerId(1)))
        .unwrap_err();
    assert_eq!(foreign.params["motivo"], "ajeno");
    let direct = b
        .table
        .with_session(|s| s.as_ref().unwrap().sideboard(PlayerId(1)))
        .unwrap_err();
    assert_eq!(direct.params["motivo"], "invitado");
    // El anfitrión abre la siguiente partida con el mazo cambiado.
    p.host
        .table
        .with_session(|s| s.as_mut().unwrap().next_game())
        .unwrap();
    wait_for("la partida nueva en el invitado", || {
        b.table
            .with_session(|s| s.as_ref().unwrap().game().end.is_none())
    })
    .await;
    wait_for("el marcador al día", || {
        b.table.with_session(|s| {
            s.as_ref()
                .unwrap()
                .match_view()
                .state
                .is_some_and(|e| e.score == vec![1, 0])
        })
    })
    .await;
    // En juego: biblioteca y mano (el banquillo también es una zona de la mesa).
    let in_play = b.table.with_session(|s| {
        let p = s.as_ref().unwrap().game();
        [Zone::Library, Zone::Hand]
            .into_iter()
            .flat_map(|z| p.zone(&ZoneRef::from(PlayerId(1), z)).to_vec())
            .map(|c| p.cards[&c].origin.deck_card.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(in_play.len(), 60);
    assert!(
        in_play.contains(&enters),
        "{enters} debería estar en el mazo"
    );
    assert!(!in_play.contains(&leaves), "{leaves} debería haber salido");
}

/// Lo último que dijo la sala de espera a esta pantalla: (apodo, deck) de cada uno.
fn seen_room(m: &MemoryTable) -> Vec<(String, Option<String>)> {
    notices(m)
        .into_iter()
        .rev()
        .find_map(|a| match a {
            NetNotice::Room { players } => Some(
                players
                    .into_iter()
                    .map(|j| (j.nickname, j.deck))
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn room_name_and_deck_changes_show_instantly() {
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_max_level(tracing::Level::INFO)
        .try_init();
    let host = TestPlayer {
        table: MemoryTable::default(),
        ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
        connection: None,
    };
    let host_state = Host::create("Host".into(), new_secret().unwrap());
    *host_state.deck.lock().unwrap() = Some("Prueba".into());
    let acceptor = tokio::spawn(handle(
        host.ep.clone(),
        host_state.clone(),
        host.table.clone(),
    ));
    let code = Code {
        addr: host.ep.addr(),
        secret: host_state.secret().to_string(),
    };
    let mut guests = Vec::new();
    for i in 0..2 {
        let mut j = TestPlayer {
            table: MemoryTable::default(),
            ep: create(SecretKey::generate(), Relay::None).await.unwrap(),
            connection: None,
        };
        j.connection = Some(
            join_game(
                j.ep.clone(),
                JoinInfo {
                    code: code.clone(),
                    nickname: format!("Invitado {i}"),
                    role: RoomRole::Player,
                    deck: Some(test_deck()),
                },
                j.table.clone(),
            )
            .await
            .unwrap(),
        );
        guests.push(j);
        wait_for("el deck en la sala", || {
            host_state.ready_to_start().len() == i + 1
        })
        .await;
    }
    let (a, b) = (&guests[0], &guests[1]);
    let names =
        |m: &MemoryTable| -> Vec<String> { seen_room(m).into_iter().map(|(n, _)| n).collect() };

    // Un invitado se cambia el nombre: el anfitrión y el otro lo ven.
    let clean = a
        .connection
        .as_ref()
        .unwrap()
        .change_nickname("  Ana   la  Grande ");
    assert_eq!(clean, "Ana la Grande");
    wait_for("el nombre nuevo en el otro invitado", || {
        names(&b.table) == ["Host", "Ana la Grande", "Invitado 1"]
    })
    .await;
    assert_eq!(host_state.room_view()[1].nickname, "Ana la Grande");

    // Uno vacío no cambia nada.
    assert_eq!(a.connection.as_ref().unwrap().change_nickname("   "), "");
    // El anfitrión se cambia el suyo: lo ven los dos.
    assert!(host_state.set_nickname("Pablo"));
    assert!(!host_state.set_nickname("Pablo"));
    host_state.notify_room(&host.table);
    wait_for("el nombre del anfitrión en los invitados", || {
        names(&a.table).first().map(String::as_str) == Some("Pablo")
            && names(&b.table).first().map(String::as_str) == Some("Pablo")
    })
    .await;
    assert_eq!(names(&host.table), ["Pablo", "Ana la Grande", "Invitado 1"]);

    // Un invitado cambia de deck: se ve el nuevo en todas las salas.
    let mut other = test_deck();
    other.name = "Otro deck".into();
    b.connection.as_ref().unwrap().change_deck(other);
    wait_for("el deck nuevo en el otro invitado", || {
        seen_room(&a.table)
            .get(2)
            .and_then(|(_, d)| d.clone())
            .as_deref()
            == Some("Otro deck")
    })
    .await;
    assert_eq!(host_state.room_view()[2].deck.as_deref(), Some("Otro deck"));
    // Y quien no lo cambió, conserva el suyo.
    assert_eq!(host_state.room_view()[1].deck, Some(test_deck().name));

    acceptor.abort();
}

/// Empezar otra o terminar la de todos es del anfitrión: si un invitado lo
/// pide, el anfitrión no lo hace y la partida sigue igual en todos.
#[tokio::test]
async fn a_guest_cannot_restart_or_finish_for_all() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    let before = seq(&p.host.table);
    act(&p.guests[0].table, Action::Restart).unwrap();
    act(&p.guests[0].table, host_wins()).unwrap();
    wait_for("los rechazos", || pending(&p.guests[0].table) == 0).await;
    // Y algo que sí puede hacer, para saber que lo de antes ya pasó.
    act(&p.guests[0].table, Action::Draw { n: 1 }).unwrap();
    wait_for("el robo", || seq(&p.host.table) == before.map(|s| s + 1)).await;
    all_equal(&p).await;
    p.host
        .table
        .with_session(|s| assert!(s.as_ref().unwrap().game().end.is_none()));
}

/// Pasar un deck con una partida abierta no la corta ni levanta un segundo
/// nodo: el anfitrión de la partida sigue atendiendo su nodo y reparte
/// `deck/1` a `pasar/` (`Mesa::atender_deck`); el bucle propio de `pasar/`
/// no entra mientras la partida tenga el nodo.
#[tokio::test]
async fn transferring_a_deck_does_not_cut_the_game() {
    use crate::transfer::extra_tests::{
        deck, node, receiver_phase, sender_phase, test_device, wait_for as espera,
    };
    use crate::transfer::types::{
        Choice, Decision, ReceiverPhase, SendTarget as DestinoDeck, SenderPhase,
    };
    use crate::transfer::{receive, send};

    let p = game(2).await;
    everyone_keeps(&p).await;
    let always_the_same_node = p.host.ep.id();

    // El anfitrión de la partida es también quien recibe el deck, y lo hace
    // con su `AppState` de prueba: el gancho de su mesa en memoria.
    let receiver_device = test_device();
    {
        let r = receiver_device.clone();
        *p.host.table.deck.lock().unwrap() = Some(Arc::new(move |conn| {
            tokio::spawn(crate::transfer::handle(r.clone(), conn));
        }));
    }
    let code = receive::open(&receiver_device, p.host.ep.clone(), "Host", false)
        .await
        .unwrap()
        .code;

    // Otro equipo, de fuera de la partida, le manda un deck.
    let sender_device = test_device();
    let sender_ep = node().await;
    let d = deck(&sender_device, "Mientras se juega", true, 3);
    send::send(
        &sender_device,
        sender_ep.clone(),
        DestinoDeck::Code { text: code },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();

    // Mientras llega, la partida sigue en marcha.
    let mut random = Rng::new(11);
    for k in 0..60 {
        let who = random.below(3) as usize;
        let m = if who == 0 {
            &p.host.table
        } else {
            &p.guests[who - 1].table
        };
        played_session(m, PlayerId(who as u8), &mut random);
        if k % 10 == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    receiver_phase(&receiver_device, ReceiverPhase::Offer).await;
    receive::respond(
        &receiver_device,
        vec![Decision {
            index: 0,
            choice: Choice::WithProxies,
            resolution: None,
        }],
    )
    .unwrap();
    receiver_phase(&receiver_device, ReceiverPhase::Finished).await;
    sender_phase(&sender_device, SenderPhase::Finished).await;
    espera("el deck en la biblioteca", || {
        (crate::store::decks::list(&receiver_device.st.db)
            .unwrap()
            .len()
            == 1)
            .then_some(())
    })
    .await;

    // La partida no se ha enterado: los tres siguen igual, y el nodo es el mismo.
    all_equal(&p).await;
    assert_eq!(p.host.ep.id(), always_the_same_node);
    assert!(!p.host.ep.is_closed());
    for j in &p.guests {
        assert!(!j
            .table
            .notices
            .lock()
            .unwrap()
            .iter()
            .any(|a| matches!(a, NetNotice::Lost | NetNotice::Closed)));
    }
    // Y se puede seguir jugando.
    let before = seq(&p.host.table).unwrap();
    for _ in 0..40 {
        played_session(&p.host.table, PlayerId(0), &mut random);
    }
    all_equal(&p).await;
    assert!(seq(&p.host.table).unwrap() > before);
}
