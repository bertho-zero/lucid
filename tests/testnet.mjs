// Deploying on testnet (v0.15, step 15b-1): what docs/testnet.md says of the plan that Clarinet
// 4.2.0 writes, checked on the page's own blocks. Its program is built by `lucidc build` into the
// `contracts/` of a Clarinet project, whose `Clarinet.toml` takes the TOML of the page; the
// requirements are in its cache (the SIP-010 trait that the compiler ships, the stand-in of
// `sbtc-withdrawal` of tests/docs/deps), so that Clarinet needs no network: its proxy is a closed
// port, and the remap that it would compare on testnet gives a warning. Then
// `clarinet deployments generate --testnet --manual-cost` writes the plan: its `contract-remaps`
// are the YAML of the page, the boot address among none of them; the SIP-010 trait is published
// as a copy under the deployer, in Clarity 1, the excerpt of the page; `sbtc-withdrawal`, remapped,
// is not published; the contract is, in Clarity 7.
//
// What Clarinet publishes from that plan (the replacements in the code, the refusal of Clarity 1
// at epoch 4.1) needs a node: it was measured once against a stand-in node, not here.
//
// Usage: node tests/testnet.mjs   (npm run test:testnet --prefix tests)
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-testnet-'));

// The fenced blocks of the page, by their info string, in order.
const page = readFileSync(join(root, 'docs/testnet.md'), 'utf8');
const blocks = info => [...page.matchAll(new RegExp('^```' + info + '( [^\\n]*)?\\n([\\s\\S]*?)^```$', 'gm'))].map(m => m[2]);
const [program] = blocks('lucid');
const [toml] = blocks('toml');
const [remaps, requirement] = blocks('yaml');

const run = (command, args, options = {}) => {
  const result = spawnSync(command, args, {encoding: 'utf8', ...options});
  assert.equal(result.status, 0, `${command} ${args.join(' ')}\n${result.stdout}${result.stderr}`);
  return result;
};

try {
  const project = join(temporary, 'pool');
  const deps = join(here, 'docs', 'deps');
  const withdrawal = 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal';
  const trait = 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard';
  // The settings of a scaffold, whose deployer signs the testnet plan too.
  run(clarinet, ['new', 'pool'], {cwd: temporary});
  const mnemonic = readFileSync(join(project, 'settings', 'Devnet.toml'), 'utf8')
    .match(/\[accounts\.deployer\]\nmnemonic = (".*")/)[1];
  writeFileSync(join(project, 'settings', 'Testnet.toml'), `[network]\nname = "testnet"\n\n[accounts.deployer]\nmnemonic = ${mnemonic}\n`);
  writeFileSync(join(project, 'Pool.luc'), program);
  writeFileSync(join(project, 'lucid.json'), JSON.stringify({
    out_dir: 'contracts',
    contracts: [{name: 'pool', source: 'Pool.luc'}],
    dependencies: [{name: withdrawal, source: join(deps, `${withdrawal}.clar`)}],
  }));
  run(compiler, ['build', '--manifest', join(project, 'lucid.json'), '--clarinet', clarinet]);
  writeFileSync(join(project, 'Clarinet.toml'),
    '[project]\nname = "pool"\ncache_dir = "./.cache"\n\n' +
    '[contracts.pool]\npath = "contracts/pool.clar"\nclarity_version = 7\nepoch = "4.1"\n\n' + toml);
  const cache = join(project, '.cache', 'requirements');
  mkdirSync(cache, {recursive: true});
  for (const extension of ['clar', 'json']) {
    copyFileSync(join(root, 'src', 'traits', `${trait}.${extension}`), join(cache, `${trait}.${extension}`));
    copyFileSync(join(deps, `${withdrawal}.${extension}`), join(cache, `${withdrawal}.${extension}`));
  }
  const closed = 'http://127.0.0.1:9';
  const offline = {...process.env, HTTPS_PROXY: closed, HTTP_PROXY: closed, ALL_PROXY: closed, https_proxy: closed, http_proxy: closed, all_proxy: closed};
  delete offline.NO_PROXY;
  delete offline.no_proxy;
  const generated = run(clarinet, ['deployments', 'generate', '--testnet', '--manual-cost'], {cwd: project, env: offline});
  assert.match(generated.stdout + generated.stderr, new RegExp(`unable to verify remap of ${withdrawal}`));
  const plan = readFileSync(join(project, 'deployments', 'default.testnet-plan.yaml'), 'utf8');

  // The remaps, as the page shows them; none for the boot address.
  const listed = plan.slice(plan.indexOf('contract-remaps:\n'), plan.indexOf('plan:\n'));
  assert.equal(listed, remaps);
  assert.doesNotMatch(listed, /SP000000000000000000002Q6VF78/);
  // The transactions: the trait published under the deployer, in Clarity 1; the contract.
  const transactions = plan.split(/\n(?=    - transaction-type: )/).slice(1);
  const of = id => transactions.filter(t => t.includes(id));
  const [copy] = of(`contract-id: ${trait}`);
  assert.ok(copy.startsWith(requirement), copy);
  assert.match(copy, /\n      clarity-version: 1\n/);
  const [publish] = of('contract-name: pool');
  const deployer = publish.match(/expected-sender: (\S+)/)[1];
  assert.match(copy, new RegExp(`remap-sender: ${deployer}\n`));
  assert.match(publish, /\n      clarity-version: 7\n/);
  assert.deepEqual(of(withdrawal), []);
  assert.equal(transactions.length, 2);
  console.log(`testnet: the plan of docs/testnet.md · ${listed.trim().split('\n').length - 1} remaps as shown, none for the boot address · the SIP-010 trait copied under ${deployer} in Clarity 1 · sbtc-withdrawal remapped, not copied · Clarinet offline`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
