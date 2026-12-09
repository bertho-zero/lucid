import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';
import { temporaryFolder } from './temporary.mjs';

// Naming. Two Lucid contracts and a Clarity dependency are compiled by `lucidc build`, then
// run in simnet under their Clarity names: kebab-case conversion (v0.8), @name and external
// names (v0.11), snake_case names (11d). Then come the collision and resolution
// diagnostics, then two suites:
//   naming/invalid/*.luc: one refused name per file. The line `// expected LINE:COLUMN:
//     error: message` gives the required diagnostic: the compiler answers before Clarinet
//     (the given binary does not exist), with this diagnostic only, at this position;
//   naming/valid/*.luc: each `// clarity: fragment` line is a part of the Clarity produced
//     (whitespace normalised). The program compiles with --deny-warnings and Clarinet
//     validates it.
// `// --dep NAME=file.clar` at the top of a file: a dependency, relative to the folder.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-naming-');
const project = join(temporary, 'naming');
const u = Cl.uint, who = Cl.principal, ok = Cl.ok;

async function deploy(epoch) {
  const manifest = execFileSync(compiler,
    ['build', '--manifest', join(project, 'lucid.json'), '--epoch', epoch, '--clarinet', clarinet],
    { cwd: temporary, encoding: 'utf8' }).trim();
  const code = name => readFileSync(join(dirname(manifest), 'contracts', name + '.clar'), 'utf8').split(/\s+/).join(' ');
  const vm = await initSimnet(manifest, true);
  assert.equal(vm.currentEpoch, epoch);
  return { vm, vault: code('naming-vault'), client: code('naming-client') };
}

function checkShape({ vault, client }) {
  for (const expected of [
    '(define-constant ERR_UNKNOWN_ACCOUNT (err u404))',
    '(define-data-var last-deposit-id uint u0)',
    '(define-map account-records principal { total-deposited: uint, last-deposit-id: uint })',
    '(define-fungible-token vault-share)',
    '(define-trait price-source ((get-price (uint) (response uint uint))))',
    '(define-public (deposit-for (account-owner principal) (deposit-amount uint))',
    '(match (some next-id) to-print (print to-print) u0)',
    '(define-read-only (is-self (who principal)) (is-eq who .naming-vault))',
    '(define-read-only (getDepositCount (principal principal)) (default-to u0 (get last-deposit-id (map-get? account-records principal)))',
  ]) assert.ok(vault.includes(expected), 'expected Clarity: ' + expected);
  for (const expected of [
    '(use-trait PriceSource .naming-vault.price-source)',
    '(contract-call? .legacy-oracle get-asset-price asset-id)',
    '(+ (get unit-price asset-quote) (get last-update asset-quote))',
    '(get Raw_Field (contract-call? .legacy-oracle getRawValue))',
    '(define-public (quote-through (price-feed <PriceSource>) (asset-id uint)) (contract-call? price-feed get-price asset-id))',
    '(try! (contract-call? .naming-vault deposit-for tx-sender deposit-amount))',
    '(contract-call? .naming-vault get-last-deposit-id)',
  ]) assert.ok(client.includes(expected), 'expected Clarity: ' + expected);
  // No Lucid name is left in the output.
  for (const lucid of ['last_deposit_id', 'account_records', 'vault_share', 'deposit_for', 'naming_vault', 'legacy_oracle'])
    assert.ok(!(vault + client).includes(lucid), 'Lucid name emitted: ' + lucid);
}

