import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { formatTime, initialTimer, pauseTimer, restoreTimer, selectMode, setCustomSeconds, startTimer, tickTimer, timeMs, timerStorageKey } from '../src/utils/focus-timer.ts';

const component = await readFile(new URL('../src/components/widgets/ClockWidget.astro', import.meta.url), 'utf8');
const script = stripTypeScriptTypes(component.split('<script>')[1].split('</script>')[0].replace(/import .*? from '.*?';/, ''));
const start = new Date(2026, 10, 18, 23, 59, 58, 600).getTime();

function clockPage(observe = true, saved: string | null = null) {
  let now = new Date(start);
  let reads = 0;
  const localStorage = {
    getItem(key: string) {
      assert.equal(key, timerStorageKey);
      reads++;
      if (saved === 'blocked') throw new Error('Storage blocked');
      return saved;
    },
  };
  const timers = new Map<number, { callback(): void; delay: number }>();
  let seq = 0;
  let intersection: ((entries: { isIntersecting: boolean }[]) => void) | undefined;
  let disconnected = false;
  class Observer {
    constructor(callback: NonNullable<typeof intersection>) { intersection = callback; }
    observe() {}
    disconnect() { disconnected = true; }
  }
  const win = Object.assign(new EventTarget(), {
    setTimeout(callback: () => void, delay: number) {
      timers.set(++seq, { callback, delay });
      return seq;
    },
    clearTimeout(id: number) { timers.delete(id); },
  }, observe ? { IntersectionObserver: Observer } : {});
  const doc = Object.assign(new EventTarget(), { hidden: false });
  class TextField {
    dataset: { session?: string } = {};
    value = '';
    writes = 0;
    get textContent() { return this.value; }
    set textContent(value: string) { this.writes++; this.value = value; }
  }
  const fields = { '#clock-time': new TextField(), '#clock-seconds': new TextField(), '#clock-date': new TextField() };
  const attrs = new Map([['href', '/timer/']]);
  const link = {
    getAttribute: (name: string) => attrs.get(name),
    setAttribute: (name: string, value: string) => attrs.set(name, value),
  };
  class Element {
    closest() { return link; }
    ticking = false;
    querySelector(id: keyof typeof fields) { return fields[id]; }
    toggleAttribute(_key: string, value: boolean) { this.ticking = value; }
  }
  let clock!: Element & { connectedCallback(): void; disconnectedCallback(): void };
  runInNewContext(script, {
    AbortController, HTMLElement: Element, IntersectionObserver: Observer, window: win, document: doc,
    formatTime, restoreTimer, tickTimer, timeMs, timerStorageKey, localStorage,
    Date: class extends Date { constructor() { super(now.getTime()); } static now() { return now.getTime(); } },
    customElements: { get() {}, define(_name: string, Ctor: new () => typeof clock) { clock = new Ctor(); } },
  });
  clock.connectedCallback();
  return {
    fields, clock, timers, href: () => attrs.get('href'), disconnected: () => disconnected,
    reads: () => reads,
    store(value: string | null, notify = true) {
      saved = value;
      if (notify) win.dispatchEvent(Object.assign(new Event('storage'), { key: value === null ? null : timerStorageKey }));
    },
    visible(value: boolean) { intersection?.([{ isIntersecting: value }]); },
    hidden(value: boolean) { doc.hidden = value; doc.dispatchEvent(new Event('visibilitychange')); },
    page(name: string) { win.dispatchEvent(new Event(name)); },
    advance(ms: number) { now = new Date(now.getTime() + ms); },
    fire() {
      assert.equal(timers.size, 1);
      const [key, timer] = [...timers][0];
      timers.delete(key);
      now = new Date(now.getTime() + timer.delay);
      timer.callback();
    },
  };
}

test('a visible clock updates just the fields that changed, at the next second boundary', () => {
  const page = clockPage();
  const { fields, timers } = page;
  assert.equal(fields['#clock-time'].value, '23:59');
  assert.equal(fields['#clock-date'].value, 'Wed, Nov 18');
  assert.equal(timers.size, 0);
  page.visible(true);
  assert.equal([...timers.values()][0].delay, 400);
  page.fire();
  assert.equal(fields['#clock-seconds'].value, ':59');
  assert.deepEqual(Object.values(fields).map(field => field.writes), [1, 2, 1]);
  page.fire();
  assert.equal(fields['#clock-seconds'].value, ':00');
  assert.equal(fields['#clock-time'].value, '00:00');
  assert.equal(fields['#clock-date'].value, 'Thu, Nov 19');
  assert.equal([...timers.values()][0].delay, 1000);
});

test('offscreen, background and suspended clocks stop and catch up when visible again', () => {
  const page = clockPage();
  page.visible(true);
  page.visible(false);
  assert.equal(page.timers.size, 0);
  assert.equal(page.clock.ticking, false);
  page.advance(5000);
  page.hidden(true);
  page.visible(true);
  assert.equal(page.timers.size, 0);
  page.hidden(false);
  assert.equal(page.fields['#clock-seconds'].value, ':03');
  assert.equal(page.clock.ticking, true);
  page.page('pagehide');
  page.hidden(false);
  assert.equal(page.timers.size, 0);
  page.advance(15000);
  page.page('pageshow');
  assert.equal(page.fields['#clock-seconds'].value, ':18');
  assert.equal(page.timers.size, 1);
  page.clock.disconnectedCallback();
  assert.ok(page.disconnected());
  page.page('pageshow');
  page.hidden(false);
  assert.equal(page.timers.size, 0);
});

