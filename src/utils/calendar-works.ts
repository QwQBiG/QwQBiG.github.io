export interface CalendarWork {
  date: string;
  kind: 'post' | 'poem';
  title: string;
  url: string;
  verse?: string;
}

/** The content index supplies visible works, newest first. */
export function calendarWorks(works: CalendarWork[]) {
  const anniversaries = new Map<string, CalendarWork[]>();
  for (const work of works) {
    const key = work.date.slice(5);
    const group = anniversaries.get(key) ?? [];
    group.push(work);
    anniversaries.set(key, group);
  }
  const verses = works.filter(work => work.kind === 'poem' && work.verse);

  function matches(iso: string) {
    const sameDay = anniversaries.get(iso.slice(5)) ?? [];
    const entries = sameDay.filter(work => work.date === iso);
    if (entries.length) return { source: 'exact', entries } as const;
    return { source: 'history', entries: sameDay.filter(work => work.date < iso) } as const;
  }

  function reading(iso: string) {
    const result = matches(iso);
    if (result.entries.length || !verses.length) return result;
    // A date gets the same excerpt on every visit, independent of time zone.
    const day = Date.parse(iso) / 86_400_000;
    const index = ((day % verses.length) + verses.length) % verses.length;
    return { source: 'verse', entries: [verses[index]] } as const;
  }

  return { matches, reading, latest: works[0]?.date };
}
