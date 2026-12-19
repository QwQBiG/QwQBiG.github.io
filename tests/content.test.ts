import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  createContentIndex,
  getPoetryListing,
  getPostTags,
  getPostUrl,
  getSearchPreview,
  getSeriesNavigation,
  getSeriesListing,
  getTagKey,
  getTagUrl,
  isSeriesEntry,
} from '../src/utils/content.ts';
import type { CSPost, PoetryPost } from '../src/utils/content.ts';

function csPost(id: string, data: Partial<CSPost['data']> = {}, slug = id.replace(/\.(?:md|mdx)$/, '')): CSPost {
  return {
    id,
    slug,
    collection: 'cs',
    body: '',
    data: {
      title: id,
      date: new Date('2026-01-01T12:00:00+08:00'),
      tags: [],
      categories: [],
      weight: 0,
      draft: false,
      hidden: false,
      pin: false,
      ...data,
    },
  } as CSPost;
}

function poetryPost(id: string, data: Partial<PoetryPost['data']> = {}): PoetryPost {
  return {
    id,
    slug: id.replace(/\.md$/, ''),
    collection: 'poetry',
    body: '',
    data: {
      title: id,
      date: new Date('2026-01-01T12:00:00+08:00'),
      tags: [],
      genre: '其他',
      mood: [],
      draft: false,
      hidden: false,
      pin: false,
      ...data,
    },
  } as PoetryPost;
}

test('the search index includes copied poetry lines and only stores a separate excerpt for a distinct introduction', () => {
  const excerpt = '  The river runs,\n  the moon is still.  ';
  const preview = 'The river runs, the moon is still.';
  for (const description of [undefined, '  ', 'River song', preview]) {
    const poem = poetryPost('song.md', { title: 'River song', description, excerpt });
    assert.deepEqual(getSearchPreview(poem), { description: preview });
  }
  const poem = poetryPost('song.md', { title: 'River song', description: 'Written in spring.', excerpt });
  assert.deepEqual(getSearchPreview(poem), { description: 'Written in spring.', excerpt: preview });
  assert.deepEqual(getSearchPreview(csPost('notes.md', { description: 'Notes' })), { description: 'Notes' });
  assert.deepEqual(getSearchPreview(poetryPost('poem.md')), { description: undefined });
});

test('latest articles include standalone files, nested files, and poetry without counting series indexes', () => {
  const standalone = csPost('posts/project.md', { date: new Date('2026-08-01T12:00:00+08:00') });
  const poem = poetryPost('posts/folder/poem.md', { date: new Date('2026-07-17T12:00:00+08:00') });
  const nested = csPost('posts/folder/article.md', { date: new Date('2026-07-13T12:00:00+08:00') });
  const index = csPost('posts/folder/index.md', { date: new Date('2026-09-01T12:00:00+08:00') }, 'posts/folder');
  const inputCS = [nested, index, standalone];
  const content = createContentIndex({ cs: inputCS, poetry: [poem] });

  assert.deepEqual(content.latestPosts, [standalone, poem, nested]);
  assert.equal(content.posts.length, 3);
  assert.equal(content.csPosts.length, 2);
  assert.equal(content.poetryPosts.length, 1);
  assert.equal(content.series.length, 1);
  assert.deepEqual(inputCS, [nested, index, standalone], 'sorting must not mutate caller arrays');
  assert.equal(getPostUrl(poem), '/poetry/posts/folder/poem/');
});

