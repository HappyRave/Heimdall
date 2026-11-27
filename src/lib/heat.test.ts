import { describe, expect, it } from 'vitest';
import { shownHeat } from './heat';
import type { Climate, Heat } from './types';

const preset: Heat = { fl: 2, fr: 0, rl: 0, rr: 1, wheel: 3 };
const climate = (c: Partial<Climate>): Climate => ({
  running: false,
  starting: false,
  minutes_left: 0,
  target_c: null,
  cabin_c: null,
  seats: { fl: null, fr: null, rl: null, rr: null },
  wheel: null,
  ...c,
});

describe('shownHeat', () => {
  it('shows the preset while climate is off', () => {
    expect(shownHeat(climate({ seats: { fl: 3, fr: 3, rl: 3, rr: 3 }, wheel: 0 }), preset)).toEqual(preset);
    expect(shownHeat(null, preset)).toEqual(preset);
  });

  it('falls back to the started levels where the running car reports nothing', () => {
    // A Polestar 2 heats the wheel at 3 but reports nothing for it.
    expect(shownHeat(climate({ running: true }), preset)).toEqual(preset);
  });

  it("prefers the car's own report, including off", () => {
    const shown = shownHeat(climate({ running: true, seats: { fl: 0, fr: 3, rl: null, rr: null }, wheel: 1 }), preset);
    expect(shown).toEqual({ fl: 0, fr: 3, rl: 0, rr: 1, wheel: 1 });
  });

  it('counts a starting climate as running', () => {
    expect(shownHeat(climate({ starting: true, wheel: 2 }), preset).wheel).toBe(2);
  });
});
