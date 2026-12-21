//! The networked game between real processes: the test binary
//! relaunches itself as host and as guests. The host is
//! killed (`SIGKILL`), without QUIC's clean close that the tests of
//! `extra_tests.rs` do, or leaves of its own accord (`Host::leave`). It measures how long a
//! guest takes to notice and carry on in each case.
//!
//! It is `#[ignore]`d because it takes long and launches processes:
//! `cargo test --manifest-path src-tauri/Cargo.toml --lib -- --ignored --nocapture net::process_tests`

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use iroh::SecretKey;
use table_engine::format::{Format, Variants};
use table_engine::sparring::Intensity;
use table_engine::{Action, PlayerId, Rng};

use super::code::{new_secret, Code};
use super::extra_tests::{
    fingerprint, guest_epoch, is_active, is_host, played_session, seq, wait_for,
};
use super::guest::{join_game, JoinInfo};
use super::host::{handle, start_game, Host};
use super::node::{create, Relay};
use super::protocol::RoomRole;
use super::table::{MemoryTable, Table};
use crate::table::session::tests::test_deck;
use crate::table::session::{TableConfig, TablePlayer};

const PLAYERS: usize = 3;
/// The test the children run to act as host or guest.
const CHILD_TEST_NAME: &str = "net::process_tests::child";

/// A child process that does not stay alive if the test fails.
struct ChildProcess(Child);

impl Drop for ChildProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn write(dir: &Path, name: &str, text: &str) {
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, text).unwrap();
    std::fs::rename(&tmp, dir.join(name)).unwrap();
}

fn read(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name)).ok()
}

/// What a child reports about its table: `seq fingerprint is_host epoch active`.
#[derive(Debug, Clone, PartialEq)]
struct EntryState {
    seq: u64,
    fingerprint: String,
    host: bool,
    epoch: Option<u32>,
    active: bool,
}

fn state(dir: &Path, role: &str) -> Option<EntryState> {
    let t = read(dir, &format!("{role}.state"))?;
    let mut p = t.split(' ');
    Some(EntryState {
        seq: p.next()?.parse().ok()?,
        fingerprint: p.next()?.to_string(),
        host: p.next()? == "1",
        epoch: p.next()?.parse().ok(),
        active: p.next()? == "1",
    })
}

fn publish(dir: &Path, role: &str, m: &MemoryTable) {
    let (Some(s), Some(h)) = (seq(m), fingerprint(m)) else {
        return;
    };
    let epoch = guest_epoch(m).unwrap_or(0);
    write(
        dir,
        &format!("{role}.state"),
        &format!(
            "{s} {h} {} {epoch} {}",
            u8::from(is_host(m)),
            u8::from(is_active(m))
        ),
    );
}

