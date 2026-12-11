<script lang="ts">
  import type { DashboardMod } from '../types/ipc';

  interface Props {
    mod: DashboardMod;
    visibleColumns?: Record<string, boolean>;
    onPinToggle: (mod: DashboardMod) => void;
    onHideToggle: (mod: DashboardMod) => void;
    onMoveOrder: (mod: DashboardMod, delta: number) => void;
    onOpenPosts: (mod: DashboardMod) => void;
    onMarkSeen: (mod: DashboardMod) => void;
    onOpenBugs: (mod: DashboardMod) => void;
    onOpenEditor: (mod: DashboardMod) => void;
    onOpenPublish: (mod: DashboardMod) => void;
    onOpenStats: (mod: DashboardMod) => void;
    onOpenWeb: (mod: DashboardMod, section: 'page' | 'edit') => void;
  }

  let {
    mod,
    visibleColumns,
    onPinToggle,
    onHideToggle,
    onMoveOrder,
    onOpenPosts,
    onMarkSeen,
    onOpenBugs,
    onOpenEditor,
    onOpenPublish,
    onOpenStats,
    onOpenWeb,
  }: Props = $props();

  const showCol = (id: string): boolean => visibleColumns?.[id] ?? true;
  let hasVisibleMetric = $derived(
    (['downloads', 'unique', 'endorsements', 'comments', 'bugs', 'files'] as const).some((id) =>
      showCol(id),
    ),
  );

  function statusClass(status: string): string {
    if (status === 'published') return 'status-pub';
    if (status === 'hidden' || status === 'not_published') return 'status-muted';
    return 'status-warn';
  }
</script>

