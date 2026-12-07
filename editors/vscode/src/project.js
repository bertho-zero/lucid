// @ts-check
// What `lucidc` checks when a source is saved, without the VS Code API: the project of its
// `lucid.json`, the file alone, or only its syntax.
'use strict';

const {existsSync, readFileSync} = require('node:fs');
const {dirname, join, resolve} = require('node:path');

/**
 * The nearest `lucid.json` in the folder of `file` or above it.
 * @param {string} file An absolute path.
 * @returns {string | undefined}
 */
function manifestOf(file) {
  for (let dir = dirname(file); ; dir = dirname(dir)) {
    const candidate = join(dir, 'lucid.json');
    if (existsSync(candidate)) return candidate;
    if (dirname(dir) === dir) return undefined;
  }
}

/**
 * The source without its comments and strings, for `isModule`: block comments nest, as lucidc
 * reads them.
 * @param {string} text
 */
function code(text) {
  let out = '';
  let i = 0;
  while (i < text.length) {
    if (text.startsWith('//', i)) {
      const end = text.indexOf('\n', i);
      i = end < 0 ? text.length : end;
    } else if (text.startsWith('/*', i)) {
      let depth = 0;
      do {
        if (text.startsWith('/*', i)) {
          depth++;
          i += 2;
        } else if (text.startsWith('*/', i)) {
          depth--;
          i += 2;
        } else i++;
      } while (depth > 0 && i < text.length);
      out += ' ';
    } else if (text[i] === '"') {
      i++;
      while (i < text.length && text[i] !== '"') i += text[i] === '\\' ? 2 : 1;
      i++;
      out += '""';
    } else {
      out += text[i++];
    }
  }
  return out;
}

/**
 * Whether a source is a module, a file without `contract`, which other files import: lucidc
 * compiles it only through the contracts that import it.
 * @param {string} text
 */
function isModule(text) {
  return !/(^|[^\w.`])contract\s+[A-Za-z_]\w*\s*(implements\b[^{]*)?\{/.test(code(text));
}

/**
 * @typedef {{
 *   kind: 'project' | 'file' | 'syntax',
 *   key: string,
 *   cwd: string,
 *   args: string[],
 *   input?: string,
 * }} Command
 * `key`: the scope of the run, whose diagnostics a new run of the same scope replaces; `input`:
 * what the command reads on its standard input.
 */

/**
 * The command that checks a saved source:
 * - its project, `lucidc check --manifest M`, when the nearest `lucid.json` lists it as a
 *   contract, or when it is a module, whose errors come with the contracts that import it;
 * - the file alone, `lucidc check FILE`, otherwise (no manifest, or a contract the manifest does
 *   not list);
 * - only its syntax, `lucidc fmt -` on its text, for a module outside any project.
 * @param {string} file An absolute path.
 * @param {string} text The text of the file.
 * @returns {Command}
 */
function commandFor(file, text) {
  const json = ['--message-format', 'json'];
  const manifest = manifestOf(file);
  const module = isModule(text);
  if (manifest) {
    let listed = false;
    try {
      const contracts = JSON.parse(readFileSync(manifest, 'utf8')).contracts;
      listed = Array.isArray(contracts) && contracts.some(c => typeof c?.source === 'string' && resolve(dirname(manifest), c.source) === file);
    } catch {
      // A manifest that cannot be read: lucidc says why, on the manifest.
      listed = true;
    }
    if (listed || module) {
      return {kind: 'project', key: manifest, cwd: dirname(manifest), args: ['check', '--manifest', manifest, ...json]};
    }
  }
  if (module) return {kind: 'syntax', key: file, cwd: dirname(file), args: ['fmt', '-', ...json], input: text};
  return {kind: 'file', key: file, cwd: dirname(file), args: ['check', file, ...json]};
}

module.exports = {commandFor, isModule, manifestOf};
