<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import ConfirmWriteDialog from '../lib/components/ConfirmWriteDialog.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type {
    ArchiveProbeResult,
    ModFileWithAggregates,
    UploadHistoryEntry,
    UploadProgressEvent,
  } from '../lib/types/ipc';

  let selectedModId = $state<string>(
    appStore.selectedModId && appStore.activeMods.some((m) => m.id === appStore.selectedModId)
      ? appStore.selectedModId
      : appStore.activeMods[0]?.id ?? '',
  );
  let modFiles = $state<ModFileWithAggregates[]>([]);
  let targetMode = $state<'new_file' | 'new_version'>('new_version');
  let existingFileId = $state<string>('');

  let filePath = $state('');
  let probe = $state<ArchiveProbeResult | null>(null);
  let probing = $state(false);
  let dragOver = $state(false);

  let fileName = $state('');
  let version = $state('');
  let fileCategory = $state<'main' | 'optional' | 'miscellaneous'>('main');
  let description = $state('');
  let primaryDownload = $state(true);
  let allowManager = $state(true);
  let showRequirements = $state(false);
  let updateModVersion = $state(true);
  let archiveExisting = $state(true);
  let changelog = $state('');

  let progress = $state<UploadProgressEvent | null>(null);
  let publishing = $state(false);
  let confirmOpen = $state(false);
  let uploadHistory = $state<UploadHistoryEntry[]>([]);

  let selectedMod = $derived(appStore.activeMods.find((m) => m.id === selectedModId) ?? null);
  let nameValid = $derived(/^[a-zA-Z0-9 _'().-]{1,50}$/.test(fileName));
  let versionValid = $derived(/^[a-zA-Z0-9.-]{1,50}$/.test(version));

  $effect(() => {
    if (fileCategory !== 'main' && primaryDownload) {
      primaryDownload = false;
    }
  });

  async function loadModFilesAndHistory() {
    if (selectedModId) {
      try {
        modFiles = await api.listModFiles(selectedModId);
        if (modFiles.length > 0) {
          existingFileId = modFiles[0].id;
          if (!fileName) fileName = modFiles[0].name;
        } else {
          targetMode = 'new_file';
          existingFileId = '';
        }
      } catch (e) {
        appStore.setError(e);
      }
    }
    try {
      uploadHistory = await api.listUploadHistory(50);
    } catch {
      // Non-fatal
    }
  }

  async function inspectArchive(path: string) {
    filePath = path;
    probing = true;
    try {
      probe = await api.probeArchive(path);
      if (!fileName) {
        fileName = probe.filename.replace(/\.[^.]+$/, '').slice(0, 50);
      }
    } catch (e) {
      probe = null;
      appStore.setError(e);
    } finally {
      probing = false;
    }
  }

  async function pickArchive() {
    const picked = await open({
      multiple: false,
      filters: [{ name: 'Mod Archives', extensions: ['zip', '7z', 'rar', 'tar', 'gz'] }],
    });
    if (typeof picked === 'string') {
      await inspectArchive(picked);
    }
  }

  async function handleConfirmedPublish() {
    if (!selectedMod || !probe) return;
    publishing = true;
    confirmOpen = false;
    progress = {
      stage: 'starting',
      bytes_sent: 0,
      total_bytes: probe.size_bytes,
      percent: 0,
      message: 'Starting release pipeline...',
    };
    try {
      const res = await api.publishRelease({
        mod_id: selectedMod.id,
        mod_name: selectedMod.name,
        file_path: filePath,
        existing_file_id: targetMode === 'new_version' ? existingFileId : null,
        name: fileName,
        version,
        file_category: fileCategory,
        description: description.trim() || null,
        primary_mod_manager_download: primaryDownload,
        allow_mod_manager_download: allowManager,
        show_requirements_pop_up: showRequirements,
        update_mod_version: updateModVersion,
        archive_existing_file: targetMode === 'new_version' ? archiveExisting : false,
        changelog: changelog.trim() || null,
      });
      appStore.pushToast('success', `Published release (${res.created_id}).`);
      changelog = '';
      await loadModFilesAndHistory();
      await appStore.syncNow();
    } catch (e) {
      appStore.setError(e);
    } finally {
      publishing = false;
    }
  }

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
  }

  onMount(() => {
    if (!selectedModId && appStore.activeMods.length > 0) {
      selectedModId = appStore.activeMods[0].id;
    }
    void loadModFilesAndHistory();

    let unlistenProgress: (() => void) | null = null;
    let unlistenDrop: (() => void) | null = null;

    void api
      .onUploadProgress((ev) => {
        progress = ev;
      })
      .then((fn) => {
        unlistenProgress = fn;
      });

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === 'over') {
          dragOver = true;
        } else if (event.payload.type === 'leave') {
          dragOver = false;
        } else if (event.payload.type === 'drop') {
          dragOver = false;
          const first = event.payload.paths[0];
          if (first) void inspectArchive(first);
        }
      })
      .then((fn) => {
        unlistenDrop = fn;
      });

    return () => {
      unlistenProgress?.();
      unlistenDrop?.();
    };
  });
