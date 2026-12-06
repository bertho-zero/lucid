import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';

// Standard library: stx.*, contract.*, block.*, chain.*, tx.sponsor, x!, value methods, list
// literals and the extended clarity::. The Clarity produced is run in simnet on both epochs,
// with real STX transfers whose balances are checked, then the refused forms are checked with
// their position.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-stdlib-'));
const folder = join(root, 'tests', 'stdlib');
const dependencies = ['reader-trait', 'echo'];
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

async function start(epoch) {
  const name = 'stdlib' + epoch.replace('.', '');
  run(clarinet, ['new', name]);
  const project = join(temporary, name);
  const target = join(project, 'contracts', 'stdlib.clar');
  const deps = dependencies.flatMap(dep => ['--dep', dep + '=' + join(folder, dep + '.clar')]);
  run(compiler, [join(folder, 'Stdlib.luc'), '--epoch', epoch, '--clarinet', clarinet, ...deps, '-o', target]);
  for (const dep of dependencies) copyFileSync(join(folder, dep + '.clar'), join(project, 'contracts', dep + '.clar'));
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + [...dependencies, 'stdlib'].map(contract =>
    '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "' + epoch + '"\n').join(''));
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, epoch);
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    '(define-data-var queue (list 5 uint) (list))',
    '(define-public (pay (amount uint) (recipient principal)) (stx-transfer? amount tx-sender recipient))',
    '(stx-transfer-memo? amount tx-sender recipient memo)',
    '(stx-burn? amount tx-sender)',
    '(try! (stx-transfer? amount tx-sender current-contract))',
    '(ok (stx-get-balance current-contract))',
    '(get unlocked (stx-account who))',
    '(define-read-only (liquid) stx-liquid-supply)',
    '(tuple (sender tx-sender) (caller contract-caller) (sponsor tx-sponsor?) (self current-contract) (height stacks-block-height) (time stacks-block-time) (burn-height burn-block-height) (tenure-height tenure-height) (chain-id chain-id) (mainnet is-in-mainnet) (regtest is-in-regtest))',
    '(ok (contract-of reader))',
    '(let ((same reader)) (let ((direct (try! (contract-call? ECHO read n)))) (ok (+ (+ direct (try! (contract-call? same read n))) (try! (contract-call? reader read u1))))))',
    '(define-read-only (deposited (who principal)) (unwrap-panic (map-get? deposits who)))',
    '(is-eq (unwrap-panic (map-get? deposits a)) (unwrap-panic (map-get? deposits b)))',
    '(define-read-only (differs (a (optional uint)) (b (optional uint))) (not (is-eq a b)))',
    '(tuple (is-some (is-some o)) (is-none (is-none o)) (is-ok (is-ok r)) (is-err (is-err r)))',
    '(tuple (len (len xs)) (at (index-of? xs x)) (first (element-at? xs u0)) (far (element-at? xs u9)))',
    '(append (concat a b) x)',
    '(list a (+ a u1) (* a u2))',
    '(list (list a tx-sender) (list))',
    '(var-set queue (list a u7))',
    '(tuple (merged (merge a b)) (part (slice? s u1 u3)) (standard (is-standard who)) (balance (stx-get-balance who)) (size (len (list u1 u2 u3))))',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
}

