//! Core error type; `code()` is the stable string shells see over IPC.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("unknown method: {0}")]
    UnknownMethod(String),
    #[error("bad arguments: {0}")]
    BadArgs(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid state: {0}")]
    InvalidState(String),
    #[error("storage: {0}")]
    Store(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("settings: {0}")]
    Settings(String),
}

impl Error {
    /// Stable machine-readable code, e.g. for D-Bus error names.
    pub fn code(&self) -> &'static str {
        match self {
            Error::UnknownMethod(_) => "UnknownMethod",
            Error::BadArgs(_) => "BadArgs",
            Error::NotFound(_) => "NotFound",
            Error::InvalidState(_) => "InvalidState",
            Error::Store(_) => "Store",
            Error::Json(_) => "Json",
            Error::Io(_) => "Io",
            Error::Settings(_) => "Settings",
        }
    }
}
