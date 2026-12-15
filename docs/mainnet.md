# The mainnet, imported

What [`lucidc import`](import.md) gives on the contracts deployed on Stacks mainnet, measured with lucidc 0.23.0 on a sample of 2,000 families of contracts. An estimated 94.9 % of the families import with no `clarity` block, and 97.9 % of the deployments; none fails for a fault of the import, and in the simnet 1,816 of 1,827 behave as their original on every call generated.

A family is a template: the deployments whose sources differ only by their literals, a name or an amount. Mainnet holds 140,621 successful deployments in 20,950 families, and a few templates weigh most: the 200 largest families hold 70.5 % of the deployments, the largest alone 44,458. Each figure is given both ways, by families and by deployments. The figures are aggregates: no contract of mainnet is quoted or named here, and the repository holds none of their sources.

## In short

| Outcome | Families, estimated (95 % CI) | Deployments, estimated | Measured |
|---|---:|---:|---:|
| Imported, no `clarity` block | **94.9 %** (93.8–95.9) | 97.9 % | 1,810 |
| Imported, some definitions in `clarity` blocks | 1.0 % (0.7–1.6) | 0.4 % | 18 |
| Refused: no exact form in Clarity 7 | 4.0 % (3.2–5.1) | 1.7 % | 74 |
| Not imported: a fault of `lucidc import` | 0.0 % (0.0–0.2) | 0.0 % | 0 |

