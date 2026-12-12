// The tools of an agent registered with WebMCP (step 22i): `document.modelContext.registerTool`, as
// the Web Machine Learning group's draft and Chrome define it, and as ChatGPT's browser detects it.
// Registered only in a page opened in its own tab or window, not in a frame of another site, and
// for this origin only (no `exposedTo`). The definitions are the compiler's, written at the build
// (lib/agents.mjs, `webTools`); `run` runs a tool.
//
// What `execute` resolves to is what the agent gets: the tool's result, or, for an input that the
// tool cannot use, `{error}`, which says what to give instead, as the output schema of each tool
// says (src/tools.rs, `refusable`); WebMCP gives the agent only the name of an exception. A call
// that the agent cancels stops where it waits.
export function modelContext() {
  if (window.top !== window) return null;
  const context = document.modelContext;
  return typeof context?.registerTool === 'function' ? context : null;
}

// The arguments of a tool that the page runs, read as the compiler reads those of the tools it
// runs (src/tools.rs, `call`): a key that the tool does not take, or one that it needs, refused.
function refusal(tool, input) {
  const known = Object.keys(tool.inputSchema.properties ?? {});
  const extra = Object.keys(input).find(k => !known.includes(k));
  if (extra) return `\`${tool.name}\` takes no \`${extra}\`${known.length ? `: its arguments are ${known.sort().map(k => `\`${k}\``).join(', ')}` : ''}`;
  const needed = (tool.inputSchema.required ?? []).find(k => !(k in input));
  return needed ? `\`${tool.name}\` needs \`${needed}\`` : null;
}

// `page`: the names of the tools that the page runs, whose arguments it reads first.
export function registerTools(definitions, run, page = []) {
  const context = modelContext();
  if (!context) return null;
  // `registerTool` throws a definition that the browser refuses: each in a promise of its own, so
  // that a refused one costs only itself, not the tools after it nor the page's script.
  const registered = Promise.allSettled(definitions.map(tool => new Promise(done => done(context.registerTool({
    ...tool,
    execute: async (input, options) => {
      const signal = options?.signal;
      try {
        const refused = page.includes(tool.name) && refusal(tool, input ?? {});
        if (refused) return { error: refused };
        return await run(tool.name, input ?? {}, signal);
      } catch (e) {
        if (signal?.aborted) throw signal.reason;
        return { error: `${tool.name} failed in this page (${e?.message ?? e}): call it again, and if it fails again, ask the user to reload the page.` };
      }
    },
  })))));
  registered.then(results => results.forEach((r, i) => {
    if (r.status === 'rejected') console.warn(`WebMCP refused ${definitions[i].name}:`, r.reason);
  }));
  // The tools are ready once registered (Chrome 160).
  context.waitForToolsUntil?.(registered);
  return registered;
}

