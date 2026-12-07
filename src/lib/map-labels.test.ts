import { describe, expect, it } from 'vitest';
import { HOME_ZOOM, panBy, placer, unproject, project } from './map-draw.ts';
import { clip, labelLength, pickLabels, runsInside } from './map-labels.ts';
import type { MapPoint, NamedStreet } from './types.ts';

const CAR: MapPoint = [50.827, 4.3718];
const HOME = { lat: CAR[0], lon: CAR[1], zoom: HOME_ZOOM };
const SIZE = { width: 308, height: 220 };
const BOX = { x0: 10, y0: 10, x1: 298, y1: 196 };

/** A street through screen points (at the home view), as the map data would hold it. */
function street(name: string, screen: [number, number][], major = false): NamedStreet {
  const [cx, cy] = project(CAR[0], CAR[1], HOME_ZOOM);
  return { name, major, line: screen.map(([x, y]) => unproject(cx + x - 154, cy + y - 110, HOME_ZOOM)) };
}

const points = (d: string) => [...d.matchAll(/[ML](-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])] as [number, number]);

/** Distance from a point to the nearest segment of a polyline. */
function offLine(p: [number, number], line: [number, number][]): number {
  let best = Infinity;
  for (let i = 1; i < line.length; i++) {
    const [a, b] = [line[i - 1], line[i]];
    const l2 = (b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2;
    const t = Math.max(0, Math.min(1, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / l2));
    best = Math.min(best, Math.hypot(p[0] - (a[0] + t * (b[0] - a[0])), p[1] - (a[1] + t * (b[1] - a[1]))));
  }
  return best;
}

describe('clipping', () => {
  it('cuts a segment at the box edges', () => {
    expect(clip([0, 100], [400, 100], BOX)).toEqual([
      [10, 100],
      [298, 100],
    ]);
    expect(clip([0, 0], [5, 5], BOX)).toBeNull();
  });
  it('splits a street that leaves and comes back into separate stretches', () => {
    // Out through the bottom edge and back in: two stretches, never a shortcut between them.
    const runs = runsInside(
      [
        [30, 150],
        [100, 260],
        [200, 260],
        [270, 150],
      ],
      BOX,
    );
    expect(runs).toHaveLength(2);
    expect(runs[0][runs[0].length - 1][1]).toBeCloseTo(196);
    expect(runs[1][0][1]).toBeCloseTo(196);
  });
});

describe('pickLabels', () => {
  it('only labels where the name fits, main streets first', () => {
    const labels = pickLabels(
      [street('Rue Courte', [[134, 60], [174, 60]]), street('Chaussée de Vleurgat', [[30, 140], [280, 140]], true), street('Rue Lanfray', [[40, 90], [270, 90]])],
      HOME,
      SIZE,
      3,
    );
    expect(labels.map((l) => l.name)).toEqual(['Chaussée de Vleurgat', 'Rue Lanfray']);
  });

  it('sits on the street, even when the street bends out of view and back', () => {
    // The case from the screenshot: the name used to be drawn along a shortcut across the block.
    // Both ends visible, the middle below the view: the old code joined the ends straight across.
    const bent = street('Rue des Haipes', [
      [40, 60],
      [100, 260],
      [200, 260],
      [260, 60],
    ]);
    const line = bent.line.map(placer(HOME, SIZE));
    const labels = pickLabels([bent], HOME, SIZE, 1);
    expect(labels).toHaveLength(1);
    for (const p of points(labels[0].d)) expect(offLine(p, line)).toBeLessThan(0.5);
  });

  it('is exactly as long as the name needs, and reads left to right', () => {
    const [label] = pickLabels([street('Rue Lesbroussart', [[280, 100], [20, 100]])], HOME, SIZE, 1);
    const pts = points(label.d);
    expect(pts[0][0]).toBeLessThan(pts[pts.length - 1][0]);
    expect(pts[pts.length - 1][0] - pts[0][0]).toBeCloseTo(labelLength('Rue Lesbroussart'), 0);
  });

  it('moves with the map instead of sliding along the street', () => {
    const s = [street('Avenue Longue', [[-400, 120], [700, 120]])];
    const before = points(pickLabels(s, HOME, SIZE, 1)[0].d)[0][0];
    const after = points(pickLabels(s, panBy(HOME, 7, 0), SIZE, 1)[0].d)[0][0];
    expect(after - before).toBeCloseTo(7, 1);
  });

  it('a one-pixel drag never makes a shown name disappear', () => {
    // A street just long enough at the edge: shown names stay while dragging pixel by pixel.
    const names = [street('Rue du Bord', [[150, 60], [400, 60]]), street('Rue Voisine', [[20, 100], [290, 100]])];
    let view = HOME;
    let kept = pickLabels(names, view, SIZE, 2).map((l) => l.name);
    for (let i = 0; i < 20; i++) {
      view = panBy(view, -1, 0);
      const now = pickLabels(names, view, SIZE, 2, kept).map((l) => l.name);
      for (const name of kept) {
        const stillFits = pickLabels(names.filter((n) => n.name === name), view, SIZE, 1).length > 0;
        if (stillFits) expect(now).toContain(name);
      }
      kept = now;
    }
  });

  it('keeps names from overlapping each other', () => {
    const labels = pickLabels(
      [street('Rue Une', [[20, 100], [290, 100]]), street('Rue Deux', [[20, 104], [290, 104]]), street('Rue Trois', [[20, 160], [290, 160]])],
      HOME,
      SIZE,
      3,
    );
    expect(labels.map((l) => l.name)).toEqual(expect.arrayContaining(['Rue Trois']));
    const [a, b] = labels.slice(0, 2).map((l) => points(l.d));
    if (a && b) for (const p of a) for (const q of b) expect(Math.hypot(p[0] - q[0], p[1] - q[1])).toBeGreaterThanOrEqual(11.9);
  });

  it('slides along the street to get clear of the badge', () => {
    const [label] = pickLabels([street('Rue du Coin', [[12, 20], [250, 20]])], HOME, SIZE, 1);
    for (const [x, y] of points(label.d)) expect(x > 120 || y > 34).toBe(true);
  });

  it('keeps off the attribution strip and the edges', () => {
    expect(pickLabels([street('Rue du Bas', [[20, 205], [290, 205]])], HOME, SIZE, 1)).toEqual([]);
  });

  it('a short street gets its name once zoomed in', () => {
    const short = [street('Rue Courte', [[124, 110], [184, 110]])];
    expect(pickLabels(short, HOME, SIZE, 1)).toEqual([]);
    expect(pickLabels(short, { ...HOME, zoom: 17 }, SIZE, 1)).toHaveLength(1);
  });
});
