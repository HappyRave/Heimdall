<script lang="ts">
  import { icons, type IconName } from '#lib/icons.ts';

  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg class="i" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">{@html icons[name]}</svg>

<style>
  .i {
    stroke: currentColor;
    fill: none;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
  }
</style>
