import type { TransitionBeforeSwapEvent } from 'astro:transitions/client';

function remember(filter: Partial<Record<'postFilter' | 'tagQuery' | 'poemQuery', string>>) {
  try {
    history.replaceState({ ...history.state, ...filter }, '');
  } catch {
    // Filtering still works if a browser rate-limits history writes.
  }
}

function setupPostFilter(doc: Document) {
  const choices = doc.querySelectorAll<HTMLInputElement>('input[name=post-filter]');
  for (const choice of choices) {
    if (choice.onchange) return;
    if (choice.value === history.state?.postFilter) choice.checked = true;
    choice.onchange = () => remember({ postFilter: choice.value });
  }
}

function setupListFilter(doc: Document, kind: 'tag' | 'poem') {
  const input = doc.querySelector<HTMLInputElement>(`#${kind}-query`);
  if (!input || input.oninput) return;
  const clear = doc.querySelector<HTMLButtonElement>(`.${kind}-search button`)!;
  const count = doc.querySelector(`#${kind}-count`)!;
  const empty = doc.querySelector<HTMLElement>(`#no-${kind}s`)!;
  const key = kind === 'poem' ? 'poemQuery' : 'tagQuery';

  function normalize(text: string) {
    const folded = text.normalize('NFKC').trim().toLowerCase();
    // Readers often paste verse without the original punctuation or line breaks.
    return kind === 'poem' ? folded.replace(/[\s\p{P}]/gu, '') : folded;
  }

  const items = Array.from(doc.querySelectorAll<HTMLAnchorElement>(`#${kind}-list a`), link => {
    const title = kind === 'poem' ? link.querySelector('h2') : link.firstElementChild;
    const preview = kind === 'poem' ? link.querySelector('p')?.textContent : '';
    return { link, name: normalize(title?.textContent ?? ''), excerpt: normalize(preview ?? '') };
  });
  const query = () => normalize(input.value).replace(/^#\s*/, '');
  const filter = () => {
    const term = query();
    let found = 0;
    for (const { link, name, excerpt } of items) {
      const hidden = !name.includes(term) && !excerpt.includes(term);
      if (link.hidden !== hidden) link.hidden = hidden;
      if (!hidden) found++;
    }
    empty.hidden = found > 0;
    clear.hidden = input.value === '';
    count.textContent = term ? `${found} of ${items.length}` : String(items.length);
  };

  const saved = history.state?.[key];
  if (!input.value && typeof saved === 'string') input.value = saved;
  if (input.value) filter();
  const update = () => {
    filter();
    remember({ [key]: input.value });
  };
  input.oninput = update;
  clear.onclick = () => {
    input.value = '';
    update();
    input.focus();
  };
  input.onkeydown = event => {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Escape' && input.value) {
      event.preventDefault();
      clear.click();
    }
    const term = query();
    if (event.key === 'Enter' && term) {
      const matches = items.filter(tag => !tag.link.hidden);
      const candidates = matches.length === 1 ? matches : matches.filter(item => item.name === term);
      if (candidates.length === 1) candidates[0].link.click();
    }
  };
}

function mount(doc: Document) {
  setupPostFilter(doc);
  setupListFilter(doc, 'tag');
  setupListFilter(doc, 'poem');
}

// Restore the filtered grid before Astro applies the previous scroll position.
document.addEventListener('astro:before-swap', event => {
  const swap = event as TransitionBeforeSwapEvent;
  if (swap.navigationType === 'traverse') mount(swap.newDocument);
});
document.addEventListener('astro:page-load', () => mount(document));
