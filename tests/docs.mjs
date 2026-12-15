// Documentation snippets (v0.12, step 12e): the Lucid shown in README.md, SPEC.md and docs/*.md
// is compiled, and the Clarity or the diagnostic shown next to it is the actual output.
//
// The info string of a fenced block says what it is:
//   ```lucid                 a program, compiled by lucidc and validated by Clarinet; a snippet
//                            without `contract` (functions, declarations) is compiled inside
//                            `contract Snippet { … }`. Without a diagnostic after it (alone or
//                            followed by its Clarity), it compiles without any warning.
//   ```lucid error           a program that the compiler refuses.
//   ```lucid fragment        a part of a program (statements, `…`), not compiled.
//   ```lucid unformatted     a source as someone may write it, not compiled: the ```lucid (or
//                            ```lucid fragment) block that follows it, at most two lines of text
//                            between them, is its text formatted by `lucidc fmt -`, exactly; a
//                            snippet without `contract` is formatted inside
//                            `contract Snippet { … }`, then taken out of it.
//   <!-- lucid context: D -->  on the line before a snippet without `contract`: declarations
//                            that it names and that the page shows elsewhere, written in
//                            `contract Snippet { D` on the line before the snippet.
//   ```lucid file=PATH       a file of the page, written at PATH for every snippet of the page: a
//                            file without `contract` is imported, not compiled alone; a contract
//                            is compiled, and the snippets that name it (`.service`) are compiled
//                            with it (`--dep service=Service.luc`), and with what it names; a test
//                            file, `test Name { … }` (v0.20), is built with the contract `Name` of
//                            the page by `lucidc build --deny-warnings`, its manifest listing it in
//                            `tests`, and the Clarity block after it is compared with the copy of
//                            the contract in build/, where its forms are.
//   <!-- lucid program F.luc   a program that the page does not show, whose diagnostic follows:
//   …                        an HTML comment before a ```text block of diagnostics; GitHub does
//   -->                      not display it. Compiled as F.luc, compared like a ```lucid block;
//                            `without=NAME` after F.luc: compiled without that contract of the page;
//                            several in a row give the diagnostics of the block in order.
//   <!-- lucid file PATH     a file that the page describes without showing it whole, written
//   …                        at PATH, in place of the one the page shows, for the snippets
//   -->                      after it.
// `doc-comments=MODE` after `lucid` compiles the program with `--doc-comments MODE` (v0.13).
// The next fenced block, if at most two lines of text separate them, is compared:
//   ```clarity               each top-level form shown appears, byte for byte, in the Clarity
//                            produced; after a program with `doc-comments=MODE`, the whole block,
//                            its comments included;
//   ```text                  when its first line is a diagnostic (`File.luc:LINE:COLUMN: …` or
//                            `lucidc: error: …`), the error output is exactly that text; the
//                            program is compiled as File.luc.
//   ```json                  when its first line is a diagnostic as JSON (`{"schema":1,…`), the
//                            same with `--message-format json`, the file named by `"file"`.
//   ```markdown              the reference of the program, exactly: what `lucidc doc File.luc`
//                            writes (v0.21), the program compiled as the File.luc it names.
// Any other block (Clarity, diagnostics or text with no program before it or after a fragment,
// shell commands, JSON) is not checked, and counted with its reason. The contracts a snippet calls or whose
// traits it imports are given by docs/deps/*.clar (`--dep`), chosen by the names the snippet
// writes, and those that the files without `contract` of the page that it imports write.
//
// Usage: node tests/docs.mjs [--list]   (--list prints each block and what was done with it)
//        node tests/docs.mjs --programs   prints the programs it compiles, one JSON per line, and
//                                         compiles nothing: the parity of the playground (wasm.mjs)
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {dirname, join, relative, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const list = process.argv.includes('--list');
const programs = process.argv.includes('--programs');
// The files of a folder, by their path in it, and their text.
function snapshot(folder, prefix = '') {
  const files = {};
  for (const entry of readdirSync(join(folder, prefix), {withFileTypes: true})) {
    const path = prefix ? `${prefix}/${entry.name}` : entry.name;
    if (entry.isDirectory()) Object.assign(files, snapshot(folder, path));
    else files[path] = readFileSync(join(folder, path), 'utf8');
  }
  return files;
}
const temporary = temporaryFolder('lucid-docs-');
const pages = ['README.md', 'SPEC.md', ...readdirSync(join(root, 'docs')).filter(n => n.endsWith('.md')).sort().map(n => 'docs/' + n)];

// The dependencies a snippet may name: a local contract `.name`, or a published one
// `'ADDRESS.name` (its .json beside it). The SIP traits need none: the compiler ships them (v0.15).
const depsFolder = join(here, 'docs', 'deps');
const known = [
  ...readdirSync(depsFolder).filter(n => n.endsWith('.clar')).map(n => ({name: n.slice(0, -5), path: join(depsFolder, n)})),
];
// A contract of the page brings the dependencies that its own text names.
function dependencies(text, page, seen = new Set()) {
  const out = [];
  for (const dep of [...known, ...page]) {
    const local = dep.name.includes('.') ? null : dep.name;
    const written = local
      ? new RegExp(`(^|[^\\w'])\\.(${local}|${local.replace(/-/g, '_')})\\b`, 'm')
      : new RegExp(`'${dep.name.replace(/\./g, '\\.')}\\b`);
    if (!written.test(text) || seen.has(dep.name)) continue;
    seen.add(dep.name);
    out.push('--dep', `${dep.name}=${dep.path}`);
    if (dep.text) out.push(...dependencies(dep.text, page, seen));
  }
  return out;
}

// The fenced blocks of a page: info string, words after it, text, line.
function blocks(text) {
  const out = [];
  const lines = text.split('\n');
  let previous = 0;
  for (let i = 0; i < lines.length; i++) {
    const hidden = lines[i].match(/^<!-- lucid (program|file) (\S+\.luc)(?: without=(\S+))?$/);
    if (hidden) {
      let j = i + 1;
      while (lines[j] !== '-->') j++;
      const text = lines.slice(i + 1, j).join('\n') + '\n';
      out.push(hidden[1] === 'program'
        ? {info: 'lucid', kind: '', attributes: {}, context: '', hidden: hidden[2], without: hidden[3], gap: 0, text, line: i + 1}
        : {info: 'lucid', kind: 'file', attributes: {}, context: '', replaces: hidden[2], gap: 0, text, line: i + 1});
      previous = j + 1;
      i = j;
      continue;
    }
    const open = lines[i].match(/^```(\S*)\s*(.*)$/);
    if (!open) continue;
    let j = i + 1;
    while (!lines[j].startsWith('```')) j++;
    const words = open[2].split(/\s+/).filter(Boolean);
    const attributes = Object.fromEntries(words.filter(w => w.includes('=')).map(w => w.split('=')));
    const context = (lines[i - 1] ?? '').match(/^<!-- lucid context: (.*) -->$/)?.[1] ?? '';
    // The lines of text between the previous block and this one.
    const gap = lines.slice(previous, i).filter(l => l.trim() !== '' && !l.startsWith('<!--')).length;
    out.push({info: open[1], kind: words.find(w => !w.includes('=')) ?? '', attributes, context, gap, text: lines.slice(i + 1, j).join('\n') + '\n', line: i + 1});
    previous = j + 1;
    i = j;
  }
  return out;
}
// The block that shows the output of `b`: the next one, at most two lines of text between them.
const output = (b, next) => next && next.gap <= 2 && (next.info === 'clarity' || next.info === 'markdown'
  || (next.info === 'text' && diagnostic(next.text)) || (next.info === 'json' && json(next.text))) ? next : null;
const diagnostic = text => /^(\S+\.luc:\d+:\d+: |lucidc: error: )/.test(text);
const json = text => text.startsWith('{"schema":1,');
// The top-level forms of a Clarity text, as written.
function forms(text) {
  const out = [];
  let depth = 0, start = -1, string = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (string) { if (c === '\\') i++; else if (c === '"') string = false; continue; }
    if (c === '"') string = true;
    else if (c === ';' && text[i + 1] === ';') { while (i < text.length && text[i] !== '\n') i++; }
    else if (c === '(') { if (depth++ === 0) start = i; }
    else if (c === ')' && --depth === 0) out.push(text.slice(start, i + 1));
  }
  return out;
}

const counts = {programs: 0, refused: 0, hidden: 0, files: 0, forms: 0, diagnostics: 0, references: 0, fragments: 0, formatted: 0, skipped: {}};
// A program that holds its contract or its imports, as opposed to declarations to wrap.
const whole = text => /^(@\S+\s+)*contract\s/m.test(text) || /^import\s/m.test(text);
// The text of `contract Snippet { … }` formatted, without its first and last lines and one level
// of indentation.
function unwrapped(text) {
  const lines = text.split('\n');
  assert.equal(lines.shift(), 'contract Snippet {');
  assert.deepEqual(lines.splice(-2), ['}', '']);
  return lines.map(l => l.startsWith('    ') ? l.slice(4) : l).join('\n') + '\n';
}
const skip = (why, page, b) => {
  counts.skipped[why] = (counts.skipped[why] ?? 0) + 1;
  if (list) console.log(`${page}:${b.line} skipped: ${why}`);
};
const failures = [];
try {
  for (const page of pages) {
    const workspace = join(temporary, page.replace(/\W/g, '_'));
    mkdirSync(workspace, {recursive: true});
    const all = blocks(readFileSync(join(root, page), 'utf8'));
    const used = new Set();
    // The diagnostics of the hidden programs before the next one, which shows them all.
    let pending = '';
    // The contracts of the page given with `file=`, by deployment name; its files without
    // `contract`, by path.
    const contracts = [], modules = [];
    // The files of the page are written first: any snippet of the page may import them, and
    // name its contracts.
    for (const b of all.filter(b => b.info === 'lucid' && b.attributes.file)) {
      const path = join(workspace, b.attributes.file);
      mkdirSync(dirname(path), {recursive: true});
      writeFileSync(path, b.text);
      const label = b.text.match(/^(?:@\S+\s+)*contract\s+(\w+)/m)?.[1];
      if (label) contracts.push({name: label.replace(/(?<!^)([A-Z])/g, '-$1').toLowerCase(), path: b.attributes.file, text: b.text});
      else modules.push({path: b.attributes.file, text: b.text});
    }
    // A text followed by those of the modules of the page that it imports, theirs included.
    const reading = (text, seen = new Set()) => {
      let out = text;
      for (const m of modules) {
        const file = m.path.split('/').pop();
        if (seen.has(m.path) || !new RegExp(`from "[^"]*\\b${file.replace(/\./g, '\\.')}"`).test(text)) continue;
        seen.add(m.path);
        out += '\n' + reading(m.text, seen);
      }
      return out;
    };
    for (const [index, b] of all.entries()) {
      if (used.has(index)) continue;
      const where = `${page}:${b.line}`;
      if (b.info !== 'lucid') {
        if (b.info === 'clarity') skip('Clarity with no Lucid program before it', page, b);
        else if (b.info === 'text' && b.text.trim().split('\n').every(l => l.startsWith('lucidc: error: '))) skip('error of the command line or the manifest', page, b);
        else if ((b.info === 'text' && diagnostic(b.text)) || (b.info === 'json' && json(b.text))) skip('diagnostic with no Lucid program before it', page, b);
        else if (b.info === 'text') skip('text: grammar, transcript or plain text', page, b);
        else skip(`${b.info || 'unlabelled'} block: commands or data`, page, b);
        continue;
      }
      if (b.kind === 'file') {
        writeFileSync(join(workspace, b.replaces), b.text);
        counts.files++;
        if (list) console.log(`${where} file ${b.replaces}, not shown whole`);
        continue;
      }
      if (b.kind === 'fragment') {
        counts.fragments++;
        if (list) console.log(`${where} fragment`);
        const next = output(b, all[index + 1]);
        if (next) {
          used.add(index + 1);
          skip(`${{clarity: 'Clarity', markdown: 'reference'}[next.info] ?? 'diagnostic'} of a fragment`, page, next);
        }
        continue;
      }
      if (b.kind === 'unformatted') {
        const next = all[index + 1];
        if (!next || next.info !== 'lucid' || !['', 'fragment'].includes(next.kind) || next.gap > 2) {
          failures.push(`${where}: a \`lucid unformatted\` block is followed by its text formatted, in a \`lucid\` block`);
          continue;
        }
        if (programs) continue;
        const run = spawnSync(compiler, ['fmt', '-'], {input: whole(b.text) ? b.text : `contract Snippet {\n${b.text}}\n`, encoding: 'utf8'});
        counts.formatted++;
        if (list) console.log(`${where} unformatted, formatted at line ${next.line}`);
        if (run.status !== 0) {
          failures.push(`${where}: \`lucidc fmt\` refuses it:\n${run.stderr}`);
          continue;
        }
        const formatted = whole(b.text) ? run.stdout : unwrapped(run.stdout);
        if (formatted !== next.text) failures.push(`${where}: the block of line ${next.line} is not its text formatted:\n--- shown:\n${next.text}--- formatted:\n${formatted}`);
        continue;
      }
      assert.ok(['', 'error'].includes(b.kind), `${where}: unknown kind \`${b.kind}\` (lucid, lucid error, lucid fragment, lucid unformatted, lucid file=PATH)`);
      const chained = b.hidden && all[index + 1]?.hidden;
      const shown = chained ? null : output(b, all[index + 1]);
      if (shown) used.add(index + 1);
      const file = b.attributes.file;
      const library = file && !/^(@\S+\s+)*contract\s/m.test(b.text);
      // A test file (v0.20): built with its contract, in a project of the page's files.
      const label = b.text.match(/^(?:\/\/\/.*\n)*test\s+(\w+)\s*\{/m)?.[1];
      if (label) {
        assert.ok(file, `${where}: a test file is a file of the page, \`lucid file=PATH\``);
        if (programs) continue;
        const contract = contracts.find(c => c.text.match(/^(?:@\S+\s+)*contract\s+(\w+)/m)?.[1] === label);
        assert.ok(contract, `${where}: the page shows no contract \`${label}\` with \`file=\``);
        const manifest = join(workspace, 'lucid.json');
        writeFileSync(manifest, JSON.stringify({contracts: [{name: contract.name, source: contract.path, tests: [file]}]}));
        const built = spawnSync(compiler, ['build', '--deny-warnings', '--clarinet', clarinet], {cwd: workspace, encoding: 'utf8'});
        rmSync(manifest);
        counts.programs++;
        if (list) console.log(`${where} test file ${file}${shown ? ' + ' + shown.info : ''}`);
        if (built.status !== 0) { failures.push(`${where}: the project does not build:\n${built.stderr}`); continue; }
        const simnet = readFileSync(join(dirname(built.stdout.trim()), 'contracts', contract.name + '.clar'), 'utf8');
        rmSync(join(workspace, 'build'), {recursive: true, force: true});
        assert.ok(!shown || shown.info === 'clarity', `${where}: a test file is followed by its Clarity only`);
        for (const form of shown ? forms(shown.text) : []) {
          counts.forms++;
          if (!simnet.includes(form)) failures.push(`${where}: this form of the Clarity block (line ${shown.line}) is not in the copy of build/:\n${form}\n--- produced:\n${simnet}`);
        }
        continue;
      }
      if (file) {
        if (library) {
          counts.files++;
          if (list) console.log(`${where} file ${file}`);
          assert.ok(!shown, `${where}: a file without \`contract\` is not compiled alone`);
          continue;
        }
      }
      const named = !shown ? null : shown.info === 'text' ? shown.text.match(/^(\S+\.luc):\d+:\d+: /)?.[1]
        : shown.info === 'json' ? shown.text.match(/"file":"([^"\/]+\.luc)"/)?.[1]
        : shown.info === 'markdown' ? shown.text.match(/^`contract \w+` in `([^`\/]+\.luc)`/m)?.[1] : null;
      const name = file ?? b.hidden ?? named ?? 'Snippet.luc';
      const complete = Boolean(b.hidden) || whole(b.text);
      if (!complete) assert.ok(!named, `${where}: a diagnostic is compared for a whole program only`);
      assert.ok(!b.context || !complete, `${where}: a context is given to a snippet without \`contract\``);
      if (!file) writeFileSync(join(workspace, name), complete ? b.text : `contract Snippet { ${b.context}\n${b.text}}\n`);
      const others = contracts.filter(c => c.path !== name && c.name !== b.without);
      const format = shown?.info === 'json' ? ['--message-format', 'json'] : [];
      const mode = b.attributes['doc-comments'];
      const emission = mode ? ['--doc-comments', mode] : [];
      if (programs) {
        const program = {where, name, refused: b.kind === 'error', args: [...emission, ...dependencies(reading(b.text), others)], files: snapshot(workspace)};
        console.log(JSON.stringify(program));
        continue;
      }
      const run = spawnSync(compiler, [name, '--clarinet', clarinet, ...format, ...emission, ...dependencies(reading(b.text), others)], {cwd: workspace, encoding: 'utf8'});
      const problem = message => failures.push(`${where}: ${message}`);
      if (b.hidden) counts.hidden++;
      if (b.kind === 'error') {
        counts.refused++;
        if (run.status !== 1) problem(`expected a refusal, the program compiles\n${run.stderr}`);
      } else if (b.hidden) {
        // Errors or warnings: the comparison of the diagnostics decides.
      } else {
        counts.programs++;
        if (run.status !== 0) { problem(`does not compile:\n${run.stderr}`); continue; }
      }
      if (list) console.log(`${where} ${b.kind || 'program'} ${name}${shown ? ' + ' + shown.info : ''}`);
      // A program shown with its Clarity, or alone, compiles without a warning: a warning it
      // gives is shown in a block of diagnostics.
      if (b.kind !== 'error' && !b.hidden && shown?.info !== 'text' && shown?.info !== 'json' && run.stderr !== '') {
        problem(`warnings that the page does not show:\n${run.stderr}`);
      }
      if (shown && shown.info === 'clarity' && mode) {
        counts.forms++;
        if (!run.stdout.includes(shown.text)) problem(`the Clarity block (line ${shown.line}) is not in the Clarity produced with --doc-comments ${mode}:\n${shown.text}--- produced:\n${run.stdout}`);
      } else if (shown && shown.info === 'clarity') {
        for (const form of forms(shown.text)) {
          counts.forms++;
          if (!run.stdout.includes(form)) problem(`this form of the Clarity block (line ${shown.line}) is not in the Clarity produced:\n${form}\n--- produced:\n${run.stdout}`);
        }
      } else if (shown && shown.info === 'markdown') {
        counts.references++;
        const doc = spawnSync(compiler, ['doc', name, ...dependencies(reading(b.text), others)], {cwd: workspace, encoding: 'utf8'});
        if (doc.status !== 0 || doc.stdout !== shown.text) problem(`the reference (line ${shown.line}) is not what \`lucidc doc\` writes:\n--- shown:\n${shown.text}--- produced:\n${doc.stdout}${doc.stderr}`);
      } else if (shown) {
        counts.diagnostics++;
        const produced = pending + run.stderr;
        pending = '';
        if (produced.trimEnd() !== shown.text.trimEnd()) problem(`the diagnostics (line ${shown.line}) differ:\n--- shown:\n${shown.text}--- produced:\n${produced}`);
      } else if (chained) {
        pending += run.stderr.endsWith('\n') ? run.stderr : run.stderr + '\n';
      } else if (b.hidden) {
        problem('a hidden program is followed by the diagnostics it gives');
      }
    }
  }
  if (programs) process.exit(0);
  if (failures.length) {
    console.error(failures.join('\n\n'));
    process.exit(1);
  }
  const skipped = Object.entries(counts.skipped).map(([why, n]) => `${n} ${why}`).join(', ');
  console.log(`docs: ${pages.length} pages · ${counts.programs} programs compiled, ${counts.refused} refused as shown, ` +
    `${counts.hidden} not shown (their diagnostics are), ${counts.files} files imported · ` +
    `${counts.forms} Clarity forms, ${counts.diagnostics} diagnostics and ${counts.references} references compared exactly · ` +
    `${counts.fragments} fragments · ${counts.formatted} formatted as shown · not checked: ${skipped}`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
