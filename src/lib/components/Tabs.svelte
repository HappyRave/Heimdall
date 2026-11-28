<script lang="ts">
  import type { IconName } from '$lib/icons';
  import type { View } from '$lib/types';
  import Icon from './Icon.svelte';

  let { view, busy, onview }: { view: View; busy: View | null; onview: (v: View) => void } = $props();

  const TABS: [View, IconName, string][] = [
    ['main', 'car', 'Car'],
    ['map', 'map', 'Map'],
    ['history', 'chart', 'History'],
    ['sensors', 'gauge', 'Sensors'],
  ];
  // Settings has no tab: the highlight fades out where it was.
  const at = $derived(TABS.findIndex(([v]) => v === view));
  let last = $state(0);
  $effect(() => {
    if (at >= 0) last = at;
  });
</script>

<nav class="tabs">
  <span class="pill" class:gone={at < 0} style:transform="translateX(calc({at < 0 ? last : at} * (100% + 2px)))"></span>
  {#each TABS as [v, icon, label]}
    <button class:on={view === v} class:busy={busy === v} onclick={() => onview(v)}><Icon name={icon} size={14} />{label}</button>
  {/each}
</nav>

<style>
  .tabs {
    display: flex;
    gap: 2px;
    background: var(--tile);
    border-radius: 7px;
    padding: 2px;
    margin-top: 10px;
    position: relative;
  }
  .pill {
    position: absolute;
    top: 2px;
    bottom: 2px;
    left: 2px;
    width: calc((100% - 10px) / 4);
    border-radius: 5px;
    background: var(--tile2);
  }
  .pill.gone {
    opacity: 0;
  }
  @media (prefers-reduced-motion: no-preference) {
    .pill {
      transition:
        transform 240ms cubic-bezier(0.2, 0.8, 0.2, 1),
        opacity 160ms;
    }
    button {
      transition: color 200ms;
    }
  }
  button {
    position: relative;
    flex: 1;
    padding: 5px 0;
    border-radius: 5px;
    font-size: 12px;
    font-weight: 600;
    color: var(--tx2);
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
