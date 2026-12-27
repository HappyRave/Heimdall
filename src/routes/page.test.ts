// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api.ts';
import { history, sensors, snapshot, status, temperatures, type Scenario } from '#lib/demo/fixtures.ts';
import type { Snapshot } from '#lib/types.ts';
import Page from './+page.svelte';

const handlers = new Map<string, (e: { payload: unknown }) => void>();
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, f: (e: { payload: unknown }) => void) => {
    handlers.set(name, f);
    return () => handlers.delete(name);
  }),
}));
vi.mock('#lib/api.ts', () => ({
  api: {
    snapshot: vi.fn(),
    location: vi.fn(),
    sensors: vi.fn(),
    temperatures: vi.fn(),
    history: vi.fn(),
    refresh: vi.fn(),
    saveSettings: vi.fn(),
    checkUpdate: vi.fn(),
    installUpdate: vi.fn(),
    signOut: vi.fn(),
    hide: vi.fn(),
    car: vi.fn(),
    climateTimers: vi.fn(),
    mapTile: vi.fn(),
  },
}));
const mocked = vi.mocked(api);

// The page reads the real clock.
const NOW_S = Math.floor(Date.now() / 1000);
const emit = async (name: string, payload: unknown = null) => {
  handlers.get(name)!({ payload });
  await vi.waitFor(() => {});
};
const tab = (name: string) => screen.getByRole('button', { name: new RegExp(`^${name}$`) });
// The page's own banner, or the one it shows while connecting; not the car's warnings.
const banner = () => document.querySelector('button.banner.warn, .page > .banner.warn')?.textContent ?? null;

/** A promise and the means to settle it from the test. */
function later<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((a, b) => ((resolve = a), (reject = b)));
  return { promise, resolve, reject };
}

async function open(scenario: Scenario = 'parked', tweak: (s: Snapshot) => void = () => {}) {
  const snap = snapshot(scenario, NOW_S);
  tweak(snap);
  mocked.snapshot.mockResolvedValue(snap);
  render(Page);
  if (snap.signedIn !== false) {
    await screen.findByText(snap.settings.carName);
  }
  return snap;
}

