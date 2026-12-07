import { PbfWriter } from 'pbf';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fetchTile, layerFor, shortName, sortTile, toLatLon } from './tiles.ts';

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

  describe('fetchTile', () => {
    const reply = (status: number, body: unknown) =>
      new Response(body instanceof Uint8Array ? new Uint8Array(body) : JSON.stringify(body), { status });
    afterEach(() => {
      vi.unstubAllGlobals();
    });

    it('asks again for the tile address after failing to get it', async () => {
      const fetch = vi.fn().mockResolvedValueOnce(reply(503, null)).mockResolvedValueOnce(reply(200, { tiles: [] }));
      vi.stubGlobal('fetch', fetch);
      await expect(fetchTile(1, 1, 1)).rejects.toBe("Can't reach the map service: 503");
      await expect(fetchTile(1, 1, 1)).rejects.toBe('Map service sent no tile address');
      expect(fetch).toHaveBeenCalledTimes(2);
    });

    it('reads the tile address once, then fetches tiles from it', async () => {
      const fetch = vi.fn(async (url: string) =>
        url.endsWith('/planet') ? reply(200, { tiles: ['https://t/{z}/{x}/{y}.pbf'] }) : url === 'https://t/1/1/0.pbf' ? reply(404, null) : reply(200, tile()),
      );
      vi.stubGlobal('fetch', fetch);
      expect((await fetchTile(1, 1, 1)).major).toHaveLength(1);
      await expect(fetchTile(1, 1, 0)).rejects.toBe("Can't fetch the map: 404");
      expect(fetch.mock.calls.map(([u]) => u)).toEqual(['https://tiles.openfreemap.org/planet', 'https://t/1/1/1.pbf', 'https://t/1/1/0.pbf']);
    });
  });
});
