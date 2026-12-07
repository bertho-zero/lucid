<!-- What the change does and why. If it changes the Clarity of an accepted program, say so and why. -->

Checklist (CONTRIBUTING.md):

- [ ] `cargo build --release --locked`, `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` pass.
- [ ] `npm test --prefix tests` and `python3 verify.py` pass, and leave the tree unchanged (`examples/clarity/`, `corpus/`).
- [ ] `npm test --prefix editors/tree-sitter-lucid` and `npm test --prefix editors/vscode` pass; a change of the syntax changes the tree-sitter grammar, its generated parser committed, and the TextMate grammar.
- [ ] The Clarity of `examples/clarity/` and of the corpus is byte-identical, or the description explains the difference and the simnet equivalence of the corpus still holds.
- [ ] A change to the type checker or to the language: `python3 -I tests/typing/mutations.py 2000 2026` reports no false positive.
- [ ] The documentation shows the output of the current compiler, and the changelog records the change.
