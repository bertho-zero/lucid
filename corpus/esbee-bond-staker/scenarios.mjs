// Simnet scenarios of the Esbee DAO system (six contracts), for equivalence.mjs.
// Built from the upstream vitest suites (fastpool/sbtc-pool-bond-staker, tests/), replayed as one
// sequence per suite: the same calls on the deployed originals (Clarity 6, epoch 4.0) and on the
// Lucid ports (Clarity 7, epoch 4.1). Every public function of the six contracts is called, with
// its refusals; the read-only functions are read at the steps where their answer changes.
//
// What the simnet of Clarinet 4.2.0 provides: pox-5 (boot contract; the mainnet address
// SP000000000000000000002Q6VF78 of the originals is remapped by Clarinet), sbtc-registry,
// sbtc-token and sbtc-deposit (embedded, deployed by the `requirements`). sbtc-withdrawal is the
// corpus stub of deps/sbtc-withdrawal.clar, seeded in .cache/requirements. The signer managers are
// the helpers bond-manager-a, bond-manager-b and bond-manager-callback of sim-helpers/.
// Simnet schedule of pox-5: cycles of 1,050 burn blocks, prepare phase of 50, a bond period every
// 2 cycles: bond N starts at N * 2,100 and its 12 cycles end where bond N + 6 starts.
import { createHash } from 'node:crypto';
import { Cl, privateKeyToPublic, signMessageHashRsv } from '@stacks/transactions';

const POX = 'ST000000000000000000002AMW42H.pox-5';
// pox-5's bond admin in the simnet of Clarinet 4.2.0 (the data variable `bond-admin`).
const BOND_ADMIN = 'ST72DMR3MJKS7RVBY33JVV7EEJSQ1PYDVHE5T2XC';
const SBTC = 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4';
const TOKEN = `${SBTC}.sbtc-token`, REGISTRY = `${SBTC}.sbtc-registry`;
const DEPOSIT = `${SBTC}.sbtc-deposit`, WITHDRAWAL = `${SBTC}.sbtc-withdrawal`;
const POOL = 'esbee-dao-bond-staker-1', BRIDGE = 'bond-bridge-1', TREASURY = 'bond-treasury-1';
const DAO = 'esbee-dao-1', BTC = 'iou-bond-btc-1', STX = 'iou-bond-stx-1';
const MANAGER_A = 'bond-manager-a', MANAGER_B = 'bond-manager-b', MANAGER_CB = 'bond-manager-callback';

const u = Cl.uint, p = Cl.principal, b = Cl.bool, none = Cl.none(), some = Cl.some;
const hexb = h => Cl.bufferFromHex(h);

// Values read back from a result.
const unwrap = cv => (cv?.type === 'ok' || cv?.type === 'some') ? cv.value : cv;
const num = cv => Number(unwrap(cv).value);
const field = (cv, name) => unwrap(cv).value[name];
const bufHex = cv => { const v = unwrap(cv).value; return typeof v === 'string' ? v : Buffer.from(v).toString('hex'); };

// Bitcoin, just enough for the bridge: the legacy serialisation, whose hash is the txid, or the
// witness one (one witness item per input), which `get-bitcoin-tx-output?` also reads.
const sha256 = buf => createHash('sha256').update(buf).digest();
const hash160 = hex => createHash('ripemd160').update(sha256(Buffer.from(hex, 'hex'))).digest('hex');
const le = (n, bytes) => { let h = ''; let v = BigInt(n); for (let i = 0; i < bytes; i++) { h += (v & 0xffn).toString(16).padStart(2, '0'); v >>= 8n; } return h; };
const varint = n => n < 0xfd ? le(n, 1) : 'fd' + le(n, 2);
const scriptFor = (version, hash) => ({
  '00': `76a914${hash}88ac`, '01': `a914${hash}87`, '02': `a914${hash}87`, '03': `a914${hash}87`,
  '04': `0014${hash}`, '05': `0020${hash}`, '06': `5120${hash}`,
})[version];
const txidOf = tx => Buffer.from(sha256(sha256(Buffer.from(tx, 'hex')))).reverse().toString('hex');
function buildTx(inputs, outputs, witness = false) {
  return '02000000' + (witness ? '0001' : '') + varint(inputs.length)
    + inputs.map(i => Buffer.from(i.txid, 'hex').reverse().toString('hex') + le(i.vout, 4) + '00' + 'ffffffff').join('')
    + varint(outputs.length) + outputs.map(o => le(o.value, 8) + varint(o.script.length / 2) + o.script).join('')
    + (witness ? inputs.map(() => '010100').join('') : '') + '00000000';
}
// A deposit funded by `sources` (one parent each, the spent output locked to the source's script),
// paying `value` to the sBTC deposit script.
function fundedDeposit(sources, value = 100_000) {
  const parents = sources.map((s, n) => buildTx(
    [{ txid: `${(n + 1).toString(16).padStart(2, '0')}00`.repeat(16), vout: 0 }],
    Array.from({ length: (s.vout ?? 0) + 1 }, (_, i) => ({ value: 200_000, script: i === (s.vout ?? 0) ? scriptFor(s.version, s.hashbytes) : scriptFor('04', 'd0'.repeat(20)) }))));
  const inputs = parents.map((parent, n) => ({ txid: txidOf(parent), vout: sources[n].vout ?? 0 }));
  const outputs = [{ value, script: scriptFor('05', 'ee'.repeat(32)) }];
  return { tx: buildTx(inputs, outputs, sources[0].witness), parents, txid: txidOf(buildTx(inputs, outputs)) };
}
const address = (hashbytes, version = '04') => Cl.tuple({ version: hexb(version), hashbytes: hexb(hashbytes) });

// Signer-manager keys (compressed, deterministic) and the key of a bitcoin address of the bridge.
const KEYS = { [MANAGER_A]: '01'.repeat(32) + '01', [MANAGER_B]: '02'.repeat(32) + '01', [MANAGER_CB]: '03'.repeat(32) + '01' };
const BTC_KEY = '07'.repeat(32) + '01';

const requirements = {
  [WITHDRAWAL]: 'sbtc-withdrawal',   // corpus stub, deps/sbtc-withdrawal.clar
  [DEPOSIT]: null,                   // embedded in the simnet of Clarinet 4.2.0
};
const helpers = [MANAGER_A, MANAGER_B, MANAGER_CB];
const ported = [BTC, STX, TREASURY, POOL, BRIDGE, DAO];
const original = Object.fromEntries(ported.map(n => [n, `esbee-bond-staker/original/${n}.clar`]));
const common = { project: 'esbee-bond-staker', ported, original, version: { clarity: 6, epoch: '4.0' }, helpers, requirements, assets: 'all' };