test('the poetry grid promotes only visible pins while feeds and latest articles keep publication order', () => {
  const olderPin = poetryPost('poems/preface.md', { pin: true, date: new Date('2023-10-01T10:30:00+08:00') });
  const newerPin = poetryPost('poems/dedication.md', { pin: true, date: new Date('2024-12-31') });
  const newPoem = poetryPost('poems/new.md', { date: new Date('2026-06-01') });
  const recentPoem = poetryPost('poems/recent.md', { date: new Date('2025-07-01') });
  const hidden = poetryPost('poems/hidden.md', { pin: true, hidden: true });
  const draft = poetryPost('poems/draft.md', { pin: true, draft: true });
  const article = csPost('posts/newest.md', { date: new Date('2026-11-01') });
  const index = createContentIndex({ cs: [article], poetry: [olderPin, hidden, newPoem, newerPin, draft, recentPoem] });

  assert.deepEqual(getPoetryListing(index.poetryPosts), [newerPin, olderPin, newPoem, recentPoem]);
  assert.deepEqual(index.poetryPosts, [newPoem, recentPoem, newerPin, olderPin]);
  assert.deepEqual(index.posts, [article, newPoem, recentPoem, newerPin, olderPin]);
  assert.deepEqual(index.latestPosts, [article, newPoem, recentPoem]);
});

test('series detection follows metadata or exact index filenames regardless of directory depth', () => {
  assert.equal(isSeriesEntry(csPost('posts/deep/nested/index.md')), true);
  assert.equal(isSeriesEntry(csPost('posts/legacy/_index.md')), true);
  assert.equal(isSeriesEntry(csPost('posts/overview.md', { categories: ['合集'] })), true);
  assert.equal(isSeriesEntry(csPost('posts/search-index.md')), false);
  assert.equal(isSeriesEntry(csPost('posts/indexed-notes.md')), false);
});

test('drafts have no routes and hidden entries retain routes without affecting listings or counts', () => {
  const visible = csPost('posts/visible.md', { tags: ['visible'] });
  const hidden = csPost('posts/hidden.md', { hidden: true, tags: ['hidden'], date: new Date('2000-01-01') });
  const draft = csPost('posts/draft.md', { draft: true, tags: ['draft'] });
  const hiddenPoem = poetryPost('posts/hidden-poem.md', { hidden: true });
  const draftPoem = poetryPost('posts/draft-poem.md', { draft: true });
  const hiddenSeries = csPost('posts/hidden/index.md', { hidden: true });
  const content = createContentIndex({ cs: [visible, hidden, draft, hiddenSeries], poetry: [hiddenPoem, draftPoem] });

  assert.deepEqual(content.posts, [visible]);
  assert.deepEqual(content.tags, [['visible', 1]]);
  assert.equal(content.series.length, 0);
  assert.equal(content.firstPublishedYear, 2026);
  assert.ok(content.publishedCS.includes(hidden));
  assert.ok(content.publishedCS.includes(hiddenSeries));
  assert.ok(!content.publishedCS.includes(draft));
  assert.deepEqual(content.publishedPoetry, [hiddenPoem]);
});

test('series counts and ordering use only visible member articles', () => {
  const index = csPost('posts/course/index.md', { title: 'Course', pin: true });
  const second = csPost('posts/course/two.md', { series: ['Course'], weight: 2 });
  const first = csPost('posts/course/one.md', { series: ['Course'], weight: 1 });
  const hidden = csPost('posts/course/hidden.md', { series: ['Course'], hidden: true });
  const draft = csPost('posts/course/draft.md', { series: ['Course'], draft: true });
  const other = csPost('posts/unrelated.md');
  const content = createContentIndex({ cs: [second, hidden, index, other, draft, first] });

  assert.equal(content.series[0].postCount, 2);
  assert.deepEqual(content.series[0].posts, [first, second]);
  assert.deepEqual(content.pinnedSeries, content.series);
  assert.equal(content.series[0].slug, index.slug);
});

