<script lang="ts">
  import { onDestroy } from 'svelte';

  let {
    label,
    value,
    min,
    max,
    step = 1,
    unit,
    disabled = false,
    commit,
  }: {
    label: string;
    value: number;
    min: number;
    max: number;
    step?: number;
    unit: string;
    disabled?: boolean;
    commit: (v: number) => void;
  } = $props();

  // Arrow keys change the value one step per press; the car gets it once the presses stop.
  const KEY_SETTLE_MS = 600;

  let draft = $state<number | null>(null);
  let byKey = false;
  let settle: ReturnType<typeof setTimeout> | undefined;
  let unsent: number | null = null;
  const shown = $derived(draft ?? value);
  const pct = $derived(((shown - min) / (max - min)) * 100);

  function send(v: number) {
    unsent = null;
    draft = null;
    if (v !== value) commit(v);
  }

  function onchange(e: Event & { currentTarget: HTMLInputElement }) {
    const v = Number(e.currentTarget.value);
    clearTimeout(settle);
    if (byKey) {
      unsent = v;
      settle = setTimeout(() => send(v), KEY_SETTLE_MS);
    } else {
      send(v);
    }
  }

  // Leaving the page mid-settle still sends what the keys picked.
  onDestroy(() => {
    clearTimeout(settle);
    if (unsent !== null) send(unsent);
  });
</script>

<div class="row">
  <span>{label}</span>
  <div class="track" style:--p="{pct}%">
    <input
      type="range"
      aria-label={label}
      aria-valuetext="{shown}{unit}"
      {min}
      {max}
      {step}
      {disabled}
      value={shown}
      oninput={(e) => (draft = Number(e.currentTarget.value))}
      onkeydown={() => (byKey = true)}
      onpointerdown={() => (byKey = false)}
      {onchange}
    />
  </div>
  <span class="v">{shown}{unit}</span>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 12px;
    color: var(--tx2);
  }
  .track {
    flex: 1;
    position: relative;
    height: 14px;
    display: flex;
    align-items: center;
  }
  input {
    width: 100%;
    margin: 0;
    appearance: none;
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(to right, var(--tx2) var(--p), var(--tile2) var(--p));
    outline: none;
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--tx);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.4);
    cursor: pointer;
  }
  .v {
    color: var(--tx);
    font: 400 14px var(--num);
    min-width: 36px;
    text-align: right;
  }
</style>
