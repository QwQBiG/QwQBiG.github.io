import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';
import { formatDate, formatDisplayDate } from '../src/utils/date.ts';
import { getPostTags, getSearchPreview } from '../src/utils/content.ts';

const script = stripTypeScriptTypes(await readFile(new URL('../src/scripts/post-search.ts', import.meta.url), 'utf8'))
  .replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const posts = [{ title: 'C++ <示例>', description: '示例 & E', slug: 'posts/cpp', collection: 'cs', date: '2026-01-01', tags: ['基础', 'tag'] }];

function setup(history = { state: {}, replaceState(value: object) { this.state = value; } }, restoreY = 0, restoreResult?: string) {
  const body = {};
  const document = Object.assign(new EventTarget(), { body, activeElement: body });
  const scrolls: number[] = [];
  const window = Object.assign(new EventTarget(), { scrollTo({ top }: { top: number }) { scrolls.push(top); } });
  const input = Object.assign(new EventTarget(), { value: restoreY ? 'c++' : '', ownerDocument: document, isConnected: true });
  const retry = new EventTarget();
  let html = '', renders = 0;
  const focusCalls: unknown[] = [];
  const results = new class extends EventTarget {
    get innerHTML() { return html; }
    set innerHTML(value: string) { html = value; renders++; }
    get renders() { return renders; }
    querySelector(selector: string) {
      if (selector === 'button') return retry;
      const href = selector.match(/^a\[href="(.+)"\]$/)?.[1];
      return href && html.includes(`href="${href}"`) ? { focus: ({ preventScroll }: FocusOptions) => focusCalls.push(preventScroll) } : null;
    }
  }();
  const frames: Array<() => void> = [];
  const requests: Array<(value: Response) => void> = [];
  runInNewContext(script + '\ninitializePostSearch(input, results, restoreY, false, restoreResult)', {
    input, results, AbortController, document, window, restoreY, restoreResult, history, formatDisplayDate, CSS: { escape: (s: string) => s },
    requestAnimationFrame: (callback: () => void) => frames.push(callback),
    fetch: () => new Promise(resolve => requests.push(resolve)),
  });
  function paint() {
    assert.equal(frames.length, 1);
    frames.shift()!();
  }
  function type(value: string) {
    input.value = value;
    input.dispatchEvent(new Event('input'));
  }
  async function respond(response: Response) {
    requests.shift()!(response);
    await new Promise(resolve => setImmediate(resolve));
  }
  return { input, retry, results, frames, requests, type, paint, respond, window, scrolls, focusCalls };
}

test('the search endpoint indexes only public memberships and separates equal slugs across collections', async () => {
  const route = stripTypeScriptTypes(await readFile(new URL('../src/pages/posts.json.ts', import.meta.url), 'utf8'))
    .replace(/^import .*;$/gm, '').replace(/^export /gm, '');
  const member = {
    slug: 'shared', collection: 'cs',
    data: { title: 'Notes', date: new Date('2026-01-01'), tags: [], series: ['Course', 'Practice', 'Hidden'] },
  };
  const response: Response = await runInNewContext(route + '\nGET()', {
    formatDate, getPostTags, getSearchPreview, Response,
    loadContent: async () => ({
      posts: [member, { ...member, collection: 'poetry' }, { ...member, slug: 'unlisted' }],
      series: [{ title: 'Course', posts: [member] }, { title: 'Practice', posts: [member] }],
    }),
  });
  const index = await response.json();
  assert.deepEqual(index[0].series, ['Course', 'Practice']);
  assert.ok(!('series' in index[1]) && !('series' in index[2]));
  assert.doesNotMatch(JSON.stringify(index), /Hidden/);
});

