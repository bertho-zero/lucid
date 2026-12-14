// `lucidc verify` (v0.17, step 17b), against a node copied on disk, as tests/deps.mjs does: the
// answers of `/v2/contracts/interface` and `/v2/contracts/source` as files under a `file://` URL,
// which curl reads as it reads HTTPS. No network. A project pinned to this compiler is built with
// Clarinet in each mode of `doc_comments`, and what `out_dir` holds is deployed on the node with
// the interface that the simnet gives, then verified against the project:
//
//   - identical (exit 0): the bytes of `out_dir`, deployed in Clarity 7; the same under another
//     name with `--contract`, refused without it;
//   - equivalent (exit 3): the Clarity of another mode of `doc_comments`, said identical with
//     it, from each mode of the manifest; and the bytes laid out by hand, identical with none;
//   - different (exit 2): a body changed, its definition named at its line, the interface the
//     same; a parameter changed, the interface differs too; the bytes of `out_dir` deployed in
//     Clarity 3;
//   - errors (exit 1): a contract that the node does not have, a manifest that pins another
//     compiler, a project that does not compile, an id that is none;
//   - `--message-format json`: one object on standard output for a verdict, the JSON diagnostics
//     on standard error for an error;
//   - a conversion (v0.21): a contract of Clarity 2 with constants in kebab-case, deployed with
//     the interface that the simnet gives and imported by its id, is `converted` (exit 4), its
//     interface compared and not its bytes; a function added to the Lucid, `different` with one
//     compatible change; a parameter narrowed, one breaking change; the first line removed, or a
//     conversion of the file, the bytes compared; the conversion into a project at its id
//     (`--into`), `converted`.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {initSimnet} from '@stacks/clarinet-sdk';
import {temporaryFolder} from './temporary.mjs';
import {output} from './jsonschema.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-verify-');
const api = join(temporary, 'node');
const url = pathToFileURL(api).href;
const deployer = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
const id = name => `${deployer}.${name}`;

const run = (args, cwd) => spawnSync(compiler, args, {cwd, encoding: 'utf8'});
const version = run(['--version']).stdout.trim().replace(/^lucidc /, '');

// A deployed contract on the node on disk: its source, its interface, its height.
function deploy(name, source, iface, height = 50) {
  for (const kind of ['interface', 'source']) mkdirSync(join(api, 'v2/contracts', kind, deployer), {recursive: true});
  writeFileSync(join(api, 'v2/contracts/interface', deployer, name), JSON.stringify(iface));
  writeFileSync(join(api, 'v2/contracts/source', deployer, name), JSON.stringify({source, publish_height: height, proof: ''}));
}

// The project: a contract with doc comments, so that the three modes give three texts, and a
// tuple, whose commas the comparison sets aside.
const token = `contract Token {
    /// The most that one call mints.
    const LIMIT = 1_000;
    const TOO_MUCH = err(100);

    state total: uint = 0;
    map minted: Map<principal, uint>;

    /// Mints \`amount\` for the caller.
    ///
    /// The total grows with it.
    public fn mint(amount: uint): Result<uint, uint> {
        require(amount <= LIMIT, TOO_MUCH);
        minted[tx.sender] = (minted[tx.sender] ?? 0) + amount;
        total = total + amount;
        return ok(total);
    }

    /// What \`who\` minted, and the total.
    readonly fn info(who: principal): { minted: uint, total: uint } {
        return { minted: minted[who] ?? 0, total: total };
    }
}
`;
function project(name, {pin = version, mode, source = token} = {}) {
  const folder = join(temporary, name);
  mkdirSync(join(folder, 'src'), {recursive: true});
  const fields = [`  "lucidc": "${pin}",`, '  "out_dir": "contracts",', ...(mode ? [`  "doc_comments": "${mode}",`] : [])];
  writeFileSync(join(folder, 'lucid.json'), `{\n${fields.join('\n')}\n  "contracts": [\n    { "name": "token", "source": "src/Token.luc" }\n  ]\n}\n`);
  writeFileSync(join(folder, 'src/Token.luc'), source);
  return folder;
}
// The Clarity that `lucidc build` writes for a project, and the interface of its contract that
// the simnet gives, deployed as a node serves it.
async function built(folder) {
  const result = run(['build', '--clarinet', clarinet], folder);
  assert.equal(result.status, 0, result.stderr);
  const vm = await initSimnet(result.stdout.trim(), true);
  const iface = vm.getContractsInterfaces().get(id('token'));
  assert.equal(iface.clarity_version, 'Clarity7');
  return {clarity: readFileSync(join(folder, 'contracts/token.clar'), 'utf8'), iface};
}
const verify = (folder, name, ...more) => run(['verify', id(name), '--api', url, ...more], folder);
const compiled = `the Clarity that lucidc ${version} compiles from \`token\` of lucid.json`;

