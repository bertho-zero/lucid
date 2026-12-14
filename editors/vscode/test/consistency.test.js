// What the extension keeps in step with the compiler and the tree-sitter grammar:
// - its version, that of lucidc (Cargo.toml), in package.json and package-lock.json;
// - its keywords: each reserved word of lucidc (RESERVED, src/names.rs) and each word of the
//   tree-sitter grammar is coloured as a word of the language by the TextMate grammar, in a line
//   where the language uses it;
// - its roots: each root of lucidc (ROOTS, src/ast.rs) is coloured as a root before a member;
// - the schema of lucid.json that it contributes, the repository's, which its package holds.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const {readFileSync} = require('node:fs');
const {join, resolve} = require('node:path');
const textmate = require('vscode-textmate');
const oniguruma = require('vscode-oniguruma');

const here = resolve(__dirname, '..');
const root = resolve(here, '../..');
const read = path => readFileSync(path, 'utf8');

test('the version of lucidc', () => {
  const cargo = read(join(root, 'Cargo.toml')).match(/^version = "([^"]+)"/m)[1];
  assert.equal(JSON.parse(read(join(here, 'package.json'))).version, cargo, 'package.json');
  const lock = JSON.parse(read(join(here, 'package-lock.json')));
  assert.deepEqual([lock.version, lock.packages[''].version], [cargo, cargo], 'package-lock.json');
});

test('the schema of lucid.json', () => {
  const manifest = JSON.parse(read(join(here, 'package.json')));
  assert.deepEqual(manifest.contributes.jsonValidation, [{fileMatch: 'lucid.json', url: './schemas/lucid.schema.json'}]);
  assert.match(manifest.scripts['vscode:prepublish'], /node scripts\/schema\.mjs/);
  execFileSync(process.execPath, [join(here, 'scripts', 'schema.mjs')]);
  assert.equal(read(join(here, 'schemas', 'lucid.schema.json')), read(join(root, 'schemas', 'lucid.schema.json')));
});

// A line where the language uses each word.
const lines = {
  import: 'import { A } from "./a.luc";',
  from: 'import { A } from "./a.luc";',
  as: 'import { a as A } from .c;',
  use: 'use a from .c;',
  contract: 'contract Vault {',
  implements: 'contract Vault implements Sip010 {',
  struct: 'struct Point { x: uint }',
  type: 'type Memo = Buff<34>;',
  trait: 'trait feed {',
  clarity: 'clarity { (define-constant A u1) }',
  init: 'init {',
  test: 'test Vault {',
  property: 'property deposit_credits(amount: uint) {',
  invariant: 'invariant held {',
  assume: 'assume(amount > 0);',
  assert: 'assert(held);',
  const: 'const X = 1;',
  state: 'state x: uint = 0;',
  map: 'map m: Map<uint, uint>;',
  Map: 'map m: Map<uint, uint>;',
  token: 'token coin: Fungible<1_000>;',
  Fungible: 'token coin: Fungible<1_000>;',
  NonFungible: 'token art: NonFungible<uint>;',
  fn: 'public fn f(): uint { 1 }',
  public: 'public fn f(): uint { 1 }',
  private: 'private fn f(): uint { 1 }',
  readonly: 'readonly fn f(): uint { 1 }',
  let: 'let x = 1;',
  return: 'return ok(true);',
  require: 'require(a, err(1));',
  if: 'if a { 1 } else { 2 }',
  else: 'if a { 1 } else { 2 }',
  match: 'match o { some(v) => v, none => 0 }',
  some: 'match o { some(v) => v, none => 0 }',
  none: 'match o { some(v) => v, none => 0 }',
  ok: 'match r { ok(v) => v, err(e) => e }',
  err: 'match r { ok(v) => v, err(e) => e }',
  true: 'let t = true;',
  false: 'let f = false;',
  int: 'state x: int = 0;',
  uint: 'state x: uint = 0;',
  bool: 'state x: bool = true;',
  principal: 'state x: principal = tx.sender;',
  Buff: 'type T = Buff<34>;',
  Ascii: 'type T = Ascii<34>;',
  Utf8: 'type T = Utf8<34>;',
  List: 'type T = List<uint, 3>;',
  Result: 'type T = Result<uint, uint>;',
  Trait: 'type T = Trait<feed>;',
  restrict: 'restrict assets of owner with stx(1) { 1 }',
  assets: 'restrict assets of owner with stx(1) { 1 }',
  of: 'restrict assets of owner with stx(1) { 1 }',
  with: 'restrict assets of owner with stx(1) { 1 }',
  allow: '@allow(unwrap-panic)',
  name: '@name("total")',
  abi: '@abi(kebab)',
  kebab: '@abi(kebab)',
  from_consensus_buff: 'let d = from_consensus_buff<uint>(b);',
};
// The scopes of a word of the language.
const words = /^(keyword|storage|support\.type|support\.function|constant\.language|entity\.name\.function\.attribute|variable\.other\.property)\b/;