// Steps shared by the suites.
function tools(t) {
  const c = name => p(`${t.deployer}.${name}`);
  const register = (manager, authId) => {
    const id = `${t.deployer}.${manager}`;
    const hash = t.ro(POX, 'get-signer-grant-message-hash', [p(id), u(authId)], 'deployer').result;
    const signature = signMessageHashRsv({ messageHash: bufHex(hash), privateKey: KEYS[manager] });
    return t.pub(manager, 'register-self', [p(id), hexb(privateKeyToPublic(KEYS[manager])), u(authId), hexb(signature)], 'deployer');
  };
  const start = index => num(t.ro(POX, 'bond-period-to-burn-height', [u(index)], 'deployer').result);
  const setupBond = (index, allowance = 500_000_000, ratio = 100_000, pool = POOL) => {
    t.burnTo(start(index) - 2_100);
    return t.pub(POX, 'setup-bond', [u(index), u(1000), u(ratio), u(500), hexb('00'),
      Cl.list([Cl.tuple({ staker: c(pool), 'max-sats': u(allowance) })])], BOND_ADMIN);
  };
  const pay = (from, amount, to = c(POOL)) => t.pub(TOKEN, 'transfer', [u(amount), p(t.who(from)), to, none], from);
  const settleHeight = epoch => num(t.ro(POX, 'distribution-cycle-to-burn-height',
    [u(num(field(t.ro(POOL, 'get-epoch', [u(epoch)], 'deployer').result, 'first-reward-cycle')) * 2 + 1)], 'deployer').result);
  const pool = () => { t.ro(POOL, 'get-pool', [], 'deployer'); t.ro(POOL, 'get-config', [], 'deployer'); };
  const member = who => {
    for (const fn of ['get-member', 'get-settled-member', 'get-claimable-rewards', 'get-claimable-principal', 'get-early-unstake-preview'])
      t.ro(POOL, fn, [p(t.who(who))], 'deployer');
    for (const fn of ['get-balance']) { t.ro(BTC, fn, [p(t.who(who))], 'deployer'); t.ro(STX, fn, [p(t.who(who))], 'deployer'); }
    t.ro(BTC, 'get-locked-balance', [p(t.who(who))], 'deployer');
  };
  const timing = () => {
    for (const fn of ['get-bound-bond', 'get-stake-preview', 'get-live-epoch', 'get-reward-epoch', 'get-unrecognized-rewards',
      'get-recognizable-rewards', 'get-unclaimed-rewards', 'get-committing-sats', 'get-unattributed-principal', 'get-treasury-balance',
      'can-still-stake', 'stake-window-start', 'stake-window-end', 'find-next-bond', 'earliest-reachable-bond', 'earliest-bindable-bond'])
      t.ro(POOL, fn, [], 'deployer');
  };
  return { c, register, start, setupBond, pay, settleHeight, pool, member, timing };
}

