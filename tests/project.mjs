import assert from 'node:assert/strict';
import { execFile, execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';
import { temporaryFolder } from './temporary.mjs';
import { outputs } from './jsonschema.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const compiler = resolve(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = process.env.CLARINET?.includes('/') ? resolve(process.env.CLARINET) : (process.env.CLARINET || 'clarinet');
const scratch = temporaryFolder('lucid project ');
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
// An error of the manifest `path` at its place in it (v0.16): the first diagnostic stands at the
// `nth` occurrence of `underlined` in the manifest, in JSON and in the human format, its line
// shown and its range underlined.
function placed(command, path, expected, underlined, nth = 0) {
  const written = text(path);
  let at = underlined === '' ? written.length : -1;
  for (let i = 0; i <= nth && underlined !== ''; i++) at = written.indexOf(underlined, at + 1);
  assert.ok(at >= 0, underlined);
  const json = spawnSync(compiler, [...command, '--message-format', 'json'], opts);
  assert.equal(json.status, 1, json.stderr);
  assert.equal(json.stdout, '');
  const d = outputs(json.stderr, command.join(' '))[0];
  assert.deepEqual([d.origin, d.file], ['project', path], json.stderr);
  assert.match(d.message, expected);
  assert.deepEqual([d.range.start.offset, d.range.end.offset], [at, at + underlined.length], json.stderr);
  const line = written.slice(0, at).split('\n').length;
  const start = at - written.lastIndexOf('\n', at - 1) - 1;
  const shown = written.split('\n')[line - 1];
  const human = spawnSync(compiler, command, opts);
  assert.equal(human.status, 1);
  assert.ok(human.stderr.startsWith(`${path}:${line}:${start + 1}: error: ${d.message}\n ${line} | ${shown}\n ${' '.repeat(String(line).length)} | ${' '.repeat(start)}${'^'.repeat(Math.max(1, underlined.split('\n')[0].length))}\n`), human.stderr);
}
const misplaced = (...rest) => placed(args, manifest, ...rest);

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
  misplaced(/^epoch 4\.0 \(Clarity 6\) is retired: since v0\.8, Lucid generates only Clarity 7 \(epoch 4\.1\)/, '"4.0"');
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
  // The errors of the manifest, each at its place (v0.16).
  save({...config, contracts: [client, service, service]});
  misplaced(/^duplicate contract `service`$/, '"service"', 1);
  save({...config, dependencies: [{...raw, name: 'service'}]});
  misplaced(/^duplicate dependency `service`$/, '"service"', 1);
  save({...config, contracts: [{...client, name:'../bad'}]});
  misplaced(/^invalid deployment name `\.\.\/bad`: a contract name starts with a letter, a to z or A to Z$/, '"../bad"');
  save({...config, contracts: []});
  misplaced(/^the project must declare at least one contract$/, '[]');
  save({...config, typo: 'unknown field'});
  misplaced(/^unknown field `typo`, expected one of/, '"typo"');
  save({...config, epoch:'3.0'});
  misplaced(/^unsupported epoch `3\.0`/, '"3.0"');
  save({...config, contracts: [client, {name: 'service'}]});
  misplaced(/^missing field `source`$/, '{"name":"service"}');
  save({...config, contracts: [client, {...service, source: 'absent.luc'}]});
  misplaced(/\/absent\.luc: No such file or directory/, '"absent.luc"');
  save({...config, allow: ['unused-binding', 'unused_private']});
  misplaced(/^unknown warning `unused_private` in `allow`; close name: unused-private/, '"unused_private"');
  writeFileSync(manifest, '{"contracts":[],"contracts":[]}');
  misplaced(/^duplicate field `contracts`$/, '"contracts"', 1);
  writeFileSync(manifest, '{\n  "contracts": [\n    {"name": "client", "source": "client.luc"}\n  ];\n  "dependencies": []\n}\n');
  misplaced(/^expected `,` or `}`$/, ';');
  writeFileSync(manifest, '{"contracts": [');
  misplaced(/^EOF while parsing a list$/, '');
  save(config);
  writeFileSync(servicePath, 'contract Service { readonly fn read(): uint { return .client.read(); } }');
  rejects(/cycle|circular|dependency/i);
  assert.equal(readActive('4.1'), basename(firstDir));
  assert.deepEqual(readdirSync(join(project, 'build', '4.1')).sort(), ['.lock', 'CURRENT', basename(firstDir)]);

  writeFileSync(servicePath, 'contract Service { readonly fn read(): uint { return 7u; } }');
  save({contracts: [service]});
  // The generations (v0.14): a build keeps the active one and the previous one, and removes the
  // others, those an earlier compiler left included; nothing else in the folder.
  const generationsDir = join(project, 'build', '4.1');
  mkdirSync(join(generationsDir, 'gen-leftover0001', 'contracts'), {recursive: true});
  mkdirSync(join(generationsDir, 'notes'));
  // Two builds at once: each publishes in turn, and finds its own generation afterwards.
  const simultaneous = await Promise.all([run(compiler, args, opts), run(compiler, args, opts)]);
  const dirs = simultaneous.map(r => dirname(r.stdout.trim()));
  const pointers = ['CURRENT', 'PREVIOUS'].map(p => text(join(generationsDir, p)).trim());
  assert.deepEqual(dirs.map(d => basename(d)).sort(), [...pointers].sort());
  assert.deepEqual(readdirSync(generationsDir).sort(), ['.lock', 'CURRENT', 'PREVIOUS', ...pointers.sort(), 'notes'].sort());
  for (const dir of dirs) {
    assert.equal(existsSync(join(dir,'contracts','client.clar')), false);
    assert.deepEqual(readdirSync(join(dir, 'contracts')), ['service.clar']);
    assert.match(readOutput(dir, 'service'), /u7/);
  }
  assert.equal(existsSync(firstDir), false);
  // Four at once: the last two published are kept.
  const four = await Promise.all([1, 2, 3, 4].map(() => run(compiler, args, opts)));
  const kept = ['CURRENT', 'PREVIOUS'].map(p => text(join(generationsDir, p)).trim());
  assert.ok(kept.every(k => four.some(r => basename(dirname(r.stdout.trim())) === k)), kept.join());
  assert.deepEqual(readdirSync(generationsDir).filter(n => n.startsWith('gen-')).sort(), kept.sort());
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
  // The interface beside a dependency (v0.15, E2): a `.json` that holds `functions`, as Clarinet
  // writes it, types the results of the source, and still gives its epoch and its version, to a
  // local dependency as to a published one, whose copy in its cache Clarinet accepts as it is.
  const typedDir = join(scratch, 'typed project');
  mkdirSync(typedDir);
  const published = 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.typed-dep';
  const face = {functions: [{name: 'get-x', access: 'read_only', args: [], outputs: {type: 'uint128'}}], variables: [], maps: [], fungible_tokens: [], non_fungible_tokens: [], epoch: 'Epoch33', clarity_version: 'Clarity4'};
  for (const file of ['dep', 'typed-dep']) {
    writeFileSync(join(typedDir, file + '.clar'), '(define-read-only (get-x) u5)\n');
    writeFileSync(join(typedDir, file + '.json'), JSON.stringify(face));
  }
  writeFileSync(join(typedDir, 'next.luc'), `import typed from '${published};
contract Next {
    readonly fn local(): uint { return .dep.get_x() + 1; }
    readonly fn published(): uint { return typed.get_x() + 2; }
}
`);
  const typedManifest = join(typedDir, 'lucid.json');
  const typedConfig = {contracts: [{name: 'next', source: 'next.luc'}], dependencies: [{name: 'dep', source: 'dep.clar'}, {name: published, source: 'typed-dep.clar'}]};
  writeFileSync(typedManifest, JSON.stringify(typedConfig));
  const typedBuilt = execFileSync(compiler, ['build', '--manifest', typedManifest, '--clarinet', clarinet], opts).trim();
  const nextClarity = text(join(dirname(typedBuilt), 'contracts', 'next.clar'));
  assert.match(nextClarity, /\(\+ \(contract-call\? \.dep get-x\) u1\)/);
  assert.match(nextClarity, /\(\+ \(contract-call\? 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE\.typed-dep get-x\) u2\)/);
  assert.match(text(typedBuilt), /\[contracts\.dep\]\npath = "contracts\/dep\.clar"\nclarity_version = 4\nepoch = "3\.3"\n/);
  assert.equal(text(join(dirname(typedBuilt), '.cache', 'requirements', published + '.json')), JSON.stringify(face));
  const typedVm = await initSimnet(typedBuilt, true);
  assert.deepEqual(typedVm.callReadOnlyFn('next', 'local', [], typedVm.deployer).result, Cl.uint(6));
  assert.deepEqual(typedVm.callReadOnlyFn('next', 'published', [], typedVm.deployer).result, Cl.uint(7));
  // Without the interface, the literals stay int, and Clarinet refuses them.
  writeFileSync(join(typedDir, 'dep.json'), '{"epoch":"Epoch33","clarity_version":"Clarity4"}');
  const untyped = spawnSync(compiler, ['build', '--manifest', typedManifest, '--clarinet', clarinet], opts);
  assert.equal(untyped.status, 1);
  assert.match(untyped.stderr, /next\.luc:3:\d+: error: generated contract: expecting expression of type 'uint', found 'int'/);
  // An interface that is not Clarinet's is refused, with its file and what was found.
  writeFileSync(join(typedDir, 'dep.json'), JSON.stringify(face).replace('"uint128"', '"uint256"'));
  const malformed = spawnSync(compiler, ['build', '--manifest', typedManifest, '--clarinet', clarinet], opts);
  assert.equal(malformed.status, 1);
  assert.match(malformed.stderr, /^lucidc: error: .*\/dep\.json: unknown type `"uint256"` in the result of `get-x`$/m);
  // The SIP traits shipped with the compiler (v0.15): imported with no dependency, given to
  // Clarinet in the cache of the generation, offline (a proxy that refuses every connection),
  // and only those that a contract names; a dependency for one is refused.
  const sipDir = join(scratch, 'sip project');
  mkdirSync(sipDir);
  const sft = 'SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait';
  writeFileSync(join(sipDir, 'reader.luc'), `import { sip013-semi-fungible-token-trait as Sft } from '${sft};
contract Reader {
    public fn balance(token: Trait<Sft>, id: uint, who: principal): Result<uint, uint> {
        return token.get_balance(id, who);
    }
}
`);
  const sipManifest = join(sipDir, 'lucid.json');
  writeFileSync(sipManifest, JSON.stringify({contracts: [{name: 'reader', source: 'reader.luc'}]}));
  const offline = {...opts, env: {...process.env, HTTPS_PROXY: 'http://127.0.0.1:9', HTTP_PROXY: 'http://127.0.0.1:9'}};
  const sipBuilt = execFileSync(compiler, ['build', '--manifest', sipManifest, '--clarinet', clarinet], offline).trim();
  assert.match(text(sipBuilt), new RegExp(`\\[\\[project\\.requirements\\]\\]\\ncontract_id = "${sft}"\\n`));
  assert.doesNotMatch(text(sipBuilt), /sip013-transfer-many-trait/);
  assert.equal(text(join(dirname(sipBuilt), '.cache', 'requirements', sft + '.clar')), text(join(root, 'src', 'traits', sft + '.clar')));
  assert.match(text(join(dirname(sipBuilt), 'contracts', 'reader.clar')), new RegExp(`\\(use-trait Sft '${sft}\\.sip013-semi-fungible-token-trait\\)`));
  writeFileSync(sipManifest, JSON.stringify({contracts: [{name: 'reader', source: 'reader.luc'}], dependencies: [{name: sft, source: 'sft.clar'}]}));
  placed(['build', '--manifest', sipManifest, '--clarinet', clarinet], sipManifest,
    new RegExp(`^\`${sft}\` is known to the compiler, and the compiler gives Clarinet its source: remove it from the dependencies$`), `"${sft}"`);
  // The published files (v0.13): `out_dir`, `lucidc build --check`, the compiler pinned.
  const pub = join(scratch, 'published project');
  mkdirSync(pub);
  const pubManifest = join(pub, 'lucid.json');
  const pubArgs = ['build', '--manifest', pubManifest, '--clarinet', clarinet];
  const savePub = data => writeFileSync(pubManifest, JSON.stringify(data));
  const pubRun = (...extra) => spawnSync(compiler, [...pubArgs, ...extra], opts);
  const generations = () => existsSync(join(pub, 'build', '4.1')) ? readdirSync(join(pub, 'build', '4.1')).length : 0;
  const pubService = join(pub, 'service.luc');
  writeFileSync(join(pub, raw.source), '(define-read-only (read) u41)\n');
  writeFileSync(pubService, goodService);
  writeFileSync(join(pub, client.source), 'contract Client { readonly fn read(): uint { return .service.read() + 1u; } }');
  const pubConfig = {contracts: [client, service], dependencies: [raw], out_dir: 'out'};
  savePub(pubConfig);
  // Before the first build, the published files are missing; --check writes nothing.
  let checked = pubRun('--check');
  assert.equal(checked.status, 1, checked.stderr);
  assert.equal(checked.stdout, '');
  assert.match(checked.stderr, /^lucidc: error: .*\/out\/client\.clar: missing; it is the Clarity compiled from .*\/client\.luc$/m);
  assert.match(checked.stderr, /^lucidc: error: 2 published files are not the Clarity compiled now: `lucidc build` rewrites them; the manifest pins no compiler: pin this one, `"lucidc": "[^"]+"`, so that the published Clarity can always be rebuilt byte for byte$/m);
  assert.equal(existsSync(join(pub, 'out')), false);
  assert.equal(existsSync(join(pub, 'build')), false);
  // build writes the generation, then out_dir: the contracts written in Lucid, as the generation has them.
  const pubBuilt = execFileSync(compiler, pubArgs, opts).trim();
  assert.deepEqual(readdirSync(join(pub, 'out')).sort(), ['client.clar', 'service.clar']);
  for (const name of ['client', 'service']) {
    assert.equal(text(join(pub, 'out', name + '.clar')), text(join(dirname(pubBuilt), 'contracts', name + '.clar')), name);
  }
  const servicePub = join(pub, 'out', 'service.clar');
  const written = statSync(servicePub).mtimeMs;
  // --check after the build: silent, and nothing written, no generation, the same CURRENT.
  const count = generations(), active = text(join(pub, 'build', '4.1', 'CURRENT'));
  checked = pubRun('--check');
  assert.deepEqual([checked.status, checked.stdout, checked.stderr], [0, '', '']);
  assert.deepEqual([generations(), text(join(pub, 'build', '4.1', 'CURRENT'))], [count, active]);
  // A build that changes nothing leaves the published files as they are.
  execFileSync(compiler, pubArgs, opts);
  assert.equal(statSync(servicePub).mtimeMs, written);
  // lucidc check (v0.14): the same validation, and nothing written, nor compared.
  const checkArgs = ['check', '--manifest', pubManifest, '--clarinet', clarinet];
  const checkRun = () => spawnSync(compiler, checkArgs, opts);
  const state = () => [readdirSync(join(pub, 'build', '4.1')).sort().join(), text(join(pub, 'build', '4.1', 'CURRENT')), statSync(servicePub).mtimeMs];
  const untouched = state();
  const onlyChecked = checkRun();
  assert.deepEqual([onlyChecked.status, onlyChecked.stdout, onlyChecked.stderr], [0, '', '']);
  assert.deepEqual(state(), untouched);
  // An edited file is reported at its first difference, in both formats.
  const publishedText = text(servicePub);
  writeFileSync(servicePub, publishedText.replace('.raw read', '.raw reed'));
  const differs = publishedText.indexOf('.raw read') + '.raw re'.length;
  const differsLine = publishedText.slice(0, differs).split('\n').length;
  const differsColumn = differs - publishedText.lastIndexOf('\n', differs - 1);
  checked = pubRun('--check');
  assert.equal(checked.status, 1);
  assert.match(checked.stderr, new RegExp(`/out/service\\.clar:${differsLine}:${differsColumn}: error: differs from the Clarity compiled from .*/service\\.luc\\n`));
  assert.match(checked.stderr, /\nlucidc: error: 1 published file is not the Clarity compiled now: `lucidc build` rewrites it; the manifest pins no compiler/);
  const json = outputs(pubRun('--check', '--message-format', 'json').stderr, '--check');
  assert.ok(json[0].file.endsWith('/out/service.clar'), json[0].file);
  assert.equal(json[0].range.start.offset, differs);
  assert.equal(json.at(-1).file, null);
  // A published file that differs is no matter for lucidc check, which compares nothing.
  assert.deepEqual([checkRun().status, checkRun().stderr], [0, '']);
  // The version of this compiler pinned: accepted, and the hint is no longer given.
  const version = execFileSync(compiler, ['--version'], opts).trim().replace(/^lucidc /, '');
  savePub({...pubConfig, lucidc: version});
  checked = pubRun('--check');
  assert.equal(checked.status, 1);
  assert.match(checked.stderr, /\nlucidc: error: 1 published file is not the Clarity compiled now: `lucidc build` rewrites it\n$/);
  execFileSync(compiler, pubArgs, opts);
  assert.equal(text(servicePub), publishedText);
  assert.equal(pubRun('--check').status, 0);
  // Another version, or something else than an exact version, refuses the manifest before any
  // source is read: nothing is built.
  const built0 = generations();
  writeFileSync(pubService, 'contract Service { this does not parse }');
  savePub({...pubConfig, lucidc: '0.0.1'});
  const pinnedText = text(pubManifest), pin = pinnedText.indexOf('"0.0.1"');
  for (const extra of [[], ['--check']]) {
    const refused = pubRun(...extra);
    assert.equal(refused.status, 1);
    assert.equal(refused.stderr, `${pubManifest}:1:${pin + 1}: error: this project pins lucidc 0.0.1, and this is lucidc ${version}: another version may produce other Clarity. Build it with lucidc 0.0.1, or change the pin and review the differences with \`lucidc build --check\`\n 1 | ${pinnedText}\n   | ${' '.repeat(pin)}^^^^^^^\n`);
  }
  savePub({...pubConfig, lucidc: '^0.13'});
  placed(pubArgs, pubManifest, /^`lucidc` is the exact version of the compiler that builds the project, such as "[^"]+", not `\^0\.13`$/, '"^0.13"');
  assert.equal(generations(), built0);
  writeFileSync(pubService, goodService);
  // deny_warnings stops --check as it stops build.
  savePub({...pubConfig, deny_warnings: true});
  writeFileSync(pubService, 'contract Service { const UNUSED = 1u; readonly fn read(): uint { return .raw.read(); } }');
  checked = pubRun('--check');
  assert.equal(checked.status, 1);
  assert.match(checked.stderr, /warning\[clarinet:unused_const\][^]*\nlucidc: error: compilation refused: 1 warning with --deny-warnings/);
  // lucidc check gives the diagnostics of lucidc build, which writes nothing either when refused.
  const deniedBuild = pubRun(), deniedCheck = checkRun();
  assert.equal(deniedBuild.status, 1);
  assert.deepEqual([deniedCheck.status, deniedCheck.stdout, deniedCheck.stderr], [1, '', deniedBuild.stderr]);
  writeFileSync(pubService, goodService);
  // Without out_dir, --check has nothing to compare: refused.
  savePub({contracts: [client, service], dependencies: [raw]});
  assert.match(pubRun('--check').stderr, /lucid\.json: `--check` compares the Clarity with the files of `out_dir`, which this manifest does not set/);
  // lucidc check needs no out_dir.
  const withoutOut = checkRun();
  assert.deepEqual([withoutOut.status, withoutOut.stdout, withoutOut.stderr], [0, '', '']);
  assert.match(spawnSync(compiler, [...checkArgs, '--check'], opts).stderr, /^lucidc: error: `lucidc check` compares nothing: `lucidc build --check` compares the files of `out_dir`/);
  // A published file that would replace an input is refused, and the input is left as it is.
  savePub({contracts: [{name: 'local', source: service.source}], dependencies: [raw], out_dir: '.'});
  const overwrite = pubRun();
  assert.equal(overwrite.status, 1);
  assert.match(overwrite.stderr, /lucidc: error: the output would overwrite an input: .*\/\.\/local\.clar|lucidc: error: the output would overwrite an input: .*\/local\.clar/);
  assert.equal(text(join(pub, raw.source)), '(define-read-only (read) u41)\n');
  // A single contract: --check compares with the file of -o, and writes nothing.
  const singleOut = join(pub, 'single.clar');
  const singleArgs = [pubService, '--contract-name', 'service', '--dep', 'raw=' + join(pub, raw.source), '--clarinet', clarinet];
  const singleRun = (...extra) => spawnSync(compiler, [...singleArgs, ...extra], opts);
  // lucidc check INPUT.luc: the contract alone, validated, and no Clarity written.
  const singleChecked0 = spawnSync(compiler, ['check', ...singleArgs], opts);
  assert.deepEqual([singleChecked0.status, singleChecked0.stdout, singleChecked0.stderr], [0, '', '']);
  const singleRefused = spawnSync(compiler, ['check', ...singleArgs, '-o', singleOut], opts);
  assert.deepEqual([singleRefused.status, singleRefused.stderr], [1, 'lucidc: error: `lucidc check` writes nothing: to write the Clarity, `lucidc INPUT.luc -o OUTPUT.clar`\n']);
  assert.equal(existsSync(singleOut), false);
  assert.match(singleRun('--check').stderr, /^lucidc: error: `--check` compares the Clarity with the file of `-o OUTPUT\.clar`: give it\n$/);
  assert.match(singleRun('-o', singleOut, '--check').stderr, /single\.clar: missing; it is the Clarity compiled from .*service\.luc\n$/);
  assert.equal(existsSync(singleOut), false);
  assert.equal(singleRun('-o', singleOut).status, 0);
  const singleWritten = statSync(singleOut).mtimeMs;
  assert.deepEqual([singleRun('-o', singleOut, '--check').status, statSync(singleOut).mtimeMs], [0, singleWritten]);
  writeFileSync(singleOut, text(singleOut) + ';; edited\n');
  const singleChecked = singleRun('-o', singleOut, '--check');
  assert.equal(singleChecked.status, 1);
  assert.match(singleChecked.stderr, /single\.clar:\d+:1: error: differs from the Clarity compiled from .*service\.luc\n/);
  assert.ok(text(singleOut).endsWith(';; edited\n'));
  console.log('Project mode · transitive dependencies, epoch 4.1 only, local dependency in Clarity 2, the interface beside a dependency, the SIP traits shipped, diagnostics, the errors of the manifest at their place, failures and concurrency, generations kept and removed, out_dir, build --check, lucidc check and the pinned compiler validated');
} finally {
  rmSync(scratch, {recursive: true, force: true});
}
