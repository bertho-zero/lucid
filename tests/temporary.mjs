// The temporary folders of the test suites: `temporaryFolder('lucid-docs-')` creates
// /tmp/lucid-docs-<pid>-XXXXXX, removed when the process exits. A signal keeps its default action
// (a handler would not run during `spawnSync`), so an interrupted suite may leave its folder: the
// next process that creates one removes the folders of the processes that are gone.
import {lstatSync, mkdtempSync, readdirSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';

const left = /^lucid.*?(\d+)-[A-Za-z0-9_]{6,8}$/;
const folders = [];

function alive(pid) {
  try { process.kill(pid, 0); return true; } catch (error) { return error.code !== 'ESRCH'; }
}

function sweep() {
  for (const name of readdirSync(tmpdir())) {
    const pid = Number(left.exec(name)?.[1]);
    const stat = pid ? lstatSync(join(tmpdir(), name), {throwIfNoEntry: false}) : undefined;
    if (stat?.isDirectory() && stat.uid === process.getuid() && !alive(pid)) rmSync(join(tmpdir(), name), {recursive: true, force: true});
  }
}

export function temporaryFolder(prefix) {
  if (!prefix.startsWith('lucid')) throw new Error(`a temporary folder is named lucid…, not ${prefix}`);
  if (folders.length === 0) {
    sweep();
    process.on('exit', () => folders.forEach(folder => rmSync(folder, {recursive: true, force: true})));
  }
  folders.push(mkdtempSync(join(tmpdir(), `${prefix}${process.pid}-`)));
  return folders.at(-1);
}
