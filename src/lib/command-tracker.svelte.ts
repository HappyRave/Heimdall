import { api } from './api';
import { openWindows } from './format';
import type { CarCommand, Status } from './types';

type Pending = { cmd: CarCommand; phase: 'sending' | 'waiting'; id: number };

// What the car's status looks like once each command has taken effect.
const EXPECT: Partial<Record<CarCommand, (s: Status) => boolean>> = {
  climate_start: (s) => !!s.climate && (s.climate.running || s.climate.starting),
  climate_stop: (s) => !!s.climate && !s.climate.running && !s.climate.starting,
  lock: (s) => s.locked === true,
  unlock: (s) => s.locked === false,
  close_windows: (s) => openWindows(s).length === 0,
};
const WAIT_MS = 45_000;
const SENT_MS = 4_000;

export class CommandTracker {
  pending = $state<Record<string, Pending>>({});
  error = $state<string | null>(null);
  #next = 0;

  /** Sends `cmd`, keeping `group`'s tile busy until the car shows the result. Resolves true on success. */
  async run(group: string, cmd: CarCommand, args: Record<string, unknown> = {}): Promise<boolean> {
    const id = ++this.#next;
    this.error = null;
    this.pending[group] = { cmd, phase: 'sending', id };
    try {
      await api.car(cmd, args);
    } catch (e) {
      delete this.pending[group];
      this.error = String(e);
      return false;
    }
    this.pending[group] = { cmd, phase: 'waiting', id };
    setTimeout(() => {
      if (this.pending[group]?.id === id) delete this.pending[group];
    }, EXPECT[cmd] ? WAIT_MS : SENT_MS);
    return true;
  }

  onStatus(s: Status) {
    for (const [group, p] of Object.entries(this.pending)) {
      if (p.phase === 'waiting' && EXPECT[p.cmd]?.(s)) delete this.pending[group];
    }
  }

  label(group: string): string | null {
    const p = this.pending[group];
    if (!p) return null;
    return p.phase === 'sending' ? 'Sending' : 'Sent · waiting for the car';
  }
}
