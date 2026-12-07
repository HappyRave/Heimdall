import { describe, expect, it } from 'vitest';
import { fitBar } from './lightbar.ts';

describe('fitBar', () => {
  it('fits 50 whole-pixel segments in the popup at 100 %', () => {
    expect(fitBar(308, 1, 50)).toEqual({ seg: 4, gap: 2, used: 298, pad: 5 });
  });

  it('keeps every segment and gap a whole number of screen pixels at other scalings', () => {
    for (const dpr of [1.25, 1.5, 1.75, 2]) {
      const f = fitBar(308, dpr, 50);
      for (const v of [f.seg, f.gap, f.pad]) {
        expect(Number.isInteger(Math.round(v * dpr * 1000) / 1000)).toBe(true);
      }
      expect(f.used + 2 * f.pad).toBeLessThanOrEqual(308);
      expect(f.seg).toBeGreaterThan(f.gap);
    }
  });

  it('never fits wider than the row', () => {
    for (let width = 200; width <= 400; width++) {
      expect(fitBar(width, 1.25, 50).used).toBeLessThanOrEqual(width);
    }
  });
});
