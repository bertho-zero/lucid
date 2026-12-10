import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';
import { temporaryFolder } from './temporary.mjs';

// Asset outflows: `as contract`, `restrict assets`, allocations and burn. The Clarity produced is
// run in simnet at epoch 4.1 (Clarity 7). Each scenario checks the result, the STX and token
// balances, the events and the state variable `log`, which tells which writes survived. A body
// that ends with a response gives it inside the result of the block (v0.18): read by `match`,
// `?`, `!` and `?? return`, with an allowance exceeded, and a called contract that fails.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-assets-');
const folder = join(root, 'tests', 'assets');
const deps = ['--dep', 'taker=' + join(folder, 'taker.clar')];
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

async function start(epoch) {
  const name = 'assets' + epoch.replace('.', '');
  run(clarinet, ['new', name]);
  const project = join(temporary, name);
  const target = join(project, 'contracts', 'assets.clar');
  run(compiler, [join(folder, 'Assets.luc'), '--epoch', epoch, '--clarinet', clarinet, ...deps, '-o', target]);
  copyFileSync(join(folder, 'taker.clar'), join(project, 'contracts', 'taker.clar'));
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + ['taker', 'assets'].map(contract =>
    '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "' + epoch + '"\n').join(''));
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, epoch);
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    '(define-public (pay-out (allowed uint) (amount uint) (to principal)) (as-contract? ((with-stx allowed)) (var-set log (+ (var-get log) u1)) (try! (stx-transfer? amount current-contract to))))',
    '(as-contract? () (try! (stx-transfer? amount tx-sender to)) true)',
    '(as-contract? ((with-all-assets-unsafe)) (try! (stx-transfer? amount tx-sender to)) true)',
    '(try! (as-contract? ((with-stx allowed)) (try! (stx-transfer? amount tx-sender to)) true))',
    '(let ((left (unwrap! (as-contract? ((with-stx allowed)) (try! (stx-transfer? amount tx-sender to)) (stx-get-balance tx-sender)) ERR_LIMIT)))',
    '(match (as-contract? ((with-stx allowed)) (try! (stx-transfer? amount tx-sender to))) done',
    '(asserts! (is-eq amount u0) (ok (err u42)))',
    '(unwrap! bonus (err u66))',
    '(as-contract? ((with-stx (mark u1)) (with-ft current-contract "coin" (mark u2)))',
    '(as-contract? ((with-stx stx-allowed) (with-ft current-contract "coin" coin-allowed) (with-nft current-contract "art" ids))',
    '(as-contract? ((with-ft current-contract name allowed))',
    '(as-contract? ((with-ft current-contract "*" allowed) (with-nft current-contract "*" (list)))',
    '(try! (ft-transfer? gold-bar bars tx-sender to))',
    '(ok (as-contract? ((with-stx outer)) (try! (as-contract? ((with-stx inside)) (try! (stx-transfer? amount tx-sender to))))))',
    '(restrict-assets? tx-sender ((with-stx allowed)) (var-set log u44) (try! (contract-call? .taker take amount)))',
    '(restrict-assets? owner () (try! (contract-call? .taker take amount)))',
    '(restrict-assets? tx-sender ((with-ft current-contract "coin" allowed)) (try! (ft-transfer? coin coins tx-sender to)))',
    '(define-public (burn-coin (amount uint)) (ft-burn? coin amount tx-sender))',
    '(define-public (burn-art (id uint)) (nft-burn? art id tx-sender))',
    '(try! (ft-burn? coin coins tx-sender))',
    '(try! (nft-burn? art id tx-sender))',
    '(as-contract? ((with-stx allowed)) (try! (stx-burn? amount tx-sender)))',
    '(try! (stx-transfer? amount tx-sender to)) (unwrap-panic bonus))',
    // A body that ends with a response (v0.18): `(some r)`, then a `match`, or `unwrap-panic` after
    // the operator.
    '(let ((given (match (as-contract? ((with-stx allowed)) (var-set log u12) (some (stx-transfer? amount tx-sender to))) lucid-ok-0 (ok (unwrap-panic lucid-ok-0)) lucid-err-1 (err lucid-err-1))))',
    '(unwrap-panic (try! (as-contract? ((with-stx allowed)) (var-set log u13) (some (stx-transfer? amount tx-sender to)))))',
    '(unwrap-panic (unwrap-panic (as-contract? ((with-stx allowed)) (some (stx-transfer? amount tx-sender to)))))',
    '(unwrap-panic (unwrap! (as-contract? ((with-stx allowed)) (var-set log u14) (some (stx-transfer? amount tx-sender to))) ERR_LIMIT))',
    '(unwrap-panic (try! (as-contract? () (var-set log u31) (some (contract-call? .taker count fail)))))',
    '(ok (match (restrict-assets? tx-sender ((with-stx allowed)) (var-set log u46) (some (contract-call? .taker take amount))) lucid-ok-2 (ok (unwrap-panic lucid-ok-2)) lucid-err-3 (err lucid-err-3)))',
    '(unwrap-panic (try! (restrict-assets? tx-sender ((with-stx allowed)) (var-set log u47) (some (contract-call? .taker take amount)))))',
    '(unwrap-panic (unwrap! (restrict-assets? tx-sender ((with-stx allowed)) (some (contract-call? .taker take amount))) ERR_LIMIT))',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
}

