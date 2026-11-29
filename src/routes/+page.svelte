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
  import type { CarLocation, HistoryReport, Sensors, Settings, Snapshot, Status, UpdateState, View } from '$lib/types';

  let snap = $state<Snapshot | null>(null);
  let view = $state<View>('main');
  let sensors = $state<Sensors | null>(null);
  let report = $state<HistoryReport | null>(null);
  // undefined = not read yet; null = the car reported no position.
  let location = $state<CarLocation | null | undefined>(undefined);
  let pending = $state<View | null>(null);
  let refreshing = $state(false);
  let banner = $state<string | null>(null);
  let dismissedUpdate = $state<string | null>(null);
  let now = $state(Date.now());
  let systemLight = $state(false);
  const tracker = new CommandTracker();
  let body: HTMLElement;

  // A new page slides in from the side of the tab you moved towards. The view also changes on
  // opening and closing, not only through `show`, so the last one is remembered here.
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
  const updated = $derived(snap?.live ? 'Live' : ago(status?.battery?.updated ?? null, now));
  const error = $derived(tracker.error ?? banner);
  // The last error a page load showed, so the next load clears only that one.
  let loadError: string | null = null;

  // Keeps the current page up, refresh icon spinning, until the read finishes, so the popup never shrinks to a placeholder.
  async function busy(work: () => Promise<unknown>): Promise<boolean> {
    refreshing = true;
    if (banner === loadError) banner = null;
    try {
      await work();
      return true;
    } catch (e) {
      banner = loadError = String(e);
      return false;
    } finally {
      refreshing = false;
    }
  }

  async function loadHistory() {
    const { today, month } = localDayStarts(new Date());
    report = await api.history(today, month);
  }

  // What each tab reads, and whether it already has something to show meanwhile; tabs without an
  // entry show data the app already has.
  const LOADERS: Partial<Record<View, { load: () => Promise<unknown>; ready: () => boolean }>> = {
    sensors: { load: () => Promise.all([api.sensors().then((s) => (sensors = s)), loadHistory()]), ready: () => sensors !== null },
    history: { load: loadHistory, ready: () => report !== null },
    map: { load: async () => (location = await api.location()), ready: () => location !== undefined },
  };

  const refresh = () => busy(LOADERS[view]?.load ?? api.refresh);

  async function show(v: View) {
    const loader = LOADERS[v];
    if (!loader || loader.ready()) {
      // Also drops a slower tab still loading, so it can't pull the view back when it finishes.
      pending = null;
      view = v;
      if (loader) busy(loader.load);
      return;
    }
    const load = loader.load;
    pending = v;
    const ok = await busy(load);
    if (pending === v && ok) view = v;
    pending = null;
  }

  // The Car tab shows where the car is parked, so the position is read each time the popup opens.
  function loadLocation() {
    api.location().then((l) => (location = l)).catch((e) => (banner = String(e)));
  }

  // Shown at once, so a second quick change builds on the first; put back if Rust refuses it.
  async function save(s: Settings) {
    if (!snap) return;
    const before = snap.settings;
    snap.settings = s;
    try {
      await api.saveSettings(s);
    } catch (e) {
      if (snap.settings === s) snap.settings = before;
      banner = String(e);
    }
  }

  function checkUpdate() {
    api
      .checkUpdate()
      .then((u) => {
        if (snap) snap.update = u;
      })
      .catch((e) => (banner = String(e)));
  }

  function installUpdate() {
    api.installUpdate().catch((e) => (banner = String(e)));
  }

  $effect(() => {
    const theme = snap?.settings.theme ?? 'system';
    const light = theme === 'light' || (theme === 'system' && systemLight);
    document.documentElement.dataset.theme = light ? 'light' : 'dark';
    document.documentElement.dataset.transparent = (snap?.settings.transparent ?? true) ? 'true' : 'false';
  });

  onMount(() => {
    const mq = window.matchMedia('(prefers-color-scheme: light)');
    systemLight = mq.matches;
    const onScheme = (e: MediaQueryListEvent) => (systemLight = e.matches);
    mq.addEventListener('change', onScheme);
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
      listen<{ signedIn: boolean | null; email: string | null }>('session', (e) => {
        if (snap) Object.assign(snap, e.payload);
        if (e.payload.signedIn) loadLocation();
      }),
      listen<Settings>('settings', (e) => {
        if (snap) snap.settings = e.payload;
      }),
      listen<boolean>('live', (e) => {
        if (snap) snap.live = e.payload;
      }),
      listen<UpdateState>('update', (e) => {
        if (snap) snap.update = e.payload;
      }),
      listen('opened', () => {
        view = 'main';
        now = Date.now();
        rise();
        if (snap?.signedIn) loadLocation();
      }),
      listen('hiding', () => {
        body.style.opacity = '0';
        pending = null;
        view = 'main';
      }),
      listen<string>('error', (e) => (banner = e.payload)),
    ];
    const tick = setInterval(() => (now = Date.now()), 30_000);
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && api.hide();
    window.addEventListener('keydown', onKey);
    return () => {
      mq.removeEventListener('change', onScheme);
      unlisten.forEach((p) => p.then((off) => off()));
      clearInterval(tick);
      window.removeEventListener('keydown', onKey);
    };
  });
</script>

<main><div class="body" bind:this={body}>
  {#if snap === null || snap.signedIn === null}
    <div class="page">
      <p class="empty">Connecting to the car…</p>
      {#if error}<div class="warn"><Icon name="warn" /><span>{error}</span></div>{/if}
    </div>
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
    {#if snap.update.state === 'available' && dismissedUpdate !== snap.update.version}
      {@const nextVer = snap.update.version}
      <div class="upd-bar" transition:slide={{ duration: ms(MOTION.fold) }}>
        <Icon name="download" size={14} />
        <span>Heimdall v{nextVer} available</span>
        <button class="btn gold" onclick={installUpdate}>Install</button>
        <button class="ib" title="Dismiss" onclick={() => (dismissedUpdate = nextVer)}><Icon name="close" size={13} /></button>
      </div>
    {:else if snap.update.state === 'downloading'}
      <div class="upd-bar" transition:slide={{ duration: ms(MOTION.fold) }}>
        <Icon name="download" size={14} />
        <span>Downloading v{snap.update.version}{snap.update.percent === null ? '…' : ` (${snap.update.percent}%)`}</span>
      </div>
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
      <SettingsView
        settings={snap.settings}
        email={snap.email}
        version={snap.version}
        update={snap.update}
        {now}
        onsave={save}
        onsignout={() => api.signOut().catch((e) => (banner = String(e)))}
        oncheckupdate={checkUpdate}
        oninstallupdate={installUpdate}
      />
    {:else if status}
      <MainView {status} settings={snap.settings} {tracker} {location} {now} onsettings={save} onmap={() => show('map')} />
    {:else}
      <p class="empty">Reading the car…</p>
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
  .top + .page {
    padding-top: 12px;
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
  .page > .err,
  .page > .upd-bar {
    margin-top: 0;
    margin-bottom: 12px;
  }
  .err {
    width: 100%;
    text-align: left;
  }
  .err span {
    flex: 1;
  }
  .upd-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--gold-wash);
    border: 1px solid rgba(214, 161, 75, 0.35);
    border-radius: 6px;
    padding: 6px 8px 6px 10px;
    font-size: 12px;
    margin-top: 10px;
    color: var(--tx);
  }
  .upd-bar > :global(svg) {
    color: var(--goldt);
    flex: none;
  }
  .upd-bar span {
    flex: 1;
  }
  .upd-bar .btn {
    height: 26px;
    padding: 0 10px;
  }
</style>
