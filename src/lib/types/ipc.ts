export interface UiError {
  code: string;
  message: string;
  hint: string;
}

export interface ValidatedUser {
  user_id: number;
  name: string;
  is_premium: boolean;
  is_supporter: boolean;
  profile_url: string | null;
}

export interface AuthStatus {
  signed_in: boolean;
  user: ValidatedUser | null;
}

export interface DashboardMod {
  id: string;
  game_scoped_id: string;
  game_id: string;
  game_name: string;
  game_domain: string;
  name: string;
  version: string | null;
  status: string;
  affiliation: string;
  thumbnail_url: string | null;
  adult_content: boolean;
  category_name: string | null;
  bug_tracker_enabled: boolean;
  open_bug_count: number;
  downloads: number;
  unique_downloads: number;
  endorsements: number;
  comment_count: number;
  seen_comment_count: number;
  new_comment_count: number;
  file_count: number;
  quarantined_file_count: number;
  media_count: number;
  pending_media_count: number;
  article_count: number;
  discussion_count: number;
  summary: string | null;
  updated_at: string | null;
  synced_at: string;
  pinned: boolean;
  hidden: boolean;
  sort_order: number;
}

export interface CommentAlert {
  mod_id: string;
  mod_name: string;
  game_domain: string;
  game_scoped_id: string;
  new_comments: number;
}

export interface SyncEventPayload {
  mods: DashboardMod[];
  new_comment_alerts: CommentAlert[];
}

export interface RateLimitStatus {
  hourly_limit: number | null;
  hourly_remaining: number | null;
  hourly_reset: string | null;
  daily_limit: number | null;
  daily_remaining: number | null;
  daily_reset: string | null;
  last_updated_at: string | null;
}

export interface StatSnapshot {
  mod_id: string;
  snapshot_date: string;
  downloads: number;
  unique_downloads: number;
  endorsements: number;
  comment_count: number;
  open_bug_count: number;
  captured_at: string;
}

export interface MonthlyAnalyticsPoint {
  year: number;
  month: number;
  totalDownloads: number;
  uniqueDownloads: number;
}

export interface MonthlyAnalyticsData {
  uniqueModDownloads: number;
  kudos: number;
  posts: number;
  dpOptedIn: boolean;
  totalDownloads: number;
  totalUniqueDownloads: number;
  months: MonthlyAnalyticsPoint[];
}

export interface MonthlyModBreakdownNode {
  totalDownloads: number;
  uniqueDownloads: number;
  modId: number;
  modName: string;
}

export interface MonthlyModBreakdown {
  totalDownloads: number;
  totalUniqueDownloads: number;
  nodes: MonthlyModBreakdownNode[];
}

export interface DonationPointsEntry {
  year: number;
  month: number;
  reportType: string;
  value: number | null;
  modCount: number | null;
  modValue: number | null;
}

export interface ModEndorserItem {
  endorsedAt: string;
  memberId: number;
  name: string;
}

export interface ModEndorsersPage {
  items: ModEndorserItem[];
  hasNextPage: boolean;
  endCursor: string | null;
}

export interface MinimalGame {
  id: string;
  name: string;
  domain_name: string;
}

export interface MinimalMod {
  id: string;
  game_scoped_id: string;
  name: string;
  game: MinimalGame;
  thumbnail_url: string | null;
  status: string;
}

export interface UserSummary {
  id: string;
  name: string;
}

export interface ModBugDownloadedVersion {
  file_name: string;
  version: string | null;
}

export interface ModBug {
  id: string;
  mod_id: string | null;
  mod: MinimalMod;
  title: string;
  description: string;
  status: string;
  priority: string;
  is_private: boolean;
  is_locked: boolean;
  reporter: UserSummary;
  downloaded_version: ModBugDownloadedVersion | null;
  fixed_version: string | null;
  reply_count: number;
  created_at: string;
  last_activity_at: string;
  url: string;
  is_unread?: boolean;
  reply_text?: string | null;
}

export interface ModBugReply {
  id: string;
  author: UserSummary;
  content: string;
  created_at: string;
}

export interface ModBugWithReplies extends ModBug {
  replies: ModBugReply[];
}

export interface PaginationMeta {
  page: number;
  page_size: number;
  total_count: number;
}

export interface BugInboxResponse {
  bugs: ModBug[];
  meta: PaginationMeta;
}

export interface BugListQuery {
  mod_id?: string | null;
  state?: string | null;
  status?: string | null;
  priority?: string | null;
  sort?: string | null;
  after_id?: string | null;
  page?: number | null;
  page_size?: number | null;
}

export interface ReplyTemplate {
  id: number;
  title: string;
  body: string;
  created_at: string;
  updated_at: string;
}

export interface TextBase {
  summary: string;
  description: string;
}
export interface DescriptionDraft {
  base_summary: string | null;
  base_description: string | null;
  mod_id: string;
  summary: string | null;
  description: string | null;
  updated_at: string;
}

