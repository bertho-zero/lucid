// What the grammar must keep in step with the compiler (v0.14, step 14a-2):
// - its version, that of lucidc (Cargo.toml), in package.json, package-lock.json and tree-sitter.json;
// - its keywords: each reserved word of lucidc (RESERVED, src/names.rs) is a word of the grammar,
//   and each word of the grammar is highlighted (queries/highlights.scm);
// - its roots: the roots of lucidc (ROOTS, src/ast.rs) are those highlighted before a member.
// Usage: node test/consistency.mjs
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join, resolve} from 'node:path';

const here = resolve(import.meta.dirname, '..');
const root = resolve(here, '../..');
const read = path => readFileSync(path, 'utf8');

// The versions.
const cargo = read(join(root, 'Cargo.toml')).match(/^version = "([^"]+)"/m)[1];
assert.equal(JSON.parse(read(join(here, 'package.json'))).version, cargo, 'package.json: the version of Cargo.toml');
assert.equal(JSON.parse(read(join(here, 'tree-sitter.json'))).metadata.version, cargo, 'tree-sitter.json: the version of Cargo.toml');
const lock = JSON.parse(read(join(here, 'package-lock.json')));
assert.deepEqual([lock.version, lock.packages[''].version], [cargo, cargo], 'package-lock.json: the version of Cargo.toml');

// The words of the grammar: its strings that are words, and the words its aliases give; not the
// parts of a token (the `u` of `u"…"`).
const words = new Set();
(function walk(rule) {
  if (Array.isArray(rule)) return rule.forEach(walk);
  if (!rule || typeof rule !== 'object' || rule.type === 'TOKEN' || rule.type === 'IMMEDIATE_TOKEN') return;
  if (rule.type === 'STRING' && /^[A-Za-z_][A-Za-z0-9_]*$/.test(rule.value)) words.add(rule.value);
  if (rule.type === 'ALIAS' && !rule.named && /^[A-Za-z_][A-Za-z0-9_]*$/.test(rule.value)) words.add(rule.value);
  Object.values(rule).forEach(walk);
})(JSON.parse(read(join(here, 'src', 'grammar.json'))).rules);

// The reserved words of lucidc.
const names = read(join(root, 'src', 'names.rs'));
const reserved = names.slice(names.indexOf('pub const RESERVED'), names.indexOf('];', names.indexOf('pub const RESERVED')));
const lucid = [...reserved.matchAll(/"([^"]+)"/g)].map(m => m[1]);
assert.ok(lucid.length > 30, `RESERVED read from src/names.rs: ${lucid.length} words`);
// Reserved, but no longer a form of the language: `use … from` is refused since v0.12.
const retired = ['use'];
const missing = lucid.filter(w => !words.has(w) && !retired.includes(w));
assert.deepEqual(missing, [], 'reserved words of lucidc that the grammar does not know');

// Each word of the grammar is highlighted: named in highlights.scm between double quotes, or the
// content of a node that it captures (`none`, `true`, `false`, the visibility, the base types).
const highlights = read(join(here, 'queries', 'highlights.scm'));
const quoted = new Set([...highlights.matchAll(/"([A-Za-z_][A-Za-z0-9_]*)"/g)].map(m => m[1]));
const captured = {
  none: '(none)',
  true: '(boolean)',
  false: '(boolean)',
  public: '(visibility)',
  private: '(visibility)',
  readonly: '(visibility)',
  int: '(primitive_type)',
  uint: '(primitive_type)',
  bool: '(primitive_type)',
  principal: '(primitive_type)',
};
const unhighlighted = [...words].filter(w => !quoted.has(w) && !(captured[w] && highlights.includes(captured[w])));
assert.deepEqual(unhighlighted.sort(), [], 'words of the grammar that queries/highlights.scm does not highlight');

// The roots of lucidc (ROOTS, src/ast.rs), highlighted as roots before a member: the `#any-of?` of
// queries/highlights.scm names exactly them.
const ast = read(join(root, 'src', 'ast.rs'));
const rootsAt = ast.indexOf('pub const ROOTS');
const roots = [...ast.slice(rootsAt, ast.indexOf('];', rootsAt)).matchAll(/"([^"]+)"/g)].map(m => m[1]);
assert.ok(roots.length >= 10, `ROOTS read from src/ast.rs: ${roots.length} roots`);
const builtin = /#any-of\? @variable\.builtin((?: "[^"]+")+)\)/.exec(highlights);
assert.ok(builtin, 'queries/highlights.scm: the `#any-of?` of the roots');
const highlighted = [...builtin[1].matchAll(/"([^"]+)"/g)].map(m => m[1]);
assert.deepEqual([...highlighted].sort(), [...roots].sort(), 'the roots of queries/highlights.scm are ROOTS of src/ast.rs');

console.log(`consistency: version ${cargo} · ${lucid.length} reserved words of lucidc in the grammar (but ${retired.join(', ')}) · ${words.size} words of the grammar, each highlighted · ${roots.length} roots highlighted`);
