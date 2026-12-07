// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { View } from '#lib/types.ts';
import Header from './Header.svelte';

function setup(view: View, online: boolean | null, refreshing = false) {
  const props = { onrefresh: vi.fn(), onview: vi.fn() };
  render(Header, { name: 'Mako', online, updated: '4 min ago', refreshing, view, ...props });
  return props;
}

describe('Header', () => {
  it('says when the car is offline', () => {
    setup('main', false);
    expect(screen.getByText('Offline · 4 min ago')).toBeTruthy();
    expect(document.querySelector('.dot')!.classList.contains('off')).toBe(true);
  });

  it('refreshes on a click, with the online dot lit', async () => {
    const { onrefresh } = setup('main', true);
    await fireEvent.click(screen.getByTitle('Refresh'));
    expect(onrefresh).toHaveBeenCalledOnce();
    expect(document.querySelector('.dot')!.classList.contains('off')).toBe(false);
  });

  it('spins and locks the refresh button while refreshing', () => {
    setup('main', true, true);
    const refresh = screen.getByTitle('Refresh') as HTMLButtonElement;
    expect(refresh.disabled && refresh.classList.contains('spin')).toBe(true);
  });

  it('the settings button opens settings, and closes them back to the car', async () => {
    const { onview } = setup('history', null);
    await fireEvent.click(screen.getByTitle('Settings'));
    expect(onview).toHaveBeenLastCalledWith('settings');
    const again = setup('settings', null);
    await fireEvent.click(screen.getAllByTitle('Settings')[1]);
    expect(again.onview).toHaveBeenLastCalledWith('main');
  });
});
