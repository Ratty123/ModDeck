import type { StatSnapshot } from './types/ipc';

export interface Marker {
  date: string;
  version: string;
  mod: string;
  name: string;
}
export const utcDate = (value: Date) => value.toISOString().slice(0, 10);
export function shift(day: string, n: number) {
  return utcDate(new Date(Date.parse(day) + n * 86400000));
}
export function dailyGains(rows: StatSnapshot[]) {
  return rows.slice(1).flatMap((row, index) => {
    const prior = rows[index];
    return shift(prior.snapshot_date, 1) === row.snapshot_date
      ? [{ label: row.snapshot_date, value: row.downloads - prior.downloads }]
      : [];
  });
}
export function ratio(n: number, d: number, factor = 100) {
  return d > 0 ? (n * factor) / d : null;
}
export function period(rows: StatSnapshot[], dates: string[], start: string, end: string, complete: boolean) {
  if (!start || !end || start > end) return null;
  const days = Math.round((Date.parse(end) - Date.parse(start)) / 86400000) + 1;
  const byDay = new Map(rows.map((s) => [s.snapshot_date, s]));
  const begin = byDay.get(shift(start, -1)),
    last = byDay.get(end),
    prior = byDay.get(shift(start, -days - 1));
  if (!begin || !last) return null;
  const downloads = last.downloads - begin.downloads;
  const previous = prior ? begin.downloads - prior.downloads : null;
  const bugs = complete ? dates.filter((d) => d >= start && d <= end).length : null;
  const endorsements = last.endorsements - begin.endorsements;
  return {
    downloads,
    previous,
    endorsements,
    bugs,
    growth: previous === null ? null : ratio(downloads - previous, previous),
    change: previous === null ? null : downloads - previous,
    endorsementRate: ratio(endorsements, downloads),
    bugRate: bugs === null ? null : ratio(bugs, downloads, 1000),
    comments: last.comment_count - begin.comment_count,
  };
}
export function aroundRelease(
  rows: StatSnapshot[],
  dates: string[],
  day: string,
  n: number,
  complete: boolean,
) {
  return {
    before: period(rows, dates, shift(day, -n), shift(day, -1), complete),
    after: period(rows, dates, day, shift(day, n - 1), complete),
  };
}
