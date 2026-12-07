import {qualified as primitive} from '../names.mjs';
// Each case supplies an independent Clarity expression and concrete Lucid spellings.
// An expected string is a Clarity value; a RegExp checks a documented result shape.
const cases = new Map();
// A name that has a Lucid spelling is written so after `clarity::` (`clarity::is_standard`); any
// other one keeps its exact spelling between backticks (`clarity::`sha512/256``).
const path = primitive;
const qualified = (name, args) => path(name) + '(' + args.join(', ') + ')';
const rawCall = (name, args) => '(' + [name, ...args].join(' ') + ')';
function add(name, raw, expected, options = {}) {
  if (cases.has(name)) throw new Error('Duplicate case: ' + name);
  cases.set(name, {name, raw, expected, ...options});
}
const args = {
  'u0':'0u', 'u1':'1u', 'u2':'2u', 'u3':'3u', 'u5':'5u', 'u6':'6u', 'u7':'7u',
  '(some u3)':'some(3u)', '(ok u3)':'ok(3u)', '(err u5)':'err(5u)',
  '(tuple (a u1))':'{ a: 1u }', '(tuple (b u2))':'{ b: 2u }',
  'tx-sender':'tx.sender', '(list)':'[]', '.service':'.service', '0x01':'0x01',
};
function native(name, type, rawArgs, expected, lucid, {args: given, ...opts} = {}) {
  add(name, rawCall(name,rawArgs),expected,{type, qualified:qualified(name,given ?? rawArgs.map(x=>args[x] ?? x)),lucid,...opts});
}
// The Lucid arguments of a raw call, for a method or a member of a root (v0.14).
const lucidArgs = rawArgs => rawArgs.map(x=>args[x] ?? x.replace(/^\(list (.*)\)$/,'[$1]').replace(/^\(list\)$/,'[]'));
const member = (form, rawArgs) => form + '(' + lucidArgs(rawArgs).join(', ') + ')';
function direct(name,type,raw,lucid,expected,opts = {}) {
  add(name,raw,expected,{type,lucid,...opts});
}
for (const [name,operator,expected] of [
  ['*','*','u21'],['+','+','u10'],['-','-','u4'],['/','/','u2'],['mod','%','u1'],
  ['is-eq','==','false'],
]) native(name,name==='is-eq'?'bool':'uint',['u7','u3'],expected,'7u '+operator+' 3u');
for (const [op,expected] of [['<','false'],['<=','false'],['>','true'],['>=','true']])
  native(op,'bool',['u7','u3'],expected,'7u '+op+' 3u');
direct('and','bool','(and true false)','true && false','false');
direct('or','bool','(or true false)','true || false','true');
native('not','bool',['false'],'true','!false');
// The bitwise operators and `**` (v0.14); `^` alone is `xor`, a chain of three `bit-xor`.
for (const [name,values,expected,lucid] of [
  ['bit-and',['u7','u3'],'u3','7u & 3u'],['bit-or',['u6','u3'],'u7','6u | 3u'],['bit-xor',['u7','u3','u1'],'u5','7u ^ 3u ^ 1u'],
  ['bit-shift-left',['u3','u1'],'u6','3u << 1u'],['bit-shift-right',['u6','u1'],'u3','6u >> 1u'],
  ['pow',['u3','u2'],'u9','3u ** 2u'],['log2',['u5'],'u2','5u.log2()'],['sqrti',['u6'],'u2','6u.sqrt()'],
  ['xor',['u7','u3'],'u4','7u ^ 3u'],
]) native(name,'uint',values,expected,lucid);
native('bit-not','int',['0'],'-1','~0');
for (const [suffix,type,expected] of [
  ['int-be','int','258'],['int-le','int','513'],['uint-be','uint','u258'],['uint-le','uint','u513'],
]) native('buff-to-'+suffix,type,['0x0102'],expected,'0x0102.to_'+suffix.replace('-','_')+'()');
native('to-int','int',['u7'],'7','7u.to_int()');
native('to-uint','uint',['7'],'u7','7.to_uint()');
native('int-to-ascii','Ascii<40>',['u7'],'"7"','7u.to_ascii()');
native('int-to-utf8','Utf8<40>',['u7'],'u"7"','7u.to_utf8()');
native('string-to-int?','int?',['"-7"'],'(some -7)','"-7".parse_int()');
native('string-to-uint?','uint?',['"7"'],'(some u7)','"7".parse_uint()');
for (const [name,size] of [['hash160',20],['sha256',32],['sha512',64],['sha512/256',32],['keccak256',32]])
  native(name,'Buff<'+size+'>',['0x0102'],new RegExp('^0x[0-9a-f]{'+(size*2)+'}$'),'0x0102.'+name.replace('/','_')+'()');
