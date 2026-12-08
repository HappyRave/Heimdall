<script lang="ts">
  import type { IconName } from '#lib/icons.ts';
  import Icon from './Icon.svelte';

  let {
    label,
    level,
    disabled,
    icon = 'seat',
    onclick,
  }: { label: string; level: number; disabled: boolean; icon?: IconName; onclick: () => void } = $props();
</script>

<button class="chip" class:on={level > 0} {disabled} {onclick} aria-label="{label}, heat {level} of 3" title="Tap to change the heat level">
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
    background: var(--gold-soft);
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
