<script lang="ts">
  let {
    label,
    on,
    disabled = false,
    onchange,
  }: { label: string; on: boolean; disabled?: boolean; onchange: (v: boolean) => void } = $props();
</script>

<button class="tog" class:on role="switch" aria-checked={on} aria-label={label} {disabled} onclick={() => onchange(!on)}></button>

<style>
  .tog {
    width: 34px;
    height: 18px;
    border-radius: 9px;
    background: var(--tile2);
    position: relative;
    flex: none;
  }
  .tog::after {
    content: '';
    position: absolute;
    top: 3px;
    left: 3px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--tx2);
    transition: left var(--motion-toggle);
  }
  .tog.on {
    background: var(--gold);
  }
  .tog.on::after {
    left: 19px;
    background: var(--on-gold);
  }
</style>
