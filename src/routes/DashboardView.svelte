<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import ModCard from '../lib/components/ModCard.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type { DashboardMod } from '../lib/types/ipc';

  type DashboardColumnId =
    | 'game'
    | 'status'
    | 'downloads'
    | 'unique'
    | 'endorsements'
    | 'comments'
    | 'bugs'
    | 'files'
    | 'actions';

  const DASHBOARD_COLUMNS: {
    id: DashboardColumnId;
    label: string;
    defaultVisible: boolean;
  }[] = [
    { id: 'game', label: 'Game', defaultVisible: true },
    { id: 'status', label: 'Status', defaultVisible: true },
    { id: 'downloads', label: 'Downloads', defaultVisible: true },
    { id: 'unique', label: 'Unique', defaultVisible: true },
    { id: 'endorsements', label: 'Endorse', defaultVisible: true },
    { id: 'comments', label: 'Comments', defaultVisible: true },
    { id: 'bugs', label: 'Bugs', defaultVisible: true },
    { id: 'files', label: 'Files', defaultVisible: false },
    { id: 'actions', label: 'Actions', defaultVisible: true },
  ];

  const COLUMNS_STORAGE_KEY = 'moddeck.dashboard.columns.v1';

  function defaultColumnVisibility(): Record<DashboardColumnId, boolean> {
    return Object.fromEntries(
      DASHBOARD_COLUMNS.map((col) => [col.id, col.defaultVisible]),
    ) as Record<DashboardColumnId, boolean>;
  }

  function loadColumnVisibility(): Record<DashboardColumnId, boolean> {
    const base = defaultColumnVisibility();
    try {
      const raw = localStorage.getItem(COLUMNS_STORAGE_KEY);
      if (!raw) return base;
      const parsed = JSON.parse(raw) as Record<string, unknown>;
      for (const col of DASHBOARD_COLUMNS) {
        if (typeof parsed[col.id] === 'boolean') {
          base[col.id] = parsed[col.id] as boolean;
        }
      }
    } catch {
      // Ignore malformed storage and fall back to defaults.
    }
    return base;
  }

  function saveColumnVisibility(map: Record<DashboardColumnId, boolean>) {
    try {
      localStorage.setItem(COLUMNS_STORAGE_KEY, JSON.stringify(map));
    } catch {
      // Non-fatal if storage is unavailable.
    }
  }

  let search = $state('');
  let gameFilter = $state('all');
  let groupByGame = $state(false);
  let showHidden = $state(false);
  let viewMode = $state<'table' | 'cards'>('table');
  let visibleColumns = $state<Record<DashboardColumnId, boolean>>(loadColumnVisibility());
  let columnsMenuOpen = $state(false);
  let columnsMenuEl = $state<HTMLDivElement | null>(null);

  let visibleCount = $derived(DASHBOARD_COLUMNS.filter((c) => visibleColumns[c.id]).length);
  let isColumnsCustomized = $derived(
    DASHBOARD_COLUMNS.some((c) => visibleColumns[c.id] !== c.defaultVisible),
  );

  function toggleColumn(id: DashboardColumnId) {
    visibleColumns = { ...visibleColumns, [id]: !visibleColumns[id] };
    saveColumnVisibility(visibleColumns);
  }

  function showAllColumns() {
    const next = Object.fromEntries(DASHBOARD_COLUMNS.map((c) => [c.id, true])) as Record<
      DashboardColumnId,
      boolean
    >;
    visibleColumns = next;
    saveColumnVisibility(next);
  }

  function resetColumns() {
    const next = defaultColumnVisibility();
    visibleColumns = next;
    saveColumnVisibility(next);
  }

  onMount(() => {
    const onPointerDown = (e: PointerEvent) => {
      if (!columnsMenuOpen || !columnsMenuEl) return;
      if (!columnsMenuEl.contains(e.target as Node)) {
        columnsMenuOpen = false;
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (columnsMenuOpen && e.key === 'Escape') {
        columnsMenuOpen = false;
      }
    };
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  });

  let baseMods = $derived(showHidden ? appStore.mods : appStore.activeMods);

  let games = $derived.by(() => {
    const map = new Map<string, string>();
    for (const m of baseMods) {
      map.set(m.game_domain, m.game_name);
    }
    return Array.from(map.entries()).map(([domain, name]) => ({ domain, name }));
  });

  let filteredMods = $derived.by(() => {
    const q = search.trim().toLowerCase();
    return appStore.mods.filter((m) => {
      if (!showHidden && (m.hidden || (appStore.settings.hide_nexus_hidden_mods && m.status === 'hidden'))) {
        return false;
      }
      if (gameFilter !== 'all' && m.game_domain !== gameFilter) return false;
      if (q) {
        const hay = `${m.name} ${m.game_name} ${m.game_scoped_id}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  });

  let groupedMods = $derived.by(() => {
    if (!groupByGame) {
      return [{ groupTitle: 'All Mods', items: filteredMods }];
    }
    const groups = new Map<string, DashboardMod[]>();
    for (const m of filteredMods) {
      const list = groups.get(m.game_name) ?? [];
      list.push(m);
      groups.set(m.game_name, list);
    }
    return Array.from(groups.entries()).map(([groupTitle, items]) => ({ groupTitle, items }));
  });

  let totals = $derived.by(() => {
    return baseMods.reduce(
      (acc, m) => {
        acc.downloads += m.downloads;
        acc.unique += m.unique_downloads;
        acc.endorsements += m.endorsements;
        acc.bugs += m.open_bug_count;
        acc.newComments += m.new_comment_count;
        return acc;
      },
      { downloads: 0, unique: 0, endorsements: 0, bugs: 0, newComments: 0 },
    );
  });

  async function togglePin(mod: DashboardMod) {
    try {
      appStore.mods = await api.updateModPref(mod.id, { pinned: !mod.pinned });
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function toggleHide(mod: DashboardMod) {
    try {
      appStore.mods = await api.updateModPref(mod.id, { hidden: !mod.hidden });
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function moveOrder(mod: DashboardMod, delta: number) {
    try {
      appStore.mods = await api.updateModPref(mod.id, { sortOrder: mod.sort_order + delta });
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function openPosts(mod: DashboardMod) {
    try {
      appStore.mods = await api.openPostsPanel(
        mod.id,
        mod.game_domain,
        mod.game_scoped_id,
        mod.name,
      );
      appStore.pushToast('info', `Opened Posts for ${mod.name}.`);
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function markSeen(mod: DashboardMod) {
    try {
      appStore.mods = await api.markCommentsSeen(mod.id);
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function openWeb(mod: DashboardMod, section: 'page' | 'edit') {
    try {
      await api.openModPage(mod.game_domain, mod.game_scoped_id, section);
    } catch (e) {
      appStore.setError(e);
    }
  }

  function statusTagClass(status: string): string {
    if (status === 'published') return 'tag-ok';
    if (status === 'hidden' || status === 'not_published') return 'tag-muted';
    return 'tag-warn';
  }
</script>

<section class="page">
  <header class="page-header">
    <div>
      <h1>Author Dashboard</h1>
      <p class="page-sub">Owned and team mods across Nexus Mods (including hidden mods).</p>
    </div>
    <div class="head-actions">
      <div class="seg-group">
        <button class="btn btn-xs" class:seg-active={viewMode === 'table'} onclick={() => (viewMode = 'table')}>
          Table
        </button>
        <button class="btn btn-xs" class:seg-active={viewMode === 'cards'} onclick={() => (viewMode = 'cards')}>
          Cards
        </button>
      </div>
      <button class="btn btn-primary" onclick={() => appStore.syncNow()} disabled={appStore.syncing}>
        {appStore.syncing ? 'Syncing...' : 'Refresh from Nexus'}
      </button>
    </div>
  </header>

  <div class="kpi-ribbon tnum">
    <div class="kpi-cell"><span>Mods</span><strong>{baseMods.length}</strong></div>
    <div class="kpi-cell"><span>Downloads</span><strong>{totals.downloads.toLocaleString()}</strong></div>
    <div class="kpi-cell"><span>Unique</span><strong>{totals.unique.toLocaleString()}</strong></div>
    <div class="kpi-cell"><span>Endorsements</span><strong>{totals.endorsements.toLocaleString()}</strong></div>
    <div class="kpi-cell"><span>Open Bugs</span><strong class:warn-text={totals.bugs > 0}>{totals.bugs}</strong></div>
    <div class="kpi-cell"><span>New Comments</span><strong class:info-text={totals.newComments > 0}>{totals.newComments}</strong></div>
  </div>

  <div class="toolbar">
    <input
      type="search"
      bind:value={search}
      placeholder="Filter mod name, game, or ID..."
      class="input search-input"
    />
    <select class="select" bind:value={gameFilter}>
      <option value="all">All games ({games.length})</option>
      {#each games as g}
        <option value={g.domain}>{g.name}</option>
      {/each}
    </select>
    <label class="toggle">
      <input type="checkbox" bind:checked={groupByGame} />
      Group by game
    </label>
    <label class="toggle">
      <input type="checkbox" bind:checked={showHidden} />
      Show hidden
    </label>
    <div class="cols-picker" bind:this={columnsMenuEl}>
      <button
        type="button"
        class="btn btn-xs cols-trigger"
        class:cols-active={columnsMenuOpen || isColumnsCustomized}
        aria-expanded={columnsMenuOpen}
        aria-haspopup="true"
        onclick={() => (columnsMenuOpen = !columnsMenuOpen)}
      >
        Columns <span class="mono">{visibleCount}/{DASHBOARD_COLUMNS.length}</span>
      </button>
      {#if columnsMenuOpen}
        <div class="cols-popover panel" role="dialog" aria-label="Visible dashboard columns">
          <div class="cols-list">
            {#each DASHBOARD_COLUMNS as col}
              <label class="col-opt">
                <input
                  type="checkbox"
                  checked={visibleColumns[col.id]}
                  onchange={() => toggleColumn(col.id)}
                />
                <span>{col.label}</span>
              </label>
            {/each}
          </div>
          <div class="cols-foot">
            <button type="button" class="btn btn-xs" onclick={showAllColumns}>Show All</button>
            <button type="button" class="btn btn-xs" onclick={resetColumns}>Reset</button>
          </div>
        </div>
      {/if}
    </div>
  </div>

  {#if appStore.mods.length === 0}
    <div class="panel empty-box">
      No mods loaded yet. Click <strong>Refresh from Nexus</strong> to sync your mods.
    </div>
  {:else if filteredMods.length === 0}
    <div class="panel empty-box">No mods match the active filters.</div>
  {:else}
    {#each groupedMods as group}
      <div class="mod-group">
        {#if groupByGame}
          <h2 class="group-title">{group.groupTitle} ({group.items.length})</h2>
        {/if}

        {#if viewMode === 'table'}
          <div class="table-wrap">
            <table class="data-table tnum">
              <thead>
                <tr>
                  <th>Mod</th>
                  {#if visibleColumns.game}<th>Game</th>{/if}
                  {#if visibleColumns.status}<th>Status</th>{/if}
                  {#if visibleColumns.downloads}<th class="num">Downloads</th>{/if}
                  {#if visibleColumns.unique}<th class="num">Unique</th>{/if}
                  {#if visibleColumns.endorsements}<th class="num">Endorse</th>{/if}
                  {#if visibleColumns.comments}<th class="num">Comments</th>{/if}
                  {#if visibleColumns.bugs}<th class="num">Bugs</th>{/if}
                  {#if visibleColumns.files}<th class="num">Files</th>{/if}
                  {#if visibleColumns.actions}<th>Actions</th>{/if}
                </tr>
              </thead>
              <tbody>
                {#each group.items as mod (mod.id)}
                  <tr class:row-hidden={mod.hidden} class:row-pinned={mod.pinned}>
                    <td>
                      <div class="mod-cell">
                        {#if mod.thumbnail_url}
                          <img src={mod.thumbnail_url} alt="" class="mini-thumb" loading="lazy" />
                        {:else}
                          <div class="mini-thumb mini-ph">{mod.game_domain.slice(0, 3).toUpperCase()}</div>
                        {/if}
                        <div class="mod-title-block">
                          <span class="mod-name">
                            {#if mod.pinned}<span class="pin-mark">[PIN]</span>{/if}
                            {mod.name}
                          </span>
                          <span class="mod-sub">#{mod.game_scoped_id} {mod.version ? `v${mod.version}` : ''}</span>
                        </div>
                      </div>
                    </td>
                    {#if visibleColumns.game}<td>{mod.game_name}</td>{/if}
                    {#if visibleColumns.status}<td><span class="tag {statusTagClass(mod.status)}">{mod.status}</span></td>{/if}
                    {#if visibleColumns.downloads}<td class="num">{mod.downloads.toLocaleString()}</td>{/if}
                    {#if visibleColumns.unique}<td class="num">{mod.unique_downloads.toLocaleString()}</td>{/if}
                    {#if visibleColumns.endorsements}<td class="num">{mod.endorsements.toLocaleString()}</td>{/if}
                    {#if visibleColumns.comments}
                      <td class="num">
                        {mod.comment_count.toLocaleString()}
                        {#if mod.new_comment_count > 0}
                          <button class="new-chip" onclick={() => markSeen(mod)} title="Click to mark seen">
                            +{mod.new_comment_count}
                          </button>
                        {/if}
                      </td>
                    {/if}
                    {#if visibleColumns.bugs}
                      <td class="num">
                        <span class:warn-text={mod.open_bug_count > 0}>{mod.open_bug_count}</span>
                      </td>
                    {/if}
                    {#if visibleColumns.files}
                      <td class="num">
                        {mod.file_count}
                        {#if mod.quarantined_file_count > 0}
                          <span class="quarantine-chip">{mod.quarantined_file_count}Q</span>
                        {/if}
                      </td>
                    {/if}
                    {#if visibleColumns.actions}
                      <td>
                        <div class="row-actions">
                          <button class="btn btn-xs" onclick={() => openPosts(mod)}>Posts</button>
                          <button class="btn btn-xs" onclick={() => appStore.openBugsForMod(mod.id)}>Bugs</button>
                          <button class="btn btn-xs" onclick={() => appStore.openEditorForMod(mod.id)}>Edit</button>
                          <button class="btn btn-xs" onclick={() => appStore.openPublishForMod(mod.id)}>File</button>
                          <button class="btn btn-xs" onclick={() => appStore.openStatsForMod(mod.id)}>Stats</button>
                          <button class="btn btn-xs" onclick={() => openWeb(mod, 'page')}>Web</button>
                          <button class="btn btn-xs" onclick={() => togglePin(mod)}>{mod.pinned ? 'Unpin' : 'Pin'}</button>
                          <button class="btn btn-xs" onclick={() => toggleHide(mod)}>{mod.hidden ? 'Show' : 'Hide'}</button>
                        </div>
                      </td>
                    {/if}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <div class="mods-stack">
            {#each group.items as mod (mod.id)}
              <ModCard
                {mod}
                {visibleColumns}
                onPinToggle={togglePin}
                onHideToggle={toggleHide}
                onMoveOrder={moveOrder}
                onOpenPosts={openPosts}
                onMarkSeen={markSeen}
                onOpenBugs={(m) => appStore.openBugsForMod(m.id)}
                onOpenEditor={(m) => appStore.openEditorForMod(m.id)}
                onOpenPublish={(m) => appStore.openPublishForMod(m.id)}
                onOpenStats={(m) => appStore.openStatsForMod(m.id)}
                onOpenWeb={openWeb}
              />
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  {/if}
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }
  .head-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .seg-group {
    display: inline-flex;
    gap: 2px;
  }
  .seg-active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }
  .kpi-ribbon {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
  }
  .kpi-cell {
    padding: 5px 8px;
    border-right: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .kpi-cell:last-child {
    border-right: none;
  }
  .kpi-cell span {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    text-transform: uppercase;
  }
  .kpi-cell strong {
    font-size: 12px;
    font-weight: 700;
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .search-input {
    flex: 1;
    min-width: 200px;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-size-sm);
    cursor: pointer;
  }
  .cols-picker {
    position: relative;
  }
  .cols-trigger {
    gap: 5px;
  }
  .cols-trigger.cols-active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--text);
  }
  .cols-popover {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 30;
    min-width: 168px;
    padding: 8px;
    background: var(--bg-elevated);
    border-color: var(--border-strong);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.35);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .cols-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .col-opt {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 3px;
    border-radius: var(--r-sm);
    font-size: var(--font-size-sm);
    cursor: pointer;
  }
  .col-opt:hover {
    background: var(--bg-hover);
  }
  .cols-foot {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    padding-top: 6px;
    border-top: 1px solid var(--border);
  }
  .group-title {
    margin: 4px 0;
    font-size: var(--font-size-sm);
    color: var(--text-muted);
    text-transform: uppercase;
  }
  .table-wrap {
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--bg-card);
    overflow-x: auto;
  }
  .num {
    text-align: right;
  }
  .mod-cell {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .mini-thumb {
    width: 36px;
    height: 24px;
    border-radius: var(--r-sm);
    object-fit: cover;
    flex-shrink: 0;
    background: var(--bg-input);
  }
  .mini-ph {
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 9px;
    font-weight: 700;
    color: var(--text-muted);
    border: 1px solid var(--border);
  }
  .mod-title-block {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .mod-name {
    font-weight: 600;
  }
  .pin-mark {
    color: var(--accent);
    font-family: var(--font-mono);
    font-size: 10px;
    margin-right: 4px;
  }
  .mod-sub {
    font-size: 10.5px;
    color: var(--text-muted);
    font-family: var(--font-mono);
  }
  .tag {
    display: inline-block;
    font-size: 10px;
    padding: 1px 5px;
    border-radius: var(--r-sm);
    font-weight: 600;
    text-transform: uppercase;
  }
  .tag-ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .tag-muted {
    background: var(--bg-input);
    color: var(--text-muted);
  }
  .tag-warn {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .new-chip {
    margin-left: 4px;
    padding: 0 4px;
    border-radius: var(--r-sm);
    border: 1px solid var(--info);
    background: var(--info-soft);
    color: var(--info);
    font-size: 10px;
    cursor: pointer;
  }
  .quarantine-chip {
    margin-left: 4px;
    padding: 0 4px;
    border-radius: var(--r-sm);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 10px;
  }
  .row-actions {
    display: flex;
    flex-wrap: nowrap;
    gap: 3px;
  }
  .row-hidden {
    opacity: 0.6;
  }
  .row-pinned td:first-child {
    border-left: 2px solid var(--accent);
  }
  .warn-text {
    color: var(--warning);
    font-weight: 700;
  }
  .info-text {
    color: var(--info);
    font-weight: 700;
  }
  .mods-stack {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .empty-box {
    text-align: center;
    padding: 20px;
    color: var(--text-muted);
  }
  @media (max-width: 960px) {
    .kpi-ribbon {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
</style>
