pub mod api_key;
pub mod keyring_store;

use async_trait::async_trait;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthKind {
    ApiKey,
    BearerJwt,
}

#[derive(Clone)]
pub enum AuthHeader {
    ApiKey(SecretString),
    BearerJwt(SecretString),
}

impl AuthHeader {
    pub fn header_name(&self) -> &'static str {
        match self {
            AuthHeader::ApiKey(_) => "apikey",
            AuthHeader::BearerJwt(_) => "Authorization",
        }
    }

    pub fn header_value(&self) -> String {
        match self {
            AuthHeader::ApiKey(secret) => secret.expose_secret().to_string(),
            AuthHeader::BearerJwt(secret) => format!("Bearer {}", secret.expose_secret()),
        }
    }
}

/// Public profile returned after validating credentials.
/// Intentionally omits `email` so it is never stored, cached, or shown in UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidatedUser {
    pub user_id: u64,
    pub name: String,
    pub is_premium: bool,
    pub is_supporter: bool,
    pub profile_url: Option<String>,
}

/// Pluggable authentication provider so personal API keys can later be replaced
/// or supplemented by Nexus SSO / OAuth2 Bearer JWT without touching API clients.
#[async_trait]
pub trait AuthProvider: Send + Sync {
    fn kind(&self) -> AuthKind;
    async fn auth_header(&self) -> Result<AuthHeader, AppError>;
    async fn is_configured(&self) -> bool;
}
