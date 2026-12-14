// Writes schemas/lucid.schema.json, the JSON Schema of the manifest, before `vsce package`
// (`vscode:prepublish`): the copy of the repository's (schemas/ at its root), which the package
// holds for `jsonValidation` (package.json), so that VS Code completes and checks a lucid.json
// offline. The file is git-ignored.
import {copyFileSync, mkdirSync} from 'node:fs';
import {join, resolve} from 'node:path';

const root = resolve(import.meta.dirname, '../../..');
const out = join(import.meta.dirname, '..', 'schemas');
mkdirSync(out, {recursive: true});
copyFileSync(join(root, 'schemas', 'lucid.schema.json'), join(out, 'lucid.schema.json'));
