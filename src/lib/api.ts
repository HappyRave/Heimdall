import { invoke } from '@tauri-apps/api/core';
import type { CarCommand, CarLocation, ClimateTimer, HistoryReport, MapData, Sensors, Settings, Snapshot, UpdateState } from './types.ts';

export const api = {
  snapshot: () => invoke<Snapshot>('snapshot'),
  checkUpdate: () => invoke<UpdateState>('check_update'),
  installUpdate: () => invoke<void>('install_update'),
  refresh: () => invoke<void>('refresh'),
  sensors: () => invoke<Sensors>('sensors'),
  location: () => invoke<CarLocation | null>('location'),
  climateTimers: () => invoke<ClimateTimer[]>('climate_timers'),
  history: () => invoke<HistoryReport>('history'),
  temperatures: () => invoke<[number, number][]>('temperatures'),
  openMaps: (lat: number, lon: number) => invoke<void>('open_maps', { lat, lon }),
  openLogs: () => invoke<void>('open_logs'),
  mapTile: (z: number, x: number, y: number) => invoke<MapData>('map_tile', { z, x, y }),
  car: (group: string, cmd: CarCommand, args: Record<string, unknown> = {}) => invoke<{ sent: string }>('car', { group, cmd, args }),
  signIn: (email: string, password: string) => invoke<void>('sign_in', { email, password }),
  signOut: () => invoke<void>('sign_out'),
  saveSettings: (settings: Settings) => invoke<Settings>('save_settings', { settings }),
  hide: () => invoke<void>('hide'),
};
