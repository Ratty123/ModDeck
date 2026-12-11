use std::sync::Arc;

use async_trait::async_trait;
use secrecy::SecretString;
use tokio::sync::RwLock;

use crate::auth::keyring_store::{OsKeyringStore, SecretStore};
use crate::auth::{AuthHeader, AuthKind, AuthProvider};
use crate::error::AppError;

pub struct ApiKeyProvider {
    store: Arc<dyn SecretStore>,
    cached: RwLock<Option<SecretString>>,
}

impl ApiKeyProvider {
    pub fn new_os() -> Self {
        Self {
            store: Arc::new(OsKeyringStore),
            cached: RwLock::new(None),
        }
    }

    pub fn with_store(store: Arc<dyn SecretStore>) -> Self {
        Self {
            store,
            cached: RwLock::new(None),
        }
    }

    pub async fn set_key(&self, raw_key: String) -> Result<(), AppError> {
        let trimmed = raw_key.trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::InvalidApiKey("API key cannot be empty.".into()));
        }
        let secret = SecretString::from(trimmed);
        self.store.save_key(&secret)?;
        let mut guard = self.cached.write().await;
        *guard = Some(secret);
        Ok(())
    }

    pub async fn clear_key(&self) -> Result<(), AppError> {
        {
            let mut guard = self.cached.write().await;
            *guard = None;
        }
        self.store.delete_key()
    }

    pub async fn load_if_present(&self) -> Result<bool, AppError> {
        {
            let guard = self.cached.read().await;
            if guard.is_some() {
                return Ok(true);
            }
        }
        if let Some(secret) = self.store.load_key()? {
            let mut guard = self.cached.write().await;
            *guard = Some(secret);
            return Ok(true);
        }
        Ok(false)
    }
}

#[async_trait]
impl AuthProvider for ApiKeyProvider {
    fn kind(&self) -> AuthKind {
        AuthKind::ApiKey
    }

    async fn auth_header(&self) -> Result<AuthHeader, AppError> {
        {
            let guard = self.cached.read().await;
            if let Some(ref key) = *guard {
                return Ok(AuthHeader::ApiKey(key.clone()));
            }
        }
        if let Some(secret) = self.store.load_key()? {
            let mut guard = self.cached.write().await;
            *guard = Some(secret.clone());
            return Ok(AuthHeader::ApiKey(secret));
        }
        Err(AppError::AuthRequired)
    }

    async fn is_configured(&self) -> bool {
        self.auth_header().await.is_ok()
    }
}
