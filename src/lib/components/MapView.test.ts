// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api.ts';
import { CommandTracker } from '#lib/command-tracker.svelte.ts';
import { location } from '#lib/demo/fixtures.ts';
import MapView from './MapView.svelte';

vi.mock('#lib/api.ts', () => ({ api: { openMaps: vi.fn(), car: vi.fn(), mapTile: vi.fn(() => new Promise(() => {})) } }));
const openMaps = vi.mocked(api.openMaps);
const car = vi.mocked(api.car);

const NOW_S = 1_750_000_000;

describe('MapView', () => {
  it('says when the car reported no position', () => {
    render(MapView, { location: null, tracker: new CommandTracker(), now: NOW_S * 1000, onerror: vi.fn() });
    expect(screen.getByText("The car hasn't reported a parked position.")).toBeTruthy();
  });

  it('opens the spot in Google Maps and reports when it cannot', async () => {
    const onerror = vi.fn();
    openMaps.mockRejectedValue('No browser');
    render(MapView, { location: location(NOW_S), tracker: new CommandTracker(), now: NOW_S * 1000, onerror });
    await fireEvent.click(screen.getByRole('button', { name: 'Google Maps' }));
    expect(openMaps).toHaveBeenCalledWith(50.827, 4.3718);
    await vi.waitFor(() => expect(onerror).toHaveBeenCalledWith('No browser'));
  });

  it('flashes the lights, and says so while it is sent', async () => {
    const tracker = new CommandTracker();
    car.mockResolvedValue({ sent: 'sent' });
    render(MapView, { location: location(NOW_S), tracker, now: NOW_S * 1000, onerror: vi.fn() });
    await fireEvent.click(screen.getByRole('button', { name: 'Flash' }));
    expect(car).toHaveBeenCalledWith('flash', 'flash', {});
    tracker.phases = { flash: 'sending' };
    await vi.waitFor(() => expect((screen.getByRole('button', { name: 'Sent' }) as HTMLButtonElement).disabled).toBe(true));
  });
});
