import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const source = (await readFile(new URL('../src/scripts/prism/prism-code-interactions.js', import.meta.url), 'utf8'))
  .replace(/^import .*;$/gm, '')
  .replace(/import\(\/\* @vite-ignore \*\/ url.href\)/, 'loadMatcher()');

function openFind(viewport?: EventTarget & { height: number; scale: number; offsetTop: number }) {
  const queries: string[] = [];
  const moves: number[] = [];
  const corrections: number[] = [];
  const match = { getBoundingClientRect: () => ({ top: 470, bottom: 490 }) };
  const opener = { isConnected: true, focus() { document.activeElement = opener; } };
  const input = Object.assign(new EventTarget(), {
    value: '', setAttribute() {}, focus() { document.activeElement = input; },
  });
  const closeButton = new EventTarget();
  const overlay = {
    style: { display: '', setProperty() {} },
    getBoundingClientRect: () => ({ bottom: 100 }),
    contains(element: object) { return element === input || element === closeButton; },
    querySelector(selector: string) {
      if (selector === '.code-search-input') return input;
      if (selector === '.code-search-close') return closeButton;
      return new EventTarget();
    },
    addEventListener() {}, remove() {},
  };
  const document = Object.assign(new EventTarget(), {
    baseURI: 'https://example.test/', activeElement: opener as object,
    querySelector: () => match,
    createElement: () => overlay, body: { appendChild() {}, dataset: { pageCode: 'true' } },
  });
  const window = {
    visualViewport: viewport,
    innerHeight: 800,
    scrollBy({ top }: { top: number }) { corrections.push(top); },
    openCodeSearch(_scope?: object, _opener?: object) {},
  };
  const matcher = {
    createSearchResults: () => ({
      search(query: string) { queries.push(query); },
      move(step: number) { moves.push(step); },
      clear() {},
    }),
  };
  let ready!: (module: typeof matcher) => void;
  const pending = new Promise(resolve => { ready = resolve; });
  runInNewContext(source, {
    document, window, URL, searchModuleURL: '/matcher.js', loadMatcher: () => pending,
    prepareCodeSearch() {}, whenCodeReady() {},
  });
  window.openCodeSearch({}, opener);
  function key(name: string, options: { shiftKey?: boolean; metaKey?: boolean; isComposing?: boolean; keyCode?: number } = {}) {
    const event = Object.assign(new Event('keydown', { cancelable: true }), { key: name, ...options });
    Object.defineProperty(event, 'target', { value: document.activeElement });
    document.dispatchEvent(event);
    return event;
  }
  function type(value: string, isComposing = false) {
    input.value = value;
    input.dispatchEvent(Object.assign(new Event('input'), { isComposing }));
  }
  async function load() {
    ready(matcher);
    await new Promise(resolve => setImmediate(resolve));
  }
  return { document, input, opener, overlay, closeButton, moves, queries, corrections, key, type, load, open: window.openCodeSearch };
}

test('code search keeps the result above a virtual keyboard only while the field is active', () => {
  const viewport = Object.assign(new EventTarget(), { height: 800, scale: 1, offsetTop: 0 });
  const { corrections, key, opener, open } = openFind(viewport);
  const resize = () => viewport.dispatchEvent(new Event('resize'));
  resize();
  viewport.height = 560;
  resize();
  assert.deepEqual(corrections, [], 'a visible match stays put');
  viewport.height = 300;
  resize();
  assert.deepEqual(corrections, [280], 'center between the bar and the keyboard');
  opener.focus();
  resize();
  open();
  key('Escape');
  resize();
  assert.deepEqual(corrections, [280], 'no forced jump after leaving the field or closing search');
});

test('closing code search returns to the latest opener without stealing outside focus', () => {
  const { document, input, overlay, closeButton, key, open } = openFind();
  const second = { isConnected: true, focus() { document.activeElement = second; } };
  const copy = { isConnected: true, focus() { document.activeElement = copy; } };

  open({}, second);
  key('F', { metaKey: true, shiftKey: true });
  key('Escape');
  assert.equal(document.activeElement, second, 'changing scope inside search preserves the latest opener');

  open({}, second);
  copy.focus();
  key('Escape');
  assert.equal(overlay.style.display, 'none');
  assert.equal(document.activeElement, copy);

  open({}, second);
  copy.focus();
  key('F', { metaKey: true, shiftKey: true });
  assert.equal(document.activeElement, input);
  closeButton.dispatchEvent(new Event('click'));
  assert.equal(document.activeElement, copy, 'a shortcut from the article sets a new return target');
});

test('Enter and Shift+Enter move in opposite directions, including before the matcher loads', async () => {
  const { key, type, load, moves, queries, document, opener, input, overlay } = openFind();
  type('stack');
  key('Enter', { shiftKey: true });
  await load();
  assert.deepEqual(queries, ['stack']);
  assert.deepEqual(moves, [-1]);
  assert.ok(key('Enter').defaultPrevented);
  assert.ok(key('Enter', { shiftKey: true }).defaultPrevented);
  assert.deepEqual(moves, [-1, 1, -1]);
  key('Escape');
  assert.equal(overlay.style.display, 'none');
  assert.equal(document.activeElement, opener);
  assert.ok(!key('Enter').defaultPrevented);
  assert.ok(key('F', { metaKey: true, shiftKey: true }).defaultPrevented);
  assert.equal(document.activeElement, input);
  assert.deepEqual(queries, ['stack', '']);
});

test('IME editing leaves the last committed search active until a new value is confirmed', async () => {
  const { key, type, input, overlay, load, moves, queries } = openFind();
  type('stack');
  input.dispatchEvent(new Event('compositionstart'));
  type('栈ding', true);
  await load();
  assert.deepEqual(queries, ['stack']);
  assert.ok(!key('Enter').defaultPrevented);
  key('Escape');
  assert.equal(overlay.style.display, 'flex');
  input.value = 'stack';
  input.dispatchEvent(new Event('compositionend'));
  assert.deepEqual(queries, ['stack'], 'cancelling preserves the previous match');
  input.dispatchEvent(new Event('compositionstart'));
  type('栈顶', true);
  input.dispatchEvent(new Event('compositionend'));
  type('栈顶');
  key('Enter', { keyCode: 229 });
  key('Escape', { isComposing: true });
  assert.equal(overlay.style.display, 'flex');
  assert.deepEqual(queries, ['stack', '栈顶'], 'the final input event does not repeat the search');
  assert.deepEqual(moves, []);
  key('Enter');
  assert.deepEqual(moves, [1]);
});
