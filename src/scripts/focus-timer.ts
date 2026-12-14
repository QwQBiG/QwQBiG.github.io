import {
  durationMs, initialTimer, pauseTimer, remainingMs, resetTimer, restoreTimer, selectMode,
  setCustomSeconds, startTimer, tickTimer, timerStorageKey as storageKey, type TimerMode, type TimerState,
} from '../utils/focus-timer';

const statusLabels = { idle: 'Ready', paused: 'Paused', finished: 'Time’s up' };
const actionLabels = { idle: 'Start', running: 'Pause', paused: 'Resume', finished: 'Start again' };
const pad = (number: number) => String(number).padStart(2, '0');

export function setupFocusTimer(card: HTMLElement) {
  const modes = card.querySelectorAll<HTMLButtonElement>('[data-mode]');
  const minutes = card.querySelector<HTMLElement>('[data-minutes]')!;
  const seconds = card.querySelector<HTMLElement>('[data-seconds]')!;
  const dial = card.querySelector<HTMLElement>('.dial')!;
  const status = card.querySelector<HTMLElement>('[data-status]')!;
  const action = card.querySelector<HTMLElement>('[data-action]')!;
  const reset = card.querySelector<HTMLButtonElement>('[data-reset]')!;
  const sound = card.querySelector<HTMLButtonElement>('[data-sound]')!;
  const form = card.querySelector<HTMLFormElement>('[data-controls]')!;
  const fields = form.querySelector<HTMLElement>('[data-fields]')!;
  const minField = form.elements.namedItem('minutes') as HTMLInputElement;
  const secField = form.elements.namedItem('seconds') as HTMLInputElement;
  const pageTitle = document.title;
  let timer = initialTimer();
  let rendered: TimerState | undefined;
  let wakeup: number | undefined;
  let audio: AudioContext | undefined;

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

  function render() {
    clearTimeout(wakeup);
    const now = Date.now();
    const deadline = timer.endsAt;
    timer = tickTimer(timer, now);
    if (deadline !== null && timer.status === 'finished' && now - deadline < 3000) chime();

    const ms = remainingMs(timer, now);
    const total = Math.ceil(ms / 1000);
    const mm = pad(Math.floor(total / 60));
    const ss = pad(total % 60);
    minutes.textContent = mm;
    seconds.textContent = ss;
    dial.style.setProperty('--elapsed', String(1 - ms / durationMs(timer)));
    document.title = timer.status === 'idle' ? pageTitle :
      timer.status === 'finished' ? `Time’s up · ${pageTitle}` : `${mm}:${ss} · ${pageTitle}`;

    if (rendered !== timer) {
      const running = timer.status === 'running';
      card.dataset.state = timer.status;
      card.dataset.preset = timer.mode;
      for (const button of modes) {
        button.setAttribute('aria-pressed', String(button.dataset.mode === timer.mode));
        button.disabled = running;
      }
      fields.hidden = timer.mode !== 'countdown';
      minField.disabled = secField.disabled = fields.hidden || running;
      if (timer.status === 'running' && timer.endsAt !== null) {
        const end = new Date(timer.endsAt);
        status.textContent = `Ends at ${pad(end.getHours())}:${pad(end.getMinutes())}:${pad(end.getSeconds())}`;
      } else if (timer.status !== 'running') {
        status.textContent = statusLabels[timer.status];
      }
      action.textContent = actionLabels[timer.status];
      reset.disabled = timer.status === 'idle';
      rendered = timer;
    }
    if (timer.status === 'running') {
      // Hidden tabs only need a completion wakeup. Resuming always reads the actual deadline.
      wakeup = window.setTimeout(render, document.hidden ? ms : (ms % 1000 || 1000));
    }
  }

  function syncFields() {
    minField.value = String(Math.floor(timer.customSeconds / 60));
    secField.value = String(timer.customSeconds % 60);
    secField.setCustomValidity('');
  }

  function customDuration() {
    secField.setCustomValidity('');
    if (!minField.validity.valid || !secField.validity.valid) return;
    const total = Number(minField.value) * 60 + Number(secField.value);
    if (total > 0) return total;
    secField.setCustomValidity('Choose at least one second.');
  }

  function updateDraft() {
    const total = customDuration();
    if (total !== undefined && total !== timer.customSeconds) {
      save(setCustomSeconds(timer, total));
      render();
    }
  }
  minField.addEventListener('input', updateDraft);
  secField.addEventListener('input', updateDraft);

  for (const button of modes) {
    button.addEventListener('click', () => {
      save(selectMode(timer, button.dataset.mode as TimerMode));
      syncFields();
      render();
    });
  }

  form.addEventListener('submit', event => {
    event.preventDefault();
    const now = Date.now();
    if (timer.status === 'running') {
      save(pauseTimer(timer, now));
    } else {
      if (timer.mode === 'countdown') {
        const total = customDuration();
        if (total === undefined) { form.reportValidity(); return; }
        timer = setCustomSeconds(timer, total);
      }
      save(startTimer(timer, now));
    }
    render();
  });

  reset.addEventListener('click', () => {
    save(resetTimer(timer));
    syncFields();
    render();
  });

  sound.hidden = typeof AudioContext === 'undefined';
  sound.addEventListener('click', async () => {
    sound.disabled = true;
    try {
      if (audio) { await audio.close(); audio = undefined; }
      else { audio = new AudioContext(); await audio.resume(); }
    } catch { audio = undefined; }
    sound.setAttribute('aria-pressed', String(!!audio));
    sound.title = audio ? 'Turn completion sound off' : 'Turn completion sound on';
    sound.disabled = false;
  });

  function restore() { load(); syncFields(); render(); }
  window.addEventListener('storage', event => {
    if (event.storageArea === localStorage && (event.key === storageKey || event.key === null)) restore();
  });
  window.addEventListener('pageshow', event => { if (event.persisted) restore(); });
  window.addEventListener('pagehide', () => clearTimeout(wakeup));
  document.addEventListener('visibilitychange', render);
  restore();
}