// The TextMate grammar, loaded once.
let loaded;
async function loadedGrammar() {
  if (loaded) return loaded;
  await oniguruma.loadWASM(readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm')).buffer);
  const registry = new textmate.Registry({
    onigLib: Promise.resolve({createOnigScanner: p => new oniguruma.OnigScanner(p), createOnigString: s => new oniguruma.OnigString(s)}),
    loadGrammar: async scope => {
      if (scope !== 'source.lucid') return null;
      const path = join(here, 'syntaxes', 'lucid.tmLanguage.json');
      return textmate.parseRawGrammar(read(path), path);
    },
  });
  loaded = await registry.loadGrammar('source.lucid');
  assert.ok(loaded);
  return loaded;
}

test('every root of lucidc is coloured as a root before a member', async () => {
  const ast = read(join(root, 'src', 'ast.rs'));
  const start = ast.indexOf('pub const ROOTS');
  const roots = [...ast.slice(start, ast.indexOf('];', start)).matchAll(/"([^"]+)"/g)].map(m => m[1]);
  assert.ok(roots.length >= 10, `ROOTS read from src/ast.rs: ${roots.length} roots`);
  const tm = await loadedGrammar();
  const uncoloured = [];
  for (const word of roots) {
    const line = `        let x = ${word}.member(1);`;
    const at = line.indexOf(word);
    const {tokens} = tm.tokenizeLine(line, textmate.INITIAL);
    const token = tokens.find(t => t.startIndex <= at && at < t.endIndex);
    if (!token?.scopes.includes('variable.language.root.lucid')) uncoloured.push(`${word}: ${token?.scopes.join(' ')}`);
  }
  assert.deepEqual(uncoloured, [], 'roots of lucidc that the TextMate grammar does not colour as roots');
  // `principal` is a type everywhere else.
  const {tokens} = tm.tokenizeLine('    readonly fn f(p: principal): principal? {', textmate.INITIAL);
  const types = tokens.filter(t => t.scopes.some(s => s.startsWith('support.type')));
  assert.equal(types.length, 2, 'principal stays a type in a signature');
});

test('every word of lucidc and of the tree-sitter grammar is coloured as one', async () => {
  // The reserved words of lucidc.
  const names = read(join(root, 'src', 'names.rs'));
  const start = names.indexOf('pub const RESERVED');
  const reserved = [...names.slice(start, names.indexOf('];', start)).matchAll(/"([^"]+)"/g)].map(m => m[1]);
  assert.ok(reserved.length > 30, `RESERVED read from src/names.rs: ${reserved.length} words`);
  // The words of the tree-sitter grammar, as its own consistency test reads them.
  const grammarWords = new Set();
  (function walk(rule) {
    if (Array.isArray(rule)) return rule.forEach(walk);
    if (!rule || typeof rule !== 'object' || rule.type === 'TOKEN' || rule.type === 'IMMEDIATE_TOKEN') return;
    if ((rule.type === 'STRING' || (rule.type === 'ALIAS' && !rule.named)) && /^[A-Za-z_][A-Za-z0-9_]*$/.test(rule.value)) grammarWords.add(rule.value);
    Object.values(rule).forEach(walk);
  })(JSON.parse(read(join(root, 'editors', 'tree-sitter-lucid', 'src', 'grammar.json'))).rules);
  const all = [...new Set([...reserved, ...grammarWords])].sort();
  assert.deepEqual(all.filter(w => !(w in lines)), [], 'words without a line in test/consistency.test.js: add one');

  const grammar = await loadedGrammar();
  const uncoloured = [];
  for (const word of all) {
    const line = lines[word];
    const at = line.search(new RegExp(`(?<![\\w])${word}(?![\\w])`));
    assert.ok(at >= 0, `${word}: not in its line`);
    const {tokens} = grammar.tokenizeLine(line, textmate.INITIAL);
    const token = tokens.find(t => t.startIndex <= at && at < t.endIndex);
    if (!token?.scopes.some(s => words.test(s))) uncoloured.push(`${word} in \`${line}\`: ${token?.scopes.join(' ')}`);
  }
  assert.deepEqual(uncoloured, [], 'words of the language that the TextMate grammar does not colour as such');
});
