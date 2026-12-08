// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api.ts';
import { CommandTracker } from '#lib/command-tracker.svelte.ts';
import { settings as defaults, status } from '#lib/demo/fixtures.ts';
import type { Status } from '#lib/types.ts';
import MainView from './MainView.svelte';

vi.mock('#lib/api.ts', () => ({ api: { car: vi.fn(), climateTimers: vi.fn(() => new Promise(() => {})) } }));
const car = vi.mocked(api.car);

const NOW_S = 1_750_000_000;

function setup(st: Status = status('parked', NOW_S)) {
  const settings = defaults();
  const onsettings = vi.fn(async () => true);
  render(MainView, { status: st, settings, tracker: new CommandTracker(), location: null, now: NOW_S * 1000, onsettings, onmap: vi.fn() });
  return { settings, onsettings };
}

const button = (name: string | RegExp) => screen.getByRole('button', { name });

describe('MainView', () => {
  beforeEach(() => {
    car.mockReset().mockResolvedValue({ sent: 'sent' });
  });

  it('asks before unlocking, and cancel sends nothing', async () => {
    setup();
    await fireEvent.click(button(/^Locked/));
    expect(screen.getByRole('alertdialog', { name: 'Unlock Mako?' })).toBeTruthy();
    expect(document.activeElement).toBe(button('Cancel'));
    await fireEvent.click(button('Cancel'));
    expect(car).not.toHaveBeenCalled();
    await fireEvent.click(button(/^Locked/));
    await fireEvent.click(button('Unlock'));
    expect(car).toHaveBeenCalledWith('lock', 'unlock', {});
    expect(screen.queryByText('Unlock Mako?')).toBeNull();
  });

  it('locks an unlocked car straight away and warns about what is open', async () => {
    setup(status('open', NOW_S));
    expect(document.querySelector('.banner.warn')!.textContent).toContain('Front left window');
    await fireEvent.click(button(/^Unlocked/));
    expect(car).toHaveBeenCalledWith('lock', 'lock', {});
  });

  it('flashes, closes the windows and starts the climate', async () => {
    setup();
    await fireEvent.click(button(/^Flash/));
    await fireEvent.click(button(/^Windows/));
    await fireEvent.click(button('Start'));
    expect(car.mock.calls.map((c) => c[1])).toEqual(['flash', 'close_windows', 'climate_start']);
  });

  it('saves a heat preset and the rear panel through settings', async () => {
    const { settings, onsettings } = setup();
    await fireEvent.click(button(/^Right/));
    expect(onsettings).toHaveBeenLastCalledWith({ ...settings, heat: { ...settings.heat, fr: 1 } });
    await fireEvent.click(button('Rear seats and timer'));
    expect(onsettings).toHaveBeenLastCalledWith({ ...settings, rearSeatsOpen: true });
  });

  it('shows the charge and range', () => {
    setup();
    expect(document.querySelector('.big')!.textContent).toBe('74%');
    expect(screen.getByText('348 km')).toBeTruthy();
  });

  it('says when the car has not reported its battery', () => {
    setup({ ...status('parked', NOW_S), battery: null, locked: null });
    expect(screen.getByText("The car hasn't reported its battery yet.")).toBeTruthy();
    expect((button(/^Lock/) as HTMLButtonElement).disabled).toBe(true);
  });
});
