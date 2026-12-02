import { getEntry } from 'astro:content';
import { isVisible, type Post } from '../utils/content';

function visibleEntry<T extends Post>(entry: T | undefined): T | undefined {
  return entry && isVisible(entry) ? entry : undefined;
}

export async function loadDesk() {
  const [poemEntry, circuitEntry, appEntry] = await Promise.all([
    getEntry('poetry', 'posts/folder-02/st021_儿时的纸船'),
    getEntry('cs', 'posts/embeddedseries/q26han01'),
    getEntry('cs', 'posts/xiangece'),
  ]);
  const poem = visibleEntry(poemEntry);
  const circuit = visibleEntry(circuitEntry);
  const app = visibleEntry(appEntry);
  const works = [
    { id: 'poetry', label: 'Poetry', object: 'Paper boat', entry: poem },
    { id: 'circuit', label: 'Circuit', object: 'ESP32', entry: circuit },
    { id: 'app', label: 'App', object: '弦歌册', entry: app },
  ].filter(work => work.entry);

  return { poem, circuit, app, works };
}

export type AboutDesk = Awaited<ReturnType<typeof loadDesk>>;
