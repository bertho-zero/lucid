// @ts-check
// The screenshots of the README, taken in the real VS Code with the extension, as e2e/run.js
// starts it: examples/ClarityCoin.luc open, then a hover, a warning of the server and a completion
// (screenshots-suite.js). It needs an X display of 1280×800 and ImageMagick's `import`:
//
//   xvfb-run -a -s "-screen 0 1280x800x24" node scripts/screenshots.js
//
// It writes screenshots/hover.png, screenshots/diagnostic.png and screenshots/completion.png.
'use strict';

const {copyFileSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync} = require('node:fs');
const {tmpdir} = require('node:os');
const {join, resolve} = require('node:path');
const {runTests} = require('@vscode/test-electron');

const here = resolve(__dirname, '..');
const root = resolve(here, '../..');
const compiler = resolve(root, process.env.LUCIDC ?? 'target/release/lucidc');

async function main() {
  const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'lucid-screenshots-')));
  try {
    const workspace = join(scratch, 'workspace');
    mkdirSync(join(workspace, '.vscode'), {recursive: true});
    writeFileSync(join(workspace, '.vscode', 'settings.json'), JSON.stringify({'lucid.path': compiler, 'lucid.clarinetOnSave': false}));
    copyFileSync(join(root, 'examples/ClarityCoin.luc'), join(workspace, 'ClarityCoin.luc'));
    // A plain window: the editor, its status bar, nothing else open.
    mkdirSync(join(scratch, 'user', 'User'), {recursive: true});
    writeFileSync(join(scratch, 'user', 'User', 'settings.json'), JSON.stringify({
      'workbench.colorTheme': 'Default Dark Modern',
      'workbench.startupEditor': 'none',
      'workbench.activityBar.location': 'hidden',
      'workbench.secondarySideBar.defaultVisibility': 'hidden',
      'chat.disableAIFeatures': true,
      'editor.fontSize': 15,
      'editor.minimap.enabled': false,
      'breadcrumbs.enabled': false,
      'window.commandCenter': false,
      'window.restoreWindows': 'none',
      'workbench.tips.enabled': false,
      'telemetry.telemetryLevel': 'off',
      'update.mode': 'none',
    }));
    await runTests({
      vscodeExecutablePath: process.env.VSCODE_EXECUTABLE,
      version: process.env.VSCODE_VERSION ?? 'stable',
      cachePath: join(here, '.vscode-test'),
      extensionDevelopmentPath: here,
      extensionTestsPath: join(__dirname, 'screenshots-suite.js'),
      extensionTestsEnv: {LUCID_SCREENSHOTS: join(here, 'screenshots')},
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
  } finally {
    rmSync(scratch, {recursive: true, force: true});
  }
}

main().catch(error => {
  console.error(error);
  process.exit(1);
});
