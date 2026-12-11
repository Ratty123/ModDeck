<script lang="ts">
  import { onMount } from 'svelte';
  import { appStore } from '../stores/app.svelte';
  import { api } from '../api/commands';
  import { aroundRelease, period, shift, utcDate, type Marker } from '../performance';
  import type { StatSnapshot } from '../types/ipc';
  import LineChart from './LineChart.svelte';
  interface Props {
    selected: string;
    view: 'monthly' | 'daily' | 'compare' | 'releases';
    markers: Marker[];
  }

  let { selected, view, markers = $bindable() }: Props = $props();
  let end = $state(utcDate(new Date())),
    start = $state(shift(utcDate(new Date()), -6));
  let windowDays = $state(7),
    second = $state(''),
    sort = $state<'growth' | 'downloads' | 'change' | 'decline'>('growth'),
    loading = $state(false),
    importing = $state(false);
  let byMod = $state<Record<string, StatSnapshot[]>>({}),
    byReport = $state<Record<string, string[]>>({}),
    coverage = $state('');
  let primary = $derived(selected === 'all' ? '' : selected);
  let alternatives = $derived(appStore.activeMods.filter((m) => m.id !== primary));
  let visible = $derived(appStore.activeMods.filter((m) => !primary || m.id === primary || m.id === second));
  let comparisons = $derived(
    visible
      .map((m) => ({ m, data: period(byMod[m.id] ?? [], byReport[m.id] ?? [], start, end, !!coverage) }))
      .sort((a, b) => {
        const x = sort === 'decline' ? a.data?.change : a.data?.[sort],
          y = sort === 'decline' ? b.data?.change : b.data?.[sort];
        if (x == null) return y == null ? 0 : 1;
        if (y == null) return -1;
        return sort === 'decline' ? x - y : y - x;
      }),
  );
  let chosen = $derived(markers.filter((m) => !primary || m.mod === primary || m.mod === second));
  let grouped = $derived([...chosen].sort((a, b) => b.date.localeCompare(a.date)));
  let nexusMarkers: Marker[] = [];

  function uniqueReleases(items: Marker[]) {
    return [...new Map(items.map((m) => [m.mod + '|' + m.version + '|' + m.date, m])).values()];
  }

  function fmt(n: number | null | undefined, suffix = '') {
    return n == null ? 'N/A' : n.toLocaleString(undefined, { maximumFractionDigits: 2 }) + suffix;
  }
  function lines(id: string) {
    return (byMod[id] ?? [])
      .filter((s) => s.snapshot_date >= start && s.snapshot_date <= end)
      .map((s) => ({ label: s.snapshot_date, value: s.downloads }));
  }
  export async function refresh() {
    loading = true;
    try {
      const stats: Record<string, StatSnapshot[]> = {};
      for (const m of appStore.activeMods) stats[m.id] = await api.getModStatHistory(m.id, null);
      byMod = stats;
      const dates: Record<string, string[]> = {};
      for (const [mod, ts] of await api.reportDates())
        if (ts && Number.isFinite(Date.parse(ts))) (dates[mod] ??= []).push(utcDate(new Date(ts)));
      byReport = dates;
      coverage = (await api.records<string>('sync')).bugs ?? '';
      const uploads = await api.listUploadHistory(100000);
      const local = uploads
        .filter((u) => ['published', 'changelog pending'].includes(u.status))
        .map((u) => ({
          mod: u.mod_id,
          name: u.mod_name,
          date: u.created_at.slice(0, 10),
          version: u.version,
        }));
      markers = uniqueReleases([...local, ...nexusMarkers]);
    } catch (e) {
      appStore.setError(e);
    } finally {
      loading = false;
    }
  }
  async function remote() {
    const m = appStore.mods.find((m) => m.id === primary);
    if (!m) return;
    importing = true;
    try {
      const extra: Marker[] = [];
      for (const f of await api.listModFiles(m.id)) {
        for (const v of await api.fileVersions(f.id)) {
          if (v.uploaded_at && Number.isFinite(Date.parse(v.uploaded_at)))
            extra.push({
              mod: m.id,
              name: m.name,
              date: utcDate(new Date(v.uploaded_at)),
              version: v.version,
            });
        }
      }
      nexusMarkers = uniqueReleases([...nexusMarkers, ...extra]);
      markers = uniqueReleases([...markers, ...extra]);
    } catch (e) {
      appStore.setError(e);
    } finally {
      importing = false;
    }
  }
  onMount(() => {
    void refresh();
  });
