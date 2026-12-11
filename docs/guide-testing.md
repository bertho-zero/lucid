# Testing a project

The contracts of a Lucid project are tested in TypeScript, with Vitest and the Clarinet SDK, on the Clarinet project that `lucidc build` writes. This page sets up the tests of a project of `lucidc new`, and shows what a test writes for the names, the values and the context of a call. What must hold for any argument and any sequence of calls is written in Lucid instead, as properties and invariants ([Properties and invariants](properties.md)).

## Setting up

The tests live beside `lucid.json`: a `package.json`, a `vitest.config.ts` and a folder `tests/`. The `package.json` pins the Clarinet SDK of Clarinet 4.2.0, the version that `lucidc` runs:

```json file=package.json
{
  "private": true,
  "type": "module",
  "scripts": {
    "test": "manifest=$(lucidc build) && vitest run -- --manifest \"$manifest\""
  },
  "devDependencies": {
    "@stacks/clarinet-sdk": "4.2.0",
    "@stacks/transactions": "7.8.0",
    "vitest": "5.0.5",
    "vitest-environment-clarinet": "4.0.0"
  }
}
```

`vitest.config.ts` gives each test file the simnet of the SDK:

```ts file=vitest.config.ts
import { defineConfig } from "vitest/config";
import { getClarinetVitestsArgv, vitestSetupFilePath } from "@stacks/clarinet-sdk/vitest";

export default defineConfig({
  test: {
    environment: "clarinet",
    pool: "forks",
    isolate: false,
    maxWorkers: 1,
    setupFiles: [vitestSetupFilePath],
    environmentOptions: { clarinet: getClarinetVitestsArgv() },
  },
});
```

`npm install` installs the packages into `node_modules/`, which goes into `.gitignore` beside `build/`.

For an editor to know `simnet` and the matchers, a `tsconfig.json` includes the declarations of the SDK:

```json file=tsconfig.json
{
  "compilerOptions": { "target": "ESNext", "module": "ESNext", "moduleResolution": "bundler", "strict": true, "skipLibCheck": true, "noEmit": true },
  "include": ["node_modules/@stacks/clarinet-sdk/vitest-helpers/src/*.d.ts", "tests"]
}
```

## Running the tests

