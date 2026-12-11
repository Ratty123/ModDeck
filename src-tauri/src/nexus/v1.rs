use reqwest::Method;

use crate::auth::ValidatedUser;
use crate::error::AppError;
use crate::nexus::models::{V1ModResponse, V1ValidateResponse};
use crate::nexus::NexusClient;

impl NexusClient {
    /// Validates a user-supplied personal API key against `/v1/users/validate.json`.
    /// Drops `email` immediately during deserialization.
    pub async fn validate_api_key(&self, api_key: &str) -> Result<ValidatedUser, AppError> {
        let trimmed = api_key.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidApiKey("API key cannot be empty.".into()));
        }
        let url = self.v1_url("/users/validate.json");
        let resp = self
            .send_with_raw_api_key(Method::GET, &url, trimmed)
            .await?;
        let parsed: V1ValidateResponse = Self::parse_json(resp).await?;
        Ok(ValidatedUser {
            user_id: parsed.user_id,
            name: parsed.name,
            is_premium: parsed.is_premium,
            is_supporter: parsed.is_supporter,
            profile_url: parsed.profile_url,
        })
    }

    /// Validates the currently configured credential provider.
    pub async fn validate_current_auth(&self) -> Result<ValidatedUser, AppError> {
        let url = self.v1_url("/users/validate.json");
        let resp = self.send_authed(Method::GET, &url, |b| b).await?;
        let parsed: V1ValidateResponse = Self::parse_json(resp).await?;
        Ok(ValidatedUser {
            user_id: parsed.user_id,
            name: parsed.name,
            is_premium: parsed.is_premium,
            is_supporter: parsed.is_supporter,
            profile_url: parsed.profile_url,
        })
    }

    /// Fallback endpoint to read `summary` when v3 mod details omit it.
    pub async fn get_v1_mod_summary(
        &self,
        game_domain: &str,
        game_scoped_id: &str,
    ) -> Result<Option<String>, AppError> {
        let url = self.v1_url(&format!("/games/{game_domain}/mods/{game_scoped_id}.json"));
        let resp = self.send_authed(Method::GET, &url, |b| b).await?;
        let parsed: V1ModResponse = Self::parse_json(resp).await?;
        Ok(parsed.summary)
    }
}
