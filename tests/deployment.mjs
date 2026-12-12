import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl, cvToString } from '@stacks/transactions';
import { temporaryFolder } from './temporary.mjs';

// The code run at deployment (v0.18, step 18a): `init { … }`.
//   1. deployment/Deployment.luc and deployment/Guarded.luc are compiled with --deny-warnings, and
//      validated by Clarinet, whose check deploys them and so runs their `init`; the Clarity is
//      checked form by form: the forms of `init` come last, after every definition, the
//      constant declared below `init` among them; `let _` before any `let` is the form alone,
//      after one it is bound in its body; the exits are `try!` and `asserts!`.
//   2. Both are deployed in simnet at epoch 4.1 (Clarity 7): the state that `init` sets (a map
//      entry, a mint, an event, STX sent to the contract and given by it in `as contract`, a body
//      that ends with the transfer read by `?`, another beyond its allowance ignored), a
//      `let _` over an err that undoes nothing, a public function that undoes its own writes,
//      the public function named `init` called from `init`, and the constant below `init`,
//      computed before it. Guarded, deployed by its owner, then by another account: its `require`
//      stops the deployment, the contract is not created, and its transfer is undone.
//   3. deployment/invalid/*.luc: one refused form per file (a second `init`, `return`, a final
//      value, arguments, `init` in a file without `contract`…). The line `// expected
//      LINE:COLUMN: error: message` gives the required diagnostic: the compiler answers before
//      Clarinet (the given binary does not exist), with this diagnostic only. The response left
//      in `init`, which Clarinet confirms after a `let`, is in typing/invalid.
//   4. An exit of `init` that stops the deployment in the chain of Clarinet's check (step 18b),
//      a `require` and a `?` over a transfer of more than the deployer holds: one error, at the
//      keyword `init`, that names the deployer and gives the value in Lucid.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-deployment-');
const folder = join(root, 'tests', 'deployment');
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
const compact = code => code.trim().split(/\s+/).join(' ');

function compile(name) {
  const target = join(temporary, name + '.clar');
  run(compiler, [join(folder, name + '.luc'), '--deny-warnings', '--clarinet', clarinet, '-o', target]);
  return readFileSync(target, 'utf8');
}

