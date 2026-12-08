<script lang="ts">
  import type { IconName } from '#lib/icons.ts';
  import type { View } from '#lib/types.ts';
  import Icon from './Icon.svelte';

  let { view, busy, onview }: { view: View; busy: View | null; onview: (v: View) => void } = $props();

  const TABS: [View, IconName, string][] = [
    ['main', 'car', 'Car'],
    ['map', 'map', 'Map'],
    ['history', 'chart', 'History'],
    ['sensors', 'gauge', 'Sensors'],
  ];
  const at = $derived(TABS.findIndex(([v]) => v === view));
  // Settings has no tab: the highlight fades out where it was.
  let last = 0;
  const shown = $derived.by(() => {
    if (at >= 0) last = at;
    return last;
  });
</script>

<nav class="seg tabs" style:--tabs={TABS.length}>
  <span class="pill" class:gone={at < 0} style:transform="translateX(calc({shown} * (100% + 2px)))"></span>
  {#each TABS as [v, icon, label]}
    <button class:on={view === v} class:busy={busy === v} aria-current={view === v ? 'page' : undefined} aria-busy={busy === v} onclick={() => onview(v)}><Icon name={icon} size={14} />{label}</button>
  {/each}
</nav>

<style>
  .tabs {
    margin-top: 10px;
    position: relative;
  }
  /* One tab wide: the row less its padding and the gaps between tabs. */
  .pill {
    position: absolute;
    top: 2px;
    bottom: 2px;
    left: 2px;
    width: calc((100% - 4px - (var(--tabs) - 1) * 2px) / var(--tabs));
    border-radius: 4px;
    background: var(--tile2);
    transition:
      transform var(--motion-pill) cubic-bezier(0.2, 0.8, 0.2, 1),
      opacity var(--motion-pill);
  }
  .pill.gone {
    opacity: 0;
  }
  button {
    transition: color var(--motion-pill);
    position: relative;
    flex: 1;
    padding: 5px 0;
    font-size: 12px;
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
  }
  button:hover {
    color: var(--tx);
  }
  button.on {
    color: var(--tx);
  }
  button.busy {
    animation: pulse 1s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
</style>
