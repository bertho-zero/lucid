// Clarinet's check in JavaScript (v0.16, step 16f): what the playground gives the module that
// wasm/clarinet/build.sh builds (its bindings, clarinet.js, export `check`), for a project that
// lucidc.wasm has built, and what it takes back. The order of deployment: the SIP traits at their
// address; then the Clarity dependencies of the manifest, each in the epoch and the version of
// Clarity of the `.json` beside it (4.1 and 7 without one), at its address (`SP….name`) or the
// deployer's, and the contracts written in Lucid, in 4.1, at the deployer's address or at the id
// that names one (`SP….name`, v0.17, step 17j), unlinted, as `lucidc build` gives Clarinet such a
// contract, a requirement: the epochs in their order, each contract after those that it calls. The same order deploys the project in the SDK of the run panel
// (site/src/playground/main.js). Then what Clarinet found, by contract, as the fields `clarinet`
// and `clarinet_annotated` of lucidc's `build` take it (src/playground.rs).
//
//   import {checkProject, prepare} from './clarinet.mjs';
//   const glue = await import('…/clarinet.js');   // then glue.initSync or glue.default
//   prepare(glue.check, {traits, lints});          // optional: the first check is then quick
//   const {built, plan, refused} = checkProject({lucidc, check: glue.check, files, traits});
//
// `lucidc`, the module of wasm/lucidc.mjs; `files`, the files of the project by their path from
// the folder of its manifest, `lucid.json`, as lucidc's `build` takes them; `traits`, the SIP
// traits as `{id, source, version, epoch}`. `built`, what `build` gives with what Clarinet found:
// the diagnostics of `lucidc build`.

// The deployer of Clarinet's devnet.
export const DEPLOYER = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
// The epochs that a dependency may name, in their order.
export const EPOCHS = ['2.0', '2.05', '2.1', '2.2', '2.3', '2.4', '2.5', '3.0', '3.1', '3.2', '3.3', '3.4', '4.0', '4.1'];

const json = text => {
  try {
    const value = JSON.parse(text ?? '');
    return value && typeof value === 'object' && !Array.isArray(value) ? value : null;
  } catch {
    return null;
  }
};
// A path of the manifest as the files of the project name it: no `.` step, `a/..` folded.
const plain = path => {
  const out = [];
  for (const step of String(path).split('/')) {
    if (step === '' || step === '.') continue;
    if (step === '..' && out.length && out.at(-1) !== '..') out.pop();
    else out.push(step);
  }
  return out.join('/');
};
// The epoch of the metadata of a deployed contract, `{"epoch": "Epoch30", …}`, as `3.0`.
export const epochOf = meta => {
  const [, major, minor] = /^Epoch(\d)_?(\d+)$/.exec(meta?.epoch ?? '') ?? [];
  return EPOCHS.includes(`${major}.${minor}`) ? `${major}.${minor}` : '4.1';
};

// The deployments of a project: `traits`, then `deployments`, its Clarity dependencies and its
// contracts written in Lucid (`lucid`), each {issuer, name, id, source, version, epoch} and, for a
// contract, its `annotated` copy; in their order of deployment.
export function deployments({ manifest, files, contracts, traits = [], deployer = DEPLOYER }) {
  const named = json(manifest)?.dependencies;
  const dependencies = (Array.isArray(named) ? named : []).flatMap(d => {
    const path = plain(d?.source ?? '');
    const source = files[path];
    if (typeof d?.name !== 'string' || typeof source !== 'string') return [];
    const meta = json(files[path.replace(/\.clar$/, '.json')]);
    const version = Number(String(meta?.clarity_version ?? '').replace(/^Clarity/, '')) || 7;
    const dot = d.name.indexOf('.');
    const [issuer, name] = dot > 0 ? [d.name.slice(0, dot), d.name.slice(dot + 1)] : [deployer, d.name];
    return [{ lucid: false, issuer, name, id: `${issuer}.${name}`, source, version, epoch: epochOf(meta) }];
  });
  const written = contracts.map(c => {
    const dot = c.name.indexOf('.');
    const [issuer, name] = dot > 0 ? [c.name.slice(0, dot), c.name.slice(dot + 1)] : [deployer, c.name];
    return { lucid: true, issuer, name, id: `${issuer}.${name}`, source: c.clarity, annotated: c.annotated, version: 7, epoch: '4.1' };
  });
  const all = new Map([...dependencies, ...written].map(e => [e.id, e]));
  // Each after those that it names: a dependency, any contract that it names (`'ADDRESS.name`, or
  // `.name` of its own deployer); a contract written in Lucid, those that it calls or whose trait it
  // uses (`contract-call? .name`, `impl-trait .name.trait`), as a principal written `.name` does not
  // need its contract deployed, and two contracts may name each other so.
  const order = [], seen = new Set();
  const visit = e => {
    if (seen.has(e.id)) return;
    seen.add(e.id);
    const names = e.lucid ? /(?:contract-call\?|impl-trait|use-trait\s+[\w-]+)\s+(?:'(S[0-9A-Z]+))?\.([a-zA-Z][\w-]*)/g : /(?:'(S[0-9A-Z]+))?\.([a-zA-Z][\w-]*)/g;
    for (const [, issuer, name] of e.source.matchAll(names)) {
      const called = all.get(`${issuer ?? e.issuer}.${name}`);
      if (called) visit(called);
    }
    order.push(e);
  };
  all.forEach(visit);
  // The epochs in their order: a contract in the epoch that published it, as on the chain.
  const rank = e => EPOCHS.indexOf(e);
  order.sort((a, b) => rank(a.epoch) - rank(b.epoch));
  // A SIP trait that the manifest lists is deployed as a dependency, once.
  const given = traits.filter(t => !all.has(t.id));
  return { deployer, traits: given, deployments: order };
}

