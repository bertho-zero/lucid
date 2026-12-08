// The code of others that the playground ships: the Clarinet SDK for the Web (GPL-3.0, accepted as
// a dependency that the page loads, decided by the maintainer) and the packages it bundles. Each
// licence text is copied from its package into dist/licences/ at the end of the build
// (astro.config.mjs), never into the repository; /licences/ lists them. A package of the tree
// without a declared licence fails the build.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { SITE } from './paths.mjs';

const ROOT = '@stacks/clarinet-sdk-browser';

// The folder of a package as Node finds it from another: the nearest node_modules up the tree.
function dirOf(name, from) {
  for (let dir = from; ; dir = dirname(dir)) {
    const candidate = join(dir, 'node_modules', name);
    if (existsSync(join(candidate, 'package.json'))) return candidate;
    if (dirname(dir) === dir) throw new Error(`site: ${name} not found from ${from}`);
  }
}

export function sdkPackages() {
  const seen = new Map();
  const visit = (name, from) => {
    const dir = dirOf(name, from);
    if (seen.has(dir)) return;
    const pkg = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
    if (!pkg.license) throw new Error(`site: ${name} ${pkg.version}, which the playground ships, declares no licence`);
    const text = readdirSync(dir).find(f => /^(licen[cs]e|copying)(\.(md|txt))?$/i.test(f));
    const repo = typeof pkg.repository === 'string' ? pkg.repository : pkg.repository?.url;
    seen.set(dir, {
      name, version: pkg.version, license: pkg.license,
      text: text ? join(dir, text) : null,
      file: text ? `licences/${name.replace(/^@/, '').replace(/\//g, '-')}-${pkg.version}.txt` : null,
      home: repo ? repo.replace(/^git\+/, '').replace(/\.git$/, '').replace(/^git:\/\//, 'https://') : `https://www.npmjs.com/package/${name}`,
    });
    for (const dep of Object.keys(pkg.dependencies ?? {})) visit(dep, dir);
  };
  visit(ROOT, SITE);
  return [...seen.values()];
}

export const SDK_LICENCES = sdkPackages();
