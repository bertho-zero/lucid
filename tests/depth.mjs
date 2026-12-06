import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl, cvToString } from '@stacks/transactions';

// Depth of the Clarity produced (v0.12, step 12c, F1). Two limits, measured on Clarinet 4.2.0
// and read in stacks-core 4.1.0:
//   - Clarity refuses at publication an expression nested deeper than 132 lists; the compiler
//     refuses it first, at the position of the list too deep;
//   - the simnet of Clarinet (clarinet-sdk, a WebAssembly build) cannot deploy a function body
//     nested deeper than 41 lists (40 around a buffer or a standard principal, 39 around a string
//     or a contract principal): `Failed to deserialize vm.Value`. `clarinet check` and a node
//     accept it; the compiler warns (`deep-nesting`).
// The suite checks:
//   1. terminal guards with statements: S1 nests the rest of the function in a branch; up to the
//      simnet limit the Clarity keeps S1, beyond it the function is lowered flat (asserts!), and
//      both deploy and run in the simnet with the expected results; the S1 form of the deeper
//      function, written by hand, does not deploy;
//   2. statement ifs nested by the source, around a number, a string, a buffer and a principal:
//      the warning is given if and only if the simnet refuses to deploy the function, at the
//      position of the first list too deep;
//   3. 64 nested ifs (132 lists, the statement of the deepest `if` being its branch) compile, 65
//      are refused by the compiler at the 133rd list; the Clarity of 64 checked by `clarinet
//      check` is accepted, one list deeper (133) refused;
//   4. a tuple written `{ … }` in a `clarity` block, one level for the checker of Clarity and two
//      for its parser, which refuses beyond 134: on both sides of each limit, the compiler and
//      `clarinet check` agree.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-depth-'));
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

// `count` terminal guards with statements, each followed by a statement: S1 nests them.
const guards = count => {
  const lines = ['contract Deep {', '    state total: uint = 0;', '    public fn f(n: uint): Result<uint, uint> {'];
  for (let i = 1; i <= count; i++) {
    lines.push(`        if n == ${i} { total = ${i}; return ok(${i}); }`, '        total += 1;');
  }
  lines.push('        return ok(total);', '    }', '}');
  return lines.join('\n') + '\n';
};
// `count` statement ifs nested by the source, `innermost` at the deepest level.
const nested = (count, innermost) => {
  const lines = ['contract Deep {', '    state total: uint = 0;', '    public fn f(n: uint): Result<uint, uint> {'];
  for (let i = 1; i <= count; i++) lines.push('    '.repeat(i + 1) + `if n > ${i} {`);
  lines.push('    '.repeat(count + 2) + innermost);
  for (let i = count; i >= 1; i--) lines.push('    '.repeat(i + 1) + '}');
  lines.push('        return ok(total);', '    }', '}');
  return lines.join('\n') + '\n';
};
// Compiles `source`: the Clarity, the warnings, or the error.
let serial = 0;
const compile = source => {
  const file = join(temporary, `Deep${serial++}.luc`);
  writeFileSync(file, source);
  const out = spawnSync(compiler, [file, '--clarinet', clarinet], { encoding: 'utf8' });
  const warnings = out.stderr.split('\n').filter(l => l.startsWith(file + ':')).map(l => l.slice(file.length + 1));
  return { status: out.status, code: out.stdout, warnings, stderr: out.stderr };
};
const depth = code => {
  let d = 0, m = 0;
  for (const c of code.replace(/"(\\.|[^"\\])*"/g, '""')) { if (c === '(') m = Math.max(m, ++d); else if (c === ')') d--; }
  return m;
};

