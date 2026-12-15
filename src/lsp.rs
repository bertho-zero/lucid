// The language server (v0.14, step 14b-5): `lucidc lsp`, the Language Server Protocol on the
// standard input and output, on `lsp-server` and `lsp-types`.
//
// One thread analyses: it reads the messages, and after each batch of them (the changes that
// arrived meanwhile coalesced) runs every stage of Lucid (analysis.rs) on the scopes that changed,
// the texts of the editor read in place of the disk (`Sources`), and publishes their
// diagnostics. On save, a second thread runs Clarinet on the contracts of the scope; its
// diagnostics stay until the next save of the scope, but those whose range is gone. A scope is the
// project of the nearest `lucid.json` that lists the file, or that the file, a module, may serve;
// otherwise the file alone. Positions are in UTF-16, the text is sent whole.
use crate::analysis::{self, Sources};
use crate::complete::{self, Context, Receiver as Before};
use crate::diagnostics::{Diagnostic as Found, Severity, Stage};
use crate::ide::{self, Workspace};
use crate::index::{self, Deployed, Index, Target};
use crate::{clarinet, lint, lower, modules::Modules, parser::Parser, project, semantic, validate};
use crate::{Contract, Parsed};
use crossbeam_channel::{select, unbounded, Receiver, Sender, TryRecvError};
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types as lsp;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::str::FromStr;

// The documentation on GitHub, whose section of a warning a warning links to: the section that
// its JSON diagnostic gives on the site (manual.rs, `diagnostic_section`).
const DOCS: &str = "https://github.com/bertho-zero/lucid/blob/main/docs";
fn warning_link(name: &str) -> Option<String> {
    let (page, anchor) = crate::manual::diagnostic_section(name)?.split_once('#')?;
    Some(format!("{DOCS}/{page}.md#{anchor}"))
}

pub const HELP: &str = "Usage: lucidc lsp

Runs the language server of Lucid on the standard input and output (the Language Server
Protocol): the errors and warnings of every stage of Lucid on each change, the texts of the
editor read in place of the disk; those of Clarinet on each save; formatting. An editor
starts it; see docs/editors.md.";

// What a document belongs to: the project of a manifest, a contract alone, or a module alone,
// whose syntax only is checked.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Project(PathBuf),
    File(PathBuf),
    Module(PathBuf),
}
impl Scope {
    // The file where a diagnostic without a position stands, at its start.
    fn anchor(&self) -> &Path {
        match self {
            Scope::Project(path) | Scope::File(path) | Scope::Module(path) => path,
        }
    }
}

// A contract handed to the thread that runs Clarinet: what Clarinet validates of it.
struct Copied {
    name: String,
    path: PathBuf,
    source: String,
    built: lower::Output,
}
impl clarinet::Validated for Copied {
    fn name(&self) -> &str {
        &self.name
    }
    fn path(&self) -> &Path {
        &self.path
    }
    fn source(&self) -> &str {
        &self.source
    }
    fn built(&self) -> &lower::Output {
        &self.built
    }
}
struct Job {
    scope: Scope,
    generation: u64,
    setup: Stage,
    epoch: String,
    deps: Dependencies,
    contracts: Vec<Copied>,
}
struct Done {
    scope: Scope,
    generation: u64,
    result: Result<BTreeMap<String, Vec<lint::Relayed>>, Vec<Found>>,
}

// `lucidc lsp`: the server on the standard input and output.
pub fn serve(mut args: impl Iterator<Item = String>) -> Result<(), crate::Failure> {
    if let Some(arg) = args.next() {
        if arg == "-h" || arg == "--help" {
            println!("{HELP}");
            return Ok(());
        }
        return Err(Stage::Cli.fail(format!("`lucidc lsp` takes no argument: `{arg}`")));
    }
    let (connection, io) = Connection::stdio();
    let served = run(&connection, crate::clarinet_tool());
    drop(connection);
    io.join().map_err(|e| Stage::Cli.fail(e.to_string()))?;
    served.map_err(|e| Stage::Cli.fail(e))
}

// The server on `connection`, Clarinet being `tool`, until the client asks it to exit.
pub fn run(connection: &Connection, tool: PathBuf) -> Result<(), String> {
    let (id, params) = connection.initialize_start().map_err(|e| e.to_string())?;
    let params: lsp::InitializeParams =
        serde_json::from_value(params).map_err(|e| e.to_string())?;
    let capabilities = lsp::ServerCapabilities {
        position_encoding: Some(lsp::PositionEncodingKind::UTF16),
        text_document_sync: Some(lsp::TextDocumentSyncCapability::Options(
            lsp::TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(lsp::TextDocumentSyncKind::FULL),
                save: Some(lsp::TextDocumentSyncSaveOptions::Supported(true)),
                ..Default::default()
            },
        )),
        document_formatting_provider: Some(lsp::OneOf::Left(true)),
        hover_provider: Some(lsp::HoverProviderCapability::Simple(true)),
        definition_provider: Some(lsp::OneOf::Left(true)),
        document_symbol_provider: Some(lsp::OneOf::Left(true)),
        inlay_hint_provider: Some(lsp::OneOf::Left(true)),
        completion_provider: Some(lsp::CompletionOptions {
            trigger_characters: Some(vec![".".to_owned()]),
            ..Default::default()
        }),
        signature_help_provider: Some(lsp::SignatureHelpOptions {
            trigger_characters: Some(vec!["(".to_owned(), ",".to_owned()]),
            ..Default::default()
        }),
        semantic_tokens_provider: Some(
            lsp::SemanticTokensOptions {
                legend: lsp::SemanticTokensLegend {
                    token_types: semantic::TYPES
                        .iter()
                        .map(|t| lsp::SemanticTokenType::new(t))
                        .collect(),
                    token_modifiers: semantic::MODIFIERS
                        .iter()
                        .map(|m| lsp::SemanticTokenModifier::new(m))
                        .collect(),
                },
                full: Some(lsp::SemanticTokensFullOptions::Bool(true)),
                ..Default::default()
            }
            .into(),
        ),
        ..Default::default()
    };
    let result = serde_json::json!({
        "capabilities": capabilities,
        "serverInfo": {"name": "lucidc", "version": env!("CARGO_PKG_VERSION")},
    });
    connection
        .initialize_finish(id, result)
        .map_err(|e| e.to_string())?;
    // The files changed on disk (v0.15), asked of a client that registers the watch: the
    // sources, the Clarity and the interfaces of the dependencies, the manifests.
    let watch = params
        .capabilities
        .workspace
        .as_ref()
        .and_then(|w| w.did_change_watched_files)
        .and_then(|d| d.dynamic_registration)
        .unwrap_or(false);
    if watch {
        let watchers = ["**/*.luc", "**/*.clar", "**/*.json"]
            .map(|glob| serde_json::json!({"globPattern": glob}));
        let registration = serde_json::json!({"registrations": [{
            "id": "lucid-files",
            "method": "workspace/didChangeWatchedFiles",
            "registerOptions": {"watchers": watchers},
        }]});
        let request = Request::new(
            "lucid-files".to_owned().into(),
            "client/registerCapability".to_owned(),
            registration,
        );
        connection
            .sender
            .send(request.into())
            .map_err(|e| e.to_string())?;
    }
    let mut roots: Vec<PathBuf> = params
        .workspace_folders
        .unwrap_or_default()
        .iter()
        .filter_map(|f| path_of(&f.uri))
        .collect();
    #[allow(deprecated)]
    if let Some(root) = params.root_uri.as_ref().and_then(path_of) {
        roots.push(root);
    }
    // Whether the client asks again for the inlay hints of its documents when the server says
    // they changed (v0.17, step 17c).
    let refresh = params
        .capabilities
        .workspace
        .as_ref()
        .and_then(|w| w.inlay_hint.as_ref())
        .and_then(|i| i.refresh_support)
        .unwrap_or(false);
    // Likewise for the semantic tokens (v0.20).
    let refresh_tokens = params
        .capabilities
        .workspace
        .as_ref()
        .and_then(|w| w.semantic_tokens.as_ref())
        .and_then(|t| t.refresh_support)
        .unwrap_or(false);
    // The options of the client (v0.14, step 14b-6): `clarinetOnSave`, `true` unless `false`; the
    // inlay hints of each kind (v0.17, step 17c), `inlayHints.published` and
    // `inlayHints.bindings`, likewise.
    let options = params.initialization_options.unwrap_or_default();
    let clarinet_on_save = options["clarinetOnSave"].as_bool().unwrap_or(true);
    let hints = Hints {
        published: options["inlayHints"]["published"].as_bool().unwrap_or(true),
        bindings: options["inlayHints"]["bindings"].as_bool().unwrap_or(true),
    };
    let (jobs, queue) = unbounded::<Job>();
    let (finished, results) = unbounded::<Done>();
    let worker = std::thread::spawn(move || clarinet(&tool, queue, finished));
    let mut server = Server {
        sender: connection.sender.clone(),
        roots,
        open: BTreeMap::new(),
        scopes: BTreeMap::new(),
        dirty: BTreeSet::new(),
        saved: BTreeSet::new(),
        lucid: BTreeMap::new(),
        clarinet: BTreeMap::new(),
        pending: BTreeMap::new(),
        generation: 0,
        jobs: Some(jobs),
        clarinet_on_save,
        hints,
        refresh,
        refresh_tokens,
        refreshes: 0,
        touched: BTreeSet::new(),
        shutdown: false,
        indexes: BTreeMap::new(),
        places: BTreeMap::new(),
        read: BTreeMap::new(),
    };
    let served = server.serve(connection, &results);
    // The thread of Clarinet ends with its queue, and stops the run it may be doing.
    server.jobs = None;
    let _ = worker.join();
    served
}

// The kinds of inlay hints that the client wants (v0.17, step 17c): the type that a function
// publishes when it is another one, the type of a `let` or a `const` written without one.
#[derive(Clone, Copy)]
struct Hints {
    published: bool,
    bindings: bool,
}

struct Server {
    sender: Sender<Message>,
    // The folders of the workspace: the search of a manifest stops at the one of a file.
    roots: Vec<PathBuf>,
    // The documents open in the editor, and the scope of each.
    open: BTreeMap<PathBuf, String>,
    scopes: BTreeMap<PathBuf, Scope>,
    // The scopes to analyse, and those saved, to validate, after the batch of messages.
    dirty: BTreeSet<Scope>,
    saved: BTreeSet<Scope>,
    // The diagnostics of each scope, by file: those of Lucid, from its last analysis, and those
    // of Clarinet, from its last save.
    lucid: BTreeMap<Scope, BTreeMap<PathBuf, Vec<lsp::Diagnostic>>>,
    clarinet: BTreeMap<Scope, BTreeMap<PathBuf, Vec<lsp::Diagnostic>>>,
    // The contracts of the last save of each scope that Clarinet validates, for its lints.
    pending: BTreeMap<Scope, (u64, Vec<Contract>)>,
    generation: u64,
    jobs: Option<Sender<Job>>,
    // Whether a save runs Clarinet (the option `clarinetOnSave` of the client).
    clarinet_on_save: bool,
    // The inlay hints that the client wants; whether it asks for them again on
    // `workspace/inlayHint/refresh`, and for its semantic tokens on
    // `workspace/semanticTokens/refresh` (v0.20), and how many times it was asked to; the
    // documents changed since the last analysis, whose hints and tokens the client asks for anyway.
    hints: Hints,
    refresh: bool,
    refresh_tokens: bool,
    refreshes: u64,
    touched: BTreeSet<PathBuf>,
    shutdown: bool,
    // The index of the names of each contract of the last analysis of its scope, with the text
    // it read (v0.14, step 14b-7): the hover and the go to definition answer from it while the
    // text is the same; from the file read alone otherwise.
    indexes: BTreeMap<PathBuf, (Scope, String, Rc<Index>)>,
    // Where the contracts and the dependencies of each scope are, by their names.
    places: BTreeMap<Scope, BTreeMap<String, PathBuf>>,
    // The files that the last analysis of each scope read or looked for (v0.15).
    read: BTreeMap<Scope, BTreeSet<PathBuf>>,
}

impl Server {
    fn serve(&mut self, connection: &Connection, results: &Receiver<Done>) -> Result<(), String> {
        loop {
            select! {
                recv(connection.receiver) -> message => {
                    let Ok(first) = message else { return Ok(()) };
                    // The messages that arrived meanwhile: their changes, analysed once.
                    let batch: Vec<Message> =
                        std::iter::once(first).chain(connection.receiver.try_iter()).collect();
                    for message in batch {
                        if !self.handle(message)? {
                            return Ok(());
                        }
                    }
                    self.flush()?;
                }
                recv(results) -> done => {
                    if let Ok(done) = done {
                        self.validated(done)?;
                    }
                }
            }
        }
    }

    // One message; `false` on `exit`.
    fn handle(&mut self, message: Message) -> Result<bool, String> {
        match message {
            // A request is answered after the changes before it are analysed and published.
            Message::Request(request) => {
                self.flush()?;
                self.request(request)?
            }
            Message::Notification(n) if n.method == "exit" => return Ok(false),
            // A notification whose parameters do not read is left aside.
            Message::Notification(n) => match n.method.as_str() {
                "textDocument/didOpen" => {
                    if let Ok(p) = params::<lsp::DidOpenTextDocumentParams>(n.params) {
                        if let Some(path) = path_of(&p.text_document.uri) {
                            self.changed(path, Some(p.text_document.text));
                        }
                    }
                }
                "textDocument/didChange" => {
                    // The whole text: the last change holds it.
                    if let Ok(p) = params::<lsp::DidChangeTextDocumentParams>(n.params) {
                        if let (Some(path), Some(change)) = (
                            path_of(&p.text_document.uri),
                            p.content_changes.into_iter().last(),
                        ) {
                            self.changed(path, Some(change.text));
                        }
                    }
                }
                "textDocument/didClose" => {
                    if let Ok(p) = params::<lsp::DidCloseTextDocumentParams>(n.params) {
                        if let Some(path) = path_of(&p.text_document.uri) {
                            self.changed(path, None);
                        }
                    }
                }
                "workspace/didChangeWatchedFiles" => {
                    if let Ok(p) = params::<lsp::DidChangeWatchedFilesParams>(n.params) {
                        self.disk(&p.changes);
                    }
                }
                "textDocument/didSave" if self.clarinet_on_save => {
                    if let Ok(p) = params::<lsp::DidSaveTextDocumentParams>(n.params) {
                        if let Some(scope) = path_of(&p.text_document.uri)
                            .and_then(|path| self.scopes.get(&path).cloned())
                        {
                            self.dirty.insert(scope.clone());
                            self.saved.insert(scope);
                        }
                    }
                }
                _ => {}
            },
            Message::Response(_) => {}
        }
        Ok(true)
    }

    fn request(&mut self, request: Request) -> Result<(), String> {
        let response = if self.shutdown {
            Response::new_err(
                request.id,
                ErrorCode::InvalidRequest as i32,
                "the server is shutting down".into(),
            )
        } else {
            match request.method.as_str() {
                "shutdown" => {
                    self.shutdown = true;
                    Response::new_ok(request.id, ())
                }
                "textDocument/hover" => self.answer(request, |server, p: lsp::HoverParams| {
                    server.hover(&p.text_document_position_params)
                }),
                "textDocument/definition" => {
                    self.answer(request, |server, p: lsp::GotoDefinitionParams| {
                        server
                            .definition(&p.text_document_position_params)
                            .map(lsp::GotoDefinitionResponse::Scalar)
                    })
                }
                "textDocument/completion" => {
                    self.answer(request, |server, p: lsp::CompletionParams| {
                        server
                            .completion(&p.text_document_position)
                            .map(lsp::CompletionResponse::Array)
                    })
                }
                "textDocument/signatureHelp" => {
                    self.answer(request, |server, p: lsp::SignatureHelpParams| {
                        server.signature_help(&p.text_document_position_params)
                    })
                }
                "textDocument/semanticTokens/full" => {
                    self.answer(request, |server, p: lsp::SemanticTokensParams| {
                        let path = path_of(&p.text_document.uri)?;
                        let (text, index) = ide::view(server, &path)?;
                        let data = semantic::tokens(&index, &text)
                            .into_iter()
                            .map(|[delta_line, delta_start, length, token_type, modifiers]| {
                                lsp::SemanticToken {
                                    delta_line,
                                    delta_start,
                                    length,
                                    token_type,
                                    token_modifiers_bitset: modifiers,
                                }
                            })
                            .collect();
                        Some(lsp::SemanticTokensResult::Tokens(lsp::SemanticTokens {
                            result_id: None,
                            data,
                        }))
                    })
                }
                "textDocument/inlayHint" => self
                    .answer(request, |server, p: lsp::InlayHintParams| {
                        server.inlay_hints(&p)
                    }),
                "textDocument/documentSymbol" => {
                    self.answer(request, |server, p: lsp::DocumentSymbolParams| {
                        path_of(&p.text_document.uri)
                            .map(|path| lsp::DocumentSymbolResponse::Nested(server.symbols(&path)))
                    })
                }
                "textDocument/formatting" => {
                    match params::<lsp::DocumentFormattingParams>(request.params) {
                        Ok(p) => {
                            let edits = path_of(&p.text_document.uri)
                                .map_or(vec![], |path| self.format(&path));
                            Response::new_ok(request.id, edits)
                        }
                        Err(e) => Response::new_err(request.id, ErrorCode::InvalidParams as i32, e),
                    }
                }
                method => Response::new_err(
                    request.id,
                    ErrorCode::MethodNotFound as i32,
                    format!("unknown method {method}"),
                ),
            }
        };
        self.send(response.into())
    }

    // A document opened or changed (`Some` text), or closed: its scope, the one it had, and those
    // that read it (v0.15: a contract alone that imports it), to analyse again.
    fn changed(&mut self, path: PathBuf, text: Option<String>) {
        self.touched.insert(path.clone());
        let before = self.scopes.remove(&path);
        let readers = self.read.iter().filter(|(_, read)| read.contains(&path));
        self.dirty.extend(readers.map(|(scope, _)| scope.clone()));
        match text {
            Some(text) => {
                let scope = self.scope(&path, &text);
                self.open.insert(path.clone(), text);
                self.scopes.insert(path, scope.clone());
                self.dirty.insert(scope);
            }
            None => {
                self.open.remove(&path);
            }
        }
        if let Some(scope) = before {
            self.dirty.insert(scope);
        }
    }

    // Files changed on disk (v0.15). An open document is read from the editor: its file changes
    // nothing. A manifest places the open documents again; a file created or deleted may be one
    // that an import, a manifest or a dependency names: every scope is analysed again; a file
    // changed, the scopes that read it.
    fn disk(&mut self, changes: &[lsp::FileEvent]) {
        let changes: Vec<(PathBuf, lsp::FileChangeType)> = changes
            .iter()
            .filter_map(|c| Some((path_of(&c.uri)?, c.typ)))
            .filter(|(path, _)| !self.open.contains_key(path))
            .collect();
        if changes.iter().any(|(path, _)| path.ends_with("lucid.json")) {
            for (path, text) in &self.open {
                let scope = self.scope(path, text);
                if self.scopes.get(path) != Some(&scope) {
                    self.dirty
                        .extend(self.scopes.insert(path.clone(), scope.clone()));
                    self.dirty.insert(scope);
                }
            }
        }
        for (scope, read) in &self.read {
            if changes
                .iter()
                .any(|(path, typ)| *typ != lsp::FileChangeType::CHANGED || read.contains(path))
            {
                self.dirty.insert(scope.clone());
            }
        }
    }

    // The scope of a document: the project of the nearest manifest, from its folder up to the
    // folder of the workspace that holds it, when the manifest lists it or when it is a module;
    // a module alone; or the file alone.
    fn scope(&self, path: &Path, text: &str) -> Scope {
        let module = match Parser::parse_all(text) {
            Ok(m) => m.library,
            Err(_) => !text
                .lines()
                .any(|line| line.trim_start().starts_with("contract ")),
        };
        let root = self
            .roots
            .iter()
            .filter(|r| path.starts_with(r))
            .max_by_key(|r| r.components().count());
        let mut folder = path.parent();
        while let Some(dir) = folder {
            let manifest = dir.join("lucid.json");
            if manifest.is_file() {
                if module || lists(&manifest, path) {
                    return Scope::Project(manifest);
                }
                break;
            }
            if root.is_some_and(|r| r == dir) {
                break;
            }
            folder = dir.parent();
        }
        if module {
            Scope::Module(path.to_owned())
        } else {
            Scope::File(path.to_owned())
        }
    }

