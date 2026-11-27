<script lang="ts">
  import '../app.css';
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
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
  let root: HTMLElement;
  const tracker = new CommandTracker();
  const PAD = 12;
  // Same as the window's maximum content height in tray.rs; taller pages scroll.
  const MAX_HEIGHT = 720;
  let tall = $state(false);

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

  async function save(s: Settings) {
    try {
      await api.saveSettings(s);
    } catch (e) {
      banner = String(e);
    }
  }

  onMount(() => {
    api.snapshot().then((s) => (snap = s)).catch((e) => (banner = String(e)));
    const unlisten = [
      listen<Status>('status', (e) => {
        if (snap) snap.status = e.payload;
        tracker.onStatus(e.payload);
      }),
      listen<{ signedIn: boolean; email: string | null }>('session', (e) => {
        if (snap) Object.assign(snap, e.payload);
      }),
      listen<Settings>('settings', (e) => {
        if (snap) snap.settings = e.payload;
      }),
      listen('opened', () => {
        view = 'main';
        now = Date.now();
      }),
      listen<string>('error', (e) => (banner = e.payload)),
    ];
    const tick = setInterval(() => (now = Date.now()), 30_000);
    const resize = new ResizeObserver(() => {
      const height = Math.ceil(root.getBoundingClientRect().height) + 2 * PAD;
      tall = height > MAX_HEIGHT;
      api.fit(height);
    });
    resize.observe(root);
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && api.hide();
    window.addEventListener('keydown', onKey);
    return () => {
      unlisten.forEach((p) => p.then((off) => off()));
      clearInterval(tick);
      resize.disconnect();
      window.removeEventListener('keydown', onKey);
    };
  });
</script>

<main class:tall><div bind:this={root}>
  {#if snap === null || snap.signedIn === null}
    <p class="note">Connecting to the car…</p>
  {:else if !snap.signedIn}
    <SignInView />
  {:else}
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
    {#if error}
      <button class="warn err" onclick={() => ((banner = null), (tracker.error = null))} title="Dismiss">
        <Icon name="warn" /><span>{error}</span><Icon name="close" size={14} />
      </button>
    {/if}
    {#if view === 'sensors'}
      <SensorsView {sensors} {tracker} temps={report?.temps ?? []} {now} />
    {:else if view === 'history' && report}
      <HistoryView {report} {now} />
    {:else if view === 'map' && location !== undefined}
      <MapView {location} {tracker} {now} onerror={(e) => (banner = e)} />
    {:else if view === 'settings'}
      <SettingsView settings={snap.settings} email={snap.email} onsave={save} onsignout={() => api.signOut().catch((e) => (banner = String(e)))} />
    {:else if status}
      <MainView {status} settings={snap.settings} {tracker} onsettings={save} />
    {:else}
      <p class="note">Reading the car…</p>
    {/if}
  {/if}
</div></main>

<style>
  /* Top-anchored on purpose: on a resize WebView2 shows its previous frame pinned to the window's
     top for a moment, so this is the layout that frame already matches. Pages taller than the
     window's maximum scroll. */
  main {
    background: var(--bg);
    height: 100vh;
    overflow: hidden;
    padding: 12px 16px;
  }
  main.tall {
    overflow-y: auto;
  }
  main::-webkit-scrollbar {
    width: 6px;
  }
  main::-webkit-scrollbar-thumb {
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
