// @ts-check
// Finding lucidc and reading its version, without the VS Code API.
'use strict';

const {execFile} = require('node:child_process');
const {isAbsolute, resolve} = require('node:path');

// The first version of lucidc that has `lucidc lsp`.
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
  // `0.14.0-dev` counts as 0.14.0: the development of 0.14 has `lucidc lsp`.
  const index = numbers.findIndex((n, i) => n !== MINIMUM[i]);
  const supported = index < 0 || numbers[index] > MINIMUM[index];
  return {text: m[0].slice('lucidc '.length), supported};
}

/**
 * Runs `program --version` in `cwd`: its standard output, or `missing` when it cannot be started
 * (not found, not executable).
 * @param {string} program
 * @param {string} cwd
 * @returns {Promise<{stdout: string, missing: boolean}>}
 */
function ask(program, cwd) {
  return new Promise(settle => {
    execFile(program, ['--version'], {cwd, timeout: 30_000, encoding: 'utf8', windowsHide: true}, (error, stdout) => {
      const code = /** @type {any} */ (error)?.code;
      settle({stdout, missing: code === 'ENOENT' || code === 'EACCES' || code === 'ENOTDIR'});
    });
  });
}

module.exports = {ask, program, version};
