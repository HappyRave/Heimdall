export type Seats = { fl: number; fr: number; rl: number; rr: number };

export type ChargeState = 'charging' | 'done' | 'scheduled' | 'smart_charging' | 'smart_charging_paused' | 'idle' | 'error' | (string & {});

export type Battery = {
  soc: number;
  range_km: number;
  charging: ChargeState;
  plugged: boolean;
  type: 'AC' | 'DC' | null;
  power_kw: number;
  amps: number;
  volts: number;
  minutes_to_target: number;
  target: number | null;
  avg_use: number;
  updated: number | null;
};

export type Climate = {
  running: boolean;
  starting: boolean;
  minutes_left: number;
  target_c: number | null;
  cabin_c: number | null;
  /** `null` where the car doesn't report a level, which is not the same as off. */
  seats: { fl: number | null; fr: number | null; rl: number | null; rr: number | null };
  wheel: number | null;
};

export type Status = {
  online: boolean | null;
  offline_reason: string | null;
  battery: Battery | null;
  climate: Climate | null;
  locked: boolean | null;
  /** `null` where the car doesn't report it, which is not the same as nothing open or wrong. */
  openings: string[] | null;
  windows_closed: boolean | null;
  warnings: string[] | null;
  v12_ok: boolean | null;
  outside_c: number | null;
  usage: string | null;
  /** Seat and wheel heat to show: what the car reports while climate runs, else the preset. */
  heat: Heat;
  /** The readings that failed, in words, such as "climate". */
  unread: string[];
  /** Set on the last reading from history, shown until the car is read. */
  saved?: boolean;
};

export type Heat = Seats & { wheel: number };

export type CommandPhase = 'sending' | 'waiting';

export type Notifications = {
  chargeDone: boolean;
  chargeStopped: boolean;
  leftOpen: boolean;
  health: boolean;
  climateReady: boolean;
  appUpdate: boolean;
};

export type UpdateState =
  | { state: 'idle' }
  | { state: 'checking' }
  | { state: 'available'; version: string; notes: string | null }
  | { state: 'downloading'; version: string; percent: number | null }
  | { state: 'upToDate'; checkedAt: number }
  | { state: 'error'; message: string };

export type Theme = 'system' | 'light' | 'dark';
export type TrayIcon = 'ring' | 'heimdall' | 'polestar';

export type Settings = {
  carName: string;
  refreshMinutes: number | null;
  liveWhileCharging: boolean;
  rearSeatsOpen: boolean;
  startWithWindows: boolean;
  autoCheckUpdates: boolean;
  theme: Theme;
  transparent: boolean;
  trayIcon: TrayIcon;
  heat: Heat;
  notify: Notifications;
  capacityKwh: number;
  pricePerKwh: number | null;
  tripWeather: boolean;
};

/** `heading`, `altitude` and `speed` read 0 when the car doesn't report them. */
export type CarLocation = { lat: number; lon: number; heading: number; altitude: number; speed: number; updated: number | null };

/** `[lat, lon]` */
export type MapPoint = [number, number];
/** A road is one line; an area is one or more rings. */
export type MapShape = MapPoint[][];
export type NamedStreet = { name: string; major: boolean; line: MapPoint[] };
export type MapData = {
  building: MapShape[];
  park: MapShape[];
  water: MapShape[];
  major: MapShape[];
  minor: MapShape[];
  service: MapShape[];
  foot: MapShape[];
  names: NamedStreet[];
};

export type ClimateTimer = { id: string; index: number; hour: number; minute: number; active: boolean; weekdays: number[] };

export type Session = {
  start: number;
  end: number;
  from: number;
  to: number;
  kwh: number;
  cost: number | null;
  kind: string | null;
  peak_kw: number;
  ongoing: boolean;
  /** Its start wasn't seen, or none of it was: it happened somewhere between `start` and `end`. */
  estimated: boolean;
};

export type HistoryReport = {
  since: number | null;
  daily: { day: number; kwh: number }[];
  sessions: Session[];
  trips: Trip[];
  month_kwh: number;
  month_cost: number | null;
  month_km: number;
  month_kwh_per_100km: number | null;
};

export type Trip = {
  start: number;
  end: number;
  km: number;
  kwh: number | null;
  kwh_per_100km: number | null;
  outside_c: number | null;
  from: [number, number] | null;
  to: [number, number] | null;
  /** WMO weather code at the trip's start, and whether it was daytime. */
  weather: { code: number; day: boolean } | null;
};

export type Side = { front_left: boolean | null; front_right: boolean | null; rear_left: boolean | null; rear_right: boolean | null };
export type Lid = { open: boolean; locked: boolean | null } | null;

export type Sensors = {
  status: Status;
  body: { locked: boolean | null; doors: Side; windows: Side; hood: Lid; tailgate: Lid; sunroof: boolean | null; charge_lid: boolean | null } | null;
  health: {
    service_days: number;
    service_km: number;
    brake_fluid_ok: boolean | null;
    coolant_ok: boolean | null;
    washer_fluid_ok: boolean | null;
    lights_checked: number;
    lights_failed: string[];
    v12_ok: boolean | null;
    tyres_kpa: Record<string, number> | null;
  } | null;
  temps: { outside_c: number | null; cabin_c: number | null; battery_c: number | null };
  distance: { odometer_km: number; trip_km: number; last_trip_km: number } | null;
  charging: {
    amp_limit: number | null;
    amp_range: [number, number] | null;
    timer: { start: string | null; stop: string | null; active: boolean } | null;
  };
  car: { model: string; year: string; software: string; usage: string | null } | null;
  /** The readings that failed, in words. */
  unread: string[];
};

export type Snapshot = {
  version: string;
  update: UpdateState;
  settings: Settings;
  status: Status | null;
  signedIn: boolean | null;
  email: string | null;
  live: boolean;
  commands: Record<string, CommandPhase>;
};

export type View = 'main' | 'map' | 'history' | 'sensors' | 'settings';

export type CarCommand =
  | 'climate_start'
  | 'climate_stop'
  | 'lock'
  | 'unlock'
  | 'flash'
  | 'close_windows'
  | 'set_target_soc'
  | 'set_amp_limit'
  | 'set_charge_timer'
  | 'set_climate_timer'
  | 'delete_climate_timer';
