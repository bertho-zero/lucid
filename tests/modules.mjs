import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';
import { temporaryFolder } from './temporary.mjs';

// Imports (v0.12). A file is a module: it shares its structs and its pure constants
// (`import { Quote, ERR_X } from "./types/Sale.luc";`); a deployed contract is imported by
// name (`import coin, { reader as Reader } from .coin;`); `implements` stands in the header
// of the contract.
//   1. A project of three contracts, two libraries and a Clarity dependency is built by
//      `lucidc build`, then run in simnet: structs and constants shared, copied in the order of
//      their dependencies; a contract imported by name, called (a read-only function from a
//      readonly function, which a call through a constant cannot do), compared with `==` and
//      given to a Trait<I> parameter; a trait imported and implemented, its `use-trait`
//      emitted only where a type names it. A contract compiled alone gives the same Clarity,
//      its Lucid dependency given with --dep NAME=File.luc.
//   2. What involves several files: the recompilation after a library changed, the outputs
//      that would overwrite an input, errors in a library, cycles, `unused-import` in a library
//      (`@allow`, `allow` of the manifest, --deny-warnings) and the warnings of its doc comments
//      (`allow`), the refusals of --dep and of the manifest for a Lucid dependency.
//   3. modules/invalid/*.luc: one refused form per file, the old forms included. The line
//      `// expected LINE:COLUMN: error: message` gives the required diagnostic: the compiler
//      answers before Clarinet (the given binary does not exist), with this diagnostic only;
//      `// expected FILE:LINE:COLUMN: error: message`, a diagnostic in FILE, relative to the
//      folder, a module that the file imports. `// --dep NAME=file` declares a dependency,
//      relative to the folder; the files they import are in modules/lib.
//   4. The functions of a module (v0.23, step 23h): modules/functions, two contracts that import
//      functions of lib/Math.luc, one of them through lib/Fees.luc, built and called in simnet;
//      each function copied once, after those it calls, a parameter named like a declaration of
//      the contract published under another name; a warning and an error of a copy in the
//      module, once. Step 23i: the module checked alone, `lucidc check lib/Math.luc`; an error
//      of a function that two contracts import under two names, once, under its own; an error of
//      a function that no contract imports, whenever a build reads the module.
//   5. The library of the examples, examples/lib/Math.luc (step 23j): `min`, `max`, `div_up`,
//      `mul_div_down` and `mul_div_up` in simnet against a model in BigInt, their aborts included.
//   6. Calls and traits in the functions of a module (step 23k): modules/calls, a module that
//      imports a dependency (its `.clar` and its interface) and the SIP-010 trait, its functions
//      copied into a contract that imports the same contract and the same trait, and into one
//      that imports neither, which holds the trait hidden; built, called in simnet against a token
//      of the project; the module checked alone, with and without the dependency.
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const compiler = resolve(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = process.env.CLARINET?.includes('/') ? resolve(process.env.CLARINET) : (process.env.CLARINET || 'clarinet');
const tmp = temporaryFolder('lucid modules ');
const app = join(tmp, 'project'), types = join(app, 'types');
const options = { cwd: tmp, encoding: 'utf8' };
const write = (file, source) => writeFileSync(join(app, file), source);
const text = file => readFileSync(file, 'utf8');
const compact = code => code.split(/\s+/).join(' ');
const run = args => execFileSync(compiler, [...args, '--clarinet', clarinet], options).trim();
const buildArgs = ['build', '--manifest', join(app, 'lucid.json')];
const check = (args, expected) => {
  const result = spawnSync(compiler, [...args, '--clarinet', clarinet], options);
  assert.equal(result.status, 1, result.stdout + result.stderr);
  assert.match(result.stderr, expected);
  return result.stderr;
};

const money = `// Amounts: a struct and the constants that go with it.
struct Price { units: uint }
const UNIT = 100u;
const ZERO: Price = { units: 0 };
`;
const sale = `import { Price as Money, UNIT } from "./money types.luc";

struct Offer { amount: Money, history: List<Money?, 2>, status: Result<uint, bool> }
struct Tag { active: bool }
const ERR_SALE = err(UNIT + 1u);
const LIMITS = { low: UNIT, high: UNIT * 10u };
`;
const coin = `import { reader as Reader } from .traits;

// The map is only read here (Clarinet: unused_map), which is not what the suite checks.
@allow(clarinet:unused_map)
contract Coin implements Reader {
    map balances: Map<principal, uint>;

    public fn read(q: uint): Result<uint, uint> { return ok(q * 2u); }
    readonly fn balance(who: principal): uint { return balances[who] ?? 7u; }
}
`;
const shop = `import { Offer as Quote, Tag, ERR_SALE, LIMITS } from "./types/Sale.luc";
import { ZERO } from "./types/money types.luc";
import coin from .coin;
import { reader as Reader } from .traits;

// Single-field tuples (Clarinet: unnecessary_tuple) keep the imported types small.
@allow(clarinet:unnecessary_tuple)
contract Shop {
    // The importing file names the struct as it wants: \`Money\` is free here.
    struct Money { units: bool }

    readonly fn units(q: Quote): uint { return q.amount.units + 1u; }
    readonly fn active(t: Tag): bool { return t.active; }
    readonly fn high(): uint { return LIMITS.high; }
    readonly fn zero(): uint { return ZERO.units; }
    public fn check(n: uint): Result<bool, uint> {
        require(n <= LIMITS.high, ERR_SALE);
        return ok(true);
    }
    // A read-only function of an imported contract, from a readonly function.
    readonly fn balance(who: principal): uint { return coin.balance(who); }
    readonly fn is_coin(who: principal): bool { return who == coin; }
    public fn through(source: Trait<Reader>, q: uint): Result<uint, uint> { return source.read(q); }
    public fn direct(q: uint): Result<uint, uint> { return through(coin, q); }
}
`;
const echo = `import { Offer } from "./types/Sale.luc";

contract Echo {
    readonly fn echo(q: Offer): Offer { return q; }
}
`;

function checkRefusals() {
  const folder = join(root, 'tests', 'modules', 'invalid');
  const files = readdirSync(folder).filter(n => n.endsWith('.luc')).sort().map(n => join(folder, n));
  assert.ok(files.length >= 30, 'refusals expected in modules/invalid');
  for (const file of files) {
    const name = file.slice(file.lastIndexOf('/') + 1);
    const source = readFileSync(file, 'utf8');
    const expected = source.split('\n').filter(l => l.startsWith('// expected ')).map(l => l.slice('// expected '.length));
    assert.equal(expected.length, 1, name + ': one line `// expected LINE:COLUMN: error: message`');
    const deps = source.split('\n').filter(l => l.startsWith('// --dep ')).flatMap(l => {
      const [dep, path] = l.slice(9).trim().split('=');
      return ['--dep', dep + '=' + join(folder, path)];
    });
    const result = spawnSync(compiler, [file, '--clarinet', join(tmp, 'clarinet-absent'), ...deps], { encoding: 'utf8' });
    assert.equal(result.status, 1, name + ': ' + result.stderr);
    assert.equal(result.stdout, '', name);
    // Its error, in the file or in a module that it imports; the warnings, computed whatever the
    // errors since v0.14, follow it.
    const [, other, wanted] = expected[0].match(/^(?:([^\d][^:]*):)?(.*)$/);
    const where = other ? folder + '/' + other : file;
    const diagnostics = result.stderr.split('\n').filter(l => / error: /.test(l) && /^\S+:\d+:\d+: error: /.test(l));
    assert.equal(diagnostics.length, 1, name + ': exactly one error expected\n' + result.stderr);
    assert.ok(diagnostics[0].startsWith(where + ':'), name + ': expected in ' + where + '\n' + result.stderr);
    assert.equal(diagnostics[0].slice(where.length + 1), wanted, name);
    assert.doesNotMatch(result.stderr, /clarinet-absent|generated contract|Lucid annotation/, name);
  }
  return files.length;
}

try {
  mkdirSync(types, { recursive: true });
  write('types/money types.luc', money);
  write('types/Sale.luc', sale);
  write('coin.luc', coin);
  write('shop.luc', shop);
  write('echo.luc', echo);
  write('traits.clar', '(define-trait reader ((read (uint) (response uint uint))))\n');
  write('lucid.json', JSON.stringify({
    contracts: [{ name: 'shop', source: 'shop.luc' }, { name: 'echo', source: 'echo.luc' }, { name: 'coin', source: 'coin.luc' }],
    dependencies: [{ name: 'traits', source: 'traits.clar' }],
  }));
  const singleArgs = [join(app, 'shop.luc'), '--contract-name', 'shop', '--dep', 'traits=' + join(app, 'traits.clar'),
    '--dep', 'coin=' + join(app, 'coin.luc')];

  // 1. The project, its Clarity and its behaviour.
  {
    const manifest = run([...buildArgs, '--epoch', '4.1']);
    const contracts = join(dirname(manifest), 'contracts');
    assert.deepEqual(readdirSync(contracts).sort(), ['coin.clar', 'echo.clar', 'shop.clar', 'traits.clar']);
    const shopCode = text(join(contracts, 'shop.clar')), coinCode = text(join(contracts, 'coin.clar'));
    // The constants, copied in the order of their dependencies, before the declarations; UNIT is
    // copied because ERR_SALE and LIMITS use it.
    assert.ok(compact(shopCode).startsWith('(use-trait Reader .traits.reader) (define-constant UNIT u100) ' +
      '(define-constant ERR_SALE (err (+ UNIT u1))) (define-constant LIMITS { low: UNIT, high: (* UNIT u10) }) ' +
      '(define-constant ZERO { units: u0 }) (define-read-only (units '), shopCode);
    for (const expected of [
      '(define-read-only (balance (who principal)) (contract-call? .coin balance who))',
      '(define-read-only (is-coin (who principal)) (is-eq who .coin))',
      '(define-public (through (source <Reader>) (q uint)) (contract-call? source read q))',
      '(define-public (direct (q uint)) (through .coin q))',
    ]) assert.ok(compact(shopCode).includes(expected), expected + '\n' + shopCode);
    // `implements` takes the path: the alias, which no type names, has no `use-trait`.
    assert.ok(compact(coinCode).startsWith('(impl-trait .traits.reader) (define-map balances principal uint)'), coinCode);
    assert.doesNotMatch(coinCode, /use-trait/);
    // A contract compiled alone, its Lucid dependency given by --dep NAME=File.luc.
    assert.equal(run([...singleArgs, '--epoch', '4.1']), shopCode.trim());
    const vm = await initSimnet(manifest, true);
    assert.equal(vm.currentEpoch, '4.1');
    const value = Cl.tuple({ amount: Cl.tuple({ units: Cl.uint(25) }), history: Cl.list([Cl.none()]), status: Cl.ok(Cl.uint(3)) });
    const read = (contract, method, args) => vm.callReadOnlyFn(contract, method, args, vm.deployer).result;
    const call = (contract, method, args) => vm.callPublicFn(contract, method, args, vm.deployer).result;
    assert.deepEqual(read('shop', 'units', [value]), Cl.uint(26));
    assert.deepEqual(read('echo', 'echo', [value]), value);
    assert.deepEqual(read('shop', 'active', [Cl.tuple({ active: Cl.bool(true) })]), Cl.bool(true));
    assert.deepEqual(read('shop', 'high', []), Cl.uint(1000));
    assert.deepEqual(read('shop', 'zero', []), Cl.uint(0));
    assert.deepEqual(call('shop', 'check', [Cl.uint(1000)]), Cl.ok(Cl.bool(true)));
    assert.deepEqual(call('shop', 'check', [Cl.uint(1001)]), Cl.error(Cl.uint(101)));
    assert.deepEqual(read('shop', 'balance', [Cl.principal(vm.deployer)]), Cl.uint(7));
    assert.deepEqual(read('shop', 'is-coin', [Cl.contractPrincipal(vm.deployer, 'coin')]), Cl.bool(true));
    assert.deepEqual(read('shop', 'is-coin', [Cl.contractPrincipal(vm.deployer, 'echo')]), Cl.bool(false));
    assert.deepEqual(call('shop', 'direct', [Cl.uint(21)]), Cl.ok(Cl.uint(42)));
    assert.deepEqual(call('shop', 'through', [Cl.contractPrincipal(vm.deployer, 'coin'), Cl.uint(5)]), Cl.ok(Cl.uint(10)));
    // The same call through a constant is refused in a readonly function, with the import to
    // write: Clarity counts it as a write (ST5).
    write('shop.luc', shop.replace('import coin from .coin;', 'import coin from .coin;\n// COIN').replace('struct Money', 'const COIN = .coin;\n    struct Money')
      .replace('return coin.balance(who);', 'return COIN.balance(who);'));
    check(singleArgs, /shop\.luc:\d+:\d+: error: `COIN\.balance\(who\)` calls `\.coin` through constant `COIN`, but `balance` is declared readonly: .* import the contract, `import coin from \.coin;`, and call `coin\.balance\(…\)`/);
    write('shop.luc', shop);
  }

  // 2. What involves several files.
  const pointer = join(app, 'build/4.1/CURRENT'), first = text(pointer);
  write('types/money types.luc', money.replace('units: uint', 'units: bool'));
  check(buildArgs, /shop\.luc:\d+:\d+: error: /);
  assert.equal(text(pointer), first);
  write('types/money types.luc', money.replace('units: uint', 'units: uint, scale: uint').replace('{ units: 0 }', '{ units: 0, scale: 1 }'));
  const rebuilt = dirname(run(buildArgs));
  for (const name of ['echo', 'shop']) assert.match(text(join(rebuilt, 'contracts', name + '.clar')), /scale: uint/);
  assert.match(text(join(rebuilt, 'contracts', 'shop.clar')), /\(define-constant ZERO \{ units: u0, scale: u1 \}\)/);
  assert.equal(existsSync(join(rebuilt, 'contracts', 'Sale.clar')), false);
  write('types/money types.luc', money);

  const transitive = join(types, 'money types.luc');
  check([...singleArgs, '-o', transitive], /lucidc: error: the output would overwrite an input/);
  const link = join(app, 'same-file');
  symlinkSync(transitive, link);
  check([...singleArgs, '-o', link], /lucidc: error: the output would overwrite an input/);
  check([...singleArgs, '-o', join(app, 'coin.luc')], /lucidc: error: the output would overwrite an input/);
  assert.equal(text(transitive), money);

  // Errors in a library, at their position in the library.
  const current = text(pointer);
  for (const [source, expected] of [
    ['struct Offer { p: Missing }', /\/types\/Sale\.luc:1:1: error: unknown type `Missing`$/m],
    ['struct Offer { p: Offer }', /\/types\/Sale\.luc:1:\d+: error: recursive struct `Offer`/],
    ['struct Offer { p: uint }\nstruct Offer { q: uint }', /\/types\/Sale\.luc:2:1: error: duplicate type `Offer`/],
    ['state count: uint = 0u;', /\/types\/Sale\.luc:1:1: error: a file without `contract` declares structs, constants and functions, for other files to import; a state variable belongs to a contract$/m],
    ['import { Price } from "./missing.luc";', /\/types\/Sale\.luc:1:23: error: import "\.\/missing\.luc": No such file or directory/],
    ['import { Price } from "./money types.luc";\nstruct Offer { a: Price }', /\/shop\.luc:1:26: error: `Tag` is not declared in "\.\/types\/Sale\.luc"; available names: Offer$/m],
    ['module Sale { struct Offer { a: uint } }', /\/types\/Sale\.luc:1:1: error: `module` no longer exists since v0\.12/],
    ['contract Sale { struct Offer { a: uint } }', /\/shop\.luc:1:26: error: `Tag` is not declared in "\.\/types\/Sale\.luc"/],
  ]) {
    write('types/Sale.luc', source);
    check(singleArgs, expected);
  }
  assert.equal(text(pointer), current);
  // Cycles, through libraries and through the compiled contract itself.
  write('types/Sale.luc', sale);
  write('types/money types.luc', 'import { Offer } from "./Sale.luc";\nstruct Price { x: uint }\nconst UNIT = 1u;\n');
  check(buildArgs, /error: import cycle: .*types\/Sale\.luc → .*types\/money types\.luc → .*types\/Sale\.luc/);
  write('types/money types.luc', 'import { ZERO } from "../echo.luc";\nstruct Price { units: uint }\nconst UNIT = 1u;\n');
  write('echo.luc', 'import { Offer } from "./types/Sale.luc";\ncontract Echo {\n    const ZERO = 0u;\n    readonly fn echo(q: Offer): Offer { return q; }\n}\n');
  check([join(app, 'echo.luc')], /error: import cycle: .*echo\.luc → .*types\/Sale\.luc → .*types\/money types\.luc → .*echo\.luc/);
  assert.equal(text(pointer), current);
  write('types/money types.luc', money);
  write('echo.luc', echo);

  // `unused-import` in a library: reported at its import, silenced by `@allow` before the
  // import or by the `allow` of the manifest, blocking with --deny-warnings.
  write('types/Sale.luc', 'import { UNIT } from "./money types.luc";\n' + sale);
  const duplicate = check(buildArgs, /duplicate import/);
  assert.match(duplicate, /types\/Sale\.luc:2:1: error: duplicate import: "\.\/money types\.luc" is already imported \(line 1\)/);
  write('types/Sale.luc', sale.replace('import { Price as Money, UNIT }', 'import { Price as Money, UNIT, ZERO }'));
  const warned = spawnSync(compiler, [...buildArgs, '--clarinet', clarinet], options);
  assert.equal(warned.status, 0, warned.stderr);
  assert.equal(warned.stderr.split('\n').filter(l => /warning\[/.test(l)).length, 1, warned.stderr);
  assert.match(warned.stderr, /types\/Sale\.luc:1:32: warning\[unused-import\]: `ZERO` is imported and never used; remove it from the import\n 1 \| import \{ Price as Money, UNIT, ZERO \}/);
  check([...buildArgs, '--deny-warnings'], /warning\[unused-import\][^]*\nlucidc: error: compilation refused: 1 warning with --deny-warnings/);
  write('types/Sale.luc', '@allow(unused-import)\n' + sale.replace('import { Price as Money, UNIT }', 'import { Price as Money, UNIT, ZERO }'));
  assert.equal(spawnSync(compiler, [...buildArgs, '--deny-warnings', '--clarinet', clarinet], options).stderr, '');
  write('types/Sale.luc', '@allow(unused-import)\n' + sale);
  check([...buildArgs, '--deny-warnings'], /types\/Sale\.luc:1:8: warning\[unused-allow\]: `@allow\(unused-import\)` silences no warning/);
  write('types/Sale.luc', sale.replace('import { Price as Money, UNIT }', 'import { Price as Money, UNIT, ZERO }'));
  write('lucid.json', JSON.stringify({
    contracts: [{ name: 'shop', source: 'shop.luc' }, { name: 'echo', source: 'echo.luc' }, { name: 'coin', source: 'coin.luc' }],
    dependencies: [{ name: 'traits', source: 'traits.clar' }], allow: ['unused-import'],
  }));
  assert.equal(spawnSync(compiler, [...buildArgs, '--deny-warnings', '--clarinet', clarinet], options).stderr, '');
  write('types/Sale.luc', sale);
  // Doc comments in a library (v0.13): `doc-tag`, `doc-reference` (a link resolved among the
  // declarations and the imports of the library) and `unused-doc` reported in the library, at
  // their position, silenced by the `allow` of the manifest, a library having no `contract`.
  write('types/Sale.luc', sale + '/// @notice An [Offer] in [Money], not [Ofer].\nconst DOCUMENTED = 1u;\n/// Nothing follows.\n');
  const documented = spawnSync(compiler, [...buildArgs, '--clarinet', clarinet], options);
  assert.equal(documented.status, 0, documented.stderr);
  assert.deepEqual(documented.stderr.split('\n').filter(l => /warning\[/.test(l)).map(l => l.replace(/^.*types\/Sale\.luc:/, '')), [
    '7:5: warning[doc-tag]: `@notice` is not a Lucid doc tag: the first paragraph of a doc comment is its summary; remove `@notice`',
    '7:40: warning[doc-reference]: `[Ofer]` links to nothing: no declaration, import or parameter is named `Ofer`; did you mean `Offer`? Brackets without a link are written `\\[Ofer\\]`, and code `` `Ofer` ``',
    '9:1: warning[unused-doc]: this doc comment documents nothing: a `///` comment goes just before the declaration it documents',
  ], documented.stderr);
  write('lucid.json', JSON.stringify({
    contracts: [{ name: 'shop', source: 'shop.luc' }, { name: 'echo', source: 'echo.luc' }, { name: 'coin', source: 'coin.luc' }],
    dependencies: [{ name: 'traits', source: 'traits.clar' }], allow: ['unused-doc', 'doc-tag', 'doc-reference'],
  }));
  assert.equal(spawnSync(compiler, [...buildArgs, '--deny-warnings', '--clarinet', clarinet], options).stderr, '');
  write('types/Sale.luc', sale);

  // A Lucid dependency: compiled with the contract by --dep, under a local name only; in a
  // project, it is a contract of `contracts`.
  check([join(app, 'shop.luc'), '--dep', 'SP000000000000000000002Q6VF78.coin=' + join(app, 'coin.luc')],
    /^lucidc: error: --dep SP000000000000000000002Q6VF78\.coin=.*coin\.luc: a contract written in Lucid is deployed by this project, under a local name/m);
  write('lucid.json', JSON.stringify({
    contracts: [{ name: 'shop', source: 'shop.luc' }],
    dependencies: [{ name: 'traits', source: 'traits.clar' }, { name: 'coin', source: 'coin.luc' }],
  }));
  // At its `source` in the manifest (v0.16).
  const lucidDep = readFileSync(join(app, 'lucid.json'), 'utf8').indexOf('"coin.luc"');
  check(buildArgs, new RegExp(`^\\S.*lucid\\.json:1:${lucidDep + 1}: error: the dependency \`coin\` is a Lucid source, coin\\.luc: a contract written in Lucid is declared in \`contracts\`.*\n 1 \\| .*\n   \\| {${lucidDep + 1}}\\^{10}$`, 'm'));

  // 3. One refused form per file. The contract they import from compiles.
  run([join(root, 'tests', 'modules', 'lib', 'Seller.luc'), '-o', join(tmp, 'seller.clar')]);
  const refused = checkRefusals();

  // 4. The functions of a module.
  {
    const project = join(tmp, 'functions'), math = join(project, 'lib', 'Math.luc');
    cpSync(join(root, 'tests', 'modules', 'functions'), project, { recursive: true });
    const args = ['build', '--manifest', join(project, 'lucid.json')];
    const manifest = run([...args, '--epoch', '4.1']);
    const contracts = join(dirname(manifest), 'contracts');
    const pool = compact(text(join(contracts, 'pool.clar'))), router = compact(text(join(contracts, 'router.clar')));
    // The constants, then the functions in the order of the imports, each after those it calls:
    // `div_up`, which `mul_div_up` calls, copied under its name; `mul_div_up` under its local name,
    // which `fee` calls too; `amount`, a parameter of `fee` named like the state variable of the
    // contract, published as `amount-1` in the copy.
    assert.ok(pool.startsWith('(define-constant BPS u10000) (define-private (mul-div-down (a uint) (b uint) (c uint)) (/ (* a b) c)) ' +
      '(define-private (div-up (a uint) (b uint)) (begin (asserts! (not (is-eq a u0)) u0) (+ (/ (- a u1) b) u1))) ' +
      '(define-private (ceil (a uint) (b uint) (c uint)) (div-up (* a b) c)) (define-private (max (a uint) (b uint)) (if (> a b) a b)) ' +
      '(define-private (fee (amount-1 uint) (bps uint)) (ceil amount-1 bps BPS)) (define-data-var amount uint u0)'), pool);
    // `mul_div_up`, imported and reached through `quote` and `fee` of another module: one copy;
    // `min` and `fee`, which `quote` uses, copied under their names, `BPS` with `fee`.
    assert.ok(router.startsWith('(define-constant BPS u10000) (define-private (min '), router);
    for (const name of ['min', 'div-up', 'mul-div-up', 'fee', 'quote']) assert.equal(router.split(`(define-private (${name} `).length, 2, name + '\n' + router);
    assert.ok(router.includes('(define-read-only (half (amount uint)) (mul-div-up amount u1 u2))'), router);
    const vm = await initSimnet(manifest, true);
    const read = (contract, method, args) => vm.callReadOnlyFn(contract, method, args, vm.deployer).result;
    assert.deepEqual(vm.callPublicFn('pool', 'deposit', [Cl.uint(30)], vm.deployer).result, Cl.ok(Cl.uint(30)));
    assert.deepEqual(read('pool', 'shares', [Cl.uint(7), Cl.uint(100)]), Cl.uint(23));
    assert.deepEqual(read('pool', 'shares-up', [Cl.uint(7), Cl.uint(100)]), Cl.uint(24));
    assert.deepEqual(read('pool', 'shares-up', [Cl.uint(3), Cl.uint(100)]), Cl.uint(10));
    assert.deepEqual(read('pool', 'charged', [Cl.uint(1000)]), Cl.uint(3));
    assert.deepEqual(read('pool', 'charged', [Cl.uint(1001)]), Cl.uint(4));
    assert.deepEqual(read('pool', 'scale', []), Cl.uint(10000));
    assert.deepEqual(read('router', 'route', [Cl.uint(1000)]), Cl.tuple({ paid: Cl.uint(997), charged: Cl.uint(3) }));
    assert.deepEqual(read('router', 'route', [Cl.uint(1_000_000)]), Cl.tuple({ paid: Cl.uint(999_900), charged: Cl.uint(100) }));
    assert.deepEqual(read('router', 'half', [Cl.uint(7)]), Cl.uint(4));
    assert.deepEqual(read('router', 'half', [Cl.uint(0)]), Cl.uint(0));
    // A warning and an error of the copy of `fee`, which both contracts copy: in the module, at
    // their line there, once.
    const library = text(math);
    const line = library.split('\n').findIndex(l => l.startsWith('fn fee(')) + 2;
    writeFileSync(math, library.replace('fn fee(amount: uint, bps: uint): uint {', '$&\n    let unused = 1u;'));
    const warned = spawnSync(compiler, [...args, '--clarinet', clarinet], options);
    assert.equal(warned.status, 0, warned.stderr);
    assert.deepEqual(warned.stderr.split('\n').filter(l => /warning\[/.test(l)),
      [`${math}:${line}:9: warning[unused-binding]: \`unused\` is never read; to ignore the value on purpose, write \`_unused\` or \`_\``], warned.stderr);
    writeFileSync(math, library.replace('return mul_div_up(amount, bps, BPS);', 'return amount > bps;'));
    const refusal = check(args, /error: /);
    assert.deepEqual(refusal.split('\n').filter(l => / error: /.test(l)),
      [`${math}:${line}:12: error: return type: \`fee\` is declared to return uint, but this value is of type bool`], refusal);
    // The module checked alone: nothing to say of it, nor of the one that imports it; then its
    // warning, and its error.
    writeFileSync(math, library);
    const alone = file => spawnSync(compiler, ['check', join(project, 'lib', file)], options);
    for (const file of ['Math.luc', 'Fees.luc']) assert.deepEqual([alone(file).status, alone(file).stderr], [0, ''], file);
    writeFileSync(math, library.replace('fn fee(amount: uint, bps: uint): uint {', '$&\n    let unused = 1u;'));
    const own = alone('Math.luc');
    assert.equal(own.status, 0, own.stderr);
    assert.match(own.stderr, new RegExp(`^${math}:${line}:9: warning\\[unused-binding\\]`), own.stderr);
    writeFileSync(math, library.replace('return mul_div_up(amount, bps, BPS);', 'return amount > bps;'));
    const wrong = alone('Math.luc');
    assert.equal(wrong.status, 1, wrong.stderr);
    assert.match(wrong.stderr, new RegExp(`^${math}:${line}:12: error: return type: \`fee\``), wrong.stderr);
    // `mul_div_up`, which `Pool.luc` imports as `ceil` and `Router.luc` under its name: one error,
    // under its name. `max`, which `Router.luc` does not use: refused in its build, which reads
    // the module.
    const upLine = library.split('\n').findIndex(l => l.startsWith('fn mul_div_up(')) + 2;
    writeFileSync(math, library.replace('return div_up(a * b, c);', 'return a > b;'));
    const twice = check(args, /error: /);
    assert.deepEqual(twice.split('\n').filter(l => / error: /.test(l)),
      [`${math}:${upLine}:12: error: return type: \`mul_div_up\` is declared to return uint, but this value is of type bool`], twice);
    const maxLine = library.split('\n').findIndex(l => l.startsWith('fn max(')) + 2;
    writeFileSync(math, library.replace('return if a > b { a } else { b };', 'return a > b;'));
    const unused = check(['check', join(project, 'Router.luc')], /error: /);
    assert.deepEqual(unused.split('\n').filter(l => / error: /.test(l)),
      [`${math}:${maxLine}:12: error: return type: \`max\` is declared to return uint, but this value is of type bool`], unused);
    writeFileSync(math, library);
  }

  // 5. The library of the examples, examples/lib/Math.luc, against a model in BigInt: each of its
  // functions, copied into a contract and called in simnet, on the edges of uint and on values of
  // every magnitude, gives the result of the model, or aborts where the model says it does.
  let modelled = 0;
  {
    const project = join(tmp, 'math');
    mkdirSync(join(project, 'lib'), { recursive: true });
    cpSync(join(root, 'examples', 'lib', 'Math.luc'), join(project, 'lib', 'Math.luc'));
    const two = (name, f) => `    readonly fn ${name}_of(a: uint, b: uint): uint {\n        return ${f}(a, b);\n    }\n`;
    const three = (name, f) => `    readonly fn ${name}_of(a: uint, b: uint, c: uint): uint {\n        return ${f}(a, b, c);\n    }\n`;
    writeFileSync(join(project, 'Check.luc'), 'import { min, max, div_up, mul_div_down, mul_div_up } from "./lib/Math.luc";\n\ncontract Check {\n' +
      two('min', 'min') + two('max', 'max') + two('div_up', 'div_up') + three('mul_div_down', 'mul_div_down') + three('mul_div_up', 'mul_div_up') + '}\n');
    writeFileSync(join(project, 'lucid.json'), '{ "contracts": [{ "name": "check", "source": "Check.luc" }] }\n');
    const manifest = run(['build', '--manifest', join(project, 'lucid.json'), '--deny-warnings']);
    const vm = await initSimnet(manifest, true);
    const MAX = (1n << 128n) - 1n;
    const ceil = (n, d) => n / d + (n % d === 0n ? 0n : 1n);
    // The model: the result, or `null` where the function aborts.
    const model = {
      'min-of': (a, b) => (a < b ? a : b),
      'max-of': (a, b) => (a > b ? a : b),
      'div-up-of': (a, b) => (b === 0n ? null : ceil(a, b)),
      'mul-div-down-of': (a, b, c) => (a * b > MAX || c === 0n ? null : (a * b) / c),
      'mul-div-up-of': (a, b, c) => (a * b > MAX || c === 0n ? null : ceil(a * b, c)),
    };
    const edges = [0n, 1n, 2n, 3n, 7n, 10n ** 6n, (1n << 64n) - 1n, 1n << 64n, (1n << 64n) + 1n, 1n << 127n, MAX - 1n, MAX];
    // Values of every magnitude, from a seeded generator: the same run each time.
    let seed = 2026n;
    const next = () => (seed = (seed * 6364136223846793005n + 1442695040888963407n) & ((1n << 64n) - 1n));
    const random = () => ((next() << 64n) | next()) >> (next() % 129n);
    // An abort throws, after the VM has printed its trace, which is left out.
    const call = (name, args) => {
      const [log, error] = [console.log, console.error];
      console.log = console.error = () => {};
      try {
        const result = vm.callReadOnlyFn('check', name, args.map(v => Cl.uint(v)), vm.deployer).result;
        return result.type === 'uint' ? BigInt(result.value) : JSON.stringify(result);
      } catch {
        return null;
      } finally {
        [console.log, console.error] = [log, error];
      }
    };
    for (const [name, f] of Object.entries(model)) {
      const cases = [];
      if (f.length === 2) {
        for (const a of edges) for (const b of edges) cases.push([a, b]);
      } else {
        for (const a of edges) for (const b of edges) for (const c of [0n, 1n, 3n, 10n ** 6n, 1n << 64n, MAX]) cases.push([a, b, c]);
      }
      for (let i = 0; i < 300; i++) cases.push(Array.from({ length: f.length }, random));
      for (const args of cases) assert.equal(call(name, args), f(...args), `${name}(${args.join(', ')})`);
      modelled += cases.length;
    }
  }
  // 6. Calls and traits in the functions of a module.
  {
    const project = join(tmp, 'calls'), feed = join(project, 'lib', 'Feed.luc');
    cpSync(join(root, 'tests', 'modules', 'calls'), project, { recursive: true });
    const oracle = 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.oracle';
    const sip010 = "'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait";
    const manifest = run(['build', '--manifest', join(project, 'lucid.json'), '--epoch', '4.1', '--deny-warnings']);
    const contracts = join(dirname(manifest), 'contracts');
    const desk = compact(text(join(contracts, 'desk.clar'))), ledger = compact(text(join(contracts, 'ledger.clar')));
    // `desk` imports the trait as `Fungible`: one `use-trait`, which the copies name; the oracle is
    // called written out, from the copy as from the contract.
    assert.ok(desk.startsWith(`(use-trait Fungible ${sip010}) (define-private (value-of (amount uint)) ` +
      `(* (contract-call? '${oracle} get-price) amount)) (define-private (balance-in (token <Fungible>) (who principal)) ` +
      '(contract-call? token get-balance who)) (define-private (worth (token <Fungible>) (trusted principal) (who principal)) ' +
      '(begin (asserts! (is-eq (contract-of token) trusted) (err u403))'), desk);
    assert.equal(desk.split('(use-trait ').length, 2, desk);
    assert.ok(desk.includes(`(define-read-only (price) (contract-call? '${oracle} get-price))`), desk);
    // `ledger` imports neither: the trait comes with `balance_in`, under its alias in the module.
    assert.equal(ledger.trim(), `(use-trait Sip010 ${sip010}) (define-private (balance-in (token <Sip010>) (who principal)) ` +
      '(contract-call? token get-balance who)) (define-public (mine) (balance-in .coin tx-sender))', ledger);
    const vm = await initSimnet(manifest, true);
    const coin = Cl.contractPrincipal(vm.deployer, 'coin');
    const read = (contract, method, args) => vm.callReadOnlyFn(contract, method, args, vm.deployer).result;
    const call = (contract, method, args) => vm.callPublicFn(contract, method, args, vm.deployer).result;
    assert.deepEqual(call('coin', 'mint', [Cl.uint(500), Cl.standardPrincipal(vm.deployer)]), Cl.ok(Cl.bool(true)));
    assert.deepEqual(read('desk', 'quote', [Cl.uint(3)]), Cl.uint(300));
    assert.deepEqual(call(oracle, 'set-price', [Cl.uint(7)]), Cl.ok(Cl.bool(true)));
    assert.deepEqual(read('desk', 'quote', [Cl.uint(3)]), Cl.uint(21));
    assert.deepEqual(read('desk', 'price', []), Cl.uint(7));
    assert.deepEqual(call('desk', 'holdings', [coin, Cl.standardPrincipal(vm.deployer)]), Cl.ok(Cl.uint(3500)));
    assert.deepEqual(call('ledger', 'mine', []), Cl.ok(Cl.uint(500)));
    // The module checked alone: the dependency named by its id, known by name only without it,
    // typed with it; a contract of the same deployer, unknown out of the build, at its import.
    const alone = args => spawnSync(compiler, ['check', feed, ...args], options);
    const dep = ['--dep', `${oracle}=${join(project, 'deps', oracle + '.clar')}`];
    for (const args of [[], dep]) assert.deepEqual([alone(args).status, alone(args).stderr], [0, ''], args.join(' '));
    const library = text(feed);
    writeFileSync(feed, library.replace('return oracle.get_price() * amount;', 'return oracle.get_price() > amount;'));
    const typed = alone(dep);
    assert.equal(typed.status, 1, typed.stderr);
    assert.match(typed.stderr, new RegExp(`^${feed}:7:12: error: return type: \`value_of\` is declared to return uint, but this value is of type bool`), typed.stderr);
    writeFileSync(feed, library.replace(`import oracle from '${oracle};`, 'import oracle from .feed;'));
    const unknown = check(['build', '--manifest', join(project, 'lucid.json')], /error: /);
    assert.deepEqual(unknown.split('\n').filter(l => / error: /.test(l)),
      [`${feed}:2:21: error: unknown contract \`feed\`: neither a contract of the project nor a dependency of this name; available names: coin, desk, ledger. ` +
        'A dependency is declared with --dep NAME=file.clar or in `dependencies` of the manifest'], unknown);
    writeFileSync(feed, library);
  }
  console.log(`Modules · structs and constants shared and copied in order, contracts imported by name (read-only call ` +
    `from a readonly function, ==, trait argument), traits implemented, --dep File.luc, recompilation, cycles, ` +
    `unused imports and doc comments of a library · ${refused} forms refused at the exact position (modules/invalid) · ` +
    `functions of a module copied once into two contracts, called in simnet, a warning and an error of a copy in the module · ` +
    `the module checked alone, an error of a function imported under two names once, one of a function not imported · ` +
    `the library of the examples against its model on ${modelled} calls · ` +
    `a module that calls a dependency and takes a SIP-010 trait, copied into a contract that imports both and one that imports neither, in simnet`);
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
