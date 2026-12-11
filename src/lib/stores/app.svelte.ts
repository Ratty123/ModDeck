import { api, parseUiError } from '../api/commands';
import type {
  AppSettings,
  Activity,
  AuthStatus,
  DashboardMod,
  DensityMode,
  PendingAiAction,
  RateLimitStatus,
  ThemeId,
  UiError,
} from '../types/ipc';

export type NavRoute =
  'activity' | 'projects' | 'dashboard' | 'stats' | 'bugs' | 'editor' | 'publish' | 'ai' | 'settings';

export interface ToastMessage {
  id: number;
  kind: 'info' | 'success' | 'warning' | 'error';
  text: string;
}

export interface ThemeMeta {
  id: ThemeId;
  label: string;
  kind: 'dark' | 'light' | 'auto';
  swatches: [string, string, string];
}

export const THEMES: ThemeMeta[] = [
  { id: 'moddeck', label: 'ModDeck', kind: 'dark', swatches: ['#0e0f12', '#191c22', '#d9822b'] },
  { id: 'moddeck-light', label: 'ModDeck Light', kind: 'light', swatches: ['#efede8', '#ffffff', '#b86114'] },
  { id: 'graphite', label: 'Graphite', kind: 'dark', swatches: ['#111215', '#1c1f24', '#4c8bf5'] },
  { id: 'obsidian', label: 'Obsidian', kind: 'dark', swatches: ['#090a0c', '#15181e', '#38bdf8'] },
  { id: 'nordic', label: 'Nordic Slate', kind: 'dark', swatches: ['#1a2028', '#252e3a', '#7ca6cc'] },
  { id: 'daylight', label: 'Daylight', kind: 'light', swatches: ['#eef0f4', '#ffffff', '#2563eb'] },
  { id: 'paper', label: 'Warm Paper', kind: 'light', swatches: ['#f1eee8', '#fbfaf7', '#b45309'] },
  { id: 'system', label: 'System', kind: 'auto', swatches: ['#14161a', '#efede8', '#d9822b'] },
];

class AppStore {
  auth = $state<AuthStatus>({ signed_in: false, user: null });
  authChecked = $state(false);
  route = $state<NavRoute>('dashboard');
  mods = $state<DashboardMod[]>([]);
  pendingActions = $state<PendingAiAction[]>([]);
  selectedModId = $state<string | null>(null);
  bugTarget = $state<string | null>(null);
  statsTarget = $state<string | null>(null);
  activity = $state<Activity[]>([]);
  clock = $state(Date.now());
  get unreadActivities() {
    return this.activity.filter((e) => !e.seen && !e.dismissed && e.snoozed_until <= this.clock);
  }
  async refreshActivity() {
    if (!this.auth.signed_in) return;
    try {
      this.activity = await api.activity();
      this.clock = Date.now();
    } catch (e) {
      this.setError(e);
    }
  }
  bugFilterModId = $state<string | null>(null);
  syncing = $state(false);
  lastSyncedAt = $state<string | null>(null);
  rateLimits = $state<RateLimitStatus>({
    hourly_limit: null,
    hourly_remaining: null,
    hourly_reset: null,
    daily_limit: null,
    daily_remaining: null,
    daily_reset: null,
    last_updated_at: null,
  });
  settings = $state<AppSettings>({
    theme: 'moddeck',
    density: 'compact',
    font_size: null,
    polling_enabled: true,
    polling_interval_minutes: 15,
    desktop_notifications: true,
    minimize_to_tray: true,
    mcp_http_enabled: false,
    mcp_http_port: 47821,
    ai_provider: 'ollama',
    ai_base_url: 'http://localhost:11434/v1',
    ai_model: 'qwen2.5:14b',
    ai_cli_path: '',
    hide_nexus_hidden_mods: false,
  });
  private savedSettings = this.settings;
  private pendingSettings: Partial<AppSettings>[] = [];
  private settingsQueue = Promise.resolve();
  lastError = $state<UiError | null>(null);
  toasts = $state<ToastMessage[]>([]);
  private nextToastId = 1;

  get activeMods(): DashboardMod[] {
    if (this.settings.hide_nexus_hidden_mods) {
      return this.mods.filter((m) => m.status !== 'hidden');
    }
    return this.mods;
  }

  get selectedMod(): DashboardMod | undefined {
    return this.mods.find((m) => m.id === this.selectedModId) ?? this.activeMods[0];
  }

  // A dashboard shortcut can target a mod revealed by Show hidden. Keep just
  // that selection in the picker without changing bulk operations or filters.
  modsForPicker(selectedId: string): DashboardMod[] {
    if (!this.settings.hide_nexus_hidden_mods) return this.mods;
    return this.mods.filter((m) => m.status !== 'hidden' || m.id === selectedId);
  }

  get totalNewComments(): number {
    return this.activeMods.reduce((acc, m) => acc + m.new_comment_count, 0);
  }

  get totalOpenBugs(): number {
    return this.activeMods.reduce((acc, m) => acc + m.open_bug_count, 0);
  }

