//! La partida en red entre procesos de verdad: el binario de pruebas se
//! relanza a sí mismo como anfitrión y como invitados. Al anfitrión se le
//! mata (`SIGKILL`), sin el cierre limpio de QUIC que sí hacen las pruebas de
//! `pruebas.rs`, o se va por su pie (`Anfitrion::irse`). Mide cuánto tarda un
//! invitado en darse cuenta y seguir en cada caso.
//!
//! Va con `#[ignore]` porque tarda y lanza procesos:
//! `cargo test --manifest-path src-tauri/Cargo.toml --lib -- --ignored --nocapture red::pruebas_procesos`

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use iroh::SecretKey;
use mesa::format::{Format, Variants};
use mesa::sparring::Intensity;
use mesa::{Action, PlayerId, Rng};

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
/// La prueba que los hijos ejecutan para hacer de anfitrión o de invitado.
const CHILD_TEST_NAME: &str = "red::pruebas_procesos::hijo";

/// Un proceso hijo que no se queda vivo si la prueba falla.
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

/// Lo que un hijo cuenta de su mesa: `seq huella es_anfitrión epoch activo`.
#[derive(Debug, Clone, PartialEq)]
struct EntryState {
    seq: u64,
    fingerprint: String,
    host: bool,
    epoch: Option<u32>,
    active: bool,
}

fn state(dir: &Path, role: &str) -> Option<EntryState> {
    let t = read(dir, &format!("{role}.estado"))?;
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
        &format!("{role}.estado"),
        &format!(
            "{s} {h} {} {epoch} {}",
            u8::from(is_host(m)),
            u8::from(is_active(m))
        ),
    );
}

