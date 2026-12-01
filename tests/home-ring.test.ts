import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const page = await readFile(new URL('../src/pages/index.astro', import.meta.url), 'utf8');
const script = await readFile(new URL('../src/scripts/home-interactions.js', import.meta.url), 'utf8');

function ringInteraction(initiallyReduced = false) {
  const preference = Object.assign(new EventTarget(), { matches: initiallyReduced });
  const window = Object.assign(new EventTarget(), {
    DeviceOrientationEvent: class {},
    matchMedia: (query: string) => query === '(prefers-reduced-motion: reduce)' ? preference : { matches: true },
  });
  const values = new Map<string, string>();
  let reads = 0;
  const ring = Object.assign(new EventTarget(), {
    classList: { add() {}, remove() {} },
    style: { setProperty: (name: string, value: string) => values.set(name, value) },
    getBoundingClientRect() {
      reads++;
      return { left: 0, top: 0, width: 270, height: 270 };
    },
  });
  const frames = new Map<number, (time: number) => void>();
  let frameId = 0;
  let time = 0;
  runInNewContext(script, {
    document: Object.assign(new EventTarget(), {
      getElementById: (id: string) => id === 'interactiveRing' ? ring : null,
      querySelector: () => null,
    }),
    window,
    requestAnimationFrame: (callback: (time: number) => void) => {
      frames.set(++frameId, callback);
      return frameId;
    },
    cancelAnimationFrame: (id: number) => frames.delete(id),
    IntersectionObserver: class { observe() {} },
  });
  function send(type: string, pointerType = 'touch', pointerId = 1, clientX = 270) {
    const event = Object.assign(new Event(type, { cancelable: true }), {
      pointerType, pointerId, isPrimary: pointerId === 1, clientX, clientY: 135,
    });
    assert.equal(ring.dispatchEvent(event), true, 'native gestures must remain available');
  }
  function flush() {
    while (frames.size) {
      const [id, callback] = frames.entries().next().value!;
      frames.delete(id);
      callback(time += 20);
    }
  }
  function pointer(type: string, pointerType = 'touch', pointerId = 1) {
    send(type, pointerType, pointerId);
    flush();
  }
  function reduceMotion(matches: boolean) {
    preference.matches = matches;
    preference.dispatchEvent(new Event('change'));
  }
  function tilt(beta: number, gamma: number) {
    window.dispatchEvent(Object.assign(new Event('deviceorientation'), { beta, gamma }));
  }
  return { pointer, values, send, flush, reads: () => reads, frames, reduceMotion, tilt };
}

test('pointer samples share a frame measurement and cancellation discards the last sample', () => {
  const ring = ringInteraction();
  ring.send('pointerenter');
  for (let x = 0; x <= 270; x++) ring.send('pointermove', 'touch', 1, x);
  assert.equal(ring.reads(), 0);
  ring.flush();
  assert.equal(ring.reads(), 1);
  assert.equal(ring.values.get('--rotateY'), '15.00deg');

  ring.send('pointermove', 'touch', 1, 0);
  ring.send('pointercancel');
  ring.flush();
  assert.equal(ring.reads(), 1);
  assert.equal(ring.values.get('--rotateY'), '0.00deg');
});

test('the ring permits native scrolling and pinching, resets after touch cancellation or lift', () => {
  assert.match(page, /\.floating-ring\s*\{[^}]*touch-action:\s*pan-y pinch-zoom/);
  const { pointer, values } = ringInteraction();
  for (const finish of ['pointercancel', 'pointerup']) {
    pointer('pointerenter');
    pointer('pointermove');
    assert.equal(values.get('--translateZ'), '30px');
    assert.equal(values.get('--rotateY'), '15.00deg');
    pointer('pointerenter', 'touch', 2);
    pointer('pointerup', 'touch', 2);
    assert.equal(values.get('--translateZ'), '30px');
    pointer(finish);
    pointer('pointermove');
    assert.equal(values.get('--translateZ'), '0px');
    assert.equal(values.get('--rotateY'), '0.00deg');
  }
});

test('mouse hover still tilts after a click and releases on leave', () => {
  const { pointer, values } = ringInteraction();
  pointer('pointerenter', 'mouse');
  pointer('pointerup', 'mouse');
  pointer('pointermove', 'mouse');
  assert.equal(values.get('--rotateY'), '15.00deg');
  pointer('pointerleave', 'mouse');
  assert.equal(values.get('--translateZ'), '0px');
});

test('reduced motion keeps the ring still and resumes device tilt only with fresh input', () => {
  const ring = ringInteraction(true);
  ring.send('pointerenter', 'mouse');
  ring.send('pointermove', 'mouse');
  ring.send('pointerleave', 'mouse');
  ring.tilt(35, 50);
  assert.equal(ring.frames.size, 0);
  assert.equal(ring.reads(), 0);
  assert.equal(ring.values.size, 0);

  ring.reduceMotion(false);
  assert.equal(ring.frames.size, 0);
  ring.tilt(-20, 40);
  ring.flush();
  assert.equal(ring.values.get('--rotateX'), '-6.00deg');
  assert.equal(ring.values.get('--rotateY'), '12.00deg');
});

test('enabling reduced motion during a touch resets the tilt and cancels the pending sample', () => {
  const ring = ringInteraction();
  ring.pointer('pointerenter');
  ring.pointer('pointermove');
  ring.send('pointermove', 'touch', 1, 0);
  assert.equal(ring.frames.size, 1);

  ring.reduceMotion(true);
  assert.equal(ring.values.get('--translateZ'), '0px');
  assert.equal(ring.values.get('--rotateY'), '0.00deg');
  ring.send('pointermove');
  ring.tilt(30, 40);
  assert.equal(ring.frames.size, 0);
  assert.equal(ring.reads(), 1);

  ring.reduceMotion(false);
  ring.pointer('pointerenter');
  ring.pointer('pointermove');
  assert.equal(ring.values.get('--translateZ'), '30px');
  assert.equal(ring.values.get('--rotateY'), '15.00deg');
});

test('a mouse already over the ring can resume tilting without leaving and re-entering', () => {
  const ring = ringInteraction();
  ring.pointer('pointerenter', 'mouse');
  ring.pointer('pointermove', 'mouse');
  ring.reduceMotion(true);
  ring.send('pointermove', 'mouse');
  assert.equal(ring.frames.size, 0);
  assert.equal(ring.values.get('--rotateY'), '0.00deg');
  ring.reduceMotion(false);
  ring.pointer('pointermove', 'mouse');
  assert.equal(ring.values.get('--rotateY'), '15.00deg');
  assert.equal(ring.values.get('--translateZ'), '30px');
});
