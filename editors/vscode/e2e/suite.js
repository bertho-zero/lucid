// @ts-check
// Run in the VS Code that e2e/run.js starts: a Lucid file opened, the diagnostic of the real
// `lucidc lsp` while it is typed, not saved, a hover, a definition, a completion, the semantic
// tokens, an inlay hint and a signature help, then formatting, then two restarts asked at once; last, a module
// edited on disk while the contract that imports it is open. On Linux, the server is the lucidc
// that run.js expects, LUCID_E2E_LUCIDC: that of `lucid.path`, or the one held by the package.
'use strict';

const vscode = require('vscode');
const assert = require('node:assert/strict');
const {writeFileSync} = require('node:fs');
const {join} = require('node:path');
const {program, servers} = require('./servers.js');

/**
 * The first value of `probe` that is truthy, within 30 s.
 * @template T
 * @param {string} what
 * @param {() => T} probe
 * @returns {Promise<NonNullable<T>>}
 */
async function until(what, probe) {
  for (const start = Date.now(); Date.now() - start < 30_000; ) {
    const value = probe();
    if (value) return /** @type {NonNullable<T>} */ (value);
    await new Promise(wake => setTimeout(wake, 50));
  }
  throw new Error(`no ${what} within 30 s`);
}

async function run() {
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? '';
  const uri = vscode.Uri.file(join(folder, 'Typo.luc'));
  const document = await vscode.workspace.openTextDocument(uri);
  const editor = await vscode.window.showTextDocument(document);
  assert.equal(document.languageId, 'lucid');

  // An unknown name, from the server.
  const error = await until('error', () => vscode.languages.getDiagnostics(uri).find(d => d.source === 'lucidc'));
  assert.deepEqual([error.code, error.severity, error.range.start.line, error.range.start.character], ['names', vscode.DiagnosticSeverity.Error, 3, 15]);
  assert.match(error.message, /^unknown value `totl`; close name: state variable `total`/);
  if (process.platform === 'linux') assert.deepEqual(servers(folder).map(program), [process.env.LUCID_E2E_LUCIDC]);

  // Typed, not saved: the name fixed, a binding that nothing reads, its warning.
  const line = document.lineAt(3);
  await editor.edit(edit => edit.replace(line.range, '        let unused = 1;\n        return total;'));
  const warning = await until('warning', () => {
    const found = vscode.languages.getDiagnostics(uri);
    return found.length === 1 && found[0].code !== 'names' ? found[0] : undefined;
  });
  assert.equal(document.isDirty, true);
  assert.equal(warning.severity, vscode.DiagnosticSeverity.Warning);
  assert.deepEqual(warning.tags, [vscode.DiagnosticTag.Unnecessary]);
  const code = /** @type {{value: string, target: vscode.Uri}} */ (warning.code);
  assert.equal(code.value, 'unused-binding');
  assert.match(code.target.toString(true), /docs\/warnings\.md#unused-binding$/);

  // The hover of `total` and its definition (v0.14, step 14b-7).
  const total = new vscode.Position(4, 17);
  /** @type {vscode.Hover[]} */
  const hovers = await vscode.commands.executeCommand('vscode.executeHoverProvider', uri, total);
  const shown = hovers.flatMap(h => h.contents.map(c => (typeof c === 'string' ? c : c.value))).join('\n');
  assert.match(shown, /state total: uint/);
  /** @type {(vscode.Location | vscode.LocationLink)[]} */
  const definitions = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', uri, total);
  const range = definitions.map(d => ('range' in d ? d.range : d.targetRange))[0];
  assert.deepEqual([range?.start.line, range?.start.character], [1, 10]);
  // A completion there (step 14b-8): the names in scope.
  /** @type {vscode.CompletionList} */
  const completed = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', uri, new vscode.Position(4, 15));
  const labels = completed.items.map(i => (typeof i.label === 'string' ? i.label : i.label.label));
  assert.ok(labels.includes('total') && labels.includes('unused'), labels.join(' '));
  // The semantic tokens (step 14b-9): `total`, read on line 4, is a variable.
  /** @type {vscode.SemanticTokensLegend} */
  const legend = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokensLegend', uri);
  /** @type {vscode.SemanticTokens} */
  const semantic = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', uri);
  const rows = [];
  for (let i = 0, line = 0, column = 0; i < semantic.data.length; i += 5) {
    line += semantic.data[i];
    column = semantic.data[i] ? semantic.data[i + 1] : column + semantic.data[i + 1];
    rows.push([line, column, legend.tokenTypes[semantic.data[i + 3]]].join(' '));
  }
  assert.ok(rows.includes('4 15 variable'), rows.join(', '));
  // The inlay hints (v0.17): the type of a binding written without one, after its name.
  /** @type {vscode.InlayHint[]} */
  const inlays = await vscode.commands.executeCommand('vscode.executeInlayHintProvider', uri, new vscode.Range(0, 0, document.lineCount, 0));
  assert.deepEqual(inlays.map(h => [h.position.line, h.position.character, h.label, h.kind]), [[3, 18, ': int', vscode.InlayHintKind.Type]]);
  // The signature help of a call being typed (v0.15): a function of the standard library, at its
  // third argument.
  await editor.edit(edit => edit.replace(document.lineAt(4).range, '        stx.transfer(1, tx.sender, '));
  /** @type {vscode.SignatureHelp} */
  const help = await vscode.commands.executeCommand('vscode.executeSignatureHelpProvider', uri, document.lineAt(4).range.end, ',');
  assert.equal(help.signatures[0]?.label, 'stx.transfer(amount: uint, sender: principal, recipient: principal): Result<bool, uint>');
  assert.equal(help.activeParameter, 2);

  // Formatting, by the server.
  await editor.edit(edit => edit.replace(new vscode.Range(0, 0, document.lineCount, 0), 'contract Typo{state total:uint=0;}\n'));
  await vscode.commands.executeCommand('editor.action.formatDocument');
  assert.equal(document.getText(), 'contract Typo {\n    state total: uint = 0;\n}\n');

  // Two restarts asked at once: one server after them, which checks the text again.
  await editor.edit(edit => edit.replace(new vscode.Range(0, 0, document.lineCount, 0), 'contract Typo {\n    readonly fn f(): uint {\n        return totl;\n    }\n}\n'));
  await until('error', () => vscode.languages.getDiagnostics(uri).find(d => d.code === 'names'));
  await Promise.all([vscode.commands.executeCommand('lucid.restart'), vscode.commands.executeCommand('lucid.restart')]);
  await until('error after the restarts', () => vscode.languages.getDiagnostics(uri).find(d => d.code === 'names'));
  if (process.platform === 'linux') assert.equal(servers(folder).length, 1);
  await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor');

  // A module edited on disk, not in the editor, while the contract that imports it is open
  // (v0.15): VS Code watches the files that the server registers; the contract is analysed again.
  const shared = join(folder, 'Shared.luc');
  writeFileSync(shared, 'const CEILING = 10u;\n');
  const main = vscode.Uri.file(join(folder, 'Main.luc'));
  writeFileSync(main.fsPath, 'import { LIMIT } from "./Shared.luc";\n\ncontract Main {\n    readonly fn f(): uint { return LIMIT; }\n}\n');
  await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(main));
  await until('error of the import', () => vscode.languages.getDiagnostics(main).find(d => d.message.includes('LIMIT')));
  writeFileSync(shared, 'const LIMIT = 10u;\n');
  await until('no error once the module is written', () => vscode.languages.getDiagnostics(main).length === 0);
  await vscode.commands.executeCommand('workbench.action.closeActiveEditor');
}

module.exports = {run};
