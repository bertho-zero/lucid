// The text of the free pages (home, why, examples, editors). Every figure is a token
// that lib/figures.mjs fills from its source: `{warnings}` in words, `{Warnings}` capitalised,
// `{#oracle.types}` in figures. Links are routes of the site (`/docs/…/`), resolved under its base
// by lib/pages.mjs. Inline syntax: `code`, [text](url), **strong**.

export const nav = [
  ['Docs', '/docs/'],
  ['Examples', '/examples/'],
  ['Playground', '/playground/'],
  ['Editors', '/editors/'],
  ['Why Lucid', '/why/'],
];

export const home = {
  title: ['Write Lucid.', 'Publish Clarity you can read.'],
  lede: 'Lucid is a language for smart contracts on Stacks, the Bitcoin layer. It has the blocks, infix operators, types and early exits of the languages you know, and compiles to Clarity 7: every read, write and exit is there to find in the contract you publish.',
  actions: [
    { text: 'Get started', link: '/docs/getting-started/', primary: true },
    { text: 'Open the playground', link: '/playground/' },
  ],
  facts: 'Lucid {version}. MIT or Apache-2.0.',
  editor: {
    title: 'Mistakes are caught where you make them.',
    lede: 'The compiler is also the language server. It checks names and types as you type, and answers in Lucid terms, before Clarinet runs.',
    points: [
      'Errors land on the faulty expression, in a millisecond or two.',
      '{Warnings} warnings flag code that compiles but often hides a defect.',
      'Clarinet’s lints come back on save, at the Lucid line.',
    ],
    link: { text: 'Set up your editor', href: '/editors/' },
    note: 'The program and the warning of [Warnings](/docs/warnings/), as `lucidc` reports it.',
  },
  // An agent and `lucidc mcp` (lib/exchange.mjs): each step says what the agent does, and the
  // build checks what it says of the results.
  agents: {
    title: 'Your agent learns Lucid as it writes.',
    lede: 'Through `lucidc mcp`, an agent reads the documentation of your compiler’s version and checks each edit.',
    head: 'An agent and lucidc mcp',
    steps: [
      'The agent looks up how to define a token.',
      'It writes a token transfer and checks it: the warning finds that anyone could move anyone’s tokens, and its `url` is the section that says why.',
      'It checks the sender as the warning says, and checks again.',
    ],
    ways: [
      { title: 'Claude Code, Codex, Cursor and the others', cmd: 'npx add-mcp "lucidc mcp" -n lucid', text: '[add-mcp](https://add-mcp.com) writes it in the format of each client, which runs `lucidc` from the `PATH` ([installing it](/docs/getting-started/#install)).' },
      { title: 'An agent in a browser', text: 'Each page of this site gives the documentation and the checks to the agent of a browser that supports WebMCP.' },
      { title: 'An agent without a server', text: '`lucidc docs search` and `lucidc docs read` give the same documentation on the command line, and [`llms.txt`](/llms.txt) lists its pages in Markdown.' },
    ],
    link: { text: 'Set up your agent', href: '/docs/agents/' },
  },
  showcase: {
    title: 'Start from an example.',
    lede: 'Contracts of the repository, each compiled by the test suite. `lucidc new` starts a project from them.',
    pick: ['Dao', 'ClarityCoin', 'Collectible'],
    link: { text: 'All the examples', href: '/examples/' },
  },
  proof: {
    title: 'Measured, not claimed.',
    lede: '`lucidc import` turns a deployed Clarity contract into a Lucid project. This is what it gives on the contracts of mainnet.',
    same: 'Called with the same generated arguments as its original, each imported contract gives the same results, events and STX balances, except where it reads its own code hash or a block height, which no second deployment shares.',
    sameLink: { text: 'How each was compared', href: '/docs/mainnet/#does-the-lucid-behave-as-the-original' },
    sentence: 'The type checker against Clarinet, the contracts ported from mainnet and the programs of the guide are tested on every change.',
    links: [{ text: 'How Lucid is verified', href: '/docs/verification/' }, { text: 'Why Lucid', href: '/why/' }],
  },
  closing: {
    try: {
      title: 'Try it in the browser.',
      text: 'The playground builds a project with the same compiler in your browser: the templates of lucidc new, a contract of the examples, or your own projects, kept in the browser, a deployed contract converted to Lucid among them. Clarinet validates and lints the Clarity there, and the Clarinet SDK runs the contracts in a simnet, their arguments and results in Lucid.',
      action: { text: 'Open the playground', link: '/playground/', primary: true },
    },
    install: {
      title: 'Or install it.',
      steps: [
        { name: 'Install', cmd: 'cargo install --locked --git https://github.com/bertho-zero/lucid --tag v{version} lucidc' },
        { name: 'Start', cmd: 'lucidc new my-token' },
        { name: 'Build', cmd: 'cd my-token && lucidc build' },
      ],
      needs: 'Needs macOS or Linux (on Windows, WSL), Rust 1.100 or later, and Clarinet 4.3.0, which validates every contract. A binary for each platform, without Rust:',
      link: { text: 'Getting started', href: '/docs/getting-started/#install' },
    },
  },
};

