import { PbfWriter } from 'pbf';
import { describe, expect, it } from 'vitest';
import { layerFor, shortName, sortTile, toLatLon } from './tiles';

// Matches the tests in src-tauri/src/map_data.rs.
describe('demo map tiles', () => {
  it('places tile coordinates in lat/lon', () => {
    expect(toLatLon(0, 0, 0, 0, 0, 4096)).toEqual([85.051129, -180]);
    expect(toLatLon(0, 0, 0, 2048, 2048, 4096)).toEqual([0, 0]);
    expect(toLatLon(1, 1, 1, 0, 0, 4096)).toEqual([0, 0]);
  });

  it('keeps the first of two Brussels street names', () => {
    expect(shortName('Avenue Louise - Louizalaan')).toBe('Avenue Louise');
    expect(shortName('Rue Haute')).toBe('Rue Haute');
  });

  it('sorts features into the same layers as the app', () => {
    expect(layerFor('building', true, '')).toBe('building');
    expect(layerFor('landcover', true, 'wood')).toBe('park');
    expect(layerFor('landcover', true, 'farmland')).toBeNull();
    expect(layerFor('transportation', false, 'primary')).toBe('major');
    expect(layerFor('transportation', false, 'minor')).toBe('minor');
    expect(layerFor('transportation', false, 'service')).toBe('service');
    expect(layerFor('transportation', false, 'path')).toBe('foot');
    expect(layerFor('transportation', true, 'primary')).toBeNull();
    expect(layerFor('poi', false, '')).toBeNull();
  });

  // A minimal vector tile: one road and one building, written with the MVT protobuf layout.
  function tile(): Uint8Array {
    const zz = (n: number) => (n << 1) ^ (n >> 31);
    const cmd = (id: number, count: number) => (id & 7) | (count << 3);
    const layer = (name: string, type: number, keys: string[], values: string[], tags: number[], geom: number[]) => (_: unknown, pbf: PbfWriter) => {
      pbf.writeVarintField(15, 2);
      pbf.writeStringField(1, name);
      pbf.writeMessage(2, (_f: unknown, p: PbfWriter) => {
        p.writePackedVarint(2, tags);
        p.writeVarintField(3, type);
        p.writePackedVarint(4, geom);
      }, null);
      keys.forEach((k) => pbf.writeStringField(3, k));
      values.forEach((v) => pbf.writeMessage(4, (_v: unknown, p: PbfWriter) => p.writeStringField(1, v), null));
      pbf.writeVarintField(5, 4096);
    };
    const pbf = new PbfWriter();
    pbf.writeMessage(3, layer('transportation', 2, ['class'], ['primary'], [0, 0], [cmd(1, 1), zz(0), zz(0), cmd(2, 1), zz(4096), zz(0)]), null);
    pbf.writeMessage(3, layer('building', 3, [], [], [], [cmd(1, 1), zz(0), zz(0), cmd(2, 2), zz(2048), zz(0), zz(0), zz(2048), cmd(7, 1)]), null);
    return pbf.finish();
  }

  it('decodes a whole tile', () => {
    const map = sortTile(tile(), 1, 1, 1);
    expect(map.major).toEqual([[[[0, 0], [0, 180]]]]);
    expect(map.building).toHaveLength(1);
    expect(map.building[0][0]).toHaveLength(4);
    expect(map.building[0][0][3]).toEqual(map.building[0][0][0]);
    expect(map.minor).toEqual([]);
  });
});
