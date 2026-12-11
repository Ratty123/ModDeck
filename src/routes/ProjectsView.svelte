<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { workspace, record, blankProject, type Project } from '../lib/stores/workspace.svelte';
  import { api } from '../lib/api/commands';
  import { appStore } from '../lib/stores/app.svelte';
  import Tasks from '../lib/components/Tasks.svelte';
  import { markdownToBbcode } from '../lib/bbcode/converter';
  import { untrack } from 'svelte';
  const paths = [
    ['folder', 'Project folder'],
    ['repository', 'Git repository'],
    ['build', 'Build output folder'],
    ['readme', 'README file'],
    ['changelog', 'Changelog file'],
  ] as const;
  let id = $state(appStore.selectedMod?.id ?? '');
  let form = $state<Project>(untrack(() => getForm(id))),
    sync = $state(untrack(() => !!workspace.links[id])),
    busy = $state(false),
    commits = $state<string[]>([]);
  let current = $derived(appStore.mods.find((m) => m.id === id));
  function getForm(mid: string) {
    return untrack(() => ({ ...blankProject(), ...workspace.projects[mid] }));
  }
  let dirty = $derived(
    JSON.stringify(form) !== JSON.stringify({ ...blankProject(), ...workspace.projects[id] }) ||
      sync !== !!workspace.links[id],
  );
  async function choose(field: keyof Project) {
    const directory = field !== 'readme' && field !== 'changelog';
    const result = await open({
      directory,
      defaultPath: form.folder || undefined,
      filters: directory ? [] : [{ name: 'Markdown', extensions: ['md', 'markdown', 'txt'] }],
    });
    if (typeof result === 'string') {
      form[field] = result;
      if (field === 'folder' && !form.repository) form.repository = result;
    }
  }
  async function save() {
    if (!current) return;
    busy = true;
    try {
      const prior = workspace.links[id];
      if (sync && (!prior || prior.path !== form.readme)) {
        const content = markdownToBbcode(await api.readMarkdownFile(form.readme));
        const live = await api.loadModText(id, current.game_domain, current.game_scoped_id);
        const baseline = { summary: live.remote_summary ?? '', description: live.remote_description ?? '' };
        const link = { path: form.readme, last: '', baseline };
        if (live.draft && live.draft.description !== content) {
          link.last = content;
          workspace.readmeStatus[id] =
            'Existing local draft preserved. Use Import README in the editor to replace it.';
        }
        await record('readmeTrust', id, link);
        workspace.links[id] = link;
      } else if (!sync && prior) {
        await record('readmeTrust', id, null);
        delete workspace.links[id];
        delete workspace.readmeStatus[id];
      }
      await record('projects', id, form);
      workspace.projects[id] = { ...form };
      await workspace.syncReadmes();
      appStore.pushToast('success', 'Project saved.');
    } catch (e) {
      appStore.setError(e);
    } finally {
      busy = false;
    }
  }
  async function log() {
    try {
      commits = await api.gitLog(form.repository);
    } catch (e) {
      appStore.setError(e);
    }
  }
</script>

<section class="work-page">
  <header class="page-heading">
    <h1>Projects & Tasks</h1>
    <select
      title={current?.name}
      class="select"
      aria-label="Project mod"
      value={id}
      disabled={busy}
      onchange={(e) => {
        id = e.currentTarget.value;
        form = getForm(id);
        sync = !!workspace.links[id];
        commits = [];
        appStore.selectedModId = id;
      }}
      >{#each appStore.modsForPicker(id) as m}<option value={m.id}>{m.name} ({m.game_domain})</option>{/each}</select
    >
  </header>
  {#if current}
    <div class="work-grid">
      <fieldset class="panel stack" disabled={busy}>
        <h2>Local project</h2>
        <p class="dim">Release Manager uses these paths for archives, Git commits and changelogs.</p>
        {#each paths as [field, label]}
          <label
            >{label}
            <span class="flow"
              ><input class="input grow" bind:value={form[field]} placeholder="Optional" /><button
                class="btn"
                onclick={() => choose(field)}>Browse</button
              ></span
            >
          </label>
        {/each}
        <label class="toggle"
          ><input type="checkbox" bind:checked={sync} />Sync README changes into the local description draft</label
        >
        {#if sync}<p class="dim">
            Runs every minute while signed in. Publishing always requires review. {workspace.readmeStatus[
              id
            ] ?? ''}
          </p>{/if}
        <details open={!!form.variables}>
          <summary>Custom description variables</summary><label
            >One variable per line
            <textarea
              class="textarea"
              rows="3"
              placeholder="support_url=https://..."
              bind:value={form.variables}
            ></textarea>
          </label>
        </details>
        <div class="flow">
          <button class="btn btn-primary" disabled={sync && !form.readme} onclick={save}
            >{busy ? 'Saving...' : 'Save project'}</button
          >
          {#if dirty}<span class="caution">Unsaved project settings</span>{/if}
          {#if form.repository}<button class="btn" onclick={log}>Recent commits</button>{/if}
        </div>
        {#if commits.length}<pre class="source-text">{commits.join('\n')}</pre>{/if}
      </fieldset>
      <div class="stack project-work">
        <div class="panel stack notes">
          <h2>Private development notes</h2>
          <textarea
            class="textarea"
            aria-label="Development notes"
            rows="8"
            value={workspace.projects[id]?.notes ?? ''}
            placeholder="Ideas, tests, decisions and plans..."
            oninput={(e) => {
              form.notes = e.currentTarget.value;
              const project = { ...blankProject(), ...workspace.projects[id], notes: form.notes };
              workspace.projects[id] = project;
              void record('projects', id, project);
            }}
          ></textarea>
          <p class="dim">Notes save locally as you type.</p>
        </div>
        <div class="panel stack">
          <h2>Tasks & reminders</h2>
          {#key id}<Tasks modId={id} />{/key}
        </div>
        <div class="flow shortcuts">
          <button class="btn" onclick={() => appStore.openEditorForMod(id)}>Edit description</button>
          <button class="btn" onclick={() => appStore.openPublishForMod(id)}>Prepare release</button>
          <button class="btn" onclick={() => appStore.openBugsForMod(id)}>Review bugs</button>
        </div>
      </div>
    </div>
  {:else}
    <p class="panel">Sync your mods to link a local project.</p>
  {/if}
</section>

<style>
  .work-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .work-grid > div.stack {
    gap: var(--gap);
  }
  .work-grid > fieldset {
    gap: 10px;
  }
  .panel textarea {
    font-size: var(--font-size);
  }
  @container workspace (min-width: 1450px) {
    .work-grid {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr) minmax(0, 1fr);
      grid-template-rows: auto 1fr;
    }
    .project-work {
      display: contents;
    }
    .work-grid > fieldset,
    .notes {
      grid-row: 1 / span 2;
    }
    .notes {
      align-self: stretch;
    }
    .notes textarea {
      flex: 1;
    }
    .shortcuts {
      grid-column: 3;
    }
  }
  @container workspace (max-width: 680px) {
    .work-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
