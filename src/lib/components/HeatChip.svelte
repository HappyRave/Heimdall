<script lang="ts">
  import type { IconName } from '$lib/icons';
  import Icon from './Icon.svelte';

  let {
    label,
    level,
    disabled,
    icon = 'seat',
    onclick,
  }: { label: string; level: number; disabled: boolean; icon?: IconName; onclick: () => void } = $props();
</script>

<button class="chip" class:on={level > 0} {disabled} {onclick} title="Tap to change the heat level">
  <Icon name={icon} size={14} />{label}
  <i class="lv">
    {#each [1, 2, 3] as n}<b class:on={n <= level}></b>{/each}
  </i>
</button>

<style>
  .chip:disabled {
    opacity: 1;
  }
  .chip.on {
    color: var(--tx);
    background: rgba(214, 161, 75, 0.16);
  }
  .lv {
    display: inline-flex;
    gap: 1.5px;
  }
  .lv b {
    width: 2.5px;
    height: 8px;
    border-radius: 1px;
    background: var(--tile2);
  }
  .lv b.on {
    background: var(--gold);
  }
</style>
