// The example DAO (v0.15, step 15d-1): examples/Dao.luc, Council.luc and Bootstrap.luc, built by
// `lucidc build` with the other examples, their Clarity that of examples/clarity, run in a simnet.
// Two proposals of the test, in Clarity, add a member to the council and retire it.
//
//   - before `start`: no extension; only the deployer starts the DAO; no proposal runs, called
//     on the DAO or directly;
//   - `start`: the first proposal enables the council and makes the deployer a member, and is
//     recorded at its height; a second `start` is refused;
//   - through the council: a member has a proposal run, once; a non-member cannot, nor a contract
//     that a member calls, in the member's name; the members are the DAO's to set;
//   - a proposal that disables the council: its members can no longer have proposals run.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {copyFileSync, cpSync, mkdtempSync, readFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {initSimnet} from '@stacks/clarinet-sdk';
import {Cl} from '@stacks/transactions';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const compiler = process.env.LUCIDC ? resolve(process.env.LUCIDC) : join(root, 'target/release/lucidc');
const clarinet = process.env.CLARINET?.includes('/') ? resolve(process.env.CLARINET) : (process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-dao-'));
const who = Cl.principal, yes = Cl.ok(Cl.bool(true));
const err = code => Cl.error(Cl.uint(code));

try {
  copyFileSync(join(root, 'lucid.json'), join(temporary, 'lucid.json'));
  cpSync(join(root, 'examples'), join(temporary, 'examples'), {recursive: true});
  const manifest = execFileSync(compiler, ['build', '--deny-warnings', '--clarinet', clarinet], {cwd: temporary, encoding: 'utf8'}).trim();
  for (const name of ['dao', 'council', 'bootstrap']) {
    assert.equal(readFileSync(join(dirname(manifest), 'contracts', name + '.clar'), 'utf8'),
      readFileSync(join(root, 'examples', 'clarity', name + '.clar'), 'utf8'), name);
  }
  const vm = await initSimnet(manifest, true);
  const deployer = vm.deployer, wallets = vm.getAccounts();
  const alice = wallets.get('wallet_1'), bob = wallets.get('wallet_2');
  const contract = name => Cl.contractPrincipal(deployer, name);
  const call = (name, method, args, sender) => vm.callPublicFn(name, method, args, sender);
  const read = (name, method, args) => vm.callReadOnlyFn(name, method, args, deployer).result;
  const member = account => read('council', 'is-member', [who(account)]);
  const proposal = (name, body) => vm.deployContract(name,
    `(impl-trait .dao.proposal-trait)\n(define-public (execute (sender principal))\n  ${body})\n`, {clarityVersion: 7}, deployer);
  proposal('add-alice', `(contract-call? .council set-member '${alice} true)`);
  proposal('add-bob', `(contract-call? .council set-member '${bob} true)`);
  proposal('retire-council', '(contract-call? .dao set-extension .council false)');
  // A contract that a member may be led to call, which submits a proposal in the member's name.
  vm.deployContract('relay', '(use-trait proposal .dao.proposal-trait)\n(define-public (relay (p <proposal>))\n  (contract-call? .council submit p))\n', {clarityVersion: 7}, deployer);

  // Before `start`.
  assert.deepEqual(read('dao', 'is-extension', [contract('council')]), Cl.bool(false));
  assert.deepEqual(call('dao', 'start', [contract('bootstrap')], alice).result, err(1000));
  assert.deepEqual(call('dao', 'execute', [contract('add-alice'), who(alice)], alice).result, err(1000));
  assert.deepEqual(call('bootstrap', 'execute', [who(alice)], alice).result, err(1000));
  assert.deepEqual(call('council', 'set-member', [who(alice), Cl.bool(true)], alice).result, err(2000));

  // `start`.
  const started = call('dao', 'start', [contract('bootstrap')], deployer);
  assert.deepEqual(started.result, yes);
  assert.deepEqual(read('dao', 'executed-at', [contract('bootstrap')]), Cl.some(Cl.uint(vm.blockHeight)));
  assert.deepEqual(started.events.map(e => Cl.prettyPrint(e.data.value)), [
    `{ event: "execute", proposal: '${deployer}.bootstrap, sender: '${deployer} }`,
    `{ enabled: true, event: "extension", extension: '${deployer}.council }`,
  ]);
  assert.deepEqual(read('dao', 'is-extension', [contract('council')]), Cl.bool(true));
  assert.deepEqual(member(deployer), Cl.bool(true));
  assert.deepEqual(call('dao', 'start', [contract('bootstrap')], deployer).result, err(1002));

  // Through the council.
  assert.deepEqual(call('council', 'submit', [contract('add-alice')], alice).result, err(2001));
  assert.deepEqual(call('relay', 'relay', [contract('add-alice')], deployer).result, err(2001));
  assert.deepEqual(member(alice), Cl.bool(false));
  assert.deepEqual(call('council', 'submit', [contract('add-alice')], deployer).result, yes);
  assert.deepEqual(member(alice), Cl.bool(true));
  assert.deepEqual(call('council', 'submit', [contract('add-alice')], alice).result, err(1001));
  assert.deepEqual(call('council', 'set-member', [who(bob), Cl.bool(true)], alice).result, err(2000));

  // The council retired by a proposal: its members can no longer have proposals run.
  assert.deepEqual(call('council', 'submit', [contract('retire-council')], alice).result, yes);
  assert.deepEqual(read('dao', 'is-extension', [contract('council')]), Cl.bool(false));
  assert.deepEqual(call('council', 'submit', [contract('add-bob')], alice).result, err(1000));
  assert.deepEqual(member(bob), Cl.bool(false));
  console.log('dao: the three contracts as published · start by the deployer only, once · a member\'s proposals run once, through the council, not through a contract that the member calls · the council retired by a proposal');
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
