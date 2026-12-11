use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RateLimitStatus {
    pub hourly_limit: Option<u64>,
    pub hourly_remaining: Option<u64>,
    pub hourly_reset: Option<String>,
    pub daily_limit: Option<u64>,
    pub daily_remaining: Option<u64>,
    pub daily_reset: Option<String>,
    pub last_updated_at: Option<String>,
}

#[derive(Debug, Default)]
pub struct RateLimitTracker {
    state: RwLock<RateLimitStatus>,
}

impl RateLimitTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn update_from_headers(&self, headers: &HeaderMap) {
        let h_limit = parse_u64_header(headers, "x-rl-hourly-limit");
        let h_rem = parse_u64_header(headers, "x-rl-hourly-remaining");
        let h_reset = parse_str_header(headers, "x-rl-hourly-reset");
        let d_limit = parse_u64_header(headers, "x-rl-daily-limit");
        let d_rem = parse_u64_header(headers, "x-rl-daily-remaining");
        let d_reset = parse_str_header(headers, "x-rl-daily-reset");

        if h_limit.is_none()
            && h_rem.is_none()
            && h_reset.is_none()
            && d_limit.is_none()
            && d_rem.is_none()
            && d_reset.is_none()
        {
            return;
        }

        let mut guard = self.state.write().await;
        if h_limit.is_some() {
            guard.hourly_limit = h_limit;
        }
        if h_rem.is_some() {
            guard.hourly_remaining = h_rem;
        }
        if h_reset.is_some() {
            guard.hourly_reset = h_reset;
        }
        if d_limit.is_some() {
            guard.daily_limit = d_limit;
        }
        if d_rem.is_some() {
            guard.daily_remaining = d_rem;
        }
        if d_reset.is_some() {
            guard.daily_reset = d_reset;
        }
        guard.last_updated_at = Some(chrono::Utc::now().to_rfc3339());
    }

    pub async fn snapshot(&self) -> RateLimitStatus {
        self.state.read().await.clone()
    }
}

pub fn parse_retry_after_secs(headers: &HeaderMap) -> u64 {
    if let Some(val) = headers.get("retry-after").and_then(|v| v.to_str().ok()) {
        if let Ok(secs) = val.trim().parse::<u64>() {
            return secs.max(1);
        }
    }
    60
}

fn parse_u64_header(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

fn parse_str_header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
