// @vitest-environment jsdom
import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { history } from '#lib/demo/fixtures.ts';
import type { HistoryReport } from '#lib/types.ts';
import HistoryView from './HistoryView.svelte';

const NOW_S = 1_750_000_000;
const setup = (report: HistoryReport) => render(HistoryView, { report, now: NOW_S * 1000 });

describe('HistoryView', () => {
  it('adds up the week and marks today', () => {
    setup(history(NOW_S));
    expect(screen.getByText('80.2')).toBeTruthy();
    const bars = document.querySelectorAll('.chart rect');
    expect(bars).toHaveLength(7);
    expect(bars[6].classList.contains('today')).toBe(true);
    expect(document.querySelectorAll('.card.sess')).toHaveLength(2);
    expect(document.querySelectorAll('.card.trip')).toHaveLength(5);
  });

  it('marks the month average on every trip that used energy', () => {
    setup(history(NOW_S));
    expect(screen.getByText('kWh/100 km · tick = month average')).toBeTruthy();
    expect(document.querySelectorAll('.trip u')).toHaveLength(5);
    // The long trip ended on a charger.
    expect(screen.getAllByText('charged')).toHaveLength(1);
  });

  it('explains an empty history', () => {
    const empty: HistoryReport = {
      since: null,
      daily: [],
      sessions: [],
      trips: [],
      month_kwh: 0,
      month_cost: null,
      month_km: 0,
      month_kwh_per_100km: null,
    };
    setup(empty);
    expect(screen.getByText('No charge sessions recorded yet.')).toBeTruthy();
    expect(screen.getByText(/No trips recorded yet/)).toBeTruthy();
    expect(screen.queryByText(/tick = month average/)).toBeNull();
    expect(screen.getByText('History builds up from now on, one reading per refresh.')).toBeTruthy();
  });
});
