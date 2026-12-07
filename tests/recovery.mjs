// Recovery after a syntax error (v0.14, step 14b-1): after an error in a declaration of a
// contract or of a library, the parser resumes at the next declaration, so that one error does
// not hide the rest of the file; and each source of a build is read even when another fails. The
// first error of a file is the one that the parser reports without recovery: the Rust tests check
// it on every source of the repository and on seeded mutations of them (src/parser.rs).
//
//   1. tests/recovery/invalid/*.luc: several errors in a file. The lines `// expected
//      LINE:COLUMN: error: message` give every diagnostic, in their order, and nothing else.
//   2. A project, tests/recovery/invalid/project: the errors of its first contract, then the error
//      of a module that the two others import, once; the same with `lucidc build`, which writes
//      nothing, and with `lucidc FILE.luc --dep`.
//   3. Termination under a limit of time and memory: every `.luc` of the repository (tracked, or
//      new and not ignored), with seeded mutations of each (a token deleted, a token inserted
//      after another, the text cut after a token), read by one `lucidc fmt --check` under
//      `ulimit -v` and a timeout. It ends within the time, by itself, its output is JSON, every
//      mutation that its parser refuses has an error, and no file has two diagnostics at one
//      position.
import assert from 'node:assert/strict';
import {execFileSync, spawnSync} from 'node:child_process';
import {existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const temporary = mkdtempSync(join(tmpdir(), 'lucid-recovery-'));
const absent = join(temporary, 'clarinet-absent');
const run = (args, options = {}) => spawnSync(compiler, args, {encoding: 'utf8', cwd: root, ...options});
// The first line of each diagnostic of a human output.
const firstLines = stderr => stderr.split('\n').filter(l => /^\S.*:\d+:\d+: (error|warning)/.test(l) || l.startsWith('lucidc: '));

try {
  // 1. Several errors in a file.
  const folder = join(here, 'recovery', 'invalid');
  const files = readdirSync(folder).filter(n => n.endsWith('.luc')).sort();
  assert.ok(files.length >= 6, 'programs expected in tests/recovery/invalid');
  let errors = 0;
  for (const name of files) {
    const file = join(folder, name);
    const expected = readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// expected ')).map(l => l.slice('// expected '.length));
    assert.ok(expected.length >= 1, `${name}: lines \`// expected LINE:COLUMN: error: message\``);
    const result = run(['check', join('tests', 'recovery', 'invalid', name), '--clarinet', absent]);
    assert.equal(result.status, 1, name);
    const prefix = `tests/recovery/invalid/${name}:`;
    assert.deepEqual(firstLines(result.stderr).map(l => l.startsWith(prefix) ? l.slice(prefix.length) : l), expected, `${name}\n${result.stderr}`);
    errors += expected.length;
  }
  assert.ok(errors > files.length, 'several errors in a file');

  // 2. A project: each contract read even when another fails, a module reported once.
  const project = join(folder, 'project');
  const inProject = f => join(project, f);
  const expected = [
    `${inProject('Alpha.luc')}:6:25: error: expected an expression, found \`;\``,
    `${inProject('Alpha.luc')}:12:5: error: expected \`;\`, found \`}\``,
    `${inProject('Shared.luc')}:4:27: error: expected an expression, found \`;\``,
  ];
  const listing = () => readdirSync(project).sort();
  const before = listing();
  for (const command of ['check', 'build']) {
    const result = run([command, '--manifest', join(project, 'lucid.json'), '--clarinet', absent]);
    assert.equal(result.status, 1, command);
    assert.equal(result.stdout, '', command);
    assert.deepEqual(firstLines(result.stderr), expected, `${command}\n${result.stderr}`);
  }
  assert.deepEqual(listing(), before, '`lucidc build` refused writes nothing');
  const alone = run(['check', 'Alpha.luc', '--dep', 'beta=Beta.luc', '--dep', 'gamma=Gamma.luc', '--clarinet', absent], {cwd: project});
  assert.equal(alone.status, 1);
  assert.deepEqual(firstLines(alone.stderr), expected.map(l => l.slice(project.length + 1)), alone.stderr);

  // 3. Termination under a limit of time and memory.
  const sources = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', '-z', '--', '*.luc'], {cwd: root, encoding: 'utf8'})
    .split('\0').filter(Boolean).filter(f => existsSync(join(root, f)));
  assert.ok(sources.length > 450, `${sources.length} sources`);
  // A seeded generator (mulberry32), so that a failure can be replayed.
  let seed = 0x14b1;
  const random = bound => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) % bound;
  };
  const token = /[A-Za-z_][A-Za-z0-9_]*|\d+u?|"(?:[^"\\\n]|\\.)*"|::|=>|\?\?|==|!=|<=|>=|&&|\|\||\.\.\.|\/\/|\/\*|\*\/|[{}()[\];,.:=+\-*/<>!?@&|^~%'`]/g;
  const inserted = [')', ';', '{', '}', '=', '.', ',', '@', '"', '/*', 'fn', 'public'];
  const mutations = join(temporary, 'mutations');
  execFileSync('mkdir', ['-p', mutations]);
  const written = [];
  sources.forEach((source, n) => {
    const text = readFileSync(join(root, source), 'utf8');
    const spans = [...text.matchAll(token)].map(m => [m.index, m.index + m[0].length]);
    if (spans.length === 0) return;
    for (let kind = 0; kind < 4; kind++) {
      const [at, end] = spans[random(spans.length)];
      const mutated = kind < 2 ? text.slice(0, at) + text.slice(end)
        : kind === 2 ? text.slice(0, end) + inserted[random(inserted.length)] + text.slice(end)
          : text.slice(0, end);
      const name = `m${n}-${kind}.luc`;
      writeFileSync(join(mutations, name), mutated);
      written.push(name);
    }
  });
  const started = Date.now();
  const limited = spawnSync('bash', ['-c', 'ulimit -v 1000000 && exec "$0" fmt --check "$1" --message-format json', compiler, mutations],
    {encoding: 'utf8', timeout: 120_000, maxBuffer: 256 * 1024 * 1024});
  const seconds = (Date.now() - started) / 1000;
  assert.equal(limited.error, undefined, `lucidc fmt --check: ${limited.error}`);
  assert.equal(limited.signal, null, `lucidc fmt --check stopped by ${limited.signal} (time or memory)`);
  assert.equal(limited.status, 1, limited.stderr.slice(0, 2000));
  const byFile = new Map();
  for (const line of limited.stderr.split('\n').filter(Boolean)) {
    const d = JSON.parse(line);
    if (d.file === null) continue;
    if (!byFile.has(d.file)) byFile.set(d.file, []);
    byFile.get(d.file).push(d);
  }
  let refused = 0, several = 0;
  for (const name of written) {
    const file = join(mutations, name);
    const found = byFile.get(file) ?? [];
    const positions = new Set(found.map(d => d.range.start.offset));
    assert.equal(positions.size, found.length, `${name}: two diagnostics at one position`);
    const syntax = found.filter(d => d.origin === 'syntax');
    // A mutation that the parser refuses has its errors, and nothing else.
    if (syntax.length > 0) {
      assert.equal(syntax.length, found.length, `${name}: ${JSON.stringify(found)}`);
      refused++;
      if (syntax.length > 1) several++;
    } else {
      assert.ok(found.every(d => d.origin === 'check'), `${name}: ${JSON.stringify(found)}`);
    }
  }
  assert.ok(refused > 1000 && several > 0, `${refused} refused, ${several} with several errors`);
  console.log(`recovery: ${files.length} programs with ${errors} errors; a project of 3 contracts and a module, 3 errors; ` +
    `${written.length} mutations of ${sources.length} sources read under a limit of 1 GB in ${seconds.toFixed(1)} s, ` +
    `${refused} refused, ${several} of them with several errors: ok`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
