// Doc comments in the published Clarity (v0.13, step 13d-4).
//
//   1. emission/ClarityCoin.luc, the example Clarity Coin documented, compiled with
//      --doc-comments none, summary and full: `none` gives examples/clarity/clarity-coin.clar byte
//      for byte, `summary` and `full` the two files of emission/.
//   2. The three contracts deployed in simnet run the 17 SIP-010 scenarios of tests/costs.mjs:
//      the same results, events and balances; each call costs one runtime unit and one byte of
//      read_length more per byte of comment, for each contract it loads. The measures are
//      printed, and docs/documentation.md gives them.
//   3. A trait whose methods are documented, a constant imported with its doc, links, parameters
//      and a private function, in each mode, validated by Clarinet.
//   4. What cannot be published, at its position: a character outside printable ASCII, a
//      directive of Clarinet (`#[`, `@format-ignore`), in the source and in an imported file;
//      only the lines that the mode publishes count.
//   5. A project: `doc_comments` in lucid.json, `lucidc build --check`, a wrong value, and
//      `--doc-comments`, refused by `lucidc build`.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-emission-'));
const traitName = 'sip-010-trait-ft-standard';
const traitId = 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.' + traitName;
const traitDep = traitId + '=' + join(root, 'examples', 'standards', traitName + '.clar');
const run = (args, cwd = temporary) => spawnSync(compiler, [...args, '--clarinet', clarinet], {encoding: 'utf8', cwd});
const MODES = ['none', 'summary', 'full'];

// The Clarity of the documented Clarity Coin in a mode.
function coin(mode) {
  const out = join(temporary, `clarity-coin.${mode}.clar`);
  const built = run([join(here, 'emission', 'ClarityCoin.luc'), '--contract-name', 'clarity-coin', '--dep', traitDep,
    '--doc-comments', mode, '--deny-warnings', '-o', out]);
  assert.equal(built.status, 0, mode + ': ' + built.stderr);
  assert.equal(built.stderr, '', mode);
  return readFileSync(out, 'utf8');
}

// A simnet holding the Clarity Coin `source` and a contract that calls it.
async function simnet(mode, source) {
  const name = 'coin-' + mode;
  execFileSync(clarinet, ['new', name], {cwd: temporary, stdio: 'pipe'});
  const dir = join(temporary, name);
  const manifest = join(dir, 'Clarinet.toml');
  const requirements = join(dir, '.cache', 'requirements');
  mkdirSync(requirements, {recursive: true});
  for (const ext of ['clar', 'json']) {
    copyFileSync(join(root, 'examples', 'standards', traitName + '.' + ext), join(requirements, traitId + '.' + ext));
  }
  writeFileSync(join(dir, 'contracts', 'clarity-coin.clar'), source);
  writeFileSync(join(dir, 'contracts', 'relay.clar'), `(define-constant controller tx-sender)
(define-public (pay (beneficiary principal))
  (begin (asserts! (is-eq tx-sender controller) (err u199))
    (contract-call? .clarity-coin transfer u1 current-contract beneficiary none)))`);
  let config = readFileSync(manifest, 'utf8') + '\n[[project.requirements]]\ncontract_id = "' + traitId + '"\n';
  for (const contract of ['clarity-coin', 'relay']) {
    config += '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "4.1"\n';
  }
  writeFileSync(manifest, config);
  return initSimnet(manifest, true, {trackCosts: true, trackCoverage: false});
}

