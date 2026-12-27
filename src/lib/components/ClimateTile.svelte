<script lang="ts">
  import { climateLine } from '#lib/format.ts';
  import { MOTION, ms } from '#lib/motion.svelte.ts';
  import { slide } from 'svelte/transition';
  import type { Climate, Heat } from '#lib/types.ts';
  import type { CommandTracker } from '#lib/command-tracker.svelte.ts';
  import HeatChip from './HeatChip.svelte';
  import Icon from './Icon.svelte';
  import TimerRow from './TimerRow.svelte';

  let {
    tracker,
    climate,
    shown,
    preset,
    rearOpen,
    stale = false,
    connecting = false,
    onstart,
    onstop,
    onpreset,
    onrear,
  }: {
    tracker: CommandTracker;
    climate: Climate | null;
    /** The heat levels the chips show. */
    shown: Heat;
    /** The levels the next start uses, which the chips change. */
    preset: Heat;
    rearOpen: boolean;
    /** The car may not hear a command. */
    stale?: boolean;
    /** No command can be sent yet. */
    connecting?: boolean;
    onstart: () => void;
    onstop: () => void;
    onpreset: (h: Heat) => void;
    onrear: () => void;
  } = $props();

  const busy = $derived(tracker.label('climate'));
  const active = $derived(!!climate && (climate.running || climate.starting));
  const cycle = (key: keyof Heat) => onpreset({ ...preset, [key]: (preset[key] + 1) % 4 });
</script>

<div class="tile wide" class:on={active || busy}>
  <Icon name="fan" size={18} />
  <div>
    <b>Climate</b><br />
    <span>{busy ?? climateLine(climate)}{#if busy}<span class="dots"><b></b><b></b><b></b></span>{/if}</span>
  </div>
  {#if active}
    <button class="btn" onclick={onstop} disabled={!!busy || connecting}>Stop</button>
  {:else}
    <button class="btn" class:gold={!stale} class:outline={stale} onclick={onstart} disabled={!!busy || !climate || connecting}>Start</button>
  {/if}
  <div class="foot">
    <div class="chips">
      <HeatChip label="Left" level={shown.fl} disabled={active} onclick={() => cycle('fl')} />
      <HeatChip label="Right" level={shown.fr} disabled={active} onclick={() => cycle('fr')} />
      <HeatChip label="Wheel" icon="wheel" level={shown.wheel} disabled={active} onclick={() => cycle('wheel')} />
      <button class="chip more" class:open={rearOpen} onclick={onrear} title="Rear seats and timer" aria-label="Rear seats and timer"><Icon name="down" size={14} /></button>
    </div>
    {#if rearOpen}
      <div class="rear-panel" transition:slide={{ duration: ms(MOTION.fold) }}>
        <div class="chips rear">
          <HeatChip label="Rear left" level={shown.rl} disabled={active} onclick={() => cycle('rl')} />
          <HeatChip label="Rear right" level={shown.rr} disabled={active} onclick={() => cycle('rr')} />
        </div>
        {#if !connecting}<TimerRow {tracker} />{/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .tile {
    grid-column: span 3;
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    column-gap: 10px;
    row-gap: 8px;
  }
  .tile.on {
    border-color: var(--gold-line);
    background: var(--gold-wash);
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
  .foot {
    grid-column: 1 / -1;
  }
  .chips {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .rear-panel {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 8px;
  }
  .chips.rear {
    padding-top: 8px;
    border-top: 1px dashed var(--line);
  }
  .chip.more {
    margin-left: auto;
    width: 26px;
    padding: 0;
    justify-content: center;
  }
  .chip.more :global(svg) {
    transition: transform var(--motion-fold) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .chip.more.open :global(svg) {
    transform: rotate(180deg);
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
