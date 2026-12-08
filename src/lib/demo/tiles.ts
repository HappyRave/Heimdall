import { VectorTile, type VectorTileFeature, type VectorTileLayer } from '@mapbox/vector-tile';
import { PbfReader } from 'pbf';
import type { MapData, MapPoint, MapShape } from '#lib/types.ts';

// Mirrors src-tauri/src/map_data.rs and map_source.rs, for the demo build only.
const TILEJSON = 'https://tiles.openfreemap.org/planet';
const MAJOR = ['motorway', 'trunk', 'primary', 'secondary', 'tertiary'];
type Layer = Exclude<keyof MapData, 'names'>;

let template: Promise<string> | null = null;

function tileTemplate(): Promise<string> {
  template ??= fetch(TILEJSON)
    .then((r) => (r.ok ? r.json() : Promise.reject(`Can't reach the map service: ${r.status}`)))
    .then((j) => j.tiles?.[0] ?? Promise.reject('Map service sent no tile address'));
  template.catch(() => (template = null));
  return template;
}

export function toLatLon(z: number, x: number, y: number, px: number, py: number, extent: number): MapPoint {
  const n = 2 ** z;
  const fx = (x + px / extent) / n;
  const fy = (y + py / extent) / n;
  const round = (v: number) => Math.round(v * 1e6) / 1e6;
  return [round((Math.atan(Math.sinh(Math.PI * (1 - 2 * fy))) * 180) / Math.PI), round(fx * 360 - 180)];
}

export function shortName(name: string): string {
  return name.split(' - ')[0].trim();
}

export function layerFor(layer: string, polygon: boolean, cls: string): Layer | null {
  if (polygon) {
    if (layer === 'building' || layer === 'water' || layer === 'park') return layer;
    if (layer === 'landcover' && (cls === 'grass' || cls === 'wood')) return 'park';
    return null;
  }
  if (layer !== 'transportation') return null;
  if (MAJOR.includes(cls)) return 'major';
  if (cls === 'minor' || cls === 'service') return cls;
  if (cls === 'path' || cls === 'track') return 'foot';
  return null;
}

export function sortTile(bytes: Uint8Array, z: number, x: number, y: number): MapData {
  const map: MapData = { building: [], park: [], water: [], major: [], minor: [], service: [], foot: [], names: [] };
  const tile = new VectorTile(new PbfReader(bytes));
  for (const [name, layer] of Object.entries(tile.layers) as [string, VectorTileLayer][]) {
    for (let i = 0; i < layer.length; i++) {
      const f: VectorTileFeature = layer.feature(i);
      const cls = String(f.properties.class ?? '');
      // Only the features kept are projected.
      const lines = () => f.loadGeometry().map((l) => l.map((p) => toLatLon(z, x, y, p.x, p.y, f.extent)));
      if (name === 'transportation_name' && f.type !== 3 && !['path', 'track', ''].includes(cls)) {
        const label = f.properties.name;
        if (typeof label === 'string') {
          for (const line of lines()) map.names.push({ name: shortName(label), major: MAJOR.includes(cls), line });
        }
        continue;
      }
      const target = layerFor(name, f.type === 3, cls);
      if (!target) continue;
      const rings: MapShape = lines().filter((l) => l.length > 1);
      if (f.type === 3) map[target].push(rings);
      else map[target].push(...rings.map((l) => [l]));
    }
  }
  return map;
}

export async function fetchTile(z: number, x: number, y: number): Promise<MapData> {
  const url = (await tileTemplate()).replace('{z}', String(z)).replace('{x}', String(x)).replace('{y}', String(y));
  const r = await fetch(url);
  if (!r.ok) throw `Can't fetch the map: ${r.status}`;
  return sortTile(new Uint8Array(await r.arrayBuffer()), z, x, y);
}
