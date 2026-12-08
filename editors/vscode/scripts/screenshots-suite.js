// @ts-check
// Run in the VS Code that screenshots.js starts: the window at 1280×800, ClarityCoin.luc open,
// then three screenshots of the whole display, taken with ImageMagick's `import`.
'use strict';

const vscode = require('vscode');
const {execFileSync} = require('node:child_process');
const {mkdirSync} = require('node:fs');
const {join} = require('node:path');

const out = process.env.LUCID_SCREENSHOTS ?? '';
const pause = (/** @type {number} */ ms) => new Promise(wake => setTimeout(wake, ms));

// The display without the title bar, which names the window of a test.
/** @param {string} name */
function shot(name) {
  mkdirSync(out, {recursive: true});
  execFileSync('import', ['-window', 'root', '-crop', '1280x770+0+30', '+repage', join(out, `${name}.png`)]);
}
// Escape, as typed: it closes a hover or a list.
const escape = () => execFileSync('xdotool', ['key', 'Escape']);

/**
 * The first value of `probe` that is truthy, within 30 s.
 * @template T
 * @param {() => T} probe
 * @returns {Promise<NonNullable<T>>}
 */
async function until(probe) {
  for (const start = Date.now(); Date.now() - start < 30_000; await pause(100)) {
    const value = probe();
    if (value) return /** @type {NonNullable<T>} */ (value);
  }
  throw new Error('not within 30 s');
}

async function run() {
  // The window over the whole display.
  const ids = execFileSync('xdotool', ['search', '--onlyvisible', '--class', 'code'], {encoding: 'utf8'}).trim().split('\n');
  for (const id of ids) execFileSync('xdotool', ['windowmove', id, '0', '0', 'windowsize', id, '1280', '800']);
  for (const command of ['workbench.action.closeSidebar', 'workbench.action.closePanel', 'workbench.action.closeAuxiliaryBar']) {
    await vscode.commands.executeCommand(command);
  }
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? '';
  const uri = vscode.Uri.file(join(folder, 'ClarityCoin.luc'));
  const document = await vscode.workspace.openTextDocument(uri);
  const editor = await vscode.window.showTextDocument(document);
  // The server has analysed the file once its semantic tokens come.
  await until(() => vscode.languages.getDiagnostics(uri).length === 0 && document.getText().length > 0);
  await pause(3000);
  await vscode.commands.executeCommand('notifications.clearAll');

  // The hover of `transfer`, where it is declared: its type and its doc comment.
  const text = document.getText();
  const at = document.positionAt(text.indexOf('public fn transfer(') + 'public fn tr'.length);
  editor.selection = new vscode.Selection(at, at);
  editor.revealRange(new vscode.Range(at.translate(-12), at.translate(10)), vscode.TextEditorRevealType.AtTop);
  await pause(500);
  await vscode.commands.executeCommand('editor.action.showHover');
  await pause(2500);
  shot('hover');
  escape();

  // A warning while typing: the check of the sender removed, with the error it returned, so a
  // token moves from anyone.
  const check = text.indexOf('        require(tx.sender == sender');
  const listed = text.indexOf('    ///\n    /// @error ERR_NOT_TOKEN_OWNER\n');
  await editor.edit(edit => {
    edit.delete(new vscode.Range(document.positionAt(check), document.positionAt(text.indexOf('\n', check) + 1)));
    edit.delete(new vscode.Range(document.positionAt(listed), document.positionAt(listed + '    ///\n    /// @error ERR_NOT_TOKEN_OWNER\n'.length)));
  });
  const warning = await until(() => vscode.languages.getDiagnostics(uri).find(d => typeof d.code === 'object' && d.code.value === 'unchecked-sender'));
  editor.selection = new vscode.Selection(warning.range.start.translate(0, 2), warning.range.start.translate(0, 2));
  await pause(1500);
  await vscode.commands.executeCommand('editor.action.showHover');
  await pause(2500);
  shot('diagnostic');
  escape();
  await vscode.commands.executeCommand('undo');

  // A completion after `amount.`, in `mint`: the methods of a uint, with their signatures.
  const mint = document.lineAt(document.getText().split('\n').findIndex(l => l.includes('return clarity_coin.mint(')));
  await editor.edit(edit => edit.insert(mint.range.start, '        amount.\n'));
  const end = new vscode.Position(mint.lineNumber, '        amount.'.length);
  editor.selection = new vscode.Selection(end, end);
  await pause(1500);
  await vscode.commands.executeCommand('editor.action.triggerSuggest');
  await pause(2500);
  shot('completion');
  await vscode.commands.executeCommand('hideSuggestWidget');
  await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor');
}

module.exports = {run};
