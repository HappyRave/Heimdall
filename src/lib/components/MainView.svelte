<script lang="ts">
  import { cubicOut } from 'svelte/easing';
  import { Tween } from 'svelte/motion';
  import { fly } from 'svelte/transition';
  import type { CommandTracker } from '#lib/command-tracker.svelte.ts';
  import { MOTION, justOpened, ms } from '#lib/motion.svelte.ts';
  import { alerts, chargeLine, notices, openWindows, windowsLine } from '#lib/format.ts';
  import type { CarLocation, Heat, Settings, Status } from '#lib/types.ts';
  import ClimateTile from './ClimateTile.svelte';
  import Footer from './Footer.svelte';
  import Icon from './Icon.svelte';
  import LightBar from './LightBar.svelte';
  import MapCanvas from './MapCanvas.svelte';

  let {
    status,
    connecting,
    settings,
    tracker,
    location,
    now,
    onsettings,
    onmap,
  }: {
    status: Status;
    connecting: boolean;
    settings: Settings;
    tracker: CommandTracker;
    location: CarLocation | null | undefined;
    now: number;
    onsettings: (s: Settings) => Promise<boolean>;
    onmap: () => void;
  } = $props();

  let confirmUnlock = $state(false);

  const b = $derived(status.battery);
  const unseen = $derived(connecting || !!status.saved);
  const stale = $derived(unseen || status.online === false);
  const charging = $derived(b?.charging === 'charging' && !stale);
  const lines = $derived(alerts(status));
  const windowsOpen = $derived(openWindows(status).length > 0);
  // Rust adds the seat and wheel heat from settings.
  const startClimate = () => tracker.run('climate', 'climate_start');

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
  const unknown = $derived(unseen ? 'Not read yet' : 'Not reported');
  const lockHint = $derived(tracker.label('lock') ?? (status.locked === null ? unknown : status.locked ? 'Tap to unlock' : 'Tap to lock'));
  const windowsHint = $derived(
    tracker.label('windows') ?? (windowsOpen ? `${windowsLine(status)} · close` : status.windows_closed === null ? unknown : windowsLine(status)),
  );
  const swap = () => ({ y: 4, duration: ms(MOTION.swap), easing: cubicOut });

  async function unlock() {
    confirmUnlock = false;
    await tracker.run('lock', 'unlock');
  }
</script>

{#each notices(status, connecting, now) as { lead, text }}
  <div class="banner info"><span><b>{lead}</b> {text}</span></div>
{/each}

{#if b}
  <div class="hero" class:stale>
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
  <div class="banner warn"><Icon name="warn" /><span>{lines.join(' · ')}</span></div>
{/if}

{#if confirmUnlock}
  <div class="sheet" role="alertdialog" aria-label="Unlock {settings.carName}?">
    <b>Unlock {settings.carName}?</b>
    <span>The car unlocks wherever it is.</span>
    <div>
      <!-- Focus starts on the safe choice, so Enter or Space never unlocks by accident. -->
      <button class="btn ghost" onclick={() => (confirmUnlock = false)} {@attach (el) => el.focus()}>Cancel</button>
      <button class="btn red" onclick={unlock}>Unlock</button>
    </div>
  </div>
{:else}
  <div class="grid" class:connecting>
    <ClimateTile
      {tracker}
      climate={status.climate}
      shown={status.heat}
      preset={settings.heat}
      rearOpen={settings.rearSeatsOpen}
      {stale}
      {connecting}
      onstart={startClimate}
      onstop={() => tracker.run('climate', 'climate_stop')}
      onpreset={(heat: Heat) => onsettings({ ...settings, heat })}
      onrear={() => onsettings({ ...settings, rearSeatsOpen: !settings.rearSeatsOpen })}
    />
    <button
      class="tile"
      class:alert={status.locked === false}
      disabled={tracker.busy('lock') || status.locked === null || connecting}
      onclick={() => (status.locked ? (confirmUnlock = true) : tracker.run('lock', 'lock'))}
    >
      <Icon name={status.locked === false ? 'unlock' : 'lock'} size={18} />
      {#key lockLine}<b in:fly={swap()}>{lockLine}</b>{/key}
      {#key lockHint}<span in:fly={swap()}>{lockHint}</span>{/key}
    </button>
    <button class="tile" disabled={tracker.busy('flash') || connecting} onclick={() => tracker.run('flash', 'flash')}>
      <Icon name="flash" size={18} /><b>Flash</b>
      <span>{tracker.busy('flash') ? 'Sent' : 'Find the car'}</span>
    </button>
    <button
      class="tile"
      class:alert={windowsOpen}
      disabled={tracker.busy('windows') || connecting}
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

<Footer v12ok={status.v12_ok} outside={status.outside_c} push={!location} />

<style>
  .hero {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    margin: 0 0 12px;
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
  .stale .big,
  .stale .side b {
    color: var(--tx2);
  }
  .stale .side {
    color: var(--tx3);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    margin-top: 8px;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 72px;
    text-align: left;
  }
  .tile:hover:not(:disabled) {
    background: var(--tile2);
  }
  .tile:disabled {
    opacity: 1;
  }
  .connecting .tile:disabled {
    opacity: 0.5;
  }
  .tile :global(svg) {
    margin-bottom: 4px;
  }
  .tile b {
    font-weight: 600;
    font-size: 12px;
    color: var(--tx);
    transition: color var(--motion-swap);
  }
  .tile span {
    font-size: 11px;
  }
  .tile.alert {
    border-color: var(--red-line);
    background: var(--red-wash);
    color: var(--redt);
  }
  .tile.alert b {
    color: var(--redt);
  }
  .sheet {
    margin-top: 8px;
    border-radius: var(--radius-lg);
    padding: 10px;
    background: var(--red-wash);
    border: 1px solid var(--red-line);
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
    gap: 6px;
    margin-top: 8px;
    justify-content: flex-end;
  }
</style>
