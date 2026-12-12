import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl, cvToString } from '@stacks/transactions';
import { temporaryFolder } from './temporary.mjs';

// Control flow (v0.11, step 11c): the rule of the three positions (terminal, statement,
// value).
//   1. flow/Flow.luc is compiled (with --deny-warnings, an @allow on a statement included) and its
//      Clarity checked form by form: guard in a statement block, S1 and S2 for if let,
//      if let … else, if let ok / err, statement match with require, all branches that
//      return, guards in the body of as contract, forty flattened guards, fifteen nested ifs (the
//      depth limits are in depth.mjs), a statement `if` around `x?;` alone (v0.14, E8: `(if c
//      (try! x) k)`, whose twin keeps the general form `(begin (try! x) true)`);
//   2. it is run in simnet next to flow/reference.clar, the same program written by hand:
//      same results, same events, same state (log, count) and same STX balances at each
//      step, err exits (writes rolled back) as well as ok exits (writes kept); same
//      interface;
//   3. flow/invalid/*.luc: one refused form per file (return that ends a block whose value
//      is read, mixed branches, unreachable statement, if let as a value without else, value
//      match without `;`…). The line `// expected LINE:COLUMN: error: message` gives the
//      required diagnostic: the compiler answers before Clarinet (the given binary does not
//      exist), with this diagnostic only. The type errors of the new forms, which Clarinet
//      confirms, are in typing/invalid.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-flow-');
const folder = join(root, 'tests', 'flow');
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

