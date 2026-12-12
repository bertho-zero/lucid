// Where things are. The site lives in site/ of the repository and reads the repository around it.
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// site/: from this file, or the working folder when Astro bundles the module (npm runs the
// scripts in site/).
export const SITE = [process.env.LUCID_SITE, resolve(dirname(fileURLToPath(import.meta.url)), '..'), process.cwd()]
  .find(d => d && existsSync(join(d, 'lib', 'curation.mjs')));
if (!SITE) throw new Error('site/ not found: run the site scripts from site/');
export const REPO = resolve(SITE, '..');
export const DOCS = join(REPO, 'docs');

export const GITHUB = 'https://github.com/bertho-zero/lucid';
// Where the site is published, Astro's `site` and `base` (astro.config.mjs), and its address: what
// llms.txt and the Markdown of each page link to, and what the HTML pages link to relatively.
export const SITE_ORIGIN = 'https://bertho-zero.github.io';
export const BASE = '/lucid/';
export const SITE_URL = SITE_ORIGIN + BASE;
// The ref that links into the repository point at: the tag of a release, the commit otherwise.
// LUCID_REF overrides; in GitHub Actions, the tag that triggered the run or its commit.
export const REF = process.env.LUCID_REF
  || (process.env.GITHUB_REF_TYPE === 'tag' ? process.env.GITHUB_REF_NAME : process.env.GITHUB_SHA)
  || execFileSync('git', ['rev-parse', 'HEAD'], { cwd: REPO, encoding: 'utf8' }).trim();
// The branch the "Edit this page" links open, where a change can be proposed.
export const EDIT_BRANCH = 'main';

// The compiler that the command-line reference runs: the repository's own, built first.
export const LUCIDC = process.env.LUCIDC || join(REPO, 'target', 'release', 'lucidc');
// The compiler for WebAssembly that the playground runs (wasm/build.sh).
export const LUCID_WASM = process.env.LUCID_WASM || join(REPO, 'target', 'wasm32-unknown-unknown', 'wasm', 'lucidc.wasm');
// Clarinet's check that the playground runs (wasm/clarinet/build.sh): its module, its bindings and
// its licences, in one folder.
export const CLARINET_PKG = process.env.CLARINET_PKG || join(REPO, 'target', 'clarinet', 'pkg');