</script>

{#snippet comparisonPicker()}
  {#if primary && alternatives.length}
    <label class="compare-picker"
      >Compare with
      <select class="select" title={alternatives.find((m) => m.id === second)?.name} bind:value={second}>
        <option value="">None</option>
        {#each alternatives as m}
          <option value={m.id}>{m.name} ({m.game_domain})</option>
        {/each}
      </select>
    </label>
  {/if}
{/snippet}

{#snippet growth(value: number | null | undefined)}
  <span class:positive={value != null && value > 0} class:negative={value != null && value < 0}>
    {value != null && value > 0 ? '+' : ''}{fmt(value, '%')}
  </span>
{/snippet}

{#if view === 'compare'}
  <div class="flow filters">
    <label>From<input class="input" type="date" bind:value={start} /></label>
    <label>Through<input class="input" type="date" bind:value={end} /></label>
    {#if primary}
      {@render comparisonPicker()}
    {:else}
      <label
        >Rank by
        <select class="select" bind:value={sort}>
          <option value="growth">Fastest growth (%)</option>
          <option value="change">Largest download gain</option>
          <option value="decline">Largest decline</option>
          <option value="downloads">Most downloaded</option>
        </select>
      </label>
    {/if}
    <button class="btn" disabled={loading} onclick={refresh}
      >{loading ? 'Refreshing...' : 'Refresh data'}</button
    >
  </div>

  <section class="panel stack">
    <h2>Period comparison</h2>
    {#if !start || !end || start > end}
      <p class="caution">Choose an end date on or after the start date.</p>
    {:else if !comparisons.length}
      <p class="dim">No active mods to compare.</p>
    {:else if !comparisons.some(({ data }) => data)}
      <p class="dim">
        {loading
          ? 'Loading snapshots...'
          : `This period needs snapshots from ${shift(start, -1)} and ${end}. Choose a shorter period or record more snapshots.`}
      </p>
    {:else}
      <p class="dim">
        Growth compares downloads with the preceding period of equal length. Both dates are included, in UTC.
      </p>
      <div class="table-wrap">
        <table class="data-table tnum">
          <thead>
            <tr>
              <th>Mod</th>
              <th>Downloads</th>
              <th>Growth</th>
              <th>Endorsements</th>
              <th>New reports</th>
            </tr>
          </thead>
          <tbody>
            {#each comparisons as { m, data }}
              <tr>
                <td>{m.name}</td>
                {#if data}
                  <td>{fmt(data.downloads)}<span class="detail">Prior {fmt(data.previous)}</span></td>
                  <td>{@render growth(data.growth)}</td>
                  <td>
                    {fmt(data.endorsements)}
                    {#if data.endorsementRate != null}
                      <span class="detail">{fmt(data.endorsementRate, '%')} of downloads</span>
                    {/if}
                  </td>
                  <td>
                    {fmt(data.bugs)}
                    {#if data.bugRate != null}
                      <span class="detail">{fmt(data.bugRate)} per 1k downloads</span>
                    {/if}
                  </td>
                {:else}
                  <td colspan="4" class="missing"
                    >{loading ? 'Loading...' : 'Insufficient snapshots for this period'}</td
                  >
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if !primary && alternatives.length > 1}
        <p class="dim">Select a mod to compare its download chart with another mod.</p>
      {/if}
    {/if}
  </section>

  {#if primary && second && primary !== second && start && end && start <= end}
    <div class="charts">
      {#each visible as m}
        <LineChart
          title={m.name}
          valueLabel="total downloads"
          points={lines(m.id)}
          markers={markers.filter((a) => a.mod === m.id)}
        />
      {/each}
    </div>
  {/if}
{:else if view === 'releases'}
  <div class="flow filters">
    <label
      >Release window
      <select class="select" bind:value={windowDays}>
        {#each [3, 7, 14, 30] as days}
          <option value={days}>{days} days before and after</option>
        {/each}
      </select>
    </label>
    {@render comparisonPicker()}
    {#if primary}
      <button class="btn" disabled={loading || importing} onclick={remote}>
        {importing ? 'Loading versions...' : 'Include earlier Nexus versions'}
      </button>
    {/if}
  </div>

  <section class="panel stack">
    <h2>Release performance</h2>
    {#if grouped.length}
      <p class="dim">
        Each pair shows totals before and after a release across the whole mod. The second period starts on
        release day. Uploads of the same version on the same UTC day count once.
      </p>
      <div class="table-wrap">
        <table class="data-table tnum">
          <thead>
            <tr
              ><th>Release</th><th>Downloads</th><th>Endorsements</th><th>New reports</th><th>Comments</th
              ></tr
            >
          </thead>
          <tbody>
            {#each grouped as m}
              {@const perf = aroundRelease(
                byMod[m.mod] ?? [],
                byReport[m.mod] ?? [],
                m.date,
                windowDays,
                !!coverage,
              )}
              <tr>
                <td>{m.name}<span class="detail">v{m.version} · {m.date}</span></td>
                {#if !perf.before && !perf.after}
                  <td colspan="4" class="missing">Insufficient snapshots for this window</td>
                {:else}
                  <td>
                    {fmt(perf.before?.downloads)} → {fmt(perf.after?.downloads)}
                    <span class="detail">Change {@render growth(perf.after?.growth)}</span>
                  </td>
                  <td>{fmt(perf.before?.endorsements)} → {fmt(perf.after?.endorsements)}</td>
                  <td
                    >{#if coverage}{fmt(perf.before?.bugs)} → {fmt(perf.after?.bugs)}{:else}N/A{/if}</td
                  >
                  <td>{fmt(perf.before?.comments)} → {fmt(perf.after?.comments)}</td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="dim">
        {loading || importing
          ? 'Loading releases...'
          : primary
            ? 'No releases found. Include earlier Nexus versions to check for older uploads.'
            : 'No releases in local history. Select a mod to load earlier Nexus versions.'}
      </p>
    {/if}
  </section>
{/if}

{#if (view === 'compare' && comparisons.some(({ data }) => data)) || (view === 'releases' && grouped.length)}
  <p class="dim">
    Today’s figures are partial. Missing snapshots or a zero denominator show N/A.
    {coverage
      ? 'Reports indexed through ' + new Date(coverage).toLocaleString() + '.'
      : 'Sync your full bug inbox for report counts.'}
  </p>
{/if}

<style>
  .filters {
    align-items: flex-end;
    gap: 12px;
  }
  .filters label {
    display: grid;
    gap: 4px;
    min-width: 0;
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }
  .filters input,
  .filters select {
    min-width: 0;
    color: var(--text);
  }
  .filters .compare-picker {
    flex: 1 1 200px;
    max-width: clamp(420px, 38cqi, 700px);
  }
  .filters .btn {
    margin-left: auto;
  }
  .charts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(380px, 100%), 1fr));
    gap: 12px;
  }
  .table-wrap {
    max-height: 55vh;
    overflow: auto;
  }
  .data-table th {
    position: sticky;
    top: 0;
    z-index: 1;
    font-size: var(--font-size-sm);
    text-transform: none;
    letter-spacing: normal;
  }
  .data-table td,
  .data-table th {
    text-align: right;
    padding-block: 9px;
    white-space: nowrap;
  }
  .data-table :is(td, th):first-child {
    min-width: 135px;
    width: 35%;
    white-space: normal;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .data-table td.missing {
    white-space: normal;
    color: var(--text-muted);
  }
  .detail {
    display: block;
    margin-top: 2px;
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }
  .positive {
    color: var(--success);
  }
  .negative {
    color: var(--danger);
  }
</style>
