import type { CarCommand, CarLocation, ClimateTimer, CommandPhase, HistoryReport, Sensors, Settings, Snapshot, Status, UpdateState } from '#lib/types.ts';
import * as fx from './fixtures.ts';
import type { Scenario } from './fixtures.ts';

/** How long a command takes to be accepted, then to show in the car's status. */
export const SEND_MS = 600;
export const CAR_MS = 2_500;
/** How long a command the status can't show stays marked as sent, as in Rust. */
export const SENT_MS = 4_000;
/** How often a charging demo car gains a percent. */
export const CHARGE_TICK_MS = 12_000;

const COMMANDS: CarCommand[] = [
  'climate_start',
  'climate_stop',
  'lock',
  'unlock',
  'flash',
  'close_windows',
  'set_target_soc',
  'set_amp_limit',
  'set_charge_timer',
  'set_climate_timer',
  'delete_climate_timer',
];
/** Commands whose effect shows in the status, so their tile waits for it. */
const VISIBLE: CarCommand[] = ['climate_start', 'climate_stop', 'lock', 'unlock', 'close_windows'];

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
// A JSON round trip, like Tauri's IPC: it also copies the app's reactive proxies, which structuredClone refuses.
const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v));

/** A pretend Polestar 2 that answers the app's commands the way the real one does, a little faster. */
export class FakeCar {
  #snap: Snapshot;
  #sensors: Sensors;
  #location: CarLocation;
  #timers: ClimateTimer[];
  #emit: (event: string, payload: unknown) => void;
  #clock: () => number;
  #sends = 0;
  #sendIds: Record<string, number> = {};

  constructor(scenario: Scenario, emit: (event: string, payload: unknown) => void, clock: () => number = Date.now) {
    this.#emit = emit;
    this.#clock = clock;
    const now = this.#nowS();
    this.#snap = fx.snapshot(scenario, now);
    this.#sensors = fx.sensors(this.#status);
    this.#location = fx.location(now);
    this.#timers = fx.timers();
    if (scenario === 'charging') setInterval(() => this.#chargeTick(), CHARGE_TICK_MS);
  }

  get #status(): Status {
    return this.#snap.status as Status;
  }

  #nowS() {
    return Math.floor(this.#clock() / 1000);
  }

