import { api } from './api.ts';
import type { CarCommand, CommandPhase } from './types.ts';

/** The car commands in flight by popup tile, as Rust tracks them, and the last failure. */
export class CommandTracker {
  phases = $state<Record<string, CommandPhase>>({});
  error = $state<string | null>(null);

  /** Sends `cmd` for `group`'s tile. Resolves true when the car accepted it. */
  async run(group: string, cmd: CarCommand, args: Record<string, unknown> = {}): Promise<boolean> {
    this.error = null;
    try {
      await api.car(group, cmd, args);
      return true;
    } catch (e) {
      this.error = String(e);
      return false;
    }
  }

  busy(group: string): boolean {
    return group in this.phases;
  }

  label(group: string): string | null {
    const phase = this.phases[group];
    if (!phase) return null;
    return phase === 'sending' ? 'Sending' : 'Sent · waiting for the car';
  }
}