function checkBehaviour(vm) {
  const user = vm.getAccounts().get('wallet_1'), other = vm.getAccounts().get('wallet_2');
  const read = (contract, name, ...args) => vm.callReadOnlyFn(contract, name, args, user).result;
  const call = (contract, name, ...args) => vm.callPublicFn(contract, name, args, user);
  const record = (total, id) => Cl.tuple({ 'total-deposited': u(total), 'last-deposit-id': u(id) });

  // The published interface contains only kebab-case names, parameters included.
  const abi = vm.getContractsInterfaces().get(vm.deployer + '.naming-vault');
  assert.deepEqual(abi.functions.map(f => f.name).sort(), ['deposit-for', 'get-account-record',
    'get-last-deposit-id', 'get-share-balance', 'getDepositCount', 'is-self', 'require-record']);
  assert.deepEqual(abi.functions.find(f => f.name === 'deposit-for').args.map(a => a.name),
    ['account-owner', 'deposit-amount']);
  // @name: a chosen published name, a parameter named after a Lucid keyword.
  assert.deepEqual(abi.functions.find(f => f.name === 'getDepositCount').args.map(a => a.name), ['principal']);
  assert.deepEqual(abi.variables.map(v => v.name).sort(), ['ERR_UNKNOWN_ACCOUNT', 'last-deposit-id']);
  assert.deepEqual(abi.maps.map(m => m.name), ['account-records']);
  assert.deepEqual(abi.fungible_tokens.map(t => t.name), ['vault-share']);

  // Functions, state variable, map, token and fields converted.
  assert.deepEqual(read('naming-vault', 'get-last-deposit-id'), u(0));
  assert.deepEqual(read('naming-vault', 'getDepositCount', who(user)), u(0));
  assert.deepEqual(read('naming-vault', 'get-account-record', who(user)), Cl.none());
  assert.deepEqual(call('naming-vault', 'require-record', who(user)).result, Cl.error(u(404)));
  const first = call('naming-vault', 'deposit-for', who(user), u(30));
  assert.deepEqual(first.result, ok(Cl.tuple({ 'new-total': u(30), 'deposit-id': u(1) })));
  assert.deepEqual(first.events.map(e => e.event), ['ft_mint_event', 'print_event']);
  assert.equal(first.events[0].data.asset_identifier, vm.deployer + '.naming-vault::vault-share');
  assert.deepEqual(first.events[1].data.value, u(1));
  assert.deepEqual(vm.getDataVar('naming-vault', 'last-deposit-id'), u(1));
  assert.deepEqual(vm.getMapEntry('naming-vault', 'account-records', who(user)), Cl.some(record(30, 1)));
  assert.deepEqual(read('naming-vault', 'get-account-record', who(user)), Cl.some(record(30, 1)));
  assert.deepEqual(read('naming-vault', 'get-share-balance', who(user)), u(30));
  assert.deepEqual(call('naming-vault', 'require-record', who(user)).result, ok(u(1)));
  assert.deepEqual(read('naming-vault', 'getDepositCount', who(user)), u(1));
  assert.deepEqual(read('naming-vault', 'is-self', Cl.contractPrincipal(vm.deployer, 'naming-vault')), Cl.bool(true));
  assert.deepEqual(read('naming-vault', 'is-self', who(user)), Cl.bool(false));

  // Cross-contract calls resolved: Lucid contract of the project, then Clarity dependency.
  const twice = call('naming-client', 'deposit-twice', u(5));
  assert.deepEqual(twice.result, ok(u(43)));          // total 40, third deposit
  assert.deepEqual(twice.events.map(e => e.event), ['ft_mint_event', 'print_event', 'ft_mint_event', 'print_event']);
  assert.deepEqual(vm.getDataVar('naming-vault', 'last-deposit-id'), u(3));
  assert.deepEqual(vm.getMapEntry('naming-vault', 'account-records', who(user)), Cl.some(record(40, 3)));
  assert.deepEqual(vm.getMapEntry('naming-vault', 'account-records', who(other)), Cl.none());
  assert.deepEqual(read('naming-client', 'quote-asset', u(4)), ok(u(47)));
  assert.deepEqual(read('naming-client', 'quote-asset', u(0)), Cl.error(u(1)));
  assert.deepEqual(read('naming-client', 'raw-value'), u(42));
  // Method called through a trait, resolved against the definition of the trait.
  const oracle = Cl.contractPrincipal(vm.deployer, 'legacy-oracle');
  assert.deepEqual(call('naming-client', 'quote-through', oracle, u(6)).result, ok(u(60)));
}