  #publish() {
    const b = this.#status.battery;
    if (b) b.updated = this.#nowS();
    this.#status.heat = fx.shownHeat(this.#status, this.#snap.settings.heat);
    this.#emit('status', copy(this.#status));
  }

  #chargeTick() {
    const b = this.#status.battery;
    if (!b || b.charging !== 'charging' || b.target === null) return;
    if (b.soc >= b.target) {
      Object.assign(b, { charging: 'done', power_kw: 0, minutes_to_target: 0 });
      this.#snap.live = false;
      this.#emit('live', false);
    } else {
      b.soc += 1;
      b.range_km = Math.round(b.soc * 4.7);
      b.minutes_to_target = Math.max(0, b.minutes_to_target - 6);
    }
    this.#publish();
  }

  snapshot(): Snapshot {
    return copy(this.#snap);
  }

  async refresh(): Promise<void> {
    await wait(SEND_MS);
    this.#publish();
  }

  async sensors(): Promise<Sensors> {
    await wait(SEND_MS);
    return copy({ ...this.#sensors, status: this.#status });
  }

  async location(): Promise<CarLocation> {
    return copy(this.#location);
  }

  async climateTimers(): Promise<ClimateTimer[]> {
    return copy(this.#timers);
  }

  async history(): Promise<HistoryReport> {
    return fx.history(this.#nowS());
  }

  async temperatures(): Promise<[number, number][]> {
    return fx.temperatures(this.#nowS());
  }

  async car(group: string, cmd: CarCommand, args: Record<string, unknown>): Promise<{ sent: string }> {
    if (!COMMANDS.includes(cmd)) throw `Unknown car command ${cmd}`;
    const id = ++this.#sends;
    this.#sendIds[group] = id;
    this.#setPhase(group, 'sending');
    await wait(SEND_MS);
    this.#setPhase(group, 'waiting');
    this.#apply(cmd, args);
    // A visible command ends when the car shows it; the demo car always does, after CAR_MS.
    setTimeout(() => this.#sendIds[group] === id && this.#setPhase(group, null), VISIBLE.includes(cmd) ? CAR_MS : SENT_MS);
    return { sent: cmd };
  }

  #setPhase(group: string, phase: CommandPhase | null) {
    if (phase) {
      this.#snap.commands[group] = phase;
    } else {
      delete this.#snap.commands[group];
      delete this.#sendIds[group];
    }
    this.#emit('commands', copy(this.#snap.commands));
  }

  // Settings and timers change at once; the car's own state only after the car reports back.
  #apply(cmd: CarCommand, args: Record<string, unknown>) {
    const s = this.#status;
    const later = (change: () => void, ms = CAR_MS) =>
      setTimeout(() => {
        change();
        this.#publish();
      }, ms);
    switch (cmd) {
      case 'climate_start': {
        const h = this.#snap.settings.heat;
        later(() => (s.climate = { ...s.climate!, starting: true, running: false }));
        later(() => (s.climate = { ...s.climate!, starting: false, running: true, minutes_left: 30, seats: { fl: h.fl, fr: h.fr, rl: null, rr: null }, wheel: h.wheel }), CAR_MS * 2);
        break;
      }
      case 'climate_stop':
        later(() => (s.climate = { ...s.climate!, starting: false, running: false, minutes_left: 0, seats: { fl: 0, fr: 0, rl: null, rr: null }, wheel: 0 }));
        break;
      case 'lock':
      case 'unlock':
        later(() => {
          s.locked = cmd === 'lock';
          if (this.#sensors.body) this.#sensors.body.locked = s.locked;
        });
        break;
      case 'close_windows':
        later(() => {
          s.openings = (s.openings ?? []).filter((o) => !o.endsWith('window'));
          s.windows_closed = true;
          if (this.#sensors.body) this.#sensors.body.windows = { front_left: false, front_right: false, rear_left: false, rear_right: false };
        });
        break;
      case 'set_target_soc':
        later(() => s.battery && (s.battery.target = Number(args.level)));
        break;
      case 'set_amp_limit':
        this.#sensors.charging.amp_limit = Number(args.amps);
        break;
      case 'set_charge_timer':
        this.#sensors.charging.timer = { start: String(args.start), stop: String(args.stop), active: Boolean(args.active) };
        break;
      case 'set_climate_timer': {
        const id = String(args.id || `demo-${this.#timers.length + 1}`);
        const t = { id, index: 0, hour: Number(args.hour), minute: Number(args.minute), active: Boolean(args.active), weekdays: args.weekdays as number[] };
        this.#timers = [t, ...this.#timers.filter((x) => x.id !== id)];
        break;
      }
      case 'delete_climate_timer':
        this.#timers = this.#timers.filter((x) => x.id !== args.id);
        break;
      case 'flash':
        break;
    }
  }

  async signIn(email: string, password: string) {
    await wait(SEND_MS * 2);
    if (!email.includes('@') || !password) throw 'Enter any email and password: this is a demo car.';
    Object.assign(this.#snap, { signedIn: true, email });
    this.#emit('session', { signedIn: true, email });
    this.#publish();
  }

  async signOut() {
    Object.assign(this.#snap, { signedIn: false, email: null });
    this.#emit('session', { signedIn: false, email: null });
  }

  async saveSettings(next: Settings): Promise<Settings> {
    this.#snap.settings = copy(next);
    // Like Rust: the shown heat follows a new preset without a fresh read.
    this.#status.heat = fx.shownHeat(this.#status, next.heat);
    this.#emit('status', copy(this.#status));
    return copy(next);
  }

  async checkUpdate(): Promise<UpdateState> {
    const before = this.#snap.update;
    this.#setUpdate({ state: 'checking' });
    await wait(SEND_MS * 2);
    return this.#setUpdate(before.state === 'available' ? before : { state: 'upToDate', checkedAt: this.#nowS() });
  }

  async installUpdate() {
    const u = this.#snap.update;
    if (u.state !== 'available') return;
    for (let percent = 0; percent <= 100; percent += 20) {
      this.#setUpdate({ state: 'downloading', version: u.version, percent });
      await wait(400);
    }
    this.#snap.version = u.version;
    this.#setUpdate({ state: 'upToDate', checkedAt: this.#nowS() });
  }

  #setUpdate(u: UpdateState): UpdateState {
    this.#snap.update = u;
    this.#emit('update', copy(u));
    return copy(u);
  }
}
