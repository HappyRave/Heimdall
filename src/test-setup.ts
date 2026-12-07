// jsdom has no matchMedia; motion.svelte.ts reads the reduced-motion setting on import.
if (typeof window !== 'undefined' && !window.matchMedia) {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      onchange: null,
      addEventListener: () => {},
      removeEventListener: () => {},
      addListener: () => {},
      removeListener: () => {},
      dispatchEvent: () => false,
    }) as MediaQueryList;
}

// Nor the Web Animations API Svelte's transitions run on: every animation finishes at once.
if (typeof Element !== 'undefined' && !Element.prototype.animate) {
  Element.prototype.animate = function () {
    let done: (() => void) | null = null;
    return {
      playState: 'finished',
      effect: null,
      currentTime: 0,
      cancel() {},
      get onfinish() {
        return done;
      },
      set onfinish(f: (() => void) | null) {
        done = f;
        if (f) queueMicrotask(f);
      },
    } as unknown as Animation;
  };
}

// Nor ResizeObserver; nothing in a test is laid out, so nothing ever resizes.
if (typeof window !== 'undefined' && !window.ResizeObserver) {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
}
