//! Tests of the networked game in the same process: iroh nodes without a relay
//! (local addresses), a host and its guests, each with its
//! in-memory session (`MemoryTable`).

use std::sync::Arc;
use std::time::Duration;

use iroh::{Endpoint, SecretKey};
use table_engine::action::{Action, Destination, DestinationZone, Position};
use table_engine::model::{Outcome, Pos, Team, WinMethod, Zone, ZoneRef};
use table_engine::{PlayerId, Rng, TeamId};

use super::code::{new_secret, Code};
use super::guest::{join_game, GuestLink, JoinInfo};
use super::host::{handle, start_game, watch_absent, Host};
use super::images::{fetch_custom, have_it, raw_path, ImageSource};
use super::latency;
use super::node::{create, Relay, ALPN_TABLE};
use super::protocol::{datagram_from_bytes, Datagram, PlayerLink, RoomRole};
use super::table::{MemoryTable, NetNotice, Table};
use crate::table::images::custom_path_in;
use crate::table::session::tests::test_deck;
use crate::table::session::{NetSession, TableConfig, TablePlayer};
use table_engine::format::{Format, TeamMode, Variants};
use table_engine::model::ImageRef;
use table_engine::setup::{TableDeck, TableSection};
use table_engine::sparring::Intensity;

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
    /// The task that serves those arriving at the host.
    acceptor: tokio::task::JoinHandle<()>,
}

pub(super) async fn wait_for(what: &str, cond: impl Fn() -> bool) {
    for _ in 0..500 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("did not arrive: {what}");
}

pub(super) fn seq(m: &MemoryTable) -> Option<u64> {
    m.with_session(|s| s.as_ref().map(|s| s.game().seq))
}

pub(super) fn fingerprint(m: &MemoryTable) -> Option<String> {
    m.with_session(|s| s.as_ref().map(|s| table_engine::fingerprint(s.game())))
}

pub(super) fn pending(m: &MemoryTable) -> usize {
    m.with_session(|s| match s.as_ref().and_then(|s| s.net.as_ref()) {
        Some(NetSession::Guest(i)) => i.pending.len(),
        _ => 0,
    })
}

/// A host and `n` guests in the room, and the game started.
async fn game(n: usize) -> TestGame {
    game_with((0..n).map(|_| test_deck()).collect()).await
}

/// The same, with each guest's deck.
async fn game_with(decks: Vec<TableDeck>) -> TestGame {
    adjusted_game(decks, test_deck(), &[], |_| {}).await
}

/// The same, with the host's deck, the order of the guests' seats
/// (indices by order of arrival; empty, the arrival one) and whatever
/// the host changes in the configuration (teams, best of…). The
/// guests in `config.jugadores` after the host are what it chose for
/// each one, by seat.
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
        // Let them arrive in order (the seat is the order of arrival).
        wait_for("the deck in the room", || {
            host_state.ready_to_start().len() == i + 1
        })
        .await;
    }
    wait_for("the room's decks", || {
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
        deck_change: false,
        unidentified: false,
        first: None,
    };
    adjust(&mut config);
    // The room connections are 1, 2, 3… in order of arrival.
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
        wait_for("the welcome", || seq(&j.table).is_some()).await;
    }
    TestGame {
        host_state,
        host,
        guests,
        code,
        acceptor,
    }
}

/// A random play by player `j` on their copy.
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
        // What the engine rejects (not their turn…) does not matter here.
        let _ = s.action(action, None);
    });
}

