// `lucidc fmt` (v0.13, step 13c): the command, its files and its errors. The rules of the layout
// are checked by the Rust tests (src/fmt/tests.rs) and by the examples of docs/formatting.md
// (tests/docs.mjs); this suite checks what the command does with files.
//
//   1. A file is rewritten in place when it changes, with its permissions, through a link, and no
//      temporary file is left; a formatted file is not written (its modification time stays).
//   2. `--check` writes nothing: an error at the first line that changes, then the count, exit
//      status 1; the same as JSON with --message-format json; nothing for a formatted file. The
//      transcript of docs/formatting.md is the actual output.
//   3. A file that the parser refuses is not formatted: the error of `lucidc`, exit status 1,
//      the other files formatted all the same.
//   4. `-`: standard input to standard output; with --check, the error names `<stdin>`.
//   5. Without a file: the project of lucid.json (or of --manifest), its contracts and the files
//      they import, transitively, its Clarity dependencies untouched; a pin of another version
//      refused; outside a project, an error that says what to give.
//   6. Folders: the `.luc` files below them, but in hidden folders and `node_modules`;
//      `--exclude` with a path or a pattern.
//   7. The repository: its sources are formatted, as CONTRIBUTING.md checks them, and the folders
//      and exclusions of that command select every `.luc` file but the inputs of refusals
//      (`tests/*/invalid`) and the reproductions (`corpus/repro`).
//   8. The help, and the errors of the command line.
import assert from 'node:assert/strict';
import {execFileSync, spawnSync} from 'node:child_process';
import {chmodSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, utimesSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';
import {outputs} from './jsonschema.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const temporary = temporaryFolder('lucid-format-');
const fmt = (args, options = {}) => spawnSync(compiler, ['fmt', ...args], {cwd: temporary, encoding: 'utf8', ...options});
const write = (name, text) => {
  const path = join(temporary, name);
  mkdirSync(dirname(path), {recursive: true});
  writeFileSync(path, text);
  return path;
};
const read = name => readFileSync(join(temporary, name), 'utf8');
const past = new Date('2020-01-01T00:00:00Z');

const COUNTER = 'contract Counter{\n  state count:uint=0;\n  public fn increment(by:uint):Result<uint,uint>{ count=count+by; return ok(count); }\n}\n';
const FORMATTED = 'contract Counter {\n    state count: uint = 0;\n    public fn increment(by: uint): Result<uint, uint> {\n        count = count + by;\n        return ok(count);\n    }\n}\n';
let runs = 0;
const check = (result, status, what) => {
  runs++;
  assert.equal(result.status, status, `${what}: exit status ${result.status}\n${result.stdout}${result.stderr}`);
};

try {
  // 1. In place, permissions and links kept, nothing left behind; a formatted file not written.
  write('Counter.luc', COUNTER);
  chmodSync(join(temporary, 'Counter.luc'), 0o640);
  let r = fmt(['Counter.luc']);
  check(r, 0, 'fmt Counter.luc');
  assert.equal(r.stdout + r.stderr, '');
  assert.equal(read('Counter.luc'), FORMATTED);
  assert.equal(statSync(join(temporary, 'Counter.luc')).mode & 0o777, 0o640);
  assert.deepEqual(readdirSync(temporary), ['Counter.luc']);
  utimesSync(join(temporary, 'Counter.luc'), past, past);
  check(fmt(['Counter.luc']), 0, 'fmt on a formatted file');
  assert.equal(statSync(join(temporary, 'Counter.luc')).mtime.getTime(), past.getTime());
  write('target/Linked.luc', COUNTER);
  symlinkSync(join(temporary, 'target/Linked.luc'), join(temporary, 'Link.luc'));
  check(fmt(['Link.luc']), 0, 'fmt through a link');
  assert.ok(lstatSync(join(temporary, 'Link.luc')).isSymbolicLink());
  assert.equal(read('target/Linked.luc'), FORMATTED);

  // 2. --check: nothing written, the first line that changes, the count; JSON.
  write('Unformatted.luc', COUNTER);
  utimesSync(join(temporary, 'Unformatted.luc'), past, past);
  r = fmt(['--check', 'Unformatted.luc', 'Counter.luc']);
  check(r, 1, 'fmt --check');
  assert.equal(r.stdout, '');
  assert.equal(r.stderr, 'Unformatted.luc:1:1: error: not formatted from this line on: `lucidc fmt` rewrites it\n' +
    ' 1 | contract Counter{\n   | ^^^^^^^^^^^^^^^^^\nlucidc: error: 1 file is not formatted: `lucidc fmt` rewrites it\n');
  assert.equal(read('Unformatted.luc'), COUNTER);
  assert.equal(statSync(join(temporary, 'Unformatted.luc')).mtime.getTime(), past.getTime());
  // The first line that changes, underlined to its end, further in a file.
  write('Later.luc', FORMATTED.replace('count = count + by;', 'count=count + by;'));
  r = fmt(['--check', 'Later.luc']);
  check(r, 1, 'fmt --check on a later line');
  assert.ok(r.stderr.startsWith('Later.luc:4:1: error: not formatted from this line on: `lucidc fmt` rewrites it\n' +
    ' 4 |         count=count + by;\n   | ^^^^^^^^^^^^^^^^^^^^^^^^^\n'), r.stderr);
  r = fmt(['--check', '--message-format', 'json', 'Unformatted.luc', 'Later.luc']);
  check(r, 1, 'fmt --check, JSON');
  const objects = outputs(r.stderr, 'fmt');
  assert.deepEqual(objects.map(o => [o.schema, o.severity, o.file, o.range?.start.line ?? null]),
    [[1, 'error', 'Unformatted.luc', 1], [1, 'error', 'Later.luc', 4], [1, 'error', null, null]]);
  assert.equal(objects[2].message, '2 files are not formatted: `lucidc fmt` rewrites them');
  check(fmt(['--check', 'Counter.luc']), 0, 'fmt --check on a formatted file');
  // The transcript of docs/formatting.md, from its first example.
  const page = readFileSync(join(root, 'docs', 'formatting.md'), 'utf8');
  const example = page.match(/```lucid unformatted\n([\s\S]*?)```/)[1];
  const transcript = page.match(/```text\n\$ lucidc fmt --check Counter\.luc\n([\s\S]*?)```/)[1];
  mkdirSync(join(temporary, 'docs'));
  writeFileSync(join(temporary, 'docs', 'Counter.luc'), example);
  r = fmt(['--check', 'Counter.luc'], {cwd: join(temporary, 'docs')});
  check(r, 1, 'the transcript of docs/formatting.md');
  assert.equal(r.stderr, transcript);

  // 3. A refused file: the error of `lucidc`, untouched, the others formatted.
  const BAD = 'contract Bad {\n    readonly fn getBalance(): uint { return 1; }\n}\n';
  write('Bad.luc', BAD);
  write('Other.luc', COUNTER);
  r = fmt(['Bad.luc', 'Other.luc']);
  check(r, 1, 'fmt on a refused file');
  const compiled = spawnSync(compiler, ['Bad.luc'], {cwd: temporary, encoding: 'utf8'});
  assert.equal(r.stderr, compiled.stderr);
  assert.equal(read('Bad.luc'), BAD);
  assert.equal(read('Other.luc'), FORMATTED);
  r = fmt(['Missing.luc']);
  check(r, 1, 'fmt on a missing file');
  assert.match(r.stderr, /^lucidc: error: Missing\.luc: /);

  // 4. Standard input.
  r = fmt(['-'], {input: COUNTER});
  check(r, 0, 'fmt -');
  assert.equal(r.stdout, FORMATTED);
  r = fmt(['--check', '-'], {input: COUNTER});
  check(r, 1, 'fmt --check -');
  assert.equal(r.stdout, '');
  assert.ok(r.stderr.startsWith('<stdin>:1:1: error: not formatted from this line on'), r.stderr);
  check(fmt(['--check', '-'], {input: FORMATTED}), 0, 'fmt --check - on a formatted source');
  r = fmt(['-'], {input: BAD});
  check(r, 1, 'fmt - on a refused source');
  assert.ok(r.stderr.startsWith('<stdin>:2:17: error: `getBalance`: capital letter in a name'), r.stderr);

  // 5. The project: its contracts, the files they import, its dependencies untouched.
  const project = join(temporary, 'project');
  write('project/App.luc', 'import {Pair} from "./lib/Types.luc";\ncontract App{ readonly fn make():Pair{ return {a:1,b:2}; } }\n');
  write('project/lib/Types.luc', 'import {Base} from "./Base.luc";\nstruct Pair{a:uint,b:uint}\n');
  write('project/lib/Base.luc', 'struct Base{x:uint}\n');
  write('project/Unrelated.luc', COUNTER);
  write('project/dep.clar', '(define-read-only (f)   u1)\n');
  write('project/lucid.json', '{"contracts": [{"name": "app", "source": "App.luc"}], "dependencies": [{"name": "dep", "source": "dep.clar"}]}\n');
  r = fmt(['--check'], {cwd: project});
  check(r, 1, 'fmt --check in a project');
  assert.deepEqual(r.stderr.split('\n').filter(l => / error: /.test(l)).map(l => l.split(':')[0]),
    ['App.luc', 'lib/Types.luc', 'lib/Base.luc', 'lucidc']);
  check(fmt([], {cwd: project}), 0, 'fmt in a project');
  assert.equal(read('project/App.luc'), 'import { Pair } from "./lib/Types.luc";\ncontract App {\n    readonly fn make(): Pair {\n        return { a: 1, b: 2 };\n    }\n}\n');
  assert.equal(read('project/lib/Types.luc'), 'import { Base } from "./Base.luc";\nstruct Pair { a: uint, b: uint }\n');
  assert.equal(read('project/lib/Base.luc'), 'struct Base { x: uint }\n');
  assert.equal(read('project/Unrelated.luc'), COUNTER);
  assert.equal(read('project/dep.clar'), '(define-read-only (f)   u1)\n');
  mkdirSync(join(project, 'sub'));
  check(fmt(['--check', '--manifest', '../lucid.json'], {cwd: join(project, 'sub')}), 0, 'fmt --manifest');
  write('project/pinned.json', '{"lucidc": "0.12.0", "contracts": [{"name": "app", "source": "App.luc"}]}\n');
  r = fmt(['--manifest', 'pinned.json'], {cwd: project});
  check(r, 1, 'fmt in a project pinned to another version');
  // At the pin in the manifest (v0.16).
  assert.match(r.stderr, /^pinned\.json:1:12: error: this project pins lucidc 0\.12\.0, and this is lucidc .*: another version may lay out its sources otherwise\. Format them with lucidc 0\.12\.0, or change the pin and review the differences with `lucidc fmt --check`\n 1 \| \{"lucidc": "0\.12\.0", .*\n   \| {12}\^{8}\n$/);
  mkdirSync(join(temporary, 'empty'));
  r = fmt([], {cwd: join(temporary, 'empty')});
  check(r, 1, 'fmt outside a project');
  assert.equal(r.stderr, 'lucidc: error: no file to format: give FILE.luc… or `-`, or run `lucidc fmt` in the folder of a project (lucid.json)\n');

  // 6. Folders and exclusions.
  write('tree/A.luc', COUNTER);
  write('tree/sub/B.luc', COUNTER);
  write('tree/sub/invalid/C.luc', COUNTER);
  write('tree/other/invalid/D.luc', COUNTER);
  write('tree/.hidden/E.luc', COUNTER);
  write('tree/node_modules/F.luc', COUNTER);
  write('tree/notes.txt', 'not a source\n');
  r = fmt(['--check', 'tree', '--exclude', 'tree/*/invalid', '--exclude', './tree/sub/B.luc']);
  check(r, 1, 'fmt --check on a folder');
  assert.deepEqual(r.stderr.split('\n').filter(l => / error: /.test(l)).map(l => l.split(':')[0]), ['tree/A.luc', 'lucidc']);
  check(fmt(['tree', '--exclude', 'tree/*/inv*']), 0, 'fmt on a folder');
  assert.equal(read('tree/A.luc'), FORMATTED);
  assert.equal(read('tree/sub/B.luc'), FORMATTED);
  for (const untouched of ['tree/sub/invalid/C.luc', 'tree/other/invalid/D.luc', 'tree/.hidden/E.luc', 'tree/node_modules/F.luc']) {
    assert.equal(read(untouched), COUNTER, untouched);
  }
  assert.equal(read('tree/notes.txt'), 'not a source\n');
  r = fmt(['--check', 'tree', '--exclude', 'tree']);
  check(r, 0, 'fmt --check on an excluded folder');

  // 7. The repository, as CONTRIBUTING.md checks it; then every source that its folders and
  // exclusions should select, named one by one.
  const repository = ['examples', 'corpus', 'tests', '--exclude', 'corpus/repro', '--exclude', 'tests/*/invalid'];
  const contributing = readFileSync(join(root, 'CONTRIBUTING.md'), 'utf8');
  assert.ok(contributing.includes('target/release/lucidc fmt --check ' + repository.map(a => a.includes('*') ? `'${a}'` : a).join(' ')), 'the command of CONTRIBUTING.md');
  r = fmt(['--check', ...repository], {cwd: root});
  check(r, 0, 'the repository is formatted');
  // Every source of the repository, tracked or new and not ignored (git ls-files), but the inputs
  // of refusals, the reproductions, and the highlighting tests of the editors (editors/*/test/),
  // whose comments point at columns of the line above (v0.14).
  const sources = [...new Set(execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', '-z', '--', '*.luc'], {cwd: root, encoding: 'utf8'})
    .split('\0').filter(Boolean))].sort()
    .filter(path => existsSync(join(root, path)) && !/^tests\/[^/]+\/invalid\//.test(path) && !path.startsWith('corpus/repro/') && !/^editors\/[^/]+\/test\//.test(path));
  assert.ok(sources.length >= 66, `${sources.length} sources`);
  check(fmt(['--check', ...sources], {cwd: root}), 0, 'every source but the inputs of refusals and the reproductions');

  // 8. The help and the command line.
  r = fmt(['--help']);
  check(r, 0, 'fmt --help');
  assert.ok(r.stdout.startsWith('Usage: lucidc fmt [FILE.luc… | FOLDER… | -] [--check] [--exclude PATH]…'), r.stdout);
  assert.ok(spawnSync(compiler, ['--help'], {encoding: 'utf8'}).stdout.includes('lucidc fmt [FILE.luc… | FOLDER… | -] [--check] [--exclude PATH]… [--manifest lucid.json]'));
  for (const [args, message] of [
    [['--bogus'], 'unknown argument for fmt `--bogus`'],
    [['-', 'Counter.luc'], '`-` reads standard input: give it alone, without a file or --manifest'],
    [['--manifest', 'lucid.json', 'Counter.luc'], '--manifest formats the sources of a project: give it without a file'],
    [['--manifest'], 'expected a value for --manifest'],
    [['--exclude'], 'expected a value for --exclude'],
  ]) {
    r = fmt(args);
    check(r, 1, `fmt ${args.join(' ')}`);
    assert.equal(r.stderr, `lucidc: error: ${message}\n`);
  }
  console.log(`format: ${runs} runs of lucidc fmt: files rewritten in place (permissions, links, nothing left behind), --check in both formats and as docs/formatting.md shows it, refused files, standard input, projects and their imports, a pin, folders and exclusions, the command line · the ${sources.length} sources of the repository formatted`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
