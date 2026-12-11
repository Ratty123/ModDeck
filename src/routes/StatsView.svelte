<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import { api } from '../lib/api/commands';
  import LineChart from '../lib/components/LineChart.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type {
    DonationPointsEntry,
    ModEndorserItem,
    MonthlyAnalyticsData,
    MonthlyModBreakdown,
    StatSnapshot,
  } from '../lib/types/ipc';

  let selectedModId = $state<string>(
    appStore.selectedModId && appStore.activeMods.some((m) => m.id === appStore.selectedModId)
      ? appStore.selectedModId
      : 'all',
  );
  let chartSource = $state<'monthly' | 'daily'>('monthly');
  let userPickedSource = $state(false);
  let rangeDays = $state<number | null>(30);
  let dailyMetric = $state<'downloads' | 'unique_downloads' | 'endorsements' | 'comment_count'>('downloads');
  let monthlyMetric = $state<'totalDownloads' | 'uniqueDownloads'>('totalDownloads');

  let snapshots = $state<StatSnapshot[]>([]);
  let monthly = $state<MonthlyAnalyticsData | null>(null);
  let selectedMonth = $state<{ year: number; month: number } | null>(null);
  let breakdown = $state<MonthlyModBreakdown | null>(null);
  let dpEntries = $state<DonationPointsEntry[]>([]);
  let endorsers = $state<ModEndorserItem[]>([]);
  let endorsersCursor = $state<string | null>(null);
  let endorsersHasMore = $state(false);
  let loadingGraphQl = $state(false);

  let monthsDesc = $derived.by(() => {
    if (!monthly) return [];
    return [...monthly.months].sort((a, b) => b.year - a.year || b.month - a.month);
  });

  let monthsAsc = $derived.by(() => {
    if (!monthly) return [];
    return [...monthly.months].sort((a, b) => a.year - b.year || a.month - b.month);
  });

  let sortedBreakdownNodes = $derived.by(() => {
    if (!breakdown) return [];
    return [...breakdown.nodes].sort(
      (a, b) => b.totalDownloads - a.totalDownloads || b.uniqueDownloads - a.uniqueDownloads,
    );
  });

  let chartPoints = $derived.by(() => {
    if (chartSource === 'monthly') {
      return monthsAsc.map((m) => ({
        label: `${m.year}-${String(m.month).padStart(2, '0')}`,
        value: m[monthlyMetric],
      }));
    }
    return snapshots.map((s) => ({
      label: s.snapshot_date,
      value: s[dailyMetric],
    }));
  });

  let chartTitle = $derived(
    chartSource === 'monthly'
      ? 'Monthly Downloads Trend (Nexus History)'
      : 'Daily Snapshot Trend (Local SQLite)',
  );

  let chartNote = $derived.by(() => {
    if (chartSource === 'daily' && snapshots.length === 1) {
      return '1 daily snapshot recorded so far. Each day you sync adds a new point.';
    }
    if (chartSource === 'monthly' && selectedModId !== 'all') {
      return 'Monthly history covers all your Nexus mods combined.';
    }
    return '';
  });

  async function loadSnapshots() {
    try {
      const target = selectedModId === 'all' ? null : selectedModId;
      snapshots = await api.getModStatHistory(target, rangeDays);
      if (!userPickedSource && snapshots.length >= 2) {
        chartSource = 'daily';
      }
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function loadMonthlyAndDp() {
    loadingGraphQl = true;
    try {
      const data = await api.getMonthlyAnalytics(1, 24);
      monthly = data;
      dpEntries = data.dpOptedIn ? await api.getDonationPoints() : [];
      const sortedDesc = [...data.months].sort((a, b) => b.year - a.year || b.month - a.month);
      if (sortedDesc.length > 0) {
        await selectMonth(sortedDesc[0].year, sortedDesc[0].month);
      }
      if (!userPickedSource && snapshots.length < 2 && data.months.length >= 2) {
        chartSource = 'monthly';
      }
      await appStore.refreshRateLimits();
    } catch (e) {
      appStore.setError(e);
    } finally {
      loadingGraphQl = false;
    }
  }

  async function selectMonth(year: number, month: number) {
    selectedMonth = { year, month };
    try {
      breakdown = await api.getMonthlyModBreakdown(year, month);
    } catch (e) {
      appStore.setError(e);
    }
  }

  async function loadEndorsers(reset = true) {
    if (selectedModId === 'all') {
      endorsers = [];
      endorsersCursor = null;
      endorsersHasMore = false;
      return;
    }
    try {
      const page = await api.getModEndorsers(
        selectedModId,
        50,
        reset ? null : endorsersCursor,
      );
      endorsers = reset ? page.items : [...endorsers, ...page.items];
      endorsersCursor = page.endCursor;
      endorsersHasMore = page.hasNextPage;
    } catch (e) {
      appStore.setError(e);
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
    try {
      await api.recordDailySnapshot();
      await loadSnapshots();
      appStore.pushToast('success', 'Recorded daily snapshot.');
    } catch (e) {
      appStore.setError(e);
    }
  }

  onMount(() => {
    void loadSnapshots();
    void loadMonthlyAndDp();
    if (selectedModId !== 'all') {
      void loadEndorsers(true);
    }
  });
</script>

<section class="page">
  <header class="page-header">
    <div>
      <h1>Stats History &amp; Analytics</h1>
      <p class="page-sub">Monthly Nexus history, daily SQLite snapshots, Donation Points, and endorsers.</p>
    </div>
    <div class="head-actions">
      <button class="btn" onclick={handleSnapshotNow}>Record Snapshot</button>
      <button class="btn" onclick={handleExportCsv}>Export CSV</button>
    </div>
  </header>

  <div class="controls-bar">
    <div class="pill-group">
      <button
        class="btn btn-xs"
        class:active={chartSource === 'monthly'}
        onclick={() => {
          userPickedSource = true;
          chartSource = 'monthly';
        }}
      >
        Monthly History
      </button>
      <button
        class="btn btn-xs"
        class:active={chartSource === 'daily'}
        onclick={() => {
          userPickedSource = true;
          chartSource = 'daily';
        }}
      >
        Daily Snapshots ({snapshots.length})
      </button>
    </div>

    <select
      class="select"
      bind:value={selectedModId}
      onchange={() => {
        void loadSnapshots();
        void loadEndorsers(true);
      }}
    >
      <option value="all">All Mods (Aggregate)</option>
      {#each appStore.activeMods as m}
        <option value={m.id}>{m.name} ({m.game_domain})</option>
      {/each}
    </select>

    {#if chartSource === 'monthly'}
      <div class="pill-group">
        <button class="btn btn-xs" class:active={monthlyMetric === 'totalDownloads'} onclick={() => (monthlyMetric = 'totalDownloads')}>Downloads</button>
        <button class="btn btn-xs" class:active={monthlyMetric === 'uniqueDownloads'} onclick={() => (monthlyMetric = 'uniqueDownloads')}>Unique</button>
      </div>
    {:else}
      <div class="pill-group">
        <button class="btn btn-xs" class:active={rangeDays === 7} onclick={() => { rangeDays = 7; void loadSnapshots(); }}>7d</button>
        <button class="btn btn-xs" class:active={rangeDays === 30} onclick={() => { rangeDays = 30; void loadSnapshots(); }}>30d</button>
        <button class="btn btn-xs" class:active={rangeDays === 90} onclick={() => { rangeDays = 90; void loadSnapshots(); }}>90d</button>
        <button class="btn btn-xs" class:active={rangeDays === null} onclick={() => { rangeDays = null; void loadSnapshots(); }}>All</button>
      </div>

      <div class="pill-group">
        <button class="btn btn-xs" class:active={dailyMetric === 'downloads'} onclick={() => (dailyMetric = 'downloads')}>Downloads</button>
        <button class="btn btn-xs" class:active={dailyMetric === 'unique_downloads'} onclick={() => (dailyMetric = 'unique_downloads')}>Unique</button>
        <button class="btn btn-xs" class:active={dailyMetric === 'endorsements'} onclick={() => (dailyMetric = 'endorsements')}>Endorsements</button>
        <button class="btn btn-xs" class:active={dailyMetric === 'comment_count'} onclick={() => (dailyMetric = 'comment_count')}>Comments</button>
      </div>
    {/if}
  </div>

  <LineChart
    title={chartTitle}
    points={chartPoints}
    note={chartNote}
    valueLabel={chartSource === 'monthly'
      ? monthlyMetric === 'totalDownloads'
        ? 'downloads'
        : 'unique'
      : dailyMetric.replace('_', ' ')}
  />

  <div class="two-col">
    <section class="panel">
      <div class="panel-head">
        <h2 class="panel-title">Monthly Analytics (GraphQL)</h2>
        <button class="btn btn-xs" onclick={loadMonthlyAndDp} disabled={loadingGraphQl}>
          {loadingGraphQl ? 'Loading...' : 'Refresh'}
        </button>
      </div>

      {#if monthly}
        <div class="kpi-row tnum">
          <div><span>Unique DL</span><strong>{monthly.uniqueModDownloads.toLocaleString()}</strong></div>
          <div><span>Kudos</span><strong>{monthly.kudos.toLocaleString()}</strong></div>
          <div><span>Posts</span><strong>{monthly.posts.toLocaleString()}</strong></div>
          <div><span>DP Opt-In</span><strong>{monthly.dpOptedIn ? 'Yes' : 'No'}</strong></div>
        </div>

        <table class="data-table tnum">
          <thead>
            <tr>
              <th>Month</th>
              <th class="num">Downloads</th>
              <th class="num">Unique</th>
            </tr>
          </thead>
          <tbody>
            {#each monthsDesc as row}
              <tr
                class="click-row"
                class:selected-row={selectedMonth?.year === row.year && selectedMonth?.month === row.month}
                onclick={() => selectMonth(row.year, row.month)}
              >
                <td>{row.year}-{String(row.month).padStart(2, '0')}</td>
                <td class="num">{row.totalDownloads.toLocaleString()}</td>
                <td class="num">{row.uniqueDownloads.toLocaleString()}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    <section class="panel">
      <h2 class="panel-title">
        Month Breakdown
        {#if selectedMonth}
          ({selectedMonth.year}-{String(selectedMonth.month).padStart(2, '0')})
        {/if}
      </h2>
      {#if sortedBreakdownNodes.length > 0}
        <table class="data-table tnum">
          <thead>
            <tr>
              <th>Mod</th>
              <th class="num">Downloads</th>
              <th class="num">Unique</th>
            </tr>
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
      {:else}
        <p class="page-sub">Select a month on the left to inspect per-mod downloads.</p>
      {/if}
    </section>
  </div>

  <div class="two-col">
    <section class="panel">
      <h2 class="panel-title">Donation Points Summary</h2>
      {#if monthly && !monthly.dpOptedIn}
        <p class="page-sub">Your Nexus account is not opted into Donation Points.</p>
      {:else if dpEntries.length === 0}
        <p class="page-sub">No Donation Points entries returned.</p>
      {:else}
        <table class="data-table tnum">
          <thead>
            <tr>
              <th>Month</th>
              <th>Type</th>
              <th class="num">Value</th>
              <th class="num">Mod Value</th>
            </tr>
          </thead>
          <tbody>
            {#each dpEntries as entry}
              <tr>
                <td>{entry.year}-{String(entry.month).padStart(2, '0')}</td>
                <td>{entry.reportType}</td>
                <td class="num">{entry.value ?? '-'}</td>
                <td class="num">{entry.modValue ?? '-'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2 class="panel-title">Recent Endorsers</h2>
        {#if selectedModId !== 'all'}
          <button class="btn btn-xs" onclick={() => loadEndorsers(true)}>Reload</button>
        {/if}
      </div>
      {#if selectedModId === 'all'}
        <p class="page-sub">Select a specific mod above to view its endorsers.</p>
      {:else if endorsers.length === 0}
        <p class="page-sub">No endorsers loaded for this mod.</p>
      {:else}
        <table class="data-table tnum">
          <thead>
            <tr>
              <th>Member</th>
              <th>Endorsed At</th>
            </tr>
          </thead>
          <tbody>
            {#each endorsers as item}
              <tr>
                <td>{item.name} (#{item.memberId})</td>
                <td>{new Date(item.endorsedAt).toLocaleString()}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if endorsersHasMore}
          <button class="btn btn-xs load-more" onclick={() => loadEndorsers(false)}>
            Load More Endorsers
          </button>
        {/if}
      {/if}
    </section>
  </div>
</section>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }
  .head-actions,
  .controls-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .pill-group {
    display: flex;
    gap: 2px;
  }
  .pill-group button.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--gap);
  }
  .panel-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
  }
  .panel-head .panel-title {
    margin: 0;
  }
  .kpi-row {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 4px;
    margin-bottom: 8px;
  }
  .kpi-row div {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--r-sm);
    padding: 4px 6px;
    display: flex;
    flex-direction: column;
  }
  .kpi-row span {
    font-size: 9.5px;
    color: var(--text-muted);
    text-transform: uppercase;
  }
  .kpi-row strong {
    font-size: var(--font-size);
  }
  .num {
    text-align: right;
  }
  .click-row {
    cursor: pointer;
  }
  .selected-row {
    background: var(--accent-soft);
  }
  .load-more {
    margin-top: 8px;
  }
  @media (max-width: 960px) {
    .two-col {
      grid-template-columns: 1fr;
    }
  }
</style>
