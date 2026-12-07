import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl } from '@stacks/transactions';
import { checkCoin, checkNFTAndReader, installStandards } from './standards.mjs';
import { checkPublishedABI } from './abi.mjs';

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryPath = value => value.includes('/') ? resolve(value) : value;
const compiler = binaryPath(process.env.LUCIDC || join(root, 'target', 'release', 'lucidc'));
const clarinet = binaryPath(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-tests-'));
const examples = join(root, 'examples');
const run = (binary, args, dir = temporary) =>
  execFileSync(binary, args, { cwd: dir, encoding: 'utf8', stdio: ['ignore','pipe','pipe'] });
const argsFor = (source, epoch, out) => [source, '--epoch', epoch, '--clarinet', clarinet, '-o', out];

function checkRegistry() {
  const { entries } = JSON.parse(readFileSync(join(root, 'src', 'primitives.json')));
  for (let version = 1; version <= 7; version++) {
    const active = entries.filter(row => row.introduced_in <= version && (row.removed_in === null || version < row.removed_in));
    const cliNames = run(clarinet, ['docs','-c',String(version)]).split('## Functions\n')[1]
      .split('\n').filter(line => line && !line.startsWith('#')).map(line => line.split(' ')[0]);
    assert.deepEqual(active.map(row => row.clarity_name).sort(), cliNames.sort());
  }
}

// Span and parser node IDs vary with formatting. With `hygienic`, only rename the variable
// introduced by an optional match, and only inside the branch in which it is actually bound:
// the oracles of Token and Fallback name it by hand, the compiler generates `lucid-opt-N`.
function canonicalExpr({ expr }, hygienic, scope = new Map(), depth = 0) {
  if (expr.Atom !== undefined) return { atom: scope.get(expr.Atom) ?? expr.Atom };
  if (!expr.List) return expr;
  const items = expr.List;
  if (hygienic && items[0]?.expr.Atom === 'match' && items.length === 5) {
    const local = new Map(scope);
    const binder = '$match' + depth;
    local.set(items[2].expr.Atom, binder);
    return ['match', canonicalExpr(items[1], hygienic, scope, depth), binder,
      canonicalExpr(items[3], hygienic, local, depth + 1), canonicalExpr(items[4], hygienic, scope, depth)];
  }
  return items.map(x => canonicalExpr(x, hygienic, scope, depth));
}

async function start(kind, epoch) {
  const folder = kind + epoch.replace('.', '');
  run(clarinet, ['new', folder]);
  const project = join(temporary, folder);
  const manifest = join(project, 'Clarinet.toml');
  let config = readFileSync(manifest, 'utf8');
  for (const contract of ['token', 'fallback', 'caller']) {
    const target = join(project, 'contracts', contract + '.clar');
    if (contract === 'caller') {
      writeFileSync(target, '(define-public (forward) (contract-call? .token mint tx-sender u5))\n');
    } else if (kind === 'reference') {
      copyFileSync(join(examples, contract + '.clar'), target);
    } else {
      const file = contract === 'token' ? 'Token.luc' : 'Fallback.luc';
      run(compiler, argsFor(join(examples, file), epoch, target));
    }
    config += '\n[contracts.' + contract + ']\npath = "contracts/' + contract + '.clar"\nepoch = "' + epoch + '"\n';
  }
  config += installStandards({project,kind,epoch,examples,
    compile: (source, target, name, deps) => run(compiler,[...argsFor(source,epoch,target),'--contract-name',name,...deps.flatMap(d=>['--dep',d])])
  });
  writeFileSync(manifest, config);
  const sim = await initSimnet(manifest, true);
  assert.equal(sim.currentEpoch, epoch);
  return sim;
}

// clarity-coin: the reference is the Stacks Cookbook contract, unmodified. Its comments are
// not part of the expressions of the AST. Since the kebab-case conversion of v0.8, the AST is
// compared as is, without any normalisation: the `to_print` binder of the Lucid source is
// emitted `to-print`, as in the reference.
const sameProgram = ['token','fallback','clarity-coin'];
function checkProgram(reference, generated) {
  for (const name of sameProgram) {
    const id = reference.deployer + '.' + name;
    const ast = sim => sim.getContractAST(id).expressions.map(expr => canonicalExpr(expr, name !== 'clarity-coin'));
    assert.ok(ast(reference).length > 0, 'AST ' + name);
    assert.deepEqual(ast(generated), ast(reference), 'AST ' + name);
    const abi = sim => sim.getContractsInterfaces().get(id);
    assert.deepEqual(abi(generated), abi(reference), 'ABI ' + name);
  }
}

function scenarios(address) {
  const who = Cl.principal(address), u = Cl.uint;
  return [
    ['read', 'token', 'count', [who], 'u0'],
    ['write', 'token', 'mint', [who,u(0)], '(err u101)'],
    ['read', 'token', 'balance', [who], 'u0'],
    ['write', 'token', 'mint', [who,u(12)], '(ok true)'],
    ['read', 'token', 'balance', [who], 'u12'],
    ['read', 'token', 'count', [who], 'u1'],
    ['write', 'caller', 'forward', [], '(err u100)'],
    ['write', 'token', 'mint', [who,u(3)], '(ok true)'],
    ['read', 'token', 'count', [who], 'u2'],
    ['read', 'token', 'balance', [who], 'u15'],
    ['write', 'fallback', 'pick', [Cl.some(u(2))], '(ok u2)'],
    ['read', 'fallback', 'seen', [], 'u0'],
    ['write', 'fallback', 'pick', [Cl.none()], '(ok u9)'],
    ['read', 'fallback', 'seen', [], 'u1'],
    ['write', 'fallback', 'remember', [Cl.error(u(45))], '(err u45)'],
    ['read', 'fallback', 'seen', [], 'u1'],
    ['write', 'fallback', 'remember', [Cl.ok(u(7))], '(ok u7)'],
    ['read', 'fallback', 'seen', [], 'u2'],
    ['write', 'fallback', 'cancel', [], '(err u900)'],
    ['read', 'fallback', 'seen', [], 'u2'],
  ];
}

function checkExecution(reference, generated) {
  let mintEvents = 0;
  const who = generated.deployer;
  for (const [mode, contract, method, args, expected] of scenarios(who)) {
    const call = sim => mode === 'read'
      ? sim.callReadOnlyFn(contract,method,args,who)
      : sim.callPublicFn(contract,method,args,who);
    const oracle = call(reference), actual = call(generated);
    assert.deepEqual(actual.result, oracle.result);
    assert.equal(Cl.prettyPrint(actual.result), expected);
    assert.deepEqual(actual.events, oracle.events);
    mintEvents += actual.events.filter(e => e.event === 'ft_mint_event').length;
  }
  assert.equal(mintEvents, 2);
  for (const sim of [reference, generated]) {
    assert.throws(() => sim.callPublicFn('token','mint',[Cl.principal(who),Cl.uint(1000001)],who), /SupplyOverflow/);
    assert.equal(Cl.prettyPrint(sim.getDataVar('fallback','hits')), 'u2');
    assert.equal(Cl.prettyPrint(sim.callReadOnlyFn('token','balance',[Cl.principal(who)],who).result),'u15');
  }
  assert.deepEqual(generated.getAssetsMap(), reference.getAssetsMap());
}

const rejections = [
  // Since v0.11, an assignment in a readonly function is refused in Lucid, on the statement.
  ['readonly-write','state x: uint=0u; readonly fn f(): bool { x=1u; return true; }',/:2:43: error: `x = …` writes a state variable, but `f` is declared readonly: a readonly function writes nothing/],
  ['unchecked','public fn f(): Result<bool,uint> { err(2u); return ok(true); }',/:2:36: error: ignored response: this statement returns a Result<_, uint>/],
  ['mixed','readonly fn f(n: int): uint { return 1u+n; }',/:2:41: error: `\+` expects operands of the same type: uint on one side, int here; convert with `clarity::to_uint/],
  ['negative-uint','readonly fn f(): uint { return 1u+-1; }',/:2:35: error: `\+` expects operands of the same type: uint on one side, int here; a negative literal cannot be a uint/],
  ['retired','readonly fn f(): uint { return clarity<uint> { block-height }; }',/block-height/i],
  ['return-type','readonly fn f(): uint { return true; }',/:2:32: error: return type: `f` is declared to return uint, but this value is of type bool/],
  ['error-type','public fn f(x: Result<uint,bool>): Result<uint,uint> { let y=x?; return ok(y); }',/:2:62: error: `\?` propagates an error of type bool, but `f` is declared to return Result<uint, uint>, whose error is of type uint/],
  ['constant-type','const X: uint = true;',/:2:17: error: constant `X` is annotated uint, but its value is of type bool/],
  ['local-type','private fn f(): uint { let x: bool=1u; return x; }',/:2:36: error: `x` is annotated bool, but this value is of type uint/],
  ['native-type','private fn f(): bool { return clarity<uint> { true }; }',/:2:31: error: return type: `f` is declared to return bool, but this value is of type uint/],
  ['arity','readonly fn f(): uint { return clarity::`sha512/256`(); }',/argument/i],
  ['uint-negation','private fn f(x:uint):uint { return -x; }',/:2:37: error: unary `-` expects an int, found uint/],
  ['match-kind','private fn f(x:uint?): uint { return match x { ok(a) => a, err(e) => e }; }',/:2:44: error: `match` ok \/ err expects a Result, found uint\?; an optional value is handled by the branches `some\(v\)` and `none`/],
  ['match-types','private fn f(x:uint?): uint { return match x { some(a) => a, none => true }; }',/:2:38: error: the branches of `match` return different types: uint and bool/],
  ['print-arity','private fn f(): uint { return print(); }',/argument/i],
  ['transfer-arity','fungible coin: Token; public fn f(): Result<bool,uint> { return coin.transfer(5u); }',/argument/i],
  ['duplicate','private fn f(x:uint,x:uint):uint { return x; }',/duplicate/],
  ['if-let-kind','private fn f(n:uint): uint { if let some(v) = n { print(v); } return n; }',/:2:47: error: `if let some\(…\)` expects an optional value \(T\?\), found uint/],
  ['if-let-unchecked','private fn f(n:uint?): uint { if let some(v) = n { err(v); } return 0u; }',/:2:52: error: ignored response/],
];

function checkDiagnostics(epoch) {
  for (const [name, body, diagnostic] of rejections) {
    const source = join(temporary, name + '.luc');
    const product = join(temporary, 'existing.clar');
    writeFileSync(source, 'contract Sample {\n' + body + '\n}');
    writeFileSync(product, 'original');
    const attempt = spawnSync(compiler, argsFor(source, epoch, product), {encoding:'utf8'});
    assert.equal(attempt.status, 1, name + ': ' + attempt.stderr);
    assert.match(attempt.stderr, diagnostic);
    assert.match(attempt.stderr, /\.luc:\d+:\d+: error: /);
    assert.equal(readFileSync(product, 'utf8'), 'original');
  }
}

function checkInterop(epoch) {
  const dir = join(temporary, 'interop'+epoch);
  mkdirSync(dir);
  // `imports` stand before `contract`, `header` after its label (`implements …`).
  const build = (name, body, extra = [], {imports = '', header = ''} = {}) => {
    const source = join(dir,name+'.luc'), out = join(dir,name+'.clar');
    // The label in PascalCase gives the deployment name: `Traits` deploys as `traits`.
    writeFileSync(source, imports+'contract '+name[0].toUpperCase()+name.slice(1)+header+' {\n'+body+'\n}');
    run(compiler,[...argsFor(source,epoch,out),...extra]);
    return out;
  };
  const traits = build('traits','interface reader { fn read(q:uint): Result<uint,uint>; }');
  const service = build('service','public fn read(q:uint): Result<uint,uint> { return ok(q); }',['--dep','traits='+traits],{header:' implements .traits::reader'});
  build('staticcall','public fn invoke(): Result<uint,uint> { return .service.read(42u); }',['--dep','traits='+traits,'--dep','service='+service]);
  const legacy = readFileSync(join(examples,'token.clar'), 'utf8');
  build('legacy','clarity {\n'+legacy+'\n}');
  build('consumer','public fn invoke(target:Trait<R>): Result<uint,uint> { return target.read(7u); }',['--dep','traits='+traits],{imports:'import { reader as R } from .traits;\n'});
  build('native',[
    'clarity { ;; braces } { in comment\n (define-data-var raw-count uint u0) (define-constant label "}") }',
    'struct Entry { amount: uint, owner: principal }',
    'nonfungible receipt: Token<uint>;',
    'map values: Map<principal,Entry>;',
    'readonly fn digest(data:Buff<32>): Buff<32> { return clarity::`sha512/256`(data); }',
    'readonly fn decode(data:Buff<17>): uint? { return clarity<uint?> { (from-consensus-buff? uint data) }; }',
    // `raw-count` comes from the native block: `raw_count` designates it, and only it (backticks
    // designate a name without a Lucid spelling).
    'readonly fn get_count(): uint { return raw_count; }',
    'private fn increment(): bool { raw_count = raw_count + 1u; return true; }',
    'private fn sample(k:principal): bool { return values.insert(k,{ amount: 1u, owner: k }); }',
    'private fn first(x:List<Result<uint,uint>,3>): uint { let y: List<Result<uint,uint>,3>=x; return 0u; }',
    'readonly fn choose(flag:bool): int { return if flag { -2 } else { -3 }; }',
  ].join('\n'));
}

// Block comments nest (v0.12): a comment can hold code that already contains one; `//` and
// `"` are plain text inside it, and `/*` inside a string is not a comment. The contract is
// validated by Clarinet; an unterminated comment is reported at its outermost `/*`.
function checkComments(epoch) {
  const source = join(temporary, 'Comments.luc'), out = join(temporary, 'comments.clar');
  writeFileSync(source, [
    '/* Comments /* nested */ still the first comment */',
    'contract Comments {',
    '    /*',
    '    readonly fn old(): uint { return 1u; /* nested */ }',
    '    // a line comment inside a block comment: */',
    '    readonly fn label(): Ascii<32> { return "/* not */ a // comment"; }',
    '    readonly fn product(a: uint, b: uint): uint { return a */* times */ b; }',
    '}',
  ].join('\n'));
  run(compiler, argsFor(source, epoch, out));
  assert.equal(readFileSync(out, 'utf8'), '(define-read-only (label)\n  "/* not */ a // comment")\n\n' +
    '(define-read-only (product (a uint) (b uint))\n  (* a b))\n\n');
  writeFileSync(source, 'contract Comments {\n    /* old\n    /* nested */\n    readonly fn f(): uint { return 1u; }\n}\n');
  const open = spawnSync(compiler, argsFor(source, epoch, out), {encoding: 'utf8'});
  assert.equal(open.status, 1, open.stderr);
  assert.equal(open.stderr, source + ':2:5: error: unterminated comment: comments nest, and the `/*` at line 3, ' +
    'column 5 opens a comment inside this one; each `/*` needs its own `*/`\n 2 |     /* old\n   |     ^\n');
  writeFileSync(source, 'contract Comments {\n    readonly fn f(): uint { return 1u; } */\n}\n');
  const stray = spawnSync(compiler, argsFor(source, epoch, out), {encoding: 'utf8'});
  assert.equal(stray.status, 1, stray.stderr);
  assert.equal(stray.stderr, source + ':2:42: error: `*/` outside a comment: no `/*` is open here\n' +
    ' 2 |     readonly fn f(): uint { return 1u; } */\n   | ' + ' '.repeat(41) + '^\n');
}

try {
  assert.equal(run(clarinet,['--version']).trim(),'clarinet 4.2.0');
  checkRegistry();
  // Only generation target: Clarity 7 at epoch 4.1. The earlier versions are still known to
  // the registry (checkRegistry) and to dependencies already deployed (project.mjs).
  const epoch = '4.1';
  const reference = await start('reference',epoch);
  const generated = await start('generated',epoch);
  checkPublishedABI(generated, ['token', 'fallback', 'clarity-coin', 'collectible', 'asset-reader']);
  checkProgram(reference,generated);
  checkExecution(reference,generated);
  const cases=checkCoin(reference,generated);
  checkNFTAndReader(generated);
  console.log(epoch+' · SIP-010: '+cases+' differential scenarios · SIP-009 and trait consumer validated');
  checkDiagnostics(epoch);
  checkInterop(epoch);
  checkComments(epoch);
  console.log(epoch + ' OK · ' + sameProgram.length + ' AST and ABI · 20 results · events and state · supply cap · '+rejections.length+' rejections · interoperability · nested comments');
} finally {
  rmSync(temporary,{recursive:true,force:true});
}
