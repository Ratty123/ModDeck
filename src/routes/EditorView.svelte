<script lang="ts">
  import { onMount } from 'svelte';
  import { workspace } from '../lib/stores/workspace.svelte';
  import AuthorTools from '../lib/components/AuthorTools.svelte';
  import { expand, mergeText, validatePage } from '../lib/bbcode/authoring';
  import type { TextBase } from '../lib/types/ipc';
  import { api } from '../lib/api/commands';
  import { applyReusableBlockReplacement } from '../lib/bbcode/blocks';
  import { computeLineDiff } from '../lib/bbcode/diff';
  import BbcodeEditor from '../lib/components/BbcodeEditor.svelte';
  import ConfirmWriteDialog from '../lib/components/ConfirmWriteDialog.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type { DescriptionHistoryEntry, LoadedModText, ReusableBlock } from '../lib/types/ipc';

  let selectedModId = $state(appStore.selectedMod?.id ?? '');
  let loaded = $state<LoadedModText | null>(null);
  let loading = $state(false);

  let summaryDraft = $state('');
  let descriptionDraft = $state('');
  let draftSavedText = $state('');
  let autosaveTimer: ReturnType<typeof setTimeout> | null = null;

  let history = $state<DescriptionHistoryEntry[]>([]);
  let blocks = $state<ReusableBlock[]>([]);
  let tab = $state<'editor' | 'history' | 'blocks'>('editor');
  let toolsOpen = $state(false);

  let editingBlockId = $state<number | null>(null);
  let blockSlug = $state('');
  let blockTitle = $state('');
  let blockContent = $state('');
  let prevBlockContentForReplace = $state('');

  interface BlockTargetPreview {
    modId: string;
    modName: string;
    oldDescription: string;
    oldSummary: string;
    newDescription: string;
    selected: boolean;
  }
  let rolloutPreviews = $state<BlockTargetPreview[]>([]);
  let rolloutBusy = $state(false);
  let confirmPublishOpen = $state(false);
  let confirmRolloutOpen = $state(false);
  let publishBusy = $state(false);

  let selectedModObj = $derived(appStore.mods.find((m) => m.id === selectedModId) ?? null);
  let base = $state<TextBase>({ summary: '', description: '' });
  let conflict = $state<{ live: TextBase; local: TextBase; merged: TextBase; overlap: boolean } | null>(null);
  let draftStamp = $state<string | undefined>();
  let blockMode = $state<'append' | 'prepend' | 'replace'>('append');
  let findText = $state('');
  function resolve(text: string) {
    return selectedModObj
      ? expand(
          text,
          { name: selectedModObj.name, version: loaded?.version || selectedModObj.version },
          workspace.projects[selectedModId]?.variables,
        )
      : text;
  }
  let finalSummary = $derived(resolve(summaryDraft).trim().replace(/\s+/g, ' '));
  let finalDescription = $derived(resolve(descriptionDraft));
  let checks = $derived(validatePage(finalDescription));
  let collapsedSummaryLen = $derived(Array.from(finalSummary).length);
  let summaryChanged = $derived(!!loaded && finalSummary !== (loaded.remote_summary ?? '').trim());
  let descriptionChanged = $derived(!!loaded && finalDescription !== (loaded.remote_description ?? ''));
  let unknown = $derived(/\{\{[\w-]+\}\}/.test(finalSummary + finalDescription));
  let publishDisabled = $derived(
    unknown ||
      !!conflict ||
      publishBusy ||
      (!summaryChanged && !descriptionChanged) ||
      (summaryChanged && (collapsedSummaryLen === 0 || collapsedSummaryLen > 350)) ||
      (descriptionChanged && !finalDescription.trim()),
  );

  function checkMerge(live: TextBase) {
    if (base.summary === live.summary && base.description === live.description) return false;
    const local = { summary: summaryDraft, description: descriptionDraft };
    conflict = { live, local, ...mergeText(base, local, live) };
    return true;
  }
  function applyMerge() {
    if (!conflict || !loaded) return;
    summaryDraft = conflict.merged.summary;
    descriptionDraft = conflict.merged.description;
    base = conflict.live;
    loaded.remote_summary = base.summary;
    loaded.remote_description = base.description;
    conflict = null;
    scheduleAutosave();
  }
  async function loadCurrentMod() {
    const m = selectedModObj;
    if (!m) return;
    workspace.editing = m.id;
    loading = true;
    loaded = null;
    conflict = null;
    history = [];
    try {
      await flush();
      const res = await api.loadModText(m.id, m.game_domain, m.game_scoped_id);
      if (m.id !== selectedModId) return;
      loaded = res;
      draftStamp = res.draft?.updated_at;
      base = {
        summary: res.draft?.base_summary ?? res.remote_summary ?? '',
        description: res.draft?.base_description ?? res.remote_description ?? '',
      };
      summaryDraft = res.draft?.summary ?? res.remote_summary ?? '';
      descriptionDraft = res.draft?.description ?? res.remote_description ?? '';
      draftSavedText = res.draft ? 'Restored local draft' : '';
      checkMerge({ summary: res.remote_summary ?? '', description: res.remote_description ?? '' });
      history = await api.listPublishHistory(m.id);
    } catch (e) {
      appStore.setError(e);
    } finally {
      loading = false;
    }
  }
  let pending: (() => Promise<void>) | null = null;
  let saving = Promise.resolve();
  function flush() {
    if (autosaveTimer) clearTimeout(autosaveTimer);
    if (pending) {
      const fn = pending;
      pending = null;
      saving = saving.then(fn).catch((e) => {
        draftSavedText = 'Could not save draft';
        appStore.setError(e);
      });
    }
    return saving;
  }
  function scheduleAutosave() {
    if (!loaded || conflict) return;
    const id = loaded.mod_id,
      summary = summaryDraft,
      description = descriptionDraft,
      origin = { ...base };
    pending = async () => {
      const saved = await api.saveDraft(id, summary, description, origin);
      if (selectedModId === id) {
        draftStamp = saved.updated_at;
        draftSavedText = 'Draft saved at ' + new Date(saved.updated_at).toLocaleTimeString();
      }
    };
    if (autosaveTimer) clearTimeout(autosaveTimer);
    autosaveTimer = setTimeout(() => void flush(), 500);
  }
  async function reviewPage() {
    if (!loaded || !selectedModObj) return;
    publishBusy = true;
    try {
      await flush();
      const latest = await api.loadModText(
        loaded.mod_id,
        selectedModObj.game_domain,
        selectedModObj.game_scoped_id,
      );
      if (
        !checkMerge({ summary: latest.remote_summary ?? '', description: latest.remote_description ?? '' })
      ) {
        loaded = latest;
        confirmPublishOpen = true;
      }
    } catch (e) {
      appStore.setError(e);
    } finally {
      publishBusy = false;
    }
  }
  async function handleDiscardDraft() {
    await flush();
    await api.discardDraft(selectedModId);
    await loadCurrentMod();
  }
  async function confirmPublishSingle() {
    if (!loaded || publishBusy) return;
    publishBusy = true;
    try {
      await api.publishModText(
        loaded.mod_id,
        summaryChanged ? finalSummary : null,
        descriptionChanged ? finalDescription : null,
        base,
        undefined,
        draftStamp,
      );
      appStore.pushToast('success', 'Published text updates to ' + loaded.name + '.');
      await loadCurrentMod();
    } catch (e) {
      appStore.setError(e);
    } finally {
      confirmPublishOpen = false;
      publishBusy = false;
    }
  }
  async function loadBlocks() {
    try {
      blocks = await api.listReusableBlocks();
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function saveBlock() {
    try {
      const saved = await api.saveReusableBlock(editingBlockId, blockSlug, blockTitle, blockContent);
      await loadBlocks();
      appStore.pushToast('success', `Saved block "${saved.title}".`);
      if (prevBlockContentForReplace && prevBlockContentForReplace !== saved.content) {
        await scanModsForBlockUpdate(prevBlockContentForReplace, saved.content);
      }
      editingBlockId = saved.id;
      prevBlockContentForReplace = saved.content;
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function scanModsForBlockUpdate(
    oldSnippet: string,
    newSnippet: string,
    mode: 'replace' | 'append' | 'prepend' = 'replace',
  ) {
    await flush();
    rolloutBusy = true;
    rolloutPreviews = [];
    try {
      const found: BlockTargetPreview[] = [];
      for (const m of appStore.activeMods) {
        const detail = await api.loadModText(m.id, m.game_domain, m.game_scoped_id);
        const currentDesc = detail.remote_description ?? '';
        const next = expand(
          newSnippet,
          { name: m.name, version: detail.version || m.version },
          workspace.projects[m.id]?.variables,
        );
        if (/\{\{[\w-]+\}\}/.test(next))
          throw new Error('Unresolved variable for ' + m.name + '. Check Project settings.');
        const preview =
          mode === 'replace'
            ? applyReusableBlockReplacement(
                currentDesc,
                expand(oldSnippet, m, workspace.projects[m.id]?.variables),
                next,
              )
            : {
                matched: !currentDesc.includes(next),
                updatedDescription: (mode === 'append' ? [currentDesc, next] : [next, currentDesc])
                  .filter(Boolean)
                  .join('\n\n'),
              };
        if (preview.matched) {
          found.push({
            modId: m.id,
            modName: m.name,
            oldDescription: currentDesc,
            oldSummary: detail.remote_summary ?? '',
            newDescription: preview.updatedDescription,
            selected: true,
          });
        }
      }
      rolloutPreviews = found;
      if (found.length === 0) {
        appStore.pushToast('info', 'No mod descriptions matched the previous block content.');
      }
    } catch (e) {
      appStore.setError(e);
    } finally {
      rolloutBusy = false;
    }
  }

  async function executeConfirmedRollout() {
    publishBusy = true;
    let updatedCount = 0;
    try {
      for (const item of rolloutPreviews) {
        if (!item.selected) continue;
        await api.publishModText(
          item.modId,
          null,
          item.newDescription,
          { summary: item.oldSummary, description: item.oldDescription },
          `Reusable block update (${blockTitle || blockSlug})`,
        );
        item.selected = false;
        updatedCount++;
      }
      confirmRolloutOpen = false;
      rolloutPreviews = [];
      appStore.pushToast('success', `Updated reusable block across ${updatedCount} mod(s).`);
      if (selectedModId) await loadCurrentMod();
    } catch (e) {
      appStore.setError(e);
    } finally {
      publishBusy = false;
    }
  }

  onMount(() => {
    if (!selectedModId && appStore.activeMods.length > 0) {
      selectedModId = appStore.activeMods[0].id;
    }
    void loadCurrentMod();
    void loadBlocks();
    return () => {
      workspace.editing = '';
      void flush();
    };
  });
</script>

<section class="work-page editor-page">
  <header class="page-heading">
    <h1>Description Editor</h1>
    <div class="flow head-controls">
      <select
        class="select"
        aria-label="Mod to edit"
        title={selectedModObj?.name}
        value={selectedModId}
        disabled={publishBusy || loading}
        onchange={(e) => {
          selectedModId = e.currentTarget.value;
          appStore.selectedModId = selectedModId;
          void loadCurrentMod();
        }}
      >
        {#each appStore.modsForPicker(selectedModId) as m}
          <option value={m.id}>{m.name} ({m.game_domain})</option>
        {/each}
      </select>
      {#if selectedModObj}
        <button
          class="btn"
          title="Edit the title, category, tags, images, permissions and visibility on Nexus"
          onclick={() => api.openModPage(selectedModObj!.game_domain, selectedModObj!.game_scoped_id, 'edit')}
        >
          Nexus settings
        </button>
      {/if}
    </div>
  </header>

  <nav class="section-tabs" aria-label="Description Editor views">
    <button aria-pressed={tab === 'editor'} onclick={() => (tab = 'editor')}>Editor</button>
    <button aria-pressed={tab === 'history'} onclick={() => (tab = 'history')}>
      Publish history <span class="count tnum">{history.length}</span>
    </button>
    <button aria-pressed={tab === 'blocks'} onclick={() => (tab = 'blocks')}>
      Reusable blocks <span class="count tnum">{blocks.length}</span>
    </button>
    {#if tab === 'editor' && loaded && !conflict && !loading}
      <div class="tools-toggle">
        <button
          class="btn btn-xs"
          aria-controls="page-tools"
          aria-expanded={toolsOpen}
          title="Page checks, links, variables and README"
          onclick={() => (toolsOpen = !toolsOpen)}
        >
          {toolsOpen ? 'Hide page tools' : 'Page tools'}
          {#if checks.warnings.length}
            <span class="caution"
              >{checks.warnings.length} {checks.warnings.length === 1 ? 'warning' : 'warnings'}</span
            >
          {/if}
        </button>
      </div>
    {/if}
  </nav>

  {#if tab === 'editor'}
    {#if loading}
      <div class="panel">Loading mod text from Nexus...</div>
    {:else if loaded && conflict}
      <div class="panel stack">
        <strong>Nexus changed while this draft was open</strong>
        <p class="dim">
          {conflict.overlap
            ? 'Some edits overlap. Review the draft, original and live text and choose the final wording.'
            : 'Independent edits have been merged for review.'}
        </p>
        {#each ['summary', 'description'] as field}
          {@const k = field === 'summary' ? 'summary' : 'description'}
          {#if conflict.live[k] !== base[k]}
            <h2>{field === 'summary' ? 'Summary' : 'Description'}</h2>
            <div class="comparisons">
              {#each [{ label: 'Original', value: base[k] }, { label: 'Local draft', value: conflict.local[k] }, { label: 'Nexus', value: conflict.live[k] }] as v}
                <div class="stack">
                  <strong>{v.label}</strong>
                  <pre class="source-text">{v.value}</pre>
                  <button
                    class="btn btn-xs"
                    onclick={() => {
                      if (conflict) conflict.merged[k] = v.value;
                    }}>Use {v.label}</button
                  >
                </div>
              {/each}
            </div>
            <textarea
              class="textarea"
              aria-label={'Merged ' + k}
              rows={k === 'summary' ? 2 : 8}
              bind:value={conflict.merged[k]}
            ></textarea>
          {/if}
        {/each}
        <div class="flow">
          <button class="btn btn-primary" onclick={applyMerge}>Save resolution to draft</button>
        </div>
      </div>
    {:else if loaded}
      <div class="draft">
        <aside class="panel" hidden={!toolsOpen} id="page-tools" aria-label="Page tools">
          {#key selectedModId}
            <AuthorTools
              modId={selectedModId}
              {checks}
              replace={(v) => {
                descriptionDraft = v;
                scheduleAutosave();
              }}
            />
          {/key}
        </aside>
        <div class="panel editor-panel">
          <div class="field-head">
            <label for="summary-input">Summary</label>
            <span
              class="dim tnum"
              class:warn-text={collapsedSummaryLen > 350 || (summaryChanged && !collapsedSummaryLen)}
              >{collapsedSummaryLen} / 350</span
            >
          </div>
          <textarea
            id="summary-input"
            class="textarea full-w"
            rows={2}
            bind:value={summaryDraft}
            oninput={(e) => {
              summaryDraft = e.currentTarget.value;
              scheduleAutosave();
            }}
            placeholder="Concise summary shown on mod tiles"
          ></textarea>

          <div class="field-head">
            <span>Description</span>
            {#if blocks.length > 0}
              <select
                class="select"
                aria-label="Append reusable block"
                onchange={(e) => {
                  const id = Number((e.currentTarget as HTMLSelectElement).value);
                  const b = blocks.find((x) => x.id === id);
                  if (b) {
                    descriptionDraft = descriptionDraft ? `${descriptionDraft}\n\n${b.content}` : b.content;
                    scheduleAutosave();
                  }
                  (e.currentTarget as HTMLSelectElement).value = '';
                }}
              >
                <option value="">Append reusable block...</option>
                {#each blocks as b}
                  <option value={b.id}>{b.title}</option>
                {/each}
              </select>
            {/if}
          </div>

          <BbcodeEditor
            value={descriptionDraft}
            rows={15}
            fillHeight={true}
            onchange={(next) => {
              descriptionDraft = next;
              scheduleAutosave();
            }}
          />

          {#if unknown}<span class="caution">Resolve unknown variables in Projects before publishing.</span
            >{/if}
          <div class="flow editor-footer">
            <span class="dim" role="status">{draftSavedText || 'Summary and BBCode save locally.'}</span>
            <button type="button" class="btn" onclick={handleDiscardDraft}>Discard local draft</button>
            <button type="button" class="btn btn-primary" onclick={reviewPage} disabled={publishDisabled}>
              Review &amp; publish
            </button>
          </div>
        </div>
      </div>
    {:else}
      <p class="panel dim">
        {selectedModObj ? 'No description loaded.' : 'Sync a mod to start editing its description.'}
      </p>
    {/if}
  {:else if tab === 'history'}
    <div class="panel">
      <h2 class="panel-title">Local publish history</h2>
      {#if history.length === 0}
        <p class="page-sub">No versions have been published from ModDeck for this mod yet.</p>
      {:else}
        {#each history as entry (entry.id)}
          <div class="history-item">
            <div class="history-head">
              <strong>{new Date(entry.published_at).toLocaleString()}</strong>
              <button
                class="btn btn-xs"
                onclick={() => {
                  if (entry.summary !== null) summaryDraft = entry.summary;
                  if (entry.description !== null) descriptionDraft = entry.description;
                  scheduleAutosave();
                  tab = 'editor';
                }}
              >
                Restore to Editor
              </button>
            </div>
            {#if entry.change_note}<p class="dim">{entry.change_note}</p>{/if}
            {#if entry.previous_description !== null}
              <details>
                <summary>Before and after</summary>
                <pre class="source-text">{computeLineDiff(
                    (entry.previous_summary ?? '') + '\n' + entry.previous_description,
                    (entry.summary ?? '') + '\n' + (entry.description ?? ''),
                  )
                    .map((l) => (l.kind === 'added' ? '+ ' : l.kind === 'removed' ? '- ' : '  ') + l.text)
                    .join('\n')}</pre>
                <button
                  class="btn btn-xs"
                  disabled={!!conflict}
                  onclick={() => {
                    summaryDraft = entry.previous_summary ?? '';
                    descriptionDraft = entry.previous_description ?? '';
                    scheduleAutosave();
                    tab = 'editor';
                  }}>Restore previous text to draft</button
                >
              </details>
            {/if}
            {#if entry.summary}
              <div class="history-summary"><strong>Summary:</strong> {entry.summary}</div>
            {/if}
            {#if entry.description}
              <details>
                <summary>View diff against current draft</summary>
                <pre class="mini-diff">{computeLineDiff(entry.description, descriptionDraft)
                    .map((l) => `${l.kind === 'added' ? '+' : l.kind === 'removed' ? '-' : ' '} ${l.text}`)
                    .join('\n')}</pre>
              </details>
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  {:else}
    <div class="two-col">
      <div class="panel block-library">
        <h2 class="panel-title">Saved blocks</h2>
        {#if blocks.length === 0}
          <p class="page-sub">
            Create reusable BBCode blocks (requirements, support links, credits) to insert and update across
            mods.
          </p>
        {:else}
          {#each blocks as b (b.id)}
            <div class="block-card">
              <div class="history-head">
                <div>
                  <strong>{b.title}</strong>
                  <span class="muted-sm">({b.slug})</span>
                </div>
                <div class="inline-actions">
                  <button
                    class="btn btn-xs"
                    onclick={() => {
                      editingBlockId = b.id;
                      blockSlug = b.slug;
                      blockTitle = b.title;
                      blockContent = b.content;
                      prevBlockContentForReplace = b.content;
                    }}
                  >
                    Edit
                  </button>
                  <button
                    class="btn btn-xs"
                    onclick={async () => {
                      await api.deleteReusableBlock(b.id);
                      await loadBlocks();
                    }}
                  >
                    Delete
                  </button>
                </div>
              </div>
            </div>
          {/each}
        {/if}
      </div>

      <div class="panel">
        <h2 class="panel-title">{editingBlockId ? 'Edit block' : 'New reusable block'}</h2>
        <div class="stack">
          <div class="flow block-fields">
            <label class="grow"
              >Slug
              <input type="text" class="input" bind:value={blockSlug} placeholder="support-links" />
            </label>
            <label class="grow"
              >Display title
              <input type="text" class="input" bind:value={blockTitle} placeholder="Support links" />
            </label>
          </div>
          <textarea
            class="textarea"
            aria-label="Block content"
            rows={8}
            bind:value={blockContent}
            placeholder="BBCode block content..."
          ></textarea>
          <div class="inline-actions">
            <button class="btn btn-primary" onclick={saveBlock} disabled={rolloutBusy}>
              {rolloutBusy
                ? 'Scanning mods...'
                : editingBlockId
                  ? 'Save & Scan Mods for Diff'
                  : 'Create Block'}
            </button>
            {#if editingBlockId}
              <button
                class="btn"
                onclick={() => {
                  editingBlockId = null;
                  blockSlug = '';
                  blockTitle = '';
                  blockContent = '';
                  prevBlockContentForReplace = '';
                }}
              >
                New Block
              </button>
            {/if}
          </div>
        </div>

        <div class="stack bulk-tools">
          <strong>Apply template across mods</strong>
          <p class="dim">
            Expand each mod's variables, select targets, and review each change. Existing drafts are
            preserved.
          </p>
          <div class="flow">
            <select class="select" aria-label="Bulk edit" bind:value={blockMode}>
              <option value="append">Append to description</option>
              <option value="prepend">Prepend to description</option>
              <option value="replace">Replace exact text</option>
            </select>
            <button
              class="btn"
              disabled={!blockContent.trim() || rolloutBusy || (blockMode === 'replace' && !findText)}
              onclick={() => scanModsForBlockUpdate(findText, blockContent, blockMode)}
              >Preview across mods</button
            >
          </div>
          {#if blockMode === 'replace'}<textarea
              class="textarea"
              placeholder="Existing text to replace"
              bind:value={findText}
            ></textarea>{/if}
        </div>
        {#if rolloutPreviews.length > 0}
          <div class="rollout-box">
            <h3 class="panel-title">Matching Mods ({rolloutPreviews.length})</h3>
            {#each rolloutPreviews as item}
              <label class="toggle" style="margin-bottom: 4px;">
                <input type="checkbox" bind:checked={item.selected} />
                {item.modName}
              </label>
            {/each}
            <button
              class="btn btn-primary"
              onclick={() => (confirmRolloutOpen = true)}
              disabled={!rolloutPreviews.some((p) => p.selected)}
            >
              Review Cross-Mod Diffs
            </button>
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <ConfirmWriteDialog
    open={confirmPublishOpen && loaded !== null}
    title="Confirm Mod Text Publish"
    targetLabel={loaded ? `${loaded.name} (#${loaded.mod_id})` : ''}
    endpointLabel={loaded ? `PATCH /v3/mods/${loaded.mod_id}` : ''}
    description="Only changed fields will be sent to Nexus Mods."
    diffSections={loaded
      ? [
          ...(summaryChanged
            ? [{ label: 'Summary', before: loaded.remote_summary ?? '', after: finalSummary }]
            : []),
          ...(descriptionChanged
            ? [
                {
                  label: 'Description (BBCode)',
                  before: loaded.remote_description ?? '',
                  after: finalDescription,
                },
              ]
            : []),
        ]
      : []}
    busy={publishBusy}
    onConfirm={confirmPublishSingle}
    onCancel={() => (confirmPublishOpen = false)}
  />

  <ConfirmWriteDialog
    open={confirmRolloutOpen}
    title="Confirm Cross-Mod Reusable Block Update"
    targetLabel={`${rolloutPreviews.filter((p) => p.selected).length} selected mod(s)`}
    endpointLabel={'PATCH /v3/mods/{id}'}
    description="Review every per-mod description diff below before sending updates to Nexus Mods."
    diffSections={rolloutPreviews
      .filter((p) => p.selected)
      .map((p) => ({
        label: p.modName,
        before: p.oldDescription,
        after: p.newDescription,
      }))}
    busy={publishBusy}
    onConfirm={executeConfirmedRollout}
    onCancel={() => (confirmRolloutOpen = false)}
  />
</section>

<style>
  .editor-page {
    min-height: 100%;
    min-width: 0;
    margin-block: 0;
  }
  .head-controls {
    flex: 1 1 300px;
    max-width: 580px;
    margin-left: auto;
  }
  .head-controls select {
    flex: 1;
    min-width: 0;
  }
  .tools-toggle {
    margin-left: auto;
    align-self: center;
    padding-bottom: 4px;
  }
  .count {
    margin-left: 4px;
    border-radius: var(--r-md);
    background: var(--bg-hover);
    padding: 1px 6px;
    font-size: var(--font-size-xs);
  }
  .draft {
    flex: 1 0 auto;
    display: flex;
    flex-flow: row-reverse wrap;
    gap: var(--gap);
  }
  .draft aside {
    flex: 1 1 clamp(288px, 18%, 360px);
    min-width: 0;
  }
  .editor-panel {
    flex: 100 1 690px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .muted-sm {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .inline-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .field-head {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    justify-content: space-between;
    align-items: center;
    font-weight: 600;
  }
  .field-head .select {
    width: min(100%, 220px);
    font-weight: 400;
  }
  .full-w + .field-head,
  .editor-footer {
    margin-top: 5px;
  }
  .full-w {
    width: 100%;
    resize: vertical;
    min-height: 3.5em;
    font-size: var(--font-size);
  }
  .editor-footer span {
    margin-right: auto;
  }
  .comparisons {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 210px), 1fr));
    gap: var(--gap);
  }
  .comparisons pre {
    flex: 1 1 auto;
    padding: 8px;
    background: var(--bg-input);
  }
  .comparisons button {
    align-self: flex-start;
  }
  .history-item,
  .block-card {
    padding: var(--gap) 0;
    border-bottom: 1px solid var(--border);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }
  .history-item:last-child,
  .block-card:last-child {
    border: none;
  }
  .history-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }
  .mini-diff {
    font-family: var(--font-mono);
    font-size: var(--font-size-sm);
    max-height: 200px;
    overflow: auto;
    white-space: pre-wrap;
  }
  .two-col {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--gap);
    overflow-wrap: anywhere;
  }
  .block-library {
    flex: 1 1 265px;
  }
  .block-fields {
    max-width: 54rem;
  }
  .two-col > .panel:last-child {
    min-width: 0;
    flex: 2 1 390px;
  }
  .editor-page .panel-title {
    margin-bottom: 8px;
  }
  .bulk-tools,
  .rollout-box {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: var(--font-size-sm);
  }
  .warn-text {
    color: var(--danger);
  }
</style>
