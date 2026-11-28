<script lang="ts">
  import '../app.css';
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { fly, slide } from 'svelte/transition';
  import { api } from '$lib/api';
  import { MOTION, justOpened, ms, popup } from '$lib/motion.svelte';
  import { CommandTracker } from '$lib/command-tracker.svelte';
  import Header from '$lib/components/Header.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import MainView from '$lib/components/MainView.svelte';
  import SensorsView from '$lib/components/SensorsView.svelte';
  import SettingsView from '$lib/components/SettingsView.svelte';
  import SignInView from '$lib/components/SignInView.svelte';
  import HistoryView from '$lib/components/HistoryView.svelte';
  import MapView from '$lib/components/MapView.svelte';
  import Tabs from '$lib/components/Tabs.svelte';
  import { ago, localDayStarts } from '$lib/format';
  import type { CarLocation, HistoryReport, Sensors, Settings, Snapshot, Status, View } from '$lib/types';

  let snap = $state<Snapshot | null>(null);
  let view = $state<View>('main');
  let sensors = $state<Sensors | null>(null);
  let report = $state<HistoryReport | null>(null);
  // undefined = not read yet; null = the car reported no position.
  let location = $state<CarLocation | null | undefined>(undefined);
  let pending = $state<View | null>(null);
  let refreshing = $state(false);
  let banner = $state<string | null>(null);
  let now = $state(Date.now());
  const tracker = new CommandTracker();
  let body: HTMLElement;

  // A new page slides in from the side of the tab you moved towards.
  const ORDER: View[] = ['main', 'map', 'history', 'sensors', 'settings'];
  let prev: View = 'main';
  const dir = $derived.by(() => {
    const d = Math.sign(ORDER.indexOf(view) - ORDER.indexOf(prev)) || 1;
    prev = view;
    return d;
  });

  // The window and its acrylic appear at once; the content settles onto them. The page blanks
  // itself as the window hides ('hiding'), so the frame Windows shows on reopening is empty,
  // never the old page.
  function rise() {
    popup.openedAt = performance.now();
    body.style.opacity = '';
    body.animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], {
      duration: ms(MOTION.open),
      easing: 'cubic-bezier(0.1, 0.9, 0.2, 1)',
    });
  }

  const status = $derived(snap?.status ?? null);
  const live = $derived(!!snap?.settings.liveWhileCharging && status?.battery?.charging === 'charging');
  const updated = $derived(live ? 'Live' : ago(status?.battery?.updated ?? null, now));
  const error = $derived(tracker.error ?? banner);

  // Keeps the current page up, refresh icon spinning, until the read finishes, so the popup never shrinks to a placeholder.
  async function busy(work: () => Promise<unknown>): Promise<boolean> {
    refreshing = true;
    banner = null;
    try {
      await work();
      return true;
    } catch (e) {
      banner = String(e);
      return false;
    } finally {
      refreshing = false;
    }
  }

  async function loadHistory() {
    const { today, month } = localDayStarts(new Date());
    report = await api.history(today, month);
  }

  // What each tab reads; tabs without an entry show data the app already has.
  const LOADERS: Partial<Record<View, () => Promise<unknown>>> = {
    sensors: () => Promise.all([api.sensors().then((s) => (sensors = s)), loadHistory()]),
    history: loadHistory,
    map: async () => (location = await api.location()),
  };
  const cached = (v: View) => (v === 'sensors' ? sensors : v === 'history' ? report : v === 'map' ? location !== undefined : true);

  const refresh = () => busy(LOADERS[view] ?? api.refresh);

  async function show(v: View) {
    const load = LOADERS[v];
    if (!load || cached(v)) {
      view = v;
      if (load) busy(load);
      return;
    }
    pending = v;
    const ok = await busy(load);
    if (pending === v && ok) view = v;
    pending = null;
  }

  // The Car tab shows where the car is parked, so the position is read each time the popup opens.
  function loadLocation() {
    api.location().then((l) => (location = l)).catch((e) => (banner = String(e)));
  }

  async function save(s: Settings) {
    try {
      await api.saveSettings(s);
    } catch (e) {
      banner = String(e);
    }
  }

  onMount(() => {
    api
      .snapshot()
      .then((s) => {
        snap = s;
        if (s.signedIn) loadLocation();
      })
      .catch((e) => (banner = String(e)));
    const unlisten = [
      listen<Status>('status', (e) => {
        if (snap) snap.status = e.payload;
        tracker.onStatus(e.payload);
      }),
      listen<{ signedIn: boolean; email: string | null }>('session', (e) => {
        if (snap) Object.assign(snap, e.payload);
        if (e.payload.signedIn) loadLocation();
      }),
      listen<Settings>('settings', (e) => {
        if (snap) snap.settings = e.payload;
      }),
      listen('opened', () => {
        view = 'main';
        now = Date.now();
        rise();
        if (snap?.signedIn) loadLocation();
      }),
      listen('hiding', () => {
        body.style.opacity = '0';
        view = 'main';
      }),
      listen<string>('error', (e) => (banner = e.payload)),
    ];
    const tick = setInterval(() => (now = Date.now()), 30_000);
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && api.hide();
    window.addEventListener('keydown', onKey);
    return () => {
      unlisten.forEach((p) => p.then((off) => off()));
      clearInterval(tick);
      window.removeEventListener('keydown', onKey);
    };
  });
