// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { CommandTracker } from '#lib/command-tracker.svelte.ts';
import { status } from '#lib/demo/fixtures.ts';
import type { Climate, CommandPhase, Heat } from '#lib/types.ts';
import ClimateTile from './ClimateTile.svelte';

vi.mock('#lib/api.ts', () => ({ api: { climateTimers: vi.fn(() => new Promise(() => {})) } }));

const idle = status('parked', 0).climate!;
const shown: Heat = { fl: 1, fr: 0, rl: 2, rr: 0, wheel: 3 };
const preset: Heat = { fl: 3, fr: 0, rl: 0, rr: 1, wheel: 2 };

function setup(climate: Climate | null = idle, phase?: CommandPhase) {
  const tracker = new CommandTracker();
  if (phase) tracker.phases = { climate: phase };
  const props = { onstart: vi.fn(), onstop: vi.fn(), onpreset: vi.fn(), onrear: vi.fn() };
  render(ClimateTile, { tracker, climate, shown, preset, rearOpen: true, ...props });
  return props;
}

const chip = (label: string) => screen.getByRole('button', { name: new RegExp(`^${label}`) }) as HTMLButtonElement;
const level = (label: string) => chip(label).querySelectorAll('.lv b.on').length;

describe('ClimateTile', () => {
  it('chips show the heat in use and a tap moves the preset to its next level', async () => {
    const { onpreset } = setup();
    expect([level('Left'), level('Right'), level('Wheel'), level('Rear left'), level('Rear right')]).toEqual([1, 0, 3, 2, 0]);
    await fireEvent.click(chip('Left'));
    expect(onpreset).toHaveBeenLastCalledWith({ ...preset, fl: 0 });
    await fireEvent.click(chip('Rear right'));
    expect(onpreset).toHaveBeenLastCalledWith({ ...preset, rr: 2 });
  });

  it('starts when idle', async () => {
    const { onstart, onrear } = setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Start' }));
    expect(onstart).toHaveBeenCalledOnce();
    await fireEvent.click(screen.getByRole('button', { name: 'Rear seats and timer' }));
    expect(onrear).toHaveBeenCalledOnce();
  });

  it('offers a quieter Start when the car may not hear it, and none while connecting', () => {
    const props = { tracker: new CommandTracker(), climate: idle, shown, preset, rearOpen: false, onstart: vi.fn(), onstop: vi.fn(), onpreset: vi.fn(), onrear: vi.fn() };
    const start = () => screen.getByRole('button', { name: 'Start' }) as HTMLButtonElement;
    const { unmount } = render(ClimateTile, { ...props, stale: true });
    expect([start().classList.contains('outline'), start().disabled]).toEqual([true, false]);
    unmount();
    render(ClimateTile, { ...props, stale: true, connecting: true });
    expect(start().disabled).toBe(true);
  });

  it('stops while running, and its chips are locked meanwhile', async () => {
    const { onstop } = setup({ ...idle, running: true, minutes_left: 20 });
    expect(chip('Left').disabled && chip('Rear left').disabled).toBe(true);
    await fireEvent.click(screen.getByRole('button', { name: 'Stop' }));
    expect(onstop).toHaveBeenCalledOnce();
  });

  it('cannot start before the car reported its climate', () => {
    setup(null);
    expect((screen.getByRole('button', { name: 'Start' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('says where a command is and blocks another meanwhile', () => {
    setup(idle, 'waiting');
    expect(screen.getByText('Sent · waiting for the car')).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Start' }) as HTMLButtonElement).disabled).toBe(true);
  });
});
