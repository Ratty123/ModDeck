use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::nexus::models::{
    CreateBugReplyRequest, ModBug, ModBugReply, ModBugWithReplies, ModBugsData, PaginationMeta,
    PatchField, UpdateModBugRequest, V3DataEnvelope,
};
use crate::nexus::NexusClient;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BugListQuery {
    pub mod_id: Option<String>,
    pub state: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub sort: Option<String>,
    pub after_id: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BugListResult {
    pub bugs: Vec<ModBug>,
    pub meta: PaginationMeta,
}

impl NexusClient {
    /// Walk raw pages before applying local search or unread filters.
    pub async fn bug_pages(
        &self,
        mut query: BugListQuery,
        since: Option<&str>,
    ) -> Result<Vec<ModBug>, AppError> {
        let mut bugs = Vec::new();
        let mut seen = std::collections::HashSet::new();
        query.page_size = Some(100);
        for page in 1.. {
            query.page = Some(page);
            let result = self.list_mod_bugs(&query).await?;
            let count = result.bugs.len();
            if count == 0 {
                break;
            }
            let end = since
                .is_some_and(|ts| result.bugs.iter().all(|b| b.last_activity_at.as_str() < ts));
            let previous = bugs.len();
            bugs.extend(
                result
                    .bugs
                    .into_iter()
                    .filter(|b| seen.insert(b.id.clone())),
            );
            if bugs.len() == previous {
                return Err(AppError::Parse(
                    "Nexus repeated an inbox page. Refresh to try again.".into(),
                ));
            }
            if end
                || result.meta.total_count > 0 && bugs.len() as u64 >= result.meta.total_count
                || result.meta.total_count == 0 && count < 100
            {
                break;
            }
        }
        Ok(bugs)
    }

    pub async fn list_mod_bugs(&self, query: &BugListQuery) -> Result<BugListResult, AppError> {
        let url = self.v3_url("/mod-bugs");
        let resp = self
            .send_authed(Method::GET, &url, |mut b| {
                if let Some(ref v) = query.mod_id {
                    if !v.is_empty() {
                        b = b.query(&[("mod_id", v)]);
                    }
                }
                if let Some(ref v) = query.state {
                    if !v.is_empty() {
                        b = b.query(&[("state", v)]);
                    }
                }
                if let Some(ref v) = query.status {
                    if !v.is_empty() {
                        b = b.query(&[("status", v)]);
                    }
                }
                if let Some(ref v) = query.priority {
                    if !v.is_empty() {
                        b = b.query(&[("priority", v)]);
                    }
                }
                if let Some(ref v) = query.sort {
                    if !v.is_empty() {
                        b = b.query(&[("sort", v)]);
                    }
                }
                if let Some(ref v) = query.after_id {
                    if !v.is_empty() {
                        b = b.query(&[("after_id", v)]);
                    }
                }
                if let Some(page) = query.page {
                    b = b.query(&[("page", page)]);
                }
                if let Some(page_size) = query.page_size {
                    b = b.query(&[("page_size", page_size.min(100))]);
                }
                b
            })
            .await?;
        let env: V3DataEnvelope<ModBugsData> = Self::parse_json(resp).await?;
        Ok(BugListResult {
            bugs: env.data.bugs,
            meta: env.meta.unwrap_or_default(),
        })
    }

    pub async fn get_mod_bug(&self, bug_id: &str) -> Result<ModBugWithReplies, AppError> {
        let url = self.v3_url(&format!("/mod-bugs/{bug_id}"));
        let resp = self.send_authed(Method::GET, &url, |b| b).await?;
        let env: V3DataEnvelope<ModBugWithReplies> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn update_mod_bug(
        &self,
        bug_id: &str,
        status: Option<String>,
        priority: Option<String>,
        fixed_version: PatchField<String>,
    ) -> Result<ModBug, AppError> {
        if status.is_none() && priority.is_none() && fixed_version.is_absent() {
            return Err(AppError::ValidationFailed(
                "At least one bug field must be provided for update.".into(),
            ));
        }
        if let PatchField::Value(ref fv) = fixed_version {
            if fv.len() > 255 {
                return Err(AppError::ValidationFailed(
                    "Fixed version must be 255 characters or fewer.".into(),
                ));
            }
        }
        let payload = UpdateModBugRequest {
            status,
            priority,
            fixed_version,
        };
        let url = self.v3_url(&format!("/mod-bugs/{bug_id}"));
        let resp = self
            .send_authed(Method::PATCH, &url, |b| b.json(&payload))
            .await?;
        let env: V3DataEnvelope<ModBug> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn reply_to_mod_bug(
        &self,
        bug_id: &str,
        content: String,
    ) -> Result<ModBugReply, AppError> {
        let trimmed = content.trim();
        if trimmed.is_empty() || content.chars().count() > 5000 {
            return Err(AppError::ValidationFailed(
                "Reply content must be between 1 and 5,000 characters.".into(),
            ));
        }
        let payload = CreateBugReplyRequest { content };
        let url = self.v3_url(&format!("/mod-bugs/{bug_id}/replies"));
        let resp = self
            .send_authed(Method::POST, &url, |b| b.json(&payload))
            .await?;
        let env: V3DataEnvelope<ModBugReply> = Self::parse_json(resp).await?;
        Ok(env.data)
    }
}
