<script lang="ts">
  import { agoLower } from '#lib/format.ts';
  import type { Notifications, Settings, Theme, TrayIcon, UpdateState } from '#lib/types.ts';
  import Icon from './Icon.svelte';
  import Toggle from './Toggle.svelte';

  let {
    settings,
    email,
    version,
    update,
    now,
    onsave,
    onsignout,
    oncheckupdate,
    oninstallupdate,
    onopenlogs,
  }: {
    settings: Settings;
    email: string | null;
    version: string;
    update: UpdateState;
    now: number;
    onsave: (s: Settings) => Promise<boolean>;
    onsignout: () => void;
    oncheckupdate: () => void;
    oninstallupdate: () => void;
    onopenlogs: () => void;
  } = $props();

  const CHOICES: [number | null, string][] = [
    [null, 'Manual'],
    [60, '60 min'],
    [30, '30 min'],
    [10, '10 min'],
  ];

  const THEMES: [Theme, string][] = [
    ['system', 'System'],
    ['light', 'Light'],
    ['dark', 'Dark'],
  ];

  const TRAY_ICONS: [TrayIcon, string][] = [
    ['ring', 'Ring'],
    ['heimdall', 'Heimdall'],
    ['polestar', 'Polestar'],
  ];

  const NOTIFY: [keyof Notifications, string, string][] = [
    ['chargeDone', 'Charging finished', 'Reached your limit, or full'],
    ['chargeStopped', 'Charging stopped early', 'Unplugged or a charger fault'],
    ['leftOpen', 'Left unlocked or open', 'Parked for 10 min with the car unlocked, or a door or window open'],
    ['health', 'Car health', '12V low, service due, fluid or bulb warnings'],
    ['climateReady', 'Climate on', 'When climate starts, from the app or a timer'],
    ['appUpdate', 'App updates', 'When a new version of Heimdall is ready'],
  ];

  function rename(input: HTMLInputElement) {
    const name = input.value.trim();
    if (!name) input.value = settings.carName;
    else if (name !== settings.carName) onsave({ ...settings, carName: name });
  }

  // A value Rust refuses snaps back to the saved one.
  async function setNumber(input: HTMLInputElement, next: Settings, saved: number | null) {
    if (!(await onsave(next))) input.value = saved === null ? '' : String(saved);
  }

  const setCapacity = (input: HTMLInputElement) => setNumber(input, { ...settings, capacityKwh: input.valueAsNumber }, settings.capacityKwh);

  const setPrice = (input: HTMLInputElement) =>
    setNumber(input, { ...settings, pricePerKwh: input.value === '' ? null : input.valueAsNumber }, settings.pricePerKwh);
</script>

<div class="row block first">
  <div class="t">Car name</div>
  <input
    class="field name"
    aria-label="Car name"
    value={settings.carName}
    maxlength="40"
    onblur={(e) => rename(e.currentTarget)}
    onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
  />