test('a series can match alone or alongside a title, with only matching names shown and escaped', async () => {
  const page = setup();
  await page.respond(Response.json([
    { ...posts[0], title: '范围循环', series: ['C++的世界 <A&B>', 'Practice'] },
    { ...posts[0], title: '诗', collection: 'poetry', slug: 'verse', tags: [] },
  ]));
  page.type('Ｃ＋＋的世界');
  page.paint();
  assert.match(page.results.innerHTML, /search-result-kind">Post<\/span>/);
  assert.match(page.results.innerHTML, /search-result-series"><mark[^>]*>C\+\+的世界<\/mark> &lt;A&amp;B&gt;/);
  assert.doesNotMatch(page.results.innerHTML, /Practice|verse/);
  page.type('practice 循环');
  page.paint();
  assert.match(page.results.innerHTML, /<mark[^>]*>Practice<\/mark>/);
  assert.match(page.results.innerHTML, /范围<mark[^>]*>循环<\/mark>/);
  assert.doesNotMatch(page.results.innerHTML, /C\+\+的世界/);
  page.type('示例');
  page.paint();
  assert.match(page.results.innerHTML, /search-result-kind">Poem<\/span>/);
  assert.doesNotMatch(page.results.innerHTML, /search-result-series/);
});

test('the next paint shows the latest query, including while the article index is loading', async () => {
  const page = setup();
  page.type('no match');
  page.type('c++');
  page.paint();
  assert.match(page.results.innerHTML, /Loading posts/);
  await page.respond(Response.json(posts));
  page.paint();
  assert.match(page.results.innerHTML, /href="\/cs\/posts\/cpp\/"/);
  assert.match(page.results.innerHTML, />C\+\+<\/mark> &lt;示例&gt;/);
  assert.match(page.results.innerHTML, /示例 &amp; E/);
  assert.match(page.results.innerHTML, /Jan 1, 2026/);
  page.type('tag');
  page.paint();
  assert.match(page.results.innerHTML, /search-result-item/);
  page.type('missing');
  page.paint();
  assert.match(page.results.innerHTML, /No matching posts/);
  page.type(' ');
  page.paint();
  assert.match(page.results.innerHTML, /Type to search/);
});

test('both widths of a code query find the same cards and highlight the original spelling', async () => {
  const page = setup();
  await page.respond(Response.json([
    { ...posts[0], title: '《ＡＢＣ》 & <C++11>', tags: ['ｃ＋＋１１'] },
    { ...posts[0], title: 'Ｃ＋＋１１', slug: 'exact', description: '原文：Ｃ＋＋１１' },
    { ...posts[0], title: 'C', slug: 'other', tags: ['C#'] },
  ]));
  page.paint();
  page.type('Ｃ＋＋１１');
  page.paint();
  const html = page.results.innerHTML;
  assert.equal(page.input.value, 'Ｃ＋＋１１');
  assert.match(html, /href="\/cs\/exact\/"[\s\S]*?href="\/cs\/posts\/cpp\/"/);
  assert.match(html, /原文：<mark[^>]*>Ｃ＋＋１１<\/mark>/);
  assert.match(html, /《ＡＢＣ》 &amp; &lt;<mark[^>]*>C\+\+11<\/mark>&gt;/);
  assert.match(html, /<mark[^>]*>ｃ＋＋１１<\/mark>/);
  assert.doesNotMatch(html, /href="\/cs\/other\//);
  page.type('C++11');
  page.paint();
  assert.equal(page.results.innerHTML, html);
});

test('a frame queued before IME composition and an index arrival never paint partial input', async () => {
  const page = setup();
  page.type('c');
  page.input.dispatchEvent(new Event('compositionstart'));
  page.type('s');
  await page.respond(Response.json(posts));
  page.paint();
  assert.equal(page.results.innerHTML, '');
  page.type('示');
  assert.equal(page.frames.length, 0);
  page.input.dispatchEvent(new Event('compositionend'));
  page.type('示例');
  page.paint();
  assert.match(page.results.innerHTML, />示例<\/mark>/);
});

test('pasted queries keep their input text and show matching tags even beyond the preview limit', async () => {
  const history = { state: {} as { postSearchQuery?: string }, replaceState(value: object) { this.state = value; } };
  const page = setup(history);
  const tags = ['First', 'Second', 'Third', 'My <C++> & tools', 'C++ Primer'];
  await page.respond(Response.json([{ ...posts[0], title: 'Notes', description: '', tags }]));
  page.paint();
  const query = '　c++ ';
  page.type(query);
  page.paint();
  assert.equal(page.input.value, query);
  assert.equal(history.state.postSearchQuery, query);
  assert.match(page.results.innerHTML, /My &lt;<mark[^>]*>C\+\+<\/mark>&gt; &amp; tools, <mark[^>]*>C\+\+<\/mark> Primer, First/);
  assert.doesNotMatch(page.results.innerHTML, /Second|Third/);
});

test('all keywords must match the same post across its fields, with complete phrases first', async () => {
  const page = setup();
  await page.respond(Response.json([
    { ...posts[0], title: 'Sliding windows', slug: 'split', tags: ['A', 'B', 'C', 'C++'], description: 'Fast search' },
    { ...posts[0], title: 'Fast C++', slug: 'phrase' },
    { ...posts[0], title: 'Fast sorting', slug: 'incomplete', tags: [] },
  ]));
  page.paint();
  page.type('fast　 c++');
  page.paint();
  const html = page.results.innerHTML;
  assert.deepEqual([...html.matchAll(/href="\/cs\/(\w+)\/"/g)].map(match => match[1]), ['phrase', 'split']);
  assert.match(html, />Fast C\+\+<\/mark>/);
  assert.match(html, />Fast<\/mark> search/);
  assert.match(html, />C\+\+<\/mark>, A, B/);
  page.type('　WINDOWS　c++   search ');
  page.paint();
  assert.match(page.results.innerHTML, /href="\/cs\/split\/"/);
  assert.doesNotMatch(page.results.innerHTML, /href="\/cs\/phrase\/"/);
});

test('full titles come before descriptions, tags and partial titles, preserving ties in index order', async () => {
  const page = setup();
  await page.respond(Response.json([
    { ...posts[0], slug: 'tag', title: 'Notes', tags: ['C++ Primer'] },
    { ...posts[0], slug: 'split', title: 'Primer notes', tags: ['C++'] },
    { ...posts[0], slug: 'intro', title: 'Books', description: 'C++ Primer' },
    { ...posts[0], slug: 'longer', title: 'C++ Primer notes' },
    { ...posts[0], slug: 'newer', title: 'C++ Primer' },
    { ...posts[0], slug: 'older', title: 'C++　 Primer' },
  ]));
  page.type('  c++   PRIMER ');
  page.paint();
  const slugs = [...page.results.innerHTML.matchAll(/href="\/cs\/(\w+)\/"/g)].map(match => match[1]);
  assert.deepEqual(slugs, ['newer', 'older', 'tag', 'intro', 'longer', 'split']);
});

test('a poem with a distinct introduction displays whichever text matched the search', async () => {
  const page = setup();
  const description = 'Written in spring.';
  const excerpt = 'The river runs, the moon is still.';
  page.type('  THE RIVER RUNS,\nTHE MOON IS STILL. ');
  page.paint();
  assert.match(page.results.innerHTML, /Loading posts/);
  await page.respond(Response.json([{ ...posts[0], collection: 'poetry', description, excerpt }]));
  page.paint();
  assert.match(page.results.innerHTML, />The river runs, the moon is still\.<\/mark>/);
  page.type('spring');
  page.paint();
  assert.match(page.results.innerHTML, /Written in <mark[^>]*>spring<\/mark>/);
  page.type('c++');
  page.paint();
  assert.match(page.results.innerHTML, /Written in spring\./);
  assert.doesNotMatch(page.results.innerHTML, /The river runs/);
});

test('a failed HTTP response offers a retry which uses the current input', async () => {
  const page = setup();
  page.type('old');
  await page.respond(new Response(null, { status: 503 }));
  page.paint();
  assert.match(page.results.innerHTML, /Try again/);
  page.retry.dispatchEvent(new Event('click'));
  assert.equal(page.requests.length, 1);
  page.type('示例');
  page.paint();
  assert.match(page.results.innerHTML, /Loading posts/);
  await page.respond(Response.json(posts));
  page.paint();
  assert.match(page.results.innerHTML, /search-result-item/);
});

test('search visits share a pending index and restore results before history traversal scrolls', async () => {
  function searchPage() {
    const input = Object.assign(new EventTarget(), { value: '' });
    const results = Object.assign(new EventTarget(), { innerHTML: '' });
    const preload = { removed: false, remove() { this.removed = true; } };
    const querySelector = (selector: string) => {
      if (selector === '#search-input') return input;
      if (selector === '#search-results') return results;
      return preload;
    };
    return { input, results, preload, querySelector };
  }

  const first = searchPage();
  const document = Object.assign(new EventTarget(), { querySelector: first.querySelector });
  type Entry = { index: number; scrollY: number; postSearchQuery?: string };
  const history = {
    state: { index: 3, scrollY: 0 } as Entry,
    replaceState(value: Entry) { this.state = value; },
  };
  let resolveIndex!: (response: Response) => void;
  let requests = 0;
  const frames = new Map<number, () => void>();
  let nextFrame = 1;
  runInNewContext(script + '\nstartPostSearch()', {
    document, history, AbortController, formatDisplayDate, window: new EventTarget(),
    fetch() { requests++; return new Promise(resolve => { resolveIndex = resolve; }); },
    requestAnimationFrame(callback: () => void) {
      const id = nextFrame++;
      frames.set(id, callback);
      return id;
    },
    cancelAnimationFrame(id: number) { frames.delete(id); },
  });

  function swap(to: { querySelector: (selector: string) => unknown }, navigationType: 'traverse' | 'push') {
    document.dispatchEvent(Object.assign(new Event('astro:before-swap'), { newDocument: to, navigationType }));
    document.querySelector = to.querySelector as typeof document.querySelector;
    document.dispatchEvent(new Event('astro:page-load'));
  }
  function type(target: typeof first.input, value: string) {
    target.value = value;
    target.dispatchEvent(new Event('input'));
  }

  type(first.input, 'c++');
  assert.deepEqual({ ...history.state }, { index: 3, scrollY: 0, postSearchQuery: 'c++' });
  const entry = { ...history.state, scrollY: 600 };
  const article = { querySelector: () => null };
  swap(article, 'push');
  assert.equal(frames.size, 0);
  type(first.input, 'detached');
  assert.equal(history.state.postSearchQuery, 'c++');

  history.state = entry;
  const pending = searchPage();
  swap(pending, 'traverse');
  assert.equal(pending.input.value, 'c++');
  assert.equal(pending.preload.removed, true);
  assert.equal(requests, 1);
  swap(article, 'push');
  resolveIndex(Response.json(posts));
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(frames.size, 0, 'an old response does not redraw either outgoing page');
  assert.equal(first.results.innerHTML, '');
  assert.equal(pending.results.innerHTML, '');

  const restored = searchPage();
  swap(restored, 'traverse');
  assert.equal(restored.input.value, 'c++');
  assert.match(restored.results.innerHTML, /posts\/cpp/);
  assert.equal(frames.size, 0, 'result layout is ready for the router to restore scrolling');
  assert.equal(requests, 1);
  assert.equal(history.state.scrollY, 600);

  swap(article, 'push');
  const fresh = searchPage();
  swap(fresh, 'push');
  assert.equal(fresh.input.value, '');
  assert.doesNotMatch(fresh.results.innerHTML, /result-item/);
  assert.equal(requests, 1);
});

test('edits made before search starts take precedence over a saved query, including clearing and composing', async () => {
  const page = await readFile(new URL('../src/pages/search.astro', import.meta.url), 'utf8');
  const capture = page.match(/<script is:inline>([\s\S]+?)<\/script>/)![1];
  for (const [value, draft] of [['c++', 'edited'], ['', 'edited'], ['shi', 'composing'], ['c++', undefined]] as const) {
    const input = Object.assign(new EventTarget(), {
      value: value as string, isConnected: true, earlySearch: undefined as { controller: AbortController } | null | undefined,
    });
    runInNewContext(capture, { document: { currentScript: { previousElementSibling: input } }, history: { state: {} }, AbortController });
    const early = input.earlySearch!;
    if (draft === 'composing') input.dispatchEvent(new Event('compositionstart'));
    if (draft) input.dispatchEvent(Object.assign(new Event('input'), { isComposing: draft === 'composing' }));
    const results = Object.assign(new EventTarget(), { innerHTML: '' });
    const document = Object.assign(new EventTarget(), {
      querySelector(selector: string) { return selector === '#search-input' ? input : selector === '#search-results' ? results : null; },
    });
    Object.assign(input, { ownerDocument: document });
    const saved = { index: 4, postSearchQuery: 'old', scrollY: 800 };
    const history = { state: saved, replaceState(value: typeof saved) { this.state = value; } };
    const frames: Array<() => void> = [];
    const scrolls: number[] = [];
    runInNewContext(script + '\nstartPostSearch()', {
      input, document, history, AbortController, formatDisplayDate, fetch: async () => Response.json(posts),
      window: Object.assign(new EventTarget(), { scrollTo({ top }: { top: number }) { scrolls.push(top); } }),
      requestAnimationFrame: (callback: () => void) => frames.push(callback),
    });
    await new Promise(resolve => setImmediate(resolve));
    frames.splice(0).forEach(paint => paint());
    assert.equal(input.value, value);
    if (draft === 'composing') {
      assert.equal(history.state.postSearchQuery, 'old');
      assert.equal(results.innerHTML, '');
      input.value = '示例';
      input.dispatchEvent(new Event('compositionend'));
      frames.splice(0).forEach(paint => paint());
    }
    assert.equal(history.state.postSearchQuery, input.value);
    assert.match(results.innerHTML, input.value ? /search-result-item/ : /Type to search/);
    assert.deepEqual(scrolls, []);
    assert.equal(input.earlySearch, null);
    assert.equal(early.controller.signal.aborted, true);
  }
});

test('typing still renders results when history writes are rate-limited', async () => {
  const page = setup({ state: {}, replaceState() { throw new Error('History unavailable'); } });
  await page.respond(Response.json(posts));
  page.paint();
  page.type('c++');
  page.paint();
  assert.match(page.results.innerHTML, /posts\/cpp/);
});

test('a cold history entry restores the saved offset after loading unless the reader has moved on', async () => {
  for (const interacted of [false, true]) {
    const page = setup(undefined, 500);
    page.paint();
    assert.match(page.results.innerHTML, /Loading posts/);
    if (interacted) page.window.dispatchEvent(new Event('wheel'));
    await page.respond(Response.json(posts));
    page.paint();
    assert.match(page.results.innerHTML, /posts\/cpp/);
    assert.deepEqual(page.scrolls, interacted ? [] : [500]);
  }
});

test('equivalent query edits keep the rendered cards and record the original input', async () => {
  const history = { state: {} as { postSearchQuery?: string }, replaceState(value: object) { this.state = value; } };
  const page = setup(history);
  await page.respond(Response.json(posts));
  page.type('C++ tag');
  page.paint();
  const renders = page.results.renders;
  page.type('　c++　 TAG ');
  page.paint();
  assert.equal(page.results.renders, renders);
  assert.equal(history.state.postSearchQuery, '　c++　 TAG ');
  page.type('');
  page.paint();
  page.type('C++ tag');
  page.paint();
  assert.equal(page.results.renders, renders + 2);
});

test('a delayed return focuses the surviving result once unless the reader takes over', async () => {
  for (const action of ['restore', 'missing', 'pointerdown', 'wheel', 'keydown', 'edit']) {
    const href = action === 'missing' ? '/cs/removed/' : '/cs/posts/cpp/';
    const page = setup(undefined, 360, href);
    page.paint();
    if (action === 'edit') page.type('tag');
    else if (['pointerdown', 'wheel', 'keydown'].includes(action)) page.window.dispatchEvent(new Event(action));
    await page.respond(Response.json(posts));
    page.paint();
    assert.deepEqual(page.focusCalls, action === 'restore' ? [true] : [], action);
    page.type('tag');
    page.paint();
    assert.ok(page.focusCalls.length <= 1, 'later edits never reclaim focus');
  }
});

test('an empty search offers each public series once and escapes its title', async () => {
  const page = setup();
  await page.respond(Response.json([
    { ...posts[0], series: ['A & <B>'] },
    { ...posts[0], slug: 'other', series: ['A & <B>', 'Second'] },
  ]));
  page.paint();
  assert.equal(page.results.innerHTML.match(/data-series-query/g)?.length, 2);
  assert.match(page.results.innerHTML, />A &amp; &lt;B&gt;<\/button>/);
  assert.match(page.results.innerHTML, />Second<\/button>/);
});
