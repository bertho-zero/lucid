export const declarations = [
  ['define-trait','traits','interface reader { fn read(n: uint): Result<uint,uint>; }','(define-trait reader ((read (uint) (response uint uint))))'],
  // In the header of the contract.
  ['impl-trait','service','implements .traits::reader','(impl-trait .traits.reader)'],
  ['define-public','service','public fn read(n: uint): Result<uint,uint> { return ok(n); }','(define-public (read (n uint)) (ok n))'],
  // At the top of the file; emitted because a type names `Reader`.
  ['use-trait','probe','import { reader as Reader } from .traits;','(use-trait Reader .traits.reader)'],
  ['define-constant','probe','const ONE = 1u;','(define-constant ONE u1)'],
  ['define-data-var','probe','state counter: uint = 0u;','(define-data-var counter uint u0)'],
  ['define-map','probe','map ledger: Map<uint,uint>;','(define-map ledger uint uint)'],
  ['define-fungible-token','probe','fungible coin: Token(max_supply: 1_000_000);','(define-fungible-token coin u1000000)'],
  ['define-non-fungible-token','probe','nonfungible art: Token<uint>;','(define-non-fungible-token art uint)'],
  ['define-private','probe','private fn inc(n: uint): uint { return n + ONE; }','(define-private (inc (n uint)) (+ n ONE))'],
  ['define-read-only','probe','readonly fn keep(n: uint): bool { return n > ONE; }','(define-read-only (keep (n uint)) (> n ONE))'],
];
export const names = ['traits','service','probe'];
export function buildSources(mode,probes) {
  const sources = Object.fromEntries(names.map(name=>[name,[]]));
  sources.probe.push('struct Pair { a: uint }','struct Merged { a: uint, b: uint }',
    'struct Output { script: Buff<1024>, amount: uint, txid: Buff<32> }',
    'struct Account { locked: uint, unlock_height: uint, unlocked: uint }',
    'struct Parts { hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }',
    // The VM spells this field with an underscore: backticks keep it as is.
    'struct ConstructError { `error_code`: uint, value: principal? }');
  for (const [,contract,lucid,raw] of declarations)
    sources[contract].push(mode==='lucid'?lucid:'clarity { '+raw+' }');
  for (const [i,c] of probes.entries()) {
    const method='case'+i;
    const expression=c[mode];
    const body=mode==='lucid' && c.body;
    if (mode!=='raw' && (expression || body)) {
      const params=c.parameter?'target: Trait<Reader>':'';
      sources.probe.push('private fn '+method+'('+params+'): '+c.type+' { '+(body || 'return '+expression+';')+' }');
    } else {
      const params=c.parameter?' (target <Reader>)':'';
      sources.probe.push('clarity { (define-private ('+method+params+') '+c.raw+') }');
    }
  }
  // The label of a contract is in PascalCase; the manifest gives the deployment name. An
  // import stands before `contract`, `implements` in its header.
  const label=name=>name[0].toUpperCase()+name.slice(1);
  const source=lines=>{
    const imports=lines.filter(l=>l.startsWith('import ')).map(l=>l+'\n').join('');
    const header=lines.filter(l=>l.startsWith('implements ')).map(l=>' '+l).join('');
    const body=lines.filter(l=>!l.startsWith('import ') && !l.startsWith('implements '));
    return [imports,header,body.join('\n')];
  };
  return Object.fromEntries(Object.entries(sources).map(([name,lines])=>{
    const [imports,header,body]=source(lines);
    return [name,imports+'contract '+label(name)+header+' {\n'+body+'\n}\n'];
  }));
}
