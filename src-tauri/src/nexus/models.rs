use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Deserializes any value where JSON `null` should become `T::default()`.
pub fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Deserializes `bug_tracker` which Nexus returns as a string enum
/// (`"disabled"`, `"open"`, `"team_reports_only"`, `"private"`), `null`,
/// or a legacy `{ "enabled": bool }` object.
pub fn deserialize_bug_tracker<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BugTrackerShape {
        Str(String),
        Obj { enabled: bool },
        Bool(bool),
    }

    match Option::<BugTrackerShape>::deserialize(deserializer)? {
        None => Ok("disabled".to_string()),
        Some(BugTrackerShape::Str(s)) => Ok(s),
        Some(BugTrackerShape::Obj { enabled }) => {
            Ok(if enabled { "open" } else { "disabled" }.to_string())
        }
        Some(BugTrackerShape::Bool(enabled)) => {
            Ok(if enabled { "open" } else { "disabled" }.to_string())
        }
    }
}

/// Deserializes counters that Nexus GraphQL returns as strings (e.g. `"1234"`) or numbers.
pub fn deserialize_u64_from_str_or_int<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StrOrInt {
        Int(u64),
        Str(String),
    }

    match Option::<StrOrInt>::deserialize(deserializer)? {
        None => Ok(0),
        Some(StrOrInt::Int(v)) => Ok(v),
        Some(StrOrInt::Str(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(0)
            } else {
                trimmed
                    .parse::<u64>()
                    .map_err(|e| serde::de::Error::custom(format!("invalid u64 string '{s}': {e}")))
            }
        }
    }
}

/// Tri-state field for PATCH payloads: omitted, explicit null, or value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PatchField<T> {
    #[default]
    Absent,
    Null,
    Value(T),
}

impl<T> PatchField<T> {
    pub fn is_absent(&self) -> bool {
        matches!(self, PatchField::Absent)
    }
}

impl<T: Serialize> Serialize for PatchField<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            PatchField::Absent => serializer.serialize_none(),
            PatchField::Null => serializer.serialize_none(),
            PatchField::Value(v) => v.serialize(serializer),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProblemDetails {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub detail: Option<String>,
}

/// Response from GET /v1/users/validate.json.
/// Intentionally omits `email` so serde drops it immediately.
#[derive(Debug, Clone, Deserialize)]
pub struct V1ValidateResponse {
    pub user_id: u64,
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_premium: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_supporter: bool,
    #[serde(default)]
    pub profile_url: Option<String>,
}

