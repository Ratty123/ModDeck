import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  Activity,
  ArchiveItem,
  FileVersion,
  Changelog,
  TextBase,
  AiChatResponse,
  AppSettings,
  ArchiveProbeResult,
  AuthStatus,
  BugInboxResponse,
  BugListQuery,
  ChatTurn,
  DashboardMod,
  DescriptionDraft,
  DescriptionHistoryEntry,
  DetectedCli,
  DonationPointsEntry,
  LoadedModText,
  McpActivityEvent,
  McpStatus,
  ModBug,
  ModBugReply,
  ModBugWithReplies,
  ModEndorsersPage,
  ModFileWithAggregates,
  MonthlyAnalyticsData,
  MonthlyModBreakdown,
  PendingAiAction,
  RateLimitStatus,
  ReleaseRequest,
  ReleaseResult,
  ReplyTemplate,
  ReusableBlock,
  StatSnapshot,
  SyncEventPayload,
  UiError,
  UpdateCheckResult,
  UploadHistoryEntry,
  UploadProgressEvent,
  WriteAuditEntry,
} from '../types/ipc';

export function parseUiError(err: unknown): UiError {
  if (typeof err === 'string') {
    try {
      const parsed = JSON.parse(err) as Partial<UiError>;
      if (parsed && typeof parsed.message === 'string') {
        return {
          code: parsed.code ?? 'ERROR',
          message: parsed.message,
          hint: parsed.hint ?? '',
        };
      }
    } catch {
      return { code: 'ERROR', message: err, hint: '' };
    }
    return { code: 'ERROR', message: err, hint: '' };
  }
  if (err instanceof Error) {
    return { code: 'ERROR', message: err.message, hint: '' };
  }
  return { code: 'ERROR', message: String(err), hint: '' };
}

