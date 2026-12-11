<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import { renderBbcode } from '../lib/bbcode/parser';
  import BbcodeEditor from '../lib/components/BbcodeEditor.svelte';
  import ConfirmWriteDialog from '../lib/components/ConfirmWriteDialog.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type { ModBug, ModBugWithReplies, ReplyTemplate } from '../lib/types/ipc';

  const BUG_STATUSES = [
    'new',
    'known_issue',
    'investigating',
    'needs_more_info',
    'fixed',
    'duplicate',
    'not_a_bug',
    'wont_fix',
  ];
  const BUG_PRIORITIES = ['not_set', 'low', 'medium', 'high'];

  let filterModId = $state<string>(appStore.bugFilterModId ?? '');
  let filterState = $state<string>('open');
  let filterStatus = $state<string>('');
  let filterPriority = $state<string>('');
  let unreadOnly = $state(false);
  let searchText = $state('');

  let bugs = $state<ModBug[]>([]);
  let totalCount = $state(0);
  let page = $state(1);
  let loadingList = $state(false);

  let selectedBug = $state<ModBugWithReplies | null>(null);
  let loadingDetail = $state(false);

  let editStatus = $state('new');
  let editPriority = $state('not_set');
  let editFixedVersion = $state('');
  let clearFixedVersion = $state(false);

  let replyText = $state('');
  let templates = $state<ReplyTemplate[]>([]);
  let newTemplateTitle = $state('');

  let confirmMode = $state<'triage' | 'reply' | null>(null);
  let writeBusy = $state(false);

  let visibleBugs = $derived.by(() => {
    const q = searchText.trim().toLowerCase();
    if (!q) return bugs;
    return bugs.filter(
      (b) =>
        b.title.toLowerCase().includes(q) ||
        b.reporter.name.toLowerCase().includes(q) ||
        b.mod.name.toLowerCase().includes(q),
    );
  });

  async function loadBugs(reset = true) {
    loadingList = true;
    const nextPage = reset ? 1 : page + 1;
    try {
      const res = await api.listBugs(
        {
          mod_id: filterModId || null,
          state: filterStatus ? null : filterState || null,
          status: filterStatus || null,
          priority: filterPriority || null,
          sort: 'last_activity',
          page: nextPage,
          page_size: 30,
        },
        unreadOnly,
      );
      bugs = reset ? res.bugs : [...bugs, ...res.bugs];
      totalCount = res.meta.total_count;
      page = nextPage;
      await appStore.refreshRateLimits();
    } catch (e) {
      appStore.setError(e);
    } finally {
      loadingList = false;
    }
  }

  async function selectBug(bug: ModBug) {
    loadingDetail = true;
    try {
      const detail = await api.getBugDetail(bug.id);
      selectedBug = detail;
      editStatus = detail.status;
      editPriority = detail.priority;
      editFixedVersion = detail.fixed_version ?? '';
      clearFixedVersion = false;
      bugs = bugs.map((b) => (b.id === bug.id ? { ...b, is_unread: false } : b));
    } catch (e) {
      appStore.setError(e);
    } finally {
      loadingDetail = false;
    }
  }

  async function loadTemplates() {
    try {
      templates = await api.listReplyTemplates();
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function saveAsTemplate() {
    if (!newTemplateTitle.trim() || !replyText.trim()) return;
    try {
      await api.saveReplyTemplate(null, newTemplateTitle.trim(), replyText);
      newTemplateTitle = '';
      await loadTemplates();
      appStore.pushToast('success', 'Saved reply template.');
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function removeTemplate(id: number) {
    try {
      await api.deleteReplyTemplate(id);
      await loadTemplates();
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function executeConfirmedWrite() {
    if (!selectedBug || !confirmMode) return;
    writeBusy = true;
    try {
      if (confirmMode === 'triage') {
        const updated = await api.updateBug({
          bugId: selectedBug.id,
          modId: selectedBug.mod.id,
          status: editStatus !== selectedBug.status ? editStatus : null,
          priority: editPriority !== selectedBug.priority ? editPriority : null,
          fixedVersion: clearFixedVersion
            ? null
            : editFixedVersion.trim() !== (selectedBug.fixed_version ?? '')
              ? editFixedVersion.trim()
              : null,
          clearFixedVersion,
        });
        selectedBug = { ...selectedBug, ...updated };
        bugs = bugs.map((b) => (b.id === updated.id ? { ...b, ...updated } : b));
        appStore.pushToast('success', `Bug #${updated.id} updated.`);
      } else if (confirmMode === 'reply') {
        const reply = await api.replyToBug(selectedBug.id, selectedBug.mod.id, replyText);
        selectedBug = {
          ...selectedBug,
          reply_count: selectedBug.reply_count + 1,
          replies: [...selectedBug.replies, reply],
        };
        replyText = '';
        appStore.pushToast('success', 'Reply posted to bug report.');
      }
      confirmMode = null;
    } catch (e) {
      appStore.setError(e);
    } finally {
      writeBusy = false;
    }
  }

  onMount(() => {
    void loadBugs(true);
    void loadTemplates();
  });
</script>

<section class="bugs-page">
  <header class="page-header">
    <div>
      <h1>Bug Inbox</h1>
      <p class="page-sub">Cross-mod bug reports, triage controls, and BBCode replies.</p>
    </div>
    <button class="btn" onclick={() => loadBugs(true)} disabled={loadingList}>
      {loadingList ? 'Loading...' : 'Refresh Inbox'}
    </button>
  </header>

  <div class="filters-bar">
    <select class="select" bind:value={filterModId} onchange={() => loadBugs(true)}>
      <option value="">All Mods</option>
      {#each appStore.activeMods as m}
        <option value={m.id}>{m.name} ({m.game_domain})</option>
      {/each}
    </select>

    <select class="select" bind:value={filterState} onchange={() => loadBugs(true)} disabled={filterStatus !== ''}>
      <option value="">Open + Closed</option>
      <option value="open">Open only</option>
      <option value="closed">Closed only</option>
    </select>

    <select class="select" bind:value={filterStatus} onchange={() => loadBugs(true)}>
      <option value="">Any status</option>
      {#each BUG_STATUSES as st}
        <option value={st}>{st}</option>
      {/each}
    </select>

    <select class="select" bind:value={filterPriority} onchange={() => loadBugs(true)}>
      <option value="">Any priority</option>
      {#each BUG_PRIORITIES as p}
        <option value={p}>{p}</option>
      {/each}
    </select>

    <label class="toggle">
      <input type="checkbox" bind:checked={unreadOnly} onchange={() => loadBugs(true)} />
      Unread
    </label>

    <input type="search" bind:value={searchText} placeholder="Search title or reporter..." class="input search-input" />
  </div>

  <div class="split-pane">
    <div class="bug-list">
      {#if visibleBugs.length === 0}
        <div class="panel empty-box">No bug reports match the active filters.</div>
      {:else}
        {#each visibleBugs as bug (bug.id)}
          <button
            class="bug-row"
            class:selected={selectedBug?.id === bug.id}
            class:unread={bug.is_unread}
            onclick={() => selectBug(bug)}
          >
            <div class="bug-row-top">
              <span class="bug-title">{bug.title}</span>
              {#if bug.is_unread}
                <span class="unread-dot">NEW</span>
              {/if}
            </div>
            <div class="bug-row-meta tnum">
              <span>{bug.mod.name}</span>
              <span>{bug.status}</span>
              <span>{bug.priority}</span>
              <span>{bug.reply_count} replies</span>
            </div>
          </button>
        {/each}
        {#if bugs.length < totalCount}
          <button class="btn load-more" onclick={() => loadBugs(false)}>
            Load More ({bugs.length} / {totalCount})
          </button>
        {/if}
      {/if}
    </div>

    <div class="panel bug-detail">
      {#if loadingDetail}
        <div class="empty-box">Loading bug thread...</div>
      {:else if !selectedBug}
        <div class="empty-box">Select a bug report from the inbox to inspect and triage it.</div>
      {:else}
        <div class="detail-header">
          <div>
            <h2>{selectedBug.title}</h2>
            <div class="detail-meta">
              <span><strong>Mod:</strong> {selectedBug.mod.name}</span>
              <span><strong>Reporter:</strong> {selectedBug.reporter.name || '(deleted)'}</span>
              {#if selectedBug.downloaded_version}
                <span>
                  <strong>Version:</strong> {selectedBug.downloaded_version.file_name}
                  {selectedBug.downloaded_version.version ?? ''}
                </span>
              {/if}
              {#if selectedBug.is_private}
                <span class="pill">Private</span>
              {/if}
              {#if selectedBug.is_locked}
                <span class="pill">Locked</span>
              {/if}
            </div>
          </div>
          {#if selectedBug.url}
            <button class="btn btn-xs" onclick={() => openUrl(selectedBug!.url)}>
              Open on Nexus
            </button>
          {/if}
        </div>

        <div class="bug-body">
          {@html renderBbcode(selectedBug.description)}
        </div>

        <div class="triage-box">
          <h3 class="panel-title">Triage</h3>
          <div class="triage-grid">
            <label>
              Status
              <select class="select" bind:value={editStatus}>
                {#each BUG_STATUSES as st}
                  <option value={st}>{st}</option>
                {/each}
              </select>
            </label>
            <label>
              Priority
              <select class="select" bind:value={editPriority}>
                {#each BUG_PRIORITIES as p}
                  <option value={p}>{p}</option>
                {/each}
              </select>
            </label>
            <label>
              Fixed Version
              <input
                type="text"
                class="input"
                bind:value={editFixedVersion}
                disabled={clearFixedVersion}
                placeholder="e.g. 1.2.1"
              />
            </label>
            <label class="toggle">
              <input type="checkbox" bind:checked={clearFixedVersion} />
              Clear fixed version
            </label>
          </div>
          <button
            class="btn btn-primary"
            onclick={() => (confirmMode = 'triage')}
            disabled={
              editStatus === selectedBug.status &&
              editPriority === selectedBug.priority &&
              !clearFixedVersion &&
              editFixedVersion.trim() === (selectedBug.fixed_version ?? '')
            }
          >
            Review Triage Changes
          </button>
        </div>

        <div class="replies-section">
          <h3 class="panel-title">Replies ({selectedBug.replies.length})</h3>
          {#each selectedBug.replies as reply (reply.id)}
            <div class="reply-card">
              <div class="reply-meta">
                <strong>{reply.author.name || '(deleted)'}</strong>
                <span>{new Date(reply.created_at).toLocaleString()}</span>
              </div>
              <div>{@html renderBbcode(reply.content)}</div>
            </div>
          {/each}
        </div>

        {#if !selectedBug.is_locked}
          <div class="reply-composer">
            <div class="composer-head">
              <h3 class="panel-title">Post Reply (BBCode)</h3>
              <select
                class="select"
                onchange={(e) => {
                  const id = Number((e.currentTarget as HTMLSelectElement).value);
                  const found = templates.find((t) => t.id === id);
                  if (found) replyText = replyText ? `${replyText}\n${found.body}` : found.body;
                  (e.currentTarget as HTMLSelectElement).value = '';
                }}
              >
                <option value="">Insert saved template...</option>
                {#each templates as t}
                  <option value={t.id}>{t.title}</option>
                {/each}
              </select>
            </div>

            <BbcodeEditor
              value={replyText}
              rows={6}
              maxLength={5000}
              placeholder="Write a public reply in BBCode..."
              onchange={(v) => (replyText = v)}
            />

            <div class="composer-actions">
              <div class="save-tpl">
                <input
                  type="text"
                  class="input"
                  bind:value={newTemplateTitle}
                  placeholder="Save reply as template title..."
                />
                <button
                  type="button"
                  class="btn"
                  onclick={saveAsTemplate}
                  disabled={!newTemplateTitle.trim() || !replyText.trim()}
                >
                  Save Template
                </button>
              </div>
              <button
                type="button"
                class="btn btn-primary"
                onclick={() => (confirmMode = 'reply')}
                disabled={!replyText.trim()}
              >
                Review &amp; Post Reply
              </button>
            </div>

            {#if templates.length > 0}
              <div class="template-list">
                {#each templates as t}
                  <span class="tpl-chip">
                    {t.title}
                    <button type="button" onclick={() => removeTemplate(t.id)}>x</button>
                  </span>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      {/if}
    </div>
  </div>

  <ConfirmWriteDialog
    open={confirmMode !== null}
    title={confirmMode === 'triage' ? 'Confirm Bug Triage Update' : 'Confirm Public Bug Reply'}
    targetLabel={selectedBug ? `${selectedBug.mod.name}: #${selectedBug.id} ${selectedBug.title}` : ''}
    endpointLabel={confirmMode === 'triage' && selectedBug ? `PATCH /v3/mod-bugs/${selectedBug.id}` : selectedBug ? `POST /v3/mod-bugs/${selectedBug.id}/replies` : ''}
    description={confirmMode === 'triage'
      ? 'This updates the bug report status, priority, or fixed version on Nexus Mods.'
      : 'Replies are posted publicly on Nexus Mods and notify the bug reporter.'}
    summaryBullets={confirmMode === 'triage' && selectedBug
      ? [
          `Status: ${selectedBug.status} -> ${editStatus}`,
          `Priority: ${selectedBug.priority} -> ${editPriority}`,
          `Fixed version: ${selectedBug.fixed_version ?? '(none)'} -> ${clearFixedVersion ? '(cleared)' : editFixedVersion.trim() || '(unchanged)'}`,
        ]
      : []}
    diffSections={confirmMode === 'reply'
      ? [{ label: 'Reply BBCode', before: '', after: replyText }]
      : []}
    busy={writeBusy}
    onConfirm={executeConfirmedWrite}
    onCancel={() => (confirmMode = null)}
  />
</section>

<style>
  .bugs-page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    height: 100%;
  }
  .filters-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .search-input {
    flex: 1;
    min-width: 160px;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-size-sm);
  }
  .split-pane {
    display: grid;
    grid-template-columns: 310px 1fr;
    gap: var(--gap);
    min-height: 500px;
  }
  .bug-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow-y: auto;
    max-height: 76vh;
  }
  .bug-row {
    text-align: left;
    padding: 7px 9px;
    border-radius: var(--r-md);
    border: 1px solid var(--border);
    background: var(--bg-card);
    cursor: pointer;
  }
  .bug-row:hover {
    background: var(--bg-hover);
  }
  .bug-row.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .bug-row.unread .bug-title {
    font-weight: 700;
  }
  .bug-row-top {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    font-size: var(--font-size-sm);
  }
  .unread-dot {
    font-size: 9.5px;
    padding: 1px 4px;
    border-radius: var(--r-sm);
    background: var(--info-soft);
    color: var(--info);
    font-weight: 700;
    flex-shrink: 0;
  }
  .bug-row-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    margin-top: 2px;
  }
  .bug-detail {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .detail-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 8px;
  }
  .detail-header h2 {
    margin: 0;
    font-size: 14px;
  }
  .detail-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 3px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .pill {
    padding: 1px 5px;
    border-radius: var(--r-sm);
    background: var(--warning-soft);
    color: var(--warning);
  }
  .bug-body {
    padding: 8px;
    border-radius: var(--r-sm);
    background: var(--bg-input);
    border: 1px solid var(--border);
    font-size: var(--font-size-sm);
  }
  .triage-box {
    border-top: 1px solid var(--border);
    padding-top: 8px;
  }
  .triage-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
    align-items: end;
    margin-bottom: 8px;
  }
  .triage-grid label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .triage-grid label.toggle {
    flex-direction: row;
    align-items: center;
    color: var(--text);
  }
  .reply-card {
    padding: 7px 9px;
    border-radius: var(--r-sm);
    background: var(--bg-input);
    border: 1px solid var(--border);
    margin-bottom: 5px;
    font-size: var(--font-size-sm);
  }
  .reply-meta {
    display: flex;
    justify-content: space-between;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    margin-bottom: 3px;
  }
  .composer-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 5px;
  }
  .composer-actions {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
    flex-wrap: wrap;
  }
  .save-tpl {
    display: flex;
    gap: 5px;
  }
  .template-list {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 6px;
  }
  .tpl-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 6px;
    border-radius: var(--r-sm);
    background: var(--bg-input);
    border: 1px solid var(--border);
    font-size: var(--font-size-xs);
  }
  .tpl-chip button {
    background: transparent;
    border: none;
    cursor: pointer;
    color: var(--text-muted);
  }
  .empty-box {
    padding: 20px;
    text-align: center;
    color: var(--text-muted);
  }
</style>
