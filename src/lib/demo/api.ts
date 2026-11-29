import type { api as realApi } from '$lib/api';
import { emit } from './bus';
import { FakeCar } from './car';
import { SCENARIOS, type Scenario } from './fixtures';
import { askToHide, startHost } from './host';
import { fetchTile } from './tiles';

// Replaces `$lib/api` in the demo build (vite.config.js).
const asked = new URLSearchParams(location.search).get('scenario') as Scenario | null;
const car = new FakeCar(asked && SCENARIOS.includes(asked) ? asked : 'parked', emit);
startHost();

export const api: typeof realApi = {
  snapshot: async () => car.snapshot(),
  checkUpdate: () => car.checkUpdate(),
  installUpdate: () => car.installUpdate(),
  refresh: () => car.refresh(),
  sensors: () => car.sensors(),
  location: () => car.location(),
  climateTimers: () => car.climateTimers(),
  history: (today, month) => car.history(today, month),
  openMaps: async (lat, lon) => void window.open(`https://www.google.com/maps/search/?api=1&query=${lat},${lon}`, '_blank', 'noopener'),
  mapTile: fetchTile,
  car: (cmd, args = {}) => car.car(cmd, args),
  signIn: (email, password) => car.signIn(email, password),
  signOut: () => car.signOut(),
  saveSettings: (s) => car.saveSettings(s),
  hide: async () => askToHide(),
};