function checkBehaviour(sim) {
  const accounts = sim.getAccounts();
  const alice = accounts.get('wallet_1'), bob = accounts.get('wallet_2');
  const self = sim.deployer + '.stdlib';
  const read = (name, ...args) => sim.callReadOnlyFn('stdlib', name, args, alice).result;
  const call = (name, args, sender = alice) => sim.callPublicFn('stdlib', name, args, sender);
  const stx = who => sim.getAssetsMap().get('STX').get(who) ?? 0n;
  const events = (receipt, kind) => receipt.events.filter(e => e.event === kind).map(e => e.data);

  // Real STX transfer: balances before and after, event, then the three refusals of the VM.
  const start = { alice: stx(alice), bob: stx(bob) };
  assert.ok(start.alice > 1_000_000n);
  assert.deepEqual(read('balance-of', Cl.principal(alice)), Cl.uint(start.alice));
  const paid = call('pay', [Cl.uint(250), Cl.principal(bob)]);
  assert.deepEqual(paid.result, Cl.ok(Cl.bool(true)));
  assert.deepEqual(events(paid, 'stx_transfer_event'), [{ amount: '250', memo: '', recipient: bob, sender: alice }]);
  assert.equal(stx(alice), start.alice - 250n);
  assert.equal(stx(bob), start.bob + 250n);
  assert.deepEqual(read('balance-of', Cl.principal(alice)), Cl.uint(start.alice - 250n));
  assert.deepEqual(read('balance-of', Cl.principal(bob)), Cl.uint(start.bob + 250n));
  assert.deepEqual(read('unlocked', Cl.principal(bob)), Cl.uint(start.bob + 250n));
  for (const [amount, recipient, code] of [[0n, bob, 3], [1n, alice, 2], [10n ** 20n, bob, 1]]) {
    const refused = call('pay', [Cl.uint(amount), Cl.principal(recipient)]);
    assert.deepEqual(refused.result, Cl.error(Cl.uint(code)), 'stx.transfer refused ' + code);
    assert.deepEqual(refused.events, []);
  }
  assert.equal(stx(alice), start.alice - 250n);
  assert.equal(stx(bob), start.bob + 250n);

  // Memo, qualified form, burn, deposit to the contract itself.
  const memo = call('pay-memo', [Cl.uint(40), Cl.principal(bob), Cl.bufferFromHex('c0ffee')]);
  assert.deepEqual(memo.result, Cl.ok(Cl.bool(true)));
  assert.deepEqual(events(memo, 'stx_transfer_event'), [{ amount: '40', memo: 'c0ffee', recipient: bob, sender: alice }]);
  const qualified = call('qualified-pay', [Cl.uint(10), Cl.principal(bob)]);
  assert.deepEqual(events(qualified, 'stx_transfer_event'), [{ amount: '10', memo: '', recipient: bob, sender: alice }]);
  assert.equal(stx(bob), start.bob + 300n);
  const liquid = read('liquid').value;
  const burnt = call('burn', [Cl.uint(100)]);
  assert.deepEqual(burnt.result, Cl.ok(Cl.bool(true)));
  assert.deepEqual(events(burnt, 'stx_burn_event'), [{ amount: '100', sender: alice }]);
  assert.equal(stx(alice), start.alice - 400n);
  assert.equal(read('liquid').value, liquid - 100n);
  assert.equal(stx(self), 0n);
  const deposit = call('deposit', [Cl.uint(1_000)], bob);
  assert.deepEqual(deposit.result, Cl.ok(Cl.uint(1_000)));
  assert.deepEqual(events(deposit, 'stx_transfer_event'), [{ amount: '1000', memo: '', recipient: self, sender: bob }]);
  assert.equal(stx(self), 1_000n);
  assert.equal(stx(bob), start.bob + 300n - 1_000n);
  assert.deepEqual(read('balance-of', Cl.principal(self)), Cl.uint(1_000));
  // A deposit refused by the VM is propagated by ? and writes nothing.
  assert.deepEqual(call('deposit', [Cl.uint(0)], bob).result, Cl.error(Cl.uint(3)));
  assert.deepEqual(sim.getMapEntry('stdlib', 'deposits', Cl.principal(bob)), Cl.some(Cl.uint(1_000)));

  // Context: identities, heights that follow the simnet, chain.
  const context = read('context').value;
  assert.deepEqual(context.sender, Cl.principal(alice));
  assert.deepEqual(context.caller, Cl.principal(alice));
  assert.deepEqual(context.sponsor, Cl.none());
  assert.deepEqual(context.self, Cl.principal(self));
  assert.deepEqual(context.height, Cl.uint(sim.stacksBlockHeight));
  assert.deepEqual(context['burn-height'], Cl.uint(sim.burnBlockHeight));
  assert.ok(context['tenure-height'].value > 0n);
  assert.ok(context.time.value > 1_600_000_000n);
  assert.deepEqual(context['chain-id'], Cl.uint(0x80000000));
  assert.deepEqual(context.mainnet, Cl.bool(false));
  assert.ok(['true', 'false'].includes(context.regtest.type));
  sim.mineEmptyBurnBlocks(3);
  const later = read('context').value;
  assert.deepEqual(later.height, Cl.uint(sim.stacksBlockHeight));
  assert.deepEqual(later['burn-height'], Cl.uint(sim.burnBlockHeight));
  assert.equal(later['burn-height'].value, context['burn-height'].value + 3n);
  assert.ok(later.height.value > context.height.value);
  assert.ok(later['tenure-height'].value > context['tenure-height'].value);
  assert.ok(later.time.value >= context.time.value);

  // contract.of and the three receivers of a contract call.
  const echo = Cl.contractPrincipal(sim.deployer, 'echo');
  assert.deepEqual(call('target', [echo]).result, Cl.ok(echo));
  assert.deepEqual(call('relay', [echo, Cl.uint(20)]).result, Cl.ok(Cl.uint(41)));
  assert.deepEqual(call('relay', [echo, Cl.uint(101)]).result, Cl.error(Cl.uint(1)));

  // x!: content of some or of ok; otherwise the transaction aborts, no write kept.
  assert.deepEqual(read('deposited', Cl.principal(bob)), Cl.uint(1_000));
  assert.deepEqual(read('same-deposit', Cl.principal(bob), Cl.principal(bob)), Cl.bool(true));
  assert.deepEqual(read('forced', Cl.ok(Cl.uint(4))), Cl.uint(5));
  assert.deepEqual(read('differs', Cl.some(Cl.uint(1)), Cl.some(Cl.uint(2))), Cl.bool(true));
  assert.deepEqual(read('differs', Cl.none(), Cl.none()), Cl.bool(false));
  assert.throws(() => read('deposited', Cl.principal(alice)), /UnwrapFailure/);
  assert.throws(() => read('same-deposit', Cl.principal(bob), Cl.principal(alice)), /UnwrapFailure/);
  assert.throws(() => read('forced', Cl.error(Cl.uint(4))), /UnwrapFailure/);
  assert.deepEqual(call('strict', [Cl.principal(bob)]).result, Cl.ok(Cl.uint(1_000)));
  assert.deepEqual(sim.getDataVar('stdlib', 'calls'), Cl.uint(1));
  assert.throws(() => call('strict', [Cl.principal(alice)]), /UnwrapFailure/);
  assert.deepEqual(sim.getDataVar('stdlib', 'calls'), Cl.uint(1), 'write rolled back by the abort');
  assert.deepEqual(read('lookup', Cl.principal(alice)), Cl.error(Cl.uint(404)));

  // Value methods.
  const flags = (some, none, ok, err) =>
    Cl.tuple({ 'is-some': Cl.bool(some), 'is-none': Cl.bool(none), 'is-ok': Cl.bool(ok), 'is-err': Cl.bool(err) });
  assert.deepEqual(read('inspect', Cl.some(Cl.uint(1)), Cl.ok(Cl.uint(1))), flags(true, false, true, false));
  assert.deepEqual(read('inspect', Cl.none(), Cl.error(Cl.uint(1))), flags(false, true, false, true));
  assert.deepEqual(read('known', Cl.principal(bob)), Cl.bool(true));
  assert.deepEqual(read('known', Cl.principal(alice)), Cl.bool(false));
  const uints = (...values) => Cl.list(values.map(v => Cl.uint(v)));
  assert.deepEqual(read('stats', uints(5, 6, 7), Cl.uint(7)),
    Cl.tuple({ len: Cl.uint(3), at: Cl.some(Cl.uint(2)), first: Cl.some(Cl.uint(5)), far: Cl.none() }));
  assert.deepEqual(read('stats', uints(), Cl.uint(7)),
    Cl.tuple({ len: Cl.uint(0), at: Cl.none(), first: Cl.none(), far: Cl.none() }));
  assert.deepEqual(read('joined', uints(1, 2), uints(3), Cl.uint(9)), uints(1, 2, 3, 9));
  assert.deepEqual(read('joined', uints(), uints(), Cl.uint(9)), uints(9));
  assert.deepEqual(read('label', Cl.stringAscii('lucid')),
    Cl.tuple({ text: Cl.stringAscii('stx-lucid!'), len: Cl.uint(10), dash: Cl.some(Cl.uint(3)) }));

  // List literals, empty list included.
  assert.deepEqual(read('triple', Cl.uint(4)), uints(4, 5, 8));
  assert.deepEqual(read('pairs', Cl.principal(bob)),
    Cl.list([Cl.list([Cl.principal(bob), Cl.principal(alice)]), Cl.list([])]));
  assert.deepEqual(read('pending'), uints());
  assert.deepEqual(call('reset', [Cl.uint(3)]).result, Cl.ok(Cl.uint(2)));
  assert.deepEqual(read('pending'), uints(3, 7));

  // clarity:: with primitives whose arguments are evaluated, including former "special forms".
  assert.deepEqual(read('qualified', Cl.tuple({ x: Cl.uint(1) }), Cl.tuple({ y: Cl.uint(2) }), Cl.stringAscii('abcdef'), Cl.principal(bob)),
    Cl.tuple({
      merged: Cl.tuple({ x: Cl.uint(1), y: Cl.uint(2) }), part: Cl.some(Cl.stringAscii('bc')),
      standard: Cl.bool(true), balance: Cl.uint(stx(bob)), size: Cl.uint(3),
    }));
}