/// Plays at random and reports its state until the parent creates `stop`.
async fn play(dir: &Path, role: &str, m: &MemoryTable, me: PlayerId, plays: bool) {
    let mut random = Rng::new(7 + u64::from(me.0));
    let end = Instant::now() + Duration::from_secs(240);
    while Instant::now() < end {
        if read(dir, "stop").is_some() {
            publish(dir, role, m);
            // A while longer reporting, so that the parent sees the same game.
            for _ in 0..100 {
                publish(dir, role, m);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            return;
        }
        if plays && read(dir, "play").is_some() {
            played_session(m, me, &mut random);
        }
        publish(dir, role, m);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn keep_hand(m: &MemoryTable) {
    m.with_session(|s| {
        let _ = s
            .as_mut()
            .unwrap()
            .action(Action::KeepHand { to_bottom: vec![] }, None);
    });
}

async fn run_as_host(dir: &Path) {
    let table = MemoryTable::default();
    let ep = create(SecretKey::generate(), Relay::None).await.unwrap();
    let host_state = Host::create("Host".into(), new_secret().unwrap());
    *host_state.deck.lock().unwrap() = Some("Prueba".into());
    tokio::spawn(handle(ep.clone(), host_state.clone(), table.clone()));
    // The parent asks it to leave on purpose (instead of killing it).
    let (dir2, host_state2) = (dir.to_path_buf(), host_state.clone());
    tokio::spawn(async move {
        loop {
            if read(&dir2, "leave").is_some() {
                let yielded = host_state2.leave().await;
                write(&dir2, "gone", if yielded { "cedida" } else { "closed" });
                std::process::exit(0);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    let code = Code {
        addr: ep.addr(),
        secret: host_state.secret().to_string(),
    };
    write(dir, "code", &code.to_text().unwrap());
    // The guests arrive one at a time (the seat is the order of arrival).
    loop {
        let n = host_state.ready_to_start().len();
        write(dir, "room", &n.to_string());
        if n == PLAYERS - 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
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
    start_game(&host_state, &table, ep.id(), config, test_deck(), &[]).unwrap();
    keep_hand(&table);
    play(dir, "host", &table, PlayerId(0), true).await;
}

async fn run_as_guest(dir: &Path, i: usize) {
    let table = MemoryTable::default();
    let ep = create(SecretKey::generate(), Relay::None).await.unwrap();
    let code = loop {
        if let Some(t) = read(dir, "code") {
            break Code::from_text(&t).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    let _connection = join_game(
        ep,
        JoinInfo {
            code,
            nickname: format!("Invitado {i}"),
            role: RoomRole::Player,
            deck: Some(test_deck()),
        },
        table.clone(),
    )
    .await
    .unwrap();
    wait_for("the welcome", || seq(&table).is_some()).await;
    keep_hand(&table);
    play(dir, &format!("inv{i}"), &table, PlayerId(i as u8 + 1), true).await;
}

fn spawn_child(dir: &Path, role: &str, i: usize) -> ChildProcess {
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", CHILD_TEST_NAME, "--ignored", "--nocapture"])
        .env("TAPETE_PRUEBA_ROL", role)
        .env("TAPETE_PRUEBA_N", i.to_string())
        .env("TAPETE_PRUEBA_DIR", dir)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    ChildProcess(child)
}

async fn until(what: &str, cap: Duration, cond: impl Fn() -> bool) -> Duration {
    let t0 = Instant::now();
    while t0.elapsed() < cap {
        if cond() {
            return t0.elapsed();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("did not arrive in {cap:?}: {what}");
}

/// It is not a test: it is what each child process runs. Without `TAPETE_PRUEBA_ROL`
/// (launched by hand with `--ignored`), it does nothing.
#[tokio::test]
#[ignore = "launched by the process tests"]
async fn child() {
    let Ok(role) = std::env::var("TAPETE_PRUEBA_ROL") else {
        return;
    };
    let dir = PathBuf::from(std::env::var("TAPETE_PRUEBA_DIR").unwrap());
    let i: usize = std::env::var("TAPETE_PRUEBA_N").unwrap().parse().unwrap();
    match role.as_str() {
        "host" => run_as_host(&dir).await,
        _ => run_as_guest(&dir, i).await,
    }
}

/// How the host leaves.
#[derive(Clone, Copy)]
enum Exit {
    /// It is killed (`SIGKILL`): it does not warn, it is noticed when the QUIC timeout expires.
    Killed,
    /// Leaves of its own accord (`Host::leave`): says who carries on.
    LeftOnPurpose,
}

/// Three processes; the host leaves and how long the game takes to carry on is measured.
/// Returns the time until the new host allows playing.
async fn scenario(output: Exit) -> Duration {
    let dir = std::env::temp_dir().join(format!(
        "tapete-processes-{}-{}",
        std::process::id(),
        match output {
            Exit::Killed => "kill",
            Exit::LeftOnPurpose => "leave",
        }
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let length = Duration::from_secs(90);

    let mut host = spawn_child(&dir, "host", 0);
    until("the host's code", length, || read(&dir, "code").is_some()).await;
    let mut guests = Vec::new();
    for i in 1..PLAYERS {
        guests.push(spawn_child(&dir, "inv", i));
        until("the guest to be in the room", length, || {
            read(&dir, "room").is_some_and(|n| n.trim() == i.to_string())
        })
        .await;
    }
    until("the game started on all three", length, || {
        ["host", "inv1", "inv2"]
            .iter()
            .all(|r| state(&dir, r).is_some())
    })
    .await;

    // 1. Live movement with the real host.
    write(&dir, "play", "1");
    tokio::time::sleep(Duration::from_secs(5)).await;
    let before = state(&dir, "inv1").unwrap().seq;
    assert!(before > 20, "barely any play: {before}");

    // 2. The host leaves.
    let t0 = Instant::now();
    match output {
        Exit::Killed => {
            host.0.kill().unwrap();
            host.0.wait().unwrap();
        }
        Exit::LeftOnPurpose => {
            write(&dir, "leave", "1");
            until("the host to hand over", length, || {
                read(&dir, "gone").is_some()
            })
            .await;
            assert_eq!(read(&dir, "gone").as_deref(), Some("cedida"));
            host.0.wait().unwrap();
        }
    }

    // 3. Someone takes up the baton: one is host and the other follows.
    let who = |dir: &Path| {
        let a = state(dir, "inv1")?;
        let b = state(dir, "inv2")?;
        Some((a, b))
    };
    until(
        "one guest turned host and the other with its epoch 2",
        Duration::from_secs(150),
        || {
            who(&dir).is_some_and(|(a, b)| {
                (a.host && b.epoch == Some(2)) || (b.host && a.epoch == Some(2))
            })
        },
    )
    .await;
    eprintln!("new host and follower after {:?}", t0.elapsed());
    until("the new host to allow playing", length, || {
        who(&dir).is_some_and(|(a, b)| (a.host && a.active) || (b.host && b.active))
    })
    .await;
    let until_play = t0.elapsed();
    eprintln!("allows playing after {until_play:?}");

    // 4. Play goes on between the two and they end with the same game.
    let (a, b) = who(&dir).unwrap();
    let after = a.seq.max(b.seq);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (a, b) = who(&dir).unwrap();
    assert!(
        a.seq.max(b.seq) > after + 20,
        "no play after the handover: {after} → {}",
        a.seq.max(b.seq)
    );
    write(&dir, "stop", "1");
    until("the same game on both", length, || {
        who(&dir).is_some_and(|(a, b)| a.seq == b.seq && a.fingerprint == b.fingerprint)
    })
    .await;
    drop(guests);
    let _ = std::fs::remove_dir_all(&dir);
    until_play
}

#[tokio::test]
#[ignore = "launches processes and takes long: run with --ignored"]
async fn real_processes_kill_the_host() {
    let t = scenario(Exit::Killed).await;
    eprintln!("handover after SIGKILL: {t:?}");
}

#[tokio::test]
#[ignore = "launches processes and takes long: run with --ignored"]
async fn real_processes_host_leaves_on_purpose() {
    let t = scenario(Exit::LeftOnPurpose).await;
    eprintln!("voluntary handover: {t:?}");
    // Without waiting for the absence to be noticed: much less than QUIC's ~30 s.
    assert!(t < Duration::from_secs(15), "took {t:?}");
}
