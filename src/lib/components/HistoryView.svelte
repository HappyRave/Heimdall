<script lang="ts">
  import { dayLetter, euros, sessionWhen } from '$lib/format';
  import type { HistoryReport } from '$lib/types';
  import Icon from './Icon.svelte';

  let { report, now }: { report: HistoryReport; now: number } = $props();

  const W = 290;
  const H = 70;
  const total = $derived(Math.round(report.daily.reduce((s, d) => s + d.kwh, 0) * 10) / 10);
  const max = $derived(Math.max(4, ...report.daily.map((d) => d.kwh)));
  const slot = $derived(W / Math.max(1, report.daily.length));
  const since = $derived(report.since ? new Date(report.since * 1000).toLocaleDateString('en', { day: 'numeric', month: 'short' }) : null);
</script>

<div class="grp"><Icon name="chart" size={13} />Use</div>
<div class="chart">
  <div class="hi">
    <span>Energy used · last 7 days</span>
    <b>{total}<small> kWh</small></b>
  </div>
  <svg viewBox="0 0 {W} {H}">
    {#each report.daily as d, i}
      {@const h = (d.kwh / max) * (H - 12)}
      <rect x={i * slot + 6} y={H - 4 - h} width={slot - 12} height={Math.max(h, 1)} rx="3" class:today={i === report.daily.length - 1} />
      {#if d.kwh > 0}<text x={i * slot + slot / 2} y={H - 7 - h} text-anchor="middle">{d.kwh}</text>{/if}
    {/each}
  </svg>
  <div class="ax">{#each report.daily as d}<span style:width="{slot}px">{dayLetter(d.day)}</span>{/each}</div>
</div>

<div class="grp"><Icon name="bolt" size={13} />Charging</div>
{#each report.sessions as s}
  <div class="sess">
    <span><b>{s.from}% → {s.to}%</b>{s.kind ? ` · ${s.kind}` : ''}{s.peak_kw > 0 ? ` ${s.peak_kw} kW peak` : ''}</span>
    <span class="r"><b>{s.kwh}</b> kWh{s.cost !== null ? ` · ${euros(s.cost)}` : ''}</span>
    <span>{sessionWhen(s.start, s.end, new Date(now))}</span>
    <span class="r">{s.ongoing ? 'Charging now' : ''}</span>
    <div class="bar"><i style:left="{s.from}%" style:width="{Math.max(1, s.to - s.from)}%"></i></div>
  </div>
{:else}
  <p class="empty">No charge sessions recorded yet.</p>
{/each}

<div class="kv">
  <div><span>Charged this month</span><b>{report.month_kwh}<small>kWh</small></b></div>
  <div><span>Cost this month</span><b>{report.month_cost !== null ? euros(report.month_cost) : '—'}</b></div>
</div>
<p class="note">{since ? `Recorded by this app since ${since}.` : 'History builds up from now on, one reading per refresh.'}</p>

<style>
  .chart {
    background: var(--tile);
    border-radius: 6px;
    padding: 8px 9px 6px;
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
  .hi small {
    font-size: 11px;
    color: var(--tx2);
  }
  svg {
    display: block;
    width: 100%;
  }
  rect {
    fill: var(--tile2);
  }
  rect.today {
    fill: var(--gold);
  }
  text {
    font: 9px var(--num);
    fill: var(--tx2);
  }
  .ax {
    display: flex;
    font-size: 10px;
    color: var(--tx3);
    margin-top: 2px;
  }
  .ax span {
    text-align: center;
  }
  .sess {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 1px 8px;
    background: var(--tile);
    border-radius: 6px;
    padding: 7px 9px;
    margin-bottom: 4px;
    font-size: 11px;
    color: var(--tx2);
  }
  .sess b {
    font: 400 14px var(--num);
    color: var(--tx);
  }
  .r {
    text-align: right;
  }
  .bar {
    grid-column: 1 / -1;
    height: 4px;
    border-radius: 2px;
    background: var(--tile2);
    position: relative;
    margin-top: 4px;
  }
  .bar i {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: 2px;
    background: var(--gold);
  }
  .kv {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin-top: 6px;
  }
  .kv div {
    background: var(--tile);
    border-radius: 6px;
    padding: 6px 9px;
  }
  .kv span {
    display: block;
    font-size: 11px;
    color: var(--tx2);
  }
  .kv b {
    font: 400 15px var(--num);
  }
  .kv small {
    font-size: 11px;
    color: var(--tx2);
    margin-left: 2px;
  }
  .empty {
    font-size: 12px;
    color: var(--tx2);
    margin: 4px 0 6px;
  }
  .note {
    font-size: 11px;
    color: var(--tx3);
    margin-top: 8px;
  }
</style>
