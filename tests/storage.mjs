import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl, cvToString } from '@stacks/transactions';

// Storage (v0.11, step 11b): m[k] = v, compound assignments, spread, supply cap of a token.
//   1. storage/Storage.luc is compiled (without warning) and its Clarity checked form by
//      form;
//   2. it is run in simnet next to storage/reference.clar, the same program written by
//      hand: same results, same events (in their order), same balances at each step, same
//      interface. The steps cover a new key and an existing key, none stored in a
//      Map<K, V?>, the result of set, insert and delete, the five compound assignments and
//      an overflow, the evaluation order of m[k] = v (key then value) and of the spread (base
//      then fields, or fields then base when it is written last, v0.14), an added field, a
//      nested spread, and a capped token;
//   3. storage/invalid/*.luc: one refused form per file (non-assignable target, compound
//      assignment on a map entry, misplaced spread, former spelling of the supply cap). The
//      line `// expected LINE:COLUMN: error: message` gives the required diagnostic: the
//      compiler answers before Clarinet (the given binary does not exist), with this
//      diagnostic only.
//      The type errors of these forms, which Clarinet confirms, are in typing/invalid.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-storage-'));
const folder = join(root, 'tests', 'storage');
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

async function start() {
  run(clarinet, ['new', 'storage']);
  const project = join(temporary, 'storage');
  const target = join(project, 'contracts', 'storage.clar');
  run(compiler, [join(folder, 'Storage.luc'), '--clarinet', clarinet, '--deny-warnings', '-o', target]);
  copyFileSync(join(folder, 'reference.clar'), join(project, 'contracts', 'reference.clar'));
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + ['storage', 'reference'].map(contract =>
    '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "4.1"\n').join(''));
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, '4.1');
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    // m[k] = v: map-set, the key then the value.
    '(map-set balances who (+ (default-to u0 (map-get? balances who)) amount))',
    '(map-set notes id value)',
    '(map-set balances (key-of who) (value-of amount))',
    // x op= e : (var-set x (op (var-get x) e)), % → mod.
    '(var-set total (+ (var-get total) amount))',
    '(var-set total (- (var-get total) u1))',
    '(var-set total (* (var-get total) u3))',
    '(var-set total (/ (var-get total) u2))',
    '(var-set total (mod (var-get total) u1000))',
    '(var-set drift (* (var-get drift) -1))',
    // Spread: (merge base { … }), literal typed by the replaced field, added field.
    '(map-set proposals id (merge proposal { votes: (+ (get votes proposal) u1) }))',
    '(map-set proposals id (merge proposal { executed: true, votes: u0 }))',
    '(print (merge proposal { event: "announce", id: id }))',
    '(var-set config (merge (var-get config) { fee: u5 }))',
    'inner: (merge (get inner (var-get config)) { high: u9 })',
    '(var-set config (merge (var-get config) { paused: true, fee: (bump) }))',
    // The spread written last (v0.14): (merge { … } base), the fields evaluated first.
    '(print (merge { event: "announce", id: id, votes: 0 } proposal))',
    '(ok (merge { round: (bump), paused: true } (var-get config)))',
    // The methods keep their result.
    '(ok (map-set balances who amount))',
    '(asserts! (map-insert balances who amount) ERR_TAKEN)',
    '(ok (map-delete balances who))',
    // Supply cap: a constant, or nothing.
    '(define-fungible-token gold CAP)',
    '(define-fungible-token copper)',
    '(var-set journal (unwrap! (replace-at? (var-get journal) i value) ERR_RANGE))',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
  // No clarity block and no qualified form in the source.
  assert.doesNotMatch(readFileSync(join(folder, 'Storage.luc'), 'utf8'), /clarity\s*[<{]|clarity::/);
}

// Same interface as the program written by hand: types of the parameters and results that
// Clarity infers for each function, constants, state variables, maps and tokens.
function checkInterface(sim) {
  const of = name => sim.getContractsInterfaces().get(sim.deployer + '.' + name);
  const lucid = of('storage'), reference = of('reference');
  const byName = list => [...list].sort((a, b) => (a.name < b.name ? -1 : 1));
  for (const part of ['functions', 'variables', 'maps', 'fungible_tokens'])
    assert.deepEqual(byName(lucid[part]), byName(reference[part]), part);
  return lucid.functions.length;
}

