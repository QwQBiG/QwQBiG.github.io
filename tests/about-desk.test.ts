import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const component = await readFile(new URL('../src/components/about/DeskNotes.astro', import.meta.url), 'utf8');
const script = stripTypeScriptTypes(component.split('<script>')[1].split('</script>')[0]);

function deskPage(reduceMotion = false) {
  const timers = new Set<() => void>();
  const window = Object.assign(new EventTarget(), {
    setInterval(callback: () => void) { timers.add(callback); return callback; },
    clearInterval(callback: () => void) { timers.delete(callback); },
  });
  const button = Object.assign(new EventTarget(), { textContent: '' });
  const output = { textContent: 'LOW' };
  const blink = { dataset: { level: 'low' }, querySelector: (name: string) => name === 'button' ? button : output };
  const links = ['#poetry', '#circuit', '#app'].map(hash => ({ hash, setAttribute() {}, removeAttribute() {} }));
  const desk = { querySelectorAll: () => links, querySelector: () => blink };
  const location = new URL('https://example.org/about/#circuit');
  runInNewContext(script, {
    window, location, URL, document: Object.assign(new EventTarget(), { querySelector: () => desk }),
    matchMedia: () => Object.assign(new EventTarget(), { matches: reduceMotion }),
    IntersectionObserver: class { observe() {} },
  });
  return { window, timers, button, output, location };
}

test('leaving the circuit stops the loop even if Back has already restored its hash', () => {
  const { window, timers, button, location } = deskPage();
  button.dispatchEvent(new Event('click'));
  assert.equal(timers.size, 1);
  // Both events are delivered after the browser has traversed back to #circuit.
  for (const hash of ['#app', '#circuit']) {
    window.dispatchEvent(Object.assign(new Event('hashchange'), { newURL: new URL(hash, location).href }));
  }
  assert.equal(timers.size, 0);
  assert.equal(button.textContent, 'Run loop');
});

test('reduced motion advances the LED once per press without scheduling a loop', () => {
  const { timers, button, output } = deskPage(true);
  assert.equal(button.textContent, 'Step LED');
  for (const level of ['HIGH', 'LOW']) {
    button.dispatchEvent(new Event('click'));
    assert.equal(output.textContent, level);
    assert.equal(timers.size, 0);
  }
});
