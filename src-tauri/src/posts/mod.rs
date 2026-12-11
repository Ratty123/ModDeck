use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::error::AppError;

/// Abstraction over mod comment viewing so an API-backed comment inbox
/// can replace external browser navigation without changing UI callers.
pub trait PostsProvider: Send + Sync {
    fn open_mod_posts(
        &self,
        app: &AppHandle,
        game_domain: &str,
        game_scoped_id: &str,
        mod_name: &str,
    ) -> Result<(), AppError>;
}

#[derive(Debug, Default)]
pub struct BrowserPostsProvider;

impl PostsProvider for BrowserPostsProvider {
    fn open_mod_posts(
        &self,
        app: &AppHandle,
        game_domain: &str,
        game_scoped_id: &str,
        _mod_name: &str,
    ) -> Result<(), AppError> {
        validate_domain(game_domain)?;
        validate_digits(game_scoped_id)?;

        let target_url =
            format!("https://www.nexusmods.com/{game_domain}/mods/{game_scoped_id}?tab=posts");
        let parsed_url: url::Url = target_url
            .parse()
            .map_err(|e| AppError::Internal(format!("Invalid Nexus Posts URL: {e}")))?;

        app.opener()
            .open_url(parsed_url.as_str(), None::<&str>)
            .map_err(|e| AppError::Internal(format!("Could not open Posts in browser: {e}")))?;

        Ok(())
    }
}

fn validate_domain(domain: &str) -> Result<(), AppError> {
    if domain.is_empty()
        || !domain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AppError::ValidationFailed(
            "Invalid Nexus game domain.".into(),
        ));
    }
    Ok(())
}

fn validate_digits(id: &str) -> Result<(), AppError> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::ValidationFailed(
            "Invalid game-scoped mod ID.".into(),
        ));
    }
    Ok(())
}
