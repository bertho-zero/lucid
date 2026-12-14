// `lucidc abi diff` (v0.21, step 21d), against a node copied on disk, as tests/verify.mjs does: v1
// of a contract built by `lucidc build` with Clarinet and deployed on the node with the interface
// that the simnet gives, then compared with versions of its Lucid:
//
//   1. a v2 with a function added, a parameter widened and a result narrowed: `compatible` (exit
//      3); a caller of a trait of v1's functions, given v2, accepted by `clarinet check`;
//   2. a v2 with a function removed, an access changed, a map's value changed, a token removed
//      and `implements` dropped: `breaking` (exit 2), each change classed, the trait compatible;
//      then each change that reaches a caller alone, against Clarinet: a function removed, a
//      parameter narrowed and a result widened, refused by `clarinet check` where v1's trait is
//      expected; a public function become read-only, accepted there but refused as a transaction
//      by the simnet; `implements` dropped, the functions kept, `compatible` (exit 3), and
//      accepted where the trait that it dropped is expected (conformance goes by signature);
//   3. v1 given as an interface file: the same changes, the traits not compared;
//   4. the 14 ports of the corpus against the interfaces of their originals, which the simnet
//      gives (corpus/equivalence.mjs, INTERFACES): functions, maps, variables and tokens the same,
//      the constants renamed the only changes, each compatible;
//   5. errors (exit 1): a contract that the node does not have, a Clarity source, a Lucid source
//      that does not compile, a side missing, a command that is none;
//   6. `--message-format json`: one object on standard output, an error as a JSON diagnostic.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {existsSync, mkdirSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {initSimnet} from '@stacks/clarinet-sdk';
import {Cl} from '@stacks/transactions';
import {temporaryFolder} from './temporary.mjs';
import {output} from './jsonschema.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-abidiff-');
const api = join(temporary, 'node');
const url = pathToFileURL(api).href;
const deployer = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
const id = name => `${deployer}.${name}`;
const corpus = join(root, 'corpus');

const run = (args, cwd) => spawnSync(compiler, args, {cwd, encoding: 'utf8'});
const version = run(['--version']).stdout.trim().replace(/^lucidc /, '');

// A deployed contract on the node on disk: its source, its interface.
function deploy(name, source, iface) {
  for (const kind of ['interface', 'source']) mkdirSync(join(api, 'v2/contracts', kind, deployer), {recursive: true});
  writeFileSync(join(api, 'v2/contracts/interface', deployer, name), JSON.stringify(iface));
  writeFileSync(join(api, 'v2/contracts/source', deployer, name), JSON.stringify({source, publish_height: 7, proof: ''}));
}

// v1: a token that implements a trait of the project, with a map, a variable and a token.
const owned = `contract Owned {
    trait owned_trait {
        fn owner(): Result<principal, uint>;
    }
}
`;
const v1 = `import { owned_trait as Owned } from .owned;

contract Token implements Owned {
    const EMPTY = err(100);
    const FULL = err(101);

    state total: uint = 0;
    map balances: Map<principal, uint>;
    token gold: Fungible;

    public fn deposit(memo: Buff<32>): Result<uint, uint> {
        require(memo.len() > 0, EMPTY);
        total = total + 1;
        return ok(total);
    }

    readonly fn tag(): Result<Ascii<10>, uint> {
        require(total < 1_000, FULL);
        return ok("abcdefghij");
    }

    public fn burn(amount: uint): Result<bool, uint> {
        require(amount > 0, EMPTY);
        balances[tx.sender] = amount;
        return ok(true);
    }

    public fn owner(): Result<principal, uint> {
        require(total < 1_000, FULL);
        return ok(tx.sender);
    }
}
`;
// v1 with each edit `[from, to]` made.
const edited = (...edits) => edits.reduce((text, [from, to]) => {
  assert.ok(text.includes(from), from);
  return text.replace(from, to);
}, v1);
const burn = `    public fn burn(amount: uint): Result<bool, uint> {
        require(amount > 0, EMPTY);
        balances[tx.sender] = amount;
        return ok(true);
    }

`;
const widened = ['deposit(memo: Buff<32>)', 'deposit(memo: Buff<64>)'];
const narrowed = ['readonly fn tag(): Result<Ascii<10>, uint> {', 'readonly fn tag(): Result<Ascii<3>, uint> {'];
const shortTag = ['return ok("abcdefghij");', 'return ok("abc");'];
const added = [burn, burn + `    public fn mint(amount: uint): Result<bool, uint> {
        require(amount > 0, EMPTY);
        return ok(true);
    }

`];

