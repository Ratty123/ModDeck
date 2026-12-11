<script lang="ts">
  import { record, type BugNotes } from '../lib/stores/workspace.svelte';
  import { searchBugs, similarReports, type BugFilter } from '../lib/bugs';
  import Tasks from '../lib/components/Tasks.svelte';
  import AiDraft from '../lib/components/AiDraft.svelte';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { onMount, tick } from 'svelte';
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
  const activityDate = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });
  function displayValue(value: string) {
    return value.charAt(0).toUpperCase() + value.slice(1).replaceAll('_', ' ');
  }

  let filterModId = $state<string>(appStore.bugFilterModId ?? '');
  let filterState = $state<string>('open');
  let filterStatus = $state<string>('');
  let filterPriority = $state<string>('');
  let unreadOnly = $state(false);
  let searchText = $state('');

  let bugs = $state<ModBug[]>([]);
  let limit = $state(60),
    version = $state(''),
    includeReplies = $state(false);
  let filters = $state<Record<string, BugFilter>>({}),
    filterName = $state('');
  let expanded = $state<'filters' | 'tools' | null>(null);
  let extraFilters = $derived(
    [
      filterPriority &&
        (filterPriority === 'not_set' ? 'No priority' : displayValue(filterPriority) + ' priority'),
      version && 'v' + version,
      includeReplies && 'Searching replies',
    ].filter(Boolean),
  );
  let filterCount = $derived(extraFilters.length + (filterStatus ? 1 : 0));
  let filtering = $derived(
    filterCount || filterModId || filterState !== 'open' || unreadOnly || searchText.trim(),
  );
  let notes = $state<Record<string, BugNotes>>({});
  let selectedIds = $state<string[]>([]),
    bulkStatus = $state(''),
    bulkPriority = $state(''),
    bulkVersion = $state(''),
    bulkOpen = $state(false);
  let relatedId = $state(''),
    documentation = $state(''),
    notesLoaded = $state(false);
  let selectedBug = $state<ModBugWithReplies | null>(null);
  let similar = $derived(selectedBug ? similarReports(selectedBug, bugs) : []);
  let thread = $derived(
    selectedBug
      ? [selectedBug.title, selectedBug.description, ...selectedBug.replies.map((r) => r.content)].join('\n')
      : '',
  );
  let publicBugs = $derived(
    bugs
      .filter((b) => !b.is_private)
      .map((b) => '#' + b.id + ' ' + b.mod.name + ' · ' + b.title + ' ' + b.description)
      .join('\n'),
  );
  let versions = $derived([
    ...new Set(bugs.flatMap((b) => (b.downloaded_version?.version ? [b.downloaded_version.version] : []))),
  ]);
  let loadId = 0,
    detailId = 0;
  let loadingList = $state(false);

  let loadingDetail = $state(false);
  let detailPane = $state<HTMLElement>();
  let lastRow: HTMLButtonElement | undefined;

  let editStatus = $state('new');
  let editPriority = $state('not_set');
  let editFixedVersion = $state('');
  let clearFixedVersion = $state(false);

  let replyText = $state('');
  let templates = $state<ReplyTemplate[]>([]);
  let newTemplateTitle = $state('');

  let confirmMode = $state<'triage' | 'reply' | null>(null);
  let writeBusy = $state(false);

  let visibleBugs = $derived(searchBugs(bugs, searchText, version));
  let checked = $derived(visibleBugs.filter((b) => selectedIds.includes(b.id)));
  function put(changes: Partial<BugNotes>) {
    if (!selectedBug || !notesLoaded) return;
    const id = selectedBug.id;
    notes[id] = { ...(notes[id] ?? { draft: '', notes: '', related: [] }), ...changes };
    void record('bugNotes', id, notes[id]);
  }
  function draft(text: string) {
    replyText = text;
    put({ draft: text });
  }
  function link(id: string) {
    id = id.trim();
    if (!/^[a-zA-Z0-9_-]+$/.test(id) || !selectedBug || id === selectedBug.id) return;
    const linked = notes[selectedBug.id]?.related ?? [];
    const from = selectedBug.id;
    const remove = linked.includes(id);
    put({ related: remove ? linked.filter((x) => x !== id) : [...linked, id] });
    const other = notes[id] ?? { draft: '', notes: '', related: [] };
    notes[id] = {
      ...other,
      related: remove ? other.related.filter((x) => x !== from) : [...new Set([...other.related, from])],
    };
    void record('bugNotes', id, notes[id]);
    relatedId = '';
  }
  async function storeFilter() {
    const key = filterName.trim();
    if (!key) return;
    filters[key] = {
      mod: filterModId,
      state: filterState,
      status: filterStatus,
      priority: filterPriority,
      unread: unreadOnly,
      version,
      query: searchText,
      replies: includeReplies,
    };
    await record('bugFilters', key, filters[key]);
  }
  function applyFilter(key: string) {
    const f = filters[key];
    if (!f) return;
    filterName = key;
    filterModId = f.mod;
    filterState = f.state;
    filterPriority = f.priority;
    filterStatus = f.status;
    unreadOnly = f.unread;
    version = f.version;
    searchText = f.query;
    includeReplies = f.replies;
    void loadBugs();
  }
  function resetFilters() {
    filterModId = '';
    filterState = 'open';
    filterPriority = '';
    filterStatus = '';
    unreadOnly = false;
    version = '';
    searchText = '';
    includeReplies = false;
    filterName = '';
    void loadBugs();
  }
  async function loadBugs() {
    const request = ++loadId;
    loadingList = true;
    selectedIds = [];
    limit = 60;
    try {
      const res = await api.listBugs(
        {
          mod_id: filterModId || null,
          state: filterStatus ? null : filterState || null,
          status: filterStatus || null,
          priority: filterPriority || null,
          sort: 'last_activity',
        },
        unreadOnly,
        includeReplies,
      );
      if (request !== loadId) return;
      bugs = res.bugs;
      await appStore.refreshRateLimits();
      void appStore.refreshActivity();
    } catch (e) {
      if (request === loadId) appStore.setError(e);
    } finally {
      if (request === loadId) loadingList = false;
    }
  }
  async function selectBug(bug: Pick<ModBug, 'id'>, row?: HTMLButtonElement) {
    const request = ++detailId;
    if (row) lastRow = row;
    loadingDetail = true;
    relatedId = '';
    documentation = '';
    selectedBug = null;
    await tick();
    lastRow?.scrollIntoView?.({ block: 'nearest' });
    detailPane?.focus({ preventScroll: true });
    try {
      const detail = await api.getBugDetail(bug.id);
      if (request !== detailId) return;
      selectedBug = detail;
      editStatus = detail.status;
      editPriority = detail.priority;
      editFixedVersion = detail.fixed_version ?? '';
      replyText = notes[detail.id]?.draft ?? '';
      clearFixedVersion = false;
      bugs = bugs.map((b) => (b.id === bug.id ? { ...b, is_unread: false } : b));
      void appStore.refreshActivity();
    } catch (e) {
      appStore.setError(e);
    } finally {
      if (request === detailId) loadingDetail = false;
    }
  }
  async function closeReport() {
    ++detailId;
    selectedBug = null;
    loadingDetail = false;
    await tick();
    lastRow?.focus();
    lastRow?.scrollIntoView?.({ block: 'nearest' });
  }
  async function loadDocs() {
    const m = selectedBug?.mod;
    if (!m) return;
    try {
      const d = await api.loadModText(m.id, m.game.domain_name, m.game_scoped_id);
      if (m.id === selectedBug?.mod.id)
        documentation = d.remote_description || d.remote_summary || 'No documentation found.';
    } catch (e) {
      appStore.setError(e);
    }
  }
  async function triageMany() {
    writeBusy = true;
    try {
      const targets = [...checked];
      for (const b of targets) {
        const changed = await api.updateBug({
          bugId: b.id,
          modId: b.mod.id,
          status: bulkStatus || null,
          priority: bulkPriority || null,
          fixedVersion: bulkVersion.trim() || null,
        });
        selectedIds = selectedIds.filter((id) => id !== b.id);
        bugs = bugs.map((item) => (item.id === b.id ? { ...item, ...changed } : item));
        if (selectedBug?.id === b.id) {
          selectedBug = { ...selectedBug, ...changed };
          editStatus = changed.status;
          editPriority = changed.priority;
          editFixedVersion = changed.fixed_version ?? '';
        }
      }
      appStore.pushToast('success', 'Updated ' + targets.length + ' reports.');
      await loadBugs();
    } catch (e) {
      appStore.setError(e);
    } finally {
      writeBusy = false;
      bulkOpen = false;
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
        draft('');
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
    const target = appStore.bugTarget;
    appStore.bugTarget = null;
    void Promise.all([api.records<BugNotes>('bugNotes'), api.records<BugFilter>('bugFilters')])
      .then(([n, f]) => {
        notes = n;
        filters = f;
        notesLoaded = true;
        if (target) void selectBug({ id: target });
      })
      .catch((e) => appStore.setError(e));
    void loadBugs();
    void loadTemplates();
  });
