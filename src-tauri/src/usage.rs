//! **The devices that open Tapete**, for its server's panel (`/api/v1/device`, in the server's
//! `docs/api.md`). Apart from Friends, which most people never turn on.
//!
//! The app makes up a random identifier only for this (`usage.id`), so the server tells the same
//! device apart from day to day. 🛑 It never says whose it is: no name (without choosing one it would be
//! the computer's, often the person's real name), nothing of the decks, and never through the client of
//! `friends/`, which signs with the key: that would join the device with the person.
//!
//! It is said at every startup and, with the app open, when the day changes or as soon as something of
//! it does (`changed`). Settings > About turns it off, and then the server deletes the row; the
//! identifier is forgotten too, so turning it on again is another device.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use reqwest::{Client, Method};
use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use crate::error::{self, AppResult};
use crate::friends::{client, sync_now};
use crate::state::AppState;
use crate::store::db::Db;
use crate::store::settings;

const ENABLED: &str = "usage.count";
const ID: &str = "usage.id";
/// The identifier the server still has to delete.
const FORGET: &str = "usage.forget";
/// How often it looks whether the day has changed, or tries again without a connection.
const EVERY: Duration = Duration::from_secs(30 * 60);
const TIMEOUT: Duration = Duration::from_secs(10);
/// What the server accepts.
const MAX_SYSTEM: usize = 32;

/// What the app has running (in `AppState`).
#[derive(Default)]
pub struct Usage {
    /// The language of the screen, which is the one that knows it.
    language: Mutex<String>,
    running: AtomicBool,
    wake: Notify,
}

impl Usage {
    /// Something of what is said may have changed: it is said now, not at the next look.
    pub fn changed(&self) {
        self.wake.notify_one();
    }
}

/// Everything that is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Report {
    id: String,
    platform: &'static str,
    version: &'static str,
    system: Option<String>,
    language: String,
    package: &'static str,
    friends: bool,
}

pub fn is_enabled(db: &Db) -> AppResult<bool> {
    Ok(settings::get(db, ENABLED)?.as_deref() != Some("0"))
}

pub fn set_enabled(st: &AppState, enabled: bool) -> AppResult<()> {
    turn(&st.db, enabled)?;
    st.usage.changed();
    Ok(())
}

fn turn(db: &Db, enabled: bool) -> AppResult<()> {
    settings::set(db, ENABLED, if enabled { "1" } else { "0" })?;
    if !enabled {
        if let Some(id) = stored(db, ID)? {
            settings::set(db, FORGET, &id)?;
            settings::set(db, ID, "")?;
        }
    }
    Ok(())
}

/// A setting; empty is like not having it.
fn stored(db: &Db, key: &str) -> AppResult<Option<String>> {
    Ok(settings::get(db, key)?.filter(|v| !v.is_empty()))
}

/// The random identifier kept under `key`, made up the first time.
pub fn random_id(db: &Db, key: &str) -> AppResult<String> {
    if let Some(id) = stored(db, key)? {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    settings::set(db, key, &id)?;
    Ok(id)
}

/// This computer's or phone's system, as the server accepts it.
pub fn this_system() -> Option<String> {
    system(sysinfo::System::name(), sysinfo::System::os_version())
}

/// «Windows 11», «Linux Mint 22.3»: the name and at most two numbers, without the build.
fn system(name: Option<String>, version: Option<String>) -> Option<String> {
    // On a Mac it is the name of the kernel, next to the version of macOS.
    let name = name?.replace("Darwin", "macOS");
    let version = version.unwrap_or_default();
    let number: String = version
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let short = number
        .split('.')
        .filter(|p| !p.is_empty())
        .take(2)
        .collect::<Vec<_>>()
        .join(".");
    let text: String = format!("{name} {short}")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " ._!/-".contains(*c))
        .take(MAX_SYSTEM)
        .collect();
    let text = text.trim().to_string();
    text.starts_with(|c: char| c.is_ascii_alphabetic())
        .then_some(text)
}

fn package() -> &'static str {
    if cfg!(target_os = "android") {
        return "apk";
    }
    match tauri::utils::platform::bundle_type() {
        Some(BundleType::Nsis) => "nsis",
        Some(BundleType::Msi) => "msi",
        Some(BundleType::Deb) => "deb",
        Some(BundleType::Rpm) => "rpm",
        Some(BundleType::AppImage) => "appimage",
        Some(BundleType::App | BundleType::Dmg) => "app",
        None => "other",
    }
}

/// Today, in UTC.
fn today(db: &Db) -> AppResult<String> {
    Ok(db
        .conn()?
        .query_row("SELECT date('now')", [], |r| r.get(0))?)
}

/// `url`: the whole route. Only a 2xx is an `Ok`.
async fn send(method: Method, url: &str, body: &impl Serialize) -> AppResult<()> {
    let answer = crate::tls::reqwest(Client::builder())
        .user_agent(crate::tls::USER_AGENT)
        .timeout(TIMEOUT)
        .build()
        .map_err(error::network_error)?
        .request(method, url)
        .json(body)
        .send()
        .await
        .map_err(error::network_error)?;
    if !answer.status().is_success() {
        return Err(error::http_status_error(answer.status()));
    }
    Ok(())
}