test('series badges and adjacent links use consecutive public positions even when weights repeat', () => {
  const index = csPost('course/index.md', { title: 'Course' });
  const member = (id: string, weight: number, hidden = false) =>
    csPost(id, { series: ['Course'], weight, hidden });
  const intro = member('intro.md', 0);
  const a = member('a.md', 1);
  const b = member('b.md', 1);
  const end = member('end.md', 10);
  const hidden = member('hidden.md', 2, true);
  const content = createContentIndex({ cs: [index, b, hidden, intro, a, end] });
  const overview = getSeriesNavigation(index, content);
  assert.equal(overview.current, undefined);
  assert.deepEqual(overview.entries.map(({ post, number }) => [post, number]),
    [[intro, 1], [a, 2], [b, 3], [end, 4]]);
  const page = getSeriesNavigation(b, content);
  assert.deepEqual(page.entries, overview.entries);
  assert.equal(page.current?.number, 3);
  assert.equal(page.previous, a);
  assert.equal(page.next, end);
  assert.equal(getSeriesNavigation(intro, content).previous, undefined);
  assert.equal(getSeriesNavigation(end, content).next, undefined);
  assert.equal(getSeriesNavigation(hidden, content).current, undefined);
});

test('a shared post appears once when navigating multiple series without public indexes', () => {
  const first = csPost('a.md', { series: ['A'] });
  const both = csPost('b.md', { series: ['A', 'B'] });
  const last = csPost('c.md', { series: ['B'] });
  const page = getSeriesNavigation(both, createContentIndex({ cs: [last, first, both] }));
  assert.deepEqual(page.entries.map(entry => entry.post), [first, both, last]);
  assert.equal(page.previous, first);
  assert.equal(page.next, last);
});

test('tags count distinct articles across both collections and exclude metadata-only tags', () => {
  const one = csPost('posts/one.md', { tags: ['shared', ' shared ', 'shared', 'e\u0301', 'é', '', ' '] });
  const two = poetryPost('posts/two.md', { tags: ['shared', 'poetry'] });
  const index = csPost('posts/course/index.md', { tags: ['series-only'] });
  const content = createContentIndex({ cs: [one, index], poetry: [two] });

  assert.deepEqual(getPostTags(one), ['shared', 'é']);
  assert.deepEqual(new Map(content.tags), new Map([['shared', 2], ['é', 1], ['poetry', 1]]));
  assert.deepEqual(content.tags[0], ['shared', 2]);
  assert.deepEqual(content.tagGroups.get('shared')?.posts, content.posts);
  assert.deepEqual(content.tagGroups.get('é')?.posts, [one]);
  assert.equal(content.tagGroups.has('series-only'), false);
});

test('case variants in one article share a tag while keeping its first written label', () => {
  const post = csPost('posts/one.md', { tags: [' java ', 'Java', 'JAVA', ' Rust ', 'rust', 'e\u0301', 'É', ''] });
  assert.deepEqual(getPostTags(post), ['java', 'Rust', 'é']);
  assert.equal(getTagKey(' É '), getTagKey('e\u0301'));
  assert.equal(getTagKey(' Java '), 'java');
});

test('tag counts merge case variants across articles with stable display names from all labels', () => {
  const one = csPost('posts/one.md', { tags: ['rust', 'Rust', 'java', 'Java', 'Hugo'] });
  const two = poetryPost('posts/two.md', { tags: ['RUST', 'JAVA', 'hugo'] });
  const first = createContentIndex({ cs: [one], poetry: [two] });

  assert.deepEqual(new Map(first.tags), new Map([['RUST', 2], ['JAVA', 2], ['Hugo', 2]]));
  assert.equal(first.tags.length, 3);
  assert.deepEqual(createContentIndex({ cs: [one] }).tags.find(([tag]) => getTagKey(tag) === 'rust'), ['Rust', 1]);
});

test('all labels of a logical tag generate the same safe URL', () => {
  for (const variant of ['Rust', 'rust', ' RUST ']) {
    assert.equal(getTagUrl(variant), '/tags/rust/');
  }
  assert.equal(getTagUrl('C++'), '/tags/c%2B%2B/');
  assert.equal(getTagUrl(' É '), getTagUrl('e\u0301'));
  const variants = [csPost('posts/one.md', { tags: ['java'] }), csPost('posts/two.md', { tags: ['Java'] })];
  assert.deepEqual(createContentIndex({ cs: variants }).tags, [['Java', 2]]);
  assert.deepEqual(createContentIndex({ cs: [...variants].reverse() }).tags, [['Java', 2]]);
});

