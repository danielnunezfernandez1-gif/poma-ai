use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PomaError {
    #[error("Database error: {0}")]
    Database(String),
    #[error("IO error: {0}")]
    Io(String),
    #[error("Network error: {0}")]
    Network(String),
    #[error("Provider error ({provider}): {message}")]
    Provider { provider: String, message: String },
    #[error("Guardian blocked operation: {0}")]
    GuardianDenied(String),
    #[error("Authorization expired or invalid: {0}")]
    AuthorizationInvalid(String),
    #[error("Path access denied: {0}")]
    PathDenied(String),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Operation cancelled")]
    Cancelled,
    #[error("Not implemented in v0.1.0: {0}")]
    NotImplemented(String),
}

impl PomaError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "DB_ERROR",
            Self::Io(_) => "IO_ERROR",
            Self::Network(_) => "NETWORK_ERROR",
            Self::Provider { .. } => "PROVIDER_ERROR",
            Self::GuardianDenied(_) => "GUARDIAN_DENIED",
            Self::AuthorizationInvalid(_) => "AUTH_INVALID",
            Self::PathDenied(_) => "PATH_DENIED",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Cancelled => "CANCELLED",
            Self::NotImplemented(_) => "NOT_IMPLEMENTED",
        }
    }
}

#[derive(Debug, Serialize)]
struct SerializedError<'a> {
    code: &'a str,
    message: String,
}

impl Serialize for PomaError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        SerializedError {
            code: self.code(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

impl From<rusqlite::Error> for PomaError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Database(err.to_string())
    }
}

impl From<std::io::Error> for PomaError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

impl From<reqwest::Error> for PomaError {
    fn from(err: reqwest::Error) -> Self {
        Self::Network(err.to_string())
    }
}

impl From<serde_json::Error> for PomaError {
    fn from(err: serde_json::Error) -> Self {
        Self::Validation(format!("JSON error: {err}"))
    }
}

pub type PomaResult<T> = Result<T, PomaError>;