// 1. The pool on Stacks: initialization, binding, deposits, the first bond, rewards, exits, the roll
// into the next bond, a move to another signer manager, the operator, the floor on the next bond,
// the sweep and the wind-down; the receipts and the treasury; the bridge hooks refused to anyone
// but the bridge.
function lifecycle(t) {
  const { c, register, start, setupBond, pay, settleHeight, pool, member, timing } = tools(t);
  const w = n => p(t.who('wallet_' + n));
  // Before anything: the read-only state, the receipts, the treasury, refusals.
  pool(); timing();
  for (const fn of ['get-prepare-length', 'get-sats-for-ustx']) t.ro(POOL, fn, fn === 'get-prepare-length' ? [] : [u(1_000_000)], 'deployer');
  t.ro(POOL, 'get-required-ustx', [u(100_000_000)], 'deployer');
  t.ro(POOL, 'ceil-div', [u(7), u(2)], 'deployer');
  t.ro(POOL, 'ceil-div', [u(7), u(0)], 'deployer');
  t.ro(POOL, 'stake-window-end-of', [u(4200)], 'deployer');
  t.ro(POOL, 'stake-window-end-of', [u(10)], 'deployer');
  t.ro(POOL, 'stake-window-start-of', [u(4200)], 'deployer');
  t.ro(POOL, 'stake-window-start-of', [u(100)], 'deployer');
  t.ro(POOL, 'scale-into-epoch', [u(1000), u(0)], 'deployer');
  t.ro(POOL, 'scale-released-from-epoch', [u(1000), u(0)], 'deployer');
  t.ro(POOL, 'is-epoch-ended', [u(0)], 'deployer');
  t.ro(POOL, 'is-epoch-settled', [u(0)], 'deployer');
  t.ro(POOL, 'bindable-bond', [u(2)], 'deployer');
  t.ro(POOL, 'get-epoch', [u(0)], 'deployer');
  for (const token of [BTC, STX]) {
    for (const fn of ['get-name', 'get-symbol', 'get-decimals', 'get-total-supply', 'get-token-uri']) t.ro(token, fn, [], 'wallet_1');
    t.pub(token, 'transfer', [u(1), w(1), w(2), none], 'wallet_1');                  // never transferable: u6001 / u7001
    t.pub(token, 'mint', [u(1), w(1)], 'wallet_1');                                  // only the pool: u6000 / u7000
    t.pub(token, 'burn', [u(1), w(1)], 'wallet_1');
  }
  t.ro(BTC, 'get-locked-supply', [], 'wallet_1');
  for (const fn of ['lock', 'unlock', 'burn-locked']) t.pub(BTC, fn, [u(1), w(1)], 'wallet_1');
  for (const fn of ['get-balance', 'get-controller', 'get-bridge']) t.ro(TREASURY, fn, [], 'wallet_1');
  t.pub(TREASURY, 'payout', [u(1), w(1)], 'wallet_1');                               // u3000
  t.pub(TREASURY, 'request-btc-withdrawal', [u(1000), address('11'.repeat(20), '00'), u(10)], 'wallet_1'); // u3000
  t.pub(POOL, 'reserve-bridged-deposit', [w(1), u(1)], 'wallet_1');                   // only the bridge: u2000
  t.pub(POOL, 'abandon-bridged-deposit', [u(1)], 'wallet_1');
  t.pub(POOL, 'credit-bridged-deposit', [w(1), u(1), u(1)], 'wallet_1');
  t.pub(POOL, 'debit-released-for-bridge', [w(1), u(1)], 'wallet_1');
  t.pub(POOL, 'settle-bridge-withdrawal', [w(1), u(1), b(true)], 'wallet_1');
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');                                     // not initialized: u2002
  t.pub(POOL, 'deposit', [u(1_000_000)], 'wallet_1');                                // no bond bound: u2018
  t.pub(POOL, 'deposit-stx', [u(1_000_000)], 'wallet_1');                            // u2018
  t.pub(POOL, 'withdraw', [], 'wallet_1');                                           // u2010
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_1');                                  // u2018
  t.pub(POOL, 'unstake-sbtc', [c(MANAGER_A)], 'wallet_1');                           // u2007
  t.pub(POOL, 'sync-rewards', [], 'wallet_1');                                       // u2007
  t.pub(POOL, 'request-exit', [], 'wallet_1');                                       // u2010
  t.pub(POOL, 'settle-member', [w(1)], 'wallet_1');                                  // u2010
  t.pub(POOL, 'claim-rewards', [w(1)], 'wallet_1');                                  // u2010
  t.pub(POOL, 'claim-principal', [w(1)], 'wallet_1');                                // u2010
  t.pub(POOL, 'cancel-exit', [], 'wallet_1');                                        // u2010
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_A), u(1)], 'wallet_1');               // u2011 (no manager yet)
  t.pub(POOL, 'set-next-bond', [u(2)], 'deployer');                                  // no operator yet: u2000
  // Initialization.
  register(MANAGER_A, 1);
  register(MANAGER_B, 2);
  t.pub(POOL, 'initialize', [c(MANAGER_A), p(t.deployer)], 'wallet_1');              // u2000
  t.pub(POOL, 'initialize', [w(1), p(t.deployer)], 'deployer');                       // not a signer: u2017
  t.pub(POOL, 'initialize', [c(MANAGER_A), p(t.deployer)], 'deployer');
  t.pub(POOL, 'initialize', [c(MANAGER_A), p(t.deployer)], 'deployer');              // u2001
  const hashA = bufHex(t.ro(POOL, 'get-signer-manager-hash', [c(MANAGER_A)], 'deployer').result);
  const hashB = bufHex(t.ro(POOL, 'get-signer-manager-hash', [c(MANAGER_B)], 'deployer').result);
  t.ro(POOL, 'get-signer-manager-hash', [w(1)], 'deployer');                          // a wallet has no code
  t.ro(POOL, 'get-trusted-signer', [hexb(hashA)], 'deployer');
  t.ro(POOL, 'can-use-signer-manager', [c(MANAGER_A)], 'deployer');                   // trusted at epoch 0: not yet
  t.ro(POOL, 'can-use-signer-manager', [w(1)], 'deployer');
  // The operator.
  t.ro(POOL, 'is-operator', [p(t.deployer)], 'deployer');
  t.pub(POOL, 'update-operator', [w(8), b(true)], 'wallet_2');                        // u2000
  t.pub(POOL, 'update-operator', [p(t.deployer), b(false)], 'deployer');              // not yourself: u2000
  t.pub(POOL, 'update-operator', [w(8), b(true)], 'deployer');
  t.pub(POOL, 'update-operator', [p(t.deployer), b(false)], 'wallet_8');              // handover...
  t.pub(POOL, 'update-operator', [p(t.deployer), b(true)], 'wallet_8');               // ...and back
  t.ro(POOL, 'is-operator', [w(8)], 'deployer');
  // Trusted signer managers.
  t.pub(POOL, 'trust-signer-manager', [hexb(hashB)], 'wallet_1');                    // u2000
  t.pub(POOL, 'trust-signer-manager', [hexb(hashB)], 'deployer');
  t.pub(POOL, 'trust-signer-manager', [hexb(hashB)], 'wallet_8');                    // u2027
  t.pub(POOL, 'distrust-signer-manager', [hexb(hashB)], 'wallet_1');                 // u2000
  t.pub(POOL, 'distrust-signer-manager', [hexb(hashB)], 'deployer');
  t.pub(POOL, 'distrust-signer-manager', [hexb(hashB)], 'deployer');                 // u2026
  t.pub(POOL, 'update-bond-registration', [c(MANAGER_B), c(MANAGER_A)], 'deployer'); // not staked: u2007
  // The floor on the next bond.
  t.pub(POOL, 'set-next-bond', [u(1000)], 'deployer');                               // beyond MAX_SKIP: u2020
  t.pub(POOL, 'set-next-bond', [u(2)], 'wallet_1');                                  // u2000
  t.pub(POOL, 'set-next-bond', [u(3)], 'deployer');
  t.pub(POOL, 'bind-next-bond', [], 'wallet_3');                                     // nothing set up: u2003
  // pox-5 sets bond 2 up (and bond 3, which the floor selects); the floor is lowered again.
  setupBond(2);
  t.ro(POOL, 'bindable-bond', [u(2)], 'deployer');
  timing();
  t.pub(POOL, 'bind-next-bond', [], 'wallet_3');                                     // the floor points at 3, not set up: u2003
  t.pub(POOL, 'set-next-bond', [u(0)], 'wallet_8');
  t.pub(POOL, 'bind-next-bond', [], 'wallet_3');
  t.pub(POOL, 'bind-next-bond', [], 'wallet_3');                                     // u2019
  t.pub(POOL, 'set-next-bond', [u(2)], 'deployer');
  timing();
  // Deposits.
  t.pub(POOL, 'deposit', [u(0)], 'wallet_1');                                        // u2016
  t.pub(POOL, 'deposit', [u(600_000_000)], 'wallet_1');                              // allowance 500M: u2005
  t.pub(POOL, 'deposit', [u(100_000_000)], 'wallet_1');
  t.pub(POOL, 'deposit', [u(50_000_000)], 'wallet_2');
  t.pub(POOL, 'deposit', [u(20_000_000)], 'wallet_3');
  t.pub(POOL, 'deposit', [u(5_000_000)], 'wallet_3');
  t.pub(POOL, 'deposit-stx', [u(0)], 'wallet_2');                                    // u2016
  t.pub(POOL, 'deposit-stx', [u(1_000_000)], 'wallet_2');
  t.pub(POOL, 'deposit-stx', [u(2_000_000)], 'wallet_4');                            // STX only
  member('wallet_3');
  t.pub(POOL, 'withdraw', [], 'wallet_5');                                           // u2010
  t.pub(POOL, 'withdraw', [], 'wallet_3');
  t.pub(POOL, 'withdraw', [], 'wallet_3');                                           // nothing queued: u2010
  t.pub(POOL, 'withdraw', [], 'wallet_4');
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_5');                                  // before the window: u2008
  t.pub(POOL, 'stake', [c(MANAGER_B)], 'wallet_5');                                  // not the pool's manager: u2011
  t.pub(POOL, 'request-exit', [], 'wallet_1');                                       // nothing staked: u2007
  timing();
  // The first bond.
  t.burnTo(start(2) - 288);
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_5');
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_5');                                  // nothing bound: u2018
  t.pub(POOL, 'deposit', [u(1_000_000)], 'wallet_1');                                // u2018
  pool(); timing(); member('wallet_1'); member('wallet_2');
  t.ro(POOL, 'get-epoch', [u(0)], 'deployer');
  t.ro(POOL, 'is-epoch-ended', [u(0)], 'deployer');
  t.ro(POOL, 'scale-into-epoch', [u(1000), u(0)], 'deployer');
  t.ro(POOL, 'scale-released-from-epoch', [u(1000), u(0)], 'deployer');
  t.ro(POOL, 'can-use-signer-manager', [c(MANAGER_A)], 'deployer');                 // usable from epoch 1
  t.ro(POOL, 'settle', [unwrap(t.ro(POOL, 'get-member', [w(2)], 'deployer').result)], 'deployer');
  // Rewards of epoch 0.
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');                                       // nothing yet: u2014
  pay('wallet_6', 4_000_000);
  timing();
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');                                       // u2014
  member('wallet_1');
  t.pub(POOL, 'claim-rewards', [w(1)], 'wallet_7');
  t.pub(POOL, 'claim-rewards', [w(1)], 'wallet_7');                                  // u2014
  t.pub(POOL, 'claim-principal', [w(1)], 'wallet_7');                                // nothing released: u2014
  t.pub(POOL, 'settle-member', [w(2)], 'wallet_7');
  pay('wallet_6', 7);                                                                // dust below one share
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  // Exits.
  t.pub(POOL, 'request-exit', [], 'wallet_5');                                       // u2010
  t.pub(POOL, 'request-exit', [], 'wallet_2');
  t.pub(POOL, 'request-exit', [], 'wallet_2');                                       // u2023
  t.pub(POOL, 'cancel-exit', [], 'wallet_2');
  t.pub(POOL, 'cancel-exit', [], 'wallet_2');                                        // u2022
  t.pub(POOL, 'cancel-exit', [], 'wallet_1');                                        // u2022
  t.pub(POOL, 'request-exit', [], 'wallet_2');
  t.pub(POOL, 'deposit', [u(1_000_000)], 'wallet_2');                                // u2018
  member('wallet_2'); pool();
  // A manager trusted now is usable from epoch 2 only.
  t.pub(POOL, 'trust-signer-manager', [hexb(hashB)], 'deployer');
  t.pub(POOL, 'update-bond-registration', [c(MANAGER_B), c(MANAGER_A)], 'wallet_1'); // u2000
  t.pub(POOL, 'update-bond-registration', [c(MANAGER_B), c(MANAGER_B)], 'deployer'); // old manager: u2011
  t.pub(POOL, 'update-bond-registration', [c(MANAGER_B), c(MANAGER_A)], 'deployer'); // not usable yet: u2026
  t.pub(POOL, 'bind-next-bond', [], 'wallet_3');                                     // bond 8 not set up: u2003
  // The roll into bond 8.
  setupBond(8, 400_000_000);
  t.pub(POOL, 'set-next-bond', [u(9)], 'deployer');
  t.ro(POOL, 'find-next-bond', [], 'deployer');
  t.pub(POOL, 'set-next-bond', [u(0)], 'deployer');
  t.pub(POOL, 'bind-next-bond', [], 'wallet_3');
  timing();
  t.pub(POOL, 'deposit', [u(80_000_000)], 'wallet_3');
  t.pub(POOL, 'deposit', [u(10_000_000)], 'wallet_1');
  t.pub(POOL, 'deposit', [u(10_000_000)], 'wallet_2');                               // exiting: u2023
  t.pub(POOL, 'deposit-stx', [u(500_000)], 'wallet_1');
  t.pub(POOL, 'deposit', [u(400_000_000)], 'wallet_4');                              // u2005
  member('wallet_1');
  t.burnTo(start(8) - 288);
  pay('wallet_6', 600_000);
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_5');
  pool(); timing(); member('wallet_1'); member('wallet_2'); member('wallet_3');
  t.ro(POOL, 'get-epoch', [u(1)], 'deployer');
  t.ro(POOL, 'is-epoch-ended', [u(0)], 'deployer');
  t.ro(POOL, 'is-epoch-settled', [u(0)], 'deployer');
  // Epoch 0 still pays for its last cycle.
  pay('wallet_6', 1_200_000);
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  member('wallet_2');
  t.pub(POOL, 'claim-principal', [w(2)], 'wallet_2');
  t.pub(POOL, 'claim-rewards', [w(2)], 'wallet_2');
  t.pub(POOL, 'request-exit', [], 'wallet_2');                                       // nothing committed: u2010
  // The move to the other manager.
  t.pub(POOL, 'update-bond-registration', [c(MANAGER_B), c(MANAGER_A)], 'deployer');
  t.pub(POOL, 'update-bond-registration', [c(MANAGER_B), c(MANAGER_A)], 'deployer'); // u2011
  t.ro(POOL, 'get-config', [], 'deployer');
  // Epoch 0 settles; rewards go to epoch 1.
  t.burnTo(settleHeight(1));
  t.ro(POOL, 'is-epoch-settled', [u(0)], 'deployer');
  timing();
  pay('wallet_6', 2_000_000);
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  for (const n of [1, 2, 3]) { member('wallet_' + n); t.pub(POOL, 'claim-rewards', [w(n)], 'wallet_7'); }
  // Unattributed principal in the treasury: swept by the operator only.
  t.pub(POOL, 'sweep-unattributed-principal', [w(8)], 'deployer');                  // u2014
  pay('wallet_6', 5_000, c(TREASURY));
  t.ro(POOL, 'get-unattributed-principal', [], 'deployer');
  t.pub(POOL, 'sweep-unattributed-principal', [w(8)], 'wallet_1');                  // u2000
  t.pub(POOL, 'sweep-unattributed-principal', [w(8)], 'deployer');
  // A missed bond: bound, but the window closes unstaked; it may then be replaced.
  setupBond(14, 300_000_000);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_3');
  t.pub(POOL, 'deposit', [u(1_000_000)], 'wallet_6');
  t.burnTo(start(14) - 40);
  timing();
  t.pub(POOL, 'stake', [c(MANAGER_B)], 'wallet_5');                                  // window closed: u2009
  t.pub(POOL, 'deposit', [u(1_000_000)], 'wallet_6');                                // u2009
  t.pub(POOL, 'withdraw', [], 'wallet_6');
  // The wind-down.
  t.pub(POOL, 'unstake-sbtc', [c(MANAGER_A)], 'wallet_5');                           // the manager is now B: u2011
  t.burnTo(num(field(t.ro(POOL, 'get-live-epoch', [], 'deployer').result, 'unlock-burn-height')) - 10);
  t.pub(POOL, 'unstake-sbtc', [c(MANAGER_B)], 'wallet_5');                           // u2008
  t.burnTo(num(field(t.ro(POOL, 'get-live-epoch', [], 'deployer').result, 'unlock-burn-height')));
  t.pub(POOL, 'unstake-sbtc', [c(MANAGER_B)], 'wallet_5');
  t.pub(POOL, 'unstake-sbtc', [c(MANAGER_B)], 'wallet_5');                           // u2012
  t.pub(POOL, 'bind-next-bond', [], 'wallet_5');                                     // u2012
  t.pub(POOL, 'request-exit', [], 'wallet_1');                                       // u2012
  t.pub(POOL, 'update-bond-registration', [c(MANAGER_A), c(MANAGER_B)], 'deployer'); // u2012
  pool(); timing();
  for (const n of [1, 3]) { member('wallet_' + n); t.pub(POOL, 'claim-principal', [w(n)], 'wallet_7'); }
  pay('wallet_6', 300_000);
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  for (const n of [1, 3]) t.pub(POOL, 'claim-rewards', [w(n)], 'wallet_7');
  t.pub(POOL, 'settle-member', [w(3)], 'wallet_7');
  t.ro(POOL, 'settle', [unwrap(t.ro(POOL, 'get-member', [w(2)], 'deployer').result)], 'deployer');
  pool(); timing();
  for (const token of [BTC, STX]) t.ro(token, 'get-total-supply', [], 'wallet_1');
  t.ro(TREASURY, 'get-balance', [], 'wallet_1');
}

