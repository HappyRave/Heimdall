<script lang="ts">
  import { LOW_SOC } from '$lib/format';
  import { fitBar } from '$lib/lightbar';
  import { MOTION, justOpened, ms, popup } from '$lib/motion.svelte';

  let { soc, target, charging }: { soc: number; target: number | null; charging: boolean } = $props();

  // One segment per 2 %.
  const SEGMENTS = 50;
  let width = $state(308);
  let dpr = $state(window.devicePixelRatio);
  const fit = $derived(fitBar(width, dpr, SEGMENTS));
  const lit = $derived(Math.round((soc / 100) * SEGMENTS));
  const goal = $derived(target === null ? lit : Math.round((target / 100) * SEGMENTS));
  let bar: HTMLElement;

  // As the popup opens, the lit segments wake up left to right.
  $effect(() => {
    void popup.openedAt;
    if (!justOpened() || ms(1) === 0) return;
    bar.querySelectorAll('i.on').forEach((seg, k) =>
      seg.animate([{ opacity: 0.12 }, { opacity: 1 }], {
        duration: MOTION.segment,
        delay: k * MOTION.segmentStep,
        fill: 'backwards',
        easing: 'ease-out',
      }),
    );
  });
</script>

<svelte:window onresize={() => (dpr = window.devicePixelRatio)} />

<div
  class="lbar"
  class:chg={charging}
  class:low={!charging && soc <= LOW_SOC}
  bind:clientWidth={width}
  bind:this={bar}
  style:gap="{fit.gap}px"
  style:padding-left="{fit.pad}px"
>
  {#each { length: SEGMENTS } as _, k}
    {@const sweep = charging && k >= lit && k < goal}
    <i class:on={k < lit} class:sw={sweep} style:width="{fit.seg}px" style:--step={sweep ? k - lit : null}></i>
  {/each}
  {#if target !== null}
    <span class="tg" style:left="{fit.pad + (target / 100) * fit.used}px"></span>
  {/if}
</div>

<style>
  .lbar {
    display: flex;
    height: 12px;
    margin-bottom: 4px;
    position: relative;
  }
  i {
    flex: none;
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
    animation: sweep var(--motion-sweep) infinite;
    animation-delay: calc(var(--step) * var(--motion-sweep-step));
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
