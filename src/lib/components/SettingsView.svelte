<script lang="ts">
  import type { Notify, Settings } from '$lib/types';
  import Icon from './Icon.svelte';
  import Toggle from './Toggle.svelte';

  let {
    settings,
    email,
    onsave,
    onsignout,
  }: { settings: Settings; email: string | null; onsave: (s: Settings) => void; onsignout: () => void } = $props();

  const CHOICES: [number | null, string][] = [
    [null, 'Never'],
    [60, '60 min'],
    [30, '30 min'],
    [10, '10 min'],
  ];

  const NOTIFY: [keyof Notify, string, string][] = [
    ['chargeDone', 'Charging finished', 'Reached your limit, or full'],
    ['chargeStopped', 'Charging stopped early', 'Unplugged or a charger fault'],
    ['leftOpen', 'Left unlocked or open', 'Parked for 10 min with the car unlocked, or a door or window open'],
    ['health', 'Car health', '12V low, service due, fluid or bulb warnings'],
    ['climateReady', 'Climate on', 'When climate starts, from the app or a timer'],
  ];

  function rename(value: string) {
    const name = value.trim();
    if (name && name !== settings.carName) onsave({ ...settings, carName: name });
  }

  // Invalid entries snap back to the saved value instead of being sent.
  function setCapacity(input: HTMLInputElement) {
    const v = Number(input.value);
    if (input.value !== '' && v >= 10 && v <= 200) onsave({ ...settings, capacityKwh: v });
    else input.value = String(settings.capacityKwh);
  }

  function setPrice(input: HTMLInputElement) {
    if (input.value === '') return onsave({ ...settings, pricePerKwh: null });
    const v = Number(input.value);
    if (v >= 0 && v <= 10) onsave({ ...settings, pricePerKwh: v });
    else input.value = settings.pricePerKwh === null ? '' : String(settings.pricePerKwh);
  }
</script>

<div class="row block first">
  <div class="t">Car name</div>
  <input
    class="fld"
    value={settings.carName}
    maxlength="40"
    onblur={(e) => rename(e.currentTarget.value)}
    onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
  />
</div>
<div class="row block">
  <div class="t">Auto refresh<span>The refresh button always works.</span></div>
  <div class="seg">
    {#each CHOICES as [minutes, label]}
      <button class:on={settings.refreshMinutes === minutes} onclick={() => onsave({ ...settings, refreshMinutes: minutes })}>{label}</button>
    {/each}
  </div>
</div>
<div class="row">
  <div class="t">Live while charging<span>Keeps a live connection only while the car charges.</span></div>
  <Toggle on={settings.liveWhileCharging} onchange={(v) => onsave({ ...settings, liveWhileCharging: v })} />
</div>
<div class="row">
  <div class="t">Start with Windows</div>
  <Toggle on={settings.startWithWindows} onchange={(v) => onsave({ ...settings, startWithWindows: v })} />
</div>
<div class="row">
  <div class="t">Polestar ID<span>{email ?? 'Signed in'}</span></div>
  <button class="btn ghost" onclick={onsignout}>Sign out</button>
</div>

<div class="grp"><Icon name="bell" size={13} />Notifications</div>
{#each NOTIFY as [key, title, sub]}
  <div class="row">
    <div class="t">{title}<span>{sub}</span></div>
    <Toggle on={settings.notify[key]} onchange={(v) => onsave({ ...settings, notify: { ...settings.notify, [key]: v } })} />
  </div>
{/each}

<div class="grp"><Icon name="chart" size={13} />Energy</div>
<div class="row">
  <div class="t">Usable capacity<span>Turns % into kWh in History.</span></div>
  <label class="num">
    <input type="number" min="10" max="200" step="0.5" value={settings.capacityKwh} onchange={(e) => setCapacity(e.currentTarget)} />kWh
  </label>
</div>
<div class="row">
  <div class="t">Price<span>For costs in History; leave empty to hide them.</span></div>
  <label class="num">
    <input type="number" min="0" max="10" step="0.01" value={settings.pricePerKwh ?? ''} onchange={(e) => setPrice(e.currentTarget)} />€/kWh
  </label>
</div>

<style>
  .row {
    padding: 11px 0;
    border-top: 1px solid var(--line);
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .row.first {
    border-top: 0;
    padding-top: 14px;
  }
  .row.block {
    display: block;
  }
  .t {
    flex: 1;
  }
  .t span {
    display: block;
    color: var(--tx2);
    font-size: 11px;
  }
  .fld {
    margin-top: 6px;
    width: 100%;
    height: 32px;
    border-radius: 6px;
    background: var(--tile);
    border: 1px solid var(--line);
    padding: 0 10px;
    outline: none;
  }
  .fld:focus {
    border-color: var(--gold);
  }
  .seg {
    display: flex;
    background: var(--tile);
    border-radius: 6px;
    padding: 2px;
    margin-top: 8px;
  }
  .seg button {
    flex: 1;
    padding: 5px 0;
    border-radius: 4px;
    font-size: 12px;
    font-weight: 600;
    color: var(--tx2);
  }
  .seg button.on {
    background: var(--gold);
    color: #1d160a;
  }
  .grp + .row {
    border-top: 0;
  }
  .num {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--tx2);
  }
  .num input {
    width: 64px;
    height: 28px;
    border-radius: 6px;
    background: var(--tile);
    border: 1px solid var(--line);
    padding: 0 8px;
    font: 400 13px var(--num);
    text-align: right;
    outline: none;
  }
  .num input:focus {
    border-color: var(--gold);
  }
</style>
