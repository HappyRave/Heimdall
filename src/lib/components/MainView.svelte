<script lang="ts">
  import { cubicOut } from 'svelte/easing';
  import { Tween } from 'svelte/motion';
  import { fly } from 'svelte/transition';
  import type { CommandTracker } from '$lib/command-tracker.svelte';
  import { MOTION, justOpened, ms } from '$lib/motion.svelte';
  import { alerts, chargeLine, windowsLine } from '$lib/format';
  import type { CarLocation, Heat, Settings, Status } from '$lib/types';
  import ClimateTile from './ClimateTile.svelte';
  import Footer from './Footer.svelte';
  import Icon from './Icon.svelte';
  import LightBar from './LightBar.svelte';
  import MapCanvas from './MapCanvas.svelte';

  let {
    status,
    settings,
    tracker,
    location,
    now,
    onsettings,
    onmap,
  }: {
    status: Status;
    settings: Settings;
    tracker: CommandTracker;
    location: CarLocation | null | undefined;
    now: number;
    onsettings: (s: Settings) => void;
    onmap: () => void;
  } = $props();

  let confirmUnlock = $state(false);

  const b = $derived(status.battery);
  const charging = $derived(b?.charging === 'charging');
  const lines = $derived(alerts(status));
  const windowsOpen = $derived(status.openings.some((o) => o.endsWith('window')));
  function startClimate() {
    const h = settings.heat;
    tracker.run('climate', 'climate_start', { seats: { fl: h.fl, fr: h.fr, rl: h.rl, rr: h.rr }, wheel: h.wheel });
  }

  // Charge and range count to a new value when a refresh changes them, never just because the
  // popup or the tab opened.
  const soc = new Tween(0, { easing: cubicOut });
  const range = new Tween(0, { easing: cubicOut });
  let counted = false;
  $effect.pre(() => {
    if (!b) return;
    const duration = counted && !justOpened() ? ms(MOTION.count) : 0;
    soc.set(b.soc, { duration });
    range.set(b.range_km, { duration });
    counted = true;
  });

  const lockLine = $derived(status.locked === null ? 'Lock' : status.locked ? 'Locked' : 'Unlocked');
  const lockHint = $derived(tracker.label('lock') ?? (status.locked ? 'Tap to unlock' : 'Tap to lock'));
  const windowsHint = $derived(tracker.label('windows') ?? (windowsOpen ? `${windowsLine(status)} · close` : windowsLine(status)));
  const swap = () => ({ y: 4, duration: ms(MOTION.swap), easing: cubicOut });

  async function unlock() {
    confirmUnlock = false;
    await tracker.run('lock', 'unlock');
  }
</script>

{#if b}
  <div class="hero">
    <div class="big">{Math.round(soc.current)}<span>%</span></div>
    <div class="side">
      <b>{Math.round(range.current)} km</b>
      <span class:gold-t={charging}>{#if charging}<Icon name="bolt" size={14} />{/if}{chargeLine(b)}</span>
    </div>
  </div>
  <LightBar soc={Math.round(soc.current)} target={b.target} {charging} />
{:else}
  <p class="empty">The car hasn't reported its battery yet.</p>
{/if}

{#if lines.length}
  <div class="warn"><Icon name="warn" /><span>{lines.join(' · ')}</span></div>
{/if}

{#if confirmUnlock}
  <div class="sheet">
    <b>Unlock {settings.carName}?</b>
    <span>The car unlocks wherever it is.</span>
    <div>
      <button class="btn ghost" onclick={() => (confirmUnlock = false)}>Cancel</button>
      <button class="btn red" onclick={unlock}>Unlock</button>
    </div>
  </div>
{:else}
  <div class="grid">
    <ClimateTile
      {tracker}
      climate={status.climate}
      preset={settings.heat}
      rearOpen={settings.rearSeatsOpen}
      busy={tracker.label('climate')}
      onstart={startClimate}
      onstop={() => tracker.run('climate', 'climate_stop')}
      onpreset={(heat: Heat) => onsettings({ ...settings, heat })}
      onrear={() => onsettings({ ...settings, rearSeatsOpen: !settings.rearSeatsOpen })}
    />
    <button
      class="tile"
      class:alert={status.locked === false}
      disabled={!!tracker.pending.lock || status.locked === null}
      onclick={() => (status.locked ? (confirmUnlock = true) : tracker.run('lock', 'lock'))}
    >
      <Icon name={status.locked === false ? 'unlock' : 'lock'} size={18} />
      {#key lockLine}<b in:fly={swap()}>{lockLine}</b>{/key}
      {#key lockHint}<span in:fly={swap()}>{lockHint}</span>{/key}
    </button>
    <button class="tile" disabled={!!tracker.pending.flash} onclick={() => tracker.run('flash', 'flash')}>
      <Icon name="flash" size={18} /><b>Flash</b>
      <span>{tracker.pending.flash ? 'Sent' : 'Find the car'}</span>
    </button>
    <button
      class="tile"
      class:alert={windowsOpen}
      disabled={!!tracker.pending.windows}
      onclick={() => tracker.run('windows', 'close_windows')}
    >
      <Icon name="win" size={18} /><b>Windows</b>
      {#key windowsHint}<span in:fly={swap()}>{windowsHint}</span>{/key}
    </button>
  </div>
{/if}

{#if location}
  <MapCanvas {location} {now} onopen={onmap} />
{/if}

<Footer v12ok={status.v12_ok} outside={status.outside_c} />

<style>
  .hero {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    margin: 18px 0 12px;
  }
  .big {
    font: 300 66px/0.85 var(--num);
    letter-spacing: -0.01em;
  }
  .big span {
    font-size: 24px;
    color: var(--tx2);
    margin-left: 2px;
  }
  .side {
    text-align: right;
    color: var(--tx2);
    font-size: 12px;
  }
  .side b {
    display: block;
    font: 400 20px var(--num);
    color: var(--tx);
    margin-bottom: 2px;
  }
  .side span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .empty {
    color: var(--tx2);
    margin: 18px 0 6px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    margin-top: 14px;
  }
  .tile {
    background: var(--tile);
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 72px;
    text-align: left;
    color: var(--tx2);
  }
  .tile:hover:not(:disabled) {
    background: var(--tile2);
  }
  @media (prefers-reduced-motion: no-preference) {
    .tile,
    .tile b {
      transition:
        background 260ms,
        border-color 260ms,
        color 260ms;
    }
  }
  .tile:disabled {
    opacity: 1;
  }
  .tile :global(svg) {
    margin-bottom: 4px;
  }
  .tile b {
    font-weight: 600;
    font-size: 12px;
    color: var(--tx);
  }
  .tile span {
    font-size: 11px;
  }
  .tile.alert {
    border-color: rgba(255, 79, 69, 0.45);
    background: rgba(255, 79, 69, 0.08);
    color: var(--redt);
  }
  .tile.alert b {
    color: var(--redt);
  }
  .sheet {
    margin-top: 14px;
    border-radius: 8px;
    padding: 14px;
    background: rgba(255, 79, 69, 0.07);
    border: 1px solid rgba(255, 79, 69, 0.35);
  }
  .sheet b {
    display: block;
    font-size: 14px;
    margin-bottom: 4px;
  }
  .sheet span {
    color: var(--tx2);
    font-size: 12px;
  }
  .sheet div {
    display: flex;
    gap: 8px;
    margin-top: 12px;
    justify-content: flex-end;
  }
</style>