try {
  const modes = ['none', 'summary', 'full'];
  const text = {};
  let iface;
  for (const mode of modes) ({clarity: text[mode], iface} = await built(project(`built-${mode}`, {mode})));
  assert.equal(new Set(Object.values(text)).size, 3, 'three modes, three texts');
  deploy('token', text.none, iface, 50);

  // Identical: the project of the manifest (no `doc_comments`, "none"), the contract of its name.
  const plain = project('plain');
  const identical = verify(plain, 'token');
  assert.equal(identical.status, 0, identical.stderr);
  assert.equal(identical.stdout, `${id('token')}: identical: ${compiled}, byte for byte (${text.none.length} bytes), deployed in Clarity 7 at height 50\n`);
  assert.equal(identical.stderr, '');
  // Under another name: `--contract` names the contract of the manifest.
  deploy('token-v2', text.none, iface, 51);
  const unnamed = verify(plain, 'token-v2');
  assert.equal(unnamed.status, 1);
  assert.equal(unnamed.stdout, '');
  assert.equal(unnamed.stderr, `lucidc: error: lucid.json has no contract named \`token-v2\`, the name of \`${id('token-v2')}\`: its contracts are \`token\`; \`--contract NAME\` gives the one deployed as \`${id('token-v2')}\`\n`);
  const renamed = verify(plain, 'token-v2', '--contract', 'token');
  assert.equal(renamed.status, 0, renamed.stderr);
  assert.match(renamed.stdout, /: identical: .* at height 51\n$/);
  assert.match(verify(plain, 'token-v2', '--contract', 'vault').stderr, /lucid\.json has no contract named `vault`: its contracts are `token`\n$/);

  // Equivalent: the Clarity of another mode of `doc_comments`, from each mode of the manifest.
  for (const [manifest, deployed] of [['none', 'full'], ['summary', 'none'], ['full', 'summary']]) {
    deploy(`token-${deployed}`, text[deployed], iface);
    const result = verify(project(`equivalent-${manifest}`, {mode: manifest}), `token-${deployed}`, '--contract', 'token');
    assert.equal(result.status, 3, result.stderr);
    const [first, second] = result.stdout.trimEnd().split('\n');
    const n = Math.abs(text[deployed].length - text[manifest].length);
    const more = text[deployed].length > text[manifest].length ? 'more' : 'fewer';
    assert.equal(first, `${id(`token-${deployed}`)}: equivalent, not identical: ${compiled}, comments, whitespace and the commas of tuples aside; ` +
      `the same code, which behaves the same, in ${text[deployed].length} bytes where the compiled Clarity has ${text[manifest].length}: ` +
      `each call that loads the contract pays for ${n} bytes ${more} than the compiled Clarity would, in read_length and in runtime`);
    assert.equal(second, `identical with "doc_comments": "${deployed}"; the manifest says "${manifest}"`);
  }
  // Laid out by hand, a comment added, the commas of a tuple removed: identical with no mode.
  const laid = ';; Deployed by hand.\n' + text.none.replace(/\n  +/g, ' ').replace(/, /g, ' ').replace(/\n\n/g, '\n');
  assert.notEqual(laid, text.none);
  deploy('token-laid', laid, iface);
  const handmade = verify(plain, 'token-laid', '--contract', 'token');
  assert.equal(handmade.status, 3, handmade.stderr);
  assert.equal(handmade.stdout.trimEnd().split('\n').length, 1, handmade.stdout);
  assert.match(handmade.stdout, new RegExp(`in ${laid.length} bytes where the compiled Clarity has ${text.none.length}: `));

  // Different: a body changed, named at its line; the interface the same.
  const lineOf = (source, needle) => source.slice(0, source.indexOf(needle)).split('\n').length;
  const body = text.none.replace('(+ (var-get total) amount)', '(+ (var-get total) amount u1)');
  assert.notEqual(body, text.none);
  deploy('token-body', body, iface);
  const changed = verify(plain, 'token-body', '--contract', 'token');
  assert.equal(changed.status, 2, changed.stderr);
  const line = lineOf(text.none, '(+ (var-get total) amount)');
  assert.equal(changed.stdout, `${id('token-body')}: different from ${compiled}, from \`define-public mint\`: line ${line} of the deployed source and line ${line} of the compiled Clarity; the interface is the same\n`);
  // A parameter of another type, in a project built for it: the interface differs too.
  const otherSource = token.replace('readonly fn info(who: principal)', 'readonly fn info(who: principal, at: uint)');
  const other = await built(project('built-other', {source: otherSource}));
  deploy('token-other', other.clarity, other.iface);
  const differs = verify(plain, 'token-other', '--contract', 'token');
  assert.equal(differs.status, 2, differs.stderr);
  assert.equal(differs.stdout, `${id('token-other')}: different from ${compiled}, from \`define-read-only info\`: line ${lineOf(other.clarity, '(at uint)')} of the deployed source and line ${lineOf(text.none, '(define-read-only (info')} of the compiled Clarity; the interface differs too, at the function \`info\`\n`);
  // The same text in Clarity 3.
  deploy('token-3', text.none, {...iface, epoch: 'Epoch30', clarity_version: 'Clarity3'});
  const older = verify(plain, 'token-3', '--contract', 'token');
  assert.equal(older.status, 2, older.stderr);
  assert.equal(older.stdout, `${id('token-3')}: different: ${compiled}, byte for byte, but deployed in Clarity 3; the interface is the same\n` +
    'lucidc writes Clarity 7: the same text in another version of Clarity may be read otherwise\n');

  // Errors: not deployed, another pin, a project that does not compile, no id.
  const missing = verify(plain, 'nowhere', '--contract', 'token');
  assert.equal(missing.status, 1);
  assert.equal(missing.stdout, '');
  assert.equal(missing.stderr, `lucidc: error: \`${id('nowhere')}\` is not deployed: ${url} does not have it\n`);
  const pinned = verify(project('pinned', {pin: '0.0.1'}), 'token');
  assert.equal(pinned.status, 1);
  assert.match(pinned.stderr, /^lucid\.json:2:13: error: this project pins lucidc 0\.0\.1, and this is lucidc .*\. Build it with lucidc 0\.0\.1, /);
  const broken = verify(project('broken', {source: token.replace('return ok(total);', 'return ok(totl);')}), 'token');
  assert.equal(broken.status, 1);
  assert.match(broken.stderr, /^src\/Token\.luc:\d+:\d+: error: .*totl/);
  for (const [args, message] of [
    [['verify', '--api', url], '`lucidc verify` takes the id of a deployed contract, ADDRESS.name'],
    [['verify', 'token', '--api', url], '`token` is not the id of a deployed contract, ADDRESS.name'],
    [['verify', id('token'), '--api', 'http://node'], '--api takes the URL of a node, https://…, not `http://node`'],
    [['verify', id('token'), '--other'], 'unknown argument for verify `--other`'],
  ]) {
    const result = run(args, plain);
    assert.equal(result.status, 1, args.join(' '));
    assert.equal(result.stderr, `lucidc: error: ${message}\n`);
  }

  // JSON: the verdict as one object on standard output, an error as a diagnostic.
  const json = args => {
    const result = verify(plain, ...args, '--message-format', 'json');
    return {status: result.status, out: result.stdout ? output(JSON.parse(result.stdout), args.join(' ')) : null, err: result.stderr};
  };
  const same = json(['token']);
  assert.equal(same.status, 0);
  assert.deepEqual(same.out, {schema: 1, type: 'verify', id: id('token'), contract: 'token', verdict: 'identical', compiler: version,
    doc_comments: {manifest: 'none', identical_with: null}, bytes: {deployed: text.none.length, compiled: text.none.length},
    deployed: {clarity_version: 'Clarity7', epoch: iface.epoch, publish_height: 50}, first_difference: null, interface_differs: false,
    converted: false, interface_changes: null});
  assert.equal(same.err, '');
  const full = json(['token-full', '--contract', 'token']);
  assert.equal(full.status, 3);
  assert.deepEqual([full.out.verdict, full.out.doc_comments, full.out.bytes], ['equivalent', {manifest: 'none', identical_with: 'full'}, {deployed: text.full.length, compiled: text.none.length}]);
  const differing = json(['token-other', '--contract', 'token']);
  assert.equal(differing.status, 2);
  assert.deepEqual([differing.out.verdict, differing.out.first_difference, differing.out.interface_differs],
    ['different', {definition: 'define-read-only info', deployed_line: lineOf(other.clarity, '(at uint)'), compiled_line: lineOf(text.none, '(define-read-only (info')}, true]);
  const three = json(['token-3', '--contract', 'token']);
  assert.deepEqual([three.status, three.out.verdict, three.out.first_difference, three.out.deployed.clarity_version], [2, 'different', null, 'Clarity3']);
  const absent = json(['nowhere', '--contract', 'token']);
  assert.equal(absent.status, 1);
  assert.equal(absent.out, null);
  const diagnostic = output(JSON.parse(absent.err), 'absent');
  assert.deepEqual([diagnostic.type, diagnostic.severity, diagnostic.origin, diagnostic.message],
    ['diagnostic', 'error', 'cli', `\`${id('nowhere')}\` is not deployed: ${url} does not have it`]);

  // A conversion: a contract of Clarity 2, deployed with the interface that the simnet gives,
  // imported by its id; verified by its interface, each constant under the name that the import
  // gave it.
  const original = `;; A vault, in Clarity 2.
(define-constant err-zero (err u100))
(define-constant err-big (err u101))

(define-data-var total uint u0)
(define-map deposits principal uint)

(define-private (twice (x uint)) (* x u2))

(define-public (deposit (amount uint))
  (begin
    (asserts! (> amount u0) err-zero)
    (asserts! (< amount u1000) err-big)
    (map-set deposits tx-sender (twice amount))
    (var-set total (+ (var-get total) amount))
    (ok (var-get total))))

(define-read-only (echo (memo (buff 32)))
  (ok (len memo)))
`;
  const clarinetProject = join(temporary, 'original');
  mkdirSync(join(clarinetProject, 'contracts'), {recursive: true});
  mkdirSync(join(clarinetProject, 'settings'), {recursive: true});
  writeFileSync(join(clarinetProject, 'settings', 'Devnet.toml'), readFileSync(join(root, 'corpus', 'Devnet.toml'), 'utf8'));
  writeFileSync(join(clarinetProject, 'contracts', 'vault.clar'), original);
  writeFileSync(join(clarinetProject, 'Clarinet.toml'), '[project]\nname = "original"\n\n[contracts.vault]\npath = "contracts/vault.clar"\nclarity_version = 2\nepoch = "3.0"\n');
  const vaultFace = (await initSimnet(join(clarinetProject, 'Clarinet.toml'), true)).getContractsInterfaces().get(id('vault'));
  assert.equal(vaultFace.clarity_version, 'Clarity2');
  deploy('vault', original, vaultFace, 41);
  const imported = run(['import', id('vault'), '--api', url, '--out', 'converted'], temporary);
  assert.equal(imported.status, 0, imported.stderr);
  const conversion = join(temporary, 'converted');
  const lucid = readFileSync(join(conversion, 'src/Vault.luc'), 'utf8');
  assert.ok(lucid.startsWith(`// Imported from ${id('vault')}.\n`) && lucid.includes('const ERR_ZERO = err(100);'), lucid);
  const converted = verify(conversion, 'vault');
  assert.equal(converted.status, 4, converted.stdout + converted.stderr);
  assert.equal(converted.stdout, `${id('vault')}: converted: \`vault\` of lucid.json, imported from it, has its interface, each constant under the name that the import gave it; ` +
    'a conversion is Clarity written by lucidc, not the bytes deployed, which are not compared: compare their behaviour by running the same calls on both\n');
  const convertedJson = output(JSON.parse(verify(conversion, 'vault', '--message-format', 'json').stdout), 'converted');
  assert.deepEqual([convertedJson.verdict, convertedJson.converted, convertedJson.interface_changes, convertedJson.first_difference, convertedJson.interface_differs],
    ['converted', true, [], null, false]);
  assert.deepEqual(convertedJson.deployed, {clarity_version: 'Clarity2', epoch: 'Epoch30', publish_height: 41});
  // Edited: a function added, compatible; a parameter narrowed, breaking.
  const editLucid = text => writeFileSync(join(conversion, 'src/Vault.luc'), text);
  const said = `${id('vault')}: different: \`vault\` of lucid.json, imported from it, does not have its interface; ` +
    'a conversion is Clarity written by lucidc, not the bytes deployed, which are not compared\n';
  const lastBrace = lucid.lastIndexOf('}');
  editLucid(lucid.slice(0, lastBrace) + '\n    readonly fn extra(): uint {\n        return 1;\n    }\n}\n');
  const extended = verify(conversion, 'vault');
  assert.equal(extended.status, 2, extended.stderr);
  assert.equal(extended.stdout, said + 'compatible: the function `extra`, which the deployed contract has not\n');
  assert.ok(lucid.includes('echo(memo: Buff<32>)'), lucid);
  editLucid(lucid.replace('echo(memo: Buff<32>)', 'echo(memo: Buff<16>)'));
  const narrowed = verify(conversion, 'vault');
  assert.equal(narrowed.status, 2, narrowed.stderr);
  assert.equal(narrowed.stdout, said + 'breaking: the function `echo`: the parameter 1, `memo: Buff<32>` in the deployed contract, `memo: Buff<16>` in the Lucid\n');
  const narrowedJson = output(JSON.parse(verify(conversion, 'vault', '--message-format', 'json').stdout), 'narrowed');
  assert.deepEqual([narrowedJson.verdict, narrowedJson.converted, narrowedJson.interface_differs, narrowedJson.first_difference], ['different', true, true, null]);
  assert.deepEqual(narrowedJson.interface_changes.map(c => [c.item, c.name, c.change, c.class]), [['function', 'echo', 'parameter', 'breaking']]);
  // Without its first line, the bytes are compared.
  editLucid(lucid.slice(lucid.indexOf('\n\n') + 2));
  const unmarked = verify(conversion, 'vault');
  assert.equal(unmarked.status, 2, unmarked.stderr);
  assert.match(unmarked.stdout, new RegExp(`^${id('vault')}: different from the Clarity that lucidc .* from \`define-constant err-zero\`: .*, and deployed in Clarity 2; the interface differs too, at the constant \`ERR_BIG\`\n`));
  assert.equal(output(JSON.parse(verify(conversion, 'vault', '--message-format', 'json').stdout), 'not converted').converted, false);
  // A conversion of the file: its first line names no id, and the bytes are compared.
  writeFileSync(join(temporary, 'vault.clar'), original);
  const fromFile = run(['import', 'vault.clar', '--clarity-version', '2', '--out', 'from-file'], temporary);
  assert.equal(fromFile.status, 0, fromFile.stderr);
  assert.ok(readFileSync(join(temporary, 'from-file/src/Vault.luc'), 'utf8').startsWith('// Imported from vault.clar.\n'));
  const fileVerified = verify(join(temporary, 'from-file'), 'vault');
  assert.equal(fileVerified.status, 2, fileVerified.stderr);
  assert.match(fileVerified.stdout, /: different from the Clarity that lucidc /);
  // Converted into a project at its id.
  const into = join(temporary, 'into');
  mkdirSync(join(into, 'src'), {recursive: true});
  writeFileSync(join(into, 'lucid.json'), `{\n  "lucidc": "${version}",\n  "out_dir": "contracts",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" }\n  ]\n}\n`);
  writeFileSync(join(into, 'src/Main.luc'), `import vault from '${id('vault')};\n\ncontract Main {\n    public fn put(amount: uint): Result<uint, uint> {\n        return vault.deposit(amount);\n    }\n}\n`);
  assert.equal(run(['deps', 'add', id('vault'), '--api', url], into).status, 0);
  const moved = run(['import', id('vault'), '--api', url, '--into', 'lucid.json'], into);
  assert.equal(moved.status, 0, moved.stderr);
  const atId = verify(into, 'vault');
  assert.equal(atId.status, 4, atId.stdout + atId.stderr);
  assert.match(atId.stdout, new RegExp(`^${id('vault')}: converted: \`${id('vault')}\` of lucid\.json, imported from it, has its interface`));

  // The help, which the site and the top-level help list.
  const help = run(['verify', '--help']);
  assert.equal(help.status, 0);
  assert.match(help.stdout, /^Usage: lucidc verify ADDRESS\.name /);
  assert.match(run(['--help']).stdout, /\n {7}lucidc verify ADDRESS\.name /);
  console.log(`verify: identical, and under another name with --contract · equivalent from each mode of doc_comments, identical with another, and laid out by hand · ` +
    'different: a body (the interface the same), a parameter (the interface too), the same text in Clarity 3 · not deployed, the pin, a compile error, 4 arguments refused · JSON · ' +
    'a conversion of Clarity 2: converted, a function added (compatible), a parameter narrowed (breaking), its first line removed and a conversion of the file (the bytes compared), converted into a project at its id');
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
