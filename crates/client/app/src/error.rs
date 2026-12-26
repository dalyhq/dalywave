//! Ошибка для экрана: по `code` приложение выбирает текст, `message` — ответ сервера или подробность
//! для журнала, `status` — код HTTP (0 — до сервера не дошли).

use dalywave_protocol::error::ErrorBody;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[error("{code}: {message}")]
pub struct AppError {
    pub status: u16,
    pub code: String,
    pub message: String,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(status: u16, code: &str, message: impl Into<String>) -> Self {
        Self {
            status,
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn network(e: impl std::fmt::Display) -> Self {
        Self::new(0, "network", e.to_string())
    }

    pub fn offline() -> Self {
        Self::new(0, "network", "без сети")
    }

    pub fn invalid(e: impl std::fmt::Display) -> Self {
        Self::new(400, "invalid", e.to_string())
    }

    pub fn internal(e: impl std::fmt::Display) -> Self {
        Self::new(500, "internal", e.to_string())
    }

    /// До сервера не дошли — можно брать скачанное.
    pub fn is_network(&self) -> bool {
        self.status == 0
    }

    /// Ответ сервера с ошибкой: `{ error: { code, message } }` или что-то постороннее.
    pub fn from_response(status: u16, body: &[u8]) -> Self {
        match serde_json::from_slice::<ErrorBody>(body) {
            Ok(b) => Self::new(status, &b.error.code, b.error.message),
            Err(_) if status == 404 => Self::new(status, "not_found", ""),
            Err(_) => Self::new(status, &format!("http_{status}"), ""),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        Self::invalid(e)
    }
}

impl From<dalywave_store::StoreError> for AppError {
    fn from(e: dalywave_store::StoreError) -> Self {
        Self::internal(e)
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        Self::network(e)
    }
}
