<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import {
    dashboardKeys,
    destinations,
    modActions,
    defaultShortcuts,
    loadShortcuts,
    type ModAction,
    type Shortcuts,
  } from '../lib/dashboard';
  import ModCard from '../lib/components/ModCard.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type { DashboardMod } from '../lib/types/ipc';

  type DashboardColumnId =
    'game' | 'status' | 'downloads' | 'unique' | 'endorsements' | 'comments' | 'bugs' | 'files' | 'actions';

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

  function defaultColumnVisibility(): Record<DashboardColumnId, boolean> {
    return Object.fromEntries(DASHBOARD_COLUMNS.map((col) => [col.id, col.defaultVisible])) as Record<
      DashboardColumnId,
      boolean
    >;
  }

  function loadColumnVisibility(): Record<DashboardColumnId, boolean> {
    const base = defaultColumnVisibility();
    try {
      const raw = localStorage.getItem(dashboardKeys.columns);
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
      localStorage.setItem(dashboardKeys.columns, JSON.stringify(map));
    } catch {
      // Non-fatal if storage is unavailable.
    }
  }

  let expandedMod = $state<string | null>(null);
  let search = $state('');
  let gameFilter = $state('all');
  let groupByGame = $state(false);
  let showHidden = $state(false);
  let viewMode = $state<'table' | 'cards'>('table');
  let visibleColumns = $state<Record<DashboardColumnId, boolean>>(loadColumnVisibility());
  let columnsMenuOpen = $state(false);
  let columnsMenuEl = $state<HTMLDivElement | null>(null);

  let shortcuts = $state(loadShortcuts());
  let configureOpen = $state(false);
  let destination = $derived(
    destinations.find((item) => item.id === shortcuts.destination) ?? destinations[0],
  );
  let inlineActions = $derived(modActions.filter((item) => shortcuts.buttons.includes(item.id)));
  let extraActions = $derived(modActions.filter((item) => !shortcuts.buttons.includes(item.id)));
  let page: HTMLElement;
  let widthInRem = $state(Infinity);
  // Reserve space for the metrics, then budget about four em per shortcut.
  // Long lists get a full-width strip until they fit beside the game and status.
  let separateActions = $derived(
    inlineActions.length > 0 && widthInRem < (inlineActions.length > 5 ? 86 : 56) + inlineActions.length * 4,
  );
  let visibleCount = $derived(DASHBOARD_COLUMNS.filter((c) => visibleColumns[c.id]).length);
  let isColumnsCustomized = $derived(
    DASHBOARD_COLUMNS.some((c) => visibleColumns[c.id] !== c.defaultVisible),
  );

  function setShortcuts(next: Shortcuts) {
    shortcuts = next;
    expandedMod = null;
    try {
      localStorage.setItem(dashboardKeys.shortcuts, JSON.stringify(next));
    } catch (e) {
      appStore.setError(e);
    }
  }

  function setButtons(buttons: Shortcuts['buttons']) {
    if (!visibleColumns.actions) toggleColumn('actions');
    setShortcuts({ ...shortcuts, buttons });
  }

  function toggleButton(id: ModAction['id']) {
    const buttons = shortcuts.buttons;
    setButtons(buttons.includes(id) ? buttons.filter((button) => button !== id) : [...buttons, id]);
  }

  function runAction(id: ModAction['id'], mod: DashboardMod) {
    switch (id) {
      case 'nexus':
        return openWeb(mod, 'page');
      case 'editWeb':
        return openWeb(mod, 'edit');
      case 'posts':
        return openPosts(mod);
      case 'bugs':
        return appStore.openBugsForMod(mod.id);
      case 'stats':
        return appStore.openStatsForMod(mod.id);
      case 'editor':
        return appStore.openEditorForMod(mod.id);
      case 'release':
        return appStore.openPublishForMod(mod.id);
      case 'projects':
        appStore.selectedModId = mod.id;
        appStore.route = 'projects';
        return;
      case 'seen':
        return markSeen(mod);
      case 'pin':
        return togglePin(mod);
      case 'hide':
        return toggleHide(mod);
      case 'up':
        return moveOrder(mod, -1);
      case 'down':
        return moveOrder(mod, 1);
    }
  }

  function available(action: ModAction, mod: DashboardMod) {
    return action.id !== 'seen' || mod.new_comment_count > 0;
  }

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

  function fitColumnsMenu(menu: HTMLDivElement) {
    const anchor = menu.parentElement!;
    const position = () => {
      const { top, bottom } = anchor.getBoundingClientRect();
      if (bottom <= 0 || top >= window.innerHeight) {
        columnsMenuOpen = false;
        return;
      }
      const below = window.innerHeight - bottom;
      menu.classList.toggle('opens-up', top > below);
      // Leave space for the trigger gap and a small margin at the window edge.
      menu.style.maxHeight = `${Math.max(top, below) - 12}px`;
    };
    position();
    const observer = new ResizeObserver(position);
    observer.observe(page);
    window.addEventListener('resize', position);
    document.addEventListener('scroll', position, true);
    return {
      destroy() {
        observer.disconnect();
        window.removeEventListener('resize', position);
        document.removeEventListener('scroll', position, true);
      },
    };
  }

  onMount(() => {
    const observer = new ResizeObserver(([entry]) => {
      widthInRem = entry.contentRect.width / parseFloat(getComputedStyle(document.documentElement).fontSize);
    });
    observer.observe(page);
    const onPointerDown = (e: PointerEvent) => {
      if (!columnsMenuOpen || !columnsMenuEl) return;
      if (!columnsMenuEl.contains(e.target as Node)) {
        columnsMenuOpen = false;
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      if (columnsMenuOpen) columnsMenuOpen = false;
      else if (configureOpen) configureOpen = false;
      else expandedMod = null;
    };
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      observer.disconnect();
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
      appStore.mods = await api.openPostsPanel(mod.id, mod.game_domain, mod.game_scoped_id, mod.name);
      void appStore.refreshActivity();
      appStore.pushToast('info', `Opened Posts for ${mod.name}.`);
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function markSeen(mod: DashboardMod) {
    try {
      appStore.mods = await api.markCommentsSeen(mod.id);
      void appStore.refreshActivity();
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

{#snippet actionButtons(mod: DashboardMod, actions: readonly ModAction[], compact: boolean)}
  {#each actions as action (action.id)}
    {#if available(action, mod)}
      {@const alternate =
        action.id === 'pin' && mod.pinned ? 'Unpin' : action.id === 'hide' && mod.hidden ? 'Show' : null}
      {@const label = alternate ?? action.label}
      <button
        type="button"
        class="btn btn-xs"
        title={label}
        aria-label={label + ' for ' + mod.name}
        onclick={() => runAction(action.id, mod)}
      >
        {alternate ?? (compact ? action.short : action.label)}
      </button>
    {/if}
  {/each}
{/snippet}

{#snippet actionBar(mod: DashboardMod)}
  <div class="flow action-bar">
    {@render actionButtons(mod, inlineActions, true)}
    {#if extraActions.some((action) => available(action, mod))}
      <button
        type="button"
        class="btn btn-xs"
        aria-expanded={expandedMod === mod.id}
        aria-label={'Actions for ' + mod.name}
        onclick={() => (expandedMod = expandedMod === mod.id ? null : mod.id)}
      >
        Actions <span aria-hidden="true">{expandedMod === mod.id ? '▴' : '▾'}</span>
      </button>
    {/if}
  </div>
{/snippet}

<section class="page" bind:this={page}>
  <header class="page-heading">
    <h1>Author Dashboard</h1>
    <div class="head-actions">
      <div class="seg-group">
        <button
          class="btn btn-xs"
          class:seg-active={viewMode === 'table'}
          onclick={() => (viewMode = 'table')}
        >
          Table
        </button>
        <button
          class="btn btn-xs"
          class:seg-active={viewMode === 'cards'}
          onclick={() => (viewMode = 'cards')}
        >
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
    <div class="kpi-cell">
      <span>Endorsements</span><strong>{totals.endorsements.toLocaleString()}</strong>
    </div>
    <div class="kpi-cell">
      <span>Open Bugs</span><strong class:warn-text={totals.bugs > 0}>{totals.bugs}</strong>
    </div>
    <div class="kpi-cell">
      <span>New Comments</span><strong class:info-text={totals.newComments > 0}>{totals.newComments}</strong>
    </div>
  </div>

  <div class="toolbar">
    <input
      type="search"
      bind:value={search}
      placeholder="Filter mod name, game, or ID..."
      class="input search-input"
    />
    <select class="select" aria-label="Game" bind:value={gameFilter}>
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
    <div class="flow preferences">
      <button
        type="button"
        class="btn btn-xs"
        aria-expanded={configureOpen}
        onclick={() => (configureOpen = !configureOpen)}>Row buttons</button
      >
      <div class="cols-picker" bind:this={columnsMenuEl}>
        <button
          type="button"
          class="btn btn-xs cols-trigger"
          class:cols-active={columnsMenuOpen || isColumnsCustomized}
          aria-expanded={columnsMenuOpen}
          aria-haspopup="dialog"
          onclick={() => (columnsMenuOpen = !columnsMenuOpen)}
        >
          Columns <span class="mono">{visibleCount}/{DASHBOARD_COLUMNS.length}</span>
        </button>
        {#if columnsMenuOpen}
          <div class="cols-popover panel" use:fitColumnsMenu role="dialog" aria-label="Visible dashboard columns">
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
  </div>

  {#if configureOpen}
    <section class="panel button-picker" aria-label="Dashboard shortcuts">
      <div class="flow">
        <label for="mod-destination">Mod click action</label>
        <select
          id="mod-destination"
          class="select"
          value={shortcuts.destination}
          onchange={(e) =>
            setShortcuts({ ...shortcuts, destination: e.currentTarget.value as Shortcuts['destination'] })}
        >
          {#each destinations as item}
            <option value={item.id}>{item.label}</option>
          {/each}
        </select>
        <div class="flow preferences">
          <button
            type="button"
            class="btn btn-xs"
            onclick={() => setButtons(modActions.map((item) => item.id))}>Show all</button
          >
          <button type="button" class="btn btn-xs" onclick={() => setButtons([])}>Menu only</button>
          <button type="button" class="btn btn-xs" onclick={() => setButtons(defaultShortcuts.buttons)}
            >Reset buttons</button
          >
          <button type="button" class="btn btn-xs btn-primary" onclick={() => (configureOpen = false)}
            >Done</button
          >
        </div>
      </div>
      {#if !visibleColumns.actions}
        <div class="flow">
          The Actions column is hidden.
          <button type="button" class="btn btn-xs" onclick={() => toggleColumn('actions')}
            >Show actions</button
          >
        </div>
      {:else}
        <p class="page-sub">Choose buttons for each row and card. Other commands stay under Actions.</p>
      {/if}
      <div class="button-list">
        {#each modActions as action}
          <label class="col-opt">
            <input
              type="checkbox"
              checked={shortcuts.buttons.includes(action.id)}
              onchange={() => toggleButton(action.id)}
            />
            {action.label}
          </label>
        {/each}
      </div>
    </section>
  {/if}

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
                  {#if visibleColumns.game}<th class="wide">Game</th>{/if}
                  {#if visibleColumns.status}<th class="wide">Status</th>{/if}
                  {#if visibleColumns.downloads}<th class="num">Downloads</th>{/if}
                  {#if visibleColumns.unique}<th class="num">Unique</th>{/if}
                  {#if visibleColumns.endorsements}<th class="num">Endorse</th>{/if}
                  {#if visibleColumns.comments}<th class="num">Comments</th>{/if}
                  {#if visibleColumns.bugs}<th class="num">Bugs</th>{/if}
                  {#if visibleColumns.files}<th class="num">Files</th>{/if}
                  {#if visibleColumns.actions && !separateActions}<th class="actions-heading">Actions</th
                    >{/if}
                </tr>
              </thead>
              <tbody>
                {#each group.items as mod (mod.id)}
                  <tr
                    class="mod-row"
                    class:with-buttons={visibleColumns.actions && separateActions}
                    class:row-hidden={mod.hidden}
                    class:row-pinned={mod.pinned}
                  >
                    <td>
                      <button
                        type="button"
                        class="mod-cell"
                        title={destination.label}
                        aria-label={mod.name + ' · ' + destination.label}
                        onclick={() => runAction(destination.id, mod)}
                      >
                        {#if mod.thumbnail_url}
                          <img src={mod.thumbnail_url} alt="" class="mini-thumb" loading="lazy" />
                        {:else}
                          <span class="mini-thumb mini-ph">{mod.game_domain.slice(0, 3).toUpperCase()}</span>
                        {/if}
                        <span class="mod-title-block">
                          <span class="mod-name">
                            {#if mod.pinned}<span class="pin-mark">[PIN]</span>{/if}
                            {mod.name}
                          </span>
                          <span class="narrow">
                            {#if visibleColumns.game}<span>{mod.game_name}</span>{/if}
                            {#if visibleColumns.status}<span class="tag {statusTagClass(mod.status)}"
                                >{mod.status}</span
                              >{/if}
                          </span>
                          <span class="mod-sub"
                            >#{mod.game_scoped_id} {mod.version ? `v${mod.version}` : ''}</span
                          >
                        </span>
                      </button>
                    </td>
                    {#if visibleColumns.game}<td class="wide">{mod.game_name}</td>{/if}
                    {#if visibleColumns.status}<td class="wide"
                        ><span class="tag {statusTagClass(mod.status)}">{mod.status}</span></td
                      >{/if}
                    {#if visibleColumns.downloads}<td class="num" data-label="Downloads"
                        >{mod.downloads.toLocaleString()}</td
                      >{/if}
                    {#if visibleColumns.unique}<td class="num" data-label="Unique"
                        >{mod.unique_downloads.toLocaleString()}</td
                      >{/if}
                    {#if visibleColumns.endorsements}<td class="num" data-label="Endorse"
                        >{mod.endorsements.toLocaleString()}</td
                      >{/if}
                    {#if visibleColumns.comments}
                      <td class="num" data-label="Comments">
                        {mod.comment_count.toLocaleString()}
                        {#if mod.new_comment_count > 0}
                          <button class="new-chip" onclick={() => markSeen(mod)} title="Click to mark seen">
                            +{mod.new_comment_count}
                          </button>
                        {/if}
                      </td>
                    {/if}
                    {#if visibleColumns.bugs}
                      <td class="num" data-label="Bugs">
                        <span class:warn-text={mod.open_bug_count > 0}>{mod.open_bug_count}</span>
                      </td>
                    {/if}
                    {#if visibleColumns.files}
                      <td class="num" data-label="Files">
                        {mod.file_count}
                        {#if mod.quarantined_file_count > 0}
                          <span class="quarantine-chip">{mod.quarantined_file_count}Q</span>
                        {/if}
                      </td>
                    {/if}
                    {#if visibleColumns.actions && !separateActions}
                      <td class="action-cell">{@render actionBar(mod)}</td>
                    {/if}
                  </tr>
                  {#if visibleColumns.actions && separateActions}
                    <tr class="shortcut-row" class:row-hidden={mod.hidden}>
                      <td colspan={visibleCount}>{@render actionBar(mod)}</td>
                    </tr>
                  {/if}
                  {#if visibleColumns.actions && expandedMod === mod.id && extraActions.some( (action) => available(action, mod) )}
                    <tr class="action-row">
                      <td colspan={separateActions ? visibleCount : visibleCount + 1}>
                        <div class="flow">{@render actionButtons(mod, extraActions, false)}</div>
                      </td>
                    </tr>
                  {/if}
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
                openLabel={destination.label}
                onOpen={() => runAction(destination.id, mod)}
              >
                {#if visibleColumns.actions}
                  {@render actionBar(mod)}
                  {#if expandedMod === mod.id}
                    <div class="flow">{@render actionButtons(mod, extraActions, false)}</div>
                  {/if}
                {/if}
              </ModCard>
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
    padding: 10px 12px;
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 2px;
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
    font-size: calc(var(--font-size) + 5px);
    font-weight: 600;
  }
  .toolbar > select {
    max-width: min(250px, 34%);
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .search-input {
    flex: 1;
    min-width: 160px;
    max-width: 42rem;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-size-sm);
    cursor: pointer;
  }
  .button-picker {
    display: grid;
    gap: 10px;
  }
  .button-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, max(12rem, 13%)), 1fr));
    gap: 5px;
  }
  .preferences {
    margin-left: auto;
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
    width: max(185px, 12rem);
    /* The shared panel rule would cap this to the width of the trigger. */
    max-width: 100cqi;
    padding: 8px;
    background: var(--bg-elevated);
    border-color: var(--border-strong);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.35);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .cols-popover:global(.opens-up) {
    top: auto;
    bottom: calc(100% + 4px);
  }
  .cols-list {
    display: grid;
    overflow-y: auto;
    overscroll-behavior: contain;
    gap: 4px;
  }
  @media (max-height: 650px) {
    .cols-popover {
      width: max(300px, 20rem);
    }
    .cols-list {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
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
    flex-shrink: 0;
    flex-wrap: wrap;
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
  .data-table .num,
  .data-table .actions-heading,
  .action-cell {
    text-align: right;
  }
  .actions-heading {
    width: 1%;
  }
  .action-bar {
    gap: 5px;
  }
  .action-cell .action-bar {
    justify-content: flex-end;
    margin-left: auto;
    width: max-content;
    max-width: clamp(14rem, 100cqi - 74rem, 42cqi);
  }
  .mod-cell {
    min-width: min(205px, 16rem);
    width: 100%;
    border: 0;
    padding: 0;
    cursor: pointer;
    background: none;
    text-align: left;
    overflow-wrap: anywhere;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .mini-thumb {
    width: max(36px, 2.85rem);
    height: max(24px, 1.9rem);
    border-radius: var(--r-sm);
    object-fit: cover;
    flex-shrink: 0;
    background: var(--bg-input);
  }
  .mini-ph {
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: var(--font-size-xs);
    font-weight: 700;
    color: var(--text-muted);
    border: 1px solid var(--border);
  }
  .mod-title-block {
    gap: 3px;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .mod-name {
    font-size: var(--font-size);
    font-weight: 600;
  }
  .mod-cell:is(:hover, :focus-visible) .mod-name {
    color: var(--accent);
    text-decoration: underline;
  }
  .pin-mark {
    color: var(--accent);
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    margin-right: 4px;
  }
  .mod-sub {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    font-family: var(--font-mono);
  }
  .tag {
    display: inline-block;
    font-size: var(--font-size-xs);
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
    font-size: var(--font-size-xs);
    cursor: pointer;
  }
  .quarantine-chip {
    margin-left: 4px;
    padding: 0 4px;
    border-radius: var(--r-sm);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: var(--font-size-xs);
  }
  .data-table :is(td, th) {
    padding: 9px;
  }
  .data-table td.wide {
    min-width: 8rem;
    overflow-wrap: break-word;
  }
  .wide .tag {
    white-space: nowrap;
  }
  .data-table tbody .with-buttons td {
    border-bottom: 0;
    padding-bottom: 4px;
  }
  .data-table tbody .shortcut-row td {
    padding-top: 3px;
  }
  .data-table .action-row {
    background: var(--bg-elevated);
  }
  .narrow {
    display: none;
  }
  button[aria-expanded='true'] {
    border-color: var(--accent);
    color: var(--accent);
  }
  @container workspace (min-width: 96rem) {
    .data-table th:first-child {
      width: 32%;
    }
    .data-table :is(td, th) {
      padding: clamp(10px, 0.8cqi, 16px) clamp(10px, 1cqi, 20px);
    }
    .data-table .mini-thumb {
      width: 54px;
      height: 36px;
    }
    .mod-cell {
      gap: 12px;
    }
    .kpi-cell {
      padding: 14px 18px;
    }
    .kpi-cell strong {
      font-size: var(--font-size-h1);
    }
  }
  @container workspace (max-width: 87rem) {
    .data-table :is(td, th) {
      padding-inline: 6px;
    }
    .action-cell .action-bar {
      max-width: 32cqi;
    }
    .wide {
      display: none;
    }
    .narrow {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 6px;
      color: var(--text-muted);
    }
    .narrow:empty {
      display: none;
    }
    .mini-thumb {
      display: none;
    }
    .mod-cell {
      min-width: 165px;
    }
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
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 620px), 1fr));
    gap: var(--gap);
  }
  .empty-box {
    text-align: center;
    padding: 20px;
    color: var(--text-muted);
  }
  @container workspace (max-width: 66rem) {
    .kpi-cell {
      padding: 7px 10px;
      flex-direction: row;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: center;
    }
    .kpi-cell strong {
      font-size: var(--font-size-h2);
    }
    .kpi-ribbon {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
  @container workspace (max-width: max(700px, 55rem)) {
    .data-table,
    .data-table tbody {
      display: block;
    }
    .data-table thead {
      position: absolute;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
    .data-table tbody tr {
      display: flex;
      flex-wrap: wrap;
      align-items: flex-start;
      gap: 9px 16px;
      padding: 10px;
      border-bottom: 1px solid var(--border);
    }
    .data-table tr.with-buttons {
      border-bottom: 0;
      padding-bottom: 0;
    }
    .data-table tr td {
      border: 0;
      padding: 0;
    }
    .data-table :is(td:first-child, .action-cell) {
      flex-basis: 100%;
      min-width: 0;
    }
    .data-table td.num {
      text-align: left;
    }
    .data-table td.num::before {
      content: attr(data-label);
      display: block;
      font-size: var(--font-size-xs);
      color: var(--text-muted);
    }
    .action-cell .action-bar {
      justify-content: flex-start;
      width: auto;
      max-width: none;
    }
    .mini-thumb {
      display: flex;
    }
    .kpi-cell {
      align-items: flex-start;
      flex-direction: column;
      justify-content: flex-start;
      overflow-wrap: anywhere;
    }
    .kpi-ribbon {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
  @container workspace (max-width: 42rem) {
    .kpi-ribbon {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .kpi-cell {
      flex-direction: row;
      align-items: center;
      justify-content: space-between;
    }
  }
</style>
