<script lang="ts">
  import { appStore, THEMES, type NavRoute } from '../stores/app.svelte';
  import type { ThemeId } from '../types/ipc';
  import NavIcon, { type NavIconName } from './NavIcon.svelte';
  import RateLimitBadge from './RateLimitBadge.svelte';

  interface NavGroup {
    heading: string;
    items: { id: NavRoute & NavIconName; label: string }[];
  }

  const navGroups: NavGroup[] = [
    {
      heading: 'Workspace',
      items: [
        { id: 'dashboard', label: 'Dashboard' },
        { id: 'activity', label: 'Activity Center' },
        { id: 'stats', label: 'Stats & Analytics' },
        { id: 'bugs', label: 'Bug Inbox' },
      ],
    },
    {
      heading: 'Authoring',
      items: [
        { id: 'projects', label: 'Projects & Tasks' },
        { id: 'editor', label: 'Description Editor' },
        { id: 'publish', label: 'Release Manager' },
      ],
    },
    {
      heading: 'System',
      items: [
        { id: 'ai', label: 'AI & MCP' },
        { id: 'settings', label: 'Settings & Audit' },
      ],
    },
  ];

  let authorName = $derived(appStore.auth.user?.name ?? 'Author');
  let authorInitial = $derived(authorName.trim().charAt(0).toUpperCase() || 'A');
  let authorMeta = $derived.by(() => {
    const modCount = `${appStore.activeMods.length} mods`;
    if (appStore.auth.user?.is_premium) return `Premium · ${modCount}`;
    return modCount;
  });
</script>

<aside class="sidebar">
  <div class="account-head">
    <div class="avatar" aria-hidden="true">{authorInitial}</div>
    <div class="account-meta">
      <div class="account-name" title={authorName}>{authorName}</div>
      <div class="account-sub tnum">{authorMeta}</div>
    </div>
  </div>

  <nav class="nav-sections" aria-label="Primary navigation">
    {#each navGroups as group}
      <div class="nav-group">
        <div class="nav-heading">{group.heading}</div>
        <div class="nav-list">
          {#each group.items as item}
            <button
              class="nav-item"
              class:active={appStore.route === item.id}
              aria-current={appStore.route === item.id ? 'page' : undefined}
              onclick={() => (appStore.route = item.id)}
            >
              <span class="nav-left">
                <span class="nav-icon-wrap">
                  <NavIcon name={item.id} size={16} />
                </span>
                <span class="nav-label">{item.label}</span>
              </span>
              {#if item.id === 'dashboard' && appStore.totalNewComments > 0}
                <span class="badge badge-info tnum">+{appStore.totalNewComments}</span>
              {:else if item.id === 'activity' && appStore.unreadActivities.length}
                <span class="badge badge-info tnum">{appStore.unreadActivities.length}</span>
              {:else if item.id === 'bugs' && appStore.totalOpenBugs > 0}
                <span class="badge badge-warn tnum">{appStore.totalOpenBugs}</span>
              {:else if item.id === 'ai' && appStore.pendingApprovalCount > 0}
                <span class="badge badge-accent tnum">{appStore.pendingApprovalCount}</span>
              {/if}
            </button>
          {/each}
        </div>
      </div>
    {/each}
  </nav>

  <div class="sidebar-footer">
    <div class="theme-row">
      <label for="sidebar-theme">Theme</label>
      <span class="theme-pip" aria-hidden="true"></span>
      <select
        id="sidebar-theme"
        class="select theme-select"
        value={appStore.settings.theme}
        onchange={(e) => appStore.setThemeQuick((e.currentTarget as HTMLSelectElement).value as ThemeId)}
      >
        {#each THEMES as t}
          <option value={t.id}>{t.label}</option>
        {/each}
      </select>
    </div>

    <button class="btn btn-primary sync-btn" onclick={() => appStore.syncNow()} disabled={appStore.syncing}>
      <NavIcon name="sync" size={13} spin={appStore.syncing} />
      <span>{appStore.syncing ? 'Syncing...' : 'Sync Nexus'}</span>
    </button>
    {#if appStore.lastSyncedAt}
      <div class="sync-time tnum">Synced {appStore.lastSyncedAt}</div>
    {/if}
    <RateLimitBadge />
  </div>
</aside>

<style>
  .sidebar {
    width: clamp(max(194px, 10rem + 60px), 16vw, max(224px, 10rem + 74px));
    flex-shrink: 0;
    overflow-y: auto;
    background: var(--bg-elevated);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: 16px 12px;
    gap: 18px;
  }
  .account-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 6px 14px;
    border-bottom: 1px solid var(--border);
  }
  .avatar {
    width: 32px;
    height: 32px;
    border-radius: var(--r-sm);
    background: var(--bg-card);
    border: 1px solid var(--border-strong);
    color: var(--text);
    font-size: var(--font-size-h2);
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .account-meta {
    min-width: 0;
    flex: 1;
  }
  .account-name {
    font-size: var(--font-size);
    font-weight: 600;
    color: var(--text);
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .account-sub {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    line-height: 1.2;
    margin-top: 1px;
  }
  .nav-sections {
    display: flex;
    flex-direction: column;
    gap: 18px;
    flex: 1 0 auto;
  }
  .nav-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nav-heading {
    padding: 0 8px 4px;
    font-size: var(--font-size-xs);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }
  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nav-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    min-height: calc(var(--ctrl-h) + 4px);
    padding: 0 7px;
    border-radius: var(--r-sm);
    border: 1px solid transparent;
    border-left: 2px solid transparent;
    background: transparent;
    cursor: pointer;
    text-align: left;
    font-size: var(--font-size);
    font-weight: 500;
    color: var(--text-muted);
    transition:
      background-color 110ms ease,
      color 110ms ease,
      border-color 110ms ease;
  }
  .nav-left {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  .nav-icon-wrap {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    transition: color 110ms ease;
  }
  .nav-label {
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .nav-item:hover {
    background: var(--bg-hover);
    color: var(--text);
  }
  .nav-item:hover .nav-icon-wrap {
    color: var(--text-muted);
  }
  .nav-item.active {
    background: var(--accent-soft);
    border-color: var(--accent-border);
    border-left-color: var(--accent);
    color: var(--text);
    font-weight: 600;
  }
  .nav-item.active .nav-icon-wrap {
    color: var(--accent);
  }
  .badge {
    font-size: var(--font-size-xs);
    padding: 1px 5px;
    border-radius: var(--r-sm);
    font-weight: 600;
    font-family: var(--font-mono);
    flex-shrink: 0;
  }
  .badge-info {
    background: var(--info-soft);
    color: var(--info);
  }
  .badge-warn {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .badge-accent {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .sidebar-footer {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }
  .theme-row {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .theme-pip {
    width: 7px;
    height: 7px;
    border-radius: 1px;
    background: var(--accent);
    flex-shrink: 0;
  }
  .theme-select {
    flex: 1;
    min-width: 0;
    font-size: var(--font-size-xs);
  }
  .sync-btn {
    width: 100%;
  }
  .sync-time {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    text-align: center;
  }
  @media (max-height: 750px) {
    .sidebar {
      padding: 9px;
      gap: 10px;
    }
    .account-head {
      padding-bottom: 8px;
    }
    .nav-sections {
      gap: 8px;
    }
    .nav-item {
      min-height: max(28px, 1rem + 10px);
    }
  }
</style>
