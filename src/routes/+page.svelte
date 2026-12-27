<script lang="ts">
  import '../app.css';
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { fly, slide } from 'svelte/transition';
  import { api } from '#lib/api.ts';
  import { MOTION, justOpened, ms, popup } from '#lib/motion.svelte.ts';
  import { CommandTracker } from '#lib/command-tracker.svelte.ts';
  import Header from '#lib/components/Header.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import MainView from '#lib/components/MainView.svelte';
  import SensorsView from '#lib/components/SensorsView.svelte';
  import SettingsView from '#lib/components/SettingsView.svelte';
  import SignInView from '#lib/components/SignInView.svelte';
  import HistoryView from '#lib/components/HistoryView.svelte';
  import MapView from '#lib/components/MapView.svelte';
  import Tabs from '#lib/components/Tabs.svelte';
  import { ago } from '#lib/format.ts';
  import type { CarLocation, CommandPhase, HistoryReport, Sensors, Settings, Snapshot, Status, UpdateState, View } from '#lib/types.ts';

  let snap = $state<Snapshot | null>(null);
  let view = $state<View>('main');
  let sensors = $state<Sensors | null>(null);
  let temps = $state<[number, number][]>([]);
  let report = $state<HistoryReport | null>(null);
  // undefined = not read yet; null = the car reported no position.
  let location = $state<CarLocation | null | undefined>(undefined);
  let pending = $state<View | null>(null);
  let loads = $state(0);
  let banner = $state<string | null>(null);
  let dismissedUpdate = $state<string | null>(null);
  let now = $state(Date.now());
  let systemLight = $state(false);
  const tracker = new CommandTracker();
  let body: HTMLElement;

  // A new page slides in from the side of the tab you moved towards.
  const ORDER: View[] = ['main', 'map', 'history', 'sensors', 'settings'];
  let dir = $state(1);
  function go(v: View) {
    dir = Math.sign(ORDER.indexOf(v) - ORDER.indexOf(view)) || 1;
    view = v;
  }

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
  // Rust is still trying the saved login.
  const connecting = $derived(snap?.signedIn === null);
  const error = $derived(tracker.error ?? banner);
  const clearErrors = () => (banner = tracker.error = null);
  // The last error a page load showed, so the next load clears only that one.
  let loadError: string | null = null;

  // Keeps the current page up, refresh icon spinning, until every read finishes, so the popup never shrinks to a placeholder.
  async function busy(work: () => Promise<unknown>): Promise<boolean> {
    loads++;
    if (banner === loadError) banner = null;
    try {
      await work();
      return true;
    } catch (e) {
      banner = loadError = String(e);
      return false;
    } finally {
      loads--;
    }
  }

  const loadLocation = async () => (location = await api.location());

  // What each tab reads, and whether it already has something to show meanwhile; tabs without an
  // entry show data the app already has. The map's position is read on opening, so the tab only
  // reads it again on a refresh.
  const LOADERS: Partial<Record<View, { load: () => Promise<unknown>; ready: () => boolean; onShow: boolean }>> = {
    sensors: {
      load: () => Promise.all([api.sensors().then((s) => (sensors = s)), api.temperatures().then((t) => (temps = t))]),
      ready: () => sensors !== null,
      onShow: true,
    },
    history: { load: async () => (report = await api.history()), ready: () => report !== null, onShow: true },
    map: { load: loadLocation, ready: () => location !== undefined, onShow: false },
  };

  const refresh = () => busy(LOADERS[view]?.load ?? api.refresh);

  async function show(v: View) {
    const loader = LOADERS[v];
    if (!loader || loader.ready()) {
      // Also drops a slower tab still loading, so it can't pull the view back when it finishes.
      pending = null;
      go(v);
      if (loader?.onShow) busy(loader.load);
      return;
    }
    pending = v;
    const ok = await busy(loader.load);
    // A tab picked since then is still on its way; leave it be.
    if (pending !== v) return;
    pending = null;
    if (ok) go(v);
  }

  // The Car tab shows where the car is parked, so the position is read each time the popup opens.
  const readLocation = () => loadLocation().catch((e) => (banner = String(e)));

  // Shown at once, so a second quick change builds on the first; put back if Rust refuses it,
  // unless a later change replaced it meanwhile.
  async function save(s: Settings): Promise<boolean> {
    if (!snap) return false;
    const before = snap.settings;
    snap.settings = s;
    const mine = snap.settings;
    try {
      await api.saveSettings(s);
      return true;
    } catch (e) {
      if (snap.settings === mine) snap.settings = before;
      banner = String(e);
      return false;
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
    const unlisten = [
      listen<Status>('status', (e) => {
        if (snap) snap.status = e.payload;
        if (sensors) sensors.status = e.payload;
      }),
      listen<Record<string, CommandPhase>>('commands', (e) => (tracker.phases = e.payload)),
      listen<{ signedIn: boolean | null; email: string | null }>('session', (e) => {
        if (snap) Object.assign(snap, e.payload);
        // Errors belong to the session or the connecting that just ended.
        if (e.payload.signedIn !== null) clearErrors();
        if (e.payload.signedIn) readLocation();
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
        go('main');
        now = Date.now();
        rise();
        if (snap?.signedIn) readLocation();
      }),
      listen('hiding', () => {
        body.style.opacity = '0';
        pending = null;
        go('main');
      }),
      listen<string>('error', (e) => (banner = e.payload)),
    ];
    // Listening first, so nothing sent after the snapshot is missed.
    Promise.all(unlisten)
      .then(() => api.snapshot())
      .then((s) => {
        snap = s;
        tracker.phases = s.commands;
        if (s.signedIn) readLocation();
      })
      .catch((e) => (banner = String(e)));
    const tick = setInterval(() => (now = Date.now()), 30_000);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') api.hide().catch((err) => (banner = String(err)));
    };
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
  {#if snap === null}
    <div class="page">
      <p class="empty">Connecting to the car…</p>
      {#if error}<div class="banner warn"><Icon name="warn" /><span>{error}</span></div>{/if}
    </div>
  {:else if snap.signedIn === false}
    <div class="page"><SignInView /></div>
  {:else}
    <div class="top">
      <Header
        name={snap.settings.carName}
        online={connecting ? null : (status?.online ?? null)}
        {updated}
        refreshing={loads > 0}
        {view}
        onrefresh={refresh}
        onview={show}
      />
      <Tabs {view} busy={pending} onview={show} />
      <!-- Out of the page that scrolls, so an error raised low on it is seen. -->
      {#if error}
        <button class="banner warn" transition:slide={{ duration: ms(MOTION.fold) }} onclick={clearErrors} title="Dismiss">
          <Icon name="warn" /><span>{error}</span><Icon name="close" size={14} />
        </button>
      {/if}
    </div>
    <div class="page">
      {#if snap.update.state === 'available' && dismissedUpdate !== snap.update.version}
        {@const nextVer = snap.update.version}
        <div class="banner gold" transition:slide={{ duration: ms(MOTION.fold) }}>
          <Icon name="download" size={14} />
          <span>Heimdall v{nextVer} available</span>
          <button class="btn gold" onclick={installUpdate}>Install</button>
          <button class="ib" title="Dismiss" onclick={() => (dismissedUpdate = nextVer)}><Icon name="close" size={13} /></button>
        </div>
      {:else if snap.update.state === 'downloading'}
        <div class="banner gold" transition:slide={{ duration: ms(MOTION.fold) }}>
          <Icon name="download" size={14} />
          <span>Downloading v{snap.update.version}{snap.update.percent === null ? '…' : ` (${snap.update.percent}%)`}</span>
        </div>
      {/if}
      {#key view}
        <div class="view" in:fly={{ x: 14 * dir, duration: justOpened() ? 0 : ms(MOTION.tab), easing: cubicOut }}>
          {#if view === 'sensors'}
            <SensorsView {sensors} {tracker} {temps} {location} {now} />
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
              onopenlogs={() => api.openLogs().catch((e) => (banner = String(e)))}
            />
          {:else if status}
            <MainView {status} {connecting} settings={snap.settings} {tracker} {location} {now} onsettings={save} onmap={() => show('map')} />
          {:else}
            <p class="empty">{connecting ? 'Connecting to Polestar…' : 'Reading the car…'}</p>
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
    padding: 0 16px 12px;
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
  .top > .banner {
    margin-top: 12px;
  }
  .page > .banner {
    margin-top: 0;
    margin-bottom: 12px;
  }
  button.banner {
    width: 100%;
    text-align: left;
  }
  .banner .btn {
    height: 26px;
    padding: 0 10px;
  }
</style>
