// The compiler for WebAssembly (wasm/build.sh, through wasm/lucidc.mjs), loaded once in a page: by
// the playground at its start, and on any page by the first tool of an agent that needs it
// (./site.js, step 22i), which takes the playground's when it is there. The documentation that it
// searches, `docs-index.json` of the site (lib/agents.mjs), is loaded once too, by the first tool
// that reads it. Both are files of the site.
import { load } from '../../../wasm/lucidc.mjs';
import wasmUrl from '../generated/lucidc.wasm?url';

let compiling = null;
export function compiler() {
  compiling ??= fetch(wasmUrl).then(r => {
    if (!r.ok) throw new Error(`the compiler for WebAssembly answered ${r.status}`);
    return r.arrayBuffer();
  }).then(load);
  // A load that failed is tried again by the next call.
  compiling.catch(() => { compiling = null; });
  return compiling;
}

let reading = null;
const base = import.meta.env.BASE_URL.replace(/\/?$/, '/');
// The compiler, given the documentation of its version.
export function documented() {
  reading ??= (async () => {
    const [lucidc, docs] = await Promise.all([compiler(), fetch(`${base}docs-index.json`).then(r => {
      if (!r.ok) throw new Error(`the documentation of the site answered ${r.status}`);
      return r.json();
    })]);
    const out = lucidc.docsLoad(docs);
    if (!out.loaded) throw new Error(out.error ?? 'the documentation did not load');
    return lucidc;
  })();
  reading.catch(() => { reading = null; });
  return reading;
}
