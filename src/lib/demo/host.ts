import { emit } from './bus.ts';

// The demo runs in an iframe on the project site, which opens and closes it like the tray does.
export function startHost() {
  const fonts = document.createElement('link');
  fonts.rel = 'stylesheet';
  fonts.href = '../fonts/fonts.css';
  document.head.append(fonts);
  const root = document.documentElement.style;
  root.setProperty('--ui', "'Segoe UI Variable Text', 'Segoe UI', Selawik, system-ui, sans-serif");
  root.setProperty('--num', "Bahnschrift, 'Barlow SC', 'Segoe UI', sans-serif");
  window.addEventListener('message', (e) => {
    if (e.origin !== location.origin) return;
    if (e.data === 'heimdall:opened' || e.data === 'heimdall:hiding') emit(e.data.slice(9));
  });
}

export function askToHide() {
  if (window.parent !== window) window.parent.postMessage('heimdall:hide', location.origin);
}
