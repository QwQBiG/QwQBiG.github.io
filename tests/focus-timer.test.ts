import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  durationMs, initialTimer, maxCustomSeconds, pauseTimer, remainingMs, resetTimer, restoreTimer,
  selectMode, setCustomSeconds, startTimer, tickTimer,
} from '../src/utils/focus-timer.ts';

test('focus and breaks have independent durations and switching stops the old clock', () => {
  const focus = startTimer(initialTimer(), 1000);
  assert.equal(durationMs(focus), 25 * 60_000);
  assert.equal(selectMode(focus, 'focus'), focus);
  const short = selectMode(focus, 'short');
  assert.equal(short.status, 'idle');
  assert.equal(short.endsAt, null);
  assert.equal(short.remainingMs, 5 * 60_000);
  assert.equal(selectMode(short, 'long').remainingMs, 15 * 60_000);
});

test('a backgrounded clock uses its deadline and stays finished until started again', () => {
  const countdown = setCustomSeconds(selectMode(initialTimer(), 'countdown'), 4);
  const running = startTimer(countdown, 1000);
  assert.equal(tickTimer(running, 3123), running);
  assert.equal(remainingMs(running, 3123), 1877);
  assert.equal(startTimer(running, 3123), running);
  assert.equal(remainingMs(running, 86_400_000), 0);
  const finished = tickTimer(running, 86_400_000);
  assert.equal(finished.status, 'finished');
  assert.equal(finished.mode, 'countdown');
  assert.equal(finished.endsAt, null);
  assert.equal(tickTimer(finished, 90_000_000), finished);
  assert.equal(startTimer(finished, 90_000_000).endsAt, 90_004_000);
});

test('pausing and resuming preserve fractional seconds through a reload', () => {
  const running = startTimer(initialTimer(), 50_000);
  const paused = pauseTimer(running, 54_125);
  const restored = restoreTimer(JSON.stringify(paused), 1_000_000);
  assert.deepEqual(restored, paused);
  assert.equal(remainingMs(restored, 1_200_000), 1_495_875);
  const resumed = startTimer(restored, 1_200_000);
  assert.equal(remainingMs(resumed, 1_201_999), 1_493_876);
  assert.deepEqual(resetTimer(resumed), initialTimer());
  assert.equal(pauseTimer(resumed, resumed.endsAt!).status, 'finished');
});

test('reopening a running timer catches up, including exactly at the deadline', () => {
  const running = startTimer(selectMode(initialTimer(), 'short'), 100);
  const stored = JSON.stringify(running);
  const restored = restoreTimer(stored, 1256);
  assert.equal(restored.status, 'running');
  assert.equal(remainingMs(restored, 1256), 298_844);
  assert.equal(restoreTimer(stored, 300_100).status, 'finished');
  assert.equal(restoreTimer(stored, 400_100).remainingMs, 0);
});

test('custom duration survives mode changes and rejects empty or overflowing clocks', () => {
  const custom = selectMode(initialTimer(), 'countdown');
  assert.equal(durationMs(custom), 300_000);
  for (const input of [0, -1, 1.5, NaN, Infinity, maxCustomSeconds + 1]) {
    assert.equal(setCustomSeconds(custom, input), custom);
  }
  const shortest = setCustomSeconds(custom, 1);
  assert.equal(shortest.remainingMs, 1000);
  const longest = setCustomSeconds(shortest, maxCustomSeconds);
  const reselected = selectMode(selectMode(longest, 'focus'), 'countdown');
  assert.deepEqual(restoreTimer(JSON.stringify(reselected), 0), longest);
});

test('missing or corrupt storage recovers to a usable focus timer', () => {
  const state = startTimer(initialTimer(), 0);
  for (const raw of [
    null, '{', 'null', '42', '[]', '{}', JSON.stringify({ ...state, mode: 'constructor' }),
    JSON.stringify({ ...state, endsAt: 'tomorrow' }), JSON.stringify({ ...state, remainingMs: -1 }),
    JSON.stringify({ ...state, status: 'unknown' }), JSON.stringify({ ...state, customSeconds: 0 }),
  ]) {
    assert.deepEqual(restoreTimer(raw, 10), initialTimer());
  }
});
