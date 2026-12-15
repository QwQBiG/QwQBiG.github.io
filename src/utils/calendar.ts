// Use calendar dates throughout. Local midnight and publication time are converted
// to a date once, so stepping across a DST change always moves by a whole day.
export function calendarDate(year: number, month: number, day: number) {
  return [String(year).padStart(4, '0'), String(month).padStart(2, '0'), String(day).padStart(2, '0')].join('-');
}

export function localDay(now: Date) {
  return calendarDate(now.getFullYear(), now.getMonth() + 1, now.getDate());
}

function midnight(iso: string) {
  return new Date(iso + 'T00:00:00Z');
}

export function validDay(iso: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(iso) || iso.startsWith('0000')) return false;
  const date = midnight(iso);
  return Number.isFinite(date.getTime()) && date.toISOString().startsWith(iso);
}

export function shiftDay(iso: string, delta: number): string | null {
  const date = midnight(iso);
  date.setUTCDate(date.getUTCDate() + delta);
  if (date.getUTCFullYear() < 1 || date.getUTCFullYear() > 9999) return null;
  return date.toISOString().slice(0, 10);
}

export function calendarMonth(year: number, month: number) {
  const first = midnight(calendarDate(year, month, 1));
  const leading = (first.getUTCDay() + 6) % 7;
  first.setUTCMonth(month, 0);
  const days = first.getUTCDate();
  return { leading, days, weeks: Math.ceil((leading + days) / 7) };
}

export function shiftMonth(iso: string, delta: number): string | null {
  const date = midnight(iso);
  const day = date.getUTCDate();
  date.setUTCMonth(date.getUTCMonth() + delta, 1);
  const year = date.getUTCFullYear();
  if (year < 1 || year > 9999) return null;
  const month = date.getUTCMonth() + 1;
  return calendarDate(year, month, Math.min(day, calendarMonth(year, month).days));
}

export function dayInfo(iso: string) {
  const date = midnight(iso);
  const weekday = (date.getUTCDay() + 6) % 7;
  const ordinal = (day: Date) => 1 + (day.getTime() - midnight(calendarDate(day.getUTCFullYear(), 1, 1)).getTime()) / 86400000;
  const dayOfYear = ordinal(date);
  // ISO weeks belong to the year of their Thursday.
  date.setUTCDate(date.getUTCDate() + 3 - weekday);
  return { weekday, dayOfYear, week: Math.ceil(ordinal(date) / 7) };
}
