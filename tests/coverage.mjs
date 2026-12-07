import assert from 'node:assert/strict';
import {execFileSync, spawnSync} from 'node:child_process';
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {Cl, cvToString} from '@stacks/transactions';
import {initSimnet} from '@stacks/clarinet-sdk';
import {expressions} from './coverage/cases.mjs';
import {declarations, names, buildSources} from './coverage/fixtures.mjs';
import {renderMatrix} from './coverage/report.mjs';
import {qualified} from './names.mjs';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const bin=v=>v.includes('/')?resolve(v):v;
const compiler=bin(process.env.LUCIDC || join(root,'target/release/lucidc'));
const clarinet=bin(process.env.CLARINET || 'clarinet');
const args=process.argv.slice(2);
const exportProjects=args.length===2 && args[0]==='--examples' && args[1];
assert.ok(args.length===0 || (args.length===1 && args[0]==='--write') || exportProjects,
  'Usage: node tests/coverage.mjs [--write | --examples NEW_DIRECTORY]');
const work=mkdtempSync(join(tmpdir(),'lucid-coverage-'));
const registry=JSON.parse(readFileSync(join(root,'src','primitives.json'),'utf8'));
const get=(cmd,args)=>execFileSync(cmd,args,{encoding:'utf8',stdio:['ignore','pipe','pipe']}).trim();
const byName=new Map(registry.entries.map(r=>[r.clarity_name,r]));
const samples=new Map();
for (const c of expressions) {
  if (!samples.has(c.name)) samples.set(c.name,[]);
  samples.get(c.name).push(c);
}
for (const [name,,lucid,raw] of declarations) {
  assert.ok(!samples.has(name));
  samples.set(name,[{name,lucid,raw,declaration:true}]);
}
const report=registry.entries.map(r=>({...r,samples:samples.get(r.clarity_name)||[],versions:[]}));
// Only generation target: Clarity 7 at epoch 4.1. The registry keeps the version bounds of
// each entry; verify.py and conformance.mjs check them from Clarity 1 to 7.
const targets=[[7,'4.1']];
const status=new Map(report.map(r=>[r.clarity_name,r.versions]));
const inVersion=(r,v)=>r.introduced_in<=v && (r.removed_in===null || v<r.removed_in);
const qualifiedAllowed=r=>r.kind==='keyword'||r.args==='evaluated';

