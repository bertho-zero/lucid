// @ts-check
// Lucid for Stacks: the client of the language server of Lucid, `lucidc lsp` (v0.14, step 14b-6),
// through vscode-languageclient. The server gives the errors and warnings while a source is typed,
// those of Clarinet on save, and formatting; the highlighting and the language configuration are
// declared in package.json. The lucidc that runs is the one of `lucid.path` when it is set, else
// the one that the package of a platform holds, bin/lucidc, else that of the PATH (lucidc.js).
'use strict';

const vscode = require('vscode');
const {join} = require('node:path');
const {LanguageClient} = require('vscode-languageclient/node');
const lucidc = require('./lucidc.js');

/** @type {LanguageClient | undefined} */
let client;
/** @type {vscode.LogOutputChannel} */
let output;
/** @type {vscode.LanguageStatusItem} */
let status;
// The programs whose absence, or whose age, was already said: once, not at each start.
const told = new Set();
// Where the package of a platform holds lucidc; the universal package holds none.
/** @type {string | undefined} */
let bundled;
// What each origin of the program is called, in the output and the status.
const ORIGINS = {setting: 'lucid.path', bundled: 'held by the extension', path: 'from the PATH'};
// The last start or restart: each waits for the one before, so that one server runs at most.
/** @type {Promise<void>} */
let pending = Promise.resolve();

/** @param {vscode.ExtensionContext} context */
function activate(context) {
  output = vscode.window.createOutputChannel('Lucid', {log: true});
  bundled = join(context.extensionPath, 'bin', 'lucidc');
  status = vscode.languages.createLanguageStatusItem('lucid.lucidc', {language: 'lucid'});
  status.name = 'lucidc';
  status.text = 'lucidc';
  status.command = {title: 'Show Output', command: 'lucid.showOutput'};
  context.subscriptions.push(
    output,
    status,
    vscode.commands.registerCommand('lucid.restart', restart),
    vscode.commands.registerCommand('lucid.showOutput', () => output.show(true)),
    vscode.workspace.onDidChangeConfiguration(event => {
      if (['lucid.path', 'lucid.clarinetOnSave', 'lucid.inlayHints'].some(setting => event.affectsConfiguration(setting))) {
        told.clear();
        restart();
      }
    }),
    // In an untrusted folder, nothing runs until the folder is trusted.
    vscode.workspace.onDidGrantWorkspaceTrust(restart),
  );
  return restart();
}

/** The lucidc to run, from the first workspace folder. */
function chooseLucidc() {
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  const setting = String(vscode.workspace.getConfiguration('lucid').get('path') ?? '');
  return lucidc.choose({setting, folder, bundled, cwd: folder ?? process.cwd()}).then(choice => ({folder, ...choice}));
}

/**
 * Says once that `program` cannot be started, with a button to the setting.
 * @param {string} program
 */
function missing(program) {
  status.severity = vscode.LanguageStatusSeverity.Error;
  status.text = 'lucidc not found';
  status.detail = program;
  if (told.has(program)) return;
  told.add(program);
  output.error(`lucidc not found: ${program}`);
  vscode.window
    .showErrorMessage(`Lucid: the compiler cannot be started (${program}). Install lucidc, or set lucid.path.`, 'Open Settings')
    .then(choice => {
      if (choice) vscode.commands.executeCommand('workbench.action.openSettings', 'lucid.path');
    });
}

// Starts `lucidc lsp`, once the folder is trusted and the program found.
async function start() {
  if (!vscode.workspace.isTrusted) return;
  const {folder, program, origin, answer, skipped} = await chooseLucidc();
  const cwd = folder ?? process.cwd();
  if (skipped && !told.has(skipped.program)) {
    told.add(skipped.program);
    output.warn(`the lucidc held by the extension cannot be started (${skipped.reason}): ${skipped.program}; the lucidc of the PATH runs instead`);
    vscode.window.showWarningMessage(`Lucid: the lucidc held by the extension cannot be started (${skipped.reason}); the lucidc of the PATH runs instead.`);
  }
  if (answer.missing) return missing(program);
  const version = lucidc.version(answer.stdout);
  output.info(`lucidc ${version?.text ?? 'of an unknown version'}, ${ORIGINS[origin]}: ${program}`);
  status.severity = vscode.LanguageStatusSeverity.Information;
  status.text = `lucidc ${version?.text ?? ''}`.trim();
  status.detail = `${ORIGINS[origin]}: ${program}`;
  if (!version?.supported) {
    status.severity = vscode.LanguageStatusSeverity.Warning;
    if (!told.has(program)) {
      told.add(program);
      vscode.window.showWarningMessage(`Lucid: ${program} is lucidc ${version?.text ?? 'of an unknown version'}; the language server needs lucidc 0.14 or later.`);
    }
    return;
  }
  const settings = vscode.workspace.getConfiguration('lucid');
  const clarinetOnSave = settings.get('clarinetOnSave') !== false;
  // The inlay hints of each kind (v0.17): the type that a function publishes, that of a binding.
  const inlayHints = {
    published: settings.get('inlayHints.published') !== false,
    bindings: settings.get('inlayHints.bindings') !== false,
  };
  client = new LanguageClient(
    'lucid',
    'Lucid',
    {command: program, args: ['lsp'], options: {cwd}},
    {
      documentSelector: [{scheme: 'file', language: 'lucid'}],
      outputChannel: output,
      initializationOptions: {clarinetOnSave, inlayHints},
    },
  );
  await client.start();
}

// Stops the server, if one runs, and starts it again, after the restarts asked before.
function restart() {
  pending = pending
    .then(async () => {
      const running = client;
      client = undefined;
      await running?.stop().catch(() => {});
      await start();
    })
    .catch(error => output.error(`lucidc lsp: ${error}`));
  return pending;
}

function deactivate() {
  return pending.then(() => client?.stop());
}

module.exports = {activate, deactivate};
