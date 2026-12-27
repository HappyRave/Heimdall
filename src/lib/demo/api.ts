import type { api as realApi } from '#lib/api.ts';
import { emit } from './bus.ts';
import { FakeCar } from './car.ts';
import { SCENARIOS, type Scenario } from './fixtures.ts';
import { askToHide, startHost } from './host.ts';
import { fetchTile } from './tiles.ts';

// Replaces `#lib/api.ts` in the demo build (vite.config.js).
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
  history: () => car.history(),
  temperatures: () => car.temperatures(),
  openMaps: async (lat, lon) => void window.open(`https://www.google.com/maps/search/?api=1&query=${lat},${lon}`, '_blank', 'noopener'),
  openLogs: () => Promise.reject('The demo keeps no logs'),
  mapTile: fetchTile,
  car: (group, cmd, args = {}) => car.car(group, cmd, args),
  signIn: (email, password) => car.signIn(email, password),
  signOut: () => car.signOut(),
  saveSettings: (s) => car.saveSettings(s),
  hide: async () => askToHide(),
};
