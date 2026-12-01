import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const source = (await readFile(new URL('../src/scripts/prism/prism-code-interactions.js', import.meta.url), 'utf8'))
  .replace(/^import .*;$/gm, '')
  .replace(/import\(\/\* @vite-ignore \*\/ url.href\)/, 'loadMatcher()');

function openFind() {
  const queries: string[] = [];
  const moves: number[] = [];
  const opener = { isConnected: true, focus() { document.activeElement = opener; } };
  const input = Object.assign(new EventTarget(), {
    value: '', setAttribute() {}, focus() { document.activeElement = input; },
  });
  const overlay = {
    style: { display: '' },
    querySelector(selector: string) { return selector === '.code-search-input' ? input : new EventTarget(); },
    addEventListener() {}, remove() {},
  };
  const document = Object.assign(new EventTarget(), {
    baseURI: 'https://example.test/', activeElement: opener as object,
    createElement: () => overlay, body: { appendChild() {}, dataset: { pageCode: 'true' } },
  });
  const window = {} as { openCodeSearch: (scope?: object, opener?: object) => void };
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
  return { document, input, opener, overlay, moves, queries, key, type, load };
}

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
