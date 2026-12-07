// @ts-check
// The end-to-end test of the extension (v0.14, step 14b-6): a VS Code, downloaded by
// @vscode/test-electron or the one that VSCODE_EXECUTABLE names, opens a Lucid file in a
// workspace whose `lucid.path` is the lucidc built for the tests (target/release/lucidc, or
// LUCIDC); suite.js checks a diagnostic of the real server and formatting. With LUCID_VSIX, the
// extension is the one that the package holds, unzipped, not the folder. Every process started
// is stopped: VS Code by runTests, the server by the client, and a server left is a failure.
'use strict';

const {execFileSync} = require('node:child_process');
const {mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync} = require('node:fs');
const {tmpdir} = require('node:os');
const {join, resolve} = require('node:path');
const {runTests} = require('@vscode/test-electron');
const {servers} = require('./servers.js');

const here = resolve(__dirname, '..');
const compiler = resolve(here, '../..', process.env.LUCIDC ?? 'target/release/lucidc');

async function main() {
  const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'lucid-e2e-')));
  try {
    const workspace = join(scratch, 'workspace');
    mkdirSync(join(workspace, '.vscode'), {recursive: true});
    writeFileSync(join(workspace, '.vscode', 'settings.json'), JSON.stringify({'lucid.path': compiler, 'lucid.clarinetOnSave': false}));
    writeFileSync(join(workspace, 'Typo.luc'), 'contract Typo {\n    state total: uint = 0;\n    readonly fn f(): uint {\n        return totl;\n    }\n}\n');
    let extension = here;
    if (process.env.LUCID_VSIX) {
      execFileSync('unzip', ['-q', resolve(process.env.LUCID_VSIX), '-d', join(scratch, 'vsix')]);
      extension = join(scratch, 'vsix', 'extension');
    }
    await runTests({
      vscodeExecutablePath: process.env.VSCODE_EXECUTABLE,
      version: process.env.VSCODE_VERSION ?? 'stable',
      cachePath: join(here, '.vscode-test'),
      extensionDevelopmentPath: extension,
      extensionTestsPath: join(__dirname, 'suite.js'),
      launchArgs: [
        workspace,
        '--user-data-dir', join(scratch, 'user'),
        '--extensions-dir', join(scratch, 'extensions'),
        '--disable-extensions',
        '--disable-workspace-trust',
        '--skip-welcome',
        '--skip-release-notes',
        '--disable-gpu',
      ],
    });
    const left = servers(workspace);
    if (left.length) {
      left.forEach(pid => process.kill(pid));
      throw new Error(`servers left running: ${left.join(', ')}`);
    }
  } finally {
    rmSync(scratch, {recursive: true, force: true});
  }
}

main().catch(error => {
  console.error(error);
  process.exit(1);
});
