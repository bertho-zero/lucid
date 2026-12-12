// The tools that every page of the site gives an agent that reads WebMCP (step 22i): those of the
// table for the site (src/tools.json, host `web`), as the compiler for WebAssembly defines them,
// written at the build (lib/agents.mjs). A page loads nothing to register them. The first call of a
// tool that the compiler runs loads it (./compiler.js), and the first of the documentation's loads
// `docs-index.json` too, once each; the playground's link is written here, as the playground writes
// its own (../playground/link.js).
import site from '../generated/webmcp-site.json';
import { allowed, editsHash, LINK_LIMIT } from '../playground/link.js';
import { registerTools } from './register.js';

const base = import.meta.env.BASE_URL.replace(/\/?$/, '/');
const list = paths => paths.map(p => `\`${p}\``).join(', ');

// `lucid_playground_link`: the files given as the changes of a link to the empty project, those of
// the empty project that they lack deleted, which the playground opens as a new project.
async function link({ files, file }) {
  if (!files || typeof files !== 'object' || Array.isArray(files)) return { error: '`files` is an object of texts by path: `{"lucid.json": "…", "src/Token.luc": "…"}`' };
  const paths = Object.keys(files);
  const wrong = paths.find(p => !allowed(p));
  if (wrong !== undefined) return { error: `\`${wrong}\` is not a path that the playground takes: write it from the folder of lucid.json, without \`./\` or \`..\`, for a .luc, .clar, .json or .md, as \`src/Token.luc\`` };
  const empty = paths.find(p => typeof files[p] !== 'string');
  if (empty !== undefined) return { error: `\`files\` gives no text for \`${empty}\`: each value is the text of its file` };
  if (!('lucid.json' in files)) return { error: '`files` has no lucid.json: add one that lists the contracts, as `{"contracts": [{"name": "token", "source": "src/Token.luc"}]}`' };
  if (file !== undefined && !paths.includes(file)) return { error: `\`file\` is one of the paths of \`files\`: ${list(paths)}` };
  const changes = { ...files };
  for (const p of site.empty.paths) if (!(p in files)) changes[p] = null;
  const hash = await editsHash(site.empty.key, changes, file);
  if (hash.length > LINK_LIMIT) return { error: `the link would be ${hash.length.toLocaleString('en')} characters, more than ${LINK_LIMIT.toLocaleString('en')}: give fewer or shorter files, or give the user the files to paste into the playground` };
  return { url: new URL(`${base}playground/${hash}`, location.origin).href, length: hash.length };
}

async function run(name, input, signal) {
  if (name === 'lucid_playground_link') return link(input);
  const { compiler, documented } = await import('./compiler.js');
  const lucidc = await (name.startsWith('lucid_docs_') ? documented() : compiler());
  if (signal?.aborted) throw signal.reason;
  const out = lucidc.call({ name, arguments: input });
  return out.error !== undefined ? { error: out.error } : out.result;
}

registerTools(site.tools, run, site.page);
