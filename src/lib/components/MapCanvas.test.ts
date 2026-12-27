// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api.ts';
import type { CarLocation, MapData } from '#lib/types.ts';
import MapCanvas from './MapCanvas.svelte';

vi.mock('#lib/api.ts', () => ({ api: { mapTile: vi.fn() } }));
const mapTile = vi.mocked(api.mapTile);

const NOW = 1_750_000_000_000;
// Tiles read once are kept for the whole page, so each test parks the car somewhere new.
let spot = 0;
function here(): CarLocation {
  spot++;
  return { lat: 50 + spot * 0.5, lon: 4, heading: 90, altitude: 0, speed: 0, updated: NOW / 1000 - 60 };
}

function road(loc: CarLocation): MapData {
  const empty = { building: [], park: [], water: [], minor: [], service: [], foot: [], names: [] };
  return { ...empty, major: [[[[loc.lat - 0.001, loc.lon], [loc.lat + 0.001, loc.lon]]]] };
}

const majorPath = () => document.querySelector('path.road.major')!.getAttribute('d');

describe('MapCanvas', () => {
  beforeEach(() => {
    mapTile.mockReset();
  });

  it('draws the tiles around the car, asking for each one once', async () => {
    const loc = here();
    let answer!: (d: MapData) => void;
    mapTile.mockImplementation(() => new Promise((r) => (answer = r)));
    render(MapCanvas, { location: loc, now: NOW });
    expect(screen.getByText('Loading map…')).toBeTruthy();
    expect(majorPath()).toBe('');
    const asked = mapTile.mock.calls.map((c) => c.join('/'));
    expect(asked.length).toBeGreaterThan(0);
    expect(new Set(asked).size).toBe(asked.length);
    answer(road(loc));
    await vi.waitFor(() => expect(majorPath()).not.toBe(''));
    expect(screen.queryByText('Loading map…')).toBeNull();
    expect(screen.getByText('Parked 1 min ago')).toBeTruthy();
  });

  it('fills areas where neighbouring tiles overlap', () => {
    mapTile.mockImplementation(() => new Promise(() => {}));
    render(MapCanvas, { location: here(), now: NOW });
    // Tiles share one path and repeat each other's edges; even-odd would cut those out.
    for (const layer of ['park', 'water', 'building']) expect(document.querySelector(`path.${layer}`)!.getAttribute('fill-rule')).toBe('nonzero');
  });

  it('draws a spot it has seen before at once, without asking again', async () => {
    const loc = here();
    mapTile.mockImplementation(async () => road(loc));
    const first = render(MapCanvas, { location: loc, now: NOW });
    await vi.waitFor(() => expect(majorPath()).not.toBe(''));
    first.unmount();
    mapTile.mockClear();
    render(MapCanvas, { location: loc, now: NOW });
    expect(majorPath()).not.toBe('');
    expect(mapTile).not.toHaveBeenCalled();
  });

  it('says when the map could not be read', async () => {
    mapTile.mockRejectedValue('No internet');
    render(MapCanvas, { location: here(), now: NOW });
    expect((await screen.findByText('Map unavailable')).title).toBe('No internet');
  });

  it('gives each map on the page its own SVG ids', () => {
    mapTile.mockImplementation(() => new Promise(() => {}));
    const loc = here();
    render(MapCanvas, { location: loc, now: NOW });
    render(MapCanvas, { location: loc, now: NOW, onopen: () => {} });
    const ids = [...document.querySelectorAll('[id]')].map((e) => e.id);
    expect(ids.length).toBeGreaterThan(1);
    expect(new Set(ids).size).toBe(ids.length);
  });

  it('zooms in on a double click and recentres on the car', async () => {
    mapTile.mockImplementation(() => new Promise(() => {}));
    render(MapCanvas, { location: here(), now: NOW });
    expect(screen.queryByRole('button', { name: 'Back to the car' })).toBeNull();
    await fireEvent.dblClick(screen.getByRole('img'), { clientX: 10, clientY: 10 });
    const recentre = await screen.findByRole('button', { name: 'Back to the car' });
    await fireEvent.click(recentre);
    expect(screen.queryByRole('button', { name: 'Back to the car' })).toBeNull();
  });

  it('as a preview strip it opens the map and ignores zooming', async () => {
    mapTile.mockImplementation(() => new Promise(() => {}));
    const onopen = vi.fn();
    render(MapCanvas, { location: here(), now: NOW, onopen });
    await fireEvent.dblClick(screen.getByRole('img'), { clientX: 10, clientY: 10 });
    await new Promise((r) => requestAnimationFrame(r));
    expect(screen.queryByRole('button', { name: 'Back to the car' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Open the map' }));
    expect(onopen).toHaveBeenCalledOnce();
  });
});
