import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Status } from '#lib/types.ts';
import { CAR_MS, CHARGE_TICK_MS, FakeCar, SEND_MS, SENT_MS } from './car.ts';
import { NEXT_VERSION } from './fixtures.ts';

describe('FakeCar', () => {
  let events: [string, unknown][];
  const emit = (e: string, p: unknown) => events.push([e, p]);
  const statuses = () => events.filter(([e]) => e === 'status').map(([, p]) => p as Status);

  beforeEach(() => {
    vi.useFakeTimers();
    events = [];
  });
  afterEach(() => vi.useRealTimers());

  const phases = () => events.filter(([e]) => e === 'commands').map(([, p]) => p);

  async function send(car: FakeCar, cmd: Parameters<FakeCar['car']>[1], args = {}, group: string = cmd) {
    const sent = car.car(group, cmd, args);
    await vi.advanceTimersByTimeAsync(SEND_MS);
    return sent;
  }

  it('starts each scenario in its own state', () => {
    expect(new FakeCar('parked', emit).snapshot().status?.locked).toBe(true);
    expect(new FakeCar('open', emit).snapshot().status?.openings).toEqual(['Front left window']);
    expect(new FakeCar('charging', emit).snapshot().status?.battery?.charging).toBe('charging');
    expect(new FakeCar('signedOut', emit).snapshot().signedIn).toBe(false);
    expect(new FakeCar('update', emit).snapshot().update.state).toBe('available');
  });

  it('hands out copies, so the app cannot change the car', () => {
    const car = new FakeCar('parked', emit);
    car.snapshot().status!.locked = false;
    expect(car.snapshot().status?.locked).toBe(true);
  });

  it('reports a lock change only after the car would', async () => {
    const car = new FakeCar('parked', emit);
    expect(await send(car, 'unlock')).toEqual({ sent: 'unlock' });
    expect(statuses()).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(CAR_MS);
    expect(statuses().at(-1)?.locked).toBe(false);
  });

  it('runs the climate through starting to running with the heat preset', async () => {
    const car = new FakeCar('parked', emit);
    await send(car, 'climate_start');
    await vi.advanceTimersByTimeAsync(CAR_MS);
    expect(statuses().at(-1)?.climate).toMatchObject({ starting: true, running: false });
    await vi.advanceTimersByTimeAsync(CAR_MS);
    expect(statuses().at(-1)?.climate).toMatchObject({ starting: false, running: true, minutes_left: 30, wheel: 2, seats: { fl: 2 } });
    await send(car, 'climate_stop');
    await vi.advanceTimersByTimeAsync(CAR_MS);
    expect(statuses().at(-1)?.climate).toMatchObject({ running: false, wheel: 0 });
  });

  it('marks a tile sending, then waiting, then done once the car shows it', async () => {
    const car = new FakeCar('parked', emit);
    await send(car, 'lock', {}, 'locks');
    expect(phases()).toEqual([{ locks: 'sending' }, { locks: 'waiting' }]);
    await vi.advanceTimersByTimeAsync(CAR_MS);
    expect(phases().at(-1)).toEqual({});
    expect(car.snapshot().commands).toEqual({});
  });

  it('keeps a command the status cannot show marked as sent for a moment', async () => {
    const car = new FakeCar('parked', emit);
    await send(car, 'flash');
    await vi.advanceTimersByTimeAsync(SENT_MS - 1);
    expect(car.snapshot().commands).toEqual({ flash: 'waiting' });
    await vi.advanceTimersByTimeAsync(1);
    expect(car.snapshot().commands).toEqual({});
  });

  it('does not let an older send end a newer one', async () => {
    const car = new FakeCar('parked', emit);
    await send(car, 'flash', {}, 'tile');
    await vi.advanceTimersByTimeAsync(SENT_MS - 100);
    await send(car, 'unlock', {}, 'tile');
    await vi.advanceTimersByTimeAsync(100);
    expect(car.snapshot().commands).toEqual({ tile: 'waiting' });
  });

  it('shows the heat preset while climate is off, and follows a new one', async () => {
    const car = new FakeCar('parked', emit);
    expect(car.snapshot().status?.heat).toEqual({ fl: 2, fr: 0, rl: 0, rr: 0, wheel: 2 });
    const settings = car.snapshot().settings;
    await car.saveSettings({ ...settings, heat: { ...settings.heat, wheel: 0 } });
    expect(statuses().at(-1)?.heat.wheel).toBe(0);
  });

  it('closes windows', async () => {
    const car = new FakeCar('open', emit);
    await send(car, 'close_windows');
    await vi.advanceTimersByTimeAsync(CAR_MS);
    expect(statuses().at(-1)?.openings).toEqual([]);
    expect((await sensorsNow(car)).body?.windows.front_left).toBe(false);
  });

  async function sensorsNow(car: FakeCar) {
    const s = car.sensors();
    await vi.advanceTimersByTimeAsync(SEND_MS);
    return s;
  }

  it('keeps charge settings', async () => {
    const car = new FakeCar('parked', emit);
    await send(car, 'set_amp_limit', { amps: 10 });
    await send(car, 'set_charge_timer', { start: '23:00', stop: '07:00', active: true });
    const s = await sensorsNow(car);
    expect(s.charging.amp_limit).toBe(10);
    expect(s.charging.timer).toEqual({ start: '23:00', stop: '07:00', active: true });
    await send(car, 'set_target_soc', { level: 90 });
    await vi.advanceTimersByTimeAsync(CAR_MS);
    expect(statuses().at(-1)?.battery?.target).toBe(90);
  });

  it('adds, edits and removes climate timers', async () => {
    const car = new FakeCar('parked', emit);
    await send(car, 'set_climate_timer', { id: '', hour: 6, minute: 45, active: true, weekdays: [6, 7] });
    let timers = await car.climateTimers();
    expect(timers).toHaveLength(2);
    expect(timers[0]).toMatchObject({ hour: 6, minute: 45, weekdays: [6, 7] });
    await send(car, 'set_climate_timer', { id: 'demo-1', hour: 8, minute: 0, active: false, weekdays: [1] });
    timers = await car.climateTimers();
    expect(timers.find((t) => t.id === 'demo-1')).toMatchObject({ hour: 8, active: false });
    await send(car, 'delete_climate_timer', { id: 'demo-1' });
    expect((await car.climateTimers()).map((t) => t.id)).not.toContain('demo-1');
  });

  it('saves settings handed over as a reactive proxy', async () => {
    const car = new FakeCar('parked', emit);
    const next = new Proxy({ ...car.snapshot().settings, refreshMinutes: 10 }, {});
    expect((await car.saveSettings(next)).refreshMinutes).toBe(10);
    expect(car.snapshot().settings.refreshMinutes).toBe(10);
  });

  it('refuses unknown commands', async () => {
    const car = new FakeCar('parked', emit);
    await expect(car.car('x', 'self_destruct' as never, {})).rejects.toBe('Unknown car command self_destruct');
  });

  it('charges up to the limit, then stops', async () => {
    const car = new FakeCar('charging', emit);
    await vi.advanceTimersByTimeAsync(CHARGE_TICK_MS);
    expect(statuses().at(-1)?.battery?.soc).toBe(53);
    await vi.advanceTimersByTimeAsync(CHARGE_TICK_MS * 30);
    const b = statuses().at(-1)?.battery;
    expect(b).toMatchObject({ soc: 80, charging: 'done', power_kw: 0 });
    expect(events).toContainEqual(['live', false]);
    expect(car.snapshot().live).toBe(false);
  });

  it('signs out and back in', async () => {
    const car = new FakeCar('parked', emit);
    await car.signOut();
    expect(events).toContainEqual(['session', { signedIn: false, email: null }]);
    const bad = car.signIn('nobody', '');
    const failed = expect(bad).rejects.toMatch(/demo car/);
    await vi.advanceTimersByTimeAsync(SEND_MS * 2);
    await failed;
    const ok = car.signIn('me@example.com', 'x');
    await vi.advanceTimersByTimeAsync(SEND_MS * 2);
    await ok;
    expect(car.snapshot()).toMatchObject({ signedIn: true, email: 'me@example.com' });
  });

  it('installs an available update', async () => {
    const car = new FakeCar('update', emit);
    const done = car.installUpdate();
    await vi.advanceTimersByTimeAsync(5_000);
    await done;
    expect(car.snapshot()).toMatchObject({ version: NEXT_VERSION, update: { state: 'upToDate' } });
    expect(events.some(([e, p]) => e === 'update' && (p as { state: string }).state === 'downloading')).toBe(true);
  });

  it('keeps an available update when checking again', async () => {
    const car = new FakeCar('update', emit);
    const u = car.checkUpdate();
    await vi.advanceTimersByTimeAsync(SEND_MS * 2);
    expect(await u).toMatchObject({ state: 'available', version: NEXT_VERSION });
  });

  it('offers the next minor version as the update', () => {
    expect(NEXT_VERSION).toMatch(/^\d+\.\d+\.0$/);
    expect(NEXT_VERSION).not.toBe(new FakeCar('parked', emit).snapshot().version);
  });
});
