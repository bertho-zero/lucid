// The JSON Schemas of schemas/, which the site publishes: `lucid.json`, the JSON that lucidc writes
// and the `.json` beside a Clarity dependency, compiled by Ajv in strict mode (draft 2020-12), so
// that a keyword misspelled in a schema fails. Each suite that reads a manifest or a JSON output
// of lucidc checks it here: `manifest(value, label)`, `output(value, label)`,
// `dependency(value, label)`, `outputs(text, label)` for JSON Lines (diagnostics); `ajv` gives a
// part of a schema by its address.
//
// The schema of the output is published open, as a later lucidc may add a field that a reader
// ignores; the suites check the output against it closed (`closed`), so that a field that lucidc
// writes and the schema does not name fails them.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';

export const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
export const SCHEMAS = join(root, 'schemas');
export const FILES = ['lucid.schema.json', 'output.schema.json', 'dependency.schema.json'];
export const schemas = Object.fromEntries(FILES.map(f => [f, JSON.parse(readFileSync(join(SCHEMAS, f), 'utf8'))]));

// `schema` closed: every object schema that names `properties` and says nothing of the others
// refuses them, `additionalProperties: false`, or `unevaluatedProperties: false` beside a `$ref`,
// whose properties count; a definition that a `$ref` extends with properties of its own is closed
// there, not in itself. The conditions (`if`, `then`, `else`, `not`) constrain what is closed
// already, and stay as they are.
export function closed(schema) {
  const extended = new Set();
  (function find(s) {
    if (Array.isArray(s)) return s.forEach(find);
    if (!s || typeof s !== 'object') return;
    if (s.$ref && s.properties) extended.add(s.$ref);
    Object.values(s).forEach(find);
  })(schema);
  const close = (s, self = true) => {
    if (Array.isArray(s)) return s.map(x => close(x));
    if (!s || typeof s !== 'object') return s;
    const out = {};
    for (const [key, value] of Object.entries(s)) {
      if (['if', 'then', 'else', 'not', 'const', 'enum'].includes(key)) out[key] = value;
      else if (key === '$defs') out[key] = Object.fromEntries(Object.entries(value).map(([name, d]) => [name, close(d, !extended.has(`#/$defs/${name}`))]));
      else if (key === 'properties') out[key] = Object.fromEntries(Object.entries(value).map(([name, p]) => [name, close(p)]));
      else out[key] = close(value);
    }
    if (self && s.properties && !('additionalProperties' in s) && !('unevaluatedProperties' in s)) {
      out[s.$ref ? 'unevaluatedProperties' : 'additionalProperties'] = false;
    }
    return out;
  };
  return close(schema);
}

const compile = list => {
  const ajv = new Ajv2020({strict: true, allErrors: true, allowUnionTypes: true});
  for (const schema of list) ajv.addSchema(schema);
  return ajv;
};
// The schemas as published, and as the suites read them, the output closed.
export const published = compile(Object.values(schemas));
export const ajv = compile(FILES.map(f => f === 'output.schema.json' ? closed(schemas[f]) : schemas[f]));
const compiled = Object.fromEntries(FILES.map(f => [f, ajv.getSchema(schemas[f].$id)]));

function check(file, value, label) {
  const validate = compiled[file];
  if (!validate(value)) {
    const errors = validate.errors.map(e => `${e.instancePath || '/'} ${e.message}${e.params ? ' ' + JSON.stringify(e.params) : ''}`);
    assert.fail(`${label}: not valid against schemas/${file}:\n  ${errors.slice(0, 12).join('\n  ')}\n${JSON.stringify(value).slice(0, 600)}`);
  }
  return value;
}
export const manifest = (value, label) => check('lucid.schema.json', value, label);
export const output = (value, label) => check('output.schema.json', value, label);
export const dependency = (value, label) => check('dependency.schema.json', value, label);
// Each line of `text`, JSON Lines, an output of lucidc; the objects.
export const outputs = (text, label) => text.split('\n').filter(Boolean).map((line, i) => output(JSON.parse(line), `${label}, line ${i + 1}`));