function checkBehaviour(sim) {
  const accounts = sim.getAccounts();
  const alice = accounts.get('wallet_1'), bob = accounts.get('wallet_2');
  const carol = accounts.get('wallet_3'), dave = accounts.get('wallet_4');
  const u = Cl.uint, who = Cl.principal;
  const kebab = name => name.replace(/_/g, '-');
  // The STX balances and the token balances of the contract played, under a common name.
  const balances = contract => JSON.stringify([...sim.getAssetsMap()]
    .filter(([asset]) => asset === 'STX' || asset.startsWith('.' + contract + '.'))
    .map(([asset, holders]) => [asset.replace('.' + contract + '.', '.CONTRACT.'), [...holders]]),
  (_, v) => typeof v === 'bigint' ? String(v) : v);
  let steps = 0, aborts = 0;
  // Each step is played on the reference then on the compiled contract: expected result,
  // same events (up to the contract name), same balances afterwards.
  const play = (kind, name, args, expected) => {
    const outcomes = ['reference', 'storage'].map(contract => {
      try {
        const receipt = kind === 'read'
          ? sim.callReadOnlyFn(contract, kebab(name), args, alice)
          : sim.callPublicFn(contract, kebab(name), args, alice);
        const events = receipt.events.map(e => JSON.stringify(e).replaceAll('.' + contract, '.CONTRACT'));
        const printed = receipt.events.filter(e => e.event === 'print_event').map(e => cvToString(e.data.value));
        return { result: cvToString(receipt.result), events, printed, balances: balances(contract) };
      } catch (error) {
        return { abort: String(error.message ?? error).split('\n')[0] };
      }
    });
    const [reference, lucid] = outcomes;
    steps += 1;
    if (expected instanceof RegExp) {
      aborts += 1;
      assert.match(lucid.abort ?? 'result: ' + lucid.result, expected, name);
      assert.match(reference.abort ?? 'result: ' + reference.result, expected, name + ' (reference)');
      return lucid;
    }
    assert.equal(lucid.abort, undefined, name + ': ' + lucid.abort);
    assert.equal(lucid.result, expected, name + '(' + args.map(cvToString).join(', ') + ')');
    assert.deepEqual(lucid, reference, name + ': differs from the reference');
    return lucid;
  };
  const read = (name, args, expected) => play('read', name, args, expected);
  const call = (name, args, expected) => play('call', name, args, expected);

  // m[k] = v: a new key, then the same key, always written.
  read('balance_of', [who(alice)], 'none');
  call('credit', [who(alice), u(10)], '(ok u10)');
  call('credit', [who(alice), u(5)], '(ok u15)');
  // set always returns true; insert returns false on an existing key and writes nothing.
  call('set_result', [who(bob), u(3)], '(ok true)');
  call('set_result', [who(bob), u(4)], '(ok true)');
  call('insert_result', [who(bob), u(9)], '(ok false)');
  read('balance_of', [who(bob)], '(some u4)');
  call('insert_result', [who(carol), u(9)], '(ok true)');
  call('insert_once', [who(carol), u(1)], '(err u409)');
  call('insert_once', [who(dave), u(1)], '(ok true)');
  call('insert_ignored', [who(carol), u(2)], '(ok u9)');
  // delete returns true then false.
  call('delete_result', [who(carol)], '(ok true)');
  call('delete_result', [who(carol)], '(ok false)');
  // none stored in a Map<K, V?>: the entry exists and is none, nothing is deleted.
  call('note', [u(1), Cl.some(u(5))], '(ok true)');
  read('note_of', [u(1)], '(some (some u5))');
  call('note', [u(1), Cl.none()], '(ok true)');
  read('note_of', [u(1)], '(some none)');
  read('note_of', [u(2)], 'none');
  // The key is evaluated before the value.
  const ordered = call('ordered', [who(alice), u(7)], '(ok true)');
  assert.deepEqual(ordered.printed, ['"key"', '"value"']);
  read('balance_of', [who(alice)], '(some u7)');

  // x op= e: 15 + 5 = 20, - 1, * 3, / 2, % 1000; an int; an overflow stops the VM.
  call('arithmetic', [u(5)], '(ok u28)');
  call('signed', [Cl.int(3)], '(ok 1)');
  call('signed', [Cl.int(-4)], '(ok -7)');
  call('withdraw', [u(28)], '(ok u0)');
  call('withdraw', [u(1)], /ArithmeticUnderflow|Runtime/);
  call('arithmetic', [Cl.uint(2n ** 128n - 1n)], /ArithmeticOverflow|Runtime/);

  // Spread: an entry rewritten whole, a replaced field, two fields, an added field.
  call('open', [u(1), Cl.stringAscii('first')], '(ok true)');
  call('open', [u(1), Cl.stringAscii('again')], '(err u409)');
  call('vote', [u(1)], '(ok u1)');
  call('vote', [u(1)], '(ok u2)');
  call('vote', [u(9)], '(err u404)');
  read('proposal_of', [u(1)], '(some (tuple (executed false) (title "first") (votes u2)))');
  const announced = call('announce', [u(1)], '(ok true)');
  assert.deepEqual(announced.printed, ['(tuple (event "announce") (executed false) (id u1) (title "first") (votes u2))']);
  // The spread written last: the fields of the base win, `votes` included.
  const last = call('announce_last', [u(1)], '(ok true)');
  assert.deepEqual(last.printed, announced.printed);
  call('execute', [u(1)], '(ok true)');
  read('proposal_of', [u(1)], '(some (tuple (executed true) (title "first") (votes u0)))');
  call('execute', [u(2)], '(err u404)');
  // A literal typed by the field it replaces, a nested spread.
  call('set_fee', [u(10)], '(ok (tuple (fee u15) (inner (tuple (high u9) (low u1))) (paused false)))');
  // The base is read before the fields: the write of bump, logged, is lost.
  const order = call('order', [], '(ok (tuple (fee u7) (inner (tuple (high u9) (low u1))) (paused true)))');
  assert.deepEqual(order.printed, ['(tuple (fee u115) (inner (tuple (high u9) (low u1))) (paused false))']);
  // Written last, the base is read after the fields: the write of bump is kept, its fields win
  // over `paused: true`, and `round` is added.
  const after = call('order_last', [], '(ok (tuple (fee u107) (inner (tuple (high u9) (low u1))) (paused false) (round u7)))');
  assert.deepEqual(after.printed, ['(tuple (fee u107) (inner (tuple (high u9) (low u1))) (paused false))']);
  // A list element is replaced with replace_at.
  call('replace', [u(1), u(8)], '(ok (list u0 u8 u0 u0))');
  call('replace', [u(4), u(1)], '(err u416)');

  // Supply cap: the supply starts at 0, a mint up to the cap passes, beyond it the VM stops.
  read('supplies', [], '(tuple (copper u0) (gold u0))');
  call('mint_gold', [u(600)], '(ok true)');
  call('mint_gold', [u(400)], '(ok true)');
  read('supplies', [], '(tuple (copper u0) (gold u1000))');
  call('mint_gold', [u(1)], /SupplyOverflow|Runtime/);
  call('mint_gold', [u(0)], '(err u1)');
  call('mint_copper', [u(5_000_000)], '(ok true)');
  read('supplies', [], '(tuple (copper u5000000) (gold u1000))');
  return { steps, aborts };
}

