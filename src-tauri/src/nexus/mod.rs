pub mod models;
pub mod rate_limit;
pub mod v1;
pub mod v2_graphql;
pub mod v3_bugs;
pub mod v3_mods;
pub mod v3_uploads;

use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use tokio::time::sleep;

use crate::auth::AuthProvider;
use crate::error::AppError;
use crate::nexus::models::ProblemDetails;
use crate::nexus::rate_limit::{parse_retry_after_secs, RateLimitStatus, RateLimitTracker};

pub const DEFAULT_V1_BASE_URL: &str = "https://api.nexusmods.com/v1";
pub const DEFAULT_V2_GRAPHQL_URL: &str = "https://api.nexusmods.com/v2/graphql";
pub const DEFAULT_V3_BASE_URL: &str = "https://api.nexusmods.com/v3";
pub const REPO_URL: &str = "https://github.com/Ratty123/ModDeck";
pub const MAX_RETRIES_ON_429: usize = 1;
pub const MAX_AUTO_RETRY_SECS: u64 = 5;

pub struct NexusClient {
    http: reqwest::Client,
    auth: Arc<dyn AuthProvider>,
    rate_limits: Arc<RateLimitTracker>,
    v1_base_url: String,
    v2_graphql_url: String,
    v3_base_url: String,
    user_agent: String,
}

impl NexusClient {
    pub fn new(auth: Arc<dyn AuthProvider>) -> Result<Self, AppError> {
        Self::with_base_urls(
            auth,
            DEFAULT_V1_BASE_URL.to_string(),
            DEFAULT_V2_GRAPHQL_URL.to_string(),
            DEFAULT_V3_BASE_URL.to_string(),
        )
    }

    pub fn with_base_urls(
        auth: Arc<dyn AuthProvider>,
        v1_base_url: String,
        v2_graphql_url: String,
        v3_base_url: String,
    ) -> Result<Self, AppError> {
        let user_agent = format!("ModDeck/{} ({})", env!("CARGO_PKG_VERSION"), REPO_URL);
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| AppError::Network(e.to_string()))?;

        Ok(Self {
            http,
            auth,
            rate_limits: Arc::new(RateLimitTracker::new()),
            v1_base_url: v1_base_url.trim_end_matches('/').to_string(),
            v2_graphql_url,
            v3_base_url: v3_base_url.trim_end_matches('/').to_string(),
            user_agent,
        })
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn v1_url(&self, path: &str) -> String {
        format!("{}{}", self.v1_base_url, path)
    }

    pub fn v2_graphql_url(&self) -> &str {
        &self.v2_graphql_url
    }

    pub fn v3_url(&self, path: &str) -> String {
        format!("{}{}", self.v3_base_url, path)
    }

    pub async fn rate_limit_status(&self) -> RateLimitStatus {
        self.rate_limits.snapshot().await
    }

    pub async fn send_authed<F>(
        &self,
        method: Method,
        url: &str,
        mut configure: F,
    ) -> Result<Response, AppError>
    where
        F: FnMut(RequestBuilder) -> RequestBuilder,
    {
        let header = self.auth.auth_header().await?;
        self.send_with_header(
            method,
            url,
            header.header_name(),
            &header.header_value(),
            &mut configure,
        )
        .await
    }

    pub async fn send_with_raw_api_key(
        &self,
        method: Method,
        url: &str,
        api_key: &str,
    ) -> Result<Response, AppError> {
        let mut noop = |b: RequestBuilder| b;
        self.send_with_header(method, url, "apikey", api_key, &mut noop)
            .await
    }

    async fn send_with_header<F>(
        &self,
        method: Method,
        url: &str,
        auth_header_name: &str,
        auth_header_val: &str,
        configure: &mut F,
    ) -> Result<Response, AppError>
    where
        F: FnMut(RequestBuilder) -> RequestBuilder,
    {
        let mut attempt = 0usize;
        loop {
            let ua = HeaderValue::from_str(&self.user_agent)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            let req = self
                .http
                .request(method.clone(), url)
                .header(USER_AGENT, ua)
                .header(auth_header_name, auth_header_val);
            let req = configure(req);

            let resp = req
                .send()
                .await
                .map_err(|e| AppError::Network(e.to_string()))?;
            self.rate_limits.update_from_headers(resp.headers()).await;

            if resp.status() == StatusCode::TOO_MANY_REQUESTS {
                let retry_secs = parse_retry_after_secs(resp.headers());
                if attempt < MAX_RETRIES_ON_429 && retry_secs <= MAX_AUTO_RETRY_SECS {
                    attempt += 1;
                    sleep(Duration::from_secs(retry_secs)).await;
                    continue;
                }
                let snapshot = self.rate_limits.snapshot().await;
                let reset_at = snapshot.hourly_reset.or(snapshot.daily_reset);
                return Err(AppError::RateLimited {
                    retry_after_secs: retry_secs,
                    reset_at,
                });
            }

            return map_response_status(resp).await;
        }
    }

    pub async fn parse_json<T: DeserializeOwned>(resp: Response) -> Result<T, AppError> {
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Network(e.to_string()))?;
        serde_json::from_str::<T>(&text)
            .map_err(|e| AppError::Parse(format!("{e}: {}", truncate(&text, 240))))
    }
}

async fn map_response_status(resp: Response) -> Result<Response, AppError> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }

    let headers = resp.headers().clone();
    let body = resp.text().await.unwrap_or_default();
    let detail = extract_error_detail(&body, &headers);

    match status {
        StatusCode::UNAUTHORIZED => Err(AppError::InvalidApiKey(detail)),
        StatusCode::FORBIDDEN | StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS => {
            Err(AppError::Forbidden(detail))
        }
        StatusCode::GONE => Err(AppError::EndpointChanged {
            status: status.as_u16(),
            detail,
        }),
        StatusCode::NOT_FOUND => Err(AppError::NotFound(detail)),
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY | StatusCode::CONFLICT => {
            Err(AppError::ValidationFailed(detail))
        }
        _ if status.is_server_error() => Err(AppError::Upstream {
            status: status.as_u16(),
            detail,
        }),
        _ => Err(AppError::Upstream {
            status: status.as_u16(),
            detail,
        }),
    }
}

fn extract_error_detail(body: &str, _headers: &HeaderMap) -> String {
    if let Ok(problem) = serde_json::from_str::<ProblemDetails>(body) {
        match (problem.title, problem.detail) {
            (Some(t), Some(d)) => return format!("{t}: {d}"),
            (None, Some(d)) => return d,
            (Some(t), None) => return t,
            _ => {}
        }
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = val.get("message").and_then(|v| v.as_str()) {
            return msg.to_string();
        }
        if let Some(err) = val.get("error").and_then(|v| v.as_str()) {
            return err.to_string();
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "Empty error response from Nexus Mods".to_string()
    } else {
        truncate(trimmed, 240)
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars).collect();
        out.push_str("...");
        out
    }
}