// 2. Leaving mid-bond: `unstake-sbtc-early`, its refusals and previews, the rewards it forfeits and
// the shares it removes, the scaled roll it leaves undisturbed; then the manager that calls the
// pool back mid-roll.
function early(t) {
  const { c, register, start, setupBond, pay, pool, member, timing } = tools(t);
  const w = n => p(t.who('wallet_' + n));
  register(MANAGER_CB, 3);
  register(MANAGER_A, 1);
  t.pub(POOL, 'initialize', [c(MANAGER_CB), p(t.deployer)], 'deployer');
  setupBond(2, 100_000_000);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');
  t.pub(POOL, 'deposit', [u(40_000_000)], 'wallet_1');
  t.pub(POOL, 'deposit', [u(30_000_000)], 'wallet_2');
  t.pub(POOL, 'deposit', [u(20_000_000)], 'wallet_3');
  pay('wallet_6', 500_000);                                                          // before any epoch: nothing to sync
  t.burnTo(start(2) - 288);
  // The callback manager syncs mid-roll: refused while the principal is in transit.
  t.pub(POOL, 'stake', [c(MANAGER_CB)], 'wallet_5');
  pool(); timing();
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_A), u(1)], 'wallet_1');               // not the manager: u2011
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(1)], 'wallet_5');              // not a member: u2010
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(0)], 'wallet_1');              // u2016
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(40_000_001)], 'wallet_1');     // u2016
  t.burnTo(start(2) + 10);
  member('wallet_1');
  pay('wallet_6', 900_000);
  member('wallet_1');
  // Partial early unstake: the unrecognised rewards of these shares are forfeited.
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(10_000_000)], 'wallet_1');
  member('wallet_1'); pool(); timing();
  t.ro(POOL, 'get-epoch', [u(0)], 'deployer');
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  t.pub(POOL, 'claim-principal', [w(1)], 'wallet_1');
  member('wallet_1');
  // A full early unstake: the member is exiting; the STX leg waits for the roll.
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(20_000_000)], 'wallet_3');
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(1)], 'wallet_3');              // exiting: u2023
  t.pub(POOL, 'cancel-exit', [], 'wallet_3');                                        // nothing to return to: u2010
  t.pub(POOL, 'request-exit', [], 'wallet_2');
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(1)], 'wallet_2');              // already exiting: u2023
  t.pub(POOL, 'cancel-exit', [], 'wallet_2');
  member('wallet_3'); pool();
  // The last shares out: refused while a sync would still credit the epoch.
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(30_000_000)], 'wallet_1');
  pay('wallet_6', 300_000);
  member('wallet_2');
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(30_000_000)], 'wallet_2');     // u2031
  t.pub(POOL, 'sync-rewards', [], 'wallet_6');
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(30_000_000)], 'wallet_2');
  pool(); timing();
  for (const n of [1, 2, 3]) { member('wallet_' + n); t.pub(POOL, 'claim-rewards', [w(n)], 'wallet_7'); t.pub(POOL, 'claim-principal', [w(n)], 'wallet_7'); }
  // The roll after everyone left: the STX legs are released.
  setupBond(8, 100_000_000);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');
  t.pub(POOL, 'deposit', [u(25_000_000)], 'wallet_3');                               // exit spent at the roll only: u2023
  t.pub(POOL, 'deposit', [u(25_000_000)], 'wallet_4');
  t.burnTo(start(8) - 288);
  t.pub(POOL, 'stake', [c(MANAGER_CB)], 'wallet_5');
  pool(); timing();
  for (const n of [1, 2, 3, 4]) { member('wallet_' + n); t.pub(POOL, 'claim-principal', [w(n)], 'wallet_7'); }
  t.pub(POOL, 'deposit', [u(25_000_000)], 'wallet_3');                               // nothing bound: u2018
  // A roll that does not fit: the next bond allows 20M where 25M are carried, and prices sats
  // higher (150,000 uSTX per 100 sats), so the STX leg covers less still; every member is scaled.
  setupBond(14, 20_000_000, 150_000);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');
  t.pub(POOL, 'deposit', [u(1_000_000)], 'wallet_3');                                // u2005
  t.ro(POOL, 'get-stake-preview', [], 'deployer');
  t.pub(POOL, 'deposit-stx', [u(100_000_000)], 'wallet_4');
  t.ro(POOL, 'get-sats-for-ustx', [u(1_350_000_000)], 'deployer');
  timing();
  t.burnTo(start(14) - 288);
  t.pub(POOL, 'stake', [c(MANAGER_CB)], 'wallet_5');
  pool(); timing();
  for (const n of [3, 4]) member('wallet_' + n);
  t.ro(POOL, 'scale-into-epoch', [u(1_000_000), u(2)], 'deployer');
  t.ro(POOL, 'scale-released-from-epoch', [u(1_000_000), u(2)], 'deployer');
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_CB), u(1_000_000)], 'wallet_4');
  member('wallet_4');
  t.pub(POOL, 'settle-member', [w(4)], 'wallet_7');
  // A bond that prices sats so high that the STX leg carries none: nothing can be committed.
  setupBond(20, 20_000_000, 3_000_000_000_000);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');
  t.burnTo(start(20) - 288);
  t.ro(POOL, 'get-stake-preview', [], 'deployer');
  t.pub(POOL, 'stake', [c(MANAGER_CB)], 'wallet_5');                                 // u2021
}