</script>

<main><div class="body" bind:this={body}>
  {#if snap === null || snap.signedIn === null}
    <div class="page"><p class="note">Connecting to the car…</p></div>
  {:else if !snap.signedIn}
    <div class="page"><SignInView /></div>
  {:else}
    <div class="top">
    <Header
      name={snap.settings.carName}
      online={status?.online ?? null}
      {updated}
      {refreshing}
      {view}
      onrefresh={refresh}
      onview={show}
    />
    <Tabs {view} busy={pending} onview={show} />
    </div>
    <div class="page">
    {#if error}
      <button class="warn err" transition:slide={{ duration: ms(MOTION.fold) }} onclick={() => ((banner = null), (tracker.error = null))} title="Dismiss">
        <Icon name="warn" /><span>{error}</span><Icon name="close" size={14} />
      </button>
    {/if}
    {#key view}
    <div class="view" in:fly={{ x: 14 * dir, duration: justOpened() ? 0 : ms(MOTION.tab), easing: cubicOut }}>
    {#if view === 'sensors'}
      <SensorsView {sensors} {tracker} temps={report?.temps ?? []} {location} {now} />
    {:else if view === 'history' && report}
      <HistoryView {report} {now} />
    {:else if view === 'map' && location !== undefined}
      <MapView {location} {tracker} {now} onerror={(e) => (banner = e)} />
    {:else if view === 'settings'}
      <SettingsView settings={snap.settings} email={snap.email} onsave={save} onsignout={() => api.signOut().catch((e) => (banner = String(e)))} />
    {:else if status}
      <MainView {status} settings={snap.settings} {tracker} {location} {now} onsettings={save} onmap={() => show('map')} />
    {:else}
      <p class="note">Reading the car…</p>
    {/if}
    </div>
    {/key}
    </div>
  {/if}
</div></main>

<style>
  /* The window never resizes: header and tabs stay put, the page under them scrolls, and short
     pages stretch to fill it. */
  main {
    background: var(--bg);
    height: 100vh;
    display: flex;
    flex-direction: column;
    padding-top: 12px;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .top {
    padding: 0 16px;
  }
  /* The gutter is always kept, so pages are the same width whether they scroll or not. */
  .page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    padding: 0 10px 12px 16px;
    scrollbar-gutter: stable;
  }
  .page > :global(*),
  .view > :global(*) {
    flex-shrink: 0;
  }
  .view {
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
  }
  .page::-webkit-scrollbar {
    width: 6px;
  }
  .page::-webkit-scrollbar-thumb {
    background: var(--tile2);
    border-radius: 3px;
  }
  .note {
    color: var(--tx2);
    padding: 8px 0;
  }
  .err {
    width: 100%;
    text-align: left;
  }
  .err span {
    flex: 1;
  }
</style>
