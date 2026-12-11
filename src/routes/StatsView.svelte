<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import Performance from '../lib/components/Performance.svelte';
  import { dailyGains, type Marker } from '../lib/performance';
  import LineChart from '../lib/components/LineChart.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type {
    DonationPointsEntry,
    ModEndorserItem,
    MonthlyAnalyticsData,
    MonthlyModBreakdown,
    StatSnapshot,
  } from '../lib/types/ipc';

  const views = [
    { id: 'monthly', label: 'Monthly history' },
    { id: 'daily', label: 'Daily snapshots' },
    { id: 'compare', label: 'Compare mods' },
    { id: 'releases', label: 'Releases' },
  ] as const;
  const dailyMetrics = {
    downloads: 'Downloads',
    gains: 'Daily download gains',
    unique_downloads: 'Unique downloads',
    endorsements: 'Endorsements',
    comment_count: 'Comments',
  };
  const requestedMod = appStore.mods.find((m) => m.id === appStore.statsTarget);
  let view = $state<(typeof views)[number]['id']>(requestedMod ? 'daily' : 'monthly');
  let markers = $state<Marker[]>([]);
  let performanceView: Performance;
  let selectedModId = $state<string>(
    requestedMod?.id ?? appStore.activeMods.find((m) => m.id === appStore.selectedModId)?.id ?? 'all',
  );
  let selectableMods = $derived(appStore.modsForPicker(selectedModId));
  let userPickedSource = $state(false);
  let rangeDays = $state<number | null>(30);
  let dailyMetric = $state<keyof typeof dailyMetrics>('downloads');
  let monthlyMetric = $state<'totalDownloads' | 'uniqueDownloads'>('totalDownloads');

  let snapshots = $state<StatSnapshot[]>([]);
  let monthly = $state<MonthlyAnalyticsData | null>(null);
  let selectedMonth = $state<{ year: number; month: number } | null>(null);
  let breakdown = $state<MonthlyModBreakdown | null>(null);
  let dpEntries = $state<DonationPointsEntry[]>([]);
  let endorsers = $state<ModEndorserItem[]>([]);
  let endorsersCursor = $state<string | null>(null);
  let endorsersHasMore = $state(false);
  let loadingMonthly = $state(false);
  let loadingBreakdown = $state(false);
  let loadingEndorsers = $state(false);
  let recording = $state(false);
  let snapshotRequest = 0;
  let endorserRequest = 0;

  function monthLabel(year: number, month: number) {
    return `${year}-${String(month).padStart(2, '0')}`;
  }

  let monthsDesc = $derived.by(() => {
    if (!monthly) return [];
    return [...monthly.months].sort((a, b) => b.year - a.year || b.month - a.month);
  });

  let sortedBreakdownNodes = $derived.by(() => {
    if (!breakdown) return [];
    return [...breakdown.nodes].sort(
      (a, b) => b.totalDownloads - a.totalDownloads || b.uniqueDownloads - a.uniqueDownloads,
    );
  });

  let monthlyPoints = $derived(
    [...monthsDesc].reverse().map((m) => ({
      label: monthLabel(m.year, m.month),
      value: m[monthlyMetric],
    })),
  );
  let dailyPoints = $derived.by(() => {
    const metric = dailyMetric;
    if (metric === 'gains') return dailyGains(snapshots);
    return snapshots.map((s) => ({ label: s.snapshot_date, value: s[metric] }));
  });

  async function loadSnapshots() {
    const request = ++snapshotRequest;
    try {
      const result = await api.getModStatHistory(selectedModId === 'all' ? null : selectedModId, rangeDays);
      if (request !== snapshotRequest) return;
      snapshots = result;
    } catch (e) {
      if (request === snapshotRequest) {
        snapshots = [];
        appStore.setError(e);
      }
    }
  }

  async function loadMonthlyAndDp() {
    loadingMonthly = true;
    try {
      const data = await api.getMonthlyAnalytics(1, 24);
      monthly = data;
      const month =
        monthsDesc.find((m) => m.year === selectedMonth?.year && m.month === selectedMonth.month) ??
        monthsDesc[0];
      if (month) void selectMonth(month.year, month.month);
      else {
        selectedMonth = null;
        breakdown = null;
        loadingBreakdown = false;
      }
      dpEntries = data.dpOptedIn ? await api.getDonationPoints() : [];
      await appStore.refreshRateLimits();
    } catch (e) {
      appStore.setError(e);
    } finally {
      loadingMonthly = false;
    }
  }

  async function selectMonth(year: number, month: number) {
    selectedMonth = { year, month };
    const selection = selectedMonth;
    loadingBreakdown = true;
    breakdown = null;
    try {
      const result = await api.getMonthlyModBreakdown(year, month);
      if (selection === selectedMonth) breakdown = result;
    } catch (e) {
      if (selection === selectedMonth) appStore.setError(e);
    } finally {
      if (selection === selectedMonth) loadingBreakdown = false;
    }
  }

  async function loadEndorsers(reset = true) {
    const request = ++endorserRequest;
    loadingEndorsers = true;
    if (reset) {
      endorsers = [];
      endorsersCursor = null;
      endorsersHasMore = false;
    }
    try {
      const page = await api.getModEndorsers(selectedModId, 50, reset ? null : endorsersCursor);
      if (request !== endorserRequest) return;
      endorsers = reset ? page.items : [...endorsers, ...page.items];
      endorsersCursor = page.endCursor;
      endorsersHasMore = page.hasNextPage;
    } catch (e) {
      if (request === endorserRequest) appStore.setError(e);
    } finally {
      if (request === endorserRequest) loadingEndorsers = false;
    }
  }

  async function handleExportCsv() {
    try {
      const target = selectedModId === 'all' ? null : selectedModId;
      const outPath = await save({
        defaultPath: `moddeck-stats-${selectedModId}.csv`,
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      });
      if (!outPath) return;
      await api.exportStatsCsv(target, outPath);
      appStore.pushToast('success', 'Exported stats history to CSV.');
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function handleSnapshotNow() {
    recording = true;
    try {
      await api.recordDailySnapshot();
      await Promise.all([loadSnapshots(), performanceView?.refresh()]);
      appStore.pushToast('success', 'Recorded daily snapshot.');
    } catch (e) {
      appStore.setError(e);
    } finally {
      recording = false;
    }
  }

  let endorsersFor = $state('');
  $effect(() => {
    if (view === 'daily' && selectedModId !== 'all' && selectedModId !== endorsersFor) {
      endorsersFor = selectedModId;
      void loadEndorsers();
    }
  });

  onMount(() => {
    appStore.statsTarget = null;
    const history = loadSnapshots();
    if (!requestedMod) {
      void Promise.all([history, loadMonthlyAndDp()]).then(() => {
        if (!userPickedSource && !monthsDesc.length && snapshots.length >= 2) view = 'daily';
      });
    }
  });
</script>

<section
  class="work-page analytics"
  class:monthly-layout={view === 'monthly' && monthsDesc.length > 0}
  class:daily-layout={view === 'daily'}
>
  <header class="page-heading">
    <h1>Stats &amp; Analytics</h1>
    {#if view === 'monthly'}
      <button class="btn" onclick={loadMonthlyAndDp} disabled={loadingMonthly}>
        {loadingMonthly ? 'Refreshing...' : 'Refresh Nexus data'}
      </button>
    {:else}
      <label class="mod-filter">
        Mod
        <select
          class="select"
          title={selectableMods.find((m) => m.id === selectedModId)?.name}
          value={selectedModId}
          onchange={(event) => {
            selectedModId = event.currentTarget.value;
            void loadSnapshots();
          }}
        >
          <option value="all">All mods</option>
          {#each selectableMods as m}
            <option value={m.id}>{m.name} ({m.game_domain})</option>
          {/each}
        </select>
      </label>
    {/if}
  </header>

  <nav class="section-tabs" aria-label="Analytics views">
    {#each views as item}
      <button
        aria-pressed={view === item.id}
        onclick={() => {
          userPickedSource = true;
          view = item.id;
          if (view === 'monthly' && !monthly && !loadingMonthly) void loadMonthlyAndDp();
        }}>{item.label}</button
      >
    {/each}
  </nav>

  {#if view === 'monthly'}
    {#if monthly}
      <dl class="panel kpi-row tnum">
        <div>
          <dt>Unique downloads</dt>
          <dd>{monthly.uniqueModDownloads.toLocaleString()}</dd>
        </div>
        <div>
          <dt>Kudos</dt>
          <dd>{monthly.kudos.toLocaleString()}</dd>
        </div>
        <div>
          <dt>Posts</dt>
          <dd>{monthly.posts.toLocaleString()}</dd>
        </div>
        <div>
          <dt>Donation Points</dt>
          <dd>{monthly.dpOptedIn ? 'Opted in' : 'Opted out'}</dd>
        </div>
      </dl>
      <LineChart
        title="Monthly trend"
        points={monthlyPoints}
        note="All mods on your Nexus account"
        valueLabel={monthlyMetric === 'totalDownloads' ? 'downloads' : 'unique downloads'}
      >
        <select class="select" aria-label="Monthly chart metric" bind:value={monthlyMetric}>
          <option value="totalDownloads">Total downloads</option>
          <option value="uniqueDownloads">Unique downloads</option>
        </select>
      </LineChart>

      {#if monthsDesc.length}
        <div class="monthly-tables">
          <section class="panel stack">
            <h2>Downloads by month</h2>
            <div class="table-wrap">
              <table class="data-table tnum">
                <thead>
                  <tr><th>Month</th><th class="num">Downloads</th><th class="num">Unique</th></tr>
                </thead>
                <tbody>
                  {#each monthsDesc as row}
                    {@const active = selectedMonth?.year === row.year && selectedMonth.month === row.month}
                    <tr class="month" class:active>
                      <td
                        ><button aria-pressed={active} onclick={() => selectMonth(row.year, row.month)}
                          >{monthLabel(row.year, row.month)}</button
                        ></td
                      >
                      <td class="num">{row.totalDownloads.toLocaleString()}</td>
                      <td class="num">{row.uniqueDownloads.toLocaleString()}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </section>

          <section class="panel stack" aria-busy={loadingBreakdown}>
            <h2>
              Downloads by mod
              {#if selectedMonth}
                <span class="dim"> · {monthLabel(selectedMonth.year, selectedMonth.month)}</span>
              {/if}
            </h2>
            {#if loadingBreakdown}
              <p class="dim">Loading mods...</p>
            {:else if sortedBreakdownNodes.length}
              <div class="table-wrap">
                <table class="data-table tnum">
                  <thead>
                    <tr><th>Mod</th><th class="num">Downloads</th><th class="num">Unique</th></tr>
                  </thead>
                  <tbody>
                    {#each sortedBreakdownNodes as node}
                      <tr>
                        <td>{node.modName}</td>
                        <td class="num">{node.totalDownloads.toLocaleString()}</td>
                        <td class="num">{node.uniqueDownloads.toLocaleString()}</td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {:else}
              <p class="dim">No mod data for this month. Select another month to see its downloads.</p>
            {/if}
          </section>
        </div>
      {/if}

      <details class="panel">
        <summary>Donation Points history</summary>
        {#if !monthly.dpOptedIn}
          <p class="dim">Your Nexus account is not opted into Donation Points.</p>
        {:else if dpEntries.length === 0}
          <p class="dim">
            {loadingMonthly ? 'Loading Donation Points...' : 'No Donation Points entries available.'}
          </p>
        {:else}
          <div class="table-wrap">
            <table class="data-table tnum">
              <thead>
                <tr><th>Month</th><th>Type</th><th class="num">Value</th><th class="num">Mod value</th></tr>
              </thead>
              <tbody>
                {#each dpEntries as entry}
                  <tr>
                    <td>{monthLabel(entry.year, entry.month)}</td>
                    <td>{entry.reportType}</td>
                    <td class="num">{entry.value ?? '-'}</td>
                    <td class="num">{entry.modValue ?? '-'}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </details>
    {:else}
      <p class="dim">
        {loadingMonthly ? 'Loading Nexus history...' : 'Nexus history is unavailable. Try refreshing.'}
      </p>
    {/if}
  {:else if view === 'daily'}
    <div class="flow controls">
      <div class="flow">
        <select class="select" aria-label="Daily chart metric" bind:value={dailyMetric}>
          {#each Object.entries(dailyMetrics) as [key, label]}
            <option value={key}>{label}</option>
          {/each}
        </select>
        <select
          class="select"
          aria-label="Snapshot range"
          value={rangeDays ?? 'all'}
          onchange={(event) => {
            rangeDays = event.currentTarget.value === 'all' ? null : Number(event.currentTarget.value);
            void loadSnapshots();
          }}
        >
          {#each [7, 30, 90] as days}
            <option value={days}>Last {days} days</option>
          {/each}
          <option value="all">All time</option>
        </select>
      </div>
      <div class="flow">
        <button
          class="btn"
          title="Record today's snapshot for all mods"
          disabled={recording}
          onclick={handleSnapshotNow}
        >
          {recording ? 'Recording...' : 'Record snapshot'}
        </button>
        <button class="btn" title="Export all snapshots for this selection" onclick={handleExportCsv}
          >Export CSV</button
        >
      </div>
    </div>

    <LineChart
      title={dailyMetrics[dailyMetric]}
      markers={markers.filter((m) => selectedModId === 'all' || m.mod === selectedModId)}
      points={dailyPoints}
      note={dailyMetric === 'gains'
        ? 'Daily gains require snapshots on consecutive UTC days.'
        : snapshots.length === 1
          ? 'One snapshot so far. Sync on another day to see the trend.'
          : `${snapshots.length} daily snapshots`}
      valueLabel={dailyMetric === 'gains' ? 'downloads' : dailyMetrics[dailyMetric].toLowerCase()}
    />

    <section class="panel stack">
      <div class="flow controls">
        <h2>Recent endorsers</h2>
        {#if selectedModId !== 'all'}
          <button class="btn" disabled={loadingEndorsers} onclick={() => loadEndorsers()}>Reload</button>
        {/if}
      </div>
      {#if selectedModId === 'all'}
        <p class="dim">Choose a mod to see who endorsed it.</p>
      {:else if !endorsers.length}
        <p class="dim">{loadingEndorsers ? 'Loading endorsers...' : 'No endorsers found for this mod.'}</p>
      {:else}
        <div class="table-wrap endorsers">
          <table class="data-table tnum">
            <thead>
              <tr><th>Member</th><th class="num">Endorsed</th></tr>
            </thead>
            <tbody>
              {#each endorsers as item}
                <tr>
                  <td>{item.name} <span class="dim">#{item.memberId}</span></td>
                  <td class="num">{new Date(item.endorsedAt).toLocaleString()}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if endorsersHasMore}
          <button class="btn more" disabled={loadingEndorsers} onclick={() => loadEndorsers(false)}>
            {loadingEndorsers ? 'Loading...' : 'Load more endorsers'}
          </button>
        {/if}
      {/if}
    </section>
  {/if}

  <Performance bind:this={performanceView} {view} selected={selectedModId} bind:markers />
</section>

<style>
  .analytics {
    container-type: inline-size;
  }
  .mod-filter {
    display: flex;
    gap: 12px;
    align-items: center;
    width: min(100%, 440px);
    min-width: 0;
    color: var(--text-muted);
  }
  .mod-filter select {
    flex: 1;
    min-width: 0;
    color: var(--text);
  }
  .controls {
    justify-content: space-between;
  }
  .kpi-row {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
    margin: 0;
  }
  .kpi-row dt {
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }
  .kpi-row dd {
    margin: 2px 0 0;
    font-size: var(--font-size-h1);
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .monthly-tables {
    display: grid;
    grid-template-columns: minmax(300px, 2fr) minmax(0, 3fr);
    gap: 12px;
    align-items: start;
  }
  .table-wrap {
    max-height: clamp(200px, 32vh, 360px);
    overflow: auto;
  }
  .endorsers {
    max-height: 42vh;
  }
  .data-table th {
    position: sticky;
    top: 0;
    z-index: 1;
    font-size: var(--font-size-sm);
    text-transform: none;
    letter-spacing: normal;
  }
  .data-table td {
    overflow-wrap: anywhere;
    padding-block: 7px;
  }
  .data-table .num {
    text-align: right;
    white-space: nowrap;
  }
  .month {
    position: relative;
  }
  .month button {
    background: none;
    border: 0;
    padding: 0;
    color: var(--accent);
    cursor: pointer;
    white-space: nowrap;
  }
  .month button::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .month.active,
  .month.active:hover {
    background: var(--accent-soft);
    box-shadow: inset 3px 0 var(--accent);
  }
  .more {
    align-self: center;
  }
  @container workspace (min-width: max(1440px, 90rem)) {
    .monthly-layout,
    .daily-layout {
      display: grid;
      align-items: start;
    }
    .analytics > :is(header, nav, .controls) {
      grid-column: 1 / -1;
    }
    .monthly-layout {
      grid-template-columns: minmax(0, 1.1fr) minmax(690px, 1fr);
      grid-template-rows: auto auto max-content max-content 1fr;
    }
    .monthly-tables {
      grid-column: 2;
      grid-row: 3 / span 3;
    }
    .monthly-tables .table-wrap {
      max-height: 60vh;
    }
    .daily-layout {
      grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    }
    .mod-filter {
      width: min(38%, 700px);
    }
  }
  @container (max-width: max(675px, 43rem)) {
    .monthly-tables {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @container (max-width: max(500px, 36rem)) {
    .kpi-row {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