    // The texts of the open documents, read in place of the disk.
    fn sources(&self) -> Sources {
        let mut sources = Sources::default();
        for (path, text) in &self.open {
            sources.open(path, text.clone());
        }
        sources
    }

    // After a batch of messages: each scope that changed analysed, its diagnostics published;
    // each scope saved validated by Clarinet when Lucid accepts it.
    fn flush(&mut self) -> Result<(), String> {
        // Whether an open document that did not change was analysed again: the types of its
        // inlay hints, and what its names are, may have changed.
        let touched = std::mem::take(&mut self.touched);
        let mut stale = false;
        for scope in std::mem::take(&mut self.dirty) {
            let still = self.scopes.values().any(|s| *s == scope);
            let saved = self.saved.remove(&scope);
            let gone = match &scope {
                Scope::Project(manifest) => !manifest.is_file(),
                _ => true,
            };
            if !still && gone {
                // A file alone that is closed, or a project whose manifest is gone: its
                // diagnostics go with it.
                let old = self.lucid.remove(&scope).unwrap_or_default();
                let clarinet = self.clarinet.remove(&scope).unwrap_or_default();
                self.pending.remove(&scope);
                self.indexes.retain(|_, (s, ..)| *s != scope);
                self.places.remove(&scope);
                self.read.remove(&scope);
                for file in old.keys().chain(clarinet.keys()) {
                    self.publish(file)?;
                }
                continue;
            }
            let sources = self.sources();
            let documents: Vec<PathBuf> = self
                .scopes
                .iter()
                .filter(|(_, s)| **s == scope)
                .map(|(path, _)| path.clone())
                .collect();
            stale |= documents.iter().any(|d| !touched.contains(d));
            let analysis = analyse(&scope, &sources, &documents);
            let accepted = analysis.accepted;
            // The index of a file that does not parse now stays, for the completion of a line
            // being typed.
            for (path, text, index) in analysis.indexes {
                self.indexes
                    .insert(path, (scope.clone(), text, Rc::new(index)));
            }
            self.places.insert(scope.clone(), analysis.places);
            self.read.insert(scope.clone(), analysis.read);
            let fresh = self.convert(&scope, analysis.found, &sources, &BTreeMap::new());
            let old = self.lucid.insert(scope.clone(), fresh).unwrap_or_default();
            let mut files: BTreeSet<PathBuf> = old.into_keys().collect();
            files.extend(self.lucid[&scope].keys().cloned());
            // Its open documents, those without a diagnostic included.
            files.extend(
                self.scopes
                    .iter()
                    .filter(|(_, s)| **s == scope)
                    .map(|(path, _)| path.clone()),
            );
            if saved {
                // The diagnostics of the previous save go; Clarinet runs on what Lucid accepts.
                if let Some(old) = self.clarinet.remove(&scope) {
                    files.extend(old.into_keys());
                }
                self.pending.remove(&scope);
                if let Some((contracts, deps, epoch)) = accepted {
                    self.generation += 1;
                    let copied = contracts
                        .iter()
                        .map(|c| Copied {
                            name: c.name.clone(),
                            path: c.path.clone(),
                            source: c.source.clone(),
                            built: c.built.clone(),
                        })
                        .collect();
                    let setup = match scope {
                        Scope::Project(_) => Stage::Project,
                        _ => Stage::Cli,
                    };
                    let job = Job {
                        scope: scope.clone(),
                        generation: self.generation,
                        setup,
                        epoch,
                        deps,
                        contracts: copied,
                    };
                    if let Some(jobs) = &self.jobs {
                        let _ = jobs.send(job);
                    }
                    self.pending
                        .insert(scope.clone(), (self.generation, contracts));
                }
            }
            for file in files {
                self.publish(&file)?;
            }
        }
        if stale && (self.refresh || self.refresh_tokens) {
            self.refreshes += 1;
            for (asked, what, method) in [
                (self.refresh, "inlay-hints", "workspace/inlayHint/refresh"),
                (
                    self.refresh_tokens,
                    "semantic-tokens",
                    "workspace/semanticTokens/refresh",
                ),
            ] {
                if asked {
                    let id = format!("lucid-{what}-{}", self.refreshes);
                    self.send(Request::new(id.into(), method.into(), ()).into())?;
                }
            }
        }
        Ok(())
    }

    // What Clarinet says of a save: its errors and its lints, kept until the next save.
    fn validated(&mut self, done: Done) -> Result<(), String> {
        let Some((generation, contracts)) = self.pending.get(&done.scope) else {
            return Ok(());
        };
        if *generation != done.generation {
            return Ok(());
        }
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        for c in contracts {
            texts.insert(key(&c.path), c.source.clone());
        }
        let found: Vec<Found> = match done.result {
            Err(errors) => errors,
            Ok(lints) => contracts
                .iter()
                .flat_map(|c| {
                    let lints = lints.get(&c.name).map_or(&[][..], Vec::as_slice);
                    lint::relay(&c.module, &c.built.program, &c.name, lints)
                        .into_iter()
                        .map(|d| crate::placed(&c.path, &c.module, &d))
                })
                .collect(),
        };
        self.pending.remove(&done.scope);
        let sources = self.sources();
        let converted = self.convert(&done.scope, found, &sources, &texts);
        // The files it speaks of, and the open documents of the scope, which it validated.
        let mut files: BTreeSet<PathBuf> = converted.keys().cloned().collect();
        files.extend(
            self.scopes
                .iter()
                .filter(|(_, s)| **s == done.scope)
                .map(|(path, _)| path.clone()),
        );
        self.clarinet.insert(done.scope, converted);
        for file in files {
            self.publish(&file)?;
        }
        Ok(())
    }

    // The diagnostics of a scope, by file, in the positions of LSP: UTF-16 code units on the text
    // that the stage read (`texts` first, then `sources`); one without a position at the start of
    // the anchor of the scope.
    fn convert(
        &self,
        scope: &Scope,
        found: Vec<Found>,
        sources: &Sources,
        texts: &BTreeMap<PathBuf, String>,
    ) -> BTreeMap<PathBuf, Vec<lsp::Diagnostic>> {
        let text_of = |path: &Path| -> String {
            texts
                .get(&key(path))
                .cloned()
                .unwrap_or_else(|| sources.read(path).unwrap_or_default())
        };
        let mut out: BTreeMap<PathBuf, Vec<lsp::Diagnostic>> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for d in found {
            let (file, range) = match &d.location {
                Some(l) => {
                    let text = text_of(&l.file);
                    let range = lsp::Range::new(
                        position(&text, l.start.offset),
                        position(&text, l.end.offset),
                    );
                    (key(&l.file), range)
                }
                None => (key(scope.anchor()), lsp::Range::default()),
            };
            if !seen.insert((file.clone(), d.message.clone(), range_key(&range))) {
                continue;
            }
            let (severity, code) = match d.severity {
                Severity::Error => (lsp::DiagnosticSeverity::ERROR, d.origin.name().to_owned()),
                Severity::Warning(name) => (lsp::DiagnosticSeverity::WARNING, name.to_owned()),
            };
            let unnecessary = code.starts_with("unused-");
            // A warning, with the section that describes it.
            let documented = matches!(d.severity, Severity::Warning(_))
                .then(|| warning_link(&code))
                .flatten()
                .map(|href| lsp::CodeDescription {
                    href: lsp::Uri::from_str(&href).expect("a link"),
                });
            let related: Vec<lsp::DiagnosticRelatedInformation> = d
                .related
                .iter()
                .filter_map(|(l, message)| {
                    let text = text_of(&l.file);
                    Some(lsp::DiagnosticRelatedInformation {
                        location: lsp::Location::new(
                            uri_of(&key(&l.file))?,
                            lsp::Range::new(
                                position(&text, l.start.offset),
                                position(&text, l.end.offset),
                            ),
                        ),
                        message: message.clone(),
                    })
                })
                .collect();
            out.entry(file).or_default().push(lsp::Diagnostic {
                range,
                severity: Some(severity),
                code: Some(lsp::NumberOrString::String(code)),
                code_description: documented,
                source: Some("lucidc".into()),
                message: d.message,
                related_information: (!related.is_empty()).then_some(related),
                tags: unnecessary.then(|| vec![lsp::DiagnosticTag::UNNECESSARY]),
                ..Default::default()
            });
        }
        out
    }

    // The diagnostics of a file: those of Lucid, and those of Clarinet whose range is still in its
    // text, of every scope.
    fn publish(&self, file: &Path) -> Result<(), String> {
        let Some(uri) = uri_of(file) else {
            return Ok(());
        };
        let text = self
            .open
            .get(file)
            .cloned()
            .or_else(|| std::fs::read_to_string(file).ok())
            .unwrap_or_default();
        let mut diagnostics: Vec<lsp::Diagnostic> = self
            .lucid
            .values()
            .filter_map(|by| by.get(file))
            .flatten()
            .cloned()
            .collect();
        diagnostics.extend(
            self.clarinet
                .values()
                .filter_map(|by| by.get(file))
                .flatten()
                .filter(|d| within(&text, &d.range))
                .cloned(),
        );
        let params = lsp::PublishDiagnosticsParams::new(uri, diagnostics, None);
        self.send(Message::Notification(Notification::new(
            "textDocument/publishDiagnostics".into(),
            params,
        )))
    }

    // The formatting of a document, in process: the whole text replaced, or nothing when it is
    // formatted already or does not parse.
    fn format(&self, path: &Path) -> Vec<lsp::TextEdit> {
        let Some(text) = self.open.get(path) else {
            return vec![];
        };
        match crate::fmt::format(text) {
            Ok(formatted) if formatted != *text => vec![lsp::TextEdit::new(
                lsp::Range::new(lsp::Position::new(0, 0), position(text, text.len())),
                formatted,
            )],
            _ => vec![],
        }
    }

    fn send(&self, message: Message) -> Result<(), String> {
        self.sender.send(message).map_err(|e| e.to_string())
    }

    // The answer to a request whose parameters read as `P`: its result, `null` when there is
    // none; an error when they do not read.
    fn answer<P, R>(&self, request: Request, f: impl FnOnce(&Self, P) -> Option<R>) -> Response
    where
        P: serde::de::DeserializeOwned,
        R: serde::Serialize,
    {
        match params::<P>(request.params) {
            Ok(p) => Response::new_ok(request.id, f(self, p)),
            Err(e) => Response::new_err(request.id, ErrorCode::InvalidParams as i32, e),
        }
    }

    // The name at a position of a document, and the index and the text it is read in.
    fn named(
        &self,
        at: &lsp::TextDocumentPositionParams,
    ) -> Option<(PathBuf, String, Rc<Index>, index::Use)> {
        let path = path_of(&at.text_document.uri)?;
        let (text, index) = ide::view(self, &path)?;
        let offset = offset(&text, at.position);
        let found = index.at(offset)?.clone();
        Some((path, text, index, found))
    }

    // The hover of a name (ide.rs), its range in the positions of the protocol.
    fn hover(&self, at: &lsp::TextDocumentPositionParams) -> Option<lsp::Hover> {
        let path = path_of(&at.text_document.uri)?;
        let text = self.text(&path)?;
        let found = ide::hover(self, &path, offset(&text, at.position))?;
        Some(lsp::Hover {
            contents: lsp::HoverContents::Markup(lsp::MarkupContent {
                kind: lsp::MarkupKind::Markdown,
                value: found.markdown,
            }),
            range: Some(lsp::Range::new(
                position(&text, found.at),
                position(&text, found.end),
            )),
        })
    }

    // The types shown inside a range of a document (v0.17, step 17c), from the index that the
    // hover reads: those of the last analysis of its text, none while it does not parse; the
    // kinds that the client did not turn off.
    fn inlay_hints(&self, p: &lsp::InlayHintParams) -> Option<Vec<lsp::InlayHint>> {
        let path = path_of(&p.text_document.uri)?;
        let (text, index) = ide::view(self, &path)?;
        let (from, to) = (offset(&text, p.range.start), offset(&text, p.range.end));
        let shown: Vec<&index::Hint> = index
            .hints
            .iter()
            .filter(|h| from <= h.at && h.at <= to)
            .filter(|h| match h.why {
                Some(_) => self.hints.published,
                None => self.hints.bindings,
            })
            .collect();
        let places = positions(&text, shown.iter().map(|h| h.at));
        let hints = shown
            .into_iter()
            .zip(places)
            .map(|(h, position)| lsp::InlayHint {
                position,
                label: lsp::InlayHintLabel::String(h.label.clone()),
                kind: Some(lsp::InlayHintKind::TYPE),
                text_edits: None,
                tooltip: h.why.clone().map(lsp::InlayHintTooltip::String),
                padding_left: h.why.as_ref().map(|_| true),
                padding_right: None,
                data: None,
            })
            .collect();
        Some(hints)
    }

    // Where a name is declared: in the file, in a file it imports, in a contract of the project
    // or in a Clarity dependency (the `define-…` of the name).
    fn definition(&self, at: &lsp::TextDocumentPositionParams) -> Option<lsp::Location> {
        let (path, text, index, found) = self.named(at)?;
        let target = match &found.target {
            Target::Declared(key) => {
                let d = index.declaration(*key)?;
                match &d.goes {
                    Some(goes) => goes.clone(),
                    None => return location(&path, &text, (d.at, d.end)),
                }
            }
            other => other.clone(),
        };
        self.reach(&path, &target, 0)
    }
    // Where `target`, named in the file `from`, is declared.
    fn reach(&self, from: &Path, target: &Target, depth: usize) -> Option<lsp::Location> {
        let folder = from.parent()?;
        match target {
            Target::File(path) => {
                let file = key(&folder.join(path));
                location(&file, "", (0, 0))
            }
            Target::Shared(path, name) => {
                let file = key(&folder.join(path));
                let text = self.text(&file)?;
                let (module, _) = Parser::parse_partial(&text);
                let module = module?;
                if let Some(span) = declared_in(&module, name) {
                    return location(&file, &text, span);
                }
                // A name that the file imports in turn.
                let (path, item) = module.imports.iter().find_map(|i| match &i.from {
                    crate::ast::Source::File(_, path) => i
                        .items
                        .iter()
                        .find(|item| item.local().text == *name)
                        .map(|item| (path.clone(), item.name.text.clone())),
                    _ => None,
                })?;
                (depth < 8).then_some(())?;
                self.reach(&file, &Target::Shared(path, item), depth + 1)
            }
            Target::Contract(contract) => {
                let file = self.place(from, contract)?;
                let text = self.text(&file)?;
                let span = match Parser::parse_partial(&text).0 {
                    Some(module) if !module.library => (module.name.at, module.name.end()),
                    _ => (0, 0),
                };
                location(&file, &text, span)
            }
            Target::Member(contract, name) => {
                let file = self.place(from, contract)?;
                let text = self.text(&file)?;
                let span = if file.extension().is_some_and(|e| e == "clar") {
                    ide::clarity_definition(&text, name)?
                } else {
                    declared_in(&Parser::parse_partial(&text).0?, name)?
                };
                location(&file, &text, span)
            }
            Target::Declared(_) | Target::Std(_) => None,
        }
    }
    // What may be written at a position (ide.rs), as items of the protocol.
    fn completion(&self, at: &lsp::TextDocumentPositionParams) -> Option<Vec<lsp::CompletionItem>> {
        let path = path_of(&at.text_document.uri)?;
        let text = self.text(&path)?;
        let (_, items) = ide::completion(self, &path, &text, offset(&text, at.position))?;
        Some(items.into_iter().map(item).collect())
    }

    // The signatures of the call that the cursor is in (v0.15): a function of the contract, of
    // another contract (its Lucid source, its interface or what the compiler knows), or of the
    // standard library (src/primitives.json); the argument being written is the active parameter.
    fn signature_help(&self, at: &lsp::TextDocumentPositionParams) -> Option<lsp::SignatureHelp> {
        let path = path_of(&at.text_document.uri)?;
        let text = self.text(&path)?;
        let library = !text
            .lines()
            .any(|line| line.trim_start().starts_with("contract "));
        let (paren, active) = complete::call(&text, offset(&text, at.position))?;
        let (start, context) = complete::context(&text, paren, library);
        let name = &text[start..paren];
        let (index, here) = ide::memory(self, &path, &text, start);
        let signatures = match context {
            Context::Member(Before::Contract(contract)) => {
                self.contract_signatures(&path, &contract, name)
            }
            Context::Member(Before::Root(root)) => stdlib_signatures(&format!("{root}.{name}")),
            Context::Member(Before::Chain(names)) => {
                let first = &names[0].0;
                let declared = index
                    .locals(here)
                    .find(|d| d.name == *first)
                    .or_else(|| index.definitions().find(|d| d.name == *first));
                match declared.and_then(|d| d.goes.as_ref()) {
                    Some(Target::Contract(contract)) if names.len() == 1 => {
                        self.contract_signatures(&path, contract, name)
                    }
                    _ => stdlib_signatures(&format!(".{name}")),
                }
            }
            Context::Name(_) => {
                let local = index
                    .definitions()
                    .find(|d| d.name == name && ide::function(d.kind));
                // A function imported from a module (v0.23): its signature as declared there.
                let declared = local.and_then(|d| match &d.goes {
                    Some(Target::Shared(file, shared)) => {
                        Some(ide::declared_in(self, &path, file, shared)?.1)
                    }
                    _ => None,
                });
                let local = declared.as_ref().or(local);
                match local.and_then(|d| lucid_signature(name, d.ty.as_deref()?)) {
                    Some(signature) => vec![signature],
                    None => stdlib_signatures(name),
                }
            }
            Context::Member(Before::Family(_)) | Context::Import(_) | Context::Nothing => vec![],
        };
        if signatures.is_empty() {
            return None;
        }
        Some(lsp::SignatureHelp {
            signatures,
            active_signature: Some(0),
            active_parameter: u32::try_from(active).ok(),
        })
    }
    // The signature of the function `name` (written in Lucid) of another contract.
    fn contract_signatures(
        &self,
        from: &Path,
        contract: &Deployed,
        name: &str,
    ) -> Vec<lsp::SignatureInformation> {
        if let Some((interface, _)) = ide::external(self, from, contract) {
            let found =
                interface.signatures.functions.iter().find(|(real, _)| {
                    *real == name || crate::names::designated_writing(real) == name
                });
            return found
                .map(|(real, s)| {
                    let params: Vec<String> =
                        s.params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
                    information(
                        &crate::names::designated_writing(real),
                        &params,
                        &format!(": {}", s.result),
                    )
                })
                .into_iter()
                .collect();
        }
        let Some(file) = self.place(from, contract) else {
            return vec![];
        };
        let index = match self.analysed(&file) {
            Some((_, index)) => index,
            None => match self.text(&file).and_then(|t| Parser::parse_partial(&t).0) {
                Some(module) => Rc::new(index::index(&module, None)),
                None => return vec![],
            },
        };
        let found = index
            .declared
            .values()
            .find(|d| d.name == name && matches!(d.kind, "public fn" | "readonly fn"));
        found
            .and_then(|d| lucid_signature(name, d.ty.as_deref()?))
            .into_iter()
            .collect()
    }

