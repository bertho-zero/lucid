// Writes LICENSE, the licence of the extension, before `vsce package` (`vscode:prepublish`): the
// two licences of the repository, which a package holds only if they are in its folder. The file
// is git-ignored; the root of the repository keeps the originals.
import {readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';

const root = resolve(import.meta.dirname, '../../..');
const text = (/** @type {string} */ name) => readFileSync(join(root, name), 'utf8').trimEnd();
writeFileSync(join(import.meta.dirname, '..', 'LICENSE'), `Lucid for Stacks is licensed under either of

- the MIT licence (below), or
- the Apache License, Version 2.0 (below),

at your option.

${'-'.repeat(80)}

${text('LICENSE-MIT')}

${'-'.repeat(80)}

${text('LICENSE-APACHE')}
`);
