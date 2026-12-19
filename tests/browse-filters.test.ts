import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const source = stripTypeScriptTypes(await readFile(new URL('../src/scripts/browse-filters.ts', import.meta.url), 'utf8'));

function directory(kind = 'tag') {
  const document = new EventTarget();
  const history = {
    state: { scrollY: 850, postFilter: 'single', tagQuery: 'rust' },
    replaceState(state: typeof this.state) { this.state = state; },
  };
  runInNewContext(source, { document, history });
  const options = ['all', 'single', 'series'].map(value => ({ value, checked: false }));
  const names = kind === 'poem' ? ['无题', '无题', '前言'] : ['C', 'C++', 'C++11', 'Rust', '古体诗'];
  const excerpts = ['梨园入胜人间戏，\n泣损青衣补布衣。', '眠花藉柳邀醉月，我落人间一风流。', '半瓶子醋，惟馀情长。'];
  const links = names.map((textContent, index) => ({
    firstElementChild: { textContent }, hidden: false, clicked: false, click() { this.clicked = true; },
    querySelector(selector: string) { return { textContent: selector === 'p' ? excerpts[index] : textContent }; },
  }));
  const input = {
    value: '', focus() {},
    oninput: null as null | (() => void),
    onkeydown: null as null | ((event: Partial<KeyboardEvent>) => void),
  };
  const clear = { onclick() {}, click() { this.onclick(); } };
  const empty = { hidden: true };
  const nodes = new Map<string, object>([
    [`#${kind}-query`, input], [`.${kind}-search button`, clear], [`#${kind}-count`, {}], [`#no-${kind}s`, empty],
  ]);
  const newDocument = {
    querySelector: (selector: string) => nodes.get(selector),
    querySelectorAll: (selector: string) => selector === `#${kind}-list a` ? links : options,
  };
  const swap = (navigationType: string) => document.dispatchEvent(
    Object.assign(new Event('astro:before-swap'), { navigationType, newDocument }),
  );
  const search = (value: string) => { input.value = value; input.oninput!(); };
  return { input, history, links, options, swap, search, empty, clear };
}

test('restore filters on back before scroll restoration without carrying them into new visits', () => {
  const { swap, history, links, options, search } = directory();
  swap('push');
  assert.ok(links.every(link => !link.hidden));
  swap('traverse');
  assert.deepEqual(options.map(item => item.checked), [false, true, false]);
  assert.deepEqual(links.filter(link => !link.hidden), [links[3]]);
  search('古体');
  assert.deepEqual({ ...history.state }, { scrollY: 850, tagQuery: '古体', postFilter: 'single' });
  assert.deepEqual(links.filter(link => !link.hidden), [links[4]]);
});

test('tag input respects composition and exact matches among similar labels', () => {
  const { input, links, swap, search, empty, clear } = directory();
  swap('traverse');
  search(' ＃Ｃ＋＋ ');
  input.onkeydown!({ key: 'Enter', isComposing: true });
  assert.ok(!links.some(link => link.clicked));
  input.onkeydown!({ key: 'Enter' });
  assert.deepEqual(links.filter(link => link.clicked), [links[1]]);
  search('unknown');
  assert.equal(empty.hidden, false);
  clear.click();
  assert.equal(empty.hidden, true);
  assert.ok(links.every(link => !link.hidden));
});

test('poetry search keeps duplicate titles distinct and finds phrases across lines', () => {
  const { history, input, links, swap, search, clear } = directory('poem');
  swap('traverse');
  search('无题');
  assert.deepEqual(links.filter(link => !link.hidden), links.slice(0, 2));
  input.onkeydown!({ key: 'Enter' });
  assert.ok(!links.some(link => link.clicked));
  search('人间戏 泣损青衣');
  assert.deepEqual(links.filter(link => !link.hidden), [links[0]]);
  input.onkeydown!({ key: 'Enter', isComposing: true });
  assert.ok(!links[0].clicked);
  input.onkeydown!({ key: 'Enter' });
  assert.ok(links[0].clicked);
  assert.equal(history.state.tagQuery, 'rust');
  assert.deepEqual({ ...history.state }, {
    scrollY: 850, tagQuery: 'rust', postFilter: 'single', poemQuery: '人间戏 泣损青衣',
  });
  clear.click();
  assert.equal(links.filter(link => !link.hidden).length, 3);
});
