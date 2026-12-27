<script lang="ts">
  import type { CommandTracker } from '#lib/command-tracker.svelte.ts';
  import { agoLower, grouped, temp, unreadNotice, words } from '#lib/format.ts';
  import type { CarLocation, Sensors, Side } from '#lib/types.ts';
  import Icon from './Icon.svelte';
  import RangeRow from './RangeRow.svelte';
  import TempChart from './TempChart.svelte';
  import Toggle from './Toggle.svelte';

  let {
    sensors,
    tracker,
    temps,
    location,
    now,
  }: { sensors: Sensors | null; tracker: CommandTracker; temps: [number, number][]; location: CarLocation | null | undefined; now: number } =
    $props();

  let ampDraft = $state<number | null>(null);
  let limitDraft = $state<number | null>(null);
  type ChargeTimer = { start: string; stop: string; active: boolean };
  let timerDraft = $state<ChargeTimer | null>(null);
  // What the car last accepted, until the next sensor read shows it.
  let timerSent = $state<ChargeTimer | null>(null);

  const c = $derived(sensors?.charging);
  const b = $derived(sensors?.status.battery);
  const limit = $derived(limitDraft ?? b?.target ?? null);
  const saved = $derived<ChargeTimer | null>(
    timerSent ?? (c?.timer ? { start: c.timer.start ?? '', stop: c.timer.stop ?? '', active: c.timer.active } : null),
  );
  const timer = $derived(timerDraft ?? saved);

  // A fresh read shows what the car really has.
  $effect(() => {
    void sensors;
    timerSent = null;
    ampDraft = null;
    limitDraft = null;
  });
  const timerChanged = $derived(
    timerDraft !== null && !!saved && (timerDraft.start !== saved.start || timerDraft.stop !== saved.stop || timerDraft.active !== saved.active),
  );

  const yesNo = (v: boolean | null, yes: string, no: string) => (v === null ? 'Not reported' : v ? yes : no);
  const count = (side: Side, what: string) => {
    const known = Object.values(side).filter((v) => v !== null);
    if (known.length === 0) return 'Not reported';
    const open = known.filter(Boolean).length;
    return open === 0 ? `${known.length} closed` : `${open} ${what} open`;
  };
  const okLow = (v: boolean | null) => (v === null ? 'Not reported' : v ? 'OK' : 'Low');

  async function setAmps(amps: number) {
    ampDraft = amps;
    if (!(await tracker.run('amps', 'set_amp_limit', { amps }))) ampDraft = null;
  }

  async function setLimit(level: number) {
    limitDraft = level;
    if (!(await tracker.run('limit', 'set_target_soc', { level }))) limitDraft = null;
  }

  async function saveTimer() {
    if (timer === null) return;
    const sent = { ...timer };
    if (await tracker.run('chargeTimer', 'set_charge_timer', sent)) {
      timerSent = sent;
      timerDraft = null;
    }
  }
</script>