function checkRejections() {
  const file = join(temporary, 'Rejected.luc');
  // Contract body, text the diagnostic must point at (null: position left free), message.
  const cases = [
    ['readonly fn f(): uint { let block = 1u; return block; }', 'block = 1u', '`block` is a reserved root of Lucid (block.height, block.time, block.burn_height, block.tenure_height, block.info(height).property, block.tenure_info(height).property, block.burn_info(burn_height).property)'],
    ['readonly fn stx(): uint { return 1u; }', 'stx()', '`stx` is a reserved root of Lucid'],
    ['readonly fn f(chain: uint): uint { return chain; }', 'chain: uint', '`chain` is a reserved root'],
    ['readonly fn f(): uint { return block.number; }', 'number;', '`block.number` does not exist; available: block.height, block.time, block.burn_height, block.tenure_height'],
    ['public fn f(to: principal): Result<bool, uint> { return stx.transfer(1u, to); }', 'transfer(1u', '`stx.transfer` expects 3 arguments (amount, sender, recipient), found 2'],
    ['readonly fn f(p: principal): principal { return contract.of(p); }', 'p); }', '`contract.of` expects the name of a parameter of type Trait<I>'],
    ['readonly fn f(xs: List<uint, 4>): List<uint, 5> { return xs.push(1u); }', 'push(1u)', 'unknown method `push` on a value; a list is not modified: `xs.append(x)` returns a new list;'],
    ['public fn f(token: principal): Result<bool, uint> { return token.transfer(1u); }', 'transfer(1u)', 'A contract call is written on a Trait<I> parameter, on a `.contract` literal or on a constant that holds one'],
    ['readonly fn f(x: uint?, y: uint): bool { return x!==y; }', '!==y', '`!==` is ambiguous: write `x! == y` or `(x!) == y`'],
    ['private fn inc(n: uint): uint { return n + 1u; } readonly fn f(xs: List<uint, 3>): List<uint, 3> { return clarity::map(inc, xs); }', 'clarity::map', '`map` requires its Clarity syntactic position (special form with an argument that is not an evaluated expression: use the Lucid form `sequence.map(f, …sequences)` or a clarity<T> { (map …) } block)'],
    ['import { reader as R } from .reader-trait; readonly fn f(t: Trait<R>): principal { return clarity::contract_of(t); }', 'clarity::contract_of', 'use the Lucid form `contract.of(target)`'],
    ['readonly fn f(s: Ascii<4>): Ascii<4>? { return clarity::slice(s, 0u, 1u); }', 'clarity::slice', 'unknown Clarity primitive `slice`; close names: slice?'],
    // Types checked by the type checker, at the position of the faulty expression.
    ['readonly fn f(x: uint): uint { return x!; }', 'x!;', '`!` expects an optional value (T?) or a Result, found uint'],
    ['readonly fn f(x: uint): bool { return x.is_some(); }', 'x.is_some()', '`.is_some()` applies to an optional value (T?), found uint'],
    ['readonly fn f(x: uint): uint { return x.len(); }', 'x.len()', '`.len()` applies to a list, a buffer or a string, found uint'],
    ['readonly fn f(): List<uint, 2> { return [1u, true]; }', 'true]', 'list elements of different types: uint before, bool here'],
    ['readonly fn f(): uint? { return [].index_of(1u); }', '[].index_of', '`.index_of(item)` on a list that is always empty: the type of its elements is undetermined'],
  ];
  const deps = dependencies.flatMap(dep => ['--dep', dep + '=' + join(folder, dep + '.clar')]);
  const prefix = 'contract Rejected { ';
  for (const [written, anchor, message] of cases) {
    // An import at the head of the case goes on its own line, before `contract`.
    const [, imports, body] = written.match(/^((?:import [^;]*; )*)(.*)$/s);
    const line = imports ? 2 : 1;
    const column = anchor === null ? null : prefix.length + body.indexOf(anchor) + 1;
    writeFileSync(file, (imports ? imports.trim() + '\n' : '') + 'contract Rejected { ' + body + ' }\n');
    const result = spawnSync(compiler, [file, '--clarinet', clarinet, ...deps], { encoding: 'utf8' });
    assert.notEqual(result.status, 0, body);
    assert.equal(result.stdout, '', body);
    assert.ok(result.stderr.includes(message), body + ' → ' + result.stderr);
    if (column !== null) assert.ok(result.stderr.includes('Rejected.luc:' + line + ':' + column + ': error: '), body + ' → ' + result.stderr);
  }
}

try {
  const { sim, code } = await start('4.1');
  checkShape(code);
  checkBehaviour(sim);
  checkRejections();
  console.log('stdlib: stx, context, x!, value methods, lists and clarity:: run in Clarity 7 (epoch 4.1)');
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
