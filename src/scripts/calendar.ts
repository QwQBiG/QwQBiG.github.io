import { calendarDate, calendarMonth, dayInfo, localDay, shiftDay, shiftMonth, validDay } from '../utils/calendar';
import { calendarWorks, type CalendarWork } from '../utils/calendar-works';

const months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const weekdays = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
const seasons = ['winter', 'spring', 'summer', 'autumn'];

function dateLabel(iso: string) {
  const [year, month, day] = iso.split('-');
  return `${months[Number(month) - 1]} ${Number(day)}, ${year}`;
}

export function setupCalendar(card: HTMLElement, works: CalendarWork[]) {
  const find = <T extends HTMLElement = HTMLElement>(selector: string) => card.querySelector<T>(selector)!;
  const library = calendarWorks(works);
  const days = find('[data-days]');
  const cells = [...days.querySelectorAll('button')];
  const prev = find<HTMLButtonElement>('[data-prev]');
  const next = find<HTMLButtonElement>('[data-next]');
  const jump = find<HTMLButtonElement>('[data-jump]');
  const picker = find('#month-picker');
  const yearInput = find<HTMLInputElement>('[data-year-input]');
  const choices = [...picker.querySelectorAll<HTMLButtonElement>('[data-choice]')];
  const shelf = find('[data-works]');
  const pager = find('[data-pager]');
  const position = find('[data-position]');
  const back = find<HTMLButtonElement>('[data-older]');
  const forward = find<HTMLButtonElement>('[data-newer]');
  let today = localDay(new Date());
  let selected = today;
  let midnightTimer: number | undefined;
  let readingIndex = 0;

  function showPosition(index: number, remember = true) {
    readingIndex = index;
    if (pager.hidden) return;
    const count = shelf.childElementCount;
    position.textContent = `${index + 1} / ${count}`;
    back.disabled = index === 0;
    forward.disabled = index === count - 1;
    if (!remember) return;
    const url = shelf.children[index].getAttribute('href');
    const saved = history.state?.calendarReading;
    if (saved?.date === selected && saved.url === url) return;
    try {
      history.replaceState({ ...history.state, calendarReading: { date: selected, url } }, '');
    } catch {
      // Browsers can limit history writes during rapid navigation.
    }
  }

  function showReading() {
    const { source, entries } = library.reading(selected);
    const links = entries.map((work, index) => {
      const link = document.createElement('a');
      link.href = work.url;
      link.dataset.astroPrefetch = 'hover';
      link.addEventListener('click', () => showPosition(index));
      const label = document.createElement('span');
      const text = document.createElement('strong');
      label.textContent = source === 'verse' ? `Daily verse · ${work.title}`
        : source === 'history' ? `On this day · ${dateLabel(work.date)}`
        : `${work.kind === 'poem' ? 'Poem' : 'Post'} · ${dateLabel(work.date)}`;
      text.textContent = source === 'verse' ? work.verse! : work.title;
      link.append(label, text);
      return link;
    });
    shelf.replaceChildren(...links);
    pager.hidden = entries.length < 2;
    if (!links.length) shelf.textContent = 'No writing for this date.';
    // Match by URL so a new work published on the same day cannot shift the bookmark.
    const saved = history.state?.calendarReading;
    const index = saved?.date === selected ? entries.findIndex(work => work.url === saved.url) : -1;
    showPosition(Math.max(0, index), false);
    shelf.scrollLeft = readingIndex ? readingIndex * shelf.clientWidth : 0;
  }

  // Commit native swipes when they snap. A smooth button jump can pass several cards.
  function syncPosition() {
    if (pager.hidden || !shelf.clientWidth) return;
    const index = Math.max(0, Math.min(shelf.childElementCount - 1, Math.round(shelf.scrollLeft / shelf.clientWidth)));
    if (index !== readingIndex) showPosition(index);
  }
  if (typeof shelf.onscrollend !== 'undefined') {
    shelf.addEventListener('scrollend', syncPosition);
  } else {
    let settle: number | undefined;
    shelf.addEventListener('scroll', () => {
      window.clearTimeout(settle);
      settle = window.setTimeout(syncPosition, 120);
    }, { passive: true });
  }
  for (const [button, delta] of [[back, -1], [forward, 1]] as const) {
    button.addEventListener('click', () => {
      // Count from the requested work even if the previous animation is still running.
      showPosition(readingIndex + delta);
      shelf.scrollTo({ left: readingIndex * shelf.clientWidth,
        behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth' });
    });
  }

  function paintMonth() {
    const [year, month, day] = selected.split('-').map(Number);
    const { weekday, dayOfYear, week } = dayInfo(selected);
    const first = calendarDate(year, month, 1);
    const { leading, days: length } = calendarMonth(year, month);
    card.dataset.season = seasons[Math.floor(month % 12 / 3)];
    find<HTMLTimeElement>('[data-stamp]').dateTime = selected;
    find('[data-weekday]').textContent = weekdays[weekday];
    find('[data-number]').textContent = String(day);
    find('[data-ordinal]').textContent = `Day ${dayOfYear} · Week ${week}`;
    find('[data-month]').textContent = months[month - 1];
    find('[data-year]').textContent = first.slice(0, 4);
    prev.disabled = year === 1 && month === 1;
    next.disabled = year === 9999 && month === 12;
    cells.forEach((cell, index) => {
      const iso = shiftDay(first, index - leading);
      cell.disabled = !iso;
      cell.tabIndex = iso === selected ? 0 : -1;
      cell.setAttribute('aria-pressed', String(iso === selected));
      if (!iso) {
        delete cell.dataset.date;
        cell.removeAttribute('aria-label');
        return;
      }
      const inMonth = index >= leading && index < leading + length;
      const { source, entries } = library.matches(iso);
      const has = (kind: CalendarWork['kind']) => inMonth && source === 'exact' && entries.some(work => work.kind === kind);
      const past = inMonth && source === 'history' && entries.length > 0;
      cell.dataset.date = iso;
      cell.toggleAttribute('data-outside', !inMonth);
      cell.toggleAttribute('data-post', has('post'));
      cell.toggleAttribute('data-poem', has('poem'));
      cell.toggleAttribute('data-past', past);
      if (iso === today) cell.setAttribute('aria-current', 'date');
      else cell.removeAttribute('aria-current');
      const count = inMonth && entries.length ? `, ${entries.length} ${entries.length === 1 ? 'work' : 'works'}${past ? ' in earlier years' : ''}` : '';
      cell.setAttribute('aria-label', weekdays[index % 7] + ', ' + dateLabel(iso) + count);
      cell.firstElementChild!.textContent = String(Number(iso.slice(-2)));
    });
    showReading();
    find('[data-announce]').textContent = `${weekdays[weekday]}, ${dateLabel(selected)}`;
  }

  function togglePicker(open: boolean) {
    picker.hidden = !open;
    find('[data-month-view]').hidden = open;
    jump.setAttribute('aria-expanded', String(open));
    if (open) {
      yearInput.value = selected.slice(0, 4);
      updateYear();
      choices[Number(selected.slice(5, 7)) - 1].focus({ preventScroll: true });
    }
  }

  // The fragment identifies a day without creating a separate page or cache entry per date.
  function select(iso: string | null, followToday = false) {
    if (!iso) return;
    togglePicker(false);
    const url = new URL(location.href);
    url.hash = followToday ? '' : iso;
    if (url.href !== location.href) {
      const state = { ...history.state };
      if (iso !== selected) delete state.calendarReading;
      history.replaceState(state, '', url);
    }
    selected = iso;
    paintMonth();
  }

  function readLocation() {
    const iso = location.hash.slice(1);
    selected = validDay(iso) ? iso : today;
    togglePicker(false);
    paintMonth();
    card.dataset.ready = '';
  }

  prev.addEventListener('click', () => select(shiftMonth(selected, -1)));
  next.addEventListener('click', () => select(shiftMonth(selected, 1)));
  find('[data-today]').addEventListener('click', () => select(localDay(new Date()), true));
  const latest = find('[data-latest]');
  latest.hidden = !library.latest;
  latest.addEventListener('click', () => select(library.latest));
  jump.addEventListener('click', () => togglePicker(picker.hidden));

  function updateYear() {
    const year = Number(yearInput.value);
    find<HTMLButtonElement>('[data-prev-year]').disabled = year <= 1;
    find<HTMLButtonElement>('[data-next-year]').disabled = year >= 9999;
    for (const choice of choices) {
      choice.disabled = !year;
      choice.setAttribute('aria-pressed', String(year === Number(selected.slice(0, 4)) &&
        Number(choice.dataset.choice) === Number(selected.slice(5, 7))));
    }
  }

  yearInput.addEventListener('focus', () => yearInput.select());
  yearInput.addEventListener('input', () => {
    yearInput.value = yearInput.value.replace(/\D/g, '');
    updateYear();
  });
  for (const [selector, delta] of [['[data-prev-year]', -1], ['[data-next-year]', 1]] as const) {
    find(selector).addEventListener('click', () => {
      yearInput.value = String(Number(yearInput.value) + delta).padStart(4, '0');
      updateYear();
    });
  }
  function pickMonth(month: number) {
    const year = Number(yearInput.value);
    if (!year) return;
    const offset = (year - Number(selected.slice(0, 4))) * 12 + month - Number(selected.slice(5, 7));
    select(shiftMonth(selected, offset));
    jump.focus({ preventScroll: true });
  }
  choices.forEach(button => button.addEventListener('click', () => pickMonth(Number(button.dataset.choice))));
  yearInput.addEventListener('keydown', event => {
    if (event.key === 'Enter') pickMonth(Number(selected.slice(5, 7)));
  });
  card.addEventListener('keydown', event => {
    if (event.key === 'Escape' && !picker.hidden) {
      togglePicker(false);
      jump.focus({ preventScroll: true });
    }
  });
  days.addEventListener('click', event => {
    const button = (event.target as Element).closest('button');
    if (!button?.dataset.date) return;
    select(button.dataset.date);
    // After crossing a month boundary the same DOM cell represents a different day.
    if (button === document.activeElement && button.tabIndex !== 0) {
      cells.find(cell => cell.tabIndex === 0)?.focus({ preventScroll: true });
    }
  });
  days.addEventListener('keydown', event => {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const offsets: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };
    if (event.key in offsets) select(shiftDay(selected, offsets[event.key]));
    else if (event.key === 'PageUp' || event.key === 'PageDown') {
      select(shiftMonth(selected, (event.key === 'PageUp' ? -1 : 1) * (event.shiftKey ? 12 : 1)));
    } else return;
    event.preventDefault();
    cells.find(cell => cell.tabIndex === 0)?.focus({ preventScroll: true });
  });

  function syncDay() {
    clearTimeout(midnightTimer);
    if (document.hidden) return;
    const now = new Date();
    if (today !== localDay(now)) {
      today = localDay(now);
      if (!validDay(location.hash.slice(1))) selected = today;
      paintMonth();
    }
    const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
    midnightTimer = window.setTimeout(syncDay, midnight.getTime() - now.getTime());
  }
  window.addEventListener('hashchange', readLocation);
  window.addEventListener('pagehide', () => clearTimeout(midnightTimer));
  window.addEventListener('pageshow', syncDay);
  document.addEventListener('visibilitychange', syncDay);
  readLocation();
  syncDay();
}
