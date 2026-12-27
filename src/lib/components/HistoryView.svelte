<script lang="ts">
  import { dayName, euros, grouped, oneDecimal, sessionBetween, sessionWhen, wholeTemp } from '#lib/format.ts';
  import type { HistoryReport } from '#lib/types.ts';
  import { weatherIcon } from '#lib/weather.ts';
  import Icon from './Icon.svelte';
  import WeatherIcon from './WeatherIcon.svelte';

  let { report, now }: { report: HistoryReport; now: number } = $props();

  const W = 290;
  const H = 70;
  const total = $derived(oneDecimal(report.daily.reduce((s, d) => s + d.kwh, 0)));
  const max = $derived(Math.max(4, ...report.daily.map((d) => d.kwh)));
  const slot = $derived(W / Math.max(1, report.daily.length));
  const avg = $derived(report.month_kwh_per_100km);
  const top = $derived(Math.max(30, avg ?? 0, ...report.trips.map((t) => t.kwh_per_100km ?? 0)));
  const since = $derived(report.since ? new Date(report.since * 1000).toLocaleDateString('en', { day: 'numeric', month: 'short' }) : null);
  const today = $derived(new Date(now));
</script>

<div class="grp"><Icon name="chart" size={13} />Use</div>
<div class="chart">
  <div class="hi">
    <span>Energy used · last 7 days</span>
    <b>{total}<small>kWh</small></b>
  </div>
  <svg viewBox="0 0 {W} {H}">
    {#each report.daily as d, i}
      {@const h = (d.kwh / max) * (H - 16)}
      <rect x={i * slot + 6} y={H - 4 - h} width={slot - 12} height={Math.max(h, 1)} rx="3" class:today={i === report.daily.length - 1} />
      {#if d.kwh > 0}<text x={i * slot + slot / 2} y={H - 7 - h} text-anchor="middle">{d.kwh}</text>{/if}
    {/each}
  </svg>
  <div class="ax">{#each report.daily as d}<span>{dayName(d.day)}</span>{/each}</div>
</div>

<div class="grp"><Icon name="bolt" size={13} />Charging</div>
{#each report.sessions as s}
  <div class="card sess" class:estimated={s.estimated}>
    <span
      ><b>{s.from}% → {s.to}%</b>{s.kind ? ` · ${s.kind}` : s.estimated ? ' · estimated' : ''}{s.peak_kw > 0 ? ` ${s.peak_kw} kW peak` : ''}</span
    >
    <span class="r"><b>{s.estimated ? '≈ ' : ''}{s.kwh}</b> kWh{s.cost !== null ? ` · ${euros(s.cost)}` : ''}</span>
    <span>{(s.estimated ? sessionBetween : sessionWhen)(s.start, s.end, today)}</span>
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

<div class="grp"><Icon name="car" size={13} />Trips{#if avg !== null}<span class="legend">kWh/100 km · tick = month average</span>{/if}</div>
{#each report.trips as t}
  {@const icon = t.weather ? weatherIcon(t.weather.code, t.weather.day) : null}
  <div class="card trip">
    <div class="top">
      <span
        ><b>{t.km} km</b>{#if t.outside_c !== null || icon}{' · '}<span class="wx"
            >{#if icon}<WeatherIcon name={icon} />{/if}{#if t.outside_c !== null}<span class:cold={t.outside_c <= 0}>{wholeTemp(t.outside_c)}</span>{/if}</span
          >{/if}{t.kwh !== null ? ` · ${t.kwh} kWh` : ''}</span
      >
      <span>{sessionWhen(t.start, t.end, today)}</span>
    </div>
    <div class="eff">
      <div class="bar">
        {#if t.kwh_per_100km !== null}<i style:width="{Math.min(100, (t.kwh_per_100km / top) * 100)}%"></i>{/if}
        {#if avg !== null}<u style:left="{(avg / top) * 100}%"></u>{/if}
      </div>
      {#if t.kwh_per_100km !== null}<b>{t.kwh_per_100km.toFixed(1)}<small>/100</small></b>{:else}<b class="na">charged</b>{/if}
    </div>
  </div>
{:else}
  <p class="empty">No trips recorded yet. They show up after the next drive.</p>
{/each}

<div class="kv">
  <div><span>Driven this month</span><b>{grouped(Math.round(report.month_km))}<small>km</small></b></div>
  <div><span>Average this month</span>{#if avg !== null}<b>{avg}<small>kWh/100 km</small></b>{:else}<b class="na">—</b>{/if}</div>
</div>
<p class="note">{since ? `Recorded by this app since ${since}.` : 'History builds up from now on, one reading per refresh.'}</p>

<style>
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
  /* One label per bar: the bars split the chart's width evenly, so do the labels. */
  .ax span {
    flex: 1;
    text-align: center;
  }
  .sess {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 1px 8px;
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
  .estimated .bar i {
    border-radius: 0;
    background: repeating-linear-gradient(90deg, var(--gold) 0 4px, transparent 4px 7px);
  }
  .kv {
    margin-top: 6px;
  }
  .legend {
    margin-left: auto;
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
    font-size: 11px;
  }
  .trip {
    padding-bottom: 7px;
  }
  .trip .top {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .trip .top b {
    font: 400 14px var(--num);
    color: var(--tx);
  }
  .cold {
    color: var(--cold);
  }
  .wx {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    vertical-align: -2px;
  }
  .eff {
    display: grid;
    grid-template-columns: 1fr 64px;
    gap: 8px;
    align-items: center;
    margin-top: 4px;
  }
  .eff .bar {
    grid-column: auto;
    margin-top: 0;
  }
  .eff .bar i {
    left: 0;
  }
  .eff u {
    position: absolute;
    top: -3px;
    bottom: -3px;
    width: 1px;
    background: var(--tx3);
  }
  .eff b {
    font: 400 13px var(--num);
    color: var(--tx);
    text-align: right;
  }
  .eff b.na {
    font: 11px var(--ui);
    color: var(--tx3);
  }
  .eff small {
    font: 11px var(--ui);
    color: var(--tx2);
    margin-left: 2px;
  }
  .empty {
    padding: 4px 0;
  }
</style>