// 3. The bridge: announcing an address (commit and reveal, or a signed claim), cancelling,
// completing a deposit swept by the sBTC signers, and leaving to bitcoin through a withdrawal that
// the signers accept or reject; the receipts follow the principal.
function bridge(t) {
  const { c, register, start, setupBond, pay, pool, member, timing } = tools(t);
  const w = n => p(t.who('wallet_' + n));
  const signer = () => t.ro(REGISTRY, 'get-current-signer-principal', [], 'deployer').result.value;
  const salt = '5a'.repeat(32);
  const sweep = (txid, sats, recipient = c(TREASURY), vout = 0) => {
    const height = t.burnHeight() - 1;
    const header = t.ro(DEPOSIT, 'get-burn-header', [u(height)], 'deployer').result.value;
    return t.pub(DEPOSIT, 'complete-deposit-wrapper', [hexb(txid), u(vout), u(sats), recipient, header, u(height), hexb('bb'.repeat(32))], signer());
  };
  const complete = (d, who = 'wallet_5', vout = 0, parents = d.parents) =>
    t.pub(BRIDGE, 'complete-btc-deposit', [hexb(d.txid), u(vout), hexb(d.tx), Cl.list(parents.map(hexb))], who);
  // Read-only helpers of the bridge.
  t.ro(BRIDGE, 'get-deposit-address', [], 'wallet_1');
  for (const [hash, version] of [['11'.repeat(20), '00'], ['11'.repeat(20), '01'], ['11'.repeat(20), '02'], ['11'.repeat(20), '03'],
    ['11'.repeat(20), '04'], ['22'.repeat(32), '05'], ['22'.repeat(32), '06'], ['22'.repeat(32), '04'], ['11'.repeat(20), '07']]) {
    t.ro(BRIDGE, 'get-address-script', [address(hash, version)], 'wallet_1');
    t.ro(BRIDGE, 'is-provable-address', [address(hash, version)], 'wallet_1');
    t.ro(BRIDGE, 'get-address-digest', [address(hash, version), hexb(salt)], 'wallet_1');
  }
  t.ro(BRIDGE, 'get-address-claim-message', [w(1)], 'wallet_1');
  t.ro(BRIDGE, 'get-address-claim-digest', [w(1)], 'wallet_1');
  t.ro(BRIDGE, 'get-required-ustx', [u(1_000_000)], 'wallet_1');
  t.ro(BRIDGE, 'get-txid', [hexb('00')], 'wallet_1');
  t.ro(BRIDGE, 'get-swept-deposit', [hexb('aa'.repeat(32)), u(0)], 'wallet_1');
  t.ro(BRIDGE, 'get-withdrawal', [u(0)], 'wallet_1');
  t.ro(BRIDGE, 'get-credited-deposit', [hexb('aa'.repeat(32)), u(0)], 'wallet_1');
  // The pool, bound to bond 2.
  register(MANAGER_A, 1);
  t.pub(POOL, 'initialize', [c(MANAGER_A), p(t.deployer)], 'deployer');
  t.pub(BRIDGE, 'commit-btc-address', [hexb('ab'.repeat(32)), u(1_000_000)], 'wallet_1'); // no bond bound: u2018
  setupBond(2);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');
  // Commit and reveal (wallet_1, a p2wsh address).
  const addr1 = address('31'.repeat(32), '05');
  const digest1 = bufHex(t.ro(BRIDGE, 'get-address-digest', [addr1, hexb(salt)], 'wallet_1').result);
  t.pub(BRIDGE, 'commit-btc-address', [hexb(digest1), u(0)], 'wallet_1');              // u2016 from the pool
  t.pub(BRIDGE, 'commit-btc-address', [hexb(digest1), u(600_000_000)], 'wallet_1');    // u2005
  t.pub(BRIDGE, 'commit-btc-address', [hexb(digest1), u(20_000_000)], 'wallet_1');
  t.pub(BRIDGE, 'commit-btc-address', [hexb(digest1), u(20_000_000)], 'wallet_1');     // u4013
  t.ro(BRIDGE, 'get-commitment', [w(1), hexb(digest1)], 'wallet_1');
  timing();
  t.pub(BRIDGE, 'reveal-btc-address', [addr1, hexb(salt)], 'wallet_1');              // too soon: u4014
  t.pub(BRIDGE, 'reveal-btc-address', [addr1, hexb('5b'.repeat(32))], 'wallet_1');    // other salt: u4012
  t.pub(BRIDGE, 'reveal-btc-address', [address('31'.repeat(20), '07'), hexb(salt)], 'wallet_1'); // u4015
  t.burn(2);
  t.pub(BRIDGE, 'reveal-btc-address', [addr1, hexb(salt)], 'wallet_1');
  t.ro(BRIDGE, 'get-announcement', [addr1], 'wallet_1');
  t.ro(BRIDGE, 'get-announcement-by-script', [hexb(scriptFor('05', '31'.repeat(32)))], 'wallet_1');
  // A second commit to the same address: the reveal finds it taken.
  t.pub(BRIDGE, 'commit-btc-address', [hexb(bufHex(t.ro(BRIDGE, 'get-address-digest', [addr1, hexb(salt)], 'wallet_2').result)), u(1_000_000)], 'wallet_2');
  t.burn(2);
  t.pub(BRIDGE, 'reveal-btc-address', [addr1, hexb(salt)], 'wallet_2');              // u4003
  t.pub(BRIDGE, 'cancel-btc-commitment', [w(2), hexb(digest1)], 'wallet_3');         // too early for others: u4008
  t.pub(BRIDGE, 'cancel-btc-commitment', [w(2), hexb('00'.repeat(32))], 'wallet_2'); // u4012
  t.pub(BRIDGE, 'cancel-btc-commitment', [w(2), hexb(digest1)], 'wallet_2');
  // A signed claim (wallet_2, the p2wpkh of BTC_KEY), its refusals first.
  const pub = privateKeyToPublic(BTC_KEY), keyhash = hash160(pub);
  const claimDigest = bufHex(t.ro(BRIDGE, 'get-address-claim-digest', [w(2)], 'wallet_2').result);
  const sig = signMessageHashRsv({ messageHash: claimDigest, privateKey: BTC_KEY });
  const addr2 = address(keyhash, '04');
  t.pub(BRIDGE, 'claim-btc-address', [address('44'.repeat(32), '05'), hexb(pub), hexb(sig), u(5_000_000)], 'wallet_2'); // u4022
  t.pub(BRIDGE, 'claim-btc-address', [address('44'.repeat(20), '04'), hexb(pub), hexb(sig), u(5_000_000)], 'wallet_2'); // u4023
  t.pub(BRIDGE, 'claim-btc-address', [addr2, hexb(pub), hexb(sig), u(5_000_000)], 'wallet_3');                          // signed for wallet_2: u4024
  t.pub(BRIDGE, 'claim-btc-address', [addr2, hexb(pub), hexb(sig), u(0)], 'wallet_2');                                  // u2016
  t.pub(BRIDGE, 'claim-btc-address', [address(keyhash, '07'), hexb(pub), hexb(sig), u(5_000_000)], 'wallet_2');         // u4015
  t.pub(BRIDGE, 'claim-btc-address', [addr2, hexb(pub), hexb(sig), u(5_000_000)], 'wallet_2');
  t.pub(BRIDGE, 'claim-btc-address', [addr2, hexb(pub), hexb(sig), u(5_000_000)], 'wallet_2');                          // u4003
  t.pub(BRIDGE, 'claim-btc-address', [address(hash160(Buffer.from('0014' + keyhash, 'hex').toString('hex')), '02'), hexb(pub), hexb(sig), u(1_000_000)], 'wallet_2'); // p2sh-p2wpkh
  t.pub(BRIDGE, 'claim-btc-address', [address(keyhash, '00'), hexb(pub), hexb(sig), u(1_000_000)], 'wallet_2');        // p2pkh
  pool(); member('wallet_2');
  // The deposits: refusals, then the credit.
  const d1 = fundedDeposit([{ version: '05', hashbytes: '31'.repeat(32) }], 15_000_000);
  complete(d1);                                                                      // not swept: u4004
  t.burn(1);
  sweep(d1.txid, 15_000_000);
  t.ro(BRIDGE, 'get-swept-deposit', [hexb(d1.txid), u(0)], 'wallet_1');
  t.ro(BRIDGE, 'get-txid', [hexb(d1.tx)], 'wallet_1');
  t.ro(BRIDGE, 'get-funding-script', [hexb(d1.tx), Cl.list(d1.parents.map(hexb))], 'wallet_1');
  const nine = buildTx(Array.from({ length: 9 }, (_, i) => ({ txid: 'ab'.repeat(32), vout: i })), [{ value: 1, script: scriptFor('04', 'ab'.repeat(20)) }]);
  t.ro(BRIDGE, 'get-funding-script', [hexb(nine), Cl.list(d1.parents.map(hexb))], 'wallet_1');   // more than 8 inputs: u4017
  t.ro(BRIDGE, 'get-funding-script', [hexb(buildTx([], [{ value: 1, script: '00' }])), Cl.list([])], 'wallet_1'); // no input: u4017
  const wide = fundedDeposit([{ version: '06', hashbytes: '55'.repeat(32) }], 1_000);
  t.ro(BRIDGE, 'get-funding-script', [hexb(wide.tx), Cl.list(wide.parents.map(hexb))], 'wallet_1'); // a p2tr parent output
  t.ro(BRIDGE, 'get-funding-script', [hexb(d1.tx), Cl.list([hexb('00')])], 'wallet_1');                 // unreadable parent: u4017
  t.ro(BRIDGE, 'get-txid', [hexb(fundedDeposit([{ version: '04', hashbytes: keyhash, witness: true }]).tx)], 'wallet_1');
  complete({ ...d1, tx: d1.parents[0] });                                            // u4016
  complete(d1, 'wallet_5', 0, []);                                                   // u4018
  complete(d1, 'wallet_5', 0, [d1.tx]);                                              // u4019
  complete(d1);                                                                      // credited for what arrived: 15M of 20M
  complete(d1);                                                                      // the announcement is spent: u4002
  t.ro(BRIDGE, 'get-credited-deposit', [hexb(d1.txid), u(0)], 'wallet_1');
  member('wallet_1'); pool();
  // A deposit from a foreign input, and one swept to another recipient.
  const d2 = fundedDeposit([{ version: '04', hashbytes: keyhash }, { version: '04', hashbytes: '66'.repeat(20) }], 4_000_000);
  sweep(d2.txid, 4_000_000);
  complete(d2);                                                                      // u4020
  const d3 = fundedDeposit([{ version: '04', hashbytes: keyhash, witness: true }], 4_000_000);
  sweep(d3.txid, 4_000_000, p(t.who('faucet')));
  complete(d3);                                                                      // u4005
  const d4 = fundedDeposit([{ version: '00', hashbytes: keyhash, vout: 2 }], 2_000_000);
  sweep(d4.txid, 2_000_000);
  complete(d4);                                                                      // swept in the block of the claim: u4021
  t.burn(2);
  const d6 = fundedDeposit([{ version: '00', hashbytes: keyhash, vout: 2 }], 1_900_000);
  sweep(d6.txid, 1_900_000);
  complete(d6);
  const d5 = fundedDeposit([{ version: '04', hashbytes: '77'.repeat(20) }], 2_000_000);
  sweep(d5.txid, 2_000_000);
  complete(d5);                                                                      // nobody announced it: u4002
  member('wallet_2'); pool();
  // Cancelling an announcement.
  t.pub(BRIDGE, 'cancel-btc-deposit', [address('88'.repeat(20), '04')], 'wallet_2'); // u4002
  t.pub(BRIDGE, 'cancel-btc-deposit', [address('88'.repeat(20), '07')], 'wallet_2'); // u4015
  t.pub(BRIDGE, 'cancel-btc-deposit', [addr2], 'wallet_3');                          // u4008
  t.pub(BRIDGE, 'cancel-btc-deposit', [addr2], 'wallet_2');
  // A commitment left unrevealed, cleared by a stranger after COMMIT_TTL.
  const addr3 = address('33'.repeat(20), '01');
  const digest3 = bufHex(t.ro(BRIDGE, 'get-address-digest', [addr3, hexb(salt)], 'wallet_3').result);
  t.pub(BRIDGE, 'commit-btc-address', [hexb(digest3), u(3_000_000)], 'wallet_3');
  t.burn(36);
  t.pub(BRIDGE, 'cancel-btc-commitment', [w(3), hexb(digest3)], 'wallet_4');
  // A revealed announcement cleared by a stranger after ANNOUNCE_TTL.
  t.pub(BRIDGE, 'commit-btc-address', [hexb(digest3), u(3_000_000)], 'wallet_3');
  t.burn(2);
  t.pub(BRIDGE, 'reveal-btc-address', [addr3, hexb(salt)], 'wallet_3');
  t.burn(1000);
  t.pub(BRIDGE, 'cancel-btc-deposit', [addr3], 'wallet_4');
  // Staking, then leaving to bitcoin.
  t.pub(POOL, 'deposit', [u(10_000_000)], 'wallet_4');
  t.burnTo(start(2) - 288);
  t.pub(BRIDGE, 'commit-btc-address', [hexb(digest3), u(3_000_000)], 'wallet_3');    // the window is still open
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_5');
  t.pub(BRIDGE, 'cancel-btc-commitment', [w(3), hexb(digest3)], 'wallet_3');
  pool();
  t.pub(BRIDGE, 'claim-principal-to-btc', [address('99'.repeat(20), '00'), u(1_000)], 'wallet_1'); // nothing released: u2016
  t.pub(POOL, 'unstake-sbtc-early', [c(MANAGER_A), u(5_000_000)], 'wallet_1');
  t.pub(BRIDGE, 'claim-principal-to-btc', [address('99'.repeat(20), '00'), u(5_000_000)], 'wallet_1'); // fee >= released: u2016
  t.pub(BRIDGE, 'claim-principal-to-btc', [address('99'.repeat(20), '00'), u(10_000)], 'faucet');    // u2010
  t.pub(BRIDGE, 'claim-principal-to-btc', [address('99'.repeat(20), '00'), u(10_000)], 'wallet_1');
  member('wallet_1'); pool();
  t.ro(BRIDGE, 'get-withdrawal', [u(1)], 'wallet_1');
  t.ro(REGISTRY, 'get-withdrawal-request', [u(1)], 'wallet_1');
  t.pub(BRIDGE, 'reclaim-btc-withdrawal', [u(1)], 'wallet_5');                       // pending: u4010
  t.pub(BRIDGE, 'reclaim-btc-withdrawal', [u(9)], 'wallet_5');                       // u4009
  t.pub(WITHDRAWAL, 'stub-reject', [u(1)], signer());
  t.pub(BRIDGE, 'reclaim-btc-withdrawal', [u(1)], 'wallet_5');                       // rejected: back to released
  t.pub(BRIDGE, 'reclaim-btc-withdrawal', [u(1)], 'wallet_5');                       // u4009
  member('wallet_1'); pool();
  t.pub(BRIDGE, 'claim-principal-to-btc', [address('99'.repeat(20), '00'), u(10_000)], 'wallet_1');
  t.pub(WITHDRAWAL, 'stub-accept', [u(2), u(4_000)], signer());
  t.pub(BRIDGE, 'reclaim-btc-withdrawal', [u(2)], 'wallet_5');                       // accepted: the receipt is burnt
  member('wallet_1'); pool();
  t.ro(POOL, 'get-unattributed-principal', [], 'deployer');
  t.pub(POOL, 'sweep-unattributed-principal', [w(8)], 'deployer');
  pool();
}

