import assert from 'node:assert/strict';
import { test } from 'node:test';
import { calendarDate, calendarMonth, dayInfo, localDay, shiftDay, shiftMonth, validDay } from '../src/utils/calendar.ts';

test('calendar links accept only real, zero-padded dates', () => {
  for (const date of ['0001-01-01', '2000-02-29', '9999-12-31']) assert.ok(validDay(date), date);
  for (const date of ['', '0000-12-31', '10000-01-01', '2026-2-01', '1900-02-29', '2026-04-31',
    '2026-00-01', '2026-13-01', '2026-01-00', '2026-01-01T12:00Z']) {
    assert.equal(validDay(date), false, date);
  }
});

test('today follows local midnight and stepping days survives both DST transitions', () => {
  const previous = process.env.TZ;
  try {
    process.env.TZ = 'America/New_York';
    assert.equal(localDay(new Date('2026-03-08T04:59:59Z')), '2026-03-07');
    assert.equal(localDay(new Date('2026-03-08T05:00:00Z')), '2026-03-08');
    assert.equal(shiftDay('2026-03-09', -1), '2026-03-08');
    assert.equal(shiftDay('2026-11-01', 1), '2026-11-02');
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});

test('Monday-first months can fill four, five or six weeks', () => {
  assert.deepEqual(calendarMonth(2021, 2), { leading: 0, days: 28, weeks: 4 });
  assert.deepEqual(calendarMonth(2024, 2), { leading: 3, days: 29, weeks: 5 });
  assert.deepEqual(calendarMonth(2021, 5), { leading: 5, days: 31, weeks: 6 });
});

test('month navigation clamps the day and crosses year boundaries', () => {
  assert.equal(shiftMonth('2024-01-31', 1), '2024-02-29');
  assert.equal(shiftMonth('2024-02-29', 12), '2025-02-28');
  assert.equal(shiftMonth('2026-01-31', -1), '2025-12-31');
  assert.equal(shiftDay('2025-12-31', 1), '2026-01-01');
});

test('ISO week numbers can belong to the previous or next year', () => {
  assert.deepEqual(dayInfo('2021-01-03'), { weekday: 6, dayOfYear: 3, week: 53 });
  assert.deepEqual(dayInfo('2024-12-30'), { weekday: 0, dayOfYear: 365, week: 1 });
});

test('early years keep their full date and navigation stops at the supported limits', () => {
  assert.equal(calendarDate(1, 1, 1), '0001-01-01');
  assert.equal(shiftMonth('0099-12-31', 1), '0100-01-31');
  assert.equal(shiftDay('0001-01-01', -1), null);
  assert.equal(shiftMonth('0001-01-01', -1), null);
  assert.equal(shiftDay('9999-12-31', 1), null);
  assert.equal(shiftMonth('9999-12-31', 1), null);
});