// The 17 scenarios of tests/costs.mjs: getters, mint, transfers and their refusals, a transfer
// through another contract.
function scenarios(vm) {
  const owner = vm.deployer, alice = vm.getAccounts().get('wallet_1'), bob = vm.getAccounts().get('wallet_2');
  const relay = owner + '.relay';
  const address = Cl.principal, u = Cl.uint, yes = Cl.ok(Cl.bool(true)), error = n => Cl.error(u(n));
  const memo = Cl.some(Cl.buffer(Uint8Array.from({length: 34}, (_, i) => i)));
  const calls = [];
  const add = (label, method, args, sender, expected, contract = 'clarity-coin') => calls.push({label, method, args, sender, expected, contract});
  for (const [name, value] of [['get-name', Cl.stringAscii('Clarity Coin')], ['get-symbol', Cl.stringAscii('CC')],
    ['get-decimals', u(6)], ['get-token-uri', Cl.some(Cl.stringUtf8('https://hiro.so'))], ['get-total-supply', u(0)]]) {
    add(name, name, [], owner, Cl.ok(value));
  }
  add('get-balance', 'get-balance', [address(alice)], owner, Cl.ok(u(0)));
  add('mint-denied', 'mint', [u(10), address(alice)], bob, error(100));
  add('mint', 'mint', [u(100), address(alice)], owner, yes);
  const transfer = (label, amount, from, to, signer, note, expected) => add(label, 'transfer', [u(amount), address(from), address(to), note], signer, expected);
  transfer('transfer-no-memo', 10, alice, bob, alice, Cl.none(), yes);
  transfer('transfer-memo-34', 12, alice, bob, alice, memo, yes);
  transfer('transfer-memo-empty', 1, alice, bob, alice, Cl.some(Cl.buffer(new Uint8Array())), yes);
  transfer('transfer-denied', 1, alice, bob, bob, memo, error(101));
  transfer('transfer-low-balance', 101, alice, bob, alice, memo, error(1));
  transfer('transfer-self', 1, alice, alice, alice, Cl.none(), error(2));
  transfer('transfer-zero', 0, alice, bob, alice, memo, error(3));
  transfer('transfer-to-contract', 3, alice, relay, alice, Cl.none(), yes);
  add('transfer-via-relay', 'pay', [address(bob)], owner, yes, 'relay');
  return calls;
}

