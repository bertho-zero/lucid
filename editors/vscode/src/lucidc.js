// @ts-check
// Running lucidc, without the VS Code API.
'use strict';

const {execFile} = require('node:child_process');
const {isAbsolute, resolve} = require('node:path');

// The first version of lucidc that has `lucidc check`.
const MINIMUM = [0, 14, 0];

/**
 * The program that the setting `lucid.path` names: a name without a separator is looked up in
 * the `PATH`; `${workspaceFolder}` stands for the workspace folder, against which a relative path
 * is resolved.
 * @param {string} setting
 * @param {string | undefined} folder The workspace folder of the source, if any.
 */
function program(setting, folder) {
  const value = (setting || 'lucidc').trim().replace(/\$\{workspaceFolder\}/g, folder ?? '');
  if (!value.includes('/') && !value.includes('\\')) return value;
  return isAbsolute(value) || !folder ? value : resolve(folder, value);
}

/**
 * The version that `lucidc --version` prints (`lucidc 0.14.0-dev`), or `undefined`.
 * @param {string} stdout
 * @returns {{text: string, supported: boolean} | undefined}
 */
function version(stdout) {
  const m = stdout.trim().match(/^lucidc (\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.-]+)?$/);
  if (!m) return undefined;
  const numbers = [Number(m[1]), Number(m[2]), Number(m[3])];
  // `0.14.0-dev` counts as 0.14.0: the development of 0.14 has `lucidc check`.
  const index = numbers.findIndex((n, i) => n !== MINIMUM[i]);
  const supported = index < 0 || numbers[index] > MINIMUM[index];
  return {text: m[0].slice('lucidc '.length), supported};
}

/**
 * @typedef {{
 *   status: number | null,
 *   stdout: string,
 *   stderr: string,
 *   missing: boolean,
 *   cancelled: boolean,
 *   error?: Error,
 * }} Outcome
 * `missing`: the program could not be started (not found, not executable); `cancelled`: stopped
 * by `cancel()`, its output is not to be read.
 */

/**
 * Runs `program` with `args` in `cwd`, `input` on its standard input. `cancel()` stops it.
 * @param {string} program
 * @param {string[]} args
 * @param {{cwd: string, input?: string, timeout?: number}} options
 * @returns {{done: Promise<Outcome>, cancel: () => void}}
 */
function run(program, args, {cwd, input, timeout = 120_000}) {
  let cancelled = false;
  /** @type {import('node:child_process').ChildProcess | undefined} */
  let child;
  const done = new Promise(settle => {
    child = execFile(program, args, {cwd, timeout, maxBuffer: 64 << 20, encoding: 'utf8', windowsHide: true}, (error, stdout, stderr) => {
      const code = /** @type {any} */ (error)?.code;
      const missing = code === 'ENOENT' || code === 'EACCES' || code === 'ENOTDIR';
      settle({status: error ? (typeof code === 'number' ? code : null) : 0, stdout, stderr, missing, cancelled, error: error ?? undefined});
    });
    child.stdin?.on('error', () => {});
    child.stdin?.end(input ?? '');
  });
  return {
    done,
    cancel: () => {
      cancelled = true;
      child?.kill();
    },
  };
}

module.exports = {program, run, version};
