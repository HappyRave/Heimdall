import { version } from '../../../package.json';
import type { CarLocation, ClimateTimer, Heat, HistoryReport, Sensors, Settings, Snapshot, Status, Trip } from '#lib/types.ts';

export const SCENARIOS = ['parked', 'charging', 'open', 'low', 'update', 'offline', 'unread', 'connecting', 'signedOut'] as const;
export type Scenario = (typeof SCENARIOS)[number];

/** The pretend next release the 'update' scenario offers. */
export const NEXT_VERSION = version.replace(/^(\d+)\.(\d+)\..*$/, (_, major, minor) => `${major}.${Number(minor) + 1}.0`);
const DAY = 86_400;
const HOUR = 3_600;

export function settings(): Settings {
  return {
    carName: 'Mako',
    refreshMinutes: 30,
    liveWhileCharging: true,
    rearSeatsOpen: false,
    startWithWindows: true,
    autoCheckUpdates: true,
    theme: 'system',
    transparent: true,
    trayIcon: 'ring',
    heat: { fl: 2, fr: 0, rl: 0, rr: 0, wheel: 2 },
    notify: { chargeDone: true, chargeStopped: true, leftOpen: true, health: true, climateReady: false, appUpdate: true },
    capacityKwh: 75,
    pricePerKwh: 0.25,
    tripWeather: true,
  };
}

/** The heat the popup shows, as Rust's `status::shown_heat` works it out. */
export function shownHeat(s: Status, preset: Heat): Heat {
  const c = s.climate;
  if (!c || !(c.running || c.starting)) return { ...preset };
  return {
    fl: c.seats.fl ?? preset.fl,
    fr: c.seats.fr ?? preset.fr,
    rl: c.seats.rl ?? preset.rl,
    rr: c.seats.rr ?? preset.rr,
    wheel: c.wheel ?? preset.wheel,
  };
}

export function status(scenario: Scenario, nowS: number): Status {
  const charging = scenario === 'charging';
  const soc = charging ? 52 : scenario === 'low' ? 12 : 74;
  const s: Status = {
    heat: settings().heat,
    online: scenario !== 'offline',
    offline_reason: scenario === 'offline' ? 'Car is asleep' : null,
    battery: {
      soc,
      range_km: Math.round(soc * 4.7),
      charging: charging ? 'charging' : 'idle',
      plugged: charging,
      type: charging ? 'AC' : null,
      power_kw: charging ? 11 : 0,
      amps: charging ? 16 : 0,
      volts: charging ? 400 : 0,
      minutes_to_target: charging ? 150 : 0,
      target: 80,
      avg_use: 17.4,
      updated: nowS - (scenario === 'offline' || scenario === 'connecting' ? 9 * HOUR : 4 * 60),
    },
    climate: { running: false, starting: false, minutes_left: 0, target_c: 22, cabin_c: 14.2, seats: { fl: 0, fr: 0, rl: null, rr: null }, wheel: 0 },
    locked: scenario !== 'open',
    openings: scenario === 'open' ? ['Front left window'] : [],
    windows_closed: scenario !== 'open',
    warnings: scenario === 'low' ? ['Washer fluid low'] : [],
    v12_ok: true,
    outside_c: 6.5,
    usage: null,
    unread: [],
  };
  if (scenario === 'unread') return { ...s, climate: null, unread: ['climate'] };
  // As Rust makes it from the last reading in history.
  if (scenario === 'connecting') {
    return { ...s, saved: true, online: null, climate: null, locked: null, openings: null, windows_closed: null, warnings: null, v12_ok: null };
  }
  return s;
}

export function snapshot(scenario: Scenario, nowS: number): Snapshot {
  return {
    version,
    update: scenario === 'update' ? { state: 'available', version: NEXT_VERSION, notes: null } : { state: 'upToDate', checkedAt: nowS - HOUR },
    settings: settings(),
    status: status(scenario, nowS),
    signedIn: scenario === 'connecting' ? null : scenario !== 'signedOut',
    email: scenario === 'signedOut' ? null : 'driver@example.com',
    live: scenario === 'charging',
    commands: {},
  };
}

