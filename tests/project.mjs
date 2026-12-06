import assert from 'node:assert/strict';
import { execFile, execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const compiler = resolve(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = process.env.CLARINET?.includes('/') ? resolve(process.env.CLARINET) : (process.env.CLARINET || 'clarinet');
const scratch = mkdtempSync(join(tmpdir(), 'lucid project '));
const project = join(scratch, 'with spaces');
const manifest = join(project, 'lucid.json');
const args = ['build', '--manifest', manifest, '--clarinet', clarinet];
const opts = {cwd: scratch, encoding: 'utf8'};
const run = promisify(execFile);
const text = path => readFileSync(path, 'utf8');
const readActive = epoch => text(join(project, 'build', epoch, 'CURRENT')).trim();
const save = data => writeFileSync(manifest, JSON.stringify(data));
const build = (...extra) => execFileSync(compiler, [...args, ...extra], opts).trim();
function rejects(expected, ...extra) {
  const result = spawnSync(compiler, [...args, ...extra], opts);
  assert.equal(result.status, 1, result.stdout + result.stderr);
  assert.match(result.stderr, expected);
  assert.equal(result.stdout, '');
}

try {
  mkdirSync(project);
  const service = {name: 'service', source: 'service.luc'};
  const client = {name: 'client', source: 'client.luc'};
  const raw = {name: 'raw', source: 'local.clar'};
  const config = {contracts: [client, service], dependencies: [raw]};
  const servicePath = join(project, service.source), clientPath = join(project, client.source);
  const goodService = 'contract Service { readonly fn read(): uint { return .raw.read(); } }';
  writeFileSync(join(project, raw.source), '(define-read-only (read) u41)\n');
  writeFileSync(servicePath, goodService);
  writeFileSync(clientPath, 'contract Client { readonly fn read(): uint { return .service.read() + 1u; } }');
  save(config);
  // Clarity 7 is the only target: --epoch stays, with 4.1 as the only accepted value.
  const first = build('--epoch', '4.1'), firstDir = dirname(first);
  assert.equal(readActive('4.1'), basename(firstDir));
  const readOutput = (dir, name) => text(join(dir, 'contracts', name + '.clar'));
  const original = readOutput(firstDir, 'service');
  assert.match(original, /contract-call\? \.raw read/);
  const cliCheck = JSON.parse(execFileSync(clarinet, ['check', '-m', first, '--output', 'json'], opts));
  assert.equal(cliCheck.success, true);

  const single = [servicePath, '--contract-name', 'service', '--dep', 'raw=' + join(project, raw.source), '--clarinet', clarinet];
  assert.match(execFileSync(compiler, [...single, '--epoch', '4.1'], opts), /contract-call\? \.raw read/);
  const retired = /lucidc: error: epoch 4\.0 \(Clarity 6\) is retired: since v0\.8, Lucid generates only Clarity 7 \(epoch 4\.1\)/;
  rejects(retired, '--epoch', '4.0');
  save({...config, epoch: '4.0'});
  rejects(retired);
  save(config);
  const refused = spawnSync(compiler, [...single, '--epoch', '4.0'], opts);
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, retired);
  assert.equal(refused.stdout, '');
  rejects(/lucidc: error: unsupported epoch `4\.2`: the only target is 4\.1 \(Clarity 7\)/, '--epoch', '4.2');
  assert.deepEqual(readdirSync(join(project, 'build')), ['4.1']);
  assert.equal(readActive('4.1'), basename(firstDir));
  writeFileSync(servicePath, 'contract Service {\n  readonly fn read(): uint { return .raw.read(); }\n  private fn broken(): uint { return false; }\n}');
  rejects(/service\.luc:3:38: error: return type: `broken` is declared to return uint, but this value is of type bool/);
  assert.equal(readActive('4.1'), basename(firstDir));
  assert.equal(readOutput(firstDir, 'service'), original);
  writeFileSync(servicePath, goodService);
  save({...config, dependencies: []});
  rejects(/raw/i);
  save({...config, contracts: [client, service, service]});
  rejects(/duplicate/);
  save({...config, dependencies: [{...raw, name: 'service'}]});
  rejects(/duplicate/);
  save({...config, contracts: [{...client, name:'../bad'}]});
  rejects(/invalid/);
  save({...config, contracts: []});
  rejects(/at least one/);
  save({...config, typo: 'unknown field'});
  rejects(/unknown field/);
  save({...config, epoch:'3.0'});
  rejects(/epoch/);
  writeFileSync(manifest, '{"contracts":[],"contracts":[]}');
  rejects(/duplicate field/);
  save(config);
  writeFileSync(servicePath, 'contract Service { readonly fn read(): uint { return .client.read(); } }');
  rejects(/cycle|circular|dependency/i);
  assert.equal(readActive('4.1'), basename(firstDir));
  assert.equal(readdirSync(join(project, 'build', '4.1')).length, 2);

  writeFileSync(servicePath, 'contract Service { readonly fn read(): uint { return 7u; } }');
  save({contracts: [service]});
  const simultaneous = await Promise.all([run(compiler, args, opts), run(compiler, args, opts)]);
  const dirs = simultaneous.map(r => dirname(r.stdout.trim()));
  assert.ok(dirs.some(d => basename(d) === readActive('4.1')));
  for (const dir of dirs) {
    assert.equal(existsSync(join(dir,'contracts','client.clar')), false);
    assert.deepEqual(readdirSync(join(dir, 'contracts')), ['service.clar']);
    assert.match(readOutput(dir, 'service'), /u7/);
  }
  assert.equal(readOutput(firstDir, 'service'), original);
  const marker = join(project, 'build', '4.1', 'CURRENT');
  writeFileSync(marker, 'an existing file\n');
  rejects(/lucidc: error: existing CURRENT file not recognized/);
  assert.equal(text(marker), 'an existing file\n');

  // Local dependency already deployed in an earlier version of Clarity (corpus, case 13):
  // `as-contract` stops at Clarity 3 and `block-height` at Clarity 2. The adjacent .json gives
  // the epoch and the version, as for a qualified dependency.
  const old = join(scratch, 'old project');
  mkdirSync(old);
  const oldManifest = join(old, 'lucid.json'), metadata = join(old, 'legacy.json'), modern = join(old, 'modern.luc');
  const oldArgs = ['build', '--manifest', oldManifest, '--clarinet', clarinet];
  const oldSingle = [modern, '--dep', 'legacy=' + join(old, 'legacy.clar'), '--clarinet', clarinet];
  const fails = (args, expected) => {
    const result = spawnSync(compiler, args, opts);
    assert.equal(result.status, 1, result.stdout + result.stderr);
    assert.match(result.stderr, expected);
    assert.equal(result.stdout, '');
  };
  writeFileSync(join(old, 'legacy.clar'), `(define-data-var hits uint u0)
(define-read-only (owner) (as-contract tx-sender))
(define-public (bump) (begin (var-set hits (+ (var-get hits) u1)) (ok block-height)))
(define-read-only (count) (var-get hits))
`);
  writeFileSync(modern, `contract Modern {
    readonly fn legacy_owner(): principal { return .legacy.owner(); }
    public fn bump(): Result<uint, uint> { return .legacy.bump(); }
    readonly fn self(): principal { return contract.self; }
  }`);
  writeFileSync(oldManifest, JSON.stringify({contracts: [{name: 'modern', source: 'modern.luc'}], dependencies: [{name: 'legacy', source: 'legacy.clar'}]}));
  // Without metadata, a local dependency is analysed like the contracts of the project, in Clarity 7.
  const unresolved = /legacy\.clar:2:\d+: error: use of unresolved function 'as-contract'/;
  fails(oldArgs, unresolved);
  fails(oldSingle, unresolved);
  for (const invalid of ['', '{}', '{"epoch":"2.4","clarity_version":2}', '{"epoch":"Epoch24","clarity_version":"Clarity8"}']) {
    writeFileSync(metadata, invalid);
    fails(oldArgs, /^lucidc: error: .*legacy\.json: invalid dependency metadata/m);
    fails(oldSingle, /^lucidc: error: .*legacy\.json: invalid dependency metadata/m);
  }
  // A version too recent for the source is still refused by the analysis of this version.
  writeFileSync(metadata, '{"epoch":"Epoch33","clarity_version":"Clarity4"}');
  fails(oldArgs, unresolved);
  writeFileSync(metadata, '{"epoch":"Epoch24","clarity_version":"Clarity2"}');
  const oldBuilt = execFileSync(compiler, oldArgs, opts).trim();
  const plan = text(oldBuilt);
  assert.match(plan, /\[contracts\.legacy\]\npath = "contracts\/legacy\.clar"\nclarity_version = 2\nepoch = "2\.4"\n/);
  assert.match(plan, /\[contracts\.modern\]\npath = "contracts\/modern\.clar"\nepoch = "4\.1"\n/);
  assert.equal(text(join(dirname(oldBuilt), 'contracts', 'legacy.clar')), text(join(old, 'legacy.clar')));
  const generated = execFileSync(compiler, oldSingle, opts);
  assert.equal(generated, text(join(dirname(oldBuilt), 'contracts', 'modern.clar')));
  assert.match(generated, /\(contract-call\? \.legacy owner\)/);
  assert.match(generated, /current-contract/);
  fails([...oldSingle, '-o', metadata], /would overwrite an input/);
  assert.equal(text(metadata), '{"epoch":"Epoch24","clarity_version":"Clarity2"}');
  const vm = await initSimnet(oldBuilt, true);
  assert.equal(vm.currentEpoch, '4.1');
  const faces = vm.getContractsInterfaces();
  const profile = name => { const face = faces.get(vm.deployer + '.' + name); return [face.epoch, face.clarity_version]; };
  assert.deepEqual(profile('legacy'), ['Epoch24', 'Clarity2']);
  assert.deepEqual(profile('modern'), ['Epoch41', 'Clarity7']);
  const legacyId = Cl.contractPrincipal(vm.deployer, 'legacy');
  assert.deepEqual(vm.callReadOnlyFn('modern', 'legacy-owner', [], vm.deployer).result, legacyId);
  assert.deepEqual(vm.callReadOnlyFn('modern', 'self', [], vm.deployer).result, Cl.contractPrincipal(vm.deployer, 'modern'));
  const bumped = vm.callPublicFn('modern', 'bump', [], vm.deployer).result;
  assert.equal(bumped.type, Cl.ok(Cl.uint(0)).type);
  assert.deepEqual(vm.callReadOnlyFn('legacy', 'count', [], vm.deployer).result, Cl.uint(1));
  console.log('Project mode · transitive dependencies, epoch 4.1 only, local dependency in Clarity 2, diagnostics, failures and concurrency validated');
} finally {
  rmSync(scratch, {recursive: true, force: true});
}
