<script lang="ts">
  let { on, disabled = false, onchange }: { on: boolean; disabled?: boolean; onchange: (v: boolean) => void } = $props();
</script>

<button class="tog" class:on role="switch" aria-checked={on} {disabled} onclick={() => onchange(!on)} aria-label="Toggle"></button>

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
    transition: left 0.15s;
  }
  .tog.on {
    background: var(--gold);
  }
  .tog.on::after {
    left: 19px;
    background: #1d160a;
  }
</style>
