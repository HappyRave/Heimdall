<script lang="ts">
  import { LOW_SOC } from '$lib/format';

  let { soc, target, charging }: { soc: number; target: number | null; charging: boolean } = $props();

  const SEGMENTS = 48;
  const lit = $derived(Math.round((soc / 100) * SEGMENTS));
  const goal = $derived(target === null ? lit : Math.round((target / 100) * SEGMENTS));
</script>

<div class="lbar" class:chg={charging} class:low={!charging && soc <= LOW_SOC}>
  {#each { length: SEGMENTS } as _, k}
    {@const sweep = charging && k >= lit && k < goal}
    <i class:on={k < lit} class:sw={sweep} style:animation-delay={sweep ? `${(k - lit) * 60}ms` : null}></i>
  {/each}
  {#if target !== null}
    <span class="tg" style:left="{target}%"></span>
  {/if}
</div>

<style>
  .lbar {
    display: flex;
    gap: 2px;
    height: 12px;
    position: relative;
  }
  i {
    flex: 1;
    border-radius: 1px;
    background: var(--seg);
  }
  i.on {
    background: var(--segon);
    box-shadow: var(--segglow);
  }
  .low i.on {
    background: var(--red);
    box-shadow: 0 0 9px rgba(255, 79, 69, 0.6);
  }
  .chg i.on {
    background: var(--segchg);
    box-shadow: 0 0 7px rgba(214, 161, 75, 0.5);
  }
  i.sw {
    animation: sweep 2.4s infinite;
  }
  @keyframes sweep {
    0%,
    100% {
      background: rgba(214, 161, 75, 0.14);
      box-shadow: none;
    }
    20% {
      background: var(--gold);
      box-shadow: 0 0 9px rgba(214, 161, 75, 0.8);
    }
    45% {
      background: rgba(214, 161, 75, 0.14);
    }
  }
  .tg {
    position: absolute;
    top: -4px;
    bottom: -4px;
    width: 2px;
    margin-left: -1px;
    background: var(--tx2);
    border-radius: 1px;
  }
  .chg .tg {
    background: var(--gold);
  }
</style>
