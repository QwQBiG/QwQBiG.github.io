// The order preserves the theme's existing choice for overlapping keywords.
function categoryMap(groups) {
  const result = new Map();
  for (const [category, values] of groups) {
    for (const value of values.split(' ')) {
      if (!result.has(value)) result.set(value, category);
    }
  }
  return result;
}

const keywords = categoryMap([
  ['access', 'public private protected internal'],
  ['modifier', 'static readonly const final abstract virtual override sealed volatile transient synchronized native strictfp inline explicit implicit extern mutable'],
  ['async', 'async await yield Task Promise Future'],
  ['declaration', 'var let const function class interface enum struct fn def type impl mod pub crate use namespace template typename concept requires'],
  ['module', 'import export from module require package include using extern crate mod use as'],
  ['control', 'if else switch case default break continue for while do loop match goto return'],
  ['exception', 'try catch finally throw throws except raise panic unwrap expect'],
  ['type-check', 'typeof instanceof in of as is new this super self Self where dyn impl'],
  ['rust-specific', 'mut ref box move unsafe trait impl dyn macro derive'],
  ['cpp-specific', 'auto decltype constexpr consteval constinit co_await co_return co_yield friend noexcept static_cast dynamic_cast reinterpret_cast const_cast'],
  ['java-specific', 'extends implements instanceof strictfp assert native transient volatile synchronized finally'],
  ['python-specific', 'lambda with pass assert del global nonlocal raise except finally from import as in is not or and'],
]);

const operators = categoryMap([
  ['arrow', '=> -> <- ::'],
  ['arithmetic', '+ - * / %'],
  ['comparison', '== != < > <= >= === !=='],
  ['logical', '&& || !'],
  ['bitwise', '& | ^ ~ << >> >>>'],
]);

const classNames = categoryMap([
  ['rust-generic', 'Result Option Vec String Box Rc Arc RefCell'],
  ['cpp-std', 'std vector string map set unique_ptr shared_ptr'],
  ['java-std', 'System String Integer Object Class'],
]);

const classifiers = new Map([
  ['keyword', value => keywords.get(value)],
  ['operator', value => operators.get(value) ?? (value.endsWith('=') ? 'assignment' : undefined)],
  ['function', value => /^[A-Z]/.test(value) ? 'constructor' : 'call'],
  ['class-name', value => classNames.get(value)],
  ['boolean', () => 'boolean-value'],
  ['null', () => 'null-value'],
]);

export function isThemeToken(name) {
  return classifiers.has(name);
}

// Shared by the static article renderer and custom or re-highlighted code in the browser.
export function syntaxClasses(classes, text) {
  const additions = [];
  const value = text.trim();
  for (const name of classes) {
    const classify = classifiers.get(name);
    if (!classify) continue;
    const category = classify(value);
    if (category && !classes.includes(category) && !additions.includes(category)) additions.push(category);
  }
  return additions;
}

const tokenSelector = Array.from(classifiers.keys(), name => '.token.' + name).join(', ');

export function enhanceSyntaxHighlighting(code) {
  for (const token of code.querySelectorAll(tokenSelector)) {
    const additions = syntaxClasses(Array.from(token.classList), token.textContent);
    if (additions.length) token.classList.add(...additions);
  }
}