try {
  // 1. The three modes of the documented Clarity Coin.
  const sources = Object.fromEntries(MODES.map(mode => [mode, coin(mode)]));
  assert.equal(sources.none, readFileSync(join(root, 'examples', 'clarity', 'clarity-coin.clar'), 'utf8'),
    'mode none: the Clarity of the example, byte for byte');
  for (const mode of ['summary', 'full']) {
    assert.equal(sources[mode], readFileSync(join(here, 'emission', `clarity-coin.${mode}.clar`), 'utf8'), mode);
  }
  // Without --doc-comments, the mode none.
  const plain = run([join(here, 'emission', 'ClarityCoin.luc'), '--contract-name', 'clarity-coin', '--dep', traitDep]);
  assert.equal(plain.status, 0, plain.stderr);
  assert.equal(plain.stdout, sources.none);
  const bytes = Object.fromEntries(MODES.map(mode => [mode, Buffer.byteLength(sources[mode])]));

  // 2. The same behaviour in simnet; each byte of comment costs one runtime unit and one byte of
  // read_length for each contract a call loads.
  const vms = {};
  for (const mode of MODES) vms[mode] = await simnet(mode, sources[mode]);
  const costs = {summary: [], full: []};
  const measured = [];
  for (const {label, method, args, sender, expected, contract} of scenarios(vms.none)) {
    const invoke = vm => method.startsWith('get-') ? vm.callReadOnlyFn(contract, method, args, sender)
                                                   : vm.callPublicFn(contract, method, args, sender);
    const results = Object.fromEntries(MODES.map(mode => [mode, invoke(vms[mode])]));
    assert.deepEqual(results.none.result, expected, label);
    const row = {scenario: label};
    for (const mode of MODES) {
      assert.deepEqual(results[mode].result, results.none.result, `${label} (${mode})`);
      assert.deepEqual(results[mode].events, results.none.events, `${label} (${mode})`);
      row[mode] = results[mode].costs.total;
    }
    // The relay loads itself and Clarity Coin; a direct call, Clarity Coin.
    for (const mode of ['summary', 'full']) {
      const extra = bytes[mode] - bytes.none;
      assert.equal(row[mode].runtime - row.none.runtime, extra, `${label}: runtime in ${mode}`);
      assert.equal(row[mode].readLength - row.none.readLength, extra, `${label}: read_length in ${mode}`);
      for (const dimension of ['writeLength', 'writeCount', 'readCount']) {
        assert.equal(row[mode][dimension], row.none[dimension], `${label}: ${dimension} in ${mode}`);
      }
      costs[mode].push(row[mode].runtime / row.none.runtime - 1);
    }
    measured.push(row);
  }
  for (const mode of ['summary', 'full']) {
    assert.deepEqual(vms[mode].getAssetsMap(), vms.none.getAssetsMap(), mode);
  }
  const transferRow = measured.find(r => r.scenario === 'transfer-no-memo');
  const percent = x => (100 * x).toFixed(1) + ' %';
  const describe = mode => `${mode}: ${bytes[mode]} bytes (+${bytes[mode] - bytes.none}), transfer ${transferRow[mode].runtime} runtime ` +
    `units (+${percent(transferRow[mode].runtime / transferRow.none.runtime - 1)}), ` +
    `+${percent(Math.min(...costs[mode]))} to +${percent(Math.max(...costs[mode]))} on the 17 calls`;
  if (process.argv[2]) writeFileSync(resolve(process.argv[2]), JSON.stringify({bytes, measured}, null, 2) + '\n');

  // 3. A trait whose methods are documented, a constant imported with its doc, links,
  // parameters and a private function.
  const market = join(temporary, 'market');
  mkdirSync(join(market, 'types'), {recursive: true});
  writeFileSync(join(market, 'types', 'Errors.luc'), `const BASE = 4000u;
/// The price of a listing is zero; see [BASE].
const ERR_ZERO_PRICE = err(BASE + 1u);
/// The price is outside the accepted range.
const ERR_OUT_OF_RANGE = err(BASE + 2u);
`);
  const marketSource = `import { ERR_ZERO_PRICE, ERR_OUT_OF_RANGE as ERR_RANGE } from "./types/Errors.luc";

/// A market of tokens.
contract Market {
    /// A listing.
    struct Listing {
        /// The price, in µSTX: a struct publishes nothing.
        price_per_unit: uint,
        seller: principal,
    }

    /// The [Listing]s, by token.
    map listings: Map<uint, Listing>;

    /// A source of prices.
    interface price_feed {
        /// Returns the last price of [asset].
        ///
        /// @param asset Contract of the asset.
        fn price_of(asset: principal): Result<uint, uint>;

        fn decimals(): Result<uint, uint>;
    }

    /// Lists [token_id] at [price_per_unit], a [Listing.price_per_unit] of [listings].
    ///
    /// @param token_id The token.
    /// @param price_per_unit The price,
    ///   above zero.
    /// @error ERR_ZERO_PRICE
    /// @error ERR_RANGE When out of range.
    public fn list_token(token_id: uint, price_per_unit: uint): Result<bool, uint> {
        require(price_per_unit > 0, ERR_ZERO_PRICE);
        require(price_per_unit < 1000000, ERR_RANGE);
        listings[token_id] = { price_per_unit: price_per_unit, seller: tx.sender };
        return ok(positive(token_id));
    }

    /// Whether [token_id] is above zero.
    private fn positive(token_id: uint): bool {
        return token_id > 0;
    }

    readonly fn listing(token_id: uint): Listing? {
        return listings[token_id];
    }
}
`;
  writeFileSync(join(market, 'Market.luc'), marketSource);
  const marketIn = mode => {
    const built = run(['Market.luc', '--doc-comments', mode, '--deny-warnings'], market);
    assert.equal(built.status, 0, mode + ': ' + built.stderr);
    return built.stdout;
  };
  const marketPlain = marketIn('none');
  const summary = marketIn('summary');
  const full = marketIn('full');
  assert.doesNotMatch(marketPlain, /;;/);
  assert.equal(summary, `;; A market of tokens.

(define-constant BASE u4000)

;; The price of a listing is zero; see \`BASE\`.
(define-constant ERR_ZERO_PRICE (err (+ BASE u1)))

;; The price is outside the accepted range.
(define-constant ERR_RANGE (err (+ BASE u2)))

;; The \`Listing\`s, by token.
(define-map listings uint { price-per-unit: uint, seller: principal })

;; A source of prices.
(define-trait price-feed (
  ;; Returns the last price of \`asset\`.
  (price-of (principal) (response uint uint))
  (decimals () (response uint uint))))

;; Lists \`token-id\` at \`price-per-unit\`, a \`Listing.price-per-unit\` of \`listings\`.
(define-public (list-token (token-id uint) (price-per-unit uint))
  (begin
    (asserts! (> price-per-unit u0) ERR_ZERO_PRICE)
    (asserts! (< price-per-unit u1000000) ERR_RANGE)
    (map-set listings token-id { price-per-unit: price-per-unit, seller: tx-sender })
    (ok (positive token-id))))

(define-private (positive (token-id uint))
  (> token-id u0))

(define-read-only (listing (token-id uint))
  (map-get? listings token-id))

`);
  assert.ok(full.includes(`(define-trait price-feed (
  ;; Returns the last price of \`asset\`.
  ;;
  ;; @param asset; Contract of the asset.
  (price-of (principal) (response uint uint))
  (decimals () (response uint uint))))`), full);
  assert.ok(full.includes(`;; Lists \`token-id\` at \`price-per-unit\`, a \`Listing.price-per-unit\` of \`listings\`.
;;
;; @param token-id; The token.
;; @param price-per-unit; The price,
;;   above zero.
;;
;; @error ERR_ZERO_PRICE
;; @error ERR_RANGE When out of range.
(define-public (list-token`), full);
  assert.ok(full.includes(';; Whether `token-id` is above zero.\n(define-private (positive'), full);
  // The same program: the forms of every mode, comments aside, are those of `none`.
  const forms = text => text.split('\n').filter(l => !l.trimStart().startsWith(';;') && l !== '').join(' ').replace(/\s+/g, ' ').replace(/\( /g, '(');
  assert.equal(forms(summary), forms(marketPlain));
  assert.equal(forms(full), forms(marketPlain));

  // 4. What cannot be published, at its position, only where the mode publishes it.
  const refused = (source, mode, file = 'Refused.luc', cwd = temporary) => {
    writeFileSync(join(cwd, file), source);
    const r = run([file, '--doc-comments', mode], cwd);
    return r.status === 0 ? '' : r.stderr.split('\n')[0];
  };
  const micro = 'contract Refused {\n    /// Deposits, in µSTX.\n    map deposits: Map<principal, uint>;\n' +
    '    public fn put(n: uint): Result<bool, uint> {\n        deposits[tx.sender] = n;\n        return ok(n > 0);\n    }\n}\n';
  assert.equal(refused(micro, 'none'), '');
  const nonAscii = 'Refused.luc:2:22: error: `µ` cannot be published in the Clarity: a deploy transaction carries printable ASCII only, ' +
    'comments included; write it in ASCII, or publish no doc comments (`doc_comments`: `none`)';
  assert.equal(refused(micro, 'summary'), nonAscii);
  assert.equal(refused(micro, 'full'), nonAscii);
  // A line that the mode does not publish: the details in `summary`, a private function, a struct.
  const details = micro.replace('/// Deposits, in µSTX.', '/// Deposits.\n    ///\n    /// In µSTX.');
  assert.equal(refused(details, 'summary'), '');
  assert.match(refused(details, 'full'), /^Refused\.luc:4:12: error: `µ` cannot be published/);
  const hidden = micro.replace('/// Deposits, in µSTX.', '/// Deposits.').replace('    public fn put', '    /// Writes µ.\n    private fn helper(): bool { return true; }\n    public fn put')
    .replace('return ok(n > 0)', 'return ok(helper() && n > 0)');
  assert.equal(refused(hidden, 'summary'), '');
  assert.match(refused(hidden, 'full'), /^Refused\.luc:4:16: error: `µ` cannot be published/);
  const annotation = micro.replace('/// Deposits, in µSTX.', '/// Deposits.\n    ///\n    ///   #[allow(unused_map)]');
  assert.equal(refused(annotation, 'summary'), '');
  assert.equal(refused(annotation, 'full'), 'Refused.luc:4:9: error: this line cannot be published in the Clarity: Clarinet reads a comment that ' +
    'starts with `#[` as an annotation of the contract (`;; #[allow(…)]`); reword it');
  const ignore = micro.replace('/// Deposits, in µSTX.', '/// Deposits; see @format-ignore.');
  assert.equal(refused(ignore, 'summary'), 'Refused.luc:2:9: error: this line cannot be published in the Clarity: the formatter of Clarinet ' +
    'reads `@format-ignore` in a comment as a directive; reword it');
  // In a file whose constant a contract imports: at its position there.
  writeFileSync(join(market, 'types', 'Errors.luc'), readFileSync(join(market, 'types', 'Errors.luc'), 'utf8').replace('is zero', 'is zéro'));
  assert.equal(refused(marketSource, 'summary', 'Market.luc', market), 'types/Errors.luc:2:32: error: `é` cannot be published in the Clarity: ' +
    'a deploy transaction carries printable ASCII only, comments included; write it in ASCII, or publish no doc comments (`doc_comments`: `none`)');
  assert.equal(refused(marketSource, 'none', 'Market.luc', market), '');
  // A mode that does not exist.
  assert.match(refused(micro, 'all'), /^lucidc: error: --doc-comments takes none \(the default\), summary or full, not `all`$/);

  // 5. A project: the mode of lucid.json, which `lucidc build --check` uses.
  const project = join(temporary, 'project');
  mkdirSync(project);
  copyFileSync(join(here, 'emission', 'ClarityCoin.luc'), join(project, 'ClarityCoin.luc'));
  copyFileSync(join(root, 'examples', 'standards', traitName + '.clar'), join(project, 'trait.clar'));
  copyFileSync(join(root, 'examples', 'standards', traitName + '.json'), join(project, 'trait.json'));
  const save = extra => writeFileSync(join(project, 'lucid.json'), JSON.stringify({
    out_dir: 'published', contracts: [{name: 'clarity-coin', source: 'ClarityCoin.luc'}],
    dependencies: [{name: traitId, source: 'trait.clar'}], ...extra,
  }));
  const build = (...extra) => run(['build', ...extra], project);
  save({doc_comments: 'full'});
  assert.equal(build().status, 0);
  assert.equal(readFileSync(join(project, 'published', 'clarity-coin.clar'), 'utf8'), sources.full);
  assert.equal(build('--check').status, 0);
  save({doc_comments: 'summary'});
  const differs = build('--check');
  assert.equal(differs.status, 1);
  assert.match(differs.stderr, /clarity-coin\.clar:2:1: error: differs from the Clarity compiled from /);
  save({});
  assert.equal(build().status, 0);
  assert.equal(readFileSync(join(project, 'published', 'clarity-coin.clar'), 'utf8'), sources.none);
  save({doc_comments: 'all'});
  const wrong = build();
  assert.equal(wrong.status, 1);
  assert.match(wrong.stderr, /lucid\.json: `doc_comments` is "none" \(the default\), "summary" or "full", not `all`$/m);
  save({doc_comments: 'full'});
  const option = build('--doc-comments', 'full');
  assert.equal(option.status, 1);
  assert.match(option.stderr, /^lucidc: error: the doc comments of a project are set in lucid\.json/m);

  console.log(`emission: ClarityCoin.luc documented, ${describe('summary')}; ${describe('full')}; none ${bytes.none} bytes, ` +
    `the Clarity of the example · 17 scenarios with the same results, events and balances, one runtime unit and one byte of read_length per byte ` +
    `of comment for each contract loaded · a trait, an imported constant, links and parameters · 8 refusals at their position · lucid.json and build --check`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
