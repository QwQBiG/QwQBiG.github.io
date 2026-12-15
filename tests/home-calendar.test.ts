import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { calendarDate, calendarMonth, shiftDay } from '../src/utils/calendar.ts';

const component = await readFile(new URL('../src/components/widgets/CalendarWidget.astro', import.meta.url), 'utf8');
const script = stripTypeScriptTypes(component.split('<script>')[1].split('</script>')[0].replace(/import .*? from '.*?';/, ''));

function calendarPage(start: Date, narrow = false) {
  let now = start;
  const doc = Object.assign(new EventTarget(), { hidden: false });
  const timers = new Map<number, { callback(): void; delay: number }>();
  let timerId = 0;
  const win = Object.assign(new EventTarget(), {
    matchMedia: () => ({ matches: !narrow }),
    setTimeout(callback: () => void, delay: number) { timers.set(++timerId, { callback, delay }); return timerId; },
    clearTimeout(id: number) { timers.delete(id); },
  });
  const button = () => Object.assign(new EventTarget(), { disabled: false, style: {} });
  const previous = button(), next = button(), title = { textContent: '', href: '', ariaLabel: '' };
  const reserved = new Map<string, string>();
  const grid = { innerHTML: '', dataset: {}, style: {
    setProperty: (key: string, value: string) => reserved.set(key, value),
    removeProperty: (key: string) => reserved.delete(key),
  } };
  let enter: (() => void) | undefined;
  const fields = { '#calendar-month-year': title, '#calendar-days': grid, '#prev-month': previous, '#next-month': next };
  class Element extends EventTarget {
    querySelector(id: keyof typeof fields) { return fields[id]; }
  }
  let widget!: Element & { connectedCallback(): void; disconnectedCallback(): void };
  runInNewContext(script, {
    AbortController, HTMLElement: Element, window: win, document: doc, calendarDate, calendarMonth, shiftDay,
    ...(narrow ? { IntersectionObserver: class {
      constructor(near: (entries: { isIntersecting: boolean }[]) => void) {
        enter = () => near([{ isIntersecting: true }]);
      }
      observe() {} disconnect() { enter = undefined; }
    } } : {}),
    Date: new Proxy(Date, { construct: (date, args) => Reflect.construct(date, args.length ? args : [now]) }),
    customElements: { get() {}, define(_name: string, Type: new () => typeof widget) { widget = new Type(); } },
  });
  widget.connectedCallback();
  return {
    title, grid, timers, previous, next, widget, reserved, approach: () => enter?.(),
    highlight: () => grid.innerHTML.match(/class="calendar-day today">(\d+)</)?.[1],
    hide(hidden: boolean) { doc.hidden = hidden; doc.dispatchEvent(new Event('visibilitychange')); },
    page(name: string) { win.dispatchEvent(new Event(name)); },
    advance(ms: number) { now = new Date(now.getTime() + ms); },
    midnight() {
      assert.equal(timers.size, 1);
      const [id, timer] = [...timers][0];
      timers.delete(id);
      now = new Date(now.getTime() + timer.delay);
      timer.callback();
    },
  };
}

test('arrows always move one month, including from the 31st and through leap February', () => {
  for (const [year, end] of [[2024, 29], [2026, 28]]) {
    const page = calendarPage(new Date(year, 0, 31, 12));
    assert.equal(page.previous.disabled, false);
    page.next.dispatchEvent(new Event('click'));
    assert.equal(page.title.textContent, 'Feb ' + year);
    const days = [...page.grid.innerHTML.matchAll(/class="calendar-day(?: weekend)?">(\d+)</g)].map(m => Number(m[1]));
    assert.deepEqual(days, Array.from({ length: end }, (_, i) => i + 1));
    assert.equal(page.highlight(), undefined);
    page.next.dispatchEvent(new Event('click'));
    page.previous.dispatchEvent(new Event('click'));
    assert.equal(page.title.textContent, 'Feb ' + year);
    page.previous.dispatchEvent(new Event('click'));
    assert.equal(page.highlight(), '31');
    assert.equal(page.previous.disabled, false);
  }
});

