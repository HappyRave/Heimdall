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
    expect(document.querySelectorAll('.card.sess')).toHaveLength(3);
    expect(document.querySelectorAll('.card.trip')).toHaveLength(5);
  });

  it('keeps the number on the tallest bar inside the chart', () => {
    setup(history(NOW_S));
    const labels = [...document.querySelectorAll('.chart text')];
    // 9 px type sits on its baseline, so it needs 9 px above it.
    expect(Math.min(...labels.map((t) => Number(t.getAttribute('y'))))).toBeGreaterThanOrEqual(9);
  });

  it('marks a charge it only saw the result of as estimated', () => {
    setup(history(NOW_S));
    const estimated = document.querySelectorAll('.sess.estimated');
    expect(estimated).toHaveLength(1);
    expect(estimated[0].textContent).toContain('34% → 80% · estimated');
    expect(estimated[0].textContent).toContain('≈ 34.5 kWh · €8.63');
    expect(estimated[0].textContent).toMatch(/Between \w+ 09:00 and 18:30/);
  });

  it('still shows the power of a charge it joined halfway', () => {
    const report = history(NOW_S);
    setup({ ...report, sessions: [{ ...report.sessions[0], estimated: true }] });
    const row = document.querySelector('.sess.estimated')!;
    expect(row.textContent).toContain('28% → 80% · AC 11 kW peak');
    expect(row.textContent).toContain('≈ 39 kWh');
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
