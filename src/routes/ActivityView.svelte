<script lang="ts">
  import { onMount } from 'svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { record } from '../lib/stores/workspace.svelte';
  import { api } from '../lib/api/commands';
  import type { Activity } from '../lib/types/ipc';
  import AiDraft from '../lib/components/AiDraft.svelte';
  const labels: Record<string, string> = {
    comment: 'Comments',
    bug: 'New reports',
    reply: 'Bug replies',
    quarantine: 'Quarantined files',
    media: 'Pending media',
    file: 'Files & status',
    milestone: 'Downloads',
    reminder: 'Reminders',
  };
  interface Preferences {
    frequency: string;
    quietStart: string;
    quietEnd: string;
    muted: Record<string, string[]>;
    milestones: Record<string, number>;
  }
  let prefs = $state<Preferences>({
    frequency: 'instant',
    quietStart: '',
    quietEnd: '',
    muted: {},
    milestones: {},
  });
  let showRules = $state(false);
  let mod = $state(''),
    kind = $state(''),
    mode = $state('active'),
    configMod = $state(appStore.activeMods[0]?.id ?? ''),
    ready = $state(false);
  let events = $derived(
    appStore.activity.filter(
      (e) =>
        (!mod || mod === e.mod_id) &&
        (!kind || kind === e.kind) &&
        (mode === 'dismissed'
          ? e.dismissed
          : !e.dismissed &&
            (mode === 'snoozed'
              ? e.snoozed_until > appStore.clock
              : e.snoozed_until <= appStore.clock && (mode !== 'unread' || !e.seen))),
    ),
  );
  let week = $derived(
    appStore.activity.filter(
      (e) => Date.parse(e.created_at) >= appStore.clock - 7 * 86400000 && e.kind !== 'reminder',
    ),
  );
  function name(id: string) {
    return appStore.mods.find((m) => m.id === id)?.name ?? id;
  }
  async function act(ids: number[], action: string, until = 0) {
    try {
      await api.updateActivity(ids, action, until);
      await appStore.refreshActivity();
    } catch (e) {
      appStore.setError(e);
    }
  }
  async function follow(e: Activity) {
    const m = appStore.mods.find((m) => m.id === e.mod_id);
    if (!m) return;
    try {
      if (e.kind === 'comment')
        appStore.mods = await api.openPostsPanel(m.id, m.game_domain, m.game_scoped_id, m.name);
      else if (e.bug_id) appStore.openBugsForMod(m.id, e.bug_id);
      else if (e.kind === 'milestone') appStore.openStatsForMod(m.id);
      else if (e.kind === 'reminder') {
        appStore.selectedModId = m.id;
        appStore.route = 'projects';
      } else await api.openModPage(m.game_domain, m.game_scoped_id);
      await act([e.id], 'read');
    } catch (err) {
      appStore.setError(err);
    }
  }
  function toggle(k: string) {
    const muted = prefs.muted[configMod] ?? [];
    prefs.muted[configMod] = muted.includes(k) ? muted.filter((x) => x !== k) : [...muted, k];
  }
  async function save() {
    await record('alerts', 'settings', prefs);
    appStore.pushToast('success', 'Notification rules saved.');
  }
  onMount(() => {
    void appStore.refreshActivity();
    void api
      .records<Preferences>('alerts')
      .then((r) => {
        if (r.settings) prefs = r.settings;
        ready = true;
      })
      .catch((e) => appStore.setError(e));
  });
</script>

