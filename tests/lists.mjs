import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl, cvToString } from '@stacks/transactions';
import { qualified } from './names.mjs';

// Lists: map, filter and fold with named functions, as_max_len, brackets on a sequence,
// slice and replace_at; a chain of `concat` as one call (v0.14, E11).
//   1. lists/Lists.luc is compiled (without warning) and its Clarity checked form by form;
//   2. it is run in simnet next to lists/reference.clar, the same program written by hand:
//      same results, same events, same balances at each step, same interface, on an empty
//      list, one element, the declared maximum length, an exceeded bound, an out-of-bound
//      index;
//   3. incompatible signatures and functions that are not functions are refused in Lucid, at
//      the position of the faulty expression;
//   4. each function of the registry is given to `map`: Clarinet accepts by their name exactly
//      those that the registry marks `callback`, and the compiler refuses the others.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-lists-'));
const folder = join(root, 'tests', 'lists');
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

async function start() {
  run(clarinet, ['new', 'lists']);
  const project = join(temporary, 'lists');
  const target = join(project, 'contracts', 'lists.clar');
  run(compiler, [join(folder, 'Lists.luc'), '--clarinet', clarinet, '--deny-warnings', '-o', target]);
  copyFileSync(join(folder, 'reference.clar'), join(project, 'contracts', 'reference.clar'));
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + ['lists', 'reference'].map(contract =>
    '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "4.1"\n').join(''));
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, '4.1');
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    '(define-constant PRIMES (list u2 u3 u5 u7))',
    '(define-read-only (doubled (xs (list 5 uint))) (map double xs))',
    '(map scale xs factors offsets)',
    '(map tag xs bytes text)',
    '(map + xs ys)',
    '(map to-int xs)',
    '(map sha256 items)',
    '(ok (map record xs))',
    '(ok (map guarded xs))',
    '(filter is-even xs)',
    '(filter is-vowel text)',
    '(fold add (map double (filter is-even xs)) u0)',
    '(fold + xs u0)',
    '(fold - (map to-int xs) 0)',
    '(fold tally xs { count: u0, sum: u0, max: u0 })',
    '(fold prepend xs (list))',
    '(fold and (map is-even xs) true)',
    '(define-public (send-many (recipients (list 4 { to: principal, ustx: uint }))) (fold check-err (map send-stx recipients) (ok true)))',
    '(var-set journal (unwrap! (as-max-len? (append (var-get journal) n) u5) ERR_FULL))',
    '(var-set journal (unwrap-panic (as-max-len? (append (var-get journal) n) u5)))',
    '(unwrap-panic (as-max-len? (concat (list n) acc) u5))',
    '(define-read-only (capped (xs (list 5 uint))) (as-max-len? xs u3))',
    '(define-read-only (score (id uint)) (map-get? scores id))',
    '(define-read-only (item (xs (list 5 uint)) (i uint)) (element-at? xs i))',
    '(element-at? PRIMES i)',
    '(element-at? text i)',
    '(element-at? bytes i)',
    '(slice? xs start end)',
    '(replace-at? xs i value)',
    // A chain of `concat`, one call whatever its last operand (a call, an exit), E11.
    '(ok (concat (traced u1 a) (traced u2 b) (unwrap! o (err u7))))',
    '(ok (concat (said u1 a) (said u2 b) (said u3 c)))',
    '(concat a a (int-to-utf8 n))',
    '(ok (concat xs (map double xs) (unwrap! o (err u9))))',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
  // No clarity block in the source, no function added in the output.
  assert.doesNotMatch(readFileSync(join(folder, 'Lists.luc'), 'utf8'), /clarity\s*[<{]/);
  assert.doesNotMatch(code, /lucid-(fn|lambda|check)/);
}

// Same interface as the program written by hand: types of the parameters and results that
// Clarity infers for each function, constants, state variables and maps.
function checkInterface(sim) {
  const of = name => sim.getContractsInterfaces().get(sim.deployer + '.' + name);
  const lucid = of('lists'), reference = of('reference');
  const byName = list => [...list].sort((a, b) => (a.name < b.name ? -1 : 1));
  // Only the names Lucid takes from the source could differ: none here, they are kept identical.
  assert.deepEqual(byName(lucid.functions), byName(reference.functions));
  assert.deepEqual(byName(lucid.variables), byName(reference.variables));
  assert.deepEqual(byName(lucid.maps), byName(reference.maps));
  return lucid.functions.length;
}

