// The code colours of the site, and the two grammars that feed them.
//
// One colour per concept, the same in both languages, so that a program and its Clarity read as one:
//   keyword   structure: contract, fn, let, if, match  |  define-public, define-map, let, begin, if
//   exit      leaves the function: require, return, ?, ??, x!, err(…)  |  asserts!, try!, unwrap!, unwrap-panic, err
//   function  definitions and calls: mint, token.mint, balance_of  |  mint, ft-mint?, map-set, map-get?
//   type      uint, principal, Result, Map, struct names  |  uint, principal, (response …)
//   literal   numbers, strings, true, none, ok(…), some(…)  |  u100, "s", true, none, ok, some
//   constant  OWNER, ERR_X, principals and contract ids  |  the same names, kept upper case by the naming rule
//   context   tx.sender, contract.caller, block.height  |  tx-sender, contract-caller, stacks-block-height
// Every colour reaches 4.5:1 or more on its code background.
//
// Clarity's grammar gives every built-in the same scope, and Lucid's gives `?` and `=>` the same one:
// both are patched in memory, never on disk, so that the exits get a scope of their own.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { REPO, SITE } from './paths.mjs';

// OKLCH -> sRGB hex (CSS Color 4 formulas), clamped to the gamut.
export function oklchToHex(l, c, h) {
  const a = c * Math.cos((h * Math.PI) / 180);
  const b = c * Math.sin((h * Math.PI) / 180);
  const l_ = l + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = l - 0.1055613458 * a - 0.0638541728 * b;
  const s_ = l - 0.0894841775 * a - 1.291485548 * b;
  const [L, M, S] = [l_ ** 3, m_ ** 3, s_ ** 3];
  const lin = [
    4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S,
    -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S,
    -0.0041960863 * L - 0.7034186147 * M + 1.707614701 * S,
  ];
  const gamma = x => (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055);
  return '#' + lin.map(x => Math.round(Math.min(1, Math.max(0, gamma(x))) * 255).toString(16).padStart(2, '0')).join('');
}

// [L, C, H] per concept. Light sits on the light code surface, dark on the night surface.
export const concepts = {
  light: {
    bg: [0.975, 0.008, 200], fg: [0.26, 0.03, 225], punct: [0.47, 0.02, 225], paren: [0.53, 0.015, 225],
    comment: [0.54, 0.02, 225], doc: [0.5, 0.05, 200],
    keyword: [0.43, 0.095, 192], exit: [0.52, 0.2, 22], fn: [0.47, 0.15, 258], type: [0.48, 0.16, 328],
    literal: [0.5, 0.14, 148], constant: [0.53, 0.12, 68], context: [0.43, 0.095, 192],
  },
  dark: {
    bg: [0.235, 0.03, 215], fg: [0.93, 0.01, 210], punct: [0.74, 0.015, 215], paren: [0.64, 0.015, 215],
    comment: [0.68, 0.02, 220], doc: [0.74, 0.04, 200],
    keyword: [0.83, 0.11, 183], exit: [0.75, 0.17, 22], fn: [0.8, 0.12, 252], type: [0.8, 0.13, 328],
    literal: [0.85, 0.14, 145], constant: [0.86, 0.12, 82], context: [0.83, 0.11, 183],
  },
};

function theme(name, type, k) {
  const x = Object.fromEntries(Object.entries(k).map(([n, v]) => [n, oklchToHex(...v)]));
  const rule = (scope, foreground, fontStyle) => ({ scope, settings: { foreground, ...(fontStyle ? { fontStyle } : {}) } });
  return {
    name, type, fg: x.fg, bg: x.bg,
    colors: { 'editor.background': x.bg, 'editor.foreground': x.fg },
    tokenColors: [
      rule(['punctuation', 'keyword.operator', 'meta.brace'], x.punct),
      rule(['punctuation.definition.string'], x.literal),
      rule(['punctuation.define-function', 'punctuation.built-in-function', 'punctuation.define-constant', 'punctuation.define-map',
        'punctuation.define-data-var', 'punctuation.define-fungible-token', 'punctuation.define-non-fungible-token', 'punctuation.let-function',
        'punctuation.let-var', 'punctuation.let-local-var', 'punctuation.get-set-func', 'punctuation.function-argument', 'punctuation.function-signature',
        'punctuation.user-function', 'punctuation.response', 'punctuation.some', 'punctuation.tuple', 'punctuation.list'], x.paren),
      rule(['comment', 'punctuation.definition.comment'], x.comment, 'italic'),
      rule(['comment.line.documentation'], x.doc),
      rule(['storage.type.class.doc'], x.type),
      rule(['variable.parameter.doc', 'variable.other.constant.doc', 'markup.underline.link'], x.fn),
      rule(['keyword', 'storage', 'storage.modifier', 'keyword.declaration', 'keyword.control', 'keyword.other',
        'keyword.declaration.let-function', 'keyword.control.structure'], x.keyword, 'bold'),
      rule(['keyword.control.return', 'keyword.operator.coalesce', 'keyword.control.exit'], x.exit, 'bold'),
      rule(['entity.name.function', 'support.function', 'keyword.declaration.built-in-function', 'keyword.control.clarity'], x.fn),
      rule(['entity.name.type', 'support.type', 'storage.type.primitive', 'entity.name.class'], x.type),
      rule(['string', 'constant.numeric', 'constant.language', 'support.function.constructor', 'markup.inline.raw'], x.literal),
      rule(['variable.other.constant', 'entity.name.constant-name', 'constant.other.principal', 'entity.name.namespace'], x.constant),
      rule(['variable.language', 'constant.language.clarity'], x.context, 'italic'),
      rule(['constant.language.ok-err', 'constant.language.some', 'constant.language.none', 'constant.language.bool',
        'constant.language.boolean'], x.literal),
      rule(['variable', 'variable.other', 'variable.parameter', 'entity.name.tag', 'support.variable'], x.fg),
      // Clarity writes a definition's name as `entity.name.…-name.clarity variable.other.clarity`: the outer scope decides.
      rule(['entity.name.constant-name variable.other'], x.constant),
      // Markdown, TOML, shell, JSON and Lua, which the guide also shows.
      rule(['markup.heading', 'entity.name.section'], x.keyword, 'bold'),
      rule(['support.type.property-name', 'entity.name.tag.toml', 'support.type.property-name.json'], x.fn),
    ],
  };
}