export interface DescriptionHistoryEntry {
  previous_summary: string | null;
  previous_description: string | null;
  change_note: string | null;
  id: number;
  mod_id: string;
  summary: string | null;
  description: string | null;
  published_at: string;
}

export interface ReusableBlock {
  id: number;
  slug: string;
  title: string;
  content: string;
  updated_at: string;
}

export interface LoadedModText {
  mod_id: string;
  name: string;
  version: string;
  remote_summary: string | null;
  remote_description: string | null;
  draft: DescriptionDraft | null;
}

export interface ModFileWithAggregates {
  id: string;
  name: string;
  is_active: boolean;
  last_file_uploaded_at: string | null;
  versions_count: number;
  archived_count: number;
  removed_count: number;
}

export interface ArchiveProbeResult {
  filename: string;
  size_bytes: number;
  md5_hex: string;
  uses_multipart: boolean;
}

export interface ReleaseRequest {
  mod_id: string;
  mod_name: string;
  file_path: string;
  existing_file_id: string | null;
  name: string;
  version: string;
  file_category: 'main' | 'optional' | 'miscellaneous';
  description: string | null;
  primary_mod_manager_download: boolean;
  allow_mod_manager_download: boolean;
  show_requirements_pop_up: boolean;
  update_mod_version: boolean;
  archive_existing_file: boolean;
  step_id: string;
  expected_md5: string;
  changelog_pending: boolean;
}

export interface ReleaseResult {
  upload_id: string;
  created_id: string;
  changelog_posted: boolean;
  md5_hex: string;
}

export interface UploadProgressEvent {
  stage: string;
  bytes_sent: number;
  total_bytes: number;
  percent: number;
  message: string;
}

export interface UploadHistoryEntry {
  id: number;
  mod_id: string;
  mod_name: string;
  file_id: string | null;
  file_name: string;
  version: string;
  file_category: string;
  archive_filename: string;
  size_bytes: number;
  md5_hex: string | null;
  upload_id: string | null;
  is_new_version: boolean;
  changelog_posted: boolean;
  status: string;
  error_message: string | null;
  created_at: string;
}

export type ThemeId =
  | 'moddeck'
  | 'moddeck-light'
  | 'graphite'
  | 'nexus'
  | 'obsidian'
  | 'nordic'
  | 'daylight'
  | 'paper'
  | 'system';

export type DensityMode = 'compact' | 'standard';

export interface AppSettings {
  theme: ThemeId;
  density: DensityMode;
  font_size: number | null;
  polling_enabled: boolean;
  polling_interval_minutes: number;
  desktop_notifications: boolean;
  minimize_to_tray: boolean;
  mcp_http_enabled: boolean;
  mcp_http_port: number;
  ai_provider: string;
  ai_base_url: string;
  ai_model: string;
  ai_cli_path: string;
  hide_nexus_hidden_mods: boolean;
}

export interface DetectedCli {
  id: string;
  label: string;
  binary: string;
  installed: boolean;
  resolved_path: string | null;
}

export interface WriteAuditEntry {
  id: number;
  created_at: string;
  method: string;
  endpoint: string;
  mod_id: string | null;
  summary: string;
  status_code: number | null;
  success: boolean;
  result_message: string;
}

export interface UpdateCheckResult {
  current_version: string;
  update_available: boolean;
  latest_version: string | null;
  notes: string | null;
  message: string;
}

export interface ChatTurn {
  role: 'user' | 'assistant';
  content: string;
}

export interface ToolCallSummary {
  tool_name: string;
  ok: boolean;
  summary: string;
}

export interface PendingAiAction {
  id: number;
  source: string;
  action_type: string;
  mod_id: string | null;
  target_label: string;
  endpoint: string;
  payload_json: string;
  reason: string;
  status: string;
  created_at: string;
  resolved_at: string | null;
  result_message: string | null;
}

export interface AiChatResponse {
  reply: string;
  tool_events: ToolCallSummary[];
  pending_actions_created: PendingAiAction[];
}

export interface McpActivityEvent {
  timestamp: string;
  transport: string;
  method: string;
  tool_name: string | null;
  ok: boolean;
  detail: string;
}

export interface McpStatus {
  http_enabled: boolean;
  http_running: boolean;
  http_port: number;
  http_url: string;
  executable_path: string;
  stdio_config_json: string;
  http_config_json: string;
  claude_mcp_cmd: string;
  agy_mcp_cmd: string;
  codex_mcp_cmd: string;
  recent_activity: McpActivityEvent[];
}
export interface FileVersion {
  id: string;
  name: string;
  version: string;
  category: string;
  uploaded_at: string | null;
  is_primary: boolean;
  size_in_bytes: number;
}
export interface Changelog {
  version: string;
  entries: string[];
}
export interface ArchiveItem {
  path: string;
  size: number | null;
  crc: string | null;
}
export interface Activity {
  id: number;
  mod_id: string;
  kind: string;
  message: string;
  bug_id: string | null;
  created_at: string;
  seen: boolean;
  dismissed: boolean;
  snoozed_until: number;
  notified: boolean;
}
