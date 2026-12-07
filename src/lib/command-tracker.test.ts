import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from './api.ts';
import { CommandTracker } from './command-tracker.svelte.ts';

vi.mock('./api.ts', () => ({ api: { car: vi.fn() } }));
const car = vi.mocked(api.car);

describe('CommandTracker', () => {
  beforeEach(() => {
    car.mockReset();
  });

  it('sends the command for its tile and reports success', async () => {
    car.mockResolvedValue({ sent: 'sent' });
    const t = new CommandTracker();
    expect(await t.run('limit', 'set_target_soc', { level: 80 })).toBe(true);
    expect(car).toHaveBeenCalledWith('limit', 'set_target_soc', { level: 80 });
    expect(t.error).toBeNull();
  });

  it('keeps the error of a failed command until the next one', async () => {
    const t = new CommandTracker();
    car.mockRejectedValue('The car is offline');
    expect(await t.run('lock', 'lock')).toBe(false);
    expect(t.error).toBe('The car is offline');
    car.mockResolvedValue({ sent: 'sent' });
    await t.run('lock', 'lock');
    expect(t.error).toBeNull();
  });

  it('reads busy tiles and their labels from the phases Rust sends', () => {
    const t = new CommandTracker();
    expect([t.busy('lock'), t.label('lock')]).toEqual([false, null]);
    t.phases = { lock: 'sending', climate: 'waiting' };
    expect([t.busy('lock'), t.label('lock')]).toEqual([true, 'Sending']);
    expect(t.label('climate')).toBe('Sent · waiting for the car');
    expect(t.busy('flash')).toBe(false);
  });
});