{#if sensors === null}
  <p class="empty">Reading every sensor…</p>
{:else}
  {#each unreadNotice(sensors.unread) as { lead, text }}
    <div class="banner info"><span><b>{lead}</b> {text}</span></div>
  {/each}
  <div class="grp"><Icon name="batt" size={13} />Battery and charging</div>
  <div class="kv">
    {#if b}
      <div><span>Charge</span><b>{b.soc}<small>%</small></b></div>
      <div><span>Range</span><b>{b.range_km}<small>km</small></b></div>
      <div><span>Average use</span><b>{b.avg_use}<small>kWh/100 km</small></b></div>
      <div><span>Plug</span><b>{b.plugged ? 'Connected' : 'Unplugged'}{#if b.plugged && b.type}<small>{b.type}</small>{/if}</b></div>
      <div class="w"><span>Charging</span><b class="cap">{words(b.charging)}</b></div>
      {#if b.charging === 'charging'}
        <div><span>Power</span><b>{b.power_kw}<small>kW</small></b></div>
        <div><span>Current · voltage</span><b>{b.amps}<small>A</small> · {b.volts}<small>V</small></b></div>
      {/if}
    {/if}
  </div>

  <div class="edit">
    {#if limit !== null}
      <RangeRow label="Charge limit" value={limit} min={40} max={100} step={10} unit="%" disabled={tracker.busy('limit')} commit={setLimit} />
    {/if}
    {#if c?.amp_limit != null && c.amp_range}
      <RangeRow
        label="Amp limit"
        value={ampDraft ?? c.amp_limit}
        min={c.amp_range[0]}
        max={c.amp_range[1]}
        unit=" A"
        disabled={tracker.busy('amps')}
        commit={setAmps}
      />
    {:else if c?.amp_limit != null}
      <div class="kv"><div class="w"><span>Amp limit (range not reported, so not editable)</span><b>{c.amp_limit}<small>A</small></b></div></div>
    {/if}
    {#if timer}
      <div class="timer-group">
        <div class="timer">
          <span class="lbl">Charge timer</span>
          <input class="field sm" type="time" aria-label="Charge timer start" value={timer.start} onchange={(e) => (timerDraft = { ...timer, start: e.currentTarget.value })} />
          <span class="to">–</span>
          <input class="field sm" type="time" aria-label="Charge timer stop" value={timer.stop} onchange={(e) => (timerDraft = { ...timer, stop: e.currentTarget.value })} />
          <Toggle label="Charge timer" on={timer.active} onchange={(active) => (timerDraft = { ...timer, active })} />
        </div>
        {#if timerChanged || tracker.busy('chargeTimer')}
          <div class="save">
            <span>{tracker.label('chargeTimer') ?? 'Unsaved change'}</span>
            <button class="btn ghost" onclick={() => (timerDraft = null)} disabled={tracker.busy('chargeTimer')}>Undo</button>
            <button class="btn gold" onclick={saveTimer} disabled={tracker.busy('chargeTimer') || !timer.start || !timer.stop}>Send to car</button>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  <TempChart {temps} {now} current={sensors.temps.outside_c} />
  <!-- A Polestar 2 doesn't report its battery temperature; models that do get the cell. -->
  {@const batteryC = sensors.temps.battery_c}
  <div class="kv">
    <div class:w={batteryC === null}><span>Cabin</span><b class:na={sensors.temps.cabin_c === null}>{temp(sensors.temps.cabin_c)}</b></div>
    {#if batteryC !== null}
      <div><span>Battery</span><b>{temp(batteryC)}</b></div>
    {/if}
  </div>

  {#if sensors.body}
    {@const body = sensors.body}
    <div class="grp"><Icon name="car" size={13} />Body</div>
    <div class="kv">
      <div><span>Central lock</span><b>{yesNo(body.locked, 'Locked', 'Unlocked')}</b></div>
      <div><span>Doors</span><b>{count(body.doors, 'door')}</b></div>
      <div><span>Windows</span><b>{count(body.windows, 'window')}</b></div>
      <div><span>Hood</span><b>{body.hood ? (body.hood.open ? 'Open' : 'Closed') : 'Not reported'}</b></div>
      <div>
        <span>Tailgate</span>
        <b>{body.tailgate ? `${body.tailgate.open ? 'Open' : 'Closed'}${body.tailgate.locked ? ', locked' : ''}` : 'Not reported'}</b>
      </div>
      <div><span>Charge port lid</span><b>{yesNo(body.charge_lid, 'Open', 'Closed')}</b></div>
    </div>
  {/if}

  {#if sensors.distance}
    <div class="grp"><Icon name="road" size={13} />Distance</div>
    <div class="kv">
      <div><span>Odometer</span><b>{grouped(sensors.distance.odometer_km)}<small>km</small></b></div>
      <div><span>Trip</span><b>{grouped(sensors.distance.trip_km)}<small>km</small></b></div>
      <div class="w"><span>Last trip</span><b>{grouped(sensors.distance.last_trip_km)}<small>km</small></b></div>
    </div>
  {/if}

  {#if location}
    <div class="grp"><Icon name="map" size={13} />Position</div>
    <div class="kv">
      <div class="w"><span>Coordinates · {agoLower(location.updated, now)}</span><b>{location.lat.toFixed(5)}, {location.lon.toFixed(5)}</b></div>
    </div>
    <div class="kv tri">
      <div><span>Altitude</span><b>{location.altitude}<small>m</small></b></div>
      <div><span>Heading</span><b>{location.heading}<small>°</small></b></div>
      <div><span>Speed</span><b>{location.speed}<small>km/h</small></b></div>
    </div>
  {/if}

  {#if sensors.health}
    {@const h = sensors.health}
    <div class="grp"><Icon name="heart" size={13} />Health</div>
    <div class="kv">
      <div class="w"><span>Next service</span><b>{h.service_days}<small>days</small> · {grouped(h.service_km)}<small>km</small></b></div>
      <div><span>12V battery</span><b class:ok={h.v12_ok} class:bad={h.v12_ok === false}>{okLow(h.v12_ok)}</b></div>
      <div><span>Brake fluid</span><b class:ok={h.brake_fluid_ok} class:bad={h.brake_fluid_ok === false}>{okLow(h.brake_fluid_ok)}</b></div>
      <div><span>Coolant</span><b class:ok={h.coolant_ok} class:bad={h.coolant_ok === false}>{okLow(h.coolant_ok)}</b></div>
      <div><span>Washer fluid</span><b class:ok={h.washer_fluid_ok} class:bad={h.washer_fluid_ok === false}>{okLow(h.washer_fluid_ok)}</b></div>
      <div class="w">
        <span>Exterior lights · {h.lights_checked} checked</span>
        {#if h.lights_failed.length}
          <b class="bad">{h.lights_failed.join(', ')}</b>
        {:else}
          <b class="ok">OK</b>
        {/if}
      </div>
      {#if h.tyres_kpa}
        {#each Object.entries(h.tyres_kpa) as [pos, kpa]}
          <div><span class="cap">{words(pos)} tyre</span><b>{kpa}<small>kPa</small></b></div>
        {/each}
      {/if}
    </div>
  {/if}

  <div class="grp"><Icon name="wifi" size={13} />Car</div>
  <div class="kv">
    <div><span>Status</span><b>{sensors.status.online === null ? 'Not reported' : sensors.status.online ? 'Online' : 'Offline'}</b></div>
    <div><span>Usage</span><b class="cap">{sensors.car?.usage ? words(sensors.car.usage) : 'Not reported'}</b></div>
    <div><span>Software</span><b>{sensors.car?.software || 'Not reported'}</b></div>
    <div><span>Model year</span><b>{sensors.car?.year || 'Not reported'}</b></div>
  </div>
{/if}

<style>
  .cap {
    text-transform: capitalize;
  }
  .edit {
    margin-top: 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .timer-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .timer {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--tx2);
  }
  .timer .lbl {
    flex: 1;
  }
  .save {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--goldt);
  }
  .save span {
    flex: 1;
  }
</style>
