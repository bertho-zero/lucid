// The pairs of « What Lucid adds », on the page Why Lucid: a Lucid form, and the Clarity that the
// compiler writes for it. Only the Lucid column is typed here. lib/sync.mjs compiles every form
// with lucidc, each in a function that gives it its context, and takes the Clarity column from the
// output: a form that does not compile, or whose Clarity is not one form where it is expected,
// fails the build. lucidc has Clarinet 4.2.0 validate the contract, as for any build.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { LUCIDC } from './paths.mjs';

// What the forms use: an error constant, a state variable and a map.
const CONTEXT = ['const ERR = err(1);', 'state total: uint = 0;', 'map m: Map<uint, uint>;'];

// A statement (ending with `;`) runs before `return ok(true);`; an expression is returned, inside
// `ok(…)` when the function returns a Result. A declaration (`decl`) is one of the contract.
export const PAIRS = [
  { lucid: 'require(c, ERR);', fn: '(c: bool): Result<bool, uint>' },
  { lucid: 'x?', fn: '(x: Result<uint, uint>): Result<uint, uint>' },
  { lucid: 'x ?? return ERR', fn: '(x: uint?): Result<uint, uint>' },
  { lucid: 'm[k] ?? 0', fn: '(k: uint): uint' },
  { lucid: 'm[k] = v;', fn: '(k: uint, v: uint): Result<bool, uint>' },
  { lucid: 'total += amount;', fn: '(amount: uint): Result<bool, uint>' },
  { lucid: 'state last_id: uint = 0;', decl: true },
];

// The contract: the declarations of the pairs first, in order, then the context, then one private
// function per other pair, pair_1, pair_2…
export function pairsContract() {
  const decls = PAIRS.filter(p => p.decl).map(p => `    ${p.lucid}`);
  const fns = PAIRS.filter(p => !p.decl).map((p, i) => {
    const body = p.lucid.endsWith(';') ? `${p.lucid}\n        return ok(true);`
      : /\):\s*Result</.test(p.fn) ? `return ok(${p.lucid});` : `return ${p.lucid};`;
    return `    private fn pair_${i + 1}${p.fn} {\n        ${body}\n    }`;
  });
  return `@allow(unused-private)\ncontract Pairs {\n${[...decls, ...CONTEXT.map(c => `    ${c}`)].join('\n')}\n\n${fns.join('\n\n')}\n}\n`;
}

// The top-level forms of Clarity, or the children of one form, as text.
function split(text) {
  const out = [];
  let depth = 0, start = -1;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (ch === ';' && text[i + 1] === ';') { i = text.indexOf('\n', i); if (i < 0) break; continue; }
    if (ch === '"') { if (depth === 0 && start < 0) start = i; i++; while (i < text.length && text[i] !== '"') i += text[i] === '\\' ? 2 : 1; continue; }
    if (ch === '(') { if (depth === 0) start = i; depth++; }
    else if (ch === ')') { depth--; if (depth === 0) { out.push(text.slice(start, i + 1)); start = -1; } }
    else if (depth === 0 && !/\s/.test(ch) && start < 0) start = i;
    else if (depth === 0 && /\s/.test(ch) && start >= 0) { out.push(text.slice(start, i)); start = -1; }
  }
  if (start >= 0 && depth === 0) out.push(text.slice(start));
  return out;
}
const children = form => split(form.slice(1, -1));
const flat = form => form.replace(/\s+/g, ' ').replace(/\( /g, '(').replace(/ \)/g, ')');

// The Clarity of each pair, from the output of lucidc.
export function clarityOfPairs(clarity) {
  const top = split(clarity);
  const decls = PAIRS.filter(p => p.decl);
  const fail = (p, why) => { throw new Error(`site: the pair « ${p.lucid} » of lib/pairs.mjs: ${why}\n${clarity}`); };
  let fn = 0;
  return PAIRS.map((p, at) => {
    if (p.decl) {
      const form = top[decls.indexOf(p)];
      if (!form?.startsWith('(define-')) fail(p, 'its declaration is not where the contract puts it');
      return { lucid: p.lucid, clarity: flat(form) };
    }
    fn++;
    const def = top.find(f => f.startsWith(`(define-private (pair-${fn} `) || f.startsWith(`(define-private (pair-${fn})`));
    if (!def) fail(p, `no function pair-${fn} in the output`);
    const parts = children(def);
    if (parts.length !== 3) fail(p, 'its function has more than one body');
    let body = parts[2];
    const inner = body.startsWith('(') ? children(body) : [];
    if (inner[0] === 'begin') {
      if (inner.length !== 3 || inner[2] !== '(ok true)') fail(p, 'the statement became more than one form');
      body = inner[1];
    } else if (inner[0] === 'ok') {
      if (inner.length !== 2) fail(p, 'unexpected result');
      body = inner[1];
    }
    return { lucid: p.lucid, clarity: flat(body) };
  });
}

// Compiles the pairs with lucidc (Clarinet validates them), in a temporary folder removed after.
export function compilePairs() {
  if (!existsSync(LUCIDC)) throw new Error(`site: ${LUCIDC} not found: build the compiler first (cargo build --release --locked), or set LUCIDC`);
  const dir = mkdtempSync(join(tmpdir(), 'lucid-site-pairs-'));
  try {
    const file = join(dir, 'Pairs.luc');
    writeFileSync(file, pairsContract());
    let clarity;
    try {
      clarity = execFileSync(LUCIDC, [file, '--contract-name', 'pairs'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
    } catch (e) {
      throw new Error(`site: the pairs of lib/pairs.mjs do not compile (lucidc needs Clarinet 4.2.0 in the PATH, or CLARINET):\n${e.stderr || e.message}\n${pairsContract()}`);
    }
    return clarityOfPairs(clarity);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
