import { formatDisplayDate } from '../utils/date';
import type { TransitionBeforeSwapEvent } from 'astro:transitions/client';

interface SearchPost {
  title: string;
  description?: string;
  excerpt?: string;
  slug: string;
  collection: 'cs' | 'poetry';
  date: string;
  tags?: string[];
}

type SearchField = HTMLInputElement & {
  earlySearch?: { controller: AbortController; draft?: 'edited' | 'composing' } | null;
};

const entities: Record<string, string> = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };

function escapeHtml(text: string) {
  return text.replace(/[&<>"']/g, char => entities[char]);
}

// Every replacement occupies one UTF-16 unit, so matches also index the original text.
function foldAsciiWidth(text: string) {
  return text.replace(/[！-～]/g, char => String.fromCharCode(char.charCodeAt(0) - 0xfee0)).replace(/\u3000/g, ' ');
}

function highlight(text: string, pattern: RegExp) {
  let html = '';
  let end = 0;
  for (const match of foldAsciiWidth(text).matchAll(pattern)) {
    html += escapeHtml(text.slice(end, match.index));
    end = match.index + match[0].length;
    html += `<mark class="bg-primary/20 text-primary px-1 rounded">${escapeHtml(text.slice(match.index, end))}</mark>`;
  }
  return html + escapeHtml(text.slice(end));
}

function resultCard(post: SearchPost, pattern: RegExp, visibleTags: string[], preview?: string) {
  return `<a href="/${escapeHtml(post.collection)}/${escapeHtml(post.slug)}/" class="search-result-item block">
    <h3 class="search-result-title">${highlight(post.title, pattern)}</h3>
    ${preview ? `<p class="search-result-excerpt">${highlight(preview, pattern)}</p>` : ''}
    <div class="search-result-meta">
      <time datetime="${escapeHtml(post.date)}">${formatDisplayDate(new Date(post.date))}</time>
      ${visibleTags.length ? `<span>${visibleTags.map(tag => highlight(tag, pattern)).join(', ')}</span>` : ''}
    </div>
  </a>`;
}

function message(text: string) {
  return `<div class="text-center text-text-muted py-12">${text}</div>`;
}

function normalizeSearchText(text: string) {
  return foldAsciiWidth(text).trim().toLowerCase().replace(/\s+/g, ' ');
}

function indexPost(post: SearchPost) {
  const title = normalizeSearchText(post.title);
  const tags = (post.tags ?? []).map(normalizeSearchText);
  const description = normalizeSearchText(post.description ?? '');
  const excerpt = post.excerpt && normalizeSearchText(post.excerpt);
  const fields = [title, description, ...tags];
  if (excerpt) fields.push(excerpt);
  return { post, title, fields, tags, description, excerpt };
}

let posts: ReturnType<typeof indexPost>[] | undefined;
let pendingIndex: Promise<void> | undefined;

function requestIndex() {
  pendingIndex ??= fetch('/posts.json').then(async response => {
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const index = await response.json();
    if (!Array.isArray(index)) throw new Error('Invalid article index');
    posts = index.map(indexPost);
  }).finally(() => { pendingIndex = undefined; });
  return pendingIndex;
}

function rememberQuery(query: string) {
  try {
    if (history.state?.postSearchQuery !== query) {
      history.replaceState({ ...history.state, postSearchQuery: query }, '');
    }
  } catch {
    // Browsers may rate-limit history updates while typing. Search still works.
  }
}

export function initializePostSearch(input: HTMLInputElement, results: HTMLElement, restoreY = 0, composing = false) {
  const lifetime = new AbortController();
  const { signal } = lifetime;
  let failed = false;
  let frame: number | undefined;
  let renderedQuery: string | undefined;

  function render() {
    const query = normalizeSearchText(input.value);
    if (renderedQuery !== undefined && renderedQuery === query) return;
    renderedQuery = posts && !failed ? query : undefined;
    if (!query) {
      results.innerHTML = message('Type to search.');
    } else if (failed) {
      results.innerHTML = message('Couldn’t load the posts. <button type="button" class="underline">Try again</button>');
      results.querySelector('button')?.addEventListener('click', loadPosts, { once: true, signal });
    } else if (!posts) {
      results.innerHTML = message('Loading posts…');
    } else {
      const terms = [...new Set(query.split(' '))].sort((a, b) => b.length - a.length);
      const phrases = terms.length > 1 ? [query, ...terms] : terms;
      const alternatives = phrases.map(term => term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
      const pattern = new RegExp(`(${alternatives.join('|')})`, 'gi');
      const titleMatches: string[] = [];
      const phraseMatches: string[] = [];
      const otherMatches: string[] = [];
      for (const { post, title, fields, tags, description, excerpt } of posts) {
        if (!terms.every(term => fields.some(field => field.includes(term)))) continue;

        const originalTags = post.tags ?? [];
        const matchedTags = originalTags.filter((_, i) => terms.some(term => tags[i].includes(term)));
        const visibleTags = [...new Set([...matchedTags, ...originalTags])].slice(0, 3);
        const showExcerpt = excerpt && phrases.some(phrase => excerpt.includes(phrase) && !description.includes(phrase));
        const card = resultCard(post, pattern, visibleTags, showExcerpt ? post.excerpt : post.description);
        if (title === query) titleMatches.push(card);
        else if (terms.length === 1 || fields.some(field => field.includes(query))) phraseMatches.push(card);
        else otherMatches.push(card);
      }
      results.innerHTML = titleMatches.join('') + phraseMatches.join('') + otherMatches.join('') || message('No matching posts.');
    }
  }

  function scheduleRender() {
    if (signal.aborted || composing || frame !== undefined) return;
    frame = requestAnimationFrame(() => {
      frame = undefined;
      if (composing) return;
      render();
      // A reload or a traversal with a pending index can initially have no
      // scroll range. Restore only if the reader has not interacted meanwhile.
      if (restoreY && posts && input.ownerDocument === document && input.isConnected) {
        window.scrollTo({ top: restoreY, behavior: 'instant' });
        restoreY = 0;
      }
    });
  }

  async function loadPosts() {
    failed = false;
    scheduleRender();
    try { await requestIndex(); } catch { failed = true; }
    scheduleRender();
  }

  function updateQuery() {
    restoreY = 0;
    rememberQuery(input.value);
    scheduleRender();
  }

  if (restoreY && !posts) {
    const cancelRestore = () => { restoreY = 0; };
    for (const name of ['pointerdown', 'wheel', 'keydown']) {
      window.addEventListener(name, cancelRestore, { passive: true, once: true, signal });
    }
  } else {
    restoreY = 0;
  }

  input.addEventListener('compositionstart', () => { composing = true; }, { signal });
  input.addEventListener('compositionend', () => {
    composing = false;
    updateQuery();
  }, { signal });
  input.addEventListener('input', event => {
    if (!composing && !(event as InputEvent).isComposing) updateQuery();
  }, { signal });

  if (!posts) void loadPosts();
  else if (!composing) render();

  return () => {
    lifetime.abort();
    if (frame !== undefined) cancelAnimationFrame(frame);
  };
}

export function startPostSearch() {
  let active: HTMLInputElement | null = null;
  let dispose: (() => void) | undefined;

  function mount(doc: Document, saved: { postSearchQuery?: string; scrollY?: number } | null) {
    const input = doc.querySelector<SearchField>('#search-input');
    if (input === active) return;
    dispose?.();
    dispose = undefined;
    active = input;
    const results = doc.querySelector<HTMLElement>('#search-results');
    if (!input || !results) return;

    if (posts || pendingIndex) doc.querySelector('link[rel="preload"][href="/posts.json"]')?.remove();
    // The native field accepts edits before the deferred search script runs.
    // An emptied field and an unfinished IME candidate are both reader input.
    const draft = input.earlySearch?.draft;
    input.earlySearch?.controller.abort();
    input.earlySearch = null;
    const savedQuery = saved?.postSearchQuery;
    const restore = !draft && typeof savedQuery === 'string' && (!input.value || input.value === savedQuery);
    if (restore) input.value = savedQuery;
    else if ((draft || input.value) && draft !== 'composing') rememberQuery(input.value);
    dispose = initializePostSearch(input, results, restore && savedQuery ? saved?.scrollY : 0, draft === 'composing');
  }

  // On a history traversal Astro restores scrolling immediately after swapping
  // bodies. Rebuild cached results in the incoming document before that happens.
  document.addEventListener('astro:before-swap', event => {
    const swap = event as TransitionBeforeSwapEvent;
    mount(swap.newDocument, swap.navigationType === 'traverse' ? history.state : null);
  });
  const mountCurrent = () => mount(document, history.state);
  mountCurrent();
  document.addEventListener('astro:page-load', mountCurrent);
}
