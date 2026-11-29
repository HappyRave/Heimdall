export type WeatherIconName =
  | 'clear-day'
  | 'clear-night'
  | 'partly-day'
  | 'partly-night'
  | 'cloudy'
  | 'fog'
  | 'drizzle'
  | 'rain'
  | 'snow'
  | 'thunder';

/** The icon for a WMO weather code, as Open-Meteo reports it; `null` for a code it doesn't use. */
export function weatherIcon(code: number, day: boolean): WeatherIconName | null {
  if (code === 0) return day ? 'clear-day' : 'clear-night';
  if (code === 1 || code === 2) return day ? 'partly-day' : 'partly-night';
  if (code === 3) return 'cloudy';
  if (code === 45 || code === 48) return 'fog';
  if (code >= 51 && code <= 57) return 'drizzle';
  if ((code >= 61 && code <= 67) || (code >= 80 && code <= 82)) return 'rain';
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return 'snow';
  if (code >= 95 && code <= 99) return 'thunder';
  console.error(`Unknown weather code ${code}`);
  return null;
}

export const WEATHER_NAMES: Record<WeatherIconName, string> = {
  'clear-day': 'Clear',
  'clear-night': 'Clear',
  'partly-day': 'Partly cloudy',
  'partly-night': 'Partly cloudy',
  cloudy: 'Overcast',
  fog: 'Fog',
  drizzle: 'Drizzle',
  rain: 'Rain',
  snow: 'Snow',
  thunder: 'Thunderstorm',
};
