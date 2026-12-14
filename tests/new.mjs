// `lucidc new` (v0.15, step 15d-1): each template written into a temporary folder, built with
// `--deny-warnings`, its Clarity that of examples/clarity/ byte for byte, so that the templates,
// which are the examples embedded in the compiler, cannot drift from them; its sources laid out
// as `lucidc fmt` lays them out. Clarity Coin comes with its test file (v0.20), which its entry
// of lucid.json lists, and each project with its AGENTS.md, its lucid.json valid against
// schemas/lucid.schema.json. The default template, a folder that is
// not empty and an unknown template.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs';
import {dirname, join, relative, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';
import {manifest as valid} from './jsonschema.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-new-');
const run = (args, cwd) => spawnSync(compiler, args, {cwd, encoding: 'utf8'});
const files = folder => readdirSync(folder, {recursive: true, withFileTypes: true})
  .filter(f => f.isFile()).map(f => relative(folder, join(f.parentPath, f.name))).sort();
const version = run(['--version'], temporary).stdout.trim().split(' ').pop();

const templates = {
  token: {'clarity-coin': 'ClarityCoin.luc'},
  nft: {collectible: 'Collectible.luc'},
  marketplace: {'clarity-coin': 'ClarityCoin.luc', collectible: 'Collectible.luc', marketplace: 'Marketplace.luc'},
  dao: {dao: 'Dao.luc', council: 'Council.luc', bootstrap: 'Bootstrap.luc'},
};
try {
  for (const [template, contracts] of Object.entries(templates)) {
    const created = run(['new', template, '--template', template], temporary);
    assert.equal(created.status, 0, created.stderr);
    const folder = join(temporary, template);
    const sources = Object.values(contracts).map(source => 'src/' + source);
    if (['nft', 'marketplace'].includes(template)) sources.push('src/types/Sale.luc');
    if (contracts['clarity-coin']) sources.push('src/ClarityCoin.test.luc');
    assert.deepEqual(files(folder), ['.gitignore', 'AGENTS.md', 'README.md', 'lucid.json', ...sources].sort());
    // AGENTS.md, the same in each project, the instructions of `lucidc mcp` in it (src/new.rs).
    const agents = readFileSync(join(folder, 'AGENTS.md'), 'utf8');
    assert.ok(agents.includes(run(['mcp', '--instructions'], temporary).stdout), template);
    if (template !== 'token') assert.equal(agents, readFileSync(join(temporary, 'token', 'AGENTS.md'), 'utf8'), template);
    const manifest = valid(JSON.parse(readFileSync(join(folder, 'lucid.json'), 'utf8')), template);
    assert.deepEqual(manifest, {
      lucidc: version, out_dir: 'contracts', deny_warnings: true,
      contracts: Object.entries(contracts).map(([name, source]) => ({name, source: 'src/' + source,
        ...(name === 'clarity-coin' ? {tests: ['src/ClarityCoin.test.luc']} : {})})),
    });
    assert.equal(readFileSync(join(folder, '.gitignore'), 'utf8'), 'build/\n');
    for (const source of sources) {
      assert.equal(readFileSync(join(folder, source), 'utf8'), readFileSync(join(root, 'examples', source.slice(4)), 'utf8'), source);
    }
    const built = run(['build', '--deny-warnings', '--clarinet', clarinet], folder);
    assert.equal(built.status, 0, built.stderr);
    assert.equal(built.stderr, '');
    assert.deepEqual(readdirSync(join(folder, 'contracts')).sort(), Object.keys(contracts).map(name => name + '.clar').sort());
    for (const name of Object.keys(contracts)) {
      assert.equal(readFileSync(join(folder, 'contracts', name + '.clar'), 'utf8'),
        readFileSync(join(root, 'examples', 'clarity', name + '.clar'), 'utf8'), `${template} · ${name}`);
    }
    assert.equal(run(['fmt', '--check', 'src'], folder).status, 0, template);
  }
  // The default template; a folder that is not empty, an unknown template.
  assert.equal(run(['new', 'plain'], temporary).status, 0);
  assert.deepEqual(files(join(temporary, 'plain', 'src')), ['ClarityCoin.luc', 'ClarityCoin.test.luc']);
  mkdirSync(join(temporary, 'empty'));
  assert.equal(run(['new', 'empty', '--template', 'dao'], temporary).status, 0);
  mkdirSync(join(temporary, 'full'));
  writeFileSync(join(temporary, 'full', 'notes.txt'), 'mine\n');
  const full = run(['new', 'full'], temporary);
  assert.equal(full.stderr, 'lucidc: error: full: the folder is not empty; `lucidc new` writes into a new or empty folder\n');
  assert.deepEqual(files(join(temporary, 'full')), ['notes.txt']);
  assert.equal(run(['new', 'other', '--template', 'wallet'], temporary).stderr,
    'lucidc: error: unknown template `wallet`: token, nft, marketplace, dao\n');
  console.log(`new: ${Object.keys(templates).length} templates built with --deny-warnings, their Clarity that of examples/clarity, their sources formatted, Clarity Coin with its test file, each with its AGENTS.md · the default, token · a folder not empty and an unknown template refused`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
