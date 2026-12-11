<script lang="ts">
  import { open, save, confirm } from '@tauri-apps/plugin-dialog';
  import { flushRecords } from '../lib/stores/workspace.svelte';
  import { releases } from '../lib/stores/releases.svelte';
  import { onMount } from 'svelte';
  import { version } from '../../package.json';
  import { api } from '../lib/api/commands';
  import { dashboardKeys } from '../lib/dashboard';
  import { appStore, THEMES } from '../lib/stores/app.svelte';
  import type { UpdateCheckResult, WriteAuditEntry } from '../lib/types/ipc';

  let form = $state({
    polling_enabled: appStore.settings.polling_enabled,
    polling_interval_minutes: appStore.settings.polling_interval_minutes,
    desktop_notifications: appStore.settings.desktop_notifications,
    minimize_to_tray: appStore.settings.minimize_to_tray,
  });
  const fontSizes = [11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
  let defaultFontSize = $derived(appStore.settings.density === 'compact' ? 13 : 14);
  let auditLog = $state<WriteAuditEntry[]>([]);
  let updateResult = $state<UpdateCheckResult | null>(null);
  let checkingUpdates = $state(false);
  let saving = $state(false);
  let audit = $state(false);
  async function refreshLog() {
    try {
      auditLog = await api.getWriteAuditLog(100);
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function saveSettings() {
    saving = true;
    try {
      await appStore.updateSettings({ ...form });
      appStore.pushToast('success', 'Settings saved.');
    } catch (e) {
      appStore.setError(e);
    } finally {
      saving = false;
    }
  }

  async function handleCheckUpdates() {
    checkingUpdates = true;
    try {
      updateResult = await api.checkForUpdates();
    } catch (e) {
      appStore.setError(e);
    } finally {
      checkingUpdates = false;
    }
  }

  let backupBusy = $state(false);
  async function backup(restore: boolean) {
    backupBusy = true;
    try {
      const filters = [{ name: 'ModDeck backup', extensions: ['json'] }];
      const path = restore
        ? await open({ filters })
        : await save({ filters, defaultPath: 'moddeck-' + new Date().toISOString().slice(0, 10) + '.json' });
      if (typeof path !== 'string') return;
      if (
        restore &&
        !(await confirm(
          'Replace local drafts, personal records, history and preferences with this backup? A safety copy will be saved in the ModDeck data folder. ModDeck will reload. Only restore trusted backups.',
          { title: 'Restore ModDeck', kind: 'warning' },
        ))
      )
        return;
      await Promise.all([flushRecords(), appStore.flushSettings()]);
      // Include the latest dashboard choices in exports and pre-restore safety copies.
      for (const [item, key] of Object.entries(dashboardKeys)) {
        await api.saveRecord('preferences', item, localStorage.getItem(key));
      }
      await api.workspaceBackup(path, restore);
      if (restore) {
        const prefs = await api.records<string>('preferences');
        for (const [item, key] of Object.entries(dashboardKeys)) {
          const value = prefs[item];
          if (typeof value === 'string') localStorage.setItem(key, value);
          else localStorage.removeItem(key);
        }
        location.reload();
      } else appStore.pushToast('success', 'Workspace backup saved.');
    } catch (e) {
      appStore.setError(e);
    } finally {
      backupBusy = false;
    }
  }
  async function handleSignOut() {
    if (releases.running || backupBusy) {
      appStore.pushToast('warning', 'Wait for the current operation before signing out.');
      return;
    }
    await Promise.all([flushRecords(), appStore.flushSettings()]);
    releases.clear();
    try {
      await api.signOut();
      appStore.auth = { signed_in: false, user: null };
      appStore.mods = [];
      appStore.pushToast('info', 'Signed out and removed API key from OS keychain.');
    } catch (e) {
      appStore.setError(e);
    }
  }

  onMount(() => {
    void refreshLog();
  });
</script>

<section class="page">
  <header class="page-heading">
    <h1>Settings &amp; Audit</h1>
  </header>
  <nav class="section-tabs" aria-label="Settings views">
    <button aria-pressed={!audit} onclick={() => (audit = false)}>Preferences</button>
    <button aria-pressed={audit} onclick={() => (audit = true)}>Write audit log</button>
  </nav>

  {#if !audit}
    <section class="panel">
      <div class="appearance-head">
        <h2 class="panel-title">Appearance</h2>
        <div class="flow">
          <span class="dim">Density</span>
          <button
            class="btn btn-xs"
            aria-pressed={appStore.settings.density === 'compact'}
            onclick={() => appStore.setDensityQuick('compact')}
          >
            Compact
          </button>
          <button
            class="btn btn-xs"
            aria-pressed={appStore.settings.density === 'standard'}
            onclick={() => appStore.setDensityQuick('standard')}
          >
            Standard
          </button>
        </div>
        <div class="flow">
          <label class="dim" for="font-size">Font size</label>
          <select
            id="font-size"
            class="select tnum"
            value={appStore.settings.font_size ?? ''}
            onchange={(e) =>
              appStore.setFontSizeQuick(e.currentTarget.value ? Number(e.currentTarget.value) : null)}
          >
            <option value="">Default ({defaultFontSize} px)</option>
            {#each fontSizes as size}
              <option value={size}>{size} px</option>
            {/each}
          </select>
        </div>
      </div>

      <div class="theme-grid">
        {#each THEMES as theme}
          <button
            type="button"
            class="theme-card"
            aria-pressed={appStore.settings.theme === theme.id}
            onclick={() => appStore.setThemeQuick(theme.id)}
          >
            <div class="swatch-preview" style="background: {theme.swatches[0]};">
              <span class="swatch-card" style="background: {theme.swatches[1]};"></span>
              <span class="swatch-accent" style="background: {theme.swatches[2]};"></span>
            </div>
            <div class="theme-meta">
              <strong>{theme.label}</strong>
              <span>{theme.kind}</span>
            </div>
          </button>
        {/each}
      </div>
    </section>

    <div class="preferences">
      <div class="stack">
        <section class="panel">
          <h2 class="panel-title">Account &amp; Updates</h2>
          {#if appStore.auth.user}
            <p class="kv">
              <strong>Author:</strong>
              {appStore.auth.user.name} (#{appStore.auth.user.user_id})
            </p>
            <p class="kv">
              <strong>Account:</strong>
              {appStore.auth.user.is_premium ? 'Premium' : 'Standard'}
              {appStore.auth.user.is_supporter ? ' / Supporter' : ''}
            </p>
          {/if}
          <div class="btn-row">
            <button class="btn btn-danger" onclick={handleSignOut}>Sign Out &amp; Delete Key</button>
            <button class="btn" onclick={handleCheckUpdates} disabled={checkingUpdates}>
              {checkingUpdates ? 'Checking...' : `Check Updates (v${version})`}
            </button>
          </div>
          {#if updateResult}
            <p class="page-sub" style="margin-top: 6px;">{updateResult.message}</p>
          {/if}
        </section>

        <div class="panel stack backup">
          <h2 class="panel-title">Backup & restore</h2>
          <p class="dim">
            Export your local work, history and preferences as plain JSON. Keep this file private. Archives,
            credentials, AI settings and approvals stay on this device. Re-enable README sync after restoring.
          </p>
          <div class="flow">
            <button class="btn" disabled={backupBusy || releases.running} onclick={() => backup(false)}
              >Export workspace</button
            >
            <button class="btn" disabled={backupBusy || releases.running} onclick={() => backup(true)}
              >Restore backup</button
            >
          </div>
        </div>
      </div>
      <section class="panel">
        <h2 class="panel-title">Polling &amp; System Tray</h2>
        <div class="form-stack">
          <label class="check-row">
            <input type="checkbox" bind:checked={form.polling_enabled} />
            Check for new comments and stats in the background
          </label>

          <label>
            Polling Interval
            <select class="select" bind:value={form.polling_interval_minutes}>
              <option value={10}>Every 10 minutes</option>
              <option value={15}>Every 15 minutes</option>
              <option value={30}>Every 30 minutes</option>
              <option value={60}>Every 60 minutes</option>
            </select>
          </label>

          <label class="check-row">
            <input type="checkbox" bind:checked={form.desktop_notifications} />
            Desktop notifications when comment counts increase
          </label>

          <label class="check-row">
            <input type="checkbox" bind:checked={form.minimize_to_tray} />
            Minimize to system tray when closing the main window
          </label>

          <label class="check-row">
            <input
              type="checkbox"
              checked={appStore.settings.hide_nexus_hidden_mods}
              onchange={(e) => appStore.setHideNexusHiddenMods(e.currentTarget.checked)}
            />
            Hide mods marked hidden on Nexus from mod lists and the dashboard
          </label>

          <button class="btn btn-primary" onclick={saveSettings} disabled={saving}>
            {saving ? 'Saving...' : 'Save Polling & Tray Settings'}
          </button>
        </div>
      </section>
    </div>
  {:else}
    <section class="panel log">
      <div class="panel-head">
        <h2 class="panel-title" style="margin: 0;">Local Write Audit Log</h2>
        <button class="btn btn-xs" onclick={refreshLog}>Refresh</button>
      </div>
      {#if auditLog.length === 0}
        <p class="page-sub">No Nexus write requests have been sent yet.</p>
      {:else}
        <table class="data-table tnum">
          <thead>
            <tr>
              <th>Time</th>
              <th>Method</th>
              <th>Endpoint</th>
              <th>Mod ID</th>
              <th>Summary</th>
              <th>Result</th>
            </tr>
          </thead>
          <tbody>
            {#each auditLog as row (row.id)}
              <tr>
                <td>{new Date(row.created_at).toLocaleString()}</td>
                <td><code>{row.method}</code></td>
                <td><code>{row.endpoint}</code></td>
                <td>{row.mod_id ?? '-'}</td>
                <td>{row.summary}</td>
                <td class:ok-text={row.success} class:err-text={!row.success}>
                  {row.result_message}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
  {/if}
</section>

<style>
  .page {
    overflow-wrap: anywhere;
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }
  .appearance-head {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 20px;
    align-items: center;
    margin-bottom: 12px;
  }
  .appearance-head h2 {
    margin: 0 auto 0 0;
  }
  .appearance-head button[aria-pressed='true'] {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .theme-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }
  .theme-card {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 10px;
    border-radius: var(--r-md);
    border: 1px solid var(--border);
    background: var(--bg-input);
    cursor: pointer;
    text-align: left;
    transition:
      border-color 110ms ease,
      background-color 110ms ease;
  }
  .theme-card:hover {
    border-color: var(--border-strong);
  }
  .theme-card[aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .swatch-preview {
    width: 34px;
    height: 24px;
    border: 1px solid var(--border-strong);
    border-radius: var(--r-sm);
    padding: 3px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    flex-shrink: 0;
  }
  .swatch-card {
    display: block;
    height: 9px;
    border-radius: 1px;
  }
  .swatch-accent {
    display: block;
    height: 4px;
    width: 70%;
    border-radius: 1px;
  }
  .theme-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    font-size: var(--font-size-xs);
  }
  .theme-meta strong {
    font-size: var(--font-size-sm);
    line-height: 1.25;
  }
  .theme-meta > span {
    color: var(--text-muted);
    text-transform: uppercase;
    font-size: var(--font-size-xs);
  }
  .preferences {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
    gap: var(--gap);
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
  }
  .kv {
    margin: 0 0 4px;
    font-size: var(--font-size-sm);
  }
  .btn-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .form-stack {
    display: flex;
    flex-direction: column;
    gap: 13px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: var(--font-size-sm);
  }
  label.check-row {
    flex-direction: row;
    align-items: center;
    gap: 6px;
  }
  .ok-text {
    color: var(--success);
  }
  .err-text {
    color: var(--danger);
  }
  .preferences > .stack {
    gap: var(--gap);
  }
  .backup > :is(h2, p) {
    margin: 0;
  }
  .form-stack > button {
    align-self: flex-start;
  }
  .form-stack .select {
    max-width: 200px;
  }
  .log {
    overflow-x: auto;
  }
  .log td {
    padding-block: 9px;
  }
  @container workspace (min-width: 1410px) and (min-width: 100em) {
    .theme-grid {
      grid-template-columns: repeat(8, minmax(0, 1fr));
    }
    .preferences {
      grid-template-columns: 1fr 1fr 1.15fr;
    }
    .preferences > .stack {
      display: contents;
    }
  }
  @container workspace (max-width: 820px) {
    .theme-card {
      padding: 7px;
      gap: 6px;
    }
    .swatch-preview {
      width: 27px;
    }
  }
  @container workspace (max-width: 655px) or (max-width: 48em) {
    .preferences {
      grid-template-columns: 1fr;
    }
    .theme-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