`npm test` runs `lucidc build`, then Vitest on the `Clarinet.toml` that the build prints, under `build/4.1/gen-…/` ([Build outputs](project.md#build-outputs)). The tests thus run the Clarity compiled from the sources as they are, and a build that fails runs none.

Vitest runs every `*.test.ts` file of the project, each test on a new simnet: the contracts deployed, the accounts funded, nothing else. The SDK deploys them with a plan of its own, and prints `Updated deployment plan file` when it differs from the build's ([A project with dependencies](#a-project-with-dependencies)).

## A first test

The token of `lucidc new` lets only its deployer mint:

<!-- lucid context: fungible clarity_coin: Token; const ERR_OWNER_ONLY = err(100); const CONTRACT_OWNER = tx.sender; -->
```lucid
public fn mint(amount: uint, recipient: principal): Result<bool, uint> {
    require(tx.sender == CONTRACT_OWNER, ERR_OWNER_ONLY);
    return clarity_coin.mint(amount, recipient);
}
```

`tests/clarity-coin.test.ts` mints as the deployer, reads the balance, then checks that another account cannot mint:

```ts file=tests/clarity-coin.test.ts
import { expect, it } from "vitest";
import { Cl } from "@stacks/transactions";

const accounts = simnet.getAccounts();
const deployer = accounts.get("deployer")!;
const alice = accounts.get("wallet_1")!;

const ERR_OWNER_ONLY = Cl.uint(100);

it("mints for the deployer", () => {
  const { result } = simnet.callPublicFn("clarity-coin", "mint", [Cl.uint(1000), Cl.principal(alice)], deployer);
  expect(result).toBeOk(Cl.bool(true));

  const balance = simnet.callReadOnlyFn("clarity-coin", "get-balance", [Cl.principal(alice)], alice);
  expect(balance.result).toBeOk(Cl.uint(1000));
});

it("refuses to mint for anyone else", () => {
  const { result } = simnet.callPublicFn("clarity-coin", "mint", [Cl.uint(1000), Cl.principal(alice)], alice);
  expect(result).toBeErr(ERR_OWNER_ONLY);
});
```

A call names the contract, the function, its arguments and its sender, and returns the `result` of the function and the `events` of the call.

## Names

A test writes the names of the Clarity, which are the Lucid names in kebab-case ([Naming](naming.md)):

| In Lucid | In a test |
|---|---|
| The contract `clarity-coin` of `lucid.json` | `"clarity-coin"`, its `name` in the manifest |
| `fn get_balance`, `map entries`, `state count` | `"get-balance"`, `"entries"`, `"count"` |
| A field, `created_at` | `"created-at"` |
| A constant, `ERR_OWNER_ONLY` | Its value, `Cl.uint(100)` |
| A name set by `@name("…")` | That name |

The Clarity of `contracts/` shows each name as a test writes it.

## Checking an error

A test sees the value of an error constant, not its name: `ERR_OWNER_ONLY = err(100)` is `Cl.uint(100)` in `toBeErr`. Name each value once at the top of the test file, as the first test does. The `@error` tags of a function list the error constants that it returns ([The errors a function returns](documentation.md#the-errors-a-function-returns)).

An abort is not an `err` ([Forcing a value](errors.md#forcing-a-value)): an overflow or `x!` on `none` makes the call throw, which `expect(() => …).toThrow()` checks.

## Values

Arguments and results are Clarity values, built with `Cl` of `@stacks/transactions`:

| Lucid | In a test |
|---|---|
| `uint`, `int` | `Cl.uint(1000)`, `Cl.int(-5)` |
| `bool` | `Cl.bool(true)` |
| `principal` | `Cl.principal(alice)`; a contract, `Cl.contractPrincipal(deployer, "clarity-coin")` |
| `Buff<N>` | `Cl.bufferFromHex("cafe")` |
| `Ascii<N>`, `Utf8<N>` | `Cl.stringAscii("CC")`, `Cl.stringUtf8("Clarity Coin")` |
| `T?` | `Cl.some(v)`, `Cl.none()` |
| `Result<T, E>` | `Cl.ok(v)`, `Cl.error(e)` |
| `List<T, N>` | `Cl.list([Cl.uint(1), Cl.uint(2)])` |
| A struct or a tuple | `Cl.tuple({ owner: Cl.principal(alice), "created-at": Cl.uint(4) })` |

A result is compared with `toBeOk`, `toBeErr`, `toBeSome`, `toBeNone`, `toBeUint`, `toBeBool` and the other matchers of the [SDK reference](https://docs.stacks.co/reference/clarinet-js-sdk/sdk-reference).

## Calling as another account

The last argument of a call is its sender, which the function reads as `tx.sender`, and as `contract.caller` too. `simnet.getAccounts()` gives `deployer`, `wallet_1` to `wallet_8` and `faucet`, each with 100,000,000 STX. The deployer deploys the contracts of the project, so it is the `CONTRACT_OWNER` of the token. In `tests/clarity-coin.test.ts`:

```ts file=tests/clarity-coin.test.ts
const bob = accounts.get("wallet_2")!;
const ERR_NOT_TOKEN_OWNER = Cl.uint(101);

it("lets only the owner move tokens", () => {
  simnet.callPublicFn("clarity-coin", "mint", [Cl.uint(1000), Cl.principal(alice)], deployer);

  const transfer = [Cl.uint(100), Cl.principal(alice), Cl.principal(bob), Cl.none()];
  expect(simnet.callPublicFn("clarity-coin", "transfer", transfer, bob).result).toBeErr(ERR_NOT_TOKEN_OWNER);
  expect(simnet.callPublicFn("clarity-coin", "transfer", transfer, alice).result).toBeOk(Cl.bool(true));
});
```

## Reading maps and state

`simnet.getMapEntry` reads an entry of a map, as an optional, and `simnet.getDataVar` a `state` variable; a struct is a tuple. With this contract, `src/Registry.luc`, named `registry` in `lucid.json`:

```lucid file=src/Registry.luc
contract Registry {
    struct Entry { owner: principal, created_at: uint }

    map entries: Map<uint, Entry>;
    state count: uint = 0;

    public fn register(id: uint): Result<bool, uint> {
        entries[id] = { owner: tx.sender, created_at: block.height };
        count += 1;
        return ok(true);
    }

    readonly fn entry_of(id: uint): Entry? {
        return entries[id];
    }
}
```

`tests/registry.test.ts`:

```ts file=tests/registry.test.ts
import { expect, it } from "vitest";
import { Cl } from "@stacks/transactions";

const alice = simnet.getAccounts().get("wallet_1")!;

it("records the owner and the height", () => {
  simnet.callPublicFn("registry", "register", [Cl.uint(7)], alice);

  const entry = simnet.getMapEntry("registry", "entries", Cl.uint(7));
  expect(entry).toBeSome(Cl.tuple({ owner: Cl.principal(alice), "created-at": Cl.uint(simnet.blockHeight) }));
  expect(simnet.getDataVar("registry", "count")).toBeUint(1);
});
```

`simnet.callPrivateFn` calls a private function, as `callPublicFn` calls a public one.

## Advancing blocks

Each call is mined in a block of its own: after a call, `simnet.blockHeight` is the `block.height` that it read. A call does not move `block.burn_height`, which is `simnet.burnBlockHeight`. `simnet.mineEmptyBlocks(n)` lets `n` blocks pass, and moves both heights by `n`. In `tests/registry.test.ts`:

```ts file=tests/registry.test.ts
it("records a later height", () => {
  const start = simnet.blockHeight;
  simnet.mineEmptyBlocks(10);
  simnet.callPublicFn("registry", "register", [Cl.uint(7)], alice);

  const entry = simnet.getMapEntry("registry", "entries", Cl.uint(7));
  expect(entry).toBeSome(Cl.tuple({ owner: Cl.principal(alice), "created-at": Cl.uint(start + 11) }));
});
```

`simnet.mineBlock([tx.callPublicFn(…), …])`, with `tx` of `@stacks/clarinet-sdk`, mines several calls in one block and gives the `status` of each.

## Reading events

A call returns its events in order. `print(v)` gives a `print_event` whose `data.value` is `v`; the operations of a token and `stx.transfer` give `ft_transfer_event`, `stx_transfer_event` and the like. The token's `transfer` prints its memo:

```ts file=tests/clarity-coin.test.ts
it("prints the memo of a transfer", () => {
  simnet.callPublicFn("clarity-coin", "mint", [Cl.uint(1000), Cl.principal(alice)], deployer);

  const memo = Cl.bufferFromHex("cafe");
  const transfer = [Cl.uint(100), Cl.principal(alice), Cl.principal(bob), Cl.some(memo)];
  const { events } = simnet.callPublicFn("clarity-coin", "transfer", transfer, alice);
  expect(events.map((e) => e.event)).toEqual(["ft_transfer_event", "print_event"]);
  expect(events[1].data.value).toEqual(memo);
});
```

## Reading balances

`simnet.getAssetsMap()` gives every balance: the STX under `"STX"`, in micro-STX, and a token under `".contract.token"`:

```ts file=tests/clarity-coin.test.ts
it("moves the balances", () => {
  simnet.callPublicFn("clarity-coin", "mint", [Cl.uint(1000), Cl.principal(alice)], deployer);
  simnet.callPublicFn("clarity-coin", "transfer", [Cl.uint(100), Cl.principal(alice), Cl.principal(bob), Cl.none()], alice);

  const assets = simnet.getAssetsMap();
  expect(assets.get(".clarity-coin.clarity-coin")?.get(bob)).toBe(100n);
  expect(assets.get("STX")?.get(bob)).toBe(100_000_000_000_000n);
});
```

## A project with dependencies

The SDK deploys the build with a plan of its own, whose chain differs from the one that `lucidc build` checks ([Building](project.md#building)):

- the addresses that deploy the dependencies hold no STX: `simnet.mintSTX(address, amount)` gives some to one when a test needs it;
- Clarinet orders the dependencies itself, not by their height on mainnet.

A dependency that pays at deployment, or that Clarinet deploys before a contract that it names, does not deploy there, though `lucidc build` accepts it: Vitest then stops with `use of unresolved contract` and the id of the dependency.

## Coverage and costs

`npm test -- --coverage --costs` writes `lcov.info`, the lines of the build's Clarity that the tests ran, and `costs-reports.json`, the cost of each call. Clarinet's [unit testing guide](https://docs.stacks.co/clarinet/testing-with-clarinet-sdk) and the [SDK reference](https://docs.stacks.co/reference/clarinet-js-sdk/sdk-reference) give the rest: `mineBlock`, post-conditions, contracts deployed by a test.
