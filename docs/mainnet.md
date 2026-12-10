# The mainnet, imported

What [`lucidc import`](import.md) gives on the contracts deployed on Stacks mainnet, measured with the compiler of v0.17 on a sample of 2,000 families of contracts. An estimated 78.1 % of the families import with no `clarity` block, none fails for a fault of the import, and in the simnet 1,816 of 1,827 behave as their original on every call generated.

A family is a template: the deployments whose sources differ only by their literals, a name or an amount. Mainnet holds 140,621 successful deployments in 20,950 families, and a few templates weigh most: the 200 largest families hold 70.5 % of the deployments, the largest alone 44,458. Each figure is given both ways, by families and by deployments. The figures are aggregates: no contract of mainnet is quoted or named here, and the repository holds none of their sources.

These are the figures of v0.17. The import now writes in Lucid the two main reasons for a block below, code run at deployment and an `as-contract` whose response is read; the next measure is in [PLAN.md](../PLAN.md#v018--code-at-deployment-as-contract-read-offline-validation-in-progress).

## In short

| Outcome | Families, estimated (95 % CI) | Deployments, estimated | Measured |
|---|---:|---:|---:|
| Imported, no `clarity` block | **78.1 %** (76.1–80.0) | 43.1 % | 1,477 |
| Imported, some definitions in `clarity` blocks | 17.9 % (16.2–19.8) | 55.2 % | 351 |
| Refused: no exact form in Clarity 7 | 4.0 % (3.2–5.1) | 1.7 % | 74 |
| Not imported: a fault of `lucidc import` | 0.0 % (0.0–0.2) | 0.0 % | 0 |

Of 1,902 families measured, 1,828 import, with the interface of their original ([Does the Lucid behave as the original?](#does-the-lucid-behave-as-the-original)). Most families import whole, but fewer deployments do: the largest templates run code at deployment, which v0.17 keeps in a block.

By the version of Clarity of the original:

| Clarity of the original | Families measured | Imported, no block |
|---|---:|---:|
| 1 | 533 | 405 (76 %) |
| 2 | 617 | 439 (71 %) |
| 3 | 362 | 284 (78 %) |
| 4 | 339 | 309 (91 %) |
| 5 and 6 | 51 | 40 (78 %) |

## What stays in Clarity

Of the 46,338 definitions of the imported contracts, 122 stay in a `clarity { }` block (0.3 %), besides the 26,209 forms run at deployment, which all do in v0.17 ([Clarity blocks](import.md#clarity-blocks)). The families that have at least one block, by reason:

| Reason | Families, estimated (95 % CI) | Deployments, estimated |
|---|---:|---:|
| Code run at deployment, which v0.17 has no form for | 14.9 % (13.3–16.7) | 53.6 % |
| `as-contract` whose response is read as a value, which v0.17 has no form for | 1.4 % (0.9–2.0) | 42.8 % |
| `var-set`, `asserts!`, `let` or `begin` used as a value, where Lucid has statements | 1.2 % (0.8–1.9) | 0.9 % |
| A return type that neither the interface nor the type checker gives | 0.6 % (0.3–1.1) | 0.1 % |
| Four rarer reasons, 8 families in all | 0.5 % (0.2–0.9) | 0.4 % |

A family may have several reasons; 310 of the 351 families with a block keep one only for code run at deployment or an `as-contract` whose response is read. The largest family has both, which is why the deployments differ so much from the families. The code run at deployment is a mint, a `map-set`, or a call of another contract or of the contract's own functions, at the top level.

The four rarer reasons:

- an `unwrap!` whose exit value is computed, which Lucid has no form for (3 families);
- an overflow that lucidc finds in a constant expression (3);
- a type that the type checker leaves undetermined (1);
- a trait or a trait method whose name has no Lucid spelling (1).

What imports without a block but changes on the way:

| Change | Families | Forms |
|---|---:|---:|
| `as-contract` written `as contract with all_assets_unsafe { … }`, with the warning [`all-assets-unsafe`](warnings.md#all-assets-unsafe) until the allowances are written | 586 | 6,431 |
| `(as-contract tx-sender)` written `contract.self` | 622 | 3,415 |
| `block-height` of Clarity 1 and 2 written `block.tenure_height`, which is what it reads since epoch 3.0 | 123 | 505 |

- **Constants.** 1,146 of the 1,827 contracts deployed in the simnet publish some of their constants under another name than the original's, `ERR_TOO_BIG` for `err-too-big` ([What the Lucid keeps](import.md#what-the-lucid-keeps)).
- **Contracts never deployed.** A contract that a source names and that mainnet never deployed is recorded `"deployed": false` in `lucid.json`, and the import goes on ([Fetching a deployed contract](project.md#fetching-a-deployed-contract)): 429 such records, in 235 projects.
- **Lists and events.** `fold`, `map` and `filter` (22.0 % of the families) and `print` (31.5 %) are written as they are, and none of them is the reason of a block.
- **Comments.** 26,169 of 26,169 kept.

## What is refused

What has no exact form in Clarity 7 refuses the import, at its line, and nothing is written ([Refusals](import.md#refusals)):

| Reason | Families, estimated (95 % CI) | Deployments, estimated |
|---|---:|---:|
| `get-block-info?` in Clarity 1 or 2: its height is a tenure height since epoch 3.0 | 2.0 % (1.4–2.8) | 0.6 % |
| `at-block`: no Clarity since version 5 reads the past | 0.8 % (0.5–1.4) | 0.6 % |
| A name that Clarity refuses: a binding named like a primitive of the original's version, whose VM aborts the call (7 families); a binding, a parameter or a definition named like a definition or a primitive of Clarity 7 (5) | 0.6 % (0.4–1.1) | 0.3 % |
| What Clarity 7 refuses and the original's version admitted: `default-to` whose default is a tuple of other fields (7 families), a call with another number of arguments (2), a trait method named like a primitive of Clarity 7 (1) | 0.6 % (0.3–1.1) | 0.1 % |

## Faults of the import

None is left. The import's own check accepts each of the 1,828 contracts that it writes, and the Clarity that lucidc writes for each deploys in Clarity 7, but for the sBTC token, which the simnet already holds. No definition stays in a block for a fault of the import: each block has one of the reasons [above](#what-stays-in-clarity).

The first run of this measure, with the compiler of step 17e, found 38 families (2.2 %) that did not import for a fault of the import, and later runs found three more faults. Steps 17h to 17k fixed them all ([CHANGELOG.md](../CHANGELOG.md)), and the figures of this page are those of the compiler after them.

## Does the Lucid behave as the original?

Before it writes anything, the import compares the interface that the type checker gives the Lucid with the original's: the 1,828 contracts imported have the interface of their original. In the simnet, each original was deployed in its epoch and its version of Clarity, and the Clarity that lucidc wrote in epoch 4.1, at the same address and with the same dependencies; every public and read-only function was then called on both with generated arguments.

| | Result |
|---|---|
| Deployed in epoch 4.1 | 1,827 of 1,828 (the sBTC token, which the simnet already holds, aside) |
| Interface: functions, maps, variables, tokens, private functions | 1,825 of 1,827 the same, the constants up to case, `-` read as `_` |
| Calls: results and events | 38,459 of 38,501 the same (15,393 `ok`, 12,759 `err`, 8,909 plain values, 1,440 aborts) |
| Contracts the same on every call and every STX balance | 1,816 of 1,827 |

- **The 2 interfaces that differ** publish a constant under the name that the import gives it, of the shape `T_xyBAR`, which the spelling of Lucid splits at the change of case, `T_XY_BAR`. The Lucid says the original's name above the declaration, and the import's own check compares the constant under its new name; the comparison in the simnet, up to case and `-` only, does not.
- **The 42 calls that differ** are in 11 contracts: 6 read their own code hash, which differs with the code; 5 read the height of their deployment or of a block, which the two simnets do not share. Their STX balances are the same.

The arguments are generated, not chosen, so the deep paths of a contract are not reached. The fourteen contracts of the [corpus](verification.md#corpus), compared on written scenarios, are the deeper check.

## Building offline

In the folder that the import writes, `lucidc build` has Clarinet validate the project with its dependencies, offline: Clarinet first deploys them in an empty chain. It validates 1,668 of the 1,828 projects. For the others, 8.4 % of the imported families (7.2–9.8) and 5.1 % of the deployments, the build stops:

| Cause | Projects |
|---|---:|
| A dependency whose code at deployment aborts in the empty chain | 139 |
| A dependency that does not deploy there, with no code at deployment | 15 |
| The contract's own code at deployment aborts there | 6 |

The Lucid is not at fault: lucidc refuses none of the 160, and the simnet validates their Clarity. Of the 187 dependencies whose code at deployment aborts, mostly a mint, a transfer or a write of storage, 182 deploy in a chain where their deployers hold STX, which the empty chain of the check does not give them. 14 of the 15 projects of the second kind share one dependency that does not deploy there, for a reason not found yet. The check of `lucidc build` now funds those deployers and publishes the dependencies in the order of mainnet ([Building](project.md#building)); the next measure is in [PLAN.md](../PLAN.md#v018--code-at-deployment-as-contract-read-offline-validation-in-progress).

## Time

| | Time |
|---|---:|
| `lucidc import` from a node copied on disk, one contract at a time: median | 40 ms |
| 9 in 10 under | 364 ms |
| A contract with no dependency, median | 16 ms |
| A contract with dependencies, median | 85 ms |
| The slowest: a contract of 144 lines whose project holds 610 dependencies | 3.6 s |
| The largest source, 3,581 lines | 176 ms |
| A contract with 1,910 forms run at deployment | 0.2 s |
| `lucidc build` with Clarinet, median | 226 ms |

## How it was measured

- **The archive.** Every deployment of mainnet up to block 9,676,252 (December 8, 2026), as Hiro's API returns it: 140,621 successful, in 20,950 families. It is kept outside the repository, with the scripts that read it.
- **The sample.** The 200 largest families (99,171 deployments), all measured, and 1,800 drawn at random among the 20,750 others with Python's `random.Random("v017-sample").sample`, the first 500 of them the families of the design study of v0.17. One contract per family, its first deployment. 98 families are left out: 95 whose original does not deploy in a fresh simnet, and 3 boot contracts; the estimates assume that they would import as the others.
- **The node.** Each contract of the sample and every contract that it names, transitively, 6,853 in all, deployed in mainnet order in one simnet of the Clarinet SDK 4.2.0, each in its epoch and version of Clarity, which gives its interface; then served from disk as a Stacks node serves them.
- **The import.** `lucidc import ADDRESS.name --api file://…`, by lucidc built from the v0.17 branch at step 17m, then `lucidc build` in the folder written, with Clarinet 4.2.0. A project that Clarinet cannot validate is built again without it, and its requirements deployed alone to find the one that fails.
- **The round trip.** Two simnets with the same dependencies, deployed in mainnet order: the original in its epoch and version, the Clarity of lucidc in epoch 4.1, at the same address. Each public and read-only function is called twice, by the deployer and by another account, with four values for each scalar type, an empty and a one-element list, `none` and `some`, then the read-only functions once more. The results, the events and the STX balances are compared, the timestamps masked.
- **The estimates.** Over the families: the 200 largest as measured, and the share of the random families applied to the 20,750 others, with its 95 % Wilson interval. Over the deployments: each family weighted by its size, the random families by a ratio estimate.

Run again on the same archive with the same compiler, the scripts give the same tables, the times aside.
