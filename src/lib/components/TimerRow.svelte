<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '#lib/api.ts';
  import type { CommandTracker } from '#lib/command-tracker.svelte.ts';
  import { DAY_NAMES, hhmm, weekdaysLabel } from '#lib/format.ts';
  import type { ClimateTimer } from '#lib/types.ts';
  import Icon from './Icon.svelte';
  import Toggle from './Toggle.svelte';

  let { tracker }: { tracker: CommandTracker } = $props();

  // The car only reflects a new timer a few seconds after accepting it.
  const RELOAD_MS = 8_000;
  const DAYS = DAY_NAMES.map((d) => d[0]);

  let timers = $state<ClimateTimer[] | null>(null);
  let failed = $state<string | null>(null);
  let draft = $state<{ time: string; days: number[] } | null>(null);
  let reload: ReturnType<typeof setTimeout> | undefined;
  // Bumped by every read and change, so a read can tell a newer change came after it started.
  let version = 0;

  const timer = $derived(timers?.slice().sort((a, b) => a.index - b.index)[0] ?? null);
  const busy = $derived(tracker.label('climateTimer'));

  async function load() {
    const mine = ++version;
    try {
      const read = await api.climateTimers();
      if (mine !== version) return;
      timers = read;
      failed = null;
    } catch (e) {
      if (mine === version) failed = String(e);
    }
  }

  onMount(() => {
    load();
    return () => clearTimeout(reload);
  });

  async function send(next: ClimateTimer | null, cmd: 'set_climate_timer' | 'delete_climate_timer', args: Record<string, unknown>) {
    if (await tracker.run('climateTimer', cmd, args)) {
      version++;
      const rest = (timers ?? []).filter((t) => t.id !== (next ?? timer)?.id);
      timers = next ? [next, ...rest] : rest;
      draft = null;
      clearTimeout(reload);
      reload = setTimeout(load, RELOAD_MS);
    }
  }

  function toggle(active: boolean) {
    if (!timer) return;
    const next = { ...timer, active };
    send(next, 'set_climate_timer', { id: timer.id, hour: timer.hour, minute: timer.minute, active, weekdays: timer.weekdays });
  }

  function save() {
    if (!draft) return;
    const [hour, minute] = draft.time.split(':').map(Number);
    const next: ClimateTimer = { id: timer?.id ?? '', index: timer?.index ?? 0, hour, minute, active: true, weekdays: draft.days };
    send(next, 'set_climate_timer', { id: timer?.id ?? '', hour, minute, active: true, weekdays: draft.days });
  }

  const edit = () => (draft = { time: timer ? hhmm(timer.hour, timer.minute) : '07:30', days: timer ? [...timer.weekdays] : [1, 2, 3, 4, 5] });
  const flip = (d: number) => draft && (draft.days = draft.days.includes(d) ? draft.days.filter((x) => x !== d) : [...draft.days, d]);
</script>

{#if draft}
  <div class="tmr editing">
    <Icon name="clock" size={15} />
    <input class="field sm" type="time" aria-label="Ready at" bind:value={draft.time} />
    <div class="days">
      {#each DAYS as label, i}<button
          class:on={draft.days.includes(i + 1)}
          aria-pressed={draft.days.includes(i + 1)}
          aria-label={DAY_NAMES[i]}
          onclick={() => flip(i + 1)}>{label}</button
        >{/each}
    </div>
    <div class="acts">
      {#if timer}<button class="btn ghost" disabled={!!busy} onclick={() => send(null, 'delete_climate_timer', { id: timer.id })}>Remove</button>{/if}
      <span class="sp">{busy ?? ''}</span>
      <button class="btn ghost" disabled={!!busy} onclick={() => (draft = null)}>Cancel</button>
      <button class="btn gold" disabled={!!busy || !draft.time} onclick={save}>Set timer</button>
    </div>
  </div>
{:else}
  <div class="tmr">
    <Icon name="clock" size={15} />
    {#if timers === null && failed === null}
      <span class="t">Reading climate timers…</span>
    {:else if timer}
      <button class="t" onclick={edit}><b>Ready at {hhmm(timer.hour, timer.minute)}</b>{busy ?? weekdaysLabel(timer.weekdays)}</button>
      <Toggle label="Climate timer" on={timer.active} disabled={!!busy} onchange={toggle} />
    {:else if failed !== null}
      <span class="t" title={failed}>Climate timers unavailable</span>
    {:else}
      <button class="t" onclick={edit}>No climate timer · <u>add one</u></button>
    {/if}
  </div>
{/if}

<style>
  .tmr {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 8px;
    border-top: 1px dashed var(--line);
    font-size: 12px;
    color: var(--tx2);
  }
  /* Same height whether reading, empty or set, so the tile never jumps when the answer arrives. */
  .tmr:not(.editing) {
    height: 30px;
  }
  .tmr.editing {
    flex-wrap: wrap;
  }
  .t {
    flex: 1;
    text-align: left;
    color: var(--tx2);
  }
  .t b {
    color: var(--tx);
    font: 400 14px var(--num);
    margin-right: 6px;
  }
  .t u {
    color: var(--goldt);
    text-decoration: none;
  }
  input {
    border-color: var(--gold);
  }
  .days {
    display: flex;
    gap: 3px;
  }
  .days button {
    width: 24px;
    height: 24px;
    border-radius: 12px;
    font-size: 11px;
    font-weight: 600;
    background: var(--tile);
    color: var(--tx2);
  }
  .days button.on {
    background: var(--gold-soft);
    color: var(--tx);
  }
  .acts {
    display: flex;
    gap: 6px;
    width: 100%;
    align-items: center;
    margin-top: 6px;
  }
  .sp {
    flex: 1;
    font-size: 11px;
    color: var(--goldt);
  }
</style>
