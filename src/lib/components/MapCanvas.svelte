<script lang="ts" module>
  import type { MapData } from '#lib/types.ts';

  // Tiles already read, shared by every map so a newly opened one draws at once. Kept to the most
  // recently used, since the app runs for days while the car moves.
  const read = new Map<string, MapData>();
  const READ_CAP = 64;

  function remember(key: string, d: MapData) {
    read.delete(key);
    read.set(key, d);
    if (read.size > READ_CAP) read.delete(read.keys().next().value as string);
  }
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import { api } from '#lib/api.ts';
  import { agoLower } from '#lib/format.ts';
  import {
    HOME_ZOOM,
    hasHeading,
    layerPath,
    limit,
    panBy,
    tileZoom,
    tilesForView,
    worldPlacer,
    zoomAround,
    type View,
  } from '#lib/map-draw.ts';
  import { pickLabels } from '#lib/map-labels.ts';
  import type { CarLocation, MapPoint, NamedStreet } from '#lib/types.ts';
  import Icon from './Icon.svelte';

  // With `onopen` the map is a preview strip that fills spare vertical room and opens the Map tab when clicked; without it, it fills
  // the space it is given and can be dragged and zoomed.
  let { location, now, onopen }: { location: CarLocation; now: number; onopen?: () => void } = $props();

  // The map fills the space the page leaves it; measured, so these are only the first frame's size.
  let W = $state(308);
  let H = $state(220);
  const SIZE = $derived({ width: W, height: H });
  const LABELS = $derived(onopen ? 2 : 3);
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
  let view = $state<View>(untrack(() => ({ lat: location.lat, lon: location.lon, zoom: HOME_ZOOM })));
  let shownZoom = $state(tileZoom(HOME_ZOOM));
  let drag = $state<{ x: number; y: number; from: View } | null>(null);
  let svg = $state<SVGSVGElement>();
  // SVG ids are page-wide; the preview strip and the Map tab can both be on the page.
  const uid = $props.id();

  // Through plain numbers, so a fresh read of the same spot doesn't reset the map.
  const lat = $derived(location.lat);
  const lon = $derived(location.lon);
  const car = $derived<MapPoint>([lat, lon]);
  const world = $derived(worldPlacer(car));

  let placed = untrack(() => `${lat},${lon}`);
  $effect(() => {
    const at = `${lat},${lon}`;
    if (at === placed) return;
    placed = at;
    tiles.clear();
    recentre();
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

  /** Draws the tiles `v` needs that were read before; returns the ones still to fetch. */
  function useKnown(v: View, size: { width: number; height: number }, place: (p: MapPoint) => [number, number]) {
    const missing = [];
    for (const t of tilesForView(v, size)) {
      const key = `${t.z}/${t.x}/${t.y}`;
      if (tiles.has(key) || pending.has(key)) continue;
      const known = read.get(key);
      if (known) {
        remember(key, known);
        tiles.set(key, toPaths(known, t.z, place));
      } else {
        missing.push({ ...t, key });
      }
    }
    return missing;
  }

  // Tiles read before are drawn in the very first frame, so a map reopened on the same spot
  // doesn't fade in again.
  untrack(() => useKnown(view, SIZE, world));

  // Fetches the tiles the view needs; each tile is asked for once, then kept for this visit.
  $effect(() => {
    const [v, size, place] = [view, SIZE, world];
    // Only the view, size and car position decide what to fetch; the bookkeeping below must
    // not make this run again.
    untrack(() => {
      for (const t of useKnown(v, size, place)) {
        pending.add(t.key);
        loading++;
        api
          .mapTile(t.z, t.x, t.y)
          .then(
            (d) => {
              remember(t.key, d);
              // Placed in the frame of now: the car may have moved while it loaded.
              tiles.set(t.key, toPaths(d, t.z, world));
              failed = null;
            },
            (e) => (failed = String(e)),
          )
          .finally(() => {
            pending.delete(t.key);
            loading--;
          });
      }
    });
  });

  // Keeps showing the previous tile zoom until at least one tile of the new one has arrived.
  $effect(() => {
    const want = tileZoom(view.zoom);
    if ([...tiles.values()].some((t) => t.z === want)) shownZoom = want;
  });

  const shown = $derived([...tiles.values()].filter((t) => t.z === shownZoom));
  // Joined once per tile change, not again for every zoom step that only changes line widths.
  const paths = $derived(Object.fromEntries([...AREAS, ...ROADS.map(([l]) => l)].map((l) => [l, shown.map((t) => t[l]).join('')])) as Record<Layer, string>);
  const scale = $derived(2 ** (view.zoom - HOME_ZOOM));
  const centre = $derived(world([view.lat, view.lon]));
  const transform = $derived(`translate(${W / 2} ${H / 2}) scale(${scale}) translate(${-centre[0]} ${-centre[1]})`);
  const pin = $derived([W / 2 - centre[0] * scale, H / 2 - centre[1] * scale]);
  // Lines grow a little when zooming in, so streets keep their weight without turning into blocks.
  const weight = $derived(Math.min(1.7, Math.max(0.7, Math.sqrt(scale))));
  // The names on screen a moment ago get first claim, so they don't flicker while dragging.
  let kept: string[] = [];
  const labels = $derived(pickLabels(shown.flatMap((t) => t.names), view, SIZE, LABELS, kept));
  $effect(() => {
    kept = labels.map((l) => l.name);
  });
  const moved = $derived(Math.abs(view.zoom - HOME_ZOOM) > 0.01 || Math.hypot(pin[0] - W / 2, pin[1] - H / 2) > 2);

  const coneTip = (sign: number) => {
    const a = (sign * CONE * Math.PI) / 180;
    return `${(46 * Math.sin(a)).toFixed(1)} ${(-46 * Math.cos(a)).toFixed(1)}`;
  };

  function point(e: MouseEvent): [number, number] {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  // Pointer and wheel events come faster than frames; the map redraws at most once per frame.
  let next: View | null = null;
  let frame = 0;
  function moveTo(v: View) {
    next = limit(v, car);
    frame ||= requestAnimationFrame(() => {
      frame = 0;
      if (next) view = next;
      next = null;
    });
  }
  $effect(() => () => cancelAnimationFrame(frame));

  // The view the next frame will show, so quick wheel steps add up.
  const latest = () => next ?? view;

  function onpointerdown(e: PointerEvent) {
    if (onopen || e.button !== 0) return;
    drag = { x: e.clientX, y: e.clientY, from: view };
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
  }

  function onpointermove(e: PointerEvent) {
    if (drag) moveTo(panBy(drag.from, e.clientX - drag.x, e.clientY - drag.y));
  }

  function ondblclick(e: MouseEvent) {
    if (onopen) return;
    const [sx, sy] = point(e);
    const v = latest();
    moveTo(zoomAround(v, SIZE, sx, sy, v.zoom + 1));
  }

  // Wheel needs a non-passive listener so it zooms the map instead of scrolling the popup.
  $effect(() => {
    const el = svg;
    if (!el || onopen) return;
    const onwheel = (e: WheelEvent) => {
      e.preventDefault();
      const [sx, sy] = point(e);
      const v = latest();
      moveTo(zoomAround(v, SIZE, sx, sy, v.zoom - Math.sign(e.deltaY) * WHEEL_STEP));
    };
    el.addEventListener('wheel', onwheel, { passive: false });
    return () => el.removeEventListener('wheel', onwheel);
  });

  function recentre() {
    next = null;
    view = { lat: car[0], lon: car[1], zoom: HOME_ZOOM };
  }
</script>

<div class="map" class:strip={!!onopen} bind:clientWidth={W} bind:clientHeight={H}>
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
      <radialGradient id="{uid}-cone" cx="0" cy="0" r="46" gradientUnits="userSpaceOnUse">
        <stop offset="0" stop-color="var(--m-gold)" stop-opacity=".55" />
        <stop offset="1" stop-color="var(--m-gold)" stop-opacity="0" />
      </radialGradient>
    </defs>
    <g class="streets" class:empty={shown.length === 0}>
      <g {transform}>
        {#each AREAS as layer}<path d={paths[layer]} class={layer} fill-rule="evenodd" />{/each}
        {#each ROADS as [layer, width]}
          {#if layer === 'minor' || layer === 'major'}
            <path d={paths[layer]} class="casing" stroke-width={(width + 1.6) * weight} vector-effect="non-scaling-stroke" />
          {/if}
        {/each}
        {#each ROADS as [layer, width]}
          <path d={paths[layer]} class="road {layer}" stroke-width={width * weight} vector-effect="non-scaling-stroke" />
        {/each}
      </g>
      {#each labels as l, i}
        <path id="{uid}-street{i}" d={l.d} fill="none" />
        <text class="label"><textPath href="#{uid}-street{i}" startOffset="50%" text-anchor="middle">{l.name}</textPath></text>
      {/each}
    </g>
    <g transform="translate({pin[0]} {pin[1]})">
      {#if hasHeading(location)}
        <path d="M0 0 L {coneTip(-1)} A 46 46 0 0 1 {coneTip(1)} Z" fill="url(#{uid}-cone)" transform="rotate({location.heading})" />
      {/if}
      <circle r="15" class="halo" />
      <circle r="6.5" class="dot" />
    </g>
  </svg>
  <span class="badge">Parked {agoLower(location.updated, now)}</span>
  {#if failed}
    <span class="state bad" title={failed}>Map unavailable</span>
  {:else if loading > 0 && shown.length === 0}
    <span class="state">Loading map…</span>
  {/if}
  {#if moved}
    <button class="recentre" title="Back to the car" aria-label="Back to the car" onclick={recentre}><Icon name="locate" size={15} /></button>
  {/if}
  <span class="attr">© OpenMapTiles · Data from OpenStreetMap</span>
  {#if onopen}
    <button class="open" onclick={onopen} aria-label="Open the map"></button>
  {/if}
</div>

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
    border-radius: var(--radius-lg);
    background: var(--m-bg);
  }
  /* Same gap as between the Car tab's other panels. */
  .map.strip {
    flex: 1 0 128px;
    margin-top: 6px;
  }
  :global(:root[data-theme='light']) .map {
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
  svg {
    position: absolute;
    inset: 0;
    display: block;
    cursor: grab;
    touch-action: none;
  }
  svg.dragging {
    cursor: grabbing;
  }
  .open {
    position: absolute;
    inset: 0;
    border-radius: var(--radius-lg);
  }
  .open:focus-visible {
    outline: 2px solid var(--gold);
    outline-offset: -2px;
  }
  .streets {
    transition: opacity var(--motion-map-fade) ease-out;
  }
  .streets.empty {
    opacity: 0;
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
  .badge,
  .state {
    top: 8px;
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
  }
  .badge {
    left: 8px;
    pointer-events: none;
  }
  .state {
    right: 8px;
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
    right: 8px;
    bottom: 8px;
    font-size: 9px;
    padding: 0 4px;
    border-radius: 3px;
    color: var(--tx3);
    pointer-events: none;
  }
</style>
