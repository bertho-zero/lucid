// @ts-check
// The diagnostics of `lucidc --message-format json` (docs/project.md, "Diagnostics as JSON"), read
// without the VS Code API, so that node:test checks them: one JSON object per line on the error
// output, schema 1.
'use strict';

const DOCS = 'https://github.com/bertho-zero/lucid/blob/main/docs/';
// The warnings about something that nothing uses: VS Code fades their range.
const UNNECESSARY = new Set(['unused-binding', 'unused-private', 'unused-import', 'unused-doc', 'unused-allow']);

/**
 * @typedef {{line: number, character: number}} Position A line and a column from 0, the column
 *   in UTF-16 code units, as VS Code counts them.
 * @typedef {{start: Position, end: Position}} Range
 * @typedef {{file: string, range: Range, message: string}} Related
 * @typedef {{
 *   file: string | null,
 *   severity: 'error' | 'warning',
 *   message: string,
 *   range: Range | null,
 *   code: string,
 *   href: string | undefined,
 *   origin: string,
 *   unnecessary: boolean,
 *   related: Related[],
 * }} Problem
 * @typedef {(file: string) => string[] | undefined} Lines The lines of a file as lucidc read it.
 */

/**
 * The column of VS Code (UTF-16 code units, from 0) of a column of lucidc (Unicode scalar values,
 * from 1) on a line of text.
 * @param {string} line
 * @param {number} column
 */
function utf16Column(line, column) {
  let units = 0;
  let scalars = 1;
  for (const ch of line) {
    if (scalars >= column) break;
    units += ch.length;
    scalars++;
  }
  // Past the end of the line: as many units as columns asked beyond it.
  return units + Math.max(0, column - scalars);
}

/**
 * A range of lucidc (`start` and `end`, each with `line` and `column` from 1) in VS Code terms,
 * the columns converted on the lines of its file.
 * @param {any} range
 * @param {string[] | undefined} lines
 * @returns {Range | null}
 */
function convert(range, lines) {
  if (!range?.start || !range?.end) return null;
  const at = (/** @type {{line: number, column: number}} */ p) => ({
    line: p.line - 1,
    character: utf16Column(lines?.[p.line - 1] ?? '', p.column),
  });
  return {start: at(range.start), end: at(range.end)};
}

/**
 * The link of a warning to its documentation.
 * @param {string} name
 */
function documentation(name) {
  return DOCS + (name.startsWith('clarinet:') ? 'warnings.md#lints-of-clarinet' : 'warnings.md#the-nineteen-warnings');
}

/**
 * Reads the error output of lucidc. A line that is not a diagnostic of schema 1 (a message of a
 * crash, of Clarinet) is returned in `other`, for the output channel.
 * @param {string} stderr
 * @param {Lines} lines
 * @returns {{problems: Problem[], other: string[]}}
 */
function parse(stderr, lines) {
  /** @type {Problem[]} */
  const problems = [];
  const other = [];
  for (const text of stderr.split('\n')) {
    if (!text.trim()) continue;
    let d;
    try {
      d = JSON.parse(text);
    } catch {
      other.push(text);
      continue;
    }
    if (d?.schema !== 1 || d.type !== 'diagnostic') {
      other.push(text);
      continue;
    }
    const name = typeof d.name === 'string' ? d.name : undefined;
    // Other places the diagnostic refers to, with their message: empty until the language server
    // of v0.14 fills them; a place without a file or a range is left out.
    /** @type {any[]} */
    const places = Array.isArray(d.related) ? d.related : [];
    /** @type {Related[]} */
    const related = [];
    for (const r of places) {
      const range = typeof r?.file === 'string' ? convert(r.range, lines(r.file)) : null;
      if (range) related.push({file: r.file, range, message: String(r.message ?? '')});
    }
    problems.push({
      file: typeof d.file === 'string' ? d.file : null,
      severity: d.severity === 'warning' ? 'warning' : 'error',
      message: String(d.message),
      range: typeof d.file === 'string' ? convert(d.range, lines(d.file)) : null,
      // A warning by its name, the one `@allow` takes; an error by the stage that refused it.
      code: name ?? String(d.origin),
      href: name && documentation(name),
      origin: String(d.origin),
      unnecessary: name !== undefined && UNNECESSARY.has(name),
      related,
    });
  }
  return {problems, other};
}

module.exports = {parse, utf16Column};