</script>

<section class="page">
  <header class="page-header">
    <div>
      <h1>Release Publisher</h1>
      <p class="page-sub">Compute MD5, upload single-part or multipart archives, create file versions, and append changelogs.</p>
    </div>
  </header>

  <div class="two-col">
    <div class="panel">
      <h2 class="panel-title">1. Choose Archive</h2>
      <div class="drop-zone" class:drag-over={dragOver}>
        <p>Drop a release archive here, or choose a file from disk.</p>
        <button type="button" class="btn" onclick={pickArchive} disabled={probing || publishing}>
          {probing ? 'Computing MD5...' : 'Choose Archive File'}
        </button>
        {#if probe}
          <div class="probe-info tnum">
            <div><strong>File:</strong> {probe.filename}</div>
            <div><strong>Size:</strong> {formatBytes(probe.size_bytes)} ({probe.uses_multipart ? 'Multipart > 100 MiB' : 'Single-part <= 100 MiB'})</div>
            <div><strong>MD5:</strong> <code>{probe.md5_hex}</code></div>
          </div>
        {/if}
      </div>

      <h2 class="panel-title" style="margin-top: 10px;">2. Target Mod &amp; File</h2>
      <div class="form-stack">
        <label>
          Mod
          <select
            class="select"
            bind:value={selectedModId}
            onchange={() => {
              appStore.selectedModId = selectedModId;
              void loadModFilesAndHistory();
            }}
          >
            {#each appStore.activeMods as m}
              <option value={m.id}>{m.name} ({m.game_domain})</option>
            {/each}
          </select>
        </label>

        <div class="radio-row">
          <label>
            <input type="radio" bind:group={targetMode} value="new_version" disabled={modFiles.length === 0} />
            New version of existing file
          </label>
          <label>
            <input type="radio" bind:group={targetMode} value="new_file" />
            New file
          </label>
        </div>

        {#if targetMode === 'new_version' && modFiles.length > 0}
          <label>
            Existing File
            <select
              class="select"
              bind:value={existingFileId}
              onchange={() => {
                const found = modFiles.find((f) => f.id === existingFileId);
                if (found) fileName = found.name;
              }}
            >
              {#each modFiles as f}
                <option value={f.id}>{f.name} ({f.versions_count} versions)</option>
              {/each}
            </select>
          </label>
        {/if}
      </div>
    </div>

    <div class="panel">
      <h2 class="panel-title">3. File Metadata &amp; Changelog</h2>
      <div class="form-stack">
        <label>
          File Name (1 to 50 chars)
          <input type="text" class="input" bind:value={fileName} maxlength={50} placeholder="Main Archive" />
          {#if fileName && !nameValid}
            <span class="field-err">Use only letters, digits, spaces, and _ ' ( ) . -</span>
          {/if}
        </label>

        <div class="row-2">
          <label>
            Version (1 to 50 chars)
            <input type="text" class="input" bind:value={version} maxlength={50} placeholder="1.2.0" />
            {#if version && !versionValid}
              <span class="field-err">Use only letters, digits, dots, and hyphens.</span>
            {/if}
          </label>

          <label>
            Category
            <select class="select" bind:value={fileCategory}>
              <option value="main">main</option>
              <option value="optional">optional</option>
              <option value="miscellaneous">miscellaneous</option>
            </select>
          </label>
        </div>

        <label>
          File Description (optional, max 255 chars)
          <input type="text" class="input" bind:value={description} maxlength={255} placeholder="Short file notes" />
        </label>

        <div class="checks">
          <label>
            <input type="checkbox" bind:checked={primaryDownload} disabled={fileCategory !== 'main'} />
            Primary mod manager download (main category only)
          </label>
          <label>
            <input type="checkbox" bind:checked={allowManager} />
            Allow mod manager downloads
          </label>
          <label>
            <input type="checkbox" bind:checked={showRequirements} />
            Show requirements popup
          </label>
          <label>
            <input type="checkbox" bind:checked={updateModVersion} />
            Update mod version to match this file
          </label>
          {#if targetMode === 'new_version'}
            <label>
              <input type="checkbox" bind:checked={archiveExisting} />
              Archive existing file version
            </label>
          {/if}
        </div>

        <label>
          Changelog for this version (optional, additive)
          <textarea class="textarea" rows={4} bind:value={changelog} placeholder="What changed in this release..."></textarea>
        </label>

        {#if progress}
          <div class="progress-box tnum">
            <div class="progress-bar">
              <div class="progress-fill" style="width: {progress.percent}%"></div>
            </div>
            <div class="progress-text">{progress.stage}: {progress.message} ({progress.percent}%)</div>
          </div>
        {/if}

        <button
          type="button"
          class="btn btn-primary"
          disabled={!probe || !nameValid || !versionValid || publishing || (targetMode === 'new_version' && !existingFileId)}
          onclick={() => (confirmOpen = true)}
        >
          {publishing ? 'Publishing Release...' : 'Review & Publish Release'}
        </button>
      </div>
    </div>
  </div>

  <div class="panel">
    <h2 class="panel-title">Upload History</h2>
    {#if uploadHistory.length === 0}
      <p class="page-sub">No releases uploaded from ModDeck yet.</p>
    {:else}
      <table class="data-table tnum">
        <thead>
          <tr>
            <th>Time</th>
            <th>Mod</th>
            <th>File</th>
            <th>Version</th>
            <th>Category</th>
            <th>Archive</th>
            <th>Status</th>
          </tr>
        </thead>
        <tbody>
          {#each uploadHistory as item (item.id)}
            <tr>
              <td>{new Date(item.created_at).toLocaleString()}</td>
              <td>{item.mod_name}</td>
              <td>{item.file_name}</td>
              <td>{item.version}</td>
              <td>{item.file_category}</td>
              <td>{item.archive_filename} ({formatBytes(item.size_bytes)})</td>
              <td>{item.status}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  <ConfirmWriteDialog
    open={confirmOpen && probe !== null && selectedMod !== null}
    title="Confirm Release Upload & Publish"
    targetLabel={selectedMod ? `${selectedMod.name} (#${selectedMod.id})` : ''}
    endpointLabel={targetMode === 'new_version' ? `POST /v3/mod-files/${existingFileId}/versions` : 'POST /v3/mod-files'}
    description="This uploads the archive to Nexus storage, finalises it, creates the mod file record, and appends any changelog text."
    summaryBullets={probe
      ? [
          `Archive: ${probe.filename} (${formatBytes(probe.size_bytes)}, MD5 ${probe.md5_hex})`,
          `Upload mode: ${probe.uses_multipart ? 'Multipart' : 'Single-part'}`,
          `File name: ${fileName} (v${version}, category: ${fileCategory})`,
          `Primary download: ${primaryDownload ? 'yes' : 'no'}, Update mod version: ${updateModVersion ? 'yes' : 'no'}`,
          changelog.trim() ? `Append changelog for v${version}` : 'No changelog entry',
        ]
      : []}
    busy={publishing}
    onConfirm={handleConfirmedPublish}
    onCancel={() => (confirmOpen = false)}
  />
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }
  .two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--gap);
  }
  .drop-zone {
    border: 1px dashed var(--border-strong);
    border-radius: var(--r-md);
    padding: 14px;
    text-align: center;
    background: var(--bg-input);
    font-size: var(--font-size-sm);
  }
  .drop-zone.drag-over {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .probe-info {
    margin-top: 8px;
    text-align: left;
    font-size: var(--font-size-xs);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .form-stack {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .radio-row,
  .checks {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .radio-row label,
  .checks label {
    flex-direction: row;
    align-items: center;
    gap: 5px;
    color: var(--text);
    font-size: var(--font-size-sm);
  }
  .row-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .field-err {
    color: var(--danger);
    font-size: var(--font-size-xs);
  }
  .progress-box {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    padding: 6px;
  }
  .progress-bar {
    height: 6px;
    border-radius: var(--r-sm);
    background: var(--border);
    overflow: hidden;
  }
  .progress-fill {
    height: 100%;
    background: var(--accent);
    transition: width 150ms ease;
  }
  .progress-text {
    margin-top: 4px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  @media (max-width: 960px) {
    .two-col {
      grid-template-columns: 1fr;
    }
  }
</style>
