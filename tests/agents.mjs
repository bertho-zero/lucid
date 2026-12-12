// What an agent is given beside `lucidc mcp` (v0.22, step 22j), kept in step with the compiler:
// - the AGENTS.md of `lucidc new`: `lucidc docs read` takes a diagnostic's `url`, as it says;
// - the plugin for Claude Code, editors/claude-code, and its marketplace, .claude-plugin/: its
//   version that of lucidc (Cargo.toml); its skill, editors/claude-code/skills/lucid/SKILL.md,
//   its front matter then the AGENTS.md that `lucidc new` writes, byte for byte; its MCP server
//   and its language server, run as .mcp.json and .lsp.json say, answering their `initialize`;
// - the MCP Bundle of a release, staged by editors/mcpb/bundle.mjs from this lucidc: its manifest
//   at the version of lucidc, with the tools of `lucidc mcp`, its server run as the manifest says;
//   and the server.json of the MCP Registry for it.
//
// `node tests/agents.mjs --write` rewrites the skill from the AGENTS.md of `lucidc new`, when the
// documentation or the instructions change.
import assert from 'node:assert/strict';
import {spawn, spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFileSync, statSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';
import {BUNDLE, manifest, REGISTRY_NAME, server, VERSION} from '../editors/mcpb/bundle.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const temporary = temporaryFolder('lucid-agents-');
const json = path => JSON.parse(readFileSync(join(root, path), 'utf8'));
const plugin = 'editors/claude-code';
const table = json('src/tools.json');
const mcpTools = table.tools.filter(t => t.hosts.includes('mcp'));

// The version of lucidc, in the plugin's manifest and nowhere else among its files.
const cargo = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version = "([^"]+)"/m)[1];
assert.equal(VERSION, cargo);
assert.equal(spawnSync(compiler, ['--version'], {encoding: 'utf8'}).stdout.trim(), `lucidc ${cargo}`, 'build lucidc again');
const pluginJson = json(`${plugin}/.claude-plugin/plugin.json`);
assert.equal(pluginJson.version, cargo, `${plugin}/.claude-plugin/plugin.json: the version of lucidc`);
const marketplace = json('.claude-plugin/marketplace.json');
assert.deepEqual(marketplace.plugins.map(p => [p.name, p.source]), [[pluginJson.name, `./${plugin}`]]);
assert.ok(marketplace.plugins.every(p => !('version' in p)), 'the version is the plugin manifest\'s');

// The skill: its front matter, then what `lucidc new` writes in AGENTS.md.
const created = spawnSync(compiler, ['new', 'p'], {cwd: temporary, encoding: 'utf8'});
assert.equal(created.status, 0, created.stderr);
const agents = readFileSync(join(temporary, 'p', 'AGENTS.md'), 'utf8');
const skillPath = join(root, plugin, 'skills/lucid/SKILL.md');
const skill = readFileSync(skillPath, 'utf8');
const [, front, body] = skill.match(/^---\n([\s\S]*?)\n---\n\n([\s\S]*)$/) ?? [];
assert.ok(front, 'SKILL.md opens with its front matter');
assert.deepEqual(front.split('\n').map(l => l.split(':')[0]), ['name', 'description']);
assert.match(front, /^name: lucid$/m);
const description = JSON.parse(front.match(/^description: (".*")$/m)[1]);
assert.ok(description.length <= 1024, `the description of the skill: ${description.length} characters`);
if (process.argv.includes('--write')) {
  writeFileSync(skillPath, `---\n${front}\n---\n\n${agents}`);
} else {
  assert.equal(body, agents, `${plugin}/skills/lucid/SKILL.md is not the AGENTS.md of lucidc new: node tests/agents.mjs --write`);
}

// The command that AGENTS.md gives for a diagnostic's `url`: `lucidc docs read` takes it as the
// id of its section.
{
  const url = 'https://bertho-zero.github.io/lucid/docs/warnings/#unused-binding';
  assert.ok(agents.includes('`--message-format json` gives each diagnostic with its `url`, which `lucidc docs read` takes.'));
  const read = spawnSync(compiler, ['docs', 'read', url, '--message-format', 'json'], {encoding: 'utf8'});
  assert.equal(read.status, 0, read.stderr);
  assert.equal(JSON.parse(read.stdout).id, 'warnings#unused-binding');
}

