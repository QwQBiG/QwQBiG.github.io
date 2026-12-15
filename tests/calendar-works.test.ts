import assert from 'node:assert/strict';
import { test } from 'node:test';
import { calendarWorks, type CalendarWork } from '../src/utils/calendar-works.ts';

const work = (date: string, kind: CalendarWork['kind'], title: string, verse?: string): CalendarWork =>
  ({ date, kind, title, verse, url: '/' + title + '/' });

test('show every work on the selected date before looking back to the same day in earlier years', () => {
  const post = work('2026-11-08', 'post', 'Post');
  const poem = work('2026-11-08', 'poem', 'Poem', 'Line');
  const earlier = work('2024-11-08', 'post', 'Earlier');
  const index = calendarWorks([post, poem, earlier]);
  assert.equal(index.latest, '2026-11-08');
  assert.deepEqual(index.reading('2026-11-08'), { source: 'exact', entries: [post, poem] });
  assert.deepEqual(index.reading('2025-11-08'), { source: 'history', entries: [earlier] });
  assert.deepEqual(index.reading('2027-11-08').entries, [post, poem, earlier]);
  assert.deepEqual(index.matches('2021-11-08').entries, []);
});

test('a daily verse fills a quiet day without adding a publication marker', () => {
  const a = work('2023-01-01', 'poem', 'A', 'First');
  const b = work('2022-04-01', 'poem', 'B', 'Second');
  const index = calendarWorks([work('2024-01-21', 'poem', 'No excerpt'), a, b]);
  const day = index.reading('2024-02-29');
  assert.equal(day.source, 'verse');
  assert.deepEqual(index.matches('2024-02-29').entries, []);
  assert.deepEqual(index.reading('2024-02-29'), day);
  assert.notDeepEqual(index.reading('2024-03-01'), day);
  assert.ok([a, b].includes(index.reading('0001-12-02').entries[0]));
  assert.deepEqual(calendarWorks([]).reading('2026-12-15').entries, []);
});
