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
</script>

<nav class="tabs">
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
  }
  button {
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
    background: var(--tile2);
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
