import { on } from './bus.ts';

// Stands in for `@tauri-apps/api/event` in the demo build.
export async function listen<T>(event: string, handler: (e: { payload: T }) => void): Promise<() => void> {
  return on(event, (payload) => handler({ payload: payload as T }));
}
