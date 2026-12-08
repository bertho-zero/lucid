import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Cl } from '@stacks/transactions';

const traits = {
  ft: 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard',
  nft: 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait',
};
const relay = `(define-constant controller tx-sender)
(define-public (pay (beneficiary principal))
  (begin
    (asserts! (is-eq tx-sender controller) (err u199))
    (contract-call? .clarity-coin transfer u1 current-contract beneficiary none)))`;
const matchProbe = `contract MatchProbe {
    state hits: uint = 0u;
    state evaluations: uint = 0u;
    state total: uint = 0u;
    private fn count_optional(input: uint?): uint? {
        evaluations = evaluations + 1u;
        return input;
    }
    readonly fn get_total(): uint { return total; }
    public fn observe_optional(input: uint?): Result<uint,uint> {
        if let some(amount) = count_optional(input) {
            require(amount > 0u, err(70u));
            total = total + amount;
            print(amount);
        }
        return ok(get_total());
    }
    private fn record(input: Result<uint,uint>): Result<uint,uint> {
        hits = hits + 1u;
        return input;
    }
    public fn observe(input: Result<uint,uint>): Result<uint,uint> {
        return ok(match record(input) {
            err(code) => print(code + 100u),
            ok(amount) => { let value = amount + 1u; print(value) },
        });
    }
}`;

