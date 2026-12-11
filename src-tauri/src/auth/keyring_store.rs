use secrecy::{ExposeSecret, SecretString};

use crate::error::AppError;

pub const KEYRING_SERVICE: &str = "app.moddeck.desktop";
pub const KEYRING_NEXUS_ACCOUNT: &str = "nexus_api_key";
pub const KEYRING_AI_ACCOUNT: &str = "ai_api_key";
pub const KEYRING_MCP_TOKEN_ACCOUNT: &str = "mcp_http_token";

pub trait SecretStore: Send + Sync {
    fn save_key(&self, key: &SecretString) -> Result<(), AppError>;
    fn load_key(&self) -> Result<Option<SecretString>, AppError>;
    fn delete_key(&self) -> Result<(), AppError>;
}

#[derive(Debug, Default)]
pub struct OsKeyringStore;

impl OsKeyringStore {
    fn entry_for(&self, account: &str) -> Result<keyring::Entry, AppError> {
        keyring::Entry::new(KEYRING_SERVICE, account).map_err(|e| AppError::Keychain(e.to_string()))
    }

    pub fn save_named_secret(&self, account: &str, key: &SecretString) -> Result<(), AppError> {
        let entry = self.entry_for(account)?;
        entry
            .set_password(key.expose_secret())
            .map_err(|e| AppError::Keychain(e.to_string()))
    }

    pub fn load_named_secret(&self, account: &str) -> Result<Option<SecretString>, AppError> {
        let entry = self.entry_for(account)?;
        match entry.get_password() {
            Ok(val) if !val.trim().is_empty() => Ok(Some(SecretString::from(val))),
            Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Keychain(e.to_string())),
        }
    }

    pub fn delete_named_secret(&self, account: &str) -> Result<(), AppError> {
        let entry = self.entry_for(account)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Keychain(e.to_string())),
        }
    }
}

impl SecretStore for OsKeyringStore {
    fn save_key(&self, key: &SecretString) -> Result<(), AppError> {
        self.save_named_secret(KEYRING_NEXUS_ACCOUNT, key)
    }

    fn load_key(&self) -> Result<Option<SecretString>, AppError> {
        match self.load_named_secret(KEYRING_NEXUS_ACCOUNT) {
            Ok(Some(secret)) => Ok(Some(secret)),
            Ok(None) => Ok(dev_env_key()),
            Err(e) => {
                if let Some(dev) = dev_env_key() {
                    return Ok(Some(dev));
                }
                Err(e)
            }
        }
    }

    fn delete_key(&self) -> Result<(), AppError> {
        self.delete_named_secret(KEYRING_NEXUS_ACCOUNT)
    }
}

/// Development-only fallback reading `NEXUS_API_KEY` from the environment.
#[cfg(debug_assertions)]
fn dev_env_key() -> Option<SecretString> {
    std::env::var("NEXUS_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(SecretString::from)
}

#[cfg(not(debug_assertions))]
fn dev_env_key() -> Option<SecretString> {
    None
}
