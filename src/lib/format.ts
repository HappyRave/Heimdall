import type { Battery, Climate, Status } from './types';

// The only temperature the car accepts remotely.
export const CLIMATE_C = 22;
export const LOW_SOC = 15;

export function minutes(total: number): string {
  const h = Math.floor(total / 60);
  const m = total % 60;
  if (h === 0) return `${m} min`;
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}

export function ago(epochSeconds: number | null, nowMs: number): string {
  if (epochSeconds === null) return 'No data';
  const s = Math.max(0, Math.round(nowMs / 1000 - epochSeconds));
  if (s < 60) return 'Just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return `${Math.floor(s / 86400)} d ago`;
}

export function chargeLine(b: Battery): string {
  if (b.charging === 'charging') {
    const parts = [];
    if (b.power_kw > 0) parts.push(`${b.power_kw} kW${b.type ? ` ${b.type}` : ''}`);
    if (b.minutes_to_target > 0 && b.target !== null) parts.push(`${minutes(b.minutes_to_target)} to ${b.target}%`);
    return parts.length ? parts.join(' · ') : 'Charging';
  }
  if (b.charging === 'scheduled' && b.plugged) return 'Charge scheduled';
  if (b.charging === 'done' && b.plugged) return 'Charged · plugged in';
  return b.plugged ? 'Plugged in' : 'Not plugged in';
}

export function climateLine(c: Climate | null): string {
  if (c === null) return 'No data';
  if (c.starting) return 'Starting';
  if (c.running) return `On · ${c.target_c ?? CLIMATE_C}° · ${c.minutes_left} min left`;
  return `Off · runs at ${CLIMATE_C}°`;
}

export function alerts(s: Status): string[] {
  return [...s.openings.map((o) => `${o} open`), ...s.warnings];
}

/** The open windows among the car's openings, such as "Front left window". */
export function openWindows(s: Status): string[] {
  return s.openings.filter((o) => o.endsWith('window'));
}

export function windowsLine(s: Status): string {
  const open = openWindows(s);
  if (open.length === 0) return 'All closed';
  if (open.length === 1) return `${open[0].replace(' window', '')} open`;
  return `${open.length} open`;
}

export function oneDecimal(x: number): number {
  return Math.round(x * 10) / 10;
}

export function temp(c: number | null): string {
  return c === null ? 'Not reported' : `${oneDecimal(c)}°C`;
}

export function wholeTemp(c: number): string {
  return `${Math.round(c)} °C`.replace('-', '−');
}

const DAY_NAMES = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/** Days are 1 (Monday) to 7 (Sunday), as the car uses them. */
export function weekdaysLabel(days: number[]): string {
  const d = [...new Set(days)].sort();
  if (d.length === 0) return 'Once';
  if (d.length === 7) return 'Every day';
  if (d.join() === '1,2,3,4,5') return 'Mon–Fri';
  if (d.join() === '6,7') return 'Weekends';
  return d.map((n) => DAY_NAMES[n - 1]).join(', ');
}

export function hhmm(hour: number, minute: number): string {
  return `${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}`;
}

/** Local midnight today and the first of this month, in unix seconds. */
export function localDayStarts(now: Date): { today: number; month: number } {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const month = new Date(now.getFullYear(), now.getMonth(), 1);
  return { today: today.getTime() / 1000, month: month.getTime() / 1000 };
}

function clock(d: Date): string {
  return hhmm(d.getHours(), d.getMinutes());
}

/** "Today 18:42–23:10", "Mon 07:05–07:38" within a week, "21 Nov 18:00–19:10" before that. */
export function sessionWhen(start: number, end: number, now: Date): string {
  const s = new Date(start * 1000);
  const days = Math.round((localDayStarts(now).today - localDayStarts(s).today) / 86400);
  const day = days === 0 ? 'Today' : days === 1 ? 'Yesterday' : days < 7 ? DAY_NAMES[(s.getDay() + 6) % 7] : `${s.getDate()} ${s.toLocaleString('en', { month: 'short' })}`;
  return `${day} ${clock(s)}–${clock(new Date(end * 1000))}`;
}

export function dayLetter(dayStart: number): string {
  return DAY_NAMES[(new Date(dayStart * 1000).getDay() + 6) % 7];
}

export function euros(x: number): string {
  return `€${x.toFixed(2)}`;
}

export function grouped(n: number): string {
  return n.toLocaleString('fr-BE');
}
