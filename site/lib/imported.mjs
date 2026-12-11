// The conversion of Why Lucid: a contract of the corpus as `lucidc import` writes it. Nothing of
// the Lucid is typed here: lib/sync.mjs runs the command at each build, from the original that
// corpus/SOURCES.md records, and the page shows one function of each side (lib/pagedata.mjs). An
// import that fails, or that writes a `clarity` block, fails the build.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { LUCIDC, REPO } from './paths.mjs';

// ExecutorDAO, written in Clarity 1 (corpus/SOURCES.md), with the two traits that it uses.
export const IMPORTED = {
  name: 'executor-dao',
  original: 'corpus/executor-dao/original.clar',
  clarityVersion: 1,
  deps: { 'proposal-trait': 'corpus/deps/proposal-trait.clar', 'extension-trait': 'corpus/deps/extension-trait.clar' },
  // The function that the page shows, by its Clarity name.
  shown: 'execute',
};

// Runs the import in a temporary folder, removed after: the report of the command and the Lucid.
export function importExample() {
  const dir = mkdtempSync(join(tmpdir(), 'lucid-site-import-'));
  try {
    const out = join(dir, IMPORTED.name);
    const args = ['import', join(REPO, IMPORTED.original), '--clarity-version', String(IMPORTED.clarityVersion), '--name', IMPORTED.name,
      ...Object.entries(IMPORTED.deps).flatMap(([n, f]) => ['--dep', `${n}=${join(REPO, f)}`]), '--out', out, '--message-format', 'json'];
    let report;
    try {
      report = JSON.parse(execFileSync(LUCIDC, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }));
    } catch (e) {
      throw new Error(`site: lucidc import of ${IMPORTED.original} failed (lib/imported.mjs):\n${e.stderr || e.message}`);
    }
    if (report.definitions?.clarity !== 0) throw new Error(`site: lucidc import of ${IMPORTED.original} kept definitions in a clarity block; the page shows it imported whole (lib/imported.mjs)`);
    const file = report.files.find(f => f.startsWith('src/') && f.endsWith('.luc'));
    if (!file) throw new Error(`site: lucidc import of ${IMPORTED.original} wrote no Lucid source (lib/imported.mjs)`);
    return { ...IMPORTED, file, lucid: readFileSync(join(out, file), 'utf8') };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
