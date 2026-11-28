//! **The error the frontend sees.**
//!
//! All commands return `Result<T, AppError>`. The error travels as JSON `{ code, params }` and
//! React translates it with `t()` from `code` (`src/lib/errors.ts`): Rust never writes prose for
//! the user, so the app can tell the error in Spanish or in English.
//!
//! Unlike judlex (which puts the code inside a `String` because it had 183 commands whose signature
//! it could not change), there is no past to preserve here and the error is a real type.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

/// What went wrong, in one word. The frontend has a text for each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub enum ErrorCode {
    /// No connection or the server does not respond.
    Network,
    /// Scryfall (or another service) asks us to slow down.
    RateLimited,
    /// What was asked for does not exist (a card, a deck, an image).
    NotFound,
    /// Failure reading or writing to disk.
    Io,
    /// Local database failure.
    Db,
    /// What arrives from the frontend makes no sense (e.g. a card that does not fit on the chosen
    /// paper).
    InvalidInput,
    /// The user cancelled the job.
    Cancelled,
    /// The PDF could not be generated.
    Pdf,
    /// An image could not be read or processed.
    Image,
    /// Unsupported file format.
    Unsupported,
    /// There is a job in progress that prevents doing this now.
    Busy,
    /// Unexpected internal failure (a programming error).
    Internal,
    /// The game table does not accept that action (`params.motivo`: the `mesa::Rejection`,
    /// "NotPermitted", "EmptyZone"…).
    Rejected,
    /// The room server said no (`params.code`; Phase F).
    Server,
}

/// The error of a command: a code and, if needed, data for the text (`{ "linea": "12" }` → "Line
/// {linea} is not understood").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, thiserror::Error)]
#[ts(export)]
#[error("{code:?} {params:?}")]
pub struct AppError {
    pub code: ErrorCode,
    pub params: BTreeMap<String, String>,
}

impl AppError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            params: BTreeMap::new(),
        }
    }

    /// Adds a piece of data for the error text.
    pub fn with(mut self, key: &str, value: impl ToString) -> Self {
        self.params.insert(key.to_string(), value.to_string());
        self
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::new(ErrorCode::Io).with("detalle", e)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::new(ErrorCode::Db).with("detalle", e)
    }
}

impl From<proxy_core::layout::LayoutError> for AppError {
    fn from(e: proxy_core::layout::LayoutError) -> Self {
        use proxy_core::layout::LayoutError as L;
        let reason = match e {
            L::CardDoesNotFit => "card_does_not_fit",
            L::InvalidSettings => "invalid_settings",
        };
        AppError::new(ErrorCode::InvalidInput).with("motivo", reason)
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// A `reqwest` failure, with the reason in `motivo` so that the frontend does not report everything
/// as "no connection": `conexion` (it did not get there: DNS, firewall, antivirus, proxy), `tiempo`
/// (the deadline passed) or `respuesta` (something arrived that cannot be understood). `detalle`
/// carries the whole chain of causes, which `reqwest` hides in its `Display`, and it stays in the
/// log.
pub fn network_error(e: reqwest::Error) -> AppError {
    let reason = if e.is_timeout() {
        "tiempo"
    } else if e.is_connect() {
        "conexion"
    } else if e.is_decode() || e.is_body() {
        "respuesta"
    } else {
        "otro"
    };
    let mut detail = e.to_string();
    let mut cause = std::error::Error::source(&e);
    while let Some(c) = cause {
        detail.push_str(": ");
        detail.push_str(&c.to_string());
        cause = c.source();
    }
    let host = e.url().and_then(|u| u.host_str()).unwrap_or("").to_string();
    tracing::warn!(%host, reason, %detail, "network: failure");
    AppError::new(ErrorCode::Network)
        .with("motivo", reason)
        .with("detalle", detail)
}

/// A network failure that is not HTTP (iroh, mDNS) with its `motivo`. Like [`network_error`], it
/// records the whole chain of causes in the log (and carries it in `detalle`); without an
/// underlying error (a deadline, a rejection from the other side), only the reason.
pub fn non_http_network_error(
    reason: &str,
    e: Option<&(dyn std::error::Error + 'static)>,
) -> AppError {
    let mut err = AppError::new(ErrorCode::Network).with("motivo", reason);
    if let Some(e) = e {
        let mut detail = e.to_string();
        let mut cause = e.source();
        while let Some(c) = cause {
            detail.push_str(": ");
            detail.push_str(&c.to_string());
            cause = c.source();
        }
        tracing::warn!(reason, %detail, "network: failure");
        err = err.with("detalle", detail);
    } else {
        tracing::warn!(reason, "network: failure");
    }
    err
}

/// The server answered with an error status that is not retried. `motivo`: `rechazo` if it is
/// 401/403 (typical of Cloudflare with an IP it does not like, a VPN or a proxy: the browser passes
/// the challenge and the app does not) or `estado` for the others.
pub fn http_status_error(app_state: reqwest::StatusCode) -> AppError {
    let reason = if matches!(app_state.as_u16(), 401 | 403) {
        "rechazo"
    } else {
        "estado"
    };
    tracing::warn!(estado = app_state.as_u16(), reason, "network: error status");
    AppError::new(ErrorCode::Network)
        .with("motivo", reason)
        .with("estado", app_state.as_u16())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_travels_as_code_and_data() {
        let e = AppError::new(ErrorCode::InvalidInput).with("linea", 12);
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["code"], "InvalidInput");
        assert_eq!(json["params"]["linea"], "12");
    }

    #[test]
    fn a_403_is_a_rejection_not_no_connection() {
        let e = http_status_error(reqwest::StatusCode::FORBIDDEN);
        assert_eq!(e.code, ErrorCode::Network);
        assert_eq!(e.params["motivo"], "rechazo");
        assert_eq!(e.params["estado"], "403");
        assert_eq!(
            http_status_error(reqwest::StatusCode::BAD_REQUEST).params["motivo"],
            "estado"
        );
    }

    #[tokio::test]
    async fn no_server_is_a_connection_failure() {
        // Nobody listens on port 9 of the machine: the connection is refused.
        let e = reqwest::Client::new()
            .get("http://127.0.0.1:9/")
            .send()
            .await
            .unwrap_err();
        let e = network_error(e);
        assert_eq!(e.params["motivo"], "conexion");
        assert!(e.params["detalle"].len() > 10);
    }
}
