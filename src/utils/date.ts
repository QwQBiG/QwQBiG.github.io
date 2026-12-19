const displayDate = new Intl.DateTimeFormat('en-US', {
  timeZone: 'Asia/Shanghai',
  year: 'numeric',
  month: 'short',
  day: 'numeric',
});

export function formatDisplayDate(date: Date): string {
  return displayDate.format(date);
}

export function formatDate(date: Date): string {
  return date.toLocaleDateString('zh-CN', {
    timeZone: 'Asia/Shanghai',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  }).replace(/\//g, '-');
}

export function formatDateTime(date: Date): string {
  return date.toLocaleString('en-US', {
    timeZone: 'Asia/Shanghai',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function getYear(date: Date): number {
  return Number(new Intl.DateTimeFormat('en', { year: 'numeric', timeZone: 'Asia/Shanghai' }).format(date));
}

export function groupByYear<T extends { data: { date: Date } }>(items: T[]): Map<number, T[]> {
  const groups = new Map<number, T[]>();
  
  items.forEach((item) => {
    const year = getYear(item.data.date);
    if (!groups.has(year)) {
      groups.set(year, []);
    }
    groups.get(year)!.push(item);
  });
  
  // Sort years in descending order
  return new Map([...groups.entries()].sort((a, b) => b[0] - a[0]));
}

const monthName = new Intl.DateTimeFormat('en-US', { timeZone: 'Asia/Shanghai', month: 'long' });

/** Preserve the content index order, including ties within a publication day. */
export function archiveMonths<T extends { data: { date: Date } }>(items: readonly T[]) {
  const groups = new Map<string, { name: string; count: number; days: Map<string, T[]> }>();
  for (const item of items) {
    const date = formatDate(item.data.date);
    const key = date.slice(0, 7);
    let month = groups.get(key);
    if (!month) {
      month = { name: monthName.format(item.data.date), count: 0, days: new Map() };
      groups.set(key, month);
    }
    const entries = month.days.get(date);
    if (entries) entries.push(item);
    else month.days.set(date, [item]);
    month.count++;
  }
  return groups;
}
