import type { TransitionBeforeSwapEvent } from 'astro:transitions/client';

function remember(filter: { postFilter: string } | { tagQuery: string }) {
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

function setupTags(doc: Document) {
  const input = doc.querySelector<HTMLInputElement>('#tag-query');
  if (!input || input.oninput) return;
  const clear = doc.querySelector<HTMLButtonElement>('.tag-search button')!;
  const count = doc.querySelector('#tag-count')!;
  const empty = doc.querySelector<HTMLElement>('#no-tags')!;
  const normalize = (text: string) => text.normalize('NFKC').trim().toLowerCase();
  const tags = Array.from(doc.querySelectorAll<HTMLAnchorElement>('#tag-list a'), link => ({
    link, name: normalize(link.firstElementChild!.textContent!),
  }));

  const query = () => normalize(input.value).replace(/^#\s*/, '');
  const filter = () => {
    const term = query();
    let found = 0;
    for (const { link, name } of tags) {
      link.hidden = !name.includes(term);
      if (!link.hidden) found++;
    }
    empty.hidden = found > 0;
    clear.hidden = input.value === '';
    count.textContent = term ? `${found} of ${tags.length}` : String(tags.length);
  };

  if (!input.value && typeof history.state?.tagQuery === 'string') input.value = history.state.tagQuery;
  filter();
  const update = () => {
    filter();
    remember({ tagQuery: input.value });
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
      const matches = tags.filter(tag => !tag.link.hidden);
      const target = matches.length === 1 ? matches[0] : matches.find(tag => tag.name === term);
      target?.link.click();
    }
  };
}

function mount(doc: Document) {
  setupPostFilter(doc);
  setupTags(doc);
}

// Restore the filtered grid before Astro applies the previous scroll position.
document.addEventListener('astro:before-swap', event => {
  const swap = event as TransitionBeforeSwapEvent;
  if (swap.navigationType === 'traverse') mount(swap.newDocument);
});
document.addEventListener('astro:page-load', () => mount(document));