function checkShape(deployment, guarded) {
  const code = compact(deployment);
  const init = code.indexOf('(map-set admins tx-sender true)');
  assert.ok(init > 0, 'the first form of init');
  // Every definition comes before the first form of init, the constant written below it too.
  const definitions = [...code.matchAll(/\(define-[a-z-]+ /g)].map(m => m.index);
  assert.ok(definitions.length === 15 && definitions.every(at => at < init), 'the definitions first');
  assert.ok(code.indexOf('(define-constant COUNT_AT_DEPLOYMENT (var-get count))') < init);
  assert.ok(code.endsWith([
    '(map-set admins tx-sender true)',
    '(try! (ft-mint? share u250000 tx-sender))',
    '(print { event: "deployed", owner: tx-sender })',
    // `let _` before any `let`: the form alone, which Clarity leaves unchecked at the top level.
    '(ft-mint? share u0 tx-sender)',
    '(note u7)',
    '(refuse)',
    '(init)',
    '(try! (stx-transfer? u1000 tx-sender current-contract))',
    '(try! (as-contract? ((with-stx u100)) (try! (stx-transfer? u100 current-contract BENEFICIARY)) true))',
    // After a `let`: bound in its body, where Clarity checks every response. A body that ends
    // with a response (v0.18, step 18c): `(some r)`, under `?` then `unwrap-panic`, or a `match`.
    '(let ((total (+ (var-get count) u10))) (var-set count total) (let ((lucid-unused-0 (note total))',
    '(given (unwrap-panic (try! (as-contract? ((with-stx u50)) (some (stx-transfer? u50 current-contract BENEFICIARY)))))))',
    '(try! given)',
    '(let ((lucid-unused-3 (match (as-contract? ((with-stx u1)) (some (stx-transfer? u2 current-contract BENEFICIARY)))',
    'lucid-ok-1 (ok (unwrap-panic lucid-ok-1)) lucid-err-2 (err lucid-err-2)))) true)))',
  ].join(' ')), code);
  assert.ok(compact(guarded).endsWith(
    '(try! (stx-transfer? u500 tx-sender BENEFICIARY)) (var-set opened true) (asserts! (is-eq tx-sender OWNER) ERR_NOT_OWNER)'),
  guarded);
}

async function checkBehaviour(deployment, guarded) {
  run(clarinet, ['new', 'chain']);
  const sim = await initSimnet(join(temporary, 'chain', 'Clarinet.toml'), true);
  sim.setEpoch('4.1');
  const accounts = sim.getAccounts();
  const deployer = accounts.get('deployer');
  const other = accounts.get('wallet_1');
  const beneficiary = accounts.get('wallet_2');
  assert.equal(deployer, 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM', 'the OWNER of Guarded.luc');
  assert.equal(beneficiary, 'ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG', 'the BENEFICIARY of the contracts');
  const stx = who => sim.getAssetsMap().get('STX')?.get(who) ?? 0n;
  const deployed = id => sim.getContractsInterfaces().has(id);
  const given = stx(beneficiary);

  // 1. Deployment: `init` runs once, at deployment, with the deployer as tx.sender.
  const receipt = sim.deployContract('deployment', deployment, { clarityVersion: 7 }, deployer);
  assert.equal(cvToString(receipt.result), '(ok true)');
  const id = deployer + '.deployment';
  const read = (name, ...args) => cvToString(sim.callReadOnlyFn(id, name, args, other).result);
  // A map entry, a mint, an event.
  assert.equal(read('is-admin', Cl.principal(deployer)), 'true');
  assert.equal(read('is-admin', Cl.principal(other)), 'false');
  assert.equal(sim.getAssetsMap().get('.deployment.share')?.get(deployer), 250_000n);
  const prints = receipt.events.filter(e => e.event === 'print_event').map(e => e.data.value);
  assert.deepEqual(prints, [Cl.tuple({ event: Cl.stringAscii('deployed'), owner: Cl.principal(deployer) })]);
  const mints = receipt.events.filter(e => e.event === 'ft_mint_event');
  assert.deepEqual(mints.map(e => e.data.amount), ['250000'], 'the mint of 0 gave an err, and nothing');
  // A `let _` over an err: the deployment goes on, and the write of `note` stays (u7, then the
  // total, u11); `refuse`, a public function, undoes its own write when it returns its err.
  assert.equal(read('get-noted'), 'u11');
  assert.equal(read('is-refused'), 'false');
  // The public function `init`, called from `init` (u1), then `+ 10`; the constant declared
  // below `init` was computed before it.
  assert.equal(read('get-count'), 'u11');
  assert.equal(read('count-at-deployment'), 'u0');
  // `as contract`: the contract holds what `init` sent it, but what it gave, 100 then 50 from a
  // body that ends with the transfer (v0.18); the transfer beyond its allowance undone.
  assert.equal(stx(id), 850n);
  assert.equal(stx(beneficiary), given + 150n);
  assert.deepEqual(receipt.events.filter(e => e.event === 'stx_transfer_event').map(e => e.data.amount), ['1000', '100', '50']);
  // `init` stays a public function, which anyone calls.
  assert.equal(cvToString(sim.callPublicFn(id, 'init', [], other).result), '(ok true)');
  assert.equal(read('get-count'), 'u12');

  // 2. Guarded, by its owner: `require` holds, the contract is created.
  assert.equal(cvToString(sim.deployContract('guarded', guarded, { clarityVersion: 7 }, deployer).result), '(ok true)');
  assert.ok(deployed(deployer + '.guarded'));
  assert.equal(cvToString(sim.callReadOnlyFn(deployer + '.guarded', 'is-opened', [], other).result), 'true');
  assert.equal(stx(beneficiary), given + 650n);
  // By another account: `require` stops the deployment, at its error, and nothing that `init`
  // did remains: no contract, and the transfer made before the `require` undone.
  const before = stx(other);
  assert.throws(() => sim.deployContract('guarded', guarded, { clarityVersion: 7 }, other),
    /EarlyReturn\(AssertionFailed\(Response\(ResponseData \{ committed: false, data: UInt\(401\) \}\)\)\)/);
  assert.equal(deployed(other + '.guarded'), false);
  assert.equal(stx(beneficiary), given + 650n);
  assert.equal(stx(other), before);
}

function checkRefusals() {
  const files = readdirSync(join(folder, 'invalid')).filter(n => n.endsWith('.luc')).sort().map(n => join(folder, 'invalid', n));
  assert.ok(files.length >= 8, 'refusals expected in deployment/invalid');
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

function checkStopped() {
  const cases = [
    ['Admin', [
      'contract Admin {',
      "    const OWNER = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5;",
      '    state opened: bool = false;',
      '',
      '    init {',
      '        require(tx.sender == OWNER, err(401u));',
      '        opened = true;',
      '    }',
      '',
      '    readonly fn is_opened(): bool {',
      '        return opened;',
      '    }',
      '}',
    ], 5, 'err(401u)'],
    ['Unfunded', [
      'contract Unfunded {',
      "    const BENEFICIARY = 'ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG;",
      '',
      '    init {',
      '        stx.transfer(1_000_000_000_000_000, tx.sender, BENEFICIARY)?;',
      '    }',
      '}',
    ], 4, 'err(1u)'],
  ];
  for (const [name, lines, line, value] of cases) {
    const file = join(temporary, name + '.luc');
    writeFileSync(file, lines.join('\n') + '\n');
    const result = spawnSync(compiler, [file, '--clarinet', clarinet, '--message-format', 'json'], { cwd: temporary, encoding: 'utf8' });
    assert.equal(result.status, 1, name + ': ' + result.stderr);
    const errors = result.stderr.split('\n').filter(Boolean).map(l => JSON.parse(l)).filter(d => d.severity === 'error');
    assert.equal(errors.length, 1, name + ': ' + result.stderr);
    const [error] = errors;
    assert.equal(error.origin, 'clarinet', name);
    assert.deepEqual([error.range.start.line, error.range.start.column, error.range.end.line, error.range.end.column], [line, 5, line, 9], name);
    assert.equal(error.message, 'the deployment stops in the chain of the check: `init`, run by ' +
      `ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM, exits with ${value}`, name);
  }
  return cases.length;
}

try {
  assert.equal(execFileSync(clarinet, ['--version'], { encoding: 'utf8' }).trim(), 'clarinet 4.3.0');
  const deployment = compile('Deployment');
  const guarded = compile('Guarded');
  checkShape(deployment, guarded);
  await checkBehaviour(deployment, guarded);
  const refused = checkRefusals();
  const stopped = checkStopped();
  console.log('deployment: init run at deployment in Clarity 7 (epoch 4.1), after every declaration: a map entry, a mint, ' +
    'an event, as contract, a let _ over an err that undoes nothing, the public function init called from init, a constant ' +
    `below init that does not see its write; a require that stops the deployment, the contract absent · ${refused} forms ` +
    `refused at the exact position (deployment/invalid) · ${stopped} deployments stopped in Clarinet's check, at init`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
