// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import RangeRow from './RangeRow.svelte';

describe('RangeRow', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  function setup(value = 80) {
    const commit = vi.fn();
    const r = render(RangeRow, { label: 'Charge limit', value, min: 40, max: 100, step: 10, unit: '%', commit });
    return { commit, slider: screen.getByRole('slider') as HTMLInputElement, ...r };
  }

  async function slide(slider: HTMLInputElement, v: number) {
    slider.value = String(v);
    await fireEvent.input(slider);
    await fireEvent.change(slider);
  }

  it('shows the value while dragging and sends it on release', async () => {
    const { commit, slider } = setup();
    await fireEvent.pointerDown(slider);
    slider.value = '60';
    await fireEvent.input(slider);
    expect(screen.getByText('60%')).toBeTruthy();
    expect(commit).not.toHaveBeenCalled();
    await fireEvent.change(slider);
    expect(commit).toHaveBeenCalledWith(60);
  });

  it('sends nothing when released on the value it had', async () => {
    const { commit, slider } = setup();
    await fireEvent.pointerDown(slider);
    await slide(slider, 80);
    expect(commit).not.toHaveBeenCalled();
  });

  it('waits for arrow-key presses to stop, then sends the last one', async () => {
    const { commit, slider } = setup();
    await fireEvent.keyDown(slider, { key: 'ArrowLeft' });
    await slide(slider, 70);
    await slide(slider, 60);
    vi.advanceTimersByTime(599);
    expect(commit).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(commit).toHaveBeenCalledExactlyOnceWith(60);
  });

  it('still sends what the keys picked when it goes away mid-wait', async () => {
    const { commit, slider, unmount } = setup();
    await fireEvent.keyDown(slider, { key: 'ArrowRight' });
    await slide(slider, 90);
    unmount();
    expect(commit).toHaveBeenCalledExactlyOnceWith(90);
    vi.advanceTimersByTime(1000);
    expect(commit).toHaveBeenCalledOnce();
  });
});
