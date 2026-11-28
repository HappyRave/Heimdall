<script lang="ts">
  import { climateLine } from '$lib/format';
  import { shownHeat } from '$lib/heat';
  import { MOTION, ms } from '$lib/motion.svelte';
  import { slide } from 'svelte/transition';
  import type { Climate, Heat } from '$lib/types';
  import type { CommandTracker } from '$lib/command-tracker.svelte';
  import HeatChip from './HeatChip.svelte';
  import Icon from './Icon.svelte';
  import TimerRow from './TimerRow.svelte';

  let {
    tracker,
    climate,
    preset,
    rearOpen,
    busy,
    onstart,
    onstop,
    onpreset,
    onrear,
  }: {
    tracker: CommandTracker;
    climate: Climate | null;
    preset: Heat;
    rearOpen: boolean;
    busy: string | null;
    onstart: () => void;
    onstop: () => void;
    onpreset: (h: Heat) => void;
    onrear: () => void;
  } = $props();

  const active = $derived(!!climate && (climate.running || climate.starting));
  const shown = $derived(shownHeat(climate, preset));
  const cycle = (key: keyof Heat) => onpreset({ ...preset, [key]: (preset[key] + 1) % 4 });
</script>

<div class="tile wide" class:on={active || busy}>
  <Icon name="fan" size={18} />
  <div>
    <b>Climate</b><br />
    <span>{busy ?? climateLine(climate)}{#if busy}<span class="dots"><b></b><b></b><b></b></span>{/if}</span>
  </div>
  {#if active}
    <button class="btn" onclick={onstop} disabled={!!busy}>Stop</button>
  {:else}
    <button class="btn gold" onclick={onstart} disabled={!!busy || !climate}>Start</button>
  {/if}
  <div class="chips">
    <HeatChip label="Left" level={shown.fl} disabled={active} onclick={() => cycle('fl')} />
    <HeatChip label="Right" level={shown.fr} disabled={active} onclick={() => cycle('fr')} />
    <HeatChip label="Wheel" icon="wheel" level={shown.wheel} disabled={active} onclick={() => cycle('wheel')} />
    <button class="chip more" class:open={rearOpen} onclick={onrear} title="Rear seats and timer" aria-label="Rear seats and timer"><Icon name="down" size={14} /></button>
  </div>
  {#if rearOpen}
    <div class="more" transition:slide={{ duration: ms(MOTION.fold) }}>
      <div class="chips rear">
        <HeatChip label="Rear left" level={shown.rl} disabled={active} onclick={() => cycle('rl')} />
        <HeatChip label="Rear right" level={shown.rr} disabled={active} onclick={() => cycle('rr')} />
      </div>
      <TimerRow {tracker} />
    </div>
  {/if}
</div>

<style>
  .tile {
    background: var(--tile);
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 10px;
    grid-column: span 3;
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    column-gap: 10px;
    row-gap: 8px;
    color: var(--tx2);
  }
  .tile.on {
    border-color: rgba(214, 161, 75, 0.45);
    background: rgba(214, 161, 75, 0.1);
    color: var(--goldt);
  }
  b {
    font-weight: 600;
    font-size: 12px;
    color: var(--tx);
  }
  span {
    color: var(--tx2);
    font-size: 11px;
  }
  .chips {
    grid-column: 1 / -1;
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .more {
    grid-column: 1 / -1;
    margin-top: -2px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .chips.rear {
    padding-top: 8px;
    border-top: 1px dashed var(--line);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 26px;
    padding: 0 7px;
    border-radius: 13px;
    background: var(--tile);
    color: var(--tx2);
    font-size: 11px;
    font-weight: 600;
  }
  .chip.more {
    margin-left: auto;
    width: 26px;
    padding: 0;
    justify-content: center;
  }
  .chip.more.open :global(svg) {
    transform: rotate(180deg);
  }
  @media (prefers-reduced-motion: no-preference) {
    .chip.more :global(svg) {
      transition: transform 240ms cubic-bezier(0.2, 0.8, 0.2, 1);
    }
    .tile {
      transition:
        background 260ms,
        border-color 260ms,
        color 260ms;
    }
  }
  .dots {
    display: inline-flex;
    gap: 3px;
    margin-left: 4px;
  }
  .dots b {
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--gold);
    animation: blink 1.2s infinite;
  }
  .dots b:nth-child(2) {
    animation-delay: 0.2s;
  }
  .dots b:nth-child(3) {
    animation-delay: 0.4s;
  }
  @keyframes blink {
    0%,
    100% {
      opacity: 0.2;
    }
    40% {
      opacity: 1;
    }
  }
</style>
