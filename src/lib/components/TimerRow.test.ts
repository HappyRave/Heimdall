// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api.ts';
import { CommandTracker } from '#lib/command-tracker.svelte.ts';
import { timers } from '#lib/demo/fixtures.ts';
import TimerRow from './TimerRow.svelte';

vi.mock('#lib/api.ts', () => ({ api: { car: vi.fn(), climateTimers: vi.fn() } }));
const car = vi.mocked(api.car);
const climateTimers = vi.mocked(api.climateTimers);

const setup = () => render(TimerRow, { tracker: new CommandTracker() });
const button = (name: string) => screen.getByRole('button', { name }) as HTMLButtonElement;

describe('TimerRow', () => {
  beforeEach(() => {
    car.mockReset().mockResolvedValue({ sent: 'sent' });
    climateTimers.mockReset().mockResolvedValue(timers());
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('reads the timers, then shows the first one', async () => {
    climateTimers.mockResolvedValue([{ ...timers()[0], id: 'b', index: 1, hour: 9 }, ...timers()]);
    setup();
    expect(screen.getByText('Reading climate timers…')).toBeTruthy();
    expect(await screen.findByText('Ready at 07:30')).toBeTruthy();
    expect(screen.getByText('Mon–Fri')).toBeTruthy();
  });

  it('says when the timers could not be read', async () => {
    climateTimers.mockRejectedValue('The car is offline');
    setup();
    expect((await screen.findByText('Climate timers unavailable')).title).toBe('The car is offline');
  });

  it('adds a timer, and reads the timers again once the car has it', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    climateTimers.mockResolvedValue([]);
    setup();
    await vi.advanceTimersByTimeAsync(0);
    await fireEvent.click(screen.getByText(/No climate timer/));
    expect((document.querySelector('input[type="time"]') as HTMLInputElement).value).toBe('07:30');
    const saturday = document.querySelectorAll('.days button')[5];
    await fireEvent.click(saturday);
    expect(saturday.classList.contains('on')).toBe(true);
    await fireEvent.click(button('Set timer'));
    expect(car).toHaveBeenCalledWith('climateTimer', 'set_climate_timer', { id: '', hour: 7, minute: 30, active: true, weekdays: [1, 2, 3, 4, 5, 6] });
    await vi.advanceTimersByTimeAsync(0);
    expect(screen.getByText('Ready at 07:30')).toBeTruthy();
    expect(climateTimers).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(8_000);
    expect(climateTimers).toHaveBeenCalledTimes(2);
  });

  it('switches a timer off with the rest of it unchanged', async () => {
    setup();
    await fireEvent.click(await screen.findByRole('switch', { name: 'Climate timer' }));
    expect(car).toHaveBeenCalledWith('climateTimer', 'set_climate_timer', { id: 'demo-1', hour: 7, minute: 30, active: false, weekdays: [1, 2, 3, 4, 5] });
    await vi.waitFor(() => expect(screen.getByRole('switch').getAttribute('aria-checked')).toBe('false'));
  });

  it('removes a timer', async () => {
    setup();
    await fireEvent.click(await screen.findByText('Ready at 07:30'));
    await fireEvent.click(button('Remove'));
    expect(car).toHaveBeenCalledWith('climateTimer', 'delete_climate_timer', { id: 'demo-1' });
    expect(await screen.findByText(/No climate timer/)).toBeTruthy();
  });

  it('a reread that started before a change cannot undo it', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    setup();
    await vi.advanceTimersByTimeAsync(0);
    const toggle = () => screen.getByRole('switch', { name: 'Climate timer' });
    await fireEvent.click(toggle());
    await vi.advanceTimersByTimeAsync(0);
    // The reread after the first change is under way when the second change is sent.
    let reread!: (t: ReturnType<typeof timers>) => void;
    climateTimers.mockReturnValueOnce(new Promise((r) => (reread = r)));
    await vi.advanceTimersByTimeAsync(8_000);
    await fireEvent.click(toggle());
    await vi.advanceTimersByTimeAsync(0);
    expect(toggle().getAttribute('aria-checked')).toBe('true');
    reread([{ ...timers()[0], active: false }]);
    await vi.advanceTimersByTimeAsync(0);
    expect(toggle().getAttribute('aria-checked')).toBe('true');
  });

  it('keeps the edit open when the car refuses it, and cancel drops it', async () => {
    car.mockRejectedValue('The car is offline');
    setup();
    await fireEvent.click(await screen.findByText('Ready at 07:30'));
    await fireEvent.input(document.querySelector('input[type="time"]')!, { target: { value: '06:15' } });
    await fireEvent.click(button('Set timer'));
    await vi.waitFor(() => expect(car).toHaveBeenCalled());
    expect(button('Set timer')).toBeTruthy();
    await fireEvent.click(button('Cancel'));
    expect(screen.getByText('Ready at 07:30')).toBeTruthy();
  });
});