native('default-to','uint',['u7','(some u3)'],'u3','some(3u) ?? 7u');
native('is-none','bool',['(some u3)'],'false','some(3u).is_none()');
native('is-some','bool',['(some u3)'],'true','some(3u).is_some()');
native('is-err','bool',['(err u5)'],'true','err(5u).is_err()');
native('is-ok','bool',['(ok u3)'],'true','ok(3u).is_ok()');
native('some','uint?',['u3'],'(some u3)','some(3u)');
native('ok','Result<uint,uint>',['u3'],'(ok u3)','ok(3u)');
native('err','Result<uint,uint>',['u5'],'(err u5)','err(5u)');
native('unwrap-panic','uint',['(some u3)'],'u3','some(3u)!');
native('unwrap-err-panic','uint',['(err u5)'],'u5','err(5u).err()!');
native('unwrap!','uint',['(some u3)','u7'],'u3','some(3u) ?? return 7u');
native('unwrap-err!','uint',['(err u5)','u7'],'u5','err(5u).err() ?? return 7u');
add('try!','(some (try! (some u3)))','(some u3)',{type:'uint?',lucid:'some(some(3u)?)',
  qualified:'some('+qualified('try!',['some(3u)'])+')'});
native('len','uint',['"abc"'],'u3','"abc".len()');
// Aliases (alias_of): Lucid writes the form of the name with `?`, which it emits.
native('element-at','Ascii<1>?',['"abc"','u1'],'(some "b")','"abc"[1u]');
native('element-at?','Ascii<1>?',['"abc"','u1'],'(some "b")','"abc".element_at(1u)');
native('index-of','uint?',['"abc"','"c"'],'(some u2)','"abc".index_of("c")');
native('index-of?','uint?',['"abc"','"c"'],'(some u2)','"abc".index_of("c")');
native('merge','Merged',['(tuple (a u1))','(tuple (b u2))'],'(tuple (a u1) (b u2))','{ ...{ a: 1u }, b: 2u }');
const encoded = '0x0100000000000000000000000000000001';
add('to-consensus-buff?','(is-eq (to-consensus-buff? u1) (some '+encoded+'))','true',{type:'bool',
  lucid:'to_consensus_buff(1u) == some('+encoded+')',
  qualified:qualified('to-consensus-buff?',['1u'])+' == some('+encoded+')'});
