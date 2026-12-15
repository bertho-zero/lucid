// Properties and invariants written in Lucid (v0.20, steps 20b and 20c): test files, the simnet
// copy they compile into, and `lucidc test`, which runs them with Rendezvous.
//   1. properties/Vault.luc with properties/Vault.test.luc, built with --deny-warnings: the
//      published Clarity is that of the contract without its test file, byte for byte; the copy
//      in build/ is that Clarity followed by the forms of properties/vault.simnet.clar, each under
//      `;; #[env(simnet)]`, which Clarinet checks with and without them.
//   2. What a test file refuses, each at its position: an exit in a property, a word of a test
//      file elsewhere, `called` of a function that is not public, a name that Rendezvous reads,
//      an invariant that writes, a test file of another contract.
//   3. `lucidc test`, with the Rendezvous of tests/package.json: the port of stx-defi and
//      properties/StxDefi.test.luc, whose property finds the overwrite of `borrow` with the seed
//      1, and whose invariant finds the pool below half of the deposits with the seed 2, each
//      at its line, as JSON too and as the problem matcher of the CI reads them; --regr replays
//      them; the properties of Clarity Coin pass; a property never checked fails; `?` that fails
//      says what it gave; a project that Rendezvous cannot deploy, a project without test file,
//      Rendezvous missing or of another version are refused.
//
// Usage: node tests/properties.mjs   (npm run test:properties --prefix tests)
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {chmodSync, copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';
import {outputs} from './jsonschema.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const rv = join(here, 'node_modules/.bin/rv');
const temporary = temporaryFolder('lucid-properties-');
const run = (args, cwd) => spawnSync(compiler, args, {cwd, encoding: 'utf8', maxBuffer: 1 << 28});
const fixtures = join(here, 'properties');

// A project in its own folder: its contracts, each with its test files.
let projects = 0;
function project(contracts, extra = {}) {
  const folder = join(temporary, `p${projects++}`);
  mkdirSync(join(folder, 'src'), {recursive: true});
  const entries = contracts.map(({name, source, text, tests = []}) => {
    writeFileSync(join(folder, 'src', source), text);
    for (const t of tests) writeFileSync(join(folder, 'src', t.file), t.text);
    return {name, source: `src/${source}`, ...(tests.length ? {tests: tests.map(t => `src/${t.file}`)} : {})};
  });
  writeFileSync(join(folder, 'lucid.json'), JSON.stringify({contracts: entries, ...extra}, null, 2) + '\n');
  return folder;
}
const vault = readFileSync(join(fixtures, 'Vault.luc'), 'utf8');
const vaultTests = readFileSync(join(fixtures, 'Vault.test.luc'), 'utf8');

// 1. The published Clarity, and the simnet copy.
const tested = project([{name: 'vault', source: 'Vault.luc', text: vault, tests: [{file: 'Vault.test.luc', text: vaultTests}]}], {out_dir: 'contracts'});
const alone = project([{name: 'vault', source: 'Vault.luc', text: vault}], {out_dir: 'contracts'});
const build = folder => {
  const built = run(['build', '--deny-warnings', '--clarinet', clarinet], folder);
  assert.equal(built.status, 0, built.stderr);
  assert.equal(built.stderr, '');
  return readFileSync(join(dirname(built.stdout.trim()), 'contracts/vault.clar'), 'utf8');
};
const simnet = build(tested);
const published = readFileSync(join(tested, 'contracts/vault.clar'), 'utf8');
assert.equal(build(alone), published);
assert.equal(readFileSync(join(alone, 'contracts/vault.clar'), 'utf8'), published);
assert.ok(simnet.startsWith(published));
const forms = simnet.slice(published.length);
assert.equal(forms, readFileSync(join(fixtures, 'vault.simnet.clar'), 'utf8'));
const marked = forms.split('\n\n').filter(Boolean);
assert.ok(marked.every(f => f.startsWith(';; #[env(simnet)]\n(define-')), 'each form marked');
assert.equal(marked.length, 9);
assert.equal(run(['build', '--check', '--clarinet', clarinet], tested).status, 0);

// 2. Refusals, each at its place: `lucidc check` stops before Clarinet, which does not exist.
const refusals = [
  ['property p(a: uint) {\n        require(a > 0, ERR_ZERO);\n    }', 'Vault.test.luc', 3, 9, 'a property has no result: `assert(c);` fails the case'],
  ['property p(a: uint) {\n        let x = some(a) ?? return ERR_ZERO;\n    }', 'Vault.test.luc', 3, 28, 'a property has no result'],
  ['private fn h(): bool {\n        assert(total > 0);\n        return true;\n    }', 'Vault.test.luc', 3, 9, 'unknown function `assert`: `assert` is a statement of a property, `assert(c);`, in a test file'],
  ['property p() {\n        assert(called(deposit) == 0);\n    }', 'Vault.test.luc', 3, 16, 'unknown function `called`: `called` is read in an invariant'],
  ['invariant i {\n        called(deposit_of) == 0\n    }', 'Vault.test.luc', 3, 9, '`called(f)` counts the successful calls of a public function of the contract'],
  ['invariant i {\n        total\n    }', 'Vault.test.luc', 3, 9, 'invariant `i` is a bool, but its value is of type uint'],
  ['invariant i {\n        total = 1;\n        true\n    }', 'Vault.test.luc', 3, 9, '`total = …` writes a state variable, but an invariant reads the state and writes nothing'],
  ['property p() {\n        assert(total);\n    }', 'Vault.test.luc', 3, 16, 'the condition of `assert` expects a bool, found uint'],
  ['private fn test_helper(): bool {\n        return true;\n    }', 'Vault.test.luc', 2, 16, 'the Clarity name `test-helper` is one that Rendezvous reads in a contract with tests: it would run it as a property'],
  ['property total() {\n        assume(true);\n    }\n\n    property total() {\n        assume(true);\n    }', 'Vault.test.luc', 6, 14, 'the property of line 2 is already published as `test-total`'],
];
for (const [body, file, line, column, message] of refusals) {
  const folder = project([{name: 'vault', source: 'Vault.luc', text: vault, tests: [{file: 'Vault.test.luc', text: `test Vault {\n    ${body}\n}\n`}]}]);
  const checked = run(['check', '--clarinet', '/nonexistent/clarinet', '--message-format', 'json'], folder);
  assert.equal(checked.status, 1, body);
  const first = outputs(checked.stderr, body)[0];
  assert.equal(first.file, join(folder, 'src', file), body);
  assert.deepEqual([first.range.start.line, first.range.start.column], [line, column], `${body}: ${first.message}`);
  assert.ok(first.message.startsWith(message), `${body}: ${first.message}`);
}
// A name that Rendezvous reads, in the contract with tests; the same contract without them.
const reserved = vault.replace('map deposits:', 'map context: Map<uint, uint>;\n    map deposits:');
const named = run(['check', '--clarinet', '/nonexistent/clarinet'], project([{name: 'vault', source: 'Vault.luc', text: reserved, tests: [{file: 'Vault.test.luc', text: vaultTests}]}]));
assert.match(named.stderr, /src\/Vault\.luc:9:9: error: the Clarity name `context` is one that Rendezvous reads in a contract with tests: it keeps there the calls that it counts for the invariants; rename it\n/);
const untested = run(['check', '--clarinet', clarinet, '--deny-warnings'], project([{name: 'vault', source: 'Vault.luc', text: reserved.replace('map context: Map<uint, uint>;', 'map context: Map<uint, uint>;\n    public fn put(): Result<bool, uint> {\n        context[1] = 1;\n        return ok((context[1] ?? 0) == 1);\n    }')}]));
assert.equal(untested.status, 0, untested.stderr);
const other = run(['check'], project([{name: 'vault', source: 'Vault.luc', text: vault, tests: [{file: 'Vault.test.luc', text: 'test Other {\n}\n'}]}]));
assert.match(other.stderr, /src\/Vault\.test\.luc:1:6: error: this test file tests `Other`, but lucid\.json lists it in the `tests` of the contract `Vault`: write `test Vault \{`/);

// 3. `lucidc test`.
const test = (folder, args = [], env = {}) => spawnSync(compiler, ['test', '--clarinet', clarinet, ...args], {cwd: folder, encoding: 'utf8', maxBuffer: 1 << 28, env: {...process.env, RV: rv, ...env}});
const errors = said => said.split('\n').filter(l => /: error: /.test(l) || l.startsWith('lucidc: error: '));
const stx = project([{name: 'stx-defi', source: 'StxDefi.luc', text: readFileSync(join(root, 'corpus/stx-defi/StxDefi.luc'), 'utf8'), tests: [{file: 'StxDefi.test.luc', text: readFileSync(join(fixtures, 'StxDefi.test.luc'), 'utf8')}]}]);
const file = join(stx, 'src/StxDefi.test.luc');
const loan = `${file}:16:9: error: the property \`borrow_adds_to_the_loan\` fails with amount = u1, called by`;
const first = test(stx, ['--seed', '1', '--runs', '200']);
assert.equal(first.status, 1);
assert.deepEqual(errors(first.stderr), [`${loan} deployer: assert(loan_of(tx.sender).amount == before + amount); \`lucidc test --seed 1\` replays it`]);
assert.match(first.stdout, /OK, invariants passed after 200 runs\./);
// The lines that the problem matcher of the CI reads: the file, the place, the severity.
const matcher = JSON.parse(readFileSync(join(root, '.github/lucidc-problem-matcher.json'), 'utf8')).problemMatcher[0].pattern[0];
const matched = errors(first.stderr)[0].match(new RegExp(matcher.regexp));
assert.deepEqual([matched[matcher.file], matched[matcher.line], matched[matcher.column], matched[matcher.severity]], [file, '16', '9', 'error']);
const second = test(stx, ['--seed', '2', '--runs', '1000', '--message-format', 'json']);
assert.equal(second.status, 1);
const found = outputs(second.stderr, 'second');
assert.deepEqual(found.map(d => [d.code, d.origin, d.range.start.line, d.range.start.column, d.range.end.column]), [['property', 'test', 16, 9, 61], ['invariant', 'test', 20, 15, 41]]);
assert.equal(found[1].message, 'the invariant `half_of_the_deposits_stays` is false after borrow(u0) by wallet_8; `lucidc test --seed 2` replays it');
// The failures that Rendezvous kept in the folder of the project, replayed.
assert.ok(readdirSync(join(stx, '.rendezvous-regressions')).length === 1);
const replayed = test(stx, ['--regr']);
assert.equal(replayed.status, 1);
assert.ok(errors(replayed.stderr).length >= 3, replayed.stderr);

// The properties and the invariant of Clarity Coin, the example and the template, and those of the
// vault of the examples and of the arithmetic that it copies from examples/lib/Math.luc: they hold.
const coin = test(root, ['--seed', '1', '--runs', '300']);
assert.equal(coin.status, 0, coin.stderr);
for (const contract of ['clarity-coin', 'vault']) {
  const run = coin.stdout.split(/^Target contract: /m).find(part => part.startsWith(contract + '\n'));
  assert.match(run ?? '', /OK, (properties|invariants) passed after 300 runs\./, contract);
}
assert.equal(coin.stdout.match(/OK, properties passed after 300 runs\./g)?.length, 2, coin.stdout);
assert.equal(coin.stdout.match(/OK, invariants passed after 300 runs\./g)?.length, 2, coin.stdout);
assert.ok(!readdirSync(root).includes('.rendezvous-regressions'));

// A property never checked; `?` that fails on `none`. A run stops at its first failure.
const tests = (...text) => project([{name: 'vault', source: 'Vault.luc', text: vault, tests: [{file: 'Vault.test.luc', text: `test Vault {\n${text.join('\n')}}\n`}]}]);
const never = test(tests('    property never(a: uint) {\n        assume(a > a);\n    }\n'), ['--seed', '3']);
assert.equal(never.status, 1);
assert.deepEqual(errors(never.stderr).map(l => l.slice(l.indexOf('src/'))), ['src/Vault.test.luc:2:14: error: the property `never` is never checked in 100 cases: each of its cases is discarded, or none is drawn; more cases with --runs, or an `assume` that discards fewer']);
const none = test(tests('    property reads_none() {\n        let _ = some(1)?;\n        let _ = deposits[contract.self]?;\n    }\n'), ['--seed', '3']);
assert.equal(none.status, 1);
const said = errors(none.stderr);
assert.equal(said.length, 1, none.stderr);
assert.match(said[0], /src\/Vault\.test\.luc:4:17: error: the property `reads_none` fails, called by \w+: deposits\[contract\.self\]\? gave none; `lucidc test --seed 3` replays it$/);

// The failure that docs/properties.md shows, from its files, in a folder of `/home/me/vault`.
const page = readFileSync(join(root, 'docs/properties.md'), 'utf8');
const pageFiles = [...page.matchAll(/^```lucid file=(src\/Vault(?:\.test)?\.luc)\n([\s\S]*?)^```$/gm)];
assert.equal(pageFiles.length, 2);
const vaultPage = project([{name: 'vault', source: 'Vault.luc', text: pageFiles[0][2], tests: [{file: 'Vault.test.luc', text: pageFiles[1][2]}]}]);
const shown = page.match(/^```text\n(\/home\/me\/vault\/[\s\S]*?)^```$/m)[1];
const ran = test(vaultPage, ['--seed', '1']);
assert.equal(ran.status, 1);
assert.equal(ran.stderr.slice(ran.stderr.indexOf(vaultPage)).replaceAll(vaultPage, '/home/me/vault'), shown);

// A project whose dependency the SDK's own plan cannot deploy: the deployer of the vault pays at
// deployment, funded in the chain of the check only.
const payer = 'SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ';
const paid = project([{name: 'reader', source: 'Reader.luc',
  text: `import vault from '${payer}.vault;\n\ncontract Reader {\n    state reads: uint = 0;\n\n    public fn read(): Result<uint, uint> {\n        reads += 1;\n        return ok(vault.reserve());\n    }\n}\n`,
  tests: [{file: 'Reader.test.luc', text: 'test Reader {\n    property reading_counts() {\n        let before = reads;\n        let _ = read()!;\n        assert(reads == before + 1);\n    }\n}\n'}]}],
  {dependencies: [{name: `${payer}.vault`, source: `deps/${payer}.vault.clar`, publish_height: 7}]});
mkdirSync(join(paid, 'deps'));
writeFileSync(join(paid, `deps/${payer}.vault.clar`), ';; Seeds itself with 1 STX of its deployer at deployment.\n(define-read-only (reserve) (stx-get-balance (as-contract tx-sender)))\n(try! (stx-transfer? u1000000 tx-sender (as-contract tx-sender)))\n');
writeFileSync(join(paid, `deps/${payer}.vault.json`), '{"epoch":"Epoch33","clarity_version":"Clarity3"}');
const undeployed = test(paid);
assert.equal(undeployed.status, 1);
assert.deepEqual(errors(undeployed.stderr), [`lucidc: error: Rendezvous cannot deploy the project to run the tests of \`reader\`: use of unresolved contract '${payer}.vault'. It deploys it with the Clarinet SDK's own plan, where the deployers of the dependencies hold no STX and Clarinet orders the dependencies, unlike the chain that \`lucidc build\` checks`]);

// No test file; Rendezvous missing, or of another version.
const nothing = test(alone);
assert.equal(nothing.status, 1);
assert.match(nothing.stderr, /lucid\.json: no contract of the project has a test file; `"tests": \["src\/Name\.test\.luc"\]` in its entry attaches one\n$/);
const missing = test(tested, ['--rv', '/nonexistent/rv']);
assert.equal(missing.stderr, 'lucidc: error: Rendezvous 1.2.0 required (/nonexistent/rv: No such file or directory (os error 2)): install it beside lucid.json, `npm install --save-dev --save-exact @stacks/rendezvous@1.2.0`, or give its `rv` with --rv PATH\n');
const older = join(temporary, 'rv');
writeFileSync(older, '#!/bin/sh\necho "\n  rv v1.1.0\n"\n');
chmodSync(older, 0o755);
const refused = test(tested, [], {RV: older});
assert.match(refused.stderr, /^lucidc: error: this edition of the compiler runs Rendezvous 1\.2\.0, and `.*\/rv --help` gives version 1\.1\.0: /);
// Found beside the manifest without RV.
mkdirSync(join(tested, 'node_modules/.bin'), {recursive: true});
copyFileSync(older, join(tested, 'node_modules/.bin/rv'));
chmodSync(join(tested, 'node_modules/.bin/rv'), 0o755);
const env = {...process.env};
delete env.RV;
const beside = spawnSync(compiler, ['test'], {cwd: tested, encoding: 'utf8', env});
assert.match(beside.stderr, /node_modules\/\.bin\/rv --help` gives version 1\.1\.0/);

console.log('properties: a test file compiled into the simnet copy only, the published Clarity the same byte for byte, its 9 forms as written by hand, checked by Clarinet · ' +
  `${refusals.length + 2} refusals at their place · lucidc test: the overwrite of stx-defi found at its line (seed 1), and the pool below half of the deposits (seed 2), as JSON and for the problem matcher, replayed by --regr; ` +
  'the failure of docs/properties.md; Clarity Coin holds; a property never checked and `?` on none fail; a project that the SDK cannot deploy, none tested, Rendezvous missing or 1.1.0 refused');