function checkDiagnostics() {
  const file = join(temporary, 'Rejected.luc');
  const attempt = (source, extra = []) => {
    writeFileSync(file, source);
    return spawnSync(compiler, [file, '--clarinet', clarinet, ...extra], { cwd: temporary, encoding: 'utf8' });
  };
  const oracle = ['--dep', 'legacy-oracle=' + join(project, 'legacy-oracle.clar'), '--dep', 'naming-vault=' + join(temporary, 'vault.clar')];
  const cases = [
    // Collision with a native function or a keyword (corpus, bug B2): before Clarinet.
    ['contract Rejected {\n    readonly fn is_ok(a: uint): bool { return a > 0u; }\n}\n',
      'Rejected.luc:2:17: error: `is_ok` becomes `is-ok`, a name reserved by Clarity (native function): the deployment would fail; rename the declaration'],
    ['contract Rejected {\n  readonly fn f(len: uint): uint { return len; }\n}\n',
      'Rejected.luc:2:17: error: `len` is a name reserved by Clarity (native function): the deployment would fail; rename the parameter, for example `length`'],
    ['contract Rejected {\n  state tx_sender: uint = 0u;\n}\n',
      'Rejected.luc:2:9: error: `tx_sender` becomes `tx-sender`, a name reserved by Clarity (keyword)'],
    // A capital would change the published name: error, with the snake_case spelling.
    ['contract Rejected {\n  readonly fn getBalance(): uint { return 1u; }\n}\n',
      'Rejected.luc:2:15: error: `getBalance`: capital letter in a name. Names are written in snake_case: write `get_balance` (→ get-balance); for another published name, @name("…")'],
    ['contract Rejected {\n  readonly fn get_nft(): uint { return getNFT(); }\n}\n',
      'Rejected.luc:2:40: error: `getNFT`: capital letter in a name. Names are written in snake_case: write `get_nft` (→ get-nft)'],
    // Two Lucid names for the same Clarity name: @name.
    ['contract Rejected {\n  @name("get-balance") readonly fn balance(): uint { return 1u; }\n  readonly fn get_balance(): uint { return 2u; }\n}\n',
      'Rejected.luc:3:15: error: `balance` (line 2) and `get_balance` give the same Clarity name `get-balance`; rename one of the two declarations'],
    ['contract Rejected {\n  readonly fn f(a: { last_id: uint, last_id: uint }): uint { return 1u; }\n}\n',
      'Rejected.luc:2:37: error: duplicate field or parameter `last_id`'],
    ['contract Rejected {\n  state total: uint = 0u;\n  readonly fn f(o: uint?): uint { return match o { some(total) => total, none => 0u }; }\n}\n',
      'Rejected.luc:3:57: error: the binding `total` takes the Clarity name `total`, already held by the state variable `total` (line 2)'],
    // External references: conversion without a match, then unknown contract name.
    ['contract Rejected {\n  readonly fn f(): Result<uint, uint> { return .legacy_oracle.get_asset_prise(1u).unit_price; }\n}\n',
      'Rejected.luc:2:63: error: `get_asset_prise` becomes `get-asset-prise`, absent from the public and readonly functions of `.legacy-oracle`; close actual name: get-asset-price; write `get_asset_price`'],
    // A name of another contract is written as it publishes it, capitals included (step 17h).
    ['contract Rejected {\n  readonly fn f(): uint { return .legacy_oracle.`getRawValue`().`Raw_Field`; }\n}\n',
      'Rejected.luc:2:49: error: `` `getRawValue` ``: backticks designate a name without a Lucid spelling; write `getRawValue`'],
    ['contract Rejected {\n  readonly fn f(): Result<uint, uint> { return .legacy_oracle.getAssetPrice(1u); }\n}\n',
      'Rejected.luc:2:63: error: `getAssetPrice` is absent from the public and readonly functions of `.legacy-oracle`; close actual name: get-asset-price; write `get_asset_price`'],
    ['import { price_sources as Source } from .naming_vault;\ncontract Rejected {}\n',
      'Rejected.luc:1:10: error: `price_sources` becomes `price-sources`, absent from the traits of `.naming-vault`; close actual name: price-source; write `price_source`'],
    ['import { price_source as Source } from .naming_vault;\ncontract Rejected {\n  public fn f(feed: Trait<Source>): Result<uint, uint> { return feed.get_prices(1u); }\n}\n',
      'Rejected.luc:3:70: error: `get_prices` becomes `get-prices`, absent from the trait `Source`; close actual name: get-price; write `get_price`'],
    ['contract Rejected {\n  public fn f(): Result<uint, uint> { return .legacy_oracles.get_price(1u); }\n}\n',
      'Rejected.luc:2:47: error: unknown contract `legacy_oracles` (`legacy-oracles`): neither a contract of the project nor a dependency of this name; close actual name: legacy-oracle; write `.legacy_oracle`'],
    ['contract Rejected {\n  public fn f(): Result<uint, uint> { return .legacyOracle.get_price(1u); }\n}\n',
      'Rejected.luc:2:47: error: unknown contract `legacyOracle`: neither a contract of the project nor a dependency of this name; close actual name: legacy-oracle; write `.legacy_oracle`'],
  ];
  for (const [source, message] of cases) {
    const result = attempt(source, oracle);
    assert.equal(result.status, 1, source);
    assert.equal(result.stdout, '', source);
    assert.ok(result.stderr.includes(message), source + ' → ' + result.stderr);
    assert.doesNotMatch(result.stderr, /generated contract|Lucid annotation|Runtime Error/, source);
  }
  // Two actual names that differ only by case: the conversion designates one, the name as
  // published the other (step 17h); no ambiguity.
  const twin = join(temporary, 'twin.clar');
  writeFileSync(twin, '(define-read-only (get-owner) u1)\n(define-read-only (getOwner) u2)\n');
  const call = name => 'contract Rejected {\n  readonly fn f(): uint { return .twin.' + name + '(); }\n}\n';
  for (const [written, real] of [['get_owner', 'get-owner'], ['getOwner', 'getOwner']]) {
    const settled = attempt(call(written), ['--dep', 'twin=' + twin]);
    assert.equal(settled.status, 0, settled.stderr);
    assert.ok(settled.stdout.includes('(contract-call? .twin ' + real + ')'), settled.stdout);
  }
  const quoted = attempt(call('`get-owner`'), ['--dep', 'twin=' + twin]);
  assert.equal(quoted.status, 1);
  assert.ok(quoted.stderr.includes('Rejected.luc:2:40: error: `` `get-owner` ``: backticks designate a name without a Lucid spelling; write `get_owner`'), quoted.stderr);
  const camel = attempt(call('GetOwner'), ['--dep', 'twin=' + twin]);
  assert.equal(camel.status, 1);
  assert.ok(camel.stderr.includes('Rejected.luc:2:40: error: `GetOwner` is absent from the public and readonly functions of `.twin`; close actual names: get-owner (`get_owner`), getOwner (`getOwner`)'), camel.stderr);
  const backticked = attempt(call('`getOwner`'), ['--dep', 'twin=' + twin]);
  assert.equal(backticked.status, 1);
  assert.ok(backticked.stderr.includes('Rejected.luc:2:40: error: `` `getOwner` ``: backticks designate a name without a Lucid spelling; write `getOwner`'), backticked.stderr);
  // Default deployment name: `contract NamingVault` deploys as `naming-vault`, and the
  // contract recognises itself under this name. `@abi(kebab)` is still accepted, without effect.
  const self = 'contract NamingVault {\n  readonly fn is_self(who: principal): bool { return who == .naming_vault; }\n}\n';
  const plain = attempt(self), obsolete = attempt('@abi(kebab)\n' + self);
  assert.equal(plain.status, 0, plain.stderr);
  assert.ok(plain.stdout.includes('(define-read-only (is-self (who principal))\n  (is-eq who .naming-vault))'), plain.stdout);
  assert.equal(obsolete.stdout, plain.stdout);
}