export const lucidLight = theme('lucid-light', 'light', concepts.light);
export const lucidDark = theme('lucid-dark', 'dark', concepts.dark);

const EXIT = 'keyword.control.exit';

// Lucid, from the repository (the grammar that the VS Code extension ships), with three scopes added:
// postfix `?` and `!` and the constructor `err(…)` as exits; `tx.sender` and its kin as context. The
// `?` of an optional type stays an operator: after a type (`uint?`, `Offer?`, `_?`, `Buff<34>?`,
// `{ … }?`), never after a value.
export function lucidGrammar() {
  const g = JSON.parse(readFileSync(join(REPO, 'editors/vscode/syntaxes/lucid.tmLanguage.json'), 'utf8'));
  g.repository.operators.patterns.unshift(
    { name: `${EXIT}.lucid`, match: '(?<=[\\w)\\]])(?<!\\b_)\\?(?!\\?)' },
    { name: `${EXIT}.lucid`, match: '(?<=[\\w)\\]])!(?!=)' },
  );
  // A type name with the `?` that makes it optional, read before the operators can take the `?`.
  const optional = { 2: { name: 'keyword.operator.optional.lucid' } };
  g.repository.types.patterns.unshift(
    { match: '(?<![.\\w`])\\b(int|uint|bool|principal)(\\?+)', captures: { 1: { name: 'support.type.primitive.lucid' }, ...optional } },
    { match: '(?<![.\\w`])\\b([A-Z][A-Za-z0-9]*[a-z][A-Za-z0-9]*)(\\?+)', captures: { 1: { name: 'entity.name.type.lucid' }, ...optional } },
  );
  const kw = g.repository.keywords.patterns;
  kw.splice(kw.findIndex(p => p.name === 'support.function.constructor.lucid'), 0,
    { name: `${EXIT}.lucid`, match: '(?<![.\\w`])\\berr\\b(?=\\s*\\()' });
  kw.unshift({ name: 'variable.language.context.lucid', match: '(?<![.\\w`])\\b(?:tx\\.(?:sender|sponsor)|contract\\.(?:caller|self)|block\\.(?:height|time|burn_height)|chain\\.id)\\b' });
  return { ...g, name: 'lucid', aliases: ['luc'] };
}

// Clarity: Shiki's grammar (from clarity.tmbundle, MIT; a copy in site/grammars/ with its notice), with the
// exits and the structural forms split out of the built-ins, `err` as an exit, and the upper-case
// names, which Lucid keeps as written, as constants.
export function clarityGrammar() {
  const g = JSON.parse(readFileSync(join(SITE, 'grammars/clarity.tmLanguage.json'), 'utf8'));
  const r = g.repository;
  r['built-in-func'].beginCaptures['2'] = {
    patterns: [
      // A capture is retokenized within its line: `^` and `$` would not anchor to it.
      { match: '(?<![-\\w])(?:asserts!|try!|unwrap!|unwrap-err!|unwrap-panic|unwrap-err-panic)(?![-\\w!?])', name: `${EXIT}.clarity` },
      { match: '(?<![-\\w])(?:begin|if|match)(?![-\\w!?])', name: 'keyword.control.structure.clarity' },
      { match: '.+', name: 'keyword.declaration.built-in-function.clarity' },
    ],
  };
  const walk = (node, fn) => { if (node && typeof node === 'object') { fn(node); for (const v of Object.values(node)) walk(v, fn); } };
  walk(r, n => {
    for (const caps of [n.captures, n.beginCaptures]) {
      if (!caps) continue;
      for (const [k, c] of Object.entries(caps))
        if (c?.name === 'constant.language.ok-err.clarity')
          caps[k] = { patterns: [{ match: '\\berr\\b', name: `${EXIT}.clarity` }, { match: '.+', name: 'constant.language.ok-err.clarity' }] };
    }
  });
  // Upper-case names wherever an expression may stand (Clarity's grammar leaves names unscoped).
  const constant = { match: '(?<![\\w-])[A-Z][A-Z0-9_]*(?![\\w-])', name: 'variable.other.constant.clarity' };
  walk(r, n => { if (Array.isArray(n.patterns) && n !== r['built-in-func'].beginCaptures['2']) n.patterns.push(constant); });
  return { ...g, name: 'clarity' };
}
