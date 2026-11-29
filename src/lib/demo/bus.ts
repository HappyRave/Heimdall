type Handler = (payload: unknown) => void;

const handlers = new Map<string, Set<Handler>>();

export function on(event: string, handler: Handler): () => void {
  let set = handlers.get(event);
  if (!set) {
    set = new Set();
    handlers.set(event, set);
  }
  set.add(handler);
  return () => set.delete(handler);
}

export function emit(event: string, payload: unknown = null) {
  handlers.get(event)?.forEach((h) => h(payload));
}
