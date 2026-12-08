import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';

const project = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const examples = join(project, 'examples');
const traitName = 'sip-010-trait-ft-standard';
const traitId = 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.' + traitName;
const clarinet = process.env.CLARINET || 'clarinet';
const temporary = mkdtempSync(join(tmpdir(), 'lucid-costs-'));

async function createVM(epoch, kind) {
  const name = kind + epoch.replace('.', '');
  execFileSync(clarinet, ['new', name], { cwd: temporary, stdio: 'pipe' });
  const dir = join(temporary, name);
  const manifest = join(dir, 'Clarinet.toml');
  const requirements = join(dir, '.cache', 'requirements');
  mkdirSync(requirements, { recursive: true });
  // The SIP-010 trait as the compiler ships it (src/traits), for the Clarity Coin of the Cookbook.
  for (const ext of ['clar', 'json']) {
    copyFileSync(join(project, 'src', 'traits', traitId + '.' + ext), join(requirements, traitId + '.' + ext));
  }
  const originalPath = join(examples, 'standards', 'clarity-coin.clar');
  const input = kind === 'original' ? originalPath : join(examples, 'clarity', 'clarity-coin.clar');
  let source = readFileSync(input, 'utf8');
  if (kind === 'padded') {
    const difference = readFileSync(originalPath).length - Buffer.byteLength(source);
    assert.ok(difference >= 3);
    source += ';;' + 'x'.repeat(difference - 3) + '\n';
    assert.equal(Buffer.byteLength(source), readFileSync(originalPath).length);
  }
  writeFileSync(join(dir, 'contracts', 'clarity-coin.clar'), source);
  writeFileSync(join(dir, 'contracts', 'relay.clar'), `(define-constant controller tx-sender)
(define-public (pay (beneficiary principal))
  (begin (asserts! (is-eq tx-sender controller) (err u199))
    (contract-call? .clarity-coin transfer u1 current-contract beneficiary none)))`);
  let config = readFileSync(manifest, 'utf8') + '\n[[project.requirements]]\ncontract_id = "' + traitId + '"\n';
  for (const contract of ['clarity-coin', 'relay']) {
    config += '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "' + epoch + '"\n';
  }
  writeFileSync(manifest, config);
  const vm = await initSimnet(manifest, true, { trackCosts: true, trackCoverage: false });
  assert.equal(vm.currentEpoch, epoch);
  return vm;
}

function scenarios(vm) {
  const owner = vm.deployer, alice = vm.getAccounts().get('wallet_1'), bob = vm.getAccounts().get('wallet_2');
  const relay = owner + '.relay';
  const address = Cl.principal, u = Cl.uint, yes = Cl.ok(Cl.bool(true)), error = n => Cl.error(u(n));
  const memo = Cl.some(Cl.buffer(Uint8Array.from({ length: 34 }, (_, i) => i)));
  const calls = [];
  function add(label, method, args, sender, expected, contract = 'clarity-coin') {
    calls.push({ label, method, args, sender, expected, contract });
  }
  for (const [name, value] of [
    ['get-name', Cl.stringAscii('Clarity Coin')], ['get-symbol', Cl.stringAscii('CC')],
    ['get-decimals', u(6)], ['get-token-uri', Cl.some(Cl.stringUtf8('https://hiro.so'))], ['get-total-supply', u(0)],
  ]) add(name, name, [], owner, Cl.ok(value));
  add('get-balance', 'get-balance', [address(alice)], owner, Cl.ok(u(0)));
  add('mint-denied', 'mint', [u(10), address(alice)], bob, error(100));
  add('mint', 'mint', [u(100), address(alice)], owner, yes);
  function transfer(label, amount, from, to, signer, note, expected) {
    add(label, 'transfer', [u(amount), address(from), address(to), note], signer, expected);
  }
  transfer('transfer-no-memo', 10, alice, bob, alice, Cl.none(), yes);
  transfer('transfer-memo-34', 12, alice, bob, alice, memo, yes);
  transfer('transfer-memo-empty', 1, alice, bob, alice, Cl.some(Cl.buffer(new Uint8Array())), yes);
  transfer('transfer-denied', 1, alice, bob, bob, memo, error(101));
  transfer('transfer-low-balance', 101, alice, bob, alice, memo, error(1));
  transfer('transfer-self', 1, alice, alice, alice, Cl.none(), error(2));
  transfer('transfer-zero', 0, alice, bob, alice, memo, error(3));
  transfer('transfer-to-contract', 3, alice, relay, alice, Cl.none(), yes);
  add('transfer-via-relay', 'pay', [address(bob)], owner, yes, 'relay');
  return calls;
}

const rows = [];
try {
  assert.equal(execFileSync(clarinet, ['--version'], {encoding: 'utf8'}).trim(), 'clarinet 4.2.0');
  for (const [epoch, clarity] of [['4.1', 7]]) {
    const original = await createVM(epoch, 'original');
    const lucid = await createVM(epoch, 'lucid');
    const padded = await createVM(epoch, 'padded');
    assert.equal(original.deployer, lucid.deployer);
    for (const { label, method, args, sender, expected, contract } of scenarios(original)) {
      const invoke = vm => method.startsWith('get-') ? vm.callReadOnlyFn(contract, method, args, sender)
                                                     : vm.callPublicFn(contract, method, args, sender);
      const a = invoke(original), b = invoke(lucid), c = invoke(padded);
      assert.deepEqual(a.result, expected, label);
      assert.deepEqual(a.result, b.result, label);
      assert.deepEqual(a.events, b.events, label);
      assert.deepEqual(a.result, c.result, label);
      assert.deepEqual(a.events, c.events, label);
      for (const tx of [a, b, c]) assert.ok(tx.costs?.total.runtime > 0, label);
      const cost = result => ({...result.costs.total, memory: result.costs.memory});
      rows.push({epoch, clarity, scenario: label, original: cost(a), lucid: cost(b), lucidSameLength: cost(c)});
    }
    assert.deepEqual(original.getAssetsMap(), lucid.getAssetsMap());
    assert.deepEqual(original.getAssetsMap(), padded.getAssetsMap());
  }
  assert.equal(rows.length, 17);
  const file = resolve(process.argv[2] || 'costs-lucid.json');
  writeFileSync(file, JSON.stringify(rows, null, 2) + '\n');
  console.log(file);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
