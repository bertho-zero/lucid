# Product

<!-- Written for the impeccable skill's setup. Drafted from the maintainer's brief (step 15d-2),
PLAN.md and DESIGN.md §7.3–7.7, then revised after the maintainer's reviews of v2 to v7 of the
prototypes. Generator: Astro + Starlight. -->

## Register

brand

## Users

Smart-contract developers who write or audit contracts for Stacks: people who know Clarity and
want a more familiar syntax, people coming from Solidity or TypeScript, and auditors who read the
Clarity that is published. They arrive from a search, a link in a Stacks forum or a GitHub
README, on a desktop, in daylight, at work; they want to know in a minute what Lucid is, see a
contract and its Clarity, and either install it or try it in the browser. Later they come back for
the guide and the reference, while they write.

## Product Purpose

One site for Lucid: what it is, why, the examples, a playground, the editors, the language guide
(`docs/` of the repository, the only copy), the guides and a reference generated from the compiler.
Success: a visitor can tell in one screen what Lucid adds to Clarity and what it never adds, run
three commands, and find any form of the language and the Clarity it produces.

## Brand Personality

Exact, confident, legible. A headline makes a claim ("Nothing hidden between your code and the
chain."); the body backs it with the test that measures it (the corpus, the concordance oracle,
the compiled snippets). The voice says what a page gives in its first sentence, neither too much
nor too little. Confident, never hyped: no superlatives, no claim a test does not check. Stacks is
named in words only; nothing suggests an official Stacks product.

## Anti-references

- StxScript's site and docs (stxscript.cryptuon.com, docs.cryptuon.com/stxscript): the inspiration
  for tone and care, but nothing of its look, text or assets is copied: not its cream background,
  orange-to-purple gradient headline, uppercase mono labels or dark pill buttons.
- Crypto landing pages: gradients, glow as decoration, 3D coins, "the future of", numbers without a
  source.
- The generator defaults (a stock VitePress or Starlight site), and the SaaS card grid.
- Anything that suggests Lucid is an official Stacks product.

## Design Principles

1. Show the code. Lucid is judged by the Clarity it produces: show a contract and its Clarity side
   by side, and let the code speak. No line-by-line annotation on the free pages; the guide pages
   put each program before its Clarity. Code previews show the characteristic function, not
   imports and constants.
2. Say what is measured, and where. Every figure is generated from the file or test that produces
   it, never typed by hand, and links to "How Lucid is verified". No figure that flatters nothing
   (line counts).
3. Read like a reference. Calm typography built for long reading, generous line height, code that
   cannot be misread (0/O, l/1/I).
4. One site, two layouts. Free pages (home, why, examples, playground, editors) and documentation
   pages share one theme, one header, one search.
5. Honest states. A mock says it is a mock; a page in draft says so; an unvalidated output is marked
   as such.
6. For users, not contributors. The site holds what someone writing or auditing a contract needs:
   no version history, no Clarity version numbers outside the reference data, no migration notes,
   no test internals. Those stay on GitHub.

## Accessibility & Inclusion

WCAG 2.2 AA: text contrast ≥ 4.5:1 (≥ 3:1 for large text and UI), visible keyboard focus, no
information carried by colour alone, reduced
motion respected, the site usable at 390 px and at 200 % zoom, light and dark themes following the
system and switchable.