test('the month link follows the displayed calendar and day links include both adjacent months', () => {
  const page = calendarPage(new Date(2026, 11, 15));
  assert.equal(page.title.href, '/calendar/');
  assert.equal(page.title.ariaLabel, 'Open calendar for Dec 2026');
  const cells = [...page.grid.innerHTML.matchAll(/<a href="\/calendar\/#([\d-]+)"([^>]+)>(\d+)<\/a>/g)];
  assert.equal(cells.length, 35);
  assert.equal(cells[0][1], '2026-11-30');
  assert.equal(cells.at(-1)![1], '2027-01-03');
  assert.deepEqual(cells.filter(cell => cell[2].includes('aria-current="date"')).map(cell => cell[1]), ['2026-12-15']);
  for (const [, date, attrs, number] of cells) {
    assert.equal(Number(date.slice(-2)), Number(number));
    assert.match(attrs, /tabindex="-1"/);
    assert.match(attrs, /data-astro-prefetch="false"/);
  }
  page.next.dispatchEvent(new Event('click'));
  assert.equal(page.title.href, '/calendar/#2027-01-01');
  assert.equal(page.title.textContent, 'Jan 2027');
  assert.equal(page.highlight(), undefined);
  page.previous.dispatchEvent(new Event('click'));
  assert.equal(page.title.href, '/calendar/');
});

test('browsing an earlier year never highlights the matching month as today', () => {
  const page = calendarPage(new Date(2026, 11, 31, 23, 59, 59));
  for (let i = 0; i < 12; i++) page.previous.dispatchEvent(new Event('click'));
  page.midnight();
  assert.equal(page.title.textContent, 'Dec 2025');
  assert.equal(page.title.href, '/calendar/#2025-12-01');
  assert.equal(page.highlight(), undefined);
});

test('year limits keep all date shortcuts within the full calendar’s supported range', () => {
  const first = calendarPage(new Date('0001-01-02T12:00:00'));
  assert.equal(first.previous.disabled, true);
  first.previous.dispatchEvent(new Event('click'));
  assert.match(first.grid.innerHTML, /href="\/calendar\/#0001-01-01"/);
  const last = calendarPage(new Date('9999-12-09T12:00:00'));
  assert.equal(last.next.disabled, true);
  last.next.dispatchEvent(new Event('click'));
  assert.match(last.grid.innerHTML, /href="\/calendar\/#9999-12-31"/);
  assert.doesNotMatch(last.grid.innerHTML, /10000-|#null/);
});

test('midnight follows the current month and year and renews its one local-midnight timer', () => {
  const page = calendarPage(new Date(2026, 11, 31, 23, 59, 58, 500));
  assert.equal(page.next.disabled, false);
  assert.equal([...page.timers.values()][0].delay, 1500);
  page.midnight();
  assert.equal(page.title.textContent, 'Jan 2027');
  assert.equal(page.highlight(), '1');
  assert.equal(page.previous.disabled, false);
  assert.equal(page.next.disabled, false);
  assert.equal(page.timers.size, 1);
});

test('a background or cached page catches up once and preserves a manually selected month', () => {
  const page = calendarPage(new Date(2024, 0, 31, 23, 59, 59));
  for (let i = 0; i < 3; i++) page.next.dispatchEvent(new Event('click'));
  assert.equal(page.title.textContent, 'Apr 2024');
  page.hide(true);
  page.page('pagehide');
  page.advance(2000);
  page.hide(false);
  assert.equal(page.timers.size, 0);
  page.page('pageshow');
  assert.equal(page.timers.size, 1);
  assert.equal(page.title.textContent, 'Apr 2024');
  assert.equal(page.highlight(), undefined);
  page.previous.dispatchEvent(new Event('click'));
  page.previous.dispatchEvent(new Event('click'));
  assert.equal(page.title.textContent, 'Feb 2024');
  assert.equal(page.highlight(), '1');
  page.widget.disconnectedCallback();
  page.page('pageshow');
  assert.equal(page.timers.size, 0);
});


test('an offscreen mobile month reserves its own height and wakes to the current local day', () => {
  for (const [month, weeks] of [[1, 4], [2, 5], [4, 6]]) {
    const page = calendarPage(new Date(2021, month, 1, 23, 59, 59), true);
    assert.equal(page.grid.innerHTML, '');
    assert.equal(page.reserved.get('--calendar-weeks'), String(weeks));
    assert.equal(page.timers.size, 0);
    page.advance(2000);
    page.approach();
    assert.equal(page.highlight(), '2');
    assert.equal(page.reserved.size, 0);
    assert.equal(page.timers.size, 1);
  }
  const keyboard = calendarPage(new Date(2026, 10, 19), true);
  keyboard.widget.dispatchEvent(new Event('focusin'));
  assert.equal(keyboard.highlight(), '19');
});