// The outcomes of `lucidc import` on mainnet (docs/mainnet.md): the bar of the home.
export const imports = {
  label: 'Families of mainnet contracts, by what lucidc import gives',
  parts: [
    { key: 'whole', text: 'imported with no Clarity left', more: '{mainnet.whole.deployments} % of the deployments' },
    { key: 'blocks', text: 'imported, a few definitions kept as Clarity, in `clarity` blocks' },
    { key: 'refused', text: 'use what Clarity 7 removed or refuses: the import says so at the line, rather than approximate' },
    { key: 'faults', text: 'not imported for a fault of `lucidc import`' },
  ],
  caption: 'Estimated for the {#mainnet.families} families of mainnet from a sample of {#mainnet.sample}, a family being the deployments of one template. The {mainnet.refused.families} % use `at-block` or the `get-block-info?` of Clarity 1–2, which no form of Clarity 7 replaces exactly, or a name or a form that Clarity 7 refuses.',
  link: { text: 'The mainnet, imported', href: '/docs/mainnet/' },
};

export const why = {
  title: 'Why Lucid',
  heading: 'Clarity’s guarantees, without writing Clarity by hand.',
  lede: 'A language for Stacks smart contracts, with blocks, infix operators, types and early exits, that compiles to Clarity 7: the file it writes is the contract you deploy.',
  reason: {
    title: 'Why it exists',
    points: [
      { lead: 'Clarity is a good target.', text: 'It is decidable: no loops and no recursion, so the cost of a call can be known before it runs. And no compiler stands between the source and the chain: a node stores the Clarity and runs it as written, so the code that is audited is the code that runs.' },
      { lead: 'Writing it well by hand is hard.', text: 'Its syntax is a Lisp’s, new to developers who come from Solidity or TypeScript. Each function is a tree of nested expressions, each exit an `asserts!` or an `unwrap!` with its error code, each response checked or passed on with `try!`. And some defects compile: Clarity accepts each of these.' },
      { lead: 'Lucid writes it for you.', text: 'It reads like the languages those developers know ([Coming from Solidity](/guides/solidity/)). Its type checker answers as you type, before Clarinet, and its {warnings} warnings flag each defect above, at its line. The compiler writes the Clarity you would write by hand, definition for definition, in the order of your source, so review, audit and [`lucidc verify`](/docs/project/#verifying-a-deployed-contract) stay on Clarity. And `lucidc import` brings over the contracts you have: an estimated {mainnet.whole.families} % of the contract families of mainnet import with no Clarity left ([The mainnet, imported](/docs/mainnet/)).' },
    ],
    // Each defect is one that a warning of lucidc flags (docs/warnings.md); lib/pages.mjs checks the name.
    defects: [
      { text: '`(unwrap-panic x)`, which aborts with no error code for the caller', warning: 'unwrap-panic' },
      { text: '`tx-sender` read inside `as-contract`, where it is the contract itself', warning: 'sender-in-as-contract' },
      { text: 'a `map-insert` whose result nothing reads, though `false` is the only sign that it wrote nothing', warning: 'unchecked-insert' },
      { text: 'a public function that moves its tokens from a principal given as a parameter, with no check of the caller', warning: 'unchecked-sender' },
    ],
    // A contract of the corpus and the Lucid that lucidc import writes for it (lib/imported.mjs).
    figure: {
      panes: { clarity: 'Clarity $v, as written', lucid: 'Lucid, as lucidc import writes it' },
      caption: '`withdraw` of the bond staker of the Esbee DAO, deployed on mainnet, by fastpool (CC0-1.0), from the [corpus](repo:corpus/SOURCES.md#the-esbee-dao-system).',
    },
  },
  never: {
    title: 'What Lucid never adds',
    text: 'No runtime, no hidden call, no guessed default. These were proposed and refused, for these reasons (from the [roadmap](repo:PLAN.md)):',
    after: 'Tests in simnet, deployment plans and the console stay Clarinet’s; Lucid relays Clarinet’s lints at the Lucid line.',
  },
  evidence: {
    title: 'The evidence',
    text: 'The import of mainnet and the cost of a transfer are measurements, each with its method; the others are tests of the repository, run on every change. [How Lucid is verified](/docs/verification/) has them all.',
    rows: [
      { claim: 'Every primitive of Clarity 7 has a Lucid form', measure: '{#primitiveForms} of the {#primitives} entries have a dedicated form; the other {primitiveAliases}, {aliasNames}, are Clarity’s own aliases of two of them. Each form is compiled and executed in simnet.', where: 'The coverage matrix', href: '/docs/verification/#coverage-matrix' },
      { claim: 'The type checker agrees with Clarinet', measure: '{#oracle.types} types compared with the interface that Clarinet reports, with no mismatch; of {#mutations.mutated} random mutations of valid contracts, none refused that Clarinet accepts.', where: 'The oracle and the mutations', href: '/docs/verification/#concordance-oracle' },
      { claim: 'Imported contracts behave like their originals', measure: 'Called with the same generated arguments as its original, each contract imported from a sample of mainnet gives the same results, events and STX balances, except where it reads its own code hash or a block height, which no second deployment shares.', where: 'The mainnet, imported', href: '/docs/mainnet/#does-the-lucid-behave-as-the-original' },
      { claim: 'The Clarity Coin costs what the Cookbook’s token costs', measure: 'Its published Clarity has the same AST as the token of the Stacks Cookbook. Padded to the same size, it costs exactly what that token does, in each of the {cost.scenarios} scenarios measured.', where: 'The cost of a transfer', href: '/docs/verification/#cost-of-the-clarity-coin-transfer' },
    ],
  },
  limits: {
    title: 'Limits',
    rows: [
      'One target: Clarity 7, at epoch 4.1. A Lucid contract can still call contracts deployed in earlier versions.',
      'Clarinet 4.3.0 is required: it validates every contract the compiler writes.',
      'Before 1.0, the language changes in breaking ways: a removed form is refused, most often with a message that gives the new one. The [changelog](repo:CHANGELOG.md) records each change.',
      'Lucid is young: no contract written in it runs on mainnet yet.',
      'The compiler runs on macOS and Linux, and in WSL on Windows; the playground runs it in the browser.',
    ],
  },
  closing: {
    title: 'Try it on a deployed contract.',
    text: 'The playground runs the compiler, Clarinet’s check and a simnet in your browser, with nothing installed. Convert a Clarity contract to Lucid, from its id or its source, or call a deployed one from Lucid, and read the Clarity beside the Lucid; or start from an example.',
    actions: [{ text: 'Open the playground', link: '/playground/', primary: true }, { text: 'Get started', link: '/docs/getting-started/' }],
  },
};