// A project of the owned trait and the token `source`, in a folder of its own.
let projects = 0;
function project(source) {
  const folder = join(temporary, `project-${++projects}`);
  mkdirSync(join(folder, 'src'), {recursive: true});
  writeFileSync(join(folder, 'lucid.json'), `{\n  "lucidc": "${version}",\n  "out_dir": "contracts",\n  "contracts": [\n` +
    '    { "name": "owned", "source": "src/Owned.luc" },\n    { "name": "token", "source": "src/Token.luc" }\n  ]\n}\n');
  writeFileSync(join(folder, 'src/Owned.luc'), owned);
  writeFileSync(join(folder, 'src/Token.luc'), source);
  return folder;
}
// The project built by `lucidc build` with Clarinet: the Clarity of the token and the trait, and
// the simnet of the project.
async function built(folder) {
  const result = run(['build', '--clarinet', clarinet], folder);
  assert.equal(result.status, 0, result.stderr);
  const simnet = await initSimnet(result.stdout.trim(), true);
  const clarity = name => readFileSync(join(folder, 'contracts', `${name}.clar`), 'utf8');
  return {token: clarity('token'), owned: clarity('owned'), simnet};
}
const diff = (cwd, ...args) => run(['abi', 'diff', ...args, '--api', url], cwd);

// A caller through a trait of v1's functions, and one through the trait that v1 implements, given
// the token `token`, checked by `clarinet check`.
const trait = '(define-trait v1 ((deposit ((buff 32)) (response uint uint)) (tag () (response (string-ascii 10) uint)) ' +
  '(burn (uint) (response bool uint))))\n';
const caller = '(use-trait v1 .v1-trait.v1)\n(define-public (call (t <v1>)) (contract-call? t deposit 0x01))\n(define-public (go) (call .token))\n' +
  '(use-trait owned .owned.owned-trait)\n(define-public (ask (t <owned>)) (contract-call? t owner))\n(define-public (go-owned) (ask .token))\n';
function checked(name, {token, owned}) {
  const folder = join(temporary, `caller-${name}`);
  mkdirSync(join(folder, 'contracts'), {recursive: true});
  mkdirSync(join(folder, 'settings'), {recursive: true});
  writeFileSync(join(folder, 'settings', 'Devnet.toml'), readFileSync(join(corpus, 'Devnet.toml'), 'utf8'));
  let toml = '[project]\nname = "caller"\n';
  for (const [contract, text] of [['v1-trait', trait], ['owned', owned], ['token', token], ['caller', caller]]) {
    writeFileSync(join(folder, 'contracts', `${contract}.clar`), text);
    toml += `\n[contracts.${contract}]\npath = "contracts/${contract}.clar"\nepoch = "4.1"\n`;
  }
  writeFileSync(join(folder, 'Clarinet.toml'), toml);
  const result = spawnSync(clarinet, ['check'], {cwd: folder, encoding: 'utf8'});
  return {status: result.status, said: result.stdout + result.stderr};
}

// The corpus: each port by its name, its manifest and its source.
function ports() {
  const all = [];
  for (const dir of readdirSync(corpus).sort()) {
    const manifest = join(corpus, dir, 'lucid.json');
    if (!existsSync(manifest)) continue;
    for (const c of JSON.parse(readFileSync(manifest, 'utf8')).contracts) all.push({name: c.name, manifest, source: join(corpus, dir, c.source)});
  }
  return all;
}

