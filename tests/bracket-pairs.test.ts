import assert from 'node:assert/strict';
import { test } from 'node:test';
import { decorateBrackets } from '../src/scripts/prism/prism-rainbow-brackets.js';

test('bracket decoration pairs across tokens, preserving mismatches and limiting click updates to the selected pair', t => {
  const brackets: any[] = [];
  const handlers: Function[] = [];
  let classWrites = 0;
  let walks = 0;
  function span() {
    const classes = new Set<string>();
    const element = {
      classes, dataset: {}, className: '', textContent: '',
      classList: {
        add(...names: string[]) { classWrites++; for (const name of names) classes.add(name); },
        remove(...names: string[]) { classWrites++; for (const name of names) classes.delete(name); },
      },
      closest() { return element; },
    };
    brackets.push(element);
    return element;
  }
  function text(data: string, ...contexts: string[]) {
    const ancestors = contexts.map(context => ({
      matches: (selector: string) => selector.split(', ').includes(context),
    }));
    return {
      data,
      parentElement: { closest: (selector: string) => ancestors.find(el => el.matches(selector)) },
      replaceWith(replacement: any) { this.data = replacement.textContent; },
    };
  }
  // The mismatched sequence ([)] keeps pairing independently per delimiter type.
  // Quotes inside an interpolation are literal again, even with a real expression outside them.
  const nodes = [
    text('123()', '.line-number'), text('fn ('), text("')'", '.token.char'),
    text('// }', '.token.comment'), text('[', '.token.interpolation', '.token.string'),
    text('"]"', '.token.string', '.token.interpolation'), text('/[)]/', '.token.regex'), text(')x] }{'),
  ];
  const source = nodes.map(n => n.data);
  Object.defineProperty(globalThis, 'NodeFilter', { configurable: true, value: { SHOW_TEXT: 4 } });
  t.after(() => Reflect.deleteProperty(globalThis, 'NodeFilter'));
  const code = {
    ownerDocument: {
      createTreeWalker() {
        walks++;
        const it = nodes.values();
        return { nextNode: () => it.next().value ?? null };
      },
      createDocumentFragment: () => ({
        textContent: '',
        append(value: string | { textContent: string }) { this.textContent += typeof value === 'string' ? value : value.textContent; },
      }),
      createElement: span,
    },
    addEventListener(type: string, handler: Function) { assert.equal(type, 'click'); handlers.push(handler); },
  };
  decorateBrackets(code);
  decorateBrackets(code);
  assert.equal(walks, 1);
  assert.equal(handlers.length, 1);
  assert.deepEqual(nodes.map(n => n.data), source);
  assert.deepEqual(brackets.map(b => b.dataset.bracket), ['(', '[', ')', ']', '}', '{']);
  assert.deepEqual(brackets.map(b => [...b.classes]), [
    ['rainbow-bracket-level-1'], ['rainbow-bracket-level-2'],
    ['rainbow-bracket-level-1'], ['rainbow-bracket-level-2'],
    ['rainbow-bracket-unmatched'], ['rainbow-bracket-level-1', 'rainbow-bracket-unmatched'],
  ]);
  function click(index: number) {
    classWrites = 0;
    handlers[0]({ target: brackets[index], stopPropagation() {} });
    assert.ok(classWrites <= 4);
    return brackets.flatMap((b, i) => b.classes.has('bracket-match-highlight') ? [i] : []);
  }
  assert.deepEqual(click(3), [1, 3]);
  assert.deepEqual(click(0), [0, 2]);
  assert.deepEqual(click(5), [5]);
  assert.ok(brackets[5].classes.has('bracket-unmatched'));
});

test('only bare, single-bracket punctuation tokens in the line itself are reused', t => {
  function token(overrides = {}) {
    const classes = new Set<string>();
    return {
      localName: 'span', className: 'token punctuation', attributes: [{}], childNodes: [{}],
      parentElement: { className: 'line-content' }, dataset: {}, classes,
      classList: { add: (name: string) => classes.add(name) }, closest: () => null,
      ...overrides,
    };
  }
  const parents = [
    token(), token({ parentElement: { className: 'token interpolation' } }),
    token({ attributes: [{}, {}] }), token({ childNodes: [{}, {}] }),
    token({ localName: 'a' }), token({ className: 'token punctuation special' }),
  ];
  const characters = ['(', ')', '[', ']', '{', '}'];
  const replacements = new Map<number, any>();
  const nodes = parents.map((parentElement, i) => ({
    data: characters[i], parentElement, replaceWith: (span: any) => replacements.set(i, span),
  }));
  const iterator = nodes.values();
  Object.defineProperty(globalThis, 'NodeFilter', { configurable: true, value: { SHOW_TEXT: 4 } });
  t.after(() => Reflect.deleteProperty(globalThis, 'NodeFilter'));
  decorateBrackets({
    ownerDocument: {
      createTreeWalker: () => ({ nextNode: () => iterator.next().value ?? null }),
      createElement: () => token(),
    },
    addEventListener() {},
  });
  assert.ok(parents[0].classes.has('rainbow-bracket'));
  assert.ok(parents[0].classes.has('rainbow-bracket-level-1'));
  assert.deepEqual(parents[0].dataset, { bracket: '(' });
  assert.deepEqual([...replacements.keys()], [1, 2, 3, 4, 5]);
  assert.deepEqual([...replacements.values()].map(span => span.textContent), characters.slice(1));
});