// `// --dep NAME=file.clar` at the top of a suite file.
const dependencies = file => readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// --dep '))
  .flatMap(l => { const [name, path] = l.slice(9).trim().split('='); return ['--dep', name + '=' + join(dirname(file), path)]; });
const suite = dir => readdirSync(join(root, 'tests', 'naming', dir)).filter(n => n.endsWith('.luc')).sort()
  .map(n => join(root, 'tests', 'naming', dir, n));

function checkRefusals() {
  const files = suite('invalid');
  assert.ok(files.length >= 40, 'refusals expected in naming/invalid');
  for (const file of files) {
    const name = file.slice(file.lastIndexOf('/') + 1);
    const expected = readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// expected ')).map(l => l.slice('// expected '.length));
    assert.equal(expected.length, 1, name + ': one line `// expected LINE:COLUMN: error: message`');
    const result = spawnSync(compiler, [file, '--clarinet', join(temporary, 'clarinet-absent'), ...dependencies(file)], { encoding: 'utf8' });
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

function checkAccepted() {
  const files = suite('valid');
  let fragments = 0;
  for (const file of files) {
    const name = file.slice(file.lastIndexOf('/') + 1);
    const expected = readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// clarity: ')).map(l => l.slice('// clarity: '.length).trim());
    assert.ok(expected.length > 0, name + ': at least one `// clarity: fragment` line');
    const result = spawnSync(compiler, [file, '--clarinet', clarinet, '--deny-warnings', ...dependencies(file)], { encoding: 'utf8' });
    assert.equal(result.status, 0, name + ': ' + result.stderr);
    assert.equal(result.stderr, '', name);
    const code = result.stdout.split(/\s+/).join(' ');
    for (const fragment of expected) assert.ok(code.includes(fragment), `${name}: expected Clarity ${fragment}\n${code}`);
    fragments += expected.length;
  }
  return [files.length, fragments];
}

try {
  assert.equal(execFileSync(clarinet, ['--version'], { encoding: 'utf8' }).trim(), 'clarinet 4.2.0');
  cpSync(join(root, 'tests', 'naming'), project, { recursive: true });
  // Outside comments, one name between backticks, the only one that no Lucid spelling gives:
  // the field `Raw_Field` of the dependency; its function `getRawValue` is written as published.
  for (const source of ['Vault.luc', 'Client.luc']) {
    const code = readFileSync(join(project, source), 'utf8').replace(/\/\/[^\n]*/g, '');
    assert.doesNotMatch(code.replace('.getRawValue().`Raw_Field`', ''), /`|@abi/, source);
  }
  const built = await deploy('4.1');
  checkShape(built);
  checkBehaviour(built.vm);
  execFileSync(compiler, [join(project, 'Vault.luc'), '--clarinet', clarinet, '-o', join(temporary, 'vault.clar')], { cwd: temporary });
  checkDiagnostics();
  const refused = checkRefusals();
  const [accepted, fragments] = checkAccepted();
  console.log(`naming: converted names, @name and cross-contract calls run in Clarity 7 (epoch 4.1) · ` +
    `${refused} refusals at the exact position (naming/invalid) · ${accepted} programs accepted, ${fragments} Clarity fragments checked (naming/valid)`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