/// Fallback v1 mod response for reading `summary` if omitted by v3.
#[derive(Debug, Clone, Deserialize)]
pub struct V1ModResponse {
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct V3DataEnvelope<T> {
    pub data: T,
    #[serde(default)]
    pub meta: Option<PaginationMeta>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PaginationMeta {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub page: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub page_size: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total_count: u64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MinimalGame {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub domain_name: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MinimalMod {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub game_scoped_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub game: MinimalGame,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default)]
    pub adult_content: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModCategory {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModStats {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub downloads: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub unique_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub views: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub endorsements: u64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct TeamModRaw {
    #[serde(rename = "mod", default, deserialize_with = "deserialize_null_default")]
    pub mod_item: MinimalMod,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub affiliation: String,
    #[serde(default, deserialize_with = "deserialize_bug_tracker")]
    pub bug_tracker: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub open_bug_count: u64,
    #[serde(default)]
    pub category: Option<ModCategory>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stats: ModStats,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub comment_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub file_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quarantined_file_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub media_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub pending_media_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub article_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub discussion_count: u64,
    #[serde(default)]
    pub updated_at: Option<String>,
}

impl TeamModRaw {
    pub fn bug_tracker_enabled(&self) -> bool {
        !self.bug_tracker.is_empty() && self.bug_tracker != "disabled"
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct TeamModsData {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub mods: Vec<TeamModRaw>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_undeclared_ai_mods: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct V3ModDetails {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub game_scoped_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub game_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub author: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub adult_content: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub stats: ModStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct EditModRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModChangelog {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub entries: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AddChangelogRequest {
    pub version: String,
    pub changelog: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct AddChangelogSuccess {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub changelog: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModFilesData {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub mod_files: Vec<ModFileWithAggregates>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModFileWithAggregates {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_active: bool,
    #[serde(default)]
    pub last_file_uploaded_at: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub versions_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub archived_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub removed_count: u64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModFileVersionsData {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub versions: Vec<ModFileVersionItem>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModFileVersionItem {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub game_scoped_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub category: String,
    #[serde(default)]
    pub uploaded_at: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_primary: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub size_in_bytes: u64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UserSummary {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModBugDownloadedVersion {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub file_name: String,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModBug {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default)]
    pub mod_id: Option<String>,
    #[serde(rename = "mod", default, deserialize_with = "deserialize_null_default")]
    pub mod_info: MinimalMod,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub description: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub priority: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_private: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub is_locked: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub reporter: UserSummary,
    #[serde(default)]
    pub downloaded_version: Option<ModBugDownloadedVersion>,
    #[serde(default)]
    pub fixed_version: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub reply_count: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub last_activity_at: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub url: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModBugReply {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub author: UserSummary,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub content: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModBugWithReplies {
    #[serde(flatten)]
    pub bug: ModBug,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub replies: Vec<ModBugReply>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ModBugsData {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub bugs: Vec<ModBug>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateModBugRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(skip_serializing_if = "PatchField::is_absent")]
    pub fixed_version: PatchField<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateBugReplyRequest {
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateSinglePartUploadRequest {
    pub size_bytes: u64,
    pub filename: String,
    pub md5: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateMultipartUploadRequest {
    pub size_bytes: u64,
    pub filename: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UploadSession {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub state: String,
    #[serde(default)]
    pub presigned_url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MultipartUploadSession {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub state: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub part_size_bytes: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub part_presigned_urls: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub complete_presigned_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateModFileRequest {
    pub upload_id: String,
    pub mod_id: String,
    pub name: String,
    pub version: String,
    pub file_category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub primary_mod_manager_download: bool,
    pub allow_mod_manager_download: bool,
    pub show_requirements_pop_up: bool,
    pub update_mod_version: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateModFileVersionRequest {
    pub upload_id: String,
    pub name: String,
    pub version: String,
    pub file_category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_mod_manager_download: Option<bool>,
    pub allow_mod_manager_download: bool,
    pub show_requirements_pop_up: bool,
    pub update_mod_version: bool,
    pub archive_existing_file: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UploadModFile {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub game_scoped_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub file_category: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreatedFileVersionRef {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub position: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreateModFileVersionSuccess {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub file: UploadModFile,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: CreatedFileVersionRef,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CreatedModFileVersion {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub version: String,
}

// --- v2 GraphQL models ---

#[derive(Debug, Clone, Deserialize)]
pub struct GraphQlResponse<T> {
    pub data: Option<T>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub errors: Vec<GraphQlError>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GraphQlError {
    pub message: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyAnalyticsPoint {
    pub year: i32,
    pub month: i32,
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    pub total_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    pub unique_downloads: u64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyAnalyticsData {
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    pub unique_mod_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub kudos: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub posts: i64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub dp_opted_in: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub total_unique_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub months: Vec<MonthlyAnalyticsPoint>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyModBreakdownNode {
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    pub total_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    pub unique_downloads: u64,
    pub mod_id: u64,
    pub mod_name: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyModBreakdown {
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    pub total_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    pub total_unique_downloads: u64,
    pub nodes: Vec<MonthlyModBreakdownNode>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DonationPointsEntry {
    pub year: i32,
    pub month: i32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub report_type: String,
    #[serde(default)]
    pub value: Option<f64>,
    #[serde(default)]
    pub mod_count: Option<i64>,
    #[serde(default)]
    pub mod_value: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModEndorserItem {
    pub endorsed_at: String,
    pub member_id: u64,
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModEndorsersPage {
    pub items: Vec<ModEndorserItem>,
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphQlModSummaryItem {
    pub uid: String,
    pub mod_id: u64,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}
