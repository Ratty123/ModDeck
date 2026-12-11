<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { api } from '../api/commands';
  import { appStore } from '../stores/app.svelte';
  import { formatSize, inspect, type Package } from '../release';
  let { file }: { file: Package } = $props();
  let changes = $derived(inspect(file.items, file.previous));
  let comparing = $state(false),
    search = $state('');
  let paths = $derived(file.items.filter((f) => f.path.toLowerCase().includes(search.toLowerCase())));
  async function compare() {
    const filePath = await open({ multiple: false });
    if (!filePath) return;
    comparing = true;
    try {
      file.previous = await api.inspectArchive(filePath);
    } catch (e) {
      appStore.setError(e);
    } finally {
      comparing = false;
    }
  }
</script>

<details>
  <summary
    >Archive contents ({file.items.length})
    {#if changes.flagged.length}
      · <span class="caution"
        >{changes.flagged.length} possible development {changes.flagged.length === 1 ? 'file' : 'files'}</span
      >{/if}
    {#if file.previous.length}
      · {changes.missing.length} missing · {changes.extra.length} new folders{/if}</summary
  >
  <div class="stack">
    <span class="dim"
      >{file.probe.filename} · {formatSize(file.probe.size_bytes)} · {file.probe.uses_multipart
        ? 'Multipart'
        : 'Single part'} · MD5 {file.probe.md5_hex}</span
    >
    {#if file.warning}<span class="caution">{file.warning}</span>{/if}
    {#if changes.flagged.length}<pre class="source-text caution">{changes.flagged.join('\n')}</pre>{/if}
    <div class="flow">
      <button class="btn btn-xs" onclick={compare} disabled={comparing}>Compare with a local archive</button>
      <span class="dim"
        >{file.previous.length
          ? 'Comparing against ' + file.previous.length + ' previous entries.'
          : 'No previous manifest. Publish once or select an older archive.'}</span
      >
    </div>
    {#if file.previous.length}
      <p class="dim">
        Changes are detected by path, size and CRC when available. Name-only listings cannot detect edits
        inside a file.
      </p>
      {#each [['Missing', changes.missing], ['New folders', changes.extra], ['Added', changes.added], ['Changed', changes.changed]] as [label, values]}
        {#if Array.isArray(values) && values.length}<details>
            <summary>{label} ({values.length})</summary>
            <pre class="source-text">{values.join('\n')}</pre>
          </details>{/if}
      {/each}
    {/if}
    <input class="input" placeholder="Find an archive path" bind:value={search} />
    <pre class="source-text">{paths
        .map((f) => f.path + (f.size === null ? '' : '  ·  ' + formatSize(f.size)))
        .join('\n')}</pre>
  </div>
</details>
