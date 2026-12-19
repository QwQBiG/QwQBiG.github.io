import {
  formatTime, initialTimer, pauseTimer, resetTimer, restoreTimer, selectMode,
  setCustomSeconds, startTimer, tickTimer, timeMs, timerModeFromHash, timerStorageKey as storageKey, type TimerMode, type TimerState,
} from '../utils/focus-timer';

const statusLabels = { idle: 'Ready', running: 'Running', paused: 'Paused', finished: 'Time’s up' };
const actionLabels = { idle: 'Start', running: 'Pause', paused: 'Resume', finished: 'Start again' };
const pad = (number: number) => String(number).padStart(2, '0');

export function setupFocusTimer(card: HTMLFormElement) {
  const modes = card.querySelectorAll<HTMLButtonElement>('[data-mode]');
  const minutes = card.querySelector<HTMLElement>('[data-minutes]')!;
  const seconds = card.querySelector<HTMLElement>('[data-seconds]')!;
  const digits = card.querySelector<HTMLElement>('.digits')!;
  const fraction = card.querySelector<HTMLElement>('[data-fraction]')!;
  const edit = card.querySelector<HTMLButtonElement>('[data-edit]')!;
  const dial = card.querySelector<HTMLElement>('.dial')!;
  const status = card.querySelector<HTMLElement>('[data-status]')!;
  const action = card.querySelector<HTMLElement>('[data-action]')!;
  const reset = card.querySelector<HTMLButtonElement>('[data-reset]')!;
  const sound = card.querySelector<HTMLButtonElement>('[data-sound]')!;
  const minField = card.elements.namedItem('minutes') as HTMLInputElement;
  const secField = card.elements.namedItem('seconds') as HTMLInputElement;
  const pageTitle = document.title;
  let timer = initialTimer();
  let rendered: TimerState | undefined;
  let lastSecond = -1;
  let frame: number | undefined;
  let wakeup: number | undefined;
  let audio: AudioContext | undefined;

  // Use monotonic time between visibility changes and keep epoch timestamps for reloads.
  let origin = Date.now() - performance.now();
  const nowMs = () => Math.floor(origin + performance.now());

  function load() {
    try { timer = restoreTimer(localStorage.getItem(storageKey), Date.now()); }
    catch { /* Keep this tab's timer when browser storage is unavailable. */ }
  }

  function save(next: TimerState) {
    timer = next;
    try { localStorage.setItem(storageKey, JSON.stringify(timer)); }
    catch { /* The timer can still run in memory. */ }
  }

  function chime() {
    if (audio?.state !== 'running') return;
    const start = audio.currentTime;
    for (const [pitch, delay] of [[660, 0], [880, .19]]) {
      const note = audio.createOscillator();
      const volume = audio.createGain();
      note.frequency.value = pitch;
      volume.gain.setValueAtTime(0.0001, start + delay);
      volume.gain.exponentialRampToValueAtTime(.09, start + delay + .025);
      volume.gain.exponentialRampToValueAtTime(.0001, start + delay + .65);
      note.connect(volume).connect(audio.destination);
      note.start(start + delay);
      note.stop(start + delay + .67);
      note.onended = () => { note.disconnect(); volume.disconnect(); };
    }
  }

  function stopUpdates() {
    clearTimeout(wakeup);
    if (frame !== undefined) cancelAnimationFrame(frame);
    frame = undefined;
  }

  function renderControls() {
    const { mode, countdown } = timer;
    const state = timer[mode].status;
    const editable = mode === 'countdown' && state === 'idle';
    card.dataset.state = state;
    card.dataset.view = mode;
    // Don't replay the completion pulse when returning to an expired countdown.
    card.toggleAttribute('data-finish', state === 'finished' &&
      rendered?.mode === 'countdown' && rendered.countdown.status === 'running');
    for (const button of modes) {
      const id = button.dataset.mode as TimerMode;
      button.setAttribute('aria-pressed', String(id === mode));
      button.toggleAttribute('data-running', timer[id].status === 'running');
    }
    digits.setAttribute('aria-label', mode === 'countdown' ? 'Time remaining' : 'Elapsed time');
    edit.hidden = !editable;
    for (const field of [minField, secField]) {
      field.hidden = !editable;
      field.disabled = !editable;
    }
    fraction.hidden = mode !== 'precision';
    if (mode === 'countdown' && countdown.endsAt !== null) {
      const end = new Date(countdown.endsAt);
      status.textContent = `Ends at ${pad(end.getHours())}:${pad(end.getMinutes())}:${pad(end.getSeconds())}`;
    } else {
      status.textContent = editable ? '' : statusLabels[state];
    }
    action.textContent = actionLabels[state];
    reset.disabled = state === 'idle';
  }

  function paintTime(ms: number) {
    const { mode } = timer;
    const state = timer[mode].status;
    const text = formatTime(ms, mode);
    if (mode !== 'countdown' || state !== 'idle' || secField.validity.valid) {
      minutes.textContent = text.slice(0, -3);
      seconds.textContent = text.slice(-2);
    }
    digits.toggleAttribute('data-hours', text.length > 5);
    digits.toggleAttribute('data-long', text.length > 8);
    const sweep = mode === 'countdown' ? ms / (timer.countdown.customSeconds * 1000)
      : state === 'idle' ? 1 : (Math.floor(ms / 1000) % 60) / 60;
    dial.style.setProperty('--sweep', String(sweep));
    document.title = state === 'idle' ? pageTitle :
      state === 'finished' ? `Time’s up · ${pageTitle}` : `${text} · ${pageTitle}`;
  }

  function render() {
    const now = nowMs();
    const deadline = timer.countdown.endsAt;
    timer = tickTimer(timer, now);
    if (deadline !== null && timer.countdown.status === 'finished' && now - deadline < 3000) chime();

    const { mode } = timer;
    const ms = timeMs(timer, now);
    const second = mode === 'countdown' ? Math.ceil(ms / 1000) : Math.floor(ms / 1000);
    if (rendered !== timer) renderControls();
    if (rendered !== timer || second !== lastSecond) {
      paintTime(ms);
      lastSecond = second;
      rendered = timer;
    }
    if (mode === 'precision') fraction.textContent = '.' + String(ms % 1000).padStart(3, '0');

    // A background countdown still needs one wakeup, even if a different dial is open.
    let delay = timer.countdown.endsAt === null ? Infinity : timer.countdown.endsAt - now;
    if (!document.hidden && timer[mode].status === 'running') {
      if (mode === 'precision') {
        frame = requestAnimationFrame(render);
        return;
      }
      const nextSecond = mode === 'countdown' ? (ms % 1000 || 1000) : 1000 - ms % 1000;
      delay = Math.min(delay, nextSecond);
    }
    if (Number.isFinite(delay)) wakeup = window.setTimeout(render, delay);
  }

  function refresh() {
    stopUpdates();
    render();
  }

  function syncFields() {
    minField.value = pad(Math.floor(timer.countdown.customSeconds / 60));
    secField.value = pad(timer.countdown.customSeconds % 60);
    secField.setCustomValidity('');
  }

  function updateDraft() {
    const total = Number(minField.value) * 60 + Number(secField.value);
    const error = Number(secField.value) > 59 ? 'Enter 0 to 59 seconds.' :
      total === 0 ? 'Choose at least one second.' : '';
    secField.setCustomValidity(error);
    if (!error && total !== timer.countdown.customSeconds) save(setCustomSeconds(timer, total));
    minutes.textContent = pad(Number(minField.value));
    seconds.textContent = pad(Number(secField.value));
  }

  for (const field of [minField, secField]) {
    field.addEventListener('focus', () => field.select());
    field.addEventListener('input', () => {
      if (/\D/.test(field.value)) field.value = field.value.replace(/\D/g, '');
      updateDraft();
    });
    field.addEventListener('blur', () => { field.value = pad(Number(field.value)); });
  }
  edit.addEventListener('click', () => minField.focus());
  minField.addEventListener('keydown', event => {
    if (event.key === 'Enter') {
      event.preventDefault();
      secField.focus();
    }
  });

  for (const button of modes) {
    button.addEventListener('click', () => {
      const mode = button.dataset.mode as TimerMode;
      if (timer.mode === mode) return;
      if (timerModeFromHash(location.hash)) history.replaceState(history.state, '', `#${mode}`);
      save(selectMode(timer, mode));
      syncFields();
      refresh();
    });
  }

  card.addEventListener('submit', event => {
    event.preventDefault();
    const now = nowMs();
    save(timer[timer.mode].status === 'running' ? pauseTimer(timer, now) : startTimer(timer, now));
    refresh();
  });
  // Before setup, both Enter and Start must leave the page in place.
  card.querySelector<HTMLButtonElement>('[data-primary]')!.disabled = false;

  reset.addEventListener('click', () => {
    save(resetTimer(timer));
    syncFields();
    refresh();
  });

  sound.hidden = typeof AudioContext === 'undefined';
  sound.addEventListener('click', async () => {
    sound.disabled = true;
    try {
      if (audio) { await audio.close(); audio = undefined; }
      else { audio = new AudioContext(); await audio.resume(); }
    } catch { audio = undefined; }
    sound.setAttribute('aria-pressed', String(!!audio));
    sound.title = audio ? 'Turn countdown sound off' : 'Turn countdown sound on';
    sound.disabled = false;
  });

  function restore() {
    origin = Date.now() - performance.now();
    load();
    // Opening a clock link changes only the view in this tab.
    const mode = timerModeFromHash(location.hash);
    if (mode) timer = selectMode(timer, mode);
    syncFields();
    refresh();
  }
  window.addEventListener('storage', event => {
    if (event.storageArea === localStorage && (event.key === storageKey || event.key === null)) restore();
  });
  window.addEventListener('pageshow', event => { if (event.persisted) restore(); });
  window.addEventListener('hashchange', restore);
  window.addEventListener('pagehide', stopUpdates);
  document.addEventListener('visibilitychange', () => {
    origin = Date.now() - performance.now();
    refresh();
  });
  restore();
}
