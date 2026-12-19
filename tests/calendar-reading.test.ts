import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import * as calendar from '../src/utils/calendar.ts';
import { calendarWorks } from '../src/utils/calendar-works.ts';

const script = stripTypeScriptTypes(await readFile(new URL('../src/scripts/calendar.ts', import.meta.url), 'utf8'))
  .replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const date = '2026-11-08';
const works = ['one', 'two', 'three'].map(title => ({ title, date, kind: 'post', url: '/' + title + '/' }));

class Element extends EventTarget {
  dataset = {};
  children: Element[] = [];
  get childElementCount() { return this.children.length; }
  textContent = '';
  href = '';
  clientWidth = 200;
  scrollLeft = 0;
  destination = 0;
  onscrollend = null;
  setAttribute() {}
  getAttribute() { return this.href; }
  append() {}
  replaceChildren(...nodes: Element[]) { this.children = nodes; }
  querySelectorAll() { return []; }
  scrollTo({ left }: ScrollToOptions) { this.destination = left!; }
  click() { this.dispatchEvent(new Event('click')); }
  snap(left = this.destination) {
    this.scrollLeft = left;
    this.dispatchEvent(new Event('scrollend'));
  }
}

function page(state: object = {}, entries = works, hash = '#' + date) {
  const elements = new Map<string, Element>();
  const find = (name: string) => {
    if (!elements.has(name)) elements.set(name, new Element());
    return elements.get(name)!;
  };
  const card = Object.assign(new Element(), { querySelector: find });
  const location = new URL('https://example.com/calendar/' + hash);
  const history = {
    state, writes: 0,
    replaceState(value: object, _: string, url?: URL) {
      this.state = value;
      this.writes++;
      if (url) location.href = url.href;
    },
  };
  const window = Object.assign(new EventTarget(), { setTimeout() {} });
  const document = Object.assign(new EventTarget(), { createElement: () => new Element() });
  let now = new Date(2026, 10, 8, 23, 59);
  runInNewContext(script + '\nsetupCalendar(card, entries)', {
    ...calendar, calendarWorks, card, entries, URL, location, history, window, document,
    clearTimeout() {}, matchMedia: () => ({ matches: false }),
    Date: new Proxy(Date, { construct: (ctor, args) => Reflect.construct(ctor, args.length ? args : [now]) }),
  });
  return {
    history, location, find, shelf: find('[data-works]'), position: find('[data-position]'),
    midnight() { now = new Date(2026, 10, 9); window.dispatchEvent(new Event('pageshow')); },
  };
}

test('rapid clicks count from the requested work until snapping, and a swipe saves one position', () => {
  const { history, location, find, shelf, position } = page({ other: 42 });
  find('[data-newer]').click();
  find('[data-newer]').click();
  assert.equal(shelf.destination, 400);
  shelf.snap();
  assert.equal(position.textContent, '3 / 3');
  for (let i = 0; i < 20; i++) shelf.dispatchEvent(new Event('scroll'));
  shelf.snap(200);
  assert.equal(position.textContent, '2 / 3');
  assert.equal(history.writes, 3);
  assert.equal(location.hash, '#' + date);
  assert.equal(Reflect.get(history.state, 'other'), 42);
  assert.equal(page(history.state).shelf.scrollLeft, 200);
});

test('return to the opened URL after reordering, but reset after changing dates or removing the work', () => {
  const { history, shelf, find } = page();
  shelf.children[1].click();
  assert.equal(page(history.state, [works[0], works[2], works[1]]).position.textContent, '3 / 3');
  assert.equal(page(history.state, [works[0], works[2]]).position.textContent, '1 / 2');
  assert.equal(page(history.state, works, '#2027-11-08').position.textContent, '1 / 3');
  find('[data-next]').click();
  find('[data-prev]').click();
  assert.equal(shelf.scrollLeft, 0);
});

test('midnight preserves a pinned date but updates a calendar following today', () => {
  for (const hash of ['', '#' + date]) {
    const { shelf, midnight } = page({}, works, hash);
    shelf.snap(200);
    midnight();
    assert.equal(shelf.scrollLeft, hash ? 200 : 0);
  }
});
