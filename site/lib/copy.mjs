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
  lede: 'Lucid is a language for Stacks smart contracts that compiles to Clarity 7. It adds blocks, infix operators, explicit types and early exits, and nothing else: every read, write and exit is there to find in the contract you publish.',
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
  showcase: {
    title: 'Start from an example.',
    lede: 'Contracts of the repository, each compiled by the test suite. `lucidc new` starts a project from them.',
    pick: ['Dao', 'ClarityCoin', 'Collectible'],
    link: { text: 'All the examples', href: '/examples/' },
  },
  proof: {
    title: 'Measured, not claimed.',
    figures: [
      { n: '{#corpus}', text: 'contracts deployed on mainnet, ported to Lucid and compared with their originals in simnet' },
      { n: '{#oracle.types}', text: 'types inferred by Lucid, compared with the interface Clarinet reports: none differs' },
      { n: '{#mutations.mutated}', text: 'random mutations of valid contracts: the type checker refused none that Clarinet accepted' },
    ],
    sentence: 'Each claim on this site is a test of the repository, run on every change.',
    link: { text: 'How Lucid is verified', href: '/docs/verification/' },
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
      needs: 'Needs Rust 1.100 or later, and Clarinet 4.2.0, which validates every contract.',
      link: { text: 'Getting started', href: '/docs/getting-started/' },
    },
  },
};

export const why = {
  title: 'Why Lucid',
  heading: 'Nothing hidden between your code and the chain.',
  lede: 'Lucid changes how you write Clarity, not what runs: each form becomes the Clarity you would write by hand, and that file is the contract.',
  adds: {
    title: 'What Lucid adds',
    text: 'A syntax with blocks, infix operators, explicit types and early exits. Each form below becomes the Clarity beside it, nothing more: the compiler writes that column each time this page is built.',
    // The pairs themselves are in lib/pairs.mjs, compiled at each build.
    tools: [
      'A type checker that answers before Clarinet, on the faulty expression, and never refuses a program that Clarinet accepts.',
      '{Warnings} warnings for code that compiles but often hides a defect: `x!` that aborts without an error code, `tx.sender` inside `as contract`, an ignored `insert`, `10 ^ 6` written for a power.',
      'Doc comments (`///`) whose names and errors the compiler checks, and can copy into the Clarity.',
      '`lucidc fmt`, one layout and no options; `lucidc lsp`, the language server.',
    ],
  },
  never: {
    title: 'What Lucid never adds',
    text: 'No runtime, no hidden call, no guessed default. These were proposed and refused, for these reasons (from the [roadmap](repo:PLAN.md)):',
  },
  clarinet: {
    title: 'What stays Clarinet’s',
    text: 'Lucid has Clarinet 4.2.0 validate every contract it writes, and relays its lints as `clarinet:<lint>` on the Lucid source. Tests in simnet, deployment plans and the console stay Clarinet’s: `lucidc build` writes the Clarity and the `Clarinet.toml` they use.',
  },
  evidence: {
    title: 'The evidence',
    text: 'Each claim of this site is a test of the repository. [How Lucid is verified](/docs/verification/) says what each one checks.',
    rows: [
      { claim: 'Every primitive of Clarity 7 has a Lucid form', measure: '{#primitiveForms} of the {#primitives} entries have a dedicated form; the other {primitiveAliases}, {aliasNames}, are aliases. Each form is compiled and executed in simnet.', where: 'Coverage', href: '/docs/verification/#coverage-matrix' },
      { claim: 'Lucid behaves as the contracts it replaces', measure: '{Corpus} contracts deployed on mainnet, ported to Lucid and compared in simnet with their originals: results, events, balances and ABI.', where: 'The corpus', href: '/docs/verification/#corpus' },
      { claim: 'The type checker agrees with Clarinet', measure: '{#oracle.contracts} contracts, {#oracle.functions} functions and {#oracle.types} types compared with the interface that Clarinet reports: {#oracle.identical} identical, {#oracle.leftToClarinet} left to Clarinet, no mismatch. Of {#mutations.mutated} random mutations of valid contracts, none was refused by the type checker alone.', where: 'The oracle', href: '/docs/verification/#concordance-oracle' },
      { claim: 'The guide shows what the compiler does', measure: 'Every Lucid program of the guide is compiled, and the Clarity or the diagnostic beside it is the compiler’s own output.', where: 'The guide', href: '/docs/verification/#documentation' },
    ],
  },
  limits: {
    title: 'Limits',
    rows: [
      'One target: Clarity 7, at epoch 4.1. A Lucid contract can still call contracts deployed in earlier versions.',
      'Clarinet 4.2.0 is required: it validates every contract the compiler writes.',
      'Before 1.0, the language changes in breaking ways: a removed form is refused, most often with a message that gives the new one. The [changelog](repo:CHANGELOG.md) records each change.',
      'Lucid is young: no contract written in it runs on mainnet yet.',
      'The compiler is built from source, on Linux x86-64.',
    ],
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
  vscode: { title: 'VS Code', text: '« Lucid for Stacks » is the client of `lucidc lsp`. It is not yet on the Visual Studio Marketplace or Open VSX: install the `.vsix` that each run of the continuous integration builds, or build it.', after: '`lucid.path` names the compiler; `lucid.clarinetOnSave` runs Clarinet on save; `lucid.inlayHints.published` and `lucid.inlayHints.bindings` show the type a function publishes when it is another one, and the type of a binding written without one.' },
  neovim: { title: 'Neovim', text: 'Neovim 0.11 or later, with its own client, in `init.lua`.' },
  helix: { title: 'Helix', text: 'In `languages.toml`, the server, then the language that uses it.' },
  more: 'All the details, the tree-sitter grammar and the other editors: [Editors](/docs/editors/) in the docs. The Neovim and Helix configurations follow the documentation of each editor; they have not been tried in either.',
  completionNote: 'After `token.`, the methods of a token, each with the Clarity it becomes.',
};