try {
  // A project at epoch 4.1 with one contract: the programs are deployed one by one.
  run(clarinet, ['new', 'simnet']);
  const simnet = join(temporary, 'simnet');
  writeFileSync(join(simnet, 'contracts', 'base.clar'), '(define-read-only (base) u1)\n');
  writeFileSync(join(simnet, 'Clarinet.toml'), readFileSync(join(simnet, 'Clarinet.toml'), 'utf8') +
    '\n[contracts.base]\npath = "contracts/base.clar"\nepoch = "4.1"\n');
  const sim = await initSimnet(join(simnet, 'Clarinet.toml'), true);
  assert.equal(sim.currentEpoch, '4.1');
  const deploy = (name, code) => {
    try {
      sim.deployContract(name, code, { clarityVersion: 7 }, sim.deployer);
      return 'deployed';
    } catch (error) {
      return String(error.message ?? error);
    }
  };
  const f = (name, n) => cvToString(sim.callPublicFn(name, 'f', [Cl.uint(n)], sim.deployer).result);
  let deployed = 0, refused = 0;

  // 1. S1 up to the simnet limit, flat beyond.
  const kept = compile(guards(18)), flat = compile(guards(19));
  for (const c of [kept, flat]) assert.equal(c.status, 0, c.stderr);
  assert.deepEqual([kept.warnings, flat.warnings], [[], []]);
  assert.doesNotMatch(kept.code, /asserts!/);
  assert.equal(depth(kept.code), 40);
  assert.equal((flat.code.match(/\(asserts! \(not \(is-eq n u\d+\)\) \(begin/g) ?? []).length, 19);
  assert.equal(depth(flat.code), 5);
  for (const [name, c, count] of [['kept', kept, 18], ['flat', flat, 19]]) {
    assert.equal(deploy(name, c.code), 'deployed', name);
    deployed += 1;
    // A guard taken returns its value; otherwise each statement after a guard adds one.
    let total = 0n;
    for (let n = 0; n <= count + 1; n++) {
      const expected = n >= 1 && n <= count ? `(ok u${n})` : `(ok u${total + BigInt(count)})`;
      assert.equal(f(name, n), expected, `${name}: f(${n})`);
      total = n >= 1 && n <= count ? BigInt(n) : total + BigInt(count);
    }
  }
  // The S1 form of the nineteen guards, as the compiler wrote it before step 12c.
  let s1 = '(ok (var-get total))';
  for (let i = 19; i >= 1; i--) {
    s1 = `(if (is-eq n u${i}) (begin (var-set total u${i}) (ok u${i})) (begin (var-set total (+ (var-get total) u1)) ${s1}))`;
  }
  const s1Code = `(define-data-var total uint u0)\n(define-public (f (n uint)) ${s1})\n`;
  assert.equal(depth(s1Code), 42);
  assert.match(deploy('s1', s1Code), /Failed to deserialize vm\.Value/);
  refused += 1;

  // 2. The warning if and only if the simnet refuses the function.
  const values = [
    ['a number', 'total += 1;', 41],
    ['a string', 'print("ab");', 39],
    ['a buffer', 'print(0x01);', 40],
    ['a standard principal', "print('ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM);", 40],
    ['a contract principal', 'print(.deep);', 39],
  ];
  let cases = 0;
  const outcomes = [];
  for (const [what, innermost, limit] of values) {
    const seen = new Set();
    for (const count of [17, 18, 19]) {
      const c = compile(nested(count, innermost));
      assert.equal(c.status, 0, c.stderr);
      const result = deploy(`n${cases++}`, c.code);
      const warned = c.warnings.filter(w => w.includes('warning[deep-nesting]'));
      seen.add(result === 'deployed');
      if (result === 'deployed') {
        deployed += 1;
        assert.deepEqual(warned, [], `${what}, ${count} ifs: deployed, no warning`);
        // The deepest statement runs for the numbers; the others run without reaching it.
        const n = innermost.startsWith('total') ? count + 1 : 0;
        assert.equal(f(`n${cases - 1}`, n), `(ok u${n ? 1 : 0})`, `${what}, ${count} ifs`);
        outcomes.push(`${what} ${count}: deployed`);
      } else {
        refused += 1;
        assert.match(result, /Failed to deserialize vm\.Value/, `${what}, ${count} ifs`);
        assert.equal(warned.length, 1, `${what}, ${count} ifs: refused by the simnet, one warning\n${c.stderr}`);
        // The first list too deep: the deepest if, or its statement.
        const [line, column] = warned[0].split(':').map(Number);
        assert.ok(line > count, `${what}: ${warned[0]}`);
        assert.ok(column > 4 * 18, `${what}: ${warned[0]}`);
        assert.match(warned[0], new RegExp(`beyond the ${limit} that the simnet of Clarinet 4.2.0 deploys`), what);
        outcomes.push(`${what} ${count}: refused`);
      }
    }
    // Each kind of value is seen on both sides of its limit.
    assert.equal(seen.size, 2, `${what}: ${outcomes.join(', ')}`);
  }
  assert.ok(refused >= 6 && deployed >= 6, `${deployed} deployed, ${refused} refused`);

  // 3. 132 lists accepted, 133 refused, by the compiler and by `clarinet check`.
  const deepest = compile(nested(64, 'total += 1;'));
  assert.equal(deepest.status, 0, deepest.stderr);
  assert.equal(depth(deepest.code), 132);
  const refusedSource = nested(65, 'total += 1;');
  const tooDeep = compile(refusedSource);
  assert.equal(tooDeep.status, 1);
  const line = refusedSource.split('\n').findIndex(l => l.includes('total += 1;')) + 1;
  assert.match(tooDeep.stderr, new RegExp(`:${line}:\\d+: error: the Clarity produced nests 133 lists deep here, and Clarity refuses an expression nested deeper than 132`));
  run(clarinet, ['new', 'checked']);
  const project = join(temporary, 'checked');
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + '\n[contracts.deep]\npath = "contracts/deep.clar"\nepoch = "4.1"\n');
  const innermost = '(var-set total (+ (var-get total) u1))';
  const checked = extra => {
    const code = deepest.code.replace(innermost, '(begin '.repeat(extra) + innermost + ')'.repeat(extra));
    writeFileSync(join(project, 'contracts', 'deep.clar'), code);
    const out = spawnSync(clarinet, ['check'], { cwd: project, encoding: 'utf8' });
    return { code, status: out.status, said: out.stdout + out.stderr };
  };
  const at132 = checked(0), at133 = checked(1);
  assert.equal(depth(at132.code), 132);
  assert.equal(at132.status, 0, at132.said);
  assert.equal(depth(at133.code), 133);
  assert.notEqual(at133.status, 0);
  assert.match(at133.said, /AST has too deep of an expression nesting/);

  // 4. Tuples written `{ … }` in a `clarity` block: 131 lists around `{a: u1}` are published
  //    (checker 132, parser 133) and 132 refused by the checker; 44 levels of `(get a {a: …})` in
  //    a constant are published (parser 133, checker 89) and 45 refused by the parser (136).
  const around = lists => `(define-read-only (f) ${'(begin '.repeat(lists - 1)}{a: u1}${')'.repeat(lists - 1)})`;
  const gets = levels => `(define-constant c ${'(get a {a: '.repeat(levels)}u1${'})'.repeat(levels)})`;
  for (const [clarity, refusal] of [
    [around(131)],
    [around(132), 'nests 133 lists deep here, and Clarity refuses an expression nested deeper than 132'],
    [gets(44)],
    [gets(45), 'nests 136 lists deep here, a tuple `{ … }` counting as two lists, and Clarity refuses an expression nested deeper than 134'],
  ]) {
    const source = `contract Deep {\n    clarity {\n        ${clarity}\n    }\n}\n`;
    const compiled = compile(source);
    writeFileSync(join(project, 'contracts', 'deep.clar'), clarity + '\n');
    const out = spawnSync(clarinet, ['check'], { cwd: project, encoding: 'utf8' });
    const said = out.stdout + out.stderr;
    if (refusal) {
      assert.equal(compiled.status, 1, compiled.stderr);
      const column = source.split('\n')[2].lastIndexOf('{') + 1;
      assert.ok(compiled.stderr.includes(`:3:${column}: error: the Clarity produced ${refusal} (\`AST has too deep`), compiled.stderr);
      assert.notEqual(out.status, 0, said);
      assert.match(said, /AST has too deep of an expression nesting/);
    } else {
      assert.equal(compiled.status, 0, compiled.stderr);
      assert.equal(out.status, 0, said);
    }
  }

  console.log(`depth: S1 kept up to the simnet limit (18 guards, 40 lists), flat beyond (19 guards: 5 lists ` +
    `instead of 42); ${cases} nested programs around 5 kinds of values, the warning given exactly when the simnet ` +
    `refuses (${deployed} deployed, ${refused} refused, the S1 form included); 133 lists refused by the compiler ` +
    `and by clarinet check, 132 accepted; a tuple { … } one level for the checker (132) and two for the parser ` +
    `(134), both limits agreed with clarinet check`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
