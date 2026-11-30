import type { MarkdownHeading } from 'astro';

type Chapter = { heading: MarkdownHeading; sections: MarkdownHeading[] };

export function groupArticleHeadings(headings: MarkdownHeading[]): Chapter[] {
  // An article can have its own H1 above the real H2 chapters. Pick the
  // deepest level with at least two actual branches, not the first heading.
  const chapterDepth = headings.length >= 16 && [2, 1].find(depth =>
    headings.filter((heading, index) =>
      heading.depth === depth && headings[index + 1]?.depth > depth
    ).length >= 2
  );
  const chapters: Chapter[] = [];
  for (const heading of headings) {
    const previous = chapters.at(-1);
    if (chapterDepth && previous?.heading.depth === chapterDepth && heading.depth > chapterDepth) {
      previous.sections.push(heading);
    } else {
      chapters.push({ heading, sections: [] });
    }
  }
  return chapters;
}
