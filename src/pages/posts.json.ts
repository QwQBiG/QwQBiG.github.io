import type { APIRoute } from 'astro';
import { formatDate } from '../utils/date';
import { loadContent } from '../utils/load-content';
import { getPostTags, getSearchPreview } from '../utils/content';

export const GET: APIRoute = async () => {
  const { posts: allPosts, series } = await loadContent();
  // Only public series indexes can contribute titles to search.
  const seriesBySlug = new Map<string, string[]>();
  for (const group of series) {
    for (const member of group.posts) {
      const names = seriesBySlug.get(member.slug) ?? [];
      if (!names.includes(group.title)) names.push(group.title);
      seriesBySlug.set(member.slug, names);
    }
  }

  const posts = allPosts.map(post => ({
    title: post.data.title,
    ...getSearchPreview(post),
    slug: post.slug,
    collection: post.collection,
    date: formatDate(post.data.date),
    tags: getPostTags(post),
    series: post.collection === 'cs' ? seriesBySlug.get(post.slug) : undefined,
  }));
  
  return new Response(JSON.stringify(posts), {
    headers: {
      'Content-Type': 'application/json',
    },
  });
};