function checkBehaviour(sim) {
  const accounts = sim.getAccounts();
  const alice = accounts.get('wallet_1'), bob = accounts.get('wallet_2');
  const self = sim.deployer + '.assets', taker = sim.deployer + '.taker';
  const u = Cl.uint, p = Cl.principal, ok = Cl.ok, err = Cl.error, yes = Cl.bool(true);
  const uints = (...values) => Cl.list(values.map(v => u(v)));
  const balance = (asset, who) => sim.getAssetsMap().get(asset)?.get(who) ?? 0n;
  const stx = who => balance('STX', who);
  const coin = who => balance('.assets.coin', who);
  const bars = who => balance('.assets.gold-bar', who);
  const owner = id => sim.callReadOnlyFn('assets', 'get-owner', [u(id)], alice).result;
  const log = () => sim.getDataVar('assets', 'log').value;
  const watched = () => [stx(self), stx(alice), stx(bob), stx(taker), coin(self), coin(alice), coin(bob), bars(self), bars(bob)];
  // Plays a call after resetting `log` and returns the result, the balance differences
  // (contract, alice, bob, taker in STX; contract, alice, bob in coin; contract, bob in gold-bar),
  // the events and the final value of `log`.
  const play = (name, args, sender = alice) => {
    sim.callPublicFn('assets', 'reset', [], alice);
    const before = watched();
    const receipt = sim.callPublicFn('assets', name, args, sender);
    const delta = watched().map((value, i) => value - before[i]);
    return { result: receipt.result, delta, log: log(), events: receipt.events.map(e => e.event) };
  };
  const still = [0n, 0n, 0n, 0n, 0n, 0n, 0n, 0n, 0n];
  const moved = changes => still.map((_, i) => changes[i] ?? 0n);
  // No write, no movement, no event: everything the call did is rolled back.
  const undone = (outcome, result, label) => {
    assert.deepEqual(outcome.result, result, label);
    assert.deepEqual(outcome.delta, still, label + ': balances unchanged');
    assert.deepEqual(outcome.events, [], label + ': no event');
  };

  assert.deepEqual(sim.callPublicFn('assets', 'fund', [u(100_000)], alice).result, ok(yes));
  for (const id of [1, 2, 3, 4, 5, 6])
    assert.deepEqual(sim.callPublicFn('assets', 'mint-self', [u(1_000), u(id)], alice).result, ok(yes));
  assert.deepEqual(sim.callPublicFn('assets', 'mint-to', [u(500), u(50), p(alice)], alice).result, ok(yes));
  assert.equal(stx(self), 100_000n);
  assert.equal(coin(self), 6_000n);

  // 1. Allowed outgoing transfer: ok(value of the body), write of the body kept.
  let o = play('pay-out', [u(100), u(100), p(bob)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 0: -100n, 2: 100n }));
  assert.deepEqual(o.events, ['stx_transfer_event']);
  assert.equal(o.log, 1n);

  // 2. Allocation exceeded: err(index of the allocation), body rolled back (transfer and write).
  o = play('pay-out', [u(100), u(101), p(bob)]);
  undone(o, err(u(0)), 'stx allocation exceeded');
  assert.equal(o.log, 0n);
  // No allocation for the asset that leaves: err(u128), including without `with`.
  undone(play('pay-nothing', [u(1), p(bob)]), err(u(128)), 'no allocation');
  // all_assets_unsafe: no limit.
  o = play('pay-unsafe', [u(5_000), p(bob)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 0: -5_000n, 2: 5_000n }));

  // 3. The result handled by ?, ?? return and match.
  o = play('pay-try', [u(10), u(10), p(bob)]);
  assert.deepEqual(o.result, ok(u(stx(self))));
  assert.deepEqual(o.delta, moved({ 0: -10n, 2: 10n }));
  assert.equal(o.log, 3n);
  o = play('pay-try', [u(10), u(11), p(bob)]);
  undone(o, err(u(0)), '? propagates the index of the allocation');
  assert.equal(o.log, 0n, 'the public function returned err: its write is rolled back');
  assert.deepEqual(play('pay-or-limit', [u(10), u(10), p(bob)]).result, ok(u(stx(self))));
  undone(play('pay-or-limit', [u(10), u(11), p(bob)]), err(u(900)), '?? return replaces the index');
  assert.deepEqual(play('pay-code', [u(10), u(10), p(bob)]).result, ok(Cl.tuple({ paid: yes, code: u(0) })));
  o = play('pay-code', [u(10), u(11), p(bob)]);
  undone(o, ok(Cl.tuple({ paid: Cl.bool(false), code: u(1_000) })), 'match on the overflow');

  // 4. Failure of the body: the ? of the body exits the enclosing function with the error of the body.
  o = play('body-try', [u(100), u(50), p(bob)]);
  undone(o, err(u(55)), '? in the body');
  assert.equal(o.log, 0n, 'neither 77 (body) nor 99 (rest): the public function returned err');
  // Clarity exception: if an allocation is exceeded when the body exits, the exit is replaced
  // by err(index), the body is rolled back and the function continues.
  o = play('body-try', [u(10), u(50), p(bob)]);
  undone(o, ok(err(u(0))), 'exit of the body with an exceeded allocation');
  assert.equal(o.log, 99n, 'write of the body rolled back, rest of the function run');
  // A transfer refused by the VM in the body is an ordinary error, propagated by ?.
  undone(play('pay-out', [u(100), u(0), p(bob)]), err(u(3)), 'stx.transfer(0) in the body');

  // require with an ok exit: the function is exited, the writes of the body are kept.
  o = play('body-require', [u(100), u(50), p(bob)]);
  assert.deepEqual(o.result, ok(err(u(42))));
  assert.deepEqual(o.delta, moved({ 0: -50n, 2: 50n }));
  assert.equal(o.log, 5n, 'write of the body kept, rest not run');
  o = play('body-require', [u(10), u(50), p(bob)]);
  undone(o, ok(err(u(0))), 'require in the body, allocation exceeded');
  assert.equal(o.log, 6n);
  o = play('body-require', [u(10), u(0), p(bob)]);
  undone(o, err(u(3)), 'zero transfer');
  // ?? return in the body.
  o = play('body-unwrap', [u(100), u(50), p(bob), Cl.some(u(7))]);
  assert.deepEqual(o.result, ok(ok(u(7))));
  assert.equal(o.log, 6n);
  o = play('body-unwrap', [u(100), u(50), p(bob), Cl.none()]);
  undone(o, err(u(66)), '?? return in the body');
  o = play('body-unwrap', [u(10), u(50), p(bob), Cl.none()]);
  undone(o, ok(err(u(0))), '?? return in the body, allocation exceeded');
  assert.equal(o.log, 6n);
  // x! in the body: the transaction aborts, unless an allocation is already exceeded.
  assert.deepEqual(play('body-force', [u(100), u(50), p(bob), Cl.some(u(7))]).result, ok(ok(u(7))));
  const held = stx(self);
  assert.throws(() => play('body-force', [u(100), u(50), p(bob), Cl.none()]), /UnwrapFailure/);
  assert.equal(stx(self), held, 'abort: transfer rolled back');
  o = play('body-force', [u(10), u(50), p(bob), Cl.none()]);
  undone(o, ok(err(u(0))), 'x! in the body, allocation exceeded');
  assert.equal(o.log, 6n);
  // In a private function, ? exits only this function: the caller receives the error and the
  // effects of the body, within the limits of the allocation, are kept.
  o = play('via-private', [p(bob)]);
  assert.deepEqual(o.result, ok(Cl.tuple({ r: err(u(55)), seen: u(21) })));
  assert.deepEqual(o.delta, moved({ 0: -5n, 2: 5n }));

  // 5. Identities: the body of `as contract` sees the contract, the one of `restrict assets`
  // keeps the caller.
  const pair = who => Cl.tuple({ sender: p(who), caller: p(who) });
  assert.deepEqual(play('who', []).result,
    ok(Cl.tuple({ outer: pair(alice), inside: pair(self), restricted: pair(alice) })));
  // The allocations are evaluated once, in order, before the body.
  assert.deepEqual(play('order', [p(bob)]).result, ok(u(121)));

  // 6. Multiple allocations: each asset has its own; the index is the one of the first
  // allocation exceeded in the order of the list.
  o = play('several', [u(10), u(5), uints(1, 2), u(10), u(5), u(1), p(bob)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 0: -10n, 2: 10n, 4: -5n, 6: 5n }));
  assert.deepEqual(o.events, ['stx_transfer_event', 'ft_transfer_event', 'nft_transfer_event']);
  undone(play('several', [u(10), u(5), uints(2), u(11), u(5), u(2), p(bob)]), err(u(0)), 'stx exceeded');
  undone(play('several', [u(10), u(5), uints(2), u(10), u(6), u(2), p(bob)]), err(u(1)), 'coin exceeded');
  undone(play('several', [u(10), u(5), uints(3), u(10), u(5), u(2), p(bob)]), err(u(2)), 'NFT not in the list');
  undone(play('several', [u(10), u(5), uints(), u(0), u(0), u(2), p(bob)]), err(u(2)), 'empty identifier list');
  undone(play('several', [u(10), u(5), uints(3), u(11), u(6), u(2), p(bob)]), err(u(0)), 'three overflows');
  undone(play('several', [u(10), u(5), uints(3), u(10), u(6), u(2), p(bob)]), err(u(1)), 'two overflows');
  // Two allocations for the same asset are two caps: the smaller one wins.
  undone(play('two-caps', [u(10), u(5), u(7), p(bob)]), err(u(1)), 'second cap');
  undone(play('two-caps', [u(5), u(10), u(7), p(bob)]), err(u(0)), 'first cap');
  assert.deepEqual(play('two-caps', [u(10), u(5), u(5), p(bob)]).result, ok(yes));
  // Token name: exact, or "*" for all the tokens of the contract (one cap per token).
  assert.deepEqual(play('named', [Cl.stringAscii('coin'), u(10), u(10), p(bob)]).result, ok(yes));
  undone(play('named', [Cl.stringAscii('gold-bar'), u(10), u(10), p(bob)]), err(u(128)), 'allocation for another token');
  assert.throws(() => play('named', [Cl.stringAscii('bad name'), u(10), u(10), p(bob)]), /BadTokenName/);
  o = play('wildcard', [u(10), u(10), u(10), p(bob)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 4: -10n, 6: 10n, 7: -10n, 8: 10n }));
  undone(play('wildcard', [u(10), u(10), u(11), p(bob)]), err(u(0)), '"*" cap exceeded by one token');
  // Nested blocks: each checks its own allocations.
  assert.deepEqual(play('nested', [u(100), u(10), u(10), p(bob)]).result, ok(ok(yes)));
  undone(play('nested', [u(100), u(10), u(11), p(bob)]), err(u(0)), 'inner block, propagated by ?');
  undone(play('nested', [u(5), u(10), u(10), p(bob)]), ok(err(u(0))), 'outer block');

  // A body that ends with a response (v0.18): the block gives `ok(r)`, `r` the response of the
  // body, when the allowances held, and `err(i)` otherwise. Read by `match`: the err of the body
  // keeps what the body wrote, the function returning ok; an allowance exceeded undoes it.
  o = play('give-match', [u(100), u(100), p(bob)]);
  assert.deepEqual(o.result, ok(Cl.tuple({ paid: yes, code: u(0) })));
  assert.deepEqual(o.delta, moved({ 0: -100n, 2: 100n }));
  assert.equal(o.log, 12n);
  o = play('give-match', [u(100), u(0), p(bob)]);
  undone(o, ok(Cl.tuple({ paid: Cl.bool(false), code: u(3) })), 'the err of the body, read by match');
  assert.equal(o.log, 12n, 'the write of the body kept');
  o = play('give-match', [u(100), u(101), p(bob)]);
  undone(o, ok(Cl.tuple({ paid: Cl.bool(false), code: u(1_000) })), 'the allowance exceeded, read by match');
  assert.equal(o.log, 0n);
  // `?` propagates the error of the block, then gives the response of the body.
  o = play('give-try', [u(100), u(100), p(bob)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 0: -100n, 2: 100n }));
  assert.equal(o.log, 13n);
  o = play('give-try', [u(100), u(0), p(bob)]);
  undone(o, err(u(3)), '? gives the err of the body');
  assert.equal(o.log, 0n, 'the public function returned err: the write of the body is undone');
  undone(play('give-try', [u(100), u(101), p(bob)]), err(u(0)), '? propagates the allowance exceeded');
  // `!`: the response of the body, the transaction aborted when an allowance is exceeded.
  assert.deepEqual(play('give-force', [u(100), u(100), p(bob)]).result, ok(yes));
  undone(play('give-force', [u(100), u(0), p(bob)]), err(u(3)), '! gives the err of the body');
  const kept = stx(self);
  assert.throws(() => play('give-force', [u(100), u(101), p(bob)]), /UnwrapFailure/);
  assert.equal(stx(self), kept, 'abort: transfer undone');
  // `?? return e`: e for the allowance exceeded, the response of the body otherwise.
  o = play('give-or-limit', [u(100), u(100), p(bob)]);
  assert.deepEqual(o.result, ok(yes));
  assert.equal(o.log, 15n);
  undone(play('give-or-limit', [u(100), u(0), p(bob)]), err(u(3)), '?? return gives the err of the body');
  undone(play('give-or-limit', [u(100), u(101), p(bob)]), err(u(900)), '?? return replaces the allowance exceeded');
  // A call that fails at the end of the body: its write undone at its contract-call?, the
  // write of the body kept.
  const calls = () => sim.callReadOnlyFn('taker', 'get-calls', [], alice).result;
  o = play('relay', [Cl.bool(true)]);
  assert.deepEqual(o.result, ok(Cl.tuple({ r: err(u(71)), seen: u(31) })));
  assert.deepEqual(calls(), u(0), 'the write of the callee undone');
  assert.equal(o.log, 31n);
  o = play('relay', [Cl.bool(false)]);
  assert.deepEqual(o.result, ok(Cl.tuple({ r: ok(u(1)), seen: u(31) })));
  assert.deepEqual(calls(), u(1));

  // 7. restrict assets: the called contract takes from tx.sender what the allocation allows, no more.
  o = play('guarded', [u(100), u(100)]);
  assert.deepEqual(o.result, ok(ok(yes)));
  assert.deepEqual(o.delta, moved({ 1: -100n, 3: 100n }));
  assert.equal(o.log, 44n);
  o = play('guarded', [u(100), u(101)]);
  undone(o, ok(err(u(0))), 'the called contract takes more than allowed');
  assert.equal(o.log, 0n, 'write of the body rolled back');
  undone(play('guarded', [u(0), u(1)]), ok(err(u(0))), 'zero allocation');
  assert.deepEqual(play('guarded-try', [u(100), u(40)]).delta, moved({ 1: -40n, 3: 40n }));
  o = play('guarded-try', [u(100), u(101)]);
  undone(o, err(u(0)), 'restrict assets propagated by ?');
  assert.equal(o.log, 0n);
  undone(play('guarded-fail', [u(100), u(50)]), err(u(70)), 'error of the called contract');
  o = play('guarded-fail', [u(10), u(50)]);
  undone(o, ok(err(u(0))), 'error of the called contract, allocation exceeded');
  assert.equal(o.log, 8n);
  // Only the designated owner is protected: watching bob does not protect alice.
  o = play('guarded-other', [p(bob), u(50)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 1: -50n, 3: 50n }));
  undone(play('guarded-other', [p(alice), u(50)]), err(u(128)), 'no allocation for alice');
  assert.deepEqual(play('guarded-coin', [u(20), u(20), p(bob)]).delta, moved({ 5: -20n, 6: 20n }));
  undone(play('guarded-coin', [u(20), u(21), p(bob)]), err(u(0)), 'token of tx.sender');
  // A body that ends with a response (v0.18), the response of the called contract.
  o = play('guarded-give', [u(100), u(100)]);
  assert.deepEqual(o.result, ok(ok(ok(yes))));
  assert.deepEqual(o.delta, moved({ 1: -100n, 3: 100n }));
  assert.equal(o.log, 46n);
  o = play('guarded-give', [u(100), u(0)]);
  undone(o, ok(ok(err(u(3)))), 'the err of the called contract, inside the result');
  assert.equal(o.log, 46n, 'the write of the body kept');
  o = play('guarded-give', [u(100), u(101)]);
  undone(o, ok(err(u(0))), 'the called contract takes more than allowed');
  assert.equal(o.log, 0n);
  o = play('guarded-give-try', [u(100), u(40)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 1: -40n, 3: 40n }));
  assert.equal(o.log, 47n);
  undone(play('guarded-give-try', [u(100), u(0)]), err(u(3)), 'restrict assets, ? gives the err of the body');
  undone(play('guarded-give-try', [u(100), u(101)]), err(u(0)), 'restrict assets, ? propagates the allowance exceeded');
  assert.deepEqual(play('guarded-give-or', [u(100), u(40)]).log, 48n);
  undone(play('guarded-give-or', [u(100), u(0)]), err(u(3)), 'restrict assets, ?? return gives the err of the body');
  undone(play('guarded-give-or', [u(100), u(101)]), err(u(900)), 'restrict assets, ?? return replaces the allowance exceeded');

  // 8. burn: outside a block, then from the contract, where the burn counts as an outflow.
  o = play('burn-coin', [u(30)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 5: -30n }));
  assert.deepEqual(o.events, ['ft_burn_event']);
  undone(play('burn-coin', [u(10_000)]), err(u(1)), 'insufficient balance');
  assert.deepEqual(owner(50), Cl.some(p(alice)));
  o = play('burn-art', [u(50)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.events, ['nft_burn_event']);
  assert.deepEqual(owner(50), Cl.none());
  undone(play('burn-art', [u(50)]), err(u(3)), 'NFT already burnt');
  assert.deepEqual(owner(4), Cl.some(p(self)));
  o = play('burn-held', [u(10), uints(4), u(10), u(4)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 4: -10n }));
  assert.deepEqual(o.events, ['ft_burn_event', 'nft_burn_event']);
  assert.deepEqual(owner(4), Cl.none());
  undone(play('burn-held', [u(10), uints(5), u(11), u(0)]), err(u(0)), 'burn beyond the allocation');
  undone(play('burn-held', [u(10), uints(5), u(10), u(6)]), err(u(1)), 'burnt NFT not in the list');
  assert.deepEqual(owner(6), Cl.some(p(self)));
  o = play('burn-stx', [u(10), u(10)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 0: -10n }));
  undone(play('burn-stx', [u(10), u(11)]), err(u(0)), 'STX burn beyond the allocation');
  o = play('move-and-burn', [u(12), u(6), p(bob)]);
  assert.deepEqual(o.result, ok(yes));
  assert.deepEqual(o.delta, moved({ 0: -12n, 2: 6n, 4: -12n, 6: 6n }));
  undone(play('move-and-burn', [u(11), u(6), p(bob)]), err(u(0)), 'transfer and burn added up');
}

