const presetSeconds = { focus: 25 * 60, short: 5 * 60, long: 15 * 60 };
export const timerStorageKey = 'iqwqi.focus-timer.v1';
export const maxCustomSeconds = 99 * 60 + 59;

export type TimerMode = keyof typeof presetSeconds | 'countdown';

export interface TimerState {
  mode: TimerMode;
  status: 'idle' | 'running' | 'paused' | 'finished';
  customSeconds: number;
  /** Time on the dial when paused, or at the last start when running. */
  remainingMs: number;
  endsAt: number | null;
}

export function durationMs({ mode, customSeconds }: Pick<TimerState, 'mode' | 'customSeconds'>) {
  return (mode === 'countdown' ? customSeconds : presetSeconds[mode]) * 1000;
}

export function initialTimer(): TimerState {
  return { mode: 'focus', status: 'idle', customSeconds: 300, remainingMs: presetSeconds.focus * 1000, endsAt: null };
}

export function resetTimer(state: TimerState): TimerState {
  return { ...state, status: 'idle', remainingMs: durationMs(state), endsAt: null };
}

export function selectMode(state: TimerState, mode: TimerMode): TimerState {
  return state.mode === mode ? state : resetTimer({ ...state, mode });
}

function validSeconds(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= maxCustomSeconds;
}

export function setCustomSeconds(state: TimerState, seconds: number): TimerState {
  if (!validSeconds(seconds) || seconds === state.customSeconds) return state;
  const next = { ...state, customSeconds: seconds };
  return state.mode === 'countdown' ? resetTimer(next) : next;
}

export function remainingMs(state: TimerState, now: number): number {
  if (state.endsAt === null) return state.remainingMs;
  return Math.max(0, Math.min(state.remainingMs, state.endsAt - now));
}

export function tickTimer(state: TimerState, now: number): TimerState {
  if (state.endsAt === null || now < state.endsAt) return state;
  return { ...state, status: 'finished', remainingMs: 0, endsAt: null };
}

export function startTimer(state: TimerState, now: number): TimerState {
  if (state.status === 'running') return tickTimer(state, now);
  const time = state.status === 'paused' ? state.remainingMs : durationMs(state);
  return { ...state, status: 'running', remainingMs: time, endsAt: now + time };
}

export function pauseTimer(state: TimerState, now: number): TimerState {
  if (state.status !== 'running') return state;
  const time = remainingMs(state, now);
  return { ...state, status: time === 0 ? 'finished' : 'paused', remainingMs: time, endsAt: null };
}

export function restoreTimer(serialized: string | null, now: number): TimerState {
  if (!serialized) return initialTimer();
  let saved: Partial<TimerState> | null;
  try { saved = JSON.parse(serialized); } catch { return initialTimer(); }
  if (!saved) return initialTimer();
  const { mode, status, customSeconds, remainingMs: time, endsAt } = saved;
  if (!(mode === 'countdown' || mode === 'focus' || mode === 'short' || mode === 'long') || !validSeconds(customSeconds)) {
    return initialTimer();
  }
  const state = resetTimer({ ...initialTimer(), mode, customSeconds });
  if (status === 'idle') return state;
  if (status === 'finished') return { ...state, status, remainingMs: 0 };
  if (typeof time !== 'number' || !Number.isSafeInteger(time) || time < 1 || time > state.remainingMs) return initialTimer();
  if (status === 'paused') return { ...state, status, remainingMs: time };
  if (status !== 'running' || typeof endsAt !== 'number' || !Number.isSafeInteger(endsAt) || endsAt < 0) return initialTimer();
  return tickTimer({ ...state, status, remainingMs: time, endsAt: Math.min(endsAt, now + time) }, now);
}
