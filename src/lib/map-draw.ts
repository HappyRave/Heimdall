import type { CarLocation, MapPoint, MapShape } from './types.ts';

/** Whether the heading is worth drawing: a car that leaves heading, altitude and speed all at 0 reports none of them. */
export function hasHeading(loc: CarLocation): boolean {
  return loc.heading !== 0 || loc.altitude !== 0 || loc.speed !== 0;
}

const TILE = 256;
/** The scale the map opens at: Web Mercator zoom 16, about 1.5 m per px here. */
export const HOME_ZOOM = 16;
/** From a neighbourhood (2 levels out) to building level (2 levels in). */
export const MIN_ZOOM = 14;
export const MAX_ZOOM = 18;
/** OpenFreeMap tile zooms the app fetches. */
const MIN_TILE_ZOOM = 12;
const MAX_TILE_ZOOM = 14;
/** How far the map may be dragged from the car, in metres. */
export const MAX_PAN_M = 3000;

/** Centre and zoom of what the minimap shows; `zoom` may be fractional. */
export type View = { lat: number; lon: number; zoom: number };
export type Size = { width: number; height: number };

export function project(lat: number, lon: number, zoom: number): [number, number] {
  const n = 2 ** zoom * TILE;
  const rad = (lat * Math.PI) / 180;
  return [((lon + 180) / 360) * n, ((1 - Math.log(Math.tan(rad) + 1 / Math.cos(rad)) / Math.PI) / 2) * n];
}

export function unproject(x: number, y: number, zoom: number): MapPoint {
  const n = 2 ** zoom * TILE;
  const lat = (Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / n))) * 180) / Math.PI;
  return [lat, (x / n) * 360 - 180];
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Coarser tiles for zoomed-out views, so a wide view stays a few small downloads. */
export function tileZoom(viewZoom: number): number {
  return clamp(Math.floor(viewZoom) - 2, MIN_TILE_ZOOM, MAX_TILE_ZOOM);
}

/** The tiles covering the view plus `margin` px around it. */
export function tilesForView(v: View, size: Size, margin = 40): { z: number; x: number; y: number }[] {
  const z = tileZoom(v.zoom);
  const [px, py] = project(v.lat, v.lon, z);
  const tilePx = TILE * 2 ** (v.zoom - z);
  const n = 2 ** z;
  const span = (c: number, half: number) => {
    const lo = Math.max(0, Math.floor(c - half));
    const hi = Math.min(n - 1, Math.floor(c + half));
    return Array.from({ length: hi - lo + 1 }, (_, i) => lo + i);
  };
  const xs = span(px / TILE, (size.width / 2 + margin) / tilePx);
  const ys = span(py / TILE, (size.height / 2 + margin) / tilePx);
  return ys.flatMap((y) => xs.map((x) => ({ z, x, y })));
}

/** Places coordinates on screen for a view; north up, the view centre in the middle. */
export function placer(v: View, size: Size): (p: MapPoint) => [number, number] {
  const [cx, cy] = project(v.lat, v.lon, v.zoom);
  return ([lat, lon]) => {
    const [x, y] = project(lat, lon, v.zoom);
    return [x - cx + size.width / 2, y - cy + size.height / 2];
  };
}

/** Places coordinates in a fixed world frame at the home zoom, origin on `origin`. */
export function worldPlacer(origin: MapPoint): (p: MapPoint) => [number, number] {
  const [ox, oy] = project(origin[0], origin[1], HOME_ZOOM);
  return ([lat, lon]) => {
    const [x, y] = project(lat, lon, HOME_ZOOM);
    return [x - ox, y - oy];
  };
}

/** Moves the view by a drag of `dx, dy` screen px. */
export function panBy(v: View, dx: number, dy: number): View {
  const [x, y] = project(v.lat, v.lon, v.zoom);
  const [lat, lon] = unproject(x - dx, y - dy, v.zoom);
  return { lat, lon, zoom: v.zoom };
}

/** Zooms to `zoom` keeping the point under screen position `sx, sy` where it is. */
export function zoomAround(v: View, size: Size, sx: number, sy: number, zoom: number): View {
  const z = clamp(zoom, MIN_ZOOM, MAX_ZOOM);
  const [cx, cy] = project(v.lat, v.lon, v.zoom);
  const [plat, plon] = unproject(cx + sx - size.width / 2, cy + sy - size.height / 2, v.zoom);
  const [px, py] = project(plat, plon, z);
  const [lat, lon] = unproject(px - (sx - size.width / 2), py - (sy - size.height / 2), z);
  return { lat, lon, zoom: z };
}

function metres(a: MapPoint, b: MapPoint): number {
  const r = 6_371_000;
  const toRad = Math.PI / 180;
  const dLat = (b[0] - a[0]) * toRad;
  const dLon = (b[1] - a[1]) * toRad * Math.cos(((a[0] + b[0]) / 2) * toRad);
  return r * Math.hypot(dLat, dLon);
}

/** Keeps the view within `MAX_PAN_M` of the car and within the zoom range. */
export function limit(v: View, car: MapPoint): View {
  const zoom = clamp(v.zoom, MIN_ZOOM, MAX_ZOOM);
  const d = metres(car, [v.lat, v.lon]);
  if (d <= MAX_PAN_M) return { ...v, zoom };
  const f = MAX_PAN_M / d;
  return { lat: car[0] + (v.lat - car[0]) * f, lon: car[1] + (v.lon - car[1]) * f, zoom };
}

/** One SVG path for a whole layer; areas close their rings, and holes wind the other way so nonzero filling leaves them open. */
export function layerPath(shapes: MapShape[], place: (p: MapPoint) => [number, number], closed: boolean): string {
  let d = '';
  for (const shape of shapes) {
    for (const ring of shape) {
      ring.forEach((p, i) => {
        const [x, y] = place(p);
        d += `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`;
      });
      if (closed) d += 'Z';
    }
  }
  return d;
}
