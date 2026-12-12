// @ts-check
// Finding lucidc and reading its version, without the VS Code API.
'use strict';

const {execFile} = require('node:child_process');
const {existsSync} = require('node:fs');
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
 * @typedef {{stdout: string, missing: boolean, reason: string}} Answer
 * `missing` when the program cannot be started (not found, not executable, not a program of
 * this system); `reason`, the error of the run, if any (`EACCES`, `ENOEXEC`, `exit status 1`).
 */

/**
 * Runs `program --version` in `cwd`.
 * @param {string} program
 * @param {string} cwd
 * @returns {Promise<Answer>}
 */
function ask(program, cwd) {
  /** @param {any} error @param {string} stdout */
  const answer = (error, stdout) => {
    const code = error?.code;
    const reason = !error ? '' : typeof code === 'string' ? code : code != null ? `exit status ${code}` : String(error.signal ?? error.message);
    return {stdout, missing: code === 'ENOENT' || code === 'EACCES' || code === 'ENOTDIR' || code === 'ENOEXEC', reason};
  };
  return new Promise(settle => {
    // A program that the system cannot run at all, such as a binary of another format on macOS,
    // makes execFile throw (ENOEXEC) rather than call back.
    try {
      execFile(program, ['--version'], {cwd, timeout: 30_000, encoding: 'utf8', windowsHide: true}, (error, stdout) => settle(answer(error, stdout)));
    } catch (error) {
      settle(answer(error, ''));
    }
  });
}

/**
 * @typedef {'setting' | 'bundled' | 'path'} Origin
 * @typedef {{program: string, origin: Origin, answer: Answer, skipped?: {program: string, reason: string}}} Choice
 */

/**
 * The lucidc to run, in this order: the one that `lucid.path` names, when it is set; else the
 * one that the extension holds, `bundled`, when the package holds it and it answers
 * `--version`; else `lucidc` in the `PATH`. `skipped` is the bundled one when it did not answer,
 * with why.
 * @param {{setting: string, folder: string | undefined, bundled: string | undefined, cwd: string}} where
 * @param {(program: string, cwd: string) => Promise<Answer>} [asker]
 * @returns {Promise<Choice>}
 */
async function choose({setting, folder, bundled, cwd}, asker = ask) {
  if (setting.trim()) {
    const named = program(setting, folder);
    return {program: named, origin: 'setting', answer: await asker(named, cwd)};
  }
  /** @type {Choice['skipped']} */
  let skipped;
  if (bundled && existsSync(bundled)) {
    const answer = await asker(bundled, cwd);
    if (version(answer.stdout)) return {program: bundled, origin: 'bundled', answer};
    skipped = {program: bundled, reason: answer.reason || 'no version printed'};
  }
  return {program: 'lucidc', origin: 'path', answer: await asker('lucidc', cwd), skipped};
}

module.exports = {ask, choose, program, version};
