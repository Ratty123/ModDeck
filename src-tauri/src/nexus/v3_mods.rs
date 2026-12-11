use reqwest::Method;

use crate::error::AppError;
use crate::nexus::models::{
    AddChangelogRequest, AddChangelogSuccess, EditModRequest, ModChangelog, ModFileVersionItem,
    ModFileVersionsData, ModFileWithAggregates, ModFilesData, TeamModRaw, TeamModsData,
    V3DataEnvelope, V3ModDetails,
};
use crate::nexus::NexusClient;

impl NexusClient {
    /// Lists all mods the user owns or has team access to, paging automatically.
    pub async fn get_team_mods(&self) -> Result<Vec<TeamModRaw>, AppError> {
        let mut all = Vec::new();
        let mut page = 1u32;
        let page_size = 50u32;

        loop {
            let url = self.v3_url("/team-mods");
            let resp = self
                .send_authed(Method::GET, &url, |b| {
                    b.query(&[("page", page), ("page_size", page_size)])
                })
                .await?;
            let env: V3DataEnvelope<TeamModsData> = Self::parse_json(resp).await?;
            let count = env.data.mods.len() as u64;
            all.extend(env.data.mods);

            let total = env.meta.map(|m| m.total_count).unwrap_or(all.len() as u64);
            if (all.len() as u64) >= total || count == 0 {
                break;
            }
            page += 1;
        }

        Ok(all)
    }

    pub async fn get_mod_details(&self, mod_id: &str) -> Result<V3ModDetails, AppError> {
        let url = self.v3_url(&format!("/mods/{mod_id}"));
        let resp = self.send_authed(Method::GET, &url, |b| b).await?;
        let env: V3DataEnvelope<V3ModDetails> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn edit_mod_text(
        &self,
        mod_id: &str,
        summary: Option<String>,
        description: Option<String>,
    ) -> Result<(), AppError> {
        if let Some(ref s) = summary {
            let collapsed = collapse_whitespace(s);
            if collapsed.is_empty() || collapsed.chars().count() > 350 {
                return Err(AppError::ValidationFailed(
                    "Summary must be between 1 and 350 characters after whitespace collapse."
                        .into(),
                ));
            }
        }
        if let Some(ref d) = description {
            if d.trim().is_empty() {
                return Err(AppError::ValidationFailed(
                    "Description cannot be blank.".into(),
                ));
            }
        }
        if summary.is_none() && description.is_none() {
            return Err(AppError::ValidationFailed(
                "No summary or description changes to send.".into(),
            ));
        }

        let payload = EditModRequest {
            summary: summary.map(|s| collapse_whitespace(&s)),
            description,
        };
        let url = self.v3_url(&format!("/mods/{mod_id}"));
        self.send_authed(Method::PATCH, &url, |b| b.json(&payload))
            .await?;
        Ok(())
    }

    pub async fn get_mod_changelogs(&self, mod_id: &str) -> Result<Vec<ModChangelog>, AppError> {
        let url = self.v3_url(&format!("/mods/{mod_id}/changelogs"));
        let mut all = Vec::new();
        for page in 1.. {
            let resp = self
                .send_authed(Method::GET, &url, |b| {
                    b.query(&[("page", page), ("page_size", 100)])
                })
                .await?;
            let env: V3DataEnvelope<Vec<ModChangelog>> = Self::parse_json(resp).await?;
            if env.data.is_empty() {
                break;
            }
            all.extend(env.data);
            if env
                .meta
                .is_none_or(|meta| all.len() as u64 >= meta.total_count)
            {
                break;
            }
        }
        Ok(all)
    }

    pub async fn add_mod_changelog(
        &self,
        mod_id: &str,
        version: String,
        changelog: String,
    ) -> Result<AddChangelogSuccess, AppError> {
        validate_version_string(&version)?;
        if changelog.trim().is_empty() || changelog.len() > 65535 {
            return Err(AppError::ValidationFailed(
                "Changelog text must be between 1 and 65,535 characters.".into(),
            ));
        }
        let payload = AddChangelogRequest { version, changelog };
        let url = self.v3_url(&format!("/mods/{mod_id}/changelogs"));
        let resp = self
            .send_authed(Method::POST, &url, |b| b.json(&payload))
            .await?;
        let env: V3DataEnvelope<AddChangelogSuccess> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn get_mod_files(
        &self,
        mod_id: &str,
    ) -> Result<Vec<ModFileWithAggregates>, AppError> {
        let url = self.v3_url(&format!("/mods/{mod_id}/files"));
        let resp = self.send_authed(Method::GET, &url, |b| b).await?;
        let env: V3DataEnvelope<ModFilesData> = Self::parse_json(resp).await?;
        Ok(env.data.mod_files)
    }

    pub async fn get_mod_file_versions(
        &self,
        file_id: &str,
    ) -> Result<Vec<ModFileVersionItem>, AppError> {
        let url = self.v3_url(&format!("/mod-files/{file_id}/versions"));
        let resp = self.send_authed(Method::GET, &url, |b| b).await?;
        let env: V3DataEnvelope<ModFileVersionsData> = Self::parse_json(resp).await?;
        Ok(env.data.versions)
    }
}

pub fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn validate_version_string(version: &str) -> Result<(), AppError> {
    let valid = !version.is_empty()
        && version.len() <= 50
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    if !valid {
        return Err(AppError::ValidationFailed(
            "Version must be 1 to 50 characters using only letters, digits, dots, and hyphens."
                .into(),
        ));
    }
    Ok(())
}
