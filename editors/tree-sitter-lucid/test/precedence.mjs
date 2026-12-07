// The precedence of the operators against the parser of lucidc (v0.14, group B).
//
// test/precedence.txt gives expressions and their trees, every operator in parentheses; the
// parser of lucidc checks it in its Rust tests (src/parser.rs,
// `the_precedence_of_the_grammar_is_that_of_the_parser`), and this script checks that the
// tree-sitter grammar builds the same trees: one `tree-sitter parse --xml` of a file that returns
// each expression from a function of its own. An expression that lucidc refuses (`-a ** b`) is
// left out: the grammar is permissive where lucidc refuses, as test/repository.mjs explains.
// Usage: node test/precedence.mjs
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {binary, environment} from '../cli.mjs';

const here = resolve(import.meta.dirname, '..');
const lines = readFileSync(join(here, 'test', 'precedence.txt'), 'utf8').split('\n')
  .filter(l => l && !l.startsWith('#'))
  .map(l => l.split(' => '));
const cases = lines.filter(([, tree]) => tree !== 'refused');
assert.ok(cases.length > 30, `${cases.length} expressions read`);

const work = mkdtempSync(join(tmpdir(), 'lucid-precedence-'));
try {
  const file = join(work, 'Precedence.luc');
  const functions = cases.map(([expr], i) => `    readonly fn f${i}(): uint { return ${expr}; }`);
  writeFileSync(file, `contract Precedence {\n${functions.join('\n')}\n}\n`);
  const run = spawnSync(binary, ['parse', '--xml', file], {cwd: here, env: environment, encoding: 'utf8'});
  if (run.error) throw run.error;
  assert.equal(run.status, 0, run.stderr + run.stdout);

  // The XML of tree-sitter: elements, with their `field`, and the text of the anonymous tokens.
  const unescape = text => text.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&');
  const root = {name: 'root', children: []};
  const stack = [root];
  for (const [, close, name, attributes, selfClosing, text] of run.stdout.matchAll(/<(\/?)([\w?]+)([^>]*?)(\/?)>|([^<]+)/g)) {
    if (text !== undefined) {
      const token = text.trim();
      if (token) stack.at(-1).children.push(unescape(token));
    } else if (close) {
      stack.pop();
    } else if (!name.startsWith('?')) {
      const element = {name, field: /field="(\w+)"/.exec(attributes)?.[1], children: []};
      stack.at(-1).children.push(element);
      if (!selfClosing) stack.push(element);
    }
  }
  const elements = node => node.children.filter(c => typeof c === 'object');
  const texts = node => node.children.filter(c => typeof c === 'string');
  const grouped = node => {
    switch (node.name) {
      case 'binary_expression':
      case 'coalesce_expression': {
        const [left, right] = elements(node);
        return `(${grouped(left)} ${texts(node).join('')} ${grouped(right)})`;
      }
      case 'unary_expression': {
        const [operand] = elements(node);
        const [operator] = texts(node);
        return operator === '-' && operand.name === 'integer' ? `-${texts(operand).join('')}` : `(${operator}${grouped(operand)})`;
      }
      case 'parenthesized_expression':
        return grouped(elements(node)[0]);
      case 'identifier':
      case 'integer':
        return texts(node).join('');
      default:
        throw new Error(`unexpected node ${node.name}`);
    }
  };
  const returns = [];
  (function walk(node) {
    if (node.name === 'return_statement') returns.push(elements(node).find(e => e.field === 'value'));
    elements(node).forEach(walk);
  })(root);
  assert.equal(returns.length, cases.length, 'one return per expression');
  cases.forEach(([expr, tree], i) => assert.equal(grouped(returns[i]), tree, expr));
  console.log(`precedence: ${cases.length} expressions grouped as by lucidc (and ${lines.length - cases.length} that lucidc refuses, left out)`);
} finally {
  rmSync(work, {recursive: true, force: true});
}
