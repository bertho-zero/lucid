import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet, tx } from '@stacks/clarinet-sdk';
import { Cl, cvToString, serializeCV } from '@stacks/transactions';

// Blocks read at a height and consensus encoding (v0.12, step 12b): block.info(h).time,
// block.tenure_info(h).vrf_seed, block.burn_info(bh).header_hash, from_consensus_buff<T>(b) and
// to_consensus_buff(x).
//   1. the properties of the registry (primitives.json, `properties`) are those that the
//      Clarinet documentation lists for each function;
//   2. blocks/Blocks.luc is compiled (without warning) and its Clarity checked form by form;
//   3. it is run in simnet next to blocks/reference.clar, the same program written by hand:
//      same results, same events, same interface. Every property of the three families is read
//      at a past height, at the current height and beyond, except miner_spend_winner, which is
//      typed and compiled but not run: the simnet stops on it with an internal error ("no
//      winning burnchain token spend record for block"). Decoding: success, trailing bytes,
//      missing field, extra field (dropped), exceeded bound, wrong type. Encoding: the bound N
//      of each Buff<N>? that Clarinet infers, round trips, values that reach N;
//   4. blocks/invalid/*.luc: one refused form per file (property of another family, family
//      without property, Trait<I> decoded…). The line `// expected LINE:COLUMN: error: message`
//      gives the required diagnostic: the compiler answers before Clarinet (the given binary
//      does not exist), with this diagnostic only. The type errors of these forms, which
//      Clarinet confirms, are in typing/invalid.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-blocks-'));
const folder = join(root, 'tests', 'blocks');
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
const registry = JSON.parse(readFileSync(join(root, 'src', 'primitives.json'), 'utf8'));

// The property names each function documents: "- `time`: …" or "* The `header-hash` property …".
function checkRegistry() {
  let count = 0;
  for (const name of ['get-stacks-block-info?', 'get-tenure-info?', 'get-burn-block-info?']) {
    const entry = registry.entries.find(e => e.clarity_name === name);
    const documented = [...run(clarinet, ['docs', '--', name]).matchAll(/^[-*] (?:The )?`([a-z-]+)`(?::| property)/gm)]
      .map(m => m[1]).sort();
    assert.deepEqual(Object.keys(entry.properties).sort(), documented, 'properties of ' + name);
    count += documented.length;
  }
  return count;
}

