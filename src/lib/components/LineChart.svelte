<script lang="ts">
  export interface ChartPoint {
    label: string;
    value: number;
  }

  interface Props {
    title: string;
    points: ChartPoint[];
    valueLabel?: string;
    note?: string;
  }

  let {
    title,
    points,
    valueLabel = 'Value',
    note = '',
  }: Props = $props();

  let containerWidth = $state(720);
  let hoverIndex = $state<number | null>(null);

  const height = 168;
  const padLeft = 56;
  const padRight = 14;
  const padTop = 12;
  const padBottom = 24;

  let width = $derived(Math.max(320, Math.floor(containerWidth || 720)));

  let stats = $derived.by(() => {
    if (points.length === 0) {
      return {
        min: 0,
        max: 10,
        yTicks: [10, 5, 0],
        coords: [] as { x: number; y: number; label: string; value: number }[],
        xTicks: [] as { x: number; label: string; anchor: 'start' | 'middle' | 'end' }[],
      };
    }

    const vals = points.map((p) => p.value);
    let minVal = Math.min(...vals);
    let maxVal = Math.max(...vals);

    if (points.length === 1 || minVal === maxVal) {
      const v = maxVal;
      minVal = 0;
      maxVal = Math.max(10, Math.ceil(v * 1.2));
    } else {
      const pad = Math.max(1, Math.ceil((maxVal - minVal) * 0.08));
      minVal = Math.max(0, minVal - pad);
      maxVal = maxVal + pad;
    }

    const span = Math.max(1, maxVal - minVal);
    const plotW = width - padLeft - padRight;
    const plotH = height - padTop - padBottom;

    const coords = points.map((p, idx) => {
      const x =
        points.length === 1
          ? padLeft + plotW / 2
          : padLeft + (idx / (points.length - 1)) * plotW;
      const y = padTop + plotH - ((p.value - minVal) / span) * plotH;
      return { x, y, label: p.label, value: p.value };
    });

    const yTicks = [maxVal, Math.round(minVal + span / 2), minVal];

    const maxLabels = Math.max(2, Math.min(8, Math.floor(plotW / 85)));
    const xTicks: { x: number; label: string; anchor: 'start' | 'middle' | 'end' }[] = [];
    if (coords.length === 1) {
      xTicks.push({ x: coords[0].x, label: coords[0].label, anchor: 'middle' });
    } else {
      const step = Math.max(1, Math.ceil((coords.length - 1) / (maxLabels - 1)));
      for (let i = 0; i < coords.length; i += step) {
        xTicks.push({
          x: coords[i].x,
          label: coords[i].label,
          anchor: i === 0 ? 'start' : 'middle',
        });
      }
      const lastIdx = coords.length - 1;
      if (xTicks[xTicks.length - 1].label !== coords[lastIdx].label) {
        xTicks.push({
          x: coords[lastIdx].x,
          label: coords[lastIdx].label,
          anchor: 'end',
        });
      } else {
        xTicks[xTicks.length - 1].anchor = 'end';
      }
    }

    return { min: minVal, max: maxVal, yTicks, coords, xTicks };
  });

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

<div class="panel">
  <div class="chart-header">
    <div class="title-group">
      <h3>{title}</h3>
      {#if note}
        <span class="chart-note">{note}</span>
      {/if}
    </div>
    {#if hoverIndex !== null && stats.coords[hoverIndex]}
      <span class="hover-readout tnum">
        {stats.coords[hoverIndex].label}: <strong>{stats.coords[hoverIndex].value.toLocaleString()}</strong> {valueLabel}
      </span>
    {:else if points.length > 0}
      <span class="hover-readout tnum">
        Latest: <strong>{points[points.length - 1].value.toLocaleString()}</strong> {valueLabel}
      </span>
    {/if}
  </div>

  {#if points.length === 0}
    <div class="chart-empty">No data points available for this selection yet.</div>
  {:else}
    <div class="chart-wrap" bind:clientWidth={containerWidth}>
      <svg {width} {height} viewBox="0 0 {width} {height}" class="chart-svg" role="img" aria-label={title}>
        {#each stats.yTicks as tick}
          {@const ty = yForTick(tick)}
          <line x1={padLeft} y1={ty} x2={width - padRight} y2={ty} class="grid-line" />
          <text x={padLeft - 6} y={ty + 3} class="axis-label" text-anchor="end">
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
          <circle
            cx={pt.x}
            cy={pt.y}
            r={hoverIndex === idx ? 4.5 : 3}
            fill="var(--accent)"
            role="presentation"
            onmouseenter={() => (hoverIndex = idx)}
            onmouseleave={() => (hoverIndex = null)}
          />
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
  .chart-header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 4px;
  }
  .title-group {
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
  }
  .chart-header h3 {
    margin: 0;
    font-size: var(--font-size-h2);
  }
  .chart-note {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }
  .hover-readout {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .chart-wrap {
    width: 100%;
    overflow: hidden;
  }
  .chart-svg {
    display: block;
  }
  .grid-line {
    stroke: var(--border);
    stroke-dasharray: 2 2;
  }
  .axis-label {
    fill: var(--text-muted);
    font-size: 10px;
    font-family: var(--font-mono);
  }
  .chart-empty {
    padding: 18px 10px;
    text-align: center;
    color: var(--text-muted);
    font-size: var(--font-size-sm);
  }
</style>
