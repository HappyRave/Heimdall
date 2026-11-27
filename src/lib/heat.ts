import type { Climate, Heat } from './types';

/**
 * Heat levels to show on the chips. While climate runs: what the car reports, and where it reports
 * nothing (a Polestar 2 doesn't report seat or wheel heat) the levels the app started it with.
 * Otherwise the preset for the next start.
 */
export function shownHeat(climate: Climate | null, preset: Heat): Heat {
  if (!climate || !(climate.running || climate.starting)) return preset;
  const s = climate.seats;
  return {
    fl: s.fl ?? preset.fl,
    fr: s.fr ?? preset.fr,
    rl: s.rl ?? preset.rl,
    rr: s.rr ?? preset.rr,
    wheel: climate.wheel ?? preset.wheel,
  };
}
