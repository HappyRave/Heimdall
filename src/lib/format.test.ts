import { describe, expect, it } from 'vitest';
import { ago, alerts, chargeLine, climateLine, dayName, hhmm, minutes, notices, oneDecimal, openWindows, sessionBetween, sessionWhen, temp, weekdaysLabel, wholeTemp, windowsLine, words } from './format.ts';
import type { Battery, Climate, Status } from './types.ts';

const battery = (b: Partial<Battery> = {}): Battery => ({
  soc: 90,
  range_km: 320,
  charging: 'done',
  plugged: true,
  type: 'AC',
  power_kw: 0,
  amps: 0,
  volts: 0,
  minutes_to_target: 0,
  target: 90,
  avg_use: 22,
  updated: 1000,
  ...b,
});

const climate = (c: Partial<Climate> = {}): Climate => ({
  running: false,
  starting: false,
  minutes_left: 0,
  target_c: null,
  cabin_c: null,
  seats: { fl: 0, fr: 0, rl: 0, rr: 0 },
  wheel: 0,
  ...c,
});

const status = (s: Partial<Status> = {}): Status => ({
  online: true,
  offline_reason: null,
  heat: { fl: 0, fr: 0, rl: 0, rr: 0, wheel: 0 },
  battery: battery(),
  climate: climate(),
  locked: true,
  openings: [],
  windows_closed: true,
  warnings: [],
  v12_ok: true,
  outside_c: 1.8,
  usage: 'abandoned',
  unread: [],
  ...s,
});

describe('minutes', () => {
  it('reads naturally', () => {
    expect(minutes(45)).toBe('45 min');
    expect(minutes(120)).toBe('2 h');
    expect(minutes(230)).toBe('3 h 50 min');
  });
});

describe('ago', () => {
  it('scales from seconds to days', () => {
    expect(ago(null, 0)).toBe('No data');
    expect(ago(1000, 1_030_000)).toBe('Just now');
    expect(ago(1000, 1_240_000)).toBe('4 min ago');
    expect(ago(1000, (1000 + 7200) * 1000)).toBe('2 h ago');
    expect(ago(1000, (1000 + 3 * 86400) * 1000)).toBe('3 d ago');
  });
});

describe('chargeLine', () => {
  it('shows power and time while charging', () => {
    expect(chargeLine(battery({ charging: 'charging', power_kw: 11, minutes_to_target: 230 }))).toBe('11 kW AC · 3 h 50 min to 90%');
  });
  it('leaves out what the car does not report', () => {
    expect(chargeLine(battery({ charging: 'charging', power_kw: 7.4, type: null, minutes_to_target: 60, target: null }))).toBe('7.4 kW');
  });
  it('falls back while the charge ramps up', () => {
    expect(chargeLine(battery({ charging: 'charging' }))).toBe('Charging');
  });
  it('describes the plug when not charging', () => {
    expect(chargeLine(battery())).toBe('Charged · plugged in');
    expect(chargeLine(battery({ charging: 'idle' }))).toBe('Plugged in');
    expect(chargeLine(battery({ charging: 'scheduled' }))).toBe('Charge scheduled');
    expect(chargeLine(battery({ charging: 'idle', plugged: false }))).toBe('Not plugged in');
  });
});

describe('climateLine', () => {
  it('covers every state', () => {
    expect(climateLine(null)).toBe('No data');
    expect(climateLine(climate())).toBe('Off · runs at 22°');
    expect(climateLine(climate({ starting: true }))).toBe('Starting');
    expect(climateLine(climate({ running: true, minutes_left: 18 }))).toBe('On · 22° · 18 min left');
  });
});

describe('alerts and windows', () => {
  it('puts openings before health warnings', () => {
    expect(alerts(status({ openings: ['Rear left window'], warnings: ['Washer fluid low'] }))).toEqual([
      'Rear left window open',
      'Washer fluid low',
    ]);
  });
  it('summarises windows', () => {
    expect(windowsLine(status())).toBe('All closed');
    expect(windowsLine(status({ openings: ['Rear left window', 'Hood'] }))).toBe('Rear left open');
    expect(windowsLine(status({ openings: ['Rear left window', 'Front left window'] }))).toBe('2 open');
  });
  it('does not take silence for closed', () => {
    expect(windowsLine(status({ openings: null, windows_closed: null }))).toBe('Not reported');
    expect(windowsLine(status({ openings: ['Hood'], windows_closed: null }))).toBe('Not reported');
    expect(alerts(status({ openings: null, warnings: null }))).toEqual([]);
  });
});

