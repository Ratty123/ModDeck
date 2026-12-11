use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Clone, Serialize)]
pub struct UiError {
    pub code: String,
    pub message: String,
    pub hint: String,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Not signed in to Nexus Mods")]
    AuthRequired,

    #[error("Nexus rejected the API key or token: {0}")]
    InvalidApiKey(String),

    #[error("Nexus rate limit reached (retry after {retry_after_secs}s)")]
    RateLimited {
        retry_after_secs: u64,
        reset_at: Option<String>,
    },

    #[error("Permission denied: {0}")]
    Forbidden(String),

    #[error("Endpoint or resource not found: {0}")]
    NotFound(String),

    #[error("Endpoint may have changed or been removed (HTTP {status}): {detail}")]
    EndpointChanged { status: u16, detail: String },

    #[error("Validation failed: {0}")]
    ValidationFailed(String),

    #[error("Network request failed: {0}")]
    Network(String),

    #[error("Nexus server error (HTTP {status}): {detail}")]
    Upstream { status: u16, detail: String },

    #[error("Unexpected response from Nexus: {0}")]
    Parse(String),

    #[error("Local database error: {0}")]
    Database(String),

    #[error("OS keychain error: {0}")]
    Keychain(String),

    #[error("File or upload error: {0}")]
    UploadFailed(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn to_ui_error(&self) -> UiError {
        match self {
            AppError::AuthRequired => UiError {
                code: "AUTH_REQUIRED".into(),
                message: self.to_string(),
                hint: "Open the Sign In screen and paste a personal Nexus Mods API key.".into(),
            },
            AppError::InvalidApiKey(msg) => UiError {
                code: "INVALID_API_KEY".into(),
                message: msg.clone(),
                hint: "Generate or copy a fresh API key at next.nexusmods.com/settings/api-keys and try again.".into(),
            },
            AppError::RateLimited {
                retry_after_secs,
                reset_at,
            } => UiError {
                code: "RATE_LIMITED".into(),
                message: self.to_string(),
                hint: match reset_at {
                    Some(ts) => format!("Wait about {retry_after_secs}s (limit resets at {ts}) before trying again."),
                    None => format!("Wait about {retry_after_secs}s before trying again."),
                },
            },
            AppError::Forbidden(msg) => UiError {
                code: "FORBIDDEN".into(),
                message: msg.clone(),
                hint: "Check that your account has permission on this mod or adult content enabled in Nexus preferences.".into(),
            },
            AppError::NotFound(msg) => UiError {
                code: "NOT_FOUND".into(),
                message: msg.clone(),
                hint: "Sync mods again to confirm the mod, file, or bug report still exists.".into(),
            },
            AppError::EndpointChanged { status, detail } => UiError {
                code: "ENDPOINT_CHANGED".into(),
                message: format!("HTTP {status}: {detail}"),
                hint: "Nexus may have updated or removed this Beta/Experimental API endpoint. Check for a ModDeck update.".into(),
            },
            AppError::ValidationFailed(msg) => UiError {
                code: "VALIDATION_FAILED".into(),
                message: msg.clone(),
                hint: "Check field lengths, allowed characters, and required values, then try again.".into(),
            },
            AppError::Network(msg) => UiError {
                code: "NETWORK".into(),
                message: msg.clone(),
                hint: "Check your internet connection and verify api.nexusmods.com is reachable.".into(),
            },
            AppError::Upstream { status, detail } => UiError {
                code: "UPSTREAM".into(),
                message: format!("HTTP {status}: {detail}"),
                hint: "Nexus Mods returned a temporary server error. Wait a moment and retry.".into(),
            },
            AppError::Parse(msg) => UiError {
                code: "PARSE".into(),
                message: msg.clone(),
                hint: "The API response format did not match what ModDeck expected.".into(),
            },
            AppError::Database(msg) => UiError {
                code: "DATABASE".into(),
                message: msg.clone(),
                hint: "Check disk permissions in the ModDeck app data directory.".into(),
            },
            AppError::Keychain(msg) => UiError {
                code: "KEYCHAIN".into(),
                message: msg.clone(),
                hint: "Verify Windows Credential Manager (or your OS keyring) is unlocked and accessible.".into(),
            },
            AppError::UploadFailed(msg) => UiError {
                code: "UPLOAD_FAILED".into(),
                message: msg.clone(),
                hint: "Verify the archive file exists, is readable, and retry the upload.".into(),
            },
            AppError::Internal(msg) => UiError {
                code: "INTERNAL".into(),
                message: msg.clone(),
                hint: "Retry the action or restart ModDeck.".into(),
            },
        }
    }
}

impl From<AppError> for String {
    fn from(err: AppError) -> Self {
        serde_json::to_string(&err.to_ui_error()).unwrap_or_else(|_| err.to_string())
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        AppError::Database(err.to_string())
    }
}
