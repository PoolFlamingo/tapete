//! **Help and suggestions**: what the person writes to whoever makes Tapete (`POST /api/v1/contact`, in
//! the server's `docs/api.md`), with their email, which is asked for to be able to answer.
//!
//! It goes with the version, the system, the language and a random identifier made up only for this
//! (`contact.device`), which with the address of the connection lets the server stop whoever abuses it.
//! 🛑 Never the identifier of `usage.rs` nor the key of `friends/`: next to an email, they would say whose
//! they are. Nothing goes out until the person presses «Send».

use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{self, AppResult};
use crate::friends::client;
use crate::store::db::Db;
use crate::usage;

const DEVICE: &str = "contact.device";
const TIMEOUT: Duration = Duration::from_secs(20);

/// What the person writes. `id`: made up by the screen, so that trying again is the same message.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, rename = "ContactMessage")]
pub struct Message {
    pub id: String,
    pub kind: String,
    pub email: String,
    pub text: String,
    /// The language of the screen.
    pub language: String,
}

/// Everything that is sent.
#[derive(Serialize)]
struct Body<'a> {
    #[serde(flatten)]
    message: &'a Message,
    device: String,
    version: &'static str,
    system: Option<String>,
}

/// `base`: the server (`client::base`). What it does not accept arrives with its own code.
pub async fn send(db: &Db, base: &str, message: &Message) -> AppResult<()> {
    let body = Body {
        message,
        device: usage::random_id(db, DEVICE)?,
        version: env!("CARGO_PKG_VERSION"),
        system: usage::this_system(),
    };
    let answer = crate::tls::reqwest(Client::builder())
        .user_agent(crate::tls::USER_AGENT)
        .timeout(TIMEOUT)
        .build()
        .map_err(error::network_error)?
        .post(format!("{base}/api/v1/contact"))
        .json(&body)
        .send()
        .await
        .map_err(error::network_error)?;
    let status = answer.status();
    if status.is_success() {
        return Ok(());
    }
    let bytes = answer.bytes().await.map_err(error::network_error)?;
    Err(client::server_error(status, &bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::store::settings;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Answers one request with this status and body, and gives back the body it was sent.
    async fn server(
        status: u16,
        answer: &'static str,
    ) -> (String, tokio::task::JoinHandle<serde_json::Value>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut text = String::new();
            let mut part = [0u8; 4096];
            while !text.ends_with('}') {
                let n = s.read(&mut part).await.unwrap();
                assert!(n > 0, "{text}");
                text.push_str(&String::from_utf8_lossy(&part[..n]));
            }
            let head = format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            );
            s.write_all(head.as_bytes()).await.unwrap();
            assert!(text.starts_with("POST /api/v1/contact "));
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap()).unwrap()
        });
        (url, asked)
    }

    fn message() -> Message {
        Message {
            id: uuid::Uuid::new_v4().to_string(),
            kind: "suggestion".into(),
            email: "ana@example.com".into(),
            text: "More lands".into(),
            language: "es".into(),
        }
    }

    /// 🛑 The server's privacy page lists these, and the server refuses any other.
    #[tokio::test]
    async fn nothing_else_goes_out_and_the_identifier_is_its_own() {
        let db = Db::in_memory().unwrap();
        let usage_id = usage::random_id(&db, "usage.id").unwrap();
        let mut devices = Vec::new();
        for _ in 0..2 {
            let (url, asked) = server(200, "{\"received\":true}").await;
            send(&db, &url, &message()).await.unwrap();
            let body = asked.await.unwrap();
            let mut names: Vec<_> = body.as_object().unwrap().keys().cloned().collect();
            names.sort();
            assert_eq!(
                names,
                ["device", "email", "id", "kind", "language", "system", "text", "version"]
            );
            devices.push(body["device"].as_str().unwrap().to_string());
        }
        assert_eq!(devices[0], devices[1]);
        assert_ne!(devices[0], usage_id);
        assert_eq!(settings::get(&db, DEVICE).unwrap().unwrap(), devices[0]);
    }

    #[tokio::test]
    async fn what_the_server_refuses_arrives_with_its_code() {
        let db = Db::in_memory().unwrap();
        let (url, _) = server(
            429,
            "{\"code\":\"daily_contact_limit\",\"params\":{\"max\":10}}",
        )
        .await;
        let e = send(&db, &url, &message()).await.unwrap_err();
        assert_eq!(e.code, ErrorCode::Server);
        assert_eq!(e.params["code"], "daily_contact_limit");
        assert_eq!(e.params["max"], "10");
    }
}
