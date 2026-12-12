import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet, tx as blockTx } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';
import { checkPublishedABI } from './abi.mjs';
import { temporaryFolder } from './temporary.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const compiler = process.env.LUCIDC ? resolve(process.env.LUCIDC) : join(root, 'target/release/lucidc');
const clarinet = process.env.CLARINET?.includes('/') ? resolve(process.env.CLARINET) : (process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-sale-');
const coin = 'clarity-coin', nft = 'collectible', market = 'marketplace';
const u = Cl.uint, who = Cl.principal, ok = Cl.ok, yes = ok(Cl.bool(true));
const err = code => Cl.error(u(code));
const quote = (seller, price, revision) => Cl.tuple({ seller: who(seller), price: u(price), revision: u(revision) });

async function deploy(epoch) {
  const manifest = execFileSync(compiler, ['build', '--epoch', epoch, '--clarinet', clarinet], {
    cwd: temporary, encoding: 'utf8',
  }).trim();
  const names = ['marketplace', 'asset-reader', 'clarity-coin', 'collectible', 'token', 'fallback'];
  for (const name of names) {
    const file = name + '.clar';
    assert.equal(readFileSync(join(dirname(manifest), 'contracts', file), 'utf8'),
      readFileSync(join(root, 'examples', 'clarity', file), 'utf8'), epoch + ' · ' + file);
  }
  const vm = await initSimnet(manifest, true);
  assert.equal(vm.currentEpoch, epoch);
  checkPublishedABI(vm, names);
  vm.deployContract('forwarder', `(define-public (forward (id uint) (quote (tuple (seller principal) (price uint) (revision uint))))
    (contract-call? .marketplace buy id quote))`, { clarityVersion: 7 }, vm.deployer);
  return vm;
}

function check(vm) {
  const issuer = vm.deployer, wallets = vm.getAccounts();
  const seller = wallets.get('wallet_1'), buyer = wallets.get('wallet_2'), other = wallets.get('wallet_3');
  const id = u(1), otherId = u(2);
  const tx = (contract, method, args, sender) => vm.callPublicFn(contract, method, args, sender);
  const read = (contract, method, args) => vm.callReadOnlyFn(contract, method, args, issuer).result;
  const balance = account => Number(read(coin, 'get-balance', [who(account)]).value.value);
  const listing = token => read(nft, 'get-listing', [token]);
  const owner = token => read(nft, 'get-owner', [token]);
  const list = (account, price, token = id) => tx(nft, 'list-for-sale', [token, u(price)], account);
  const cancel = (account, rev) => tx(nft, 'cancel-sale', [id, u(rev)], account);
  const buy = (account, order, token = id) => tx(market, 'buy', [token, order], account);
  const transfer = (from, to) => tx(nft, 'transfer', [id, who(from), who(to)], from);
  function snapshot() {
    return {buyer: balance(buyer), seller: balance(seller), other: balance(other),
      owner: Cl.prettyPrint(owner(id)), offer: Cl.prettyPrint(listing(id)),
      supply: Cl.prettyPrint(read(coin, 'get-total-supply', []))};
  }
  function denied(action, code) {
    const before = snapshot();
    const result = action();
    assert.deepEqual(result.result, err(code));
    assert.deepEqual(result.events, []);
    assert.deepEqual(snapshot(), before);
  }

  assert.deepEqual(tx(nft, 'mint', [], seller).result, ok(id));
  assert.deepEqual(tx(nft, 'mint', [], seller).result, ok(otherId));
  assert.deepEqual(tx(coin, 'mint', [u(100_000_000), who(buyer)], issuer).result, yes);
  assert.deepEqual(listing(id), Cl.none());
  denied(() => list(other, 25_000_000), 400);
  denied(() => list(seller, 0), 401);
  denied(() => list(seller, 1, u(999)), 400);

  const price = 25_000_000;
  const old = quote(seller, price, 1), fresh = quote(seller, price, 2);
  assert.deepEqual(list(seller, price).result, ok(old));
  assert.deepEqual(owner(id), ok(Cl.some(who(seller))));
  denied(() => cancel(other, 1), 400);
  assert.deepEqual(cancel(seller, 1).result, yes);
  assert.deepEqual(listing(id), Cl.none());
  denied(() => cancel(seller, 1), 402);
  assert.deepEqual(list(seller, price).result, ok(fresh));
  denied(() => cancel(seller, 1), 403);

  // The earlier quote has the same NFT, seller and price. Only its revision is stale.
  const before = snapshot();
  const refused = buy(buyer, old);
  const trace = vm.getLastContractCallTrace();
  assert.match(trace, /\.clarity-coin transfer\b[\s\S]*?ft transfer event: transfer 25000000 clarity-coin[\s\S]*?\(ok true\)[\s\S]*?\.collectible settle-sale\b[\s\S]*?\(err u403\)/);
  assert.deepEqual(refused.result, err(403));
  assert.deepEqual(refused.events, []);
  const after = snapshot();
  assert.deepEqual(after, before);
  assert.deepEqual(listing(id), Cl.some(fresh));
  assert.deepEqual(owner(id), ok(Cl.some(who(seller))));
  assert.equal(before.buyer, 100_000_000);
  assert.equal(before.seller, 0);

  denied(() => buy(other, fresh), 1);        // Insufficient funds at the payment step.
  denied(() => buy(seller, fresh), 411);
  denied(() => buy(buyer, quote(seller, 0, 2)), 412);
  denied(() => buy(buyer, quote(seller, 1, 2)), 403);
  denied(() => buy(buyer, quote(other, price, 2)), 403);
  denied(() => buy(buyer, fresh, otherId), 403);
  denied(() => tx('forwarder', 'forward', [id, fresh], buyer), 410);
  denied(() => tx(nft, 'settle-sale', [id, fresh, who(buyer)], buyer), 404);

  const sold = buy(buyer, fresh);
  assert.deepEqual(sold.result, yes);
  assert.deepEqual(sold.events.map(event => event.event), ['ft_transfer_event', 'nft_transfer_event']);
  for (const event of sold.events) {
    assert.equal(event.data.sender, event.event === 'ft_transfer_event' ? buyer : seller);
    assert.equal(event.data.recipient, event.event === 'ft_transfer_event' ? seller : buyer);
  }
  assert.equal(String(sold.events[0].data.amount), String(price));
  assert.deepEqual(sold.events[1].data.value, id);
  assert.deepEqual(owner(id), ok(Cl.some(who(buyer))));
  assert.deepEqual(listing(id), Cl.none());
  assert.equal(balance(buyer), 75_000_000);
  assert.equal(balance(seller), price);
  const settled = snapshot();
  denied(() => buy(buyer, fresh), 403);

  const third = quote(buyer, 10_000_000, 3), fourth = quote(buyer, 8_000_000, 4);
  assert.deepEqual(list(buyer, 10_000_000).result, ok(third));
  assert.deepEqual(list(buyer, 8_000_000).result, ok(fourth));
  denied(() => buy(seller, third), 403);
  assert.deepEqual(listing(id), Cl.some(fourth));
  assert.deepEqual(transfer(buyer, other).result, yes);
  assert.deepEqual(listing(id), Cl.none());
  assert.deepEqual(transfer(other, buyer).result, yes);
  denied(() => buy(seller, fourth), 403);
  assert.deepEqual(owner(otherId), ok(Cl.some(who(seller))));
  const secondOffer = quote(seller, 10_000_000, 5);
  assert.deepEqual(list(seller, 10_000_000, otherId).result, ok(secondOffer));
  assert.deepEqual(tx(coin, 'mint', [u(price), who(other)], issuer).result, yes);
  const race = vm.mineBlock([buyer, other].map(account =>
    blockTx.callPublicFn(market, 'buy', [otherId, secondOffer], account)));
  assert.deepEqual(race.map(r => r.status), ['success', 'included_failure']);
  assert.deepEqual(race.map(r => r.execution.result), [yes, err(403)]);
  assert.deepEqual(race[0].execution.events.map(e => e.event), ['ft_transfer_event', 'nft_transfer_event']);
  assert.deepEqual(race[1].execution.events, []);
  assert.deepEqual(owner(otherId), ok(Cl.some(who(buyer))));
  assert.deepEqual(listing(otherId), Cl.none());
  assert.equal(balance(buyer), 65_000_000);
  assert.equal(balance(seller), 35_000_000);
  assert.equal(balance(other), price);
  return { before, after, settled, trace, rolledBackEvents: refused.events,
    committedEvents: sold.events.map(e => e.event), sameBlockResults: race.map(r => Cl.prettyPrint(r.execution.result)) };
}

try {
  assert.equal(execFileSync(clarinet, ['--version'], {encoding: 'utf8'}).trim(), 'clarinet 4.3.0');
  // The examples as the chain deploys them: without the test file of Clarity Coin, whose forms
  // the copy in build/ holds for the simnet only (v0.20), and which tests/properties.mjs runs.
  const manifest = JSON.parse(readFileSync(join(root, 'lucid.json'), 'utf8'));
  for (const c of manifest.contracts) delete c.tests;
  writeFileSync(join(temporary, 'lucid.json'), JSON.stringify(manifest, null, 2) + '\n');
  cpSync(join(root, 'examples'), join(temporary, 'examples'), {recursive: true});
  const epoch = '4.1';
  const proof = check(await deploy(epoch));
  const report = [{epoch, clarity: 7, ...proof}];
  console.log('Epoch ' + epoch + ' · purchase, cancellation, revision, refusal and payment rollback validated');
  if (process.argv[2]) writeFileSync(resolve(process.argv[2]), JSON.stringify(report, null, 2) + '\n');
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