describe('the popup', () => {
  beforeEach(() => {
    handlers.clear();
    for (const f of Object.values(mocked)) f.mockReset();
    mocked.location.mockResolvedValue(null);
    mocked.climateTimers.mockReturnValue(new Promise(() => {}));
    mocked.mapTile.mockReturnValue(new Promise(() => {}));
    mocked.hide.mockResolvedValue();
  });

  it('says why it could not reach the app', async () => {
    mocked.snapshot.mockRejectedValue('The service did not start');
    render(Page);
    expect(screen.getByText('Connecting to the car…')).toBeTruthy();
    await vi.waitFor(() => expect(banner()).toBe('The service did not start'));
  });

  it('stays usable while connecting, and drops the connection error once signed in', async () => {
    await open('connecting');
    expect(screen.getByText('Connecting to Polestar…')).toBeTruthy();
    expect(document.querySelector('.big')!.textContent).toBe('74%');
    expect(mocked.location).not.toHaveBeenCalled();
    await emit('error', "Can't reach Polestar");
    await fireEvent.click(screen.getByTitle('Settings'));
    expect(screen.getByText('Sign out')).toBeTruthy();
    expect(banner()).toBe("Can't reach Polestar");
    await emit('session', { signedIn: true, email: 'driver@example.com' });
    await vi.waitFor(() => expect(banner()).toBeNull());
    expect(mocked.location).toHaveBeenCalledOnce();
  });

  it('says it is connecting when there is no saved reading yet', async () => {
    await open('connecting', (s) => (s.status = null));
    expect(screen.getByText('Connecting to Polestar…')).toBeTruthy();
    await emit('session', { signedIn: true, email: 'driver@example.com' });
    expect(screen.getByText('Reading the car…')).toBeTruthy();
  });

  it('keeps the page when the car service restarts', async () => {
    await open();
    await fireEvent.click(screen.getByTitle('Settings'));
    await emit('session', { signedIn: null, email: 'driver@example.com' });
    expect(screen.getByText('Sign out')).toBeTruthy();
    expect(document.querySelector('.dot')!.classList.contains('off')).toBe(true);
  });

  it('shows errors above the page that scrolls', async () => {
    await open();
    await emit('error', 'Polestar is down');
    expect(document.querySelector('.top button.banner.warn')).toBeTruthy();
    expect(document.querySelector('.page button.banner.warn')).toBeNull();
  });

  it('asks to sign in when signed out, and opens the car once signed in', async () => {
    await open('signedOut');
    expect(await screen.findByText('Sign in with Polestar ID')).toBeTruthy();
    expect(mocked.location).not.toHaveBeenCalled();
    await emit('session', { signedIn: true, email: 'driver@example.com' });
    expect(await screen.findByText('Mako')).toBeTruthy();
    expect(mocked.location).toHaveBeenCalledOnce();
  });

  it('drops the errors of a session that ended, so a new sign-in starts clean', async () => {
    await open();
    await emit('error', 'Polestar no longer accepts the saved password; sign in again');
    await emit('session', { signedIn: false, email: 'driver@example.com' });
    expect(await screen.findByText('Sign in with Polestar ID')).toBeTruthy();
    await emit('session', { signedIn: true, email: 'driver@example.com' });
    await screen.findByText('Mako');
    expect(banner()).toBeNull();
  });

  it('opens on the car, with where it is read at once', async () => {
    await open();
    expect(document.querySelector('.big')).toBeTruthy();
    expect(screen.getByText('4 min ago')).toBeTruthy();
    expect(mocked.location).toHaveBeenCalledOnce();
  });

  it('keeps the page up until a tab has its data, then shows it', async () => {
    await open();
    const read = later<ReturnType<typeof history>>();
    mocked.history.mockReturnValue(read.promise);
    await fireEvent.click(tab('History'));
    expect(tab('History').classList.contains('busy')).toBe(true);
    expect(document.querySelector('.big')).toBeTruthy();
    read.resolve(history(NOW_S));
    expect(await screen.findByText('Energy used · last 7 days')).toBeTruthy();
    expect(tab('History').classList.contains('on')).toBe(true);
  });

  it('stays on the page when a tab fails to load, and the next load clears the error', async () => {
    await open();
    mocked.sensors.mockRejectedValueOnce('The car is asleep');
    mocked.temperatures.mockResolvedValue(temperatures(NOW_S));
    await fireEvent.click(tab('Sensors'));
    await vi.waitFor(() => expect(banner()).toBe('The car is asleep'));
    expect(tab('Car').classList.contains('on')).toBe(true);
    mocked.sensors.mockResolvedValue(sensors(status('parked', NOW_S)));
    await fireEvent.click(tab('Sensors'));
    await screen.findByText('Battery and charging');
    expect(banner()).toBeNull();
  });

  it('a slow tab does not pull the view back after another was picked', async () => {
    await open();
    const read = later<ReturnType<typeof history>>();
    mocked.history.mockReturnValue(read.promise);
    await fireEvent.click(tab('History'));
    await fireEvent.click(tab('Car'));
    read.resolve(history(NOW_S));
    await vi.waitFor(() => expect(mocked.history).toHaveBeenCalled());
    await new Promise((r) => setTimeout(r, 0));
    expect(tab('Car').classList.contains('on')).toBe(true);
    expect(tab('History').classList.contains('busy')).toBe(false);
  });

  it('opens the last of two slow tabs picked', async () => {
    await open();
    const [past, now] = [later<ReturnType<typeof history>>(), later<ReturnType<typeof sensors>>()];
    mocked.history.mockReturnValue(past.promise);
    mocked.sensors.mockReturnValue(now.promise);
    mocked.temperatures.mockResolvedValue([]);
    await fireEvent.click(tab('History'));
    await fireEvent.click(tab('Sensors'));
    past.resolve(history(NOW_S));
    await new Promise((r) => setTimeout(r, 0));
    expect(tab('Sensors').classList.contains('busy')).toBe(true);
    now.resolve(sensors(status('parked', NOW_S)));
    expect(await screen.findByText('Battery and charging')).toBeTruthy();
    expect(tab('Sensors').classList.contains('on')).toBe(true);
  });

  it('shows a setting at once and puts it back when the app refuses it', async () => {
    await open();
    const save = later<never>();
    mocked.saveSettings.mockReturnValue(save.promise);
    await fireEvent.click(screen.getByTitle('Settings'));
    await fireEvent.blur(document.querySelector('input.name')!, { target: { value: 'Ghost' } });
    expect(screen.getByText('Ghost')).toBeTruthy();
    save.reject('Could not write the settings file');
    expect(await screen.findByText('Mako')).toBeTruthy();
    expect(banner()).toBe('Could not write the settings file');
  });

  it('follows what Rust reports', async () => {
    await open();
    await emit('status', status('open', NOW_S));
    expect(screen.getByText('Unlocked')).toBeTruthy();
    await emit('commands', { flash: 'sending' });
    expect(screen.getByText('Sent')).toBeTruthy();
    await emit('live', true);
    expect(screen.getByText('Live')).toBeTruthy();
    await emit('error', 'Polestar is down');
    expect(banner()).toBe('Polestar is down');
    await fireEvent.click(screen.getByTitle('Dismiss'));
    expect(banner()).toBeNull();
  });

  it('goes back to the car when hidden and rereads the position when reopened', async () => {
    await open();
    await fireEvent.click(screen.getByTitle('Settings'));
    expect(screen.getByText('Sign out')).toBeTruthy();
    await emit('hiding');
    expect(document.querySelector('.big')).toBeTruthy();
    await emit('opened');
    expect(mocked.location).toHaveBeenCalledTimes(2);
  });

  it('offers an update until dismissed', async () => {
    await open('update');
    mocked.installUpdate.mockResolvedValue();
    expect(screen.getByText(/available$/)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Install' }));
    expect(mocked.installUpdate).toHaveBeenCalledOnce();
    await fireEvent.click(screen.getByTitle('Dismiss'));
    await vi.waitFor(() => expect(screen.queryByText(/available$/)).toBeNull());
    await emit('update', { state: 'downloading', version: '9.9.9', percent: 40 });
    expect(screen.getByText('Downloading v9.9.9 (40%)')).toBeTruthy();
  });

  it('follows the theme setting and the system one', async () => {
    await open('parked', (s) => (s.settings.theme = 'light'));
    expect(document.documentElement.dataset.theme).toBe('light');
    await emit('settings', { ...snapshot('parked', NOW_S).settings, theme: 'system', transparent: false });
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(document.documentElement.dataset.transparent).toBe('false');
  });

  it('hides on Escape', async () => {
    await open();
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(mocked.hide).toHaveBeenCalledOnce();
  });
});