async function start() {
  run(clarinet, ['new', 'blocks']);
  const project = join(temporary, 'blocks');
  const target = join(project, 'contracts', 'blocks.clar');
  run(compiler, [join(folder, 'Blocks.luc'), '--clarinet', clarinet, '--deny-warnings', '-o', target]);
  copyFileSync(join(folder, 'reference.clar'), join(project, 'contracts', 'reference.clar'));
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + ['blocks', 'reference'].map(contract =>
    '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "4.1"\n').join(''));
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, '4.1');
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    // One Clarity call per property read, the property written as in Clarity.
    '(get-stacks-block-info? id-header-hash h)',
    '(get-stacks-block-info? header-hash h)',
    '(get-stacks-block-info? time h)',
    '(get-tenure-info? time h)',
    '(get-tenure-info? vrf-seed h)',
    '(get-tenure-info? burnchain-header-hash h)',
    '(get-tenure-info? miner-address h)',
    '(get-tenure-info? miner-spend-winner h)',
    '(get-tenure-info? miner-spend-total h)',
    '(get-tenure-info? block-reward h)',
    '(get-burn-block-info? header-hash bh)',
    '(get-burn-block-info? pox-addrs bh)',
    // A field of the tuple, read through the optional.
    '(get payout (get-burn-block-info? pox-addrs bh))',
    // The height is an expression, evaluated at each read.
    '(get-stacks-block-info? time (- stacks-block-height u1))',
    '(get-burn-block-info? header-hash burn-block-height)',
    '(unwrap! (get-stacks-block-info? time (var-get written-at)) ERR_NO_BLOCK)',
    // The type to decode, a struct expanded to its tuple.
    '(from-consensus-buff? { user: principal, amount: uint, expiry: uint } payload)',
    '(from-consensus-buff? (list 2 { price: uint, seller: principal }) b)',
    '(from-consensus-buff? (list 3 (string-ascii 4)) b)',
    '(from-consensus-buff? (response uint int) b)',
    '(from-consensus-buff? (optional principal) b)',
    '(from-consensus-buff? (string-utf8 3) b)',
    '(to-consensus-buff? order)',
    '(to-consensus-buff? (list none none))',
    '(unwrap! (to-consensus-buff? order) false)',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
  // No clarity block and no qualified form in the source.
  assert.doesNotMatch(readFileSync(join(folder, 'Blocks.luc'), 'utf8'), /clarity\s*[<{]|clarity::`/);
}

// The bound N of each Buff<N>? that Clarinet infers for to-consensus-buff?: the largest
// encoding of a value of the type. The type checker computes the same (concordance oracle).
const BOUNDS = {
  'encode-uint': 17, 'encode-int': 17, 'encode-bool': 1, 'encode-principal': 151, 'encode-bytes': 15,
  'encode-ascii': 10, 'encode-utf8': 25, 'encode-list': 56, 'encode-order': 209, 'encode-optional': 18,
  'encode-result': 36, 'encode-nested': 67, 'encode-largest': 1048571,
};
const LITERAL_BOUNDS = { absent: 1, absents: 7, nested: 2, text: 8, wide: 17, done: 18 };

// Same interface as the program written by hand, and the bounds above.
function checkInterface(sim) {
  const of = name => sim.getContractsInterfaces().get(sim.deployer + '.' + name);
  const lucid = of('blocks'), reference = of('reference');
  const byName = list => [...list].sort((a, b) => (a.name < b.name ? -1 : 1));
  for (const part of ['functions', 'variables', 'maps'])
    assert.deepEqual(byName(lucid[part]), byName(reference[part]), part);
  const output = name => lucid.functions.find(f => f.name === name).outputs.type;
  for (const [name, length] of Object.entries(BOUNDS))
    assert.deepEqual(output(name), { optional: { buffer: { length } } }, name);
  for (const field of output('encode-literals').tuple)
    assert.deepEqual(field.type, { optional: { buffer: { length: LITERAL_BOUNDS[field.name] } } }, field.name);
  return lucid.functions.length;
}

function checkBehaviour(sim) {
  const alice = sim.getAccounts().get('wallet_1');
  const u = Cl.uint, kebab = name => name.replace(/_/g, '-');
  let steps = 0;
  const outcome = (contract, receipt) => ({
    result: cvToString(receipt.result),
    events: receipt.events.map(e => JSON.stringify(e).replaceAll('.' + contract, '.CONTRACT')),
  });
  const compare = (name, args, expected, [reference, lucid]) => {
    steps += 1;
    const shown = name + '(' + args.map(cvToString).join(', ') + ')';
    if (expected instanceof RegExp) assert.match(lucid.result, expected, shown);
    else assert.equal(lucid.result, expected, shown);
    assert.deepEqual(lucid, reference, shown + ': differs from the reference');
    return lucid.result;
  };
  // A read: both contracts at the same height.
  const read = (name, args, expected) => compare(name, args, expected, ['reference', 'blocks'].map(contract =>
    outcome(contract, sim.callReadOnlyFn(contract, kebab(name), args, alice))));
  // A call: both transactions in the same block.
  const call = (name, args, expected) => {
    const block = sim.mineBlock(['reference', 'blocks'].map(contract => tx.callPublicFn(contract, kebab(name), args, alice)));
    return compare(name, args, expected, block.map((receipt, i) => outcome(['reference', 'blocks'][i], receipt.execution ?? receipt)));
  };
  const some = kind => new RegExp('^\\(some ' + kind + '\\)$');
  const hash = some('0x[0-9a-f]{64}'), number = some('u\\d+');

  sim.mineEmptyBlocks(120);
  const h = Number(sim.stacksBlockHeight), bh = Number(sim.burnBlockHeight);
  // Stacks blocks: readable below the current height only.
  for (const name of ['stacks_id', 'stacks_hash']) {
    read(name, [u(h - 1)], hash);
    read(name, [u(h)], 'none');
  }
  const stacksTime = read('stacks_time', [u(h - 1)], number);
  for (const height of [h, h + 1, 2 ** 32]) read('stacks_time', [u(height)], 'none');
  // Tenures, at a Stacks block height; the block reward once it has matured.
  const tenureTime = read('tenure_time', [u(h - 1)], number);
  read('tenure_time', [u(h)], 'none');
  read('tenure_seed', [u(h - 1)], hash);
  read('tenure_burn_hash', [u(h - 1)], hash);
  read('tenure_miner', [u(h - 1)], /^\(some S[PT][0-9A-Z]+\)$/);
  read('tenure_spend_total', [u(h - 1)], number);
  read('tenure_reward', [u(h - 1)], 'none');
  read('tenure_reward', [u(h - 110)], number);
  for (const name of ['tenure_seed', 'tenure_burn_hash', 'tenure_miner', 'tenure_spend_total', 'tenure_reward'])
    read(name, [u(h)], 'none');
  // Bitcoin blocks: the current one is readable, the next one is not.
  read('burn_hash', [u(bh)], hash);
  read('burn_hash', [u(bh + 1)], 'none');
  read('burn_pox', [u(bh)], /^\(some \(tuple \(addrs \(list[^]*\)\) \(payout u\d+\)\)\)$/);
  read('burn_pox', [u(bh + 1)], 'none');
  read('burn_payout', [u(bh)], number);
  read('burn_payout', [u(bh + 1)], 'none');
  read('current_burn_hash', [], hash);
  read('previous_time', [], number);
  read('seconds_per_block', [u(10)], number);
  // Two clocks: the Stacks block and the Bitcoin block of its tenure.
  const both = read('both_times', [u(h - 1)], /^\(some \(tuple \(stacks u\d+\) \(tenure u\d+\)\)\)$/);
  assert.equal(both, `(some (tuple (stacks ${stacksTime.slice(6, -1)}) (tenure ${tenureTime.slice(6, -1)})))`);
  assert.notEqual(stacksTime, tenureTime, 'the time of the Stacks block and that of its tenure differ');

  // In a transaction, the current block is not readable yet: the written height is readable
  // one block later.
  call('mark', [], /^\(ok u\d+\)$/);
  read('age', [], '(err u100)');
  sim.mineEmptyBlock();
  read('age', [], /^\(ok u\d+\)$/);
  call('current', [], '(ok (tuple (now true) (read none)))');

  // Decoding.
  // Fields in the order of their names, as Clarity prints a tuple.
  const order = Cl.tuple({ amount: u(500), expiry: u(h + 1000), user: Cl.principal(alice) });
  const hex = cv => '0x' + serializeCV(cv);
  const bytes = cv => Cl.bufferFromHex(serializeCV(cv));
  // The encoding of @stacks/transactions is the one of Clarity.
  assert.equal(read('encode_order', [order], some('0x[0-9a-f]+')), `(some ${hex(order)})`);
  const decoded = `(some ${cvToString(order)})`;
  read('decode_order', [bytes(order)], decoded);
  read('decode_order', [Cl.bufferFromHex(serializeCV(order) + '00')], 'none');
  read('decode_order', [bytes(Cl.tuple({ amount: u(500), user: Cl.principal(alice) }))], 'none');
  const memo = Cl.tuple({ amount: u(500), expiry: u(h + 1000), memo: Cl.bufferFromHex('01'), user: Cl.principal(alice) });
  read('decode_order', [bytes(memo)], decoded);
  read('decode_order', [Cl.bufferFromHex('03')], 'none');
  read('decode_order', [Cl.bufferFromHex('')], 'none');
  const quote = price => Cl.tuple({ price: u(price), seller: Cl.principal(alice) });
  read('decode_quotes', [bytes(Cl.list([quote(1), quote(2)]))], /^\(some \(list \(tuple \(price u1\)/);
  read('decode_quotes', [bytes(Cl.list([quote(1), quote(2), quote(3)]))], 'none');
  const words = list => bytes(Cl.list(list.map(w => Cl.stringAscii(w))));
  read('decode_words', [words(['ab', 'cd'])], '(some (list "ab" "cd"))');
  read('decode_words', [words(['abcde'])], 'none');
  read('decode_words', [words(['a', 'b', 'c', 'd'])], 'none');
  read('decode_result', [bytes(Cl.ok(u(1)))], '(some (ok u1))');
  read('decode_result', [bytes(Cl.error(Cl.int(-3)))], '(some (err -3))');
  read('decode_result', [bytes(Cl.ok(Cl.int(1)))], 'none');
  read('decode_optional', [bytes(Cl.some(Cl.principal(alice)))], `(some (some ${alice}))`);
  read('decode_optional', [bytes(Cl.none())], '(some none)');
  read('decode_uint', [bytes(u(1))], '(some u1)');
  read('decode_uint', [bytes(Cl.int(1))], 'none');
  read('decode_int', [bytes(Cl.int(-7))], '(some -7)');
  read('decode_bool', [Cl.bufferFromHex('03')], '(some true)');
  read('decode_bool', [Cl.bufferFromHex('04')], '(some false)');
  read('decode_bytes', [bytes(Cl.bufferFromHex('01020304'))], '(some 0x01020304)');
  read('decode_bytes', [bytes(Cl.bufferFromHex('0102030405'))], 'none');
  read('decode_text', [bytes(Cl.stringUtf8('abc'))], '(some u"abc")');
  read('decode_text', [bytes(Cl.stringUtf8('abcd'))], 'none');
  read('decode_nested', [bytes(Cl.tuple({ tag: Cl.bufferFromHex('010203'), flags: Cl.list([Cl.bool(true), Cl.bool(false)]) }))],
    '(some (tuple (flags (list true false)) (tag 0x010203)))');
  // A signed order, guarded by the hash of its bytes: a buffer with an extra field fills the same
  // order a second time (D1).
  call('fill', [bytes(order)], '(ok u500)');
  call('fill', [bytes(order)], '(err u103)');
  call('fill', [bytes(memo)], '(ok u500)');
  call('fill', [Cl.bufferFromHex(serializeCV(order) + '00')], '(err u101)');
  call('fill', [bytes(Cl.tuple({ amount: u(1), expiry: u(1), user: Cl.principal(alice) }))], '(err u102)');

  // Encoding: values that reach the bound N, and others below it.
  const length = result => (result.length - '(some 0x)'.length) / 2;
  const encodes = (name, value, expected) => {
    const result = read(name, [value], some('0x[0-9a-f]*'));
    assert.equal(length(result), expected, name + ': ' + result);
  };
  encodes('encode_uint', u(1), 17);
  assert.equal(read('encode_uint', [u(1)], some('0x[0-9a-f]*')), '(some 0x0100000000000000000000000000000001)');
  encodes('encode_int', Cl.int(-1), 17);
  encodes('encode_bool', Cl.bool(false), 1);
  encodes('encode_principal', Cl.principal(alice), 22);
  encodes('encode_principal', Cl.principal(sim.deployer + '.blocks'), 29);
  encodes('encode_bytes', Cl.bufferFromHex('00'.repeat(10)), 15);
  encodes('encode_ascii', Cl.stringAscii('abcde'), 10);
  encodes('encode_utf8', Cl.stringUtf8('abcde'), 10);
  encodes('encode_utf8', Cl.stringUtf8('\u{1F600}'.repeat(5)), 25);
  encodes('encode_list', Cl.list([u(1), u(2), u(3)]), 56);
  encodes('encode_order', order, 80);
  encodes('encode_optional', Cl.some(u(1)), 18);
  encodes('encode_optional', Cl.none(), 1);
  encodes('encode_result', Cl.error(Cl.stringAscii('x'.repeat(30))), 36);
  encodes('encode_largest', Cl.bufferFromHex('01'), 6);
  read('encode_literals', [], '(tuple (absent (some 0x09)) (absents (some 0x0b000000020909)) (done (some 0x070000000000000000000000000000000001)) ' +
    '(nested (some 0x0a09)) (text (some 0x0d00000003616263)) (wide (some 0x0e00000003616263)))');
  read('round_trip', [order], 'true');
  return steps;
}

function checkRefusals() {
  const files = readdirSync(join(folder, 'invalid')).filter(n => n.endsWith('.luc')).sort().map(n => join(folder, 'invalid', n));
  assert.ok(files.length >= 15, 'refusals expected in blocks/invalid');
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
  const properties = checkRegistry();
  const { sim, code } = await start();
  checkShape(code);
  const functions = checkInterface(sim);
  const steps = checkBehaviour(sim);
  const refused = checkRefusals();
  console.log(`blocks: ${properties} properties as documented by Clarinet · block.info, block.tenure_info, block.burn_info, ` +
    `from_consensus_buff and to_consensus_buff run in Clarity 7 · ${steps} steps identical to the reference written in ` +
    `Clarity (miner_spend_winner typed, not run: internal error of the simnet) · ${functions} functions with the same ` +
    `interface, ${Object.keys(BOUNDS).length + Object.keys(LITERAL_BOUNDS).length} encoding bounds · ` +
    `${refused} forms refused at the exact position (blocks/invalid)`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
