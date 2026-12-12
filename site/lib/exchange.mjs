// The exchange of the home between an agent and `lucidc mcp`: a search of the documentation, a
// contract checked, then checked again once fixed as the warning says. Nothing of the results is typed here: lib/sync.mjs
// runs the server at each build on the inputs below, as an agent's client speaks to it, and the page
// shows parts of each result, the rest marked `…` (`excerpt`). What the text of the home says of
// them is checked here, and a result that no longer says it fails the build. Its Clarinet is the
// one that `lucidc mcp` finds; the contract gets no lint from it, and the result is the same without.
import { execFileSync } from 'node:child_process';
import { LUCIDC } from './paths.mjs';

// The inputs: the words looked up, then the contract as the agent fixes it, the lines of the fix
// marked; the contract as it wrote it first is the same without them.
export const EXCHANGE = {
  query: 'define a token',
  file: 'Coin.luc',
  fixed: [
    'contract Coin {',
    '+    const ERR_NOT_OWNER = err(4);',
    '    fungible coin: Token;',
    '',
    '    init {',
    '        coin.mint(1_000_000, tx.sender)?;',
    '    }',
    '',
    '    public fn transfer(amount: uint, sender: principal, to: principal): Result<bool, uint> {',
    '+        require(tx.sender == sender, ERR_NOT_OWNER);',
    '        coin.transfer(amount, sender, to)?;',
    '        return ok(true);',
    '    }',
    '}',
  ],
  // What the text of the home says of the results (lib/copy.mjs, home.agents.steps).
  expect: {
    section: 'storage#tokens',
    warning: 'unchecked-sender',
    // What the warning says, in the words of the step.
    says: 'anyone can call `transfer` with the principal of another holder',
    // The check that the warning gives, which the fix writes.
    fix: 'require(tx.sender == sender, ERR_NOT_OWNER);',
  },
};

const fixedLines = EXCHANGE.fixed.map(l => l.replace(/^\+/, ''));
export const sources = {
  written: EXCHANGE.fixed.filter(l => !l.startsWith('+')).join('\n') + '\n',
  fixed: fixedLines.join('\n') + '\n',
  // The lines of the fix, by their number in the contract fixed.
  added: EXCHANGE.fixed.flatMap((l, i) => (l.startsWith('+') ? [{ n: i + 1, text: fixedLines[i] }] : [])),
};

// The calls, in order: the three of the page, then the two sources formatted, which must come back
// unchanged.
export const calls = () => [
  { name: 'lucid_docs_search', arguments: { query: EXCHANGE.query } },
  { name: 'lucid_check', arguments: { files: { [EXCHANGE.file]: sources.written } } },
  { name: 'lucid_check', arguments: { files: { [EXCHANGE.file]: sources.fixed } } },
  { name: 'lucid_format', arguments: { source: sources.written, file: EXCHANGE.file } },
  { name: 'lucid_format', arguments: { source: sources.fixed, file: EXCHANGE.file } },
];

