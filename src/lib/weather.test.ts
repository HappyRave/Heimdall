import { describe, expect, it, vi } from 'vitest';
import { weatherIcon } from './weather.ts';

describe('weatherIcon', () => {
  it('splits clear and partly cloudy into day and night', () => {
    expect(weatherIcon(0, true)).toBe('clear-day');
    expect(weatherIcon(0, false)).toBe('clear-night');
    expect(weatherIcon(2, true)).toBe('partly-day');
    expect(weatherIcon(1, false)).toBe('partly-night');
  });

  it('folds showers and freezing kinds into their family', () => {
    expect(weatherIcon(3, false)).toBe('cloudy');
    expect(weatherIcon(48, true)).toBe('fog');
    expect(weatherIcon(57, true)).toBe('drizzle');
    expect(weatherIcon(66, true)).toBe('rain');
    expect(weatherIcon(81, true)).toBe('rain');
    expect(weatherIcon(77, true)).toBe('snow');
    expect(weatherIcon(86, true)).toBe('snow');
    expect(weatherIcon(99, true)).toBe('thunder');
  });

  it('reports a code it does not know', () => {
    const log = vi.spyOn(console, 'error').mockImplementation(() => {});
    expect(weatherIcon(42, true)).toBeNull();
    expect(log).toHaveBeenCalledOnce();
    log.mockRestore();
  });
});