/// Juega al azar y cuenta su estado hasta que el padre crea `parar`.
async fn play(dir: &Path, role: &str, m: &MemoryTable, me: PlayerId, plays: bool) {
    let mut random = Rng::new(7 + u64::from(me.0));
    let end = Instant::now() + Duration::from_secs(240);
    while Instant::now() < end {
        if read(dir, "parar").is_some() {
            publish(dir, role, m);
            // Un rato más contando, para que el padre vea la misma partida.
            for _ in 0..100 {
                publish(dir, role, m);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            return;
        }
        if plays && read(dir, "jugar").is_some() {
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
    // El padre pide que se vaya a propósito (en vez de matarlo).
    let (dir2, host_state2) = (dir.to_path_buf(), host_state.clone());
    tokio::spawn(async move {
        loop {
            if read(&dir2, "irse").is_some() {
                let yielded = host_state2.leave().await;
                write(&dir2, "ido", if yielded { "cedida" } else { "cerrada" });
                std::process::exit(0);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    let code = Code {
        addr: ep.addr(),
        secret: host_state.secret().to_string(),
    };
    write(dir, "codigo", &code.to_text().unwrap());
    // Los invitados llegan de uno en uno (el asiento es el orden de llegada).
    loop {
        let n = host_state.ready_to_start().len();
        write(dir, "sala", &n.to_string());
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
        if let Some(t) = read(dir, "codigo") {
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
    wait_for("la bienvenida", || seq(&table).is_some()).await;
    keep_hand(&table);
    play(dir, &format!("inv{i}"), &table, PlayerId(i as u8 + 1), true).await;
}

fn spawn_child(dir: &Path, role: &str, i: usize) -> ChildProcess {
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", CHILD_TEST_NAME, "--ignored", "--nocapture"])
        .env("PB_PRUEBA_ROL", role)
        .env("PB_PRUEBA_N", i.to_string())
        .env("PB_PRUEBA_DIR", dir)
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
    panic!("no llegó en {cap:?}: {what}");
}

/// No es una prueba: es lo que ejecuta cada proceso hijo. Sin `PB_PRUEBA_ROL`
/// (la lanzan a mano con `--ignored`), no hace nada.
#[tokio::test]
#[ignore = "lo lanzan las pruebas con procesos"]
async fn child() {
    let Ok(role) = std::env::var("PB_PRUEBA_ROL") else {
        return;
    };
    let dir = PathBuf::from(std::env::var("PB_PRUEBA_DIR").unwrap());
    let i: usize = std::env::var("PB_PRUEBA_N").unwrap().parse().unwrap();
    match role.as_str() {
        "host" => run_as_host(&dir).await,
        _ => run_as_guest(&dir, i).await,
    }
}

/// Cómo se va el anfitrión.
#[derive(Clone, Copy)]
enum Exit {
    /// Se le mata (`SIGKILL`): no avisa, se nota al vencer el tiempo de QUIC.
    Killed,
    /// Sale por su pie (`Anfitrion::irse`): avisa de quién sigue.
    LeftOnPurpose,
}

/// Tres procesos; el anfitrión se va y se mide cuánto tarda en seguir la partida.
/// Devuelve el tiempo hasta que el nuevo anfitrión deja jugar.
async fn scenario(output: Exit) -> Duration {
    let dir = std::env::temp_dir().join(format!(
        "pb-procesos-{}-{}",
        std::process::id(),
        match output {
            Exit::Killed => "kill",
            Exit::LeftOnPurpose => "irse",
        }
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let length = Duration::from_secs(90);

    let mut host = spawn_child(&dir, "host", 0);
    until("el código del anfitrión", length, || {
        read(&dir, "codigo").is_some()
    })
    .await;
    let mut guests = Vec::new();
    for i in 1..PLAYERS {
        guests.push(spawn_child(&dir, "inv", i));
        until("que el invitado esté en la sala", length, || {
            read(&dir, "sala").is_some_and(|n| n.trim() == i.to_string())
        })
        .await;
    }
    until("la partida empezada en los tres", length, || {
        ["host", "inv1", "inv2"]
            .iter()
            .all(|r| state(&dir, r).is_some())
    })
    .await;

    // 1. Movimiento en vivo con el anfitrión de verdad.
    write(&dir, "jugar", "1");
    tokio::time::sleep(Duration::from_secs(5)).await;
    let before = state(&dir, "inv1").unwrap().seq;
    assert!(before > 20, "casi no se ha jugado: {before}");

    // 2. El anfitrión se va.
    let t0 = Instant::now();
    match output {
        Exit::Killed => {
            host.0.kill().unwrap();
            host.0.wait().unwrap();
        }
        Exit::LeftOnPurpose => {
            write(&dir, "irse", "1");
            until("que el anfitrión ceda", length, || {
                read(&dir, "ido").is_some()
            })
            .await;
            assert_eq!(read(&dir, "ido").as_deref(), Some("cedida"));
            host.0.wait().unwrap();
        }
    }

    // 3. Alguien recoge el testigo: uno es anfitrión y el otro lo sigue.
    let who = |dir: &Path| {
        let a = state(dir, "inv1")?;
        let b = state(dir, "inv2")?;
        Some((a, b))
    };
    until(
        "un invitado hecho anfitrión y el otro con su época 2",
        Duration::from_secs(150),
        || {
            who(&dir).is_some_and(|(a, b)| {
                (a.host && b.epoch == Some(2)) || (b.host && a.epoch == Some(2))
            })
        },
    )
    .await;
    eprintln!("nuevo anfitrión y seguidor a los {:?}", t0.elapsed());
    until("que el nuevo anfitrión deje jugar", length, || {
        who(&dir).is_some_and(|(a, b)| (a.host && a.active) || (b.host && b.active))
    })
    .await;
    let until_play = t0.elapsed();
    eprintln!("deja jugar a los {until_play:?}");

    // 4. Se sigue jugando entre los dos y acaban con la misma partida.
    let (a, b) = who(&dir).unwrap();
    let after = a.seq.max(b.seq);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (a, b) = who(&dir).unwrap();
    assert!(
        a.seq.max(b.seq) > after + 20,
        "no se juega tras el traspaso: {after} → {}",
        a.seq.max(b.seq)
    );
    write(&dir, "parar", "1");
    until("la misma partida en los dos", length, || {
        who(&dir).is_some_and(|(a, b)| a.seq == b.seq && a.fingerprint == b.fingerprint)
    })
    .await;
    drop(guests);
    let _ = std::fs::remove_dir_all(&dir);
    until_play
}

#[tokio::test]
#[ignore = "lanza procesos y tarda: se pide con --ignored"]
async fn real_processes_kill_the_host() {
    let t = scenario(Exit::Killed).await;
    eprintln!("traspaso tras SIGKILL: {t:?}");
}

#[tokio::test]
#[ignore = "lanza procesos y tarda: se pide con --ignored"]
async fn real_processes_host_leaves_on_purpose() {
    let t = scenario(Exit::LeftOnPurpose).await;
    eprintln!("traspaso voluntario: {t:?}");
    // Sin esperar a que se note que falta: mucho menos que los ~30 s de QUIC.
    assert!(t < Duration::from_secs(15), "tardó {t:?}");
}
