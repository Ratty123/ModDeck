<script lang="ts">
  import { appStore } from '../stores/app.svelte';

  function pctRemaining(remaining: number | null, limit: number | null): number {
    if (remaining === null || limit === null || limit <= 0) return 0;
    return Math.max(0, Math.min(100, Math.round((remaining / limit) * 100)));
  }

  function barTone(remaining: number | null, limit: number | null): string {
    if (remaining === null || limit === null || limit <= 0) return 'var(--border-strong)';
    const ratio = remaining / limit;
    if (ratio < 0.05) return 'var(--danger)';
    if (ratio < 0.2) return 'var(--warning)';
    return 'var(--accent)';
  }

  let hourlyPct = $derived(
    pctRemaining(appStore.rateLimits.hourly_remaining, appStore.rateLimits.hourly_limit),
  );
  let dailyPct = $derived(
    pctRemaining(appStore.rateLimits.daily_remaining, appStore.rateLimits.daily_limit),
  );
</script>

<div class="rl-box tnum">
  <div class="rl-item">
    <div class="rl-row">
      <span class="rl-k">Hourly API</span>
      <span class="rl-v">
        {appStore.rateLimits.hourly_remaining ?? '-'}/{appStore.rateLimits.hourly_limit ?? '-'}
      </span>
    </div>
    <div class="rl-track">
      <div
        class="rl-fill"
        style="width: {hourlyPct}%; background: {barTone(appStore.rateLimits.hourly_remaining, appStore.rateLimits.hourly_limit)};"
      ></div>
    </div>
  </div>

  <div class="rl-item">
    <div class="rl-row">
      <span class="rl-k">Daily API</span>
      <span class="rl-v">
        {appStore.rateLimits.daily_remaining ?? '-'}/{appStore.rateLimits.daily_limit ?? '-'}
      </span>
    </div>
    <div class="rl-track">
      <div
        class="rl-fill"
        style="width: {dailyPct}%; background: {barTone(appStore.rateLimits.daily_remaining, appStore.rateLimits.daily_limit)};"
      ></div>
    </div>
  </div>
</div>

<style>
  .rl-box {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--r-md);
    padding: 6px 7px;
    font-size: var(--font-size-xs);
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .rl-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .rl-row {
    display: flex;
    flex-wrap: wrap;
    column-gap: 4px;
    justify-content: space-between;
    align-items: center;
  }
  .rl-k {
    color: var(--text-muted);
  }
  .rl-v {
    font-weight: 600;
    font-family: var(--font-mono);
  }
  .rl-track {
    height: 2px;
    width: 100%;
    background: var(--border);
    overflow: hidden;
  }
  .rl-fill {
    height: 100%;
    transition: width 220ms ease;
  }
</style>