// The input of `check` for a plan: the contracts as written, or their annotated copies.
export function checkInput(plan, lints, annotated = false) {
  return {
    lints,
    traits: plan.traits.map(({ id, source, version, epoch }) => ({ id, source, version, epoch })),
    contracts: plan.deployments.map(e => e.lucid
      ? { name: e.name, ...(e.issuer === plan.deployer ? {} : { issuer: e.issuer, lint: false }), source: annotated ? e.annotated ?? e.source : e.source }
      : { name: e.name, ...(e.issuer === plan.deployer ? {} : { issuer: e.issuer }), source: e.source, version: e.version, epoch: e.epoch, lint: false }),
  };
}

// The session that every check starts from, prepared before the first (src/lib.rs, `START`): for
// the lints and the traits of a check, Clarinet's check keeps the session with the traits deployed,
// and its copy moved to the epoch of the first contract, 4.1 for a contract written in Lucid, which
// deploys the boot contracts of every epoch on the way: most of the time of a first check. One
// empty contract checked in 4.1, with the traits and the lints that the next checks give, builds
// both. The page prepares it while Clarinet loads, and its first validation takes the time of the
// next ones.
export function prepare(check, { traits = [], lints }) {
  const plan = { deployer: DEPLOYER, traits, deployments: [{ lucid: true, name: 'prepare', source: '' }] };
  const out = JSON.parse(check(JSON.stringify(checkInput(plan, lints))));
  if (out.error) throw new Error(`Clarinet's check: ${out.error}`);
}

// What Clarinet finds in a plan, as `lucidc build` checks it (validate.rs): the contracts, then,
// once it accepts them and if a contract has an annotated copy, the copies. `found`, the fields
// `clarinet` and `clarinet_annotated` of lucidc's `build`, each the diagnostics by contract;
// `refused`, whether Clarinet refused a contract.
export function validate(check, plan, lints) {
  const run = annotated => {
    const out = JSON.parse(check(JSON.stringify(checkInput(plan, lints, annotated))));
    if (out.error) throw new Error(`Clarinet's check: ${out.error}`);
    return Object.fromEntries(Object.entries(out.contracts).map(([name, found]) => [name, found.diagnostics]));
  };
  const refuses = found => Object.values(found).some(ds => ds.some(d => d.level === 'Error'));
  const clarinet = run(false);
  if (refuses(clarinet) || !plan.deployments.some(e => e.annotated)) return { found: { clarinet }, refused: refuses(clarinet) };
  const clarinet_annotated = run(true);
  return { found: { clarinet, clarinet_annotated }, refused: refuses(clarinet_annotated) };
}

// A project built by lucidc, checked by Clarinet as `lucidc build` checks it, then built again with
// what Clarinet found; null when lucidc refuses it. Under `deny_warnings`, Clarinet checks the
// contracts before a warning refuses the build, as in `lucidc build`: their Clarity is that of the
// build without `deny_warnings`. `built`, the build without Clarinet, if it is done already.
export function checkProject({ lucidc, check, files, traits = [], lints = lucidc.linter().lints, built = lucidc.build({ files }) }) {
  let compiled = built;
  if (!compiled.contracts.length) {
    const allowing = lucidc.edit({ manifest: files['lucid.json'] ?? '', remove: ['deny_warnings'] }).manifest;
    if (allowing) compiled = lucidc.build({ files: { ...files, 'lucid.json': allowing } });
    if (!compiled.contracts.length) return null;
  }
  const plan = deployments({ manifest: files['lucid.json'], files, contracts: compiled.contracts, traits });
  const { found, refused } = validate(check, plan, lints);
  return { plan, found, refused, built: lucidc.build({ files, ...found }) };
}