async fn all_equal(p: &TestGame) {
    for j in &p.guests {
        wait_for("the same game everywhere", || {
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
        // Now and then the network is given a breather.
        if k % 10 == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    all_equal(&p).await;
    let n = seq(&p.host.table).unwrap();
    // Those the engine rejects (not their turn…) do not count.
    assert!(n > 80, "only {n} events");
    // The room told the guest's screen on starting.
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
    // While it returns, the others play.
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
    wait_for("it to try to return", || {
        p.guests[1]
            .table
            .notices
            .lock()
            .unwrap()
            .iter()
            .any(|a| matches!(a, NetNotice::Reconnecting { .. }))
    })
    .await;
    wait_for("it to return", || {
        p.guests[1]
            .table
            .notices
            .lock()
            .unwrap()
            .contains(&NetNotice::Connected)
    })
    .await;
    // And keeps playing.
    played_session(&p.guests[1].table, PlayerId(2), &mut random);
    all_equal(&p).await;
}

/// The app closed (or died) and opened again: the same node, but nothing of the session left.
#[tokio::test]
async fn a_reopened_app_returns_and_its_first_plays_count() {
    let mut p = game(1).await;
    everyone_keeps(&p).await;
    for _ in 0..5 {
        act(&p.guests[0].table, Action::Draw { n: 1 }).unwrap();
    }
    all_equal(&p).await;
    // Closing the app ends its join: left alive it would reconnect on its own and take the
    // place of the reopened one, again and again.
    if let Some(old) = p.guests[0].connection.take() {
        old.task.abort();
    }
    p.host_state.cut_off(PlayerId(1));
    let reopened = MemoryTable::default();
    let link = join_game(
        p.guests[0].ep.clone(),
        JoinInfo {
            code: p.code.clone(),
            nickname: "Invitado 0".into(),
            role: RoomRole::Player,
            deck: None,
        },
        reopened.clone(),
    )
    .await
    .unwrap();
    p.guests[0].table = reopened;
    p.guests[0].connection = Some(link);
    wait_for("the game to arrive", || seq(&p.guests[0].table).is_some()).await;
    let before = seq(&p.host.table).unwrap();
    // The host drops what it already did by its number: the new session must not repeat them.
    act(&p.guests[0].table, Action::Draw { n: 1 }).unwrap();
    wait_for("the first play after returning", || {
        seq(&p.host.table).unwrap() > before
    })
    .await;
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
    assert_eq!(e.params["reason"], "code");
    // With the right code but the game already started, not as a player.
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
    assert_eq!(e.params["reason"], "started");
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
        .map_err(|e| e.params.get("reason").cloned().unwrap_or_default())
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
    // Everyone knows who is who, with their address.
    let nodes = p.guests[1]
        .table
        .with_session(|s| match s.as_ref().and_then(|s| s.net.as_ref()) {
            Some(NetSession::Guest(i)) => i.nodes.clone(),
            _ => Vec::new(),
        });
    assert_eq!(nodes.len(), 3);
    assert!(nodes.iter().all(|n| n.address.is_some()), "{nodes:?}");
    // The host leaves (their app closes).
    p.host.ep.close().await;
    // B (player 1) carries on as host alone, with their copy; C finds them.
    let b = &p.guests[0];
    let c = &p.guests[1];
    wait_for("B to be the host", || is_host(&b.table)).await;
    wait_for("C to join B", || guest_epoch(&c.table) == Some(2)).await;
    // With 2 of 3, B has the majority and allows playing.
    wait_for("B to play", || is_active(&b.table)).await;
    assert!(notices(&c.table).contains(&NetNotice::NewHost {
        player: PlayerId(1),
        is_me: false
    }));
    assert!(notices(&b.table).contains(&NetNotice::NewHost {
        player: PlayerId(1),
        is_me: true
    }));
    // Another 100 plays between B and C.
    for _ in 0..100 {
        let who = 1 + random.below(2) as usize;
        let m = &p.guests[who - 1].table;
        played_session(m, PlayerId(who as u8), &mut random);
    }
    wait_for("the same game on B and C", || {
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
    wait_for("B to inherit the game", || is_host(&b.table)).await;
    // 1 of 2 is not the majority: no playing.
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!is_active(&b.table));
    assert_eq!(
        act(&b.table, Action::Draw { n: 1 }),
        Err("no_majority".into())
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
    wait_for("the view with the nodes", || {
        epoch(&watcher.table) == Some((1, 3))
    })
    .await;
    p.host.ep.close().await;
    let b = &p.guests[0];
    wait_for("B to play", || is_active(&b.table)).await;
    wait_for("the spectator to watch B", || {
        epoch(&watcher.table).map(|e| e.0) == Some(2)
    })
    .await;
    // What is played with B reaches them.
    let before = watcher
        .table
        .spectator_view(|v| v.as_ref().map(|v| v.view.version));
    act(&b.table, Action::Draw { n: 1 }).unwrap();
    wait_for("B's patch", || {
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
    // The host loses the network: it no longer serves anyone and both are cut off,
    // but its app stays open.
    p.acceptor.abort();
    p.host_state.cut_off(PlayerId(1));
    p.host_state.cut_off(PlayerId(2));
    let (b, c) = (&p.guests[0], &p.guests[1]);
    // With 1 of 3, it stops: it cannot go on while the other two choose.
    wait_for("the host to stop", || !p.host_state.is_active()).await;
    assert_eq!(
        act(&p.host.table, Action::Draw { n: 1 }),
        Err("no_majority".into())
    );
    wait_for("B to be the host", || is_host(&b.table)).await;
    wait_for("C to join B", || guest_epoch(&c.table) == Some(2)).await;
    wait_for("B to play", || is_active(&b.table)).await;
    // The former one joins B as a guest.
    wait_for("the former host to join B", || {
        guest_epoch(&p.host.table) == Some(2)
    })
    .await;
    assert!(p.host_state.is_finished());
    act(&b.table, Action::Draw { n: 1 }).unwrap();
    act(&p.host.table, Action::Draw { n: 1 }).unwrap();
    for m in [&c.table, &p.host.table] {
        wait_for("everyone with B's game", || {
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
    // Leaves of their own accord (leaving the table): hands over, does not close.
    assert!(p.host_state.leave().await);
    wait_for("B to be the host", || is_host(&b.table)).await;
    wait_for("C to join B", || guest_epoch(&c.table) == Some(2)).await;
    // With 2 of 2 (the one who left does not count), B allows playing.
    wait_for("B to play", || is_active(&b.table)).await;
    assert!(notices(&c.table).contains(&NetNotice::NewHost {
        player: PlayerId(1),
        is_me: false
    }));
    // Nobody has seen the game closed.
    assert!(!notices(&b.table).contains(&NetNotice::Closed));
    assert!(!notices(&c.table).contains(&NetNotice::Closed));
    let mut random = Rng::new(11);
    for _ in 0..60 {
        let who = 1 + random.below(2) as usize;
        played_session(&p.guests[who - 1].table, PlayerId(who as u8), &mut random);
    }
    wait_for("the same game on B and C", || {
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
    wait_for("B to inherit the game", || is_host(&b.table)).await;
    // The one who left on purpose does not count: 1 of 1 is a majority (had they
    // dropped, B would wait for them to return).
    wait_for("B to play", || is_active(&b.table)).await;
    act(&b.table, Action::Draw { n: 1 }).unwrap();
}

#[tokio::test]
async fn host_yields_to_named_successor_despite_lower_seat_down() {
    let p = game(2).await;
    everyone_keeps(&p).await;
    let (b, c) = (&p.guests[0], &p.guests[1]);
    // B (seat 1) drops; the host leaves and hands the game to C, the only one
    // connected, without C wasting time trying with B.
    b.ep.close().await;
    wait_for("B's absence to be noticed", || {
        p.host_state
            .absent_players()
            .iter()
            .any(|a| a.player == PlayerId(1))
    })
    .await;
    assert!(p.host_state.leave().await);
    wait_for("C to be the host", || is_host(&c.table)).await;
}

#[tokio::test]
async fn with_no_successor_host_closes_the_game() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    let b = &p.guests[0];
    p.host_state.cut_off(PlayerId(1));
    wait_for("the absence to be noticed", || {
        p.host_state
            .absent_players()
            .iter()
            .any(|a| a.player == PlayerId(1))
    })
    .await;
    assert!(!p.host_state.leave().await);
    assert!(p.host_state.is_finished());
    // B never finds out (they were no longer there): they stay as they were.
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
    wait_for("the view with the nodes", || {
        epoch(&watcher.table) == Some((1, 3))
    })
    .await;
    assert!(p.host_state.leave().await);
    let b = &p.guests[0];
    wait_for("B to play", || is_active(&b.table)).await;
    wait_for("the spectator to watch B", || {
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
    wait_for("the spectator's view", || version(&watcher.table).is_some()).await;
    // Nothing from a hand or a library carries its identity.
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
    // The host plays a card from hand: the spectator sees it then.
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
    wait_for("the spectator's patch", || version(&watcher.table) == last).await;
    let view = watcher.table.spectator_view(|v| {
        v.as_ref()
            .and_then(|v| v.view.cards.iter().find(|c| c.id == card).cloned())
    });
    assert!(view.and_then(|c| c.origin).is_some());
    assert_eq!(hidden_ones(&watcher.table), 0);
    // And cannot play.
    let r = watcher.table.with_session(|s| s.is_none());
    assert!(r, "the spectator has no game");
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
    let jpg = tapete_core::imaging::encode::jpeg(&img, 85).unwrap();
    let good_hash = fingerprint(&jpg);
    // One that claims to be something else: its file does not have that fingerprint.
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
    // C requests it from the host, which requests it from B.
    let conn = c.connection.as_ref().unwrap().connection().unwrap();
    fetch_custom(&c.table, ImageSource::Guest(conn.clone()), &good_hash)
        .await
        .unwrap();
    assert!(have_it(&c.table.folder, &good_hash));
    assert_eq!(
        std::fs::read(raw_path(&c.table.folder, &good_hash)).unwrap(),
        jpg
    );
    // The host kept a copy (for the next one who asks for it).
    assert!(have_it(&p.host.table.folder, &good_hash));
    // The fake one reaches nobody.
    assert!(fetch_custom(&c.table, ImageSource::Guest(conn), &fake_hash)
        .await
        .is_err());
    assert!(!have_it(&c.table.folder, &fake_hash));
    // And what is not part of the game is not served.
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

/// The last link table a table recorded, with its offset.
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
        wait_for("the link table with all three", || {
            latest_links(&j.table).is_some_and(|(_, f)| f.len() == 3)
        })
        .await;
        let (offset, rows) = latest_links(&j.table).unwrap();
        // Same clock, same machine: the offset is next to nothing.
        assert!(offset.abs() < 200, "offset {offset}");
        for f in &rows {
            assert!(f.direct, "{f:?} should go direct");
            // On the same machine; with the machine loaded (the compiler, the
            // desktop) a heartbeat takes more than 50 ms in a single-threaded
            // runtime: what is checked is that it is measured and is of local order.
            assert!(f.rtt_ms < 500, "{f:?}");
        }
    }
    wait_for("the host's table", || {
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
    // A fake host: its clock runs 5 s ahead.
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
    wait_for("ten echoes", || {
        notices(&table)
            .iter()
            .filter(|a| matches!(a, NetNotice::Links { .. }))
            .count()
            >= 10
    })
    .await;
    let (offset, rows) = latest_links(&table).unwrap();
    assert!((offset - 5_000).abs() <= 200, "offset {offset}");
    let mine = rows.iter().find(|f| f.player == PlayerId(0)).unwrap();
    assert!(mine.direct && mine.rtt_ms < 50, "{mine:?}");
    task.abort();
}

fn ghosts(m: &MemoryTable) -> Vec<(PlayerId, PlayerId, Option<table_engine::CardId>, u16, u16)> {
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
    // Claims to be player 7 and goes off the board: the host corrects it.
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
    wait_for("the live movement on the host", || {
        ghosts(&p.host.table).contains(&expected)
    })
    .await;
    wait_for("the live movement on the other guest", || {
        ghosts(&p.guests[1].table).contains(&expected)
    })
    .await;
    // It is not returned to whoever is moving it.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(ghosts(&p.guests[0].table).is_empty());
    // A repeated or older one is thrown away.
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
    wait_for("the spectator's view", || {
        watcher.table.spectator_view(|v| v.is_some())
    })
    .await;
    // A card from the guest's hand (hidden) and another from the host's battlefield.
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
    // Several at once: if they do not see one, none of the group reaches them.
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
    wait_for("the group on the host", || {
        ghosts(&p.host.table).iter().any(|f| f.3 == 200)
    })
    .await;
    wait_for("the live movement of the visible card", || {
        ghosts(&watcher.table).iter().any(|f| f.2 == Some(visible))
    })
    .await;
    assert!(
        !ghosts(&watcher.table).iter().any(|f| f.2 == Some(hidden)),
        "the spectator is not told what they cannot see"
    );
    assert!(
        !ghosts(&watcher.table).iter().any(|f| f.3 == 200),
        "nor a group with a card they cannot see"
    );
    // The players do see the movement of the hidden one (from their side, a card back).
    wait_for("the hidden one on the host", || {
        ghosts(&p.host.table).iter().any(|f| f.2 == Some(hidden))
    })
    .await;
}

#[tokio::test]
async fn leaver_shows_absent_until_return() {
    let mut p = game(2).await;
    everyone_keeps(&p).await;
    // Player 2 leaves (closes their connection).
    p.guests[1].connection.take().unwrap().leave_game().await;
    wait_for("the host to record it", || {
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
    // The host's screen (its watchdog) and the other player's (the heartbeat).
    wait_for("the host to see it", || sees_it(&p.host.table)).await;
    wait_for("the other player to see it", || sees_it(&p.guests[0].table)).await;
    // Returns (through their node, with the same secret): no longer missing.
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
    wait_for("them to be no longer missing", || {
        p.host_state.absent_players().is_empty()
    })
    .await;
}

#[tokio::test]
async fn host_keeps_hand_for_absent_player() {
    let mut p = game(2).await;
    // A watchdog in a hurry (the real one waits a minute).
    watch_absent(
        &p.host_state,
        p.host.table.clone(),
        Duration::from_millis(1_200),
    );
    p.guests[1].connection.take().unwrap().leave_game().await;
    // The other two decide; the one who left is missing.
    for m in [&p.host.table, &p.guests[0].table] {
        m.with_session(|s| {
            s.as_mut()
                .unwrap()
                .action(Action::KeepHand { to_bottom: vec![] }, None)
                .unwrap()
        });
    }
    wait_for("the game to start without them", || {
        p.host
            .table
            .with_session(|s| s.as_ref().is_some_and(|s| s.game().mulligan.is_none()))
    })
    .await;
    wait_for("the other player to see it started too", || {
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
    // Even with the game paused, when nobody can play (the host either).
    p.host.table.with_session(|s| {
        let s = s.as_mut().unwrap();
        s.action(
            Action::Pause {
                value: true,
                clock: false,
            },
            None,
        )
        .unwrap();
        let e = s.action(Action::Draw { n: 1 }, None).unwrap_err();
        assert_eq!(e.params.get("reason").map(String::as_str), Some("Paused"));
    });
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
    // Those remaining see that they are out.
    wait_for("the other player to see it", || {
        p.guests[0].table.with_session(|s| {
            s.as_ref().is_some_and(|s| {
                s.game()
                    .player(PlayerId(2))
                    .is_some_and(|j| j.eliminated.is_some())
            })
        })
    })
    .await;
    // Does not count as absent (already eliminated) and cannot return.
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
    assert!(r.is_err(), "the kicked player should not be able to return");
    // Only the host can stand in: a guest cannot.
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

/// A 60-card deck with three sideboard cards (`banq0`…).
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

/// Another 60-card deck, with other ids (`otro-…`).
fn other_deck() -> TableDeck {
    let mut m = test_deck();
    m.name = "Otro".into();
    for c in &mut m.cards {
        c.deck_card = format!("otro-{}", c.deck_card);
        c.origin.deck_card = c.deck_card.clone();
    }
    m
}

/// The deck a guest sends the host for the next game, and what it answers.
async fn guest_deck_change(m: &MemoryTable, deck: TableDeck) -> Result<(), String> {
    let rx = m
        .with_session(|s| match s.as_mut().map(|s| &mut s.net) {
            Some(Some(NetSession::Guest(i))) => i.ask_deck_change(deck).ok(),
            _ => None,
        })
        .expect("is a guest");
    tokio::time::timeout(Duration::from_secs(5), rx)
        .await
        .expect("the host answers")
        .expect("the channel is still open")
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
    // Invitado 0, 1 and 2 arrive; 2, 0 and 1 sit down, in two teams.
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
    // Each one knows which seat they are in.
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
    // The guests receive the same.
    all_equal(&p).await;
    // And they know it was chosen: on their screen there is no draw (single game, no match).
    for j in &p.guests {
        wait_for("who starts on the guest", || {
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
        deck_change: false,
        unidentified: false,
        first: None,
    };
    // A seat was chosen for someone who is no longer there.
    let e = start_game(
        &host_state,
        &host.table,
        host.ep.id(),
        config,
        test_deck(),
        &[7],
    )
    .unwrap_err();
    assert_eq!(e.params["reason"], "room_changed");
    assert!(!host_state.started());
    assert!(host.table.with_session(|s| s.is_none()));
}

#[tokio::test]
async fn guest_changes_deck_and_host_opens_next_game() {
    let p = adjusted_game(
        vec![deck_with_sideboard()],
        deck_with_sideboard(),
        &[],
        |c| {
            c.best_of = Some(3);
            c.deck_change = true;
        },
    )
    .await;
    everyone_keeps(&p).await;
    let b = &p.guests[0];
    let in_play = |m: &MemoryTable| {
        m.with_session(|s| {
            let p = s.as_ref().unwrap().game();
            [Zone::Library, Zone::Hand]
                .into_iter()
                .flat_map(|z| p.zone(&ZoneRef::from(PlayerId(1), z)).to_vec())
                .map(|c| p.cards[&c].origin.deck_card.clone())
                .collect::<Vec<_>>()
        })
    };
    // The sideboard the decks still bring does not reach the table.
    assert_eq!(in_play(&b.table).len(), 60);
    assert!(!in_play(&b.table).iter().any(|c| c.starts_with("banq")));
    // The guest also keeps the match score and knows it may change deck.
    wait_for("the match on the guest", || {
        b.table.with_session(|s| {
            s.as_ref()
                .is_some_and(|s| s.current_match.is_some() && s.match_view().deck_change)
        })
    })
    .await;
    // Without finishing the game nothing is touched.
    assert_eq!(
        guest_deck_change(&b.table, other_deck()).await,
        Err("unfinished".into())
    );
    act(&p.host.table, host_wins()).unwrap();
    wait_for("the end on the guest", || {
        b.table
            .with_session(|s| s.as_ref().unwrap().game().end.is_some())
    })
    .await;
    assert_eq!(guest_deck_change(&b.table, other_deck()).await, Ok(()));
    assert_eq!(
        p.host
            .table
            .with_session(|s| s.as_ref().unwrap().decks[1].name.clone()),
        "Otro"
    );
    // Each one touches only their own: the host not the guest's, nor the guest
    // its own through the session (it does it through the host).
    let foreign = p
        .host
        .table
        .with_session(|s| {
            s.as_mut()
                .unwrap()
                .change_deck(PlayerId(1), other_deck(), None)
        })
        .unwrap_err();
    assert_eq!(foreign.params["reason"], "not_yours");
    let direct = b
        .table
        .with_session(|s| {
            s.as_mut()
                .unwrap()
                .change_deck(PlayerId(1), other_deck(), None)
        })
        .unwrap_err();
    assert_eq!(direct.params["reason"], "guest");
    // The host opens the next game with the changed deck.
    p.host
        .table
        .with_session(|s| s.as_mut().unwrap().next_game())
        .unwrap();
    wait_for("the new game on the guest", || {
        b.table
            .with_session(|s| s.as_ref().unwrap().game().end.is_none())
    })
    .await;
    wait_for("the score up to date", || {
        b.table.with_session(|s| {
            s.as_ref()
                .unwrap()
                .match_view()
                .state
                .is_some_and(|e| e.score == vec![1, 0])
        })
    })
    .await;
    let now = in_play(&b.table);
    assert_eq!(now.len(), 60);
    assert!(now.iter().all(|c| c.starts_with("otro-")));
}

#[tokio::test]
async fn without_deck_change_the_host_refuses_it() {
    let p = adjusted_game(vec![test_deck()], test_deck(), &[], |c| {
        c.best_of = Some(3);
    })
    .await;
    everyone_keeps(&p).await;
    let b = &p.guests[0];
    act(&p.host.table, host_wins()).unwrap();
    wait_for("the end on the guest", || {
        b.table
            .with_session(|s| s.as_ref().unwrap().game().end.is_some())
    })
    .await;
    assert_eq!(
        guest_deck_change(&b.table, other_deck()).await,
        Err("deck_change_off".into())
    );
}

/// The last thing the waiting room told this screen: each one's (nickname, deck).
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
        wait_for("the deck in the room", || {
            host_state.ready_to_start().len() == i + 1
        })
        .await;
    }
    let (a, b) = (&guests[0], &guests[1]);
    let names =
        |m: &MemoryTable| -> Vec<String> { seen_room(m).into_iter().map(|(n, _)| n).collect() };

    // A guest changes their name: the host and the other one see it.
    let clean = a
        .connection
        .as_ref()
        .unwrap()
        .change_nickname("  Ana   la  Grande ");
    assert_eq!(clean, "Ana la Grande");
    wait_for("the new name on the other guest", || {
        names(&b.table) == ["Host", "Ana la Grande", "Invitado 1"]
    })
    .await;
    assert_eq!(host_state.room_view()[1].nickname, "Ana la Grande");

    // An empty one changes nothing.
    assert_eq!(a.connection.as_ref().unwrap().change_nickname("   "), "");
    // The host changes its own: both see it.
    assert!(host_state.set_nickname("Pablo"));
    assert!(!host_state.set_nickname("Pablo"));
    host_state.notify_room(&host.table);
    wait_for("the host's name on the guests", || {
        names(&a.table).first().map(String::as_str) == Some("Pablo")
            && names(&b.table).first().map(String::as_str) == Some("Pablo")
    })
    .await;
    assert_eq!(names(&host.table), ["Pablo", "Ana la Grande", "Invitado 1"]);

    // A guest changes deck: the new one is seen in all rooms.
    let mut other = test_deck();
    other.name = "Otro deck".into();
    b.connection.as_ref().unwrap().change_deck(other);
    wait_for("the new deck on the other guest", || {
        seen_room(&a.table)
            .get(2)
            .and_then(|(_, d)| d.clone())
            .as_deref()
            == Some("Otro deck")
    })
    .await;
    assert_eq!(host_state.room_view()[2].deck.as_deref(), Some("Otro deck"));
    // And whoever did not change it keeps theirs.
    assert_eq!(host_state.room_view()[1].deck, Some(test_deck().name));

    acceptor.abort();
}

/// Starting another or ending everyone's belongs to the host: if a guest asks for it,
/// the host does not do it and the game stays the same everywhere.
#[tokio::test]
async fn a_guest_cannot_restart_or_finish_for_all() {
    let p = game(1).await;
    everyone_keeps(&p).await;
    let before = seq(&p.host.table);
    act(&p.guests[0].table, Action::Restart).unwrap();
    act(&p.guests[0].table, host_wins()).unwrap();
    wait_for("the rejections", || pending(&p.guests[0].table) == 0).await;
    // And something it can do, to know that the above has already happened.
    act(&p.guests[0].table, Action::Draw { n: 1 }).unwrap();
    wait_for("the draw", || seq(&p.host.table) == before.map(|s| s + 1)).await;
    all_equal(&p).await;
    p.host
        .table
        .with_session(|s| assert!(s.as_ref().unwrap().game().end.is_none()));
}

/// Transferring a deck with a game open does not cut it or bring up a second
/// node: the game's host keeps serving its node and routes
/// `deck/1` to `transfer/` (`Table::handle_deck`); the own loop of `transfer/`
/// does not come in while the game holds the node.
#[tokio::test]
async fn transferring_a_deck_does_not_cut_the_game() {
    use crate::transfer::extra_tests::{
        deck, node, receiver_phase, sender_phase, test_device, wait_for,
    };
    use crate::transfer::types::{Choice, Decision, ReceiverPhase, SendTarget, SenderPhase};
    use crate::transfer::{receive, send};

    let p = game(2).await;
    everyone_keeps(&p).await;
    let always_the_same_node = p.host.ep.id();

    // The game's host is also who receives the deck, and does so
    // with its test `AppState`: the hook of its in-memory table.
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

    // Another device, from outside the game, sends it a deck.
    let sender_device = test_device();
    let sender_ep = node().await;
    let d = deck(&sender_device, "Mientras se juega", true, 3);
    send::send(
        &sender_device,
        sender_ep.clone(),
        SendTarget::Code { text: code },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();

    // While it arrives, the game goes on.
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
    wait_for("the deck in the library", || {
        (crate::store::decks::list(&receiver_device.st.db)
            .unwrap()
            .len()
            == 1)
            .then_some(())
    })
    .await;

    // The game has not noticed: the three are the same, and the node is the same one.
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
    // And playing can go on.
    let before = seq(&p.host.table).unwrap();
    for _ in 0..40 {
        played_session(&p.host.table, PlayerId(0), &mut random);
    }
    all_equal(&p).await;
    assert!(seq(&p.host.table).unwrap() > before);
}

/// A creature of the player's hand (the test deck's, with 3/3 in this game).
fn creature_in_hand(m: &MemoryTable, who: PlayerId) -> table_engine::CardId {
    m.with_session(|s| {
        let g = s.as_ref().unwrap().game();
        *g.zone(&ZoneRef::from(who, Zone::Hand))
            .iter()
            .find(|id| g.cards[*id].origin.info.power.is_some())
            .unwrap()
    })
}

#[tokio::test]
async fn a_guest_blocks_and_confirms_a_combat_and_everyone_sees_it() {
    // The combat assistance (catalogue 12, protocol 14) over the network: the host attacks,
    // the guest blocks and confirms the proposal of its own copy; everyone ends with the same
    // game, the combat closed and the deaths waiting for their controllers.
    let mut deck = test_deck();
    for c in &mut deck.cards {
        if !c.origin.info.is_land {
            c.origin.info.power = Some("3".into());
            c.origin.info.toughness = Some("3".into());
        }
    }
    let p = adjusted_game(vec![deck.clone()], deck, &[], |c| c.variants.combat = true).await;
    everyone_keeps(&p).await;
    let battlefield = Destination {
        zone: DestinationZone::Owned(Zone::Battlefield),
        player: None,
        position: Position::Top,
    };
    let attacker = creature_in_hand(&p.host.table, PlayerId(0));
    act(
        &p.host.table,
        Action::Move {
            cards: vec![attacker],
            to: battlefield,
            how: None,
        },
    )
    .unwrap();
    act(
        &p.host.table,
        Action::Arrow {
            from: table_engine::model::Endpoint::Card(attacker),
            to: table_engine::model::Endpoint::Player(PlayerId(1)),
            kind: table_engine::model::ArrowKind::Attack,
        },
    )
    .unwrap();
    all_equal(&p).await;
    let guest = &p.guests[0].table;
    let blocker = creature_in_hand(guest, PlayerId(1));
    act(
        guest,
        Action::Move {
            cards: vec![blocker],
            to: battlefield,
            how: None,
        },
    )
    .unwrap();
    act(
        guest,
        Action::Arrow {
            from: table_engine::model::Endpoint::Card(blocker),
            to: table_engine::model::Endpoint::Card(attacker),
            kind: table_engine::model::ArrowKind::Block,
        },
    )
    .unwrap();
    all_equal(&p).await;
    let fight = guest.with_session(|s| {
        table_engine::combat::propose(s.as_ref().unwrap().game())
            .unwrap()
            .fights[0]
            .clone()
    });
    assert_eq!(fight.confirmer, PlayerId(1));
    act(
        guest,
        Action::ResolveCombat {
            against: fight.defender,
            outcome: fight.outcome,
        },
    )
    .unwrap();
    all_equal(&p).await;
    p.host.table.with_session(|s| {
        let g = s.as_ref().unwrap().game();
        assert!(g.arrows.is_empty(), "the combat closed");
        assert_eq!(g.combat_deaths.len(), 2, "two 3/3 trade");
    });
}

#[tokio::test]
async fn a_guests_pause_planeswalker_and_edited_effect_are_everyones() {
    // Catalogue 19 (protocol 25) over the network: whoever pauses stops the host and the others
    // too, and a loyalty ability and a changed effect of a guest leave the same game everywhere.
    use table_engine::linked::{CardFilter, Gives, Lasts, NewEffect, Targets};

    let mut deck = test_deck();
    for c in &mut deck.cards {
        if !c.origin.info.is_land {
            c.origin.info.power = Some("1".into());
            c.origin.info.toughness = Some("4".into());
            c.origin.info.kind = Some("Creature — Human".into());
            c.origin.info.loyalty = Some("3".into());
        }
    }
    let p = game_with(vec![deck, test_deck()]).await;
    everyone_keeps(&p).await;
    let host = &p.host.table;
    let guest = &p.guests[0].table;

    act(
        guest,
        Action::Pause {
            value: true,
            clock: false,
        },
    )
    .unwrap();
    all_equal(&p).await;
    let before = seq(host);
    assert_eq!(act(host, Action::Draw { n: 1 }).unwrap_err(), "Paused");
    // A guest's play goes to the host, which refuses it.
    for j in &p.guests {
        act(&j.table, Action::Draw { n: 1 }).unwrap();
        wait_for("the refusal", || pending(&j.table) == 0).await;
    }
    all_equal(&p).await;
    assert_eq!(seq(host), before, "nothing moved");
    act(
        &p.guests[1].table,
        Action::Pause {
            value: false,
            clock: false,
        },
    )
    .unwrap();
    all_equal(&p).await;
    // Who starts is drawn: the turn goes round until it is the guest's.
    let all = [host, guest, &p.guests[1].table];
    loop {
        let turn = host.with_session(|s| s.as_ref().unwrap().game().turn.active);
        if turn == PlayerId(1) {
            break;
        }
        act(all[turn.0 as usize], Action::PassTurn).unwrap();
        wait_for("the turn", || pending(&p.guests[1].table) == 0).await;
        all_equal(&p).await;
    }

    let walker = creature_in_hand(guest, PlayerId(1));
    let to = Destination {
        zone: DestinationZone::Owned(Zone::Battlefield),
        player: None,
        position: Position::Top,
    };
    act(
        guest,
        Action::Move {
            cards: vec![walker],
            to,
            how: None,
        },
    )
    .unwrap();
    all_equal(&p).await;
    let life = host.with_session(|s| s.as_ref().unwrap().game().player(PlayerId(0)).unwrap().life);
    let ability = Action::Loyalty {
        card: walker,
        change: 2,
        text: "Each opponent loses 1 life.".into(),
        does: vec![Action::LifeToAll {
            delta: -1,
            opponents_only: true,
        }],
        anyway: false,
    };
    act(guest, ability.clone()).unwrap();
    all_equal(&p).await;
    // Once per turn: the second one is refused.
    act(guest, ability).unwrap();
    all_equal(&p).await;

    let effect = |max_toughness| NewEffect {
        source: Some(walker),
        gives: Gives {
            traits: vec!["Can't be blocked".into()],
            ..Gives::default()
        },
        to: Targets::Group {
            filter: CardFilter {
                max_power: Some(0),
                max_toughness: Some(max_toughness),
                power_or_toughness: true,
                ..CardFilter::default()
            },
            except: vec![],
        },
        lasts: Lasts::WhileSource,
        condition: None,
        offer: None,
        snapshot: false,
    };
    act(guest, Action::Link { effect: effect(3) }).unwrap();
    all_equal(&p).await;
    let reached = |m: &MemoryTable| {
        m.with_session(|s| {
            let g = s.as_ref().unwrap().game();
            let on = table_engine::linked::applied(g);
            (g.linked[0].id, !on.of(walker).is_empty())
        })
    };
    let (id, there) = reached(host);
    assert!(!there, "a 1/4 is neither of power 0 nor of toughness 3");
    let edit = Action::LinkEdit {
        id,
        effect: effect(4),
    };
    act(guest, edit).unwrap();
    all_equal(&p).await;
    for m in all {
        assert_eq!(reached(m), (id, true));
        m.with_session(|s| {
            let g = s.as_ref().unwrap().game();
            assert_eq!(table_engine::loyalty::loyalty_of(&g.cards[&walker]), 5);
            assert_eq!(g.player(PlayerId(0)).unwrap().life, life - 1);
        });
    }
}

#[tokio::test]
async fn the_host_decides_whether_a_guests_unidentified_cards_are_played() {
    // A guest prepares its deck before knowing what the host chose: it brings what its list
    // names and was not found, marked, and the game is created with it or without it.
    let mut deck = test_deck();
    let mut unknown = deck.cards[0].clone();
    unknown.deck_card = "missing:1".into();
    unknown.origin.name = "Marea Nueva".into();
    unknown.origin.info = table_engine::model::CardInfo {
        unidentified: true,
        ..Default::default()
    };
    deck.cards.push(unknown);
    for played in [false, true] {
        let p = adjusted_game(vec![deck.clone()], deck.clone(), &[], |c| {
            c.unidentified = played;
        })
        .await;
        everyone_keeps(&p).await;
        all_equal(&p).await;
        p.guests[0].table.with_session(|s| {
            let g = s.as_ref().unwrap().game();
            let n = g
                .cards
                .values()
                .filter(|c| c.origin.name == "Marea Nueva")
                .count();
            assert_eq!(n, if played { 2 } else { 0 });
        });
    }
}
