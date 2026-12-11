<script lang="ts">
  import { confirm } from '@tauri-apps/plugin-dialog';
  import { api, parseUiError } from '../api/commands';
  import { appStore } from '../stores/app.svelte';
  import { workspace } from '../stores/workspace.svelte';
  import type { validatePage } from '../bbcode/authoring';
  import { markdownToBbcode } from '../bbcode/converter';
  import AiDraft from './AiDraft.svelte';
  let {
    modId,
    checks,
    replace,
  }: {
    modId: string;
    checks: ReturnType<typeof validatePage>;
    replace: (text: string) => void;
  } = $props();
  let results = $state<Record<string, string>>({});
  let checking = $state(false);
  let project = $derived(workspace.projects[modId]);
  let cross = $state(''),
    running = $state(false);
  async function readme() {
    try {
      const text = markdownToBbcode(await api.readMarkdownFile(project.readme));
      if (
        await confirm('Replace the current description draft with the linked README?', {
          title: 'Import README',
        })
      )
        replace(text);
    } catch (e) {
      appStore.setError(e);
    }
  }
  async function check() {
    const links = checks.links;
    if (
      !(await confirm(
        'Send a HEAD request to the listed public HTTPS links? Sites will receive your IP address. Redirects will not be followed.',
        { title: 'Check ' + links.length + ' links' },
      ))
    )
      return;
    results = {};
    checking = true;
    try {
      for (const url of links) {
        try {
          results[url] = await api.checkLink(url);
        } catch (e) {
          results[url] = parseUiError(e).message;
        }
      }
    } finally {
      checking = false;
    }
  }
  async function compare() {
    running = true;
    cross = '';
    try {
      for (const m of appStore.activeMods) {
        const d = await api.loadModText(m.id, m.game_domain, m.game_scoped_id);
        cross += [d.name, d.remote_summary, d.remote_description].join('\n') + '\n\n';
      }
    } catch (e) {
      appStore.setError(e);
    } finally {
      running = false;
    }
  }
</script>

<div class="tools">
  <section class="stack">
    <h2>Page checks</h2>
    {#if checks.warnings.length}
      <div class="stack findings">
        {#each checks.warnings as warning}
          <span class="caution">{warning}</span>
        {/each}
      </div>
    {:else}
      <span class="dim">No markup warnings.</span>
    {/if}
    <div class="flow">
      <strong>Links ({checks.links.length})</strong>
      {#if checks.links.length}
        <button class="btn btn-xs" disabled={checking} onclick={check}>
          {checking ? 'Checking...' : 'Check links'}
        </button>
      {/if}
    </div>
    {#if checks.links.length}
      <div class="stack findings">
        {#each checks.links as link}
          <div>
            <span>{link}</span>
            {#if results[link]}
              <strong class:caution={results[link].includes('Broken')}>{results[link]}</strong>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </section>
  <section class="stack">
    <h2>Variables{project?.readme ? ' & README' : ''}</h2>
    <p class="dim">
      Use <code>{'{{mod_name}}'}</code>, <code>{'{{version}}'}</code> or custom variables from Projects. Review
      their values before publishing.
    </p>
    {#if project?.readme}
      <button class="btn" title={project.readme} onclick={readme}>Import README</button>
    {/if}
  </section>
  <section class="stack">
    <h2>Compare mods</h2>
    <p class="dim">Load published descriptions to check for conflicting instructions with AI.</p>
    <button class="btn" disabled={running} onclick={compare}>
      {running ? 'Loading...' : 'Load descriptions'}
    </button>
    {#if cross && !running}
      <AiDraft
        label="Compare descriptions with AI"
        instruction="Compare these published mod descriptions. Identify contradictory instructions, inconsistent links, credits or documentation. Cite the conflicting mods."
        context={cross}
      />
    {/if}
  </section>
</div>

<style>
  .tools {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(200px, 100%), 1fr));
    gap: 18px;
    align-items: start;
    overflow-wrap: anywhere;
  }
  section > :global(button) {
    align-self: flex-start;
    max-width: 100%;
    white-space: normal;
    height: auto;
    min-height: var(--ctrl-h);
  }
  .findings {
    width: 100%;
    max-height: min(22vh, 185px);
    overflow-y: auto;
    font-size: var(--font-size-sm);
  }
  .findings strong {
    display: block;
  }
</style>
