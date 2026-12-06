import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// Recorded by deploying the six .clar files shipped in v0.3 into a simnet. The profile is the
// one of the only target since v0.8: Clarity 7 in epoch 4.1.
const baseline = JSON.parse(readFileSync(new URL('./abi-v0.3.json', import.meta.url), 'utf8'));

// First accepted difference with v0.3, since v0.8: these error constants are error values
// `(err uN)` and no longer `uN` codes (the Stacks Cookbook idiom, already the one of
// clarity-coin). A constant is readable only by its own contract: functions, maps, tokens,
// state variables and other constants are still compared strictly with the v0.3 reference,
// and each listed constant must change exactly from `uint128` to the type below.
const errorValue = { response: { ok: 'none', error: 'uint128' } };
const errorConstants = {
  token: ['OWNER_ONLY', 'ZERO_AMOUNT'],
  collectible: ['SENDER_ONLY', 'OWNER_ONLY', 'ZERO_PRICE', 'NO_LISTING', 'QUOTE_MISMATCH', 'MARKET_ONLY', 'BUYER_MISMATCH'],
  marketplace: ['DIRECT_BUYER_ONLY', 'SELF_PURCHASE', 'ZERO_PRICE'],
};

// Second accepted difference, since the default kebab-case conversion of v0.8: the camelCase
// Lucid names of `state` variables are emitted in kebab-case, as functions already were.
// Only these two state variables of Collectible change name; each must exist in the v0.3
// reference under its old name, with the type and access below, and nothing else moves: no
// map, no token, no function, no parameter and no tuple field of the six contracts had a
// name to convert. A state variable is readable only by its own contract.
const renamedVariables = {
  collectible: { lastId: 'last-id', lastRevision: 'last-revision' },
};

function expectedInterface(name) {
  const recorded = baseline.contracts[name];
  const migrated = new Set(errorConstants[name] ?? []);
  const renamed = new Map(Object.entries(renamedVariables[name] ?? {}));
  const variables = recorded.variables.map(variable => {
    const kebab = renamed.get(variable.name);
    if (renamed.delete(variable.name)) {
      assert.deepEqual(variable, { name: variable.name, type: 'uint128', access: 'variable' }, 'ABI v0.3 · ' + name);
      return { ...variable, name: kebab };
    }
    if (!migrated.delete(variable.name)) return variable;
    assert.deepEqual(variable, { name: variable.name, type: 'uint128', access: 'constant' }, 'ABI v0.3 · ' + name);
    return { ...variable, type: errorValue };
  });
  assert.equal(migrated.size, 0, 'constant missing from the v0.3 reference · ' + name + ' · ' + [...migrated]);
  assert.equal(renamed.size, 0, 'state variable missing from the v0.3 reference · ' + name + ' · ' + [...renamed.keys()]);
  return { ...recorded, variables };
}

export function checkPublishedABI(vm, names) {
  const interfaces = vm.getContractsInterfaces();
  for (const name of names) {
    const expected = { ...expectedInterface(name), ...baseline.profiles[vm.currentEpoch] };
    assert.deepEqual(interfaces.get(vm.deployer + '.' + name), expected, 'ABI v0.3 · ' + name);
  }
}
