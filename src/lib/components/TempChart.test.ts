// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { temperatures } from '#lib/demo/fixtures.ts';
import TempChart from './TempChart.svelte';

const NOW_S = 1_750_000_000;
const points = () => (document.querySelector('path.line')?.getAttribute('d') ?? '').split(/[ML]/).length - 1;

describe('TempChart', () => {
  it('shows the last day, or the week on request', async () => {
    render(TempChart, { temps: temperatures(NOW_S), now: NOW_S * 1000, current: 6.5 });
    expect(points()).toBe(25);
    expect(document.querySelector('.ax span:last-child')!.textContent).toBe('now');
    expect(screen.getByText('6.5°')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: '7 d' }));
    expect(points()).toBe(7 * 24 + 1);
    await fireEvent.click(screen.getByRole('button', { name: '24 h' }));
    expect(points()).toBe(25);
  });

  it('gives min and max of the readings shown', () => {
    const at = (h: number) => NOW_S - h * 3600;
    render(TempChart, { temps: [[at(30), -9], [at(5), -1.5], [at(1), 3.2]], now: NOW_S * 1000, current: null });
    expect(screen.getByText('min -1.5° · max 3.2°')).toBeTruthy();
    expect(screen.getByText('—')).toBeTruthy();
  });

  it('needs two readings to draw a line', () => {
    render(TempChart, { temps: [[NOW_S - 60, 4]], now: NOW_S * 1000, current: 4 });
    expect(document.querySelector('.chart svg')).toBeNull();
    expect(screen.getByText(/Not enough readings yet/)).toBeTruthy();
  });
});
