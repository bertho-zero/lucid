// Testing a project (v0.20, step 20a): the TypeScript of docs/guide-testing.md, run as the page
// runs it. Each fenced block with `file=PATH` is written at PATH in a project of `lucidc new`, a
// later block of the same PATH continuing the file; the contract that the page adds is added to
// the manifest under the name that the page gives it. Then the page's own `npm test`: `lucidc
// build`, then Vitest on the manifest that the build prints, with the packages of tests/, which
// must be the versions that the page pins. Every test of the page passes; a build that fails runs
// none.
//
// Usage: node tests/vitest.mjs   (npm run test:vitest --prefix tests)
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-vitest-');

// The files of the page, in order, and what it says of the contract it adds.
const page = readFileSync(join(root, 'docs/guide-testing.md'), 'utf8');
const files = [...page.matchAll(/^```\w+ file=(\S+)\n([\s\S]*?)^```$/gm)].map(m => ({path: m[1], text: m[2]}));
const [, added, name] = page.match(/`(src\/\w+\.luc)`, named `([\w-]+)` in `lucid\.json`/);
const tests = files.filter(f => f.path.endsWith('.test.ts')).flatMap(f => f.text.match(/^it\(/gm) ?? []).length;

try {
  // The versions that the page pins are those that tests/ installs.
  const pinned = JSON.parse(readFileSync(join(here, 'package.json'), 'utf8')).dependencies;
  const manifest = JSON.parse(files.find(f => f.path === 'package.json').text);
  for (const [dependency, version] of Object.entries(manifest.devDependencies)) {
    assert.equal(pinned[dependency], version, `${dependency}: the page pins ${version}, tests/package.json ${pinned[dependency]}`);
  }

  const created = spawnSync(compiler, ['new', 'guide'], {cwd: temporary, encoding: 'utf8'});
  assert.equal(created.status, 0, created.stderr);
  const project = join(temporary, 'guide');
  for (const {path, text} of files) {
    const target = join(project, path);
    mkdirSync(dirname(target), {recursive: true});
    if (existsSync(target)) appendFileSync(target, '\n' + text);
    else writeFileSync(target, text);
  }
  const lucid = JSON.parse(readFileSync(join(project, 'lucid.json'), 'utf8'));
  lucid.contracts.push({name, source: added});
  writeFileSync(join(project, 'lucid.json'), JSON.stringify(lucid, null, 2) + '\n');
  symlinkSync(join(here, 'node_modules'), join(project, 'node_modules'), 'dir');

  // `npm test` as the reader runs it: `lucidc` and Clarinet on the PATH, no setting of the npm
  // that runs this suite (its prefix would send the command back to tests/).
  const tools = join(temporary, 'bin');
  mkdirSync(tools);
  symlinkSync(compiler, join(tools, 'lucidc'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^npm_/i.test(key)));
  Object.assign(env, {PATH: `${tools}:${process.env.PATH}`, CLARINET: clarinet, NO_COLOR: '1'});
  const npmTest = () => spawnSync('npm', ['test'], {cwd: project, env, encoding: 'utf8'});

  const passed = npmTest();
  assert.equal(passed.status, 0, passed.stdout + passed.stderr);
  assert.match(passed.stdout, new RegExp(`Tests\\s+${tests} passed \\(${tests}\\)`), passed.stdout);

  // A build that fails runs no test.
  const source = readFileSync(join(project, added), 'utf8');
  writeFileSync(join(project, added), source.replace(/\{\s*$/m, '{\n    broken'));
  const refused = npmTest();
  assert.notEqual(refused.status, 0);
  assert.match(refused.stderr, new RegExp(`${added.replace('.', '\\.')}:\\d+:\\d+: error`), refused.stderr);
  assert.doesNotMatch(refused.stdout, /Test Files/, refused.stdout);

  console.log(`vitest: the ${files.length} blocks of docs/guide-testing.md written as its ${new Set(files.map(f => f.path)).size} files in a project of lucidc new, the versions it pins those of tests/; its npm test: the build, then its ${tests} tests passing on the manifest printed · a build that fails runs none`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
