export type BarFit = { seg: number; gap: number; used: number; pad: number };

/**
 * Lays out `count` light-bar segments across `width` CSS px, snapped to whole screen pixels at `dpr`
 * so every segment and gap draws the same width. The gap is about a third of the step; whatever
 * doesn't divide evenly is split on both sides. All results are in CSS px.
 */
export function fitBar(width: number, dpr: number, count: number): BarFit {
  const total = Math.round(width * dpr);
  const step = Math.max(2, Math.floor(total / count));
  const g = Math.max(1, Math.round(step / 3));
  const s = step - g;
  const used = count * step - g;
  return { seg: s / dpr, gap: g / dpr, used: used / dpr, pad: Math.floor((total - used) / 2) / dpr };
}
