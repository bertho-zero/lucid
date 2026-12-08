// The playground in JavaScript: the compiler built for WebAssembly by wasm/build.sh, without
// Clarinet. The input and the output are those of src/playground.rs.
//
//   import {load} from './lucidc.mjs';
//   const lucidc = await load(bytes);   // the bytes of lucidc.wasm
//   const {contracts, diagnostics, validated} = lucidc.compile({file: 'Main.luc', source});
//
// The module imports nothing. A trap is a fault of the compiler: load it again after one.
export async function load(bytes) {
  const {instance} = await WebAssembly.instantiate(bytes, {});
  const {memory, lucid_alloc, lucid_compile, lucid_free} = instance.exports;
  return {
    compile(input) {
      const text = new TextEncoder().encode(JSON.stringify(input));
      const at = lucid_alloc(text.length);
      new Uint8Array(memory.buffer, at, text.length).set(text);
      const out = lucid_compile(at, text.length);
      const length = new DataView(memory.buffer).getUint32(out, true);
      const json = new TextDecoder().decode(new Uint8Array(memory.buffer, out + 4, length));
      lucid_free(out, 4 + length);
      return JSON.parse(json);
    },
  };
}
