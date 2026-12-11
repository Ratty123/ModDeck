<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import { appStore, THEMES } from '../lib/stores/app.svelte';
  import type {
    AppSettings,
    DensityMode,
    ThemeId,
    UpdateCheckResult,
    WriteAuditEntry,
  } from '../lib/types/ipc';

  let form = $state<AppSettings>({ ...appStore.settings });
  let auditLog = $state<WriteAuditEntry[]>([]);
  let updateResult = $state<UpdateCheckResult | null>(null);
  let checkingUpdates = $state(false);
  let saving = $state(false);

  async function loadAll() {
    try {
      const s = await api.getSettings();
      appStore.settings = s;
      form = { ...s };
      auditLog = await api.getWriteAuditLog(100);
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function pickTheme(id: ThemeId) {
    form.theme = id;
    await appStore.setThemeQuick(id);
  }

  async function pickDensity(d: DensityMode) {
    form.density = d;
    await appStore.setDensityQuick(d);
  }

  async function toggleHideNexusHidden(e: Event) {
    const checked = (e.currentTarget as HTMLInputElement).checked;
    form.hide_nexus_hidden_mods = checked;
    await appStore.setHideNexusHiddenMods(checked);
  }

  async function saveSettings() {
    saving = true;
    try {
      const saved = await api.updateSettings(form);
      appStore.settings = saved;
      appStore.applyAppearance(saved.theme, saved.density);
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

  async function handleSignOut() {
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
    void loadAll();
  });
</script>

<section class="page">
  <header class="page-header">
    <div>
      <h1>Settings &amp; Audit Log</h1>
      <p class="page-sub">Appearance themes, density, polling, updater, account session, and write history.</p>
    </div>
  </header>

  <section class="panel">
    <div class="appearance-head">
      <h2 class="panel-title" style="margin: 0;">Themes &amp; UI Density</h2>
      <div class="density-toggle">
        <button
          class="btn btn-xs"
          class:active-pill={form.density === 'compact'}
          onclick={() => pickDensity('compact')}
        >
          Compact
        </button>
        <button
          class="btn btn-xs"
          class:active-pill={form.density === 'standard'}
          onclick={() => pickDensity('standard')}
        >
          Standard
        </button>
      </div>
    </div>

    <div class="theme-grid">
      {#each THEMES as theme}
        <button
          type="button"
          class="theme-card"
          class:selected={form.theme === theme.id}
          onclick={() => pickTheme(theme.id)}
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

  <div class="two-col">
    <section class="panel">
      <h2 class="panel-title">Account &amp; Updates</h2>
      {#if appStore.auth.user}
        <p class="kv"><strong>Author:</strong> {appStore.auth.user.name} (#{appStore.auth.user.user_id})</p>
        <p class="kv">
          <strong>Account:</strong>
          {appStore.auth.user.is_premium ? 'Premium' : 'Standard'}
          {appStore.auth.user.is_supporter ? ' / Supporter' : ''}
        </p>
      {/if}
      <div class="btn-row">
        <button class="btn btn-danger" onclick={handleSignOut}>Sign Out &amp; Delete Key</button>
        <button class="btn" onclick={handleCheckUpdates} disabled={checkingUpdates}>
          {checkingUpdates ? 'Checking...' : 'Check Updates (v0.1.0)'}
        </button>
      </div>
      {#if updateResult}
        <p class="page-sub" style="margin-top: 6px;">{updateResult.message}</p>
      {/if}
    </section>

    <section class="panel">
      <h2 class="panel-title">Polling &amp; System Tray</h2>
      <div class="form-stack">
        <label class="check-row">
          <input type="checkbox" bind:checked={form.polling_enabled} />
          Enable polite background polling for new comments and stats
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
            checked={form.hide_nexus_hidden_mods}
            onchange={toggleHideNexusHidden}
          />
          Hide Nexus-hidden mods (status = hidden) from dropdown lists and default dashboard
        </label>

        <button class="btn btn-primary" onclick={saveSettings} disabled={saving}>
          {saving ? 'Saving...' : 'Save Polling & Tray Settings'}
        </button>
      </div>
    </section>
  </div>

  <section class="panel">
    <div class="panel-head">
      <h2 class="panel-title" style="margin: 0;">Local Write Audit Log</h2>
      <button class="btn btn-xs" onclick={loadAll}>Refresh</button>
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
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }
  .appearance-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;
  }
  .density-toggle {
    display: flex;
    gap: 4px;
  }
  .active-pill {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .theme-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(175px, 1fr));
    gap: 6px;
  }
  .theme-card {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border-radius: var(--r-md);
    border: 1px solid var(--border);
    background: var(--bg-input);
    cursor: pointer;
    text-align: left;
    transition: border-color 110ms ease, background-color 110ms ease;
  }
  .theme-card:hover {
    border-color: var(--border-strong);
  }
  .theme-card.selected {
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
    white-space: nowrap;
  }
  .theme-meta > span {
    color: var(--text-muted);
    text-transform: uppercase;
    font-size: 9.5px;
  }
  .two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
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
    gap: 7px;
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
  @media (max-width: 960px) {
    .two-col {
      grid-template-columns: 1fr;
    }
  }
</style>
