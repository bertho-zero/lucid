// The playground in JavaScript: the compiler built for WebAssembly by wasm/build.sh, without
// Clarinet. The input and the output are those of src/playground.rs.
//
//   import {load} from './lucidc.mjs';
//   const lucidc = await load(bytes);   // the bytes of lucidc.wasm
//   const {contracts, diagnostics, validated} = lucidc.compile({file: 'Main.luc', source});
//   const project = lucidc.build({files: {'lucid.json': manifest, 'src/Main.luc': source}});
//   const {manifest, error} = lucidc.edit({manifest: text, add: ['contracts', {name, source}]});
//   const step = lucidc.deps({add: 'SP….name', manifest: text, answers});  // next, files or error
//
// The module imports nothing. A trap is a fault of the compiler: load it again after one.
export async function load(bytes) {
  const {instance} = await WebAssembly.instantiate(bytes, {});
  const {memory, lucid_alloc, lucid_compile, lucid_build, lucid_edit, lucid_deps, lucid_free} = instance.exports;
  // The output of an entry of the module for an input.
  const call = (entry, input) => {
    const text = new TextEncoder().encode(JSON.stringify(input));
    const at = lucid_alloc(text.length);
    new Uint8Array(memory.buffer, at, text.length).set(text);
    const out = entry(at, text.length);
    const length = new DataView(memory.buffer).getUint32(out, true);
    const json = new TextDecoder().decode(new Uint8Array(memory.buffer, out + 4, length));
    lucid_free(out, 4 + length);
    return JSON.parse(json);
  };
  return {
    // A source, as `lucidc FILE.luc` compiles it.
    compile: input => call(lucid_compile, input),
    // A project, as `lucidc build` builds it.
    build: input => call(lucid_build, input),
    // The text of a manifest with an entry added, a value set, or an entry or a key removed, its
    // layout kept.
    edit: input => call(lucid_edit, input),
    // A dependency fetched as `lucidc deps add` fetches it, the network left to the caller: the
    // contract to fetch next, given the answers so far, then the files and the edits to make.
    deps: input => call(lucid_deps, input),
  };
}
