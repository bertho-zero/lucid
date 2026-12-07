import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash, generateKeyPairSync, sign } from 'node:crypto';
import * as secp from '@noble/secp256k1';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl, cvToString } from '@stacks/transactions';

// The primitives that v0.14 writes in Lucid (group B): hashes, conversions, integers,
// principals and `r.ok()` / `r.err()` as value methods (step B1), the bitwise operators and `**`
// (step B2), the roots of the signatures, of Bitcoin and of principals, and `contract.hash`
// (step B3), against real signatures and Bitcoin transactions.
//   1. natives/Natives.luc is compiled (without warning) and its Clarity checked form by form:
//      one primitive per form, the receiver first;
//   2. it is run in simnet next to natives/reference.clar, the same program written by hand:
//      same results, same events, same interface, on each outcome of each primitive (its
//      values, each error code, `none`, the VM aborts);
//   3. each form is refused in Lucid on a receiver of the wrong type, at the position of the
//      receiver, with the message that says what to write.
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-natives-'));
const ABORT = Symbol('abort');
const folder = join(root, 'tests', 'natives');
const run = (binary, args) =>
  execFileSync(binary, args, { cwd: temporary, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });

async function start() {
  run(clarinet, ['new', 'natives']);
  const project = join(temporary, 'natives');
  const target = join(project, 'contracts', 'natives.clar');
  run(compiler, [join(folder, 'Natives.luc'), '--clarinet', clarinet, '--deny-warnings', '-o', target]);
  copyFileSync(join(folder, 'reference.clar'), join(project, 'contracts', 'reference.clar'));
  const manifest = join(project, 'Clarinet.toml');
  writeFileSync(manifest, readFileSync(manifest, 'utf8') + ['natives', 'reference'].map(contract =>
    '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "4.1"\n').join(''));
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, '4.1');
  return { sim, code: readFileSync(target, 'utf8') };
}