function checkRefusals() {
  const files = readdirSync(join(folder, 'invalid')).filter(n => n.endsWith('.luc')).sort().map(n => join(folder, 'invalid', n));
  assert.ok(files.length >= 20, 'refusals expected in storage/invalid');
  for (const file of files) {
    const name = file.slice(file.lastIndexOf('/') + 1);
    const expected = readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// expected ')).map(l => l.slice('// expected '.length));
    assert.equal(expected.length, 1, name + ': one line `// expected LINE:COLUMN: error: message`');
    const result = spawnSync(compiler, [file, '--clarinet', join(temporary, 'clarinet-absent')], { encoding: 'utf8' });
    assert.equal(result.status, 1, name + ': ' + result.stderr);
    assert.equal(result.stdout, '', name);
    // Its error; the warnings, computed whatever the errors since v0.14, follow it.
    const diagnostics = result.stderr.split('\n').filter(l => l.startsWith(file + ':')).map(l => l.slice(file.length + 1)).filter(l => /^\d+:\d+: error: /.test(l));
    assert.equal(diagnostics.length, 1, name + ': exactly one error expected\n' + result.stderr);
    assert.ok(diagnostics[0].startsWith(expected[0]), `${name}\n  expected: ${expected[0]}\n  found:    ${diagnostics[0]}`);
    assert.doesNotMatch(result.stderr, /clarinet-absent|generated contract|Lucid annotation/, name);
  }
  return files.length;
}

try {
  assert.equal(execFileSync(clarinet, ['--version'], { encoding: 'utf8' }).trim(), 'clarinet 4.2.0');
  const { sim, code } = await start();
  checkShape(code);
  const functions = checkInterface(sim);
  const { steps, aborts } = checkBehaviour(sim);
  const refused = checkRefusals();
  console.log(`storage: m[k] = v, compound assignments, spread and supply cap run in Clarity 7 · ${steps} steps identical to the ` +
    `reference written in Clarity (including ${aborts} VM aborts), ${functions} functions with the same interface · ` +
    `${refused} forms refused at the exact position (storage/invalid)`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
