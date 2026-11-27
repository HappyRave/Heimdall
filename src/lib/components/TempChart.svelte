<script lang="ts">
  import { hhmm } from '$lib/format';
  import Icon from './Icon.svelte';

  let { temps, now, current }: { temps: [number, number][]; now: number; current: number | null } = $props();

  const W = 290;
  const H = 62;
  const PAD = 4;
  let week = $state(false);

  const span = $derived(week ? 7 * 86400 : 86400);
  const end = $derived(now / 1000);
  const start = $derived(end - span);
  const pts = $derived(temps.filter(([at]) => at >= start));
  const values = $derived(pts.map(([, c]) => c));
  const lo = $derived(Math.min(0, ...values) - 1);
  const hi = $derived(Math.max(...values, lo + 4) + 1);
  const x = (at: number) => ((at - start) / span) * W;
  const y = (c: number) => H - PAD - ((c - lo) / (hi - lo)) * (H - 2 * PAD);
  const line = $derived(pts.map(([at, c], i) => `${i ? 'L' : 'M'}${x(at).toFixed(1)} ${y(c).toFixed(1)}`).join(' '));
  const ticks = $derived(
    Array.from({ length: 5 }, (_, i) => {
      const d = new Date((start + (span * i) / 4) * 1000);
      return week ? d.toLocaleDateString('en', { weekday: 'short' }) : i === 4 ? 'now' : hhmm(d.getHours(), 0);
    }),
  );
  const round = (c: number) => Math.round(c * 10) / 10;
</script>

<div class="grp">
  <Icon name="therm" size={13} />Temperature
  <span class="seg">
    <button class:on={!week} onclick={() => (week = false)}>24 h</button>
    <button class:on={week} onclick={() => (week = true)}>7 d</button>
  </span>
</div>
<div class="chart">
  <div class="hi">
    <span>Outside · now <b>{current === null ? '—' : `${round(current)}°`}</b></span>
    {#if values.length}<span>min {round(Math.min(...values))}° · max {round(Math.max(...values))}°</span>{/if}
  </div>
  {#if pts.length >= 2}
    <svg viewBox="0 0 {W} {H}">
      <line x1="0" x2={W} y1={y(0)} y2={y(0)} class="zero" />
      <text x="2" y={y(0) - 3}>0°</text>
      <path d="{line} L{x(pts[pts.length - 1][0]).toFixed(1)} {H} L{x(pts[0][0]).toFixed(1)} {H} Z" class="area" />
      <path d={line} class="line" />
      <circle cx={x(pts[pts.length - 1][0])} cy={y(pts[pts.length - 1][1])} r="2.5" />
    </svg>
    <div class="ax">{#each ticks as t}<span>{t}</span>{/each}</div>
  {:else}
    <p class="empty">Not enough readings yet — one comes in per refresh.</p>
  {/if}
</div>

<style>
  .seg {
    margin-left: auto;
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
    display: flex;
    background: var(--tile);
    border-radius: 5px;
    padding: 2px;
  }
  .seg button {
    padding: 1px 8px;
    border-radius: 4px;
    font-size: 11px;
    color: var(--tx2);
  }
  .seg button.on {
    background: var(--tile2);
    color: var(--tx);
  }
  .chart {
    background: var(--tile);
    border-radius: 6px;
    padding: 8px 9px 6px;
    margin-bottom: 4px;
  }
  .hi {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    font-size: 11px;
    color: var(--tx2);
    margin-bottom: 4px;
  }
  .hi b {
    font: 400 15px var(--num);
    color: var(--tx);
  }
  svg {
    display: block;
    width: 100%;
  }
  .zero {
    stroke: var(--line);
    stroke-dasharray: 3 3;
  }
  text {
    font-size: 8px;
    fill: var(--tx3);
  }
  .area {
    fill: rgba(214, 161, 75, 0.1);
  }
  .line {
    fill: none;
    stroke: var(--gold);
    stroke-width: 1.6;
  }
  circle {
    fill: var(--gold);
  }
  .ax {
    display: flex;
    justify-content: space-between;
    font-size: 10px;
    color: var(--tx3);
    margin-top: 2px;
  }
  .empty {
    font-size: 12px;
    color: var(--tx2);
    padding: 10px 0;
  }
</style>