<article class="mod-card" class:is-hidden={mod.hidden} class:is-pinned={mod.pinned}>
  <div class="card-top">
    {#if mod.thumbnail_url}
      <img src={mod.thumbnail_url} alt={mod.name} class="thumb" loading="lazy" />
    {:else}
      <div class="thumb thumb-placeholder">{mod.game_domain.slice(0, 3).toUpperCase()}</div>
    {/if}

    <div class="card-head">
      <div class="title-row">
        <h3>{mod.name}</h3>
        <span class="status-pill {statusClass(mod.status)}">{mod.status}</span>
      </div>
      <div class="meta-row tnum">
        <span>{mod.game_name}</span>
        <span>#{mod.game_scoped_id}</span>
        {#if mod.version}
          <span>v{mod.version}</span>
        {/if}
        <span>{mod.affiliation}</span>
      </div>
    </div>

    <div class="card-prefs">
      <button type="button" class="btn btn-xs" onclick={() => onMoveOrder(mod, -1)}>Up</button>
      <button type="button" class="btn btn-xs" onclick={() => onMoveOrder(mod, 1)}>Dn</button>
      <button type="button" class="btn btn-xs" class:active={mod.pinned} onclick={() => onPinToggle(mod)}>
        {mod.pinned ? 'Pinned' : 'Pin'}
      </button>
      <button type="button" class="btn btn-xs" onclick={() => onHideToggle(mod)}>
        {mod.hidden ? 'Show' : 'Hide'}
      </button>
    </div>
  </div>

  {#if hasVisibleMetric}
    <div class="metrics-grid tnum">
      {#if showCol('downloads')}
        <div class="metric">
          <span class="metric-label">Downloads</span>
          <strong>{mod.downloads.toLocaleString()}</strong>
        </div>
      {/if}
      {#if showCol('unique')}
        <div class="metric">
          <span class="metric-label">Unique</span>
          <strong>{mod.unique_downloads.toLocaleString()}</strong>
        </div>
      {/if}
      {#if showCol('endorsements')}
        <div class="metric">
          <span class="metric-label">Endorsements</span>
          <strong>{mod.endorsements.toLocaleString()}</strong>
        </div>
      {/if}
      {#if showCol('comments')}
        <div class="metric">
          <span class="metric-label">Comments</span>
          <strong>
            {mod.comment_count.toLocaleString()}
            {#if mod.new_comment_count > 0}
              <span class="new-badge">+{mod.new_comment_count}</span>
            {/if}
          </strong>
        </div>
      {/if}
      {#if showCol('bugs')}
        <div class="metric">
          <span class="metric-label">Open Bugs</span>
          <strong class:warn-text={mod.open_bug_count > 0}>{mod.open_bug_count}</strong>
        </div>
      {/if}
      {#if showCol('files')}
        <div class="metric">
          <span class="metric-label">Files</span>
          <strong>
            {mod.file_count}
            {#if mod.quarantined_file_count > 0}
              <span class="quarantine-badge">{mod.quarantined_file_count}Q</span>
            {/if}
          </strong>
        </div>
      {/if}
    </div>
  {/if}

  <div class="card-actions">
    <button type="button" class="btn btn-xs" onclick={() => onOpenStats(mod)}>Stats</button>
    <button type="button" class="btn btn-xs" onclick={() => onOpenBugs(mod)}>Bugs ({mod.open_bug_count})</button>
    <button type="button" class="btn btn-xs" onclick={() => onOpenEditor(mod)}>Edit Text</button>
    <button type="button" class="btn btn-xs" onclick={() => onOpenPublish(mod)}>Publish</button>
    <button type="button" class="btn btn-xs posts-btn" onclick={() => onOpenPosts(mod)}>
      Posts{mod.new_comment_count > 0 ? ` (+${mod.new_comment_count})` : ''}
    </button>
    {#if mod.new_comment_count > 0}
      <button type="button" class="btn btn-xs" onclick={() => onMarkSeen(mod)}>Mark Seen</button>
    {/if}
    <button type="button" class="btn btn-xs" onclick={() => onOpenWeb(mod, 'page')}>Web</button>
    <button type="button" class="btn btn-xs" onclick={() => onOpenWeb(mod, 'edit')}>Web Edit</button>
  </div>
</article>

<style>
  .mod-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .mod-card.is-pinned {
    border-left: 3px solid var(--accent);
  }
  .mod-card.is-hidden {
    opacity: 0.65;
  }
  .card-top {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .thumb {
    width: 54px;
    height: 36px;
    border-radius: var(--r-sm);
    object-fit: cover;
    flex-shrink: 0;
    background: var(--bg-input);
  }
  .thumb-placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    font-size: 10px;
    color: var(--text-muted);
    border: 1px solid var(--border);
  }
  .card-head {
    flex: 1;
    min-width: 0;
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .title-row h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .meta-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    margin-top: 2px;
  }
  .status-pill {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: var(--r-sm);
    font-weight: 600;
    text-transform: uppercase;
  }
  .status-pub {
    background: var(--success-soft);
    color: var(--success);
  }
  .status-muted {
    background: var(--bg-input);
    color: var(--text-muted);
  }
  .status-warn {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .card-prefs {
    display: flex;
    gap: 3px;
    flex-shrink: 0;
  }
  .card-prefs button.active {
    border-color: var(--accent);
    color: var(--accent);
  }
  .metrics-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(90px, 1fr));
    gap: 6px;
    padding: 5px 8px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
  }
  .metric {
    display: flex;
    flex-direction: column;
  }
  .metric-label {
    font-size: 10px;
    color: var(--text-muted);
    text-transform: uppercase;
  }
  .metric strong {
    font-size: var(--font-size-sm);
  }
  .new-badge {
    margin-left: 3px;
    padding: 0 4px;
    border-radius: var(--r-sm);
    background: var(--info-soft);
    color: var(--info);
    font-size: 10px;
  }
  .quarantine-badge {
    margin-left: 3px;
    padding: 0 4px;
    border-radius: var(--r-sm);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 10px;
  }
  .warn-text {
    color: var(--warning);
  }
  .card-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .posts-btn {
    border-color: var(--info);
    color: var(--info);
  }
</style>
