import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  formatTime, initialTimer, maxCustomSeconds, pauseTimer, resetTimer, restoreTimer,
  selectMode, setCustomSeconds, startTimer, tickTimer, timeMs, timerModeFromHash,
} from '../src/utils/focus-timer.ts';

test('clock links accept only the three dial names and leave unlinked visits alone', () => {
  for (const mode of ['countdown', 'stopwatch', 'precision']) {
    assert.equal(timerModeFromHash('#' + mode), mode);
  }
  for (const hash of ['', '#', '#focus', '#constructor', '#stopwatch-old', '#Precision']) {
    assert.equal(timerModeFromHash(hash), undefined);
  }
});

test('switching modes changes only the visible clock and reset affects only that clock', () => {
  const timer = startTimer(initialTimer(), 1000);
  assert.equal(selectMode(timer, 'countdown'), timer);
  assert.equal(timeMs(timer, 1000), 25 * 60_000);
  const watch = startTimer(selectMode(timer, 'stopwatch'), 1234);
  const precise = startTimer(selectMode(watch, 'precision'), 1678);
  assert.equal(timeMs(precise, 2000), 322);
  assert.equal(timeMs(precise, 2000, 'stopwatch'), 766);
  assert.equal(timeMs(precise, 2000, 'countdown'), 1_499_000);
  assert.equal(startTimer(precise, 2000), precise);
  assert.deepEqual(selectMode(resetTimer(precise), 'stopwatch'), watch);
  assert.deepEqual(selectMode(resetTimer(watch), 'countdown'), timer);
});

test('a countdown finishes in the background without disturbing a running stopwatch', () => {
  const timer = startTimer(setCustomSeconds(initialTimer(), 4), 1000);
  const running = startTimer(selectMode(timer, 'stopwatch'), 1200);
  assert.equal(tickTimer(running, 3123), running);
  assert.equal(timeMs(running, 3123, 'countdown'), 1877);
  assert.equal(timeMs(running, 86_400_000, 'countdown'), 0);
  const finished = tickTimer(running, 86_400_000);
  assert.equal(finished.countdown.status, 'finished');
  assert.equal(finished.countdown.endsAt, null);
  assert.equal(finished.mode, 'stopwatch');
  assert.equal(finished.stopwatch, running.stopwatch);
  assert.equal(tickTimer(finished, 90_000_000), finished);
  const restarted = startTimer(selectMode(finished, 'countdown'), 90_000_000);
  assert.equal(restarted.countdown.endsAt, 90_004_000);
});

test('pausing and resuming preserve fractional countdown seconds through a reload', () => {
  const running = startTimer(initialTimer(), 50_000);
  const paused = pauseTimer(running, 54_125);
  const restored = restoreTimer(JSON.stringify(paused), 1_000_000);
  assert.deepEqual(restored, paused);
  assert.equal(timeMs(restored, 1_200_000), 1_495_875);
  const resumed = startTimer(restored, 1_200_000);
  assert.equal(timeMs(resumed, 1_201_999), 1_493_876);
  assert.deepEqual(resetTimer(resumed), initialTimer());
  assert.equal(pauseTimer(resumed, resumed.countdown.endsAt!).countdown.status, 'finished');
});

test('elapsed time is accumulated to the millisecond across pauses and reloads in both count-up modes', () => {
  for (const mode of ['stopwatch', 'precision'] as const) {
    const ready = selectMode(initialTimer(), mode);
    const paused = pauseTimer(startTimer(ready, 1000), 1397);
    assert.equal(timeMs(paused, 50_000), 397);
    const resumed = startTimer(restoreTimer(JSON.stringify(paused), 50_000), 50_000);
    const restored = restoreTimer(JSON.stringify(resumed), 150_000);
    assert.deepEqual(restored, resumed);
    assert.equal(timeMs(restored, 150_000), 100_397);
    const stopped = pauseTimer(restored, 150_003);
    assert.equal(timeMs(stopped, 900_000), 100_400);
    assert.deepEqual(resetTimer(stopped), ready);
  }
});

