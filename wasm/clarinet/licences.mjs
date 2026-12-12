// The licences of Clarinet's check for the playground, written beside the module by build.sh: from
// the output of `cargo metadata` on its standard input, the crates that the module holds (the
// dependencies of its crate for wasm32-unknown-unknown, without those that only run at the build,
// procedural macros and build scripts), each with its licence and the texts of its licence copied
// from its source, into OUT/licences.json and OUT/licences/. A crate of Clarinet or stacks-core
// keeps its licence at the root of its repository, and this crate at the root of Lucid's: a text
// is looked for from the folder of the crate up to there. The site lists them (site/lib/licences.mjs).
// The same for lucidc, in the archive of each binary of a release (.github/workflows/extension.yml,
// job `binaries`): the crates of `cargo metadata --filter-platform` for its target, lucidc's own
// licence at the root of the repository.
//
// Usage: cargo metadata --format-version 1 … | node wasm/clarinet/licences.mjs OUT
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, sep } from 'node:path';

const out = process.argv[2];
if (!out || !existsSync(out)) throw new Error('licences.mjs: give the folder of the module');
const metadata = JSON.parse(readFileSync(0, 'utf8'));
const packages = new Map(metadata.packages.map(p => [p.id, p]));
const nodes = new Map(metadata.resolve.nodes.map(n => [n.id, n]));

// The crates in the module: from the root, the dependencies of the normal kind, but procedural
// macros, which run in the compiler.
const held = [];
(function visit(id) {
  if (held.includes(id)) return;
  held.push(id);
  for (const dep of nodes.get(id).deps) {
    if (!dep.dep_kinds.some(k => k.kind === null)) continue;
    if (packages.get(dep.pkg).targets.some(t => t.kind.includes('proc-macro'))) continue;
    visit(dep.pkg);
  }
})(metadata.resolve.root);

// The upstream repository and commit of a crate fetched with git: `git+URL?rev=…#COMMIT`.
const gitOf = source => {
  const match = /^git\+([^?#]+)(?:\?[^#]*)?#([0-9a-f]{40})$/.exec(source ?? '');
  return match && { url: match[1].replace(/\.git$/, ''), commit: match[2] };
};
// How far up from a crate its licence is looked for: its folder for a crate of crates.io, the
// checkout of its repository for a crate of git (~/.cargo/git/checkouts/NAME-HASH/REV), the
// repository of Lucid for this crate.
function top(pkg, dir) {
  if (pkg.source?.startsWith('git+')) {
    const parts = dir.split(sep);
    const at = parts.lastIndexOf('checkouts');
    return at >= 0 ? parts.slice(0, at + 3).join(sep) : dir;
  }
  if (pkg.source === null) return dirname(dirname(metadata.workspace_root));
  return dir;
}
const isLicence = name => /^(licen[cs]e|unlicense|copying|copyright|notice)([-_.][\w.-]*)?$/i.test(name);
mkdirSync(join(out, 'licences'), { recursive: true });
const crates = held.map(id => {
  const pkg = packages.get(id);
  const dir = dirname(pkg.manifest_path);
  const stop = top(pkg, dir);
  let texts = [];
  for (let at = dir; ; at = dirname(at)) {
    texts = readdirSync(at).filter(f => isLicence(f) && statSync(join(at, f)).isFile()).map(f => join(at, f));
    if (texts.length || at === stop || dirname(at) === at) break;
  }
  const folder = `${pkg.name}-${pkg.version}`;
  if (texts.length) mkdirSync(join(out, 'licences', folder), { recursive: true });
  const files = texts.map(text => {
    copyFileSync(text, join(out, 'licences', folder, basename(text)));
    return `licences/${folder}/${basename(text)}`;
  });
  const git = gitOf(pkg.source);
  const home = git ? `${git.url}/tree/${git.commit}` : pkg.source === null ? null
    : pkg.repository?.replace(/\.git$/, '') ?? `https://crates.io/crates/${pkg.name}/${pkg.version}`;
  return { name: pkg.name, version: pkg.version, license: pkg.license, home, files };
});
const root = packages.get(metadata.resolve.root);
for (const c of crates) {
  if (!c.license && !c.files.length) throw new Error(`licences.mjs: ${c.name} ${c.version} declares no licence and has no licence text`);
}
// The upstream commits of the crates fetched with git: Clarinet's and stacks-core's.
const upstream = [...new Map(held.map(id => gitOf(packages.get(id).source)).filter(Boolean).map(g => [g.url, g])).values()];
writeFileSync(join(out, 'licences.json'), JSON.stringify({ name: root.name, version: root.version, upstream, crates }, null, 1) + '\n');
console.log(`${crates.length} crates, ${crates.reduce((n, c) => n + c.files.length, 0)} licence texts, in ${join(out, 'licences.json')}`);
