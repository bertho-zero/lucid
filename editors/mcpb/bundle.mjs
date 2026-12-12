// The MCP Bundle of `lucidc mcp` (v0.22, step 22j), `lucid.mcpb`, for Claude Desktop and the MCP
// Registry: a zip of a manifest.json and of lucidc, which the client extracts and runs as `lucidc
// mcp`, with nothing else installed. The manifest follows the MCPB specification, manifest_version
// 0.3, a server of type `binary`; its version is that of lucidc (Cargo.toml), and its tools those
// of `lucidc mcp` in src/tools.json, by name and description, so that neither is written twice.
// One bundle for macOS, which the client runs on Apple silicon and on Intel: lucidc is the
// universal binary of the two release builds, which the job `bundle` of
// .github/workflows/extension.yml makes with `lipo`.
//
//   node editors/mcpb/bundle.mjs stage DIR LUCIDC [ARCHIVE_DIR]
//     writes into DIR, new or empty, manifest.json, server/lucidc (a copy of LUCIDC, whose
//     `--version` must be that of Cargo.toml), the icon, and the licences: Lucid's, and those of
//     the crates compiled in, licences.json and licences/, from ARCHIVE_DIR, the content of the
//     archive of a release. `mcpb pack DIR lucid.mcpb` then packs it.
//   node editors/mcpb/bundle.mjs server BUNDLE TAG
//     prints the server.json of the MCP Registry for the bundle attached to the release TAG,
//     with its SHA-256; the maintainer publishes it with mcp-publisher (CONTRIBUTING.md).
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const read = path => readFileSync(join(root, path), 'utf8');
export const VERSION = read('Cargo.toml').match(/^version = "([^"]+)"/m)[1];
const REPOSITORY = 'https://github.com/bertho-zero/lucid';
const SITE = 'https://bertho-zero.github.io/lucid/';
// The name of the server in the MCP Registry, verified through the GitHub account that owns the
// repository; the bundle's file, whose address must contain `mcp`, as its extension does.
export const REGISTRY_NAME = 'io.github.bertho-zero/lucid';
export const BUNDLE = 'lucid.mcpb';
// At most 100 characters, as the registry takes it.
const DESCRIPTION = 'The documentation and the checks of Lucid, for an agent writing Stacks smart contracts in it.';

export function manifest() {
  const table = JSON.parse(read('src/tools.json'));
  const tools = table.tools.filter(t => t.hosts.includes('mcp')).map(t => ({ name: t.name, description: t.description }));
  return {
    manifest_version: '0.3',
    name: 'lucid',
    display_name: 'Lucid',
    version: VERSION,
    description: DESCRIPTION,
    long_description: `\`lucidc mcp\`, the server of the Model Context Protocol of lucidc ${VERSION}: the documentation of this version searched and read, a project or a contract checked as \`lucidc check\` checks it, with Clarinet 4.3.0 when it is in the \`PATH\`, a source formatted, a Clarity contract converted to Lucid, a project started from a template, and its properties run with Rendezvous.`,
    author: { name: 'bertho-zero', url: 'https://github.com/bertho-zero' },
    repository: { type: 'git', url: `${REPOSITORY}.git` },
    homepage: SITE,
    documentation: `${SITE}docs/agents/`,
    support: `${REPOSITORY}/issues`,
    icon: 'icon.png',
    license: 'MIT OR Apache-2.0',
    keywords: ['lucid', 'clarity', 'stacks', 'smart-contracts'],
    server: {
      type: 'binary',
      entry_point: 'server/lucidc',
      mcp_config: { command: '${__dirname}/server/lucidc', args: ['mcp'], env: {} },
    },
    tools,
    compatibility: { platforms: ['darwin'] },
  };
}

function stage(dir, lucidc, archive) {
  if (!dir || !lucidc) throw new Error('bundle.mjs stage DIR LUCIDC [ARCHIVE_DIR]');
  if (existsSync(dir) && readdirSync(dir).length > 0) throw new Error(`bundle.mjs: ${dir} is not empty`);
  const version = execFileSync(lucidc, ['--version'], { encoding: 'utf8' }).trim();
  if (version !== `lucidc ${VERSION}`) throw new Error(`bundle.mjs: ${lucidc} is ${version}, Cargo.toml says ${VERSION}`);
  mkdirSync(join(dir, 'server'), { recursive: true });
  copyFileSync(lucidc, join(dir, 'server/lucidc'));
  chmodSync(join(dir, 'server/lucidc'), 0o755);
  copyFileSync(join(root, 'editors/vscode/images/icon.png'), join(dir, 'icon.png'));
  for (const file of ['LICENSE-MIT', 'LICENSE-APACHE']) copyFileSync(join(root, file), join(dir, file));
  if (archive) {
    copyFileSync(join(archive, 'licences.json'), join(dir, 'licences.json'));
    cpSync(join(archive, 'licences'), join(dir, 'licences'), { recursive: true });
  }
  writeFileSync(join(dir, 'manifest.json'), JSON.stringify(manifest(), null, 2) + '\n');
}

export function server(bundle, tag) {
  if (!bundle || !tag) throw new Error('bundle.mjs server BUNDLE TAG');
  if (tag !== `v${VERSION}`) throw new Error(`bundle.mjs: the tag ${tag} is not the version of Cargo.toml, v${VERSION}`);
  return {
    $schema: 'https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json',
    name: REGISTRY_NAME,
    title: 'Lucid',
    description: DESCRIPTION,
    version: VERSION,
    websiteUrl: `${SITE}docs/agents/`,
    repository: { url: REPOSITORY, source: 'github' },
    packages: [{
      registryType: 'mcpb',
      identifier: `${REPOSITORY}/releases/download/${tag}/${BUNDLE}`,
      version: VERSION,
      fileSha256: createHash('sha256').update(readFileSync(bundle)).digest('hex'),
      transport: { type: 'stdio' },
    }],
  };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [command, ...args] = process.argv.slice(2);
  if (command === 'stage') stage(...args);
  else if (command === 'server') process.stdout.write(JSON.stringify(server(...args), null, 2) + '\n');
  else throw new Error('bundle.mjs stage DIR LUCIDC [ARCHIVE_DIR] | bundle.mjs server BUNDLE TAG');
}