// A client of `lucidc mcp` with no SDK: `initialize`, then each call, one message per line; the
// server answers what it read once its input ends, and exits. The structured result of each call.
export function callTools(list, lucidc = LUCIDC) {
  const messages = [
    { jsonrpc: '2.0', id: 0, method: 'initialize', params: { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'lucid-site', version: '1' } } },
    { jsonrpc: '2.0', method: 'notifications/initialized' },
    ...list.map((params, i) => ({ jsonrpc: '2.0', id: i + 1, method: 'tools/call', params })),
  ];
  let out;
  try {
    out = execFileSync(lucidc, ['mcp'], { input: messages.map(m => JSON.stringify(m)).join('\n') + '\n', encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'], maxBuffer: 1 << 26 });
  } catch (e) {
    throw new Error(`site: lucidc mcp failed (lib/exchange.mjs):\n${e.stderr || e.message}`);
  }
  const answers = new Map(out.split('\n').filter(Boolean).map(l => JSON.parse(l)).map(m => [m.id, m]));
  return list.map((params, i) => {
    const a = answers.get(i + 1);
    if (!a?.result || a.result.isError) throw new Error(`site: lucidc mcp did not answer ${params.name} (lib/exchange.mjs): ${JSON.stringify(a?.error ?? a?.result)}`);
    return a.result.structuredContent;
  });
}

// Runs the exchange and checks what the home says of it.
export function runExchange(lucidc = LUCIDC) {
  const [search, first, second, ...formatted] = callTools(calls(), lucidc);
  const fail = what => { throw new Error(`site: the exchange of the home (lib/exchange.mjs): ${what}; update EXCHANGE and the text of home.agents in lib/copy.mjs`); };
  const { section, warning, says, fix } = EXCHANGE.expect;
  if (search.results?.[0]?.id !== section) fail(`lucid_docs_search ranks ${search.results?.[0]?.id} first for ${EXCHANGE.query}, not ${section}`);
  const d = first.diagnostics;
  if (first.errors !== 0 || first.warnings !== 1 || d.length !== 1 || d[0].name !== warning || !d[0].url?.endsWith(`/docs/warnings/#${warning}`) || !d[0].message.includes(says) || !d[0].message.includes(`\`${fix}\``)) fail(`the contract written gives ${JSON.stringify(d.map(x => [x.severity, x.name ?? x.code, x.url]))}, not the one warning ${warning} with its url, saying ${says} and ${fix}`);
  if (!second.ok || second.errors !== 0 || second.warnings !== 0) fail(`the contract fixed gives ${second.errors} errors and ${second.warnings} warnings`);
  if (formatted.some(f => !f.ok || f.changed)) fail('a source of the exchange is not in the layout of lucidc fmt');
  if (!sources.added.some(a => a.text.trim() === fix)) fail(`the fix does not write ${fix}`);
  return { version: search.version, query: EXCHANGE.query, file: EXCHANGE.file, sources, search, first, second };
}

// ------------------------------------------------------------------- the parts shown
// Each result as JSON, its fields in the order of the schema, the fields and the text left out
// marked `…`. A line is a list of tokens, [kind, text]: `p` punctuation, `k` a key, `s` a string,
// `l` a number or a boolean, `x` what is left out, `u` the address of a section; a third element,
// true, marks the value that the step is about.
const key = k => [['k', JSON.stringify(k)], ['p', ': ']];
const value = v => [[typeof v === 'string' ? 's' : 'l', JSON.stringify(v)]];
const field = (k, v, hot) => [...key(k), ...value(v).map(t => (hot ? [...t, true] : t))];
const join = (parts, sep = [['p', ', ']]) => parts.flatMap((p, i) => (i ? [...sep, ...p] : p));
const more = [['x', '…']];
// The first sentence of a text, the rest left out; given a part of the text, the clause that ends
// with it is kept too, the part marked.
const str = t => JSON.stringify(t).slice(1, -1);
const sentence = (m, part) => {
  const first = m.match(/^[\s\S]*?\.(?=\s)/)?.[0];
  if (!first || first.length >= m.length) return value(m);
  const at = part ? m.indexOf(part, first.length) : -1;
  if (at < 0) return [['s', '"' + str(first)], ['x', ' …'], ['s', '"']];
  const from = m.lastIndexOf('. ', at) + 2;
  const end = at + part.length;
  return [['s', '"' + str(first)], ['x', ' … '], ['s', str(m.slice(from, at))], ['s', str(part), true], ...(end < m.length ? [['s', str(m.slice(end, end + 1) === '`' ? '`' : '')], ['x', ' …']] : []), ['s', '"']];
};

export function excerpt(result, kind) {
  if (kind === 'search') {
    // The first section, its id, its address and the first sentence of its text; the others left out.
    const r = result.results[0];
    return [
      [['p', '{']],
      [['p', '  '], ...key('results'), ['p', '[']],
      [['p', '    {'], ...field('id', r.id, true), ['p', ',']],
      [['p', '     '], ...key('url'), ['u', JSON.stringify(r.url)], ['p', ',']],
      [['p', '     '], ...key('markdown'), ...sentence(r.markdown), ['p', ', '], ...more, ['p', '}'], ...(result.results.length > 1 ? [['p', ', '], ...more] : [])],
      [['p', '  ], '], ...more],
      [['p', '}']],
    ];
  }
  const counts = [['p', '  '], ...join([field('ok', result.ok), field('errors', result.errors), field('warnings', result.warnings, true)]), ['p', ',']];
  if (!result.diagnostics.length) return [[['p', '{ '], ...join([field('ok', result.ok), field('errors', result.errors), field('warnings', result.warnings, true), [...key('diagnostics'), ['p', '[]']], more]), ['p', ' }']]];
  // Each diagnostic, its other fields (code, origin, file, range, suggestions…) left out.
  const diagnostic = d => [
    [['p', '    '], ...join([field('severity', d.severity), field('name', d.name)]), ['p', ',']],
    [['p', '    '], ...key('message'), ...sentence(d.message, EXCHANGE.expect.fix), ['p', ',']],
    [['p', '    '], ...key('url'), ['u', JSON.stringify(d.url), true], ['p', ', '], ...more],
  ];
  const ds = result.diagnostics.flatMap((d, i) => [...(i ? [[['p', '  }, {']]] : []), ...diagnostic(d)]);
  return [[['p', '{']], counts, [['p', '  '], ...key('diagnostics'), ['p', '[{']], ...ds, [['p', '  }], '], ...more], [['p', '}']]];
}
// The text of an excerpt, as the page shows it.
export const excerptText = lines => lines.map(l => l.map(t => t[1]).join('')).join('\n');
