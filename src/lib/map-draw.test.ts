import { describe, expect, it } from 'vitest';
import {
  HOME_ZOOM,
  MAX_PAN_M,
  MAX_ZOOM,
  MIN_ZOOM,
  hasHeading,
  layerPath,
  limit,
  panBy,
  placer,
  project,
  tileZoom,
  tilesForView,
  unproject,
  worldPlacer,
  zoomAround,
} from './map-draw.ts';
import type { MapPoint } from './types.ts';

const CAR: MapPoint = [50.827, 4.3718];
const HOME = { lat: CAR[0], lon: CAR[1], zoom: HOME_ZOOM };
const SIZE = { width: 308, height: 220 };

describe('hasHeading', () => {
  const loc = { lat: CAR[0], lon: CAR[1], heading: 0, altitude: 0, speed: 0, updated: null };

  it('is false when heading, altitude and speed are all unreported', () => {
    expect(hasHeading(loc)).toBe(false);
  });

  it('is true when any of them is reported, even a heading of due north', () => {
    expect(hasHeading({ ...loc, heading: 35 })).toBe(true);
    expect(hasHeading({ ...loc, altitude: 52 })).toBe(true);
    expect(hasHeading({ ...loc, speed: 3 })).toBe(true);
  });
});

describe('projection', () => {
  it('matches the standard slippy-map tile for Brussels at zoom 16', () => {
    const [x, y] = project(50.8467, 4.3525, 16);
    expect(Math.floor(x / 256)).toBe(33560);
    expect(Math.floor(y / 256)).toBe(21984);
  });
  it('round-trips through unproject', () => {
    const [x, y] = project(CAR[0], CAR[1], 17.5);
    const [lat, lon] = unproject(x, y, 17.5);
    expect(lat).toBeCloseTo(CAR[0], 9);
    expect(lon).toBeCloseTo(CAR[1], 9);
  });
});

describe('tiles', () => {
  it('uses coarser tiles when zoomed out', () => {
    expect([14, 14.5, 15, 16, 17, 18].map(tileZoom)).toEqual([12, 12, 13, 14, 14, 14]);
  });
  it('covers the home view with the two tiles around Place Flagey', () => {
    expect(tilesForView(HOME, SIZE)).toEqual([
      { z: 14, x: 8390, y: 5497 },
      { z: 14, x: 8391, y: 5497 },
    ]);
  });
  it('keeps a zoomed-out view to a few coarse tiles', () => {
    const tiles = tilesForView({ ...HOME, zoom: MIN_ZOOM }, SIZE);
    expect(tiles.every((t) => t.z === 12)).toBe(true);
    expect(tiles.length).toBeLessThanOrEqual(4);
  });
  it('needs no more tiles when zoomed in', () => {
    const tiles = tilesForView({ ...HOME, zoom: MAX_ZOOM }, SIZE);
    expect(tiles.length).toBeLessThanOrEqual(2);
    expect(tiles.every((t) => t.z === 14)).toBe(true);
  });
});

describe('placers', () => {
  it('puts the view centre in the middle, north up', () => {
    const place = placer(HOME, SIZE);
    const [x, y] = place(CAR);
    expect(x).toBeCloseTo(154);
    expect(y).toBeCloseTo(110);
    expect(place([CAR[0] + 0.001, CAR[1]])[1]).toBeLessThan(110);
    expect(place([CAR[0], CAR[1] + 0.001])[0]).toBeGreaterThan(154);
  });
  it('world frame has the car at the origin at home zoom scale', () => {
    const world = worldPlacer(CAR);
    expect(world(CAR)).toEqual([0, 0]);
    expect(world([CAR[0], CAR[1] + 0.001])[0]).toBeCloseTo(46.6, 0);
  });
});

describe('pan and zoom', () => {
  it('dragging right moves the map right, so the centre goes west', () => {
    const v = panBy(HOME, 46, 0);
    expect(v.lon).toBeLessThan(CAR[1]);
    expect(v.lon).toBeCloseTo(CAR[1] - 0.001, 4);
    expect(v.lat).toBeCloseTo(CAR[0], 9);
  });
  it('zooming keeps the point under the cursor in place', () => {
    const sx = 250;
    const sy = 60;
    const under = (v: typeof HOME) => {
      const [cx, cy] = project(v.lat, v.lon, v.zoom);
      return unproject(cx + sx - 154, cy + sy - 110, v.zoom);
    };
    const before = under(HOME);
    const after = under(zoomAround(HOME, SIZE, sx, sy, 17.5));
    expect(after[0]).toBeCloseTo(before[0], 7);
    expect(after[1]).toBeCloseTo(before[1], 7);
  });
  it('zooming at the centre keeps the centre', () => {
    const v = zoomAround(HOME, SIZE, 154, 110, 17);
    expect(v.lat).toBeCloseTo(CAR[0], 9);
    expect(v.zoom).toBe(17);
  });
  it('clamps zoom and keeps the view near the car', () => {
    expect(zoomAround(HOME, SIZE, 154, 110, 25).zoom).toBe(MAX_ZOOM);
    expect(limit({ ...HOME, zoom: 3 }, CAR).zoom).toBe(MIN_ZOOM);
    const far = limit({ lat: CAR[0] + 0.1, lon: CAR[1], zoom: 16 }, CAR);
    const dLat = (far.lat - CAR[0]) * 111_195;
    expect(dLat).toBeCloseTo(MAX_PAN_M, -1);
    expect(limit(HOME, CAR)).toEqual(HOME);
  });
});

describe('layerPath', () => {
  const place = placer(HOME, SIZE);
  const shape = [[CAR, [CAR[0], CAR[1] + 0.001], [CAR[0] + 0.001, CAR[1]]]] as MapPoint[][];
  it('closes areas and leaves lines open', () => {
    expect(layerPath([shape], place, true)).toMatch(/^M154\.0 110\.0L[\d.]+ 110\.0L154\.0 [\d.]+Z$/);
    expect(layerPath([shape], place, false).endsWith('Z')).toBe(false);
  });
});