Of 1,902 families measured, 1,828 import, with the interface of their original ([Does the Lucid behave as the original?](#does-the-lucid-behave-as-the-original)). The largest templates run code at deployment, which the import writes in [`init`](contracts.md#code-run-at-deployment): the deployments import whole even more often than the families.

By the version of Clarity of the original:

| Clarity of the original | Families measured | Imported, no block |
|---|---:|---:|
| 1 | 533 | 507 (95 %) |
| 2 | 617 | 584 (95 %) |
| 3 | 362 | 342 (94 %) |
| 4 | 339 | 327 (96 %) |
| 5 and 6 | 51 | 50 (98 %) |

## What stays in Clarity

Of the 46,338 definitions of the imported contracts, 26 stay in a `clarity { }` block (0.1 %) ([Clarity blocks](import.md#clarity-blocks)). The 26,235 forms run at deployment, in 297 families (14.9 % of the families, 53.6 % of the deployments), are all in `init`: none stays in a block for one of the three reasons that would keep that code there, a definition written after it that would see it moved, a form with no Lucid form, or lucidc refusing the `init` written. The families that have at least one block, by reason:

| Reason | Families, estimated (95 % CI) | Deployments, estimated |
|---|---:|---:|
| A return type that neither the interface nor the type checker gives | 0.6 % (0.3–1.1) | 0.1 % |
| Five rarer reasons, 8 families in all | 0.5 % (0.2–0.9) | 0.3 % |

Each of the 18 families with a block has one reason. The five rarer ones:

- an overflow that lucidc finds in a constant expression (3 families);
- a `let` inside an operation: Lucid binds only in a statement, which would evaluate it before the operands written ahead of it (2);
- a type that the type checker leaves undetermined (1);
- an exit or a branch that never runs, `var-set` giving `true`, but that alone gives the function its return type (1);
- a trait or a trait method whose name has no Lucid spelling (1).

What imports without a block but changes on the way:

| Change | Families | Forms |
|---|---:|---:|
| `as-contract` written `as contract with all_assets_unsafe { … }`, with the warning [`all-assets-unsafe`](warnings.md#all-assets-unsafe) until the allowances are written | 586 | 6,431 |
| `(as-contract tx-sender)` written `contract.self` | 628 | 3,436 |
| `block-height` of Clarity 1 and 2 written `block.tenure_height`, which is what it reads since epoch 3.0 | 123 | 515 |
| `(asserts! (var-set …) e)` written as the assignment alone, since `var-set` gives `true` and the assertion never fails ([What the Lucid keeps](import.md#what-the-lucid-keeps)) | 4 | 14 |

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

None. The import's own check and Clarinet's check of the import accept each of the 1,828 contracts that it writes, and the Clarity that lucidc writes for each deploys in Clarity 7, but for the sBTC token, which the simnet already holds. No definition stays in a block for a fault of the import: each block has one of the reasons [above](#what-stays-in-clarity).

## Does the Lucid behave as the original?

Before it writes anything, the import compares the interface that the type checker gives the Lucid with the original's: the 1,828 contracts imported have the interface of their original. In the simnet, each original was deployed in its epoch and its version of Clarity, and the Clarity that lucidc wrote in epoch 4.1, at the same address and with the same dependencies; every public and read-only function was then called on both with generated arguments.

| | Result |
|---|---|
| Deployed in epoch 4.1 | 1,827 of 1,828 (the sBTC token, which the simnet already holds, aside) |
| The deployment: its events, and the data variables right after it | the same events in 1,826 of 1,827, and 6,009 of 6,024 data variables the same |
| Interface: functions, maps, variables, tokens, private functions | 1,827 of 1,827 the same, the constants up to case, `-` read as `_` |
| Calls: results and events | 38,459 of 38,501 the same (15,393 `ok`, 12,759 `err`, 8,909 plain values, 1,440 aborts) |
| Contracts the same on every call and every STX balance | 1,816 of 1,827 |

- **The deployment.** The 297 contracts with an `init` run it as their originals ran their code at the top level: the same events, but in one, which prints its code hash. The 15 data variables that differ, in 11 contracts, hold a height read at deployment, which differs by a block between the two simnets.
- **The 42 calls that differ** are in 11 contracts: 6 read their own code hash, which differs with the code; 5 read the height of their deployment or of a block, which the two simnets do not share. Their STX balances are the same.

The arguments are generated, not chosen, so the deep paths of a contract are not reached. The fourteen contracts of the [corpus](verification.md#corpus), compared on written scenarios, are the deeper check.

## Building offline

In the folder that the import writes, `lucidc build` has Clarinet validate the project with its dependencies, offline: Clarinet first deploys them in a chain of its own, where their deployers hold STX and they are published in the order of mainnet ([Building](project.md#building)). It validates 1,772 of the 1,828 projects with no network: none needs Clarinet to fetch a contract from Hiro's API.

For the 56 others, 3.2 % of the imported families (2.4–4.1) and 2.1 % of the deployments, the build stops:

| Cause | Projects |
|---|---:|
| A dependency whose code at deployment aborts in that chain | 48 |
| The contract's own `init` aborts there, run by the check's deployer rather than the original's | 8 |

The Lucid is not at fault: lucidc refuses none of the 56, and the simnet validates their Clarity. 44 of the 48 share one dependency, whose mint at deployment checks the height of the chain; the 4 others have three more whose code at deployment exits there. None of these dependencies deploys in the simnet of the round trip either, where they are published in the order of mainnet and their deployers funded: they need the chain of mainnet itself.

## Time

| | Time |
|---|---:|
| `lucidc import` from a node copied on disk, one contract at a time, Clarinet checking the project: median | 307 ms |
| 9 in 10 under | 901 ms |
| A contract with no dependency, median | 270 ms |
| A contract with dependencies, median | 391 ms |
| The slowest: a contract of 152 lines whose project holds 610 dependencies | 9.9 s |
| The largest source, 3,581 lines | 568 ms |
| A contract with 1,961 forms run at deployment, all in `init` | 493 ms |
| `lucidc import` without Clarinet, median | 45 ms |
| `lucidc build` with Clarinet, median | 269 ms |

## How it was measured

- **The archive.** Every deployment of mainnet up to block 9,676,252 (December 8, 2026), as Hiro's API returns it: 140,621 successful, in 20,950 families. It is kept outside the repository, with the scripts that read it.
- **The sample.** The 200 largest families (99,171 deployments), all measured, and 1,800 drawn at random among the 20,750 others with Python's `random.Random("v017-sample").sample`. One contract per family, its first deployment. 98 families are left out: 95 whose original does not deploy in a fresh simnet, and 3 boot contracts; the estimates assume that they would import as the others.
- **The node.** Each contract of the sample and every contract that it names, transitively, 6,853 in all, deployed in mainnet order in one simnet of the Clarinet SDK 4.3.0, each in its epoch and version of Clarity, which gives its interface; then served from disk as a Stacks node serves them.
- **The import.** `lucidc import ADDRESS.name --api file://…`, by lucidc 0.23.0, with Clarinet 4.3.0 in the `PATH`, which checks the project before the import writes it ([Checking the import](import.md#checking-the-import)), then `lucidc build` in the folder written, with Clarinet; both with no network. Imported again without Clarinet, each contract gives the same exit and the same files. A project that Clarinet cannot validate is built again without Clarinet, and the dependency that its errors name is read.
- **The round trip.** Two simnets with the same dependencies, deployed in mainnet order: the original in its epoch and version, the Clarity of lucidc in epoch 4.1, at the same address. The events of the two deployments and the data variables right after them are compared; then each public and read-only function is called twice, by the deployer and by another account, with four values for each scalar type, an empty and a one-element list, `none` and `some`, then the read-only functions once more. The results, the events and the STX balances are compared, the timestamps masked.
- **The estimates.** Over the families: the 200 largest as measured, and the share of the random families applied to the 20,750 others, with its 95 % Wilson interval. Over the deployments: each family weighted by its size, the random families by a ratio estimate.

Run again on the same archive with the same compiler, the scripts give the same tables, the times aside.
