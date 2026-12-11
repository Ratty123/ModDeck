<script lang="ts">
  import { open, confirm } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onMount, untrack } from 'svelte';
  import { api, parseUiError } from '../lib/api/commands';
  import { appStore } from '../lib/stores/app.svelte';
  import { releases } from '../lib/stores/releases.svelte';
  import { workspace, record, flushRecords } from '../lib/stores/workspace.svelte';
  import {
    nextVersion,
    newPlan,
    validatePlan,
    formatSize,
    preset,
    fileKey,
    outstanding,
    type ReleasePlan,
    type Package,
    type Preset,
  } from '../lib/release';
  import { expand } from '../lib/bbcode/authoring';
  import ConfirmWriteDialog from '../lib/components/ConfirmWriteDialog.svelte';
  import ArchiveDetails from '../lib/components/ArchiveDetails.svelte';
  import NavIcon from '../lib/components/NavIcon.svelte';
  import AiDraft from '../lib/components/AiDraft.svelte';
  import type {
    ArchiveItem,
    Changelog,
    FileVersion,
    ModFileWithAggregates,
    ModBug,
    UploadHistoryEntry,
  } from '../lib/types/ipc';

  const initial = appStore.selectedMod;
  let selected = $state(releases.running ? releases.active!.modId : (initial?.id ?? ''));
  let plan = $state<ReleasePlan>(newPlan('', '', null));
  let drafts = $state<Record<string, ReleasePlan>>({});
  let presets = $state<Record<string, Preset>>({}),
    manifests = $state<Record<string, ArchiveItem[]>>({});
  let files = $state<ModFileWithAggregates[]>([]),
    versions = $state<Record<string, FileVersion[]>>({});
  let logs = $state<Changelog[]>([]),
    history = $state<UploadHistoryEntry[]>([]),
    bugs = $state<ModBug[]>([]);
  let busy = $state(false),
    review = $state(false),
    ready = $state(false),
    status = $state(''),
    commits = $state<string[]>([]);
  let section = $state<'prepare' | 'files' | 'history'>('prepare');
  let dragging = $state(false);
  let mod = $derived(appStore.mods.find((m) => m.id === selected));
  let project = $derived(workspace.projects[selected]);
  let locked = $derived(busy || releases.running || plan.completed === true || review);
  let started = $derived(plan.files.some((f) => f.attempted));
  let errors = $derived(validatePlan(plan, { requireFiles: false }));
  let queue = $derived(outstanding(plan));
  let localDrafts = $derived(Object.values(drafts).filter((d) => d.modId === selected && !d.completed));
  let otherDrafts = $derived(localDrafts.filter((d) => d.id !== plan.id));
  let hasContent = $derived(
    !!(
      drafts[plan.id] ||
      plan.files.length ||
      plan.fixes.length ||
      plan.changelog ||
      plan.text ||
      plan.version !== nextVersion(mod?.version ?? null)
    ),
  );
  let publicFixes = $derived(
    plan.fixes
      .filter((b) => !b.private)
      .map((b) => '- Fixed ' + b.title + ' (#' + b.id + ')')
      .join('\n'),
  );
  let material = $derived(
    JSON.stringify(
      {
        version: plan.version,
        files: plan.files.map((f) => ({
          name: f.name,
          category: f.file_category,
          notes: f.description,
          archive: f.probe.filename,
          inspection: f.warning,
        })),
        changes: plan.changelog,
        fixes: publicFixes,
        commits,
      },
      null,
      2,
    ),
  );
  let warnings = $derived(
    plan.files.flatMap((f) => {
      if (f.result) return [];
      const old = history.find((h) => h.md5_hex === f.probe.md5_hex);
      const out: string[] = [];
      if (old) out.push(f.name + ' matches ' + old.mod_name + ' v' + old.version + ' by MD5.');
      if (f.target && versions[f.target]?.some((v) => v.version === plan.version))
        out.push(f.name + ' already has v' + plan.version + ' on Nexus.');
      if (f.warning) out.push(f.warning);
      return out;
    }),
  );
  let diffs = $derived([
    ...(plan.changelog && !plan.posted
      ? [{ label: 'Append changelog', before: '', after: plan.changelog.trim() }]
      : []),
    ...(plan.text && !plan.text.done
      ? (['summary', 'description'] as const)
          .filter((k) => plan.text!.before[k] !== plan.text!.after[k])
          .map((k) => ({ label: k, before: plan.text!.before[k], after: plan.text!.after[k] }))
      : []),
    ...plan.fixes
      .filter((f) => f.reply.trim() && !f.replied)
      .map((f) => ({ label: 'Reply #' + f.id, before: '', after: f.reply })),
  ]);

  // Autosave edited plans, but leave a freshly opened, empty plan off disk.
  $effect(() => {
    if (!ready || busy || releases.running || plan.completed || !plan.modId) return;
    const serialized = JSON.stringify(plan);
    if (!hasContent) return;
    const timer = setTimeout(() => {
      untrack(() => {
        const data: ReleasePlan = JSON.parse(serialized);
        void record('releases', data.id, data).then(() => {
          if (!drafts[data.id]) drafts[data.id] = data;
        });
      });
    }, 800);
    return () => clearTimeout(timer);
  });
  async function save(silent = false) {
    if (!plan.modId || plan.completed || (silent && !hasContent)) return;
    const current = plan;
    await record('releases', current.id, current);
    drafts[current.id] = current;
    if (!silent) appStore.pushToast('success', 'Release draft saved.');
  }
  function fresh() {
    if (!mod) return;
    plan = newPlan(mod.id, mod.name, mod.version);
  }
  async function switchDraft(id?: string) {
    await save(true);
    releases.clear();
    commits = [];
    if (!id) return fresh();
    plan = drafts[id];
    for (const target of new Set(plan.files.map((f) => f.target).filter(Boolean))) {
      if (!versions[target]) await getVersions(target);
    }
  }
  async function load(id: string, keep = false) {
    ready = false;
    busy = true;
    status = '';
    try {
      selected = id;
      appStore.selectedModId = id;
      files = [];
      logs = [];
      versions = {};
      bugs = [];
      commits = [];
      await flushRecords();
      [drafts, presets, manifests, history] = await Promise.all([
        api.records<ReleasePlan>('releases'),
        api.records<Preset>('presets'),
        api.records<ArchiveItem[]>('manifests'),
        api.listUploadHistory(100000),
      ]);
      if (!keep) {
        if (releases.active?.modId === id && (releases.running || !releases.active.completed))
          plan = releases.active;
        else if (localDrafts.length) plan = localDrafts.at(-1)!;
        else fresh();
      }
      ready = true;
      const outcomes = await Promise.allSettled([
        api.listModFiles(id),
        api.changelogs(id),
        api.listBugs({ mod_id: id, state: 'open', sort: 'last_activity' }),
      ] as const);
      if (outcomes[0].status === 'fulfilled') files = outcomes[0].value;
      if (outcomes[1].status === 'fulfilled') logs = outcomes[1].value;
      if (outcomes[2].status === 'fulfilled') bugs = outcomes[2].value.bugs;
      if (outcomes.some((o) => o.status === 'rejected'))
        status = 'Some Nexus details could not load. Refresh to try again.';
      for (const target of new Set(plan.files.map((f) => f.target).filter(Boolean)))
        await getVersions(target);
    } catch (e) {
      appStore.setError(e);
    } finally {
      busy = false;
    }
  }
  async function getVersions(id: string) {
    const modId = selected;
    try {
      const result = await api.fileVersions(id);
      if (modId === selected) versions[id] = result;
    } catch (e) {
      appStore.setError(e);
    }
  }
  async function changeTarget(f: Package, id: string) {
    f.target = id;
    const target = files.find((t) => t.id === id);
    if (target) f.name = target.name;
    const saved = presets[fileKey(plan.modId, f)] ?? (!id ? presets[selected + '/new'] : null);
    if (saved) Object.assign(f, saved);
    else if (!id)
      f.name = f.probe.filename
        .replace(/\.[^.]+$/, '')
        .replace(/[^a-zA-Z0-9 _'().-]/g, ' ')
        .slice(0, 50);
    f.previous = manifests[fileKey(plan.modId, f)] ?? [];
    if (target && !versions[id]) await getVersions(id);
    if (target && !saved && f.target === target.id) {
      const recent = versions[target.id]?.[0];
      if (recent && ['optional', 'main', 'miscellaneous'].includes(recent.category)) {
        f.file_category = recent.category as Package['file_category'];
        f.primary_mod_manager_download = recent.is_primary && f.file_category === 'main';
      }
    }
  }
  async function savePreset(f: Package) {
    const key = f.target ? fileKey(selected, f) : selected + '/new';
    presets[key] = preset(f);
    await record('presets', key, presets[key]);
    appStore.pushToast('success', 'Publishing preset saved.');
  }
  async function add(paths: string[]) {
    if (locked || !ready || !mod || started) return;
    busy = true;
    try {
      for (const path of paths) {
        status = 'Inspecting ' + path;
        const probe = await api.probeArchive(path);
        let items: ArchiveItem[] = [],
          warning = '';
        try {
          items = await api.inspectArchive(path);
        } catch (e) {
          warning = parseUiError(e).message;
        }
        const main = !plan.files.length;
        const f: Package = {
          id: crypto.randomUUID(),
          path,
          items,
          previous: [],
          warning,
          probe,
          target: '',
          name: probe.filename
            .replace(/\.[^.]+$/, '')
            .replace(/[^a-zA-Z0-9 _'().-]/g, ' ')
            .slice(0, 50),
          file_category: main ? 'main' : 'optional',
          description: '',
          primary_mod_manager_download: main,
          allow_mod_manager_download: true,
          show_requirements_pop_up: false,
          archive_existing_file: true,
          update_mod_version: main,
        };
        const matched = files.find((t) => t.name === f.name);
        await changeTarget(f, matched?.id ?? (main && files.length === 1 ? files[0].id : ''));
        plan.files.push(f);
      }
      await save(true);
    } catch (e) {
      appStore.setError(e);
    } finally {
      busy = false;
      status = '';
    }
  }
  async function pick() {
    const result = await open({
      multiple: true,
      defaultPath: project?.build || project?.folder || undefined,
      filters: [{ name: 'Archives', extensions: ['zip', '7z', 'rar', 'tar', 'gz'] }],
    });
    if (result) await add(result);
  }
  async function attach() {
    if (!mod) return;
    try {
      const t = await api.loadModText(mod.id, mod.game_domain, mod.game_scoped_id);
      if (!t.draft) throw new Error('Save a description draft in the editor first.');
      const before = { summary: t.remote_summary ?? '', description: t.remote_description ?? '' };
      if (
        (t.draft.base_description !== null && t.draft.base_description !== before.description) ||
        (t.draft.base_summary !== null && t.draft.base_summary !== before.summary)
      )
        throw new Error('Resolve remote edits in the description editor first.');
      const context = { ...mod, version: plan.version };
      const after = {
        summary: expand(t.draft.summary ?? before.summary, context, project?.variables)
          .trim()
          .replace(/\s+/g, ' '),
        description: expand(t.draft.description ?? before.description, context, project?.variables),
      };
      if (/\{\{[\w-]+\}\}/.test(after.summary + after.description))
        throw new Error('Resolve unknown variables in the description editor first.');
      plan.text = { before, after, draftStamp: t.draft.updated_at };
    } catch (e) {
      appStore.setError(e);
    }
  }
  async function loadLog() {
    try {
      commits = await api.gitLog(project.repository || project.folder);
    } catch (e) {
      appStore.setError(e);
    }
  }
  function append(text: string) {
    plan.changelog = [plan.changelog.trim(), text.trim()].filter(Boolean).join('\n');
  }
  async function importNotes(path?: string) {
    try {
      const p =
        path ||
        (await open({ filters: [{ name: 'Markdown or text', extensions: ['md', 'txt', 'markdown'] }] }));
      if (typeof p === 'string') append(await api.readMarkdownFile(p));
    } catch (e) {
      appStore.setError(e);
    }
  }
  function toggleFix(b: ModBug) {
    const index = plan.fixes.findIndex((f) => f.id === b.id);
    if (index >= 0) plan.fixes.splice(index, 1);
    else plan.fixes.push({ id: b.id, title: b.title, reply: '', private: b.is_private, locked: b.is_locked });
  }
  async function resetPackage(f: Package) {
    if (
      f.result ||
      !(await confirm(
        'Recheck the file and start a fresh upload on the next confirmation? Verify Nexus first if the previous attachment may have succeeded.',
        { title: 'Reset incomplete file' },
      ))
    )
      return;
    busy = true;
    try {
      const chosen = await open({
        defaultPath: f.path,
        filters: [{ name: 'Archives', extensions: ['zip', '7z', 'rar', 'tar', 'gz'] }],
      });
      if (typeof chosen !== 'string') return;
      const probe = await api.probeArchive(chosen);
      f.path = chosen;
      f.probe = probe;
      f.id = crypto.randomUUID();
      f.attempted = false;
      f.warning = '';
      f.items = [];
      try {
        f.items = await api.inspectArchive(chosen);
      } catch (e) {
        f.warning = parseUiError(e).message;
      }
      await save();
    } catch (e) {
      appStore.setError(e);
    } finally {
      busy = false;
    }
  }
  async function publish() {
    if (!review || plan.modId !== selected || busy || releases.running || !plan.files.length || errors.length)
      return;
    review = false;
    await releases.run(plan);
    if (alive && appStore.route === 'publish') await load(plan.modId, true);
  }
  async function reconcile(f: Package) {
    try {
      const current = await api.listModFiles(selected);
      const t = current.find((t) => (f.target ? t.id === f.target : t.name === f.name));
      if (!t) throw new Error('The selected file was not found on Nexus.');
      const version = (await api.fileVersions(t.id)).find(
        (v) => v.version === plan.version && v.size_in_bytes === f.probe.size_bytes,
      );
      if (!version) throw new Error('No matching version and size on Nexus.');
      if (
        await confirm(
          'Verify ' +
            t.name +
            ' v' +
            version.version +
            ' on Nexus. Mark this step complete locally? The file will not be sent again.',
          { title: 'Reconcile interrupted upload' },
        )
      ) {
        f.result = {
          created_id: version.id,
          md5_hex: f.probe.md5_hex,
          upload_id:
            history.find(
              (h) => h.mod_id === selected && h.md5_hex === f.probe.md5_hex && h.version === plan.version,
            )?.upload_id ?? '',
          changelog_posted: false,
        };
        await save();
      }
    } catch (e) {
      appStore.setError(e);
    }
  }
  async function discard() {
    if (
      !(await confirm(
        'Remove this local release plan? Files already published on Nexus will remain available.',
        { title: 'Discard draft' },
      ))
    )
      return;
    await record('releases', plan.id, null);
    delete drafts[plan.id];
    releases.clear();
    commits = [];
    fresh();
  }
  let alive = true;
  onMount(() => {
    if (selected) void load(selected);
    const drop = getCurrentWebview().onDragDropEvent((e) => {
      dragging =
        section === 'prepare' &&
        ready &&
        !locked &&
        !started &&
        (e.payload.type === 'enter' || e.payload.type === 'over');
      if (section === 'prepare' && e.payload.type === 'drop') void add(e.payload.paths);
    });
    return () => {
      void drop.then((fn) => fn());
      if (ready && !releases.running && !plan.completed) void save(true);
      alive = false;
    };
  });
</script>

<section class="work-page release">
  <header class="page-heading">
    <h1>Release Manager</h1>
    <select
      aria-label="Mod"
      class="select"
      value={selected}
      title={mod?.name}
      disabled={busy || releases.running || review}
      onchange={async (e) => {
        const id = e.currentTarget.value;
        if (ready) await save(true);
        await load(id);
      }}
    >
      {#each appStore.modsForPicker(selected) as m}<option value={m.id}>{m.name} ({m.game_domain})</option>{/each}
    </select>
    <button
      class="btn"
      disabled={!selected || busy || releases.running || review}
      onclick={() => load(selected, ready)}
    >
      <NavIcon name="sync" spin={busy} /> Refresh
    </button>
  </header>
  {#if ready}
    <nav class="section-tabs" aria-label="Release Manager views">
      <button aria-pressed={section === 'prepare'} onclick={() => (section = 'prepare')}
        >Prepare release</button
      >
      <button aria-pressed={section === 'files'} onclick={() => (section = 'files')}
        >Nexus files <span class="count tnum">{files.length}</span></button
      >
      <button aria-pressed={section === 'history'} onclick={() => (section = 'history')}
        >Upload history</button
      >
      {#if section === 'prepare'}
        <div class="flow draft-actions">
          {#if !plan.completed && hasContent}
            <button class="btn btn-xs subtle" disabled={locked} onclick={discard}>Discard</button>
          {/if}
          {#if hasContent || plan.completed}
            <button
              class="btn btn-xs"
              disabled={busy || releases.running || review}
              onclick={() => switchDraft()}>New draft</button
            >
          {/if}
          {#if !plan.completed}<button class="btn btn-xs" disabled={locked} onclick={() => save()}
              >Save draft</button
            >{/if}
        </div>
      {/if}
    </nav>
    {#if status}<div role="status" class="dim">{status}</div>{/if}
    {#if releases.running}
      <div class="panel stack">
        <div class="flow">
          <strong class="grow">{releases.stage} · {releases.progress?.message ?? ''}</strong>
          <button class="btn" disabled={releases.stopping} onclick={() => releases.stop()}
            >{releases.stopping ? 'Stopping...' : 'Stop release'}</button
          >
        </div>
        <progress max="100" value={releases.progress?.percent ?? 0} style="width:100%"></progress>
        <span class="dim"
          >You can continue working in other tabs. An in-flight Nexus write will finish before stopping.</span
        >
      </div>
    {:else if plan.completed}
      <div class="panel flow">
        <strong class="verified grow">Published {plan.modName} v{plan.version}</strong><button
          class="btn"
          onclick={() => appStore.openStatsForMod(selected)}>View performance</button
        >
      </div>
    {:else if plan.lastError}
      <div class="panel stack">
        <strong class="caution">{plan.lastError}</strong><span>Remaining steps · {queue.join(', ')}</span>
      </div>
    {/if}

    {#if section === 'prepare'}
      {#key plan.id}
        <div class="composer">
          <div class="stack content materials">
            <fieldset class="panel stack files" class:dragging disabled={locked}>
              <div class="flow">
                <h2 class="grow">Release files</h2>
                {#if plan.files.length}
                  <span class="dim"
                    >{plan.files.length}
                    {plan.files.length === 1 ? 'archive' : 'archives'} · {formatSize(
                      plan.files.reduce((sum, f) => sum + f.probe.size_bytes, 0),
                    )}</span
                  >
                  <button class="btn" disabled={started} onclick={pick}>Add archives</button>
                {/if}
              </div>
              {#if !plan.files.length}
                <div class="drop-area">
                  <NavIcon name="publish" size={30} />
                  <strong>{dragging ? 'Drop to add archives' : 'Drop archives here'}</strong>
                  <span class="dim">ZIP, 7Z, RAR, TAR or GZ</span>
                  <button class="btn btn-primary" onclick={pick}>Add archives</button>
                  {#if project?.build}<span class="dim">{project.build}</span>{/if}
                </div>
              {/if}
              {#each plan.files as f, i (f.id)}
                <details class="archive" open={i === 0 || (f.attempted && !f.result)}>
                  <summary>
                    <span>{f.probe.filename} · {formatSize(f.probe.size_bytes)}</span>
                    <span class="file-info" class:verified={!!f.result}>
                      {f.result
                        ? 'Published · ' + f.result.created_id
                        : f.file_category +
                          ' · ' +
                          (f.target
                            ? 'Update ' + (files.find((t) => t.id === f.target)?.name || '#' + f.target)
                            : 'New file')}
                    </span>
                  </summary>
                  <div class="stack archive-body">
                    <fieldset disabled={f.attempted || locked} class="stack">
                      <div class="file-fields">
                        <label class="grow"
                          >Nexus target<select
                            class="select"
                            title={files.find((t) => t.id === f.target)?.name || 'New file'}
                            value={f.target}
                            onchange={(e) => changeTarget(f, e.currentTarget.value)}
                          >
                            <option value="">New file</option>{#each files as target}<option value={target.id}
                                >{target.name} ({target.versions_count} versions)</option
                              >{/each}
                          </select></label
                        >
                        <label class="grow"
                          >File name<input class="input" maxlength="50" bind:value={f.name} /></label
                        >
                        <label
                          >Category<select
                            class="select"
                            value={f.file_category}
                            onchange={(e) => {
                              f.file_category = e.currentTarget.value as Package['file_category'];
                              if (f.file_category !== 'main') f.primary_mod_manager_download = false;
                            }}
                            >{#each ['main', 'optional', 'miscellaneous'] as cat}<option value={cat}
                                >{cat[0].toUpperCase() + cat.slice(1)}</option
                              >{/each}</select
                          ></label
                        >
                      </div>
                      <input
                        class="input"
                        aria-label="File description"
                        placeholder="Optional file description"
                        maxlength="255"
                        bind:value={f.description}
                      />
                      <div class="file-options">
                        <label class="toggle"
                          ><input
                            type="checkbox"
                            bind:checked={f.primary_mod_manager_download}
                            disabled={f.file_category !== 'main'}
                          />Primary</label
                        >
                        <label class="toggle"
                          ><input type="checkbox" bind:checked={f.allow_mod_manager_download} />Manager
                          downloads</label
                        >
                        <label class="toggle"
                          ><input type="checkbox" bind:checked={f.show_requirements_pop_up} />Requirements
                          popup</label
                        >
                        <label class="toggle"
                          ><input type="checkbox" bind:checked={f.update_mod_version} />Update mod version</label
                        >
                        {#if f.target}<label class="toggle"
                            ><input type="checkbox" bind:checked={f.archive_existing_file} />Archive old
                            version</label
                          >{/if}
                      </div>
                    </fieldset>
                    <ArchiveDetails file={f} />
                    {#if !f.result}
                      <div class="flow">
                        {#if f.attempted}
                          <button class="btn btn-xs" onclick={() => reconcile(f)}
                            >Verify on Nexus & mark complete</button
                          >
                          <button class="btn btn-xs" onclick={() => resetPackage(f)}
                            >Reset incomplete file</button
                          >
                        {:else}
                          <button class="btn btn-xs" onclick={() => savePreset(f)}
                            >Save preset for {f.target ? 'target file' : 'new files'}</button
                          >
                          <button class="btn btn-xs subtle" onclick={() => plan.files.splice(i, 1)}
                            >Remove</button
                          >
                        {/if}
                      </div>
                    {/if}
                  </div>
                </details>
              {/each}
            </fieldset>
            <fieldset class="panel stack notes" disabled={locked || plan.posted}>
              <div class="flow">
                <h2>Changelog</h2>
                <span class="dim">{plan.posted ? 'Posted' : 'Optional'}</span>
              </div>
              <textarea
                aria-label="Changelog"
                class="textarea"
                rows="6"
                bind:value={plan.changelog}
                placeholder="What changed in this version?"
              ></textarea>
              <div class="flow">
                <button class="btn btn-xs" onclick={() => importNotes()}>Import Markdown</button>
                {#if project?.changelog}
                  <button class="btn btn-xs" onclick={() => importNotes(project.changelog)}
                    >Project changelog</button
                  >
                {/if}
                {#if publicFixes}<button class="btn btn-xs" onclick={() => append(publicFixes)}
                    >Append fixes</button
                  >{/if}
                {#if project?.repository || project?.folder}<button class="btn btn-xs" onclick={loadLog}
                    >Git commits</button
                  >{/if}
                <AiDraft
                  label="Draft notes with AI"
                  instruction="Draft concise release notes from the selected fixes and commits. Do not invent changes."
                  context={material}
                  accept={(v) => (plan.changelog = v)}
                />
              </div>
              {#if commits.length}<div class="scrollbox stack">
                  <button
                    class="btn btn-xs"
                    onclick={() => append(commits.map((c) => '- ' + c.slice(c.indexOf(' ') + 1)).join('\n'))}
                    >Append all</button
                  >
                  {#each commits as c}<div class="flow">
                      <span class="grow">{c}</span><button
                        class="btn btn-xs"
                        onclick={() => append('- ' + c.slice(c.indexOf(' ') + 1))}>Add</button
                      >
                    </div>{/each}
                </div>{/if}
            </fieldset>
          </div>
          <aside class="stack content">
            <div class="panel stack details">
              <div class="flow">
                <h2 class="grow">Release details</h2>
                <span class="state" class:verified={plan.completed}
                  >{plan.completed ? 'Published' : releases.running ? 'Publishing' : 'Draft'}</span
                >
              </div>
              {#if otherDrafts.length}
                <label
                  >Saved release drafts
                  <select
                    class="select"
                    disabled={busy || releases.running || review}
                    value={plan.id}
                    onchange={(e) => switchDraft(e.currentTarget.value)}
                  >
                    <option value={plan.id}
                      >{plan.completed ? 'Published' : drafts[plan.id] ? 'Current draft' : 'New draft'} · v{plan.version}</option
                    >
                    {#each otherDrafts as d}
                      <option value={d.id}
                        >v{d.version} · {d.files[0]?.name || 'Draft'} · {d.id.slice(0, 6)}</option
                      >
                    {/each}
                  </select>
                </label>
              {/if}
              <label>
                <span class="flow"
                  ><strong class="grow">{plan.completed ? 'Published version' : 'New version'}</strong>
                  {#if mod?.version && !plan.completed}<span class="dim">Current v{mod.version}</span>{/if}
                </span>
                <input
                  class="input"
                  aria-label="New version"
                  disabled={locked || started || !!plan.text}
                  maxlength="50"
                  bind:value={plan.version}
                />
              </label>
              {#if plan.text && !started && !plan.completed}<p class="dim">
                  Detach the page draft to change the version.
                </p>{/if}
              <div class="extras">
                <details open={plan.fixes.length > 0}>
                  <summary>
                    <span class="extra-label"><NavIcon name="bugs" size={16} />Fixes & replies</span>
                    <span class="dim"
                      >{plan.fixes.length ? plan.fixes.length + ' selected' : bugs.length + ' open'}</span
                    >
                  </summary>
                  <fieldset class="stack" disabled={locked}>
                    {#if bugs.length || plan.fixes.length}
                      <p class="dim">
                        Mark selected reports fixed in v{plan.version} after publishing. Private reports stay out
                        of generated notes.
                      </p>
                      <div class="scrollbox">
                        {#each bugs as b}
                          <label class="toggle work-row"
                            ><input
                              type="checkbox"
                              disabled={started}
                              checked={plan.fixes.some((f) => f.id === b.id)}
                              onchange={() => toggleFix(b)}
                            />#{b.id}
                            {b.title}
                            {b.is_private ? '(private)' : ''}</label
                          >
                        {/each}
                      </div>
                      {#each plan.fixes as b (b.id)}
                        <strong
                          >#{b.id} {b.title} {b.fixed ? '· Fixed' : ''} {b.replied ? '· Replied' : ''}</strong
                        >
                        {#if !b.locked && !b.replied}
                          <textarea
                            class="textarea"
                            rows="2"
                            aria-label={'Reply to report #' + b.id}
                            placeholder="Optional reply to reporter"
                            maxlength="5000"
                            bind:value={b.reply}
                          ></textarea>
                        {/if}
                        {#if !b.fixed && (started || !bugs.some((report) => report.id === b.id))}<button
                            class="btn btn-xs"
                            onclick={() => (plan.fixes = plan.fixes.filter((f) => f.id !== b.id))}
                            >Skip this report</button
                          >{/if}
                      {/each}
                    {:else}<p class="dim">No open reports loaded for this mod.</p>{/if}
                  </fieldset>
                </details>
                <details>
                  <summary>
                    <span class="extra-label"><NavIcon name="editor" size={16} />Mod description</span>
                    <span class="dim" class:verified={!!plan.text}
                      >{plan.text?.done ? 'Updated' : plan.text ? 'Attached' : 'Optional'}</span
                    >
                  </summary>
                  <fieldset class="stack" disabled={locked}>
                    <p class="dim">
                      {plan.text
                        ? 'Review the summary and description changes before publishing.'
                        : 'Include a saved draft from the Description Editor in this release.'}
                    </p>
                    <div class="flow">
                      <button class="btn" disabled={!!plan.text?.done} onclick={attach}
                        >{plan.text ? 'Reload page draft' : 'Include page draft'}</button
                      >
                      {#if plan.text}<button
                          class="btn"
                          disabled={!!plan.text.done}
                          onclick={() => (plan.text = undefined)}>Detach page changes</button
                        >{/if}
                    </div>
                  </fieldset>
                </details>
              </div>
              {#if !plan.completed}
                <fieldset class="stack" disabled={locked}>
                  {#if plan.files.length || plan.changelog.trim() || plan.fixes.length}
                    <div class="flow">
                      <AiDraft
                        label="Review release with AI"
                        instruction="Check this release plan for missing information, unclear installation steps and contradictory notes."
                        context={material}
                      />
                    </div>
                  {/if}
                  {#each [...errors, ...warnings] as note}
                    <span class="caution">{note}</span>
                  {/each}
                  <button
                    class="btn review"
                    class:btn-primary={plan.files.length > 0}
                    disabled={!plan.files.length || errors.length > 0}
                    onclick={() => (review = true)}
                  >
                    {started ? 'Review remaining steps' : 'Review release'}{plan.files.length
                      ? ' (' + queue.length + ')'
                      : ''}
                    <svg
                      aria-hidden="true"
                      width="16"
                      height="16"
                      viewBox="0 0 16 16"
                      stroke="currentColor"
                      fill="none"
                      stroke-width="1.5"><path d="M2 8h11m-5-5 5 5-5 5" /></svg
                    >
                  </button>
                  <p class="dim review-note">
                    {plan.files.length
                      ? 'You’ll confirm the changes before publishing.'
                      : 'Add an archive to review this release.'}
                  </p>
                </fieldset>
              {/if}
            </div>
          </aside>
        </div>
      {/key}
    {:else if section === 'files'}
      <div class="catalog">
        <section class="panel">
          <h2>Nexus files</h2>
          {#each files as f}
            <div class="work-row stack">
              <div class="flow">
                <div class="grow">
                  <strong>{f.name}</strong>
                  <div class="dim">{f.versions_count} versions · {f.archived_count} archived</div>
                </div>
                <button class="btn btn-xs" onclick={() => getVersions(f.id)}
                  >{versions[f.id] ? 'Refresh versions' : 'Load versions'}</button
                >
              </div>
              {#each versions[f.id] ?? [] as v}
                <span class="dim"
                  >v{v.version} · {v.category}
                  {v.is_primary ? '· Primary' : ''} · {formatSize(v.size_in_bytes)} · {v.uploaded_at?.slice(
                    0,
                    10,
                  ) ?? ''}</span
                >
              {/each}
            </div>
          {:else}<p class="dim">{busy ? 'Loading files...' : 'No files loaded.'}</p>{/each}
        </section>
        <section class="panel">
          <h2>Changelogs</h2>
          {#each logs as log}
            <details class="work-row">
              <summary>v{log.version}</summary>
              <pre class="source-text">{log.entries.join('\n')}</pre>
            </details>
          {:else}<p class="dim">No changelogs loaded.</p>{/each}
        </section>
      </div>
    {:else}
      <section class="panel">
        <h2>Upload history</h2>
        {#each history.filter((h) => h.mod_id === selected) as h}
          <div class="work-row flow">
            <div class="grow">
              <strong>{h.file_name} v{h.version}</strong>
              <div class="dim">{h.archive_filename} · {formatSize(h.size_bytes)}</div>
            </div>
            <span class="dim">{new Date(h.created_at).toLocaleString()}</span>
            <strong>{h.status}</strong>
          </div>
        {:else}<p class="dim">No uploads recorded for {plan.modName}.</p>{/each}
      </section>
    {/if}
    <ConfirmWriteDialog
      open={review}
      title={'Publish v' + plan.version}
      description={started
        ? 'Only the steps below will run. Completed steps will be skipped.'
        : 'Check the changes below before sending them to Nexus.'}
      targetLabel={plan.modName + ' (#' + plan.modId + ')'}
      endpointLabel={queue.length + (queue.length === 1 ? ' action' : ' actions')}
      summaryBullets={[
        ...plan.fixes
          .filter((f) => !f.fixed)
          .map((f) => 'Mark #' + f.id + ' ' + f.title + ' fixed in ' + plan.version),
      ]}
      diffSections={diffs}
      onConfirm={publish}
      onCancel={() => (review = false)}
    >
      {#each warnings as warning}<p class="caution">{warning}</p>{/each}
      {#each plan.files.filter((f) => !f.result) as file (file.id)}
        <section class="review-file">
          <div class="flow">
            <strong class="grow">{file.name}</strong>
            <span class="dim">{file.file_category} · {formatSize(file.probe.size_bytes)}</span>
          </div>
          <div>
            {file.target
              ? 'Update #' +
                file.target +
                (file.archive_existing_file
                  ? ' and archive the previous version'
                  : ' and keep the previous version')
              : 'Create a new file'}
          </div>
          {#if file.description}<div>{file.description}</div>{/if}
          <div class="dim">
            {file.primary_mod_manager_download ? 'Primary download' : 'Secondary download'} ·
            {file.allow_mod_manager_download ? 'Manager downloads enabled' : 'Manual downloads only'} ·
            {file.show_requirements_pop_up ? 'Show requirements' : 'No requirements popup'} ·
            {file.update_mod_version ? 'Update mod version' : 'Keep mod version'}
          </div>
          <div class="dim mono">{file.path}<br />MD5 {file.probe.md5_hex}</div>
        </section>
      {/each}
    </ConfirmWriteDialog>
  {:else if !selected}<p class="panel">Sync your mods to prepare a release.</p>
  {:else if busy}<p class="dim" role="status">Loading release drafts...</p>{/if}
</section>

<style>
  .review-file {
    margin-block: 12px;
    display: grid;
    gap: 5px;
    padding: var(--pad-card);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    background: var(--bg-card);
  }
  .review-file .mono {
    font-size: var(--font-size-xs);
  }
  .release {
    gap: clamp(14px, 1.3vw, 22px);
  }
  .page-heading {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr) max-content;
  }
  .page-heading .select {
    justify-self: end;
    width: min(440px, 100%);
  }
  .draft-actions {
    margin-left: auto;
    align-self: center;
    padding-bottom: 4px;
  }
  .count {
    margin-left: 4px;
    border-radius: 5px;
    background: var(--bg-hover);
    padding: 1px 6px;
    font-size: var(--font-size-xs);
  }
  .composer,
  .catalog {
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(282px, 32%, 376px);
    align-items: start;
    gap: clamp(14px, 1.3vw, 22px);
  }
  .catalog {
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
  }
  .catalog h2,
  .release section > h2 {
    margin-bottom: 12px;
  }
  .content {
    gap: clamp(14px, 1.3vw, 22px);
  }
  .content .panel {
    padding: clamp(14px, 1.22vw, 20px);
    gap: var(--gap);
  }
  .drop-area {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: clamp(165px, 22vh, 220px);
    padding: 16px;
    text-align: center;
    gap: 4px;
    border-radius: var(--r-md);
    border: 1px dashed var(--border-strong);
    color: var(--accent);
    background: var(--bg-elevated);
  }
  .drop-area strong {
    color: var(--text);
    margin-top: 6px;
    font-size: var(--font-size-h2);
    font-weight: 600;
  }
  .drop-area button {
    margin-top: 10px;
    height: calc(var(--ctrl-h) + 4px);
    font-size: var(--font-size);
    padding-inline: 18px;
  }
  .dragging .drop-area,
  .files.dragging {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .archive {
    border-top: 1px solid var(--border);
  }
  .archive > summary {
    padding-top: 12px;
  }
  .file-info::first-letter {
    text-transform: uppercase;
  }
  .file-info {
    display: block;
    font-size: var(--font-size-sm);
    font-weight: 400;
    margin: 4px 0 0 17px;
  }
  .file-info:not(.verified) {
    color: var(--text-muted);
  }
  .archive-body {
    container: archive / inline-size;
    padding-top: 8px;
  }
  .file-fields {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    gap: 10px;
  }
  .file-fields label {
    min-width: 0;
  }
  .file-options {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(155px, 1fr));
    gap: 8px;
  }
  .notes > textarea {
    font-size: var(--font-size);
    min-height: clamp(116px, 17vh, 200px);
  }
  .notes .btn,
  .notes :global(.ai-trigger) {
    font-size: var(--font-size-sm);
    border-color: var(--border-strong);
  }
  .subtle {
    background: transparent;
    color: var(--text-muted);
    box-shadow: none;
    border-color: transparent;
  }
  .subtle:hover {
    color: var(--danger);
  }
  .details label {
    gap: 7px;
  }
  .details .input {
    height: calc(var(--ctrl-h) + 4px);
    font-size: var(--font-size);
  }
  .state {
    padding: 3px 9px;
    border-radius: var(--r-sm);
    background: var(--accent-soft);
    font-weight: 600;
    font-size: var(--font-size-sm);
  }
  .state:not(.verified) {
    color: var(--accent);
  }
  .extras {
    border-block: 1px solid var(--border);
    margin-block: 4px;
  }
  .extras details + details {
    border-top: 1px solid var(--border);
  }
  .extras summary {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-block: 15px;
    list-style: none;
  }
  .extras summary:hover {
    color: var(--accent);
  }
  .extras summary::after {
    content: '';
    width: 6px;
    height: 6px;
    border: solid var(--text-muted);
    border-width: 0 1.5px 1.5px 0;
    transform: rotate(-45deg);
    margin-right: 4px;
    flex-shrink: 0;
  }
  .extras details[open] summary::after {
    transform: rotate(45deg);
  }
  .extras summary .dim {
    font-weight: 400;
    margin-left: auto;
    flex-shrink: 0;
    max-width: 46%;
    overflow-wrap: normal;
  }
  .extra-label {
    display: inline-flex;
    gap: 8px;
    align-items: center;
  }
  .extras fieldset {
    margin-bottom: 14px;
  }
  .scrollbox label.toggle {
    display: flex;
  }
  .review {
    height: calc(var(--ctrl-h) + 6px);
    font-size: var(--font-size);
    gap: 10px;
  }
  .review:disabled {
    background: var(--bg-hover);
    color: var(--text-muted);
    border-color: var(--border);
    opacity: 1;
    box-shadow: none;
  }
  .review-note {
    text-align: center;
  }
  @container archive (max-width: 540px) {
    .file-fields {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .file-fields label:first-child {
      grid-column: 1 / -1;
    }
  }
  @container workspace (width > max(680px, 36rem)) {
    aside.content:not(:has(details[open], :global(.ai-request))) {
      position: sticky;
      top: 0;
    }
  }
  @media (max-height: 700px) {
    .content .panel {
      gap: 10px;
      padding: 12px 14px;
    }
    .drop-area {
      min-height: 144px;
      padding: 10px;
    }
    .notes > textarea {
      height: 110px;
      min-height: 96px;
    }
  }
  @container workspace (max-width: max(680px, 36rem)) {
    .composer,
    .catalog {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @container workspace (min-width: 1440px) {
    .composer {
      grid-template-columns: minmax(0, 1fr) clamp(340px, 22%, 480px);
    }
    .materials {
      --archive-height: clamp(258px, 30vh, 400px);
      display: grid;
      grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
      align-items: start;
    }
    .drop-area {
      min-height: var(--archive-height);
    }
    .notes > textarea {
      min-height: calc(var(--archive-height) - var(--gap) - var(--ctrl-h) + 4px);
    }
  }
</style>
