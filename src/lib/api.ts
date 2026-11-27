import { invoke } from '@tauri-apps/api/core';
import type { CarCommand, CarLocation, ClimateTimer, HistoryReport, MapData, Sensors, Settings, Snapshot, Status } from './types';

export const api = {
  snapshot: () => invoke<Snapshot>('snapshot'),
  refresh: () => invoke<Status>('refresh'),
  sensors: () => invoke<Sensors>('sensors'),
  location: () => invoke<CarLocation | null>('location'),
  climateTimers: () => invoke<ClimateTimer[]>('climate_timers'),
  history: (today: number, month: number) => invoke<HistoryReport>('history', { today, month }),
  openMaps: (lat: number, lon: number) => invoke<void>('open_maps', { lat, lon }),
  mapTile: (z: number, x: number, y: number) => invoke<MapData>('map_tile', { z, x, y }),
  car: (cmd: CarCommand, args: Record<string, unknown> = {}) => invoke<{ sent: string }>('car', { cmd, args }),
  signIn: (email: string, password: string) => invoke<void>('sign_in', { email, password }),
  signOut: () => invoke<void>('sign_out'),
  saveSettings: (settings: Settings) => invoke<Settings>('save_settings', { settings }),
  fit: (height: number) => invoke<void>('fit', { height }),
  hide: () => invoke<void>('hide'),
};
