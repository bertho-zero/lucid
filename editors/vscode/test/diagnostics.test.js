// The diagnostics of lucidc as JSON, read for VS Code (src/diagnostics.js).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {parse, utf16Column} = require('../src/diagnostics.js');

// A diagnostic of schema 1, as lucidc writes it.
const diagnostic = fields =>
  JSON.stringify({
    schema: 1,
    type: 'diagnostic',
    severity: 'error',
    name: null,
    origin: 'types',
    message: 'm',
    file: 'A.luc',
    range: {start: {line: 1, column: 1, offset: 0}, end: {line: 1, column: 2, offset: 1}},
    suggestions: [],
    related: [],
    rendered: 'A.luc:1:1: error: m',
    ...fields,
  });

test('a column in characters becomes a column in UTF-16 code units', () => {
  assert.equal(utf16Column('abc', 1), 0);
  assert.equal(utf16Column('abc', 3), 2);
  // U+1F600 is one character for lucidc, two units for VS Code.
  assert.equal(utf16Column('😀x', 2), 2);
  assert.equal(utf16Column('é😀😀 y', 5), 6);
  // At the end of the line, and beyond it.
  assert.equal(utf16Column('ab', 3), 2);
  assert.equal(utf16Column('ab', 5), 4);
});

test('an error: its range on the lines of its file, its stage as code', () => {
  const line = '    /* 😀😀 */ readonly fn g(): uint { return nope; }';
  const stderr = diagnostic({origin: 'lowering', message: 'unknown value `nope`', file: 'E.luc', range: {start: {line: 2, column: 45, offset: 68}, end: {line: 2, column: 49, offset: 72}}});
  const {problems, other} = parse(stderr + '\n', file => (file === 'E.luc' ? ['contract E {', line, '}'] : undefined));
  assert.deepEqual(other, []);
  const [p] = problems;
  assert.deepEqual({file: p.file, severity: p.severity, code: p.code, origin: p.origin, href: p.href, unnecessary: p.unnecessary}, {
    file: 'E.luc',
    severity: 'error',
    code: 'lowering',
    origin: 'lowering',
    href: undefined,
    unnecessary: false,
  });
  assert.deepEqual(p.range, {start: {line: 1, character: 46}, end: {line: 1, character: 50}});
  assert.equal(line.slice(46, 50), 'nope');
});

test('a warning: its name as code, a link to its documentation, faded when unused', () => {
  const lines = () => ['let x = 1;'];
  const [unused, lint] = parse(
    [diagnostic({severity: 'warning', name: 'unused-binding', origin: 'lint'}), diagnostic({severity: 'warning', name: 'clarinet:unused_const', origin: 'clarinet'})].join('\n'),
    lines,
  ).problems;
  assert.deepEqual([unused.severity, unused.code, unused.unnecessary], ['warning', 'unused-binding', true]);
  assert.match(unused.href ?? '', /docs\/warnings\.md#the-nineteen-warnings$/);
  assert.deepEqual([lint.code, lint.unnecessary], ['clarinet:unused_const', false]);
  assert.match(lint.href ?? '', /docs\/warnings\.md#lints-of-clarinet$/);
});

test('the places a diagnostic refers to', () => {
  const related = [
    {file: 'B.luc', range: {start: {line: 2, column: 3, offset: 9}, end: {line: 2, column: 4, offset: 10}}, message: 'declared here'},
    {message: 'no place'},
  ];
  const [p] = parse(diagnostic({related}), () => ['a', 'bbbb']).problems;
  assert.deepEqual(p.related, [{file: 'B.luc', range: {start: {line: 1, character: 2}, end: {line: 1, character: 3}}, message: 'declared here'}]);
});

test('an error without a position, and lines that are not diagnostics', () => {
  const missing = diagnostic({origin: 'cli', message: 'Missing.luc: No such file or directory (os error 2)', file: null, range: null});
  const {problems, other} = parse(`${missing}\nthread 'main' panicked\n{"schema":2,"type":"diagnostic"}\n\n`, () => undefined);
  assert.equal(problems.length, 1);
  assert.deepEqual([problems[0].file, problems[0].range, problems[0].code], [null, null, 'cli']);
  assert.deepEqual(other, ["thread 'main' panicked", '{"schema":2,"type":"diagnostic"}']);
});
