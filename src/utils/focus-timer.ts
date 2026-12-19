export const timerStorageKey = 'iqwqi.focus-timer.v1';
export const maxCustomSeconds = 99 * 60 + 59;

export type TimerMode = 'countdown' | 'stopwatch' | 'precision';

function isTimerMode(value: unknown): value is TimerMode {
  return value === 'countdown' || value === 'stopwatch' || value === 'precision';
}

export function timerModeFromHash(hash: string) {
  const mode = hash.slice(1);
  return hash.startsWith('#') && isTimerMode(mode) ? mode : undefined;
}

interface Stopwatch {
  status: 'idle' | 'running' | 'paused';
  elapsedMs: number;
  startedAt: number | null;
}

interface Countdown {
  status: Stopwatch['status'] | 'finished';
  customSeconds: number;
  remainingMs: number;
  endsAt: number | null;
}

export interface TimerState {
  mode: TimerMode;
  countdown: Countdown;
  stopwatch: Stopwatch;
  precision: Stopwatch;
}

function countdown(customSeconds = 25 * 60): Countdown {
  return { status: 'idle', customSeconds, remainingMs: customSeconds * 1000, endsAt: null };
}

function stopwatch(): Stopwatch {
  return { status: 'idle', elapsedMs: 0, startedAt: null };
}

export function initialTimer(): TimerState {
  return { mode: 'countdown', countdown: countdown(), stopwatch: stopwatch(), precision: stopwatch() };
}

export function resetTimer(state: TimerState): TimerState {
  return state.mode === 'countdown'
    ? { ...state, countdown: countdown(state.countdown.customSeconds) }
    : { ...state, [state.mode]: stopwatch() };
}

export function selectMode(state: TimerState, mode: TimerMode): TimerState {
  return state.mode === mode ? state : { ...state, mode };
}

function validSeconds(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= maxCustomSeconds;
}

export function setCustomSeconds(state: TimerState, seconds: number): TimerState {
  if (!validSeconds(seconds) || seconds === state.countdown.customSeconds) return state;
  return { ...state, countdown: countdown(seconds) };
}

// Only starts and pauses update the stored times. A late frame or suspended tab loses no ticks.
export function timeMs(state: TimerState, now: number, mode = state.mode): number {
  if (mode === 'countdown') {
    const { remainingMs, endsAt } = state.countdown;
    return endsAt === null ? remainingMs : Math.max(0, Math.min(remainingMs, endsAt - now));
  }
  const { elapsedMs, startedAt } = state[mode];
  return elapsedMs + (startedAt === null ? 0 : Math.max(0, now - startedAt));
}

const pad = (n: number) => String(n).padStart(2, '0');

export function formatTime(ms: number, mode: TimerMode): string {
  const total = mode === 'countdown' ? Math.ceil(ms / 1000) : Math.floor(ms / 1000);
  const hours = mode === 'countdown' ? 0 : Math.floor(total / 3600);
  const minutes = Math.floor(total / 60) - hours * 60;
  return `${hours ? pad(hours) + ':' : ''}${pad(minutes)}:${pad(total % 60)}`;
}

export function tickTimer(state: TimerState, now: number): TimerState {
  const { endsAt } = state.countdown;
  if (endsAt === null || now < endsAt) return state;
  return { ...state, countdown: { ...state.countdown, status: 'finished', remainingMs: 0, endsAt: null } };
}

export function startTimer(state: TimerState, now: number): TimerState {
  const { mode } = state;
  if (state[mode].status === 'running') return tickTimer(state, now);
  if (mode !== 'countdown') {
    return { ...state, [mode]: { ...state[mode], status: 'running', startedAt: now } };
  }
  const timer = state.countdown;
  const remainingMs = timer.status === 'paused' ? timer.remainingMs : timer.customSeconds * 1000;
  return { ...state, countdown: { ...timer, status: 'running', remainingMs, endsAt: now + remainingMs } };
}

export function pauseTimer(state: TimerState, now: number): TimerState {
  const { mode } = state;
  if (state[mode].status !== 'running') return state;
  const time = timeMs(state, now);
  if (mode !== 'countdown') {
    return { ...state, [mode]: { status: 'paused', elapsedMs: time, startedAt: null } };
  }
  if (time === 0) return tickTimer(state, now);
  return { ...state, countdown: { ...state.countdown, status: 'paused', remainingMs: time, endsAt: null } };
}

function validMs(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0;
}

function restoreCountdown(saved: Partial<Countdown>, now: number): Countdown {
  const { customSeconds, status, remainingMs, endsAt } = saved;
  if (!validSeconds(customSeconds)) return countdown();
  if (status === 'idle') return countdown(customSeconds);
  if (status === 'finished') return { status, customSeconds, remainingMs: 0, endsAt: null };
  if (!validMs(remainingMs) || remainingMs === 0 || remainingMs > customSeconds * 1000) return countdown();
  if (status === 'paused') return { status, customSeconds, remainingMs, endsAt: null };
  if (status !== 'running' || !validMs(endsAt)) return countdown();
  return { status, customSeconds, remainingMs, endsAt: Math.min(endsAt, now + remainingMs) };
}

function restoreStopwatch(saved: Partial<Stopwatch>, now: number): Stopwatch {
  const { status, elapsedMs, startedAt } = saved;
  if (!validMs(elapsedMs)) return stopwatch();
  if (status === 'paused') return { status, elapsedMs, startedAt: null };
  if (status !== 'running' || !validMs(startedAt)) return stopwatch();
  return { status, elapsedMs, startedAt: Math.min(startedAt, now) };
}

export function restoreTimer(serialized: string | null, now: number): TimerState {
  if (!serialized) return initialTimer();
  let saved: Partial<Countdown> & Partial<Omit<TimerState, 'mode'>> & { mode?: string };
  try { saved = JSON.parse(serialized); } catch { return initialTimer(); }
  if (!saved) return initialTimer();
  const { mode } = saved;

  // Older saves contain a single flat timer. Its selected preset determines the duration.
  if (mode === 'focus' || mode === 'short' || mode === 'long' || (mode === 'countdown' && !saved.countdown)) {
    const customSeconds = mode === 'countdown' ? saved.customSeconds : { focus: 1500, short: 300, long: 900 }[mode];
    const timer = restoreCountdown({ ...saved, customSeconds }, now);
    return tickTimer({ ...initialTimer(), countdown: timer }, now);
  }
  if (!isTimerMode(mode)) return initialTimer();
  return tickTimer({
    mode,
    countdown: restoreCountdown(saved.countdown ?? {}, now),
    stopwatch: restoreStopwatch(saved.stopwatch ?? {}, now),
    precision: restoreStopwatch(saved.precision ?? {}, now),
  }, now);
}
