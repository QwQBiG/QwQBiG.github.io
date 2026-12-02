import assert from 'node:assert/strict';
import { test } from 'node:test';
import { getAboutDiscs, getAboutYears } from '../src/utils/about-years.ts';
import type { Post } from '../src/utils/content.ts';

function entry(collection: Post['collection'], slug: string, at: string, data = {}): Post {
  return {
    id: slug + '.md', slug, collection,
    data: { title: slug, date: new Date(at), categories: [], ...data },
  } as Post;
}

test('only the newest disc can be partially filled, at every six-year boundary', () => {
  const cases: [number, number[]][] = [
    [0, []], [1, [1]], [6, [6]], [7, [1, 6]], [12, [6, 6]], [13, [1, 6, 6]],
  ];
  for (const [count, lengths] of cases) {
    const years = Object.freeze(Array.from({ length: count }, (_, i) => ({ year: 2040 - i })));
    const discs = getAboutDiscs(years);
    assert.deepEqual(discs.map(disc => disc.length), lengths);
    assert.deepEqual(discs.flat(), years);
  }
});

test('quiet years take no space and later publications leave full discs intact', () => {
  const firstDisc = [2026, 2024, 2022, 2021, 2018, 2010].map(year => ({ year }));
  const nextDisc = [2040, 2037, 2035, 2034, 2032, 2028].map(year => ({ year }));
  const latest = { year: 2044 };
  assert.deepEqual(getAboutDiscs([nextDisc[5], ...firstDisc]), [[nextDisc[5]], firstDisc]);
  assert.deepEqual(getAboutDiscs([latest, ...nextDisc, ...firstDisc]), [[latest], nextDisc, firstDisc]);
});

test('marks use Shanghai calendar dates, including leap day and New Year', () => {
  const years = getAboutYears([
    entry('cs', 'year-end', '2024-12-31T15:59:00Z'),
    entry('poetry', 'new-year', '2024-12-31T16:00:00Z'),
    entry('cs', 'leap-day', '2024-02-28T16:05:00Z'),
  ]);
  assert.deepEqual(years.map(y => [y.year, y.entries.map(e => e.day)]), [[2025, [0]], [2024, [365, 59]]]);
});

test('coincident publications retain separate marks, stable ordering, URLs and original verse', () => {
  const time = '2026-04-05T08:00:00+08:00';
  const verse = '江岸雨声迟，\n小舟入暮时。';
  const poem = entry('poetry', 'posts/folder/小舟', time, { excerpt: verse, description: 'about the poem' });
  const note = entry('cs', 'posts/notebook', time, { description: 'A notebook.' });
  const later = entry('cs', 'posts/after', '2026-04-05T15:00:00+08:00', { description: 'posts/after' });
  const input = [poem, note, later];
  const [{ entries }] = getAboutYears(input);
  assert.deepEqual(entries.map(e => [e.type, e.day, e.url, e.excerpt]), [
    ['cs', 94, '/cs/posts/after/', undefined],
    ['cs', 94, '/cs/posts/notebook/', undefined],
    ['poetry', 94, '/poetry/posts/folder/小舟/', verse],
  ]);
  assert.deepEqual(input, [poem, note, later]);
});

test('a description is never presented as a quotation from a poem', () => {
  const poem = entry('poetry', 'without-verse', '2026-04-05', { description: 'An introduction to the poem.' });
  assert.equal(getAboutYears([poem])[0].entries[0].excerpt, undefined);
});

test('hidden works, drafts, and series landing pages do not create marks or empty years', () => {
  const time = '2025-04-05';
  assert.deepEqual(getAboutYears([
    entry('poetry', 'draft', time, { draft: true }),
    entry('cs', 'hidden', time, { hidden: true }),
    entry('cs', 'posts/series/index', time),
    entry('cs', 'posts/overview', time, { categories: ['合集'] }),
  ]), []);
});
