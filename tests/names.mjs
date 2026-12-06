// The Lucid spelling of a Clarity name (src/names.rs, `lucid`), for the suites that write
// Lucid from the names of the registry. A constant is written as is; a lowercase kebab-case
// name in snake_case, each `-` written `_`; any other name has no Lucid spelling.
export function lucid(name) {
  if (/^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$/.test(name)) return name;
  const ignored = name.endsWith('_');
  const body = ignored ? name.slice(0, -1) : name;
  if (!/^[a-z][a-z0-9]*(-[a-z0-9]+)*$/.test(body)) return null;
  return (ignored ? '_' : '') + body.replace(/-/g, '_');
}

// A primitive after `clarity::`: its Lucid spelling (a word of the language included,
// `clarity::ok`), or its exact name between backticks (`clarity::`sha512/256``).
export function qualified(name) {
  return 'clarity::' + (lucid(name) ?? '`' + name + '`');
}