<section class="work-page" class:configuring={showRules}>
  <header class="page-heading">
    <div class="grow">
      <h1>Activity Center</h1>
      <p class="dim">{appStore.unreadActivities.length} unread · {week.length} portfolio events this week</p>
    </div>
    <button class="btn" aria-expanded={showRules} onclick={() => (showRules = !showRules)}
      >Notification rules</button
    >
    <button class="btn" disabled={appStore.syncing} onclick={() => appStore.syncNow()}>Sync now</button>
  </header>
  {#if showRules}
    <section class="panel stack rules">
      <h2>Notification rules</h2>
      {#if ready}
        <div class="stack">
          <p class="dim">
            Muted activity stays in your feed. Digests run after 09:00 local time while ModDeck is open. Quiet
            hours defer delivery. Desktop alerts are {appStore.settings.desktop_notifications
              ? 'enabled'
              : 'disabled in Settings'}.
          </p>
          <div class="flow">
            <label
              >Delivery<select class="select" bind:value={prefs.frequency}
                ><option value="instant">Immediate</option><option value="daily">Daily summary</option><option
                  value="weekly">Weekly summary</option
                ></select
              ></label
            >
            <label>Quiet from<input type="time" class="input" bind:value={prefs.quietStart} /></label>
            <label>Until<input type="time" class="input" bind:value={prefs.quietEnd} /></label>
          </div>
          {#if configMod}
            <div class="flow">
              <label
                >Mod<select class="select" bind:value={configMod}
                  >{#each appStore.mods as m}<option value={m.id}>{m.name}</option>{/each}</select
                ></label
              >
              <label
                >Download milestone interval (0 disables)<input
                  class="input"
                  type="number"
                  min="0"
                  step="1"
                  value={prefs.milestones[configMod] ?? 1000}
                  onchange={(e) =>
                    (prefs.milestones[configMod] = Math.max(0, Math.floor(+e.currentTarget.value)))}
                /></label
              >
            </div>
            <div class="flow">
              {#each Object.entries(labels) as [k, label]}<label class="toggle"
                  ><input
                    type="checkbox"
                    checked={!prefs.muted[configMod]?.includes(k)}
                    onchange={() => toggle(k)}
                  />{label}</label
                >{/each}
            </div>
          {/if}
          <div><button class="btn btn-primary" onclick={save}>Save rules</button></div>
        </div>
      {/if}
    </section>
  {/if}
  <div class="panel stack feed">
    <div class="flow filters">
      <select class="select" aria-label="Activity state" bind:value={mode}
        >{#each ['active', 'unread', 'snoozed', 'dismissed'] as s}<option value={s}
            >{s[0].toUpperCase() + s.slice(1)}</option
          >{/each}</select
      >
      <select class="select grow" aria-label="Mod" bind:value={mod}
        ><option value="">All mods</option>{#each appStore.mods as m}<option value={m.id}>{m.name}</option
          >{/each}</select
      >
      <select class="select" aria-label="Activity type" bind:value={kind}
        ><option value="">All activity</option>{#each Object.entries(labels) as [k, label]}<option value={k}
            >{label}</option
          >{/each}</select
      >
      <button
        class="btn"
        onclick={() =>
          act(
            events.map((e) => e.id),
            'read',
          )}
        disabled={!events.some((e) => !e.seen)}>Mark shown as read</button
      >
    </div>
    {#each events as e (e.id)}
      <div class="flow work-row">
        <div class="grow stack event">
          <div class="dim">
            {!e.seen ? '● ' : ''}{name(e.mod_id)} · {labels[e.kind]} · {new Date(
              e.created_at,
            ).toLocaleString()}
          </div>
          <span>{e.message}</span>{#if mode === 'snoozed'}<span class="dim"
              >Until {new Date(e.snoozed_until).toLocaleString()}</span
            >{/if}
        </div>
        {#if mode === 'dismissed' || mode === 'snoozed'}<button
            class="btn btn-xs"
            onclick={() => act([e.id], 'unread')}>Restore</button
          >
        {:else}
          <button class="btn btn-xs" onclick={() => follow(e)}>Open</button>
          <button class="btn btn-xs" onclick={() => act([e.id], e.seen ? 'unread' : 'read')}
            >{e.seen ? 'Mark unread' : 'Mark read'}</button
          >
          <select
            class="select"
            aria-label="Snooze"
            onchange={(ev) => {
              void act([e.id], 'snooze', Date.now() + Number(ev.currentTarget.value) * 3600000);
              ev.currentTarget.value = '';
            }}
            ><option value="" disabled selected>Snooze</option><option value="1">1 hour</option><option
              value="24">1 day</option
            ><option value="168">1 week</option></select
          >
          <button class="btn btn-xs" onclick={() => act([e.id], 'dismiss')}>Dismiss</button>{/if}
      </div>
    {:else}<p class="dim">
        No matching activity. Your first sync establishes the baseline for future changes.
      </p>{/each}
  </div>
  <AiDraft
    label="Summarize this week with AI"
    instruction="Write a short weekly mod portfolio report. Cite the supplied dates, identify changes by mod and list follow-ups."
    context={week.map((e) => [e.created_at, name(e.mod_id), e.message].join(' · ')).join('\n')}
  />
</section>

<style>
  .filters .grow {
    max-width: 42rem;
  }
  .filters .btn {
    margin-left: auto;
  }
  .feed {
    container: feed / inline-size;
  }
  @container feed (min-width: 1250px) {
    .event {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr);
      align-items: center;
    }
    .event .dim:last-child {
      grid-column: 2;
    }
  }
  @container workspace (min-width: 1280px) {
    .configuring {
      display: grid;
      grid-template-columns: minmax(0, 1fr) clamp(370px, 29%, 520px);
      align-items: start;
    }
    .configuring header {
      grid-column: 1 / -1;
    }
    .rules {
      grid-column: 2;
      grid-row: 2 / span 2;
    }
    .rules label:not(.toggle) {
      flex: 1 1 155px;
    }
    .rules .toggle {
      flex-basis: 45%;
    }
    .configuring .feed {
      grid-column: 1;
      grid-row: 2;
    }
    .configuring > :global(.ai-trigger) {
      justify-self: start;
    }
  }
  .grow > p {
    margin-top: 4px;
  }
  .event {
    gap: 3px;
  }
  .work-row .btn {
    border-color: transparent;
    color: var(--text-muted);
    box-shadow: none;
    font-size: var(--font-size-sm);
  }
  .work-row .btn:first-of-type {
    color: var(--accent);
    font-weight: 600;
  }
  .work-row .btn:hover {
    color: var(--text);
  }
  .work-row .select {
    height: calc(var(--ctrl-h) - 4px);
  }
</style>
