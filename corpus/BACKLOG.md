# Friction log — Lucid corpus

Eight real contracts (1,098 lines of Clarity, 69 functions) ported to Lucid v0.7, then migrated to the v0.8 conventions: early exit and guards, error constants `err(...)`, `?? return`, automatic kebab-case. Provenance: [SOURCES.md](SOURCES.md). The v0.7 state of this log is in git history (commit `2677dc0`); its measurements are kept in [metrics-v0.7.txt](metrics-v0.7.txt).

**Overall result.** The eight ports compile for Clarity 7 (epoch 4.1, the only target of Lucid since v0.8) with `target/release/lucidc`. The six simnet scenarios (162 steps, including 59 expected errors and one VM abort) give results, events and STX balances identical to the original, replayed in its original epoch (6 comparisons; 12 while the port was also compiled for 4.0, with the same result). The ABI is identical, constants included (type and value). Backticks go from 165 to 8, then to 0 with the naming rule of v0.11 (`@name`). With the standard library (step "assets 4a": `stx.*`, `contract.*`, `block.*`, `x!`, value methods, list literals, wider `clarity::`), `clarity::` forms go from 34 to 3 (42 in v0.7), then to 0 with the spread of v0.11, and `clarity` blocks from 24 to 11. With asset outflows (`as contract with … { … }`, `restrict assets`, `burn`), blocks go from 11 to 4: the seven `as-contract?` are written in Lucid, body included, and the Clarity produced is the same, token for token. With the lists of v0.10 (`map`, `filter`, `fold` with named functions, `as_max_len`, brackets on a sequence), blocks go from 4 to 0: **none of the eight ports contains a `clarity` block any more**, and the eight `.clar` produced are byte-identical. No code generation bug was met.