// Both VMs receive the exact same historical trait sources, IDs and language versions: those
// that the compiler ships (src/traits), which the examples need no dependency for (v0.15).
export function installStandards({ project, kind, epoch, examples, compile }) {
  const sources = join(examples, 'standards');
  const traitSources = join(examples, '..', 'src', 'traits');
  const cache = join(project, '.cache', 'requirements');
  mkdirSync(cache, { recursive: true });
  let manifest = '';
  for (const id of Object.values(traits)) {
    copyFileSync(join(traitSources, id + '.clar'), join(cache, id + '.clar'));
    copyFileSync(join(traitSources, id + '.json'), join(cache, id + '.json'));
    manifest += '\n[[project.requirements]]\ncontract_id = "' + id + '"\n';
  }
  const inputs = [
    ['clarity-coin', 'ClarityCoin.luc', []],
    ['collectible', 'Collectible.luc', []],
    ['asset-reader', 'AssetReader.luc', []],
    ['relay', null, []],
    ['match-probe', null, []],
  ];
  for (const [name, input, requirements] of inputs) {
    const target = join(project, 'contracts', name + '.clar');
    if (kind === 'reference' && name === 'clarity-coin') {
      copyFileSync(join(sources, 'clarity-coin.clar'), target);
    } else if (name === 'relay') {
      writeFileSync(target, relay);
    } else if (name === 'match-probe') {
      const fixture = join(project, 'probe.luc');
      writeFileSync(fixture, matchProbe);
      compile(fixture, target, name, []);
    } else {
      const source = join(examples, input);
      assert.doesNotMatch(readFileSync(source, 'utf8'), /\bclarity\s*(?:\{|::|<)/);
      compile(source, target, name, requirements);
    }
    manifest += '\n[contracts.' + name + ']\npath = "contracts/' + name + '.clar"\nepoch = "' + epoch + '"\n';
  }
  return manifest;
}

export function checkCoin(reference, generated) {
  const owner = generated.deployer;
  const alice = generated.getAccounts().get('wallet_1'),
    bob = generated.getAccounts().get('wallet_2');
  const id = owner + '.clarity-coin';
  const getAbi = (vm) => vm.getContractsInterfaces().get(id);
  assert.deepEqual(getAbi(generated), getAbi(reference));
  const names = getAbi(generated)
    .functions.map((f) => f.name)
    .sort();
  assert.deepEqual(names, [
    'get-balance',
    'get-decimals',
    'get-name',
    'get-symbol',
    'get-token-uri',
    'get-total-supply',
    'mint',
    'transfer',
  ]);
  const w = Cl.principal,
    u = Cl.uint,
    ok = Cl.ok,
    err = (n) => Cl.error(u(n));
  const relayId = owner + '.relay',
    yes = ok(Cl.bool(true));
  const accounts = [alice, bob, relayId];
  const balances = new Map(accounts.map((k) => [k, 0]));
  const noMemo = Cl.none();
  let supply = 0,
    checks = 0;
  function verify(method, args, sender, expected, events = [], contract = 'clarity-coin') {
    const invoke = (vm) =>
      method.startsWith('get-')
        ? vm.callReadOnlyFn(contract, method, args, sender)
        : vm.callPublicFn(contract, method, args, sender);
    const actual = invoke(generated),
      oracle = invoke(reference);
    assert.deepEqual(actual.result, expected, method);
    assert.deepEqual(actual.result, oracle.result, method);
    assert.deepEqual(actual.events, oracle.events, method + ' event payloads and order');
    assert.deepEqual(
      actual.events.map((e) => e.event),
      events,
      method + ' events',
    );
    for (const vm of [reference, generated]) {
      const read = (name, params) => vm.callReadOnlyFn('clarity-coin', name, params, owner).result;
      assert.deepEqual(read('get-total-supply', []), ok(u(supply)));
      for (const [account, amount] of balances)
        assert.deepEqual(read('get-balance', [w(account)]), ok(u(amount)));
    }
    checks++;
    return actual;
  }
  for (const [method, expected] of [
    ['get-name', Cl.stringAscii('Clarity Coin')],
    ['get-symbol', Cl.stringAscii('CC')],
    ['get-decimals', u(6)],
    ['get-token-uri', Cl.some(Cl.stringUtf8('https://hiro.so'))],
    ['get-total-supply', u(0)],
  ])
    verify(method, [], owner, ok(expected));
  verify('get-balance', [w(alice)], owner, ok(u(0)));
  verify('mint', [u(10), w(alice)], bob, err(100));
  supply = 100;
  balances.set(alice, 100);
  verify('mint', [u(100), w(alice)], owner, yes, ['ft_mint_event']);
  function transfer(amount, from, to, memo, signer, expected) {
    const events = [];
    if (expected === yes) {
      balances.set(from, balances.get(from) - amount);
      balances.set(to, balances.get(to) + amount);
      events.push('ft_transfer_event');
      if (memo.type === 'some') events.push('print_event');
    }
    const tx = verify('transfer', [u(amount), w(from), w(to), memo], signer, expected, events);
    if (events.length === 2) {
      const event = tx.events[1].data;
      assert.deepEqual(event.value, memo.value);
      assert.equal(event.contract_identifier, id);
    }
  }
  const full = Cl.some(Cl.buffer(Uint8Array.from({ length: 34 }, (_, i) => i)));
  transfer(10, alice, bob, noMemo, alice, yes);
  transfer(12, alice, bob, full, alice, yes);
  transfer(1, alice, bob, Cl.some(Cl.buffer(new Uint8Array())), alice, yes);
  transfer(1, alice, bob, full, bob, err(101));
  transfer(101, alice, bob, full, alice, err(1));
  transfer(1, alice, alice, noMemo, alice, err(2));
  transfer(0, alice, bob, full, alice, err(3));
  transfer(3, alice, relayId, noMemo, alice, yes);
  balances.set(relayId, 2);
  balances.set(bob, balances.get(bob) + 1);
  verify('pay', [w(bob)], owner, yes, ['ft_transfer_event'], 'relay');
  return checks;
}

export function checkNFTAndReader(vm) {
  const who = vm.deployer,
    buyer = vm.getAccounts().get('wallet_2');
  const addr = Cl.principal,
    u = Cl.uint,
    ok = Cl.ok;
  const coin = Cl.contractPrincipal(who, 'clarity-coin'),
    nft = Cl.contractPrincipal(who, 'collectible');
  const ro = (method, args) => vm.callReadOnlyFn('collectible', method, args, who).result;
  const call = (name, method, args, sender) => vm.callPublicFn(name, method, args, sender);
  const position = (id, owner) => {
    const balance = vm.callReadOnlyFn('clarity-coin', 'get-balance', [addr(buyer)], who).result.value;
    const tx = call('asset-reader', 'inspect', [coin, nft, addr(buyer), u(id)], buyer);
    assert.deepEqual(tx.result, ok(Cl.tuple({ balance, owner })));
  };
  assert.deepEqual(ro('get-last-token-id', []), ok(u(0)));
  assert.deepEqual(ro('get-token-uri', [u(1)]), ok(Cl.none()));
  position(1, Cl.none());
  const mint = call('collectible', 'mint', [], who);
  assert.deepEqual(mint.result, ok(u(1)));
  assert.deepEqual(
    mint.events.map((e) => e.event),
    ['nft_mint_event'],
  );
  assert.deepEqual(ro('get-last-token-id', []), ok(u(1)));
  assert.deepEqual(ro('get-owner', [u(1)]), ok(Cl.some(addr(who))));
  position(1, Cl.some(addr(who)));
  const args = [u(1), addr(who), addr(buyer)];
  const denied = call('collectible', 'transfer', args, buyer);
  assert.deepEqual(denied.result, Cl.error(u(101)));
  assert.deepEqual(denied.events, []);
  const transfer = call('collectible', 'transfer', args, who);
  assert.deepEqual(transfer.result, ok(Cl.bool(true)));
  assert.deepEqual(
    transfer.events.map((e) => e.event),
    ['nft_transfer_event'],
  );
  position(1, Cl.some(addr(buyer)));
  for (const [input, expected, hits] of [
    [ok(u(4)), 5, 1],
    [Cl.error(u(4)), 104, 2],
  ]) {
    const tx = call('match-probe', 'observe', [input], who);
    assert.deepEqual(tx.result, ok(u(expected)));
    assert.deepEqual(
      tx.events.map((e) => e.event),
      ['print_event'],
    );
    assert.deepEqual(tx.events[0].data.value, u(expected));
    assert.deepEqual(vm.getDataVar('match-probe', 'hits'), u(hits));
  }
  for (const [input, expected, events, evaluations] of [
    [Cl.none(), ok(u(0)), [], 1],
    [Cl.some(u(7)), ok(u(7)), ['print_event'], 2],
    [Cl.some(u(0)), Cl.error(u(70)), [], 2],
    [Cl.none(), ok(u(7)), [], 3],
  ]) {
    const tx = call('match-probe', 'observe-optional', [input], who);
    assert.deepEqual(tx.result, expected);
    assert.deepEqual(tx.events.map(e => e.event), events);
    assert.deepEqual(vm.getDataVar('match-probe', 'evaluations'), u(evaluations));
  }
  assert.deepEqual(vm.callReadOnlyFn('match-probe', 'get-total', [], who).result, u(7));
}
