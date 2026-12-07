/** Every animation's timing, in ms. */
export const MOTION = {
  open: 280,
  tab: 220,
  pill: 240,
  segment: 160,
  segmentStep: 7,
  count: 600,
  swap: 260,
  fold: 240,
  mapFade: 320,
  toggle: 150,
  sweep: 2400,
  sweepStep: 60,
} as const;

/** How long after opening a page still counts as part of opening the popup. */
const OPENING_MS = 400;

/** Windows' "Animation effects" setting, as the browser sees it. */
const reduce = matchMedia('(prefers-reduced-motion: reduce)');

/** Whether Windows' animation effects are off. */
export function stillMotion(): boolean {
  return reduce.matches;
}

/** `d`, or 0 when Windows' animation effects are off. */
export function ms(d: number): number {
  return stillMotion() ? 0 : d;
}

// The same timings for CSS, as `--motion-<name>` on the page, kept in step with the setting.
function cssTimings() {
  for (const [name, d] of Object.entries(MOTION)) {
    const prop = '--motion-' + name.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase());
    document.documentElement.style.setProperty(prop, `${ms(d)}ms`);
  }
}
cssTimings();
reduce.addEventListener('change', cssTimings);

/** When the popup last opened, on the `performance.now()` clock. */
export const popup = $state({ openedAt: -Infinity });

/** Whether the popup opened a moment ago, so a page being drawn now is part of opening it. */
export function justOpened(): boolean {
  return performance.now() - popup.openedAt < OPENING_MS;
}
