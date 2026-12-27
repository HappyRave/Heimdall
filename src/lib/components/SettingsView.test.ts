// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { settings as defaults } from '#lib/demo/fixtures.ts';
import type { Settings } from '#lib/types.ts';
import SettingsView from './SettingsView.svelte';

function setup(accept = true) {
  const settings = defaults();
  const onsave = vi.fn(async (_: Settings) => accept);
  const onsignout = vi.fn();
  const onopenlogs = vi.fn();
  render(SettingsView, {
    settings,
    email: 'driver@example.com',
    version: '1.2.3',
    update: { state: 'upToDate', checkedAt: 1000 },
    now: 61_000,
    onsave,
    onsignout,
    oncheckupdate: vi.fn(),
    oninstallupdate: vi.fn(),
    onopenlogs,
  });
  return { settings, onsave, onsignout, onopenlogs };
}

const input = (selector: string) => document.querySelector(selector) as HTMLInputElement;

describe('SettingsView', () => {
  it('renames the car with the trimmed name, and only when it changed', async () => {
    const { settings, onsave } = setup();
    const name = input('input.name');
    await fireEvent.blur(name, { target: { value: '  Ghost ' } });
    expect(onsave).toHaveBeenLastCalledWith({ ...settings, carName: 'Ghost' });
    onsave.mockClear();
    await fireEvent.blur(name, { target: { value: settings.carName } });
    await fireEvent.blur(name, { target: { value: '   ' } });
    expect(onsave).not.toHaveBeenCalled();
    // A blank name is not a name: the field shows the saved one again.
    expect(name.value).toBe(settings.carName);
  });

  it('saves each choice and toggle', async () => {
    const { settings, onsave } = setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Manual' }));
    expect(onsave).toHaveBeenLastCalledWith({ ...settings, refreshMinutes: null });
    await fireEvent.click(screen.getByRole('button', { name: 'Dark' }));
    expect(onsave).toHaveBeenLastCalledWith({ ...settings, theme: 'dark' });
    await fireEvent.click(screen.getByRole('switch', { name: 'Climate on' }));
    expect(onsave).toHaveBeenLastCalledWith({ ...settings, notify: { ...settings.notify, climateReady: true } });
  });

  it('an empty price hides costs', async () => {
    const { settings, onsave } = setup();
    await fireEvent.change(input('input[step="0.01"]'), { target: { value: '' } });
    expect(onsave).toHaveBeenLastCalledWith({ ...settings, pricePerKwh: null });
  });

  it('a number the app refuses snaps back to the saved one', async () => {
    const { settings } = setup(false);
    const capacity = input('input[step="0.5"]');
    await fireEvent.change(capacity, { target: { value: '5000' } });
    await vi.waitFor(() => expect(capacity.value).toBe(String(settings.capacityKwh)));
  });

  it('signs out', async () => {
    const { onsignout } = setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
    expect(onsignout).toHaveBeenCalledOnce();
  });

  it('opens the logs', async () => {
    const { onopenlogs } = setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Open logs' }));
    expect(onopenlogs).toHaveBeenCalledOnce();
  });
});