async function start() {
  run(clarinet, ['new', 'flow']);
  const project = join(temporary, 'flow');
  const target = join(project, 'contracts', 'flow.clar');
  run(compiler, [join(folder, 'Flow.luc'), '--clarinet', clarinet, '--deny-warnings', '-o', target]);
  copyFileSync(join(folder, 'reference.clar'), join(project, 'contracts', 'reference.clar'));
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + ['flow', 'reference'].map(contract =>
    '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "4.1"\n').join(''));
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, '4.1');
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    // Guard in a statement block: asserts! in place, with or without statements; the statement
    // `if` without `else` is an `and` (A1).
    '(and (> a u1) (begin (asserts! (not (> a u5)) (err a)) (asserts! (not (is-eq a u4)) (ok u40)) (var-set count (+ (var-get count) a)) true))',
    '(and c (begin (asserts! (not (> a u10)) (begin (var-set log a) (print a) (ok a))) (var-set count (+ (var-get count) u1)) true))',
    // Terminal if let (S1): the rest becomes the none branch.
    '(match (map-get? ledger k) v (begin (var-set count (+ (var-get count) v)) (ok v)) (begin (var-set log u0) (ok u0)))',
    // if let outside a terminal block (S2).
    '(match (map-get? ledger k) v (begin (print v) (asserts! false (err v))) true)',
    // if let … else if let … else if … else.
    '(match o v (begin (print v) true) (match p w (begin (print (+ w u100)) true) (if c (begin (print 1000) true) (begin (print 0) true))))',
    // if let ok / err: a fresh binder for the other side.
    '(match r v (var-set log v) lucid-err-0 (var-set log u0))',
    '(match r lucid-ok-1 (ok (var-get log)) e (err (+ e u1000)))',
    // if let as a value.
    '(let ((a (match o v v u7)) (b (match r w w lucid-err-2 (match o v (+ v u1) u0)))) (+ a b))',
    // Statement match: require alone in a branch, assignments.
    '(match manager m (asserts! (is-eq tx-sender m) ERR_DENIED) (asserts! (is-eq tx-sender owner) ERR_DENIED))',
    '(match o v (var-set log v) (var-set count (+ (var-get count) u1)))',
    '(match o v (begin (print v) true) (var-set log u5))',
    // All branches return: the match is the value of the function.
    '(begin (var-set log u3) (match o v (begin (asserts! (not (> v u10)) (err v)) (ok v)) (ok u0)))',
    // S1 with the `_` binder: the rest goes into the err branch.
    '(match r v (begin (var-set log v) (ok v)) lucid-unused-3 (begin (var-set count (+ (var-get count) u1)) (ok (var-get count))))',
    // Guard then statement else if, then S1 with else.
    '(asserts! (not c) (err u1)) (and d (var-set count (+ (var-get count) u10))) (if (not d) (begin (var-set log u6) (ok u6)) (begin (var-set log u7) (ok (var-get log))))',
    // General form: a branch ends with (asserts! false e).
    '(if (> a u3) (var-set count (+ (var-get count) a)) (begin (var-set log a) (asserts! false (err a))))',
    // A chain whose branches all return, last statement of a terminal guard.
    '(if c (begin (var-set count (+ (var-get count) u1)) (if (is-eq a u0) (ok u100) (if (is-eq a u1) (err u101) (ok u102)))) (begin (var-set log a) (ok a)))',
    // Guards in the body of as contract.
    '(as-contract? ((with-stx amount)) (asserts! (not (is-eq amount u0)) ERR_LOW) (asserts! (not (> amount u1000)) (begin (var-set log amount) ERR_HIGH)) (try! (stx-transfer? amount current-contract to)))',
    '(asserts! (not (> amount u5)) (begin (var-set log amount) (ok u99)))',
    // @allow before a statement does not change the Clarity.
    '(define-public (forced (o (optional uint))) (let ((v (unwrap-panic o))) (ok v)))',
    // A statement `if` around `x?;` alone: `(try! x)`, the other branch the constant of the
    // type of `x?` (uint, int, optional; an empty block on either side), E8; for a bool, `and`
    // or, its mirror, `or` (A1).
    '(begin (and c (try! (tally a))) (if (> a u2) (try! (doubled a)) u0) (if (not c) (try! (signed a)) 0) ' +
      '(if (> a u4) (try! (found a)) none) (or c (try! (tally (+ a u1)))) (ok (var-get count)))',
    '(define-read-only (present (o (optional uint)) (c bool)) (begin (if c (try! o) u0) (some u1)))',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
  // Forty chained guards: flattened, none is nested in the previous one.
  const ladder = compact.slice(compact.indexOf('(define-public (ladder '), compact.indexOf('(define-public (nest '));
  assert.equal(ladder.match(/\(asserts! \(not \(is-eq a u\d+\)\) \(ok u\d+\)\)/g).length, 40);
  assert.doesNotMatch(ladder, /\(if /);
  // Fifteen nested ifs, each an `and` (A1), the guard at the deepest level.
  const nest = compact.slice(compact.indexOf('(define-public (nest '), compact.indexOf('(define-public (forced'));
  assert.equal(nest.match(/\(and \(> a u\d+\) \(begin /g).length, 15);
  assert.ok(nest.includes('(and (> a u14) (begin (asserts! (not (> a u15)) (err a)) (var-set count (+ (var-get count) u1)) true))'));
}

// Same interface as the program written by hand: types of the parameters and results that
// Clarity infers for each function, constants, state variables and maps.
function checkInterface(sim) {
  const of = name => sim.getContractsInterfaces().get(sim.deployer + '.' + name);
  const lucid = of('flow'), reference = of('reference');
  const byName = list => [...list].sort((a, b) => (a.name < b.name ? -1 : 1));
  for (const part of ['functions', 'variables', 'maps'])
    assert.deepEqual(byName(lucid[part]), byName(reference[part]), part);
  return lucid.functions.length;
}

function checkBehaviour(sim) {
  const accounts = sim.getAccounts();
  const alice = accounts.get('wallet_1'), bob = accounts.get('wallet_2');
  const u = Cl.uint, who = Cl.principal, some = Cl.some, none = Cl.none();
  const kebab = name => name.replace(/_/g, '-');
  // The STX balance of the contract played. Both contracts pay the same accounts: their
  // transfers are compared through the events.
  const balances = contract => String([...(sim.getAssetsMap().get('STX') ?? new Map())]
    .find(([owner]) => owner.endsWith('.' + contract))?.[1] ?? 0n);
  const snapshot = contract => cvToString(sim.callReadOnlyFn(contract, 'snapshot', [], alice).result);
  let steps = 0, aborts = 0;
  // Each step is played on the reference then on the compiled contract: expected result, same
  // events (up to the contract name), same state and same balances afterwards.
  const play = (kind, name, args, expected, sender = alice) => {
    const outcomes = ['reference', 'flow'].map(contract => {
      try {
        const receipt = kind === 'read'
          ? sim.callReadOnlyFn(contract, kebab(name), args, sender)
          : sim.callPublicFn(contract, kebab(name), args, sender);
        const events = receipt.events.map(e => JSON.stringify(e).replaceAll('.' + contract, '.CONTRACT'));
        const printed = receipt.events.filter(e => e.event === 'print_event').map(e => cvToString(e.data.value));
        return { result: cvToString(receipt.result), events, printed, state: snapshot(contract), balances: balances(contract) };
      } catch (error) {
        return { abort: String(error.message ?? error).split('\n')[0], state: snapshot(contract) };
      }
    });
    const [reference, lucid] = outcomes;
    steps += 1;
    const label = name + '(' + args.map(cvToString).join(', ') + ')';
    if (expected instanceof RegExp) {
      aborts += 1;
      assert.match(lucid.abort ?? 'result: ' + lucid.result, expected, label);
      assert.match(reference.abort ?? 'result: ' + reference.result, expected, label + ' (reference)');
      assert.equal(lucid.state, reference.state, label + ': state');
      return lucid;
    }
    assert.equal(lucid.abort, undefined, label + ': ' + lucid.abort);
    assert.equal(lucid.result, expected, label);
    assert.deepEqual(lucid, reference, label + ': differs from the reference');
    return lucid;
  };
  const read = (name, args, expected) => play('read', name, args, expected);
  const call = (name, args, expected, sender) => play('call', name, args, expected, sender);
  const state = (log, count) => `(tuple (count u${count}) (log u${log}))`;
  const at = (step, log, count, label) => assert.equal(step.state, state(log, count), label);

  // Guard in a statement block: ok exit (writes kept), err exit (rolled back).
  at(call('nested', [u(1)], '(ok u1)'), 2, 0, 'no guard');
  at(call('nested', [u(3)], '(ok u3)'), 2, 3, 'guard not taken');
  at(call('nested', [u(4)], '(ok u40)'), 1, 3, 'ok exit: log = 1 kept');
  at(call('nested', [u(7)], '(err u7)'), 1, 3, 'err exit: writes rolled back');
  // Guard with statements: its statements run, then the exit.
  at(call('guarded', [u(5), Cl.bool(true)], '(ok u0)'), 1, 4, 'guard not taken');
  const large = call('guarded', [u(50), Cl.bool(true)], '(ok u50)');
  assert.deepEqual(large.printed, ['u50']);
  at(large, 50, 4, 'guard with statements');
  at(call('guarded', [u(50), Cl.bool(false)], '(ok u0)'), 50, 4, 'block not run');

  // Terminal if let (S1) and outside a terminal block (S2).
  call('put', [u(1), u(10)], '(ok true)');
  call('put', [u(2), u(20)], '(ok true)');
  at(call('lookup', [u(1)], '(ok u10)'), 1, 14, 'value present: the branch returns');
  at(call('lookup', [u(9)], '(ok u0)'), 0, 14, 'value absent: the rest');
  const inner = call('lookup_in', [u(1), Cl.bool(true)], '(err u10)');
  assert.deepEqual(inner.printed, []);
  at(inner, 0, 14, 'S2: err exit, log = 9 rolled back');
  at(call('lookup_in', [u(7), Cl.bool(true)], '(ok u7)'), 7, 14, 'S2: the rest of the block');
  at(call('lookup_in', [u(1), Cl.bool(false)], '(ok u9)'), 9, 14, 'block not run');

  // if let … else if let … else if … else.
  assert.deepEqual(call('describe', [some(u(5)), none, Cl.bool(false)], '(ok u1)').printed, ['u5']);
  assert.deepEqual(call('describe', [none, some(u(3)), Cl.bool(false)], '(ok u1)').printed, ['u103']);
  assert.deepEqual(call('describe', [none, none, Cl.bool(true)], '(ok u1)').printed, ['1000']);
  assert.deepEqual(call('describe', [none, none, Cl.bool(false)], '(ok u1)').printed, ['0']);

  // if let ok / err, as a statement; if let as a value.
  at(call('settle', [Cl.ok(u(4))], '(ok u4)'), 4, 14, 'ok');
  at(call('settle', [Cl.error(u(2))], '(err u1002)'), 4, 14, 'err: log = 0 rolled back');
  read('value_of', [some(u(2)), Cl.ok(u(3))], 'u5');
  read('value_of', [none, Cl.error(u(1))], 'u7');
  read('value_of', [some(u(2)), Cl.error(u(1))], 'u5');
  read('value_of', [none, Cl.ok(u(9))], 'u16');

  // Statement match with require in each branch (C7).
  at(call('authorize', [some(who(alice)), who(bob)], '(ok true)'), 4, 15, 'manager');
  at(call('authorize', [some(who(bob)), who(alice)], '(err u401)'), 4, 15, 'not the manager');
  at(call('authorize', [none, who(alice)], '(ok true)'), 4, 16, 'owner');
  at(call('authorize', [none, who(bob)], '(err u401)'), 4, 16, 'not the owner');
  // Statement match: assignments and ignored value.
  const recorded = call('record', [some(u(8))], '(ok u8)');
  assert.deepEqual(recorded.printed, ['u8']);
  at(recorded, 8, 16, 'some');
  at(call('record', [none], '(ok u5)'), 5, 17, 'none');

  // All branches return; S1 with `_`.
  at(call('classify', [some(u(3))], '(ok u3)'), 3, 17, 'some');
  at(call('classify', [some(u(20))], '(err u20)'), 3, 17, 'guard in the branch');
  at(call('classify', [none], '(ok u0)'), 3, 17, 'none');
  at(call('relay', [Cl.ok(u(6))], '(ok u6)'), 6, 17, 'ok returns');
  at(call('relay', [Cl.error(u(1))], '(ok u18)'), 6, 18, 'err continues');

  // Chain: guard, statement else if, S1 with else.
  at(call('branch', [Cl.bool(true), Cl.bool(false)], '(err u1)'), 6, 18, 'guard: log = 5 rolled back');
  at(call('branch', [Cl.bool(false), Cl.bool(true)], '(ok u7)'), 7, 28, 'else if then else');
  at(call('branch', [Cl.bool(false), Cl.bool(false)], '(ok u6)'), 6, 28, 'branch that returns');
  // General form: (asserts! false e) in a branch.
  at(call('otherwise', [u(5), Cl.bool(true)], '(ok u34)'), 6, 34, 'branch that continues');
  at(call('otherwise', [u(2), Cl.bool(true)], '(err u2)'), 6, 34, 'branch that returns: rolled back');
  at(call('otherwise', [u(2), Cl.bool(false)], '(ok u34)'), 6, 34, 'block not run');
  // A chain whose branches all return, in a terminal guard.
  at(call('pick', [u(0), Cl.bool(true)], '(ok u100)'), 6, 35, 'first branch');
  at(call('pick', [u(1), Cl.bool(true)], '(err u101)'), 6, 35, 'err exit: count rolled back');
  at(call('pick', [u(5), Cl.bool(true)], '(ok u102)'), 6, 36, 'else');
  at(call('pick', [u(5), Cl.bool(false)], '(ok u5)'), 5, 36, 'the rest');

  // Guards in the body of as contract (A2).
  call('fund', [u(1000)], '(ok true)');
  at(call('pay_out', [u(0), who(bob)], '(err u402)'), 5, 36, 'simple guard');
  at(call('pay_out', [u(2000), who(bob)], '(err u403)'), 5, 36, 'guard with statements: log rolled back');
  const paid = call('pay_out', [u(10), who(bob)], '(ok true)');
  assert.ok(paid.events.some(e => e.includes('stx_transfer_event')), 'transfer');
  // ok exit from the body: the write stays; with an exceeded allocation, the block returns err(0).
  at(call('pay_capped', [u(3), u(10), who(bob)], '(ok u3)'), 1, 36, 'complete body');
  const exit = call('pay_capped', [u(8), u(10), who(bob)], '(ok u99)');
  at(exit, 8, 36, 'ok exit from the body: log = 8 kept');
  assert.ok(exit.events.some(e => e.includes('stx_transfer_event')), 'transfer kept');
  const capped = call('pay_capped', [u(8), u(5), who(bob)], '(ok u1000)');
  at(capped, 1, 36, 'allocation exceeded: the outflow is abandoned, the function continues');
  assert.deepEqual(capped.events, [], 'body rolled back');

  // Depth.
  for (const [a, result] of [[1, '(ok u1)'], [17, '(ok u17)'], [40, '(ok u40)'], [41, '(ok u0)']])
    call('ladder', [u(a)], result);
  at(call('nest', [u(10)], '(ok u10)'), 1, 36, 'nest 10');
  at(call('nest', [u(15)], '(ok u15)'), 1, 37, 'nest 15');
  at(call('nest', [u(16)], '(err u16)'), 1, 37, 'nest 16');

  // @allow before a statement: the `!` is still an abort.
  call('forced', [some(u(4))], '(ok u4)');
  call('forced', [none], /UnwrapFailure|Runtime/);

  // A statement `if` around `x?;` alone (E8): the branch runs `x` and leaves with its error,
  // or goes on whatever its value (`false`, `u10`, `-1`, `none`, `some(…)`); the twin keeps
  // `(begin (try! x) true)`.
  at(call('tried', [u(1), Cl.bool(true)], '(ok u38)'), 1, 38, 'bool: ok(false) goes on');
  at(call('tried', [u(60), Cl.bool(true)], '(err u60)'), 1, 38, 'bool: err exit, rolled back');
  at(call('tried', [u(5), Cl.bool(false)], '(ok u45)'), 6, 45, 'uint, int, none, the else side');
  at(call('tried', [u(45), Cl.bool(false)], '(err u1045)'), 6, 45, 'uint: err exit');
  at(call('tried', [u(35), Cl.bool(false)], '(err u2035)'), 6, 45, 'int: err exit after a write');
  at(call('tried', [u(25), Cl.bool(true)], '(err u3025)'), 6, 45, 'optional: err exit after writes');
  at(call('tried', [u(2), Cl.bool(false)], '(ok u49)'), 6, 49, 'branches not taken');
  call('put', [u(7), u(70)], '(ok true)');
  at(call('tried', [u(7), Cl.bool(true)], '(ok u56)'), 8, 56, 'optional: some(…) goes on');
  read('present', [none, Cl.bool(true)], 'none');
  read('present', [some(u(3)), Cl.bool(true)], '(some u1)');
  read('present', [none, Cl.bool(false)], '(some u1)');
  return { steps, aborts };
}

function checkRefusals() {
  const files = readdirSync(join(folder, 'invalid')).filter(n => n.endsWith('.luc')).sort().map(n => join(folder, 'invalid', n));
  assert.ok(files.length >= 20, 'refusals expected in flow/invalid');
  for (const file of files) {
    const name = file.slice(file.lastIndexOf('/') + 1);
    const expected = readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// expected ')).map(l => l.slice('// expected '.length));
    assert.equal(expected.length, 1, name + ': one line `// expected LINE:COLUMN: error: message`');
    const result = spawnSync(compiler, [file, '--clarinet', join(temporary, 'clarinet-absent')], { encoding: 'utf8' });
    assert.equal(result.status, 1, name + ': ' + result.stderr);
    assert.equal(result.stdout, '', name);
    // Its error; the warnings, computed whatever the errors since v0.14, follow it.
    const diagnostics = result.stderr.split('\n').filter(l => l.startsWith(file + ':')).map(l => l.slice(file.length + 1)).filter(l => /^\d+:\d+: error: /.test(l));
    assert.equal(diagnostics.length, 1, name + ': exactly one error expected\n' + result.stderr);
    assert.ok(diagnostics[0].startsWith(expected[0]), `${name}\n  expected: ${expected[0]}\n  found:    ${diagnostics[0]}`);
    assert.doesNotMatch(result.stderr, /clarinet-absent|generated contract|Lucid annotation/, name);
  }
  return files.length;
}

try {
  assert.equal(execFileSync(clarinet, ['--version'], { encoding: 'utf8' }).trim(), 'clarinet 4.3.0');
  const { sim, code } = await start();
  checkShape(code);
  const functions = checkInterface(sim);
  const { steps, aborts } = checkBehaviour(sim);
  const refused = checkRefusals();
  console.log(`flow: guards in any block, if let … else, statement match, as contract with guard and a statement if around x? run in ` +
    `Clarity 7 · ${steps} steps identical to the reference written in Clarity (including ${aborts} VM abort), ${functions} ` +
    `functions with the same interface · ${refused} forms refused at the exact position (flow/invalid)`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