function checkSignatures() {
  for(const r of registry.entries) {
    if(r.kind==='keyword') continue;
    const doc=get(clarinet,['docs','--',r.clarity_name]);
    const match=doc.match(/## Usage\s+`{3}clarity\n([\s\S]+?)\n`{3}/);
    assert.ok(match,'Clarinet usage missing for '+r.clarity_name);
    // Clarinet documents these historical spellings under their modern aliases.
    const expected=['element-at','index-of'].includes(r.clarity_name)
      ?match[1].replace('('+r.clarity_name+'?', '('+r.clarity_name):match[1];
    assert.equal(r.signature,expected,'Registry signature · '+r.clarity_name);
  }
}
function checkInventory(version) {
  const active=registry.entries.filter(r=>inVersion(r,version));
  const documented=get(clarinet,['docs','-c',String(version)]).split('## Functions\n')[1].split('\n')
    .filter(l=>l && !l.startsWith('#')).map(l=>l.split(' ')[0]).sort();
  assert.deepEqual(active.map(r=>r.clarity_name).sort(),documented,'Clarinet inventory '+version);
  for (const r of active) {
    const variants=samples.get(r.clarity_name);
    assert.ok(variants?.length,'Missing probe: '+r.clarity_name);
    const lucid=variants.some(c=>c.lucid || c.body), qualified=variants.some(c=>c.qualified);
    assert.equal(qualified,qualifiedAllowed(r),'Qualified form: '+r.clarity_name);
    // An alias (v0.14, `alias_of`): another name of an active entry that has a Lucid form, which
    // emits the name of that entry.
    if(r.alias_of) {
      const target=byName.get(r.alias_of);
      assert.ok(target && inVersion(target,version) && !target.lucid_name.startsWith('clarity'),'Alias of '+r.alias_of+': '+r.clarity_name);
      assert.ok(lucid,'Alias without its Lucid form: '+r.clarity_name);
      continue;
    }
    const family=r.lucid_name.startsWith('clarity<T>')?'raw':r.lucid_name.startsWith('clarity::')?'qualified':'lucid';
    assert.equal(family,lucid?'lucid':qualified?'qualified':'raw','Registry spelling: '+r.clarity_name);
  }
  for(const name of samples.keys()) assert.ok(byName.has(name),'Unknown probe: '+name);
  return active;
}

// Inspect the emitted operation in its specific function, including special forms in allowance lists.
// A tuple `{ k: v, … }` is read as the parser of Clarity expands it, `(tuple (k v) …)`.
function forms(source) {
  const root=[],stack=[root];
  for(const token of source.match(/;;[^\n]*|u?"(?:\\.|[^"\\])*"|[(){},]|[^\s(){},]+/g) || []) {
    if(token.startsWith(';;')) continue;
    if(token==='('||token==='{') { const list=token==='{'?Object.assign(['tuple'],{braces:true}):[]; stack.at(-1).push(list); stack.push(list); }
    else if(token===')') { assert.ok(stack.length>1 && !stack.at(-1).pair); stack.pop(); }
    else if(token===','||token==='}') {
      if(stack.at(-1).pair) stack.pop();
      if(token==='}') { assert.ok(stack.at(-1).braces); stack.pop(); }
    }
    else if(stack.at(-1).braces && token.endsWith(':')) { const pair=Object.assign([token.slice(0,-1)],{pair:true}); stack.at(-1).push(pair); stack.push(pair); }
    else stack.at(-1).push(token);
  }
  assert.equal(stack.length,1);
  return root;
}
function contains(node,name,keyword) {
  if(!Array.isArray(node)) return keyword && node===name;
  return (!keyword && node[0]===name) || node.some(child=>contains(child,name,keyword));
}
function checkEmitted(manifest,probes,mode) {
  const contracts=Object.fromEntries(names.map(name=>[name,forms(readFileSync(join(dirname(manifest),'contracts',name+'.clar'),'utf8'))]));
  for(const [name,contract] of declarations) assert.ok(contracts[contract].some(f=>f[0]===name),name);
  const functions=new Map(contracts.probe.filter(f=>f[0]==='define-private').map(f=>[f[1][0],f[2]]));
  probes.forEach((c,i)=>{
    // The Lucid form of an alias emits the entry it is an alias of.
    const entry=byName.get(c.name);
    const name=mode==='lucid' && c.lucid && entry.alias_of || c.name;
    assert.ok(contains(functions.get('case'+i),name,entry.kind==='keyword'),'Emitted case'+i+' omits '+name);
  });
}
function checkQualifiedRejections(active, version, epoch) {
  const path=join(work,'unsupported.luc');
  for(const r of registry.entries) {
    if(active.includes(r) && qualifiedAllowed(r)) continue;
    const name=r.clarity_name;
    const form=qualified(name)+(r.kind==='keyword'?'':'()');
    writeFileSync(path,'contract Rejected { private fn probe(): bool { return '+form+'; } }');
    const cmd=spawnSync(compiler,[path,'--clarinet',clarinet,'--epoch',epoch],{encoding:'utf8'});
    assert.equal(cmd.status,1,name+' should be rejected');
    const expected=inVersion(r,version)?'requires its Clarity syntactic position':'is unavailable in Clarity '+version;
    assert.ok(cmd.stderr.includes('`'+name+'` '+expected),cmd.stderr);
  }
}
function checkValue(c,value) {
  if(typeof c.expected==='string') assert.equal(value,c.expected,c.name);
  else assert.match(value,c.expected,c.name);
}
function writeProject(parent,mode,version,epoch,probes) {
  const folder=join(parent,'v'+version+'-'+mode);
  mkdirSync(folder);
  for (const [name,src] of Object.entries(buildSources(mode,probes))) writeFileSync(join(folder,name+'.luc'),src);
  const input=join(folder,'lucid.json');
  writeFileSync(input,JSON.stringify({epoch,contracts:names.map(name=>({name,source:name+'.luc'}))}));
  return input;
}
async function runMode(mode,version,epoch,probes,reference) {
  const input=writeProject(work,mode,version,epoch,probes);
  const manifest=get(compiler,['build','--manifest',input,'--clarinet',clarinet]);
  checkEmitted(manifest,probes,mode);
  const vm=await initSimnet(manifest,true);
  const records=[];
  for(const [i,c] of probes.entries()) {
    const inputs=c.parameter?[Cl.contractPrincipal(vm.deployer,'service')]:[];
    const receipt=vm.callPrivateFn('probe','case'+i,inputs,vm.deployer);
    const value=cvToString(receipt.result);
    checkValue(c,value);
    const record={value, events:receipt.events};
    // Simnet initializes its clock on startup. Its absolute timestamp is environment-dependent.
    // The code hash of `.service` is that of its code, written in Lucid in the Lucid project.
    const local=c.name==='stacks-block-time' || (mode==='lucid' && c.name==='contract-hash?');
    if(reference && (c[mode] || (mode==='lucid' && c.body)) && !local)
      assert.deepEqual(record,reference[i],mode+' · '+c.name);
    records.push(record);
  }
  console.log('Clarity '+version+' · '+mode+' · '+probes.length+' calls');
  return records;
}

try {
  assert.equal(get(compiler,['--version']),'lucidc '+registry.lucid_version);
  assert.match(get(clarinet,['--version']),/\b4\.2\.0\b/);
  checkSignatures();
  for(const [version,epoch] of targets) {
    const active=checkInventory(version);
    const probes=expressions.filter(c=>inVersion(byName.get(c.name),version));
    checkQualifiedRejections(active,version,epoch);
    const reference=await runMode('raw',version,epoch,probes);
    await runMode('lucid',version,epoch,probes,reference);
    await runMode('qualified',version,epoch,probes,reference);
    for(const r of active) status.get(r.clarity_name).push(version);
  }
  const html=renderMatrix(report,registry);
  const dest=join(root,'docs','coverage-matrix.html');
  if(args[0]==='--write') writeFileSync(dest,html);
  else assert.equal(readFileSync(dest,'utf8'),html,'The delivered matrix differs from the results');
  if(exportProjects) {
    const output=resolve(exportProjects);
    mkdirSync(output);
    for (const [version,epoch] of targets) {
      const probes=expressions.filter(c=>inVersion(byName.get(c.name),version));
      for(const mode of ['lucid','qualified','raw']) writeProject(output,mode,version,epoch,probes);
    }
    console.log('Example projects: '+output);
  }
  console.log('Matrix checked · '+registry.entries.length+' entries');
} catch(error) {
  if(error.stderr) console.error(error.stderr.toString());
  throw error;
} finally {
  rmSync(work,{recursive:true,force:true});
}
