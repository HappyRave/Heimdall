<script lang="ts">
  import { SvelteMap } from 'svelte/reactivity';
  import { api } from '$lib/api';
  import type { CommandTracker } from '$lib/command-tracker.svelte';
  import { ago } from '$lib/format';
  import {
    HOME_ZOOM,
    layerPath,
    limit,
    panBy,
    tileZoom,
    tilesForView,
    worldPlacer,
    zoomAround,
    type View,
  } from '$lib/map-draw';
  import { pickLabels } from '$lib/map-labels';
  import type { CarLocation, MapData, MapPoint, NamedStreet } from '$lib/types';
  import Icon from './Icon.svelte';

  let { location, tracker, now, onerror }: { location: CarLocation | null; tracker: CommandTracker; now: number; onerror: (e: string) => void } =
    $props();

  // The map fills the space the page leaves it; measured, so these are only the first frame's size.
  let W = $state(308);
  let H = $state(220);
  const SIZE = $derived({ width: W, height: H });
  const LABELS = 3;
  const AREAS = ['park', 'water', 'building'] as const;
  const ROADS = [
    ['foot', 1],
    ['service', 2.2],
    ['minor', 4.2],
    ['major', 6.5],
  ] as const;
  // Half-angle of the heading cone, in degrees.
  const CONE = 24;
  const WHEEL_STEP = 0.5;

  type Layer = (typeof AREAS)[number] | (typeof ROADS)[number][0];
  type TilePaths = Record<Layer, string> & { z: number; names: NamedStreet[] };

  // Tile paths in a world frame at home zoom with the car at the origin; panning only moves this frame.
  const tiles = new SvelteMap<string, TilePaths>();
  const pending = new Set<string>();
  let loading = $state(0);
  let failed = $state<string | null>(null);
  let view = $state<View | null>(null);
  let shownZoom = $state(tileZoom(HOME_ZOOM));
  let drag = $state<{ x: number; y: number; from: View } | null>(null);
  let svg = $state<SVGSVGElement>();

  const car = $derived<MapPoint | null>(location ? [location.lat, location.lon] : null);
  const world = $derived(car ? worldPlacer(car) : null);

  $effect(() => {
    if (!car) return;
    tiles.clear();
    view = { lat: car[0], lon: car[1], zoom: HOME_ZOOM };
  });

  function toPaths(d: MapData, z: number, place: (p: MapPoint) => [number, number]): TilePaths {
    return {
      z,
      park: layerPath(d.park, place, true),
      water: layerPath(d.water, place, true),
      building: layerPath(d.building, place, true),
      foot: layerPath(d.foot, place, false),
      service: layerPath(d.service, place, false),
      minor: layerPath(d.minor, place, false),
      major: layerPath(d.major, place, false),
      names: d.names,
    };
  }

  // Fetches the tiles the view needs; each tile is asked for once, then kept for this visit.
  $effect(() => {
    if (!view || !world) return;
    const place = world;
    for (const t of tilesForView(view, SIZE)) {
      const key = `${t.z}/${t.x}/${t.y}`;
      if (tiles.has(key) || pending.has(key)) continue;
      pending.add(key);
      loading++;
      api.mapTile(t.z, t.x, t.y).then(
        (d) => {
          if (world === place) tiles.set(key, toPaths(d, t.z, place));
          failed = null;
        },
        (e) => (failed = String(e)),
      ).finally(() => {
        pending.delete(key);
        loading--;
      });
    }
  });

  // Keeps showing the previous tile zoom until at least one tile of the new one has arrived.
  $effect(() => {
    if (!view) return;
    const want = tileZoom(view.zoom);
    if ([...tiles.values()].some((t) => t.z === want)) shownZoom = want;
  });

  const shown = $derived([...tiles.values()].filter((t) => t.z === shownZoom));
  const joined = (layer: Layer) => shown.map((t) => t[layer]).join('');
  const scale = $derived(view ? 2 ** (view.zoom - HOME_ZOOM) : 1);
  const centre = $derived(view && world ? world([view.lat, view.lon]) : [0, 0]);
  const transform = $derived(`translate(${W / 2} ${H / 2}) scale(${scale}) translate(${-centre[0]} ${-centre[1]})`);
  const pin = $derived([W / 2 - centre[0] * scale, H / 2 - centre[1] * scale]);
  // Lines grow a little when zooming in, so streets keep their weight without turning into blocks.
  const weight = $derived(Math.min(1.7, Math.max(0.7, Math.sqrt(scale))));
  // The names on screen a moment ago get first claim, so they don't flicker while dragging.
  let kept: string[] = [];
  const labels = $derived.by(() => {
    const picked = view ? pickLabels(shown.flatMap((t) => t.names), view, SIZE, LABELS, kept) : [];
    kept = picked.map((l) => l.name);
    return picked;
  });
  const moved = $derived(!!view && (Math.abs(view.zoom - HOME_ZOOM) > 0.01 || Math.hypot(pin[0] - W / 2, pin[1] - H / 2) > 2));

  const coneTip = (sign: number) => {
    const a = (sign * CONE * Math.PI) / 180;
    return `${(46 * Math.sin(a)).toFixed(1)} ${(-46 * Math.cos(a)).toFixed(1)}`;
  };

  function point(e: MouseEvent): [number, number] {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  function onpointerdown(e: PointerEvent) {
    if (!view || e.button !== 0) return;
    drag = { x: e.clientX, y: e.clientY, from: view };
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
  }

  function onpointermove(e: PointerEvent) {
    if (!drag || !car) return;
    view = limit(panBy(drag.from, e.clientX - drag.x, e.clientY - drag.y), car);
  }

  function ondblclick(e: MouseEvent) {
    if (!view || !car) return;
    const [sx, sy] = point(e);
    view = limit(zoomAround(view, SIZE, sx, sy, view.zoom + 1), car);
  }

  // Wheel needs a non-passive listener so it zooms the map instead of scrolling the popup.
  $effect(() => {
    const el = svg;
    if (!el) return;
    const onwheel = (e: WheelEvent) => {
      if (!view || !car) return;
      e.preventDefault();
      const [sx, sy] = point(e);
      view = limit(zoomAround(view, SIZE, sx, sy, view.zoom - Math.sign(e.deltaY) * WHEEL_STEP), car);
    };
    el.addEventListener('wheel', onwheel, { passive: false });
    return () => el.removeEventListener('wheel', onwheel);
  });

  const recentre = () => car && (view = { lat: car[0], lon: car[1], zoom: HOME_ZOOM });
</script>

{#if location}
  <div class="map" bind:clientWidth={W} bind:clientHeight={H}>
    <svg
      bind:this={svg}
      viewBox="0 0 {W} {H}"
      width={W}
      height={H}
      class:dragging={!!drag}
      {onpointerdown}
      {onpointermove}
      onpointerup={() => (drag = null)}
      onpointercancel={() => (drag = null)}
      {ondblclick}
      role="img"
      aria-label="Map around the parked car"
    >
      <defs>
        <radialGradient id="cone" cx="0" cy="0" r="46" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="var(--m-gold)" stop-opacity=".55" />
          <stop offset="1" stop-color="var(--m-gold)" stop-opacity="0" />
        </radialGradient>
      </defs>
      <g {transform}>
        {#each AREAS as layer}<path d={joined(layer)} class={layer} fill-rule="evenodd" />{/each}
        {#each ROADS as [layer, width]}
          {#if layer === 'minor' || layer === 'major'}
            <path d={joined(layer)} class="casing" stroke-width={(width + 1.6) * weight} vector-effect="non-scaling-stroke" />
          {/if}
        {/each}
        {#each ROADS as [layer, width]}
          <path d={joined(layer)} class="road {layer}" stroke-width={width * weight} vector-effect="non-scaling-stroke" />
        {/each}
      </g>
      {#each labels as l, i}
        <path id="street{i}" d={l.d} fill="none" />
        <text class="label"><textPath href="#street{i}" startOffset="50%" text-anchor="middle">{l.name}</textPath></text>
      {/each}
      <g transform="translate({pin[0]} {pin[1]})">
        <path d="M0 0 L {coneTip(-1)} A 46 46 0 0 1 {coneTip(1)} Z" fill="url(#cone)" transform="rotate({location.heading})" />
        <circle r="15" class="halo" />
        <circle r="6.5" class="dot" />
      </g>
    </svg>
    <span class="badge">Parked {ago(location.updated, now).toLowerCase()}</span>
    {#if failed}
      <span class="state bad" title={failed}>Map unavailable</span>
    {:else if loading > 0 && shown.length === 0}
      <span class="state">Loading map…</span>
    {/if}
    {#if moved}
      <button class="recentre" title="Back to the car" aria-label="Back to the car" onclick={recentre}><Icon name="locate" size={15} /></button>
    {/if}
    <span class="attr">© OpenMapTiles · Data from OpenStreetMap</span>
  </div>
  <div class="row">
    <button class="btn" onclick={() => api.openMaps(location.lat, location.lon).catch((e) => onerror(String(e)))}>
      <Icon name="ext" size={14} />Google Maps
    </button>
    <button class="btn" disabled={!!tracker.pending.flash} onclick={() => tracker.run('flash', 'flash')}>
      <Icon name="flash" size={14} />{tracker.pending.flash ? 'Sent' : 'Flash'}
    </button>
  </div>
  <p class="note">Drag to move, scroll or double-click to zoom.</p>
{:else}
  <p class="note empty">The car hasn't reported a parked position.</p>
{/if}

<style>
  .map {
    --m-bg: #1c1e21;
    --m-building: #24272b;
    --m-park: #1f2823;
    --m-water: #16222d;
    --m-foot: #2e3237;
    --m-service: #363a40;
    --m-minor: #41454c;
    --m-major: #565b63;
    --m-casing: transparent;
    --m-label: #9a9da3;
    --m-gold: #d6a14b;
    position: relative;
    flex: 1 0 220px;
    overflow: hidden;
    border-radius: 8px;
    margin-top: 12px;
    background: var(--m-bg);
  }
  @media (prefers-color-scheme: light) {
    .map {
      --m-bg: #eeece7;
      --m-building: #e1ddd5;
      --m-park: #dce5d3;
      --m-water: #c6d6e1;
      --m-foot: #d9d5cd;
      --m-service: #fbfaf7;
      --m-minor: #ffffff;
      --m-major: #ffffff;
      --m-casing: #d3cec4;
      --m-label: #6c6f76;
      --m-gold: #c78f32;
    }
  }
  svg {
    display: block;
    cursor: grab;
    touch-action: none;
  }
  svg.dragging {
    cursor: grabbing;
  }
  .park {
    fill: var(--m-park);
  }
  .water {
    fill: var(--m-water);
  }
  .building {
    fill: var(--m-building);
  }
  .casing,
  .road {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .casing {
    stroke: var(--m-casing);
  }
  .road.foot {
    stroke: var(--m-foot);
    stroke-dasharray: 2 2;
  }
  .road.service {
    stroke: var(--m-service);
  }
  .road.minor {
    stroke: var(--m-minor);
  }
  .road.major {
    stroke: var(--m-major);
  }
  .label {
    font: 9px var(--ui);
    letter-spacing: 0.4px;
    fill: var(--m-label);
    stroke: var(--m-bg);
    stroke-width: 2.5px;
    paint-order: stroke;
    pointer-events: none;
  }
  .halo {
    fill: var(--m-gold);
    opacity: 0.16;
  }
  .dot {
    fill: var(--m-gold);
    stroke: var(--m-bg);
    stroke-width: 2.5;
  }
  .badge,
  .attr,
  .state,
  .recentre {
    position: absolute;
    background: var(--bg-solid);
    border: 1px solid var(--line);
    color: var(--tx2);
  }
  .badge {
    left: 8px;
    top: 8px;
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    pointer-events: none;
  }
  .state {
    right: 8px;
    top: 8px;
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
  }
  .state.bad {
    color: var(--redt);
  }
  .recentre {
    left: 8px;
    bottom: 8px;
    width: 28px;
    height: 28px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: var(--tx);
  }
  .recentre:hover {
    color: var(--gold);
  }
  .attr {
    right: 4px;
    bottom: 3px;
    font-size: 9px;
    padding: 0 4px;
    border-radius: 3px;
    color: var(--tx3);
    pointer-events: none;
  }
  .row {
    display: flex;
    gap: 6px;
    margin-top: 8px;
  }
  .row .btn {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  .note {
    font-size: 11px;
    color: var(--tx3);
    margin-top: 8px;
  }
  .empty {
    font-size: 13px;
    color: var(--tx2);
    margin: 18px 0;
  }
</style>