describe('notices', () => {
  const HOUR = 3_600;
  const now = 1_000_000_000;
  const old = (s: Partial<Status> = {}) => status({ battery: battery({ updated: now / 1000 - 9 * HOUR }), ...s });
  const lines = (s: Status, connecting = false) => notices(s, connecting, now).map((n) => `${n.lead} ${n.text}`);

  it('says nothing about a car that answers', () => {
    expect(lines(status())).toEqual([]);
    expect(lines(status({ online: null }))).toEqual([]);
  });
  it('says how old the numbers of an offline car are', () => {
    expect(lines(old({ online: false }))).toEqual(['Car offline. This is how it was 9 h ago; commands may not arrive.']);
    expect(lines(status({ online: false, battery: null }))).toEqual(['Car offline. Commands may not arrive.']);
  });
  it('says the last reading shows while connecting', () => {
    expect(lines(old({ online: false }), true)).toEqual(['Connecting to Polestar… This is the last reading, from 9 h ago.']);
    expect(lines(old({ saved: true }))).toEqual(['Last saved reading, from 9 h ago.']);
  });
  it('names the readings that failed', () => {
    expect(lines(status({ unread: ['climate', 'car health'] }))).toEqual(["Couldn't read: climate, car health."]);
    expect(lines(status({ unread: ['climate'] }), true)).toHaveLength(1);
  });
});

describe('timers', () => {
  it('names common weekday sets', () => {
    expect(weekdaysLabel([])).toBe('Once');
    expect(weekdaysLabel([5, 4, 3, 2, 1])).toBe('Mon–Fri');
    expect(weekdaysLabel([7, 6])).toBe('Weekends');
    expect(weekdaysLabel([1, 2, 3, 4, 5, 6, 7])).toBe('Every day');
    expect(weekdaysLabel([1, 3, 5])).toBe('Mon, Wed, Fri');
  });
  it('pads times', () => {
    expect(hhmm(7, 5)).toBe('07:05');
  });
  it('describes when a session happened', () => {
    const now = new Date(2026, 10, 27, 23, 30);
    const at = (d: number, h: number, m: number) => new Date(2026, 10, d, h, m).getTime() / 1000;
    expect(sessionWhen(at(27, 18, 42), at(27, 23, 10), now)).toBe('Today 18:42–23:10');
    expect(sessionWhen(at(26, 7, 5), at(26, 7, 38), now)).toBe('Yesterday 07:05–07:38');
    expect(sessionWhen(at(23, 21, 30), at(24, 2, 15), now)).toBe('Mon 21:30–02:15');
    expect(sessionWhen(at(10, 9, 0), at(10, 10, 0), now)).toBe('10 Nov 09:00–10:00');
    expect(sessionBetween(at(27, 9, 0), at(27, 18, 30), now)).toBe('Between today 09:00 and 18:30');
    expect(sessionBetween(at(26, 22, 0), at(27, 8, 30), now)).toBe('Between yesterday 22:00 and today 08:30');
    expect(sessionBetween(at(10, 9, 0), at(23, 10, 0), now)).toBe('Between 10 Nov 09:00 and Mon 10:00');
  });
  it('names the day of a moment', () => {
    expect(dayName(new Date(2026, 10, 23, 21, 30).getTime() / 1000)).toBe('Mon');
    expect(dayName(new Date(2026, 10, 29, 0, 0).getTime() / 1000)).toBe('Sun');
  });
});

describe('words', () => {
  it('turns every underscore into a space', () => {
    expect(words('front_left_window')).toBe('front left window');
  });
});

describe('oneDecimal', () => {
  it('rounds to a tenth', () => {
    expect(oneDecimal(1.84)).toBe(1.8);
    expect(oneDecimal(-0.25)).toBe(-0.2);
    expect(oneDecimal(68.6)).toBe(68.6);
  });
});

describe('openWindows', () => {
  it('keeps only the windows among the openings', () => {
    const s = { openings: ['Front left door', 'Rear right window', 'Sunroof', 'Front left window'] } as Status;
    expect(openWindows(s)).toEqual(['Rear right window', 'Front left window']);
  });
});

describe('temp', () => {
  it('says when the car does not report it', () => {
    expect(temp(null)).toBe('Not reported');
    expect(temp(1.84)).toBe('1.8°C');
  });
});

describe('wholeTemp', () => {
  it('rounds and uses a real minus sign', () => {
    expect(wholeTemp(3.4)).toBe('3 °C');
    expect(wholeTemp(-2.2)).toBe('−2 °C');
    expect(wholeTemp(-0.3)).toBe('0 °C');
  });
});