</script>

<section class="bugs-page">
  <header class="page-heading">
    <h1>Bug Inbox</h1>
    <div class="flow">
      <button
        class="btn"
        aria-expanded={expanded === 'tools'}
        aria-controls="inbox-tools"
        onclick={() => (expanded = expanded === 'tools' ? null : 'tools')}>AI tools</button
      >
      <button class="btn" onclick={() => loadBugs()} disabled={loadingList}>
        {loadingList ? 'Loading...' : 'Refresh inbox'}
      </button>
    </div>
  </header>

  <div class="controls">
    <div id="inbox-tools" hidden={expanded !== 'tools'}>
      <div class="panel stack">
        <p class="dim">Analyze public reports from the loaded inbox. Private reports are excluded.</p>
        <div class="flow tools">
          <AiDraft
            acceptLabel="Save FAQ as reusable block"
            accept={async (value) => {
              try {
                await api.saveReusableBlock(
                  null,
                  'faq-' + Date.now(),
                  'FAQ · ' + new Date().toLocaleDateString(),
                  value,
                );
                appStore.pushToast('success', 'FAQ saved in Reusable Blocks.');
              } catch (e) {
                appStore.setError(e);
              }
            }}
            label="Generate FAQ"
            instruction="Group recurrent problems from these public reports. Draft a BBCode FAQ. Mark unverified solutions explicitly."
            context={publicBugs}
          />
          <AiDraft
            label="Find duplicates with AI"
            instruction="Identify likely duplicate reports by mod. Cite each report ID and supporting evidence. Do not change their status."
            context={publicBugs}
          />
        </div>
      </div>
    </div>

    <div class="filters-bar">
      <input
        type="search"
        bind:value={searchText}
        aria-label="Search reports"
        placeholder="Search reports, names, IDs..."
        class="input search-input"
      />
      <select
        class="select mod-input"
        aria-label="Filter by mod"
        title={appStore.mods.find((m) => m.id === filterModId)?.name}
        bind:value={filterModId}
        onchange={() => loadBugs()}
      >
        <option value="">All mods</option>
        {#each appStore.modsForPicker(filterModId) as m}
          <option value={m.id}>{m.name} ({m.game_domain})</option>
        {/each}
      </select>
      {#if filterStatus}
        <button
          class="btn"
          aria-label={'Clear status filter ' + displayValue(filterStatus)}
          onclick={() => {
            filterStatus = '';
            void loadBugs();
          }}
        >
          {displayValue(filterStatus)} ×
        </button>
      {:else}
        <select class="select" aria-label="Report state" bind:value={filterState} onchange={() => loadBugs()}>
          <option value="">Open + closed</option>
          <option value="open">Open only</option>
          <option value="closed">Closed only</option>
        </select>
      {/if}
      <label class="toggle">
        <input type="checkbox" bind:checked={unreadOnly} onchange={() => loadBugs()} />
        Unread
      </label>
      <button
        class="btn"
        aria-expanded={expanded === 'filters'}
        aria-controls="inbox-filters"
        onclick={() => (expanded = expanded === 'filters' ? null : 'filters')}
      >
        Filters{filterCount ? ' (' + filterCount + ')' : ''}
      </button>
    </div>
    <div id="inbox-filters" hidden={expanded !== 'filters'}>
      <div class="panel stack">
        <div class="flow choice-row">
          <label
            >Status
            <select class="select" bind:value={filterStatus} onchange={() => loadBugs()}>
              <option value="">Any status</option>
              {#each BUG_STATUSES as st}
                <option value={st}>{displayValue(st)}</option>
              {/each}
            </select>
          </label>
          <label
            >Priority
            <select class="select" bind:value={filterPriority} onchange={() => loadBugs()}>
              <option value="">Any priority</option>
              {#each BUG_PRIORITIES as p}
                <option value={p}>{displayValue(p)}</option>
              {/each}
            </select>
          </label>
          <label
            >Affected version
            <select class="select" bind:value={version}>
              <option value="">All versions</option>
              {#if version && !versions.includes(version)}
                <option value={version}>v{version}</option>
              {/if}
              {#each versions as v}<option value={v}>v{v}</option>{/each}
            </select>
          </label>
          <button class="btn" onclick={resetFilters}>Reset filters</button>
        </div>
        <div class="flow">
          <label class="toggle">
            <input type="checkbox" bind:checked={includeReplies} onchange={() => loadBugs()} />
            Search replies
          </label>
          <span class="dim"
            >Uses one Nexus request per uncached thread with replies. Reports stay unread.</span
          >
        </div>
        <div class="flow saved-search">
          <select
            class="select"
            aria-label="Saved filters"
            onchange={(e) => {
              applyFilter(e.currentTarget.value);
              e.currentTarget.value = '';
            }}
          >
            <option value="">Saved searches</option>
            {#each Object.keys(filters) as key}<option>{key}</option>{/each}
          </select>
          <input class="input" placeholder="Search name" aria-label="Search name" bind:value={filterName} />
          <button class="btn" onclick={storeFilter} disabled={!filterName.trim()}>Save filter</button>
          {#if Object.hasOwn(filters, filterName)}
            <button
              class="btn"
              onclick={() => {
                delete filters[filterName];
                void record('bugFilters', filterName, null);
                filterName = '';
              }}>Delete filter</button
            >
          {/if}
        </div>
      </div>
    </div>
    {#if checked.length}
      <div class="panel flow bulk">
        <strong>{checked.length} selected</strong>
        <select aria-label="Bulk status" class="select" bind:value={bulkStatus}>
          <option value="">Keep status</option>
          {#each BUG_STATUSES as s}<option value={s}>{displayValue(s)}</option>{/each}
        </select>
        <select aria-label="Bulk priority" class="select" bind:value={bulkPriority}>
          <option value="">Keep priority</option>
          {#each BUG_PRIORITIES as p}<option value={p}>{displayValue(p)}</option>{/each}
        </select>
        <input
          class="input"
          placeholder="Fixed version"
          aria-label="Bulk fixed version"
          bind:value={bulkVersion}
        />
        <button
          class="btn btn-primary"
          disabled={writeBusy || (!bulkStatus && !bulkPriority && !bulkVersion.trim())}
          onclick={() => (bulkOpen = true)}>Review bulk changes</button
        >
        <button class="btn" disabled={writeBusy} onclick={() => (selectedIds = [])}>Clear selection</button>
      </div>
    {/if}
  </div>

  <div class="split-pane" class:reading={selectedBug || loadingDetail}>
    <section class="panel bug-list" aria-label="Bug reports" aria-busy={loadingList}>
      <div class="list-head">
        <input
          type="checkbox"
          aria-label="Select all matches"
          title="Select all matches"
          disabled={!visibleBugs.length || loadingList || !notesLoaded || writeBusy}
          checked={checked.length > 0 && checked.length === visibleBugs.length}
          indeterminate={checked.length > 0 && checked.length < visibleBugs.length}
          onchange={(e) => (selectedIds = e.currentTarget.checked ? visibleBugs.map((b) => b.id) : [])}
        />
        <div class="row-layout">
          <strong aria-live="polite">
            {loadingList
              ? 'Loading reports...'
              : visibleBugs.length + (visibleBugs.length === 1 ? ' report' : ' reports')}
          </strong>
          <span>Mod</span><span class="wide-only">Reporter</span>
          <span>Status</span><span>Priority</span><span>Replies</span>
          <span class="wide-only">Last activity</span>
        </div>
      </div>
      {#if expanded !== 'filters' && extraFilters.length}
        <div class="applied-filters dim">
          {extraFilters.join(' · ')}
        </div>
      {/if}

      {#if !visibleBugs.length && !loadingList}
        <div class="empty-box">
          {#if filtering}
            <p>No reports match your filters.</p>
            <button class="btn" onclick={resetFilters}>Reset filters</button>
          {:else}
            <p>No open bug reports.</p>
          {/if}
        </div>
      {:else}
        {#each visibleBugs.slice(0, limit) as bug (bug.id)}
          {@const activity = Date.parse(bug.last_activity_at)}
          <div class="bug-row" class:selected={selectedBug?.id === bug.id} class:unread={bug.is_unread}>
            <input
              type="checkbox"
              aria-label={'Select #' + bug.id}
              bind:group={selectedIds}
              value={bug.id}
              disabled={loadingList || writeBusy || !notesLoaded}
            />
            <button
              class="row-layout"
              disabled={!notesLoaded || writeBusy}
              aria-current={selectedBug?.id === bug.id ? 'true' : undefined}
              onclick={(e) => selectBug(bug, e.currentTarget)}
            >
              <span class="bug-subject">
                {#if bug.is_unread}<span class="unread-dot" role="img" aria-label="Unread"></span>{/if}
                <span class="bug-title" title={bug.title}>{bug.title}</span>
              </span>
              <span class="mod-name" title={bug.mod.name}>{bug.mod.name}</span>
              <span class="wide-only reporter" title={bug.reporter.name}
                >{bug.reporter.name || '(deleted)'}</span
              >
              <span>{displayValue(bug.status)}</span>
              <span class:caution={bug.priority === 'high'}>
                {bug.priority === 'not_set' ? 'No priority' : displayValue(bug.priority)}
                {#if bug.priority !== 'not_set'}<span class="compact-only"> priority</span>{/if}
              </span>
              <span class="tnum"
                >{bug.reply_count}<span class="compact-only">
                  {bug.reply_count === 1 ? ' reply' : ' replies'}</span
                ></span
              >
              <span class="wide-only tnum"
                >{Number.isFinite(activity) ? activityDate.format(activity) : ''}</span
              >
            </button>
          </div>
        {/each}
        {#if visibleBugs.length > limit}
          <button class="btn load-more" onclick={() => (limit += 60)}
            >Show more ({limit} / {visibleBugs.length})</button
          >
        {/if}
      {/if}
    </section>

    {#if selectedBug || loadingDetail}
      <article
        class="panel bug-detail"
        bind:this={detailPane}
        tabindex="-1"
        aria-label="Bug report"
        aria-busy={loadingDetail}
      >
        <div class="detail-controls flow">
          <button class="btn" onclick={closeReport} disabled={writeBusy}>Back to inbox</button>
          {#if selectedBug}
            <span class="dim tnum">#{selectedBug.id}</span>
            {#if selectedBug.is_private}<span class="pill">Private</span>{/if}
            {#if selectedBug.is_locked}<span class="pill">Locked</span>{/if}
            {#if selectedBug.url}
              <button class="btn nexus" onclick={() => openUrl(selectedBug!.url)}>Open on Nexus</button>
            {/if}
          {/if}
        </div>
        {#if loadingDetail}
          <div class="empty-box">Loading bug thread...</div>
        {:else if selectedBug}
          <div class="detail-scroll">
            <header>
              <h2>{selectedBug.title}</h2>
              <div class="detail-meta">
                <span>{selectedBug.mod.name}</span>
                <span>Reported by {selectedBug.reporter.name || '(deleted)'}</span>
                {#if selectedBug.downloaded_version}
                  <span
                    >{selectedBug.downloaded_version.file_name}
                    {selectedBug.downloaded_version.version ?? ''}</span
                  >
                {/if}
              </div>
            </header>
            <div class="bug-body">{@html renderBbcode(selectedBug.description)}</div>

            <div class="triage-box stack">
              <div class="flow">
                <h3>Triage</h3>
                {#if selectedBug.fixed_version || editFixedVersion || clearFixedVersion}
                  <label class="toggle">
                    <input type="checkbox" bind:checked={clearFixedVersion} />
                    Clear fixed version
                  </label>
                {/if}
                <button
                  class="btn review-triage"
                  onclick={() => (confirmMode = 'triage')}
                  disabled={editStatus === selectedBug.status &&
                    editPriority === selectedBug.priority &&
                    !clearFixedVersion &&
                    editFixedVersion.trim() === (selectedBug.fixed_version ?? '')}
                >
                  Review triage changes
                </button>
              </div>
              <div class="flow choice-row">
                <label
                  >Status
                  <select class="select" bind:value={editStatus}>
                    {#each BUG_STATUSES as st}
                      <option value={st}>{displayValue(st)}</option>
                    {/each}
                  </select>
                </label>
                <label
                  >Priority
                  <select class="select" bind:value={editPriority}>
                    {#each BUG_PRIORITIES as p}
                      <option value={p}>{displayValue(p)}</option>
                    {/each}
                  </select>
                </label>
                <label
                  >Fixed version
                  <input
                    type="text"
                    class="input"
                    bind:value={editFixedVersion}
                    disabled={clearFixedVersion}
                    placeholder="e.g. 1.2.1"
                  />
                </label>
              </div>
            </div>
            {#key selectedBug.id}
              <details>
                <summary
                  >Private notes, tasks &amp; related reports
                  {#if similar.length}<span class="dim">
                      · {similar.length} possible {similar.length === 1 ? 'duplicate' : 'duplicates'}</span
                    >{/if}
                </summary>
                <div class="stack support">
                  <textarea
                    class="textarea"
                    rows="3"
                    placeholder="Local investigation notes"
                    aria-label="Local investigation notes"
                    value={notes[selectedBug.id]?.notes ?? ''}
                    oninput={(e) => put({ notes: e.currentTarget.value })}
                  ></textarea>
                  <h3>Follow-ups</h3>
                  <Tasks
                    modId={selectedBug.mod.id}
                    bugId={selectedBug.id}
                    title={'Follow up on #' + selectedBug.id + ' ' + selectedBug.title}
                  />
                  <h3>Related reports</h3>
                  <div class="flow">
                    <input
                      class="input"
                      placeholder="Related report ID"
                      aria-label="Related report ID"
                      bind:value={relatedId}
                    />
                    <button class="btn" disabled={!relatedId.trim()} onclick={() => link(relatedId)}
                      >Toggle link</button
                    >
                  </div>
                  {#each notes[selectedBug.id]?.related ?? [] as id}
                    <div class="flow">
                      <button class="btn" onclick={() => selectBug({ id })}>Open #{id}</button>
                      <button class="btn" onclick={() => link(id)}>Unlink</button>
                    </div>
                  {/each}
                  {#if similar.length}
                    <h3>Possible duplicates</h3>
                    {#each similar as b}
                      <div class="flow">
                        <button class="btn related" onclick={() => selectBug(b)}>#{b.id} {b.title}</button>
                        <button class="btn" onclick={() => link(b.id)}
                          >{notes[selectedBug.id]?.related.includes(b.id) ? 'Unlink' : 'Link'}</button
                        >
                      </div>
                    {/each}
                  {/if}
                </div>
              </details>
            {/key}

            {#if selectedBug.replies.length}
              <section class="stack">
                <h3>Replies ({selectedBug.replies.length})</h3>
                {#each selectedBug.replies as reply (reply.id)}
                  <div class="reply-card">
                    <div class="reply-meta">
                      <strong>{reply.author.name || '(deleted)'}</strong>
                      <span>{new Date(reply.created_at).toLocaleString()}</span>
                    </div>
                    <div class="bug-body">{@html renderBbcode(reply.content)}</div>
                  </div>
                {/each}
              </section>
            {/if}

            {#if !selectedBug.is_locked}
              <section class="reply-composer stack">
                <div class="flow composer-head">
                  <h3>Public reply</h3>
                  {#if templates.length}
                    <select
                      class="select"
                      aria-label="Insert saved template"
                      onchange={(e) => {
                        const id = Number(e.currentTarget.value);
                        const found = templates.find((t) => t.id === id);
                        if (found) draft([replyText, found.body].filter(Boolean).join('\n'));
                        e.currentTarget.value = '';
                      }}
                    >
                      <option value="">Insert saved template...</option>
                      {#each templates as t}
                        <option value={t.id}>{t.title}</option>
                      {/each}
                    </select>
                  {/if}
                </div>
                {#key selectedBug.id}
                  <BbcodeEditor
                    value={replyText}
                    rows={6}
                    maxLength={5000}
                    placeholder="Write a public reply in BBCode..."
                    onchange={draft}
                  />
                  <div class="flow composer-actions">
                    <span class="dim">Drafts save locally for each report.</span>
                    <button
                      type="button"
                      class="btn btn-primary"
                      onclick={() => (confirmMode = 'reply')}
                      disabled={!replyText.trim()}
                    >
                      Review &amp; post reply
                    </button>
                  </div>
                  <details>
                    <summary>Reply templates &amp; AI assistance</summary>
                    <div class="stack support">
                      <div class="flow">
                        <input
                          type="text"
                          class="input grow"
                          aria-label="Template title"
                          bind:value={newTemplateTitle}
                          placeholder="Template title"
                        />
                        <button
                          type="button"
                          class="btn"
                          onclick={saveAsTemplate}
                          disabled={!newTemplateTitle.trim() || !replyText.trim()}
                        >
                          Save reply as template
                        </button>
                      </div>
                      {#each templates as t}
                        <div class="flow">
                          <span class="grow">{t.title}</span>
                          <button
                            type="button"
                            class="btn"
                            aria-label={'Remove template ' + t.title}
                            onclick={() => removeTemplate(t.id)}>Remove</button
                          >
                        </div>
                      {/each}
                      <div class="flow tools">
                        {#if !documentation}
                          <button class="btn" onclick={loadDocs}
                            >Load published documentation for AI reply</button
                          >
                        {:else}
                          <AiDraft
                            label="Suggest reply from documentation"
                            instruction="Draft a short BBCode support reply using the documentation. Do not invent fixes. Ask for missing information."
                            context={thread + '\nDocumentation\n' + documentation}
                            accept={draft}
                          />
                        {/if}
                      </div>
                    </div>
                  </details>
                {/key}
              </section>
            {/if}
          </div>
        {/if}
      </article>
    {/if}
  </div>

  <ConfirmWriteDialog
    open={bulkOpen}
    title="Review bulk triage"
    description="Only the specified fields will change. Completed reports are removed from the selection."
    endpointLabel="PATCH /v3/mod-bugs"
    summaryBullets={checked.map(
      (b) =>
        b.mod.name +
        ' #' +
        b.id +
        ' ' +
        b.title +
        ' · ' +
        [
          bulkStatus ? b.status + ' to ' + bulkStatus : '',
          bulkPriority ? b.priority + ' to ' + bulkPriority : '',
          bulkVersion ? 'fixed in ' + bulkVersion : '',
        ]
          .filter(Boolean)
          .join(', '),
    )}
    onCancel={() => (bulkOpen = false)}
    onConfirm={triageMany}
    busy={writeBusy}
  />
  <ConfirmWriteDialog
    open={confirmMode !== null}
    title={confirmMode === 'triage' ? 'Confirm Bug Triage Update' : 'Confirm Public Bug Reply'}
    targetLabel={selectedBug ? `${selectedBug.mod.name}: #${selectedBug.id} ${selectedBug.title}` : ''}
    endpointLabel={confirmMode === 'triage' && selectedBug
      ? `PATCH /v3/mod-bugs/${selectedBug.id}`
      : selectedBug
        ? `POST /v3/mod-bugs/${selectedBug.id}/replies`
        : ''}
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
    diffSections={confirmMode === 'reply' ? [{ label: 'Reply BBCode', before: '', after: replyText }] : []}
    busy={writeBusy}
    onConfirm={executeConfirmedWrite}
    onCancel={() => (confirmMode = null)}
  />
</section>

<style>
  .bugs-page {
    container: inbox / inline-size;
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    height: 100%;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .controls {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    flex: none;
  }
  #inbox-tools {
    max-height: 36vh;
    overflow: auto;
  }
  .controls .btn[aria-expanded='true'],
  .page-heading .btn[aria-expanded='true'] {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .filters-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .search-input {
    flex: 1 1 210px;
  }
  .mod-input {
    flex: 1 1 165px;
    max-width: max(36%, min(390px, 100%));
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--font-size-sm);
    cursor: pointer;
  }
  input[type='checkbox'] {
    margin: 0;
    width: 15px;
    height: 15px;
    flex: none;
    accent-color: var(--accent);
    cursor: pointer;
  }
  .choice-row {
    align-items: flex-end;
    gap: 10px;
  }
  .choice-row label {
    flex: 1 1 130px;
  }
  .choice-row label:first-child {
    flex-basis: 152px;
  }
  .saved-search,
  .support,
  .reply-composer {
    padding-top: var(--gap);
    border-top: 1px solid var(--border);
  }
  .saved-search :is(.input, .select) {
    flex: 1 1 180px;
  }
  .controls p {
    margin: 0;
  }
  .tools :global(.panel) {
    flex: 1 0 100%;
  }
  .bulk {
    background: var(--accent-soft);
    padding-block: 9px;
  }
  .bulk .input {
    width: max(104px, 7rem);
  }
  .split-pane {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    gap: var(--gap);
    min-height: min(240px, 30vh);
  }
  .split-pane.reading {
    grid-template-columns: max(270px, 32%) minmax(0, 1fr);
  }
  .bug-list {
    container: reports / inline-size;
    padding: 0;
    overflow: auto;
    scrollbar-gutter: stable;
  }
  .list-head,
  .bug-row {
    display: grid;
    grid-template-columns: 15px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    padding-inline: 14px;
    border-bottom: 1px solid var(--border);
  }
  .list-head {
    position: sticky;
    top: 0;
    z-index: 1;
    min-height: calc(var(--ctrl-h) + 18px);
    background: var(--bg-elevated);
    font-weight: 600;
  }
  .list-head strong {
    color: var(--text);
    font-size: var(--font-size);
  }
  .applied-filters {
    padding: 8px 14px;
    border-bottom: 1px solid var(--border);
  }
  .bug-row {
    scroll-margin-block-start: calc(var(--ctrl-h) + 18px);
  }
  .bug-row:hover {
    background: var(--bg-hover);
  }
  .bug-row.selected {
    box-shadow: inset 3px 0 var(--accent);
    background: var(--accent-soft);
  }
  .row-layout {
    display: grid;
    grid-template-columns: minmax(0, 1.65fr) minmax(0, 1fr) 9em 6em 4em;
    align-items: center;
    gap: 14px;
    min-width: 0;
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }
  button.row-layout {
    text-align: left;
    cursor: pointer;
    padding: 13px 0;
    border: 0;
    background: transparent;
  }
  button.row-layout:focus-visible {
    outline-offset: -2px;
  }
  .bug-subject {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-size: var(--font-size);
    font-weight: 500;
    color: var(--text);
  }
  .bug-title,
  .mod-name {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .unread .bug-title {
    font-weight: 700;
  }
  .unread-dot {
    align-self: flex-start;
    width: 7px;
    height: 7px;
    margin-top: 0.45em;
    flex-shrink: 0;
    background: var(--accent);
    border-radius: 50%;
  }
  .compact-only,
  .wide-only {
    display: none;
  }
  .load-more {
    display: flex;
    margin: 12px auto;
  }
  .bug-detail {
    container: report / inline-size;
    display: flex;
    flex-direction: column;
    padding: 0;
    min-height: 0;
  }
  .detail-controls {
    padding: 9px 14px;
    border-bottom: 1px solid var(--border);
  }
  .nexus,
  .review-triage {
    margin-left: auto;
  }
  .detail-scroll {
    overflow: auto;
    padding: clamp(14px, 2.6cqi, 24px);
  }
  .detail-scroll > * + * {
    margin-top: var(--gap);
  }
  .detail-scroll :is(h2, h3) {
    font-size: var(--font-size-h2);
    font-weight: 600;
    margin: 0;
  }
  .detail-scroll h2 {
    font-size: calc(var(--font-size-h2) + 3px);
  }
  .detail-meta,
  .reply-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }
  .detail-meta {
    margin-top: 5px;
  }
  .pill {
    padding: 2px 6px;
    border-radius: var(--r-sm);
    background: var(--warning-soft);
    color: var(--warning);
    font-size: var(--font-size-sm);
  }
  .bug-body {
    line-height: 1.6;
    overflow: auto;
  }
  .triage-box,
  .reply-card {
    padding: var(--pad-card);
    border-radius: var(--r-md);
    background: var(--bg-elevated);
  }
  .support {
    margin-top: 8px;
  }
  .support .btn,
  .tools :global(.btn) {
    height: auto;
    min-height: var(--ctrl-h);
    max-width: 100%;
    white-space: normal;
    padding-block: 4px;
  }
  .support .related {
    flex: 1 1 200px;
    justify-content: start;
    text-align: left;
  }
  .reply-meta {
    margin-bottom: 5px;
  }
  .reply-meta strong {
    color: var(--text);
  }
  .composer-head,
  .composer-actions,
  .reply-meta {
    justify-content: space-between;
  }
  .composer-head .select {
    max-width: min(280px, 100%);
  }
  .empty-box {
    text-align: center;
    padding: 28px 14px;
    color: var(--text-muted);
  }
  @container inbox (min-width: 1800px) {
    .split-pane.reading {
      grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    }
  }
  @container reports (min-width: max(1270px, 75rem)) {
    .row-layout {
      grid-template-columns: minmax(0, 1.65fr) minmax(0, 1fr) minmax(10em, 0.55fr) 10em 7em 5em 14em;
    }
    .wide-only {
      display: block;
    }
    .reporter {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }
  @container reports (max-width: max(700px, 43rem)) {
    .row-layout {
      display: flex;
      flex-wrap: wrap;
      gap: 5px 12px;
    }
    .bug-subject,
    .mod-name {
      flex-basis: 100%;
    }
    .list-head .row-layout span {
      display: none;
    }
    .compact-only {
      display: inline;
    }
    .bug-row {
      align-items: start;
    }
    .bug-row input {
      margin-top: 15px;
    }
  }
  @container inbox (max-width: max(740px, 47rem)) {
    .bulk {
      padding-inline: 10px;
      gap: 5px;
    }
    .bulk .btn {
      padding-inline: 6px;
    }
    .split-pane.reading {
      grid-template-columns: minmax(0, 1fr);
    }
    .reading .bug-list,
    .page-heading:has(~ .reading),
    .controls:has(+ .reading) {
      display: none;
    }
  }
  @container inbox (max-width: 40rem) {
    .search-input,
    .mod-input {
      flex-basis: 40%;
      max-width: none;
    }
    .filters-bar .btn:last-child {
      margin-left: auto;
    }
  }
</style>
