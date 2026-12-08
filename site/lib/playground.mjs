// What the playground needs, prepared by lib/sync.mjs at each build into src/generated/: the
// compiler for WebAssembly (wasm/build.sh), and one JSON file with the examples as lucid.json
// deploys them, the files they import, the SIP traits that Clarinet needs beside them, and the
// grammars and themes of the site's code blocks, which Shiki uses in the page.
import { copyFileSync, existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, posix, relative } from 'node:path';
import { EXAMPLE_GROUPS, kebab } from './curation.mjs';
import { clarityGrammar, lucidDark, lucidGrammar, lucidLight } from './palette.mjs';
import { LUCID_WASM, REPO } from './paths.mjs';

const read = f => readFileSync(join(REPO, f), 'utf8');
const lucidFiles = dir => readdirSync(join(REPO, dir), { withFileTypes: true }).flatMap(e =>
  e.isDirectory() ? lucidFiles(join(dir, e.name)) : e.name.endsWith('.luc') ? [join(dir, e.name)] : []);

export function playgroundData() {
  const manifest = JSON.parse(read('lucid.json'));
  // Every source of examples/, by its path from that folder: the compiler reads what it imports.
  const files = Object.fromEntries(lucidFiles('examples').map(f => [relative('examples', f), read(f)]));
  const byName = new Map(manifest.contracts.map(c => [c.name, relative('examples', c.source)]));
  const examples = EXAMPLE_GROUPS.flatMap(([, names]) => names).map(name => {
    const file = `${name}.luc`;
    const contract = manifest.contracts.find(c => c.source === `examples/${file}`);
    if (!contract) throw new Error(`site: examples/${file} is not in lucid.json`);
    // The files it imports (`from "./path.luc"`), and theirs: the playground edits them beside it.
    const imports = [];
    const importsOf = source => {
      for (const [, path] of files[source].matchAll(/\bfrom\s+"(\.{1,2}\/[^"]+)"/g)) {
        const target = posix.normalize(posix.join(posix.dirname(source), path));
        if (!files[target]) throw new Error(`site: examples/${source} imports ${path}, which is not in examples/`);
        if (target === file || imports.includes(target)) continue;
        imports.push(target);
        importsOf(target);
      }
    };
    importsOf(file);
    // The contracts it imports by name (`from .name;`), and theirs, as `--dep NAME=FILE`: their
    // Clarity is shown, their source is not edited.
    const dependencies = [];
    const visit = source => {
      for (const [, called] of files[source].matchAll(/\bfrom\s+\.([\w-]+)\s*;/g)) {
        const dep = called.replace(/_/g, '-');
        if (!byName.has(dep)) throw new Error(`site: examples/${source} imports .${called}, which lucid.json does not deploy`);
        if (dep === contract.name || dependencies.some(d => d.name === dep)) continue;
        dependencies.push({ name: dep, file: byName.get(dep) });
        visit(byName.get(dep));
      }
    };
    visit(file);
    return { name, slug: kebab(name), contract: contract.name, file, imports, dependencies };
  });
  // The SIP traits that the examples implement or take, deployed at their mainnet address.
  const traitDir = join(REPO, 'src', 'traits');
  const traits = readdirSync(traitDir).filter(f => f.endsWith('.clar')).map(f => {
    const id = f.replace(/\.clar$/, '');
    const meta = JSON.parse(readFileSync(join(traitDir, `${id}.json`), 'utf8'));
    const version = Number(String(meta.clarity_version).replace(/^Clarity/, ''));
    const epoch = String(meta.epoch).replace(/^Epoch/, '').replace(/^(\d)(\d)$/, '$1.$2').replace(/^(\d)_(\d+)$/, '$1.$2');
    return { id, source: readFileSync(join(traitDir, f), 'utf8'), version, epoch };
  });
  return {
    version: manifest.lucidc,
    examples, files, traits,
    grammars: { lucid: lucidGrammar(), clarity: clarityGrammar() },
    themes: { light: lucidLight, dark: lucidDark },
  };
}

// The module of wasm/build.sh, copied beside the data; the build fails without it.
export function copyWasm(to) {
  if (!existsSync(LUCID_WASM)) throw new Error(`site: ${LUCID_WASM} not found: build it with wasm/build.sh (rustup target add wasm32-unknown-unknown), or set LUCID_WASM`);
  copyFileSync(LUCID_WASM, to);
}