    // The outline of a document, from what of it parses.
    fn symbols(&self, path: &Path) -> Vec<lsp::DocumentSymbol> {
        let Some(text) = self.text(path) else {
            return vec![];
        };
        let Some(module) = Parser::parse_partial(&text).0 else {
            return vec![];
        };
        #[allow(deprecated)]
        fn convert(text: &str, s: index::Symbol) -> lsp::DocumentSymbol {
            let kind = match s.kind {
                "contract" => lsp::SymbolKind::CLASS,
                "const" => lsp::SymbolKind::CONSTANT,
                "state" => lsp::SymbolKind::VARIABLE,
                "map" | "token" => lsp::SymbolKind::OBJECT,
                "fn" => lsp::SymbolKind::FUNCTION,
                "method" => lsp::SymbolKind::METHOD,
                "trait" => lsp::SymbolKind::INTERFACE,
                "struct" => lsp::SymbolKind::STRUCT,
                "field" => lsp::SymbolKind::FIELD,
                "init" => lsp::SymbolKind::CONSTRUCTOR,
                "property" | "invariant" => lsp::SymbolKind::FUNCTION,
                "test" => lsp::SymbolKind::MODULE,
                _ => lsp::SymbolKind::TYPE_PARAMETER,
            };
            let range = |(at, end): (usize, usize)| {
                lsp::Range::new(position(text, at), position(text, end))
            };
            let children: Vec<lsp::DocumentSymbol> =
                s.children.into_iter().map(|c| convert(text, c)).collect();
            lsp::DocumentSymbol {
                name: s.name,
                detail: s.detail.or_else(|| Some(s.kind.to_owned())),
                kind,
                tags: None,
                deprecated: None,
                range: range(s.range),
                selection_range: range(s.selection),
                children: (!children.is_empty()).then_some(children),
            }
        }
        index::symbols(&module)
            .into_iter()
            .map(|s| convert(&text, s))
            .collect()
    }
}

// The workspace of the hover and the completion (ide.rs): the documents of the editor, or the
// files on disk; the indexes of the last analysis of each scope; its places.
impl ide::Workspace for Server {
    // The text of a file: the document open, or the file on disk.
    fn text(&self, path: &Path) -> Option<String> {
        self.open
            .get(path)
            .cloned()
            .or_else(|| std::fs::read_to_string(path).ok())
    }
    fn analysed(&self, path: &Path) -> Option<(String, Rc<Index>)> {
        let (_, text, index) = self.indexes.get(path)?;
        Some((text.clone(), index.clone()))
    }
    // The file of a contract that a source of the scope of `from` names: a contract of its
    // project, or one of its dependencies.
    fn place(&self, from: &Path, contract: &Deployed) -> Option<PathBuf> {
        let scope = self
            .scopes
            .get(from)
            .or_else(|| self.indexes.get(from).map(|(scope, ..)| scope))?;
        let places = self.places.get(scope)?;
        let id = match &contract.address {
            Some(address) => format!("{address}.{}", contract.name),
            None => contract.name.clone(),
        };
        places.get(&id).cloned()
    }
}

// A signature for the protocol: `name(p: T, …)` and what follows, each parameter by its range.
fn information(name: &str, params: &[String], tail: &str) -> lsp::SignatureInformation {
    let mut label = format!("{name}(");
    let mut parameters = vec![];
    for (i, p) in params.iter().enumerate() {
        if i > 0 {
            label.push_str(", ");
        }
        let at = label.encode_utf16().count() as u32;
        label.push_str(p);
        let end = label.encode_utf16().count() as u32;
        parameters.push(lsp::ParameterInformation {
            label: lsp::ParameterLabel::LabelOffsets([at, end]),
            documentation: None,
        });
    }
    label.push(')');
    label.push_str(tail);
    lsp::SignatureInformation {
        label,
        documentation: None,
        parameters: Some(parameters),
        active_parameter: None,
    }
}
// The items of a list between the first parenthesis of `text` and the one that closes it, cut at
// the commas of its depth, and what follows it.
fn listed(text: &str) -> Option<(Vec<String>, &str)> {
    let open = text.find('(')?;
    let (mut depth, mut items, mut item) = (0i32, vec![], String::new());
    for (i, c) in text[open..].char_indices() {
        match c {
            '(' | '<' | '{' | '[' => {
                depth += 1;
                if depth == 1 {
                    continue;
                }
            }
            ')' | '>' | '}' | ']' => {
                depth -= 1;
                if depth == 0 {
                    if !item.trim().is_empty() {
                        items.push(item.trim().to_owned());
                    }
                    return Some((items, &text[open + i + 1..]));
                }
            }
            ',' if depth == 1 => {
                items.push(std::mem::take(&mut item).trim().to_owned());
                continue;
            }
            _ => {}
        }
        item.push(c);
    }
    None
}
// The signature of a function of a Lucid contract, from its type as the index gives it:
// `(a: uint, b: Buff<4>): bool`.
fn lucid_signature(name: &str, ty: &str) -> Option<lsp::SignatureInformation> {
    let (params, tail) = listed(ty)?;
    Some(information(name, &params, tail))
}
// The signatures of an entry of the standard library: its Lucid form, with the types of the
// registry when it gives them (`stx.transfer(amount: uint, …): Result<bool, uint>`).
fn stdlib_signatures(key: &str) -> Vec<lsp::SignatureInformation> {
    index::stdlib(key)
        .into_iter()
        .filter_map(|e| {
            let form = e["lucid_name"].as_str()?.trim_end_matches(';');
            let (names, _) = listed(form)?;
            let callee = &form[..form.find('(')?];
            let typed = e["typing"]
                .as_str()
                .and_then(|typing| typing.split_once(" -> "))
                .and_then(|(args, result)| Some((listed(args)?.0, result)));
            Some(match typed {
                Some((types, result)) if types.len() == names.len() => {
                    let params: Vec<String> = names
                        .iter()
                        .zip(&types)
                        .map(|(n, t)| format!("{n}: {t}"))
                        .collect();
                    information(callee, &params, &format!(": {result}"))
                }
                _ => information(callee, &names, ""),
            })
        })
        .collect()
}
// An item of the completion, as the protocol gives it.
fn item(i: complete::Item) -> lsp::CompletionItem {
    use complete::Kind;
    let kind = match i.kind {
        Kind::Keyword => lsp::CompletionItemKind::KEYWORD,
        Kind::Module => lsp::CompletionItemKind::MODULE,
        Kind::Function => lsp::CompletionItemKind::FUNCTION,
        Kind::Method => lsp::CompletionItemKind::METHOD,
        Kind::Field => lsp::CompletionItemKind::FIELD,
        Kind::Property => lsp::CompletionItemKind::PROPERTY,
        Kind::Variable => lsp::CompletionItemKind::VARIABLE,
        Kind::Constant => lsp::CompletionItemKind::CONSTANT,
        Kind::Struct => lsp::CompletionItemKind::STRUCT,
    };
    lsp::CompletionItem {
        label: i.label,
        kind: Some(kind),
        detail: i.detail,
        ..Default::default()
    }
}
// The location of a range of a file.
fn location(file: &Path, text: &str, (at, end): (usize, usize)) -> Option<lsp::Location> {
    Some(lsp::Location::new(
        uri_of(file)?,
        lsp::Range::new(position(text, at), position(text, end)),
    ))
}
// The name of a declaration of a Lucid file that `name` designates, by its spelling or its
// Clarity name: a definition, a struct, a type alias, a trait.
fn declared_in(module: &crate::ast::Module, name: &str) -> Option<(usize, usize)> {
    use crate::ast::DeclKind::*;
    module.decls.iter().find_map(|d| match &d.kind {
        Const(n, ..)
        | State(n, ..)
        | Map(n, ..)
        | Ft(n, _)
        | Nft(n, _)
        | Fn(_, n, ..)
        | Trait(n, _)
        | Alias(n, _)
            if n.text == name || n.clarity() == name =>
        {
            Some((n.at, n.end()))
        }
        Struct(n, _) if n == name => {
            let from = (d.at + 1).min(module.source.len());
            let at = module.source[from..].find(name).map_or(d.at, |i| from + i);
            Some((at, at + name.len()))
        }
        _ => None,
    })
}

// Every stage of Lucid on a scope: its diagnostics, and when it has no error, the contracts that
// Clarinet validates, with its dependencies and its target. A file with a syntax error gives its
// syntax errors only, the other contracts of its project knowing it by its name; a module of a
// project open in the editor (`documents`) that no contract imports yet, its syntax errors.
type Accepted = (Vec<Contract>, Dependencies, String);
// The dependencies of a scope, and the height that published each one, when its manifest gives it.
type Dependencies = (Vec<(String, PathBuf)>, BTreeMap<String, u64>);
#[derive(Default)]
struct Analysis {
    found: Vec<Found>,
    accepted: Option<Accepted>,
    // The index of each contract analysed, and the text it read.
    indexes: Vec<(PathBuf, String, Index)>,
    // Where the contracts and the dependencies of the scope are, by their names.
    places: BTreeMap<String, PathBuf>,
    // The files it read or looked for (v0.15): a change of one on disk analyses it again.
    read: BTreeSet<PathBuf>,
}
fn analyse(scope: &Scope, sources: &Sources, documents: &[PathBuf]) -> Analysis {
    let analysis = analysed(scope, sources, documents);
    Analysis {
        read: sources.asked(),
        ..analysis
    }
}
fn analysed(scope: &Scope, sources: &Sources, documents: &[PathBuf]) -> Analysis {
    let mut modules = Modules::default();
    modules.sources = sources.clone();
    let mut found = vec![];
    let failed = |found: Vec<Found>| Analysis {
        found,
        ..Default::default()
    };
    // `manifest`: the setup of the manifest of a project, where its errors stand.
    let (parsed, unread, deps, version, epoch, manifest) = match scope {
        // A file without `contract` checked alone (v0.23, step 23i), as `lucidc check` checks
        // it: its index typed when it has functions.
        Scope::Module(path) => {
            found.extend(alone(&mut modules, path));
            return Analysis {
                found: crate::once(found),
                indexes: library_indexes(&modules),
                ..Default::default()
            };
        }
        Scope::File(path) => {
            let version = crate::clarity_version(crate::EPOCH).expect("the target");
            match Parsed::load(path.clone(), None, &mut modules, Stage::Cli) {
                Ok(p) => (
                    vec![p],
                    vec![],
                    vec![],
                    version,
                    crate::EPOCH.to_owned(),
                    None,
                ),
                Err(failure) => return failed(failure.0),
            }
        }
        Scope::Project(manifest) => {
            let text = match sources.read(manifest) {
                Ok(text) => text,
                Err(e) => {
                    let message = format!("{}: {e}", manifest.display());
                    return failed(vec![Found::error(Stage::Project, message)]);
                }
            };
            let setup = match project::setup(manifest, &text, None, false) {
                Ok(setup) => setup,
                Err(failure) => return failed(failure.0),
            };
            let mut parsed = vec![];
            let mut unread = vec![];
            for ((name, _), read) in setup
                .contracts
                .iter()
                .zip(project::read(&setup, &mut modules))
            {
                match read {
                    Ok(p) => parsed.push(p),
                    Err(failure) => {
                        found.extend(failure.0);
                        unread.push(name.clone());
                    }
                }
            }
            let read: BTreeSet<PathBuf> = modules
                .inputs()
                .map(|p| key(p))
                .chain(setup.contracts.iter().map(|(_, p)| key(p)))
                .chain(setup.tests.iter().flatten().map(|(p, _)| key(p)))
                .collect();
            // A module that no contract reads, checked alone (v0.23, step 23i).
            for document in documents.iter().filter(|d| !read.contains(*d)) {
                let text = sources.read(document).unwrap_or_default();
                match Parser::parse_all(&text) {
                    Err(errors) => found.extend(crate::syntax(document, &text, &errors).0),
                    Ok(module) if module.library => found.extend(alone(&mut modules, document)),
                    Ok(_) => {}
                }
            }
            (
                parsed,
                unread,
                setup.deps.clone(),
                setup.version,
                setup.epoch.clone(),
                Some(setup),
            )
        }
    };
    let mut places: BTreeMap<String, PathBuf> = deps
        .iter()
        .map(|(name, path)| (name.clone(), key(path)))
        .collect();
    places.extend(parsed.iter().map(|p| (p.name.clone(), key(&p.path))));
    let analysed = match analysis::analyse(
        parsed,
        &unread,
        &deps,
        version,
        manifest.as_ref(),
        &modules.sources,
    ) {
        Ok(analysed) => analysed,
        Err(failure) => {
            found.extend(failure.0);
            return Analysis {
                found,
                places,
                ..Default::default()
            };
        }
    };
    let indexes = (ide::indexes(&analysed).into_iter())
        .map(|(path, text, index)| (key(&path), text, index))
        .chain(library_indexes(&modules))
        .collect();
    for a in &analysed {
        found.extend(a.errors.iter().cloned());
        found.extend(
            a.warnings
                .iter()
                .map(|d| crate::placed(&a.path, &a.module, d)),
        );
    }
    found.extend(modules.warnings.iter().cloned());
    // A diagnostic of the copy of a function of a module that two contracts give alike, once.
    let found = crate::once(found);
    let accepted = unread
        .is_empty()
        .then(|| analysis::outcome(analysed, &[], usize::MAX).ok())
        .flatten()
        .map(|contracts| {
            let heights = manifest.map(|m| m.heights).unwrap_or_default();
            (contracts, (deps, heights), epoch)
        });
    Analysis {
        found,
        accepted,
        indexes,
        places,
        ..Default::default()
    }
}

// The diagnostics of a file without `contract` checked alone (v0.23, step 23i): its errors and
// those of the files it reads, or the warnings of its declarations and of its functions.
fn alone(modules: &mut Modules, path: &Path) -> Vec<Found> {
    let before = modules.warnings.len();
    match modules.library(path) {
        Err(failure) => failure.0,
        Ok(()) => {
            let checked = modules.libraries.last().filter(|a| a.path == path);
            let own = checked
                .into_iter()
                .flat_map(|a| (a.warnings.iter()).map(|d| crate::placed(&a.path, &a.module, d)));
            own.chain(modules.warnings[before..].iter().cloned())
                .collect()
        }
    }
}
// The index of each library with functions that the analysis checked alone.
fn library_indexes(modules: &Modules) -> Vec<(PathBuf, String, Index)> {
    (ide::libraries(&modules.libraries).into_iter())
        .map(|(path, text, index)| (key(&path), text, index))
        .collect()
}