test('equal dates sort consistently across collection input order', () => {
  const a = csPost('posts/a.md');
  const b = csPost('posts/b.md');
  const poem = poetryPost('posts/a.md');
  assert.deepEqual(
    createContentIndex({ cs: [b, a], poetry: [poem] }).posts,
    createContentIndex({ cs: [a, b], poetry: [poem] }).posts,
  );
});

test('the first content year uses Shanghai dates and supports an empty blog', () => {
  const oldPoem = poetryPost('posts/preface.md', { date: new Date('2020-01-01T00:00:00+08:00') });
  const index = csPost('posts/course/index.md', { date: new Date('1990-01-01T00:00:00+08:00') });
  assert.equal(createContentIndex({ cs: [index], poetry: [oldPoem] }).firstPublishedYear, 2020);
  assert.equal(createContentIndex({}).firstPublishedYear, null);
});

test('only tags with a public article archive have a link on series or hidden article headers', () => {
  const series = csPost('network/index.md', { tags: [' UNIX ', 'DPDK', 'Rust', 'É'] });
  const visible = csPost('network/intro.md', { tags: ['unix', 'e\u0301'] });
  const hidden = csPost('draft-note.md', { hidden: true, tags: ['private', 'UNIX'] });
  const poem = poetryPost('poem.md', { tags: ['Rust'] });
  const { tagUrls } = createContentIndex({ cs: [series, visible, hidden], poetry: [poem] });

  assert.deepEqual(getPostTags(series).map(label => tagUrls.get(getTagKey(label))),
    ['/tags/unix/', undefined, '/tags/rust/', '/tags/%C3%A9/']);
  assert.deepEqual(getPostTags(hidden).map(label => tagUrls.get(getTagKey(label))),
    [undefined, '/tags/unix/']);
});

test('poem headers can link only to genres with a public directory', () => {
  const visible = poetryPost('one.md', { genre: '古诗' });
  const sameGenre = poetryPost('two.md', { hidden: true, genre: '古诗' });
  const hidden = poetryPost('hidden.md', { hidden: true, genre: '词' });
  const draft = poetryPost('draft.md', { draft: true, genre: '赋' });
  const { genreUrls } = createContentIndex({ poetry: [hidden, draft, visible, sameGenre] });

  assert.deepEqual([...genreUrls], [['古诗', '/poetry/genres/%E5%8F%A4%E8%AF%97/']]);
});

test('latest series links use publication dates without changing chapter order or exposing hidden posts', () => {
  const series = (title: string, year: number, pin = false) =>
    csPost(title + '/index.md', { title, date: new Date(year, 0), pin });
  const first = csPost('first.md', { series: ['A'], weight: 1, date: new Date(2021, 0) });
  const latest = csPost('latest.md', { series: ['A'], weight: 2, date: new Date(2026, 0) });
  const last = csPost('last.md', { series: ['A'], weight: 3, date: new Date(2022, 0) });
  const hidden = csPost('hidden.md', { series: ['A'], date: new Date(2027, 0), hidden: true });
  const index = createContentIndex({ cs: [
    series('A', 2020), series('B', 2024), series('Pinned', 2019, true), first, last, latest, hidden,
  ] });
  const listing = getSeriesListing(index.series);
  assert.deepEqual(listing.map(group => group.title), ['Pinned', 'A', 'B']);
  assert.deepEqual(index.series.map(group => group.title), ['Pinned', 'B', 'A']);
  assert.deepEqual(listing[1].posts, [first, latest, last]);
  assert.equal(listing[1].latestPost, latest);
  assert.equal(listing[2].latestPost, undefined);
});
