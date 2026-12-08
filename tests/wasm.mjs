// The playground (v0.15, step 15d-3a): the compiler built for WebAssembly (wasm/build.sh) gives
// what the native compiler gives, Clarinet apart, on every example of lucid.json with the files it
// imports and the contracts it calls, and on every Lucid program that tests/docs.mjs compiles
// (`docs.mjs --programs`).
//
// The native compiler runs each program with Clarinet and `--message-format json`. The module must
// give, with `validated: false`:
//   - the same diagnostics, those of Clarinet aside (an error of the generated contract, a lint);
//   - the same Clarity, byte for byte, when Clarinet accepts it; a program that only Clarinet
//     refuses has its Clarity in the module, counted apart;
//   - no contract when a stage of Lucid refuses the program.
// The Clarity of the examples is also that of examples/clarity. The size of the module, raw and
// gzip, its instantiation and the compile times are printed.
//
// Usage: node tests/wasm.mjs   (LUCID_WASM: the module, target/wasm32-unknown-unknown/wasm/
// lucidc.wasm by default; LUCIDC and CLARINET as for the other suites)
import assert from 'node:assert/strict';
import {execFile, spawnSync} from 'node:child_process';
import {existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {dirname, isAbsolute, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {gzipSync} from 'node:zlib';
import {load} from '../wasm/lucidc.mjs';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const wasm = resolve(process.env.LUCID_WASM || join(root, 'target/wasm32-unknown-unknown/wasm/lucidc.wasm'));
assert.ok(existsSync(wasm), `${wasm} is missing: build it with wasm/build.sh`);
const temporary = temporaryFolder('lucid-wasm-');

const bytes = readFileSync(wasm);
const started = performance.now();
const lucidc = await load(bytes);
const instantiation = performance.now() - started;
assert.deepEqual(WebAssembly.Module.imports(new WebAssembly.Module(bytes)), [], 'the module imports nothing');

// A program: the file compiled, the folder it is compiled in, the arguments after it, and the
// files the module is given, by the path the compiler reads them at.
const cases = [];
const text = path => readFileSync(path, 'utf8');

// The examples, each as lucid.json deploys it, with the contracts it imports by name.
const manifest = JSON.parse(text(join(root, 'lucid.json')));
const sources = (folder, prefix) => readdirSync(join(root, folder), {withFileTypes: true}).flatMap(e =>
  e.isDirectory() ? sources(join(folder, e.name)) : e.name.endsWith('.luc') ? [join(folder, e.name)] : []);
const examples = Object.fromEntries(sources('examples').map(f => [f, text(join(root, f))]));
for (const {name, source} of manifest.contracts) {
  const args = ['--contract-name', name];
  const seen = new Set([name]);
  const calls = file => {
    for (const [, called] of examples[file].matchAll(/\bfrom\s+\.([\w-]+)\s*;/g)) {
      const dep = manifest.contracts.find(c => c.name === called.replace(/_/g, '-'));
      if (!dep || seen.has(dep.name)) continue;
      seen.add(dep.name);
      args.push('--dep', `${dep.name}=${dep.source}`);
      calls(dep.source);
    }
  };
  calls(source);
  cases.push({where: source, cwd: root, name: source, args, files: examples, published: join(root, manifest.out_dir, `${name}.clar`)});
}

// The programs of the documentation, in a folder each, with the Clarity dependencies they name
// (tests/docs/deps) and the .json beside them.
const listed = spawnSync(process.execPath, [join(here, 'docs.mjs'), '--programs'], {encoding: 'utf8'});
assert.equal(listed.status, 0, listed.stderr);
for (const [index, line] of listed.stdout.trim().split('\n').entries()) {
  const program = JSON.parse(line);
  const cwd = join(temporary, String(index));
  for (const [file, content] of Object.entries(program.files)) {
    mkdirSync(dirname(join(cwd, file)), {recursive: true});
    writeFileSync(join(cwd, file), content);
  }
  const files = {...program.files};
  for (const [i, arg] of program.args.entries()) {
    const path = arg === '--dep' ? program.args[i + 1].split('=').slice(1).join('=') : null;
    if (!path || !isAbsolute(path)) continue;
    for (const file of [path, path.replace(/\.clar$/, '.json')]) if (existsSync(file)) files[file] = text(file);
  }
  cases.push({...program, cwd, files});
}

// The input of the module for a program.
function input({name, args, files}) {
  const {[name]: source, ...others} = files;
  const given = {file: name, source, files: others, dependencies: []};
  for (let i = 0; i < args.length; i += 2) {
    const [option, value] = [args[i], args[i + 1]];
    if (option === '--dep') {
      const [dep, ...path] = value.split('=');
      given.dependencies.push({name: dep, file: path.join('=')});
    } else if (option === '--contract-name') given.contract_name = value;
    else if (option === '--doc-comments') given.doc_comments = value;
    else throw new Error(`${option}: not an option of the playground`);
  }
  return given;
}

// The native compiler, two at a time.
const native = c => new Promise(done => {
  execFile(compiler, [c.name, '--clarinet', clarinet, '--message-format', 'json', ...c.args], {cwd: c.cwd, encoding: 'utf8', maxBuffer: 1 << 26}, (error, stdout, stderr) => {
    done({status: error ? error.code ?? 1 : 0, clarity: stdout, diagnostics: stderr.split('\n').filter(Boolean).map(l => JSON.parse(l))});
  });
});
const natives = [];
for (let i = 0; i < cases.length; i += 2) natives.push(...await Promise.all(cases.slice(i, i + 2).map(native)));

const failures = [];
const counts = {clarity: 0, refused: 0, clarinet: 0};
const times = [];
for (const [i, c] of cases.entries()) {
  const before = performance.now();
  const out = lucidc.compile(input(c));
  times.push(performance.now() - before);
  const made = natives[i];
  const problem = message => failures.push(`${c.where} (${c.name}): ${message}`);
  if (out.validated !== false) problem('`validated` is not false');
  const lucid = made.diagnostics.filter(d => d.origin !== 'clarinet');
  try {
    assert.deepEqual(out.diagnostics, lucid);
  } catch {
    problem(`the diagnostics differ:\n--- native:\n${lucid.map(d => d.rendered).join('\n')}\n--- wasm:\n${out.diagnostics.map(d => d.rendered).join('\n')}`);
  }
  const errors = made.diagnostics.filter(d => d.severity === 'error');
  if (made.status === 0) {
    counts.clarity++;
    if (out.contracts[0]?.clarity !== made.clarity) problem(`the Clarity differs:\n--- native:\n${made.clarity}--- wasm:\n${out.contracts[0]?.clarity}`);
  } else if (errors.length && errors.every(d => d.origin === 'clarinet')) {
    counts.clarinet++;
    if (!out.contracts.length) problem('refused by Clarinet only, natively, but the module gives no contract');
  } else {
    counts.refused++;
    if (out.contracts.length) problem('refused natively, but the module gives a contract');
  }
  if (c.published) {
    for (const contract of out.contracts) {
      const file = join(root, manifest.out_dir, `${contract.name}.clar`);
      if (contract.clarity !== text(file)) problem(`the Clarity of ${contract.name} is not ${file}`);
    }
  }
}
if (failures.length) {
  console.error(failures.join('\n\n'));
  process.exit(1);
}
const examplesCount = cases.filter(c => c.published).length;
const sorted = [...times].sort((a, b) => a - b);
const ms = t => `${t.toFixed(1)} ms`;
console.log(`wasm: ${cases.length} programs (${examplesCount} examples, ${cases.length - examplesCount} of the documentation), ` +
  `the diagnostics of the native compiler, Clarinet apart · ${counts.clarity} with the same Clarity, ${counts.refused} refused, ` +
  `${counts.clarinet} refused by Clarinet only · module: ${bytes.length} bytes, ${gzipSync(bytes, {level: 9}).length} gzip · ` +
  `instantiation ${ms(instantiation)} · compile: first ${ms(times[0])}, median ${ms(sorted[Math.floor(sorted.length / 2)])}, ` +
  `max ${ms(sorted.at(-1))}`);