function checkBehaviour(sim) {
  const accounts = sim.getAccounts();
  const alice = accounts.get('wallet_1'), bob = accounts.get('wallet_2'), carol = accounts.get('wallet_3');
  const uints = (...values) => Cl.list(values.map(v => Cl.uint(v)));
  const stx = who => sim.getAssetsMap().get('STX').get(who) ?? 0n;
  const payment = (to, ustx) => Cl.tuple({ to: Cl.principal(to), ustx: Cl.uint(ustx) });
  const kebab = name => name.replace(/_/g, '-');
  let steps = 0, aborts = 0;
  // Each step is played on the reference then on the compiled contract: expected result,
  // same events (up to the contract name), same balances afterwards.
  const play = (kind, name, args, expected) => {
    const outcomes = ['reference', 'lists'].map(contract => {
      try {
        const receipt = kind === 'read'
          ? sim.callReadOnlyFn(contract, kebab(name), args, alice)
          : sim.callPublicFn(contract, kebab(name), args, alice);
        const events = receipt.events.map(e => JSON.stringify(e).replaceAll('.' + contract, '.CONTRACT'));
        return { result: cvToString(receipt.result), events, printed: receipt.events.filter(e => e.event === 'print_event').map(e => cvToString(e.data.value)) };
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
  const full = uints(1, 2, 3, 4, 5);

  // Unary map: empty list, one element, declared maximum length; beyond, the VM refuses the argument.
  read('doubled', [uints()], '(list )');
  read('doubled', [uints(7)], '(list u14)');
  read('doubled', [full], '(list u2 u4 u6 u8 u10)');
  read('doubled', [uints(1, 2, 3, 4, 5, 6)], /./);
  // n-ary map: the length of the shortest sequence, lists, buffer and string mixed.
  read('scaled', [full, uints(10, 20, 30), uints(1, 1, 1, 1)], '(list u11 u41 u91)');
  read('scaled', [full, uints(10, 20, 30), uints(1)], '(list u11)');
  read('scaled', [full, uints(), uints(1, 1)], '(list )');
  read('scaled', [uints(), uints(10), uints(1)], '(list )');
  read('tagged', [full, Cl.bufferFromHex('0a0b'), Cl.stringAscii('xyz')],
    '(list (tuple (byte 0x0a) (c "x") (n u1)) (tuple (byte 0x0b) (c "y") (n u2)))');
  read('tagged', [full, Cl.bufferFromHex('0a0b0c0d'), Cl.stringAscii('lucidity')],
    '(list (tuple (byte 0x0a) (c "l") (n u1)) (tuple (byte 0x0b) (c "u") (n u2)) (tuple (byte 0x0c) (c "c") (n u3)) (tuple (byte 0x0d) (c "i") (n u4)))');
  read('ranks', [Cl.stringAscii('cab')], '(list u2 u0 u1)');
  read('ranks', [Cl.stringAscii('')], '(list )');
  read('ranks', [Cl.stringAscii('abcdefgh')], '(list u0 u1 u2 u3 u4 u5 u6 u7)');
  // Simple native functions, by their name.
  read('pair_sums', [full, uints(10, 20)], '(list u11 u22)');
  read('signed', [uints(1, 2)], '(list 1 2)');
  read('digests', [Cl.list([Cl.bufferFromHex('00'), Cl.bufferFromHex('01')])],
    '(list 0x6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d 0x4bf5122f344554c53bde2ebb8cd2b7e3d1600ad631c385a5d7cce23c7785459a)');
  // Effects in the applied function: one write and one event per element, in order.
  const recorded = call('record_all', [uints(50, 60, 70)], '(ok (list u1 u2 u3))');
  assert.deepEqual(recorded.printed, [1, 2, 3].map(i => `(tuple (seen u${i}) (value u${40 + i * 10}))`));
  assert.deepEqual(sim.getDataVar('lists', 'seen'), Cl.uint(3));
  assert.deepEqual(call('record_all', [uints()], '(ok (list ))').events, []);
  call('record_all', [uints(9)], '(ok (list u4))');
  // Public function applied: a list of responses, the failure of one element stops nothing.
  call('guard_all', [uints(1, 0, 2)], '(ok (list (ok u10) (err u501) (ok u20)))');
  call('guard_all', [uints()], '(ok (list ))');

  // filter: list, string and buffer; nothing passes, everything passes.
  read('evens', [full], '(list u2 u4)');
  read('evens', [uints(1, 3)], '(list )');
  read('evens', [uints()], '(list )');
  read('evens', [uints(2, 4, 6, 8, 10)], '(list u2 u4 u6 u8 u10)');
  read('vowels', [Cl.stringAscii('lucidity')], '"uii"');
  read('vowels', [Cl.stringAscii('')], '""');
  read('non_zero', [Cl.bufferFromHex('00010002')], '0x0102');
  read('non_zero', [Cl.bufferFromHex('0000')], '0x');
  read('even_doubles', [uints(1, 2, 3, 4)], 'u12');

  // fold: the initial value for an empty list; one element; maximum length.
  read('total', [uints()], 'u0');
  read('total', [uints(7)], 'u7');
  read('total', [full], 'u15');
  read('total_native', [full], 'u15');
  read('total_native', [uints()], 'u0');
  read('many', [uints(...Array.from({ length: 200 }, (_, i) => i + 1))], 'u20100');
  read('many', [uints(...Array.from({ length: 201 }, (_, i) => i + 1))], /./);
  // f(element, accumulator): 3 - (2 - (1 - 0)).
  read('alternate', [uints(1, 2, 3)], '2');
  read('alternate', [uints()], '0');
  // Tuple, list, boolean accumulator.
  read('stats', [uints(4, 9, 2)], '(tuple (count u3) (max u9) (sum u15))');
  read('stats', [uints()], '(tuple (count u0) (max u0) (sum u0))');
  read('reversed', [full], '(list u5 u4 u3 u2 u1)');
  read('reversed', [uints(8)], '(list u8)');
  read('reversed', [uints()], '(list )');
  read('all_even', [uints(2, 4)], 'true');
  read('all_even', [uints(2, 3)], 'false');
  read('all_even', [uints()], 'true');
  // Response accumulator: all or nothing. Each step is played twice (reference, then Lucid).
  const before = { alice: stx(alice), bob: stx(bob), carol: stx(carol) };
  const paid = call('send_many', [Cl.list([payment(bob, 100), payment(carol, 250)])], '(ok true)');
  assert.equal(paid.events.length, 2);
  assert.equal(stx(alice), before.alice - 700n);
  assert.equal(stx(bob), before.bob + 200n);
  assert.equal(stx(carol), before.carol + 500n);
  // A zero transfer in the middle: the first error is kept, the function returns err, nothing is transferred.
  const failed = call('send_many', [Cl.list([payment(bob, 100), payment(carol, 0), payment(bob, 5)])], '(err u3)');
  assert.deepEqual(failed.events, []);
  assert.equal(stx(bob), before.bob + 200n);
  assert.deepEqual(call('send_many', [Cl.list([])], '(ok true)').events, []);
  call('send_many', [Cl.list([payment(bob, 1), payment(carol, 1), payment(bob, 1), payment(carol, 1)])], '(ok true)');
  call('send_many', [Cl.list([payment(alice, 1)])], '(err u2)');
  assert.equal(stx(alice), before.alice - 700n - 8n);

  // as_max_len: the state variable keeps its bound; none (here ERR_FULL) when it is exceeded.
  for (const n of [1, 2, 3, 4, 5]) call('push', [Cl.uint(n * 11)], `(ok u${n})`);
  read('entries', [], '(list u11 u22 u33 u44 u55)');
  call('push', [Cl.uint(66)], '(err u500)');
  read('entries', [], '(list u11 u22 u33 u44 u55)');
  // `!` on the exceeded bound: the transaction stops, without an error code.
  call('push_or_abort', [Cl.uint(66)], /UnwrapFailure/);
  read('entries', [], '(list u11 u22 u33 u44 u55)');
  call('reset', [], '(ok true)');
  call('push_or_abort', [Cl.uint(66)], '(ok u1)');
  read('entries', [], '(list u66)');
  read('capped', [uints(1, 2, 3)], '(some (list u1 u2 u3))');
  read('capped', [uints(1, 2, 3, 4)], 'none');
  read('capped', [uints()], '(some (list ))');
  read('capped_or_empty', [uints(1, 2, 3, 4)], '(list )');
  read('capped_or_empty', [uints(1, 2)], '(list u1 u2)');
  read('widened', [full], '(some (list u1 u2 u3 u4 u5))');
  read('short_text', [Cl.stringAscii('abc')], '(some "abc")');
  read('short_text', [Cl.stringAscii('abcd')], 'none');

  // Brackets: element of a sequence, none out of bound; reading a map.
  read('item', [full, Cl.uint(0)], '(some u1)');
  read('item', [full, Cl.uint(4)], '(some u5)');
  read('item', [full, Cl.uint(5)], 'none');
  read('item', [uints(), Cl.uint(0)], 'none');
  read('item', [uints(9), Cl.uint(2n ** 128n - 1n)], 'none');
  read('first', [uints()], 'u0');
  read('first', [uints(9, 8)], 'u9');
  read('prime', [Cl.uint(3)], 'u7');
  read('prime', [Cl.uint(4)], 'u0');
  read('letter', [Cl.stringAscii('abc'), Cl.uint(2)], '(some "c")');
  read('letter', [Cl.stringAscii('abc'), Cl.uint(3)], 'none');
  read('octet', [Cl.bufferFromHex('0a0b'), Cl.uint(1)], '(some 0x0b)');
  read('octet', [Cl.bufferFromHex(''), Cl.uint(0)], 'none');
  read('score', [Cl.uint(1)], 'none');
  call('set_score', [Cl.uint(1), Cl.uint(40)], '(ok true)');
  read('score', [Cl.uint(1)], '(some u40)');
  read('part', [full, Cl.uint(1), Cl.uint(3)], '(some (list u2 u3))');
  read('part', [full, Cl.uint(0), Cl.uint(5)], '(some (list u1 u2 u3 u4 u5))');
  read('part', [full, Cl.uint(3), Cl.uint(1)], 'none');
  read('part', [full, Cl.uint(1), Cl.uint(6)], 'none');
  read('replaced', [full, Cl.uint(0), Cl.uint(9)], '(some (list u9 u2 u3 u4 u5))');
  read('replaced', [full, Cl.uint(5), Cl.uint(9)], 'none');

  // A chain of `concat` (E11): its operands evaluated in the order written, the same value,
  // and an exit in the last operand after the first two, as in the nested form of the reference.
  const bytes = call('joined_bytes', [Cl.bufferFromHex('0102'), Cl.bufferFromHex('03'), Cl.some(Cl.bufferFromHex('0405'))], '(ok 0x0102030405)');
  assert.deepEqual(bytes.printed, ['u1', 'u2']);
  call('joined_bytes', [Cl.bufferFromHex(''), Cl.bufferFromHex('03'), Cl.none()], '(err u7)');
  assert.deepEqual(call('joined_text', [Cl.stringAscii('ab'), Cl.stringAscii(''), Cl.stringAscii('cde')], '(ok "abcde")').printed, ['u1', 'u2', 'u3']);
  read('joined_utf8', [Cl.stringUtf8('é'), Cl.uint(42)], 'u"éé42"');
  call('joined_lists', [uints(1, 2), Cl.some(uints(9))], '(ok (list u1 u2 u2 u4 u9))');
  call('joined_lists', [uints(), Cl.some(uints())], '(ok (list ))');
  call('joined_lists', [uints(1), Cl.none()], '(err u9)');
  return { steps, aborts };
}

// Contract body, text the diagnostic must point at, message.
const rejections = [
  // Incompatible signatures: number of parameters, type of the elements, type of the accumulator.
  ['private fn add(n: uint, acc: uint): uint { return n + acc; } readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(add); }', 'add); }',
    '`.map(f, …sequences)` calls `add` with an element of the sequence: it must have 1 parameter, but it declares 2 (n: uint, acc: uint)'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(inc, xs); }', 'inc, xs); }',
    'with an element of each of the 2 sequences: it must have 2 parameters, but it declares 1 (n: uint)'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(xs: List<int, 3>): List<uint, 3> { return xs.map(inc); }', 'xs.map(inc); }',
    '`.map(f, …sequences)`: `inc` expects a parameter `n` of type uint, but the elements of this sequence are of type int'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(s: Ascii<4>): List<uint, 4> { return s.map(inc); }', 's.map(inc); }',
    'but the elements of this sequence are of type Ascii<1>'],
  ['private fn add(n: uint, acc: uint): uint { return n + acc; } readonly fn f(xs: List<uint, 3>): uint { return xs.fold(add, true); }', 'true); }',
    '`.fold(f, initial)`: `add` receives the accumulator in its parameter `acc`, of type uint, but the initial value is of type bool'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(xs: List<uint, 3>): uint { return xs.fold(inc, 0); }', 'inc, 0); }',
    '`.fold(f, initial)` calls `inc` with the element then the accumulator: it must have 2 parameters (element, accumulator), but it declares 1 (n: uint)'],
  ['private fn grow(n: uint, acc: List<uint, 3>): List<uint, 4> { return acc.append(n); } readonly fn f(xs: List<uint, 3>): List<uint, 4> { return xs.fold(grow, []); }', 'grow, []); }',
    'the result of each call is the accumulator of the next one, but `grow` returns List<uint, 4>, which its parameter `acc`, of type List<uint, 3>, does not accept; the maximum length of the value (4) exceeds the declared bound (3). To return to the declared bound: `.as_max_len(3)`'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.filter(inc); }', 'inc); }',
    '`.filter(f)` keeps the elements for which the function returns true: `inc` must return a bool, but it returns uint'],
  ['readonly fn f(xs: List<uint, 3>): uint { return xs.fold(clarity::`+`, -1); }', 'clarity::`+`',
    '`.fold(f, initial)`: the native function `+` does not accept the element then the accumulator, of types (uint, int)'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(): List<uint, 3> { return [].map(inc); }', '[].map',
    '`.map(f, …sequences)` on a list that is always empty: the type of its elements is undetermined'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(n: uint): List<uint, 3> { return n.map(inc); }', 'n.map',
    '`.map(f, …sequences)` applies to a list, a buffer or a string, found uint'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(xs: List<uint, 3>): List<uint, 2> { return xs.map(inc); }', 'xs.map(inc); }',
    'return type: `f` is declared to return List<uint, 2>, but this value is of type List<uint, 3>; the maximum length of the value (3) exceeds the declared bound (2). To return to the declared bound: `.as_max_len(2)`'],
  // The function is a name: function of the contract, or simple native.
  ['readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(inc); }', 'inc); }',
    'unknown function `inc`: `map` expects the name of a function of the contract (private, readonly or public), or `clarity::name` for a simple native function'],
  ['readonly fn f(xs: List<uint, 3>, g: uint): List<uint, 3> { return xs.map(g); }', 'g); }', '`g` is a local binding, not a function: Clarity has no function values'],
  ['readonly fn f(xs: List<uint, 3>): List<uint?, 3> { return xs.map(clarity::some); }', 'clarity::some', '`some` cannot be passed to `map`: Clarity accepts there only its simple native functions'],
  ['private fn inc(n: uint): uint { return n + 1; } readonly fn f(xs: List<uint, 3>): List<uint, 3> { return clarity::map(inc, xs); }', 'clarity::map',
    '`map` requires its Clarity syntactic position (special form with an argument that is not an evaluated expression: use the Lucid form `sequence.map(f, …sequences)` or a clarity<T> { (map …) } block)'],
  // as_max_len: literal bound; the value is optional.
  ['readonly fn f(xs: List<uint, 3>, n: uint): List<uint, 3>? { return xs.as_max_len(n); }', 'n); }', '`as_max_len` expects a literal bound, from 0 to 4294967295'],
  ['state all: List<uint, 3> = []; public fn f(n: uint): Result<bool, uint> { all = all.append(n); return ok(true); }', 'all.append(n)',
    'assignment of `all`: the state variable is declared List<uint, 3>, but this value is of type List<uint, 4>; the maximum length of the value (4) exceeds the declared bound (3). `append` returns a list whose bound is the bound of the list plus one. To return to the declared bound: `xs.append(x).as_max_len(3)`'],
  ['state all: List<uint, 3> = []; public fn f(n: uint): Result<bool, uint> { all = all.append(n).as_max_len(3); return ok(true); }', 'all.append(n).as_max_len(3)',
    'but this value is of type List<uint, 3>?; the value is optional: handle it with `?? default`, `?? return e`, `!` or `match`'],
  // Brackets: a map, or a sequence and a uint index.
  ['readonly fn f(n: uint): uint? { return n[0]; }', 'n[0]', 'brackets read a map (`m[key]`) or an element of a list, a buffer or a string (`xs[i]`), but this value is of type uint'],
  ['readonly fn f(xs: List<uint, 3>, i: int): uint? { return xs[i]; }', 'i]; }', 'index of `xs[i]`: expected uint, found int'],
  ['readonly fn f(xs: List<uint, 3>): uint { return xs[0]; }', 'xs[0]', 'return type: `f` is declared to return uint, but this value is of type uint?; the value is optional'],
  ['fungible coin: Token; readonly fn f(): uint? { return coin[0]; }', 'coin[0]', '`coin` is a token, not a value'],
  // Effects: a function that writes is not applied from a readonly function (refused by
  // Clarinet until v0.12, by the type checker since step 12c).
  ['state n: uint = 0; private fn bump(x: uint): uint { n = n + x; return n; } readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(bump); }', 'xs.map(bump)',
    '`xs.map(bump)` writes: `bump` (line 1) writes state variable `n` at line 1, but `f` is declared readonly: a readonly function writes nothing'],
];
function checkRejections() {
  const file = join(temporary, 'Rejected.luc');
  const prefix = 'contract Rejected { ';
  for (const [body, anchor, message] of rejections) {
    writeFileSync(file, prefix + body + ' }\n');
    const result = spawnSync(compiler, [file, '--clarinet', clarinet], { encoding: 'utf8' });
    assert.notEqual(result.status, 0, body);
    assert.equal(result.stdout, '', body);
    assert.ok(result.stderr.includes(message), body + ' → ' + result.stderr);
    if (anchor !== null) {
      const column = prefix.length + body.lastIndexOf(anchor) + 1;
      assert.ok(result.stderr.includes('Rejected.luc:1:' + column + ': error: '), body + ' → ' + result.stderr);
    }
  }
}