</div>
<div class="row block">
  <div class="t">Auto refresh</div>
  <div class="seg">
    {#each CHOICES as [minutes, label]}
      <button class:on={settings.refreshMinutes === minutes} aria-pressed={settings.refreshMinutes === minutes} onclick={() => onsave({ ...settings, refreshMinutes: minutes })}>{label}</button>
    {/each}
  </div>
</div>
<div class="row">
  <div class="t">Live while charging<span>Keeps a live connection only while the car charges.</span></div>
  <Toggle label="Live while charging" on={settings.liveWhileCharging} onchange={(v) => onsave({ ...settings, liveWhileCharging: v })} />
</div>
<div class="row">
  <div class="t">Start with Windows</div>
  <Toggle label="Start with Windows" on={settings.startWithWindows} onchange={(v) => onsave({ ...settings, startWithWindows: v })} />
</div>
<div class="row">
  <div class="t">Polestar ID<span>{email ?? 'Signed in'}</span></div>
  <button class="btn ghost" onclick={onsignout}>Sign out</button>
</div>

<div class="grp"><Icon name="bell" size={13} />Notifications</div>
{#each NOTIFY as [key, title, sub]}
  <div class="row">
    <div class="t">{title}<span>{sub}</span></div>
    <Toggle label={title} on={settings.notify[key]} onchange={(v) => onsave({ ...settings, notify: { ...settings.notify, [key]: v } })} />
  </div>
{/each}

<div class="grp"><Icon name="chart" size={13} />Energy</div>
<div class="row">
  <div class="t">Usable capacity<span>Turns % into kWh in History.</span></div>
  <label class="num">
    <input class="field sm" type="number" aria-label="Usable capacity in kWh" min="10" max="200" step="0.5" value={settings.capacityKwh} onchange={(e) => setCapacity(e.currentTarget)} />kWh
  </label>
</div>
<div class="row">
  <div class="t">Price<span>For costs in History; leave empty to hide them.</span></div>
  <label class="num">
    <input class="field sm" type="number" aria-label="Price per kWh in euros" min="0" max="10" step="0.01" value={settings.pricePerKwh ?? ''} onchange={(e) => setPrice(e.currentTarget)} />€/kWh
  </label>
</div>
<div class="row">
  <div class="t">Trip weather<span>Asks Open-Meteo, from where each trip started, rounded to about 10 km.</span></div>
  <Toggle label="Trip weather" on={settings.tripWeather} onchange={(v) => onsave({ ...settings, tripWeather: v })} />
</div>

<div class="grp"><Icon name="contrast" size={13} />Appearance</div>
<div class="row block">
  <div class="t">Theme</div>
  <div class="seg">
    {#each THEMES as [value, label]}
      <button class:on={settings.theme === value} aria-pressed={settings.theme === value} onclick={() => onsave({ ...settings, theme: value })}>{label}</button>
    {/each}
  </div>
</div>
<div class="row block">
  <div class="t">Tray icon</div>
  <div class="seg icon-seg">
    {#each TRAY_ICONS as [value, label]}
      <button class:on={settings.trayIcon === value} aria-pressed={settings.trayIcon === value} onclick={() => onsave({ ...settings, trayIcon: value })}>
        <svg class="tray-prev" viewBox="0 0 16 16" width="15" height="15" aria-hidden="true">
          {#if value === 'ring' || value === 'heimdall'}
            <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="2" opacity="0.25" />
            <path d="M8 2a6 6 0 1 1-6 6" fill="none" stroke="currentColor" stroke-width="2" />
            {#if value === 'heimdall'}
              <polygon points="8,4.2 8.95,7.05 11.8,8 8.95,8.95 8,11.8 7.05,8.95 4.2,8 7.05,7.05" fill="currentColor" />
              <circle cx="8" cy="8" r="0.65" fill="var(--gold)" />
            {/if}
          {:else}
            <polygon points="8.5,1 8.24,1.35 8.24,7.76 14.65,7.76 15,7.5 9.55,6.45" fill="currentColor" />
            <polygon points="7.5,15 7.76,14.65 7.76,8.24 1.35,8.24 1,8.5 6.45,9.55" fill="currentColor" />
          {/if}
        </svg>
        <span>{label}</span>
      </button>
    {/each}
  </div>
</div>
<div class="row">
  <div class="t">Transparency</div>
  <Toggle
    label="Transparency"
    on={settings.transparent}
    onchange={(v) => onsave({ ...settings, transparent: v })}
  />
</div>

<div class="grp"><Icon name="download" size={13} />About</div>
<div class="row">
  <div class="t">
    Heimdall v{version}
    <span>
      {#if update.state === 'checking'}Checking…
      {:else if update.state === 'available'}v{update.version} available
      {:else if update.state === 'downloading'}Downloading{update.percent === null ? '…' : ` (${update.percent}%)`}
      {:else if update.state === 'upToDate'}Up to date · {agoLower(update.checkedAt, now)}
      {:else if update.state === 'error'}{update.message}
      {:else}Not checked yet
      {/if}
    </span>
  </div>
  {#if update.state === 'available'}
    <button class="btn gold" onclick={oninstallupdate}>Install v{update.version}</button>
  {:else}
    <button
      class="btn ghost"
      disabled={update.state === 'checking' || update.state === 'downloading'}
      onclick={oncheckupdate}
    >
      {update.state === 'checking' ? 'Checking…' : update.state === 'downloading' ? 'Downloading…' : 'Check for updates'}
    </button>
  {/if}
</div>
<div class="row">
  <div class="t">Check automatically</div>
  <Toggle
    label="Check automatically"
    on={settings.autoCheckUpdates}
    onchange={(v) => onsave({ ...settings, autoCheckUpdates: v })}
  />
</div>
<div class="row">
  <div class="t">Logs<span>What went wrong and when. They stay on this PC.</span></div>
  <button class="btn ghost" onclick={onopenlogs}>Open logs</button>
</div>

<style>
  .row {
    padding: 10px 0;
    border-top: 1px solid var(--line);
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .row.first {
    border-top: 0;
    padding-top: 0;
  }
  .row:has(+ .grp),
  .row:last-child {
    padding-bottom: 0;
  }
  .row.block {
    display: block;
  }
  .t {
    flex: 1;
    min-width: 0;
  }
  .t span {
    display: block;
    color: var(--tx2);
    font-size: 11px;
  }
  .name {
    margin-top: 6px;
    width: 100%;
    height: 32px;
    padding: 0 10px;
  }
  .seg {
    margin-top: 6px;
  }
  .seg button {
    flex: 1;
    padding: 5px 0;
    font-size: 12px;
    font-weight: 600;
  }
  .seg button.on {
    background: var(--gold);
    color: var(--on-gold);
  }
  .seg.icon-seg button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  .tray-prev {
    flex: none;
  }
  .grp + .row {
    border-top: 0;
    padding-top: 0;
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
    text-align: right;
  }
</style>
