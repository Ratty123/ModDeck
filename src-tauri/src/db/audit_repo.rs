use std::collections::HashMap;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;

pub const VALID_THEMES: &[&str] = &[
    "moddeck",
    "moddeck-light",
    "graphite",
    "nexus",
    "obsidian",
    "nordic",
    "daylight",
    "paper",
    "system",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteAuditEntry {
    pub id: i64,
    pub created_at: String,
    pub method: String,
    pub endpoint: String,
    pub mod_id: Option<String>,
    pub summary: String,
    pub status_code: Option<u16>,
    pub success: bool,
    pub result_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: String,
    pub density: String,
    /// Base size in CSS pixels. None follows the selected density.
    pub font_size: Option<u8>,
    pub polling_enabled: bool,
    pub polling_interval_minutes: u64,
    pub desktop_notifications: bool,
    pub minimize_to_tray: bool,
    pub mcp_http_enabled: bool,
    pub mcp_http_port: u16,
    pub ai_provider: String,
    pub ai_base_url: String,
    pub ai_model: String,
    pub ai_cli_path: String,
    pub hide_nexus_hidden_mods: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "moddeck".to_string(),
            density: "compact".to_string(),
            font_size: None,
            polling_enabled: true,
            polling_interval_minutes: 15,
            desktop_notifications: true,
            minimize_to_tray: true,
            mcp_http_enabled: false,
            mcp_http_port: 47821,
            ai_provider: "ollama".to_string(),
            ai_base_url: "http://localhost:11434/v1".to_string(),
            ai_model: "qwen2.5:14b".to_string(),
            ai_cli_path: String::new(),
            hide_nexus_hidden_mods: false,
        }
    }
}

pub fn normalize_theme(raw: &str) -> String {
    match raw {
        "dark" => "moddeck".to_string(),
        "light" => "daylight".to_string(),
        other if VALID_THEMES.contains(&other) => other.to_string(),
        _ => "moddeck".to_string(),
    }
}

pub fn normalize_density(raw: &str) -> String {
    if raw == "standard" {
        "standard".to_string()
    } else {
        "compact".to_string()
    }
}

fn normalize_font_size(size: u8) -> u8 {
    size.clamp(11, 20)
}

pub struct NewWriteAudit<'a> {
    pub method: &'a str,
    pub endpoint: &'a str,
    pub mod_id: Option<&'a str>,
    pub summary: &'a str,
    pub status_code: Option<u16>,
    pub success: bool,
    pub result_message: &'a str,
}