const zeros = n => '0x'+'00'.repeat(n);
// The roots of v0.14: the arguments in Clarity's order.
for (const [name,type,rawArgs,expected,form] of [
  ['ed25519-verify','bool',['0x01',zeros(64),zeros(32)],'false','ed25519.verify'],
  ['secp256k1-decompress?','Result<Buff<65>,uint>',[zeros(33)],/^\(err u\d+\)$/,'secp256k1.decompress'],
  ['get-bitcoin-tx-output?','Result<Output,uint>',['0x00','u0'],/^\(err u\d+\)$/,'bitcoin.tx_output'],
  ['verify-merkle-proof','bool',[zeros(32),zeros(32),'u0','u1','(list)'],'true','bitcoin.verify_merkle_proof'],
]) native(name,type,rawArgs,expected,member(form,rawArgs));
for (const [name,type,expected,lucid] of [
  ['true','bool','true','true'],['false','bool','false','false'],['none','uint?','none','none'],
  ['tx-sender','principal',/^ST/,'tx.sender'],['contract-caller','principal',/^ST/,'contract.caller'],
  ['burn-block-height','uint',/^u\d+$/,'block.burn_height'],['chain-id','uint',/^u\d+$/,'chain.id'],
  ['current-contract','principal',/\.probe$/,'contract.self'],
  ['is-in-mainnet','bool','false','chain.is_mainnet'],['is-in-regtest','bool',/^(true|false)$/,'chain.is_regtest'],
  ['stacks-block-height','uint',/^u\d+$/,'block.height'],
  ['stacks-block-time','uint',/^u\d+$/,'block.time'],['stx-liquid-supply','uint',/^u\d+$/,'stx.liquid_supply'],
  ['tenure-height','uint',/^u\d+$/,'block.tenure_height'],['tx-sponsor?','principal?','none','tx.sponsor'],
]) add(name,name,expected,{type,lucid,qualified:path(name)});
direct('get','uint','(get a (tuple (a u3)))','{ a: 3u }.a','u3');
direct('tuple','Pair','(tuple (a u3))','{ a: 3u }','(tuple (a u3))');
direct('if','uint','(if true u3 u7)','if true { 3u } else { 7u }','u3');
add('let','(let ((amount u3)) (+ amount u1))','u4',{type:'uint',body:'let amount = 3u; return amount + 1u;'});
add('begin','(begin (var-set counter u3) (var-get counter))','u3',{type:'uint',body:'counter = 3u; return counter;',qualified:qualified('begin',['clarity<bool> { (var-set counter u3) }','counter'])});
add('asserts!','(begin (asserts! false (err u5)) (ok u3))','(err u5)',{type:'Result<uint,uint>',body:'require(false, err(5u)); return ok(3u);'});
direct('match','uint','(match (some u3) n n u0)','match some(3u) { some(n) => n, none => 0u }','u3');
native('print','uint',['u3'],'u3','print(3u)');
direct('var-get','uint','(var-get counter)','counter','u3');
add('var-set','(var-set counter u5)','true',{type:'bool',body:'counter = 5u; return true;'});
for (const [name,type,raw,lucid,expected] of [
  ['map-set','bool','(map-set ledger u1 u3)','ledger.set(1u, 3u)','true'],
  ['map-insert','bool','(map-insert ledger u2 u5)','ledger.insert(2u, 5u)','true'],
  ['map-get?','uint?','(map-get? ledger u1)','ledger[1u]','(some u3)'],
  ['map-delete','bool','(map-delete ledger u2)','ledger.delete(2u)','true'],
  ['ft-mint?','Result<bool,uint>','(ft-mint? coin u7 tx-sender)','coin.mint(7u, tx.sender)','(ok true)'],
  ['ft-get-balance','uint','(ft-get-balance coin tx-sender)','coin.balance_of(tx.sender)','u7'],
  ['ft-get-supply','uint','(ft-get-supply coin)','coin.total_supply()','u7'],
  ['ft-transfer?','Result<bool,uint>','(ft-transfer? coin u2 tx-sender .service)','coin.transfer(2u, tx.sender, .service)','(ok true)'],
  ['nft-mint?','Result<bool,uint>','(nft-mint? art u1 tx-sender)','art.mint(1u, tx.sender)','(ok true)'],
  ['nft-get-owner?','principal?','(nft-get-owner? art u1)', 'art.owner_of(1u)',/^\(some ST/],
  ['nft-transfer?','Result<bool,uint>','(nft-transfer? art u1 tx-sender .service)','art.transfer(1u, tx.sender, .service)','(ok true)'],
]) direct(name,type,raw,lucid,expected);
direct('contract-call?','Result<uint,uint>','(contract-call? .service read u7)','.service.read(7u)','(ok u7)');
export const traitCall={name:'contract-call?',raw:'(contract-call? target read u3)',lucid:'target.read(3u)',type:'Result<uint,uint>', parameter:true,expected:'(ok u3)'};
export const matchCases=[
  {name:'match',type:'uint',raw:'(match (if false (some u3) none) n n (+ u6 u1))',lucid:'(if false { some(3u) } else { none }) ?? (6u + 1u)',expected:'u7'},
  {name:'match',type:'uint',raw:'(begin (match (some u3) n (var-set counter n) true) (var-get counter))',body:'if let some(n) = some(3u) { counter = n; } return counter;',expected:'u3'},
];
// Functions whose arguments are all evaluated: a Lucid spelling where one exists, and the
// qualified call. The qualified arguments are the raw ones, translated by `args`.
for (const [name,type,rawArgs,expected,lucid] of [
  ['append','List<uint,2>',['(list u1)','u2'],'(list u1 u2)','[1u].append(2u)'],
  ['concat','Ascii<3>',['"a"','"bc"'],'"abc"','"a".concat("bc")'],
  ['contract-hash?','Result<Buff<32>,uint>',['.service'],/^\(ok 0x[0-9a-f]{64}\)$/,'contract.hash(.service)'],
  ['is-standard','bool',['tx-sender'],'true','tx.sender.is_standard()'],
  ['list','List<uint,2>',['u1','u2'],'(list u1 u2)','[1u, 2u]'],
  ['principal-construct?','Result<principal,ConstructError>',['0x1a',zeros(20)],/^\(ok ST/,'principal.construct(0x1a, '+zeros(20)+')'],
  ['principal-destruct?','Result<Parts,Parts>',['tx-sender'],/^\(ok \(tuple /,'tx.sender.destruct()'],
  ['principal-of?','Result<principal,uint>',['0x0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798'],/^\(ok ST/,'principal.of(0x0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798)'],
  ['replace-at?','Ascii<3>?',['"abc"','u1','"z"'],'(some "azc")','"abc".replace_at(1u, "z")'],
  ['secp256k1-recover?','Result<Buff<33>,uint>',[zeros(32),zeros(65)],/^\(err u\d+\)$/,'secp256k1.recover('+zeros(32)+', '+zeros(65)+')'],
  ['secp256k1-verify','bool',[zeros(32),zeros(64),zeros(33)],'false','secp256k1.verify('+[zeros(32),zeros(64),zeros(33)].join(', ')+')'],
  ['secp256r1-verify','bool',[zeros(32),zeros(64),zeros(33)],'false','secp256r1.verify('+[zeros(32),zeros(64),zeros(33)].join(', ')+')'],
  ['slice?','Ascii<4>?',['"abcd"','u1','u3'],'(some "bc")','"abcd".slice(1u, 3u)'],
  ['stx-account','Account',['tx-sender'],/^\(tuple /,'stx.account(tx.sender)'],
  ['stx-burn?','Result<bool,uint>',['u1','tx-sender'],'(ok true)','stx.burn(1u, tx.sender)'],
  ['stx-get-balance','uint',['tx-sender'],/^u[1-9]\d*$/,'stx.balance_of(tx.sender)'],
  ['stx-transfer-memo?','Result<bool,uint>',['u1','tx-sender','.service','0x01'],'(ok true)','stx.transfer_memo(1u, tx.sender, .service, 0x01)'],
  ['stx-transfer?','Result<bool,uint>',['u1','tx-sender','.service'],'(ok true)','stx.transfer(1u, tx.sender, .service)'],
  ['to-ascii?','Result<Ascii<3>,uint>',['u"abc"'],'(ok "abc")','u"abc".to_ascii()'],
]) native(name,type,rawArgs,expected,lucid,{args:rawArgs.map(x=>args[x] ?? x.replace(/^\(list (.*)\)$/,'[$1]').replace(/\bu(\d+)\b/g,'$1u'))});
// A type or a property name occupies an argument (v0.12): the type is written between angle
// brackets, the property after the call. A block not produced yet reads none.
for (const [name,type,raw,lucid,expected] of [
  ['from-consensus-buff?','bool?','(from-consensus-buff? bool 0x03)','from_consensus_buff<bool>(0x03)','(some true)'],
  ['get-burn-block-info?','Buff<32>?','(get-burn-block-info? header-hash u999999)','block.burn_info(999999).header_hash','none'],
  ['get-stacks-block-info?','uint?','(get-stacks-block-info? time u999999)','block.info(999999).time','none'],
  ['get-tenure-info?','uint?','(get-tenure-info? time u999999)','block.tenure_info(999999).time','none'],
]) direct(name,type,raw,lucid,expected);
// Lists: the function is given by its name (function of the contract, or simple native after
// `clarity::`), the bound of as_max_len is a literal.
for (const [name,type,raw,lucid,expected] of [
  ['map','List<uint,3>','(map inc (list u1 u2 u3))','[1u, 2u, 3u].map(inc)','(list u2 u3 u4)'],
  ['filter','List<uint,3>','(filter keep (list u1 u2 u3))','[1u, 2u, 3u].filter(keep)','(list u2 u3)'],
  ['fold','uint','(fold + (list u1 u2 u3) u0)','[1u, 2u, 3u].fold(clarity::`+`, 0u)','u6'],
  ['as-max-len?','Ascii<4>?','(as-max-len? "abc" u4)','"abc".as_max_len(4)','(some "abc")'],
]) direct(name,type,raw,lucid,expected);
// Asset outflows: the body is Lucid, the allocations follow `with`.
for (const [name,type,raw,expected,lucid] of [
  ['as-contract?','Result<uint,uint>','(as-contract? () u3)','(ok u3)','as contract { 3u }'],
  ['restrict-assets?','Result<uint,uint>','(restrict-assets? tx-sender () u3)','(ok u3)','restrict assets of tx.sender { 3u }'],
  ['ft-burn?','Result<bool,uint>','(ft-burn? coin u1 tx-sender)','(ok true)','coin.burn(1u, tx.sender)'],
  ['nft-burn?','Result<bool,uint>','(nft-burn? art u8 tx-sender)','(err u3)','art.burn(8u, tx.sender)'],
]) direct(name,type,raw,lucid,expected);
add('contract-of','(contract-of target)',/\.service$/,{type:'principal',lucid:'contract.of(target)',parameter:true});
for (const [name,form,lucid] of [
  ['with-stx','(with-stx u1)','stx(1u)'],['with-nft','(with-nft current-contract "art" (list u1))','nft(art, [1u])'],
  ['with-ft','(with-ft current-contract "coin" u1)','ft(coin, 1u)'],['with-pox','(with-pox)','pox'],
  ['with-staking','(with-staking u1)','staking(1u)'],
  ['with-all-assets-unsafe','(with-all-assets-unsafe)','all_assets_unsafe'],
]) direct(name,'Result<uint,uint>','(as-contract? ('+form+') u3)','as contract with '+lucid+' { 3u }','(ok u3)');
// Other forms of asset outflows: token of another contract, "*", combined allocations,
// overflow (index of the allocation, u128 without allocation), body with several statements.
export const assetCases=[
  {name:'with-ft',type:'Result<uint,uint>',raw:'(as-contract? ((with-ft .service "*" u1)) u3)',lucid:'as contract with ft(.service, "*", 1u) { 3u }',expected:'(ok u3)'},
  {name:'with-nft',type:'Result<uint,uint>',raw:'(restrict-assets? tx-sender ((with-nft .service "art" (list u1 u2)) (with-stx u1)) u3)',lucid:'restrict assets of tx.sender with nft(.service, "art", [1u, 2u]), stx(1u) { 3u }',expected:'(ok u3)'},
  {name:'with-stx',type:'Result<bool,uint>',raw:'(restrict-assets? tx-sender ((with-ft current-contract "coin" u9) (with-stx u1)) (try! (stx-transfer? u2 tx-sender .service)))',lucid:'restrict assets of tx.sender with ft(coin, 9u), stx(1u) { stx.transfer(2u, tx.sender, .service)? }',expected:'(err u1)'},
  {name:'restrict-assets?',type:'Result<bool,uint>',raw:'(restrict-assets? tx-sender () (try! (stx-transfer? u1 tx-sender .service)))',lucid:'restrict assets of tx.sender { stx.transfer(1u, tx.sender, .service)? }',expected:'(err u128)'},
  {name:'restrict-assets?',type:'Result<uint,uint>',raw:'(restrict-assets? tx-sender ((with-stx u2)) (try! (stx-transfer? u2 tx-sender .service)) true (stx-get-balance .service))',body:'return restrict assets of tx.sender with stx(2u) { stx.transfer(2u, tx.sender, .service)?; stx.balance_of(.service) };',expected:/^\(ok u[1-9]\d*\)$/},
  {name:'as-contract?',type:'Result<principal,uint>',raw:'(as-contract? () tx-sender)',lucid:'as contract { tx.sender }',expected:/^\(ok S[A-Z0-9]+\.probe\)$/},
];
// `?? return`: exit on none in a let, then on err in the middle of an expression.
export const exitCases=[
  {name:'unwrap!',type:'Result<uint,uint>',raw:'(ok (unwrap! (map-get? ledger u9) (err u5)))',body:'let found = ledger[9u] ?? return err(5u); return ok(found);',expected:'(err u5)'},
  {name:'unwrap!',type:'uint',raw:'(+ (unwrap! (if true (err u5) (ok u3)) u7) u1)',lucid:'((if true { err(5u) } else { ok(3u) }) ?? return 7u) + 1u',expected:'u7'},
];
// Other positions of the standard library forms: `!` before `==`, empty list, value methods
// on a list, a map and a response.
export const standardCases=[
  {name:'unwrap-panic',type:'bool',raw:'(is-eq (unwrap-panic (map-get? ledger u1)) u3)',lucid:'ledger[1u]! == 3u',expected:'true'},
  {name:'unwrap-panic',type:'uint',raw:'(unwrap-panic (if true (ok u3) (err u5)))',lucid:'(if true { ok(3u) } else { err(5u) })!',expected:'u3'},
  {name:'list',type:'uint',raw:'(len (list))',lucid:'[].len()',expected:'u0'},
  {name:'list',type:'List<List<uint,2>,2>',raw:'(list (list u1 u2) (list))',lucid:'[[1u, 2u], []]',expected:'(list (list u1 u2) (list ))'},
  {name:'concat',type:'List<uint,3>',raw:'(concat (list u1) (list u2 u3))',lucid:'[1u].concat([2u, 3u])',expected:'(list u1 u2 u3)'},
  {name:'index-of?',type:'uint?',raw:'(index-of? (list u1 u2) u2)',lucid:'[1u, 2u].index_of(2u)',expected:'(some u1)'},
  {name:'element-at?',type:'uint?',raw:'(element-at? (list u1 u2) u5)',lucid:'[1u, 2u].element_at(5u)',expected:'none'},
  {name:'len',type:'uint',raw:'(len (append (list u1) u2))',lucid:'[1u].append(2u).len()',expected:'u2'},
  {name:'is-none',type:'bool',raw:'(is-none (map-get? ledger u9))',lucid:'ledger[9u].is_none()',expected:'true'},
  // Lists: brackets on a sequence, n-ary map, chained named functions, exceeded bound.
  {name:'element-at?',type:'uint?',raw:'(element-at? (list u1 u2) u1)',lucid:'[1u, 2u][1u]',expected:'(some u2)'},
  {name:'element-at?',type:'Ascii<1>?',raw:'(element-at? "abc" u3)',lucid:'"abc"[3u]',expected:'none'},
  {name:'map',type:'List<uint,2>',raw:'(map + (list u1 u2 u3) (list u10 u20))',lucid:'[1u, 2u, 3u].map(clarity::`+`, [10u, 20u])',expected:'(list u11 u22)'},
  {name:'map',type:'List<bool,3>',raw:'(map keep (map inc (list u0 u1 u2)))',lucid:'[0u, 1u, 2u].map(inc).map(keep)',expected:'(list false true true)'},
  {name:'filter',type:'uint',raw:'(len (filter keep (map inc (list u0 u1 u2))))',lucid:'[0u, 1u, 2u].map(inc).filter(keep).len()',expected:'u2'},
  {name:'fold',type:'bool',raw:'(fold and (map keep (list u2 u3)) true)',lucid:'[2u, 3u].map(keep).fold(clarity::and, true)',expected:'true'},
  {name:'as-max-len?',type:'List<uint,1>?',raw:'(as-max-len? (list u1 u2) u1)',lucid:'[1u, 2u].as_max_len(1)',expected:'none'},
  {name:'slice?',type:'List<uint,3>?',raw:'(slice? (list u1 u2 u3) u1 u3)',lucid:'[1u, 2u, 3u].slice(1u, 3u)',expected:'(some (list u2 u3))'},
  {name:'replace-at?',type:'List<uint,2>?',raw:'(replace-at? (list u1 u2) u5 u9)',lucid:'[1u, 2u].replace_at(5u, 9u)',expected:'none'},
  {name:'is-ok',type:'bool',raw:'(is-ok (stx-transfer? u0 tx-sender .service))',lucid:'stx.transfer(0u, tx.sender, .service).is_ok()',expected:'false'},
];
// Storage (v0.11): an assigned map entry, a compound assignment, a spread that replaces a field
// (the literal takes the type of the replaced field).
export const storageCases=[
  {name:'map-set',type:'bool',raw:'(begin (map-set ledger u4 u6) (is-eq (map-get? ledger u4) (some u6)))',body:'ledger[4u] = 6u; return ledger[4u] == some(6u);',expected:'true'},
  {name:'var-set',type:'uint',raw:'(begin (var-set counter (+ (var-get counter) u2)) (var-get counter))',body:'counter += 2u; return counter;',expected:'u5'},
  {name:'merge',type:'Pair',raw:'(merge (tuple (a u1)) (tuple (a u3)))',lucid:'{ ...{ a: 1u }, a: 3 }',expected:'(tuple (a u3))'},
];
// Blocks and encoding (v0.12): a struct decoded, a field of pox_addrs read through the optional,
// an encoding typed Buff<17>?.
export const blockCases=[
  {name:'from-consensus-buff?',type:'Pair?',raw:'(from-consensus-buff? (tuple (a uint)) 0x0c0000000101610100000000000000000000000000000003)',
    lucid:'from_consensus_buff<Pair>(0x0c0000000101610100000000000000000000000000000003)',expected:'(some (tuple (a u3)))'},
  {name:'get-burn-block-info?',type:'uint?',raw:'(get payout (get-burn-block-info? pox-addrs u999999))',lucid:'block.burn_info(999999).pox_addrs.payout',expected:'none'},
  {name:'to-consensus-buff?',type:'Buff<17>?',raw:'(to-consensus-buff? u1)',lucid:'to_consensus_buff(1u)',expected:'(some '+encoded+')'},
];
export const expressions=[...cases.values(),traitCall,...matchCases,...exitCases,...standardCases,...assetCases,...storageCases,...blockCases];