// Clarity accepts by their name, in map, filter and fold, only its "simple" native functions.
// Each active function of the registry is tried in (map name …): Clarinet calls it "illegal /
// unresolved function" if and only if the registry does not mark it `callback`; the compiler
// then refuses `clarity::name` with its own message, and accepts it otherwise.
function checkNativeFunctions(sim) {
  const registry = JSON.parse(readFileSync(join(root, 'src', 'primitives.json'), 'utf8'));
  const active = registry.entries.filter(r => r.kind === 'function' && r.introduced_in <= 7 && (r.removed_in === null || 7 < r.removed_in));
  const file = join(temporary, 'Native.luc');
  let accepted = 0;
  active.forEach((entry, i) => {
    const name = entry.clarity_name;
    let message = '';
    try {
      sim.deployContract('native-' + i, `(define-read-only (t) (map ${name} (list u1)))`, { clarityVersion: 7 }, sim.deployer);
    } catch (error) {
      message = String(error.message ?? error);
    }
    const simple = !/illegal \/ unresolved function/.test(message);
    assert.equal(entry.callback === true, simple, `registry \`callback\` of ${name}: Clarinet says "${message.split('\n')[0]}"`);
    writeFileSync(file, 'contract Native { readonly fn f(xs: List<uint, 3>): uint { return xs.map(' + qualified(name) + ').len(); } }\n');
    const built = spawnSync(compiler, [file, '--clarinet', join(temporary, 'clarinet-absent')], { encoding: 'utf8' });
    const refused = built.stderr.includes('`' + name + '` cannot be passed to `map`');
    assert.equal(refused, !simple, name + ': ' + built.stderr);
    if (simple) accepted += 1;
  });
  assert.ok(active.length > 120 && accepted > 30);
  return { total: active.length, accepted };
}

try {
  const { sim, code } = await start();
  checkShape(code);
  const functions = checkInterface(sim);
  const { steps, aborts } = checkBehaviour(sim);
  checkRejections();
  const natives = checkNativeFunctions(sim);
  console.log(`lists: map, filter, fold, as_max_len, brackets, slice, replace_at and chains of concat run in Clarity 7 · ${steps} steps identical to the ` +
    `reference written in Clarity (including ${aborts} VM aborts), ${functions} functions with the same interface · ${rejections.length} refusals ` +
    `at their position · ${natives.accepted} native functions out of ${natives.total} accepted by their name, as Clarinet says`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