export const examplesPage = {
  title: 'Examples',
  lede: 'Contracts of the repository, each compiled by the test suite and validated by Clarinet. Their Clarity is the file of `examples/clarity/`, byte for byte, and `lucidc new` starts a project from them.',
};

export const editors = {
  title: 'Editors',
  lede: 'The compiler is also the language server, `lucidc lsp`. VS Code has an extension that starts it; Neovim and Helix start it with a few lines of configuration.',
  gives: [
    'Errors and warnings of Lucid as you type, those of Clarinet when you save',
    'Hover: the type, the doc comment, the signature of a function of another contract',
    'Go to definition, outline, completion after `.`, signature help',
    'Formatting, as `lucidc fmt`',
    'Semantic colours for each kind of name',
  ],
  // The configurations are those of docs/editors.md, read from it at build time.
  vscode: { title: 'VS Code', text: '« Lucid for Stacks » is the client of `lucidc lsp`. It is not yet on the Visual Studio Marketplace or Open VSX: install the `.vsix` of your platform from a release. On macOS and Linux, it holds `lucidc`; on Windows, install it in WSL.', after: '`lucid.path` names another compiler than the one it holds; `lucid.clarinetOnSave` runs Clarinet on save; `lucid.inlayHints.published` and `lucid.inlayHints.bindings` show the type a function publishes when it is another one, and the type of a binding written without one.' },
  neovim: { title: 'Neovim', text: 'Neovim 0.11 or later, with its own client, in `init.lua`.' },
  helix: { title: 'Helix', text: 'In `languages.toml`, the server, then the language that uses it.' },
  more: 'All the details, the tree-sitter grammar and the other editors: [Editors](/docs/editors/) in the docs. An agent in the editor, Copilot, Cursor’s or Zed’s, takes the compiler and its documentation as tools through `lucidc mcp`: [Agents](/docs/agents/). The Neovim and Helix configurations follow the documentation of each editor; they have not been tried in either.',
  completionNote: 'After `token.`, the methods of a token, each with the Clarity it becomes.',
};