  get pendingApprovalCount(): number {
    return this.pendingActions.filter((a) => a.status === 'pending').length;
  }

  pushToast(kind: ToastMessage['kind'], text: string) {
    const id = this.nextToastId++;
    this.toasts = [...this.toasts, { id, kind, text }];
    setTimeout(() => {
      this.toasts = this.toasts.filter((t) => t.id !== id);
    }, 4500);
  }

  dismissToast(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  setError(err: unknown) {
    this.lastError = parseUiError(err);
  }

  clearError() {
    this.lastError = null;
  }

  private applyAppearance() {
    const { theme, density, font_size } = this.settings;
    const root = document.documentElement;
    if (theme === 'system') {
      const prefersLight = window.matchMedia('(prefers-color-scheme: light)').matches;
      root.dataset.theme = prefersLight ? 'moddeck-light' : 'moddeck';
    } else {
      root.dataset.theme = theme;
    }
    root.dataset.density = density;
    if (font_size == null) root.style.removeProperty('--user-font-size');
    else root.style.setProperty('--user-font-size', `${font_size}px`);
  }

  // The backend writes the whole settings object. Preview edits immediately,
  // but send each change against the last successful save in order.
  updateSettings(changes: Partial<AppSettings>) {
    if (!this.pendingSettings.length) this.savedSettings = this.settings;
    this.pendingSettings.push(changes);
    this.settings = { ...this.settings, ...changes };
    this.applyAppearance();
    const write = this.settingsQueue.then(async () => {
      try {
        this.savedSettings = await api.updateSettings({ ...this.savedSettings, ...changes });
      } finally {
        this.pendingSettings.shift();
        this.settings = Object.assign({}, this.savedSettings, ...this.pendingSettings);
        this.applyAppearance();
      }
    });
    // Let callers handle errors without blocking subsequent edits.
    this.settingsQueue = write.catch(() => {});
    return write;
  }

  flushSettings() {
    return this.settingsQueue;
  }

  private async quickSettings(changes: Partial<AppSettings>) {
    try {
      await this.updateSettings(changes);
    } catch (e) {
      this.setError(e);
    }
  }

  setThemeQuick(theme: ThemeId) {
    return this.quickSettings({ theme });
  }

  setDensityQuick(density: DensityMode) {
    return this.quickSettings({ density });
  }

  setFontSizeQuick(size: number | null) {
    return this.quickSettings({ font_size: size });
  }

  async setHideNexusHiddenMods(hide: boolean) {
    await this.quickSettings({ hide_nexus_hidden_mods: hide });
    if (this.selectedModId && !this.activeMods.some((m) => m.id === this.selectedModId)) {
      this.selectedModId = this.activeMods[0]?.id ?? null;
    }
  }

  async refreshPendingActions() {
    try {
      this.pendingActions = await api.listPendingAiActions(null);
    } catch {
      // Non-fatal
    }
  }

  async bootstrap() {
    try {
      const s = await api.getSettings();
      this.settings = { ...s, font_size: s.font_size ?? null };
    } catch {
      // Keep local defaults when settings cannot be loaded.
    }
    this.applyAppearance();

    try {
      const status = await api.tryRestoreSession();
      this.auth = status;
      if (status.signed_in) {
        const cached = await api.getDashboardMods();
        this.mods = cached;
        this.selectedModId = this.selectedMod?.id ?? null;
        await Promise.all([this.refreshRateLimits(), this.refreshPendingActions()]);
      }
    } catch (e) {
      this.setError(e);
    } finally {
      this.authChecked = true;
    }
  }

  async syncNow() {
    if (this.syncing) return;
    this.syncing = true;
    this.clearError();
    try {
      const res = await api.syncMods();
      this.mods = res.mods;
      this.lastSyncedAt = new Date().toLocaleTimeString();
      this.selectedModId = this.selectedMod?.id ?? null;
      await this.refreshRateLimits();
      if (res.new_comment_alerts.length > 0) {
        const count = res.new_comment_alerts.reduce((a, b) => a + b.new_comments, 0);
        this.pushToast('info', `${count} new comment(s) detected on Nexus.`);
      }
    } catch (e) {
      this.setError(e);
    } finally {
      this.syncing = false;
    }
  }

  async refreshRateLimits() {
    try {
      this.rateLimits = await api.getRateLimits();
    } catch {
      // Non-fatal
    }
  }

  openBugsForMod(modId: string, bugId: string | null = null) {
    this.selectedModId = modId;
    this.bugTarget = bugId;
    this.bugFilterModId = modId;
    this.route = 'bugs';
  }

  openEditorForMod(modId: string) {
    this.selectedModId = modId;
    this.route = 'editor';
  }

  openPublishForMod(modId: string) {
    this.selectedModId = modId;
    this.route = 'publish';
  }

  openStatsForMod(modId: string) {
    this.selectedModId = modId;
    this.statsTarget = modId;
    this.route = 'stats';
  }
}

export const appStore = new AppStore();
