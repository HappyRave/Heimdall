/** Every animation's timing, in ms. Values from design round 7. */
export const MOTION = {
  open: 280,
  tab: 220,
  segment: 160,
  segmentStep: 7,
  count: 600,
  swap: 260,
  fold: 240,
} as const;

/** Windows' "Animation effects" setting, as the browser sees it. */
const reduce = matchMedia('(prefers-reduced-motion: reduce)');

/** `d`, or 0 when Windows' animation effects are off. */
export function ms(d: number): number {
  return reduce.matches ? 0 : d;
}

/** When the popup last opened, on the `performance.now()` clock. */
export const popup = $state({ openedAt: -Infinity });

/** Whether the popup opened a moment ago, so a page being drawn now is part of opening it. */
export function justOpened(): boolean {
  return performance.now() - popup.openedAt < 400;
}