The second survey, the six contracts of the Esbee DAO system (3,756 lines of Clarity, deployed on mainnet in Clarity 6), ported to Lucid 0.13, has its own section: [The Esbee DAO system](#the-esbee-dao-system-lucid-013), frictions E1 to E13.

Replay everything (20 s):

```bash
npm run test:corpus --prefix tests     # or: corpus/check.sh
```

Abbreviations: SD `stx-defi`, MG `megapont-nft`, SM `send-many`, ZR `bns-zonefile-resolver`, ED `executor-dao`, MS `zest-dao-multisig`, EX `zest-dao-executor`, TR `zest-dao-treasury`.

**Reading note.** The sections of this log written before step 11d quote the sources, the diagnostics and the standard library in the spelling of their step, in camelCase (`megapontApeClub.ownerOf(id)`, `xs.asMaxLen(20)`): they are dated records. The current spelling is that of the corpus sources and of [Naming](../docs/naming.md). Until the Publication the compiler's messages were in French; the diagnostics of earlier versions quoted below are English translations of those records, so their wording can differ from what the compiler prints today. Where a cell shows the output of the current compiler, it is its exact English text; the current output of every reproduction is in [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt).

## Porting rules

- The ABI is kept identical: names and types of the exported functions, names of the parameters, maps, variables, tokens and tuple fields. Since v0.8 it is written without backticks, in camelCase until v0.10 and in snake_case since v0.11.
- Private functions and local bindings take the names of the original (`calculate_accrued_interest` publishes `calculate-accrued-interest`, like the original). The port keeps four private factoring functions absent from the originals (SD: `deposit_of`, `loan_of`, `pay_out`; MG: `pay`).
- Error constants are error values, as in the originals: `(define-constant ERR-AUTH (err u200001))` becomes `const ERR_AUTH = err(200001);` (the literal is a `uint` through its uses, since v0.9) and is used as is in `require(c, ERR_AUTH)` and `x ?? return ERR_AUTH`.
- `executor-dao` (Clarity 1) is ported to the current forms: `current-contract`, `as-contract?`, `stacks-block-height`.

### Constant names: `ERR_X`, not `` `ERR-X` ``

A Lucid constant is published under its exact spelling. `const ERR_AUTH` therefore publishes `ERR_AUTH` where the original publishes `ERR-AUTH`. The original name could only be obtained between backticks, at the declaration and at every use.

Decision: ordinary Lucid names (`ERR_AUTH`). Supporting measurement: 37 of the 44 constants of the originals contain a hyphen; keeping their exact name would require 100 identifiers between backticks (37 declarations and 63 uses), against 8 for the whole corpus at the time (0 since v0.11) and 165 in v0.7. That would bring back the noise that v0.8 removes, for a name that no caller can observe: a constant is readable only by its own contract and appears neither in results nor in events. Only the interface produced by Clarinet's analysis mentions it.

Consequence: the Clarity produced differs from the original by the separator of 37 constant names (and by the case of 8 of them, written in lowercase in SD, ED and MG). Type and value are identical and checked. See N1 for the language-side proposal.

**v0.11: decision confirmed (N1 closed).** A constant is written in capitals, `[A-Z][A-Z0-9]*(_[A-Z0-9]+)*`, and published as written: this is the convention of the Clarinet 4.2 linter (constants in SCREAMING_SNAKE_CASE, everything else in kebab-case). A constant written otherwise is refused (`` constant `maxSupply` is written MAX_SUPPLY: it is published as written (Clarity/Clarinet convention) ``). The original name remains reachable without backticks, through `@name("ERR-AUTH") const ERR_AUTH = err(200001);`; the port does not use it, for the same reason as before: no caller observes the name of a constant.

## Naming rule (v0.11, step 11a)

A name is written in one way only: a reference repeats the declared spelling, the standard library is written in camelCase (at that step), three classes of names are told apart by their form (constants `ERR_X`, type names in PascalCase, other names converted to kebab-case), `@name("…")` publishes a chosen name, and an external name is designated by the spelling whose conversion gives its actual name. Details: [Naming](../docs/naming.md). Breaking change: the old spellings are refused with a message that gives the new one.

State before the step (kept in [metrics-before-naming.txt](metrics-before-naming.txt)) → state after it. Produced by `python3 -I metrics.py --before metrics-before-naming.txt`.

| Contract | Backticks | Distinct names between backticks | Lucid, lines | Lucid, code lines |
|---|---|---|---|---|
| stx-defi | 2 → 0 | 1 → 0 | 98 → 99 | 75 → 75 |
| megapont-nft | 6 → 0 | 1 → 0 | 163 → 163 | 133 → 133 |
| six others | 0 → 0 | 0 → 0 | 527 → 527 | 396 → 396 |
| **Total** | **8 → 0** | **2 → 0** | **788 → 789** | **604 → 604** |

| Contract | Before | After |
|---|---|---|
| MG | ``nonfungible `Megapont-Ape-Club`: Token<uint>;`` then five ``…`Megapont-Ape-Club`.ownerOf(id)…`` | ``@name("Megapont-Ape-Club") nonfungible megapontApeClub: Token<uint>;`` then `megapontApeClub.ownerOf(id)` |
| SD | ``private fn calculateAccruedInterest(`principal`: uint, startBlock: uint)`` and `` `principal` * loanInterestRate… `` | `private fn calculateAccruedInterest(@name("principal") loanPrincipal: uint, startBlock: uint)` and `loanPrincipal * loanInterestRate…` |

**Clarity produced.** Byte-identical, except the name of the three bindings ignored on purpose (`_x` is published `x_` instead of `x`, see N11): `total-due` → `total-due_` (SD, `borrow`), `ok-value` → `ok-value_` (SM, `check-err`), `success` → `success_` (MG, `mint`). The token stays `Megapont-Ape-Club` and the parameter `principal`. Simnet equivalence stays identical on the six comparisons, ABI included; the six contracts of `examples/clarity/` are byte-identical.

**Frictions closed.** N1 (constants, decision `ERR_X` confirmed), N2 (published name outside kebab-case: `@name`), C6 (parameter `principal`: `@name` and a dedicated message), N4 (unconverted trait alias: documented), N6 (native names: the message proposes a name), N7 and N8 (tolerant references, lexically converted fields: a reference is exact, `Raw_Field` is refused), N9 (digits: a word of digits follows `_`), N14 (snake_case: warning `non-camel-case`). Rank 8 (backticks) and rank 10 (constant names) of the ranking are resolved.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| N11 | M | `_x` published `x_` | The three ignored bindings of the corpus change Clarity name (`total-due_`). No observable effect: a local binding is neither in the ABI nor in the events; equivalence stays identical. Clarity refuses `_x` and accepts `x_`, distinct from `x`: an ignored binding can no longer shadow a name that is read. | Nothing to change. |
| N12 | S | `@name` on a field | A tuple field of a Clarity type that is not in kebab-case keeps its backticks, at the declaration and at every access (`` x.`Raw_Field` ``). No case in the corpus. | `@name` on a `struct` field: a later step. |
| N13 | S | Label `contract P` | The label follows the rule of other names: a single capital letter is reserved for constants. The 40 reproductions of `repro/` were called `contract P`: renamed `contract Repro`, without effect on their outputs. | Nothing to change. |
| N14 | S | snake_case kept | `last_id` and `lastId` remain two valid spellings of the same Clarity name; only the reference must repeat the spelling of the declaration. The inverse of the conversion gives camelCase. | **Closed** by a decision of principle: an error when the spelling changes the published name or makes it ambiguous (rules of 11a, unchanged), a warning when it is a matter of style. snake_case and an initial capital remain allowed; the warning `non-camel-case` reports them at the declaration and in an external reference, with the camelCase spelling (inverse of the conversion). `@allow(non-camel-case)`, or `"allow": ["non-camel-case"]` in `lucid.json` for the whole project, silences it. The corpus and the examples produce none; their Clarity does not change. **Decided otherwise in 11d**: snake_case is the only spelling, `non-camel-case` is gone ([snake_case](#snake_case-v011-step-11d)). |

Still open around names: N10 (unknown contract principal used as a value, except a case or separator mistake against a known contract, now refused; since 12d, an imported contract is checked), N12 (`@name` on a struct field) and B6 (Lucid name written in a `clarity` block).

## Storage (v0.11, step 11b)

A map entry is assigned (`m[k] = v;`), a numeric variable is updated (`x += e;`), a tuple is completed (`{ ...p, f: x }`, instead of `clarity::merge`), `m.insert(k, v);` whose result is ignored is reported (`unchecked-insert`), and the supply cap of a token is named (`Token(maxSupply: …)`). Details: [Storage](../docs/storage.md). The new forms are added to the old ones, except the cap: `Token = cap` is refused, because the cap is not an initial supply. No port of the corpus declared a cap (only the Token example has one).

State before the step (kept in [metrics-before-storage.txt](metrics-before-storage.txt)) → state after it. Produced by `python3 -I metrics.py --before metrics-before-storage.txt`.

| Contract | `clarity::` | Lucid, lines | Lucid, code lines |
|---|---|---|---|
| megapont-nft | 1 → 0 | 163 → 163 | 133 → 133 |
| zest-dao-multisig | 2 → 0 | 273 → 273 | 213 → 213 |
| six others | 0 → 0 | 353 → 353 | 258 → 258 |
| **Total** | **3 → 0** | **789 → 789** | **604 → 604** |

| Form | Sites | Before | After |
|---|---|---|---|
| `m.set(k, v);` whose result is not read | 13 (SD 3, MG 4, ZR 2, MS 4) | `loans.set(tx.sender, { amount: amount, lastInteractionBlock: block.burnHeight });` | `loans[tx.sender] = { amount: amount, lastInteractionBlock: block.burnHeight };` |
| `x = x ± e` | 4 (SD 3, MS 1) | `poolReserve = poolReserve - yieldAmount;` | `poolReserve -= yieldAmount;` |
| `clarity::merge` | 3 (MS 2, MG 1) | `proposals.set(id, clarity::merge(proposal, { executed: true }));` | `proposals[id] = { ...proposal, executed: true };` |
| | | `print(clarity::merge(listing, { a: "list-in-ustx", id: id }));` | `print({ ...listing, a: "list-in-ustx", id: id });` |

The two `ok(extensions.set(…))` of ED return the result of `map-set`, like the original: they stay written that way. The three `insert` of the corpus (ED, MG, MS) read their result, in a `require` or an `if`: no `unchecked-insert` warning. In the examples, Fallback migrated its three `hits = hits + 1`, Collectible and Token one `.set` each, and Token its cap (`Token(maxSupply: 1_000_000)`).

**Clarity produced.** Byte-identical: the eight `.clar` of the corpus and the six contracts of `examples/clarity/`. Simnet equivalence stays identical on the six comparisons, ABI included. The corpus has no `clarity::` form left, nor any `clarity` block: everything is written in Lucid.

**Frictions closed.** Q6 (`merge`): `{ ...proposal, executed: true }`. T5 (brackets through an optional): refusal kept, but the message quotes the rewrite in the names of the source, `(history[who] ?? [])[0]`.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| ST1 | S | Field of a variable or of an entry | `config.fee = x` and `proposals[id].executed = true` are the first spellings that come to mind. A shortcut would hide a read and a rewrite of the whole value: a write made while computing `x` would be lost (verified in simnet on `(var-set s (merge (var-get s) …))`), and a missing entry would require choosing between a VM abort, a lost write and an exit. | Nothing to change: refused with the rewrite as a spread (`let entry = m[k] ?? return ERR; m[k] = { ...entry, f: x };`). |
| ST2 | S | Base of a spread evaluated first | In `config = { ...config, fee: bump() }`, if `bump` writes `config`, its write is lost: the base is read before the call, as in `merge`. Clarity behaviour, executed by `tests/storage.mjs`. | Documented; compute first (`let fee = bump();`). A warning when a field calls a function that writes the base would be possible, to be measured on a corpus that has such cases. |
| ST3 | S | `m[k] = none` on a `Map<K, V?>` | Stores `none`: the entry exists and is `some(none)`. It is not a deletion. | Documented; `m.delete(k)` deletes. |
| ST4 | S | `m.set` in a `readonly` function | Only an assignment written in the body of a `readonly` function was refused by the type checker; `m.set(k, v)` and a function that writes, called from the body, were left to Clarinet (`expecting read-only statements`). The mutations showed it: 19 refusals by Clarinet alone out of 2,000 trials came from a public function made `readonly` (18 at the close of v0.11, 14 before step 12c). | **Closed (v0.12, 12c)**: an effect analysis in the type checker, with the rule of the read-only checker of stacks-core 4.1.0, refuses each write of a `readonly` function at its position, with the chain of calls ([Read-only functions](../docs/types.md#read-only-functions-what-clarity-counts-as-a-write)). The 14 cases of the mutations are refused before Clarinet; none of the remaining refusals by Clarinet alone is an effect (see [Safety](#safety-v012-step-12c)). |

## Control flow (v0.11, step 11c)

A single rule decides where `return` is written: a block is terminal (its value is the result of the function), a statement block (its value is ignored) or a value block (its value is read), and `return` is refused only at the end of a value block. Any statement can be written in any block; `if let` accepts `else`, `else if`, `else if let`, and also opens a response (`ok`, `err`); a `match` can be used as a statement, a branch being possibly a single statement; a statement whose branches all return ends its block. Two warnings: `fold-order` and `unused-allow`; `@allow` can be written before a statement. Details: [Control flow](../docs/control-flow.md). Everything is additive: the new forms were all refused.

State before the step (kept in [metrics-before-flow.txt](metrics-before-flow.txt)) → state after it. Produced by `python3 -I metrics.py --before metrics-before-flow.txt`.

| Contract | Lucid, lines | Lucid, code lines |
|---|---|---|
| bns-zonefile-resolver | 68 → 64 | 52 → 48 |
| zest-dao-multisig | 273 → 275 | 213 → 214 |
| six others | 448 → 448 | 339 → 339 |
| **Total** | **789 → 787** | **604 → 601** |

| Form | Sites | Before | After |
|---|---|---|---|
| `require` on a value `match` (C7) | 2 (ZR) | `require(match namespaceProps.namespaceManager { some(manager) => contract.caller == manager, none => contract.caller == nameOwner }, ERR_NOT_AUTHORIZED);` | `match namespaceProps.namespaceManager { some(manager) => require(contract.caller == manager, ERR_NOT_AUTHORIZED), none => require(contract.caller == nameOwner, ERR_NOT_AUTHORIZED), }` |
| Function-level `@allow(unwrap-panic)` covering two `!` (T7, W2) | 1 (MS `approve`) | `@allow(unwrap-panic)` before `public fn approve` | one `@allow(unwrap-panic)` before each of the two `let` |

**Clarity produced.** Byte-identical for seven of the eight `.clar` of the corpus and for the six contracts of `examples/clarity/`. `zonefile-resolver` changes in two places, on purpose: `(asserts! (match mgr manager (is-eq contract-caller manager) (is-eq contract-caller name-owner)) ERR_NOT_AUTHORIZED)` becomes `(match (get namespace-manager namespace-props) manager (asserts! (is-eq contract-caller manager) ERR_NOT_AUTHORIZED) (asserts! (is-eq contract-caller name-owner) ERR_NOT_AUTHORIZED))`, and likewise in `revoke-name` with the `or` of the import. This is, token for token, the form of the original (lines 95 to 101 and 137 to 143 of `original.clar`), except for the constant name (`ERR_NOT_AUTHORIZED` for `ERR-NOT-AUTHORIZED`, N1). The behaviour is the same (same comparisons, same error, subject evaluated once): simnet equivalence stays identical on the six comparisons, ABI included. The third site of the same shape in the original, `(match current-zonefile c-zonefile (asserts! …) true)`, could be written `match currentZonefile { some(c) => require(!c.revoked, ERR_NAME_REVOKED), none => {} }`; it keeps its `if let`, which gives `(begin (asserts! …) true)` (see F3, planned for v0.13).

No new warning in the corpus: the functions given to `fold` are written in the order of Clarity (`checkErr(result, prior)` of SM), and every `@allow` silences a warning.

**Frictions closed.** C7 (`require` as a `match` branch, `if let … else`): form of the original. N5 (`return` in the block of an `if let`, guard nested in an `if` with effects): `asserts!` in place, S1 in terminal position. A2 (guard in the body of `as contract`): accepted, `return` refused only at the end of the body. T1 (order of the parameters of `fold`): warning `fold-order`, and a single error when only the reverse order type-checks. W2 and T7 (function-level `@allow` too wide): `@allow` per statement, and `unused-allow` for an `@allow` with nothing to silence. Rank 9 of the ranking (branches with effects) is resolved.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| F1 | S | Depth at deployment | The simnet (Clarinet 4.2.0) refused to deploy a contract whose nesting exceeds eighteen nested statement `if` (`(if c (begin … true) true)`, a depth of about 42): `Runtime error while interpreting … Failed to deserialize vm.Value`, whereas `clarinet check` accepts a hundred levels. S1 and the guard `if c { A; return e; }` in terminal position place the rest of the block in a branch: a long series of guards with statements nests that much. Simple guards and chains stay flat (`asserts!`). | **Closed (v0.12, 12c)**: the limit of the simnet is that of its WebAssembly build (JSON read back with the recursion limit of `serde_json`), 41 lists in a function body, 39 or 40 around some values; a node and `clarinet check` accept 132. S1 gives way to the flat form beyond the simnet limit; nesting written in the source gets the warning `deep-nesting`, and an error beyond 132 ([Depth](../docs/control-flow.md#depth-of-the-produced-clarity), [Safety](#safety-v012-step-12c)). |
| F2 | S | S1 and the binder `_` | S1 places the rest of the block in the only branch that continues if that branch binds no name of the source; a binder `_` or the fresh binder of `if let ok(v)` (`lucid-err-N`) is not one, because no name of the source can shadow it. A binder `_x` is one (published `x_`, and the rest could bind `_x` again). | Nothing to change. |
| F3 | S | `if let some(v) = o { require(…); }` | Gives `(match o v (begin (asserts! …) true) true)`, where the original writes `(match o v (asserts! …) true)`. The statement `match` gives that form (`some(v) => require(…), none => {}`), at the cost of a written `none` branch. ZR keeps its `if let`. | Lowering an `if let` block reduced to a `require` without `begin` would change the Clarity of an already accepted program; left open at the close of v0.11. **Decided: v0.13** ([PLAN](../PLAN.md), readable published Clarity): an `if let` whose body is a single `require` lowers to a bare `asserts!`, without `(begin … true)` — the form the original writes. The Clarity of already accepted programs with that shape changes at that point. **Closed (v0.13, 13a)**: a statement block whose only form is an `asserts!`, a `var-set` or a `map-set` (a `require`, a guard, an assignment, `m.set`) is that form; ZR's `update-zonefile` gives `(match current-zonefile c-zonefile (asserts! (not (get revoked c-zonefile)) ERR_NAME_REVOKED) true)`, the form of its original ([Readable published Clarity](#readable-published-clarity-v013-step-13a)). |
| F4 | S | Value `match` used as a statement | `match memo { some(t) => print(t), none => 0x }` followed by a statement without `;`: dedicated message. Its branches are values; turning it into a statement `match` would change the Clarity of ClarityCoin (`(begin (print t) true)`). | Nothing to change. |

### Outputs of `repro/` that change

Six outputs of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) change; the others are identical. The sources keep their spelling: they document the friction.

| Reproduction | Before (11b) | After (11c) |
|---|---|---|
| `09-if-let-else` | `6:11: expected identifier` | Compiles: `(match (map-get? m a) v (begin (print v) true) (begin (print u0) true))` (C7) |
| `14-return-in-if-let` | `5:13: return forbidden in the statement block of if let` | Compiles: `(match (map-get? m a) v (ok v) (ok a))`, S1 (N5) |
| `15-require-match-branch` | `5:24: expected identifier` | Compiles: `(match manager m (asserts! (is-eq contract-caller m) ERR_A) (asserts! (is-eq contract-caller owner) ERR_A))` (C7) |
| `17-nested-guard` | `5:25: return exits the function: …` | Compiles: `(if (> a u1) (begin (asserts! (not (> a u5)) (err u1)) (var-set total a) true) true)` (N5) |
| `30-return-in-assets-block` | ``4:31: return is not accepted in the body of `as contract` …`` | Compiles: `(as-contract? ((with-stx amount)) (asserts! (not (is-eq amount u0)) (err u1)) (try! (stx-transfer? amount tx-sender to)))`, with the expected warning `sender-in-as-contract` (A2) |
| `36-fold-order` | Compiles, without warning | Same Clarity, with `fold-order`: `` `sub` is called as sub(element, accumulator), but its first parameter is named `acc`… `` (T1) |

## snake_case (v0.11, step 11d)

Names are written in strict snake_case, standard library included: a constant in `SCREAMING_SNAKE`, a type in PascalCase, any other name in `[a-z][a-z0-9]*(_[a-z0-9]+)*`, published by replacing each `_` with `-`, and nothing else. A capital letter in such a name is an error that gives the exact spelling, acronyms included (`getNFTById` → `get_nft_by_id`). The warning `non-camel-case` of step 11a disappears, together with the snake_case tolerance it reported. The decision rests on a comparative study of the two styles: the `_` ↔ `-` correspondence has no exception, where camelCase had three (acronyms, words of digits, one-letter words), and a name has only one spelling left.

The earlier sections of this log keep the camelCase spelling of their step (see the reading note at the top).

State before the step (kept in [metrics-before-snake.txt](metrics-before-snake.txt)) → state after it: no measurement moves (lines, backticks, blocks, `clarity::`), only the spelling of names changes.

| Contract | Names rewritten | Examples |
|---|---|---|
| zest-dao-multisig | 114 | `signerCount` → `signer_count`, `pendingImplUpdate` → `pending_impl_update`, `approvals.append(tx.sender).asMaxLen(20)!` → `….as_max_len(20)!` |
| megapont-nft | 71 | `megapontApeClub.ownerOf(id)` → `megapont_ape_club.owner_of(id)`, `buyInUstx` → `buy_in_ustx` |
| stx-defi | 64 | `calculateAccruedInterest` → `calculate_accrued_interest`, `block.burnHeight` → `block.burn_height` |
| bns-zonefile-resolver | 45 | `namespaceProps.namespaceManager` → `namespace_props.namespace_manager` |
| executor-dao | 21 | `setExtension` → `set_extension`, `allAssetsUnsafe` → `all_assets_unsafe` |
| three others | 25 | `sendMany` → `send_many`, `checkErr` → `check_err` |
| **Total** | **340** (22 of them from the standard library) | |

**Clarity produced.** Byte-identical: the eight `.clar` of the corpus and the six contracts of `examples/clarity/`. Simnet equivalence stays identical on the six comparisons, ABI included. The 349 `.luc` sources of the repository were compiled before and after with the binary of each state: every program that compiles gives the same Clarity, and every diagnostic differs only by the spelling of names, the column that this spelling shifts, or the new rule.

**Frictions.** N14 is decided otherwise: snake_case is no longer tolerated, it is the only spelling. N9 (digits) and the acronym rule have no object any more: `sip_010_trait` and `sip010_trait` designate `sip-010-trait` and `sip010-trait`, with no rule to learn. N13 changes meaning: the `contract` label is written in PascalCase, like a type, one capital per word (`contract Repro`, `contract ClarityCoin`); `contract P` becomes valid again, `contract vault` and `contract NFTMarket` are refused with the spelling.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| N15 | S | Manifest keys | `lucid.json` keeps `denyWarnings` in camelCase, while the `Clarinet.toml` produced and the `.json` of dependencies write their keys in snake_case (`cache_dir`, `clarity_version`). | **Closed (0.11.0)**: `"deny_warnings": true`. The old key, whatever its value, is refused with its own message instead of the generic error for an unknown key: `` lucid.json: `denyWarnings` is written `deny_warnings` since 0.11 ``. The other keys (`epoch`, `contracts`, `dependencies`, `allow`, `name`, `source`, and `epoch`, `clarity_version` of the `.json` of a dependency) were already in snake_case. Tested by `src/project.rs` and `tests/warnings.mjs`. |
| N16 | S | Actual name in snake_case | An actual name written with `_` (`a_sum_no_deci` of ALEX, `cost_analysis_*` of costs-4, the field `error_code` of the VM) has no Lucid spelling: `a_sum` would publish `a-sum`. It goes through backticks, like an actual name in camelCase. | Nothing to change; the external reference message names the close actual name and its spelling. |

### Outputs of `repro/` that change

Fourteen outputs of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) change, through the spelling of the names they quote; the others are identical. The sources move to snake_case, except the names that are the subject of the friction: the camelCase references of `20` and `getNFTs` of `21`. In `05` and `16`, the Lucid name written by mistake in a `clarity` block follows its declaration (`is_good`, `asset_contract`).

| Reproduction | Before (11c) | After (11d) |
|---|---|---|
| `02`, `04`, `05`, `16`, `18`, `19`, `25`, `26`, `27`, `35`, `39` | Names and standard library quoted in camelCase (`` `isOk` becomes `is-ok` ``, `` write `newImpl` ``, `unresolved function 'isGood`, `isSome(), …`, `xs.asMaxLen(20)`) | The same diagnostics, in snake_case (`` `is_ok` becomes `is-ok` ``, `` write `new_impl` ``, `unresolved function 'is_good`, `is_some(), …`, `xs.as_max_len(20)`); `39` shifts by two columns |
| `20-tolerant-reference` | `` 3:45: `Raw_Field`: capital letter after `_`. Write `rawField` (→ raw-field) `` | `` 3:45: `Raw_Field`: capital letter in a name. Names are written in snake_case: write `raw_field` (→ raw-field) `` |
| `21-digits` | `` 4:62: `getNFTs`: two capital letters in a row. An acronym is written like a word (`getNfts` → get-nfts); … `` | `` 4:63: `getNFTs`: capital letter in a name. Names are written in snake_case: write `get_nfts` (→ get-nfts); … `` |
| `23-constant-variable-case` | `` `Timelock` is not declared. The state variable `timelock` (line 3) gives the same Clarity name `timelock`: write `timelock` `` | `` `Timelock` is not declared; close name: state variable `timelock` (line 3); write `timelock` ``: two spellings no longer give the same name |

## Blocks and encoding (v0.12, step 12b)

The last four primitives that needed a `clarity` block get a Lucid form, and so does `to-consensus-buff?`: `block.info(h).time`, `block.tenure_info(h).vrf_seed`, `block.burn_info(bh).header_hash`, `from_consensus_buff<T>(b)` and `to_consensus_buff(x)` ([Standard library](../docs/stdlib.md#blocks-read-at-a-height)). The forms come from a design study: one family per Clarity function under the root `block`, then the property; the type to decode between angle brackets. Its measurements on 105,669 unique contracts of mainnet: `get-stacks-block-info?` in 724 contracts (`id-header-hash` 681 uses, `time` 504), `from-consensus-buff?` in 633 (a tuple in 525), `to-consensus-buff?` in 464, `get-burn-block-info?` in 78, `get-tenure-info?` in 29; the result of `get-stacks-block-info?` is forced at once in 97% of the cases (`unwrap-panic`, `unwrap!`, `default-to`), which `!`, `?? return e` and `?? default` write on a `T?`.

No port of the corpus reads a block at a height or decodes a buffer: the eight `.clar` and the six contracts of `examples/clarity/` are byte-identical, and the simnet equivalence is unchanged on the six comparisons. The frictions found are D1 (documented), D2 and D3 ([`clarity` block](#clarity-block-0-against-24)). Two warnings answer bugs measured on mainnet: `unreadable-height`, for the time of the current block, always `none`, read in 52 contracts (16 distinct sources, 18 deployers, often hidden by `(default-to u0 …)`); `height-domain`, for `tenure-height` given to `get-tenure-info?`, which takes a Stacks height (2 contracts; in simnet, where the heights advance together, nothing shows it).

### Outputs of `repro/` that change

| Reproduction | Before (12a) | After (12b) |
|---|---|---|
| `26-reserved-root` | `` `block` is a reserved root of Lucid (block.height, block.time, block.burn_height, block.tenure_height); rename the binding `` | The list of the members of `block` gains the three families: `…, block.tenure_height, block.info(height).property, block.tenure_info(height).property, block.burn_info(burn_height).property); rename the binding` |

## Measurements per contract, before → after the lists (v0.10)

State before the step (kept in [metrics-before-lists.txt](metrics-before-lists.txt)) → state after it. Produced by `python3 -I metrics.py --before metrics-before-lists.txt`.

| Contract | `clarity` blocks | `clarity::` | Lucid, lines | Lucid, code lines | Functions with a block |
|---|---|---|---|---|---|
| stx-defi | 0 → 0 | 0 → 0 | 98 → 98 | 75 → 75 | 0 → 0 |
| megapont-nft | 0 → 0 | 1 → 1 | 163 → 163 | 133 → 133 | 0 → 0 |
| send-many | 1 → 0 | 0 → 0 | 20 → 20 | 15 → 15 | 1 → 0 |
| bns-zonefile-resolver | 0 → 0 | 0 → 0 | 68 → 68 | 52 → 52 | 0 → 0 |
| executor-dao | 1 → 0 | 0 → 0 | 84 → 84 | 57 → 57 | 1 → 0 |
| zest-dao-multisig | 2 → 0 | 2 → 2 | 274 → 273 | 215 → 213 | 2 → 0 |
| zest-dao-executor | 0 → 0 | 0 → 0 | 46 → 46 | 34 → 34 | 0 → 0 |
| zest-dao-treasury | 0 → 0 | 0 → 0 | 36 → 36 | 25 → 25 | 0 → 0 |
| **Total** | **4 → 0** | **3 → 3** | **789 → 788** | **606 → 604** | **4 → 0** |

Four blocks fewer and two code lines (the `as-max-len?` block of MS spanned three lines). The eight ports are entirely in Lucid; three `clarity::merge` (MG 1, MS 2) and eight backticks remain. `metrics.py --detail` finds no Clarity form in a block any more.

| Contract | Before | After | Clarity produced |
|---|---|---|---|
| SM | `return clarity<Result<bool, uint>> { (fold check-err (map send-stx recipients) (ok true)) };` | `return recipients.map(sendStx).fold(checkErr, ok(true));` | `(fold check-err (map send-stx recipients) (ok true))` |
| ED | `return ok(clarity<List<bool, 200>> { (map set-extensions-iter extension-list) });` | `return ok(extensionList.map(setExtensionsIter));` | `(ok (map set-extensions-iter extension-list))` |
| MS | `clarity<List<bool, 20>> { (map set-signer signer-list) };` | `signerList.map(setSigner);` | `(map set-signer signer-list)` |
| MS | `let napprovals = clarity<List<principal, 20>> { (unwrap-panic (as-max-len? (append approvals tx-sender) u20)) };` | `let napprovals = approvals.append(tx.sender).asMaxLen(20)!;` | `(unwrap-panic (as-max-len? (append approvals tx-sender) u20))` |

The `.clar` of SM, ED and MS are byte-identical to those before the step (empty `git diff` on the eight files): the text that the blocks copied is the one the Lucid forms produce. Simnet equivalence stays identical on the six comparisons. Two gains outside the measurements: names are written in Lucid (`sendStx`, `signerList`; no more `send-stx` or `signer-list` to work out by hand, friction N3), and types are no longer announced by hand in `clarity<…>` but inferred and checked (`List<bool, 200>` for ED, `Result<bool, uint>` for SM), including the signature of the functions given to `map` and `fold`.

Forms used in the corpus: `map` 3 (SM, ED, MS), `fold` 1 (SM), `asMaxLen` 1 (MS). `filter`, n-ary `map`, brackets on a sequence, `slice`, `replaceAt` and native functions given by name have no use there: they are covered by `tests/lists.mjs`, `tests/typing/` and the matrix.

## Measurements per contract, before → after the asset outflows

State before the step (kept in [metrics-before-assets.txt](metrics-before-assets.txt)) → state after it. Produced by `python3 -I metrics.py --before metrics-before-assets.txt`.

| Contract | `clarity` blocks | `clarity::` | Lucid, lines | Lucid, code lines | Functions with a block |
|---|---|---|---|---|---|
| stx-defi | 1 → 0 | 0 → 0 | 95 → 94 | 74 → 73 | 1 → 0 |
| megapont-nft | 0 → 0 | 1 → 1 | 163 → 163 | 133 → 133 | 0 → 0 |
| send-many | 1 → 1 | 0 → 0 | 20 → 20 | 15 → 15 | 1 → 1 |
| bns-zonefile-resolver | 0 → 0 | 0 → 0 | 68 → 68 | 52 → 52 | 0 → 0 |
| executor-dao | 4 → 1 | 0 → 0 | 85 → 79 | 60 → 54 | 4 → 1 |
| zest-dao-multisig | 2 → 2 | 2 → 2 | 267 → 267 | 211 → 211 | 2 → 2 |
| zest-dao-executor | 1 → 0 | 0 → 0 | 45 → 43 | 35 → 33 | 1 → 0 |
| zest-dao-treasury | 2 → 0 | 0 → 0 | 39 → 33 | 30 → 24 | 1 → 0 |
| **Total** | **11 → 4** | **3 → 3** | **782 → 767** | **610 → 595** | **10 → 4** |

Seven blocks and 15 code lines fewer. SD, EX and TR have no block left; with MG and ZR, five ports out of eight are entirely in Lucid. The four remaining blocks are lists: three `map` / `fold` (SM, ED, MS) and one `as-max-len?` (MS), resolved since by v0.10 (previous section). Backticks and `clarity::` unchanged (8 and 3).

Forms used: `as contract` 7 (SD 1, ED 3, EX 1, TR 2), with `stx(amount)` 2 (SD, TR), `ft(assetContract, "*", amount)` 1 (TR) and `allAssetsUnsafe` 4 (ED 3, EX 1). The bodies now contain, in Lucid, 7 `?`, 5 contract calls through a trait (`proposal.execute(sender)`, `extension.callback(sender, memo)`, `script.execute()`, `token.transfer(…)` twice), 1 call of a function of the contract (`execute(proposal, sender)`) and 1 `stx.transfer`. `restrict assets` and `burn` have no use in the corpus: they are covered by `tests/assets.mjs` and by the matrix.

The Clarity produced is identical to the one before the step, up to layout (comparison of the eight outputs after whitespace normalisation): `(as-contract? ((with-stx amount)) (try! (stx-transfer? amount current-contract recipient)))`, `(try! (as-contract? ((with-all-assets-unsafe)) (try! (contract-call? script execute)) true))`. Simnet equivalence stays identical on all comparisons (12 at the time of this step, port on 4.0 and 4.1; 6 since Clarity 7 is the only target).

## Measurements per contract, before → after the standard library

v0.8 state before the step (kept in [metrics-before-stdlib.txt](metrics-before-stdlib.txt)) → state after it. Produced by `python3 -I metrics.py --before metrics-before-stdlib.txt`. `clarity::` counts both spellings, `` clarity::`name` `` and `clarity::name`.

| Contract | `clarity` blocks | `clarity::` | Lucid, lines | Lucid, code lines | Functions with a block |
|---|---|---|---|---|---|
| stx-defi | 3 → 1 | 5 → 0 | 95 → 95 | 74 → 74 | 3 → 1 |
| megapont-nft | 3 → 0 | 3 → 1 | 163 → 163 | 133 → 133 | 3 → 0 |
| send-many | 2 → 1 | 0 → 0 | 20 → 20 | 15 → 15 | 2 → 1 |
| bns-zonefile-resolver | 0 → 0 | 2 → 0 | 68 → 68 | 52 → 52 | 0 → 0 |
| executor-dao | 7 → 4 | 3 → 0 | 85 → 85 | 60 → 60 | 5 → 4 |
| zest-dao-multisig | 4 → 2 | 20 → 2 | 268 → 267 | 212 → 211 | 4 → 2 |
| zest-dao-executor | 1 → 1 | 1 → 0 | 45 → 45 | 35 → 35 | 1 → 1 |
| zest-dao-treasury | 4 → 2 | 0 → 0 | 39 → 39 | 30 → 30 | 1 → 1 |
| **Total** | **24 → 11** | **34 → 3** | **783 → 782** | **611 → 610** | **19 → 10** |

Thirteen blocks and 31 `clarity::` fewer, for one code line: the gain is in reading, not in length. ZR has neither a block nor a `clarity::` left, MG has no block left. Backticks are unchanged (8).

Forms used in the migrated corpus: `stx.transfer` 4 (SD 2, MG 1, SM 1), `contract.of` 8 (MG 2, ED 3, MS 1, TR 2), `contract.self` 4 (SD 2, ED 2), `block.burnHeight` 5, `block.time` 5, `block.height` 1, `x!` 6 (SD 2, MS 4), `.isNone()` 5, `.isSome()` 2, `.len()` 3, `.indexOf(…)` 2, a list literal `[tx.sender]` (MS), `clarity::merge` without backticks 3.

The Clarity produced is identical to the one before the step, except two tokens in MS: `index-of` becomes `index-of?`, the method `indexOf` emitting the current name of the same function (the original uses the historical alias). To keep the alias, write `clarity::indexOf(xs, x)`.

## Measurements per contract, v0.7 → v0.8 (before the standard library)

"Code" excludes blank lines and comments. "Backticks" counts the identifiers between backticks, outside `clarity::`. Table frozen at the v0.8 state before the standard library; `python3 -I metrics.py --before metrics-v0.7.txt` gives today the comparison v0.7 → current state.

| Contract | Backticks (distinct names) | `clarity` blocks | `clarity::` | Lucid, lines | Lucid, code lines | Functions with a block |
|---|---|---|---|---|---|---|
| stx-defi | 20 (4) → 2 (1) | 3 → 3 | 6 → 5 | 96 → 95 | 75 → 74 | 3 → 3 |
| megapont-nft | 36 (11) → 6 (1) | 3 → 3 | 5 → 3 | 167 → 163 | 138 → 133 | 3 → 3 |
| send-many | 0 → 0 | 2 → 2 | 0 → 0 | 21 → 20 | 16 → 15 | 2 → 2 |
| bns-zonefile-resolver | 18 (8) → 0 | 0 → 0 | 6 → 2 | 69 → 68 | 53 → 52 | 0 → 0 |
| executor-dao | 8 (4) → 0 | 7 → 7 | 3 → 3 | 86 → 85 | 61 → 60 | 5 → 5 |
| zest-dao-multisig | 73 (21) → 0 | 4 → 4 | 21 → 20 | 269 → 268 | 213 → 212 | 4 → 4 |
| zest-dao-executor | 7 (3) → 0 | 1 → 1 | 1 → 1 | 46 → 45 | 36 → 35 | 1 → 1 |
| zest-dao-treasury | 3 (2) → 0 | 4 → 4 | 0 → 0 | 40 → 39 | 31 → 30 | 1 → 1 |
| **Total** | **165 (53) → 8 (2)** | **24 → 24** | **42 → 34** | **794 → 783** | **623 → 611** | **19 → 19** |

The originals are 1,098 lines long, 722 of them code. The gain in lines of v0.8 is small (12 code lines): eight `@abi(kebab)` removed and a few `match` replaced by `?? return`. The gain is in reading: 157 backticks fewer and 8 `clarity::` fewer.

The eight remaining backticks: `` `Megapont-Ape-Club` `` (MG, 6: the token is published with capitals) and `` `principal` `` (SD, 2: parameter of a private function, a Lucid reserved word).

The execution costs shown by `equivalence.mjs` are not comparable between original and port: the Lucid output loses the comments (hence size) and the originals run in their original epoch.

## Equivalence and ABI

`equivalence.mjs` plays each scenario on the original, in its original epoch, then on the port compiled for Clarity 7 (epoch 4.1). The originals remain references in their version: `stx-defi` and `send-many` in Clarity 4 (epoch 3.3), `megapont-nft`, `bns-zonefile-resolver` and `executor-dao` in Clarity 2 (epoch 2.5), `zest-dao` in Clarity 6 (epoch 4.0). The test contracts and traits of each simnet follow the version of the contract compared.

| Suite | Steps (ok, err) | Results, events, balances | ABI |
|---|---|---|---|
| stx-defi | 22 (8, 6) | identical | identical; 3 constants; 1 original private function, 3 added |
| send-many | 4 (2, 2) | identical | identical; 2 original private functions |
| megapont-nft | 38 (11, 14) | identical | identical; 15 constants; 3 original private functions, 1 added |
| bns-zonefile-resolver | 24 (10, 8) | identical | identical; 7 constants |
| executor-dao | 17 (3, 9) | identical | identical; 3 constants; 2 original private functions |
| zest-dao (3 contracts) | 57 (15, 20) | identical | identical; 16 constants; 5 original private functions |

The ABI comparison relies on the interface returned by the Clarinet SDK. It is stricter than in v0.7:

| Element | v0.7 | v0.8 |
|---|---|---|
| Public and read-only functions, maps, variables, tokens | identical | identical |
| Constants | not compared (they had changed name and type) | identical type and value (value read in both sources); name identical up to case and separator |
| Private functions | not compared (Lucid names) | those of the original must exist identically: name, parameters, types; the port may add some |
| Epoch of the port | 4.1 (4.0 for Zest) | 4.1 for all suites (4.0 and 4.1 until the Clarity 6 target was removed) |

Checking the check: after changing an error code and the signature of a private function in SD, the suite does report the ABI, the private function and the two divergent steps.

Exit forms in the Clarity produced, compared with the originals: 47 `asserts!` against 49 (ZR merges four into two `require(match …)`), 10 `unwrap!` against 10, 39 `try!` against 37. All of them now receive the error constant itself, as in the original. `send-many` produces the same Clarity as the original, up to formatting; this still holds with `stx.transfer(recipient.ustx, tx.sender, recipient.to)`.

## Frictions resolved by v0.8

| # (v0.7) | Friction | v0.7 occurrences | State in v0.8 |
|---|---|---|---|
| A1 | Kebab name of a variable, a map or a token | 67 | Resolved: `state poolReserve` publishes `pool-reserve`. The token `Megapont-Ape-Club` remains (N2). |
| A2 | Kebab tuple field | 37 | Resolved: `update.scheduledAt`, `{ newImpl: newImpl }`. |
| A3 | Kebab parameter of an exported function | 31 | Resolved. |
| A4 | Kebab contract, trait or external method | 30 | Resolved: `.BNS-V2.getBnsInfo(name, namespace)`, `.dao-traits::proposal-script`, `comm.pay(id, price)`. Resolution is done against the stub and against the real BNS-V2. |
| C1, B1 | Error constants `(err uN)` and `require` | 30 constants, 58 sites | Resolved: `const ERR_X = err(N);`, `require(c, ERR_X)` emits `(asserts! c ERR_X)`. The separator of the published name remains (N1). |
| Q1 | `unwrap!` | 8 | Resolved: `market[id] ?? return ERR_LISTING`. The 8 ``clarity::`unwrap!` `` are gone. |
| C2 | Early exit with a value that is not an error | 3 | Resolved: `if startBlock == 0u { return ok(0u); }` emits the `asserts!` of the original; `ownerOf(id) ?? return false` emits `(unwrap! … false)`. |
| C4, B6 | Two spellings for the functions of the contract in a block | 5 | Resolved in substance: in a block, every name is written in Clarity. The message when one forgets remains obscure (B6). |
| B2 | Exported function that becomes a native name (`isOk`) | — | Resolved: Lucid diagnostic at the position of the name. |
| B5 | `a.new-impl` without backticks | — | No longer relevant: `a.newImpl` is enough. |

Uses in the migrated corpus: 46 `require` with a constant, 10 `?? return` (SD 1, MG 4, ZR 4, MS 1), 1 guard (SD).

## Frictions resolved by the standard library (step "assets 4a")

| # | Friction | Occurrences before | State |
|---|---|---|---|
| K2 | `stx-transfer?` outside `as-contract?` | 4 blocks | Resolved: `stx.transfer(amount, tx.sender, contract.self)?;`. Also `stx.transferMemo`, `stx.burn`, `stx.balanceOf`, `stx.account`, `stx.liquidSupply`. The `stx-transfer?` enclosed in the `as-contract?` of SD stayed in its block (K1, resolved since). |
| K3 | `contract-of` | 8 blocks | Resolved: `contract.of(comm) == listing.commission`. The argument must be a `Trait<I>` parameter. |
| K5 | List literal | 1 block | Resolved: `approvals: [tx.sender]`. `[]` is accepted. `as-max-len?` remains (see K5 below). |
| Q2 | `unwrap-panic` | 6 | Resolved: `proposals[id]!`, `pendingImplUpdate!.newImpl`, `(if … { ok(true) } else { err(E) })!`. |
| Q3 | Chain keywords | 13 | Resolved: `block.burnHeight`, `block.time`, `block.height`, `contract.self`. Also `block.tenureHeight`, `chain.id`, `chain.isMainnet`, `chain.isRegtest`, `tx.sponsor`. |
| Q4 | `is-none`, `is-some` | 7 | Resolved: `market[id].isNone()`, `pendingImplUpdate.isSome()`. Also `isOk`, `isErr`. |
| Q5 | `len`, `index-of` | 5 | Resolved: `signerList.len()`, `approvals.indexOf(tx.sender).isNone()`. Also `elementAt`, `concat`, `append`. No `contains`: `indexOf(x).isSome()` is enough. |
| B7 | `clarity::merge(a, b)` without backticks | 3 | Resolved: a plain name after `clarity::` is accepted and converted (`clarity::isStandard`). `merge` stays qualified (Q6). |
| K2 (repro 10) | ``clarity::`stx-transfer?` `` refused | — | Resolved: `clarity::` accepts any function whose registry entry says `"args": "evaluated"` (81 functions, 24 of which the engine treats as "special"). The refusal message for true special forms gives the Lucid form or the block. |

## Frictions resolved by the asset outflows

| # | Friction | Occurrences before | State |
|---|---|---|---|
| K1 | `as-contract?` and its permissions: the whole body switched to Clarity | 7 blocks, 13 enclosed forms | Resolved: `as contract with stx(amount) { stx.transfer(amount, contract.self, recipient)? }`, `as contract with allAssetsUnsafe { proposal.execute(sender)? }`, `as contract with ft(assetContract, "*", amount) { … }`. The block is a `Result<T, uint>`: `return as contract … { … };` in SD and ED, `…}?;` in EX and TR. Also `restrict assets of owner with … { … }`, `nft(…)`, `staking(…)`, `pox`. |
| S7 | No `burn` on tokens | — | Resolved: `coin.burn(amount, owner)`, `art.burn(id, owner)`. |
| C5 | Historical `as-contract` to rewrite | ED 5 | Unchanged on the language side, but the rewrite is now done in Lucid: `(as-contract (contract-call? proposal execute sender))` becomes `as contract with allAssetsUnsafe { proposal.execute(sender)? }`, where the total permission of the old `as-contract` is visible. |

## Frictions resolved by the lists (v0.10)

| # | Friction | Occurrences before | State |
|---|---|---|---|
| K4 | `map` / `fold` with a named function: a block, Clarity names copied, a type announced by hand | SM 1 (both), ED 1, MS 1 = 3 blocks | Resolved: `recipients.map(sendStx).fold(checkErr, ok(true))`, `extensionList.map(setExtensionsIter)`, `signerList.map(setSigner);`. Also `xs.map(f, ys)` (n-ary), `xs.filter(f)`, and `clarity::name` for a simple native function (``xs.fold(clarity::`+`, 0)``). The type checker checks the signature of the function and infers the type of the result. |
| K5 | `(as-max-len? (append xs x) n)` | MS 1 block | Resolved: `approvals.append(tx.sender).asMaxLen(20)!`. The bound is a literal; the result is a `List<T, 20>?`, handled by `!`, `?? return e` or `?? default`. |
| S3 | `xs.append(x)` does not fit in a variable with the same bound (`repro/27-…`) | — | Resolved: the type checker's message names the form. `` … the maximum length of the value (21) exceeds the declared bound (20). `append` returns a list whose bound is the bound of the list plus one. To return to the declared bound: `xs.append(x).asMaxLen(20)`, which returns an optional value (none if the list is already full), to handle with `?? return e`, `?? default` or `!` `` |
| S4 | `xs[0u]` on a list: `` `xs` must be a map `` (`repro/28-…`) | — | Resolved: `xs[i]` lowers to `(element-at? xs i)` when `xs` is not the name of a map, on a list, a buffer or a string; `m[key]` stays `map-get?`. The type checker checks that the value is a sequence and the index a `uint`. `repro/28` compiles: `(element-at? xs u0)`. |
| L3 | Identifiers of an allocation `nft(token, [1, 2])` on a `Token<uint>` | — | Resolved by a warning, `allocation-id-type`, which says to write `[1u, 2u]` (`repro/41-…`). No inference: Clarity accepts identifiers of any type, and reading `[1, 2]` as `uint` would change the Clarity of a program that v0.9 accepted. |
| N3 | Clarity names to rewrite by hand in blocks (`set-signer`, `signer-list`) | 5 identifiers | No longer relevant in the corpus: there is no block left. Still true for anyone who writes a block (B6). |

## Remaining frictions

### `clarity` block (0, against 24)

None. Until v0.11, four active primitives of the registry had only the block (`from-consensus-buff?`, `get-burn-block-info?`, `get-stacks-block-info?`, `get-tenure-info?`); none of the eight contracts uses them. Since v0.12 (step 12b), each has a Lucid form, `block.info(h).time`, `block.tenure_info(h).vrf_seed`, `block.burn_info(bh).header_hash` and `from_consensus_buff<T>(b)`, as does `to-consensus-buff?` (`to_consensus_buff(x)`): no active primitive needs a block any more ([Standard library](../docs/stdlib.md#blocks-read-at-a-height)).

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| D1 | S | `from-consensus-buff?` silently drops an extra tuple field | A buffer that encodes a tuple with an additional field decodes successfully into the declared tuple type, the extra field being dropped. Verified with the Clarinet 4.2.0 console at epoch 4.1: `(from-consensus-buff? {a: uint} (unwrap-panic (to-consensus-buff? {a: u1, b: u2})))` returns `(some { a: u1 })`, while a buffer missing the field `a` (`{b: u2}`) returns `none`. Two different byte strings therefore decode to the same value: a contract that authenticates decoded data (a signature, a hash commitment) and re-serialises the decoded value checks other bytes than those it received. No case in the corpus. | **Documented (v0.12, 12b)** where `from_consensus_buff<T>(b)` is described ([Consensus encoding](../docs/stdlib.md#consensus-encoding)): verify a signature on the bytes received, never on a re-encoding of the decoded value; key a replay guard on what identifies the decoded value (a nonce) or on its canonical encoding, not on the bytes alone. `tests/blocks.mjs` runs the case: an order with an extra `memo` field decodes into the same `Order`, and a guard on the hash of the bytes lets the same order be filled twice. The language does not refuse it: Clarity's behaviour, which a type checker cannot see. |
| D2 | S | A function named like a property that it reads | Clarity sorts the definitions of a contract by the words of their bodies, and takes the name of a property for a reference to the definition of that name: `readonly fn time(h: uint): uint? { return block.info(h).time; }` gives `(define-read-only (time (h uint)) (get-stacks-block-info? time h))`, which Clarinet refuses as recursive (`generated contract: detected interdependent functions (time)`); found while writing the warning tests (step 12b). A function `time` that does not read the property is accepted. Same behaviour for a contract written by hand (`DefinitionSorter`, stacks-core 4.1.0, which skips reserved names only). | Documented ([What can be read](../docs/stdlib.md#what-can-be-read)). A dedicated message before Clarinet would require knowing every definition a property name meets, through calls; left to Clarinet, whose message names the function. |
| D3 | S | `get-tenure-info? miner-spend-winner` does not run in simnet | Reading the property stops the call with an internal error of the simnet of Clarinet 4.2.0 (`FATAL: no winning burnchain token spend record for block`), at any past height. | The suite of step 12b types and compiles it, and does not run it ([tests/blocks.mjs](../tests/blocks.mjs)). |

### Qualified `clarity::` (0, against 34)

| # | Clarity construct | Occurrences | Lucid excerpt | State in v0.11 |
|---|---|---|---|---|
| Q6 | `merge` | MG 1, MS 2 = 3 → **0** | `clarity::merge(proposal, { executed: true })` | **Resolved (11b)**: `{ ...proposal, executed: true }`, with the same Clarity. `clarity::merge` remains available to combine two whole tuples. |

### Backtick (0, against 8)

| # | Case | Occurrences | Lucid excerpt | State in v0.11 |
|---|---|---|---|---|
| N2 | Published name that is not in lowercase kebab-case. Backticks were required at the declaration and at every reference. | MG 6 → **0** | ``let owner = `Megapont-Ape-Club`.ownerOf(id) ?? return ERR_NOT_FOUND;`` | **Resolved**: ``@name("Megapont-Ape-Club") nonfungible megapontApeClub: Token<uint>;`` then `megapontApeClub.ownerOf(id)`. The Clarity is the same, string of the allocation included. |
| C6 | Parameter named `principal` (reserved word) | SD 2 → **0** | ``private fn calculateAccruedInterest(`principal`: uint, startBlock: uint)`` | **Resolved**: `@name("principal") loanPrincipal`. `repro/19` gets a dedicated message instead of "expected identifier". |

### Control flow

| # | Case | Occurrences | Lucid excerpt | Proposed syntax |
|---|---|---|---|---|
| C7 | `require` refused as a `match` branch; `if let` without `else` (`repro/09-…`, `15-…`) | ZR 2 → **0** | `require(match namespaceProps.namespaceManager { some(manager) => contract.caller == manager, none => contract.caller == nameOwner }, ERR_NOT_AUTHORIZED);` | **Resolved (v0.11, 11c)**: `match … { some(manager) => require(…), none => require(…), }`, which gives the form of the original; `if let … else` is accepted too |
| C3 | Authorisation helper `(ok (asserts! c ERR))` | ED 1, MS 2, EX 1, TR 1 = **5** | `require(tx.sender == .dao-executor, ERR_DAO); return ok(true);` | None: two readable statements. |
| C5 | Historical `as-contract` (Clarity 1 to 4) to rewrite as `as-contract?`; `block-height` | ED 5 + 1 | — | None on the language side: a migration guide would be enough. |

### Diagnostics

| # | Case | Message obtained | Expected |
|---|---|---|---|
| B3 | Return annotation error (`repro/12-…`) | **Resolved in v0.9** by the local type checker: `` 6:16: return type: `f` is declared to return Result<uint, uint>, but this value is of type uint?; a response is written `ok(…)` or `err(…)` ``, with the expression `some(b)` underlined | — |
| B4 | `m[a]?.amount ?? 0u` (`03-…`): `?` is a `try!`, not optional chaining | **Resolved in v0.9**: two Lucid messages, on `m[a]?` ("`?` on an optional value makes the function return none… `?.` is not optional chaining: without `?`, `x.amount` reads the field through the optional value") then on `m[a]?.amount` ("`??` expects an optional value (T?) on the left, found uint") | A real `?.` stays out of scope; `m[a].amount ?? 0u` works. |
| B6 | Lucid name in a block: function (`05-…`) or local binding (`16-…`) | `generated contract: use of unresolved variable 'asset_contract'` | Suggest the Clarity name: "in a block, write `asset-contract`" |
| B8 | An operand missing after an operator, `return 1u +;` (noticed in the review of step 13b), or an empty item of a list, `[a,, 1u]` | `expected an identifier`, at the `;` or the `,`: the parser fell back to a name where an expression was expected | **Resolved in v0.13 (13b-2)**: `` expected an expression, found `;` ``, or `found the end of the file`, wherever a token can start neither an expression nor a name; nothing accepted or refused changes |

### Impossible

| # | Case | Detail |
|---|---|---|
| I1 | **Local** dependency written in an earlier version of Clarity (case 13 of `repro/outputs-v0.8.txt`) | **Resolved** (v0.8, Clarity 7 as the only target). The adjacent `.json`, until then read only for qualified dependencies, is also read for a local dependency: `{"epoch":"Epoch24","clarity_version":"Clarity2"}` next to `BNS-V2.clar` makes it analysed and deployed in Clarity 2, epoch 2.4. Without this file, a local dependency is still analysed like the compiled contract, in Clarity 7; a malformed file is an error. The port of `zonefile-resolver` is therefore compiled against the real BNS-V2 declared `.BNS-V2` (case 13, which now gives "compiles") and produces the same Clarity as with the stub. The stub stays in the simnet scenarios, for its `stub-*` functions; `compile-all.sh` keeps the check against the real BNS-V2 as a qualified dependency. Test: `tests/project.mjs` (local dependency in Clarity 2 with `as-contract` and `block-height`, executed in simnet next to the contract in Clarity 7). |
| I2 | Comments in the published contract | Unchanged. No Lucid comment reaches the `.clar`; the eight originals have 376 lines of them (blank lines included) out of 1,098. Proposal: carry over at least the declaration comments. Planned for v0.13 ([PLAN](../PLAN.md)): measured first, since a comment costs about one runtime unit per byte at each call, then emitted on an explicit option rather than by default; `///` doc comments copied as `;;` if the measure allows it. **Measured and decided (v0.13, 13a)**: each byte costs 1 runtime unit and 1 byte read at every call that loads the contract, wherever it stands; the porting notes of the eight ports would add 4,548 bytes and 4.85 % to the scenarios, the comments of stx-defi's original 34 % to its `deposit`. Only `///` doc comments may be emitted, in an explicit mode (`summary`, `full`; `none` by default), never `//`; a non-ASCII character, which Clarity refuses even in a comment, is a compile error. With the doc comments (13d). |

## New frictions and surprises of v0.8

Met during the migration (M) or found by probing around the new rules (S). Reproductions `14` to `23` in [`repro/`](repro/).

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| N1 | M | Constants published `ERR_X` instead of `ERR-X` | 37 names out of 44; see [Constant names](#constant-names-err_x-not-err-x). Only `WALLET_1` to `WALLET_4`, `DEPLOYER` and `TIMELOCK` come out identical. | **Closed (v0.11)** in favour of `ERR_X`, the Clarinet convention: a constant is written in capitals and published as written; `@name("ERR-X")` gives the original name if needed. |
| N3 | M | Silent migration of blocks | Private functions and bindings change Clarity name (`setSigner` → `set-signer`, `assetContract` → `asset-contract`). Five identifiers to rewrite in the blocks of SM, ED, MS and TR; the error comes from Clarinet, without suggestion (B6). | Diagnostic B6; a mention in the [migration notes](../docs/migration.md). |
| N4 | M | Unconverted trait alias | `use CommissionTrait from …` emits `(use-trait CommissionTrait …)`. No effect on the ABI; the only name of the Clarity produced left in Lucid case. | **Closed (v0.11)**: documented. An alias is a type name, in PascalCase, emitted as written; converting it would create collisions (`reader: Trait<Reader>` in `tests/stdlib/Stdlib.luc`). The Clarinet linter reports it (`case_trait`); since 12e a build disables that lint, Lucid setting the Clarity names. Since 12d the alias is written `import { commission as CommissionTrait } from .commission-trait;`. |
| N5 | S | `return` refused in the block of an `if let` (`14-…`) and in a guard nested in an `if` with effects (`17-…`) | `if let some(v) = m[a] { return ok(v); }` is the first spelling that comes to mind for an early exit on an optional. The message is clear. No case in the corpus, where a terminal `match` and `?? return` are enough. | **Resolved (v0.11, 11c)**: three-position rule. In terminal position, `(match m v (ok v) rest)` (S1); elsewhere, `asserts!` in place. |
| N6 | S | Native names refused for bindings (`22-…`) | `let len = …`, parameters `list`, `get`, `fold`, `print`… The message is clear and the rule avoids a runtime error. None of the eight ports was affected, including after taking over the local names of the originals. | **Closed (v0.11)**: the message no longer talks about backticks and proposes a name (`len` → `length`, `list` → `items`, `get` → `value`); for a name published by `@name`, it says that `@name` cannot help. |
| N7 | S | Case-tolerant references (`20-…`, `23-…`) | `signersCount`, `signers_count` and `SIGNERS_COUNT` designate the same variable. With a constant `TIMELOCK` and a variable `timelock`, the case mistake `Timelock` designates the variable, without warning. | **Resolved (v0.9, 9b)**: warning `inexact-reference`. **v0.11**: an error. `` `Timelock` is not declared; close name: state variable `timelock` (line 3); write `timelock` `` (message since 11d). |
| N8 | S | Lexically converted fields (`20-…`) | `{ Raw_Field: uint }` publishes `raw-field` without warning: a field of an existing tuple that is not in kebab-case would change name. Documented; no case in the corpus (no field with an underscore or a capital in the eight originals nor in BNS-V2). | **Closed (v0.11)**: `Raw_Field` is refused (capital letter in a name); a field is written `raw_field` (→ `raw-field`; `rawField` in 11a) or `` `Raw_Field` ``, and an access repeats the declared spelling. |
| N9 | S | Digits (`21-…`) | An external reference `sip010Trait` finds `sip-010-trait`, but a declaration `apeClub2` publishes `ape-club2` and `sip010Balance` publishes `sip010-balance`. One has to write `ape_club_2`. In the corpus, only `BNS-V2` (reference, resolved) and `WALLET_1` (constant) contain a digit. | **Closed (v0.11)**: a single rule for declarations and references. In 11a, a digit stayed attached and a word of digits followed `_` (`sip_010Trait` for `sip-010-trait`); since 11d, the rule has no object: `sip_010_trait` designates `sip-010-trait`, `sip010_trait` designates `sip010-trait`. |
| N10 | S | Unknown contract principal used as a value | `tx.sender == .daoExecuter` compiles: without a dependency of that name, the conversion is blind and Clarinet does not check that a literal principal exists. Same risk as in Clarity. With the dependency declared, `.bnsV2` does become `.BNS-V2`. | Warn when a principal `.name` matches no contract of the project. **v0.11**: `.bnsV2` no longer designates `.BNS-V2` (its conversion is `bns-v2`); it is refused with "write `.BNS-V2`" as soon as a known contract differs only by case or separators. **v0.12 (12d)**: a contract imported by name must be known, as a called one; `import executor from .dao-executor;` then `tx.sender == executor` is checked. A bare literal stays unchecked: a warning would fire on `.dao-executor` in DaoTreasury (not a dependency of its compilation) and on `.marketplace` in Collectible compiled alone, both intended; the import is the opt-in. |

Probes without anomaly: `?? return` in an argument of `require`, in a branch of a terminal `match` and on a parenthesised field access; guard after `let`s; guard with effects followed by other `let`s; `if` / `else if` with effects containing a `require`; collisions between a binding and a function, between two bindings of different case, and a redeclared binding; resolution of `.bnsV2.GETRAWVALUE` to a function named `getRaw_value` (refused since v0.11: the conversion designates a single actual name); trait paths with digits; trait method in `?? return`.

## Frictions and surprises of the standard library

Met during the migration (M) or found by probing (S). Reproductions `24` to `28`.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| S1 | M | Reserved roots | `stx`, `block`, `chain`, `tx`, `contract` are no longer declaration or binding names (`26-…`). None of the eight ports was affected; the function `chain` of `tests/control/Control.luc` had to be renamed. Fields (`entry.block`) and `` `block` `` remain allowed. | Nothing to change; the message lists the members of the root and the escape hatch. |
| S2 | M | `indexOf` emits `index-of?` | Two tokens of MS change (`index-of` → `index-of?`), without effect: same function. | Nothing to change; `clarity::indexOf` keeps the alias. |
| S3 | S | `xs.append(x)` does not fit in a variable with the same bound (`27-…`) | `expecting expression of type '(list 20 principal)', found '(list 21 principal)'`, Clarinet's message at the Lucid position. See K5. | `asMaxLen(n)` as a method, or a Lucid message that names `as-max-len?`. |
| S4 | S | `xs[0u]` on a list (`28-…`) | `` `xs` must be a map ``: brackets only read maps. `xs.elementAt(0u)` works. | Lower `xs[i]` to `element-at?` when `xs` is not a map, or quote `elementAt` in the message. |
| S5 | S | `x!==y` (`24-…`) | The lexer reads `!=` then `=`. Refused with the advice `x! == y` or `(x!) == y`. `x!=y` stays "not equal", `x! != y` works. | Nothing to change. |
| S6 | S | Method on a value that holds a contract (`25-…`) | `token.transfer(…)` with `token: principal` or `let token = .coin;` was lowered to `contract-call?` and rejected (or not) by Clarinet. It is now a Lucid error that quotes the three accepted receivers. `let same = ft;` (alias of a `Trait<I>` parameter) and `const COIN = .coin;` remain contract calls, resolved against the actual names. | Nothing to change. |
| S7 | S | No `burn` on tokens | Resolved with the asset outflows: `coin.burn(amount, owner)`, `art.burn(id, owner)`. No use in the corpus. | — |
| S8 | S | `x!` aborts the transaction | Like `unwrap-panic`: no error value, writes rolled back. The compiler does not warn (it only emits errors); the documentation points it out. Uses in the corpus, all taken from the originals: SD on the result of a private computation function, MS on invariants and to stop the initialisation on a duplicate. | **Resolved (v0.9, 9b)**: warning `unwrap-panic`; the six uses of the corpus, taken from the originals, carry a commented `@allow(unwrap-panic)`. |

Probes without anomaly: `x!` after an index, a call, a parenthesised `if`, twice in a row and before `.field`; value methods on a literal, a field, a `state` variable, a constant, a call and an empty list; `[]` as initial value of a `state`, as an argument and in a list of lists; `[].indexOf(x)` rejected by Clarinet (`type of expression cannot be determined`); wrong number of arguments, unknown member and value called on each root; the 45 special forms refused after `clarity::`.

## Frictions and surprises of the asset outflows

Met during the migration (M) or found by probing (S). Reproductions `29` to `33`.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| A1 | M | The body does not end with a response (`29-…`) | Clarity wraps the value of the body in `ok` and refuses a response in that place: `{ …; ok(true) }` is the first spelling that comes to mind, and it is wrong. Lucid refusal at the position of the value, with the fix. In the corpus, the seven bodies end with `x?` or with a `;`. | Nothing to change. |
| A2 | S | `return` and guard refused in the body (`30-…`) | The body is not terminal. Dedicated message, which quotes `require`, `x?` and `x ?? return e`, accepted and which do exit the function. No case in the corpus. | **Resolved (v0.11, 11c)**: the guard is accepted in the body (`asserts!`), `return` stays refused at the end of the body, and the message quotes the guard. |
| A3 | S | Response not recognised at the end of the body (`31-…`) | Without a type checker, the compiler recognises a response only by its form. `{ if c { stx.burn(…) } else { stx.transfer(…) } }` reaches Clarinet: `intermediary responses in consecutive statements must be checked`, at the position of the block, although it is the last expression. | Rephrase this Clarinet message when it concerns an assets block. **Resolved in v0.9**: the decision is typed (the body ends with a value of type `Result<bool, uint>`), the refusal is that of A1, at the position of the value. |
| A4 | S | Name of the token of another contract (`32-…`) | `ft(contract.of(token), "wrappedToken", n)` compiles: the name of an external token is not known. If the token is called `wrapped-token`, the allocation never applies and the block returns `err(128u)`: the failure is closed, but late. For a token of the contract, `ft(token, n)` writes the name itself, and `ft(contract.self, "name", n)` is checked. TR uses `"*"`, like the original. | Read the tokens of the dependencies (like their functions) and check the literal against them. |
| A5 | S | `tx.sender` in `as contract` (`33-…`) | In the body, `tx.sender` is the contract: `stx.transfer(amount, contract.self, tx.sender)?` compiles and returns `err(2u)` at run time (same sender and recipient). SD passes the recipient as a parameter (`payOut(amount, tx.sender)`) and ED reads the caller before the block (`let sender = tx.sender;`), like the originals; TR uses `tx.sender` on purpose, to designate the contract. | **Resolved (v0.9, 9b)**: warning `sender-in-as-contract` on any read of `tx.sender` or `contract.caller` in the body. TR, which designates the contract on purpose, carries a commented `@allow`. |
| A6 | S | Exit from the body under an exceeded allocation | If an allocation is already exceeded when the body exits the function through `?`, `require` or `?? return`, or aborts through `x!`, Clarity drops the exit, rolls back the body and gives `err(i)` to the block: the function continues. Verified in simnet (`tests/assets.mjs`, `body-try`, `body-require`, `body-unwrap`, `body-force`). No effect in the corpus, where each result is returned or propagated. | Nothing to change: the compiler requires handling the result of the block. Documented. |
| A7 | M | `stacking` became `staking` | `with-stacking` exists only in Clarity 4 and 5. `stacking(amount)` is refused in Clarity 7 with the name to use. No use in the corpus. | Nothing to change. |

Probes without anomaly: block as the value of `return`, of `let`, of an argument, of an `if` branch and as the subject of a `match`; block followed by `?`, by `?? return` and by `.isOk()`; body without a value (`true`); `let` in the body; nested blocks; block in a `readonly` function; allocations computed by a call; 128 allocations accepted, 129 refused; `as`, `restrict` and `assets` used as binding names.

## Frictions and surprises of the lists (v0.10)

Met during the migration (M) or found by probing (S). Reproductions `34` to `41`.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| T1 | S | Order of the parameters of `fold` (`36-…`) | Clarity calls `f(element, accumulator)`, the reverse of a `reduce`. `fn sub(acc: uint, n: uint)` given to `xs.fold(sub, 100)` compiles: both parameters have the same type, and the function subtracts the accumulator from the element (abort on underflow at run time, or a silently wrong result with another operation). The three `fold` and `map` of the corpus take the functions of the originals, written in the right order. | **Resolved (v0.11, 11c)**: warning `fold-order` when the reverse order also type-checks and a name gives it away (first parameter `acc`, `total`, `prior`…; second `x`, `item`, `entry`…), or for a non-commutative native; `checkErr(result, prior)` is not reported. When only the reverse order type-checks, a single error "parameters in reverse order". |
| T2 | S | List of responses left as a statement (`37-…`) | `amounts.map(pay);` compiles in Clarity even if `pay` returns a `Result`: the rule of unhandled responses does not look inside a list, and the failure of a transfer goes unnoticed. MS writes `signerList.map(setSigner);`, but `setSigner` returns a `bool` and aborts through `!` on a duplicate. | **Handled in the step**: warning `unchecked-responses`, which gives the idiom of SM (`.fold(f, ok(true))` then `?`). |
| T3 | S | Literal empty list (`34-…`) | `[].map(f)`, `[].filter(f)`, `[].fold(f, x)` are refused by Clarity (`expecting expression of type 'uint', found 'UnknownType'`): no parameter admits the undetermined type of the elements of `[]`. The type checker says so in Lucid, on `[]`. An empty list of known type poses no problem. | Nothing to change. |
| T4 | S | Arrow function, loop (`35-…`, `40-…`) | `xs.map(x => x * factor)` and `for x in xs { … }` are the first spellings that come to mind. They are refused with a dedicated message and the form to write. The real need behind the first one is capture (`factor`), which Clarity does not allow: it takes a `fold` whose accumulator carries the context. | Nothing to change; reasons in [Lists, "What Lucid does not add, and why"](../docs/lists.md#what-lucid-does-not-add-and-why). |
| T5 | S | Brackets through an optional (`38-…`) | `history[who][0]`, for a map of lists, is refused: `history[who]` is a `List<uint, 10>?`. The message says to handle the absence; one has to write `(history[who] ?? [])[0]`. | Read through the optional, as `x.field` reads a field through an optional tuple; at the cost of a generated `match` and of a `T?` that confuses "no list" with "index out of bounds". **v0.11 (11b)**: refusal kept, the message quotes `(history[who] ?? [])[0]` with the names of the source. |
| T6 | S | Bound of `asMaxLen` given by a constant (`39-…`) | `signers.append(who).asMaxLen(MAX_SIGNERS)` is refused: Clarity reads a literal. The bound is therefore written twice, in the type of the variable and in the call. | Accept a constant whose value is an integer literal and emit its value; or a form without a bound, `signers.push(who)`, which would take the bound of the variable assigned. |
| T7 | M | Extra `!` in MS | `approve` had one `x!`; `asMaxLen(20)!` adds a second one, covered by the same function-level `@allow(unwrap-panic)` (W2). The comment of the port names both. | **Resolved (v0.11, 11c)**: one `@allow(unwrap-panic)` before each of the two statements. |
| T8 | S | Allocation identifiers (`41-…`) | L3, handled by the warning `allocation-id-type`. | — |

Probes without anomaly: function declared after its use; function of a `clarity { … }` block given to `map`; `public` and `readonly` function; function that writes, applied from a public function (one write and one event per element, in order) then from a `readonly` function (refused by Clarinet); `map` on a string and on a buffer, mixed sequences; `fold` with an accumulator that is a response, a tuple, a list, an optional, a buffer; initial value `[]`, `none`, `ok(true)`, `err(…)`; `asMaxLen` larger, smaller, at zero, on `[]`, on a string; `xs[i]` on a constant, a field, a call, a literal; each of the 122 active native functions given to `map` (43 admitted, as Clarinet says); literals without suffix in the initial value, in a list literal, in an index and through `xs[i]`.

## Fix v0.10.1: exit value of `?? return`

Found by probing after v0.10 (S). `x ?? return e` was lowered to `(unwrap! x e)`, a native function whose two arguments the VM evaluates before the call: `e` was evaluated even when `x` was `some(…)` or `ok(…)`.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| U1 | S | Exit value with effects | `let v = o ?? return refuse(7);`, where `refuse` writes then returns `err(7)`: with `o = some(5)`, the function returned `ok(5)` and kept the write of `refuse`. Same thing for an exit that can fail (`b + 1` that overflows aborted the transaction) or that contains `?` (the error was propagated). No case in the corpus: the 10 `?? return` of the ports (SD 1, MG 4, ZR 4, MS 1) and the 2 of `repro/` (`08`, `39`) return an error constant, `false` or `err(…)` of a literal. | **Resolved (v0.10.1)**: `unwrap!` only receives an inert exit value; any other goes through `asserts!` ([Reporting errors](../docs/errors.md)). The ten `unwrap!` of the corpus and the eight `.clar` are unchanged. |
| U2 | S | Non-inert exit value on a value of unknown type | For the result of a read-only function of a Clarity dependency (`.BNS-V2.getBnsInfo(name, namespace) ?? return refuse(1)`) or of a `clarity` block, the type checker does not know whether it is an optional or a response: the compiler cannot choose between `is-some` and `is-ok`, and refuses rather than evaluating the exit in advance. The four `?? return` of ZR on BNS-V2 return constants and are not affected. | Type the result of the functions of a dependency with the interface given by Clarinet (same need as L2), or let the annotation of a `let` fix the type of the binding when the value is not typed. |

## Reproductions of `repro/`

`repro/replay.sh` rewrites [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt); `--check` compares with it. The outputs of the v0.7 binary are kept in git history (`corpus/repro/outputs-v0.7.txt` at commit `705961c`).

| Reproduction | v0.7 | v0.8 |
|---|---|---|
| `01-require-constant-err` | type error at the wrong place | **fixed**: `(asserts! (> a u0) ERR_X)` |
| `02-abi-kebab-collision-native` | Clarinet error at run time | **fixed**: Lucid diagnostic "`isOk` becomes `is-ok`, a reserved name" |
| `03-question-mark-field` | obscure Clarinet message | unchanged in v0.8 (B4); **v0.9**: diagnostics of the type checker, in Lucid terms |
| `04-kebab-without-backticks` | `` unknown value `impl` `` | message unchanged, but no longer relevant: `a.newImpl` works |
| `05-exported-name-in-block` | `unresolved function 'isGood` | message unchanged (B6); the rule is now uniform |
| `06-qualified-without-backticks` | refused | refused until the standard library; **fixed**: `(merge a b)` |
| `07-early-return` | refused | **fixed**: `(asserts! (not (is-eq a u0)) (err u1))` |
| `08-coalesce-return` | refused | **fixed**: `(unwrap! a (err u5))` |
| `09-if-let-else` | refused | unchanged (C7) |
| `10-primitive-syntactic-position` | refused | refused until the standard library; **fixed**: `(stx-transfer? a tx-sender to)` |
| `11-list-literal` | refused | refused until the standard library; **fixed**: `(list a u1 u2)` |
| `12-annotation-return-position` | imprecise position | unchanged in v0.8 (B3); **v0.9**: the type checker points at `some(b)`, line 6 |
| 13, local dependency in Clarity 2 | refused | refused until the Clarity 6 target was removed; **fixed**: compiles (I1) |

Eight fixed out of thirteen (including `06`, `10` and `11` by the standard library, and `13` by reading the `.json` of a local dependency), one no longer relevant. Ten added for v0.8 (`14` to `23`): five refusals (`14`, `15`, `17`, `18`, `19`), one obscure message (`16`), one intended refusal (`22`, rewritten with `xs.len()`) and three surprising compilations (`20`, `21`, `23`). Five added for the standard library (`24` to `28`): three intended refusals (`24` `!==`, `25` method on a value, `26` reserved root) and two limits (`27` bound after `append`, `28` list index). Five added for the asset outflows (`29` to `33`): two intended refusals (`29` response at the end of the body, `30` `return` in the body), one obscure message (`31`) and two compilations to watch (`32` external token name, `33` `tx.sender` in `as contract`). Eight added for the lists of v0.10 (`34` to `41`): five intended refusals (`34` literal empty list, `35` arrow function, `38` brackets on an optional, `39` constant bound, `40` `for` loop), one surprising compilation (`36` order of the parameters of `fold`) and two compilations reported by a warning (`37` list of responses, `41` allocation identifiers).

### Storage (v0.11, 11b): outputs of `repro/` that change

A single output of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) changes; the others are identical.

| Reproduction | Before (11a) | After (11b) |
|---|---|---|
| `38-index-on-optional` | `` … The value is optional: handle it first with `?? default`, `?? return e`, `!` or `match`. `` | `` … the value is optional: handle the absence first, for example `(history[who] ?? [])[0]`, or with `?? return e`, `!` or `match` `` (T5) |

### Naming rule (v0.11, 11a): outputs of `repro/` that change

The forty reproductions were called `contract P`: a single capital letter is now reserved for constants, so they are called `contract Repro` (no output showed the label). Nine outputs of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) change; the others are identical. The sources keep their original spelling: they document the friction.

| Reproduction | Before (v0.10) | After (v0.11) |
|---|---|---|
| `02-abi-kebab-collision-native` | `… a name reserved by Clarity (native function). Rename the declaration, or set another Clarity name between backticks` | `…, a name reserved by Clarity (native function): the deployment would fail; rename the declaration` |
| `04-kebab-without-backticks` | `` 3:22: unknown value `impl` `` | ``` 2:24: `` `new-impl` ``: backticks designate a name without a Lucid spelling. Write `newImpl` ``` |
| `18-exact-name-converted-reference` | `` 4:16: unknown value `megapontApeClub` `` | ``` 2:17: `` `Megapont-Ape-Club` ``: a declared name is written without backticks. To publish `Megapont-Ape-Club`, write @name("Megapont-Ape-Club") before the declaration, which takes a Lucid name: for example `@name("Megapont-Ape-Club") megapontApeClub` ``` (N2) |
| `19-principal-parameter` | `2:25: expected identifier` | `` `principal` is a Lucid keyword, not a name. To publish `principal`, write @name("principal") before the parameter, which takes a Lucid name: for example `@name("principal") principalValue` `` (C6) |
| `20-tolerant-reference` | compiles, four `inexact-reference` | `` 3:45: `Raw_Field`: capital letter after `_`. Write `rawField` (→ raw-field) ``: the field is refused before the references (N7, N8) |
| `21-digits` | compiles: `ape-club2`, `sip010-balance`, `amount-2`, `get-nf-ts` | `` 4:62: `getNFTs`: two capital letters in a row. An acronym is written like a word (`getNfts` → get-nfts); for another published name, @name("…") `` (N9) |
| `22-native-name-binding` | `… Rename the binding, or set another Clarity name between backticks` | `` …: the deployment would fail; rename the binding, for example `length` `` (N6) |
| `23-constant-variable-case` | compiles, one `inexact-reference` on `Timelock` | `` 6:46: `Timelock` is not declared. The state variable `timelock` (line 3) gives the same Clarity name `timelock`: write `timelock` `` (N7) |
| `26-reserved-root` | ``` … Rename the binding, or write the name between backticks: `` `block` `` ``` | `…; rename the binding` |

### Lists (v0.10): outputs of `repro/` that change

Three outputs of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) change, and eight are added.

| Reproduction | Before (v0.9) | After (v0.10) |
|---|---|---|
| `25-method-on-value` | `` unknown method `transfer` on a value. Value methods: isSome(), …, elementAt(index). `` | Same message; the list of methods gains `slice(from, to), replaceAt(index, item), map(f, …sequences), filter(f), fold(f, initial), asMaxLen(bound)`. |
| `27-append-bound` | `… The maximum length of the value (21) exceeds the declared bound (20).` | Same refusal, followed by the form to write: `` `append` returns a list whose bound is the bound of the list plus one. To return to the declared bound: `xs.append(x).asMaxLen(20)`, … `` (S3). |
| `28-list-index` | `` 28-list-index.luc:3:16: `xs` must be a map `` | Compiles: `(element-at? xs u0)` (S4). |

## Local type checker (v0.9, step 9a): outputs of `repro/` that change

The compiler now checks types before calling Clarinet (`src/typer.rs`). No `.clar` of the corpus changes: `compile-all.sh` gives back the eight files byte for byte, and the six scenarios stay identical. Five outputs of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) change; the twenty-eight others are identical.

| Reproduction | Before (v0.8) | After (v0.9) | Why |
|---|---|---|---|
| `03-question-mark-field` | `4:16: generated contract: match requires an input of either a response or optional, found input: 'uint'` | Two diagnostics, underlining `m[a]?` then `m[a]?.amount`: "`?` on an optional value makes the function return none, but `f` is declared to return uint… `?.` is not optional chaining" and "`??` expects an optional value (T?) on the left, found uint" | B4. The type checker reports each error; Clarinet stopped at the second one and kept the first one silent (the `try!` on an optional in a function that returns `uint`). |
| `12-annotation-return-position` | `4:5: Lucid annotation: expecting expression of type '(response uint uint)', found '(optional uint)'` (start of the function) | `` 6:16: return type: `f` is declared to return Result<uint, uint>, but this value is of type uint?; a response is written `ok(…)` or `err(…)` `` | B3. The position is that of the returned expression, `some(b)`. |
| `27-append-bound` | `4:9: generated contract: expecting expression of type '(list 20 principal)', found '(list 21 principal)'` | `` 4:21: assignment of `approvals`: the state variable is declared List<principal, 20>, but this value is of type List<principal, 21>; the maximum length of the value (21) exceeds the declared bound (20) `` | Same refusal, in Lucid types, on the assigned value. The limit itself (no `as-max-len?` in Lucid) remained that of v0.10. |
| `29-response-at-end-of-assets-block` | Lucid message, one line | same message, followed by the source line and the underlining of `ok(true)` | The refusal now comes from the type checker (typed decision instead of the form of the expression): all its diagnostics show the excerpt. |
| `31-unrecognized-response-at-end-of-block` | `3:16: generated contract: intermediary responses in consecutive statements must be checked` | `` 4:13: the body of `as contract` cannot end with a response, but it ends with a value of type Result<bool, uint>. … `` | A3. The type checker knows the type of the `if`: the refusal no longer depends on the form of the last expression. |

Unchanged and still given by Clarinet: `05` and `16` (B6, Lucid name in a `clarity` block: the type checker does not read the content of blocks).

A v0.8 heuristic wrongly refused a valid program: a static call at the end of the body of `as contract` was taken for a response, even towards a read-only function that returns a `uint`. The typed decision accepts it (`tests/typing/valid/Calls.luc`, `from_contract`).

## Inferred literals and warnings (v0.9, step 9b)

No `.clar` of the corpus changes: `compile-all.sh` gives back the eight files byte for byte, the six scenarios stay identical, and the ports are now compiled with `--deny-warnings`.

### `u` suffixes

An integer literal without suffix is a `uint` where its context requires one ([Values and types](../docs/types.md), integer literals). The suffixes that had become superfluous were removed one by one, checking after each removal that the Clarity produced stayed identical.

| Contract | `u` suffixes before → after |
|---|---|
| stx-defi | 13 → 0 |
| megapont-nft | 19 → 0 |
| send-many | 0 → 0 |
| bns-zonefile-resolver | 10 → 5 |
| executor-dao | 3 → 0 |
| zest-dao-multisig | 23 → 0 |
| zest-dao-executor | 2 → 0 |
| zest-dao-treasury | 1 → 0 |
| **Total** | 71 → 5 |

With the six examples (32 → 0), 98 suffixes out of 103 are gone. The five that remain, all in ZR, show the two limits of the rule:

- `const ERR_NO_NAMESPACE = err(103u);` and `const ERR_MIGRATION_IN_PROGRESS = err(105u);`: the original declares these two constants without using them. Without a use, nothing requires a `uint`: without the suffix they would become `(err 103)`.
- `nameResolve.renewal == 0u`, `namespaceProps.lifetime == 0u` and `renewal + 5000u`: the neighbour is a field of the result of a BNS-V2 function, a Clarity dependency whose body the type checker does not read. Its type is unknown to it; Clarinet would refuse `0`.

| # | Case | Detail | Proposal |
|---|---|---|---|
| L1 | Error constant never used | Its literal stays an `int`, silently. In a port, this is faithful to the original only if the suffix is kept. | Warn about a constant that is never read (`unused-constant`); the warning would also say that its literal has no imposed type. **v0.12 (12e)**: the lint `unused_const` of Clarinet, relayed, reports such a constant (`` constant `ERR_X` never used ``); it does not say that its literal has no imposed type. |
| L2 | Neighbour of unknown type | Three suffixes of ZR. They will disappear when the type checker knows the result of the functions of a Clarity dependency (interface requested from Clarinet, or a type checker for Clarity). | Outside this step ([CHANGELOG](../CHANGELOG.md), v0.9: what stays outside the type checker). |
| L3 | Identifiers of an allocation `nft(token, [1, 2])` | Clarity accepts a list of identifiers of any type: for a token `Token<uint>`, `[1, 2]` stays a list of `int` and the allocation covers nothing. The type checker does not refuse what Clarinet accepts, and infers only where it used to refuse. No case in the corpus. | A dedicated warning, or inference extended to this position at the cost of the invariant "an accepted program does not change". |

### Warnings

The eight ports produced 15 warnings. Each one is handled; `compile-all.sh` now fails at the first warning.

| Contract | Warning | Place | Handling |
|---|---|---|---|
| SD | `unused-binding` | `borrow`: `let totalDue = …` | Renamed `_totalDue`. The original computes and discards this value; the Clarity name stays `total-due` (`total-due_` since v0.11). |
| SD | `unwrap-panic` × 2 | `borrow`, `getAmountOwed`: `accruedInterest!` | `@allow(unwrap-panic)`: `unwrap-panic` of the original, on a result that is always `ok`. Since v0.15 (15a-3), not reported: the function returns no `err`, its error type is `none`; the `@allow` are gone. |
| SM | `unused-binding` | `checkErr`: `ok(okValue) => result` | Renamed `_okValue` (binder required by `match`, Clarity name unchanged). |
| MG | `unused-binding` | `mint`: `ok(success) => { … }` | Renamed `_success`. |
| ED | `all-assets-unsafe` × 3 | `execute`, `construct`, `requestExtensionCallback` | `@allow(all-assets-unsafe)`: a proposal or an extension executes arbitrary code on behalf of the DAO; the original uses `as-contract`, without limit. |
| EX | `all-assets-unsafe` | `executeProposal` | `@allow(all-assets-unsafe)`, same reason. |
| MS | `unwrap-panic` × 4 | `setSigner`, `cancelImplUpdate`, `approve`, `execute` | `@allow(unwrap-panic)`: `unwrap-panic` of the original (invariants, unknown proposal, initialisation stopped on a duplicate). |
| TR | `sender-in-as-contract` × 2 | `withdraw`: `token.transfer(amount, tx.sender, recipient, none)` | `@allow(sender-in-as-contract)`: `tx.sender` designates the contract here, on purpose, like `(as-contract … tx-sender)` in the original. `contract.self` would say the same thing more clearly, but would produce `current-contract` instead of `tx-sender`. |

No warning revealed a porting defect: three useless binders, and twelve constructs taken from the originals. `inexact-reference` and `unused-private` fire nowhere in the corpus. Since v0.11, `inexact-reference` is an error, and the three binders renamed with `_` are published `total-due_`, `ok-value_` and `success_`.

| # | Case | Detail | Proposal |
|---|---|---|---|
| W1 | `sender-in-as-contract` reports a common idiom | Out of four programs of the repository that read `tx.sender` in an `as contract` (TR twice, `repro/32`, `repro/33`), only one is faulty (`33`). Reading `tx.sender` to designate the contract is the Clarity idiom. The warning stays useful: `contract.self` removes the ambiguity. | If the noise is a problem: report only `tx.sender` in the recipient position, or compared with the caller. |
| W2 | `@allow(unwrap-panic)` applies to the whole function | A `!` added later in the same function is covered without being reviewed. | **Resolved (v0.11, 11c)**: `@allow` before a statement; `unused-allow` reports an `@allow` with nothing to silence. |
| W3 | Source lines | The `@allow` and their justifications add 22 lines to the ports (767 → 789, of which 595 → 606 of code). | — |

### Outputs of `repro/` that change

Four outputs of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) gain warnings; the Clarity they show is unchanged.

| Reproduction | Warnings added |
|---|---|
| `20-tolerant-reference` | 4 `inexact-reference`: `a.signersCount`, `signersCount`, `SIGNERS_COUNT`, `a.rawField` (N7, N8) |
| `23-constant-variable-case` | 1 `inexact-reference`: `Timelock` designates the variable `timelock` (N7) |
| `32-external-token-name` | 1 `sender-in-as-contract` (intended use of `tx.sender`) |
| `33-tx-sender-in-as-contract` | 1 `sender-in-as-contract`: the defect of A5, reported |

The reproductions keep their `u` suffixes: they document earlier frictions, and their outputs serve as a reference.

## Safety (v0.12, step 12c)

Two safety points carried over from v0.11, ST4 and F1, closed. The eight ports and the six examples keep their Clarity byte for byte: no port writes in a `readonly` function, and none nests more than 12 lists.

**Effects (ST4).** The rule is read in stacks-core 4.1.0 (`clarity/src/vm/analysis/read_only_checker/mod.rs`) and checked with `clarinet check` on 23 hand-written contracts: the thirteen primitives that write; a call of a function whose body writes, public or private, transitively; `map`, `filter` and `fold` read as an application of their function; `contract-call?` read-only only for a read-only function named by a contract literal; `print`, `as-contract?` and `restrict-assets?` whose body writes nothing are read-only; branches do not matter; constants and initial values need not be read-only. Mutations, 2,000 trials with seed 2026: 32 refusals by Clarinet alone before the step, 14 of them writes in a `readonly` function, 18 after, none of them an effect; with the source `Effects.luc` and the mutation "private function made readonly" added, 31 then 20, 11 writes then none. What still escapes the type checker (the 20 of the extended run) comes from elsewhere: the result of a function of a Clarity dependency, whose body is not read (13: an annotation compared with it, two paths of different types); a trait whose method does not return a response (`invalid trait definition`, 3); a constant or an initial value whose arithmetic underflows at deployment (2); the encoding of a value of a `clarity` block, known only by its bound (2).

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| ST5 | S | A call through a constant is dynamic | `const ORACLE = .oracle;` then `ORACLE.price(1)` in a `readonly` function: Clarity refuses it, `(contract-call? ORACLE price u1)` being read as a call through a trait, whereas `.oracle.price(1)` is accepted. Verified with `clarinet check`. | The type checker says so and gives the literal form. The lowering could emit the literal for a constant that holds one, which would change the Clarity of accepted programs (the corpus has none in a `readonly` function): to be decided. **Closed in 12d** without changing the Clarity of a constant: a contract imported by name (`import oracle from .oracle;`) is the literal at each use, and the diagnostic now gives the import ([Unified imports](#unified-imports-v012-step-12d)). |
| ST6 | S | What the effect analysis leaves to Clarinet | A `contract-call?` written in a `clarity` block with a contract literal (its target is not looked up), a call of a contract unknown while compiling. | Nothing to change: rare, and Clarinet decides. |

**Depth (F1).** Measured with Clarinet 4.2.0 (`clarinet check`, `clarinet console`, the simnet of clarinet-sdk) on six shapes of nesting, and read in stacks-core 4.1.0 and Clarinet 4.2.0. Publication: a list deeper than 132 is refused (`StackDepthChecker`, MAX_CALL_STACK_DEPTH 128 plus a buffer of 5), by a node as by `clarinet check`. Execution: beyond 127 nested applications on the path that runs, `MaxStackDepthReached`. The simnet: `Failed to deserialize vm.Value` comes from `clarity/src/vm/database/structures.rs`, whose WebAssembly build reads a contract back as JSON with the recursion limit of `serde_json` (128), where the native build lifts it; Clarinet reads the contract back at deployment (`clarity-repl`, `execute_deployment`). A list of a function body takes three JSON levels and a value one to five: 41 lists around a name or a number, 40 around a buffer or a standard principal, 39 around a string or a contract principal. Constants and initial values are not stored that way. The suite `tests/depth.mjs` checks the warning against the simnet on 15 programs around these five kinds of values.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| F5 | S | The execution limit is not checked | A function nested between 129 and 132 lists publishes, and a call that runs its deepest path fails (`MaxStackDepthReached`); the frames of the callers add up. | The warning `deep-nesting` already reports these functions (the simnet limit is lower). A static bound would have to follow the calls: not planned. |
| F6 | S | `@allow(deep-nesting)` before a statement | The warning is computed on the Clarity produced; it is silenced before the function or `contract` only, and an `@allow` before a statement is reported by `unused-allow`. | Map the depth back to the statement if a use appears. |

## Unified imports (v0.12, step 12d)

One import mechanism at the top of the file ([Contracts, imports and traits](../docs/contracts.md#imports)). Breaking change: `use`, `implements` among the declarations, `import type` and `module` are refused with the new form. The six `use` of the corpus became imports from the contract that defines the trait, with the trait written with its hyphens, as in the original (`import { proposal-trait as ProposalTrait } from .proposal-trait;`); the two `implements` moved to the header, by path (`contract DaoExecutor implements .dao-traits::upgradable {`), so that the port still reads like the `impl-trait` of the original. The eight `.clar` are byte-identical: `impl-trait` comes first, then `use-trait`, the order in which the ports declared them, and every alias of the corpus is used by a parameter, so each `use-trait` stays. Simnet equivalence identical on the six comparisons; no port raises `unused-import`. The calls of DaoMultisig to `.dao-executor` and the constant `ZEST_STX_WRAPPER_CONTRACT = .wstx` of DaoTreasury keep their form, as in the originals: an import would give the same Clarity.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| I3 | S | A constant shared between contracts | Error codes and limits were copied into each contract. Since 12d, a constant whose value is fixed is imported like a struct and copied, `(define-constant …)`, into each importer, the constants it uses first. A literal without suffix in an unannotated shared constant is refused: its type would come from the uses of each importer (`err(7)` is `(err u7)` in one, `(err 7)` in another). | Done. Re-exporting an imported name (`export { … }`) is not planned: a file shares what it declares. |
| I4 | S | `use-trait` of an alias that no type names | v0.11 emitted `use-trait` for every `use`; an alias that only `implements` names needs none, `impl-trait` taking the path. | Emitted when the Clarity names `<Alias>`, a `clarity` block included. No case in the corpus or the examples. |
| I5 | S | `--dep NAME=File.luc` | Read as Clarity, with an empty interface: no call to the contract resolved. | Compiled with the input as a contract of the project; refused with an address and in `dependencies` of the manifest. |

## Review of StxScript (v0.12, step 12e)

Four items taken from a review of StxScript, a transpiler from a TypeScript-like syntax to Clarity whose documented output its code does not produce. The eight `.clar` and the six examples are byte-identical; simnet equivalence identical on the six comparisons.

**`unchecked-sender`.** Verified first in simnet (Clarinet 4.2.0, epoch 4.1): an account calls a public function that gives another holder as the sender of `ft-transfer?`, `nft-transfer?`, `ft-burn?` and `nft-burn?`; the four succeed and move or burn the holder's tokens, while `stx-transfer?` and `stx-burn?` answer `err u4`. Clarinet 4.2.0 has no lint for it (`clarinet check --show-lints`). The warning finds nothing in the corpus: MG checks `tx.sender == sender` before its private `trnsfr`, and its purchase transfers from the owner read in the token ledger; the other ports move the tokens of the caller or of the contract, or call another contract (a SIP-010 token checks its own sender). In the examples, Clarity Coin and Collectible check before the transfer, and `settle_sale` of Collectible gives the private `move` a field of its `quote` parameter, which it compares with the stored listing: a field is not followed, so it stays silent.

**Lints of Clarinet.** Relayed since 12e. Three ports reproduce declarations of their original that Clarinet reports, justified by an `@allow(clarinet:…)` before `contract`; the Clarity is unchanged.

| Contract | Lint | Place | Handling |
|---|---|---|---|
| SD | `unnecessary_tuple` × 2, `unused_data_var` | `deposits: Map<{ owner: principal }, { amount: uint }>`, `loan_interest_rate`, never written | `@allow(clarinet:unnecessary_tuple, clarinet:unused_data_var)`: the map and the rate of the original |
| MG | `unused_const`, `unused_data_var` | `PROOF_HASH`, `mintpass_sale_active` | `@allow(clarinet:unused_const, clarinet:unused_data_var)`: declared and never used in the original |
| ZR | `unused_const` × 2 | `ERR_NO_NAMESPACE`, `ERR_MIGRATION_IN_PROGRESS` | `@allow(clarinet:unused_const)`: error codes that no function of the original returns |

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| CL1 | S | `noop` says that `(- x)` has no effect | False: `(- 5)` is -5 (`clarinet console`). Every `-x` of Lucid lowers to `(- x)`. | This message is not relayed (the other messages of `noop` are); to report to Clarinet. |
| CL2 | S | `flatten_variadic` flags `(+ (+ a b) c)` | Lucid writes `a + b + c` nested, two operands per operation; flattening would change the Clarity of every accepted program. | Disabled; F3-like change of the lowering, to weigh in v0.13 with the cost of each form. **Decided and done (v0.13, 13a), rule C**: `&&` and `||` flattened always; `+ - * /` and `concat` when the left operand is the same operation and the right one inert; never the unary `(- x)` nor a right nesting. The lint stays disabled: it still flags what rule C keeps nested on purpose ([Readable published Clarity](#readable-published-clarity-v013-step-13a)). Since v0.14 (E11), `concat` is flattened whatever its right operand, since it cannot fail. |
| CL3 | S | `unnecessary_public` flags a public function that only prints | An event is recorded only by a transaction, which calls a public function; a trait may also require it public (checked with an `impl-trait`). | Disabled. |
| CL4 | S | `unused_token` says "never used" for a token that is transferred and burned but never minted | Consistent: such a token has no supply. | Relayed. |
| CL5 | S | `at_block` and `renamed_builtin` | Never seen on a Clarity 7 contract: `at-block` is refused, `element-at` and `index-of` are not flagged. | Relayed, for a later version of Clarity. |

### Outputs of `repro/` that change

Five outputs of [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) gain a relayed lint of Clarinet; the Clarity they show is unchanged.

| Reproduction | Lint added |
|---|---|
| `06-qualified-without-backticks` | 2 `clarinet:unnecessary_tuple`: the parameters `{ x: uint }` and `{ y: uint }` |
| `09-if-let-else`, `14-return-in-if-let` | 1 `clarinet:unused_map`: the map `m`, read and never written |
| `17-nested-guard` | 1 `clarinet:unused_data_var`: `total`, written and never read |
| `41-allocation-identifiers` | 1 `clarinet:unused_token`: the token `art`, never minted |

## Readable published Clarity (v0.13, step 13a)

The published Clarity is made to read like hand-written Clarity, one change at a time, each shown equivalent in simnet on the corpus, the examples and every program the suites compile ([CHANGELOG](../CHANGELOG.md)). The depth of the produced Clarity is fixed first.

**Tuples.** A tuple is written `{ a: x, b: y }`, as a value and as a type, on one line with the inner spacing of `clarinet format`, where 0.12 wrote `(tuple (a x) (b y))`. The originals of the corpus write braces, mostly without the inner spaces (`{a: x}`, 2 bytes less per tuple); `clarinet format` puts a tuple of two fields or more on one line per field, with a trailing comma, which would cost more bytes than the list form (+863 on the 14 published files against −295 for one line). Seven of the eight ports change (54 tuples, −270 bytes), all but `dao-executor`; simnet equivalence identical on the six comparisons, ABI included.

**Sequential `let`.** Consecutive bindings share one `let` (rule L): `(let ((a x)` then `(b y)) …)`, one binding per line aligned under the first as the originals write them, instead of `(let ((a x)) (let ((b y)) …))`, Clarity 7 binding in order. The ports take the shape of their originals: `zonefile-resolver` goes from 9 `let`s to 3 (its original has 3), `megapont-nft` from 11 to 8 (8), `dao-multisig` from 17 to 7 (5), `stx-defi` from 13 to 6; the deepest list, a tuple counting two as for the simnet, goes from 11 to 8 in `zonefile-resolver` and from 12 to 10 in `dao-multisig`. Corpus: 26 merges, −345 bytes, −0.73 % runtime over the six scenarios (−0.28 % from execution; −622 bytes and −1.09 % with all bindings on one line); simnet equivalence identical on the six comparisons, ABI included. One merge in `megapont-nft`, `trnsfr`, follows a `match` on its line: its second binding is aligned at column 77, and that port grows by 19 bytes; the layout of a `match` whose branch spans lines is a question for the formatter (F8 below).

**A statement block of one form (F3).** A block of an `if`, an `if let` or a statement `match` whose only form is an `asserts!`, a `var-set` or a `map-set` is that form, without `(begin … true)`: each is a `bool` that is `true` whenever it returns. The decision of v0.11 covered an `if let` around one `require`; v0.13 extends it to every statement block of that shape, assignments included, which a bare arm `=> x = v` already lowered that way. So is a function body or a terminal branch that returns the literal `true` after one such form: `{ x = v; return true; }` gives `(var-set x v)`. One site in the corpus, ZR's `update-zonefile`, now written as its original (−29 bytes, −538 runtime units over the scenarios, −0.02 %); 44 sites in 21 projects of the suites, 7 of them function bodies.

**`x ?? d` as `default-to` (D5).** A fallback without effect gives `(default-to d x)`, by the inertness test of `?? return`; any other keeps `(match x v v d)`, which evaluates it for `none` only. Five corpus sites, `default-to` as in the originals (stx-defi writes it six times): −95 bytes, −0.16 % runtime over the scenarios; simnet equivalence identical on the six comparisons, ABI included. The study of the step was wrong on three points, found while implementing it. (1) It compared the types of the two forms on values of known type only: on a value that is always `none`, `(default-to u0 (absent))` is accepted by Clarity where `(match (absent) v v u0)` was refused. The type checker refuses `??` there all the same, a rule of Lucid; `tests/typing/invalid/default-always-none.luc` and the mutation `(none ?? N)` now take a default with an effect, whose `match` Clarinet still refuses. (2) It expected the coverage matrix to be unchanged: the case that showed `??` emitting `match` now emits `default-to`, which the registry listed as qualified only; `default-to` gets the Lucid form `opt ?? fallback`, `match` keeps it for a fallback with an effect (106 Lucid forms, 42 qualified). (3) Its rewriter approximated the inertness of the compiler (it did not count `[]` and `xs[i]`, and it rewrote a `match` written in the source with the same shape); the comparison of the step uses the compiler's rule.

**Nested operations (CL2, D6).** Rule C: `and` and `or` take a left operand that is the same operation, always, as they evaluate from left to right and stop at the same operand; `+ - * /` and `concat` only before an inert right operand, since the nested form checks the step before (an overflow, a division by zero) before evaluating the operand, and the flat form after: with `(unwrap! x (err u1))` as operand, an overflow of `a + b` aborts the nested form and returns `(err u1)` from the flat one (measured by the study). Never the unary `(- x)`, a negation, nor a right nesting. `concat` is variadic in Clarity 7 (checked with Clarinet 4.2.0: buffers, strings and lists, three and four operands, the type of the result is the same). Five corpus sites, as the originals write them (`(* principal rate blocks)` in SD, four `and` chains in MS): −28 bytes, −0.11 % runtime over the scenarios; simnet equivalence identical on the six comparisons, ABI included. The study's rewriter counted method calls such as `len` and `is-some` as inert where the compiler does not, and left `concat` out; the comparison of the step uses the compiler's rule.

| # | Origin | Case | Detail | Proposal |
|---|---|---|---|---|
| F8 | S | A `let` that starts mid-line | A `match` is printed on one line even when a branch spans several lines: in `trnsfr` of MG, the `let` of the `success` branch starts after `(match (nft-transfer? …) success` and its second binding is aligned under the first, at column 77 (+19 bytes on that port, which every call loading it pays). | **Closed (v0.13, 13c-4)**: a `match` whose branch spans several lines puts each item after its subject on its own line, as `if` does, so the `let` starts its line and its bindings line up near the margin. MG −27 bytes (`trnsfr` −51, `mint` +24), −1,026 runtime units over its 38 calls of the scenarios, all from its size; the other ports unchanged; `asset-reader` of the examples +16 bytes. Whitespace only: the same behaviour in simnet ([changelog](../CHANGELOG.md)). |
| F7 | S | A tuple `{ … }` counted one level at publication | stacks-core 4.1.0 counts a tuple literal twice: one level for the `VaryStackDepthChecker`, which refuses beyond 132, two for the parser, the list of pairs it becomes, which refuses beyond 134. The compiler counted one against 132: a `clarity` block holding three tuples or more on a deep path passed it and was refused by Clarinet, with Clarinet's message (45 levels of `(get a {a: …})` in a constant: 91 counted, 136 for the parser). | **Closed (v0.13, 13a)**: both counts and both limits; the error names the one exceeded. Nothing that Clarinet accepts is refused, and the Clarity is unchanged ([Depth](../docs/control-flow.md#depth-of-the-produced-clarity)). |

### Outputs of `repro/` that change

| Reproduction | Before (0.12) | After (13a) |
|---|---|---|
| `06-qualified-without-backticks` | `(define-read-only (f (a (tuple (x uint))) (b (tuple (y uint))))`; the two relayed `clarinet:unnecessary_tuple` quote `(tuple (x uint))` at column 25 and `(tuple (y uint))` at column 46 | `(define-read-only (f (a { x: uint }) (b { y: uint }))`; they quote `{ x: uint }` at column 25 and `{ y: uint }` at column 41 |

## The Esbee DAO system (Lucid 0.13)

Six contracts deployed on mainnet on September 3, 2026, in Clarity 6, which call each other: the pox-5 staker `esbee-dao-bond-staker-1`, its treasury `bond-treasury-1`, the receipts `iou-bond-btc-1` and `iou-bond-stx-1`, the L1 bridge `bond-bridge-1` and the DAO `esbee-dao-1` (provenance: [SOURCES.md](SOURCES.md#the-esbee-dao-system)). 3,756 lines of Clarity (2,985 of code, 112,314 bytes, comments included), 166 functions, three times the eight contracts above; ported to Lucid 0.13 in one folder, [esbee-bond-staker/](esbee-bond-staker/), and built as one project. Abbreviations: ST staker, BR bridge, DA DAO, TR treasury, IB and IS the receipts.

**Result.** The six ports compile with `--deny-warnings` and are formatted by `lucidc fmt`. Four simnet scenarios (`esbee-lifecycle`, `esbee-early`, `esbee-bridge`, `esbee-dao`: 1,206 steps, 350 public calls, of which 153 expected errors), translated from the upstream tests, call every public function of the six contracts with its refusals; 62 of the 70 error constants are reached (the eight others cannot be, [SOURCES.md](SOURCES.md#the-esbee-dao-system)). The originals run as deployed (Clarity 6, epoch 4.0), the ports in Clarity 7 at epoch 4.1, against the pox-5 of the simnet, the sBTC contracts that Clarinet 4.2.0 embeds and a stub of `sbtc-withdrawal`: results, events and the final balances of every asset (STX, sBTC, the three receipt tokens) are identical, and so is the ABI, its 108 constants and its 30 private functions included. The deployed staker keeps the bug that upstream fixed the next day (issue #8, `get-unattributed-principal`); the port reproduces it. No `clarity` block; no qualified form since v0.14 (19 before, E3); no backtick since v0.14 (4 before, E5). The port of the DAO and of the bridge reads the inferred types of the Lucid staker, which the project compiles first: a call to it needs no annotation.

| Measure (four scenarios, 350 calls) | Originals | Ports | Difference |
|---|---:|---:|---:|
| Published bytes, the six contracts | 112,314 | 74,466 | −37,848 (−33.7 %) |
| Runtime units, as published | 128,623,046 | 120,396,585 | −8,226,461 (−6.40 %) |
| Bytes, both sides without comments nor layout (one space between tokens) | 68,926 | 68,864 | −62 (−0.09 %) |
| Runtime units, both sides so minified | 119,044,704 | 119,050,094 | +5,390 (+0.005 %) |
| Ports with doc comments published, `summary` / `full`: bytes | — | 87,597 / 94,411 | −22.0 % / −15.9 % against the originals |
| Same: runtime units | — | 123,340,726 / 124,762,469 | −4.1 % / −3.0 % against the originals |

Since v0.15 (step 15a-2), the compiler knows pox-5 and the sBTC contracts (E1): the two `sbtc_token.transfer(…)?` of the staker take the form of the original, 44,002 → 43,920 bytes, the six ports 74,466 → 74,384 (−37,930, −33.8 %, against the originals), and the four scenarios 120,396,585 → 120,368,187 runtime units (−28,398: lifecycle −10,544, early −4,628, bridge −3,163, DAO −10,063; −6.42 % against the originals), IDENTICAL, ABI included; `queue-for-next-bond` comes out token for token as its original. The table above gives the figures before that step; the minified figures were not measured again.

The ports are cheaper as published because the originals carry 26 % of comments (28,927 bytes) and a layout over several lines, which every call that loads a contract pays, one runtime unit per byte (13a). Without comments nor layout on either side, the Clarity that Lucid produces is at parity with the hand-written one: +62 bytes and +0.04 % of runtime when the port was written, of which E8 explained more than all (−295 bytes and −0.08 % when the 11 sites are written as values); since group C of v0.14 (E8 and E11 resolved, below), −62 bytes and +0.005 %. The table gives the figures of group C: as published, 74,722 bytes and 120,477,717 units before it (−256 bytes, −81,132 units, −0.07 %); its minification, the same on both sides, gives the differences measured before it, +62 bytes and +47,790 units, on totals lower by 326 bytes and 59,876 units on each side than those of the first measure (69,252 and 69,314 bytes, 119,104,580 and 119,152,370 units); with doc comments, 87,853 / 94,667 bytes and 123,421,858 / 124,843,601 units before it (the first measure gave 27,552 units less in both modes), −81,132 units in both. Three of the six contracts come out token for token as their originals (IB, IS, TR); in the other three, 44 of their 276 definitions differed, for the reasons E5 and E7 to E11 and the alias of the trait (N4), never in behaviour. Since v0.14 (group A, E4 to E7), the 24 `merge` of the events are in the order of the originals, and 18 more definitions come out token for token, those whose only difference was that order: counted on the tokens, comments and the commas of tuples left out, 24 of the 276 differ (42 before the step by the same count), for E5 (the binding `raw-tx` of `read-input`), E8 to E11 and N4. Since group C (E8, E11), 19 differ: `pay-principal`, `mint-receipts`, `burn-receipts` (ST), `hex-byte` and `get-address-claim-digest` (BR) come out as their originals; `stake` and `queue-for-next-bond` keep the `begin` of an sBTC transfer (E1), `stake` also its payout after an assignment, its sum before a call (E11, arithmetic) and the alias of its trait (N4), `settle-bridge-withdrawal` an `else` with statements, `complete-btc-deposit` its assertion between bindings (E10). The published bytes and the runtime of the four scenarios are unchanged (74,722 bytes, 120,477,717 units), the simnet equivalence identical, ABI included. The doc comments of the originals are `///` doc comments of the ports (their `;;` above a definition, 13d): published in the mode `full`, the ports are still 15.7 % smaller than the originals, their doc comments in the place where Clarigen reads them.

**What Lucid adds.** A struct for each record that the staker repeats in eight signatures (`Member`, 15 fields; `Epoch`, 11), where the original writes the tuple type out at each one; type aliases for the results of pox-5 (E1) and the bridge's `Address`; an import by name for each published contract (`import sbtc_token from 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token;`, then `sbtc_token.transfer(…)`), usable in a `readonly` function, where the original writes the address at each of its 37 uses (27 of them calls): upstream rewrites those addresses with a build script, because a Clarity constant cannot be called from a read-only function. The compiler merges consecutive `let`s that the original nests (BR `claim-principal-to-btc`, ST `unstake-sbtc-early`). The 25 `@allow` mirror forms of the originals, each with its reason in a comment: 16 `unwrap-panic` (`unwrap-panic` in the original, on a value that cannot be absent) and 9 `sender-in-as-contract` (`tx-sender` as the contract in `as-contract?`, on purpose). Since v0.15 (15a-3), 22: three `!` on a result whose error type is `none`, `get-balance` of sBTC twice and `get-pox-info` of pox-5, are no longer reported, and their `@allow` and comments are gone. The port was written with 30: 5 more `unchecked-sender` in the receipt tokens (IB, IS), where the pool burns the receipts of the member it books after `require(contract.caller == CONTROLLER, …)`; they were removed in v0.14, when the warning took such a role check as covering every sender ([Warnings](../docs/warnings.md#the-twenty-warnings)).

| # | Origin | Case | Original Clarity | Lucid written | Proposal |
|---|---|---|---|---|---|
| E1 | M | The types of a boot contract are unknown | `(contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height u0)`, `(default-to u0 (contract-call? … get-bond-allowance index current-contract))`, and the public functions that return what pox-5 answers (`stake`, `unstake-sbtc`, `unstake-sbtc-early`, `update-bond-registration`, DA `execute-signer-change`), whose type Clarity infers | `pox_5.bond_period_to_burn_height(0u)`, `(pox_5.get_bond_allowance(index, contract.self) ?? 0u) > 0u`, `else { 1u }`, `const BOND_LENGTH_CYCLES: uint = 12;` (6 suffixes or annotations, ST), and three type aliases of 30 lines that spell the records of pox-5 (`Registration`, `Unstaked`, `RegistrationUpdate`, imported by the DAO from `BondStaker.luc`); likewise the five fields of `get-completed-deposit` of `sbtc-registry` in BR. A literal left without its suffix is refused by Clarinet, not by the type checker (`generated contract: expecting expression of type 'uint', found 'int'`, `repro/48-…`). pox-5 cannot be declared as a dependency: its source is in no repository that the project can vendor (stacks-core, GPL-3.0), and Clarinet embeds it | Let the compiler read the interfaces of the boot contracts and of the sBTC contracts that Clarinet embeds, by the identifiers of every network (the registry already pins the stacks-core commit); or let a dependency be declared by its interface (`clarinet` `contract interface`, JSON), without its source **Resolved (v0.15, steps 15a-1 and 15a-2)**: the compiler knows the 17 contracts that Clarinet provides, the 14 boot contracts at both boot addresses and `sbtc-token`, `sbtc-registry` and `sbtc-deposit`, their functions with their parameters and results, their tokens and their traits, from [src/contracts.json](../src/contracts.json), generated from the Clarinet SDK 4.2.0 (names and types only). The 6 suffixes and annotations of ST are removed, the Clarity the same; the two `sbtc_token.transfer(…)?` take the form of the original (E8): staker −82 bytes, −28,398 runtime units over the four scenarios, IDENTICAL, ABI included; a misspelt function of pox-5 or a wrong number of arguments is refused by Lucid with the close name; `repro/48-…` compiles. The three aliases and the five fields of BR stay, checked by Lucid now: their six uses are in published signatures, which Lucid writes out. A contract that Clarinet does not embed keeps its source, with its interface beside it (15a-1) |
| E2 | M | Literals next to an unknown type, from a Clarity dependency | `(match … record (sqrti (get shares record)) u0)` in DA, compiled against the original staker in Clarity | `none => 0u`, and `QUORUM_BIPS` left an `int` (`generated contract: expecting … 'uint', found 'int'`) while the DAO was compiled against the Clarity original of the staker (L2 of the first survey); gone once the six are one Lucid project | Nothing to change beyond E1: a project in Lucid types its calls **Resolved (v0.15, step 15a-1)**: the interface of a Clarity dependency, as Clarinet writes it and kept beside its source, types its results, and the literal next to one with them |
| E3 | M | Hashes, signatures, `sqrti`, conversions and bitcoin reads are qualified forms | `(sha256 …)` ×3, `(hash160 …)` ×4, `(secp256k1-verify …)`, `(secp256k1-decompress? …)`, `(buff-to-uint-le …)`, `(buff-to-uint-be …)`, `(get-bitcoin-tx-output? …)` ×3 (BR); `(contract-hash? …)` ×3 (ST); `(sqrti …)` ×2 (DA) | 19 `clarity::` forms, 9 primitives; 7 of the forms (3 primitives) between backticks for their `?` (`` clarity::`get-bitcoin-tx-output?`(tx, 0) ``, `` clarity::`contract-hash?`(manager) ``); the first eight contracts have none since v0.11 | Standard library: `hash.sha256(b)`, `hash.hash160(b)`, `secp256k1.verify(h, sig, key)`, `secp256k1.decompress(key)`, `b.to_uint_le()`, `b.to_uint_be()`, `n.sqrt()`, `contract.hash(p)`, `chain.bitcoin_tx_output(tx, vout)` (names to settle with the registry, which already types them); the registry counts how many active primitives have no Lucid form. **Resolved (v0.14, group B)**, for every primitive that had only `clarity::`, 42 of the 148 active entries: value methods where the value read is the first argument (`b.sha256()`, `b.hash160()`, `b.to_uint_le()`, `n.to_int()`, `n.to_ascii()`, `s.parse_uint()`, `n.sqrt()`, `p.is_standard()`, `p.destruct()`; a `hash` root was rejected: 1,811 mainnet sources and the bridge itself bind `hash`), `r.ok()` and `r.err()` for the two sides of a `Result` (`unwrap-err!`, `unwrap-err-panic`), operators for the bits and `pow` (`& \| ^ ~ << >> **`), roots for the signatures, Bitcoin and principals (`secp256k1.verify`, `secp256k1.decompress`, `bitcoin.tx_output`, `contract.hash`, `principal.construct`, `principal.of`…), and `element-at` and `index-of` marked as aliases. The coverage matrix counts 146 Lucid forms, 2 aliases and no qualified form (106 and 42 before). The 19 sites of the port take them, the Clarity of the six contracts byte for byte the same and the four scenarios IDENTICAL: `contract.hash(manager)` ×3 (ST), `record.shares.sqrt()` ×2 (DA), and in BR `byte.to_uint_be()`, `(…).as_max_len(16)!.to_uint_le()`, `to_consensus_buff(…)!.sha256()`, the double SHA-256 of a claim as `….sha256().sha256()`, `public_key.hash160()`, `(secp256k1.decompress(public_key) ?? return false).hash160()`, `bitcoin.tx_output(…)` ×3 and `secp256k1.verify(…)`, the bridge 322 bytes and 10 lines shorter |
| E4 | M | Parameters ignored on purpose in a published function | SIP-010 `transfer` of IB and IS, which always refuses: `(amount_ uint) (sender_ principal) (recipient_ principal) (memo_ (optional (buff 34)))` | `@name("amount_") amount: uint` and so on: 8 `@name`. `_amount` is refused on a public parameter (`repro/47-…`: `` the name of a public parameter is published; write `amount` ``), which would publish `amount` and change the ABI | Accept `_x` on a public or readonly parameter, published `x_` as on a private one (the published name is still the one written, inverted as everywhere else); or name `@name` in the message when the original name ends with `_`. **Resolved (v0.14, group A)**: `_x` is accepted on a parameter of a public or readonly function and publishes `x_`; reading it stays an error, and a trailing `_` in a Lucid name stays refused, so each Clarity name keeps one spelling. The two `transfer` take `_amount`, `_sender`, `_recipient`, `_memo` instead of their 8 `@name`, their Clarity byte for byte the same; `repro/47-…` compiles |
| E5 | M | A word of Lucid as a name of the ABI | The parameter `state` of three private functions given to `fold` (ST `advance-epoch`, BR `read-input` and `check-input`), the parameter `tx` of seven functions of BR (published by three of them: the read-only `get-txid` and `get-funding-script`, the public `complete-btc-deposit`) and the field `from` (ST `check-bond-candidate`) | `@name("state") walk` (3), `@name("tx") raw_tx` (7, and the local binding `tx` of `read-input` renamed `raw-tx`, which changes its Clarity), `` `from` `` (4 backticks: declaration, type, literal, read). For `state` the message gives `@name`; for `tx`, a root, it says only "rename the parameter" (`repro/46-…`), which would change the ABI of a published function; `from` is refused even as a field (`repro/44-…`) | `from` and `state` as contextual words, names after `.`, in a tuple and as parameters (`type` is one already); for a root used as a parameter, the message gives `@name("tx")` as for a keyword. **Resolved for `from` and `state` (v0.14, group A)**: both are words only where a declaration or an import expects them, names anywhere else, as `type`: the three `@name("state") walk` are parameters `state`, the 4 backticks of `from` are gone, the Clarity is the same; `repro/44-…` and `45-…` compile. `tx` stays a root, refused as a name (`tx.sender` would become ambiguous); its message now gives `` To publish `tx`, write @name("tx") before the parameter, which takes a Lucid name: for example `@name("tx") tx_value` `` (`repro/46-…`), and so does the message of every root and function of the standard library on a parameter or a published declaration. The 7 `@name("tx") raw_tx` stay |
| E6 | M | A tuple literal or a spread as a branch value | `(match … record {…} {released-sats: u0, …})`; `(match … output … parse-error (merge state {error: CHECK_MALFORMED}))`; `(if … (merge found {index: …}) found)` | `none => ({ released_sats: 0, … })` and `err(_e) => ({ ...walk, error: CHECK_MALFORMED })` (3 parentheses); `if c { { ...found, index: some(index) } } else { found }`. The brace is read as a block: `` expected `}`, found `:` `` (`repro/42-…`) and `` expected an expression, found `...` `` (`repro/43-…`), which do not say what to write | Read `{ name:` and `{ ...` after `=>` and as the only content of a branch as a tuple (two tokens of lookahead); at least, a message that gives the parentheses. **Resolved (v0.14, group A)**: `{` followed by a name and `:`, or by `...`, is a tuple wherever an expression may start, after `=>` included; no statement starts so, Lucid having no labels. The inner brace of `if c { { ...found, … } }` was already read so, as an expression at the start of a statement, and stays as written; where a block is required (an `if` branch, a function body), such a brace is refused with `` a block opens here, not a tuple: `sats:` starts no statement. A tuple that is the value of the block is written inside it, `{ { sats: … } }` ``. The three parentheses of the port are gone; `repro/42-…` and `43-…` compile |
| E7 | M | The event idiom `(print (merge { topic: "x" } result))` | 23 sites (ST 13, BR 8, DA 2): the topic first, the result merged over it | `print({ ...result, topic: "x" });`, which emits `(merge result { topic: "x" })`: the same value, the two tuples having no field in common, the same cost; the original form takes `print(clarity::merge({ topic: "x" }, result))` (`repro/50-…`) | A spread after the fields, `{ topic: "x", ...result }`, lowered to `(merge { topic: "x" } result)` (the later fields win in both readings). **Resolved (v0.14, group A)**: a spread may come last, after at least one field, `(merge { … } base)`, the fields evaluated first and those of the base winning; one spread per tuple, first or last, a spread between fields refused with the nested form that says the same in the order written. The 23 events, and the `stake` event with its five fields (`{ topic: "stake", epoch: …, ...result }`, which the count above left out), give the 24 `merge` of the originals token for token; bytes and runtime unchanged |
| E8 | M | A statement `if` around `x?;` | `(if (> sats u0) (try! (contract-call? .iou-bond-btc-1 mint sats member)) true)`, 13 sites (ST 12, BR 1), two with `u0` as the else (`payout` returns a `uint`) | `if sats > 0 { iou_btc.mint(sats, member)?; }`, which emits `(if (> sats u0) (begin (try! (…)) true) true)` (`repro/49-…`); `if c { x? } else { true };`, a value used as a statement, gives the original token for token. Measured on 11 of the 13 sites written that way: −295 bytes, −94,782 runtime units over the four scenarios (−0.08 %) | Extend F3 (v0.13): a statement block whose only form is `x?` lowers to `(try! x)`, the other branch to a constant of its type (`true`, `u0`, `none`…), as for `asserts!`, `var-set` and `map-set`. **Resolved (v0.14, group C)**: a statement `if` whose one branch is `x?;` alone and the other missing or empty is `(if c (try! x) k)`, `k` the constant of the type of `x?` (`true`, `u0`, `0`, `none`); the general form stays for another type (a principal, a sequence, a tuple, a type left to Clarinet; a response, which Clarity and Lucid refuse there), more than `x?;`, two branches with statements, an `else if`, `if let` and `match`. 8 of the 11 statement `if`s around `x?;` alone of the port take the form of the originals (ST `queue-for-next-bond` once, `pay-principal`, `mint-receipts` and `burn-receipts` twice each, `u0` for `payout`; BR `complete-btc-deposit`), `repro/49-…` too; the two `sbtc_token.transfer(…)?` wait for the types of the sBTC token (E1), `settle-bridge-withdrawal` has statements in its `else`, and the payout of `stake` follows an assignment in its branch. −238 bytes; with E11, −256 bytes and −81,132 runtime units over the four scenarios (−0.07 %), simnet equivalence identical, ABI included |
| E9 | M | Authorisation helpers | `(ok (asserts! (is-operator tx-sender) ERR_UNAUTHORIZED))`, ST `authorize-operator` and `authorize-bridge` | `require(…, ERR_UNAUTHORIZED); return ok(true);`, `(begin (asserts! …) (ok true))` | C3 of the first survey: two readable statements; nothing to change |
| E10 | M | An assertion between bindings | `(let ((first …) … (named_ (asserts! (is-eq …) ERR_PARENT_MISMATCH)) (script …)) …)` (BR `get-funding-script`), `(authentic_ (asserts! … ERR_TXID_MISMATCH))` (BR `complete-btc-deposit`): one `let`, the assertion bound to an ignored name | `require(…)` between the `let`s, which gives two nested `let`s (+2 tokens each); the reverse happens too, the compiler merging `let`s that the original nests (two sites) | Nothing to change: the nested `let` is the plain Clarity of a check between bindings |
| E11 | M | Sums and concatenations next to a call | `(+ burn-block-height BIND_NOTICE STAKE_WINDOW (get-prepare-length))` (ST), `(concat acc (hex-digit …) (hex-digit …))` and `(concat BTC_SIGNED_MESSAGE CLAIM_LENGTH (get-address-claim-message member))` (BR); `(var-set released-sats (+ (var-get released-sats) (var-get exiting-sats) (- eligible sats)))` | The same chains in Lucid give `(+ (+ burn-block-height BIND_NOTICE STAKE_WINDOW) (get-prepare-length))` and `(concat (concat acc (hex-digit …)) (hex-digit …))`, by rule C of 13a (a right operand that is not inert stays nested, since the flat form would check an overflow after it); `released_sats += exiting_sats + (eligible - sats);` gives `(+ (var-get released-sats) (+ … ))` | For `concat`, flatten always: it cannot fail, so the order of its checks cannot show. For `x += a + b`, flatten into `(+ x a b)` when the operator is the same (the nested sum is checked first, an observable difference only when `x + a` overflows and `b` exits: write `x = x + a + b` meanwhile). **Resolved for `concat` (v0.14, group C)**: a left chain of `concat` is one call whatever its operands, read in stacks-core 4.1.0 (the sum of the bounds is checked at deployment, the run appends pairwise with the checks of the nested form, which values within their bounds cannot exceed) and measured with Clarinet 4.2.0 (the four kinds of sequences, three and four operands, the same type and order of evaluation, an exit in the last operand); the two chains of the bridge come out as their originals (−18 bytes). `+ - * /` keep rule C, `x += a + b` stays nested, and so does the sum of ST with `(get-prepare-length)` |
| E13 | M | A comment inside a parenthesised expression | `(and (or ;; p2pkh` / `(is-eq (get version address) 0x00)` / `;; p2sh-p2wpkh` … `) (is-eq (len (get hashbytes address)) u20))`, a comment before each operand (BR `is-provable-address`) | Written `return (` then one commented operand per line, `lucidc fmt` puts the comments and the first operand at the indentation of `return`, and the closing parenthesis after the last operand: `return (` / `// p2pkh` / `version == 0x00` / `    // p2wpkh` / `    \|\| version == 0x04) && size == 20;`, stable under a second run. The port puts the three versions in one comment above the `return` | The formatter: indent the content of a parenthesis that spans lines one level deeper, its closing parenthesis on its own line, as for a call. **Resolved (v0.14)**: a parenthesis that does not fit, or that holds a comment on its own line or at the end of a line, breaks like the arguments of a call, its content one level deeper (a chain that is all it holds with its operators at the indentation of its first operand) and `)` on its own line at the indentation of the line that opened it; after a parenthesis that a comment breaks, an operator follows `)`, and so does the `{` of a condition that starts with it, `) {`; the index of `a[i]` breaks the same way. The port writes the comment of each version before its operand, as the original: `return (` / `// p2pkh` / `address.version == 0x00` / `// p2sh-p2wpkh` / `\|\| address.version == 0x02` / `// p2wpkh` / `\|\| address.version == 0x04` / `) && address.hashbytes.len() == 20;`, its Clarity unchanged; the staker's `!(shares_left == 0 && …)`, too long for its line, now breaks the same way |
| E12 | S | The `doc-*` warnings on a port of real comments | — | 333 `///` lines carried over from the `;;` comments of the originals, which stand above definitions and fields; a `;;` comment of a section (`;;; SIP-010`) or inside a body stays `//`; `@error` and `@param` tags were not added, the originals having none. No warning (`unused-doc`, `doc-reference`) under `--deny-warnings`. The mode `full` publishes them at the place of the originals' comments | Nothing to change |

### Reproductions added for the Esbee DAO system

Nine reproductions, `42` to `50`, one per friction that a few lines show: six refusals (`42` tuple and `43` spread as a branch value, E6; `44` the field `from` and `45` the parameter `state`, `46` the parameter `tx`, E5; `47` an ignored public parameter, E4), one refusal by Clarinet (`48` literals next to pox-5, E1) and two compilations that differ from the original (`49` statement `if` around `x?`, E8; `50` the topic merged first, E7). [`repro/outputs-v0.8.txt`](repro/outputs-v0.8.txt) holds their outputs. Since v0.14 (group A), `42` to `45` and `47` compile, and `46` gives the `@name("tx")` to write; `50` keeps the two forms it compares. Since group C, `49` gives the form of the original, `(if (> sats u0) (try! (pay sats)) true)`. Since v0.15 (15a-2), `48` compiles: the compiler knows pox-5, and the literals `0` and `1` are `u0` and `u1`.

## Ranking of the ten most costly gaps

Score = occurrences × weight (1: reading noise; 2: writing detour; 3: leaving the language over several lines or losing typing). Ranks 1, 2 and 3 of v0.7 (kebab-case, error convention, `unwrap!`) are resolved. The table below is the one from before the standard library; the "State" column says what is left of it.

| Rank | Gap | Occurrences | Weight | Score | v0.7 rank | Log entries | State |
|---|---|---|---|---|---|---|---|
| 1 | `as-contract?` and its permissions | 7 blocks, 13 enclosed forms | 3 | 21 | 4 | K1 | Resolved: `as contract with … { … }` |
| 2 | `contract-of` | 8 | 2 | 16 | 5 | K3 | Resolved: `contract.of(t)` |
| 3 | Lists: literal, `append`, named `map` / `fold` | 5 blocks | 3 | 15 | 6 | K4, K5 | Resolved (v0.10): `xs.map(f)`, `xs.fold(f, init)`, `xs.filter(f)`, `xs.asMaxLen(n)`, `xs[i]` |
| 4 | Common predicates and utilities (`is-none`, `is-some`, `len`, `index-of`, `merge`) | 15 | 1 | 15 | 7 | Q4–Q6, B7 | Resolved; `merge` in v0.11 (11b), through the spread |
| 5 | Chain keywords (`block.*`, `contract.self`) | 13 | 1 | 13 | 8 | Q3 | Resolved |
| 6 | STX primitives (`stx-transfer?`) | 4 blocks, 5 uses | 3 | 12 | 9 | K2 | Resolved outside `as-contract?` |
| 7 | `unwrap-panic` | 6 | 2 | 12 | 3 (with `unwrap!`) | Q2 | Resolved: `x!` |
| 8 | Published name outside kebab-case or reserved word: backticks at every use | 8 | 1 | 8 | — | N2, C6 | Resolved (v0.11): `@name` |
| 9 | Branches with effects: `if let … else`, `require` as a `match` branch, `return` in `if let` | 2 sites, 3 reproductions | 2 | 4 | 10 | C7, N5 | Resolved (v0.11, 11c): three-position rule, `if let … else`, statement `match` |
| 10 | Published name of constants (`ERR_X` for `ERR-X`) | 37 names | outside the scale: no noise in the source, a difference in the output only | — | — | N1 | Closed (v0.11): decision `ERR_X` |

Ranking of what was left before v0.10: `map` / `fold` and `as-max-len?` (12), backticks at every use (8), branches with effects (4), `merge` (3). Outside the ranking but to be handled: lost comments (I2), diagnostic B6 (B3 and B4 are resolved by the type checker of v0.9). The warning on tolerant references (N7) came with step 9b; it is an error since v0.11.

### What is left after v0.10

The first seven ranks of the table are resolved. With the same scale, on the corpus as written today:

| Rank | Gap | Occurrences | Weight | Score | Log entries |
|---|---|---|---|---|---|
| 1 | Published name outside kebab-case or reserved word: backticks at every use | 8 (MG 6, SD 2) → **0** | 1 | 8 → 0 | N2, C6: resolved in v0.11 by `@name` |
| 2 | Branches with effects: `if let … else`, `require` as a `match` branch, `return` in `if let` | 2 sites, 3 reproductions → **0** | 2 | 4 → 0 | C7, N5: resolved in v0.11 (11c) |
| 3 | `merge` | 3 (MG 1, MS 2) → **0** | 1 | 3 → 0 | Q6: resolved in v0.11 by the spread |
| 4 | Literal next to a result of a Clarity dependency: `u` suffix required | 3 (ZR) | 1 | 3 | L2 |
| 5 | Error constant never used: literal silently left an `int` | 2 (ZR) | 1 | 2 | L1: reported since v0.12 (12e) by the relayed lint `clarinet:unused_const`, which ZR silences with a commented `@allow`; the literal keeps its `u` suffix |
| 6 | `@allow` applies to the whole function: a `!` added later is covered without review | 11 `@allow`, 1 of them extended by v0.10 (MS, `approve`) | outside the scale: justification noise (22 lines) | — | W2, T7: resolved in v0.11 (11c), `@allow` per statement and `unused-allow`; W3 remains |
| 7 | Published name of constants (`ERR_X` for `ERR-X`) | 37 names | outside the scale: a difference in the output only | — | N1: closed in v0.11 (decision `ERR_X`) |
| 8 | Comments lost in the published contract | 376 lines of the originals | outside the scale | — | I2 (measured and decided in v0.13, 13a: `///` only, in an explicit mode, with the doc comments of 13d) |
| 9 | Lists, outside the corpus: order of the parameters of `fold`, bound of `asMaxLen` given by a constant, brackets through an optional | 0 in the corpus, 3 reproductions | outside the scale | — | T1: warning `fold-order` in v0.11 (11c); T5, T6 |
| 10 | Diagnostic for a Lucid name written in a `clarity` block | 0 in the corpus, which has no block left | outside the scale | — | B6 |

Nothing in the corpus leaves Lucid any more: the eight ports have neither a `clarity` block nor a qualified form (the last one, `merge`, became a spread in v0.11). The six ports of the Esbee DAO system have no block either, and since v0.14 no qualified form: their 19, for hashes, signatures, `sqrti` and bitcoin reads, took the value methods and the roots of group B (E3).

Projection made before the step: "with `as contract with …`, `stx.transfer` and `contract-of`, the corpus goes from 24 blocks to 5; with `!`, the chain keywords and the predicates, from 34 `clarity::` to 0". Observed: 24 → 11 blocks without `as contract with …`, 7 of which are `as-contract?` and 4 lists (the projection counted 5, the literal `(list tx-sender)` having been resolved since); 34 → 3 `clarity::`, the three `merge` that the projection had forgotten. With `as contract with …`: 11 → 4 blocks. Observed after the step of asset outflows: 11 → 4, the four list blocks.

`concat` and `filter` appear in none of the eight contracts; a single list literal (MS). Neither do `stx.burn`, `stx.account`, `stx.transfer_memo`, `tx.sponsor`, `chain.*`, `block.tenure_height`, `is_ok`, `is_err`, `element_at`: these forms are covered by `tests/stdlib.mjs` and by the matrix, not by the corpus.