// 4. The DAO as operator: who votes and with how much, each kind of proposal, the conditions of
// execution, and the operator's powers exercised through it.
function dao(t) {
  const { c, register, start, setupBond, pay, pool, member, timing } = tools(t);
  const w = n => p(t.who('wallet_' + n));
  const proposal = id => { t.ro(DAO, 'get-proposal', [u(id)], 'deployer'); t.ro(DAO, 'get-status', [u(id)], 'deployer'); };
  register(MANAGER_A, 1);
  register(MANAGER_B, 2);
  t.pub(POOL, 'initialize', [c(MANAGER_A), p(t.deployer)], 'deployer');
  const hashB = bufHex(t.ro(POOL, 'get-signer-manager-hash', [c(MANAGER_B)], 'deployer').result);
  for (const fn of ['get-quorum', 'get-proposal-count', 'current-epoch']) t.ro(DAO, fn, [], 'deployer');
  t.ro(DAO, 'get-weight', [w(1)], 'deployer');
  t.ro(DAO, 'get-status', [u(0)], 'deployer');
  t.ro(DAO, 'get-vote', [u(0), w(1)], 'deployer');
  t.pub(DAO, 'propose-next-bond', [u(9)], 'wallet_1');                              // no weight: u5001
  t.pub(DAO, 'vote', [u(0), b(true)], 'wallet_1');                                  // u5003
  t.pub(DAO, 'execute-next-bond', [u(0)], 'wallet_1');                              // u5003
  setupBond(2);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');
  t.pub(POOL, 'deposit', [u(90_000_000)], 'wallet_1');
  t.pub(POOL, 'deposit', [u(40_000_000)], 'wallet_2');
  t.pub(POOL, 'deposit', [u(10_000_000)], 'wallet_3');
  t.ro(DAO, 'get-weight', [w(1)], 'deployer');                                       // queued: no weight
  t.burnTo(start(2) - 288);
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_5');
  for (const n of [1, 2, 3, 4]) t.ro(DAO, 'get-weight', [w(n)], 'deployer');
  t.ro(DAO, 'get-quorum', [], 'deployer');
  // The DAO becomes the operator; the deployer retires.
  t.pub(POOL, 'update-operator', [c(DAO), b(true)], 'deployer');
  // Proposals of each kind.
  t.pub(DAO, 'propose-trust-signer', [hexb(hashB)], 'wallet_4');                    // u5001
  t.pub(DAO, 'propose-distrust-signer', [hexb(hashB)], 'wallet_4');                 // u5001
  t.pub(DAO, 'propose-signer-change', [c(MANAGER_B), c(MANAGER_A)], 'wallet_4');    // u5001
  t.pub(DAO, 'propose-operator-change', [w(4), b(true)], 'wallet_4');               // u5001
  t.pub(DAO, 'propose-sweep', [w(4)], 'wallet_4');                                  // u5001
  t.pub(DAO, 'propose-trust-signer', [hexb(hashB)], 'wallet_1');                    // 0
  t.pub(DAO, 'propose-operator-change', [p(t.deployer), b(false)], 'wallet_2');     // 1
  t.pub(DAO, 'propose-next-bond', [u(9)], 'wallet_3');                              // 2
  t.pub(DAO, 'propose-sweep', [w(8)], 'wallet_1');                                  // 3
  t.pub(DAO, 'propose-distrust-signer', [hexb(hashB)], 'wallet_1');                 // 4
  t.pub(DAO, 'propose-signer-change', [c(MANAGER_B), c(MANAGER_A)], 'wallet_1');    // 5
  t.ro(DAO, 'get-proposal-count', [], 'deployer');
  proposal(0);
  // Votes.
  t.pub(DAO, 'vote', [u(0), b(true)], 'wallet_1');
  t.pub(DAO, 'vote', [u(0), b(true)], 'wallet_1');                                  // u5006
  t.pub(DAO, 'vote', [u(0), b(false)], 'wallet_3');
  t.pub(DAO, 'vote', [u(0), b(true)], 'wallet_4');                                  // u5001
  t.pub(DAO, 'vote', [u(1), b(true)], 'wallet_1');
  t.pub(DAO, 'vote', [u(1), b(true)], 'wallet_2');
  t.pub(DAO, 'vote', [u(2), b(false)], 'wallet_1');                                 // rejected
  t.pub(DAO, 'vote', [u(2), b(true)], 'wallet_3');
  t.pub(DAO, 'vote', [u(3), b(true)], 'wallet_3');                                  // no quorum
  t.pub(DAO, 'vote', [u(4), b(true)], 'wallet_1');
  t.pub(DAO, 'vote', [u(5), b(true)], 'wallet_1');
  t.ro(DAO, 'get-vote', [u(0), w(1)], 'deployer');
  proposal(0);
  t.pub(DAO, 'execute-trust-signer', [u(0)], 'wallet_5');                           // voting open: u5005
  t.pub(DAO, 'execute-operator-change', [u(0)], 'wallet_5');                        // u5012
  t.burn(288);
  t.pub(DAO, 'vote', [u(0), b(true)], 'wallet_2');                                  // u5004
  t.pub(DAO, 'execute-trust-signer', [u(0)], 'wallet_5');                           // u5009
  proposal(2); proposal(3);
  t.burn(144);
  for (const id of [0, 1, 2, 3, 4, 5]) proposal(id);
  t.pub(DAO, 'execute-next-bond', [u(2)], 'wallet_5');                              // u5008
  t.pub(DAO, 'execute-sweep', [u(3)], 'wallet_5');                                  // u5007
  t.pub(DAO, 'execute-trust-signer', [u(0)], 'wallet_5');
  t.pub(DAO, 'execute-trust-signer', [u(0)], 'wallet_5');                           // u5011
  t.pub(DAO, 'execute-operator-change', [u(1)], 'wallet_5');
  t.ro(POOL, 'is-operator', [p(t.deployer)], 'deployer');
  t.pub(DAO, 'execute-signer-change', [u(5), c(MANAGER_A), c(MANAGER_B)], 'wallet_5'); // u5014
  t.pub(DAO, 'execute-signer-change', [u(5), c(MANAGER_B), c(MANAGER_A)], 'wallet_5'); // trusted at epoch 1: u2026
  t.pub(DAO, 'execute-distrust-signer', [u(0)], 'wallet_5');                        // u5012
  t.pub(DAO, 'execute-sweep', [u(4)], 'wallet_5');                                  // u5012
  t.pub(DAO, 'execute-distrust-signer', [u(4)], 'wallet_5');
  t.pub(DAO, 'execute-distrust-signer', [u(4)], 'wallet_5');                        // u5011
  t.ro(POOL, 'get-trusted-signer', [hexb(hashB)], 'deployer');
  // A second round: next bond, sweep and trust again.
  pay('wallet_6', 7_000, c(TREASURY));
  t.pub(DAO, 'propose-sweep', [w(8)], 'wallet_2');                                  // 6
  t.pub(DAO, 'propose-next-bond', [u(9)], 'wallet_2');                              // 7
  t.pub(DAO, 'propose-trust-signer', [hexb(hashB)], 'wallet_2');                    // 8
  for (const id of [6, 7, 8]) for (const n of [1, 2]) t.pub(DAO, 'vote', [u(id), b(true)], 'wallet_' + n);
  t.burn(288 + 144);
  t.pub(DAO, 'execute-sweep', [u(6)], 'wallet_5');
  t.pub(DAO, 'execute-next-bond', [u(7)], 'wallet_5');
  t.pub(DAO, 'execute-trust-signer', [u(8)], 'wallet_5');
  t.ro(POOL, 'get-config', [], 'deployer');
  // An expired proposal, and one outlived by the roll.
  t.pub(DAO, 'propose-next-bond', [u(8)], 'wallet_1');                              // 9
  t.pub(DAO, 'vote', [u(9), b(true)], 'wallet_1');
  t.burn(288 + 144 + 1008);
  proposal(9);
  t.pub(DAO, 'execute-next-bond', [u(9)], 'wallet_5');                              // u5010
  t.pub(DAO, 'propose-signer-change', [c(MANAGER_B), c(MANAGER_A)], 'wallet_1');    // 10
  t.pub(DAO, 'vote', [u(10), b(true)], 'wallet_1');
  setupBond(9);
  t.pub(POOL, 'bind-next-bond', [], 'wallet_1');
  t.burnTo(start(9) - 288);
  t.pub(POOL, 'stake', [c(MANAGER_A)], 'wallet_5');
  proposal(10);
  t.pub(DAO, 'execute-signer-change', [u(10), c(MANAGER_B), c(MANAGER_A)], 'wallet_5'); // u5013
  t.pub(DAO, 'propose-signer-change', [c(MANAGER_B), c(MANAGER_A)], 'wallet_1');    // 11
  for (const n of [1, 2]) t.pub(DAO, 'vote', [u(11), b(true)], 'wallet_' + n);
  t.burn(288 + 144);
  t.pub(DAO, 'execute-signer-change', [u(11), c(MANAGER_B), c(MANAGER_A)], 'wallet_5');
  t.ro(POOL, 'get-config', [], 'deployer');
  pool(); member('wallet_1');
}

export const esbeeSuites = [
  { name: 'esbee-lifecycle', ...common, scenario: lifecycle },
  { name: 'esbee-early', ...common, scenario: early },
  { name: 'esbee-bridge', ...common, scenario: bridge },
  { name: 'esbee-dao', ...common, scenario: dao },
];
