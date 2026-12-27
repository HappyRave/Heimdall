// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api.ts';
import { CommandTracker } from '#lib/command-tracker.svelte.ts';
import { sensors as sensorsOf, status } from '#lib/demo/fixtures.ts';
import type { Sensors } from '#lib/types.ts';
import SensorsView from './SensorsView.svelte';

vi.mock('#lib/api.ts', () => ({ api: { car: vi.fn() } }));
const car = vi.mocked(api.car);

const NOW_S = 1_750_000_000;
const fresh = () => sensorsOf(status('parked', NOW_S));

function setup(sensors: Sensors | null = fresh()) {
  const r = render(SensorsView, { sensors, tracker: new CommandTracker(), temps: [], location: null, now: NOW_S * 1000 });
  return r;
}

/** The value shown next to a key/value label. */
function cell(label: string): HTMLElement | null {
  const span = [...document.querySelectorAll('.kv span')].find((s) => s.textContent === label);
  return (span?.nextElementSibling as HTMLElement) ?? null;
}

async function release(slider: HTMLInputElement, v: number) {
  await fireEvent.pointerDown(slider);
  slider.value = String(v);
  await fireEvent.input(slider);
  await fireEvent.change(slider);
}

const sliders = () => screen.getAllByRole('slider') as HTMLInputElement[];
const times = () => [...document.querySelectorAll('input[type="time"]')] as HTMLInputElement[];

describe('SensorsView', () => {
  beforeEach(() => {
    car.mockReset();
  });

  it('waits for the first read', () => {
    setup(null);
    expect(screen.getByText('Reading every sensor…')).toBeTruthy();
  });

  it('names the readings that failed above the ones that arrived', () => {
    setup({ ...fresh(), health: null, unread: ['car health', 'odometer'] });
    expect(document.querySelector('.banner.info')!.textContent).toBe("Couldn't read: car health, odometer.");
    expect(cell('Charge')?.textContent).toBe('74%');
  });

  it('shows the battery temperature only on a car that reports it', async () => {
    const s = fresh();
    const { rerender } = setup(s);
    expect(cell('Battery')?.textContent).toBe('11°C');
    expect(cell('Cabin')!.parentElement!.classList.contains('w')).toBe(false);
    await rerender({ sensors: { ...s, temps: { ...s.temps, battery_c: null } } });
    expect(cell('Battery')).toBeNull();
    expect(cell('Cabin')!.parentElement!.classList.contains('w')).toBe(true);
  });

  it('keeps a charge limit the car accepted and drops one it refused', async () => {
    setup();
    const [limit] = sliders();
    car.mockResolvedValueOnce({ sent: 'sent' });
    await release(limit, 60);
    expect(car).toHaveBeenLastCalledWith('limit', 'set_target_soc', { level: 60 });
    await vi.waitFor(() => expect(limit.value).toBe('60'));
    car.mockRejectedValueOnce('The car is offline');
    await release(limit, 90);
    await vi.waitFor(() => expect(limit.value).toBe('80'));
  });

  it('shows the charge limit once, on its slider, and keeps charge and range', () => {
    setup();
    expect(screen.getAllByText('Charge limit')).toHaveLength(1);
    expect(cell('Charge limit')).toBeNull();
    expect(cell('Charge')?.textContent).toBe('74%');
    expect(cell('Range')?.textContent).toBe('348km');
  });

  it('drops an amp limit the car refused', async () => {
    setup();
    const amps = sliders()[1];
    car.mockRejectedValueOnce('The car is offline');
    await release(amps, 10);
    expect(car).toHaveBeenLastCalledWith('amps', 'set_amp_limit', { amps: 10 });
    await vi.waitFor(() => expect(amps.value).toBe('16'));
  });

  it('shows an amp limit without a range as read-only', () => {
    const s = fresh();
    setup({ ...s, charging: { ...s.charging!, amp_range: null } });
    expect(sliders()).toHaveLength(1);
    expect(screen.getByText('Amp limit (range not reported, so not editable)')).toBeTruthy();
  });

  it('sends an edited charge timer and shows it until the next read', async () => {
    const { rerender } = setup();
    expect(screen.queryByText('Send to car')).toBeNull();
    await fireEvent.change(times()[0], { target: { value: '21:00' } });
    expect(screen.getByText('Unsaved change')).toBeTruthy();
    car.mockResolvedValueOnce({ sent: 'sent' });
    await fireEvent.click(screen.getByText('Send to car'));
    expect(car).toHaveBeenLastCalledWith('chargeTimer', 'set_charge_timer', { start: '21:00', stop: '06:00', active: false });
    await vi.waitFor(() => expect(screen.queryByText('Send to car')).toBeNull());
    expect(times()[0].value).toBe('21:00');
    // The next read is what the car really has.
    await rerender({ sensors: fresh() });
    expect(times()[0].value).toBe('22:00');
  });

  it('undoes a charge timer edit, and keeps one the car refused', async () => {
    setup();
    await fireEvent.click(screen.getByRole('switch', { name: 'Charge timer' }));
    await fireEvent.click(screen.getByText('Undo'));
    expect(screen.queryByText('Send to car')).toBeNull();
    expect(screen.getByRole('switch', { name: 'Charge timer' }).getAttribute('aria-checked')).toBe('false');

    await fireEvent.change(times()[1], { target: { value: '07:00' } });
    car.mockRejectedValueOnce('The car is offline');
    await fireEvent.click(screen.getByText('Send to car'));
    await vi.waitFor(() => expect(car).toHaveBeenCalled());
    expect(screen.getByText('Send to car')).toBeTruthy();
    expect(times()[1].value).toBe('07:00');
  });

  it('leaves a time the car did not report empty, and sends nothing until it is set', async () => {
    const s = fresh();
    setup({ ...s, charging: { ...s.charging!, timer: { start: null, stop: '06:00', active: false } } });
    expect(times()[0].value).toBe('');
    await fireEvent.click(screen.getByRole('switch', { name: 'Charge timer' }));
    expect((screen.getByText('Send to car') as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.change(times()[0], { target: { value: '23:00' } });
    expect((screen.getByText('Send to car') as HTMLButtonElement).disabled).toBe(false);
  });

  it('describes the body, health and car in words', () => {
    const s = sensorsOf(status('open', NOW_S));
    setup({ ...s, health: { ...s.health!, v12_ok: null, lights_failed: ['Brake light'] }, car: null });
    expect(cell('Central lock')?.textContent).toBe('Unlocked');
    expect(cell('Doors')?.textContent).toBe('4 closed');
    expect(cell('Windows')?.textContent).toBe('1 window open');
    expect(cell('Tailgate')?.textContent).toBe('Closed, locked');
    expect(cell('12V battery')?.textContent).toBe('Not reported');
    expect(cell('Brake fluid')?.className).toContain('ok');
    expect(screen.getByText('Brake light').className).toContain('bad');
    expect(cell('Software')?.textContent).toBe('Not reported');
  });
});