function checkRejections() {
  const file = join(temporary, 'Rejected.luc');
  const head = 'fungible coin: Token; nonfungible art: Token<uint>; ';
  // Contract body, text the diagnostic must point at (null: position left free), message.
  const cases = [
    // The body is a block whose value is read: return is not its end (v0.11, a guard before
    // the end exits the function, see tests/flow.mjs).
    ['public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { return true; }; }', 'return true;', 'return is not accepted at the end of the body of `as contract` or `restrict assets`'],
    ['public fn f(a: uint): Result<bool, uint> { return restrict assets of tx.sender { if a > 1u { return err(1u); } else { return ok(true); } }; }', 'return err(1u);', 'To leave the function from the body: a guard `if c { return e; }`, require(c, e), x? or x ?? return e'],
    // A body that ends with a response gives it inside the result of the block (v0.18): where the
    // body was meant to propagate its error, the diagnostic says what ends it.
    ['public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { ok(true) }; }', 'as contract', 'but this value is of type Result<Result<bool, _>, uint>; the ok value must be of type bool, this one is of type Result<bool, _>; the body of `as contract` ends with `ok(…)`, which the block gives as its value: end the body with the value alone, `true`'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { stx.transfer(a, tx.sender, tx.sender) }; }', 'as contract', 'the body of `as contract` ends with a response, which the block gives as its value: to propagate its error, end the body with `stx.transfer(…)?`'],
    ['public fn f(a: uint): Result<bool, uint> { as contract with stx(a) { stx.transfer(a, tx.sender, tx.sender) }?; return ok(true); }', 'as contract', 'ignored response: this statement returns a Result<bool, uint> that nothing handles. Clarity refuses a response left in the middle of a block: handle it with `?`, `?? return e`, `!`, `match` or `let _ = …;`. The body of `as contract` ends with a response'],
    ['public fn f(a: uint): Result<bool, uint> { restrict assets of tx.sender { .taker.take(a) }; return ok(true); }', 'restrict assets', '`let _ = … ;`. The body of `restrict assets` ends with a response, which the block gives as its value: to propagate its error, end the body with `.taker.take(…)?`'],
    ['public fn f(a: uint): Result<bool, uint> { as contract with stx(a) { true }; return ok(true); }', 'as contract', 'ignored result: this block returns a Result<T, uint>'],
    ['public fn f(a: uint): Result<bool, uint> { as contract with stx(a) { true } return ok(true); }', 'return ok(true)', 'the result of this block is a Result<T, uint>'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with stx(a), all_assets_unsafe { true }; }', 'all_assets_unsafe', '`all_assets_unsafe` allows everything and is used alone'],
    ['public fn f(a: uint): Result<bool, uint> { return restrict assets of tx.sender with all_assets_unsafe { true }; }', 'all_assets_unsafe', '`all_assets_unsafe` is accepted only by `as contract`'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with gold(a) { true }; }', 'gold(a)', 'unknown allocation `gold`; allocations: stx(amount), ft(contract, name, amount), ft(token, amount), nft(contract, name, ids), nft(token, ids), staking(amount), pox, all_assets_unsafe'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with stx(a, a) { true }; }', 'stx(a, a)', '`stx(amount)` expects 1 argument, found 2'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with stacking(a) { true }; }', 'stacking(a)', '(`with-stacking`) is unavailable in Clarity 7; since Clarity 6 the allocation is written `staking(amount)`'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with ft(coin, "coin", a) { true }; }', 'ft(coin', '`ft` on the token `coin` of this contract expects 2 arguments (coin, amount), found 3'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with ft(art, a) { true }; }', 'art, a)', '`art` is a non-fungible token: write `nft(art, …)`'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with ft(.taker, "bad name", a) { true }; }', '"bad name"', 'invalid token name "bad name"'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with ft(contract.self, "Coin", a) { true }; }', '"Coin"', '"Coin" is not a fungible token of this contract (declared: coin). Write `ft(token, amount)` with the Lucid name of the token'],
    ['public fn f(a: uint): Result<bool, uint> { return restrict assets tx.sender with stx(a) { true }; }', 'tx.sender with', 'expected `of`: restrict assets of <owner> with … { … }'],
    ['public fn f(a: uint): Result<bool, uint> { return art.burn(a); }', 'art.burn(a)', '`art.burn` expects 2 arguments (id: uint, owner: principal), found 1'],
    ['public fn f(a: uint): Result<bool, uint> { return coin.melt(a, tx.sender); }', 'coin.melt', 'unknown method `melt`'],
    // Types checked by the type checker, at the position of the faulty expression.
    ['public fn f(a: uint): Result<bool, uint> { return as contract with stx(true) { true }; }', 'true) {', 'argument `amount` of allocation `stx`: expected uint, found bool'],
    ['public fn f(a: uint): Result<bool, uint> { return restrict assets of a { true }; }', 'a { true }', 'owner of `restrict assets of`: expected principal, found uint'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract with nft(.taker, "art", a) { true }; }', 'a) { true }', 'argument `ids` of allocation `nft`: expected a list of identifiers, found uint; for a single token: `[id]`'],
    ['public fn f(a: uint): Result<bool, uint> { return as contract { stx.transfer(a, tx.sender, tx.sender); true }; }', 'stx.transfer(', 'ignored response: this statement returns a Result<bool, uint> that nothing handles'],
    ['public fn f(a: uint): Result<bool, bool> { as contract { true }?; return ok(true); }', 'as contract { true }?', '`?` propagates an error of type uint, but `f` is declared to return Result<bool, bool>, whose error is of type bool'],
  ];
  const prefix = 'contract Rejected { ' + head;
  for (const [body, anchor, message] of cases) {
    const column = anchor === null ? null : prefix.length + body.indexOf(anchor) + 1;
    writeFileSync(file, prefix + body + ' }\n');
    const result = spawnSync(compiler, [file, '--clarinet', clarinet, ...deps], { encoding: 'utf8' });
    assert.notEqual(result.status, 0, body);
    assert.equal(result.stdout, '', body);
    assert.ok(result.stderr.includes(message), body + ' → ' + result.stderr);
    if (column !== null) assert.ok(result.stderr.includes('Rejected.luc:1:' + column + ': error: '), body + ' → ' + result.stderr);
  }
}

try {
  const { sim, code } = await start('4.1');
  checkShape(code);
  checkBehaviour(sim);
  checkRejections();
  console.log('assets: as contract, restrict assets, allocations and burn run in Clarity 7 (epoch 4.1), ' +
    'a body that ends with a response read by match, ?, ! and ?? return');
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