/// Says what is new since `said` (the day and what was said), or asks for the deletion that is pending.
async fn tell(
    db: &Db,
    base: &str,
    language: &str,
    friends: bool,
    said: &mut Option<(String, Report)>,
) -> AppResult<()> {
    let url = format!("{base}/api/v1/device");
    if let Some(old) = stored(db, FORGET)? {
        send(Method::DELETE, &url, &serde_json::json!({ "id": old })).await?;
        settings::set(db, FORGET, "")?;
    }
    if !is_enabled(db)? {
        *said = None;
        return Ok(());
    }
    let report = Report {
        id: random_id(db, ID)?,
        platform: client::platform(),
        version: env!("CARGO_PKG_VERSION"),
        system: this_system(),
        language: language.to_string(),
        package: package(),
        friends,
    };
    let now = (today(db)?, report);
    if said.as_ref() == Some(&now) {
        return Ok(());
    }
    send(Method::POST, &url, &now.1).await?;
    // Turned off while it was on its way: the row that was just written has to go.
    if !is_enabled(db)? {
        settings::set(db, FORGET, &now.1.id)?;
        *said = None;
        return Box::pin(tell(db, base, language, friends, said)).await;
    }
    *said = Some(now);
    Ok(())
}

/// A development build says nothing, unless it is told which server to use.
fn counts() -> bool {
    !cfg!(debug_assertions) || client::base() != client::PRODUCTION
}

/// The screen is up, in this language (also every time it changes).
pub fn start(app: AppHandle, language: String) {
    let st = app.state::<AppState>();
    if let Ok(mut l) = st.usage.language.lock() {
        *l = language;
    }
    st.usage.changed();
    if !counts() || st.usage.running.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut said = None;
        let st = app.state::<AppState>();
        loop {
            let _ = tokio::time::timeout(EVERY, st.usage.wake.notified()).await;
            let language = st
                .usage
                .language
                .lock()
                .map(|l| l.clone())
                .unwrap_or_default();
            // A failure is of no interest to the person: it is in the log, and it tries again.
            let friends = sync_now::is_active(&st);
            let _ = tell(&st.db, &client::base(), &language, friends, &mut said).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A server that gives these statuses in order (then 200) and writes down what it is asked.
    async fn server(statuses: &'static [u16]) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        tokio::spawn(async move {
            let mut statuses = statuses.iter();
            while let Ok((mut s, _)) = listener.accept().await {
                let mut text = String::new();
                let mut part = [0u8; 4096];
                // The body is a single JSON object.
                while !text.ends_with('}') {
                    let n = s.read(&mut part).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    text.push_str(&String::from_utf8_lossy(&part[..n]));
                }
                let method = text.split(' ').next().unwrap_or_default().to_string();
                let body = text.split("\r\n\r\n").nth(1).unwrap_or_default();
                log.lock().unwrap().push(format!("{method} {body}"));
                let status = statuses.next().unwrap_or(&200);
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                let _ = s.write_all(head.as_bytes()).await;
            }
        });
        (url, asked)
    }

    #[tokio::test]
    async fn the_same_device_says_only_what_is_new() {
        let db = Db::in_memory().unwrap();
        let (url, asked) = server(&[503]).await;
        let mut said = None;
        // Not counted: it is said again, with the same identifier.
        assert!(tell(&db, &url, "es", false, &mut said).await.is_err());
        for (language, friends) in [("es", false), ("es", false), ("fr", false), ("fr", true)] {
            tell(&db, &url, language, friends, &mut said).await.unwrap();
        }
        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 4, "{asked:?}");
        let id = settings::get(&db, ID).unwrap().unwrap();
        assert!(asked
            .iter()
            .all(|a| a.starts_with("POST ") && a.contains(&id)));
    }

    /// 🛑 The server's privacy page lists these, and the server refuses any other.
    #[tokio::test]
    async fn nothing_else_goes_out() {
        let db = Db::in_memory().unwrap();
        let (url, asked) = server(&[]).await;
        tell(&db, &url, "es", false, &mut None).await.unwrap();
        let body = asked.lock().unwrap()[0].replacen("POST ", "", 1);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        let mut names: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        names.sort();
        assert_eq!(
            names,
            ["friends", "id", "language", "package", "platform", "system", "version"]
        );
    }

    #[tokio::test]
    async fn turned_off_it_is_deleted_and_nothing_else_goes_out() {
        let db = Db::in_memory().unwrap();
        let (url, asked) = server(&[200, 503]).await;
        let mut said = None;
        assert!(is_enabled(&db).unwrap());
        tell(&db, &url, "es", false, &mut said).await.unwrap();
        let id = settings::get(&db, ID).unwrap().unwrap();
        turn(&db, false).unwrap();
        // The deletion fails once: it stays pending.
        assert!(tell(&db, &url, "es", false, &mut said).await.is_err());
        tell(&db, &url, "es", false, &mut said).await.unwrap();
        tell(&db, &url, "es", false, &mut said).await.unwrap();
        {
            let asked = asked.lock().unwrap();
            assert_eq!(asked.len(), 3, "{asked:?}");
            assert_eq!(asked[2], format!("DELETE {{\"id\":\"{id}\"}}"));
        }
        // On again: another device.
        turn(&db, true).unwrap();
        tell(&db, &url, "es", false, &mut said).await.unwrap();
        assert_ne!(settings::get(&db, ID).unwrap().unwrap(), id);
    }

    #[test]
    fn the_system_is_short() {
        let s = |n: &str, v: &str| system(Some(n.into()), Some(v.into())).unwrap();
        assert_eq!(s("Windows", "11 (26100)"), "Windows 11");
        assert_eq!(s("Linux Mint", "22.3"), "Linux Mint 22.3");
        assert_eq!(s("Darwin", "15.6.1"), "macOS 15.6");
        assert_eq!(s("Arch Linux", ""), "Arch Linux");
        assert_eq!(s("Pop!_OS", "22.04"), "Pop!_OS 22.04");
        assert_eq!(system(None, Some("1".into())), None);
        assert!(s(&"Very long name ".repeat(9), "1").len() <= MAX_SYSTEM);
    }
}