test('reopening running timers catches up, including exactly at the deadline', () => {
  const timer = startTimer(setCustomSeconds(initialTimer(), 300), 100);
  const stored = JSON.stringify(startTimer(selectMode(timer, 'precision'), 200));
  const restored = restoreTimer(stored, 1256);
  assert.equal(restored.countdown.status, 'running');
  assert.equal(timeMs(restored, 1256, 'countdown'), 298_844);
  assert.equal(restoreTimer(stored, 300_100).countdown.status, 'finished');
  assert.equal(timeMs(restoreTimer(stored, 400_100), 400_100), 399_900);
});

test('custom duration survives mode changes and rejects empty or overflowing clocks', () => {
  const timer = initialTimer();
  for (const input of [0, -1, 1.5, NaN, Infinity, maxCustomSeconds + 1]) {
    assert.equal(setCustomSeconds(timer, input), timer);
  }
  const shortest = setCustomSeconds(timer, 1);
  assert.equal(timeMs(shortest, 0), 1000);
  const longest = setCustomSeconds(shortest, maxCustomSeconds);
  const reselected = selectMode(selectMode(longest, 'precision'), 'countdown');
  assert.deepEqual(restoreTimer(JSON.stringify(reselected), 0), longest);
});

test('remaining time rounds up, elapsed time rounds down, and long runs include total hours', () => {
  assert.equal(formatTime(1, 'countdown'), '00:01');
  assert.equal(formatTime(maxCustomSeconds * 1000, 'countdown'), '99:59');
  assert.equal(formatTime(999, 'precision'), '00:00');
  assert.equal(formatTime(3_599_999, 'stopwatch'), '59:59');
  assert.equal(formatTime(3_600_000, 'precision'), '01:00:00');
  assert.equal(formatTime(360_061_000, 'stopwatch'), '100:01:01');
});

test('legacy presets and custom sessions migrate without losing their deadline or paused value', () => {
  const old = { mode: 'focus', customSeconds: 300, status: 'running', remainingMs: 1_500_000, endsAt: 1_501_000 };
  const focus = restoreTimer(JSON.stringify(old), 2000);
  assert.deepEqual(focus, startTimer(initialTimer(), 1000));
  const paused = { ...old, mode: 'long', status: 'paused', remainingMs: 45_123, endsAt: null };
  const long = restoreTimer(JSON.stringify(paused), 2000);
  assert.equal(timeMs(long, 3000), 45_123);
  assert.equal(timeMs(resetTimer(long), 3000), 900_000);
  const short = restoreTimer(JSON.stringify({ ...paused, mode: 'short', status: 'idle' }), 2000);
  assert.equal(timeMs(short, 3000), 300_000);
  const custom = { ...old, mode: 'countdown', customSeconds: 15, remainingMs: 15_000, endsAt: 15_000 };
  assert.equal(restoreTimer(JSON.stringify(custom), 15_000).countdown.status, 'finished');
});

test('invalid storage recovers without dropping other valid clocks', () => {
  const state = startTimer(initialTimer(), 0);
  for (const raw of [
    null, '{', 'null', '42', '[]', '{}', JSON.stringify({ ...state, mode: 'constructor' }),
    ...[{ endsAt: 'tomorrow' }, { remainingMs: -1 }, { status: 'unknown' }, { customSeconds: 0 }]
      .map(bad => JSON.stringify({ ...state, countdown: { ...state.countdown, ...bad } })),
  ]) {
    assert.deepEqual(restoreTimer(raw, 10), initialTimer());
  }
  const invalid = {
    ...state,
    stopwatch: { status: 'running', elapsedMs: 0, startedAt: null },
    precision: { status: 'paused', elapsedMs: -1 },
  };
  assert.deepEqual(restoreTimer(JSON.stringify(invalid), 10), state);
});
