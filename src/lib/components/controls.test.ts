// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import HeatChip from './HeatChip.svelte';
import Tabs from './Tabs.svelte';
import Toggle from './Toggle.svelte';

describe('Toggle', () => {
  it('asks for the opposite of its state', async () => {
    const onchange = vi.fn();
    render(Toggle, { label: 'Notify', on: true, onchange });
    const sw = screen.getByRole('switch', { name: 'Notify' });
    expect(sw.getAttribute('aria-checked')).toBe('true');
    await fireEvent.click(sw);
    expect(onchange).toHaveBeenCalledWith(false);
  });

  it('can be disabled', () => {
    render(Toggle, { label: 'Notify', on: false, disabled: true, onchange: () => {} });
    expect((screen.getByRole('switch') as HTMLButtonElement).disabled).toBe(true);
  });
});

describe('HeatChip', () => {
  it('lights one bar per level', () => {
    for (const level of [0, 1, 3]) {
      const { unmount } = render(HeatChip, { label: 'Left', level, disabled: false, onclick: () => {} });
      expect(document.querySelectorAll('.lv b.on')).toHaveLength(level);
      expect(screen.getByRole('button', { name: `Left, heat ${level} of 3` })).toBeTruthy();
      expect(screen.getByRole('button').classList.contains('on')).toBe(level > 0);
      unmount();
    }
  });
});

describe('Tabs', () => {
  it('highlights the open tab and switches on a click', async () => {
    const onview = vi.fn();
    render(Tabs, { view: 'history', busy: 'map', onview });
    expect(screen.getByRole('button', { name: 'History' }).classList.contains('on')).toBe(true);
    expect(screen.getByRole('button', { current: 'page' }).textContent).toBe('History');
    expect(screen.getByRole('button', { name: 'Map' }).classList.contains('busy')).toBe(true);
    await fireEvent.click(screen.getByRole('button', { name: 'Sensors' }));
    expect(onview).toHaveBeenCalledWith('sensors');
  });

  it('fades the highlight out where it was when settings open', async () => {
    const { rerender } = render(Tabs, { view: 'history', busy: null, onview: () => {} });
    const pill = document.querySelector('.pill') as HTMLElement;
    const at = pill.style.transform;
    expect(at).toContain('200%');
    await rerender({ view: 'settings' });
    expect(pill.classList.contains('gone')).toBe(true);
    expect(pill.style.transform).toBe(at);
  });
});
