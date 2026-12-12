// The playground in JavaScript: the compiler built for WebAssembly by wasm/build.sh, without
// Clarinet, whose check is another module (wasm/clarinet/clarinet.mjs) and whose findings `build`
// takes. The input and the output are those of src/playground.rs.
//
//   import {load} from './lucidc.mjs';
//   const lucidc = await load(bytes);   // the bytes of lucidc.wasm
//   const {contracts, diagnostics, validated} = lucidc.compile({file: 'Main.luc', source});
//   const project = lucidc.build({files: {'lucid.json': manifest, 'src/Main.luc': source}});
//   const checked = lucidc.build({files, clarinet: {main: [ … ]}});  // what Clarinet's check found
//   const {manifest, error} = lucidc.edit({manifest: text, add: ['contracts', {name, source}]});
//   const step = lucidc.deps({add: 'SP….name', manifest: text, answers});  // next, files or error
//   const {lints} = lucidc.linter();     // the lints that a build gives Clarinet
//   const {value, lucid, clarity} = lucidc.value({lucid: '100', type: 'uint128', deployer});
//   const {formatted, diagnostics} = lucidc.format({file: 'src/Main.luc', source});
//   const step = lucidc.import({import: 'SP….name', answers});  // next, the project or diagnostics
//   const {files, removed} = lucidc.own({own: ['SP….name'], files});  // or {diagnostics}
//   const {markdown, range} = lucidc.hover({file: 'src/Main.luc', line: 3, column: 12});
//   const {items, range} = lucidc.complete({file: 'src/Main.luc', text, line: 3, column: 12});
//   lucidc.docsLoad(index);              // once: the JSON of `lucidc docs export` (docs-index.json)
//   const {results} = lucidc.docsSearch({query: 'unwrap!', limit: 6, scope: 'user'});
//   const {markdown, next_offset} = lucidc.docsRead({id: 'storage#maps', offset: 0});
//   const {tools, playground, page, instructions} = lucidc.tools();   // the agent tools, for WebMCP
//   const {result, error} = lucidc.call({name: 'lucid_check', arguments: {files}});
//
// The module imports nothing. A call that traps, a fault of the compiler, leaves its instance in
// no known state: the call gives the fault as its entry gives its failures (`FAILED`), and the
// next call runs in a new instance of the module, compiled once, as at the load; nothing is
// downloaded again. `linter` and `tools`, which have no failure, throw it. The new instance has not kept the
// last build: `hover` and `complete` answer `{}` until the next one. It is given the
// documentation again, when it was loaded.
export async function load(bytes) {
  const {module, instance} = await WebAssembly.instantiate(bytes, {});
  let exports = instance.exports;
  // The documentation given to `docsLoad`, given again to a new instance.
  let docs = null;
  // The output of an entry of the module for an input.
  const call = (entry, input) => {
    // A value of the SDK holds its integers as BigInt: written as their digits.
    const text = new TextEncoder().encode(JSON.stringify(input, (_, v) => (typeof v === 'bigint' ? v.toString() : v)));
    let json;
    try {
      const {memory, lucid_alloc, lucid_free} = exports;
      const at = lucid_alloc(text.length);
      new Uint8Array(memory.buffer, at, text.length).set(text);
      const out = exports[entry](at, text.length);
      const length = new DataView(memory.buffer).getUint32(out, true);
      json = new TextDecoder().decode(new Uint8Array(memory.buffer, out + 4, length));
      lucid_free(out, 4 + length);
    } catch (e) {
      exports = new WebAssembly.Instance(module, {}).exports;
      if (docs && entry !== 'lucid_docs_load') call('lucid_docs_load', docs);
      if (!FAILED[entry]) throw e;
      return FAILED[entry](`lucidc ${entry.slice('lucid_'.length)} failed: ${e?.message ?? e}`);
    }
    return JSON.parse(json);
  };
  return {
    // A source, as `lucidc FILE.luc` compiles it.
    compile: input => call('lucid_compile', input),
    // A project, as `lucidc build` builds it; with what Clarinet's check found in its Clarity, its
    // errors or its lints at their Lucid source.
    build: input => call('lucid_build', input),
    // The text of a manifest with an entry added, a value set, or an entry or a key removed, its
    // layout kept.
    edit: input => call('lucid_edit', input),
    // A dependency fetched as `lucidc deps add` fetches it, the network left to the caller: the
    // contract to fetch next, given the answers so far, then the files and the edits to make.
    deps: input => call('lucid_deps', input),
    // The settings of Clarinet's linter that a build gives Clarinet: `{lints: {panic: false, …}}`.
    linter: () => call('lucid_linter', {}),
    // A value of the run panel: a Lucid literal compiled as a constant of its type, a Clarity value
    // checked against it, a value of the SDK, a value to start from, an event or a name; each
    // written in Lucid and in Clarity, the value in the JSON of the SDK.
    value: input => call('lucid_value', input),
    // A source formatted as `lucidc fmt` formats a file: its text formatted, or its syntax errors.
    format: input => call('lucid_format', input),
    // A Clarity contract written as a Lucid project as `lucidc import` writes it, the network left
    // to the caller: a deployed one, the contract to fetch next given the answers so far, then the
    // files and the report; or a file.
    import: input => call('lucid_import', input),
    // Contracts that a project holds in Lucid at the ids of deployed contracts made its own, as
    // `lucidc own` makes them: the files to write and to remove, and the report; or diagnostics.
    own: input => call('lucid_own', input),
    // The hover of the name at a place of a file of the last build, as the language server gives
    // it: its Markdown and its range; `{}` where there is none.
    hover: input => call('lucid_hover', input),
    // What may be written at a place of a file of the last build, its text as the editor holds it,
    // as the language server proposes it: the items and the range of the word that one replaces;
    // `{}` in a comment or a string.
    complete: input => call('lucid_complete', input),
    // The documentation that the module searches and reads, which it does not hold: the JSON of
    // `lucidc docs export` for the same version, its sections not needed. Once, before the first
    // search or read: `{loaded: true}`, or `{error}` for another version.
    docsLoad: input => {
      const out = call('lucid_docs_load', input);
      if (out.loaded) docs = input;
      return out;
    },
    // The documentation loaded, searched as `lucidc docs search` searches it: the same sections in
    // the same order, as its JSON gives them.
    docsSearch: input => call('lucid_docs_search', input),
    // A page, a section, or without an id the table of contents, as `lucidc docs read` gives it.
    docsRead: input => call('lucid_docs_read', input),
    // The tools of an agent that the module runs, those of `lucidc mcp` that run in a page, each
    // as WebMCP's `registerTool` takes it but `execute`, its output the result or a refusal,
    // `{error}`; `playground`, those of the playground's page, which the page runs itself, as it
    // runs those that `page` names; and the instructions of `lucidc mcp`.
    tools: () => call('lucid_tools', {}),
    // A tool run on its arguments, `{name, arguments}`: `{result}`, what `lucidc mcp` gives as
    // `structuredContent`, or `{error}`, what it gives with `isError`. The documentation tools need
    // `docsLoad` first.
    call: input => call('lucid_call', input),
  };
}

// A fault of the compiler in the form of the failures of each entry, where the page reports them:
// an error at no place for a build, a format or an import, as the module writes its diagnostics;
// the error of an edit, a fetch or a value.
const fault = message => ({schema: 1, type: 'diagnostic', severity: 'error', name: null, origin: 'lucidc', message, file: null, range: null, suggestions: [], related: [], rendered: message});
const FAILED = {
  lucid_compile: message => ({validated: false, contracts: [], diagnostics: [fault(message)]}),
  lucid_build: message => ({validated: false, contracts: [], diagnostics: [fault(message)]}),
  lucid_format: message => ({diagnostics: [fault(message)]}),
  lucid_import: message => ({diagnostics: [fault(message)]}),
  lucid_own: message => ({diagnostics: [fault(message)]}),
  lucid_edit: message => ({error: message}),
  lucid_deps: message => ({error: message}),
  lucid_value: message => ({error: message}),
  lucid_hover: () => ({}),
  lucid_complete: () => ({}),
  lucid_docs_load: message => ({error: message}),
  lucid_docs_search: message => ({error: message}),
  lucid_docs_read: message => ({error: message}),
  lucid_call: message => ({error: message}),
};