test('browsers without intersection observation still tick in the foreground', () => {
  const page = clockPage(false);
  assert.equal(page.timers.size, 1);
  page.hidden(true);
  assert.equal(page.timers.size, 0);
  page.hidden(false);
  assert.equal(page.timers.size, 1);
});

test('active sessions share the clock tick, then yield to the current date at expiry', () => {
  const custom = setCustomSeconds(initialTimer(), 3);
  const page = clockPage(true, JSON.stringify(startTimer(custom, start)));
  const date = page.fields['#clock-date'];
  assert.equal(date.value, 'Countdown · 00:03');
  assert.equal(page.href(), '/timer/#countdown');
  assert.equal(date.dataset.session, 'running');
  page.visible(true);
  page.fire();
  page.fire();
  assert.equal(date.value, 'Countdown · 00:02');
  assert.equal(page.fields['#clock-time'].value, '00:00');
  page.fire();
  page.fire();
  assert.equal(date.value, 'Thu, Nov 19');
  assert.equal(page.href(), '/timer/');
  assert.equal(date.dataset.session, undefined);
  assert.equal(page.reads(), 1);
  assert.equal(page.timers.size, 1);
});

test('the clock follows the selected running timer, then another running timer when the countdown ends', () => {
  const countdown = startTimer(setCustomSeconds(initialTimer(), 1), start);
  const both = startTimer(selectMode(countdown, 'stopwatch'), start);
  const page = clockPage(false, JSON.stringify(both));
  const date = page.fields['#clock-date'];
  assert.equal(date.value, 'Stopwatch · 00:00');
  assert.equal(page.href(), '/timer/#stopwatch');
  page.store(JSON.stringify(selectMode(both, 'countdown')));
  assert.equal(date.value, 'Countdown · 00:01');
  assert.equal(page.href(), '/timer/#countdown');
  page.fire();
  page.fire();
  assert.equal(date.value, 'Stopwatch · 00:01');
  assert.equal(page.href(), '/timer/#stopwatch');
  assert.equal(page.reads(), 2);
  assert.equal(page.timers.size, 1);
});

test('an idle or paused selection keeps a running precision timer visible at whole-second resolution', () => {
  const precision = startTimer(selectMode(initialTimer(), 'precision'), start - 3_599_900);
  const idle = selectMode(precision, 'countdown');
  const page = clockPage(false, JSON.stringify(idle));
  const date = page.fields['#clock-date'];
  assert.equal(date.value, 'Precision · 59:59');
  assert.equal(page.href(), '/timer/#precision');
  assert.equal([...page.timers.values()][0].delay, 400);
  page.fire();
  const paused = pauseTimer(startTimer(idle, start), start + 400);
  page.store(JSON.stringify(paused));
  assert.equal(date.value, 'Precision · 01:00:00');
  assert.equal(page.href(), '/timer/#precision');
  assert.equal(date.dataset.session, 'running');
  assert.equal(page.timers.size, 1);
});

test('timer edits in another tab and in a cached page update the caption without waking hidden clocks', () => {
  const page = clockPage(false);
  const date = page.fields['#clock-date'];
  const countdown = startTimer(initialTimer(), start);
  page.store(JSON.stringify(countdown));
  assert.equal(date.value, 'Countdown · 25:00');
  page.hidden(true);
  page.store(JSON.stringify(pauseTimer(countdown, start + 2000)));
  assert.equal(date.value, 'Countdown · 25:00');
  assert.equal(page.timers.size, 0);
  page.advance(8000);
  page.hidden(false);
  page.fire();
  assert.equal(date.value, 'Paused · 24:58');
  assert.equal(page.href(), '/timer/#countdown');
  assert.equal(date.dataset.session, 'paused');
  page.page('pagehide');
  page.store(JSON.stringify(startTimer(selectMode(initialTimer(), 'stopwatch'), start)), false);
  page.page('pageshow');
  assert.equal(date.value, 'Stopwatch · 00:08');
  assert.equal(page.href(), '/timer/#stopwatch');
  page.store(null);
  assert.equal(date.value, 'Thu, Nov 19');
  assert.equal(page.href(), '/timer/');
  page.clock.disconnectedCallback();
  page.store(JSON.stringify(countdown));
  assert.equal(date.value, 'Thu, Nov 19');
});

test('a blocked or invalid timer store leaves the local clock usable', () => {
  for (const contents of ['blocked', 'broken', JSON.stringify(initialTimer())]) {
    const page = clockPage(false, contents);
    page.fire();
    assert.equal(page.fields['#clock-date'].value, 'Wed, Nov 18');
    assert.equal(page.href(), '/timer/');
    assert.equal(page.fields['#clock-seconds'].value, ':59');
  }
});
