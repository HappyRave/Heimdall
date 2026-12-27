import type { Battery, Climate, Status } from './types.ts';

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

/** `ago` inside a sentence: "updated 5 min ago". */
export function agoLower(epochSeconds: number | null, nowMs: number): string {
  return ago(epochSeconds, nowMs).toLowerCase();
}

/** A car-reported name such as "front_left" as words. */
export function words(name: string): string {
  return name.replaceAll('_', ' ');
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
  return [...(s.openings ?? []).map((o) => `${o} open`), ...(s.warnings ?? [])];
}

export type Notice = { lead: string; text: string };

export function unreadNotice(unread: string[]): Notice[] {
  return unread.length ? [{ lead: "Couldn't read:", text: `${unread.join(', ')}.` }] : [];
}

/** What to say above the car's numbers when they aren't all fresh from the car. */
export function notices(s: Status, connecting: boolean, nowMs: number): Notice[] {
  const when = s.battery && agoLower(s.battery.updated, nowMs);
  if (connecting) return [{ lead: 'Connecting to Polestar…', text: when ? `This is the last reading, from ${when}.` : '' }];
  if (s.saved) return [{ lead: 'Last saved reading,', text: `from ${when}.` }];
  const offline = { lead: 'Car offline.', text: when ? `This is how it was ${when}; commands may not arrive.` : 'Commands may not arrive.' };
  return [...(s.online === false ? [offline] : []), ...unreadNotice(s.unread)];
}

/** The open windows among the car's openings, such as "Front left window". */
export function openWindows(s: Status): string[] {
  return (s.openings ?? []).filter((o) => o.endsWith('window'));
}

export function windowsLine(s: Status): string {
  const open = openWindows(s);
  if (open.length === 0) return s.windows_closed ? 'All closed' : 'Not reported';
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

export const DAY_NAMES = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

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

function clock(d: Date): string {
  return hhmm(d.getHours(), d.getMinutes());
}

/** Calendar days from `a` to `b`, by local date. */
function daysBetween(a: Date, b: Date): number {
  return Math.round((Date.UTC(b.getFullYear(), b.getMonth(), b.getDate()) - Date.UTC(a.getFullYear(), a.getMonth(), a.getDate())) / 86_400_000);
}

function dayOf(at: number, now: Date): string {
  const d = new Date(at * 1000);
  const days = daysBetween(d, now);
  return days === 0 ? 'Today' : days === 1 ? 'Yesterday' : days < 7 ? dayName(at) : `${d.getDate()} ${d.toLocaleString('en', { month: 'short' })}`;
}

/** "Today 18:42–23:10", "Mon 07:05–07:38" within a week, "21 Nov 18:00–19:10" before that. */
export function sessionWhen(start: number, end: number, now: Date): string {
  return `${dayOf(start, now)} ${clock(new Date(start * 1000))}–${clock(new Date(end * 1000))}`;
}

/** "Between Mon 09:00 and 18:30", or "Between yesterday 22:00 and today 08:30" over a night. */
export function sessionBetween(start: number, end: number, now: Date): string {
  const [s, e] = [new Date(start * 1000), new Date(end * 1000)];
  const day = (at: number) => dayOf(at, now).replace(/^(Today|Yesterday)$/, (d) => d.toLowerCase());
  return `Between ${day(start)} ${clock(s)} and ${daysBetween(s, e) === 0 ? '' : `${day(end)} `}${clock(e)}`;
}

/** "Mon" for a moment on a Monday. */
export function dayName(at: number): string {
  return DAY_NAMES[(new Date(at * 1000).getDay() + 6) % 7];
}

export function euros(x: number): string {
  return `€${x.toFixed(2)}`;
}

export function grouped(n: number): string {
  return n.toLocaleString('fr-BE');
}