export const api = {
  // Auth
  signInWithApiKey: (apiKey: string) => invoke<AuthStatus>('sign_in_with_api_key', { apiKey }),
  tryRestoreSession: () => invoke<AuthStatus>('try_restore_session'),
  getAuthStatus: () => invoke<AuthStatus>('get_auth_status'),
  signOut: () => invoke<void>('sign_out'),

  // Dashboard
  syncMods: () => invoke<SyncEventPayload>('sync_mods'),
  getDashboardMods: () => invoke<DashboardMod[]>('get_dashboard_mods'),
  updateModPref: (modId: string, prefs: { pinned?: boolean; hidden?: boolean; sortOrder?: number }) =>
    invoke<DashboardMod[]>('update_mod_pref', {
      modId,
      pinned: prefs.pinned ?? null,
      hidden: prefs.hidden ?? null,
      sortOrder: prefs.sortOrder ?? null,
    }),
  openModPage: (gameDomain: string, gameScopedId: string, section?: 'page' | 'edit' | 'permissions') =>
    invoke<void>('open_mod_page', {
      gameDomain,
      gameScopedId,
      section: section ?? null,
    }),

  // Stats
  getModStatHistory: (modId: string | null, days: number | null) =>
    invoke<StatSnapshot[]>('get_mod_stat_history', { modId, days }),
  recordDailySnapshot: () => invoke<void>('record_daily_snapshot'),
  getMonthlyAnalytics: (page = 1, pageSize = 24) =>
    invoke<MonthlyAnalyticsData>('get_monthly_analytics', { page, pageSize }),
  getMonthlyModBreakdown: (year: number, month: number) =>
    invoke<MonthlyModBreakdown>('get_monthly_mod_breakdown', { year, month }),
  getDonationPoints: () => invoke<DonationPointsEntry[]>('get_donation_points'),
  getModEndorsers: (modUid: string, first = 50, after: string | null = null) =>
    invoke<ModEndorsersPage>('get_mod_endorsers', { modUid, first, after }),
  exportStatsCsv: (modId: string | null, targetPath: string) =>
    invoke<string>('export_stats_csv', { modId, targetPath }),

  // Bugs
  listBugs: (query: BugListQuery, unreadOnly = false, searchReplies = false) =>
    invoke<BugInboxResponse>('list_bugs', { query, unreadOnly, searchReplies }),
  getBugDetail: (bugId: string) => invoke<ModBugWithReplies>('get_bug_detail', { bugId }),
  updateBug: (params: {
    bugId: string;
    modId: string | null;
    status?: string | null;
    priority?: string | null;
    fixedVersion?: string | null;
    clearFixedVersion?: boolean;
  }) =>
    invoke<ModBug>('update_bug', {
      bugId: params.bugId,
      modId: params.modId,
      status: params.status ?? null,
      priority: params.priority ?? null,
      fixedVersion: params.fixedVersion ?? null,
      clearFixedVersion: params.clearFixedVersion ?? false,
    }),
  replyToBug: (bugId: string, modId: string | null, content: string) =>
    invoke<ModBugReply>('reply_to_bug', { bugId, modId, content }),
  listReplyTemplates: () => invoke<ReplyTemplate[]>('list_reply_templates'),
  saveReplyTemplate: (id: number | null, title: string, body: string) =>
    invoke<ReplyTemplate>('save_reply_template', { id, title, body }),
  deleteReplyTemplate: (id: number) => invoke<void>('delete_reply_template', { id }),

  // Editor
  loadModText: (modId: string, gameDomain?: string, gameScopedId?: string) =>
    invoke<LoadedModText>('load_mod_text', {
      modId,
      gameDomain: gameDomain ?? null,
      gameScopedId: gameScopedId ?? null,
    }),
  saveDraft: (modId: string, summary: string | null, description: string | null, base: TextBase) =>
    invoke<DescriptionDraft>('save_draft', { modId, summary, description, base }),
  discardDraft: (modId: string) => invoke<void>('discard_draft', { modId }),
  publishModText: (
    modId: string,
    summary: string | null,
    description: string | null,
    expected: TextBase,
    changeNote?: string,
    draftTimestamp?: string,
  ) =>
    invoke<DescriptionHistoryEntry>('publish_mod_text', {
      modId,
      summary,
      description,
      changeNote: changeNote ?? null,
      expected,
      draftTimestamp: draftTimestamp ?? null,
    }),
  listPublishHistory: (modId: string) => invoke<DescriptionHistoryEntry[]>('list_publish_history', { modId }),
  listReusableBlocks: () => invoke<ReusableBlock[]>('list_reusable_blocks'),
  saveReusableBlock: (id: number | null, slug: string, title: string, content: string) =>
    invoke<ReusableBlock>('save_reusable_block', { id, slug, title, content }),
  deleteReusableBlock: (id: number) => invoke<void>('delete_reusable_block', { id }),
  readMarkdownFile: (filePath: string) => invoke<string>('read_markdown_file', { filePath }),
  saveTextFile: (filePath: string, content: string) =>
    invoke<string>('save_text_file', { filePath, content }),

  // Publish
  listModFiles: (modId: string) => invoke<ModFileWithAggregates[]>('list_mod_files', { modId }),
  probeArchive: (filePath: string) => invoke<ArchiveProbeResult>('probe_archive', { filePath }),
  publishRelease: (request: ReleaseRequest) => invoke<ReleaseResult>('publish_release', { request }),
  listUploadHistory: (limit = 50) => invoke<UploadHistoryEntry[]>('list_upload_history', { limit }),

  // Posts
  openPostsPanel: (modId: string, gameDomain: string, gameScopedId: string, modName: string) =>
    invoke<DashboardMod[]>('open_posts_panel', {
      modId,
      gameDomain,
      gameScopedId,
      modName,
    }),
  markCommentsSeen: (modId: string) => invoke<DashboardMod[]>('mark_comments_seen', { modId }),

  // Settings & Audit
  getSettings: () => invoke<AppSettings>('get_settings'),
  updateSettings: (settings: AppSettings) => invoke<AppSettings>('update_settings', { settings }),
  getRateLimits: () => invoke<RateLimitStatus>('get_rate_limits'),
  getWriteAuditLog: (limit = 100) => invoke<WriteAuditEntry[]>('get_write_audit_log', { limit }),
  checkForUpdates: () => invoke<UpdateCheckResult>('check_for_updates'),

  // AI & MCP
  aiDetectClis: () => invoke<DetectedCli[]>('ai_detect_clis'),
  aiChatSend: (messages: ChatTurn[], draftOnly = false) =>
    invoke<AiChatResponse>('ai_chat_send', { messages, draftOnly }),
  aiSaveApiKey: (apiKey: string) => invoke<void>('ai_save_api_key', { apiKey }),
  aiClearApiKey: () => invoke<void>('ai_clear_api_key'),
  aiHasApiKey: () => invoke<boolean>('ai_has_api_key'),
  mcpGetStatus: () => invoke<McpStatus>('mcp_get_status'),
  mcpSetEnabled: (enabled: boolean, port: number) => invoke<McpStatus>('mcp_set_enabled', { enabled, port }),
  mcpGetToken: () => invoke<string>('mcp_get_token'),
  mcpRegenerateToken: () => invoke<string>('mcp_regenerate_token'),
  listPendingAiActions: (status: string | null = null) =>
    invoke<PendingAiAction[]>('list_pending_ai_actions', { status }),
  approvePendingAiAction: (id: number) => invoke<PendingAiAction>('approve_pending_ai_action', { id }),
  rejectPendingAiAction: (id: number) => invoke<PendingAiAction>('reject_pending_ai_action', { id }),

  records: <T>(kind: string) => invoke<Record<string, T>>('author_records', { kind }),
  saveRecord: (kind: string, item: string, payload: unknown) =>
    invoke<void>('save_author_record', { kind, item, payload }),
  workspaceBackup: (path: string, restore: boolean) => invoke<void>('workspace_backup', { path, restore }),
  activity: () => invoke<Activity[]>('activity_feed'),
  updateActivity: (ids: number[], action: string, until = 0) =>
    invoke<void>('update_activity', { ids, action, until }),
  reportDates: () => invoke<[string, string][]>('report_dates'),
  inspectArchive: (path: string) => invoke<ArchiveItem[]>('inspect_archive', { path }),
  gitLog: (directory: string, limit = 20) => invoke<string[]>('git_log', { directory, limit }),
  checkLink: (link: string) => invoke<string>('check_page_link', { link }),
  fileVersions: (fileId: string) => invoke<FileVersion[]>('list_mod_file_versions', { fileId }),
  changelogs: (modId: string) => invoke<Changelog[]>('list_mod_changelogs', { modId }),
  cancelUpload: () => invoke<void>('cancel_upload'),
  publishChangelog: (modId: string, version: string, content: string, uploadIds: string[]) =>
    invoke<void>('publish_changelog', { modId, version, content, uploadIds }),
  onActivity: (cb: () => void) => listen('activity-changed', cb),

  // Events
  onModsSynced: (cb: (payload: SyncEventPayload) => void): Promise<UnlistenFn> =>
    listen<SyncEventPayload>('mods-synced', (e) => cb(e.payload)),
  onUploadProgress: (cb: (payload: UploadProgressEvent) => void): Promise<UnlistenFn> =>
    listen<UploadProgressEvent>('upload-progress', (e) => cb(e.payload)),
  onMcpActivity: (cb: (payload: McpActivityEvent) => void): Promise<UnlistenFn> =>
    listen<McpActivityEvent>('mcp-activity', (e) => cb(e.payload)),
  onAiActionPending: (cb: (payload: PendingAiAction[]) => void): Promise<UnlistenFn> =>
    listen<PendingAiAction[]>('ai-action-pending', (e) => cb(e.payload)),
};