function checkShape(code) {
  const compact = code.split(/\s+/).join(' ');
  for (const expected of [
    '{ a: (sha256 b), b: (hash160 b), c: (keccak256 b), d: (sha512 b), e: (sha512/256 b) }',
    '(define-read-only (digest-uint (n uint)) (sha256 n))',
    '(define-read-only (digest-int (i int)) (sha256 i))',
    '(sha256 (sha256 b))',
    '{ le: (buff-to-uint-le b), be: (buff-to-uint-be b), ile: (buff-to-int-le b), ibe: (buff-to-int-be b) }',
    '(define-read-only (signed (n uint)) (to-int n))',
    '(define-read-only (unsigned (i int)) (to-uint i))',
    '{ a: (int-to-ascii n), b: (int-to-ascii i), c: (int-to-utf8 n), d: (int-to-utf8 i) }',
    '(define-read-only (text-of-bool (f bool)) (to-ascii? f))',
    '(define-read-only (text-of-principal (p principal)) (to-ascii? p))',
    '(define-read-only (text-of-bytes (b (buff 8))) (to-ascii? b))',
    '(define-read-only (text-of-utf8 (u (string-utf8 8))) (to-ascii? u))',
    '{ a: (string-to-int? s), b: (string-to-uint? s), c: (string-to-int? u), d: (string-to-uint? u) }',
    '(define-read-only (root (n uint)) (sqrti n))',
    '(define-read-only (logarithm (n uint)) (log2 n))',
    '(define-read-only (standard (p principal)) (is-standard p))',
    '(define-read-only (parts (p principal)) (principal-destruct? p))',
    // `r.ok()`, `r.err()`: a `match` as a value or with a default, the primitives of the error
    // side under `!` and `?? return`, the exit value of the latter behind `asserts!` when it
    // is not inert.
    '(match (outcome n) lucid-ok-0 (some lucid-ok-0) lucid-unused-1 none)',
    '(match (outcome n) lucid-unused-2 none lucid-err-3 (some lucid-err-3))',
    '(match (outcome n) lucid-ok-4 lucid-ok-4 lucid-unused-5 d)',
    '(match (outcome n) lucid-unused-6 d lucid-err-7 lucid-err-7)',
    '(define-read-only (error-forced (n uint)) (unwrap-err-panic (outcome n)))',
    '(unwrap-err! (outcome n) ERR_OK)',
    '(let ((lucid-x-8 (outcome n))) (asserts! (is-err lucid-x-8) (refusal n)) (unwrap-err-panic lucid-x-8))',
    // The operators: a chain of `&`, `|` or `^` as one call, `^` alone as `xor`.
    '{ conj: (bit-and a b c), disj: (bit-or a b c), excl: (xor a b), excls: (bit-xor a b c), inverse: (bit-not a) }',
    '{ left: (bit-shift-left a n), right: (bit-shift-right a n) }',
    'masked: (bit-or (bit-and i -16) 3)',
    '(define-read-only (power (a uint) (n uint)) (pow a n))',
    '(+ (pow a (pow u2 u3)) (pow (pow a u2) u3))',
    '(var-set flags (bit-and (var-get flags) (bit-or m u240)))',
    '(var-set flags (xor (var-get flags) u1))',
    '(var-set flags (bit-shift-left (var-get flags) u2))',
    '(ok (bit-or (traced u1 a) (traced u2 b) (traced u3 c)))',
    // The roots: one call each, the arguments in the order written.
    '(secp256k1-verify digest sig key)',
    '(secp256k1-recover? digest sig)',
    '(secp256k1-decompress? key)',
    '(secp256r1-verify digest sig key)',
    '(ed25519-verify message sig key)',
    '(get-bitcoin-tx-output? raw vout)',
    '(verify-merkle-proof leaf merkle-root index count siblings)',
    '(contract-hash? p)',
    '(principal-construct? version bytes)',
    '(principal-construct? version bytes name)',
    '(principal-of? key)',
  ]) assert.ok(compact.includes(expected), 'expected Clarity: ' + expected);
  assert.doesNotMatch(readFileSync(join(folder, 'Natives.luc'), 'utf8'), /clarity\s*[<{:]/);
}

// Same interface as the program written by hand.
function checkInterface(sim) {
  const of = name => sim.getContractsInterfaces().get(sim.deployer + '.' + name);
  const lucid = of('natives'), reference = of('reference');
  const byName = list => [...list].sort((a, b) => (a.name < b.name ? -1 : 1));
  assert.deepEqual(byName(lucid.functions), byName(reference.functions));
  return lucid.functions.length;
}

// Signatures made here, for the primitives that check them: secp256k1 (r, s and the recovery
// id, a compressed key), P-256 (r and s over the SHA-256 of the message) and Ed25519.
async function vectors() {
  const sha = b => createHash('sha256').update(b).digest();
  const message = Buffer.from('lucid');
  const digest = sha(message);
  const priv = sha(Buffer.from('lucid natives k1'));
  const [compact, recovery] = await secp.sign(digest, priv, { recovered: true, der: false });
  const k1 = {
    digest,
    sig: Buffer.concat([Buffer.from(compact), Buffer.from([recovery])]),
    key: Buffer.from(secp.getPublicKey(priv, true)),
    full: Buffer.from(secp.getPublicKey(priv, false)),
  };
  const p256 = generateKeyPairSync('ec', { namedCurve: 'P-256' });
  const point = p256.publicKey.export({ format: 'jwk' });
  const y = Buffer.from(point.y, 'base64url');
  const r1 = {
    sig: sign('sha256', message, { key: p256.privateKey, dsaEncoding: 'ieee-p1363' }),
    key: Buffer.concat([Buffer.from([y[31] % 2 ? 3 : 2]), Buffer.from(point.x, 'base64url')]),
  };
  const ed25519 = generateKeyPairSync('ed25519');
  const ed = {
    sig: sign(null, message, ed25519.privateKey),
    key: Buffer.from(ed25519.publicKey.export({ format: 'jwk' }).x, 'base64url'),
  };
  return { message, sha, k1, r1, ed };
}

function checkBehaviour(sim, { message, sha, k1, r1, ed }) {
  const alice = sim.getAccounts().get('wallet_1');
  const contract = sim.deployer + '.natives';
  const mainnet = 'SP3X6QWWETNBZWGBK6DRGTR1KX50S74D3433WDGJY';
  const kebab = name => name.replace(/_/g, '-');
  let steps = 0, aborts = 0;
  const play = (kind, name, args, expected) => {
    const outcomes = ['reference', 'natives'].map(target => {
      try {
        const receipt = kind === 'read'
          ? sim.callReadOnlyFn(target, kebab(name), args, alice)
          : sim.callPublicFn(target, kebab(name), args, alice);
        const printed = receipt.events.filter(e => e.event === 'print_event').map(e => cvToString(e.data.value));
        return { result: cvToString(receipt.result), printed };
      } catch (error) {
        return { abort: String(error.message ?? error).split('\n')[0] };
      }
    });
    const [reference, lucid] = outcomes;
    steps += 1;
    // An abort of the VM: the transaction stops on both sides, without a result.
    if (expected === ABORT) {
      aborts += 1;
      assert.notEqual(lucid.abort, undefined, name + ' does not abort: ' + lucid.result);
      assert.notEqual(reference.abort, undefined, name + ' (reference) does not abort: ' + reference.result);
      return lucid;
    }
    assert.equal(lucid.abort, undefined, name + ': ' + lucid.abort);
    if (expected instanceof RegExp) assert.match(lucid.result, expected, name);
    else assert.equal(lucid.result, expected, name + '(' + args.map(cvToString).join(', ') + ')');
    assert.deepEqual(lucid, reference, name + ': differs from the reference');
    return lucid;
  };
  const read = (name, args, expected) => play('read', name, args, expected);
  const call = (name, args, expected) => play('call', name, args, expected);
  const sha256 = bytes => '0x' + createHash('sha256').update(bytes).digest('hex');
  const le16 = n => { const b = Buffer.alloc(16); let v = BigInt.asUintN(128, BigInt(n)); for (let i = 0; i < 16; i++) { b[i] = Number(v & 255n); v >>= 8n; } return b; };

  // Hashes: of a buffer; of an integer, its 16-byte little-endian form, `1` and `1u` alike.
  const hello = Buffer.from('hello');
  const digests = read('digests', [Cl.buffer(hello)], /^\(tuple /).result;
  assert.ok(digests.includes('(a ' + sha256(hello) + ')'), digests);
  assert.ok(digests.includes('(e 0x'), digests);
  read('digests', [Cl.bufferFromHex('')], /^\(tuple /);
  read('digest_uint', [Cl.uint(1)], sha256(le16(1)));
  read('digest_int', [Cl.int(1)], sha256(le16(1)));
  read('digest_int', [Cl.int(-1)], sha256(le16(-1)));
  read('double_sha', [Cl.buffer(hello)], sha256(Buffer.from(sha256(hello).slice(2), 'hex')));

  // Buffers to integers: empty, two bytes, sixteen bytes of 0xff (-1 as an int).
  read('from_bytes', [Cl.bufferFromHex('')], '(tuple (be u0) (ibe 0) (ile 0) (le u0))');
  read('from_bytes', [Cl.bufferFromHex('0102')], '(tuple (be u258) (ibe 258) (ile 513) (le u513))');
  read('from_bytes', [Cl.bufferFromHex('ff'.repeat(16))],
    '(tuple (be u340282366920938463463374607431768211455) (ibe -1) (ile -1) (le u340282366920938463463374607431768211455))');

  // uint and int: the VM aborts out of range.
  read('signed', [Cl.uint(5)], '5');
  read('signed', [Cl.uint(2n ** 127n - 1n)], '170141183460469231731687303715884105727');
  read('signed', [Cl.uint(2n ** 127n)], ABORT);
  read('unsigned', [Cl.int(0)], 'u0');
  read('unsigned', [Cl.int(-1)], ABORT);

  // The text of a value: the digits of a number (never `u5`), `to-ascii?` for the others.
  read('digits', [Cl.uint(5), Cl.int(-5)], '(tuple (a "5") (b "-5") (c u"5") (d u"-5"))');
  read('text_of_bool', [Cl.bool(true)], '(ok "true")');
  read('text_of_principal', [Cl.principal(alice)], '(ok "' + alice + '")');
  read('text_of_principal', [Cl.principal(contract)], '(ok "' + contract + '")');
  read('text_of_bytes', [Cl.buffer(hello)], '(ok "0x68656c6c6f")');
  read('text_of_utf8', [Cl.stringUtf8('abc')], '(ok "abc")');
  read('text_of_utf8', [Cl.stringUtf8('é')], '(err u1)');

  // Strings to numbers: none when the text is not one.
  read('parsed', [Cl.stringAscii('-12'), Cl.stringUtf8('42')], '(tuple (a (some -12)) (b none) (c (some 42)) (d (some u42)))');
  read('parsed', [Cl.stringAscii('x1'), Cl.stringUtf8('')], '(tuple (a none) (b none) (c none) (d none))');

  // Square root and logarithm: the floor; aborts below their domain.
  read('root', [Cl.uint(0)], 'u0');
  read('root', [Cl.uint(11)], 'u3');
  read('root_int', [Cl.int(1000000)], '1000');
  read('root_int', [Cl.int(-1)], ABORT);
  read('logarithm', [Cl.uint(8)], 'u3');
  read('logarithm', [Cl.uint(1000)], 'u9');
  read('logarithm', [Cl.uint(0)], ABORT);
  read('logarithm_int', [Cl.int(-8)], ABORT);

  // Principals: the network of the simnet is a testnet.
  read('standard', [Cl.principal(alice)], 'true');
  read('standard', [Cl.principal(contract)], 'true');
  read('standard', [Cl.principal(mainnet)], 'false');
  read('parts', [Cl.principal(alice)], /^\(ok \(tuple \(hash-bytes 0x[0-9a-f]{40}\) \(name none\) \(version 0x1a\)\)\)$/);
  read('parts', [Cl.principal(contract)], /^\(ok \(tuple \(hash-bytes 0x[0-9a-f]{40}\) \(name \(some "natives"\)\) \(version 0x1a\)\)\)$/);
  read('parts', [Cl.principal(mainnet)], '(err (tuple (hash-bytes 0xfa6bf38ed557fe417333710d6033e9419391a320) (name none) (version 0x16)))');

  // r.ok(), r.err(): either side; a default for the other; `!` aborts on ok(…).
  read('value_of', [Cl.uint(3)], '(some u3)');
  read('value_of', [Cl.uint(12)], 'none');
  read('error_of', [Cl.uint(3)], 'none');
  read('error_of', [Cl.uint(12)], '(some u12)');
  read('value_or', [Cl.uint(3), Cl.uint(7)], 'u3');
  read('value_or', [Cl.uint(12), Cl.uint(7)], 'u7');
  read('error_or', [Cl.uint(3), Cl.uint(7)], 'u7');
  read('error_or', [Cl.uint(12), Cl.uint(7)], 'u12');
  read('error_forced', [Cl.uint(12)], 'u12');
  read('error_forced', [Cl.uint(3)], ABORT);
  read('error_or_exit', [Cl.uint(12)], '(ok u13)');
  read('error_or_exit', [Cl.uint(3)], '(err u100)');
  // `?? return` evaluates its exit value only on ok(…): no `refused` event on err(…).
  assert.deepEqual(call('error_or_refusal', [Cl.uint(12)], '(ok u12)').printed, ['(tuple (error u12))']);
  call('error_or_refusal', [Cl.uint(3)], '(err u3)');

  // Bitwise operators: 12 = 0b1100, 10 = 0b1010, 6 = 0b0110.
  read('bits', [Cl.uint(12), Cl.uint(10), Cl.uint(6)],
    '(tuple (conj u0) (disj u14) (excl u6) (excls u0) (inverse u340282366920938463463374607431768211443))');
  read('bits', [Cl.uint(0), Cl.uint(0), Cl.uint(0)], '(tuple (conj u0) (disj u0) (excl u0) (excls u0) (inverse u340282366920938463463374607431768211455))');
  // Shifts: the amount modulo 128, the bits that overflow dropped.
  read('shifts', [Cl.uint(3), Cl.uint(4)], '(tuple (left u48) (right u0))');
  read('shifts', [Cl.uint(1), Cl.uint(129)], '(tuple (left u2) (right u0))');
  read('shifts', [Cl.uint(3), Cl.uint(127)], '(tuple (left u170141183460469231731687303715884105728) (right u0))');
  read('signed_bits', [Cl.int(-8), Cl.uint(1)], '(tuple (inverse 7) (left -16) (masked -13) (right -4))');
  read('signed_bits', [Cl.int(1), Cl.uint(127)], '(tuple (inverse -2) (left -170141183460469231731687303715884105728) (masked 3) (right 0))');
  // Powers: 0 ** 0 is 1, bases 0 and 1 never abort; an overflow or a negative exponent aborts.
  read('power', [Cl.uint(2), Cl.uint(10)], 'u1024');
  read('power', [Cl.uint(0), Cl.uint(0)], 'u1');
  read('power', [Cl.uint(1), Cl.uint(4294967296)], 'u1');
  read('power', [Cl.uint(2), Cl.uint(128)], ABORT);
  read('power_int', [Cl.int(-2), Cl.int(127)], '-170141183460469231731687303715884105728');
  read('power_int', [Cl.int(2), Cl.int(127)], ABORT);
  read('power_int', [Cl.int(1), Cl.int(-5)], '1');
  read('power_int', [Cl.int(2), Cl.int(-1)], ABORT);
  read('tower', [Cl.uint(2)], 'u320');
  // Compound assignments: (((0 | 5) & 245) ^ 1) << 2 >> 1 = 8.
  call('mix', [Cl.uint(5)], '(ok u8)');
  // A chain of `|`: its operands printed in the order written.
  assert.deepEqual(call('chained', [Cl.uint(1), Cl.uint(2), Cl.uint(4)], '(ok u7)').printed, ['u1', 'u2', 'u3']);

  // secp256k1: a signature, the key it recovers, a decompressed key; the failures.
  const hex = b => '0x' + Buffer.from(b).toString('hex');
  const zeros = n => Buffer.alloc(n);
  read('k1_verify', [Cl.buffer(k1.digest), Cl.buffer(k1.sig), Cl.buffer(k1.key)], 'true');
  read('k1_verify', [Cl.buffer(sha(Buffer.from('other'))), Cl.buffer(k1.sig), Cl.buffer(k1.key)], 'false');
  read('k1_verify', [Cl.buffer(k1.digest), Cl.buffer(k1.sig.subarray(0, 64)), Cl.buffer(k1.key)], 'true');
  read('k1_recover', [Cl.buffer(k1.digest), Cl.buffer(k1.sig)], '(ok ' + hex(k1.key) + ')');
  // A signature from which no key can be recovered (err u1), a recovery id out of 0 to 3 (err u2).
  const unrecoverable = Buffer.concat([zeros(64), Buffer.from([0])]);
  read('k1_recover', [Cl.buffer(k1.digest), Cl.buffer(unrecoverable)], '(err u1)');
  read('k1_recover', [Cl.buffer(k1.digest), Cl.buffer(Buffer.concat([k1.sig.subarray(0, 64), Buffer.from([7])]))], '(err u2)');
  read('k1_decompress', [Cl.buffer(k1.key)], '(ok ' + hex(k1.full) + ')');
  read('k1_decompress', [Cl.buffer(zeros(33))], '(err u1)');
  // P-256 over the digest of the message, and Ed25519 over the message itself.
  read('r1_verify', [Cl.buffer(sha(message)), Cl.buffer(r1.sig), Cl.buffer(r1.key)], 'true');
  read('r1_verify', [Cl.buffer(sha(Buffer.from('other'))), Cl.buffer(r1.sig), Cl.buffer(r1.key)], 'false');
  read('ed_verify', [Cl.buffer(message), Cl.buffer(ed.sig), Cl.buffer(ed.key)], 'true');
  read('ed_verify', [Cl.buffer(Buffer.from('other')), Cl.buffer(ed.sig), Cl.buffer(ed.key)], 'false');

  // Bitcoin: the coinbase of the genesis block, its only output and its txid; a merkle proof.
  const genesis = Buffer.from('01000000010000000000000000000000000000000000000000000000000000000000000000ffffffff4d04ffff001d0104455468652054696d65732030332f4a616e2f32303039204368616e63656c6c6f72206f6e206272696e6b206f66207365636f6e64206261696c6f757420666f722062616e6b73ffffffff0100f2052a01000000434104678afdb0fe5548271967f1a67130b7105cd6a828e03909a67962e0ea1f61deb649f6bc3f4cef38c4f35504e51ec112de5c384df7ba0b8d578a4c702b6bf11d5fac00000000', 'hex');
  const txid = '0x3ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a';
  read('output', [Cl.buffer(genesis), Cl.uint(0)],
    '(ok (tuple (amount u5000000000) (script 0x4104678afdb0fe5548271967f1a67130b7105cd6a828e03909a67962e0ea1f61deb649f6bc3f4cef38c4f35504e51ec112de5c384df7ba0b8d578a4c702b6bf11d5fac) (txid ' + txid + ')))');
  read('output', [Cl.bufferFromHex('00'), Cl.uint(0)], '(err u1)');
  read('output', [Cl.buffer(genesis), Cl.uint(1)], '(err u2)');
  // An output whose script holds 1,025 bytes, over the cap of 1,024.
  const large = Buffer.concat([
    Buffer.from('01000000' + '01' + '00'.repeat(32) + 'ffffffff' + '00' + 'ffffffff' + '01' + '00'.repeat(8) + 'fd0104', 'hex'),
    zeros(1025), zeros(4)]);
  read('output', [Cl.buffer(large), Cl.uint(0)], '(err u3)');
  const leaf = Buffer.from(txid.slice(2), 'hex');
  const none = Cl.list([]);
  read('proven', [Cl.buffer(leaf), Cl.buffer(leaf), Cl.uint(0), Cl.uint(1), none], 'true');
  read('proven', [Cl.buffer(leaf), Cl.buffer(leaf), Cl.uint(1), Cl.uint(1), none], 'false');
  const other = sha(Buffer.from('second'));
  const root = sha(sha(Buffer.concat([leaf, other])));
  read('proven', [Cl.buffer(leaf), Cl.buffer(root), Cl.uint(0), Cl.uint(2), Cl.list([Cl.buffer(other)])], 'true');
  read('proven', [Cl.buffer(other), Cl.buffer(root), Cl.uint(1), Cl.uint(2), Cl.list([Cl.buffer(leaf)])], 'true');
  read('proven', [Cl.buffer(other), Cl.buffer(root), Cl.uint(0), Cl.uint(2), Cl.list([Cl.buffer(leaf)])], 'false');

  // The code hash of a contract; a standard principal, a contract that does not exist.
  read('code_hash', [Cl.principal(contract)], /^\(ok 0x[0-9a-f]{64}\)$/);
  read('code_hash', [Cl.principal(alice)], '(err u1)');
  read('code_hash', [Cl.principal(sim.deployer + '.absent')], '(err u2)');

  // Principals: built from a version and a hash, of the network or not, with a name; the
  // principal of a public key.
  const parts = read('parts', [Cl.principal(alice)], /^\(ok /).result;
  const bytes = Buffer.from(/hash-bytes 0x([0-9a-f]{40})/.exec(parts)[1], 'hex');
  read('built', [Cl.bufferFromHex('1a'), Cl.buffer(bytes)], '(ok ' + alice + ')');
  read('built', [Cl.bufferFromHex('16'), Cl.buffer(bytes)], /^\(err \(tuple \(error_code u0\) \(value \(some SP[0-9A-Z]+\)\)\)\)$/);
  read('built', [Cl.bufferFromHex('20'), Cl.buffer(bytes)], '(err (tuple (error_code u1) (value none)))');
  read('built', [Cl.bufferFromHex('1a'), Cl.buffer(bytes.subarray(0, 19))], '(err (tuple (error_code u1) (value none)))');
  read('built_contract', [Cl.bufferFromHex('1a'), Cl.buffer(bytes), Cl.stringAscii('vault')], '(ok ' + alice + '.vault)');
  read('built_contract', [Cl.bufferFromHex('1a'), Cl.buffer(bytes), Cl.stringAscii('')], /^\(err \(tuple \(error_code u2\)/);
  read('owner_of_key', [Cl.buffer(k1.key)], /^\(ok ST[0-9A-Z]+\)$/);
  read('owner_of_key', [Cl.buffer(zeros(33))], '(err u1)');
  return { steps, aborts };
}

// Contract body, text the diagnostic must point at, message.
const rejections = [
  ['readonly fn f(p: principal): Buff<32> { return p.sha256(); }', 'p.sha256',
    '`.sha256()` applies to a buffer, an int or a uint, found principal; a principal is hashed through its encoding: `to_consensus_buff(p)!.sha256()`'],
  ['readonly fn f(s: Ascii<4>): Buff<20> { return s.hash160(); }', 's.hash160', '`.hash160()` applies to a buffer, an int or a uint, found Ascii<4>'],
  ['readonly fn f(b: Buff<32>): uint { return b.to_uint_le(); }', 'b.to_uint_le',
    '`.to_uint_le()` applies to a buffer of at most 16 bytes, found Buff<32>; the maximum length of the value (32) exceeds the declared bound (16). To return to the declared bound: `.as_max_len(16)`'],
  ['readonly fn f(n: uint): int { return n.to_int_be(); }', 'n.to_int_be', '`.to_int_be()` applies to a buffer of at most 16 bytes, found uint'],
  ['readonly fn f(i: int): int { return i.to_int(); }', 'i.to_int', '`.to_int()` applies to a uint, found int: it is already an int'],
  ['readonly fn f(s: Ascii<8>): int { return s.to_int(); }', 's.to_int', '`.to_int()` applies to a uint, found Ascii<8>; to read a number from a string: `s.parse_int()`'],
  ['readonly fn f(n: uint): uint { return n.to_uint(); }', 'n.to_uint', '`.to_uint()` applies to an int, found uint: it is already a uint'],
  ['readonly fn f(n: int): uint? { return n.parse_uint(); }', 'n.parse_uint', '`.parse_uint()` applies to a string (Ascii or Utf8), found int; to convert an int: `n.to_uint()`'],
  ['readonly fn f(s: Ascii<4>): Result<Ascii<4>, uint> { return s.to_ascii(); }', 's.to_ascii',
    '`.to_ascii()` applies to an int, a uint, a bool, a principal, a buffer or a Utf8 string, found Ascii<4>: it is already an Ascii string'],
  ['readonly fn f(x: List<uint, 2>): Result<Ascii<9>, uint> { return x.to_ascii(); }', 'x.to_ascii',
    '`.to_ascii()` applies to an int, a uint, a bool, a principal, a buffer or a Utf8 string, found List<uint, 2>'],
  ['readonly fn f(s: Utf8<4>): Utf8<40> { return s.to_utf8(); }', 's.to_utf8', '`.to_utf8()` applies to an int or a uint, found Utf8<4>: it is already a Utf8 string'],
  ['readonly fn f(b: Buff<2>): uint { return b.sqrt(); }', 'b.sqrt', '`.sqrt()` applies to an int or a uint, found Buff<2>'],
  ['readonly fn f(flag: bool): bool { return flag.log2(); }', 'flag.log2', '`.log2()` applies to an int or a uint, found bool'],
  ['readonly fn f(b: Buff<20>): bool { return b.is_standard(); }', 'b.is_standard', '`.is_standard()` applies to a principal, found Buff<20>'],
  ['readonly fn f(n: uint): bool { return n.destruct().is_ok(); }', 'n.destruct', '`.destruct()` applies to a principal, found uint'],
  // The type of a receiver that the compiler does not know: no guess between two primitives.
  ['clarity { (define-read-only (g) u1) } readonly fn f(): Ascii<40> { return g().to_ascii(); }', 'g().to_ascii',
    '`.to_ascii()`: the type of this value is not known to the compiler'],
  // r.ok(), r.err(): a Result, the types the `match` needs, the shorter forms.
  ['readonly fn f(o: uint?): uint? { return o.ok(); }', 'o.ok', '`.ok()` applies to a Result, found uint?; an optional value is read with `??`, `?`, `!` or `match`'],
  ['private fn g(): Result<uint, uint> { return ok(1u); } readonly fn f(): uint? { return g().ok(); }', 'g().ok',
    '`.ok()` on a value of type Result<uint, _>: it is always `ok(…)`, the type of its error is undetermined and Clarity cannot type the `match` that `.ok()` is written with; extract the value with `!`'],
  ['private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): uint { return g().err() ?? 0u; }', 'g().err',
    'it is always `err(…)`, the type of its value is undetermined and Clarity cannot type the `match` that `.err()` is written with; extract the error with `g().err()!`'],
  ['private fn g(): Result<uint, uint> { return ok(1u); } readonly fn f(): uint { return g().err()!; }', 'g().err',
    '`.err()` on a value of type Result<uint, _>: it is always `ok(…)`, there is no error to read'],
  ['private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): uint { return g().ok()!; }', 'g().ok()!',
    '`g().ok()!` is `g()!`: `!` already reads the value of a Result. Write `g()!`'],
  ['private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): Result<uint, uint> { let v = g().ok() ?? return err(2u); return ok(v); }', 'g().ok() ??',
    '`g().ok() ?? return err(2u)` is `g() ?? return err(2u)`: `?? return` already reads the value of a Result. Write `g() ?? return err(2u)`'],
  ['readonly fn f(r: Result<uint, uint>): uint? { return r.ok(1u); }', 'ok(1u)', '`ok()` expects 0 arguments, found 1'],
  ['readonly fn f(t: { `ok`: uint }): uint { return t.ok; }', 'ok; }', '`.ok` is the method `.ok()` of a Result: a field named `ok` is written between backticks, x.`ok`'],
  // The operators: integers, a uint amount below 128, no unary operand left of `**`.
  ['readonly fn f(p: bool, q: bool): bool { return p & q; }', 'p & q', '`&` expects integers (int or uint), found bool; for booleans, `&&`'],
  ['readonly fn f(p: bool, q: bool): bool { return p ^ q; }', 'p ^ q', '`^` expects integers (int or uint), found bool; for booleans, `!=`, their exclusive or'],
  ['readonly fn f(x: uint, y: int): uint { return x | y; }', 'y; }', '`|` expects operands of the same type: uint on one side, int here; convert with `y.to_uint()`'],
  ['readonly fn f(flag: bool): bool { return ~flag; }', 'flag; }', '`~` expects an integer (int or uint), found bool; for the negation of a bool, `!`'],
  ['readonly fn f(x: uint): bool { return !x; }', 'x; }', '`!` expects a bool, found uint; compare explicitly, for example `x > 0u`; for the bitwise not of an integer, `~x`'],
  ['readonly fn f(x: uint, n: int): uint { return x << n; }', 'n; }', 'shift amount of `<<`: expected uint, found int; convert with `n.to_uint()`'],
  ['readonly fn f(x: uint): uint { return x >> 130; }', '130', 'shift by 130: Clarity takes the amount modulo 128, so `x >> 130` is `x >> 2`; write an amount below 128'],
  ['readonly fn f(x: int): int { return -x ** 2; }', '-x', '`-x ** 2` is ambiguous: write `(-x) ** 2` or `-(x ** 2)`'],
  ['readonly fn f(x: uint): uint { return x ** -1; }', '-1', '`**` with a negative exponent: Clarity aborts the transaction (an integer power has no fraction), unless the base is 0 or 1'],
  ['readonly fn f(x: int, n: uint): int { return x ** n; }', 'n; }', '`**` expects operands of the same type: int on one side, uint here; convert with `n.to_int()`'],
  ['const MAX = 2 ** 127;', '2 ** 127', '`2 ** 127` overflows an int (at most 2^127 - 1): Clarity aborts the transaction (the deployment, in a constant); for a uint, annotate the declaration (`: uint`) or write the suffix `u`'],
  ['state s: int = 0; public fn f(n: int): Result<bool, uint> { s <<= n; return ok(true); }', 'n; return', 'shift amount of `s <<= …`: expected uint, found int'],
  // The roots: the arguments of each member, its arity, its members, a root as a name.
  ['readonly fn f(d: Buff<32>, s: Buff<66>, k: Buff<33>): bool { return secp256k1.verify(d, s, k); }', 's, k);',
    'argument of `secp256k1.verify`: expected Buff<65>, found Buff<66>; the maximum length of the value (66) exceeds the declared bound (65)'],
  ['readonly fn f(d: Buff<32>, s: Buff<65>): bool { return secp256k1.verify(d, s); }', 'verify(d, s)',
    '`secp256k1.verify` expects 3 arguments (message_hash, signature, public_key), found 2'],
  ['readonly fn f(d: Buff<32>): bool { return secp256k1.sign(d); }', 'sign(d)',
    '`secp256k1.sign` does not exist; available: secp256k1.verify(message_hash, signature, public_key), secp256k1.recover(message_hash, signature), secp256k1.decompress(public_key)'],
  ['readonly fn f(v: Buff<1>): bool { return principal.construct(v).is_ok(); }', 'construct(v)',
    '`principal.construct` expects 2 or 3 arguments (version, hash_bytes[, name]), found 1'],
  ['readonly fn f(n: uint): bool { return contract.hash(n).is_ok(); }', 'n).is_ok', 'argument of `contract.hash`: expected principal, found uint'],
  ['readonly fn f(raw: Buff<4>): uint { return bitcoin.tx_output(raw, -1).is_ok(); }', '-1)', 'argument of `bitcoin.tx_output`: expected uint, found int'],
  ['readonly fn f(bitcoin: uint): uint { return bitcoin; }', 'bitcoin: uint',
    '`bitcoin` is a reserved root of Lucid (bitcoin.tx_output(tx_bytes, vout), bitcoin.verify_merkle_proof(leaf_hash, root_hash, tx_index, tx_count, sibling_hashes)), not a name. To publish `bitcoin`, write @name("bitcoin") before the parameter'],
  ['readonly fn f(): uint { let ed25519 = 1u; return ed25519; }', 'ed25519 = 1u', '`ed25519` is a reserved root of Lucid (ed25519.verify(message, signature, public_key)); rename the binding'],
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
    const column = prefix.length + body.lastIndexOf(anchor) + 1;
    assert.ok(result.stderr.includes('Rejected.luc:1:' + column + ': error: '), body + ' → ' + result.stderr);
  }
}

try {
  const { sim, code } = await start();
  checkShape(code);
  const functions = checkInterface(sim);
  const { steps, aborts } = checkBehaviour(sim, await vectors());
  checkRejections();
  console.log(`natives: hashes, conversions, integers, principals, r.ok(), r.err(), the bitwise operators, **, the signatures, Bitcoin and principals run in Clarity 7 · ${steps} steps identical to the ` +
    `reference written in Clarity (including ${aborts} VM aborts), ${functions} functions with the same interface · ${rejections.length} refusals at their position`);
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
