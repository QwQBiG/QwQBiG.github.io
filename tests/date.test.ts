import assert from 'node:assert/strict';
import { test } from 'node:test';
import { archiveMonths, formatDate, formatDisplayDate, getYear, groupByYear } from '../src/utils/date.ts';

test('publication dates use Shanghai time at the UTC day and year boundaries', () => {
  const midnight = new Date('2020-01-01T00:00:00+08:00');
  assert.equal(formatDate(midnight), '2020-01-01');
  assert.equal(formatDisplayDate(midnight), 'Jan 1, 2020');
  assert.equal(getYear(midnight), 2020);
  assert.deepEqual([...groupByYear([{ data: { date: midnight } }]).keys()], [2020]);
});

test('archive groups Shanghai dates once and preserves the order of posts on the same day', () => {
  const entry = (iso: string) => ({ data: { date: new Date(iso) } });
  const first = entry('2026-02-28T20:00:00Z');
  const second = entry('2026-02-28T16:00:00Z');
  const before = entry('2026-02-28T15:59:59Z');
  const months = archiveMonths([first, second, before]);
  assert.deepEqual([...months.keys()], ['2026-03', '2026-02']);
  assert.equal(months.get('2026-03')?.name, 'March');
  assert.equal(months.get('2026-03')?.count, 2);
  assert.deepEqual(months.get('2026-03')?.days.get('2026-03-01'), [first, second]);
  assert.deepEqual(months.get('2026-02')?.days.get('2026-02-28'), [before]);
  assert.equal(archiveMonths([]).size, 0);
});
