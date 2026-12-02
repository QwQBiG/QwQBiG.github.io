import { compareByDate, getPostUrl, isSeriesEntry, isVisible, type Post } from './content.ts';
import { formatDate } from './date.ts';

export interface AboutEntry {
  type: Post['collection'];
  /** Calendar days since January 1 in the blog's time zone. */
  day: number;
  url: string;
  title: string;
  date: Date;
  excerpt?: string;
}

export interface AboutYear {
  year: number;
  entries: AboutEntry[];
}

/** Fill discs from the oldest end of the newest-first publication list. */
export function getAboutDiscs<T extends { year: number }>(years: readonly T[]): T[][] {
  const yearsPerDisc = 6;
  const discs: T[][] = [];
  for (let end = years.length; end > 0; end -= yearsPerDisc) {
    discs.push(years.slice(Math.max(0, end - yearsPerDisc), end));
  }
  return discs.reverse();
}

export function getAboutYears(posts: readonly Post[]): AboutYear[] {
  const visible = posts.filter(post => isVisible(post) && !(post.collection === 'cs' && isSeriesEntry(post)));
  const years = new Map<number, AboutYear>();

  for (const post of visible.sort(compareByDate)) {
    const { date, title } = post.data;
    const [year, month, day] = formatDate(date).split('-').map(Number);
    const elapsed = Date.UTC(year, month - 1, day) - Date.UTC(year, 0, 1);
    let group = years.get(year);
    if (!group) {
      group = { year, entries: [] };
      years.set(year, group);
    }
    group.entries.push({
      type: post.collection,
      day: elapsed / 86_400_000,
      url: getPostUrl(post),
      title,
      date,
      excerpt: post.collection === 'poetry' ? post.data.excerpt?.trim() || undefined : undefined,
    });
  }

  return [...years.values()];
}