try {
  const first = await built(project(v1));
  const iface = first.simnet.getContractsInterfaces().get(id('token'));
  deploy('token', first.token, iface);
  const lines = result => result.stdout.trimEnd().split('\n');
  const dropTrait = `the trait \`${id('owned.owned-trait')}\`, which the new does not declare: ` +
    'Clarity 7 admits a contract where a trait is expected by the signatures of its functions alone';

  // 1. Compatible: a function added, a parameter widened, a result narrowed.
  const compatibleProject = project(edited(widened, narrowed, shortTag, added));
  const compatible = diff(compatibleProject, id('token'), 'src/Token.luc');
  assert.equal(compatible.status, 3, compatible.stdout + compatible.stderr);
  assert.deepEqual(lines(compatible), [
    `${id('token')} → src/Token.luc: compatible`,
    'compatible: the function `mint`, which the old has not',
    'compatible: the function `deposit`: the parameter 1, `memo: Buff<32>` in the old, `memo: Buff<64>` in the new',
    'compatible: the function `tag`: the result, `Result<Ascii<10>, uint>` in the old, `Result<Ascii<3>, uint>` in the new',
  ]);
  const accepted = checked('compatible', await built(compatibleProject));
  assert.equal(accepted.status, 0, accepted.said);
  // The same source: the same interface.
  const same = diff(project(v1), id('token'), 'src/Token.luc');
  assert.equal(same.status, 0, same.stderr);
  assert.equal(same.stdout, `${id('token')} → src/Token.luc: same\n`);

  // 2. Breaking: a function removed, an access changed, a map's value changed, a token removed;
  //    `implements` dropped, compatible.
  const readonlyTag = ['readonly fn tag()', 'public fn tag()'];
  const breakingSource = edited([burn, ''], readonlyTag, ['Map<principal, uint>', 'Map<principal, bool>'],
    ['    token gold: Fungible;\n', ''], [' implements Owned', ''], ['import { owned_trait as Owned } from .owned;\n\n', '']);
  const breakingProject = project(breakingSource);
  const breaking = diff(breakingProject, id('token'), 'src/Token.luc');
  assert.equal(breaking.status, 2, breaking.stdout + breaking.stderr);
  assert.deepEqual(lines(breaking), [
    `${id('token')} → src/Token.luc: breaking`,
    'breaking: the function `burn`, which the new has not',
    'breaking: the function `tag`: read-only in the old, public in the new',
    'breaking: the map `balances`: `Map<principal, uint>` in the old, `Map<principal, bool>` in the new',
    'breaking: the token `gold`, which the new has not',
    `compatible: ${dropTrait}`,
  ]);
  // Each change that reaches a caller, alone, against Clarinet.
  let refused = 0;
  for (const [name, edits, method, what] of [
    ['removed', [[burn, '']], 'burn', 'the function `burn`, which the new has not'],
    ['narrowed', [['deposit(memo: Buff<32>)', 'deposit(memo: Buff<16>)']], 'deposit',
      'the function `deposit`: the parameter 1, `memo: Buff<32>` in the old, `memo: Buff<16>` in the new'],
    ['widened', [['Result<Ascii<10>, uint>', 'Result<Ascii<20>, uint>'], ['return ok("abcdefghij");', 'return ok("abcdefghijabcdefghij");']], 'tag',
      'the function `tag`: the result, `Result<Ascii<10>, uint>` in the old, `Result<Ascii<20>, uint>` in the new'],
  ]) {
    const folder = project(edited(...edits));
    const result = diff(folder, id('token'), 'src/Token.luc');
    assert.equal(result.status, 2, result.stdout + result.stderr);
    assert.deepEqual(lines(result).slice(1), [`breaking: ${what}`]);
    const check = checked(name, await built(folder));
    assert.notEqual(check.status, 0, `${name}: ${check.said}`);
    assert.ok(check.said.includes(`error: invalid signature for method '${method}' regarding trait's specification <v1>`), check.said);
    refused++;
  }
  // A public function become read-only: a caller through the trait accepts it, a transaction not.
  const readonlyBurn = project(edited(['public fn burn(', 'readonly fn burn('], ['        balances[tx.sender] = amount;\n', '']));
  const access = diff(readonlyBurn, id('token'), 'src/Token.luc');
  assert.equal(access.status, 2);
  assert.deepEqual(lines(access).slice(1), ['breaking: the function `burn`: public in the old, read-only in the new']);
  const readonlyBuilt = await built(readonlyBurn);
  assert.equal(checked('readonly', readonlyBuilt).status, 0);
  const quiet = console.error;
  console.error = () => {};
  try {
    assert.throws(() => readonlyBuilt.simnet.callPublicFn(id('token'), 'burn', [Cl.uint(1)], deployer), /Function 'burn' .* is not public/);
  } finally {
    console.error = quiet;
  }
  assert.deepEqual(first.simnet.callPublicFn(id('token'), 'burn', [Cl.uint(1)], deployer).result, Cl.ok(Cl.bool(true)));
  // `implements` dropped, the functions kept: compatible, and accepted where the trait that it
  // dropped is expected, Clarity 7 checking the signatures.
  const dropped = project(edited([' implements Owned', ''], ['import { owned_trait as Owned } from .owned;\n\n', '']));
  const claim = diff(dropped, id('token'), 'src/Token.luc');
  assert.equal(claim.status, 3, claim.stdout + claim.stderr);
  assert.deepEqual(lines(claim).slice(1), [`compatible: ${dropTrait}`]);
  const droppedBuilt = await built(dropped);
  assert.ok(!droppedBuilt.token.includes('impl-trait'), droppedBuilt.token);
  const droppedCheck = checked('dropped', droppedBuilt);
  assert.equal(droppedCheck.status, 0, droppedCheck.said);

  // 3. v1 as an interface file: the same changes, the traits not compared.
  const file = join(temporary, 'v1.json');
  writeFileSync(file, JSON.stringify(iface));
  const fromFile = run(['abi', 'diff', file, 'src/Token.luc'], compatibleProject);
  assert.equal(fromFile.status, 3, fromFile.stderr);
  assert.deepEqual(lines(fromFile), [`${file} → src/Token.luc: compatible`, ...lines(compatible).slice(1),
    'the traits implemented are not compared: an interface file does not say them']);
  const breakingFile = run(['abi', 'diff', file, 'src/Token.luc'], breakingProject);
  assert.equal(breakingFile.status, 2);
  assert.deepEqual(lines(breakingFile).slice(1, -1), lines(breaking).slice(1, -1));
  // Both sides deployed, the old and the new swapped: what was added is removed.
  const second = await built(compatibleProject);
  deploy('token-v2', second.token, second.simnet.getContractsInterfaces().get(id('token')));
  const back = diff(root, id('token-v2'), id('token'));
  assert.equal(back.status, 2);
  assert.deepEqual(lines(back), [
    `${id('token-v2')} → ${id('token')}: breaking`,
    'breaking: the function `mint`, which the new has not',
    'breaking: the function `deposit`: the parameter 1, `memo: Buff<64>` in the old, `memo: Buff<32>` in the new',
    'breaking: the function `tag`: the result, `Result<Ascii<3>, uint>` in the old, `Result<Ascii<10>, uint>` in the new',
  ]);

  // 4. The corpus: each port against the interface of its original.
  if (!existsSync(join(corpus, 'node_modules'))) symlinkSync(join('..', 'tests', 'node_modules'), join(corpus, 'node_modules'));
  const interfaces = join(temporary, 'corpus-interfaces');
  const written = spawnSync('node', [join(corpus, 'equivalence.mjs')], {cwd: corpus, encoding: 'utf8', env: {...process.env, LUCIDC: compiler, INTERFACES: interfaces}});
  assert.equal(written.status, 0, written.stdout.slice(-2000) + written.stderr);
  const verdicts = {same: [], compatible: []};
  let renamed = 0;
  for (const port of ports()) {
    const result = run(['abi', 'diff', join(interfaces, `${port.name}.json`), port.source, '--manifest', port.manifest, '--message-format', 'json'], root);
    const report = output(JSON.parse(result.stdout), port.name);
    assert.ok(['same', 'compatible'].includes(report.verdict), `${port.name}: ${result.stdout}`);
    assert.equal(result.status, report.verdict === 'same' ? 0 : 3);
    for (const change of report.changes) assert.deepEqual([change.item, change.change, change.class], ['constant', 'renamed', 'compatible'], `${port.name}: ${change.text}`);
    verdicts[report.verdict].push(port.name);
    renamed += report.changes.length;
  }
  assert.equal(verdicts.same.length + verdicts.compatible.length, 14);
  assert.deepEqual(verdicts.compatible.sort(), ['dao-executor', 'dao-multisig', 'dao-treasury', 'executor-dao', 'megapont-ape-club-nft', 'stx-defi', 'zonefile-resolver']);
  assert.equal(renamed, 37);

  // 5. Errors.
  for (const [args, message] of [
    [[id('nowhere'), 'src/Token.luc'], `\`${id('nowhere')}\` is not deployed: ${url} does not have it`],
    [['contracts/token.clar', 'src/Token.luc'], 'contracts/token.clar: a Clarity source does not give the result types of its functions: give its interface, FILE.json'],
    [[id('token')], '`lucidc abi diff` takes two sides, OLD and NEW: each a deployed contract, ADDRESS.name, an interface, FILE.json, or a Lucid source, FILE.luc'],
    [[id('token'), 'token'], '`token` is neither the id of a deployed contract, ADDRESS.name, nor an interface, FILE.json, nor a Lucid source, FILE.luc'],
    [[id('token'), 'src/Missing.luc'], /^src\/Missing\.luc: No such file or directory/],
    [['lucid.json', 'src/Token.luc'], 'lucid.json: not an interface in Clarinet\'s format, which lists the `functions` of the contract'],
  ]) {
    const result = diff(compatibleProject, ...args);
    assert.equal(result.status, 1, args.join(' '));
    assert.equal(result.stdout, '');
    if (typeof message === 'string') assert.equal(result.stderr, `lucidc: error: ${message}\n`);
    else assert.match(result.stderr.replace(/^lucidc: error: /, ''), message);
  }
  const broken = project(v1.replace('return ok(total);', 'return ok(totl);'));
  const notCompiled = diff(broken, id('token'), 'src/Token.luc');
  assert.equal(notCompiled.status, 1);
  assert.match(notCompiled.stderr, /^src\/Token\.luc:\d+:\d+: error: .*totl/);
  const other = run(['abi', 'show', id('token')], root);
  assert.equal(other.status, 1);
  assert.equal(other.stderr, 'lucidc: error: unknown command `abi show`: `lucidc abi diff OLD NEW`\n');

  // 6. JSON.
  const json = diff(compatibleProject, id('token'), 'src/Token.luc', '--message-format', 'json');
  assert.equal(json.status, 3);
  const report = output(JSON.parse(json.stdout), 'json');
  assert.deepEqual(Object.keys(report), ['schema', 'type', 'compiler', 'old', 'new', 'verdict', 'changes', 'traits']);
  assert.deepEqual([report.schema, report.type, report.compiler, report.verdict, report.traits], [1, 'abi-diff', version, 'compatible', {compared: true}]);
  assert.deepEqual(report.old, {input: id('token'), kind: 'deployed', contract: id('token')});
  assert.deepEqual(report.new, {input: 'src/Token.luc', kind: 'lucid', contract: 'token'});
  assert.deepEqual(report.changes.map(c => [c.item, c.name, c.change, c.class]),
    [['function', 'mint', 'added', 'compatible'], ['function', 'deposit', 'parameter', 'compatible'], ['function', 'tag', 'result', 'compatible']]);
  assert.deepEqual([report.changes[0].old, report.changes[0].new.name], [null, 'mint']);
  const absent = diff(compatibleProject, id('nowhere'), 'src/Token.luc', '--message-format', 'json');
  assert.equal(absent.status, 1);
  assert.equal(absent.stdout, '');
  const diagnostic = output(JSON.parse(absent.stderr), 'absent');
  assert.deepEqual([diagnostic.type, diagnostic.severity, diagnostic.origin], ['diagnostic', 'error', 'cli']);

  // The help, which the top-level help lists.
  const help = run(['abi', '--help']);
  assert.equal(help.status, 0);
  assert.match(help.stdout, /^Usage: lucidc abi diff OLD NEW /);
  assert.match(run(['--help']).stdout, /\n {7}lucidc abi diff OLD NEW /);
  console.log(`abidiff: compatible (a function added, a parameter widened, a result narrowed), accepted by clarinet check through v1's trait · ` +
    `breaking (4 breaking changes, the trait dropped compatible); a function removed, a parameter narrowed, a result widened, each refused by clarinet check (${refused}); ` +
    'an access changed, accepted through the trait and refused as a transaction; implements dropped, compatible and accepted through that trait · an interface file, traits not compared · ' +
    `the 14 corpus ports: ${verdicts.same.length} same, ${verdicts.compatible.length} compatible by ${renamed} constants renamed · 8 errors · JSON`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
