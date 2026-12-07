// Every `.luc` of the repository against the parser of lucidc (v0.14, step 14a-2).
//
// The files: those that `git ls-files` lists, tracked or new and not ignored. The verdict of
// lucidc: `lucidc fmt -` reads the file with the lexer and the parser and nothing else; the file is
// refused when its first diagnostic has the origin `syntax`, accepted when the exit status is 0,
// and anything else fails this check. The verdict of the grammar: one `tree-sitter parse` for
// every file; a file has an error when its tree holds an ERROR or a MISSING node.
//
// - A file that lucidc accepts has no error here. No exception.
// - A file that lucidc refuses has an error here, unless test/parsed-refusals.txt lists it: the
//   grammar leaves to lucidc the spelling of names, the shape of blocks, duplicates.
// - The list is exact: a listed file that lucidc accepts, that has an error here, or that does not
//   exist fails the check, so that a change of the grammar or of the parser that moves a file
//   from one side to the other is seen.
//
// Usage: node test/repository.mjs   (LUCIDC=path/to/lucidc, by default target/release/lucidc)
import {execFileSync, spawnSync} from 'node:child_process';
import {existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, relative, resolve} from 'node:path';
import {binary, environment} from '../cli.mjs';

const here = resolve(import.meta.dirname, '..');
const root = resolve(here, '../..');
const lucidc = resolve(root, process.env.LUCIDC ?? 'target/release/lucidc');
if (!existsSync(lucidc)) throw new Error(`${lucidc}: build lucidc first (cargo build --release --locked), or give LUCIDC`);

const files = [...new Set(execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', '-z', '--', '*.luc'], {cwd: root, encoding: 'utf8'})
  .split('\0').filter(Boolean))].filter(f => existsSync(join(root, f))).sort();

// The verdict of lucidc on each file.
const refused = new Map();
for (const file of files) {
  const run = spawnSync(lucidc, ['fmt', '-', '--message-format', 'json'], {input: readFileSync(join(root, file)), encoding: 'utf8'});
  const first = run.stderr.split('\n').find(Boolean);
  const diagnostic = first ? JSON.parse(first) : null;
  if (diagnostic?.origin === 'syntax') refused.set(file, diagnostic);
  else if (run.status !== 0 || diagnostic) throw new Error(`${file}: lucidc fmt - failed: ${run.stderr}`);
}

// The verdict of the grammar, one process for every file.
const scratch = mkdtempSync(join(tmpdir(), 'tree-sitter-lucid-'));
let parsed;
try {
  const paths = join(scratch, 'paths.txt');
  writeFileSync(paths, files.map(f => join(root, f)).join('\n') + '\n');
  parsed = spawnSync(binary, ['parse', '--quiet', '--json-summary', '--paths', paths], {cwd: here, env: environment, encoding: 'utf8', maxBuffer: 1 << 28});
} finally {
  rmSync(scratch, {recursive: true, force: true});
}
if (parsed.error) throw parsed.error;
const summary = JSON.parse(parsed.stdout.slice(parsed.stdout.indexOf('\n{') + 1));
const failed = new Set(summary.parse_summaries.filter(s => !s.successful).map(s => relative(root, s.file)));
assert(summary.parse_summaries.length === files.length, `tree-sitter parsed ${summary.parse_summaries.length} files of ${files.length}: ${parsed.stderr}`);
// The first error of each file, from the lines that come before the summary.
const errors = new Map();
for (const line of parsed.stdout.split('\n')) {
  const m = line.match(/^(\S+)\s+Parse:.*\t(\((?:ERROR|MISSING).*?\))\s*$/);
  if (m) errors.set(relative(root, m[1]), m[2]);
}

const listed = new Set(readFileSync(join(here, 'test', 'parsed-refusals.txt'), 'utf8').split('\n').map(l => l.replace(/#.*/, '').trim()).filter(Boolean));
const problems = [];
for (const file of files) {
  const refusal = refused.get(file);
  if (!refusal && failed.has(file)) problems.push(`${file}: accepted by lucidc, ${errors.get(file) ?? 'an error'} here`);
  if (refusal && !failed.has(file) && !listed.has(file)) {
    const {line, column} = refusal.range.start;
    problems.push(`${file}: refused by lucidc (${line}:${column}: ${refusal.message}), parsed here without error: if lucidc refuses it for a rule that the grammar leaves to it, list it in test/parsed-refusals.txt`);
  }
  if (listed.has(file) && !refusal) problems.push(`${file}: listed in test/parsed-refusals.txt, but accepted by lucidc: remove it from the list`);
  if (listed.has(file) && refusal && failed.has(file)) problems.push(`${file}: listed in test/parsed-refusals.txt, but it has an error here now: remove it from the list`);
}
for (const file of listed) if (!files.includes(file)) problems.push(`${file}: listed in test/parsed-refusals.txt, but there is no such file`);

// Where the grammar finds the first error of a refused file, against where lucidc does (reported,
// not checked: the recovery of tree-sitter may place it further).
let sameLine = 0;
for (const [file, refusal] of refused) {
  const m = errors.get(file)?.match(/\[(\d+), \d+\]/);
  if (m && Number(m[1]) + 1 === refusal.range.start.line) sameLine++;
}
const accepted = files.length - refused.size;
const withError = [...refused.keys()].filter(f => failed.has(f)).length;
if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
console.log(`repository: ${files.length} .luc files · ${accepted} accepted by lucidc, all parsed without error · ${refused.size} refused, ${withError} with an error here (${sameLine} on the line where lucidc reports), ${refused.size - withError} listed in test/parsed-refusals.txt`);

function assert(condition, message) {
  if (!condition) throw new Error(message);
}
