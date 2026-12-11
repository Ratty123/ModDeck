<script lang="ts">
  import type { Snippet } from 'svelte';

  export interface ChartPoint {
    label: string;
    value: number;
  }

  interface Props {
    children?: Snippet;
    title: string;
    points: ChartPoint[];
    valueLabel?: string;
    note?: string;
    markers?: { date: string; version: string; name: string }[];
  }

  let { title, points, valueLabel = 'Value', note = '', markers = [], children }: Props = $props();

  let containerWidth = $state(720);
  let tenDigits = $state(80);
  let labelHeight = $state(12);
  let hoverIndex = $state<number | null>(null);

  const padRight = 14;
  const padTop = $derived(Math.max(12, labelHeight));
  const padBottom = $derived(labelHeight * 2 + 6);

  let width = $derived(Math.max(200, Math.floor(containerWidth || 720)));
  let height = $derived(Math.max(180, Math.min(360, Math.round(width / 4))));
  let releases = $derived.by(() => {
    const byDate = new Map<string, string[]>();
    for (const m of markers) {
      const names = byDate.get(m.date) ?? [];
      names.push(`${m.name} v${m.version}`);
      byDate.set(m.date, names);
    }
    return byDate;
  });

  let stats = $derived.by(() => {
    const vals = points.map((p) => p.value);
    let minVal = vals.length ? Math.min(...vals) : 0;
    let maxVal = vals.length ? Math.max(...vals) : 10;

    if (points.length === 1 || minVal === maxVal) {
      const v = maxVal;
      minVal = Math.min(0, v);
      maxVal = Math.max(10, Math.ceil(v * 1.2));
    } else {
      const pad = Math.max(1, Math.ceil((maxVal - minVal) * 0.08));
      minVal = minVal < 0 ? minVal - pad : Math.max(0, minVal - pad);
      maxVal = maxVal + pad;
    }

    const span = Math.max(1, maxVal - minVal);
    const yTicks = [maxVal, Math.round(minVal + span / 2), minVal];
    const characterWidth = tenDigits / 10;
    const padLeft = 12 + Math.max(...yTicks.map((tick) => tick.toLocaleString().length)) * characterWidth;
    const plotW = width - padLeft - padRight;
    const plotH = height - padTop - padBottom;

    const coords = points.map((p, idx) => {
      const x = points.length === 1 ? padLeft + plotW / 2 : padLeft + (idx / (points.length - 1)) * plotW;
      const y = padTop + plotH - ((p.value - minVal) / span) * plotH;
      return { x, y, label: p.label, value: p.value, release: releases.get(p.label)?.join('\n') };
    });

    const xTicks: { x: number; label: string; anchor: 'start' | 'middle' | 'end' }[] = [];
    if (coords.length === 1) {
      xTicks.push({ ...coords[0], anchor: 'middle' });
    } else if (coords.length > 1) {
      const first = coords[0];
      const last = coords[coords.length - 1];
      // Reserve space for both edge labels before filling in intermediate dates.
      const labelWidth = Math.max(...coords.map((point) => point.label.length)) * characterWidth + 10;
      if (plotW >= labelWidth * 2) xTicks.push({ ...first, anchor: 'start' });
      const spacing = Math.max(labelWidth, plotW / 8);
      let nextX = first.x + spacing + labelWidth / 2;
      for (const point of coords) {
        if (point.x < nextX || point.x > last.x - labelWidth * 1.5) continue;
        xTicks.push({ ...point, anchor: 'middle' });
        nextX = point.x + spacing;
      }
      xTicks.push({ ...last, anchor: 'end' });
    }

    return { min: minVal, max: maxVal, padLeft, yTicks, coords, xTicks };
  });

  let current = $derived(points[hoverIndex ?? points.length - 1] ?? points[points.length - 1]);
  let hasReleases = $derived(stats.coords.some((point) => point.release));
  let polyline = $derived(stats.coords.map((c) => `${c.x.toFixed(1)},${c.y.toFixed(1)}`).join(' '));
  let areaPath = $derived.by(() => {
    if (stats.coords.length < 2) return '';
    const base = height - padBottom;
    const first = stats.coords[0];
    const last = stats.coords[stats.coords.length - 1];
    const lineSegs = stats.coords.map((c) => `L ${c.x.toFixed(1)} ${c.y.toFixed(1)}`).join(' ');
    return `M ${first.x.toFixed(1)} ${base} ${lineSegs} L ${last.x.toFixed(1)} ${base} Z`;
  });

  function yForTick(tick: number): number {
    const span = Math.max(1, stats.max - stats.min);
    const plotH = height - padTop - padBottom;
    return padTop + plotH - ((tick - stats.min) / span) * plotH;
  }