// The thread that runs Clarinet, `tool`, one save after the other; of the saves of a scope that
// wait, the last one only; a save of the scope that Clarinet validates stops it (v0.15).
fn clarinet(tool: &Path, queue: Receiver<Job>, finished: Sender<Done>) {
    // The jobs not yet run, one by scope: the latest save of each.
    let waiting: RefCell<BTreeMap<Scope, Job>> = RefCell::default();
    let receive = |job: Job| {
        waiting.borrow_mut().insert(job.scope.clone(), job);
    };
    loop {
        if waiting.borrow().is_empty() {
            match queue.recv() {
                Ok(job) => receive(job),
                Err(_) => return,
            }
        }
        loop {
            match queue.try_recv() {
                Ok(job) => receive(job),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let Some((_, job)) = waiting.borrow_mut().pop_first() else {
            continue;
        };
        // A newer save of the same scope, queued while Clarinet runs, stops it (v0.15): its
        // result would be dropped, the newer one waits for it. The end of the server too.
        let newer = || loop {
            match queue.try_recv() {
                Ok(job) => receive(job),
                Err(TryRecvError::Empty) => break waiting.borrow().contains_key(&job.scope),
                Err(TryRecvError::Disconnected) => break true,
            }
        };
        let result = match tempfile::tempdir() {
            Err(e) => Err(vec![Found::error(Stage::Clarinet, e.to_string())]),
            Ok(work) => validate::validate(
                tool,
                &job.epoch,
                &job.contracts,
                &job.deps.0,
                &job.deps.1,
                work.path(),
                job.setup,
                Some(&newer),
            )
            .map(|(_, lints)| lints)
            .map_err(|failure| failure.0),
        };
        if waiting.borrow().contains_key(&job.scope) {
            continue;
        }
        let done = Done {
            scope: job.scope,
            generation: job.generation,
            result,
        };
        if finished.send(done).is_err() {
            return;
        }
    }
}

fn params<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

// The path of a `file:` URI, its escapes decoded.
fn path_of(uri: &lsp::Uri) -> Option<PathBuf> {
    let text = uri.as_str().strip_prefix("file://")?;
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if let Some(byte) = text
                .get(i + 1..i + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let path = PathBuf::from(String::from_utf8(out).ok()?);
    Some(key(&path))
}
// The `file:` URI of a path, the bytes outside the unreserved ones and `/` escaped.
fn uri_of(path: &Path) -> Option<lsp::Uri> {
    let mut text = String::from("file://");
    for byte in path.to_str()?.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            text.push(byte as char);
        } else {
            text.push_str(&format!("%{byte:02X}"));
        }
    }
    lsp::Uri::from_str(&text).ok()
}
// A path as the server knows it, as the stages know it (analysis.rs).
fn key(path: &Path) -> PathBuf {
    analysis::key(path)
}
// Whether `manifest` lists `path` among its contracts.
fn lists(manifest: &Path, path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(manifest) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    let root = manifest.parent().unwrap_or(Path::new(""));
    // Its sources, and their test files (v0.20).
    let tests = |c: &serde_json::Value| -> Vec<String> {
        let listed = c["tests"].as_array().into_iter().flatten();
        listed
            .filter_map(|t| t.as_str().map(str::to_owned))
            .collect()
    };
    value["contracts"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| {
            c["source"]
                .as_str()
                .map(str::to_owned)
                .into_iter()
                .chain(tests(c))
        })
        .any(|source| key(&root.join(source)) == path)
}

// The position of LSP of the byte `offset` of `text`: its line from 0, and its column in UTF-16
// code units from 0.
fn position(text: &str, offset: usize) -> lsp::Position {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &text[..offset];
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    lsp::Position::new(
        before.matches('\n').count() as u32,
        before[start..].encode_utf16().count() as u32,
    )
}
// The positions of LSP of offsets of `text` in their order, read in one pass (v0.17, step 17c):
// the inlay hints of a whole file.
fn positions(text: &str, offsets: impl Iterator<Item = usize>) -> Vec<lsp::Position> {
    let (mut line, mut line_start, mut scanned) = (0, 0, 0);
    offsets
        .map(|at| {
            let at = at.clamp(scanned, text.len());
            for (i, c) in text[scanned..at].char_indices() {
                if c == '\n' {
                    line += 1;
                    line_start = scanned + i + 1;
                }
            }
            scanned = at;
            let column = text[line_start..at].encode_utf16().count();
            lsp::Position::new(line, column as u32)
        })
        .collect()
}
// The byte of `text` at a position of LSP, inside the text: the end of its line for a column
// beyond it, the end of the text for a line beyond it.
fn offset(text: &str, at: lsp::Position) -> usize {
    let mut start = 0;
    for _ in 0..at.line {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    let line = text[start..].split('\n').next().unwrap_or("");
    let mut units = 0;
    for (i, c) in line.char_indices() {
        if units >= at.character as usize {
            return start + i;
        }
        units += c.len_utf16();
    }
    start + line.len()
}
// Whether a range is still in a text: its end on a line of it, at most at the end of that line.
fn within(text: &str, range: &lsp::Range) -> bool {
    let end = range.end;
    text.split('\n').nth(end.line as usize).is_some_and(|line| {
        line.trim_end_matches('\r').encode_utf16().count() >= end.character as usize
    })
}
fn range_key(range: &lsp::Range) -> (u32, u32, u32, u32) {
    (
        range.start.line,
        range.start.character,
        range.end.line,
        range.end.character,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Position;
    use serde_json::{json, Value};
    use std::fs;
    use std::time::Duration;

    // What a stand-in for Clarinet answers to `deployments generate --simnet` (v0.18): the plan of
    // a chain with the deployer alone and nothing published, which the build edits as Clarinet's.
    const GENERATE: &str =
        "deployments) mkdir -p deployments && printf 'genesis:\\n  wallets:\\n  \
         - name: deployer\\n    address: ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM\\n    \
         balance: \"100000000000000\"\\n  contracts:\\nplan:\\n  batches:\\n' > \
         deployments/default.simnet-plan.yaml ;;\n";

    // A client of a server that runs in a thread, over a connection in memory. The messages
    // given are queued before the server starts, so that it reads them in one batch. The server
    // is stopped when the client goes, a failed test included.
    struct Client {
        connection: Connection,
        server: Option<std::thread::JoinHandle<Result<(), String>>>,
        id: i32,
        // Notifications received while waiting for something else.
        seen: Vec<Notification>,
        // The requests of the server.
        requests: Vec<Request>,
    }
    impl Client {
        fn start(root: &Path, tool: &Path, queued: &[Message]) -> Client {
            Client::with(root, tool, queued, json!(null))
        }
        // With the initialization options `options`.
        fn with(root: &Path, tool: &Path, queued: &[Message], options: Value) -> Client {
            let init = json!({"processId": null, "rootUri": uri_of(root).unwrap(), "capabilities": {}, "initializationOptions": options});
            Client::initialized(tool, queued, init)
        }
        // A client that watches the files that the server asks it to (v0.15).
        fn watching(root: &Path, tool: &Path) -> Client {
            let capabilities =
                json!({"workspace": {"didChangeWatchedFiles": {"dynamicRegistration": true}}});
            let init = json!({"processId": null, "rootUri": uri_of(root).unwrap(), "capabilities": capabilities});
            Client::initialized(tool, &[], init)
        }
        fn initialized(tool: &Path, queued: &[Message], init: Value) -> Client {
            let (server, connection) = Connection::memory();
            connection
                .sender
                .send(Request::new(0.into(), "initialize".into(), init).into())
                .unwrap();
            connection
                .sender
                .send(Notification::new("initialized".into(), json!({})).into())
                .unwrap();
            for message in queued {
                connection.sender.send(message.clone()).unwrap();
            }
            let tool = tool.to_owned();
            let handle = std::thread::spawn(move || run(&server, tool));
            let mut client = Client {
                connection,
                server: Some(handle),
                id: 0,
                seen: vec![],
                requests: vec![],
            };
            let response = client.response(0);
            assert!(response.get("capabilities").is_some(), "{response}");
            client
        }
        fn notify(&self, method: &str, params: Value) {
            self.connection
                .sender
                .send(Notification::new(method.into(), params).into())
                .unwrap();
        }
        fn request(&mut self, method: &str, params: Value) -> Value {
            self.id += 1;
            let id = self.id;
            self.connection
                .sender
                .send(Request::new(id.into(), method.into(), params).into())
                .unwrap();
            self.response(id)
        }
        fn next(&self) -> Message {
            self.connection
                .receiver
                .recv_timeout(Duration::from_secs(20))
                .expect("a message of the server")
        }
        fn response(&mut self, id: i32) -> Value {
            loop {
                match self.next() {
                    Message::Response(r) if r.id == id.into() => {
                        return r.response_result.expect("a result");
                    }
                    Message::Notification(n) => self.seen.push(n),
                    Message::Request(r) => self.requests.push(r),
                    other => panic!("unexpected {other:?}"),
                }
            }
        }
        // The next diagnostics published for `file` that `wanted` accepts.
        fn diagnostics(
            &mut self,
            file: &Path,
            wanted: impl Fn(&[lsp::Diagnostic]) -> bool,
        ) -> Vec<lsp::Diagnostic> {
            let uri = uri_of(&key(file)).unwrap();
            loop {
                // The publications of the file in their order; those of the other files wait.
                while let Some(i) = self.seen.iter().position(|n| {
                    n.method == "textDocument/publishDiagnostics"
                        && n.params["uri"].as_str() == Some(uri.as_str())
                }) {
                    let n = self.seen.remove(i);
                    let p: lsp::PublishDiagnosticsParams =
                        serde_json::from_value(n.params).unwrap();
                    if wanted(&p.diagnostics) {
                        return p.diagnostics;
                    }
                }
                match self.next() {
                    Message::Notification(n) => self.seen.push(n),
                    Message::Request(r) => self.requests.push(r),
                    other => panic!("unexpected {other:?}"),
                }
            }
        }
        fn stop(mut self) {
            assert_eq!(self.request("shutdown", Value::Null), Value::Null);
            self.notify("exit", Value::Null);
            let served = self
                .server
                .take()
                .unwrap()
                .join()
                .expect("the server thread");
            assert_eq!(served, Ok(()));
        }
    }
    impl Drop for Client {
        fn drop(&mut self) {
            if let Some(server) = self.server.take() {
                let _ = self
                    .connection
                    .sender
                    .send(Notification::new("exit".into(), Value::Null).into());
                let _ = server.join();
            }
        }
    }
    fn opened(path: &Path, text: &str) -> Value {
        json!({"textDocument": {"uri": uri_of(&key(path)).unwrap(), "languageId": "lucid", "version": 1, "text": text}})
    }
    fn changed(path: &Path, version: i32, text: &str) -> Value {
        json!({"textDocument": {"uri": uri_of(&key(path)).unwrap(), "version": version}, "contentChanges": [{"text": text}]})
    }
    fn document(path: &Path) -> Value {
        json!({"textDocument": {"uri": uri_of(&key(path)).unwrap()}})
    }
    fn formatting(path: &Path) -> Value {
        json!({"textDocument": {"uri": uri_of(&key(path)).unwrap()}, "options": {"tabSize": 4, "insertSpaces": true}})
    }
    // Files changed on disk, as a client that watches them says it.
    fn on_disk(changes: &[(&Path, u8)]) -> Value {
        let changes: Vec<Value> = changes
            .iter()
            .map(|(path, typ)| json!({"uri": uri_of(&key(path)).unwrap(), "type": typ}))
            .collect();
        json!({ "changes": changes })
    }
    fn code(d: &lsp::Diagnostic) -> String {
        match &d.code {
            Some(lsp::NumberOrString::String(code)) => code.clone(),
            _ => String::new(),
        }
    }
    const NO_CLARINET: &str = "/nonexistent/clarinet";

    #[test]
    fn the_server_starts_says_what_it_does_and_stops() {
        let dir = tempfile::tempdir().unwrap();
        let (server, connection) = Connection::memory();
        connection
            .sender
            .send(
                Request::new(
                    1.into(),
                    "initialize".into(),
                    json!({"processId": null, "rootUri": null, "capabilities": {}}),
                )
                .into(),
            )
            .unwrap();
        connection
            .sender
            .send(Notification::new("initialized".into(), json!({})).into())
            .unwrap();
        let handle = std::thread::spawn(move || run(&server, PathBuf::from(NO_CLARINET)));
        let Ok(Message::Response(response)) =
            connection.receiver.recv_timeout(Duration::from_secs(20))
        else {
            panic!("the answer to initialize");
        };
        let result = response.response_result.unwrap();
        assert_eq!(
            result["capabilities"],
            json!({
                "positionEncoding": "utf-16",
                "textDocumentSync": {"openClose": true, "change": 1, "save": true},
                "documentFormattingProvider": true,
                "hoverProvider": true,
                "definitionProvider": true,
                "documentSymbolProvider": true,
                "inlayHintProvider": true,
                "completionProvider": {"triggerCharacters": ["."]},
                "signatureHelpProvider": {"triggerCharacters": ["(", ","]},
                "semanticTokensProvider": {
                    "legend": {
                        "tokenTypes": semantic::TYPES,
                        "tokenModifiers": semantic::MODIFIERS,
                    },
                    "full": true,
                },
            })
        );
        assert_eq!(result["serverInfo"]["name"], "lucidc");
        let mut client = Client {
            connection,
            server: Some(handle),
            id: 1,
            seen: vec![],
            requests: vec![],
        };
        // An unknown request is refused; the server goes on.
        client.id += 1;
        let id = client.id;
        client
            .connection
            .sender
            .send(Request::new(id.into(), "textDocument/rename".into(), json!({})).into())
            .unwrap();
        let Message::Response(refused) = client.next() else {
            panic!("an answer")
        };
        assert_eq!(
            refused.response_result.err().map(|e| e.code),
            Some(ErrorCode::MethodNotFound as i32)
        );
        drop(dir);
        client.stop();
    }

    // The errors of the text of the editor, while it is typed, in UTF-16: a character outside
    // the BMP before the error counts two units. A file with a syntax error gives its syntax
    // errors only; fixed, nothing.
    #[test]
    fn diagnostics_follow_the_text_of_the_editor() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Typed.luc");
        // On disk, a text that compiles: the editor's is read.
        fs::write(&file, "contract Typed {\n}\n").unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        let line = "    readonly fn f(): uint { /* é😀 */ return nope; }";
        let text = format!("contract Typed {{\n{line}\n}}\n");
        client.notify("textDocument/didOpen", opened(&file, &text));
        let found = client.diagnostics(&file, |d| !d.is_empty());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(code(&found[0]), "names");
        let start = line.find("nope").unwrap();
        let units = line[..start].encode_utf16().count() as u32;
        assert_eq!(
            units,
            start as u32 - 3,
            "é is one unit in two bytes, 😀 two in four"
        );
        assert_eq!(
            found[0].range,
            lsp::Range::new(
                lsp::Position::new(1, units),
                lsp::Position::new(1, units + 4)
            )
        );
        // A warning and a syntax error: the syntax error only.
        let broken =
            "contract Typed {\n    readonly fn f(): uint { let unused = 1; return 1 }\n}\n";
        client.notify("textDocument/didChange", changed(&file, 2, broken));
        let found = client.diagnostics(&file, |_| true);
        assert_eq!(found.iter().map(code).collect::<Vec<_>>(), ["syntax"]);
        let warned =
            "contract Typed {\n    readonly fn f(): uint { let unused = 1; return 1; }\n}\n";
        client.notify("textDocument/didChange", changed(&file, 3, warned));
        let found = client.diagnostics(&file, |_| true);
        assert_eq!(
            found.iter().map(code).collect::<Vec<_>>(),
            ["unused-binding"]
        );
        assert_eq!(found[0].tags, Some(vec![lsp::DiagnosticTag::UNNECESSARY]));
        let link = found[0].code_description.as_ref().map(|d| d.href.as_str());
        assert_eq!(link, Some(&*format!("{DOCS}/warnings.md#unused-binding")));
        let fixed = "contract Typed {\n    readonly fn f(): uint { return 1; }\n}\n";
        client.notify("textDocument/didChange", changed(&file, 4, fixed));
        assert!(client.diagnostics(&file, |_| true).is_empty());
        client.stop();
    }

    // A burst of changes that arrives at once is analysed once, on its last text.
    #[test]
    fn a_burst_of_changes_is_analysed_once() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Burst.luc");
        let text = |n: usize| {
            format!("contract Burst {{\n    readonly fn f(): uint {{ return v{n}; }}\n}}\n")
        };
        let mut queued = vec![Message::Notification(Notification::new(
            "textDocument/didOpen".into(),
            opened(&file, &text(0)),
        ))];
        for n in 1..=5 {
            queued.push(Message::Notification(Notification::new(
                "textDocument/didChange".into(),
                changed(&file, n as i32 + 1, &text(n)),
            )));
        }
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &queued);
        // A request after the burst: what the server published before answering it.
        client.request("textDocument/formatting", formatting(&file));
        let published: Vec<lsp::PublishDiagnosticsParams> = client
            .seen
            .drain(..)
            .filter(|n| n.method == "textDocument/publishDiagnostics")
            .map(|n| serde_json::from_value(n.params).unwrap())
            .collect();
        assert_eq!(published.len(), 1, "one analysis for six messages");
        assert_eq!(published[0].diagnostics.len(), 1);
        assert_eq!(published[0].diagnostics[0].message, "unknown value `v5`");
        client.stop();
    }

    // On save, Clarinet runs in its thread; its diagnostics stay while the text changes, until
    // the next save, and none comes when Lucid refuses the contract. Clarinet is missing here:
    // its error, without a position, stands at the start of the file.
    #[test]
    fn a_save_runs_clarinet_and_keeps_its_diagnostics_until_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Saved.luc");
        let good = "contract Saved {\n    readonly fn f(): uint { return 1; }\n}\n";
        fs::write(&file, good).unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&file, good));
        assert!(client.diagnostics(&file, |_| true).is_empty());
        client.notify("textDocument/didSave", document(&file));
        let missing = |d: &[lsp::Diagnostic]| d.iter().any(|d| code(d) == "clarinet");
        let found = client.diagnostics(&file, missing);
        assert!(found[0].message.contains(NO_CLARINET), "{found:?}");
        assert_eq!(found[0].range, lsp::Range::default());
        // Typed, not saved: kept.
        let edited = "contract Saved {\n    readonly fn f(): uint { return 2; }\n}\n";
        client.notify("textDocument/didChange", changed(&file, 2, edited));
        assert!(missing(&client.diagnostics(&file, |_| true)));
        // Saved with an error: Lucid's error only.
        let wrong = "contract Saved {\n    readonly fn f(): uint { return nope; }\n}\n";
        client.notify("textDocument/didChange", changed(&file, 3, wrong));
        client.diagnostics(&file, |_| true);
        client.notify("textDocument/didSave", document(&file));
        let found = client.diagnostics(&file, |d| !missing(d));
        assert_eq!(found.iter().map(code).collect::<Vec<_>>(), ["names"]);
        client.stop();
        // `clarinetOnSave: false`: a save runs nothing.
        let mut client = Client::with(
            dir.path(),
            Path::new(NO_CLARINET),
            &[],
            json!({"clarinetOnSave": false}),
        );
        client.notify("textDocument/didOpen", opened(&file, good));
        assert!(client.diagnostics(&file, |_| true).is_empty());
        client.notify("textDocument/didSave", document(&file));
        client.request("textDocument/formatting", formatting(&file));
        std::thread::sleep(Duration::from_millis(200));
        client.request("textDocument/formatting", formatting(&file));
        assert!(client
            .seen
            .iter()
            .all(|n| !n.params.to_string().contains("clarinet")));
        client.stop();
    }

    // A save while Clarinet validates the previous one of the same scope (v0.15): that run is
    // stopped, its process gone, and the newer save validated. The fake Clarinet answers its
    // version, scaffolds, then sleeps a minute on its first check, and answers the next.
    #[test]
    #[cfg(unix)]
    fn a_newer_save_stops_the_clarinet_of_the_previous() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("checks");
        let tool = dir.path().join("clarinet");
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) echo 'clarinet 4.3.0' ;;\nnew) mkdir -p \"$2/contracts\" ;;\n\
             {GENERATE}check)\n    echo $$ >> '{log}'\n    if [ \"$(wc -l < '{log}')\" -eq 1 ]; then exec sleep 60; fi\n    \
             echo 'the second check' ;;\nesac\n",
            log = log.display()
        );
        fs::write(&tool, script).unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        let file = dir.path().join("Saved.luc");
        let first = "contract Saved {\n    readonly fn f(): uint { return 1; }\n}\n";
        fs::write(&file, first).unwrap();
        let mut client = Client::start(dir.path(), &tool, &[]);
        client.notify("textDocument/didOpen", opened(&file, first));
        assert!(client.diagnostics(&file, |_| true).is_empty());
        client.notify("textDocument/didSave", document(&file));
        let started = std::time::Instant::now();
        let checks = || fs::read_to_string(&log).unwrap_or_default();
        while checks().lines().count() < 1 {
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "the first check"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let pid = checks().lines().next().unwrap().to_owned();
        let second = "contract Saved {\n    readonly fn f(): uint { return 2; }\n}\n";
        client.notify("textDocument/didChange", changed(&file, 2, second));
        client.notify("textDocument/didSave", document(&file));
        let found = client.diagnostics(&file, |d| d.iter().any(|d| code(d) == "clarinet"));
        assert!(found[0].message.contains("the second check"), "{found:?}");
        assert!(started.elapsed() < Duration::from_secs(30));
        // Killed and waited for: no process, not even a zombie, answers to its number.
        let alive = std::process::Command::new("kill")
            .args(["-0", &pid])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!alive.success(), "the first check, {pid}, still runs");
        assert_eq!(checks().lines().count(), 2);
        client.stop();
    }

    // A manifest edited on disk (v0.15): the server registers the watch of the files, reads the
    // manifest again and places the open documents again; deleted, its project goes.
    #[test]
    fn a_manifest_edited_on_disk_is_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("lucid.json");
        let listed = |names: &[&str]| {
            let contracts: Vec<String> = names
                .iter()
                .map(|n| format!(r#"{{"name": "{}", "source": "{n}.luc"}}"#, n.to_lowercase()))
                .collect();
            format!(r#"{{"contracts": [{}]}}"#, contracts.join(", "))
        };
        fs::write(&manifest, listed(&["Good"])).unwrap();
        let good = dir.path().join("Good.luc");
        let calls =
            "contract Good {\n    readonly fn f(): uint {\n        return .other.g();\n    }\n}\n";
        fs::write(&good, calls).unwrap();
        let other = dir.path().join("Other.luc");
        let called = "contract Other {\n    readonly fn g(): uint { return 1; }\n}\n";
        fs::write(&other, called).unwrap();
        let mut client = Client::watching(dir.path(), Path::new(NO_CLARINET));
        client.notify("textDocument/didOpen", opened(&good, calls));
        let found = client.diagnostics(&good, |_| true);
        assert!(
            found.iter().any(|d| d.message.contains("other")),
            "{found:?}"
        );
        let registered = &client.requests[0];
        assert_eq!(registered.method, "client/registerCapability");
        let options = &registered.params["registrations"][0];
        assert_eq!(options["method"], "workspace/didChangeWatchedFiles");
        let globs: Vec<&str> = options["registerOptions"]["watchers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["globPattern"].as_str().unwrap())
            .collect();
        assert_eq!(globs, ["**/*.luc", "**/*.clar", "**/*.json"]);
        // Listed: `.other` is a contract of the project.
        fs::write(&manifest, listed(&["Good", "Other"])).unwrap();
        client.notify(
            "workspace/didChangeWatchedFiles",
            on_disk(&[(&manifest, 2)]),
        );
        assert!(client.diagnostics(&good, |_| true).is_empty());
        // Deleted: the contract is alone again, and the project goes.
        fs::remove_file(&manifest).unwrap();
        client.notify(
            "workspace/didChangeWatchedFiles",
            on_disk(&[(&manifest, 3)]),
        );
        let found = client.diagnostics(&good, |d| !d.is_empty());
        assert!(
            found.iter().any(|d| d.message.contains("other")),
            "{found:?}"
        );
        client.stop();
    }

    // A module edited on disk while the contract that imports it is open (v0.15): the contract
    // analysed again. Open, the module is read from the editor, whatever the disk holds.
    #[test]
    fn a_module_edited_on_disk_is_read_again_for_its_importer() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("Shared.luc");
        let defined = "const LIMIT = 10u;\n";
        let renamed = "const CEILING = 10u;\n";
        fs::write(&shared, defined).unwrap();
        let main = dir.path().join("Main.luc");
        let text = "import { LIMIT } from \"./Shared.luc\";\n\ncontract Main {\n    readonly fn f(): uint { return LIMIT; }\n}\n";
        fs::write(&main, text).unwrap();
        let mut client = Client::watching(dir.path(), Path::new(NO_CLARINET));
        client.notify("textDocument/didOpen", opened(&main, text));
        assert!(client.diagnostics(&main, |_| true).is_empty());
        fs::write(&shared, renamed).unwrap();
        client.notify("workspace/didChangeWatchedFiles", on_disk(&[(&shared, 2)]));
        let found = client.diagnostics(&main, |d| !d.is_empty());
        assert!(found[0].message.contains("LIMIT"), "{found:?}");
        // Open in the editor with its constant: the editor's text, then the disk's again once
        // closed.
        client.notify("textDocument/didOpen", opened(&shared, defined));
        assert!(client.diagnostics(&main, |_| true).is_empty());
        client.notify("workspace/didChangeWatchedFiles", on_disk(&[(&shared, 2)]));
        // Answered once the change is handled: it published nothing.
        client.request("textDocument/formatting", formatting(&main));
        let uri = uri_of(&key(&main)).unwrap();
        assert!(!client
            .seen
            .iter()
            .any(|n| n.params["uri"].as_str() == Some(uri.as_str())));
        client.notify("textDocument/didClose", document(&shared));
        let found = client.diagnostics(&main, |_| true);
        assert!(found[0].message.contains("LIMIT"), "{found:?}");
        client.stop();
    }

    // The section of docs/warnings.md that each warning links to, its anchor computed as GitHub
    // computes it: the text of the heading, code spans unwrapped, in lower case, without the
    // punctuation but `-` and `_`, each space a `-`.
    #[test]
    fn the_warnings_link_to_their_section() {
        assert_eq!(
            warning_link("unused-binding").as_deref(),
            Some("https://github.com/bertho-zero/lucid/blob/main/docs/warnings.md#unused-binding")
        );
        assert_eq!(
            warning_link("clarinet:unused_const").as_deref(),
            Some(
                "https://github.com/bertho-zero/lucid/blob/main/docs/warnings.md#lints-of-clarinet"
            )
        );
    }

    #[test]
    fn formatting_runs_in_process() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Loose.luc");
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        let loose = "contract Loose{const X=1;}\n";
        client.notify("textDocument/didOpen", opened(&file, loose));
        let edits: Vec<lsp::TextEdit> =
            serde_json::from_value(client.request("textDocument/formatting", formatting(&file)))
                .unwrap();
        assert_eq!(
            edits,
            [lsp::TextEdit::new(
                lsp::Range::new(lsp::Position::new(0, 0), lsp::Position::new(1, 0)),
                "contract Loose {\n    const X = 1;\n}\n".into()
            )]
        );
        for text in [
            "contract Loose {\n    const X = 1;\n}\n",
            "contract Loose{const X=;}\n",
        ] {
            client.notify("textDocument/didChange", changed(&file, 2, text));
            let edits = client.request("textDocument/formatting", formatting(&file));
            assert_eq!(edits, json!([]), "{text}");
        }
        client.stop();
    }

    // A project: the contract opened and the others of its manifest, analysed together; one with
    // a syntax error gives its syntax error only, and the others know it by its name. A pin of
    // another compiler refuses the project, on its manifest, at the pin (v0.16); a name given
    // twice, at the second. A module open in the editor that no contract imports yet gives its
    // syntax errors.
    #[test]
    fn a_project_is_analysed_whole_and_pinned() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("lucid.json");
        let contracts =
            r#"[{"name": "good", "source": "Good.luc"}, {"name": "bad", "source": "Bad.luc"}]"#;
        fs::write(&manifest, format!(r#"{{"contracts": {contracts}}}"#)).unwrap();
        let good = dir.path().join("Good.luc");
        let bad = dir.path().join("Bad.luc");
        let calls = "contract Good {\n    public fn f(): Result<uint, uint> {\n        return .bad.g();\n    }\n    readonly fn h(): uint { let unused = 1; return 1; }\n}\n";
        fs::write(&good, calls).unwrap();
        fs::write(
            &bad,
            "contract Bad {\n    readonly fn g(): uint { return 1 }\n}\n",
        )
        .unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&good, calls));
        let found = client.diagnostics(&good, |_| true);
        assert_eq!(
            found.iter().map(code).collect::<Vec<_>>(),
            ["unused-binding"]
        );
        let found = client.diagnostics(&bad, |_| true);
        assert_eq!(found.iter().map(code).collect::<Vec<_>>(), ["syntax"]);
        // A module of the project that no contract imports yet: its syntax.
        let draft = dir.path().join("Draft.luc");
        client.notify("textDocument/didOpen", opened(&draft, "const LIMIT = ;\n"));
        let found = client.diagnostics(&draft, |_| true);
        assert_eq!(found.iter().map(code).collect::<Vec<_>>(), ["syntax"]);
        fs::write(
            &manifest,
            format!(r#"{{"lucidc": "0.0.1", "contracts": {contracts}}}"#),
        )
        .unwrap();
        client.notify("textDocument/didChange", changed(&good, 2, calls));
        let found = client.diagnostics(&manifest, |d| !d.is_empty());
        assert_eq!(code(&found[0]), "project");
        assert!(
            found[0]
                .message
                .starts_with("this project pins lucidc 0.0.1"),
            "{}",
            found[0].message
        );
        let range = |start: u32, length: u32| {
            lsp::Range::new(
                lsp::Position::new(0, start),
                lsp::Position::new(0, start + length),
            )
        };
        assert_eq!(found[0].range, range(11, "\"0.0.1\"".len() as u32));
        let twice =
            r#"[{"name": "good", "source": "Good.luc"}, {"name": "good", "source": "Good.luc"}]"#;
        fs::write(&manifest, format!(r#"{{"contracts": {twice}}}"#)).unwrap();
        client.notify("textDocument/didChange", changed(&good, 3, calls));
        let found = client.diagnostics(&manifest, |d| {
            d.iter()
                .any(|d| d.message.starts_with("duplicate contract"))
        });
        let at = r#"{"contracts": [{"name": "good", "source": "Good.luc"}, {"name": "#.len();
        assert_eq!(found[0].range, range(at as u32, "\"good\"".len() as u32));
        client.stop();
    }

    // The position of LSP of the `nth` occurrence of `needle` in `text`, `shift` bytes in.
    fn at(path: &Path, text: &str, needle: &str, nth: usize, shift: usize) -> Value {
        let offset = text.match_indices(needle).nth(nth).expect(needle).0 + shift;
        json!({"textDocument": {"uri": uri_of(&key(path)).unwrap()}, "position": position(text, offset)})
    }
    // The file, line and column (from 1) where a location starts.
    fn place(location: &Value) -> (String, u64, u64) {
        let file = location["uri"]
            .as_str()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap();
        let start = &location["range"]["start"];
        let (line, column) = (
            start["line"].as_u64().unwrap(),
            start["character"].as_u64().unwrap(),
        );
        (file.to_owned(), line + 1, column + 1)
    }

    // Hover, go to definition and document symbols (v0.14, step 14b-7), in a project: a file
    // imported, a contract of the project, a Clarity dependency, the standard library; then
    // while the file has a syntax error.
    // The hover of a function and of an error constant renders the reference of their contract
    // (v0.21): the doc read, its tags as lists and its links as code; the errors of the function,
    // each with its value and its text; the value of the constant and the functions that return
    // it. The same from another contract of the project.
    #[test]
    fn the_hover_renders_the_reference() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("lucid.json"),
            r#"{"contracts": [{"name": "vault", "source": "Vault.luc"}, {"name": "user", "source": "User.luc"}]}"#,
        )
        .unwrap();
        let vault_text = "contract Vault {\n    /// The amount is zero.\n    const ERR_ZERO = err(100);\n    \
                          const LIMIT = 7;\n\n    /// Takes [amount].\n    ///\n    /// @param amount The \
                          micro-STX.\n    /// @error ERR_ZERO Nothing to take.\n    public fn take(amount: \
                          uint): Result<bool, uint> {\n        require(amount > 0, ERR_ZERO);\n        \
                          require(amount < LIMIT, err(LIMIT));\n        return ok(true);\n    }\n}\n";
        let user_text =
            "import vault from .vault;\n\ncontract User {\n    public fn run(): Result<bool, \
                         uint> {\n        return vault.take(1);\n    }\n}\n";
        let vault = dir.path().join("Vault.luc");
        let user = dir.path().join("User.luc");
        fs::write(&vault, vault_text).unwrap();
        fs::write(&user, user_text).unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&vault, vault_text));
        client.notify("textDocument/didOpen", opened(&user, user_text));
        assert!(client.diagnostics(&vault, |_| true).is_empty());
        let hover = |client: &mut Client, path: &Path, text: &str, needle: &str, nth: usize| {
            let found = client.request("textDocument/hover", at(path, text, needle, nth, 0));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        let take = "```lucid\npublic fn take(amount: uint): Result<bool, uint>\n```\n\nTakes \
                    `amount`.\n\nParameters:\n\n- `amount`: The micro-STX.\n\nErrors:\n\n\
                    - `LIMIT`, `(err u7)`\n- `ERR_ZERO`, `(err u100)`: Nothing to take.";
        assert_eq!(hover(&mut client, &vault, vault_text, "take(", 0), take);
        assert_eq!(hover(&mut client, &user, user_text, "take(", 0), take);
        assert_eq!(
            hover(&mut client, &vault, vault_text, "ERR_ZERO", 2),
            "```lucid\nconst ERR_ZERO: Result<_, uint>\n```\n\nThe amount is zero.\n\n\
             `(err u100)`, returned by `take`."
        );
        assert_eq!(
            hover(&mut client, &vault, vault_text, "LIMIT", 2),
            "```lucid\nconst LIMIT: uint\n```\n\n`err(LIMIT)` is `(err u7)`, returned by `take`."
        );
        client.stop();
    }

    #[test]
    fn a_token_shows_its_declaration_its_cap_and_its_methods() {
        let dir = tempfile::tempdir().unwrap();
        let text = "contract Mint {\n    /// The most units.\n    const MAX_SUPPLY = 1_000_000u;\n\n    \
                    /// The coin.\n    token gold: Fungible<MAX_SUPPLY>;\n    token silver: Fungible<5_000>;\n    \
                    token art: NonFungible<{ id: uint }>;\n\n    \
                    readonly fn f(): uint {\n        return gold.total_supply() + silver.total_supply();\n    }\n}\n";
        let mint = dir.path().join("Mint.luc");
        fs::write(&mint, text).unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&mint, text));
        client.diagnostics(&mint, |_| true);
        let hover = |client: &mut Client, needle: &str, nth: usize| -> String {
            let found = client.request("textDocument/hover", at(&mint, text, needle, nth, 0));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        assert_eq!(
            hover(&mut client, "gold", 1),
            "```lucid\ntoken gold: Fungible<MAX_SUPPLY>\n```\n\nThe coin.\n\nSupply cap: \
             `MAX_SUPPLY`, `1000000`."
        );
        assert_eq!(
            hover(&mut client, "silver", 0),
            "```lucid\ntoken silver: Fungible<5_000>\n```"
        );
        assert_eq!(
            hover(&mut client, "art", 0),
            "```lucid\ntoken art: NonFungible<{ id: uint }>\n```"
        );
        // The methods of each kind, after its name.
        let methods = |client: &mut Client, edited: &str, version: i32| -> Vec<String> {
            let source = text.replace("return gold.total_supply()", edited);
            client.notify("textDocument/didChange", changed(&mint, version, &source));
            let found = client.request(
                "textDocument/completion",
                at(&mint, &source, &edited[edited.len() - 4..], 0, 4),
            );
            (found.as_array().cloned().unwrap_or_default().iter())
                .map(|i| {
                    format!(
                        "{} {}",
                        i["label"].as_str().unwrap(),
                        i["detail"].as_str().unwrap()
                    )
                })
                .collect()
        };
        let fungible = methods(&mut client, "return gold.", 2);
        assert!(
            fungible.contains(&"total_supply token method".to_owned()),
            "{fungible:?}"
        );
        let nonfungible = methods(&mut client, "return art.", 3);
        assert!(
            nonfungible.contains(&"owner_of token method".to_owned()),
            "{nonfungible:?}"
        );
        assert!(
            !nonfungible.iter().any(|m| m.starts_with("total_supply")),
            "{nonfungible:?}"
        );
        // The outline.
        client.notify("textDocument/didChange", changed(&mint, 4, text));
        let symbols = client.request("textDocument/documentSymbol", document(&mint));
        let children: Vec<String> = (symbols[0]["children"].as_array().unwrap().iter())
            .map(|s| {
                format!(
                    "{} {}",
                    s["detail"].as_str().unwrap(),
                    s["name"].as_str().unwrap()
                )
            })
            .collect();
        assert_eq!(
            children,
            [
                "const MAX_SUPPLY",
                "token gold",
                "token silver",
                "token art",
                "readonly f"
            ]
        );
    }

    #[test]
    fn hover_definition_and_symbols_across_the_files_of_a_project() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        };
        write(
            "lucid.json",
            r#"{"contracts": [{"name": "vault", "source": "Vault.luc"}, {"name": "coin", "source": "Coin.luc"}],
                "dependencies": [{"name": "oracle", "source": "oracle.clar"}]}"#,
        );
        write(
            "types/Shared.luc",
            "/// The highest amount.\nconst LIMIT = 10u;\n",
        );
        write(
            "oracle.clar",
            ";; An oracle.\n(define-read-only (get-price)\n  (ok u1))\n",
        );
        write(
            "Coin.luc",
            "contract Coin {\n    readonly fn supply(): uint { return 1; }\n}\n",
        );
        let text = "import { LIMIT } from \"./types/Shared.luc\";\nimport coin from .coin;\n\n\
                    contract Vault {\n    state total: uint = 0;\n\n    /// The limit, doubled.\n    \
                    readonly fn limit(extra: uint): uint {\n        return LIMIT + extra + total;\n    \
                    }\n\n    readonly fn supply(): uint {\n        return coin.supply();\n    }\n\n    \
                    readonly fn price(): Result<uint, uint> {\n        return .oracle.get_price();\n    \
                    }\n\n    readonly fn known(x: uint?): bool {\n        return x.is_some();\n    \
                    }\n}\n";
        let vault = write("Vault.luc", text);
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&vault, text));
        client.diagnostics(&vault, |_| true);
        let hover = |client: &mut Client, needle: &str, nth: usize, shift: usize| -> String {
            let found = client.request("textDocument/hover", at(&vault, text, needle, nth, shift));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        assert_eq!(
            hover(&mut client, "total", 1, 0),
            "```lucid\nstate total: uint\n```"
        );
        assert_eq!(
            hover(&mut client, "limit", 1, 0),
            "```lucid\nreadonly fn limit(extra: uint): uint\n```\n\nThe limit, doubled."
        );
        assert_eq!(
            hover(&mut client, "extra", 1, 2),
            "```lucid\n(parameter) extra: uint\n```"
        );
        // An imported constant, with the doc comment of its file.
        assert_eq!(
            hover(&mut client, "LIMIT", 1, 0),
            "```lucid\nconst LIMIT: uint\n```\n\nThe highest amount."
        );
        // The function of another contract of the project, and of a Clarity dependency.
        assert_eq!(
            hover(&mut client, "supply()", 1, 0),
            "```lucid\nreadonly fn supply(): uint\n```"
        );
        assert_eq!(
            hover(&mut client, "get_price", 0, 0),
            "```clarity\n(define-read-only (get-price)\n```"
        );
        let std = hover(&mut client, "is_some", 0, 0);
        assert!(
            std.starts_with("```lucid\nvalue.is_some()\n```") && std.ends_with("docs/stdlib.md)"),
            "{std}"
        );
        // A word that names nothing, and a position beyond the text.
        assert_eq!(hover(&mut client, "contract", 0, 2), "");
        let far = json!({"textDocument": {"uri": uri_of(&key(&vault)).unwrap()}, "position": {"line": 99, "character": 99}});
        assert_eq!(client.request("textDocument/hover", far), Value::Null);

        let definition = |client: &mut Client, needle: &str, nth: usize| {
            place(&client.request("textDocument/definition", at(&vault, text, needle, nth, 1)))
        };
        let file = |name: &str, line, column| (name.to_owned(), line, column);
        assert_eq!(
            definition(&mut client, "total", 1),
            file("Vault.luc", 5, 11)
        );
        assert_eq!(
            definition(&mut client, "LIMIT", 1),
            file("Shared.luc", 2, 7)
        );
        assert_eq!(
            definition(&mut client, "./types", 0),
            file("Shared.luc", 1, 1)
        );
        assert_eq!(definition(&mut client, "coin", 2), file("Coin.luc", 1, 10));
        assert_eq!(
            definition(&mut client, "supply()", 1),
            file("Coin.luc", 2, 17)
        );
        assert_eq!(
            definition(&mut client, "get_price", 0),
            file("oracle.clar", 2, 20)
        );
        let none = client.request("textDocument/definition", at(&vault, text, "is_some", 0, 0));
        assert_eq!(none, Value::Null);

        let symbols = client.request("textDocument/documentSymbol", document(&vault));
        let names = |list: &Value| -> Vec<String> {
            list.as_array()
                .unwrap()
                .iter()
                .map(|s| {
                    format!(
                        "{} {}",
                        s["detail"].as_str().unwrap(),
                        s["name"].as_str().unwrap()
                    )
                })
                .collect()
        };
        assert_eq!(names(&symbols), ["contract Vault"]);
        assert_eq!(
            names(&symbols[0]["children"]),
            [
                "state total",
                "readonly limit",
                "readonly supply",
                "readonly price",
                "readonly known"
            ]
        );

        // A syntax error in the last function: the declarations before it, without the types.
        let broken = text.replace("return x.is_some();", "return x.is_some(;");
        client.notify("textDocument/didChange", changed(&vault, 2, &broken));
        client.diagnostics(&vault, |d| !d.is_empty());
        let found = client.request("textDocument/hover", at(&vault, &broken, "total", 1, 0));
        assert_eq!(found["contents"]["value"], "```lucid\nstate total\n```");
        let found = client.request(
            "textDocument/definition",
            at(&vault, &broken, "LIMIT", 1, 0),
        );
        assert_eq!(place(&found), file("Shared.luc", 2, 7));
        let symbols = client.request("textDocument/documentSymbol", document(&vault));
        assert_eq!(
            names(&symbols[0]["children"]),
            [
                "state total",
                "readonly limit",
                "readonly supply",
                "readonly price"
            ]
        );
        // Parameters that do not read.
        let refused = client
            .connection
            .sender
            .send(Request::new(99.into(), "textDocument/hover".into(), json!({"x": 1})).into());
        assert!(refused.is_ok());
        loop {
            match client.next() {
                Message::Response(r) if r.id == 99.into() => {
                    let code = r.response_result.unwrap_err().code;
                    assert_eq!(code, ErrorCode::InvalidParams as i32);
                    break;
                }
                Message::Notification(n) => client.seen.push(n),
                other => panic!("unexpected {other:?}"),
            }
        }
        client.stop();
    }

    // A module of functions (v0.23, step 23i): in a contract that imports them, the hover shows
    // the declaration in the module, the definition leads there, the signature help and the
    // completion of an import read it; in the module, its functions are no private functions, and
    // a module given alone is checked alone.
    // A module that imports a contract and a trait (v0.23, step 23k): in the module, the hover
    // and the definition of each, the completion of the contract's functions; in a contract, the
    // signature of a function that takes the trait.
    #[test]
    fn a_module_that_calls_a_contract_answers_as_a_contract() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        };
        write(
            "lucid.json",
            r#"{"contracts": [{"name": "desk", "source": "Desk.luc"}],
                "dependencies": [{"name": "oracle", "source": "deps/oracle.clar"}]}"#,
        );
        write("deps/oracle.clar", "(define-read-only (get-price) u100)\n");
        let feed = "import oracle from .oracle;\nimport { sip_010_trait as Sip010 } from \
                    'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;\n\nfn \
                    price(): uint {\n    return oracle.get_price();\n}\n\nfn balance(t: \
                    Trait<Sip010>): Result<uint, uint> {\n    return t.get_balance(tx.sender);\n}\n";
        let feed_path = write("lib/Feed.luc", feed);
        let text = "import { price, balance } from \"./lib/Feed.luc\";\n\ncontract Desk {\n    \
                    readonly fn p(): uint {\n        return price();\n    }\n\n    public fn \
                    b(): Result<uint, uint> {\n        return balance(.oracle);\n    }\n}\n";
        let desk = write("Desk.luc", text);
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&desk, text));
        let found = client.diagnostics(&desk, |_| true);
        assert!(found.is_empty(), "{found:?}");
        let hover = |client: &mut Client, path: &Path, text: &str, needle: &str, nth: usize| {
            let found = client.request("textDocument/hover", at(path, text, needle, nth, 1));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        assert_eq!(
            hover(&mut client, &desk, text, "balance(.", 0),
            "```lucid\nfn balance(t: Trait<Sip010>): Result<uint, uint>\n```\n\nFrom `./lib/Feed.luc`."
        );
        client.notify("textDocument/didOpen", opened(&feed_path, feed));
        let found = client.diagnostics(&feed_path, |_| true);
        assert!(found.is_empty(), "{found:?}");
        let in_feed = |client: &mut Client, needle: &str, nth: usize| {
            hover(client, &feed_path, feed, needle, nth)
        };
        // As in a contract that imports them.
        assert_eq!(
            in_feed(&mut client, "oracle.get", 0),
            "```lucid\ncontract .oracle\n```"
        );
        assert_eq!(
            in_feed(&mut client, "get_price", 0),
            "```clarity\n(define-read-only (get-price) u100)\n```"
        );
        assert_eq!(
            in_feed(&mut client, "Sip010>", 0),
            "```lucid\ntrait Sip010\n```"
        );
        let definition = |client: &mut Client, needle: &str| {
            place(&client.request(
                "textDocument/definition",
                at(&feed_path, feed, needle, 0, 1),
            ))
        };
        assert_eq!(
            definition(&mut client, "oracle.get"),
            ("oracle.clar".to_owned(), 1, 1)
        );
        assert_eq!(
            definition(&mut client, "get_price"),
            ("oracle.clar".to_owned(), 1, 20)
        );
        let found = client.request(
            "textDocument/completion",
            at(&feed_path, feed, "get_price", 0, 0),
        );
        let labels: Vec<String> = (found.as_array().unwrap().iter())
            .map(|i| i["label"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(labels, ["get_price"]);
        client.stop();
    }

    #[test]
    fn a_module_of_functions_answers_as_a_contract() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        };
        write(
            "lucid.json",
            r#"{"contracts": [{"name": "pool", "source": "Pool.luc"}]}"#,
        );
        let math = "/// The basis points in one.\nconst BPS = 10_000u;\n\n/// `a * b / c`, rounded \
                    up.\nfn mul_div_up(a: uint, b: uint, c: uint): uint {\n    return div_up(a * b, \
                    c);\n}\n\n/// `a / b`, rounded up.\nfn div_up(a: uint, b: uint): uint {\n    \
                    return if a == 0u { 0u } else { (a - 1u) / b + 1u };\n}\n\nfn fee(amount: \
                    uint): uint {\n    let charged = mul_div_up(amount, 30u, BPS);\n    return \
                    charged;\n}\n";
        let math_path = write("lib/Math.luc", math);
        let text = "import { mul_div_up as ceil, fee } from \"./lib/Math.luc\";\n\ncontract Pool {\n    \
                    readonly fn half(x: uint): uint {\n        return ceil(x, 1u, 2u) + fee(x);\n    \
                    }\n}\n";
        let pool = write("Pool.luc", text);
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&pool, text));
        let found = client.diagnostics(&pool, |_| true);
        assert!(found.is_empty(), "{found:?}");
        let hover = |client: &mut Client, path: &Path, text: &str, needle: &str, nth: usize| {
            let found = client.request("textDocument/hover", at(path, text, needle, nth, 1));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        let up = "```lucid\nfn mul_div_up(a: uint, b: uint, c: uint): uint\n```\n\n`a * b / c`, \
                  rounded up.\n\nFrom `./lib/Math.luc`.";
        // The function called under its local name, and the name imported.
        assert_eq!(hover(&mut client, &pool, text, "ceil(x", 0), up);
        assert_eq!(hover(&mut client, &pool, text, "mul_div_up", 0), up);
        assert_eq!(
            hover(&mut client, &pool, text, "fee(x", 0),
            "```lucid\nfn fee(amount: uint): uint\n```\n\nFrom `./lib/Math.luc`."
        );
        let definition = |client: &mut Client, needle: &str, nth: usize| {
            place(&client.request("textDocument/definition", at(&pool, text, needle, nth, 1)))
        };
        let file = |name: &str, line, column| (name.to_owned(), line, column);
        assert_eq!(definition(&mut client, "ceil(x", 0), file("Math.luc", 5, 4));
        assert_eq!(
            definition(&mut client, "mul_div_up", 0),
            file("Math.luc", 5, 4)
        );
        let found = client.request("textDocument/signatureHelp", at(&pool, text, "x, 1u", 0, 0));
        assert_eq!(
            found["signatures"][0]["label"],
            "ceil(a: uint, b: uint, c: uint): uint"
        );
        // In the contract, the imported functions are proposed; in the braces of the import, what
        // the module declares.
        let labels = |found: &Value| -> Vec<(String, String)> {
            let mut out: Vec<(String, String)> = (found.as_array().unwrap().iter())
                .map(|i| {
                    (
                        i["label"].as_str().unwrap().to_owned(),
                        i["detail"].as_str().unwrap_or("").to_owned(),
                    )
                })
                .collect();
            out.sort();
            out
        };
        let found = client.request("textDocument/completion", at(&pool, text, "ceil(x", 0, 0));
        let found = labels(&found);
        assert!(
            found.contains(&(
                "ceil".into(),
                "fn ceil(a: uint, b: uint, c: uint): uint".into()
            )),
            "{found:?}"
        );
        let found = client.request("textDocument/completion", at(&pool, text, " fee }", 0, 1));
        assert_eq!(
            labels(&found),
            [
                ("BPS".to_owned(), "const BPS: uint".to_owned()),
                (
                    "div_up".to_owned(),
                    "fn div_up(a: uint, b: uint): uint".to_owned()
                ),
                ("fee".to_owned(), "fn fee(amount: uint): uint".to_owned()),
                (
                    "mul_div_up".to_owned(),
                    "fn mul_div_up(a: uint, b: uint, c: uint): uint".to_owned()
                ),
            ]
        );

        // The module, open: no diagnostic; its functions typed, a function and not a private one.
        client.notify("textDocument/didOpen", opened(&math_path, math));
        let found = client.diagnostics(&math_path, |_| true);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            hover(&mut client, &math_path, math, " div_up(a", 0),
            "```lucid\nfn div_up(a: uint, b: uint): uint\n```\n\n`a / b`, rounded up."
        );
        assert_eq!(
            hover(&mut client, &math_path, math, "charged", 1),
            "```lucid\n(binding) charged: uint\n```"
        );
        let found = client.request("textDocument/documentSymbol", document(&math_path));
        let symbols: Vec<String> = (found.as_array().unwrap().iter())
            .map(|s| {
                format!(
                    "{} {}",
                    s["detail"].as_str().unwrap(),
                    s["name"].as_str().unwrap()
                )
            })
            .collect();
        assert_eq!(
            symbols,
            ["const BPS", "fn mul_div_up", "fn div_up", "fn fee"]
        );
        let found = client.request("textDocument/semanticTokens/full", document(&math_path));
        assert!(
            found["data"].as_array().is_some_and(|d| !d.is_empty()),
            "{found}"
        );
        // The types of a constant and of a binding written without one.
        let found: Vec<(u64, String)> = (hints(&mut client, &math_path, lines(0, 20)).into_iter())
            .map(|(line, _, label, _)| (line, label))
            .collect();
        assert_eq!(found, [(1, ": uint".to_owned()), (14, ": uint".to_owned())]);
        client.stop();

        // A module alone, out of any project: its type errors and its warnings, at their place.
        let alone = tempfile::tempdir().unwrap();
        let path = alone.path().join("Alone.luc");
        let wrong = "fn f(a: uint): bool {\n    let unused = 1u;\n    return a + 1u;\n}\n";
        fs::write(&path, wrong).unwrap();
        let mut client = Client::start(alone.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&path, wrong));
        let found = client.diagnostics(&path, |d| !d.is_empty());
        let found: Vec<(u32, String)> = (found.iter())
            .map(|d| (d.range.start.line, code(d)))
            .collect();
        assert_eq!(found, [(2, "types".to_owned())], "{found:?}");
        let fixed = wrong.replace("a + 1u", "a > 1u");
        client.notify("textDocument/didChange", changed(&path, 2, &fixed));
        let found = client.diagnostics(&path, |_| true);
        let found: Vec<(u32, String)> = (found.iter())
            .map(|d| (d.range.start.line, code(d)))
            .collect();
        assert_eq!(found, [(1, "unused-binding".to_owned())], "{found:?}");
        assert_eq!(
            hover(&mut client, &path, &fixed, "f(a", 0),
            "```lucid\nfn f(a: uint): bool\n```"
        );
        client.stop();
    }

    // The project of the test of the completion: its files, by their paths, `Vault.luc` last.
    const COMPLETED: &[(&str, &str)] = &[
        (
            "lucid.json",
            r#"{"contracts": [{"name": "vault", "source": "Vault.luc"}, {"name": "coin", "source": "Coin.luc"}],
                "dependencies": [{"name": "oracle", "source": "oracle.clar"}]}"#,
        ),
        ("types/Shared.luc", "const LIMIT = 10u;\n"),
        (
            "oracle.clar",
            "(define-read-only (get-price (pair uint))\n  (ok pair))\n",
        ),
        (
            "Coin.luc",
            "contract Coin {\n    readonly fn supply(): uint { return 1; }\n    \
             private fn hidden(): uint { return 2; }\n}\n",
        ),
        (
            "Vault.luc",
            "import { LIMIT } from \"./types/Shared.luc\";\nimport coin from .coin;\n\n\
             contract Vault {\n    struct Quote { amount: uint, buyer: principal }\n\n    \
             state total: uint = 0;\n    map quotes: Map<uint, Quote>;\n\n    \
             readonly fn limit(extra: uint, quote: Quote): uint {\n        \
             let doubled = extra * 2;\n        if extra > 1 {\n            \
             let inner = 1;\n            return inner;\n        }\n        \
             return LIMIT + doubled + total + quote.amount;\n    }\n\n    \
             readonly fn who(): principal {\n        return tx.sender;\n    }\n\n    \
             readonly fn supply(): uint {\n        return coin.supply();\n    }\n\n    \
             readonly fn price(): Result<uint, uint> {\n        \
             return .oracle.get_price(1);\n    }\n\n    \
             private fn first(): Quote {\n        return { amount: 1, buyer: tx.sender };\n    \
             }\n\n    readonly fn buyer(): principal {\n        return first().buyer;\n    }\n}\n",
        ),
    ];

    // Completion (v0.14, step 14b-8) in a project: the members of a root, the fields of a struct,
    // the functions of a contract of the project and of a Clarity dependency, the names in scope
    // and the keywords of the place; then, as a line is typed and does not parse, the methods of a
    // value by its type, those of a map, and the names in scope, from the last analysis.
    #[test]
    fn completion_proposes_what_the_position_reads() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        };
        for (name, text) in COMPLETED {
            write(name, text);
        }
        let (vault, text) = (dir.path().join("Vault.luc"), COMPLETED[4].1);
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&vault, text));
        let found = client.diagnostics(&vault, |_| true);
        assert!(found.is_empty(), "{found:?}");
        // The labels proposed at the `nth` occurrence of `needle`, `shift` bytes in, and the detail
        // of one of them.
        let complete = |client: &mut Client, text: &str, needle: &str, nth: usize, shift: usize| {
            let found = client.request(
                "textDocument/completion",
                at(&vault, text, needle, nth, shift),
            );
            let items = found.as_array().cloned().unwrap_or_default();
            items
                .iter()
                .map(|i| {
                    let detail = i["detail"].as_str().unwrap_or("");
                    (i["label"].as_str().unwrap().to_owned(), detail.to_owned())
                })
                .collect::<Vec<_>>()
        };
        let labels =
            |items: &[(String, String)]| items.iter().map(|i| i.0.clone()).collect::<Vec<_>>();
        let detail = |items: &[(String, String)], label: &str| {
            items.iter().find(|i| i.0 == label).map(|i| i.1.clone())
        };

        // A root, a struct, another contract, a Clarity dependency: their members, no keyword.
        let found = complete(&mut client, text, "tx.", 0, 3);
        assert_eq!(labels(&found), ["sender", "sponsor"]);
        let found = complete(&mut client, text, "quote.amount", 0, 6);
        assert_eq!(labels(&found), ["amount", "buyer"]);
        assert_eq!(detail(&found, "buyer").as_deref(), Some("principal"));
        let found = complete(&mut client, text, "coin.supply", 0, 5);
        assert_eq!(labels(&found), ["supply"]);
        assert_eq!(
            detail(&found, "supply").as_deref(),
            Some("readonly fn supply(): uint")
        );
        let found = complete(&mut client, text, "first().buyer", 0, 8);
        assert_eq!(labels(&found), ["amount", "buyer"]);
        let found = complete(&mut client, text, ".oracle.", 0, 8);
        assert_eq!(labels(&found), ["get_price"]);
        let price = detail(&found, "get_price").unwrap();
        assert!(price.starts_with("(pair: uint): "), "{price}");

        // The names in scope in a function, but a binding of a block closed before; the keywords
        // of a statement and the roots.
        let found = labels(&complete(&mut client, text, "LIMIT + doubled", 0, 0));
        for name in [
            "extra", "quote", "doubled", "total", "quotes", "LIMIT", "limit", "coin", "let",
            "return", "tx", "stx",
        ] {
            assert!(found.contains(&name.to_owned()), "{name}: {found:?}");
        }
        for name in ["inner", "public", "Quote"] {
            assert!(!found.contains(&name.to_owned()), "{name}: {found:?}");
        }
        // In the contract, the words of a declaration.
        let found = labels(&complete(&mut client, text, "state total", 0, 0));
        assert!(found.contains(&"public".to_owned()) && !found.contains(&"let".to_owned()));
        // In a comment, nothing.
        let commented = text.replace("return tx.sender;", "return tx.sender; // tx.");
        client.notify("textDocument/didChange", changed(&vault, 2, &commented));
        assert!(complete(&mut client, &commented, "// tx.", 0, 6).is_empty());

        // A line being typed, which does not parse: the last analysis answers.
        let typing = |line: &str| {
            text.replace(
                "        return LIMIT",
                &format!("        {line}\n        return LIMIT"),
            )
        };
        let typed = typing("let t = total.");
        client.notify("textDocument/didChange", changed(&vault, 3, &typed));
        let found = labels(&complete(&mut client, &typed, "total.", 0, 6));
        assert!(
            found.contains(&"to_int".to_owned()) && !found.contains(&"is_some".to_owned()),
            "{found:?}"
        );
        let typed = typing("quotes.");
        client.notify("textDocument/didChange", changed(&vault, 4, &typed));
        assert_eq!(
            labels(&complete(&mut client, &typed, "quotes.", 0, 7)),
            ["set", "insert", "delete"]
        );
        let typed = typing("let t = dou");
        client.notify("textDocument/didChange", changed(&vault, 5, &typed));
        let found = labels(&complete(&mut client, &typed, "let t = dou", 0, 11));
        assert!(
            found.contains(&"doubled".to_owned()) && found.contains(&"extra".to_owned()),
            "{found:?}"
        );
        assert!(!found.contains(&"inner".to_owned()), "{found:?}");
        // A position beyond the text, and a file the server does not know.
        let far = json!({"textDocument": {"uri": uri_of(&key(&vault)).unwrap()}, "position": {"line": 999, "character": 9}});
        assert!(client.request("textDocument/completion", far).is_array());
        let elsewhere = json!({"textDocument": {"uri": "file:///nowhere/X.luc"}, "position": {"line": 0, "character": 0}});
        assert_eq!(
            client.request("textDocument/completion", elsewhere),
            Value::Null
        );
        client.stop();
    }

    // The playground answers as the server (v0.21, step 21c), both running ide.rs: for every name
    // of each file of the projects of the repository, the hover of the module after its build
    // (playground.rs) is the server's, Markdown and range; and so is the completion after each
    // `.`. A project whose contracts stand outside the folder of its manifest
    // (corpus/zest-dao) is left out: the server, which looks for the manifest of a file in the
    // folders above it, analyses each of them alone. Then the completion of the test above, at its
    // positions, as its lines are typed: the same items.
    #[test]
    fn the_playground_answers_as_the_server() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut manifests = vec![];
        let mut folders = vec![repo.to_owned()];
        while let Some(folder) = folders.pop() {
            for e in fs::read_dir(&folder).unwrap().map(Result::unwrap) {
                let name = e.file_name().to_string_lossy().into_owned();
                let skipped = ["target", "node_modules", "build", "site"].contains(&name.as_str());
                if e.file_type().unwrap().is_dir() && !name.starts_with('.') && !skipped {
                    folders.push(e.path());
                } else if name == "lucid.json" {
                    manifests.push(e.path());
                }
            }
        }
        manifests.sort();
        assert!(manifests.len() >= 10, "{manifests:?}");
        manifests.retain(|m| {
            !fs::read_to_string(m)
                .unwrap()
                .contains(r#""source": "../zest-"#)
        });
        let (mut names, mut hovers, mut completions) = (0, 0, 0);
        for manifest in &manifests {
            let home = manifest.parent().unwrap();
            let files = project_files(manifest);
            let built = crate::playground::build(&json!({ "files": files }).to_string());
            let mut client = Client::start(home, Path::new(NO_CLARINET), &[]);
            // The contracts that the manifest lists, with their test files, and the modules; not
            // a contract that it does not list, which the server analyses alone and the page
            // leaves out of the build.
            let setup: Value = serde_json::from_str(&files["lucid.json"]).unwrap();
            let members: BTreeSet<PathBuf> = (setup["contracts"].as_array().unwrap().iter())
                .flat_map(|c| {
                    let tests = c["tests"].as_array().into_iter().flatten();
                    std::iter::once(&c["source"]).chain(tests)
                })
                .map(|source| key(&home.join(source.as_str().unwrap())))
                .collect();
            let read = |file: &str, text: &str| {
                let module = !text
                    .lines()
                    .any(|l| l.trim_start().starts_with("contract "));
                file.ends_with(".luc") && (module || members.contains(&key(&home.join(file))))
            };
            // Each file open in the editor, as the one the page shows.
            for (file, text) in files.iter().filter(|(f, t)| read(f, t)) {
                let path = key(&home.join(file));
                client.notify("textDocument/didOpen", opened(&path, text));
                client.diagnostics(&path, |_| true);
                let uri = uri_of(&path).unwrap();
                let words = text.char_indices().filter(|(i, c)| {
                    let before = text[..*i].chars().next_back();
                    (c.is_ascii_alphabetic() || *c == '_')
                        && !before.is_some_and(|b| b.is_ascii_alphanumeric() || b == '_')
                });
                let dots = text.match_indices('.').map(|(i, _)| (i + 1, '.'));
                for (at, c) in words.chain(dots) {
                    let place = Position::of(text, at);
                    let asked = json!({"file": file, "line": place.line, "column": place.column});
                    let params =
                        json!({"textDocument": {"uri": uri}, "position": position(text, at)});
                    if c != '.' {
                        names += 1;
                        let theirs = client.request("textDocument/hover", params.clone());
                        let ours: Value =
                            serde_json::from_str(&crate::playground::hover(&asked.to_string()))
                                .unwrap();
                        let range = |r: &Value| -> (usize, usize) {
                            let r: lsp::Range = serde_json::from_value(r.clone()).unwrap();
                            (offset(text, r.start), offset(text, r.end))
                        };
                        let expected = (!theirs.is_null()).then(|| {
                            (theirs["contents"]["value"].clone(), range(&theirs["range"]))
                        });
                        let found = ours.get("markdown").map(|markdown| {
                            let (start, end) = (&ours["range"]["start"], &ours["range"]["end"]);
                            let bytes = |p: &Value| p["offset"].as_u64().unwrap() as usize;
                            (markdown.clone(), (bytes(start), bytes(end)))
                        });
                        assert_eq!(found, expected, "{file} at {place:?}");
                        hovers += usize::from(found.is_some());
                        continue;
                    }
                    let mut asked = asked;
                    asked["text"] = text.as_str().into();
                    let theirs = client.request("textDocument/completion", params);
                    let ours: Value =
                        serde_json::from_str(&crate::playground::complete(&asked.to_string()))
                            .unwrap();
                    assert_eq!(
                        items_of(&ours),
                        theirs.as_array().map(|items| protocol_items(items)),
                        "{file} at {place:?}"
                    );
                    completions += usize::from(!theirs.is_null());
                }
            }
            client.stop();
            drop(built);
        }
        eprintln!(
            "{} projects: {names} names, {hovers} hovers, {completions} completions",
            manifests.len()
        );

        // The project of the completion test, its lines typed as there; the module built after
        // each change, as the page builds it.
        let dir = tempfile::tempdir().unwrap();
        let mut files = BTreeMap::new();
        for (name, text) in COMPLETED {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            files.insert(name.to_string(), text.to_string());
        }
        let (vault, text) = (dir.path().join("Vault.luc"), COMPLETED[4].1);
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&vault, text));
        assert!(client.diagnostics(&vault, |_| true).is_empty());
        crate::playground::build(&json!({ "files": files }).to_string());
        let same = |client: &mut Client, text: &str, needle: &str, shift: usize| {
            let at = text.find(needle).expect(needle) + shift;
            let theirs = client.request(
                "textDocument/completion",
                json!({"textDocument": {"uri": uri_of(&key(&vault)).unwrap()}, "position": position(text, at)}),
            );
            let place = Position::of(text, at);
            let asked = json!({"file": "Vault.luc", "text": text, "line": place.line, "column": place.column});
            let ours: Value =
                serde_json::from_str(&crate::playground::complete(&asked.to_string())).unwrap();
            let theirs = theirs.as_array().map(|items| protocol_items(items));
            assert_eq!(items_of(&ours), theirs, "{needle}");
            theirs.unwrap_or_default().len()
        };
        for (needle, shift) in [
            ("tx.", 3),
            ("quote.amount", 6),
            ("coin.supply", 5),
            ("first().buyer", 8),
            (".oracle.", 8),
            ("LIMIT + doubled", 0),
            ("state total", 0),
        ] {
            assert!(same(&mut client, text, needle, shift) > 0, "{needle}");
        }
        let mut version = 1;
        let mut change = |client: &mut Client, files: &mut BTreeMap<String, String>, to: &str| {
            version += 1;
            client.notify("textDocument/didChange", changed(&vault, version, to));
            client.diagnostics(&vault, |_| true);
            files.insert("Vault.luc".into(), to.to_owned());
            crate::playground::build(&json!({ "files": files }).to_string());
        };
        let commented = text.replace("return tx.sender;", "return tx.sender; // tx.");
        change(&mut client, &mut files, &commented);
        assert_eq!(same(&mut client, &commented, "// tx.", 6), 0);
        for (line, needle, shift) in [
            ("let t = total.", "total.", 6),
            ("quotes.", "quotes.", 7),
            ("let t = dou", "let t = dou", 11),
        ] {
            let typed = text.replace(
                "        return LIMIT",
                &format!("        {line}\n        return LIMIT"),
            );
            change(&mut client, &mut files, &typed);
            assert!(same(&mut client, &typed, needle, shift) > 0, "{line}");
        }
        client.stop();
    }
    // The items of the module, and of the server, as (label, kind, detail).
    fn items_of(found: &Value) -> Option<Vec<(String, String, String)>> {
        let items = found.get("items")?.as_array()?;
        let named = |i: &Value| {
            let text = |key: &str| i[key].as_str().unwrap_or("").to_owned();
            (text("label"), text("kind"), text("detail"))
        };
        Some(items.iter().map(named).collect())
    }
    fn protocol_items(items: &[Value]) -> Vec<(String, String, String)> {
        let kind = |k: &Value| -> String {
            let k: lsp::CompletionItemKind = serde_json::from_value(k.clone()).unwrap();
            let names = [
                (lsp::CompletionItemKind::KEYWORD, "keyword"),
                (lsp::CompletionItemKind::MODULE, "module"),
                (lsp::CompletionItemKind::FUNCTION, "function"),
                (lsp::CompletionItemKind::METHOD, "method"),
                (lsp::CompletionItemKind::FIELD, "field"),
                (lsp::CompletionItemKind::PROPERTY, "property"),
                (lsp::CompletionItemKind::VARIABLE, "variable"),
                (lsp::CompletionItemKind::CONSTANT, "constant"),
            ];
            names.iter().find(|(n, _)| *n == k).unwrap().1.to_owned()
        };
        let named = |i: &Value| {
            let text = |key: &str| i[key].as_str().unwrap_or("").to_owned();
            (text("label"), kind(&i["kind"]), text("detail"))
        };
        items.iter().map(named).collect()
    }
    // The files of a project of the repository, as the playground is given them, by their paths
    // from its manifest: the folder of each contract and dependency, whole, but its generations
    // (`build/`), as tests/wasm.mjs copies them.
    fn project_files(manifest: &Path) -> BTreeMap<String, String> {
        let home = manifest.parent().unwrap();
        let setup: Value = serde_json::from_str(&fs::read_to_string(manifest).unwrap()).unwrap();
        let mut folders = BTreeSet::new();
        for list in ["contracts", "dependencies"] {
            for entry in setup[list].as_array().into_iter().flatten() {
                let source = home.join(entry["source"].as_str().unwrap());
                folders.insert(key(source.parent().unwrap()));
            }
        }
        let home = key(home);
        let mut files = BTreeMap::new();
        files.insert(
            "lucid.json".to_owned(),
            fs::read_to_string(manifest).unwrap(),
        );
        let mut walked: Vec<PathBuf> = folders.into_iter().collect();
        while let Some(folder) = walked.pop() {
            for e in fs::read_dir(&folder).unwrap().map(Result::unwrap) {
                let name = e.file_name().to_string_lossy().into_owned();
                if e.file_type().unwrap().is_dir() {
                    if name != "build" && name != "node_modules" && !name.starts_with('.') {
                        walked.push(e.path());
                    }
                    continue;
                }
                let Ok(text) = fs::read_to_string(e.path()) else {
                    continue;
                };
                // The path from the manifest, `../` where it leaves its folder.
                let path = key(&e.path());
                let common = home
                    .components()
                    .zip(path.components())
                    .take_while(|(a, b)| a == b)
                    .count();
                let up = home.components().count() - common;
                let rest: Vec<String> = (path.components().skip(common))
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                let relative = std::iter::repeat_n("..".to_owned(), up)
                    .chain(rest)
                    .collect::<Vec<_>>()
                    .join("/");
                files.insert(relative, text);
            }
        }
        files
    }

    // Semantic tokens (v0.14, step 14b-9): the delta encoding decoded, and the type and the
    // modifiers of a few names of each kind; then while the file has a syntax error.
    // The contracts known by an interface (v0.15, step 15a-5): a contract that the compiler knows,
    // and a Clarity dependency typed by the interface beside its source; hover, completion,
    // definition, and the signature help of every kind of call.
    #[test]
    fn the_interfaces_answer_hover_completion_and_signatures() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::write(&path, text).unwrap();
            path
        };
        write(
            "lucid.json",
            r#"{"contracts": [{"name": "pool", "source": "Pool.luc"}],
                "dependencies": [{"name": "oracle", "source": "oracle.clar"}]}"#,
        );
        write(
            "oracle.clar",
            "(define-read-only (get-price (pair uint))\n  (ok {price: u1, at-height: pair}))\n",
        );
        write(
            "oracle.json",
            r#"{"functions":[{"name":"get-price","access":"read_only","args":[{"name":"pair","type":"uint128"}],"outputs":{"type":{"response":{"ok":{"tuple":[{"name":"at-height","type":"uint128"},{"name":"price","type":"uint128"}]},"error":"none"}}}}],"epoch":"Epoch33","clarity_version":"Clarity4"}"#,
        );
        let text = "import pox_5 from 'SP000000000000000000002Q6VF78.pox-5;\n\
                    import oracle from .oracle;\n\n\
                    contract Pool {\n    \
                    readonly fn spacing(): uint {\n        \
                    return pox_5.bond_period_to_burn_height(1) - pox_5.bond_period_to_burn_height(0);\n    \
                    }\n\n    \
                    readonly fn info(): uint {\n        \
                    return pox_5.get_pox_info()!.prepare_cycle_length;\n    \
                    }\n\n    \
                    readonly fn price(pair: uint): uint {\n        \
                    return oracle.get_price(pair)!.price;\n    \
                    }\n\n    \
                    private fn add(a: uint, b: uint): uint {\n        \
                    return a + b;\n    \
                    }\n\n    \
                    public fn pay(to: principal, n: uint): Result<bool, uint> {\n        \
                    stx.transfer(add(n, 1), tx.sender, to)?;\n        \
                    return ok(true);\n    \
                    }\n}\n";
        let pool = write("Pool.luc", text);
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&pool, text));
        let found = client.diagnostics(&pool, |_| true);
        assert!(found.is_empty(), "{found:?}");
        let hover = |client: &mut Client, needle: &str, shift: usize| -> String {
            let found = client.request("textDocument/hover", at(&pool, text, needle, 0, shift));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        assert_eq!(
            hover(&mut client, "get_pox_info", 0),
            "```lucid\nreadonly fn get_pox_info(): Result<{ first_burnchain_block_height: uint, \
             min_amount_ustx: uint, prepare_cycle_length: uint, reward_cycle_id: uint, \
             reward_cycle_length: uint, total_liquid_supply_ustx: uint }, _>\n```\n\n\
             From `'SP000000000000000000002Q6VF78.pox-5`."
        );
        assert_eq!(
            hover(&mut client, "get_price", 0),
            "```lucid\nreadonly fn get_price(pair: uint): Result<{ at_height: uint, price: uint }, _>\n\
             ```\n\nFrom `.oracle`."
        );
        // The functions of pox-5 after `pox_5.`, and of the typed dependency, with their results.
        let found = client.request(
            "textDocument/completion",
            at(&pool, text, "pox_5.get", 0, 6),
        );
        let items = found.as_array().unwrap();
        assert_eq!(items.len(), 88);
        let item = items
            .iter()
            .find(|i| i["label"] == "bond_period_to_burn_height")
            .unwrap();
        assert_eq!(item["detail"], "(bond_index: uint): uint");
        let found = client.request(
            "textDocument/completion",
            at(&pool, text, "oracle.get", 0, 7),
        );
        assert_eq!(
            found,
            json!([{"label": "get_price", "kind": 3,
                    "detail": "(pair: uint): Result<{ at_height: uint, price: uint }, _>"}])
        );
        // No source for pox-5: no definition; the dependency's `define-…`.
        let none = client.request(
            "textDocument/definition",
            at(&pool, text, "get_pox_info", 0, 0),
        );
        assert_eq!(none, Value::Null);
        let found = client.request(
            "textDocument/definition",
            at(&pool, text, "get_price", 0, 0),
        );
        assert!(
            found["uri"].as_str().unwrap().ends_with("oracle.clar"),
            "{found}"
        );
        // The signature of the call at the cursor, its argument being written active.
        let help = |client: &mut Client, needle: &str, shift: usize| {
            let found = client.request(
                "textDocument/signatureHelp",
                at(&pool, text, needle, 0, shift),
            );
            let labels: Vec<String> = found["signatures"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| s["label"].as_str().unwrap().to_owned())
                .collect();
            (labels, found["activeParameter"].clone())
        };
        assert_eq!(
            help(&mut client, "bond_period_to_burn_height(1)", 27),
            (
                vec!["bond_period_to_burn_height(bond_index: uint): uint".to_owned()],
                json!(0)
            )
        );
        assert_eq!(
            help(&mut client, "get_price(pair)", 10),
            (
                vec![
                    "get_price(pair: uint): Result<{ at_height: uint, price: uint }, _>".to_owned()
                ],
                json!(0)
            )
        );
        assert_eq!(
            help(&mut client, "add(n, 1)", 7),
            (vec!["add(a: uint, b: uint): uint".to_owned()], json!(1))
        );
        // The standard library: the call around `add(…)`, at its second argument.
        assert_eq!(
            help(&mut client, "tx.sender, to)", 4),
            (
                vec![
                    "stx.transfer(amount: uint, sender: principal, recipient: principal): \
                     Result<bool, uint>"
                        .to_owned()
                ],
                json!(1)
            )
        );
        let found = client.request(
            "textDocument/signatureHelp",
            at(&pool, text, "bond_period_to_burn_height(0)", 0, 4),
        );
        assert_eq!(found, Value::Null);
        client.stop();
    }

    // The inlay hints of a range of a document, as `(line, character, label)`, and their
    // tooltips.
    fn hints(client: &mut Client, path: &Path, range: Value) -> Vec<(u64, u64, String, String)> {
        let params = json!({"textDocument": {"uri": uri_of(&key(path)).unwrap()}, "range": range});
        let found = client.request("textDocument/inlayHint", params);
        found
            .as_array()
            .unwrap()
            .iter()
            .map(|h| {
                assert_eq!(h["kind"], 1, "{h}");
                (
                    h["position"]["line"].as_u64().unwrap(),
                    h["position"]["character"].as_u64().unwrap(),
                    h["label"].as_str().unwrap().to_owned(),
                    h["tooltip"].as_str().unwrap_or("").to_owned(),
                )
            })
            .collect()
    }
    fn lines(from: u32, to: u32) -> Value {
        json!({"start": {"line": from, "character": 0}, "end": {"line": to, "character": 0}})
    }
    const HINTED: &str = "contract Hints {\n    const LIMIT = 10;\n    const CAP: uint = 5;\n    \
                          state total: uint = 0;\n\n    /// Adds to the total.\n    \
                          public fn deposit(amount: uint): Result<bool, uint> {\n        \
                          let next = total + amount;\n        total = next;\n        \
                          return ok(true);\n    }\n\n    \
                          readonly fn checked(): Result<uint, uint> {\n        \
                          require(total > CAP, err(1));\n        return ok(total + LIMIT);\n    \
                          }\n\n    readonly fn name(): Ascii<32> {\n        return \"coin\";\n    \
                          }\n\n    @allow(unused-private)\n    \
                          private fn helper(): Result<bool, uint> {\n        let done: bool = \
                          true;\n        return ok(done);\n    }\n}\n";

    // The inlay hints (v0.17, step 17c): the type that a public or read-only function publishes
    // after its return type when it is another one, with why; the type of a `let` and of a
    // `const` written without one; none for a private function, for a function that publishes
    // what it declares, for an annotated binding. The hover of such a function gives its
    // signature as declared, then the type published. A range gives the hints inside it; an
    // edit moves them; a syntax error removes them.
    #[test]
    fn inlay_hints_show_the_published_type_and_the_bindings() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Hints.luc");
        fs::write(&file, HINTED).unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&file, HINTED));
        assert!(client.diagnostics(&file, |_| true).is_empty());
        let error = "Clarity infers it from the body: `err(…)` never constructed.";
        let narrower = "Clarity infers it from the body: a bound narrower than declared, Ascii<4> \
                        for Ascii<32>.";
        let all = hints(&mut client, &file, lines(0, 99));
        // Where `after` ends in the text, and the hint there.
        let expected = [
            ("const LIMIT", ": uint", ""),
            ("Result<bool, uint>", "⇒ Result<bool, _>", error),
            ("let next", ": uint", ""),
            ("name(): Ascii<32>", "⇒ Ascii<4>", narrower),
        ];
        let expected: Vec<(u64, u64, String, String)> = expected
            .iter()
            .map(|(after, label, why)| {
                let p = position(HINTED, HINTED.find(after).unwrap() + after.len());
                let (line, character) = (p.line.into(), p.character.into());
                (line, character, label.to_string(), why.to_string())
            })
            .collect();
        assert_eq!(all, expected);
        // Inside a range: the function `deposit` only, its signature and its body.
        assert_eq!(hints(&mut client, &file, lines(6, 10)), expected[1..3]);
        // The hover of `deposit`: its declaration, the type published and why, its doc comment;
        // `checked`, which publishes what it declares, and `helper`, private, as before.
        let hover = |client: &mut Client, needle: &str| -> String {
            let found = client.request("textDocument/hover", at(&file, HINTED, needle, 0, 0));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        assert_eq!(
            hover(&mut client, "deposit"),
            format!(
                "```lucid\npublic fn deposit(amount: uint): Result<bool, uint>\n```\n\n\
                 Published: `Result<bool, _>`  \n{error}\n\nAdds to the total."
            )
        );
        assert_eq!(
            hover(&mut client, "checked"),
            "```lucid\nreadonly fn checked(): Result<uint, uint>\n```\n\nErrors:\n\n- errors that no constant names"
        );
        assert_eq!(
            hover(&mut client, "helper"),
            "```lucid\nprivate fn helper(): Result<bool, _>\n```"
        );
        // Two lines inserted at the top: the hints move with the text.
        let moved = format!("// Hints.\n\n{HINTED}");
        client.notify("textDocument/didChange", changed(&file, 2, &moved));
        let shifted: Vec<(u64, u64, String, String)> = expected
            .iter()
            .map(|(l, c, label, why)| (l + 2, *c, label.clone(), why.clone()))
            .collect();
        assert_eq!(hints(&mut client, &file, lines(0, 99)), shifted);
        // A syntax error: no hint, whatever the last analysis had.
        let broken = moved.replace("return ok(true);", "return ok(true;");
        client.notify("textDocument/didChange", changed(&file, 3, &broken));
        assert_eq!(hints(&mut client, &file, lines(0, 99)), []);
        // A client that did not say it can refresh its hints is never asked to.
        let refresh = |r: &Request| r.method == "workspace/inlayHint/refresh";
        assert!(!client.requests.iter().any(refresh));
        client.stop();

        // Each kind of hint turned off by the options of the client.
        for (options, kept) in [
            (json!({"inlayHints": {"bindings": false}}), [1, 3]),
            (json!({"inlayHints": {"published": false}}), [0, 2]),
        ] {
            let mut client = Client::with(dir.path(), Path::new(NO_CLARINET), &[], options);
            client.notify("textDocument/didOpen", opened(&file, HINTED));
            client.diagnostics(&file, |_| true);
            let found = hints(&mut client, &file, lines(0, 99));
            assert_eq!(found, kept.map(|i| expected[i].clone()));
            client.stop();
        }
    }

    // An asset block whose body ends with a response (v0.18, step 18c): the binding of its value
    // and the type that a function publishes show the response of the body inside the result of
    // the block, in the hints and in the hovers.
    #[test]
    fn the_response_of_an_asset_block_shows_in_the_hints() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Vault.luc");
        let text = "contract Vault {\n    \
                    public fn pay(amount: uint, to: principal): Result<Result<bool, uint>, uint> {\n        \
                    let paid = as contract with stx(amount) { stx.transfer(amount, contract.self, to) };\n        \
                    return paid;\n    }\n\n    \
                    public fn sure(): Result<Result<bool, uint>, uint> {\n        \
                    return as contract { ok(true) };\n    }\n}\n";
        fs::write(&file, text).unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&file, text));
        assert!(client.diagnostics(&file, |_| true).is_empty());
        let why = "Clarity infers it from the body: `ok(err(…))` never constructed.";
        let expected: Vec<(u64, u64, String, String)> = [
            ("let paid", ": Result<Result<bool, uint>, uint>", ""),
            (
                "sure(): Result<Result<bool, uint>, uint>",
                "⇒ Result<Result<bool, _>, uint>",
                why,
            ),
        ]
        .iter()
        .map(|(after, label, why)| {
            let p = position(text, text.find(after).unwrap() + after.len());
            (
                p.line.into(),
                p.character.into(),
                label.to_string(),
                why.to_string(),
            )
        })
        .collect();
        assert_eq!(hints(&mut client, &file, lines(0, 99)), expected);
        let hover = |client: &mut Client, needle: &str, nth: usize| -> String {
            let found = client.request("textDocument/hover", at(&file, text, needle, nth, 0));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        let binding = "```lucid\n(binding) paid: Result<Result<bool, uint>, uint>\n```";
        assert_eq!(hover(&mut client, "paid", 0), binding);
        assert_eq!(hover(&mut client, "paid", 1), binding);
        assert_eq!(
            hover(&mut client, "sure", 0),
            format!(
                "```lucid\npublic fn sure(): Result<Result<bool, uint>, uint>\n```\n\n\
                 Published: `Result<Result<bool, _>, uint>`  \n{why}"
            )
        );
        client.stop();
    }

    // A client that asks for the hints again when told (v0.17, step 17c): a change of one contract
    // of a project analyses the other, open, whose hints may change; the server says so.
    #[test]
    fn a_change_of_another_contract_refreshes_the_hints() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::write(&path, text).unwrap();
            path
        };
        write(
            "lucid.json",
            r#"{"contracts": [{"name": "coin", "source": "Coin.luc"}, {"name": "vault", "source": "Vault.luc"}]}"#,
        );
        let coin_text = "contract Coin {\n    readonly fn supply(): Result<uint, uint> {\n        \
                         return ok(1);\n    }\n}\n";
        let coin = write("Coin.luc", coin_text);
        let vault_text = "import coin from .coin;\n\ncontract Vault {\n    readonly fn total(): \
                          Result<uint, uint> {\n        let s = coin.supply();\n        \
                          return s;\n    }\n}\n";
        let vault = write("Vault.luc", vault_text);
        let capabilities = json!({"workspace": {"inlayHint": {"refreshSupport": true}}});
        let init = json!({"processId": null, "rootUri": uri_of(dir.path()).unwrap(), "capabilities": capabilities});
        let mut client = Client::initialized(Path::new(NO_CLARINET), &[], init);
        client.notify("textDocument/didOpen", opened(&vault, vault_text));
        client.diagnostics(&vault, |_| true);
        let labels = |client: &mut Client| -> Vec<String> {
            hints(client, &vault, lines(0, 99))
                .into_iter()
                .map(|(.., label, _)| label)
                .collect()
        };
        assert_eq!(
            labels(&mut client),
            ["⇒ Result<uint, _>", ": Result<uint, _>"]
        );
        client.notify("textDocument/didOpen", opened(&coin, coin_text));
        client.diagnostics(&coin, |_| true);
        let refreshed = |client: &Client| {
            client
                .requests
                .iter()
                .filter(|r| r.method == "workspace/inlayHint/refresh")
                .count()
        };
        // Opening the contract analyses the project again: a refresh already.
        assert_eq!(
            labels(&mut client),
            ["⇒ Result<uint, _>", ": Result<uint, _>"]
        );
        let before = refreshed(&client);
        assert_eq!(before, 1);
        let failing = coin_text.replace(
            "return ok(1);",
            "require(false, err(2));\n        return ok(1);",
        );
        client.notify("textDocument/didChange", changed(&coin, 2, &failing));
        client.diagnostics(&vault, |_| true);
        assert_eq!(labels(&mut client), [": Result<uint, uint>"]);
        assert_eq!(refreshed(&client), before + 1);
        client.stop();
    }

    // A client that asks for the semantic tokens again when told (v0.20): a change of a module
    // analyses the contract that imports it, open, whose names may now be of another kind, a type
    // alias become a struct; the server says so, of the tokens only, as the client asks.
    #[test]
    fn a_change_of_a_module_refreshes_the_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let types = dir.path().join("Types.luc");
        let alias = "type Amount = uint;\n";
        fs::write(&types, alias).unwrap();
        let main = dir.path().join("Main.luc");
        let text = "import { Amount } from \"./Types.luc\";\n\ncontract Main {\n    \
                    readonly fn same(a: Amount): Amount {\n        return a;\n    }\n}\n";
        fs::write(&main, text).unwrap();
        let capabilities = json!({"workspace": {"semanticTokens": {"refreshSupport": true}}});
        let init = json!({"processId": null, "rootUri": uri_of(dir.path()).unwrap(), "capabilities": capabilities});
        let mut client = Client::initialized(Path::new(NO_CLARINET), &[], init);
        client.notify("textDocument/didOpen", opened(&main, text));
        assert!(client.diagnostics(&main, |_| true).is_empty());
        // The type of the token of the parameter's `Amount`.
        let amount = |client: &mut Client| -> Option<&str> {
            let found = client.request("textDocument/semanticTokens/full", document(&main));
            let data: Vec<u32> = serde_json::from_value(found["data"].clone()).unwrap();
            let rows: Vec<[u32; 5]> = data
                .chunks(5)
                .map(|c| [c[0], c[1], c[2], c[3], c[4]])
                .collect();
            let at = position(text, text.find("a: Amount").unwrap() + 3);
            (crate::semantic::tests::decoded(&rows).iter())
                .find(|t| t.0 == at.line && t.1 == at.character)
                .map(|t| semantic::TYPES[t.3 as usize])
        };
        let refreshed = |client: &Client, method: &str| {
            (client.requests.iter())
                .filter(|r| r.method == method)
                .count()
        };
        assert_eq!(amount(&mut client), Some("type"));
        let tokens = "workspace/semanticTokens/refresh";
        assert_eq!(refreshed(&client, tokens), 0);
        // The module opened, then changed: the contract, which did not change, analysed again.
        client.notify("textDocument/didOpen", opened(&types, alias));
        client.diagnostics(&types, |_| true);
        assert_eq!(amount(&mut client), Some("type"));
        let before = refreshed(&client, tokens);
        assert_eq!(before, 1);
        let changed_to = "struct Amount { value: uint }\n";
        client.notify("textDocument/didChange", changed(&types, 2, changed_to));
        client.diagnostics(&types, |_| true);
        assert_eq!(amount(&mut client), Some("struct"));
        assert_eq!(refreshed(&client, tokens), before + 1);
        assert_eq!(refreshed(&client, "workspace/inlayHint/refresh"), 0);
        client.stop();
    }

    #[test]
    fn semantic_tokens_say_what_each_name_is() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::write(&path, text).unwrap();
            path
        };
        write(
            "lucid.json",
            r#"{"contracts": [{"name": "vault", "source": "Vault.luc"}, {"name": "coin", "source": "Coin.luc"}]}"#,
        );
        write(
            "Coin.luc",
            "contract Coin {\n    readonly fn supply(): uint { return 1; }\n}\n",
        );
        let text = "import coin from .coin;\n\ncontract Vault {\n    \
                    struct Quote { amount: uint, buyer: principal }\n    type Amount = uint;\n    \
                    trait source {\n        fn price(): Result<uint, uint>;\n    }\n    \
                    const LIMIT: Amount = 10u;\n    state total: uint = 0;\n    \
                    map quotes: Map<uint, Quote>;\n\n    \
                    public fn deposit(amount: uint, feed: Trait<source>): Result<bool, uint> {\n        \
                    let doubled = amount * 2;\n        \
                    quotes[1] = { amount: doubled, buyer: tx.sender };\n        \
                    total = total + LIMIT + coin.supply();\n        \
                    stx.transfer(amount, tx.sender, contract.self)?;\n        \
                    return ok(quotes[1].is_some());\n    }\n}\n";
        let vault = write("Vault.luc", text);
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&vault, text));
        client.diagnostics(&vault, |_| true);
        let tokens = |client: &mut Client| -> Vec<(u32, u32, u32, u32, u32)> {
            let found = client.request("textDocument/semanticTokens/full", document(&vault));
            let data: Vec<u32> = serde_json::from_value(found["data"].clone()).unwrap();
            let rows: Vec<[u32; 5]> = data
                .chunks(5)
                .map(|c| [c[0], c[1], c[2], c[3], c[4]])
                .collect();
            crate::semantic::tests::decoded(&rows)
        };
        // The type and the modifiers of the token at the `nth` occurrence of `needle`.
        let kind = |all: &[(u32, u32, u32, u32, u32)], text: &str, needle: &str, nth: usize| {
            let offset = text.match_indices(needle).nth(nth).expect(needle).0;
            let at = position(text, offset);
            let found = all.iter().find(|t| t.0 == at.line && t.1 == at.character);
            found.map(|&(_, _, length, t, m)| {
                assert_eq!(length as usize, needle.len());
                let modifiers: Vec<&str> = (0..semantic::MODIFIERS.len())
                    .filter(|i| m & (1 << i) != 0)
                    .map(|i| semantic::MODIFIERS[i])
                    .collect();
                format!("{} {}", semantic::TYPES[t as usize], modifiers.join(" "))
                    .trim_end()
                    .to_owned()
            })
        };
        let all = tokens(&mut client);
        let expected = [
            ("coin", 0, Some("namespace")),
            ("Quote", 0, Some("struct declaration")),
            ("Quote", 1, Some("struct")),
            ("Amount", 0, Some("type declaration")),
            ("Amount", 1, Some("type")),
            ("source", 0, Some("interface declaration")),
            ("source", 1, Some("interface")),
            ("LIMIT", 0, Some("variable declaration readonly")),
            ("LIMIT", 1, Some("variable readonly")),
            ("total", 0, Some("variable declaration")),
            ("total", 1, Some("variable")),
            ("quotes", 1, Some("variable")),
            ("deposit", 0, Some("function declaration")),
            ("amount", 1, Some("parameter declaration")),
            ("amount", 2, Some("parameter")),
            ("doubled", 0, Some("variable declaration")),
            ("doubled", 1, Some("variable")),
            ("coin", 1, Some("namespace")),
            ("supply", 0, Some("function")),
            ("sender", 0, Some("property defaultLibrary")),
            ("transfer", 0, Some("function defaultLibrary")),
            ("is_some", 0, Some("method defaultLibrary")),
            // Left to the TextMate grammar: a root, a word of the language, a field, a type of
            // Clarity.
            ("tx", 0, None),
            ("ok", 0, None),
            ("let", 0, None),
            ("amount", 3, None),
            ("uint", 0, None),
        ];
        for (needle, nth, wanted) in expected {
            assert_eq!(
                kind(&all, text, needle, nth).as_deref(),
                wanted,
                "{needle} {nth}"
            );
        }
        // A syntax error in the function: the declarations before it still have their tokens.
        let broken = text.replace("return ok(", "return ok((");
        client.notify("textDocument/didChange", changed(&vault, 2, &broken));
        client.diagnostics(&vault, |d| !d.is_empty());
        let all = tokens(&mut client);
        assert_eq!(
            kind(&all, &broken, "LIMIT", 0).as_deref(),
            Some("variable declaration readonly")
        );
        assert_eq!(kind(&all, &broken, "deposit", 0), None);
        client.stop();
    }

    // `init { … }` in the editor (v0.18, step 18b), in a contract whose public function is named
    // `init` and called from the block: the outline gives a constructor; the keyword has a hover
    // of its own and no token of a name, as a word of the language; in the block, the call leads
    // to the function, has its hover and its token, and a binding its type; `init` is proposed
    // among the declarations of a contract that has none. Then the deployment that `init` stops
    // in Clarinet's check, at the keyword: the fake Clarinet answers as Clarinet 4.3.0 does.
    #[test]
    #[cfg(unix)]
    fn init_in_the_editor() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let report = json!({"success": false, "diagnostics": {"contracts/deployed.clar": [{
            "level": "Error",
            "message": "Runtime Error: Runtime error while interpreting \
                        ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.deployed: \
                        EarlyReturn(AssertionFailed(Response(ResponseData { committed: false, \
                        data: UInt(500) })))",
            "spans": [],
            "suggestion": null,
        }]}});
        let tool = dir.path().join("clarinet");
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) echo 'clarinet 4.3.0' ;;\n\
             new) mkdir -p \"$2/contracts\" ;;\n{GENERATE}check) echo '{report}' ;;\nesac\n"
        );
        fs::write(&tool, script).unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        let text = "contract Deployed {\n    state count: uint = 0;\n\n    init {\n        \
                    let _ = init();\n        let total = count + 10;\n        \
                    count = total;\n    }\n\n    public fn init(): Result<bool, uint> {\n        \
                    count += 1;\n        require(count < 100, err(1));\n        \
                    return ok(true);\n    }\n}\n";
        let file = dir.path().join("Deployed.luc");
        fs::write(&file, text).unwrap();
        let mut client = Client::start(dir.path(), &tool, &[]);
        client.notify("textDocument/didOpen", opened(&file, text));
        let found = client.diagnostics(&file, |_| true);
        assert!(found.is_empty(), "{found:?}");

        // The outline: `init` a constructor, its range the block, its name the keyword.
        let symbols = client.request("textDocument/documentSymbol", document(&file));
        let children = symbols[0]["children"].as_array().unwrap();
        let shown: Vec<String> = children
            .iter()
            .map(|s| format!("{} {} {}", s["kind"], s["detail"], s["name"]))
            .collect();
        assert_eq!(
            shown,
            [
                "13 \"state\" \"count\"",
                "9 \"at deployment\" \"init\"",
                "12 \"public\" \"init\""
            ]
        );
        let keyword = position(text, text.find("init {").unwrap());
        let selection: lsp::Range =
            serde_json::from_value(children[1]["selectionRange"].clone()).unwrap();
        assert_eq!((selection.start, selection.end.character), (keyword, 8));
        assert_eq!(children[1]["range"]["end"]["line"], 7);

        // The hover of the keyword, on it and at its end; the call and the declaration of the
        // function, its own.
        let hover = |client: &mut Client, needle: &str, nth: usize, shift: usize| -> String {
            let found = client.request("textDocument/hover", at(&file, text, needle, nth, shift));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        let said = "```lucid\ninit { … }\n```\n\nRuns once, when the contract is deployed, after \
                    every declaration; its exits stop the deployment.\n\n[Code run at \
                    deployment](https://github.com/bertho-zero/lucid/blob/main/docs/\
                    contracts.md#code-run-at-deployment)";
        assert_eq!(hover(&mut client, "init {", 0, 0), said);
        assert_eq!(hover(&mut client, "init {", 0, 4), said);
        assert!(include_str!("../docs/contracts.md")
            .lines()
            .any(|l| l == "## Code run at deployment"));
        let function = "```lucid\npublic fn init(): Result<bool, uint>\n```\n\nErrors:\n\n\
                        - errors that no constant names";
        assert_eq!(hover(&mut client, "init()", 0, 1), function);
        assert_eq!(hover(&mut client, "init()", 1, 1), function);

        // The call leads to the function; the keyword, nowhere.
        let definition = |client: &mut Client, needle: &str, nth: usize| {
            client.request("textDocument/definition", at(&file, text, needle, nth, 1))
        };
        let leads = definition(&mut client, "init()", 0);
        assert_eq!(place(&leads), ("Deployed.luc".to_owned(), 10, 15));
        assert_eq!(definition(&mut client, "init {", 0), Value::Null);

        // The type of a binding of the block.
        let found = hints(&mut client, &file, lines(0, 15));
        assert_eq!(
            found,
            [(5, 17, ": uint".to_owned(), String::new())],
            "{found:?}"
        );

        // Tokens: none on the keyword, left to the grammar; the function where it is named.
        let found = client.request("textDocument/semanticTokens/full", document(&file));
        let data: Vec<u32> = serde_json::from_value(found["data"].clone()).unwrap();
        let rows: Vec<[u32; 5]> = data
            .chunks(5)
            .map(|c| [c[0], c[1], c[2], c[3], c[4]])
            .collect();
        let tokens = crate::semantic::tests::decoded(&rows);
        let token = |nth: usize| {
            let at = position(text, text.match_indices("init").nth(nth).unwrap().0);
            tokens
                .iter()
                .find(|t| t.0 == at.line && t.1 == at.character)
                .map(|&(_, _, length, t, m)| (length, semantic::TYPES[t as usize], m))
        };
        assert_eq!(token(0), None);
        assert_eq!(token(1), Some((4, "function", 0)));
        assert_eq!(token(2), Some((4, "function", 1)));

        // `init` among the declarations of a contract that has none, a keyword; not again.
        let complete = |client: &mut Client, text: &str| -> Vec<(String, u64)> {
            let found = client.request(
                "textDocument/completion",
                at(&file, text, "    state", 0, 4),
            );
            let items = found.as_array().cloned().unwrap_or_default();
            items
                .iter()
                .filter(|i| i["label"] == "init")
                .map(|i| {
                    (
                        i["detail"].as_str().unwrap().to_owned(),
                        i["kind"].as_u64().unwrap(),
                    )
                })
                .collect()
        };
        assert_eq!(
            complete(&mut client, text),
            [("public fn init(): Result<bool, uint>".to_owned(), 3)]
        );
        let without = text.replace(
            "    init {\n        let _ = init();\n        let total = count + 10;\n        \
             count = total;\n    }\n\n",
            "",
        );
        client.notify("textDocument/didChange", changed(&file, 2, &without));
        client.diagnostics(&file, |_| true);
        assert_eq!(
            complete(&mut client, &without),
            [
                ("public fn init(): Result<bool, uint>".to_owned(), 3),
                ("init { … }: the code run at deployment".to_owned(), 14)
            ]
        );

        // Saved, the deployment that `init` stops in Clarinet's check, at the keyword.
        client.notify("textDocument/didChange", changed(&file, 3, text));
        client.diagnostics(&file, |_| true);
        client.notify("textDocument/didSave", document(&file));
        let found = client.diagnostics(&file, |d| d.iter().any(|d| code(d) == "clarinet"));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].message,
            "the deployment stops in the chain of the check: `init`, run by \
             ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM, exits with err(500u)"
        );
        assert_eq!(
            (found[0].range.start, found[0].range.end.character),
            (keyword, 8)
        );
        client.stop();
    }

    // A test file (v0.20): in the scope of its project, its errors in it; the hover of its words,
    // of a property and of a name of its contract; the go to definition into the contract; its
    // outline; its tokens.
    #[test]
    fn a_test_file_in_the_editor() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("lucid.json"),
            r#"{"contracts": [{"name": "vault", "source": "Vault.luc", "tests": ["Vault.test.luc"]}]}"#,
        )
        .unwrap();
        let contract = "contract Vault {\n    state total: uint = 0;\n\n    public fn deposit(amount: uint): Result<bool, uint> {\n        total += amount;\n        require(total < 1000, err(1));\n        return ok(true);\n    }\n}\n";
        fs::write(dir.path().join("Vault.luc"), contract).unwrap();
        let file = dir.path().join("Vault.test.luc");
        let wrong =
            "test Vault {\n    property adds(amount: uint) {\n        assert(total);\n    }\n}\n";
        fs::write(&file, wrong).unwrap();
        let mut client = Client::start(dir.path(), Path::new(NO_CLARINET), &[]);
        client.notify("textDocument/didOpen", opened(&file, wrong));
        let found = client.diagnostics(&file, |d| !d.is_empty());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].message,
            "the condition of `assert` expects a bool, found uint; compare explicitly, for \
             example `x > 0u`"
        );
        assert_eq!(found[0].range.start, lsp::Position::new(2, 15));
        let text = "test Vault {\n    /// A deposit adds its amount.\n    property adds(amount: uint) {\n        let before = total;\n        deposit(amount)?;\n        assert(total == before + amount);\n    }\n\n    invariant bounded {\n        called(deposit) == 0 || total < 1000\n    }\n}\n";
        client.notify("textDocument/didChange", changed(&file, 2, text));
        let found = client.diagnostics(&file, |_| true);
        assert!(found.is_empty(), "{found:?}");
        let hover = |client: &mut Client, needle: &str, shift: usize| -> String {
            let found = client.request("textDocument/hover", at(&file, text, needle, 0, shift));
            found["contents"]["value"].as_str().unwrap_or("").to_owned()
        };
        assert!(hover(&mut client, "assert(", 1).starts_with("```lucid\nassert(c);\n```\n\nFails"));
        assert!(hover(&mut client, "called(", 1).starts_with("```lucid\ncalled(f): uint\n```"));
        assert_eq!(
            hover(&mut client, "adds(", 1),
            "```lucid\nproperty adds\n```\n\nA deposit adds its amount."
        );
        assert_eq!(
            hover(&mut client, "deposit(amount)", 1),
            "```lucid\npublic fn deposit(amount: uint): Result<bool, uint>\n```\n\nErrors:\n\n- errors that no constant names"
        );
        assert_eq!(
            hover(&mut client, "amount)?", 1),
            "```lucid\n(parameter) amount: uint\n```"
        );
        // The function of the contract, in its file.
        let leads = client.request(
            "textDocument/definition",
            at(&file, text, "deposit(amount)", 0, 1),
        );
        assert_eq!(place(&leads), ("Vault.luc".to_owned(), 4, 15));
        let symbols = client.request("textDocument/documentSymbol", document(&file));
        assert_eq!(symbols[0]["name"], "Vault");
        assert_eq!(symbols[0]["kind"], 2);
        let children: Vec<String> = (symbols[0]["children"].as_array().unwrap().iter())
            .map(|s| format!("{} {}", s["kind"], s["name"]))
            .collect();
        assert_eq!(children, ["12 \"adds\"", "12 \"bounded\""]);
        let found = client.request("textDocument/semanticTokens/full", document(&file));
        let data: Vec<u32> = serde_json::from_value(found["data"].clone()).unwrap();
        let rows: Vec<[u32; 5]> = data
            .chunks(5)
            .map(|c| [c[0], c[1], c[2], c[3], c[4]])
            .collect();
        let tokens = crate::semantic::tests::decoded(&rows);
        let token = |needle: &str| {
            let at = position(text, text.find(needle).unwrap());
            tokens
                .iter()
                .find(|t| t.0 == at.line && t.1 == at.character)
                .map(|&(_, _, length, t, m)| (length, semantic::TYPES[t as usize], m))
        };
        assert_eq!(token("adds("), Some((4, "function", 1)));
        assert_eq!(token("called("), Some((6, "function", 4)));
        assert_eq!(token("deposit(amount)"), Some((7, "function", 0)));
        assert_eq!(token("total =="), Some((5, "variable", 0)));
        client.stop();
    }
}
