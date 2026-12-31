//! **The Tapete API client** (`/api/v1/`, contract v1 in the server's `docs/api.md`): each
//! route, signed (`signature.rs`), with the body in JSON. The HTTP client comes from `tls.rs` (TLS
//! lives in a single place) and network failures are built with `error::network_error`/`error::http_status_error`.
//!
//! A server error (`{ code, params }`) reaches the screen as `ErrorCode::Server` with
//! `params.code` = the server's code (`not_friends`, `friend_code_not_found`…) and its data.

use std::time::Duration;

use iroh::SecretKey;
use reqwest::{Client, Method};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::signature;
use crate::error::{self, AppError, AppResult, ErrorCode};

/// The production server. In debug, `TAPETE_SERVER` changes it (for example, the server
/// running locally: `TAPETE_SERVER=http://127.0.0.1:1530`): at startup or, for Android, where the app
/// does not see the variables of whoever launches it, at compile time
/// (`TAPETE_SERVER=http://10.0.2.2:1530` from the emulator).
pub const PRODUCTION: &str = "https://tapete.zodhub.app";

pub fn base() -> String {
    if cfg!(debug_assertions) {
        let b = std::env::var("TAPETE_SERVER")
            .ok()
            .or_else(|| option_env!("TAPETE_SERVER").map(str::to_string));
        if let Some(b) = b.filter(|b| !b.is_empty()) {
            return b.trim_end_matches('/').to_string();
        }
    }
    PRODUCTION.to_string()
}

/// A public page of the web in the app's language: its address decides it (English at the plain
/// path, Spanish under `/es`; the web has no others).
pub fn page(path: &str, lang: &str) -> String {
    let prefix = if lang == "es" { "/es" } else { "" };
    format!("{}{prefix}{path}", base())
}

/// The platform, with the API names.
pub fn platform() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    }
}

