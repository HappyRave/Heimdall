<script lang="ts">
  import { oneDecimal } from '#lib/format.ts';
  import Icon from './Icon.svelte';

  let { v12ok, outside, push = true }: { v12ok: boolean | null; outside: number | null; push?: boolean } = $props();
</script>

<div class="push" class:tight={!push}></div>
<div class="ft">
  {#if v12ok !== null}
    <span class:bad={!v12ok}><Icon name="batt" size={13} />12V {v12ok ? 'ok' : 'low'}</span>
  {/if}
  {#if outside !== null}
    <span><Icon name="therm" size={13} />{oneDecimal(outside)}° outside</span>
  {/if}
</div>

<style>
  /* Keeps the footer at the bottom of a page with room to spare. */
  .push {
    flex: 1 0 12px;
  }
  .push.tight {
    flex: 0 0 12px;
  }
  .ft {
    display: flex;
    gap: 14px;
    font-size: 11px;
    color: var(--tx3);
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .bad {
    color: var(--redt);
  }
</style>
