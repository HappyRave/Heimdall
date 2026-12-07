import { placer, type Size, type View } from './map-draw.ts';
import type { NamedStreet } from './types.ts';

type Pt = [number, number];
type Box = { x0: number; y0: number; x1: number; y1: number };
export type Label = { name: string; d: string };

const EDGE = 10;
/** Height of the attribution strip along the bottom edge. */
const ATTRIBUTION = 24;
/** The "Parked … ago" badge in the top-left corner. */
const BADGE: Box = { x0: 0, y0: 0, x1: 120, y1: 34 };
/** Width of one character at 9 px type, and the space kept at each end of a name. */
const CHAR = 5.2;
const PAD = 12;
/** Closest two names may come to each other. */
const GAP = 12;
/** Step when sliding a name along its street to get clear of something. */
const SLIDE = 6;
const MAJOR_BONUS = 1.6;
/** A street that already has its name on screen keeps it unless another is far more deserving. */
const KEEP_BONUS = 3;

export const labelLength = (name: string) => name.length * CHAR + 2 * PAD;

const dist = (a: Pt, b: Pt) => Math.hypot(b[0] - a[0], b[1] - a[1]);
const inBox = ([x, y]: Pt, b: Box) => x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1;

/** The part of segment `a→b` inside the box (Liang–Barsky), or `null`. */
export function clip(a: Pt, b: Pt, box: Box): [Pt, Pt] | null {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  let t0 = 0;
  let t1 = 1;
  for (const [p, q] of [
    [-dx, a[0] - box.x0],
    [dx, box.x1 - a[0]],
    [-dy, a[1] - box.y0],
    [dy, box.y1 - a[1]],
  ]) {
    if (p === 0) {
      if (q < 0) return null;
    } else {
      const t = q / p;
      if (p < 0) t0 = Math.max(t0, t);
      else t1 = Math.min(t1, t);
      if (t0 > t1) return null;
    }
  }
  return [
    [a[0] + t0 * dx, a[1] + t0 * dy],
    [a[0] + t1 * dx, a[1] + t1 * dy],
  ];
}

/** The unbroken stretches of a line that lie inside the box. */
export function runsInside(pts: Pt[], box: Box): Pt[][] {
  const runs: Pt[][] = [];
  let run: Pt[] = [];
  const close = () => {
    if (run.length > 1) runs.push(run);
    run = [];
  };
  for (let i = 1; i < pts.length; i++) {
    const seg = clip(pts[i - 1], pts[i], box);
    if (!seg) {
      close();
      continue;
    }
    const [a, b] = seg;
    if (run.length === 0 || dist(run[run.length - 1], a) > 0.01) {
      close();
      run.push(a);
    }
    run.push(b);
    if (dist(b, pts[i]) > 0.01) close();
  }
  close();
  return runs;
}

function length(run: Pt[]): number {
  let l = 0;
  for (let i = 1; i < run.length; i++) l += dist(run[i - 1], run[i]);
  return l;
}

/** The point `d` px along the line. */
function along(run: Pt[], d: number): Pt {
  let left = d;
  for (let i = 1; i < run.length; i++) {
    const seg = dist(run[i - 1], run[i]);
    if (left <= seg && seg > 0) {
      const t = left / seg;
      return [run[i - 1][0] + t * (run[i][0] - run[i - 1][0]), run[i - 1][1] + t * (run[i][1] - run[i - 1][1])];
    }
    left -= seg;
  }
  return run[run.length - 1];
}

/** The piece of the line between `from` and `to` px along it. */
function slice(run: Pt[], from: number, to: number): Pt[] {
  const out: Pt[] = [along(run, from)];
  let at = 0;
  for (let i = 1; i < run.length; i++) {
    at += dist(run[i - 1], run[i]);
    if (at > from && at < to) out.push(run[i]);
  }
  out.push(along(run, to));
  return out;
}

/** How far along the line the point nearest to `p` is. */
function nearestAlong(run: Pt[], p: Pt): number {
  let best = 0;
  let bestD = Infinity;
  let at = 0;
  for (let i = 1; i < run.length; i++) {
    const [a, b] = [run[i - 1], run[i]];
    const seg = dist(a, b);
    const t = seg === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / (seg * seg)));
    const d = dist(p, [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
    if (d < bestD) {
      bestD = d;
      best = at + t * seg;
    }
    at += seg;
  }
  return best;
}

/** Points every few px along a line, to test it against obstacles. */
function samples(run: Pt[]): Pt[] {
  const l = length(run);
  return Array.from({ length: Math.ceil(l / 6) + 1 }, (_, i) => along(run, Math.min(l, i * 6)));
}

type Candidate = { name: string; run: Pt[]; centre: number; need: number; score: number };

/** The window of the street the name sits on: as near its anchor as possible, clear of the badge and other names. */
function place(c: Candidate, taken: Pt[]): Pt[] | null {
  const l = length(c.run);
  const lo = c.need / 2;
  const hi = l - c.need / 2;
  for (let k = 0; c.centre - k * SLIDE >= lo || c.centre + k * SLIDE <= hi; k++) {
    for (const centre of k === 0 ? [c.centre] : [c.centre + k * SLIDE, c.centre - k * SLIDE]) {
      if (centre < lo || centre > hi) continue;
      const win = slice(c.run, centre - c.need / 2, centre + c.need / 2);
      const pts = samples(win);
      if (pts.some((p) => inBox(p, BADGE) || taken.some((q) => dist(p, q) < GAP))) continue;
      return win;
    }
  }
  return null;
}

/**
 * Up to `count` street names on screen. Each sits on an unbroken stretch of its street, as close as
 * it can to the street's own midpoint so it moves with the map instead of sliding about, clear of the
 * badge, the attribution and the other names, reading left to right. Main streets and the names in
 * `keep` (those shown a moment ago) win ties, so names stay put while the map is dragged.
 */
export function pickLabels(names: NamedStreet[], v: View, size: Size, count: number, keep: string[] = []): Label[] {
  const toScreen = placer(v, size);
  const box: Box = { x0: EDGE, y0: EDGE, x1: size.width - EDGE, y1: size.height - ATTRIBUTION };
  const candidates: Candidate[] = [];
  for (const n of names) {
    const pts = n.line.map(toScreen);
    const anchor = along(pts, length(pts) / 2);
    const need = labelLength(n.name);
    for (const run of runsInside(pts, box)) {
      const l = length(run);
      if (l < need) continue;
      const centre = Math.max(need / 2, Math.min(l - need / 2, nearestAlong(run, anchor)));
      const score = l * (n.major ? MAJOR_BONUS : 1) * (keep.includes(n.name) ? KEEP_BONUS : 1);
      candidates.push({ name: n.name, run, centre, need, score });
    }
  }
  candidates.sort((a, b) => b.score - a.score);

  const labels: Label[] = [];
  const taken: Pt[] = [];
  for (const c of candidates) {
    if (labels.length === count) break;
    if (labels.some((l) => l.name === c.name)) continue;
    const win = place(c, taken);
    if (!win) continue;
    taken.push(...samples(win));
    const ordered = win[0][0] > win[win.length - 1][0] ? [...win].reverse() : win;
    labels.push({ name: c.name, d: ordered.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('') });
  }
  return labels;
}
