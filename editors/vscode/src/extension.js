// @ts-check
// Lucid for Stacks: the diagnostics of `lucidc check` on save, and `lucidc fmt -` as the formatter
// of Lucid sources. The highlighting and the language configuration are declared in package.json.
'use strict';

const vscode = require('vscode');
const {readFileSync} = require('node:fs');
const {resolve} = require('node:path');
const {parse} = require('./diagnostics.js');
const {commandFor} = require('./project.js');
const lucidc = require('./lucidc.js');

/** @type {vscode.DiagnosticCollection} */
let collection;
/** @type {vscode.OutputChannel} */
let output;
/** @type {vscode.LanguageStatusItem} */
let status;
// The files that each scope (a manifest, or a file) put diagnostics on, for the next run of the
// scope to replace them.
/** @type {Map<string, string[]>} */
const shown = new Map();
// The run of each scope still going, which a later run of the scope stops.
/** @type {Map<string, () => void>} */
const running = new Map();
// The scopes checked once, for `lucid.checkOnOpen`.
const opened = new Set();
// The version of each program, read once: `null` when it cannot be started.
/** @type {Map<string, Promise<{text: string, supported: boolean} | null | undefined>>} */
const versions = new Map();
// The programs whose absence, or whose age, was already said: once, not at each save.
const told = new Set();

/** @param {vscode.ExtensionContext} context */
function activate(context) {
  collection = vscode.languages.createDiagnosticCollection('lucid');
  output = vscode.window.createOutputChannel('Lucid');
  status = vscode.languages.createLanguageStatusItem('lucid.lucidc', {language: 'lucid'});
  status.name = 'lucidc';
  status.text = 'lucidc';
  status.command = {title: 'Show Output', command: 'lucid.showOutput'};
  context.subscriptions.push(
    collection,
    output,
    status,
    vscode.workspace.onDidSaveTextDocument(document => {
      if (document.languageId === 'lucid' && setting(document, 'checkOnSave')) check(document);
    }),
    vscode.workspace.onDidOpenTextDocument(opening),
    vscode.languages.registerDocumentFormattingEditProvider({language: 'lucid'}, {provideDocumentFormattingEdits: format}),
    vscode.commands.registerCommand('lucid.check', () => {
      const document = vscode.window.activeTextEditor?.document;
      if (document?.languageId === 'lucid') check(document);
      else vscode.window.showInformationMessage('Lucid: open a .luc file to check it.');
    }),
    vscode.commands.registerCommand('lucid.showOutput', () => output.show(true)),
    vscode.workspace.onDidChangeConfiguration(event => {
      if (event.affectsConfiguration('lucid.path')) {
        versions.clear();
        told.clear();
      }
    }),
  );
  vscode.workspace.textDocuments.forEach(opening);
}

/**
 * @param {vscode.TextDocument} document
 * @param {string} key
 */
function setting(document, key) {
  return vscode.workspace.getConfiguration('lucid', document).get(key);
}

/** @param {vscode.TextDocument} document */
function opening(document) {
  if (document.languageId !== 'lucid' || document.uri.scheme !== 'file' || !setting(document, 'checkOnOpen')) return;
  const {key} = commandFor(document.uri.fsPath, document.getText());
  if (!opened.has(key)) check(document);
}

/**
 * The program that `lucid.path` names for this document.
 * @param {vscode.TextDocument} document
 */
function programOf(document) {
  const folder = vscode.workspace.getWorkspaceFolder(document.uri)?.uri.fsPath ?? vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  return lucidc.program(String(setting(document, 'path') ?? 'lucidc'), folder);
}

/**
 * Says once that `program` cannot be started.
 * @param {string} program
 */
function missing(program) {
  status.severity = vscode.LanguageStatusSeverity.Error;
  status.text = 'lucidc not found';
  status.detail = program;
  if (told.has(program)) return;
  told.add(program);
  output.appendLine(`lucidc not found: ${program}`);
  vscode.window
    .showErrorMessage(`Lucid: the compiler cannot be started (${program}). Install lucidc, or set lucid.path.`, 'Open Settings')
    .then(choice => {
      if (choice) vscode.commands.executeCommand('workbench.action.openSettings', 'lucid.path');
    });
}

/**
 * The version of `program`, read once; `null` when it cannot be started.
 * @param {string} program
 * @param {string} cwd
 */
function versionOf(program, cwd) {
  let known = versions.get(program);
  if (!known) {
    known = lucidc.run(program, ['--version'], {cwd, timeout: 30_000}).done.then(outcome => {
      if (outcome.missing) {
        versions.delete(program);
        return null;
      }
      return lucidc.version(outcome.stdout);
    });
    versions.set(program, known);
  }
  return known;
}

/**
 * Runs `lucidc check` for a saved source (src/project.js chooses what it checks), and puts its
 * diagnostics on the files they name.
 * @param {vscode.TextDocument} document
 */
