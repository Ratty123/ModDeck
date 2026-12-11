<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { DashboardMod } from '../types/ipc';

  interface Props {
    mod: DashboardMod;
    visibleColumns?: Record<string, boolean>;
    openLabel: string;
    onOpen: () => void;
    children: Snippet;
  }

  let { mod, visibleColumns, openLabel, onOpen, children }: Props = $props();

  const showCol = (id: string): boolean => visibleColumns?.[id] ?? true;
  let hasVisibleMetric = $derived(
    (['downloads', 'unique', 'endorsements', 'comments', 'bugs', 'files'] as const).some((id) => showCol(id)),
  );

  function statusClass(status: string): string {
    if (status === 'published') return 'status-pub';
    if (status === 'hidden' || status === 'not_published') return 'status-muted';
    return 'status-warn';
  }
</script>

<article class="mod-card" class:is-hidden={mod.hidden} class:is-pinned={mod.pinned}>
  <h3>
    <button
      type="button"
      class="card-top"
      title={openLabel}
      aria-label={mod.name + ' · ' + openLabel}
      onclick={onOpen}
    >
      {#if mod.thumbnail_url}
        <img src={mod.thumbnail_url} alt="" class="thumb" loading="lazy" />
      {:else}
        <span class="thumb thumb-placeholder">{mod.game_domain.slice(0, 3).toUpperCase()}</span>
      {/if}
      <span class="card-head">
        <span class="title-row">
          <span class="title">{mod.name}</span>
          {#if showCol('status')}<span class="status-pill {statusClass(mod.status)}">{mod.status}</span>{/if}
        </span>
        <span class="meta-row tnum">
          {#if showCol('game')}<span>{mod.game_name}</span>{/if}
          <span>#{mod.game_scoped_id}</span>
          {#if mod.version}
            <span>v{mod.version}</span>
          {/if}
          <span>{mod.affiliation}</span>
        </span>
      </span>
    </button>
  </h3>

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

  {@render children()}
</article>

<style>
  .mod-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    padding: var(--pad-card);
    overflow-wrap: anywhere;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .mod-card.is-pinned {
    border-left: 3px solid var(--accent);
  }
  .mod-card.is-hidden {
    opacity: 0.65;
  }
  h3 {
    margin: 0;
    font: inherit;
  }
  .card-top {
    background: none;
    border: 0;
    padding: 0;
    text-align: left;
    cursor: pointer;
    width: 100%;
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
    font-size: var(--font-size-xs);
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
  .card-top:is(:hover, :focus-visible) .title {
    color: var(--accent);
    text-decoration: underline;
  }
  .title {
    margin: 0;
    font-size: var(--font-size-h2);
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
    font-size: var(--font-size-xs);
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
  .metrics-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(7.5rem, 100%), 1fr));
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
    font-size: var(--font-size-xs);
    color: var(--text-muted);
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
    font-size: var(--font-size-xs);
  }
  .quarantine-badge {
    margin-left: 3px;
    padding: 0 4px;
    border-radius: var(--r-sm);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: var(--font-size-xs);
  }
  .warn-text {
    color: var(--warning);
  }
</style>