export function sensors(st: Status): Sensors {
  const side = (fl: boolean) => ({ front_left: fl, front_right: false, rear_left: false, rear_right: false });
  return {
    status: st,
    body: {
      locked: st.locked,
      doors: side(false),
      windows: side(st.windows_closed === false),
      hood: { open: false, locked: null },
      tailgate: { open: false, locked: true },
      sunroof: null,
      charge_lid: st.battery?.plugged ?? false,
    },
    health: {
      service_days: 284,
      service_km: 19_400,
      brake_fluid_ok: true,
      coolant_ok: true,
      washer_fluid_ok: !st.warnings?.includes('Washer fluid low'),
      lights_checked: 12,
      lights_failed: [],
      v12_ok: true,
      tyres_kpa: { front_left: 270, front_right: 272, rear_left: 268, rear_right: 271 },
    },
    temps: { outside_c: st.outside_c, cabin_c: st.climate?.cabin_c ?? null, battery_c: 11 },
    distance: { odometer_km: 31_480, trip_km: 184, last_trip_km: 26 },
    charging: { amp_limit: 16, amp_range: [6, 32], timer: { start: '22:00', stop: '06:00', active: false } },
    car: { model: 'Polestar 2', year: '2024', software: 'P3.4.1', usage: null },
    unread: st.unread,
  };
}

export function location(nowS: number): CarLocation {
  return { lat: 50.827, lon: 4.3718, heading: 42, altitude: 68, speed: 0, updated: nowS - 2 * HOUR };
}

export function timers(): ClimateTimer[] {
  return [{ id: 'demo-1', index: 0, hour: 7, minute: 30, active: true, weekdays: [1, 2, 3, 4, 5] }];
}

// A smooth day-night curve, coldest before dawn.
function outside(at: number): number {
  const h = new Date(at * 1000).getHours() + new Date(at * 1000).getMinutes() / 60;
  const day = Math.floor(at / DAY);
  return Math.round((5.5 + 3.2 * Math.sin(((h - 9) / 24) * 2 * Math.PI) + Math.sin(day * 1.7)) * 10) / 10;
}

export function temperatures(nowS: number): [number, number][] {
  const temps: [number, number][] = [];
  for (let at = nowS - 7 * DAY; at <= nowS; at += HOUR) temps.push([at, outside(at)]);
  return temps;
}

export function history(nowS: number): HistoryReport {
  const midnight = new Date(nowS * 1000);
  midnight.setHours(0, 0, 0, 0);
  const today = midnight.getTime() / 1000;
  const month = new Date(midnight.getFullYear(), midnight.getMonth(), 1).getTime() / 1000;
  const used = [12.4, 8.1, 18.6, 5.2, 14.9, 11.3, 9.7];
  const at = (daysAgo: number, h: number, m: number) => today - daysAgo * DAY + h * HOUR + m * 60;
  return {
    since: month - 3 * DAY,
    daily: used.map((kwh, i) => ({ day: today - (6 - i) * DAY, kwh })),
    sessions: [
      { start: at(0, 5, 50), end: at(0, 9, 50), from: 28, to: 80, kwh: 39, cost: 9.75, kind: 'AC', peak_kw: 11, ongoing: false, estimated: false },
      { start: at(2, 9, 0), end: at(2, 18, 30), from: 34, to: 80, kwh: 34.5, cost: 8.63, kind: null, peak_kw: 0, ongoing: false, estimated: true },
      { start: at(3, 23, 50), end: at(2, 0, 26), from: 19, to: 72, kwh: 39.8, cost: 9.95, kind: 'DC', peak_kw: 148, ongoing: false, estimated: false },
    ],
    trips: [
      trip(at(0, 8, 12), at(0, 8, 41), 37.5, 7.5, 3, { code: 61, day: true }),
      trip(at(1, 17, 30), at(1, 18, 2), 36.9, 6.0, 7, { code: 2, day: true }),
      trip(at(1, 22, 5), at(1, 22, 20), 2.1, 0.8, 8, { code: 0, day: false }),
      trip(at(3, 9, 58), at(3, 14, 31), 412.8, null, 5, { code: 95, day: true }),
      trip(at(4, 8, 10), at(4, 8, 44), 38.0, 8.3, -2, { code: 71, day: true }),
    ],
    month_kwh: 142.6,
    month_cost: 35.65,
    month_km: 1284.3,
    month_kwh_per_100km: 19.4,
  };
}

function trip(start: number, end: number, km: number, kwh: number | null, c: number, weather: Trip['weather']): Trip {
  const home: [number, number] = [50.827, 4.3718];
  return {
    start,
    end,
    km,
    kwh,
    kwh_per_100km: kwh === null ? null : Math.round((kwh / km) * 1000) / 10,
    outside_c: c,
    from: home,
    to: home,
    weather,
  };
}