// ── What travels (the names are those of the contract) ──────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello<'a> {
    pub nickname: &'a str,
    pub platform: &'a str,
    pub version: &'a str,
    pub encryption_key: &'a str,
    pub encryption_key_signature: &'a str,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloResponse {
    pub friend_code: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sync {
    pub cursor: String,
    pub me: Me,
    #[serde(default)]
    pub friends: Vec<ServerFriend>,
    #[serde(default)]
    pub requests: ServerRequests,
    #[serde(default)]
    pub blocked: Vec<String>,
    #[serde(default)]
    pub messages: Vec<ServerMessage>,
    #[serde(default)]
    pub more_messages: bool,
    #[serde(default)]
    pub deliveries: Vec<Delivery>,
    #[serde(default)]
    pub notices: Vec<ServerNotice>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub friend_code: String,
    /// What I last said I show (`presence.rs`); a server before statuses does not send it.
    #[serde(default)]
    pub presence: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerFriend {
    pub key: String,
    pub nickname: String,
    pub encryption_key: String,
    pub encryption_key_signature: String,
    #[serde(default)]
    pub online: bool,
    /// These four, only from a server with statuses.
    #[serde(default)]
    pub presence: Option<String>,
    #[serde(default)]
    pub status_text: Option<String>,
    #[serde(default)]
    pub activity: Option<String>,
    #[serde(default)]
    pub game_mode: Option<String>,
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ServerRequests {
    #[serde(default)]
    pub incoming: Vec<ServerRequest>,
    #[serde(default)]
    pub outgoing: Vec<ServerRequest>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRequest {
    pub id: String,
    pub key: String,
    pub nickname: String,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMessage {
    pub id: String,
    pub from: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub client_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerNotice {
    pub id: String,
    pub level: String,
    #[serde(default)]
    pub text: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequestResult {
    pub status: String,
    pub nickname: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    pub id: String,
}

#[derive(Deserialize)]
struct ServerError {
    code: String,
    #[serde(default)]
    params: std::collections::BTreeMap<String, serde_json::Value>,
}

/// What the server refuses, as the screen gets it: with its code, or with the HTTP status if it does
/// not come from Tapete (a proxy in between).
pub(crate) fn server_error(status: reqwest::StatusCode, body: &[u8]) -> AppError {
    let Ok(e) = serde_json::from_slice::<ServerError>(body) else {
        return error::http_status_error(status);
    };
    tracing::info!(code = %e.code, status = status.as_u16(), "server: it says no");
    let mut err = AppError::new(ErrorCode::Server).with("code", e.code);
    for (k, v) in e.params {
        let v = match v {
            serde_json::Value::String(s) => s,
            other => other.to_string(),
        };
        err = err.with(&k, v);
    }
    err
}

// ── The client ─────────────────────────────────────────────────────────────

pub struct FriendsClient {
    http: Client,
    /// For `/events`, which stays open: no total limit, but a limit between two reads
    /// (the server sends a heartbeat every 20 s; without bytes for 60 s, the connection is dead).
    direct: Client,
    base: String,
}

/// What arrives through `/events` (SSE).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveEvent {
    /// Just connected: it has to catch up.
    Hello,
    /// Something of mine changed on the server: time to `sync`.
    Change,
    /// A friend is typing to me (their key).
    Typing(String),
}

/// Splits the text of an SSE stream into events. Heartbeats (`: …`) and unknown things do not count.
#[derive(Default)]
pub struct SseReader {
    rest: String,
}

impl SseReader {
    pub fn read(&mut self, chunk: &[u8]) -> Vec<LiveEvent> {
        self.rest.push_str(&String::from_utf8_lossy(chunk));
        // A `\r\n` along the way must not break the splitting on blank lines.
        if self.rest.contains('\r') {
            self.rest = self.rest.replace("\r\n", "\n");
        }
        let mut output = Vec::new();
        while let Some(end) = self.rest.find("\n\n") {
            let block: String = self.rest.drain(..end + 2).collect();
            let mut event = None;
            let mut data = String::new();
            for text_line in block.lines() {
                if let Some(v) = text_line.strip_prefix("event:") {
                    event = Some(v.trim().to_string());
                } else if let Some(v) = text_line.strip_prefix("data:") {
                    data.push_str(v.trim());
                }
            }
            match event.as_deref() {
                Some("hola") => output.push(LiveEvent::Hello),
                Some("cambio") => output.push(LiveEvent::Change),
                Some("escribiendo") => {
                    #[derive(Deserialize)]
                    struct TypingFrom {
                        from: String,
                    }
                    if let Ok(d) = serde_json::from_str::<TypingFrom>(&data) {
                        output.push(LiveEvent::Typing(d.from));
                    }
                }
                _ => {}
            }
        }
        output
    }
}

impl FriendsClient {
    pub fn create(base: String) -> AppResult<FriendsClient> {
        let http = crate::tls::reqwest(Client::builder())
            .user_agent(crate::tls::USER_AGENT)
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(20))
            .build()
            .map_err(error::network_error)?;
        let direct = crate::tls::reqwest(Client::builder())
            .user_agent(crate::tls::USER_AGENT)
            .read_timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(20))
            .build()
            .map_err(error::network_error)?;
        Ok(FriendsClient { http, direct, base })
    }

    async fn to_fetch<T: DeserializeOwned>(
        &self,
        key: &SecretKey,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> AppResult<T> {
        let body = match body {
            Some(c) => serde_json::to_vec(c)
                .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?,
            None => Vec::new(),
        };
        let signed_path = format!("/api/v1{path}");
        let h = signature::sign(key, method.as_str(), &signed_path, &body);
        let mut rb = self
            .http
            .request(method, format!("{}{signed_path}", self.base))
            .header("X-Tapete-Key", h.key)
            .header("X-Tapete-Timestamp", h.timestamp)
            .header("X-Tapete-Nonce", h.nonce)
            .header("X-Tapete-Signature", h.signature);
        if !body.is_empty() {
            rb = rb.header("Content-Type", "application/json").body(body);
        }
        let r = rb.send().await.map_err(error::network_error)?;
        let current_state = r.status();
        let bytes = r.bytes().await.map_err(error::network_error)?;
        if current_state.is_success() {
            return serde_json::from_slice(&bytes).map_err(|e| {
                AppError::new(ErrorCode::Network)
                    .with("reason", "response")
                    .with("detail", e)
            });
        }
        Err(server_error(current_state, &bytes))
    }

    pub async fn hello(&self, key: &SecretKey, h: &Hello<'_>) -> AppResult<HelloResponse> {
        self.to_fetch(key, Method::POST, "/hello", Some(h)).await
    }

    pub async fn sync(&self, key: &SecretKey, cursor: Option<&str>) -> AppResult<Sync> {
        // The cursor is base64url: it travels as is in the query (what is signed is what travels).
        let path = match cursor.filter(|c| {
            !c.is_empty()
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        }) {
            Some(c) => format!("/sync?since={c}"),
            None => "/sync".to_string(),
        };
        self.to_fetch(key, Method::GET, &path, None::<&()>).await
    }

    pub async fn request_friend(
        &self,
        key: &SecretKey,
        code: &str,
    ) -> AppResult<FriendRequestResult> {
        #[derive(Serialize)]
        struct C<'a> {
            code: &'a str,
        }
        self.to_fetch(key, Method::POST, "/friends/requests", Some(&C { code }))
            .await
    }

    fn valid_id(id: &str) -> AppResult<&str> {
        if !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            Ok(id)
        } else {
            Err(AppError::new(ErrorCode::InvalidInput).with("reason", "id"))
        }
    }

    pub async fn respond(&self, key: &SecretKey, id: &str, accept: bool) -> AppResult<()> {
        let action = if accept { "accept" } else { "decline" };
        let path = format!("/friends/requests/{}/{action}", Self::valid_id(id)?);
        let _: serde_json::Value = self.to_fetch(key, Method::POST, &path, None::<&()>).await?;
        Ok(())
    }

    pub async fn remove(&self, key: &SecretKey, friend: &str) -> AppResult<()> {
        let path = format!("/friends/{}", Self::valid_id(friend)?);
        let _: serde_json::Value = self
            .to_fetch(key, Method::DELETE, &path, None::<&()>)
            .await?;
        Ok(())
    }

    pub async fn send_message(
        &self,
        key: &SecretKey,
        to: &str,
        ciphertext: &[u8],
        client_id: &str,
    ) -> AppResult<Sent> {
        use base64::Engine;
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct M<'a> {
            to: &'a str,
            ciphertext: String,
            client_id: &'a str,
        }
        let m = M {
            to,
            ciphertext: base64::engine::general_purpose::STANDARD.encode(ciphertext),
            client_id,
        };
        self.to_fetch(key, Method::POST, "/messages", Some(&m))
            .await
    }

    pub async fn to_acknowledge(&self, key: &SecretKey, ids: &[String]) -> AppResult<()> {
        #[derive(Serialize)]
        struct A<'a> {
            ids: &'a [String],
        }
        for chunk in ids.chunks(200) {
            let _: serde_json::Value = self
                .to_fetch(key, Method::POST, "/messages/ack", Some(&A { ids: chunk }))
                .await?;
        }
        Ok(())
    }

    pub async fn block(&self, key: &SecretKey, who: &str, on: bool) -> AppResult<()> {
        #[derive(Serialize)]
        struct B<'a> {
            key: &'a str,
        }
        let _: serde_json::Value = if on {
            self.to_fetch(key, Method::POST, "/blocks", Some(&B { key: who }))
                .await?
        } else {
            let path = format!("/blocks/{}", Self::valid_id(who)?);
            self.to_fetch(key, Method::DELETE, &path, None::<&()>)
                .await?
        };
        Ok(())
    }

    pub async fn report(
        &self,
        key: &SecretKey,
        who: &str,
        reason: &str,
        note: Option<&str>,
    ) -> AppResult<()> {
        #[derive(Serialize)]
        struct D<'a> {
            key: &'a str,
            reason: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            note: Option<&'a str>,
        }
        let _: serde_json::Value = self
            .to_fetch(
                key,
                Method::POST,
                "/reports",
                Some(&D {
                    key: who,
                    reason,
                    note,
                }),
            )
            .await?;
        Ok(())
    }

    pub async fn new_code(&self, key: &SecretKey) -> AppResult<String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct C {
            friend_code: String,
        }
        let c: C = self
            .to_fetch(key, Method::POST, "/me/code", None::<&()>)
            .await?;
        Ok(c.friend_code)
    }

    /// Opens `/events` (SSE). A server without it (404) gives `NotFound`, `reason: no_live`.
    pub async fn open_live(&self, key: &SecretKey) -> AppResult<reqwest::Response> {
        let path = "/api/v1/events";
        let h = signature::sign(key, "GET", path, &[]);
        let r = self
            .direct
            .get(format!("{}{path}", self.base))
            .header("Accept", "text/event-stream")
            .header("X-Tapete-Key", h.key)
            .header("X-Tapete-Timestamp", h.timestamp)
            .header("X-Tapete-Nonce", h.nonce)
            .header("X-Tapete-Signature", h.signature)
            .send()
            .await
            .map_err(error::network_error)?;
        let current_state = r.status();
        if current_state.is_success() {
            return Ok(r);
        }
        // A 404 from the API itself (`not_registered`: no `hello` yet) is not "there is no `/events`".
        let bytes = r.bytes().await.unwrap_or_default();
        match serde_json::from_slice::<ServerError>(&bytes) {
            Ok(e) => Err(AppError::new(ErrorCode::Server).with("code", e.code)),
            Err(_) if current_state == reqwest::StatusCode::NOT_FOUND => {
                Err(AppError::new(ErrorCode::NotFound).with("reason", "no_live"))
            }
            Err(_) => Err(error::http_status_error(current_state)),
        }
    }

    /// "I am typing" to this friend (the server passes it on if they are connected).
    pub async fn typing(&self, key: &SecretKey, to: &str) -> AppResult<()> {
        #[derive(Serialize)]
        struct TypingTo<'a> {
            to: &'a str,
        }
        let _: serde_json::Value = self
            .to_fetch(key, Method::POST, "/typing", Some(&TypingTo { to }))
            .await?;
        Ok(())
    }

    /// What my friends see of me, whole (a server before statuses answers 404 without a `code`).
    pub async fn presence(
        &self,
        key: &SecretKey,
        a: &super::presence::Announcement,
    ) -> AppResult<()> {
        let _: serde_json::Value = self
            .to_fetch(key, Method::POST, "/presence", Some(a))
            .await?;
        Ok(())
    }

    pub async fn delete_me(&self, key: &SecretKey) -> AppResult<()> {
        let _: serde_json::Value = self
            .to_fetch(key, Method::DELETE, "/me", None::<&()>)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_is_read_even_in_chunks() {
        let mut l = SseReader::default();
        assert!(l.read(b"retry: 5000\nevent: hola\ndata: {}").is_empty());
        assert_eq!(
            l.read(b"\n\n: latido\n\nevent: cam"),
            vec![LiveEvent::Hello]
        );
        assert_eq!(
            l.read(b"bio\r\ndata: {}\r\n\r\nevent: escribiendo\ndata: {\"from\":\"ab\"}\n\nevent: otro\ndata: x\n\n"),
            vec![
                LiveEvent::Change,
                LiveEvent::Typing("ab".into())
            ]
        );
    }

    #[test]
    fn platform_is_one_the_api_knows() {
        assert!(["linux", "windows", "macos", "android", "ios", "other"].contains(&platform()));
    }

    #[test]
    fn an_odd_id_never_reaches_the_path() {
        assert!(FriendsClient::valid_id("abc-123_X").is_ok());
        for bad in ["", "../me", "a/b", "a?b", "a b", &"x".repeat(65)] {
            assert!(FriendsClient::valid_id(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn sync_response_reads_with_missing_fields() {
        let s: Sync = serde_json::from_str(
            r#"{"serverTime":"t","cursor":"Yw","me":{"friendCode":"TAP-AAAA-BBBB"},
                "friends":[{"key":"k","nickname":"Ana","encryptionKey":"e",
                "encryptionKeySignature":"f","online":true,"lastSeen":"t","since":"t"}],
                "requests":{"incoming":[],"outgoing":[]},"blocked":[],"messages":[],
                "moreMessages":false,"deliveries":[{"messageId":"m","clientId":"c","to":"k",
                "deliveredAt":"t"}],"notices":[]}"#,
        )
        .unwrap();
        assert_eq!(s.me.friend_code, "TAP-AAAA-BBBB");
        assert_eq!(s.friends[0].nickname, "Ana");
        assert_eq!(s.deliveries[0].client_id.as_deref(), Some("c"));
    }
}
