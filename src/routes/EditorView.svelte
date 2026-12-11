<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import { applyReusableBlockReplacement } from '../lib/bbcode/blocks';
  import { computeLineDiff } from '../lib/bbcode/diff';
  import BbcodeEditor from '../lib/components/BbcodeEditor.svelte';
  import ConfirmWriteDialog from '../lib/components/ConfirmWriteDialog.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type {
    DescriptionHistoryEntry,
    LoadedModText,
    ReusableBlock,
  } from '../lib/types/ipc';

  let selectedModId = $state<string>(
    appStore.selectedModId && appStore.activeMods.some((m) => m.id === appStore.selectedModId)
      ? appStore.selectedModId
      : appStore.activeMods[0]?.id ?? '',
  );
  let loaded = $state<LoadedModText | null>(null);
  let loading = $state(false);

  let summaryDraft = $state('');
  let descriptionDraft = $state('');
  let draftSavedText = $state('');
  let autosaveTimer: ReturnType<typeof setTimeout> | null = null;

  let history = $state<DescriptionHistoryEntry[]>([]);
  let blocks = $state<ReusableBlock[]>([]);
  let tab = $state<'editor' | 'history' | 'blocks'>('editor');

  let editingBlockId = $state<number | null>(null);
  let blockSlug = $state('');
  let blockTitle = $state('');
  let blockContent = $state('');
  let prevBlockContentForReplace = $state('');

  interface BlockTargetPreview {
    modId: string;
    modName: string;
    oldDescription: string;
    newDescription: string;
    selected: boolean;
  }
  let rolloutPreviews = $state<BlockTargetPreview[]>([]);
  let rolloutBusy = $state(false);
  let confirmPublishOpen = $state(false);
  let confirmRolloutOpen = $state(false);
  let publishBusy = $state(false);

  let selectedModObj = $derived(appStore.activeMods.find((m) => m.id === selectedModId) ?? null);
  let collapsedSummaryLen = $derived(summaryDraft.trim().replace(/\s+/g, ' ').length);
  let summaryChanged = $derived(
    loaded ? summaryDraft.trim() !== (loaded.remote_summary ?? '').trim() : false,
  );
  let descriptionChanged = $derived(
    loaded ? descriptionDraft !== (loaded.remote_description ?? '') : false,
  );
  let publishDisabled = $derived(
    (!summaryChanged && !descriptionChanged) ||
      (summaryChanged && (collapsedSummaryLen === 0 || collapsedSummaryLen > 350)) ||
      (descriptionChanged && !descriptionDraft.trim()),
  );

  async function loadCurrentMod() {
    if (!selectedModId) return;
    loading = true;
    try {
      const modInfo = appStore.mods.find((m) => m.id === selectedModId);
      const res = await api.loadModText(
        selectedModId,
        modInfo?.game_domain,
        modInfo?.game_scoped_id,
      );
      loaded = res;
      summaryDraft = res.draft?.summary ?? res.remote_summary ?? '';
      descriptionDraft = res.draft?.description ?? res.remote_description ?? '';
      draftSavedText = res.draft ? `Restored local draft (${new Date(res.draft.updated_at).toLocaleTimeString()})` : '';
      history = await api.listPublishHistory(selectedModId);
    } catch (e) {
      appStore.setError(e);
    } finally {
      loading = false;
    }
  }

  function scheduleAutosave() {
    if (!selectedModId) return;
    if (autosaveTimer) clearTimeout(autosaveTimer);
    autosaveTimer = setTimeout(async () => {
      try {
        const saved = await api.saveDraft(selectedModId, summaryDraft, descriptionDraft);
        draftSavedText = `Draft saved at ${new Date(saved.updated_at).toLocaleTimeString()}`;
      } catch {
        // Non-fatal
      }
    }, 600);
  }

  async function handleDiscardDraft() {
    if (!selectedModId || !loaded) return;
    await api.discardDraft(selectedModId);
    summaryDraft = loaded.remote_summary ?? '';
    descriptionDraft = loaded.remote_description ?? '';
    draftSavedText = 'Draft discarded.';
  }

  async function confirmPublishSingle() {
    if (!loaded) return;
    publishBusy = true;
    try {
      const sendSum = summaryChanged ? summaryDraft : null;
      const sendDesc = descriptionChanged ? descriptionDraft : null;

      await api.publishModText(loaded.mod_id, sendSum, sendDesc);
      confirmPublishOpen = false;
      appStore.pushToast('success', `Published text updates to ${loaded.name}.`);
      await loadCurrentMod();
    } catch (e) {
      appStore.setError(e);
    } finally {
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
      const saved = await api.saveReusableBlock(
        editingBlockId,
        blockSlug,
        blockTitle,
        blockContent,
      );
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

  async function scanModsForBlockUpdate(oldSnippet: string, newSnippet: string) {
    rolloutBusy = true;
    rolloutPreviews = [];
    try {
      const found: BlockTargetPreview[] = [];
      for (const m of appStore.activeMods) {
        const detail = await api.loadModText(m.id, m.game_domain, m.game_scoped_id);
        const currentDesc = detail.remote_description ?? '';
        const preview = applyReusableBlockReplacement(currentDesc, oldSnippet, newSnippet);
        if (preview.matched) {
          found.push({
            modId: m.id,
            modName: m.name,
            oldDescription: currentDesc,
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
          `Reusable block update (${blockTitle || blockSlug})`,
        );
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
  });
</script>

<section class="page">
  <header class="page-header">
    <div>
      <h1>Description &amp; Summary Editor</h1>
      <p class="page-sub">
        Edit summary and BBCode description. Title, category, tags, images, permissions, and publish/hide remain on Nexus web settings.
      </p>
    </div>
    <div class="head-controls">
      <select
        class="select"
        bind:value={selectedModId}
        onchange={() => {
          appStore.selectedModId = selectedModId;
          void loadCurrentMod();
        }}
      >
        {#each appStore.activeMods as m}
          <option value={m.id}>{m.name} ({m.game_domain})</option>
        {/each}
      </select>
      {#if selectedModObj}
        <button
          class="btn"
          onclick={() => api.openModPage(selectedModObj!.game_domain, selectedModObj!.game_scoped_id, 'edit')}
        >
          Web Settings
        </button>
      {/if}
    </div>
  </header>

  <div class="tab-bar">
    <button class="btn btn-xs" class:active={tab === 'editor'} onclick={() => (tab = 'editor')}>Editor</button>
    <button class="btn btn-xs" class:active={tab === 'history'} onclick={() => (tab = 'history')}>
      Publish History ({history.length})
    </button>
    <button class="btn btn-xs" class:active={tab === 'blocks'} onclick={() => (tab = 'blocks')}>
      Reusable Blocks ({blocks.length})
    </button>
  </div>

  {#if tab === 'editor'}
    {#if loading}
      <div class="panel">Loading mod text from Nexus...</div>
    {:else if loaded}
      <div class="panel editor-panel">
        <div class="field-head">
          <label for="summary-input">Short Summary (1 to 350 chars)</label>
          <span class="tnum" class:warn-text={collapsedSummaryLen > 350}>{collapsedSummaryLen} / 350</span>
        </div>
        <textarea
          id="summary-input"
          class="textarea full-w"
          rows={2}
          bind:value={summaryDraft}
          oninput={scheduleAutosave}
          placeholder="Concise summary shown on mod tiles"
        ></textarea>

        <div class="field-head" style="margin-top: 8px;">
          <span>Full Description (BBCode)</span>
          <div class="inline-actions">
            {#if blocks.length > 0}
              <select
                class="select"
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
                <option value="">Insert reusable block...</option>
                {#each blocks as b}
                  <option value={b.id}>{b.title}</option>
                {/each}
              </select>
            {/if}
            <span class="muted-sm">{draftSavedText}</span>
          </div>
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

        <div class="editor-footer">
          <button type="button" class="btn" onclick={handleDiscardDraft}>
            Discard Local Draft
          </button>
          <button
            type="button"
            class="btn btn-primary"
            onclick={() => (confirmPublishOpen = true)}
            disabled={publishDisabled}
          >
            Review Diff &amp; Publish
          </button>
        </div>
      </div>
    {/if}
  {:else if tab === 'history'}
    <div class="panel">
      <h2 class="panel-title">Local Publish History</h2>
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
      <div class="panel">
        <h2 class="panel-title">Saved Reusable Blocks</h2>
        {#if blocks.length === 0}
          <p class="page-sub">Create reusable BBCode blocks (requirements, support links, credits) to insert and update across mods.</p>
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
        <h2 class="panel-title">{editingBlockId ? 'Edit Block' : 'New Reusable Block'}</h2>
        <div class="form-stack">
          <input type="text" class="input" bind:value={blockSlug} placeholder="Slug (e.g. support-links)" />
          <input type="text" class="input" bind:value={blockTitle} placeholder="Display title" />
          <textarea
            class="textarea"
            rows={8}
            bind:value={blockContent}
            placeholder="BBCode block content..."
          ></textarea>
          <div class="inline-actions">
            <button class="btn btn-primary" onclick={saveBlock} disabled={rolloutBusy}>
              {rolloutBusy ? 'Scanning mods...' : editingBlockId ? 'Save & Scan Mods for Diff' : 'Create Block'}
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
            ? [{ label: 'Summary', before: loaded.remote_summary ?? '', after: summaryDraft.trim().replace(/\s+/g, ' ') }]
            : []),
          ...(descriptionChanged
            ? [{ label: 'Description (BBCode)', before: loaded.remote_description ?? '', after: descriptionDraft }]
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
    endpointLabel={"PATCH /v3/mods/{id}"}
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
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    height: 100%;
    min-height: 0;
  }
  .editor-panel {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .muted-sm {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .head-controls,
  .inline-actions {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .tab-bar {
    display: flex;
    gap: 4px;
  }
  .tab-bar button.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .field-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;
    font-size: var(--font-size-sm);
    font-weight: 600;
  }
  .full-w {
    width: 100%;
  }
  .editor-footer {
    display: flex;
    justify-content: space-between;
    margin-top: 8px;
  }
  .history-item,
  .block-card {
    padding: 7px 9px;
    border-radius: var(--r-sm);
    background: var(--bg-input);
    border: 1px solid var(--border);
    margin-bottom: 6px;
    font-size: var(--font-size-sm);
  }
  .history-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }
  .mini-diff {
    font-family: var(--font-mono);
    font-size: 11.5px;
    max-height: 200px;
    overflow: auto;
    white-space: pre-wrap;
  }
  .two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--gap);
  }
  .form-stack {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .rollout-box {
    margin-top: 10px;
    padding-top: 8px;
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