</script>

<div class="panel chart">
  <div class="chart-header">
    <h3>{title}</h3>
    {@render children?.()}
    {#if current}
      <span class="hover-readout tnum">
        {current.label} · <strong>{current.value.toLocaleString()}</strong>
        {valueLabel}
      </span>
    {/if}
  </div>
  {#if note || hasReleases}
    <div class="chart-note">
      {note}
      {#if hasReleases}
        <span class="marker-key">Hover over a dashed line for release details.</span>
      {/if}
    </div>
  {/if}

  {#if points.length === 0}
    <div class="chart-empty">No data points available for this selection yet.</div>
  {:else}
    <div class="chart-wrap" bind:clientWidth={containerWidth}>
      <!-- Measure the monospace axis labels again whenever the user changes text size. -->
      <span
        class="axis-label metrics"
        aria-hidden="true"
        bind:clientWidth={tenDigits}
        bind:clientHeight={labelHeight}
      ></span>
      <svg {width} {height} viewBox="0 0 {width} {height}" class="chart-svg" role="img" aria-label={title}>
        {#each stats.yTicks as tick}
          {@const ty = yForTick(tick)}
          <line x1={stats.padLeft} y1={ty} x2={width - padRight} y2={ty} class="grid-line" />
          <text x={stats.padLeft - 8} y={ty} dominant-baseline="middle" class="axis-label" text-anchor="end">
            {tick.toLocaleString()}
          </text>
        {/each}

        {#if areaPath}
          <path d={areaPath} fill="var(--accent)" fill-opacity="0.14" />
        {/if}
        {#if polyline && stats.coords.length >= 2}
          <polyline fill="none" stroke="var(--accent)" stroke-width="1.75" points={polyline} />
        {/if}

        {#each stats.coords as pt, idx}
          {@const left = idx ? (stats.coords[idx - 1].x + pt.x) / 2 : stats.padLeft - 6}
          {@const right =
            idx + 1 < stats.coords.length ? (pt.x + stats.coords[idx + 1].x) / 2 : width - padRight + 6}
          {#if pt.release || hoverIndex === idx}
            <line
              x1={pt.x}
              x2={pt.x}
              y1={padTop}
              y2={height - padBottom}
              stroke={pt.release ? 'var(--warning)' : 'var(--border-strong)'}
              stroke-width={pt.release ? 2 : 1}
              stroke-dasharray={pt.release ? '4 3' : undefined}
              pointer-events="none"
            />
          {/if}
          {#if hoverIndex === idx || stats.coords.length < width / 10}
            <circle
              cx={pt.x}
              cy={pt.y}
              r={hoverIndex === idx ? 4.5 : 3}
              fill="var(--accent)"
              pointer-events="none"
            />
          {/if}
          <rect
            x={left}
            y={padTop - 6}
            width={right - left}
            height={height - padBottom - padTop + 12}
            fill="transparent"
            role="presentation"
            onmouseenter={() => (hoverIndex = idx)}
            onmouseleave={() => (hoverIndex = null)}
          >
            {#if pt.release}<title>{pt.label} · {pt.release}</title>{/if}
          </rect>
        {/each}

        {#each stats.xTicks as tick}
          <text x={tick.x} y={height - 6} class="axis-label" text-anchor={tick.anchor}>
            {tick.label}
          </text>
        {/each}
      </svg>
    </div>
  {/if}
</div>

<style>
  .chart {
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .chart-header,
  .chart-note {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 14px;
  }
  .chart-header h3 {
    margin: 0;
    font-size: var(--font-size-h2);
  }
  .chart-note,
  .hover-readout {
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }
  .hover-readout strong {
    color: var(--text);
    font-size: var(--font-size-h2);
  }
  .hover-readout {
    margin-left: auto;
  }
  .marker-key::before {
    content: '';
    display: inline-block;
    height: 10px;
    margin-right: 5px;
    border-left: 2px dashed var(--warning);
  }
  .chart-wrap {
    position: relative;
    margin-top: auto;
    padding-top: 10px;
  }
  .chart-svg {
    display: block;
    width: 100%;
    height: auto;
  }
  .grid-line {
    stroke: var(--border);
    stroke-dasharray: 2 2;
  }
  .axis-label {
    fill: var(--text-muted);
    font-size: var(--font-size-sm);
    font-family: var(--font-mono);
  }
  .metrics {
    position: absolute;
    visibility: hidden;
    width: 10ch;
    height: 1em;
  }
  .chart-empty {
    padding: 18px 10px;
    text-align: center;
    color: var(--text-muted);
    font-size: var(--font-size-sm);
  }
</style>
