import { parseFragment, type DefaultTreeAdapterTypes } from 'parse5';
import { isThemeToken, syntaxClasses } from '../scripts/prism/prism-enhance.js';

type Element = DefaultTreeAdapterTypes.Element;
type Node = DefaultTreeAdapterTypes.Node;

function className(element: Element) {
  return element.attrs.find(attr => attr.name === 'class')?.value ?? '';
}

function tokenText(element: Element): string {
  let text = '';
  for (const child of element.childNodes) {
    if ('value' in child) text += child.value;
    else if ('tagName' in child) text += tokenText(child);
  }
  return text;
}

type Insertion = { at: number; html: string };

type CodeFacts = { breaks: number; open: boolean; colors: Insertion[] | null };

// Custom markup may own its own controls or layout. Only mark static Prism tokens.
function inspectTokens(element: Element, facts: CodeFacts, html: string): boolean {
  for (const child of element.childNodes) {
    if ('value' in child) {
      facts.breaks += child.value.match(/\n/g)?.length ?? 0;
      if (child.value) facts.open = !child.value.endsWith('\n');
    } else {
      if (!('tagName' in child) || child.tagName !== 'span' || child.attrs.length !== 1) return false;
      const classes = className(child).split(/\s+/);
      const startLine = facts.breaks;
      if (!classes.includes('token') || !inspectTokens(child, facts, html)) return false;
      if (!facts.colors || !classes.some(isThemeToken)) continue;
      if (startLine !== facts.breaks) {
        // The browser classifies each line of a split token separately.
        facts.colors = null;
        continue;
      }
      const additions = syntaxClasses(classes, tokenText(child));
      if (!additions.length) continue;
      const attr = child.sourceCodeLocation?.attrs?.class;
      if (!attr || !['"', "'"].includes(html[attr.endOffset - 1])) {
        facts.colors = null;
        continue;
      }
      facts.colors.push({ at: attr.endOffset - 1, html: ' ' + additions.join(' ') });
    }
  }
  return true;
}

export function markArticleCodeBlocks(html: string): string {
  if (!/<pre[\s>]/i.test(html)) return html;
  const insertions: Insertion[] = [];

  function mark(pre: Element) {
    const classes = className(pre);
    if (!/(?:^|\s)language-\S+/.test(classes) || classes.includes('mermaid') ||
        pre.childNodes.length !== 1) return;
    const code = pre.childNodes[0];
    if (!('tagName' in code) || code.tagName !== 'code' || className(code).includes('mermaid') ||
        code.attrs.some(attr => !['class', 'is:raw'].includes(attr.name)) ||
        pre.attrs.some(attr => !['class', 'data-language'].includes(attr.name))) return;

    const loc = code.sourceCodeLocation;
    if (!loc?.startTag || !loc.endTag) return;
    const facts: CodeFacts = { breaks: 0, open: false, colors: [] };
    if (!inspectTokens(code, facts, html)) return;
    if (facts.colors) {
      for (const color of facts.colors) insertions.push(color);
    }
    // A final newline terminates the preceding visible row, but contributes
    // an extra empty segment to the existing fold-button threshold.
    const visibleLines = facts.breaks + Number(facts.open);
    const spacer = visibleLines ? ` data-code-spacer="${'&#10;'.repeat(visibleLines)}"` : '';
    insertions.push(
      { at: loc.startTag.startOffset, html: `<div class="code-content"${spacer}>` },
      { at: loc.startTag.endOffset - 1, html: ` data-code-lines="${facts.breaks + 1}"${facts.colors ? ' data-code-syntax' : ''}` },
      { at: loc.endTag.endOffset, html: '</div>' },
    );
  }

  function visit(node: Node) {
    if ('tagName' in node) {
      if (node.namespaceURI !== 'http://www.w3.org/1999/xhtml' || node.tagName.includes('-') ||
          ['script', 'style', 'template', 'noscript'].includes(node.tagName)) return;
      if (node.tagName === 'pre') {
        mark(node);
        return;
      }
    }
    if ('childNodes' in node) node.childNodes.forEach(visit);
  }
  visit(parseFragment(html, { sourceCodeLocationInfo: true }));
  if (!insertions.length) return html;
  // Insert at source offsets to keep the author’s text, entities and Prism token boundaries intact.
  insertions.sort((a, b) => a.at - b.at);
  const pieces: string[] = [];
  let cursor = 0;
  for (const insertion of insertions) {
    pieces.push(html.slice(cursor, insertion.at), insertion.html);
    cursor = insertion.at;
  }
  return pieces.join('') + html.slice(cursor);
}
