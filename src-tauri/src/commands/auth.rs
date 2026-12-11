use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::auth::api_key::ApiKeyProvider;
use crate::auth::ValidatedUser;
use crate::nexus::NexusClient;
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct AuthStatus {
    pub signed_in: bool,
    pub user: Option<ValidatedUser>,
}

#[tauri::command]
pub async fn sign_in_with_api_key(
    api_key: String,
    state: State<'_, AppState>,
) -> Result<AuthStatus, String> {
    let user = state
        .nexus
        .validate_api_key(&api_key)
        .await
        .map_err(String::from)?;
    state
        .api_key_provider
        .set_key(api_key)
        .await
        .map_err(String::from)?;
    {
        let mut guard = state.current_user.write().await;
        *guard = Some(user.clone());
    }
    Ok(AuthStatus {
        signed_in: true,
        user: Some(user),
    })
}

#[tauri::command]
pub async fn try_restore_session(state: State<'_, AppState>) -> Result<AuthStatus, String> {
    restore_session_inner(&state.api_key_provider, &state.nexus, &state.current_user)
        .await
        .map_err(String::from)
}

pub async fn restore_session_inner(
    provider: &ApiKeyProvider,
    nexus: &NexusClient,
    current_user: &Arc<tokio::sync::RwLock<Option<ValidatedUser>>>,
) -> Result<AuthStatus, crate::error::AppError> {
    if !provider.load_if_present().await? {
        return Ok(AuthStatus {
            signed_in: false,
            user: None,
        });
    }
    match nexus.validate_current_auth().await {
        Ok(user) => {
            let mut guard = current_user.write().await;
            *guard = Some(user.clone());
            Ok(AuthStatus {
                signed_in: true,
                user: Some(user),
            })
        }
        Err(crate::error::AppError::InvalidApiKey(_)) => {
            // Saved key was revoked; clear it so the user can sign in cleanly.
            let _ = provider.clear_key().await;
            let mut guard = current_user.write().await;
            *guard = None;
            Ok(AuthStatus {
                signed_in: false,
                user: None,
            })
        }
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn get_auth_status(state: State<'_, AppState>) -> Result<AuthStatus, String> {
    let guard = state.current_user.read().await;
    Ok(AuthStatus {
        signed_in: guard.is_some(),
        user: guard.clone(),
    })
}

#[tauri::command]
pub async fn sign_out(state: State<'_, AppState>) -> Result<(), String> {
    state
        .api_key_provider
        .clear_key()
        .await
        .map_err(String::from)?;
    let mut guard = state.current_user.write().await;
    *guard = None;
    Ok(())
}