impl Database {
    pub fn record_write_audit(&self, entry: NewWriteAudit<'_>) -> Result<(), AppError> {
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO write_audit_log (
                created_at, method, endpoint, mod_id, summary, status_code, success, result_message
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                now,
                entry.method,
                entry.endpoint,
                entry.mod_id,
                entry.summary,
                entry.status_code.map(i64::from),
                i32::from(entry.success),
                entry.result_message
            ],
        )?;
        Ok(())
    }

    pub fn list_write_audit_log(&self, limit: u32) -> Result<Vec<WriteAuditEntry>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, created_at, method, endpoint, mod_id, summary, status_code, success, result_message
             FROM write_audit_log
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([i64::from(limit)], |r| {
            Ok(WriteAuditEntry {
                id: r.get(0)?,
                created_at: r.get(1)?,
                method: r.get(2)?,
                endpoint: r.get(3)?,
                mod_id: r.get(4)?,
                summary: r.get(5)?,
                status_code: r.get::<_, Option<i64>>(6)?.map(|c| c as u16),
                success: r.get::<_, i32>(7)? != 0,
                result_message: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_settings(&self) -> Result<AppSettings, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT key, value FROM app_settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut map = HashMap::new();
        for r in rows {
            let (k, v) = r?;
            map.insert(k, v);
        }

        let mut settings = AppSettings::default();
        if let Some(theme) = map.get("theme") {
            settings.theme = normalize_theme(theme);
        }
        if let Some(density) = map.get("density") {
            settings.density = normalize_density(density);
        }
        settings.font_size = map
            .get("font_size")
            .and_then(|v| v.parse().ok())
            .map(normalize_font_size);
        if let Some(v) = map.get("polling_enabled") {
            settings.polling_enabled = v == "true";
        }
        if let Some(v) = map.get("polling_interval_minutes") {
            if let Ok(mins) = v.parse::<u64>() {
                settings.polling_interval_minutes = mins.clamp(5, 1440);
            }
        }
        if let Some(v) = map.get("desktop_notifications") {
            settings.desktop_notifications = v == "true";
        }
        if let Some(v) = map.get("minimize_to_tray") {
            settings.minimize_to_tray = v == "true";
        }
        if let Some(v) = map.get("mcp_http_enabled") {
            settings.mcp_http_enabled = v == "true";
        }
        if let Some(v) = map.get("mcp_http_port") {
            if let Ok(port) = v.parse::<u16>() {
                settings.mcp_http_port = port.clamp(1024, 65535);
            }
        }
        if let Some(v) = map.get("ai_provider") {
            if !v.trim().is_empty() {
                settings.ai_provider = v.trim().to_string();
            }
        }
        if let Some(v) = map.get("ai_base_url") {
            if !v.trim().is_empty() {
                settings.ai_base_url = v.trim().to_string();
            }
        }
        if let Some(v) = map.get("ai_model") {
            settings.ai_model = v.trim().to_string();
        }
        if let Some(v) = map.get("ai_cli_path") {
            settings.ai_cli_path = v.trim().to_string();
        }
        if let Some(v) = map.get("hide_nexus_hidden_mods") {
            settings.hide_nexus_hidden_mods = v == "true";
        }
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<AppSettings, AppError> {
        let ai_provider = if settings.ai_provider.trim().is_empty() {
            "ollama".to_string()
        } else {
            settings.ai_provider.trim().to_string()
        };
        let is_cli = ai_provider.ends_with("_cli");
        let normalized = AppSettings {
            theme: normalize_theme(&settings.theme),
            density: normalize_density(&settings.density),
            font_size: settings.font_size.map(normalize_font_size),
            polling_enabled: settings.polling_enabled,
            polling_interval_minutes: settings.polling_interval_minutes.clamp(5, 1440),
            desktop_notifications: settings.desktop_notifications,
            minimize_to_tray: settings.minimize_to_tray,
            mcp_http_enabled: settings.mcp_http_enabled,
            mcp_http_port: settings.mcp_http_port.clamp(1024, 65535),
            ai_provider,
            ai_base_url: if settings.ai_base_url.trim().is_empty() {
                "http://localhost:11434/v1".to_string()
            } else {
                settings
                    .ai_base_url
                    .trim()
                    .trim_end_matches('/')
                    .to_string()
            },
            ai_model: if settings.ai_model.trim().is_empty() && !is_cli {
                "qwen2.5:14b".to_string()
            } else {
                settings.ai_model.trim().to_string()
            },
            ai_cli_path: settings.ai_cli_path.trim().to_string(),
            hide_nexus_hidden_mods: settings.hide_nexus_hidden_mods,
        };

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let pairs = [
            ("theme", normalized.theme.clone()),
            ("density", normalized.density.clone()),
            ("polling_enabled", normalized.polling_enabled.to_string()),
            (
                "polling_interval_minutes",
                normalized.polling_interval_minutes.to_string(),
            ),
            (
                "desktop_notifications",
                normalized.desktop_notifications.to_string(),
            ),
            ("minimize_to_tray", normalized.minimize_to_tray.to_string()),
            ("mcp_http_enabled", normalized.mcp_http_enabled.to_string()),
            ("mcp_http_port", normalized.mcp_http_port.to_string()),
            ("ai_provider", normalized.ai_provider.clone()),
            ("ai_base_url", normalized.ai_base_url.clone()),
            ("ai_model", normalized.ai_model.clone()),
            ("ai_cli_path", normalized.ai_cli_path.clone()),
            (
                "hide_nexus_hidden_mods",
                normalized.hide_nexus_hidden_mods.to_string(),
            ),
        ];
        let font_size = normalized
            .font_size
            .map(|size| ("font_size", size.to_string()));
        if font_size.is_none() {
            tx.execute("DELETE FROM app_settings WHERE key = 'font_size'", [])?;
        }
        for (k, v) in pairs.into_iter().chain(font_size) {
            tx.execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )?;
        }
        tx.commit()?;
        Ok(normalized)
    }
}