async function check(document) {
  if (!vscode.workspace.isTrusted || document.uri.scheme !== 'file') return;
  const file = document.uri.fsPath;
  const command = commandFor(file, document.getText());
  opened.add(command.key);
  const program = programOf(document);
  const version = await versionOf(program, command.cwd);
  if (version === null) return missing(program);
  if (command.kind !== 'syntax' && !version?.supported) {
    status.severity = vscode.LanguageStatusSeverity.Warning;
    status.text = `lucidc ${version?.text ?? '?'}`;
    if (!told.has(program)) {
      told.add(program);
      vscode.window.showWarningMessage(`Lucid: ${program} is lucidc ${version?.text ?? 'of an unknown version'}; the diagnostics on save need lucidc 0.14 or later, for \`lucidc check\`.`);
    }
    return;
  }
  running.get(command.key)?.();
  const started = Date.now();
  const run = lucidc.run(program, command.args, {cwd: command.cwd, input: command.input});
  running.set(command.key, run.cancel);
  const outcome = await run.done;
  if (outcome.cancelled) return;
  running.delete(command.key);
  if (outcome.missing) {
    versions.delete(program);
    return missing(program);
  }
  // The lines of a file as lucidc read it: from the disk, or the text given on standard input.
  const lines = (/** @type {string} */ f) => {
    if (command.kind === 'syntax' && f === '<stdin>') return document.getText().split(/\r?\n/);
    try {
      return readFileSync(resolve(command.cwd, f), 'utf8').split(/\r?\n/);
    } catch {
      return undefined;
    }
  };
  const {problems, other} = parse(outcome.stderr, lines);
  const seconds = ((Date.now() - started) / 1000).toFixed(2);
  output.appendLine(`${program} ${command.args.join(' ')}: ${problems.length} diagnostic${problems.length === 1 ? '' : 's'} in ${seconds} s`);
  for (const line of other) output.appendLine(line);
  /** @type {Map<string, vscode.Diagnostic[]>} */
  const byFile = new Map();
  for (const p of problems) {
    // The refusal of `deny_warnings` has no position, and repeats the warnings already shown.
    if (p.file === null && p.origin === 'lint') {
      output.appendLine(`error: ${p.message}`);
      continue;
    }
    // An error without a position stands at the start of the manifest, or of the file.
    const target = p.file === null ? command.key : command.kind === 'syntax' && p.file === '<stdin>' ? file : resolve(command.cwd, p.file);
    if (p.file === null) output.appendLine(`error: ${p.message}`);
    const range = p.range ? new vscode.Range(p.range.start.line, p.range.start.character, p.range.end.line, p.range.end.character) : new vscode.Range(0, 0, 0, 0);
    const severity = p.severity === 'warning' ? vscode.DiagnosticSeverity.Warning : vscode.DiagnosticSeverity.Error;
    const diagnostic = new vscode.Diagnostic(range, p.message, severity);
    diagnostic.source = 'lucidc';
    diagnostic.code = p.href ? {value: p.code, target: vscode.Uri.parse(p.href)} : p.code;
    if (p.unnecessary) diagnostic.tags = [vscode.DiagnosticTag.Unnecessary];
    if (p.related.length) {
      diagnostic.relatedInformation = p.related.map(
        r =>
          new vscode.DiagnosticRelatedInformation(
            new vscode.Location(vscode.Uri.file(resolve(command.cwd, r.file)), new vscode.Range(r.range.start.line, r.range.start.character, r.range.end.line, r.range.end.character)),
            r.message,
          ),
      );
    }
    if (!byFile.has(target)) byFile.set(target, []);
    byFile.get(target)?.push(diagnostic);
  }
  for (const stale of shown.get(command.key) ?? []) {
    if (!byFile.has(stale)) collection.delete(vscode.Uri.file(stale));
  }
  for (const [target, list] of byFile) collection.set(vscode.Uri.file(target), list);
  shown.set(command.key, [...byFile.keys()]);
  const errors = problems.filter(p => p.severity === 'error').length;
  status.severity = errors ? vscode.LanguageStatusSeverity.Warning : vscode.LanguageStatusSeverity.Information;
  status.text = `lucidc ${version?.text ?? ''}`.trim();
  status.detail = errors ? `${errors} error${errors === 1 ? '' : 's'}` : 'checked';
}

/**
 * The formatting of a document by `lucidc fmt -`: the whole text replaced, or no edit when it is
 * already formatted, or when it does not parse (the error goes to the status bar).
 * @param {vscode.TextDocument} document
 * @param {vscode.FormattingOptions} _options
 * @param {vscode.CancellationToken} token
 * @returns {Promise<vscode.TextEdit[]>}
 */
async function format(document, _options, token) {
  if (!vscode.workspace.isTrusted) return [];
  const program = programOf(document);
  const text = document.getText();
  const cwd = document.uri.scheme === 'file' ? resolve(document.uri.fsPath, '..') : (vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? process.cwd());
  const run = lucidc.run(program, ['fmt', '-', '--message-format', 'json'], {cwd, input: text, timeout: 30_000});
  token.onCancellationRequested(run.cancel);
  const outcome = await run.done;
  if (outcome.cancelled) return [];
  if (outcome.missing) {
    missing(program);
    return [];
  }
  if (outcome.status !== 0) {
    const [first] = parse(outcome.stderr, () => text.split(/\r?\n/)).problems;
    const where = first?.range ? `${first.range.start.line + 1}:${first.range.start.character + 1}: ` : '';
    vscode.window.setStatusBarMessage(`$(error) lucidc fmt: ${where}${first?.message ?? outcome.stderr.trim()}`, 8000);
    return [];
  }
  // lucidc writes line feeds; a document written with CRLF keeps them.
  const formatted = document.eol === vscode.EndOfLine.CRLF ? outcome.stdout.replace(/\r?\n/g, '\r\n') : outcome.stdout;
  if (formatted === text) return [];
  return [vscode.TextEdit.replace(new vscode.Range(document.positionAt(0), document.positionAt(text.length)), formatted)];
}

function deactivate() {
  for (const cancel of running.values()) cancel();
}

module.exports = {activate, deactivate};