// A server of the Model Context Protocol, started as `config` says (`lucidc` is this compiler),
// given `initialize` then `tools/list`: the names of its tools.
async function mcp(config, replace = c => c) {
  const command = config.command === 'lucidc' ? compiler : replace(config.command);
  const child = spawn(command, config.args.map(replace), {stdio: ['pipe', 'pipe', 'inherit']});
  child.stdin.end([
    {jsonrpc: '2.0', id: 1, method: 'initialize', params: {protocolVersion: '2025-06-18', capabilities: {}, clientInfo: {name: 'tests/agents.mjs', version: '1'}}},
    {jsonrpc: '2.0', method: 'notifications/initialized'},
    {jsonrpc: '2.0', id: 2, method: 'tools/list'},
  ].map(m => JSON.stringify(m) + '\n').join(''));
  let out = '';
  for await (const chunk of child.stdout) out += chunk;
  const [init, list] = out.trim().split('\n').map(l => JSON.parse(l));
  assert.equal(init.result.serverInfo.version, cargo);
  return list.result.tools.map(t => t.name);
}
const names = mcpTools.map(t => t.name);
const servers = json(`${plugin}/.mcp.json`).mcpServers;
assert.deepEqual(Object.keys(servers), ['lucid']);
assert.deepEqual(servers.lucid, {command: 'lucidc', args: ['mcp']});
assert.deepEqual(await mcp(servers.lucid), names);

// The language server, for .luc files: `initialize` answered with its capabilities, then shut down.
const lsp = json(`${plugin}/.lsp.json`);
assert.deepEqual(lsp, {lucid: {command: 'lucidc', args: ['lsp'], extensionToLanguage: {'.luc': 'lucid'}}});
{
  const frame = m => { const text = JSON.stringify(m); return `Content-Length: ${Buffer.byteLength(text)}\r\n\r\n${text}`; };
  const child = spawn(compiler, lsp.lucid.args, {cwd: temporary, stdio: ['pipe', 'pipe', 'inherit']});
  child.stdin.end([
    {jsonrpc: '2.0', id: 1, method: 'initialize', params: {processId: null, rootUri: null, capabilities: {}}},
    {jsonrpc: '2.0', method: 'initialized', params: {}},
    {jsonrpc: '2.0', id: 2, method: 'shutdown'},
    {jsonrpc: '2.0', method: 'exit'},
  ].map(frame).join(''));
  let out = '';
  for await (const chunk of child.stdout) out += chunk;
  const messages = out.split(/Content-Length: \d+\r\n\r\n/).filter(Boolean).map(m => JSON.parse(m));
  const init = messages.find(m => m.id === 1);
  assert.equal(init.result.serverInfo.name, 'lucidc');
  assert.ok(init.result.capabilities.textDocumentSync, 'the language server syncs documents');
  assert.ok(messages.some(m => m.id === 2), 'the language server answers shutdown');
}

// The bundle: its manifest, staged with this lucidc, and the server it runs.
const stage = join(temporary, 'bundle');
const staged = spawnSync(process.execPath, [join(root, 'editors/mcpb/bundle.mjs'), 'stage', stage, compiler], {encoding: 'utf8'});
assert.equal(staged.status, 0, staged.stderr);
const bundled = JSON.parse(readFileSync(join(stage, 'manifest.json'), 'utf8'));
assert.deepEqual(bundled, manifest());
assert.equal(bundled.version, cargo);
assert.deepEqual(bundled.tools, mcpTools.map(t => ({name: t.name, description: t.description})));
assert.equal(bundled.server.type, 'binary');
assert.ok(statSync(join(stage, bundled.server.entry_point)).mode & 0o100, 'the server of the bundle is executable');
for (const file of [bundled.icon, 'LICENSE-MIT', 'LICENSE-APACHE']) assert.ok(statSync(join(stage, file)).isFile(), file);
assert.deepEqual(await mcp(bundled.server.mcp_config, s => s.replace('${__dirname}', stage)), names);

// Its entry of the MCP Registry, for a file standing for the bundle attached to the release.
const file = join(temporary, BUNDLE);
writeFileSync(file, 'a bundle');
const entry = server(file, `v${cargo}`);
assert.equal(entry.name, REGISTRY_NAME);
assert.equal(entry.version, cargo);
assert.ok(entry.description.length <= 100, 'the registry takes 100 characters');
assert.deepEqual(entry.packages, [{
  registryType: 'mcpb',
  identifier: `https://github.com/bertho-zero/lucid/releases/download/v${cargo}/${BUNDLE}`,
  version: cargo,
  fileSha256: createHash('sha256').update('a bundle').digest('hex'),
  transport: {type: 'stdio'},
}]);
assert.match(entry.packages[0].identifier, /mcp/, 'the registry takes a bundle whose address holds `mcp`');
assert.throws(() => server(file, 'v0.0.1'), /is not the version of Cargo.toml/);

console.log(`agents: the plugin at ${cargo}, its skill the AGENTS.md of lucidc new (${Buffer.byteLength(agents)} bytes), its MCP server (${names.length} tools) and its language server started as it says · the bundle's manifest at ${cargo} with the ${bundled.tools.length} tools, its server started as it says · its server.json`);
