import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';

// Early exits (return, require, ?? return), if without else and else if: the Clarity produced is
// run in simnet at epoch 4.1 (Clarity 7), then the refused forms are checked.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-control-'));
const source = join(root, 'tests', 'control', 'Control.luc');
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

async function start(epoch) {
  const folder = 'control' + epoch.replace('.', '');
  run(clarinet, ['new', folder]);
  const project = join(temporary, folder);
  const target = join(project, 'contracts', 'control.clar');
  run(compiler, [source, '--epoch', epoch, '--clarinet', clarinet, '-o', target]);
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') +
    '\n[contracts.control]\npath = "contracts/control.clar"\nepoch = "' + epoch + '"\n');
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, epoch);
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    '(define-read-only (pick (c bool)) (begin (asserts! (not c) u1) u2))',
    '(if (< n u10) u1 (if (< n u20) u2 u3))',
    '(asserts! (not (is-eq n u0)) (err u1)) (asserts! (is-eq n u7) (ok n)) (asserts! (> n u5) (err u3)) (ok u77)',
    '(if (> amount u100) (begin (var-set log amount) (print amount) (ok u0)) (begin (asserts! (not (is-eq amount u13)) (err u13))',
    '(if flag (begin (var-set log amount) (print amount) true) true)',
    '(if (> amount u5) (begin (var-set count u1) true) (if (> amount u2) (begin (var-set count u2) true) (begin (var-set count u3) true)))',
    '(define-constant ERR_UNKNOWN (err u404))',
    '(let ((balance (unwrap! (map-get? ledger k) ERR_UNKNOWN))) (asserts! (> balance u0) ERR_EMPTY) (var-set log balance) (ok balance))',
    '(let ((v (unwrap! (map-get? ledger k) (ok u0))))',
    '(ok (+ (unwrap! r (err u9)) u1))',
    '(ok (add (unwrap! (map-get? ledger a) ERR_UNKNOWN) (match (map-get? ledger b) lucid-opt-0 lucid-opt-0 u1000)))',
    '(match (map-get? ledger k) next (begin (var-set count u500) (var-set log (unwrap! (map-get? ledger next) ERR_UNKNOWN)) true) true)',
    '(define-private (lookup (k uint)) (let ((v (unwrap! (map-get? ledger k) u0))) (+ v u1)))',
    // An exit value that is not inert: asserts! evaluates it for none or err only.
    '(define-public (take (o (optional uint))) (let ((v (let ((lucid-x-1 o)) (asserts! (is-some lucid-x-1) (refuse u7)) (unwrap-panic lucid-x-1)))) (ok v)))',
    '(ok (+ (let ((lucid-x-3 r)) (asserts! (is-ok lucid-x-3) (refuse u9)) (unwrap-panic lucid-x-3)) u1))',
    '(define-read-only (bump (o (optional uint)) (b uint)) (let ((lucid-x-6 o)) (asserts! (is-some lucid-x-6) (+ b u1)) (unwrap-panic lucid-x-6)))',
    '(asserts! (is-some lucid-x-7) (err (try! s)))',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
  // unwrap! evaluates both its arguments: it only receives an inert exit value.
  assert.ok(!/\(unwrap! [^()]+ \((refuse|accept|fallback|\+|err \(try!)/.test(compact), 'unwrap! with an exit value that has effects');
}

function checkBehaviour(sim) {
  const user = sim.getAccounts().get('wallet_1');
  const read = (name, ...args) => sim.callReadOnlyFn('control', name, args, user).result;
  const call = (name, ...args) => sim.callPublicFn('control', name, args, user);
  const state = (count, log, label) => {
    assert.deepEqual(sim.getDataVar('control', 'count'), Cl.uint(count), label + ' · count');
    assert.deepEqual(sim.getDataVar('control', 'log'), Cl.uint(log), label + ' · log');
  };
  const prints = ({ events }) => events.filter(e => e.event === 'print_event').map(e => e.data.value);

  // Read-only guards, including with a return that is not a response.
  assert.deepEqual(read('pick', Cl.bool(true)), Cl.uint(1));
  assert.deepEqual(read('pick', Cl.bool(false)), Cl.uint(2));
  for (const [n, grade] of [[0, 1], [9, 1], [10, 2], [19, 2], [20, 3]])
    assert.deepEqual(read('grade', Cl.uint(n)), Cl.uint(grade), 'grade ' + n);
  assert.deepEqual(read('early', Cl.uint(0)), Cl.error(Cl.uint(1)));
  assert.deepEqual(read('early', Cl.uint(4)), Cl.ok(Cl.uint(4)));
  assert.deepEqual(read('early', Cl.uint(7)), Cl.ok(Cl.uint(77)));

  // Guard before any write.
  assert.deepEqual(call('deposit', Cl.uint(0)).result, Cl.error(Cl.uint(1)));
  state(0, 0, 'initial guard');
  // No guard taken: all the writes are made.
  assert.deepEqual(call('deposit', Cl.uint(5)).result, Cl.ok(Cl.uint(1005)));
  state(1005, 0, 'complete path');
  // Early exit with an error after a write: the VM rolls back the write.
  assert.deepEqual(call('deposit', Cl.uint(13)).result, Cl.error(Cl.uint(13)));
  state(1005, 0, 'err exit');
  // Early exit with success: the preceding write is kept, the rest is not run.
  assert.deepEqual(call('deposit', Cl.uint(50)).result, Cl.ok(Cl.uint(50)));
  state(1055, 0, 'ok exit');
  // Guard with statements: its effects are made, the rest of the block is not.
  const large = call('deposit', Cl.uint(200));
  assert.deepEqual(large.result, Cl.ok(Cl.uint(0)));
  assert.deepEqual(prints(large), [Cl.uint(200)]);
  state(1255, 200, 'guard with statements');

  // if without else and else if chain as statements.
  const silent = call('note', Cl.uint(9), Cl.bool(false));
  assert.deepEqual(silent.result, Cl.ok(Cl.bool(true)));
  assert.deepEqual(prints(silent), []);
  state(1, 200, 'if without else not taken');
  const noted = call('note', Cl.uint(4), Cl.bool(true));
  assert.deepEqual(prints(noted), [Cl.uint(4)]);
  state(2, 4, 'else if');
  call('note', Cl.uint(1), Cl.bool(true));
  state(3, 1, 'final else');

  // Guard nested in a guard, and guard in a terminal branch of match.
  assert.deepEqual(call('nested', Cl.bool(true), Cl.bool(true)).result, Cl.error(Cl.uint(10)));
  state(3, 1, 'nested guard err');
  assert.deepEqual(call('nested', Cl.bool(true), Cl.bool(false)).result, Cl.ok(Cl.uint(1)));
  state(3, 9, 'outer guard');
  assert.deepEqual(call('nested', Cl.bool(false), Cl.bool(true)).result, Cl.ok(Cl.uint(10)));
  state(3, 9, 'guard in match');
  assert.deepEqual(call('nested', Cl.bool(false), Cl.bool(false)).result, Cl.ok(Cl.uint(2)));
  state(3, 8, 'complete match');

  // The guard of a private function exits only this function.
  assert.deepEqual(call('store', Cl.uint(40)).result, Cl.ok(Cl.uint(109)));
  state(9, 8, 'private guard taken');
  assert.deepEqual(call('store', Cl.uint(4)).result, Cl.ok(Cl.uint(104)));
  state(4, 8, 'private guard not taken');

  // `?? return` on an optional. Keys: 1 → 30, 2 → 0, 3 → 1; key 9 is absent.
  for (const [k, v] of [[1, 30], [2, 0], [3, 1]])
    assert.deepEqual(call('put', Cl.uint(k), Cl.uint(v)).result, Cl.ok(Cl.bool(true)));
  // err exit: the preceding write of count is rolled back by the VM.
  assert.deepEqual(call('withdraw', Cl.uint(9)).result, Cl.error(Cl.uint(404)));
  state(4, 8, '?? return err');
  // Value present, then require with an error constant.
  assert.deepEqual(call('withdraw', Cl.uint(2)).result, Cl.error(Cl.uint(405)));
  state(4, 8, 'require with an error value');
  assert.deepEqual(call('withdraw', Cl.uint(1)).result, Cl.ok(Cl.uint(30)));
  state(5, 30, '?? return not taken');
  // ok exit: the preceding write is kept, the rest is not run.
  assert.deepEqual(call('peek', Cl.uint(9)).result, Cl.ok(Cl.uint(0)));
  state(15, 30, '?? return ok');
  assert.deepEqual(call('peek', Cl.uint(3)).result, Cl.ok(Cl.uint(1)));
  state(25, 1, '?? return ok not taken');

  // On a Result: err exits with the exit value, ok gives the value.
  assert.deepEqual(call('relay', Cl.error(Cl.bool(true))).result, Cl.error(Cl.uint(9)));
  state(25, 1, '?? return on err');
  assert.deepEqual(call('relay', Cl.ok(Cl.uint(4))).result, Cl.ok(Cl.uint(5)));
  state(25, 77, '?? return on ok');

  // In an argument: the next argument keeps its fallback ??.
  assert.deepEqual(read('sum', Cl.uint(9), Cl.uint(1)), Cl.error(Cl.uint(404)));
  assert.deepEqual(read('sum', Cl.uint(1), Cl.uint(9)), Cl.ok(Cl.uint(1030)));
  assert.deepEqual(read('sum', Cl.uint(1), Cl.uint(3)), Cl.ok(Cl.uint(31)));

  // In an if let: 3 → 1 → 30 succeeds; 1 → 30 → absent exits with err and rolls back count.
  assert.deepEqual(call('follow', Cl.uint(9)).result, Cl.ok(Cl.uint(77)));
  state(25, 77, 'if let not taken');
  assert.deepEqual(call('follow', Cl.uint(1)).result, Cl.error(Cl.uint(404)));
  state(25, 77, '?? return in if let, err');
  assert.deepEqual(call('follow', Cl.uint(3)).result, Cl.ok(Cl.uint(30)));
  state(500, 30, '?? return in if let, value');

  // In a private function, only this one is exited: the caller goes on and writes.
  assert.deepEqual(call('probe', Cl.uint(9)).result, Cl.ok(Cl.uint(100)));
  state(0, 30, 'private ?? return taken');
  assert.deepEqual(call('probe', Cl.uint(1)).result, Cl.ok(Cl.uint(131)));
  state(31, 30, 'private ?? return not taken');

  // The exit value of `?? return` is evaluated only for none or err(…). With unwrap!, the VM
  // always evaluated it: take(some(5)) returned ok(5) while keeping the write of refuse.
  const notes = (n, label) => assert.deepEqual(sim.getDataVar('control', 'notes'), Cl.uint(n), label + ' · notes');
  const exits = [
    // function, argument, result, events, notes after the call
    ['take', Cl.some(Cl.uint(5)), Cl.ok(Cl.uint(5)), [], 0],
    ['take', Cl.none(), Cl.error(Cl.uint(7)), null, 0],           // err exit: write rolled back
    ['take-or', Cl.some(Cl.uint(5)), Cl.ok(Cl.uint(5)), [], 0],
    ['take-or', Cl.none(), Cl.ok(Cl.uint(8)), [Cl.uint(8)], 10],  // ok exit: write kept
    ['settle', Cl.ok(Cl.uint(4)), Cl.ok(Cl.uint(5)), [], 10],
    ['settle', Cl.error(Cl.bool(true)), Cl.error(Cl.uint(9)), null, 10],
    ['settle-or', Cl.ok(Cl.uint(4)), Cl.ok(Cl.uint(5)), [], 10],
    ['settle-or', Cl.error(Cl.bool(true)), Cl.ok(Cl.uint(10)), [Cl.uint(10)], 20],
    // In a private function, the exit leaves this one and the caller goes on.
    ['choose', Cl.some(Cl.uint(5)), Cl.ok(Cl.uint(6)), [], 20],
    ['choose', Cl.none(), Cl.ok(Cl.uint(3)), [], 120],
  ];
  for (const [name, arg, result, events, after] of exits) {
    const label = 'lazy ?? return · ' + name + ' ' + (arg.type ?? '');
    const r = call(name, arg);
    assert.deepEqual(r.result, result, label);
    if (events) assert.deepEqual(prints(r), events, label);
    notes(after, label);
  }
  // An exit that can fail does not fail when it is not taken: b + 1 would overflow.
  const max = Cl.uint(2n ** 128n - 1n);
  assert.deepEqual(read('bump', Cl.some(Cl.uint(5)), max), Cl.uint(5));
  assert.deepEqual(read('bump', Cl.none(), Cl.uint(4)), Cl.uint(5));
  // A `?` in the exit value propagates nothing when the exit is not taken.
  assert.deepEqual(call('forward', Cl.some(Cl.uint(5)), Cl.error(Cl.uint(44))).result, Cl.ok(Cl.uint(5)));
  assert.deepEqual(call('forward', Cl.none(), Cl.error(Cl.uint(44))).result, Cl.error(Cl.uint(44)));
  assert.deepEqual(call('forward', Cl.none(), Cl.ok(Cl.uint(45))).result, Cl.error(Cl.uint(45)));
  notes(120, 'lazy ?? return · end');
  state(31, 30, 'lazy ?? return');
}

function checkRejections() {
  const file = join(temporary, 'Rejected.luc');
  const cases = [
    ['readonly fn f(c: bool): uint { let y = if c { return 1u; } else { 2u }; return y + 100u; }', 'return ends a block whose value is read (here: the value of `y`)'],
    ['readonly fn f(c: bool): uint { return 1u + (if c { return 1u; } else { 2u }); }', 'return ends a block whose value is read (here: an operand of `+`)'],
    ['readonly fn f(c: bool): uint { let y = if c { 1u }; return y; }', 'expected `else`'],
    ['readonly fn f(c: bool): uint { let y = if c { print(1u); }; return 1u; }', 'is only used as a statement'],
    // Exit values of require and of `?? return`.
    ['public fn f(n: uint): Result<uint, uint> { require(n > 0u, 5u); return ok(n); }', 'must be a response, but this literal'],
    ['const CODE = 5u; public fn f(n: uint): Result<uint, uint> { require(n > 0u, CODE); return ok(n); }', 'but constant `CODE` is a plain value'],
    ['public fn f(n: uint?): Result<uint, uint> { let v = n ?? return 5u; return ok(v); }', 'must be a response, but this literal'],
    ['map m: Map<uint, uint>; const C = m[1u] ?? return 4u;', '`?? return` exits a function'],
    ['readonly fn f(n: uint?): uint { let v = n ?? return; return v; }', 'expected an exit value after `?? return`'],
    ['readonly fn f(n: uint): uint { let v = return n; return v; }', 'return is written at the start of a statement'],
    // Types checked by the type checker: subject that is neither optional nor response, exit value of another type.
    ['readonly fn f(n: uint): uint { return n ?? return 0u; }', '`?? return` expects an optional value (T?) or a Result, found uint'],
    ['public fn f(n: uint?): Result<uint, uint> { let v = n ?? return err(true); return ok(v); }', 'exit value: `f` is declared to return Result<uint, uint>, but this value is of type Result<_, bool>; the error must be of type uint, this one is of type bool'],
    ['const E = err(true); public fn f(n: uint): Result<uint, uint> { require(n > 0u, E); return ok(n); }', 'exit value: `f` is declared to return Result<uint, uint>, but this value is of type Result<_, bool>'],
    ['const E = ok(1u); readonly fn f(n: uint): uint { require(n > 0u, E); return n; }', 'exit value: `f` is declared to return uint, but this value is of type Result<uint, _>'],
    // Exit value with effects on a value whose type is not known: neither is-some nor is-ok.
    ['clarity { (define-read-only (peek (n uint)) (some n)) } private fn refuse(n: uint): Result<uint, uint> { print(n); return err(n); } public fn f(n: uint): Result<uint, uint> { let v = peek(n) ?? return refuse(n); return ok(v); }', '`?? return`: the type of this value is not known to the compiler'],
  ];
  for (const [body, message] of cases) {
    writeFileSync(file, 'contract Rejected { ' + body + ' }\n');
    const result = spawnSync(compiler, [file, '--clarinet', clarinet], { encoding: 'utf8' });
    assert.notEqual(result.status, 0, body);
    assert.equal(result.stdout, '', body);
    assert.ok(result.stderr.includes(message), body + ' → ' + result.stderr);
  }
  // The diagnostic points at the word return.
  writeFileSync(file, 'contract Rejected {\n  readonly fn f(c: bool): uint {\n    let y = if c { return 1u; } else { 2u };\n    return y + 100u;\n  }\n}\n');
  const result = spawnSync(compiler, [file, '--clarinet', clarinet], { encoding: 'utf8' });
  assert.ok(result.stderr.includes('Rejected.luc:3:20: error: '), result.stderr);
  // A code passed to require in a function that returns a Result: the diagnostic points at the code.
  writeFileSync(file, 'contract Rejected {\n  const OWNER_ONLY = 100u;\n  public fn f(n: uint): Result<uint, uint> {\n    require(n > 0u, OWNER_ONLY);\n    return ok(n);\n  }\n}\n');
  const code = spawnSync(compiler, [file, '--clarinet', clarinet], { encoding: 'utf8' });
  assert.ok(code.stderr.includes('Rejected.luc:4:21: error: the function returns a Result'), code.stderr);
  assert.ok(code.stderr.includes('const E = err(100u);'), code.stderr);
  // A mistyped exit value is reported by the type checker on the value itself.
  writeFileSync(file, 'contract Rejected {\n  const E = err(true);\n  readonly fn g(): uint { return 1u; }\n  public fn f(n: uint): Result<uint, uint> {\n    require(n > 0u, E);\n    return ok(n);\n  }\n}\n');
  const typed = spawnSync(compiler, [file, '--clarinet', clarinet], { encoding: 'utf8' });
  assert.match(typed.stderr, /Rejected\.luc:5:21: error: exit value: `f` is declared to return Result<uint, uint>/, typed.stderr);
}

try {
  const { sim, code } = await start('4.1');
  checkShape(code);
  checkBehaviour(sim);
  checkRejections();
  console.log('control: guards, require, ?? return, if without else and else if run in Clarity 7 (epoch 4.1)');
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
