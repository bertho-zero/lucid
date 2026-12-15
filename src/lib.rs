// The compiler of Lucid. The feature `cli`, on by default, adds the command line (`main`), Clarinet
// (`validate`), the build of a project on disk, the language server and the network; without it,
// the library is the stages of Lucid, the manifest of a project (`manifest`), what `deps add`,
// `verify` and `abi diff` decide (`fetch`, `verify`), the core of `import` (v0.17), what Clarinet
// reports, read and placed (`clarinet`), the formatter (`fmt`, but its command), the hover and the
// completion (`ide`): the playground's WebAssembly.
#![cfg_attr(not(feature = "cli"), allow(dead_code, unused_imports))]
mod analysis;
mod ast;
mod clarinet;
mod clarity;
mod complete;
#[cfg(feature = "cli")]
mod deps;
mod diagnostics;
mod docs;
mod exits;
mod fetch;
#[cfg(feature = "cli")]
mod fix;
mod fmt;
mod ide;
mod import;
mod index;
mod lexer;
mod lint;
mod lower;
#[cfg(feature = "cli")]
mod lsp;
mod manifest;
pub mod manual;
#[cfg(feature = "cli")]
mod mcp;
mod modules;
mod names;
mod new;
mod parser;
pub mod playground;
#[cfg(feature = "cli")]
mod project;
mod recursion;
mod reference;
#[cfg(feature = "cli")]
mod runner;
#[cfg(feature = "cli")]
mod semantic;
mod tools;
mod typer;
mod types;
#[cfg(feature = "cli")]
mod validate;
mod value;
mod verify;
use diagnostics::{Diagnostic, Failure, Severity, Stage};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

const HELP: &str = "Lucid → Clarity

Usage: lucidc INPUT.luc [OPTIONS]
       lucidc new NAME [--template token|nft|marketplace|dao]
       lucidc build [--manifest lucid.json] [--epoch 4.1] [--clarinet PATH] [--deny-warnings]
                    [--message-format human|json]
       lucidc check [INPUT.luc] [OPTIONS]
       lucidc doc [INPUT.luc] [OPTIONS]
       lucidc docs search QUERY… | lucidc docs read [ID] | lucidc docs export
       lucidc fmt [FILE.luc… | FOLDER… | -] [--check] [--exclude PATH]… [--manifest lucid.json]
       lucidc lsp
       lucidc mcp [--instructions]
       lucidc deps add ADDRESS.name [--api URL] | lucidc deps check [--api URL]
       lucidc verify ADDRESS.name [--contract NAME] [--api URL] [--manifest lucid.json]
                     [--message-format human|json]
       lucidc abi diff OLD NEW [--manifest lucid.json] [--api URL] [--message-format human|json]
       lucidc import ADDRESS.name | FILE.clar [--out DIR | --into lucid.json] [--keep-names]
                     [--allow-abi-change] [--message-format human|json]
       lucidc import ADDRESS.name… --into lucid.json [OPTIONS]
       lucidc own ADDRESS.name… [--manifest lucid.json] [--message-format human|json]
       lucidc test [--manifest lucid.json] [--runs N] [--seed N] [--bail] [--regr] [--rv PATH]
                   [--clarinet PATH] [--message-format human|json]
       lucidc --help | --version

Compiles one contract, has Clarinet validate the Clarity produced, then writes it.
`lucidc new` writes a project to start from: see `lucidc new --help`.
`lucidc build` compiles the contracts of a project: see `lucidc build --help`.
`lucidc check` compiles and validates a contract or a project, and writes nothing, but the
exact fixes of its diagnostics with --fix: see `lucidc check --help`.
`lucidc doc` writes the reference of a contract or of a project, its functions and its
errors: see `lucidc doc --help`.
`lucidc docs` searches and reads the documentation of Lucid itself, which the compiler holds
for its version: see `lucidc docs --help`.
`lucidc fmt` formats Lucid sources: see `lucidc fmt --help`.
`lucidc lsp` runs the language server, for an editor: see `lucidc lsp --help`.
`lucidc mcp` runs the server of the Model Context Protocol, for an agent: see `lucidc mcp
--help`.
`lucidc deps add` fetches a deployed contract into the dependencies of a project, and
`lucidc deps check` compares them with the network: see `lucidc deps --help`.
`lucidc verify` compares a deployed contract with the Clarity that the project compiles:
see `lucidc verify --help`.
`lucidc abi diff` compares two interfaces of a contract, deployed, in a file or in Lucid,
and says whether the changes break its callers: see `lucidc abi --help`.
`lucidc import` writes a Lucid project from a Clarity contract, deployed or in a file, or
converts it into a project: see `lucidc import --help`.
`lucidc own` makes a copy of contracts that a project holds in Lucid at their ids its
own, deployed from its address: see `lucidc own --help`.
`lucidc test` runs the properties and the invariants of a project's test files with
Rendezvous: see `lucidc test --help`.

Options:
  -o, --output OUTPUT.clar  write the checked contract to this file; without -o, it is
                            written to standard output
  --contract-name NAME      the deployment name; without it, the name of the contract
                            block converted to kebab-case: `contract ClarityCoin` deploys
                            as clarity-coin
  --dep NAME=LOCAL.clar     a dependency, NAME being a local name or ADDRESS.name; can be
                            repeated. A .json file beside the .clar gives the epoch and
                            the Clarity version of an already deployed dependency, for
                            example {\"epoch\":\"Epoch24\",\"clarity_version\":\"Clarity2\"}. It
                            is required for ADDRESS.name, optional for a local name
                            (default: the target). The contract's interface, as Clarinet
                            writes it, gives them too, and types its results
  --dep NAME=FILE.luc       a contract written in Lucid that the input calls, compiled and
                            validated with it under the local name NAME; only the input
                            is written
  --epoch 4.1               the target: epoch 4.1 (Clarity 7), the only accepted value
  --clarinet PATH           the Clarinet 4.3.0 binary; without it, the CLARINET variable,
                            then clarinet in the PATH
  --deny-warnings           turn warnings into errors
  --check                   write nothing, and fail if the file of -o differs from the
                            Clarity compiled now, or is missing
  --doc-comments MODE       what the Clarity holds of the `///` doc comments: none (the
                            default), summary (the first paragraph of each published
                            declaration) or full; in a project, `\"doc_comments\"` in
                            lucid.json
  --message-format FORMAT   human (the default), or json: each diagnostic as one JSON
                            object per line, on standard error
  -h, --help                print this help
  -V, --version             print the version

Warnings are written to standard error without stopping the compilation;
--deny-warnings turns them into errors. `@allow(name)` before a statement, a function, an
import or `contract` silences one; `\"allow\": [\"name\"]` in lucid.json, in a whole project.
The lints that Clarinet reports on the Clarity produced are warnings named `clarinet:<lint>`.
Errors are written `file:line:column: error: message`, or `lucidc: error: message` when
they have no position in a source; `--message-format json` gives each one with its range,
its severity and the name of a warning.";
const CHECK_HELP: &str =
    "Usage: lucidc check [--manifest lucid.json] [--epoch 4.1] [--clarinet PATH]
                    [--deny-warnings] [--fix] [--message-format human|json]
       lucidc check INPUT.luc [--contract-name NAME] [--dep NAME=PATH]… [--doc-comments MODE]
                    [--epoch 4.1] [--clarinet PATH] [--deny-warnings] [--fix]
                    [--message-format human|json]

Compiles and validates, Clarinet included, and, without --fix, writes nothing: no Clarity,
no generation in build/, no file of `out_dir`, nothing on standard output. It reports the
same errors and warnings, with the same exit status, as the command that would write:
without INPUT.luc, `lucidc build` on the project of lucid.json (its pin, `allow`,
`deny_warnings`, `doc_comments` and dependencies); with INPUT.luc, `lucidc INPUT.luc` with
the same options. For an editor, on each save; `lucidc build --check` compares the
published Clarity instead.

INPUT.luc without `contract`, a module, is checked alone: read as a build reads it, its
functions type-checked against the types that they declare, with their warnings and those of
its doc comments. Clarinet validates each function in the contracts that copy it.

--fix first writes in the sources the suggestions of the diagnostics that are exact: a
reference written under the Clarity name of a declaration takes its Lucid name, `total`
becoming `amount` for `@name(\"total\") state amount`. A name that is only close to one
declared is left to you, and no declaration is renamed: what a contract publishes keeps its
name. Only the Lucid sources of the project are edited, out of deps/, or INPUT.luc alone;
never a file that does not parse, nor edits that overlap. Each file edited is listed on
standard output, as one JSON object with --message-format json; then the check reports
what remains, with its exit status.

Options: those of `lucidc build`, but --check; with INPUT.luc, those of `lucidc INPUT.luc`,
but -o and --check (see `lucidc --help` and `lucidc build --help`).";
const DOC_HELP: &str = "Usage: lucidc doc [--manifest lucid.json] [--contract NAME] [-o FILE]
                  [--message-format human|json]
       lucidc doc INPUT.luc [--contract-name NAME] [--dep NAME=PATH]… [-o FILE]
                  [--message-format human|json]

Writes the reference of the contracts of the project of lucid.json, or of the contract
given: for each one, its doc comment, its public and read-only functions with their
signatures in Lucid and in Clarity, their parameters and the errors that each returns, the
catalogue of its errors by value, its constants, variables, maps and tokens, the traits it
defines and the types its signatures name. The contracts are compiled as `lucidc check`
compiles them, Clarinet apart, and their errors are reported as it reports them; their
warnings are written to standard error. INPUT.luc without `contract`, a module: its
functions with their signatures and doc comments, and its constants, once checked as
`lucidc check` checks it. `lucidc docs` searches the documentation of Lucid
itself instead.

Options:
  --manifest PATH       the manifest of the project (default: lucid.json)
  --contract NAME       only the contract of the manifest deployed as NAME
  -o, --output FILE     write the reference to FILE; without -o, it is written to
                        standard output
  --contract-name NAME  with INPUT.luc, as for `lucidc INPUT.luc`
  --dep NAME=PATH       with INPUT.luc, as for `lucidc INPUT.luc`; can be repeated
  --message-format FORMAT
                        human (the default): the reference in Markdown; or json: the
                        reference as one JSON object on standard output, and each
                        diagnostic as one JSON object per line on standard error
  -h, --help            print this help";
#[cfg(feature = "cli")]
pub fn main() -> ExitCode {
    match run() {
        Ok(status) => status,
        Err(failure) => {
            diagnostics::print(&failure.0);
            ExitCode::FAILURE
        }
    }
}
// The only generation target. `--epoch` and the manifest field stay: the next version of
// Clarity will be a second accepted value.
const EPOCH: &str = "4.1";
fn clarity_version(epoch: &str) -> Result<u8, String> {
    match epoch {
        EPOCH => Ok(7),
        "4.0" => Err(
            "epoch 4.0 (Clarity 6) is retired: since v0.8, Lucid generates only Clarity 7 \
             (epoch 4.1); remove `--epoch 4.0` or the `epoch` field of the manifest, or \
             give 4.1"
                .into(),
        ),
        _ => Err(format!(
            "unsupported epoch `{epoch}`: the only target is 4.1 (Clarity 7)"
        )),
    }
}
fn clarinet_tool() -> PathBuf {
    env::var_os("CLARINET")
        .map(PathBuf::from)
        .unwrap_or_else(|| "clarinet".into())
}
// Whether `tool` is Clarinet 4.3.0, which runs: what the commands that use Clarinet when they find
// it ask (`lucidc import`, the server of the Model Context Protocol).
#[cfg(feature = "cli")]
fn clarinet_found(tool: &Path) -> bool {
    std::process::Command::new(tool)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .output()
        .is_ok_and(|o| {
            o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "clarinet 4.3.0"
        })
}
// An error of a stage at a position of a source: `file:line:column: error: message`. Its range
// is the token at that position.
fn diagnostic(stage: Stage, path: &Path, src: &str, at: usize, message: &str) -> Failure {
    let end = lexer::Lexer::token_end(src, at);
    Diagnostic::at(path, src, (at, end), Severity::Error, stage, message).into()
}
// An error that points at a name or an expression of a source, from its start to its end.
fn diagnostic_on(
    stage: Stage,
    path: &Path,
    src: &str,
    x: &impl ast::Spanned,
    message: &str,
) -> Failure {
    Diagnostic::at(path, src, x.span(), Severity::Error, stage, message).into()
}
// An error of the parser or of the lowering, at its range, or at the token where it starts; an
// error of names (v0.14) of the stage `names`, with its suggestion and the declaration it names.
fn failure(stage: Stage, path: &Path, src: &str, e: &ast::Error) -> Failure {
    let stage = if e.names().is_some() {
        Stage::Names
    } else {
        stage
    };
    let mut d = match e.end {
        Some(end) => Diagnostic::at(path, src, (e.at, end), Severity::Error, stage, &e.message),
        None => diagnostic(stage, path, src, e.at, &e.message).0.remove(0),
    };
    d.code = e.code();
    if let Some(names) = e.names() {
        d.replacement = names.replacement.clone();
        d.exact = names.exact;
        if let Some((at, end, what)) = &names.related {
            d.related.push((
                diagnostics::Location::new(path, src, *at, *end),
                what.clone(),
            ));
        }
    }
    d.into()
}
// The syntax errors of a source (`Parser::parse_all`), each at its range.
fn syntax(path: &Path, src: &str, errors: &[ast::Error]) -> Failure {
    Failure(
        errors
            .iter()
            .flat_map(|e| failure(Stage::Syntax, path, src, e).0)
            .collect(),
    )
}
// The sources of a build, each read even when another fails, so that each one shows its own
// errors (v0.14): the parsed sources, or every diagnostic, a module imported by two of them
// reported once.
fn gathered(loaded: Vec<Result<Parsed, Failure>>) -> Result<Vec<Parsed>, Failure> {
    let mut parsed = vec![];
    let mut diagnostics: Vec<Diagnostic> = vec![];
    for result in loaded {
        match result {
            Ok(p) => parsed.push(p),
            Err(Failure(found)) => {
                for d in found {
                    if !diagnostics.contains(&d) {
                        diagnostics.push(d);
                    }
                }
            }
        }
    }
    if diagnostics.is_empty() {
        Ok(parsed)
    } else {
        Err(Failure(diagnostics))
    }
}
// A published file compared with the Clarity compiled from `source` (`--check`): `None` when its
// bytes are those; otherwise an error at its first difference, underlined to the end of that
// line, or without a position when the file is missing.
fn published(path: &Path, compiled: &str, source: &Path) -> Option<Diagnostic> {
    let bytes = match fs::read(path) {
        Ok(bytes) if bytes == compiled.as_bytes() => return None,
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Some(Diagnostic::error(
                Stage::Check,
                format!(
                    "{}: missing; it is the Clarity compiled from {}",
                    path.display(),
                    source.display()
                ),
            ))
        }
        Err(e) => {
            return Some(Diagnostic::error(
                Stage::Check,
                format!("{}: {e}", path.display()),
            ))
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut at = text
        .bytes()
        .zip(compiled.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    Some(Diagnostic::at(
        path,
        &text,
        (at, end),
        Severity::Error,
        Stage::Check,
        format!(
            "differs from the Clarity compiled from {}",
            source.display()
        ),
    ))
}
// A parsed source. Every contract of a build is parsed before any is lowered: a call to
// another contract is resolved against the real names that contract exposes.
struct Parsed {
    name: String,
    path: PathBuf,
    source: String,
    module: ast::Module,
    // Its entry in the `contracts` of the manifest that lists it (manifest.rs, `read`), where an
    // error of its deployment name stands; `None` on the command line.
    entry: Option<usize>,
    // The contract merged with its test files (v0.20, modules.rs `tested`), when the manifest
    // gives it some.
    tested: Option<ast::Module>,
}
impl Parsed {
    // Without an explicit deployment name, `contract ClarityCoin` deploys as `clarity-coin`.
    // `setup`: where the path comes from, the command line or the manifest.
    fn load(
        path: PathBuf,
        name: Option<String>,
        modules: &mut modules::Modules,
        setup: Stage,
    ) -> Result<Self, Failure> {
        let source = modules
            .sources
            .read(&path)
            .map_err(|e| setup.fail(format!("{}: {e}", path.display())))?;
        let module = modules.contract(&path, &source)?;
        // A name of the contract whose deployment name is too long, refused at the name.
        let name = match name {
            Some(name) => name,
            None => {
                let label = &module.name;
                let name = names::label(&label.text);
                if let Some(why) = names::name_problem(&name) {
                    let given = match setup {
                        Stage::Cli => "--contract-name",
                        _ => "`name` in lucid.json",
                    };
                    return Err(Diagnostic::at(
                        &path,
                        &source,
                        (label.at, label.at + label.text.len()),
                        Severity::Error,
                        Stage::Names,
                        format!(
                            "contract `{}` deploys as `{name}`, an invalid deployment name: \
                             {why}; shorten its name, or give the deployment name with {given}",
                            label.text
                        ),
                    )
                    .into());
                }
                name
            }
        };
        Ok(Self {
            name,
            path,
            source,
            module,
            entry: None,
            tested: None,
        })
    }
}
struct Contract {
    name: String,
    path: PathBuf,
    source: String,
    built: lower::Output,
    // The interface of the contract as the type checker infers it.
    interface: serde_json::Value,
    // The warnings of the contract: those of Lucid, then, once Clarinet has validated it, the
    // lints of Clarinet that Lucid relays.
    warnings: Vec<typer::Diagnostic>,
    module: ast::Module,
    // The warnings of its test files, each in its file, and the interface of its simnet copy
    // (v0.20).
    test_warnings: Vec<Diagnostic>,
    simnet_interface: Option<serde_json::Value>,
}
// Adds to each contract the lints that Clarinet reports on its Clarity (lint.rs, `relay`).
fn relay(
    contracts: &mut [Contract],
    lints: &std::collections::BTreeMap<String, Vec<lint::Relayed>>,
) {
    for c in contracts {
        let found = lints.get(&c.name).map_or(&[][..], Vec::as_slice);
        c.warnings
            .extend(lint::relay(&c.module, &c.built.program, &c.name, found));
        c.warnings.sort_by_key(|d| (d.at, d.end));
    }
}
// The warnings that a compilation reports: those of `libraries`, the files without `contract`
// that the contracts import, then those of `contracts`.
fn warnings_of(contracts: &[Contract], libraries: &[Diagnostic]) -> Vec<Diagnostic> {
    let all: Vec<Diagnostic> = libraries
        .iter()
        .cloned()
        .chain(contracts.iter().flat_map(|c| {
            let own = c.warnings.iter().map(|d| placed(&c.path, &c.module, d));
            own.chain(c.test_warnings.iter().cloned())
        }))
        .collect();
    once(all)
}
// The diagnostics, each once: the copies of a function of a library in two contracts (v0.23)
// give the same diagnostic in the library.
fn once(diagnostics: impl IntoIterator<Item = Diagnostic>) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = vec![];
    for d in diagnostics {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}
// Writes the warnings on the error output, once Clarinet has validated the contracts:
// a warning is about a program that compiles. They only stop the build, before anything
// is written, when `deny` is set (`--deny-warnings`, or `deny_warnings` in the manifest).
// `libraries`: the warnings of the files without `contract` that the contracts import.
fn report_warnings(
    contracts: &[Contract],
    libraries: &[Diagnostic],
    deny: bool,
) -> Result<(), Failure> {
    let mut all = warnings_of(contracts, libraries);
    if all.is_empty() {
        return Ok(());
    }
    if !deny {
        diagnostics::print(&all);
        return Ok(());
    }
    all.push(deny_refusal(all.len()));
    Err(Failure(all))
}
// The refusal of `--deny-warnings`, or of `deny_warnings` in the manifest, after `count`
// warnings: for the command line and the playground (playground.rs, `build`).
fn deny_refusal(count: usize) -> Diagnostic {
    Diagnostic::error(
        Stage::Lint,
        format!(
            "compilation refused: {count} warning{s} with --deny-warnings; fix {them}, or silence \
             an intended warning with `@allow(name)`",
            s = if count > 1 { "s" } else { "" },
            them = if count > 1 { "them" } else { "it" }
        ),
    )
}
// A build refused by Clarinet: its errors, then the warnings of Lucid (v0.14), as
// `report_warnings` writes them, never refused by `--deny-warnings`; the lints of Clarinet are
// known only once it has validated the contracts.
fn with_warnings(failure: Failure, contracts: &[Contract], libraries: &[Diagnostic]) -> Failure {
    let warnings = contracts.iter().flat_map(|c| {
        let own = c.warnings.iter().map(|d| placed(&c.path, &c.module, d));
        own.chain(c.test_warnings.iter().cloned())
    });
    Failure(once(
        failure
            .0
            .into_iter()
            .chain(libraries.iter().cloned())
            .chain(warnings),
    ))
}
// A type error or a warning of a contract, at its range: in the contract, or in the library whose
// function it copies (v0.23), where the copy of that function stands.
fn placed(path: &Path, module: &ast::Module, d: &typer::Diagnostic) -> Diagnostic {
    let d = located(path, &module.source, d);
    analysis::relocated(d, path, &module.segments)
}
// A type error or a warning of a source, at its range. A warning is introduced by
// `warning[name]` instead of `error`. The only errors kept as a `typer::Diagnostic` are those of
// the type checker; a warning is Lucid's, or a lint of Clarinet.
fn located(path: &Path, src: &str, d: &typer::Diagnostic) -> Diagnostic {
    let stage = match d.severity {
        Severity::Error => Stage::Types,
        Severity::Warning(name) => Stage::of_warning(name),
    };
    Diagnostic {
        code: d.code,
        ..Diagnostic::at(
            path,
            src,
            (d.at, d.end),
            d.severity,
            stage,
            d.message.clone(),
        )
    }
}
// Checks the types of every contract. A contract that calls another one of the project
// needs its signatures: that one is checked first.
fn check_types(parsed: &[Parsed], known: &mut names::Externals) -> Vec<typer::Typed> {
    fn visit(
        i: usize,
        parsed: &[Parsed],
        known: &mut names::Externals,
        done: &mut Vec<Option<typer::Typed>>,
        open: &mut Vec<usize>,
    ) {
        if done[i].is_some() || open.contains(&i) {
            return;
        }
        open.push(i);
        loop {
            let typed = typer::check(&parsed[i].module, Some(known));
            let wanted: Vec<usize> = typed
                .missing
                .iter()
                .filter_map(|name| parsed.iter().position(|p| &p.name == name))
                .filter(|j| done[*j].is_none() && !open.contains(j))
                .collect();
            if wanted.is_empty() {
                if let Some(Some(interface)) = known.contracts.get_mut(&parsed[i].name) {
                    interface.signatures = typed.signatures.clone();
                    interface.ready = true;
                }
                done[i] = Some(typed);
                break;
            }
            for j in wanted {
                visit(j, parsed, known, done, open);
            }
        }
        open.pop();
    }
    let mut done: Vec<Option<typer::Typed>> = parsed.iter().map(|_| None).collect();
    for i in 0..parsed.len() {
        visit(i, parsed, known, &mut done, &mut vec![]);
    }
    done.into_iter().map(Option::unwrap).collect()
}
// `LUCID_TYPER=off` keeps the checker silent, for the tests that verify that Clarinet
// refuses what it refuses. The types still guide the lowering.
fn typer_reports() -> bool {
    env::var_os("LUCID_TYPER").is_none_or(|v| v != "off")
}
// `LUCID_ORACLE=DIRECTORY`: every validated build leaves there its Clarinet workspace and
// the interfaces the checker inferred, for tests/oracle.mjs to compare them with the ones
// Clarinet gives.
#[cfg(feature = "cli")]
fn record_for_oracle(checked: &Path, contracts: &[Contract]) -> Result<(), String> {
    let Some(root) = env::var_os("LUCID_ORACLE") else {
        return Ok(());
    };
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let run = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(&root)
        .map_err(|e| e.to_string())?
        .keep();
    project::copy_workspace(checked, &run)?;
    let interfaces: Vec<serde_json::Value> = contracts
        .iter()
        .map(|c| {
            serde_json::json!({
                "name": c.name,
                "source": fs::canonicalize(&c.path).unwrap_or(c.path.clone()),
                "text": c.source,
                "interface": c.simnet_interface.as_ref().unwrap_or(&c.interface),
                // The functions too deep for the simnet (`deep-nesting`), which cannot deploy
                // the workspace: tests/oracle.mjs accepts that refusal for them only.
                "deep": c.built.deep.iter().map(|d| d.function.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    fs::write(
        run.join("lucid-interfaces.json"),
        serde_json::Value::Array(interfaces).to_string(),
    )
    .map_err(|e| e.to_string())
}
// Lowers the contracts of one build against each other and against the dependencies
// (analysis.rs), the sources read through `modules`. A dependency that cannot be read is reported
// by the validation, with its path. `manifest`: the setup of the manifest that names the
// contracts and the dependencies, or `None` on the command line. When a contract is refused, the
// build fails with every error, then the warnings (v0.14): those of the files without `contract`
// that the contracts import, and those of the first `reported` contracts (the input of
// `lucidc FILE.luc`, every contract of a project), as `report_warnings` writes them.
fn compile(
    parsed: Vec<Parsed>,
    deps: &[(String, PathBuf)],
    version: u8,
    manifest: Option<&manifest::Setup>,
    modules: &modules::Modules,
    reported: usize,
) -> Result<Vec<Contract>, Failure> {
    let analysed = analysis::analyse(parsed, &[], deps, version, manifest, &modules.sources)?;
    analysis::outcome(analysed, &modules.warnings, reported)
}
// The options that take a value, on `lucidc` and `lucidc build`: what follows them is a value.
const VALUED: &[&str] = &[
    "-o",
    "--output",
    "--contract-name",
    "--epoch",
    "--clarinet",
    "--dep",
    "--manifest",
    "--message-format",
    "--doc-comments",
    "--rv",
    "--runs",
    "--seed",
    "--limit",
    "--scope",
    "--offset",
];
// `--message-format`, read before any other argument, so that every diagnostic of the run, an
// error of the command line included, is written in that format.
fn message_format(args: &[String]) -> Result<(), Failure> {
    let mut i = 0;
    // `--` ends the options: what follows is a word (`lucidc docs search -- --help`).
    while i < args.len() && args[i] != "--" {
        if args[i] == "--message-format" {
            let value = args
                .get(i + 1)
                .ok_or_else(|| Stage::Cli.fail("expected a value for --message-format"))?;
            diagnostics::set_format(
                diagnostics::Format::parse(value).map_err(|e| Stage::Cli.fail(e))?,
            );
        }
        i += if VALUED.contains(&args[i].as_str()) {
            2
        } else {
            1
        };
    }
    Ok(())
}
// The exit status of a command that succeeds: 0, but for `lucidc verify` (v0.17) and `lucidc abi
// diff` (v0.21), whose verdict is their status.
#[cfg(feature = "cli")]
fn run() -> std::result::Result<ExitCode, Failure> {
    let args: Vec<String> = env::args().skip(1).collect();
    message_format(&args)?;
    let mut args = args.into_iter().peekable();
    let done = |result: std::result::Result<(), Failure>| result.map(|()| ExitCode::SUCCESS);
    if args.next_if(|a| a == "build").is_some() {
        return done(project::build(args, project::Command::Build));
    }
    if args.next_if(|a| a == "check").is_some() {
        return done(check(args.collect()));
    }
    if args.next_if(|a| a == "doc").is_some() {
        return done(doc(args));
    }
    if args.next_if(|a| a == "docs").is_some() {
        return done(manual::cli::run(args));
    }
    if args.next_if(|a| a == "fmt").is_some() {
        return done(fmt::cli::run(args));
    }
    if args.next_if(|a| a == "lsp").is_some() {
        return done(lsp::serve(args));
    }
    if args.next_if(|a| a == "mcp").is_some() {
        return done(mcp::serve(args));
    }
    if args.next_if(|a| a == "deps").is_some() {
        return done(deps::run(args));
    }
    if args.next_if(|a| a == "verify").is_some() {
        return deps::verify(args).map(ExitCode::from);
    }
    if args.next_if(|a| a == "abi").is_some() {
        return deps::abi(args).map(ExitCode::from);
    }
    if args.next_if(|a| a == "new").is_some() {
        return done(new::run(args));
    }
    if args.next_if(|a| a == "import").is_some() {
        return done(import::cli::run(args));
    }
    if args.next_if(|a| a == "own").is_some() {
        return done(import::cli::own(args));
    }
    if args.next_if(|a| a == "test").is_some() {
        return done(runner::run(args));
    }
    done(compile_file(args, Output::Write))
}
// What `lucidc INPUT.luc` does with the contract once validated: it writes its Clarity, to `-o`
// or to standard output; `lucidc check INPUT.luc` (v0.14) writes nothing.
#[derive(Clone, Copy, PartialEq)]
enum Output {
    Write,
    Nothing,
}
// `lucidc check` (v0.14): the project of lucid.json, or the contract given, compiled and
// validated as `lucidc build` and `lucidc INPUT.luc` do it, nothing written.
// With `--fix` (v0.23, step 23e), the exact edits that its diagnostics carry are written in the
// sources first (fix.rs), then the check reports what remains.
#[cfg(feature = "cli")]
fn check(args: Vec<String>) -> std::result::Result<(), Failure> {
    let mut input = false;
    let mut fix = false;
    let mut rest = vec![];
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "-h" || arg == "--help" {
            println!("{CHECK_HELP}");
            return Ok(());
        }
        let step = if VALUED.contains(&arg) { 2 } else { 1 };
        if arg == "--fix" {
            fix = true;
        } else {
            input |= !arg.starts_with('-');
            rest.extend(args[i..(i + step).min(args.len())].iter().cloned());
        }
        i += step;
    }
    if input {
        let Some(options) = file_options(rest.into_iter(), Output::Nothing)? else {
            return Ok(());
        };
        if module_alone(&options)? {
            if fix {
                let input = options.input.canonicalize().ok();
                let stages = || checked_module(&options).map(|_| ());
                fix::report(&fix::fix(stages, |file| file.canonicalize().ok() == input)?);
            }
            let warnings = checked_module(&options)?;
            return report_diagnostics(warnings, options.deny);
        }
        if fix {
            fix::report(&fix_input(&options)?);
        }
        compile_options(options, Output::Nothing)
    } else {
        let Some(options) = project::options(rest.into_iter(), project::Command::Check)? else {
            return Ok(());
        };
        if fix {
            fix::report(&project::fix(&options)?);
        }
        project::run(options, project::Command::Check)
    }
}
// Whether the input of `lucidc check INPUT.luc` is a file without `contract` (v0.23, step 23i),
// checked alone; such a file is checked with no contract to name nor to call.
#[cfg(feature = "cli")]
fn module_alone(options: &FileOptions) -> std::result::Result<bool, Failure> {
    let library = fs::read_to_string(&options.input)
        .ok()
        .and_then(|text| parser::Parser::parse_partial(&text).0)
        .is_some_and(|m| m.library);
    if library && options.name.is_some() {
        return Err(Stage::Cli.fail(format!(
            "{} has no `contract`: it is checked alone, without --contract-name, which names a \
             contract; --dep gives the contracts that it calls",
            options.input.display()
        )));
    }
    Ok(library)
}
// A file without `contract` checked alone (v0.23, step 23i): its errors and those of the files it
// imports, as a build that reads it reports them; or the warnings of its own declarations and of
// its functions, then those of the files it reads. Clarinet validates its functions where a
// contract copies them.
#[cfg(feature = "cli")]
fn checked_module(options: &FileOptions) -> Result<Vec<Diagnostic>, Failure> {
    let mut modules = modules::Modules::default();
    modules.emission = options.emission;
    // The contracts that it calls, given as a contract checked alone gives them (v0.23, step 23k).
    let (lucid, deps): (Vec<_>, Vec<_>) = (options.deps.iter().cloned())
        .partition(|(_, path)| path.extension().is_some_and(|e| e == "luc"));
    known_to_modules(&mut modules, lucid.iter().map(|(n, _)| n), &deps);
    module_warnings(&options.input, &mut modules)
}
// The file without `contract` at `input` read through `modules` and checked alone; its warnings.
fn module_warnings(
    input: &Path,
    modules: &mut modules::Modules,
) -> Result<Vec<Diagnostic>, Failure> {
    modules.library(input)?;
    let own = (modules
        .libraries
        .last()
        .filter(|a| a.path == input)
        .into_iter())
    .flat_map(|a| (a.warnings.iter()).map(|d| placed(&a.path, &a.module, d)));
    Ok(once(own.chain(modules.warnings.iter().cloned())))
}
// Writes warnings found without an error, as `report_warnings` does; `--deny-warnings` refuses
// them.
#[cfg(feature = "cli")]
fn report_diagnostics(warnings: Vec<Diagnostic>, deny: bool) -> Result<(), Failure> {
    if warnings.is_empty() {
        return Ok(());
    }
    if !deny {
        diagnostics::print(&warnings);
        return Ok(());
    }
    let count = warnings.len();
    Err(Failure(
        warnings.into_iter().chain([deny_refusal(count)]).collect(),
    ))
}
// `lucidc check INPUT.luc --fix`: the stages of Lucid on the input and its `--dep`, Clarinet
// apart, run again after each round of edits; only the input is edited.
#[cfg(feature = "cli")]
fn fix_input(options: &FileOptions) -> std::result::Result<fix::Fixed, Failure> {
    let (Ok(version), Ok(input)) = (
        clarity_version(&options.epoch),
        options.input.canonicalize(),
    ) else {
        // The check reports it.
        return Ok(fix::Fixed::default());
    };
    let stages = || {
        let mut modules = modules::Modules::default();
        let (name, deps) = (options.name.clone(), options.deps.clone());
        compile_input(
            &options.input,
            name,
            deps,
            version,
            options.emission,
            &mut modules,
        )
        .map(|_| ())
    };
    fix::fix(stages, |file| file.canonicalize().is_ok_and(|f| f == input))
}
// `lucidc doc` (v0.21): the reference of the contracts of the project of lucid.json, or of the
// contract given, compiled as `lucidc check` compiles it, Clarinet apart (reference.rs).
#[cfg(feature = "cli")]
fn doc(mut args: impl Iterator<Item = String>) -> std::result::Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let mut input = None;
    let mut manifest = None;
    let mut contract = None;
    let mut output = None;
    let mut name = None;
    let mut deps = vec![];
    let mut json = false;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| cli(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{DOC_HELP}");
                return Ok(());
            }
            "--manifest" => manifest = Some(PathBuf::from(value()?)),
            "--contract" => contract = Some(value()?),
            "-o" | "--output" => output = Some(PathBuf::from(value()?)),
            "--contract-name" => name = Some(value()?),
            "--dep" => {
                let v = value()?;
                let (n, p) = v
                    .split_once('=')
                    .ok_or_else(|| cli("--dep expects NAME=PATH".into()))?;
                deps.push((n.to_owned(), PathBuf::from(p)))
            }
            // Read before the other arguments too (`message_format`).
            "--message-format" => {
                json =
                    diagnostics::Format::parse(&value()?).map_err(cli)? == diagnostics::Format::Json
            }
            _ if arg.starts_with('-') => return Err(cli(format!("unknown option `{arg}`"))),
            _ => {
                if input.replace(PathBuf::from(arg)).is_some() {
                    return Err(cli("one source file at a time".into()));
                }
            }
        }
    }
    let mut modules = modules::Modules::default();
    let mut libraries = vec![];
    let references = match input {
        Some(input) => {
            if manifest.is_some() || contract.is_some() {
                return Err(cli(format!(
                    "--manifest and --contract choose the contracts of a project; with {}, that \
                     contract is documented",
                    input.display()
                )));
            }
            // A file without `contract` (v0.23, step 23i): its reference, once checked alone as
            // `lucidc check` checks it.
            let options = FileOptions {
                input: input.clone(),
                output: None,
                name,
                epoch: EPOCH.to_owned(),
                deps,
                clarinet: PathBuf::new(),
                deny: false,
                check: false,
                emission: docs::Mode::None,
            };
            if module_alone(&options)? {
                let warnings = module_warnings(&input, &mut modules)?;
                let text = modules
                    .sources
                    .read(&input)
                    .map_err(|e| cli(e.to_string()))?;
                let module =
                    parser::Parser::parse_all(&text).map_err(|e| syntax(&input, &text, &e))?;
                let checked = modules.libraries.last().filter(|a| a.path == input);
                libraries.push(reference::ModuleReference::of(&module, &input, checked));
                report_diagnostics(warnings, false)?;
                vec![]
            } else {
                let FileOptions { name, deps, .. } = options;
                let version = clarity_version(EPOCH).expect("the target");
                let (parsed, deps, _) =
                    read_input(&input, name, deps, docs::Mode::None, &mut modules)?;
                let analysed =
                    analysis::analyse(parsed, &[], &deps, version, None, &modules.sources)?;
                let reference = reference::Reference::of(&analysed[0], Path::new(""));
                let contracts = analysis::outcome(analysed, &modules.warnings, 1)?;
                report_warnings(&contracts[..1], &modules.warnings, false)?;
                vec![reference]
            }
        }
        None => {
            if name.is_some() || !deps.is_empty() {
                return Err(cli(
                    "--contract-name and --dep are given with INPUT.luc; a project names its \
                     contracts and its dependencies in lucid.json"
                        .into(),
                ));
            }
            let path = manifest.unwrap_or_else(|| PathBuf::from("lucid.json"));
            let text = fs::read_to_string(&path)
                .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
            let setup = manifest::setup(&path, &text, None, false)?;
            if let Some(wanted) = &contract {
                if !setup.contracts.iter().any(|(n, _)| n == wanted) {
                    let all: Vec<String> = (setup.contracts.iter())
                        .map(|(n, _)| format!("`{n}`"))
                        .collect();
                    return Err(cli(format!(
                        "{} has no contract named `{wanted}`: its contracts are {}",
                        path.display(),
                        all.join(", ")
                    )));
                }
            }
            let parsed = gathered(manifest::read(&setup, &mut modules))?;
            let analysed = analysis::analyse(
                parsed,
                &[],
                &setup.deps,
                setup.version,
                Some(&setup),
                &modules.sources,
            )?;
            let root = path.parent().unwrap_or(Path::new(""));
            let references = (analysed.iter())
                .filter(|a| contract.as_ref().is_none_or(|wanted| a.name == *wanted))
                .map(|a| reference::Reference::of(a, root))
                .collect();
            let contracts = analysis::outcome(analysed, &modules.warnings, usize::MAX)?;
            report_warnings(&contracts, &modules.warnings, false)?;
            references
        }
    };
    let text = match json {
        true => reference::json(&references, &libraries) + "\n",
        false => reference::markdown(&references, &libraries),
    };
    match output {
        Some(path) => fs::write(&path, text).map_err(|e| cli(format!("{}: {e}", path.display()))),
        None => {
            print!("{text}");
            Ok(())
        }
    }
}
// `lucidc INPUT.luc`, or `lucidc check INPUT.luc` with `Output::Nothing`.
// The stages of Lucid on the input of `lucidc FILE.luc` and the contracts of its `--dep`,
// Clarinet apart, for the command line and the playground (playground.rs): the contracts, the
// input first, then the Clarity dependencies and the Lucid ones.
type Dependencies = Vec<(String, PathBuf)>;
fn compile_input(
    input: &Path,
    name: Option<String>,
    deps: Dependencies,
    version: u8,
    emission: docs::Mode,
    modules: &mut modules::Modules,
) -> Result<(Vec<Contract>, Dependencies, Dependencies), Failure> {
    let (parsed, deps, lucid) = read_input(input, name, deps, emission, modules)?;
    let contracts = compile(parsed, &deps, version, None, modules, 1)?;
    Ok((contracts, deps, lucid))
}
// The contracts of a build given to the modules that it reads (v0.23, step 23k): those written in
// Lucid by name, and the Clarity dependencies, which a module that imports a contract or a trait
// is checked against.
fn known_to_modules<'a>(
    modules: &mut modules::Modules,
    lucid: impl Iterator<Item = &'a String>,
    deps: &[(String, PathBuf)],
) {
    modules.contracts = lucid.cloned().collect();
    modules.dependencies = deps.to_vec();
}
// The input of `lucidc FILE.luc` and the contracts of its `--dep` read, the input first; its
// Clarity dependencies and its Lucid ones.
fn read_input(
    input: &Path,
    name: Option<String>,
    deps: Dependencies,
    emission: docs::Mode,
    modules: &mut modules::Modules,
) -> Result<(Vec<Parsed>, Dependencies, Dependencies), Failure> {
    modules.emission = emission;
    // `--dep NAME=File.luc`: a Lucid contract the input calls, compiled and validated with
    // it, under the deployment name NAME. Only the input is written. Each one is read even when
    // another fails (v0.14).
    let (lucid, deps): (Vec<_>, Vec<_>) = deps
        .into_iter()
        .partition(|(_, path)| path.extension().is_some_and(|e| e == "luc"));
    // The input by its name, which its label gives when no name is given.
    let label = name.clone().or_else(|| {
        let source = modules.sources.read(input).ok()?;
        let module = parser::Parser::parse_partial(&source).0?;
        (!module.library).then(|| names::label(&module.name.text))
    });
    known_to_modules(
        modules,
        label.iter().chain(lucid.iter().map(|(n, _)| n)),
        &deps,
    );
    let mut loaded = vec![Parsed::load(input.to_owned(), name, modules, Stage::Cli)];
    for (dependency, path) in &lucid {
        if dependency.contains('.') {
            let refusal = Diagnostic::error(
                Stage::Cli,
                format!(
                    "--dep {dependency}={}: a contract written in Lucid is deployed by this \
                     project, under a local name (`--dep name=File.luc`); a published contract \
                     `ADDRESS.name` is given by its Clarity source (`--dep \
                     ADDRESS.name=file.clar`)",
                    path.display()
                ),
            );
            let mut found = gathered(loaded).err().map_or(vec![], |f| f.0);
            found.push(refusal);
            return Err(Failure(found));
        }
        loaded.push(Parsed::load(
            path.clone(),
            Some(dependency.clone()),
            modules,
            Stage::Cli,
        ));
    }
    let mut parsed = gathered(loaded)?;
    for p in &mut parsed {
        p.module.emission = emission;
    }
    Ok((parsed, deps, lucid))
}
// The options of `lucidc INPUT.luc`, and of `lucidc check INPUT.luc` (`Output::Nothing`).
#[cfg(feature = "cli")]
struct FileOptions {
    input: PathBuf,
    output: Option<PathBuf>,
    name: Option<String>,
    epoch: String,
    deps: Dependencies,
    clarinet: PathBuf,
    deny: bool,
    check: bool,
    emission: docs::Mode,
}
// The options read from the command line; `None` when it asks for the help or the version,
// printed.
#[cfg(feature = "cli")]
fn file_options(
    mut args: impl Iterator<Item = String>,
    out: Output,
) -> std::result::Result<Option<FileOptions>, Failure> {
    let mut input = None;
    let mut output = None;
    let mut name = None;
    let mut epoch = String::from(EPOCH);
    let mut deps = vec![];
    let mut clarinet = clarinet_tool();
    let mut deny = false;
    let mut check = false;
    let mut emission = docs::Mode::None;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| Stage::Cli.fail(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(None);
            }
            "--version" | "-V" => {
                println!("lucidc {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "-o" | "--output" if out == Output::Nothing => {
                return Err(Stage::Cli.fail(format!(
                    "`lucidc check` writes nothing: to write the Clarity, `lucidc INPUT.luc {arg} \
                     OUTPUT.clar`"
                )))
            }
            "--check" if out == Output::Nothing => {
                return Err(Stage::Cli.fail(
                    "`lucidc check` compares nothing: `lucidc INPUT.luc -o OUTPUT.clar --check` \
                     compares the Clarity with a published file",
                ))
            }
            "-o" | "--output" => output = Some(PathBuf::from(value()?)),
            "--contract-name" => name = Some(value()?),
            "--epoch" => epoch = value()?,
            "--clarinet" => clarinet = value()?.into(),
            "--deny-warnings" => deny = true,
            "--check" => check = true,
            "--doc-comments" => {
                let mode = value()?;
                emission = docs::Mode::parse(&mode).ok_or_else(|| {
                    Stage::Cli.fail(format!(
                        "--doc-comments takes none (the default), summary or full, not `{mode}`"
                    ))
                })?;
            }
            // Read before the other arguments (`message_format`).
            "--message-format" => {
                value()?;
            }
            "--dep" => {
                let v = value()?;
                let (n, p) = v
                    .split_once('=')
                    .ok_or_else(|| Stage::Cli.fail("--dep expects NAME=PATH"))?;
                deps.push((n.to_owned(), PathBuf::from(p)))
            }
            _ if arg.starts_with('-') => {
                return Err(Stage::Cli.fail(format!("unknown option `{arg}`")))
            }
            _ => {
                if input.replace(PathBuf::from(arg)).is_some() {
                    return Err(Stage::Cli.fail("one source file at a time"));
                }
            }
        }
    }
    let input = input.ok_or_else(|| Stage::Cli.fail(format!("no input file\n\n{HELP}")))?;
    if check && output.is_none() {
        return Err(Stage::Cli
            .fail("`--check` compares the Clarity with the file of `-o OUTPUT.clar`: give it"));
    }
    Ok(Some(FileOptions {
        input,
        output,
        name,
        epoch,
        deps,
        clarinet,
        deny,
        check,
        emission,
    }))
}
#[cfg(feature = "cli")]
fn compile_file(
    args: impl Iterator<Item = String>,
    out: Output,
) -> std::result::Result<(), Failure> {
    match file_options(args, out)? {
        Some(options) => compile_options(options, out),
        None => Ok(()),
    }
}
#[cfg(feature = "cli")]
fn compile_options(options: FileOptions, out: Output) -> std::result::Result<(), Failure> {
    let FileOptions {
        input,
        output,
        name,
        epoch,
        deps,
        clarinet,
        deny,
        check,
        emission,
    } = options;
    let mut modules = modules::Modules::default();
    let version = clarity_version(&epoch).map_err(|e| Stage::Cli.fail(e))?;
    let (mut contracts, deps, lucid) =
        compile_input(&input, name, deps, version, emission, &mut modules)?;
    let work = tempfile::tempdir().map_err(|e| Stage::Cli.fail(e.to_string()))?;
    let (checked, lints) = validate::validate(
        &clarinet,
        &epoch,
        &contracts,
        &deps,
        &Default::default(),
        work.path(),
        Stage::Cli,
        None,
    )
    .map_err(|f| with_warnings(f, &contracts[..1], &modules.warnings))?;
    relay(&mut contracts, &lints);
    record_for_oracle(&checked, &contracts).map_err(|e| Stage::Cli.fail(e))?;
    let contract = contracts.into_iter().next().expect("the input");
    report_warnings(std::slice::from_ref(&contract), &modules.warnings, deny)?;
    if out == Output::Nothing {
        return Ok(());
    }
    let deps: Vec<(String, PathBuf)> = deps.into_iter().chain(lucid).collect();
    let built = contract.built;
    if check {
        let path = output.expect("checked above");
        return match published(&path, &built.program.text, &input) {
            None => Ok(()),
            Some(difference) => Err(difference.into()),
        };
    }
    if let Some(path) = output {
        let actual = fs::canonicalize(&path).ok();
        if let Some(target) = actual {
            let metadata = deps.iter().map(|(_, path)| path.with_extension("json"));
            let sources = std::iter::once(input).chain(deps.iter().map(|(_, p)| p.clone()));
            for protected in sources.chain(metadata).chain(modules.inputs().cloned()) {
                if fs::canonicalize(&protected).ok().as_ref() == Some(&target) {
                    return Err(Stage::Cli.fail(format!(
                        "the output would overwrite an input: {}",
                        protected.display()
                    )));
                }
            }
        }
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let written = |e: &dyn std::fmt::Display| Stage::Cli.fail(e.to_string());
        let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| written(&e))?;
        tmp.write_all(built.program.text.as_bytes())
            .map_err(|e| written(&e))?;
        tmp.persist(&path).map_err(|e| written(&e))?;
    } else {
        io::stdout()
            .lock()
            .write_all(built.program.text.as_bytes())
            .map_err(|e| Stage::Cli.fail(e.to_string()))?
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    // The message of the first diagnostic of a refused command.
    fn check_refusal(result: std::result::Result<(), Failure>) -> String {
        result.expect_err("refused").0.remove(0).message
    }
    #[test]
    fn lucidc_check_writes_nothing_and_compares_nothing() {
        let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        // A contract alone: -o and --check are refused before anything is read.
        for option in ["-o", "--output"] {
            assert_eq!(
                check_refusal(check(args(&["Missing.luc", option, "out.clar"]))),
                format!(
                    "`lucidc check` writes nothing: to write the Clarity, `lucidc INPUT.luc \
                     {option} OUTPUT.clar`"
                )
            );
        }
        assert!(check_refusal(check(args(&["Missing.luc", "--check"])))
            .starts_with("`lucidc check` compares nothing: `lucidc INPUT.luc -o OUTPUT.clar"));
        // A project: --check is refused, and the options of a contract alone are unknown; the
        // value of an option is not taken for the input.
        assert!(check_refusal(check(args(&["--check"])))
            .starts_with("`lucidc check` compares nothing: `lucidc build --check` compares"));
        assert_eq!(
            check_refusal(check(args(&[
                "--manifest",
                "x.json",
                "--contract-name",
                "x"
            ]))),
            "unknown argument for check `--contract-name`"
        );
        // Without INPUT.luc, the manifest is read: here it is missing.
        let missing = check_refusal(check(args(&["--manifest", "/nowhere/lucid.json"])));
        assert!(missing.starts_with("/nowhere/lucid.json: "), "{missing}");
    }
    #[test]
    fn clarity_7_is_the_only_target() {
        assert_eq!(clarity_version("4.1"), Ok(7));
        assert_eq!(clarity_version(EPOCH), Ok(7));
        let retired = clarity_version("4.0").unwrap_err();
        assert!(retired.contains("since v0.8, Lucid generates only Clarity 7"));
        for other in ["3.3", "4.2", "7", ""] {
            let error = clarity_version(other).unwrap_err();
            assert!(
                error.contains("the only target is 4.1 (Clarity 7)"),
                "{error}"
            );
        }
    }
    fn failure(src: &str, env: Option<&names::Externals>) -> (String, String) {
        let error = lower::compile_with(src, 7, env).err().expect(src);
        (error.message, src[error.at..].to_owned())
    }
    #[test]
    fn names_are_converted_to_kebab_case_and_constants_kept() {
        let src = "contract Example {
            const ERR_OWNER_ONLY = err(100u);
            const MAX_SUPPLY = 5u;
            state last_id: uint = 0u;
            map user_balances: Map<principal, { last_seen: uint, total_amount: uint }>;
            token clarity_coin: Fungible;
            token art_work: NonFungible<uint>;
            struct Entry { owner_id: uint }
            trait price_feed { fn get_price(asset_id: uint): Result<uint, uint>; }
            readonly fn get_nft_by_id(token_id: uint): uint { return private_helper(token_id) + MAX_SUPPLY; }
            private fn private_helper(token_id: uint): uint { return last_id + token_id; }
            readonly fn owner_of(e: Entry): uint { return e.owner_id; }
            public fn set_last(new_value: uint, feed: Trait<price_feed>): Result<uint, uint> {
                require(new_value > 0u, ERR_OWNER_ONLY);
                last_id = new_value;
                let previous_seen = user_balances[tx.sender] ?? { last_seen: 0u, total_amount: 0u };
                user_balances.set(tx.sender, { last_seen: new_value, total_amount: previous_seen.total_amount });
                if let some(minted_id) = art_work.owner_of(new_value) { print(minted_id); }
                clarity_coin.mint(new_value, tx.sender)?;
                return match some(last_id) { some(to_print) => ok(print(to_print)), none => feed.get_price(1u) };
            }
        }";
        let code = compact_source(src);
        for expected in [
            "(define-constant ERR_OWNER_ONLY (err u100))",
            "(define-constant MAX_SUPPLY u5)",
            "(define-data-var last-id uint u0)",
            "(define-map user-balances principal { last-seen: uint, total-amount: uint })",
            "(define-fungible-token clarity-coin)",
            "(define-non-fungible-token art-work uint)",
            "(define-trait price-feed ((get-price (uint) (response uint uint))))",
            "(define-read-only (get-nft-by-id (token-id uint)) (+ (private-helper token-id) MAX_SUPPLY))",
            "(define-private (private-helper (token-id uint)) (+ (var-get last-id) token-id))",
            "(define-read-only (owner-of (e { owner-id: uint })) (get owner-id e))",
            "(define-public (set-last (new-value uint) (feed <price-feed>))",
            "(asserts! (> new-value u0) ERR_OWNER_ONLY)",
            "(var-set last-id new-value)",
            "(let ((previous-seen (default-to { last-seen: u0, total-amount: u0 } (map-get? user-balances tx-sender))))",
            "(map-set user-balances tx-sender { last-seen: new-value, total-amount: (get total-amount previous-seen) })",
            "(match (nft-get-owner? art-work new-value) minted-id (begin (print minted-id) true) true)",
            "(try! (ft-mint? clarity-coin new-value tx-sender))",
            "(match (some (var-get last-id)) to-print (ok (print to-print)) (contract-call? feed get-price u1))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // The probe checked by Clarinet calls the functions under the same names.
        let probe = lower::compile(src, 7).unwrap().probe.text;
        assert!(probe.contains("(get-nft-by-id token-id)"));
        // The former directive is accepted and changes nothing.
        assert_eq!(compact_source(&format!("@abi(kebab) {src}")), code);
    }
    #[test]
    fn digits_and_words_follow_the_documented_rule() {
        let code = compact(
            "readonly fn get_uri(): uint { return 1u; }
             readonly fn get_token_uri_for(sip010_trait: uint, v2_pool: uint): uint { return sip010_trait + v2_pool; }
             readonly fn get_erc20_token(): uint { return 2u; }
             readonly fn sha256_of(x2y: uint): uint { return x2y; }
             readonly fn get_pool_v_1_2(sip_010_trait: uint, get_x_coordinate: uint): uint { return sip_010_trait + get_x_coordinate; }",
        );
        for expected in [
            "(define-read-only (get-uri) u1)",
            "(get-token-uri-for (sip010-trait uint) (v2-pool uint)) (+ sip010-trait v2-pool)",
            "(define-read-only (get-erc20-token) u2)",
            "(define-read-only (sha256-of (x2y uint)) x2y)",
            "(define-read-only (get-pool-v-1-2 (sip-010-trait uint) (get-x-coordinate uint)) (+ sip-010-trait get-x-coordinate))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // A name is in snake_case: a capital, capitals only, a final `_`, a doubled `_` are
        // refused with the spelling to write, acronyms included.
        for (body, at, message) in [
            ("readonly fn getURI(): uint { return 1u; }", "getURI()",
             "`getURI`: capital letter in a name. Names are written in snake_case: write `get_uri` (→ get-uri); for another published name, @name(\"…\")"),
            ("readonly fn getBalance(): uint { return 1u; }", "getBalance()",
             "write `get_balance` (→ get-balance)"),
            ("readonly fn getNFTById(): uint { return 1u; }", "getNFTById()",
             "write `get_nft_by_id` (→ get-nft-by-id)"),
            ("readonly fn f(): uint { let NFTs = 1u; return NFTs; }", "NFTs =",
             "`NFTs`: capital letter in a name. Names are written in snake_case: write `nfts` (→ nfts)"),
            ("state TOTAL: uint = 0u;", "TOTAL:", "`TOTAL`: all capitals are reserved for constants; write `total`"),
            ("readonly fn f(last_Id: uint): uint { return 1u; }", "last_Id:", "`last_Id`: capital letter in a name. Names are written in snake_case: write `last_id` (→ last-id); for another published name"),
            ("map total_: Map<uint, uint>;", "total_:", "`total_`: trailing `_`"),
            ("readonly fn f(a__b: uint): uint { return 1u; }", "a__b:", "`a__b`: doubled `_`"),
            ("readonly fn f(a: { Raw_Field: uint }): uint { return 1u; }", "Raw_Field:", "`Raw_Field`: capital letter in a name. Names are written in snake_case: write `raw_field` (→ raw-field)"),
            // A reference too: no name of this class has a capital.
            ("state last_id: uint = 0u; readonly fn f(): uint { return lastId; }", "lastId;",
             "`lastId`: capital letter in a name. Names are written in snake_case: write `last_id` (→ last-id)"),
        ] {
            let (found, position) = failure(&crate::ast::example(body), None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
        // The contract label is in PascalCase, one capital per word: it gives the deployment
        // name. A type name is PascalCase.
        for (src, at, message) in [
            (
                "contract clarity_coin { }",
                "clarity_coin {",
                "contract `clarity_coin` is written in PascalCase, without `_`: `ClarityCoin` (deployed as `clarity-coin` without --contract-name)",
            ),
            (
                "contract NFTMarket { }",
                "NFTMarket",
                "contract `NFTMarket` is written in PascalCase, one capital per word, an acronym is written as a word: `NftMarket`",
            ),
            (
                "contract `my-contract` { }",
                "`my-contract`",
                "the contract is named without backticks, for example `MyContract`",
            ),
            (
                "contract Example { struct quote { a: uint } }",
                "quote {",
                "struct `quote` is written in PascalCase, without `_`: `Quote`",
            ),
            (
                "import { reader as reader } from .traits; contract Example { }",
                "reader } from",
                "trait alias `reader` is written in PascalCase",
            ),
        ] {
            let error = parser::Parser::parse(src)
                .err()
                .unwrap_or_else(|| panic!("{src}"));
            assert!(error.message.contains(message), "{src} : {}", error.message);
            assert!(src[error.at..].starts_with(at), "{src}");
        }
        for label in ["P", "Token", "ClarityCoin", "Sip010Token"] {
            assert!(parser::Parser::parse(&format!("contract {label} {{ }}")).is_ok());
        }
    }
    #[test]
    fn at_name_publishes_another_clarity_name() {
        let code = compact(
            "@name(\"lastId\") state last_id: uint = 0u;
             @name(\"Ledger_V2\") map ledger: Map<uint, { `ownerId`: uint }>;
             @name(\"Megapont-Ape-Club\") token megapont_ape_club: NonFungible<uint>;
             @name(\"ERR-AUTH\") const ERR_AUTH = err(1u);
             @name(\"legacyName\") readonly fn legacy_name(@name(\"someArg\") some_arg: uint): uint {
                 let tmp_value = ledger[some_arg] ?? { `ownerId`: last_id };
                 return tmp_value.`ownerId`;
             }
             readonly fn caller(): uint { return legacy_name(1u); }
             public fn mint(@name(\"principal\") loan_principal: uint): Result<bool, uint> {
                 require(loan_principal > 0u, ERR_AUTH);
                 megapont_ape_club.mint(loan_principal, tx.sender)?;
                 return ok(true);
             }
             public fn give(id: uint, to: principal): Result<bool, uint> {
                 return as contract with nft(megapont_ape_club, [id]) { megapont_ape_club.transfer(id, contract.self, to)? };
             }
             public fn remote(): Result<uint, uint> { return .`Remote_V2`.legacyName(); }",
        );
        for expected in [
            "(define-data-var lastId uint u0)",
            "(define-map Ledger_V2 uint { ownerId: uint })",
            "(define-non-fungible-token Megapont-Ape-Club uint)",
            "(define-constant ERR-AUTH (err u1))",
            "(define-read-only (legacyName (someArg uint)) (let ((tmp-value (default-to { ownerId: (var-get lastId) } (map-get? Ledger_V2 someArg)))) (get ownerId tmp-value)))",
            "(define-read-only (caller) (legacyName u1))",
            "(define-public (mint (principal uint)) (begin (asserts! (> principal u0) ERR-AUTH) (try! (nft-mint? Megapont-Ape-Club principal tx-sender)) (ok true)))",
            "(with-nft current-contract \"Megapont-Ape-Club\" (list id))",
            "(nft-transfer? Megapont-Ape-Club id current-contract to)",
            "(contract-call? .Remote_V2 legacyName)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        for (body, at, message) in [
            // Backticks no longer declare a name: `@name` publishes one.
            ("state `lastId`: uint = 0u;", "`lastId`",
             "`` `lastId` ``: a declared name is written without backticks. To publish `lastId`, write @name(\"lastId\") before the declaration, which takes a Lucid name: for example `@name(\"lastId\") last_id`"),
            ("state `last-id`: uint = 0u;", "`last-id`",
             "`` `last-id` ``: a declared name is written without backticks; write `last_id`, which publishes `last-id`"),
            ("readonly fn f(`someArg`: uint): uint { return 1u; }", "`someArg`",
             "write @name(\"someArg\") before the parameter"),
            ("readonly fn f(): uint { let `tmp-value` = 1u; return 1u; }", "`tmp-value`",
             "`` `tmp-value` ``: the binding is named without backticks, for example `tmp_value`"),
            ("@name(\"last-id\") state last_id: uint = 0u;", "\"last-id\"",
             "@name(\"last-id\") is redundant: `last_id` already publishes `last-id`"),
            ("@name(\"len\") state size: uint = 0u;", "\"len\"",
             "@name(\"len\"): `len` is a name reserved by Clarity (native function), which no definition can take: the deployment would fail, and @name cannot help"),
            ("@name(\"1x\") state a: uint = 0u;", "\"1x\"", "`1x` is not a Clarity name"),
            ("@name(\"a\") @name(\"b\") state c: uint = 0u;", "@name(\"b\")", "duplicate `@name(\"…\")`"),
            ("@name(\"S2\") struct S { a: uint }", "@name", "`@name(\"…\")` is written before a published declaration"),
            ("readonly fn f(a: { @name(\"x\") b: uint }): uint { return 1u; }", "@name",
             "`@name(\"…\")` is not yet written on a field"),
            ("trait i { fn run(@name(\"x\") a: uint): Result<bool, uint>; }", "@name", "is written before a published declaration"),
            // Collisions are checked on both names.
            ("@name(\"total\") state amount: uint = 0u; state total: uint = 0u;", "total: uint",
             "`amount` (line 1) and `total` give the same Clarity name `total`"),
            ("state total: uint = 0u; @name(\"total\") state amount: uint = 0u;", "\"total\")",
             "@name(\"total\"): `total` is already the name of the state variable `total` (line 1)"),
            ("@name(\"x\") state last_id: uint = 0u; @name(\"y\") state last_id: uint = 0u;", "last_id",
             "duplicate contract name `last_id`: the state variable `last_id` (line 1) already has it; rename the state variable"),
            ("@name(\"last-id\") state last: uint = 0u; state last_id: uint = 0u;", "last_id",
             "`last` (line 1) and `last_id` give the same Clarity name `last-id`"),
            ("readonly fn f(@name(\"b\") a: uint, b: uint): uint { return 1u; }", "b: uint)",
             "duplicate field or parameter: `a` and `b` give the same Clarity name `b`"),
            ("@name(\"total\") state amount: uint = 0u; readonly fn f(amount: uint): uint { return amount; }", "amount: uint)",
             "the parameter `amount` is spelled like the state variable `amount` (line 1), published under another name by @name"),
            // A reference names the Lucid name, never the published one.
            ("@name(\"lastId\") state last_id: uint = 0u; readonly fn f(): uint { return `lastId`; }", "`lastId`;",
             "`` `lastId` ``: the state variable `last_id` (line 1) publishes this name, but a reference repeats its Lucid name: write `last_id`"),
            ("@name(\"total\") state amount: uint = 0u; readonly fn f(): uint { return total; }", "total; }",
             "`total` is not declared; the state variable `amount` (line 1) gives the same Clarity name `total`: write `amount`"),
            ("readonly fn f(@name(\"weight\") item_weight: uint): uint { return weight; }", "weight; }",
             "`weight` is not declared; close name: parameter `item_weight`"),
        ] {
            let (found, position) = failure(&crate::ast::example(body), None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
        let error = parser::Parser::parse("@name(\"x\") contract Example { }")
            .err()
            .unwrap();
        assert!(error.message.contains("is not written before `contract`"));
        // `@allow` and `@name` combine, in either order.
        for attributes in [
            "@allow(unwrap-panic) @name(\"f-x\")",
            "@name(\"f-x\") @allow(unwrap-panic)",
        ] {
            let code = compact(&format!(
                "{attributes} readonly fn f(o: uint?): uint {{ return o!; }}"
            ));
            assert!(
                code.contains("(define-read-only (f-x (o (optional uint))) (unwrap-panic o))"),
                "{code}"
            );
        }
    }
    #[test]
    fn references_repeat_the_declared_spelling() {
        let declarations = "struct Entry { owner_id: uint }
            const TIMELOCK = 10u;
            state last_id: uint = 0u;
            state total: uint = 0u;
            state timelock: uint = 1u;
            map owners: Map<uint, uint>;
            private fn get_total(): uint { return total; }
            clarity { (define-data-var native-count uint u0) (define-read-only (getRaw) u1) }";
        // The declared spelling, a definition of a block under the spelling its conversion
        // names, a name without Lucid spelling between backticks.
        let code = compact(&format!(
            "{declarations} readonly fn f(token_id: uint, e: Entry): uint {{
                 return last_id + total + timelock + TIMELOCK + get_total() + token_id + e.owner_id
                     + native_count + `getRaw`();
             }}"
        ));
        assert!(
            code.contains(
                "(+ (+ (+ (var-get last-id) (var-get total) (var-get timelock) TIMELOCK) (get-total) token-id \
                 (get owner-id e) (var-get native-count)) (getRaw))"
            ),
            "{code}"
        );
        for (body, at, message) in [
            // No name of this class has a capital: the snake_case spelling is given.
            ("readonly fn f(): uint { return lastId; }", "lastId;",
             "`lastId`: capital letter in a name. Names are written in snake_case: write `last_id` (→ last-id)"),
            ("readonly fn f(): uint { return getTotal(); }", "getTotal()",
             "`getTotal`: capital letter in a name. Names are written in snake_case: write `get_total` (→ get-total)"),
            ("readonly fn f(token_id: uint): uint { return tokenId; }", "tokenId;",
             "write `token_id` (→ token-id)"),
            ("readonly fn f(o: uint?): uint { let new_value = 1u; return match o { some(inner_value) => innerValue, none => new_value }; }", "innerValue,",
             "write `inner_value` (→ inner-value)"),
            ("readonly fn f(): uint { return nativeCount; }", "nativeCount;",
             "write `native_count` (→ native-count)"),
            // Capitals only, or an initial capital: the close declaration.
            ("readonly fn f(): uint { return TOTAL; }", "TOTAL;",
             "`TOTAL` is not declared; close name: state variable `total` (line 4); write `total`"),
            ("readonly fn f(): uint { return Timelock; }", "Timelock;",
             "`Timelock` is not declared; close name: state variable `timelock` (line 5); write `timelock`"),
            ("public fn f(): Result<uint, uint> { Total = 1u; return ok(1u); }", "Total =",
             "`Total` is not declared; close name: state variable `total` (line 4)"),
            ("readonly fn f(): uint? { return Owners[1u]; }", "Owners[",
             "close name: map `owners` (line 6); write `owners`"),
            ("trait script { fn run(): Result<bool, uint>; } public fn f(s: Trait<Script>): Result<bool, uint> { return s.run(); }", "Script>",
             "`Script` is not declared; close name: trait `script` (line 9); write `script`"),
            // A field, a method of a trait: the same rule.
            ("readonly fn f(e: Entry): uint { return e.ownerId; }", "ownerId;",
             "`ownerId`: capital letter in a name, which is written in snake_case; close actual name: owner-id; write `owner_id`"),
            ("trait script { fn run_it(): Result<bool, uint>; } public fn f(s: Trait<script>): Result<bool, uint> { return s.runIt(); }", "runIt()",
             "`runIt` is absent from the trait `script`; close actual name: run-it; write `run_it`"),
            ("readonly fn f(): uint { return `last-id`; }", "`last-id`",
             "`` `last-id` ``: backticks designate a name without a Lucid spelling; write `last_id`"),
            ("readonly fn f(): uint { return `native-count`; }", "`native-count`",
             "write `native_count`"),
            ("readonly fn f(): uint { return get_raw(); }", "get_raw()",
             "`get_raw` is not declared; close name: function `` `getRaw` ``"),
        ] {
            let (found, position) = failure(&format!("contract Example {{ {declarations}\n {body} }}"), None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
    }
    #[test]
    fn a_field_in_capitals_is_written_as_published() {
        // A field in capitals is published as written, as a constant is (v0.17, step 17h): `L`
        // declares and reads it, and backticks are for a name without a Lucid spelling.
        let code = compact(
            "struct Bits { L: uint, MASK: uint, low: uint }
             readonly fn f(b: Bits): Bits { return { ...b, MASK: b.L + b.low }; }
             readonly fn g(): { L: uint } { return { L: 1u }; }",
        );
        assert!(
            code.contains("(merge b { MASK: (+ (get L b) (get low b)) })"),
            "{code}"
        );
        assert!(code.contains("(define-read-only (g) { L: u1 })"), "{code}");
        for (body, at, message) in [
            ("struct Bits { `L`: uint }", "`L`",
             "`` `L` ``: backticks designate a name without a Lucid spelling; write `L`"),
            ("struct Bits { L: uint } readonly fn f(b: Bits): uint { return b.`L`; }", "`L`",
             "`` `L` ``: backticks designate a name without a Lucid spelling; write `L`"),
            ("struct Bits { Raw_Field: uint }", "Raw_Field",
             "`Raw_Field`: capital letter in a name. Names are written in snake_case: write `raw_field` (→ raw-field); to publish the field as `Raw_Field`, write it between backticks: `` `Raw_Field` ``"),
            ("struct Bits { `low`: uint }", "`low`",
             "`` `low` ``: backticks designate a name without a Lucid spelling; write `low`"),
            ("struct Bits { low: uint } readonly fn f(b: Bits): uint { return b.`low`; }", "`low`",
             "`` `low` ``: backticks designate a name without a Lucid spelling; write `low`"),
            ("const L = 1u; readonly fn f(): uint { return `L`; }", "`L`",
             "`` `L` ``: backticks designate a name without a Lucid spelling; write `L`"),
        ] {
            let (found, position) = failure(&crate::ast::example(body), None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
    }
    #[test]
    fn a_trait_alias_is_found_as_written() {
        // `Priced` is a type name, published as written: the function `priced` (Clarity name
        // `priced`, the conversion of `Priced`) does not hide it.
        let code = compact(
            "import { priced as Priced } from .ledger;
             public fn priced(feed: Trait<Priced>, id: uint): Result<uint, uint> {
                 let known = feed;
                 return known.price(id);
             }",
        );
        assert!(
            code.contains("(define-public (priced (feed <Priced>) (id uint)) (let ((known feed)) (contract-call? known price id)))"),
            "{code}"
        );
        let (message, at) = failure(
            "import { priced as Priced } from .ledger; contract Example { public fn f(feed: Trait<priced>): Result<uint, uint> { return ok(1u); } }",
            None,
        );
        assert!(
            message.contains("`priced` is not declared; close name: trait `Priced`"),
            "{message}"
        );
        assert!(at.starts_with("priced>"));
    }
    #[test]
    fn constants_keep_their_spelling_and_are_found_by_it() {
        let code = compact(
            "const OWNER = tx.sender;
             const ERR_NOT_OWNER = err(1u);
             public fn check(owner: principal): Result<bool, uint> {
                 require(owner == OWNER, ERR_NOT_OWNER);
                 return ok(true);
             }",
        );
        assert!(code.contains("(define-constant OWNER tx-sender)"));
        assert!(code.contains("(asserts! (is-eq owner OWNER) ERR_NOT_OWNER)"));
        // Capitals only belong to constants, and a constant is written in capitals.
        for (body, at, message) in [
            ("const OWNER = 1u; readonly fn f(OWNER: uint): uint { return OWNER; }", "OWNER: uint",
             "`OWNER`: all capitals are reserved for constants; write `owner`"),
            ("const max_supply = 1u;", "max_supply",
             "constant `max_supply` is written MAX_SUPPLY: it is published as written (Clarity/Clarinet convention)"),
            ("const Owner = 1u;", "Owner", "constant `Owner` is written OWNER"),
            ("const ERR_X = err(1u); public fn f(): Result<bool, uint> { require(false, Err_X); return ok(true); }", "Err_X)",
             "`Err_X` is not declared; close name: constant `ERR_X`"),
        ] {
            let (found, position) = failure(&crate::ast::example(body), None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
    }
    #[test]
    fn two_spellings_of_one_clarity_name_collide_in_either_order() {
        // In snake_case, two spellings never give one name by conversion: `@name` and the
        // definitions of a `clarity` block can.
        let public = "readonly fn get_total(): uint { return 0u; }";
        for other in [
            "@name(\"get-total\") state total: uint = 2u;",
            "@name(\"get-total\") const GET_TOTAL = 1u;",
            "clarity { (define-private (get-total) u1) }",
        ] {
            for body in [format!("{public} {other}"), format!("{other} {public}")] {
                let src = crate::ast::example(&body);
                let error = lower::compile(&src, 7).err().unwrap();
                assert!(error.message.contains("`get-total`"), "{}", error.message);
            }
        }
        let (message, at) = failure(
            "contract Example {\n @name(\"get-balance\") state balance: uint = 2u;\n readonly fn get_balance(): uint { return 1u; } }",
            None,
        );
        assert_eq!(message, "`balance` (line 2) and `get_balance` give the same Clarity name `get-balance`; rename one of the two declarations");
        assert!(at.starts_with("get_balance()"));
        for (body, at, message) in [
            ("readonly fn get_total(): uint { return 1u; } state get_total: uint = 2u;", "get_total: uint", "duplicate contract name `get_total`: the function `get_total` (line 1) already has it; rename the state variable"),
            ("readonly fn position(): uint { return 1u; }\n readonly fn position(): uint { return 2u; }", "position(): uint { return 2u", "duplicate contract name `position`: the function `position` (line 1) already has it; rename the function"),
            ("const FEE = 1u; map fee: Map<uint, uint>; const FEE = 2u;", "FEE = 2u", "duplicate contract name `FEE`: the constant `FEE` (line 1) already has it; rename the constant"),
            ("readonly fn f(last_id: uint, last_id: uint): uint { return 1u; }", "last_id: uint)", "duplicate field or parameter `last_id`"),
            ("struct S { owner_id: uint, owner_id: uint }", "owner_id: uint }", "duplicate field or parameter `owner_id`"),
            ("readonly fn f(): uint { return { a_b: 1u, a_b: 2u }.a_b; }", "a_b: 2u", "`a_b`"),
            ("readonly fn f(a_b: uint): uint { let a_b = 1u; return a_b; }", "a_b = 1u", "duplicate binding `a_b`"),
            ("readonly fn f(o: uint?, my_val: uint): uint { return match o { some(my_val) => my_val, none => 0u }; }", "my_val) =>", "duplicate binding `my_val`"),
            ("trait i { fn get_it(): Result<uint, uint>; fn get_it(): Result<uint, uint>; }", "get_it()", "duplicate method `get_it`"),
            // Clarity has no shadowing of a contract definition by a binding.
            ("state total_supply: uint = 0u; readonly fn f(total_supply: uint): uint { return total_supply; }", "total_supply: uint)", "already held by the state variable `total_supply` (line 1)"),
            ("readonly fn get_it(): uint { return 1u; } readonly fn f(): uint { let get_it = 1u; return get_it; }", "get_it = 1u", "already held by the function `get_it`"),
            ("clarity { (define-data-var total-supply uint u0) } readonly fn f(): uint { let total_supply = 1u; return total_supply; }", "total_supply = 1u", "`total_supply` takes the Clarity name `total-supply`, already held"),
        ] {
            let (found, position) = failure(&crate::ast::example(body), None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
    }
    // A name that Clarity reads as a uint literal, `u` and a digit (step 17i), refused where it
    // is declared, of every kind that publishes it, and at a reference to a contract so named,
    // which a deployment name can be; `@name` keeps a Lucid name so spelled out of the Clarity.
    #[test]
    fn names_read_as_uint_literals_are_refused_at_the_name() {
        let read = "read by Clarity as a uint literal, `u` and a digit: the deployment would fail";
        for (body, at, message) in [
            ("readonly fn f(a: uint): uint { let u33d_er = a; return u33d_er; }", "u33d_er = a",
             format!("`u33d_er` becomes `u33d-er`, which is {read}; rename the binding, for example `u_33d_er`")),
            ("readonly fn f(o: uint?): uint { return match o { some(u1) => u1, none => 0u }; }", "u1) =>",
             format!("`u1` is {read}; rename the binding, for example `u_1`")),
            ("readonly fn f(_u1: uint): uint { return 1u; }", "_u1:",
             format!("`_u1` becomes `u1_`, which is {read}; rename the parameter, for example `_u_1`")),
            ("readonly fn u2x(): uint { return 1u; }", "u2x()", format!("`u2x` is {read}; rename the declaration")),
            ("state u3: uint = 0u;", "u3:", format!("`u3` is {read}; rename the declaration")),
            ("map u4_m: Map<uint, uint>;", "u4_m:", format!("`u4_m` becomes `u4-m`, which is {read}")),
            ("token u5t: Fungible;", "u5t:", format!("`u5t` is {read}")),
            ("token u5n: NonFungible<uint>;", "u5n:", format!("`u5n` is {read}")),
            ("trait u6t { fn f(): Result<uint, uint>; }", "u6t {", format!("`u6t` is {read}; rename the trait")),
            ("trait t { fn u7f(): Result<uint, uint>; }", "u7f()", format!("`u7f` is {read}; rename the method")),
            ("struct S { u9: uint }", "u9:", format!("`u9` is {read}; rename the field, for example `u_9`")),
            ("readonly fn f(a: { u8x: uint }): uint { return 1u; }", "u8x:", format!("`u8x` is {read}; rename the field")),
            ("readonly fn f(): uint { return { u8_x: 1u }.u8_x; }", "u8_x: 1u", format!("`u8_x` becomes `u8-x`, which is {read}")),
            ("readonly fn f(a: { `u8X`: uint }): uint { return 1u; }", "`u8X`", format!("`` `u8X` `` is {read}; rename the field")),
            ("@name(\"u1x\") state total: uint = 0u;", "\"u1x\")",
             "@name(\"u1x\"): Clarity reads `u1x` as a uint literal, `u` and a digit: no Clarity name starts so".to_owned()),
            ("readonly fn f(): principal { return .u1_token; }", "u1_token;",
             "the contract `u1-token` cannot be named in Clarity: Clarity reads `.u1-token` as `.` and a uint literal".to_owned()),
            ("readonly fn f(): principal { return 'SP000000000000000000002Q6VF78.u1-token; }", "u1-token;",
             "the contract `u1-token` cannot be named in Clarity".to_owned()),
        ] {
            let (found, position) = failure(&crate::ast::example(body), None);
            assert!(found.contains(&message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
        for body in [
            "readonly fn f(@name(\"U1x\") u1x: uint): uint { return u1x; }",
            "@name(\"U2x\") readonly fn u2x(): uint { return 1u; }",
            "readonly fn f(a: { U1X: uint }): uint { return a.U1X; }",
            "const U1: uint = 1u; readonly fn f(u_1: uint): uint { let u_33d_er = u_1; return u_33d_er + U1; }",
            "readonly fn f(): Utf8<2> { return u\"ab\"; }",
        ] {
            if let Err(e) = lower::compile(&crate::ast::example(body), 7) {
                panic!("{body}: {}", e.message);
            }
        }
    }
    #[test]
    fn names_reserved_by_clarity_are_refused_at_the_name() {
        for (body, at, message) in [
            ("readonly fn is_ok(a: uint): bool { return a > 0u; }", "is_ok(a", "`is_ok` becomes `is-ok`, a name reserved by Clarity (native function): the deployment would fail; rename the declaration"),
            ("private fn to_uint(a: int): uint { return 1u; }", "to_uint(", "`to_uint` becomes `to-uint`"),
            ("state get: uint = 0u;", "get: uint", "`get` is a name reserved by Clarity (native function): the deployment would fail; rename the declaration, for example `value`"),
            ("map fold: Map<uint, uint>;", "fold:", "`fold` is a name reserved"),
            ("@name(\"list\") const LIST = 1u;", "\"list\")", "@name(\"list\"): `list` is a name reserved by Clarity (native function)"),
            ("token stx_liquid_supply: Fungible;", "stx_liquid_supply", "`stx_liquid_supply` becomes `stx-liquid-supply`, a name reserved by Clarity (keyword)"),
            ("@name(\"is-ok\") readonly fn okay(): bool { return true; }", "\"is-ok\")", "`is-ok` is a name reserved by Clarity (native function), which no definition can take"),
            ("readonly fn f(len: uint): uint { return len; }", "len: uint)", "`len` is a name reserved by Clarity (native function): the deployment would fail; rename the parameter, for example `length`"),
            ("readonly fn f(list: uint): uint { return 1u; }", "list: uint)", "rename the parameter, for example `items`"),
            ("readonly fn f(): uint { let sha256 = 1u; return sha256; }", "sha256 = 1u", "`sha256` is a name reserved"),
            ("readonly fn f(o: uint?): uint { return match o { some(is_some) => is_some, none => 0u }; }", "is_some) =>", "`is_some` becomes `is-some`"),
            ("readonly fn f(o: uint?): uint { if let some(as_max_len) = o { print(as_max_len); } return 0u; }", "", ""),
            ("trait i { fn is_err(): Result<bool, uint>; }", "is_err()", "rename the method"),
            ("import { reader as Len } from .traits; readonly fn f(len: uint): uint { return 1u; }", "len: uint", "`len` is a name reserved"),
            ("readonly fn _f(): uint { return 1u; }", "_f()", "`_f`: the prefix `_` marks a binding ignored on purpose (let, match or if let binder, parameter of a function); rename the declaration `f`"),
            ("readonly fn f(a: { _x: uint }): uint { return a._x; }", "_x: uint", "the prefix `_` marks a binding ignored on purpose, not a field"),
            ("readonly fn f(_: uint): uint { return 1u; }", "_: uint", "`_` names nothing"),
            // A word of the language is no name: `@name` publishes it under a Lucid name.
            ("private fn f(principal: uint): uint { return 1u; }", "principal:",
             "`principal` is a Lucid keyword, not a name. To publish `principal`, write @name(\"principal\") before the parameter, which takes a Lucid name: for example `@name(\"principal\") principal_value`"),
            ("readonly fn f(): uint { let map = 1u; return map; }", "map =",
             "`map` is a Lucid keyword, not a name: rename the binding, for example `map_value`"),
            // An ignored parameter of a public or readonly function is published `memo_` (v0.14),
            // and stays unread.
            ("public fn f(_memo: uint): Result<bool, uint> { return ok(_memo > 0u); }", "_memo > 0u", "`_memo` is marked ignored: remove the `_` from its declaration (line 1) to read it"),
            ("trait i { fn get_it(_memo: uint): Result<uint, uint>; }", "_memo:", "`_memo`: the prefix `_` marks a binding ignored on purpose (let, match or if let binder, parameter of a function); rename the parameter `memo`"),
            // A root or a function of the standard library is no name: `@name` publishes it.
            ("readonly fn f(tx: Buff<64>): uint { return 1u; }", "tx: Buff",
             "`tx` is a reserved root of Lucid (tx.sender, tx.sponsor), not a name. To publish `tx`, write @name(\"tx\") before the parameter, which takes a Lucid name: for example `@name(\"tx\") tx_value`"),
            ("readonly fn block(): uint { return 1u; }", "block()", "not a name. To publish `block`, write @name(\"block\") before the declaration"),
            ("readonly fn f(): uint { let tx = 1u; return tx; }", "tx = 1u", "`tx` is a reserved root of Lucid (tx.sender, tx.sponsor); rename the binding"),
            // `@name("tx")` does not make `tx` a Lucid name: the message says which name it takes.
            ("readonly fn f(@name(\"tx\") tx: uint): uint { return 1u; }", "tx: uint", "which takes a Lucid name: for example `@name(\"tx\") tx_value`"),
            ("readonly fn f(to_consensus_buff: uint): uint { return 1u; }", "to_consensus_buff:", "`to_consensus_buff` is a reserved function of Lucid (`to_consensus_buff(value)`), not a name. To publish `to-consensus-buff`, write @name(\"to-consensus-buff\") before the parameter"),
            ("readonly fn f(x: uint): uint { let _x = 1u; return _x; }", "_x; }", "`_x` is marked ignored: remove the `_` from its declaration (line 1) to read it"),
            ("readonly fn f(): uint { let _x = 1u; return x; }", "x; }", "`x` is not declared; the binding `_x` (line 1) is marked ignored: to read it, remove the `_` from its declaration"),
        ] {
            let src = crate::ast::example(body);
            if message.is_empty() {
                // `as-max-len?` is native, `as-max-len` is free.
                assert!(lower::compile(&src, 7).is_ok(), "{body}");
                continue;
            }
            let (found, position) = failure(&src, None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
        // A public or readonly function takes a name that Clarity 7 reserves, and Clarity 1 left
        // free, to implement the method of that name of a trait of Clarity 1 that the contract
        // implements (stacks-core 4.1, `TraitChecker`): not without the trait, nor for a trait
        // of a contract of the target's version, nor private; a call to it by that name, where
        // Clarity applies the native, is refused, and a keyword's name applied calls it.
        let mut known = names::Externals::default();
        let traits = "(define-trait t ((stx-account () (response bool uint)))) \
                      (define-trait h ((stacks-block-height (uint) (response uint uint))))";
        let old = names::Interface {
            clarity: Some(1),
            ..names::Interface::from_clarity(traits).unwrap()
        };
        known.contracts.insert("old".to_owned(), Some(old));
        known
            .contracts
            .insert("new".to_owned(), names::Interface::from_clarity(traits));
        let implementing = |from: &str, body: &str| {
            format!(
                "import {{ t as T, h as H }} from .{from}; contract C implements T, H {{ {body} }}"
            )
        };
        let code = lower::compile_with(
            &implementing(
                "old",
                "public fn stx_account(): Result<bool, uint> { return ok(true); } \
                 @name(\"stacks-block-height\") readonly fn height_of(x: uint): Result<uint, uint> { return ok(x); } \
                 readonly fn mine(): Result<uint, uint> { return height_of(7u); }",
            ),
            7,
            Some(&known),
        )
        .unwrap()
        .program
        .text;
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        for expected in [
            "(define-public (stx-account) (ok true))",
            "(define-read-only (mine) (stacks-block-height u7))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        for (src, at, message) in [
            (implementing("new", "public fn stx_account(): Result<bool, uint> { return ok(true); }"), "stx_account()",
             "a name reserved by Clarity (native function): the deployment would fail; rename the declaration; a public or readonly function takes it only to implement the method of that name of a trait defined in Clarity 1, which the contract implements"),
            (implementing("old", "private fn stx_account(): Result<bool, uint> { return ok(true); }"), "stx_account()",
             "rename the declaration"),
            (crate::ast::example("public fn stx_account(): Result<bool, uint> { return ok(true); }"), "stx_account()",
             "a trait defined in Clarity 1"),
            (implementing("old", "public fn stx_account(): Result<bool, uint> { return ok(true); } \
                                  public fn g(): Result<bool, uint> { return stx_account(); }"), "stx_account(); }",
             "`stx_account` is published as `stx-account`, the name of a native function of Clarity: in this contract, `(stx-account …)` applies the native"),
        ] {
            let (found, position) = failure(&src, Some(&known));
            assert!(found.contains(message), "{src} : {found}");
            assert!(position.starts_with(at), "{src} : {position}");
        }
        // Fields live in their tuple: any name is accepted there.
        let code = compact(
            "readonly fn f(a: { list: uint, is_ok: bool }): uint { return { get: a.list }.get; }",
        );
        assert!(
            code.contains("(f (a { list: uint, is-ok: bool })) (get get { get: (get list a) })"),
            "{code}"
        );
        // `_x` on a parameter of a public or readonly function publishes `x_` (v0.14), as on a
        // private one, and `@name` keeps a root in the ABI.
        let code = compact(
            "public fn transfer(_amount: uint, _memo: Buff<34>?): Result<bool, uint> { return err(1u); } \
             readonly fn get_txid(@name(\"tx\") raw_tx: Buff<64>, _at: uint): Buff<32> { return raw_tx.sha256(); }",
        );
        for expected in [
            "(define-public (transfer (amount_ uint) (memo_ (optional (buff 34)))) (err u1))",
            "(define-read-only (get-txid (tx (buff 64)) (at_ uint)) (sha256 tx))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // `state` and `from` are names wherever no declaration or import expects them (v0.14).
        let code = compact(
            "state count: uint = 0u; \
             private fn step(state: { from: uint, done: bool }): { from: uint, done: bool } { let from = state.from; return { ...state, from: from + 1u }; }",
        );
        assert!(
            code.contains("(define-private (step (state { from: uint, done: bool })) (let ((from (get from state))) (merge state { from: (+ from u1) })))"),
            "{code}"
        );
    }
    fn known() -> names::Externals {
        let mut known = names::Externals::default();
        let clarity = |source: &str| names::Interface::from_clarity(source);
        let token = "(define-trait sip-010-trait ((get-balance (principal) (response uint uint)) (transfer (uint principal principal) (response bool uint))))";
        for (id, source) in [
            ("clarity-coin", "(define-public (transfer (amount uint)) (ok true)) (define-read-only (get-balance (who principal)) (ok u0)) (define-private (hidden) u1)"),
            ("BNS-V2", "(define-read-only (get-bns-info (name uint)) (ok name))"),
            ("odd", "(define-public (get-owner) (ok u1)) (define-public (getOwner) (ok u2)) (define-trait my-trait ()) (define-trait myTrait ())"),
            ("stable-swap", "(define-public (swap) (ok true))"),
            ("stable_swap", "(define-public (swap) (ok true))"),
            ("SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard", token),
            ("traits", token),
        ] {
            known.contracts.insert(id.to_owned(), clarity(source));
        }
        known
    }
    #[test]
    fn external_names_are_resolved_against_the_real_ones() {
        let known = known();
        let src = "
            import { sip-010-trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
            import { sip_010_trait as Local } from .traits;
            import coin from .clarity_coin;
            contract Example implements .traits::sip-010-trait {
            public fn pay(ft: Trait<Fungible>, other: Trait<Local>, who: principal): Result<uint, uint> {
                .clarity_coin.transfer(1u)?;
                .clarity-coin.transfer(1u)?;
                coin.transfer(1u)?;
                .BNS-V2.get_bns_info(1u)?;
                other.transfer(1u, who, who)?;
                let partner = .clarity_coin;
                let same = coin;
                return ft.get_balance(who);
            }
        }";
        let code = lower::compile_with(src, 7, Some(&known))
            .unwrap()
            .program
            .text;
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        let path =
            "'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait";
        for expected in [
            format!("(impl-trait .traits.sip-010-trait) (use-trait Fungible {path})"),
            "(use-trait Local .traits.sip-010-trait)".to_owned(),
            "(pay (ft <Fungible>) (other <Local>) (who principal))".to_owned(),
            "(try! (contract-call? .clarity-coin transfer u1)) (try! (contract-call? .clarity-coin transfer u1)) (try! (contract-call? .clarity-coin transfer u1))".to_owned(),
            "(try! (contract-call? .BNS-V2 get-bns-info u1))".to_owned(),
            "(try! (contract-call? other transfer u1 who who))".to_owned(),
            "(let ((partner .clarity-coin) (same .clarity-coin)) (contract-call? ft get-balance who))".to_owned(),
        ] {
            assert!(code.contains(&expected), "{expected}\n{code}");
        }
        // A contract is designated by its spelling too, after an address.
        let src = "import { sip_010_trait as Sip010 } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip_010_trait_ft_standard;
            contract Example implements Sip010 {
                public fn f(t: Trait<Sip010>): Result<uint, uint> { return t.get_balance(tx.sender); }
            }";
        let code = lower::compile_with(src, 7, Some(&known))
            .unwrap()
            .program
            .text;
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            code.starts_with(&format!("(impl-trait {path}) (use-trait Sip010 {path})")),
            "{code}"
        );
    }
    #[test]
    fn external_names_without_a_match_are_refused_with_suggestions() {
        let known = known();
        for (body, at, message) in [
            ("public fn f(): Result<bool, uint> { return .clarity_coin.transfert(1u); }", "transfert(1u)",
             "`transfert` is absent from the public and readonly functions of `.clarity-coin`; close actual name: transfer; write `transfer`"),
            ("public fn f(): Result<uint, uint> { return .clarity_coin.hidden(); }", "hidden()", "`hidden` is absent from the public and readonly functions"),
            ("public fn f(): Result<bool, uint> { return .clarity_cion.transfer(1u); }", "clarity_cion.",
             "unknown contract `clarity_cion` (`clarity-cion`): neither a contract of the project nor a dependency of this name; close actual name: clarity-coin; write `.clarity_coin`"),
            // The conversion names one contract: `bns_v2` gives `bns-v2`.
            ("public fn f(): Result<uint, uint> { return .bns_v2.get_bns_info(1u); }", "bns_v2.",
             "unknown contract `bns_v2` (`bns-v2`): neither a contract of the project nor a dependency of this name; close actual name: BNS-V2; write `.BNS-V2`"),
            ("readonly fn f(): bool { return tx.sender == .bns_v2; }", "bns_v2;",
             "unknown contract `bns_v2` (`bns-v2`): no known contract has this name; close actual name: BNS-V2; write `.BNS-V2`"),
            // The conversion is exact: `sip010_trait` gives `sip010-trait`, another name.
            ("import { sip010_trait as T } from .traits;", "sip010_trait as",
             "`sip010_trait` becomes `sip010-trait`, absent from the traits of `.traits`; close actual name: sip-010-trait; write `sip_010_trait`"),
            ("import { sip009_trait as T } from .traits;", "sip009_trait as", "close actual name: sip-010-trait; write `sip_010_trait`"),
            ("import { sip_010_trait as T } from .trait;", "trait;", "unknown contract `trait`"),
            ("import { sip9 as T } from .traits;", "sip9 as", "`sip9` is absent from the traits of `.traits`"),
            ("import token from .tokens; readonly fn f(): principal { return token; }", "tokens;",
             "unknown contract `tokens`: neither a contract of the project nor a dependency of this name"),
            ("import { sip-010-trait as Sip } from .traits; public fn f(token: Trait<Sip>): Result<uint, uint> { return token.get_balance_of(tx.sender); }", "get_balance_of(",
             "`get_balance_of` becomes `get-balance-of`, absent from the trait `Sip`; close actual name: get-balance; write `get_balance`"),
            ("import { sip-010-trait as Sip } from .traits; public fn f(token: Trait<Sip>): Result<uint, uint> { return token.burn(1u); }", "burn(1u)",
             "available names: get-balance, transfer"),
            // Backticks give a name without Lucid spelling only.
            ("public fn f(): Result<bool, uint> { return .`clarity-coin`.transfer(1u); }", "`clarity-coin`",
             "`` `clarity-coin` ``: backticks designate a name without a Lucid spelling; write `clarity_coin`"),
            ("public fn f(): Result<bool, uint> { return .clarity_coin.`transfer`(1u); }", "`transfer`",
             "write `transfer`"),
            ("public fn f(): Result<uint, uint> { return .odd.`getOwner`(); }", "`getOwner`",
             "`` `getOwner` ``: backticks designate a name without a Lucid spelling; write `getOwner`"),
            // A name of another contract keeps its capitals (step 17h): one that is not the
            // name of the contract designates nothing, and the real names close to it say what
            // to write.
            ("public fn f(): Result<uint, uint> { return .odd.getOwnr(); }", "getOwnr()",
             "`getOwnr` is absent from the public and readonly functions of `.odd`"),
            ("public fn f(): Result<bool, uint> { return .clarityCoin.transfer(1u); }", "clarityCoin.",
             "unknown contract `clarityCoin`: neither a contract of the project nor a dependency of this name; close actual name: clarity-coin; write `.clarity_coin`"),
            ("public fn f(): Result<uint, uint> { return .bnsV2.get_bns_info(1u); }", "bnsV2.",
             "unknown contract `bnsV2`: neither a contract of the project nor a dependency of this name; close actual name: BNS-V2; write `.BNS-V2`"),
            ("public fn f(): Result<uint, uint> { return .odd.GetOwner(); }", "GetOwner()",
             "`GetOwner` is absent from the public and readonly functions of `.odd`; close actual names: get-owner (`get_owner`), getOwner (`getOwner`)"),
            ("import { sip_010Trait as T } from .traits;", "sip_010Trait as",
             "`sip_010Trait` becomes `sip-010Trait`, absent from the traits of `.traits`; close actual name: sip-010-trait; write `sip_010_trait`"),
            ("import { sip-010-trait as Sip } from .traits; public fn f(token: Trait<Sip>): Result<uint, uint> { return token.getBalance(tx.sender); }", "getBalance(",
             "`getBalance` is absent from the trait `Sip`; close actual name: get-balance; write `get_balance`"),
        ] {
            let (found, position) = failure(&crate::ast::example(body), Some(&known));
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
    }
    #[test]
    fn a_spelling_designates_the_real_name_its_conversion_gives() {
        let known = known();
        // `get_owner` gives `get-owner`: no ambiguity with `getOwner`, written as published
        // (step 17h). A name written with its hyphens is the real one.
        let src = "import { my_trait as T, myTrait as U } from .odd; contract Example {
            public fn f(t: Trait<T>, u: Trait<U>): Result<uint, uint> {
                .stable_swap.swap()?; .stable-swap.swap()?; .`stable_swap`.swap()?;
                .odd.get_owner()?;
                return .odd.getOwner();
            } }";
        let code = lower::compile_with(src, 7, Some(&known))
            .unwrap()
            .program
            .text;
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        for expected in [
            "(use-trait T .odd.my-trait)",
            "(use-trait U .odd.myTrait)",
            "(try! (contract-call? .stable-swap swap)) (try! (contract-call? .stable-swap swap)) (try! (contract-call? .stable_swap swap))",
            "(try! (contract-call? .odd get-owner)) (contract-call? .odd getOwner)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn names_unknown_while_compiling_get_the_plain_conversion() {
        let known = known();
        let src = "
            import { oracle_trait as Oracle } from 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.price_oracle;
            import { ft-trait as Legacy } from 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.Wrapped-Bitcoin;
            contract Example {
            const PARTNER = .not_deployed_yet;
            public fn f(o: Trait<Oracle>, l: Trait<Legacy>, who: principal): Result<uint, uint> {
                'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.pox4.stack_stx(1u)?;
                let same = o;
                return o.get_price(who);
            }
        }";
        // With or without known contracts: nothing here is known.
        for env in [None, Some(&known)] {
            let code = lower::compile_with(src, 7, env).unwrap().program.text;
            let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
            for expected in [
                "(use-trait Oracle 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.price-oracle.oracle-trait)",
                "(use-trait Legacy 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.Wrapped-Bitcoin.ft-trait)",
                "(define-constant PARTNER .not-deployed-yet)",
                "(contract-call? 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.pox4 stack-stx u1)",
                "(contract-call? o get-price who)",
            ] {
                assert!(code.contains(expected), "{expected}\n{code}");
            }
        }
        // At the boot address, which holds contracts known to the compiler (v0.15), a name that
        // folds to one of them is that one or an error; another one is converted as well.
        let boot = "public fn f(): Result<bool, uint> { 'SP000000000000000000002Q6VF78.pox4.stack_stx(1u)?; return ok(true); }";
        let e = lower::compile_with(&format!("contract Example {{ {boot} }}"), 7, Some(&known))
            .err()
            .unwrap();
        assert_eq!(e.message, "unknown contract `pox4`: no known contract has this name; close actual name: pox-4; write `'SP000000000000000000002Q6VF78.pox_4`");
        let other = "public fn f(): Result<bool, uint> { 'SP000000000000000000002Q6VF78.sip_031.claim()?; return ok(true); }";
        let code = lower::compile_with(&format!("contract Example {{ {other} }}"), 7, Some(&known))
            .unwrap()
            .program
            .text;
        assert!(code.contains("(contract-call? 'SP000000000000000000002Q6VF78.sip-031 claim)"));
        // Without known contracts a contract of the same deployer is converted as well.
        let code =
            compile("public fn f(): Result<uint, uint> { return .remote_vault.get_total(); }")
                .unwrap();
        assert!(code.contains("(contract-call? .remote-vault get-total)"));
    }
    // The contracts that Clarinet provides are known to the compiler (v0.15, step 15a-2): a call
    // is checked by Lucid, its result types the literal next to it, and its type gives a lone `?`
    // the form of hand-written Clarity (E8).
    #[test]
    fn calls_to_the_contracts_clarinet_provides_are_checked() {
        let known = names::Externals::default();
        let src = |body: &str| {
            format!(
                "import pox_5 from 'SP000000000000000000002Q6VF78.pox-5;
                 import sbtc from 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token;
                 contract Example {{ {body} }}"
            )
        };
        let compiled = |body: &str| lower::compile_with(&src(body), 7, Some(&known));
        let refused = |body: &str| compiled(body).err().unwrap().message;
        assert_eq!(
            refused("readonly fn f(): uint { return pox_5.bond_period_to_burn_heigth(0); }"),
            "`bond_period_to_burn_heigth` becomes `bond-period-to-burn-heigth`, absent from the \
             public and readonly functions of `'SP000000000000000000002Q6VF78.pox-5`; close actual \
             name: bond-period-to-burn-height; write `bond_period_to_burn_height`"
        );
        assert_eq!(
            refused("public fn f(to: principal): Result<bool, uint> { return sbtc.transfer(1, tx.sender, to); }"),
            "`'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token.transfer` expects 4 arguments \
             (amount: uint, sender: principal, recipient: principal, memo: Buff<34>?), found 3"
        );
        assert_eq!(
            refused("readonly fn f(): bool { return pox_5.bond_period_to_burn_height(0); }"),
            "return type: `f` is declared to return bool, but this value is of type uint"
        );
        let code = |body: &str| {
            let text = compiled(body).unwrap().program.text;
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        assert!(code(
            "readonly fn f(): uint { return pox_5.bond_period_to_burn_height(0) + 1; }"
        )
        .contains(
            "(+ (contract-call? 'SP000000000000000000002Q6VF78.pox-5 bond-period-to-burn-height u0) u1)"
        ));
        assert!(code(
            "public fn f(to: principal, n: uint): Result<bool, uint> { if n > 0 { sbtc.transfer(n, tx.sender, to, none)?; } return ok(true); }"
        )
        .contains(
            "(and (> n u0) (try! (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token transfer n tx-sender to none)))"
        ));
    }
    #[test]
    fn deployment_names_and_interfaces_come_from_the_source() {
        let src = "contract ClarityCoin {
            trait ft_trait { fn get_balance(who: principal): Result<uint, uint>; }
            readonly fn get_balance(who: principal): Result<uint, uint> { return ok(0u); }
            private fn hidden_helper(): uint { return 1u; }
            clarity { (define-public (raw-entry) (ok true)) }
        }";
        let module = parser::Parser::parse(src).unwrap();
        assert_eq!(names::label(&module.name.text), "clarity-coin");
        let interface = names::Interface::from_module(&module);
        let functions: Vec<_> = interface.functions.iter().map(String::as_str).collect();
        assert_eq!(functions, ["get-balance", "raw-entry"]);
        assert!(interface.traits["ft-trait"].contains("get-balance"));
        // The label is a Lucid name: the deployment name comes from the manifest.
        let exact = parser::Parser::parse("contract `Wrapped_BTC` { }")
            .err()
            .unwrap();
        assert!(exact
            .message
            .contains("the contract is named without backticks"));
    }
    fn compact_source(src: &str) -> String {
        let code = lower::compile(src, 7).unwrap_or_else(|e| panic!("{src} : {e}"));
        code.program
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    #[test]
    fn if_let_uses_one_match_and_retains_unchecked_statements() {
        let code = compile(
            "private fn source(): uint? { return some(4u); }
            private fn test(): uint { if let some(n) = source() { print(n); } return 0u; }",
        )
        .unwrap();
        let compact = code.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(compact.contains("(match (source) n (begin (print n) true) true)"));
    }
    #[test]
    fn if_let_takes_an_else_and_opens_a_response() {
        for (body, expected) in [
            (
                "public fn f(o: uint?): Result<uint, uint> { if let some(v) = o { print(v); } else { print(0); } return ok(1); }",
                "(match o v (begin (print v) true) (begin (print 0) true))",
            ),
            (
                "public fn f(o: uint?, c: bool): Result<uint, uint> { if let some(v) = o { print(v); } else if c { print(1); } return ok(1); }",
                "(match o v (begin (print v) true) (and c (begin (print 1) true)))",
            ),
            // The other side of a response gets a fresh binding.
            (
                "public fn f(r: Result<uint, uint>): Result<uint, uint> { if let ok(v) = r { print(v); } return ok(1); }",
                "(match r v (begin (print v) true) lucid-err-0 true)",
            ),
            (
                "public fn f(r: Result<uint, uint>): Result<uint, uint> { if let err(e) = r { print(e); } return ok(1); }",
                "(match r lucid-ok-0 true e (begin (print e) true))",
            ),
            // As a value, each branch gives one.
            (
                "readonly fn f(o: uint?, p: uint?): uint { return if let some(v) = o { v } else if let some(w) = p { w } else { 0 }; }",
                "(match o v v (match p w w u0))",
            ),
            (
                "readonly fn f(r: Result<uint, bool>): uint { let y = if let ok(v) = r { v } else { 0 }; return y; }",
                "(let ((y (match r v v lucid-err-0 u0))) y)",
            ),
            // S1: in a terminal block, the rest of the block is the branch that continues.
            (
                "public fn f(o: uint?): Result<uint, uint> { if let some(v) = o { print(v); return ok(v); } return ok(0); }",
                "(match o v (begin (print v) (ok v)) (ok u0))",
            ),
            (
                "public fn f(r: Result<uint, uint>): Result<uint, uint> { if let err(e) = r { return err(e); } return ok(0); }",
                "(match r lucid-ok-0 (ok u0) e (err e))",
            ),
            // S2 elsewhere: the branch that returns ends with (asserts! false e).
            (
                "public fn f(o: uint?, c: bool): Result<uint, uint> { if c { if let some(v) = o { return ok(v); } } return ok(0); }",
                "(and c (begin (match o v (asserts! false (ok v)) true) true))",
            ),
        ] {
            let code = compact(body);
            assert!(code.contains(expected), "{body}\n{code}");
        }
    }
    #[test]
    fn a_match_used_as_a_statement_takes_instructions() {
        for (body, expected) in [
            // An arm written as one instruction is lowered alone (C7).
            (
                "const E = err(1); state log: uint = 0; public fn f(o: uint?): Result<bool, uint> { match o { some(v) => require(v > 1, E), none => log = 2, } return ok(true); }",
                "(match o v (asserts! (> v u1) E) (var-set log u2))",
            ),
            (
                "state log: uint = 0; public fn f(o: uint?): Result<bool, uint> { match o { some(v) => print(v), none => { log = 0; } } return ok(true); }",
                "(match o v (begin (print v) true) (var-set log u0))",
            ),
            (
                "state log: uint = 0; public fn f(r: Result<uint, uint>): Result<uint, uint> { match r { err(e) => { log = e; }, ok(v) => return ok(v), } return ok(log); }",
                // The arm that continues binds `e`: the rest stays out of it (S2).
                "(match r v (asserts! false (ok v)) e (var-set log e)) (ok (var-get log))",
            ),
            // A match of values keeps its form, `;` after it.
            (
                "public fn f(memo: Buff<34>?): Result<bool, uint> { match memo { some(t) => print(t), none => 0x, }; return ok(true); }",
                "(match memo t (print t) 0x)",
            ),
        ] {
            let code = compact(body);
            assert!(code.contains(expected), "{body}\n{code}");
        }
    }
    #[test]
    fn dedicated_messages_replace_identifier_expected() {
        for (body, message) in [
            ("readonly fn f(t: { a: uint, b: uint }): uint { let { a, b } = t; return a; }", "`let a = t.a; let b = t.b;`"),
            ("readonly fn f(o: uint?): uint { if let none = o { return 0; } return 1; }", "`if let none` does not exist"),
            ("readonly fn f(o: uint?): uint { if let Some(v) = o { return v; } return 0; }", "patterns are written in lowercase"),
            ("public fn f(c: bool): Result<bool, uint> { if c { print(1); }; else { print(2); } return ok(true); }", "else without if"),
            ("readonly fn f(n: uint): uint { let mut v = n; return v; }", "`let mut`"),
            ("public fn f(m: Buff<34>?): Result<bool, uint> { match m { some(t) => print(t), none => 0x, } return ok(true); }", "expected `;` after this match used as a statement"),
            ("readonly fn f(n: uint): uint { return match n { 0 => 1, _ => 2 }; }", "To compare values, write if / else if"),
            ("readonly fn f(o: uint?): uint { let y = if let some(v) = o { v }; return y; }", "expected `else`: an if let used as a value"),
            ("const E = err(1); readonly fn f(o: uint?): bool { let y = match o { some(v) => require(v > 1, E), none => require(true, E) }; return y; }", "a match of statements is only used as a statement"),
        ] {
            let error = compile(body).expect_err(body);
            assert!(error.contains(message), "{body} : {error}");
        }
    }
    #[test]
    fn if_let_enforces_block_scope_and_statement_syntax() {
        for body in [
            "if let some(n) = a { } return n;",
            "if let some(a) = a { } return 1u;",
            "if let some(n) = a { print(n) } return 1u;",
            "if let some(n) = a { return n; } return n;",
            "if let ok(n) = a { } return 1u;",
            "return if let some(n) = a { n };",
        ] {
            assert!(
                compile(&format!("private fn f(a: uint?): uint {{ {body} }}")).is_err(),
                "{body}"
            );
        }
    }
    fn compact(body: &str) -> String {
        let code = compile(body).unwrap_or_else(|e| panic!("{body} : {e}"));
        code.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn inferred_literals_are_emitted_as_uint_and_the_others_as_written() {
        let code = compact(
            "const E = err(100); const STEP = 5; state n: uint = 0; state i: int = 0;
             map m: Map<uint, uint>;
             public fn f(a: uint): Result<uint, uint> {
                 require(a > 0, E);
                 n = n + 1; i = i + STEP - 2;
                 let fee = 3;
                 m.set(1, a * fee);
                 return ok((m[2] ?? 4) + 5u + [6, a].len());
             }
             readonly fn g(): int { return 7 + -8; }",
        );
        for expected in [
            "(define-constant E (err u100))",
            "(define-constant STEP 5)",
            "(define-data-var n uint u0)",
            "(define-data-var i int 0)",
            "(asserts! (> a u0) E)",
            "(var-set n (+ (var-get n) u1))",
            "(var-set i (- (+ (var-get i) STEP) 2))",
            "(let ((fee u3))",
            "(map-set m u1 (* a fee))",
            "(ok (+ (+ (default-to u4 (map-get? m u2)) u5) (len (list u6 a))))",
            "(+ 7 -8)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn consecutive_bindings_share_one_let_and_never_move_past_a_statement() {
        let body = "state total: uint = 0;
             map ledger: Map<uint, uint>;
             private fn refuse(n: uint): Result<uint, uint> { total = total + 1u; return err(n); }
             public fn bound(r: Result<uint, uint>): Result<uint, uint> {
                 let a = r?;
                 let b = ledger[a] ?? return err(2u);
                 let c = a + b;
                 return ok(c);
             }
             public fn between(a: uint): Result<uint, uint> {
                 let x = a + 1u;
                 require(x > 2u, err(1u));
                 let y = x * 2u;
                 total = y;
                 let z = y + 1u;
                 return ok(z);
             }
             public fn s1(a: uint, o: uint?): Result<uint, uint> {
                 let x = a + 1u;
                 if let some(v) = o { return ok(v); }
                 let y = x + 2u;
                 let w = y + 3u;
                 return ok(w);
             }
             private fn pick(o: Result<uint, uint>?, a: uint): Result<uint, uint> {
                 let x = a + 1u;
                 return o ?? return refuse(x);
             }
             private fn inner(o: Result<uint, uint>?, a: uint): Result<uint, uint> {
                 let x = a + 1u;
                 let y = o ?? return refuse(x);
                 return y;
             }";
        let code = compact(body);
        for expected in [
            // Bindings that follow one another share one `let`, in their order, exits included.
            "(let ((a (try! r)) (b (unwrap! (map-get? ledger a) (err u2))) (c (+ a b))) (ok c))",
            // A statement between two bindings keeps them apart: `require`, an assignment.
            "(let ((x (+ a u1))) (asserts! (> x u2) (err u1)) (let ((y (* x u2))) (var-set total y) \
             (let ((z (+ y u1))) (ok z))))",
            // S1 takes the rest into a branch: the bindings after it share a `let` there.
            "(let ((x (+ a u1))) (match o v (ok v) (let ((y (+ x u2)) (w (+ y u3))) (ok w))))",
            // The `let` of a lazy exit that is the rest joins it, in the same order; the `let`
            // in the value of a binding stays where it is.
            "(let ((x (+ a u1)) (lucid-x-0 o)) (asserts! (is-some lucid-x-0) (refuse x)) \
             (unwrap-panic lucid-x-0))",
            "(let ((x (+ a u1)) (y (let ((lucid-x-1 o)) (asserts! (is-some lucid-x-1) (refuse x)) \
             (unwrap-panic lucid-x-1)))) y)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // The merged `let` stands where its first binding is written, each binding where it is.
        let src = crate::ast::example(body);
        let program = lower::compile(&src, 7).unwrap().program;
        let at = |needle: &str| program.source_at(program.text.find(needle).unwrap());
        assert!(src[at("(let ((a (try!")..].starts_with("let a = r?;"));
        assert!(src[at("(b (unwrap!")..].starts_with("let b = ledger[a]"));
        assert!(src[at("(c (+ a b))")..].starts_with("let c = a + b;"));
        // One binding per line, each under the first, as hand-written Clarity aligns them; a
        // single binding stays on the line of its `let`.
        assert!(program.text.contains(
            "  (let ((a (try! r))\n        (b (unwrap! (map-get? ledger a) (err u2)))\n        \
             (c (+ a b)))\n    (ok c)))"
        ));
        assert!(program
            .text
            .contains("  (let ((x (+ a u1)))\n    (asserts! (> x u2) (err u1))\n"));
        let line = program
            .text
            .lines()
            .find(|l| l.contains("(let ((y (+ x u2))"))
            .unwrap();
        let column = line.find("(y").unwrap();
        assert!(program
            .text
            .contains(&format!("{line}\n{}(w (+ y u3)))", " ".repeat(column))));
    }
    #[test]
    fn a_block_of_one_require_or_assignment_before_true_is_that_form() {
        let code = compact(
            "const ERR_REVOKED = err(1u);
             state x: uint = 0;
             state y: uint = 0;
             map m: Map<uint, uint>;
             public fn iflet(o: { revoked: bool }?): Result<bool, uint> {
                 if let some(c) = o { require(!c.revoked, ERR_REVOKED); }
                 return ok(true);
             }
             public fn matched(o: { revoked: bool }?): Result<bool, uint> {
                 match o { some(c) => { require(!c.revoked, ERR_REVOKED); }, none => {} }
                 return ok(true);
             }
             public fn assigned(c: bool, k: uint): Result<bool, uint> {
                 if c { x = 1; }
                 if c { m[k] = 2; } else { y += 2; }
                 if let some(v) = m[k] { m.set(k, v + 1); }
                 if c { if k > 9 { return err(9u); } }
                 return ok(true);
             }
             public fn kept(c: bool, k: uint): Result<bool, uint> {
                 if c { let _ = m.insert(k, 1); }
                 if c { m.delete(k); }
                 if c { print(k); }
                 if c { x = 1; y = 2; }
                 if c { if k > 1 { x = 3; return err(4u); } }
                 if c { if let some(w) = m[k] { x = w; return err(5u); } }
                 let v = if c { x = 5; true } else { false };
                 return ok(v);
             }
             private fn note(a: uint): bool { x = a; return true; }
             private fn mark(k: uint): bool { m[k] = 1; return true; }
             private fn positive(k: uint): bool { require(k > 0, false); return true; }
             private fn pick(c: bool): bool { if c { x = 1; return true; } return false; }
             private fn refused(a: uint): bool { x = a; return false; }
             private fn passed(a: uint, b: bool): bool { x = a; return b; }
             private fn dropped(k: uint): bool { m.delete(k); return true; }
             private fn shown(a: uint): bool { print(a); return true; }",
        );
        for expected in [
            // `require`, an assignment, `m.set` and a guard are a `bool` that is `true` whenever
            // they return: the branch is the form, as hand-written Clarity writes it (F3), and a
            // statement `if` without `else` an `and` (A1).
            "(match o c (asserts! (not (get revoked c)) ERR_REVOKED) true) (ok true)",
            "(define-public (matched (o (optional { revoked: bool }))) (begin (match o c \
             (asserts! (not (get revoked c)) ERR_REVOKED) true)",
            "(and c (var-set x u1))",
            "(if c (map-set m k u2) (var-set y (+ (var-get y) u2)))",
            "(match (map-get? m k) v (map-set m k (+ v u1)) true)",
            "(and c (asserts! (not (> k u9)) (err u9)))",
            "(and c (asserts! (not (> k u1)) (begin (var-set x u3) (err u4))))",
            // Not always `true` (`map-insert`, `map-delete`), not a `bool` (`print`), several
            // forms or an exit: the `begin` stays.
            "(and c (let ((lucid-unused-0 (map-insert m k u1))) true))",
            "(and c (begin (map-delete m k) true))",
            "(and c (begin (print k) true))",
            "(and c (begin (var-set x u1) (var-set y u2) true))",
            "(and c (begin (match (map-get? m k) w (begin (var-set x w) (asserts! false (err u5))) true) \
             true))",
            // A value block that gives the literal `true` after one of these forms is that form.
            "(let ((v (and c (var-set x u5)))) (ok v))",
            // A body or a terminal branch that returns the literal `true` after one of these
            // forms is that form; any other value, or another form, keeps the `begin`.
            "(define-private (note (a uint)) (var-set x a))",
            "(define-private (mark (k uint)) (map-set m k u1))",
            "(define-private (positive (k uint)) (asserts! (> k u0) false))",
            "(define-private (pick (c bool)) (if c (var-set x u1) false))",
            "(define-private (refused (a uint)) (begin (var-set x a) false))",
            "(define-private (passed (a uint) (b bool)) (begin (var-set x a) b))",
            "(define-private (dropped (k uint)) (begin (map-delete m k) true))",
            "(define-private (shown (a uint)) (begin (print a) true))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn a_statement_if_around_one_try_is_that_try() {
        let code = compact(
            "const E = err(1u);
             state x: uint = 0;
             private fn b(n: uint): Result<bool, uint> { require(n < 9, E); return ok(n > 1); }
             private fn u(n: uint): Result<uint, uint> { require(n < 9, E); return ok(n); }
             private fn i(n: uint): Result<int, uint> { require(n < 9, E); return ok(-1); }
             private fn o(n: uint): Result<uint?, uint> { require(n < 9, E); return ok(some(n)); }
             private fn p(n: uint): Result<principal, uint> { require(n < 9, E); return ok(tx.sender); }
             private fn t(n: uint): Result<{ a: uint }, uint> { require(n < 9, E); return ok({ a: n }); }
             private fn s(n: uint): Result<Ascii<2>, uint> { require(n < 9, E); return ok(\"ab\"); }
             private fn maybe(n: uint): uint? { return some(n); }
             public fn taken(c: bool, d: bool, n: uint, r: Result<bool, uint>): Result<bool, uint> {
                 if c { b(n)?; }
                 if d { u(n)?; }
                 if c { i(n)?; }
                 if d { o(n)?; }
                 if c { } else { u(n + 1)?; }
                 if d { u(n + 2)?; } else { }
                 if c { r?; }
                 if c { return E; } else if d { u(n + 3)?; }
                 return ok(true);
             }
             private fn optional(c: bool, n: uint): uint? {
                 if c { maybe(n)?; }
                 return some(n);
             }
             public fn kept(c: bool, d: bool, n: uint, v: uint?): Result<bool, uint> {
                 if c { p(n)?; }
                 if c { t(n)?; }
                 if c { s(n)?; }
                 if c { .vault.pay(n)?; }
                 if c { b(n)?; u(n)?; }
                 if c { x = n; b(n)?; }
                 if c { b(n)?; } else { x = 2; }
                 if c { b(n)?; } else if d { u(n)?; }
                 if let some(w) = v { u(w)?; }
                 match v { some(w) => { b(w)?; }, none => {} }
                 if c { u(n) ?? return E; }
                 if c { o(n)!; }
                 return ok(true);
             }",
        );
        for expected in [
            // `x?;` alone in a branch is `(try! x)`, the other branch the constant of its type
            // (E8): `u0`, `0`, `none`; a missing or empty block alike, on either side, and the
            // `if` left after a guard of an `else if` chain. For a bool, `(and c (try! x))` (A1).
            "(begin (and c (try! (b n))) (if d (try! (u n)) u0) (if c (try! (i n)) 0) \
             (if d (try! (o n)) none) (if c u0 (try! (u (+ n u1)))) (if d (try! (u (+ n u2))) u0) \
             (and c (try! r)) (asserts! (not c) E) (if d (try! (u (+ n u3))) u0) (ok true))",
            // `?` on an optional: the type of its content.
            "(define-private (optional (c bool) (n uint)) (begin (if c (try! (maybe n)) u0) (some n)))",
            // No constant of its own (a principal, a tuple, a string), a type the checker does not
            // know (a contract it does not compile), more than `x?;`, two branches with
            // statements, an `else if`, `if let`, `match`, `?? return` and `!`: the general form,
            // an `and` where the other branch is missing (A1).
            "(and c (begin (try! (p n)) true))",
            "(and c (begin (try! (t n)) true))",
            "(and c (begin (try! (s n)) true))",
            "(and c (begin (try! (contract-call? .vault pay n)) true))",
            "(and c (begin (try! (b n)) (try! (u n)) true))",
            "(and c (begin (var-set x n) (try! (b n)) true))",
            "(if c (begin (try! (b n)) true) (var-set x u2))",
            "(if c (begin (try! (b n)) true) (and d (begin (try! (u n)) true)))",
            "(match v w (begin (try! (u w)) true) true)",
            "(match v w (begin (try! (b w)) true) true)",
            "(and c (begin (unwrap! (u n) E) true))",
            "(and c (begin (unwrap-panic (o n)) true))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn ignored_bindings_get_a_clarity_name_of_their_own() {
        let code = compact(
            "token coin: Fungible;
             private fn g(_memo: Buff<4>): bool { return true; }
             public fn f(o: uint?, r: Result<uint, uint>, memo: Buff<4>): Result<bool, uint> {
                 let _ = coin.mint(1, tx.sender);
                 let _kept = coin.mint(2, tx.sender);
                 let kept = g(memo);
                 if let some(_) = o { print(1); }
                 return ok(match r { ok(_value) => kept, err(_) => false });
             }",
        );
        for expected in [
            // A leading `_` is published as a trailing one: `_kept` and `kept` coexist.
            "(define-private (g (memo_ (buff 4))) true)",
            "(define-public (f (o (optional uint)) (r (response uint uint)) (memo (buff 4)))",
            "(let ((lucid-unused-0 (ft-mint? coin u1 tx-sender)) (kept_ (ft-mint? coin u2 tx-sender)) (kept (g memo)))",
            "(match o lucid-unused-1 (begin (print 1) true) true)",
            "(match r value_ kept lucid-unused-2 false)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // `_` binds nothing and `_x` is ignored on purpose: neither is read.
        assert!(compile("readonly fn f(a: uint): uint { let _ = a; return _; }").is_err());
        let error = compile("readonly fn f(a: uint): uint { let _b = a; return _b; }").unwrap_err();
        assert!(
            error.contains("`_b` is marked ignored: remove the `_`"),
            "{error}"
        );
    }
    #[test]
    fn return_in_a_value_position_is_refused_at_the_keyword() {
        let src = "contract Example { readonly fn f(c: bool): uint {
            let y = if c { return 1u; } else { 2u };
            return y + 100u; } }";
        let error = lower::compile(src, 7).err().unwrap();
        assert!(error.message.contains(
            "return ends a block whose value is read (here: the value of `y`): Clarity has no \
             value `never`"
        ));
        assert!(src[error.at..].starts_with("return 1u;"));
        // What reads the value is named.
        for (body, reader) in [
            ("readonly fn f(c: bool): uint { return 1u + (if c { return 1u; } else { 2u }); }", "an operand of `+`"),
            ("readonly fn f(c: bool): uint { return g(if c { return 1u; } else { 2u }); }
             readonly fn g(x: uint): uint { return x; }", "an argument of `g`"),
            ("readonly fn f(c: bool): uint { let y = { a: if c { return 1u; } else { 2u } }; return y.a; }", "the field `a`"),
            ("readonly fn f(a: uint?): uint { let y = match a { some(v) => { return v; }, none => 0u }; return y; }", "the value of `y`"),
            ("readonly fn f(a: uint?): uint { return (match a { some(v) => { return v; }, none => 0u }) ?? 1u; }", "an operand of `??`"),
            ("readonly fn f(c: bool): bool { return !(if c { return true; } else { false }); }", "the operand of `!`"),
            ("state s: uint = 0u; public fn f(c: bool): Result<uint,uint> { s = if c { return ok(1u); } else { 2u }; return ok(s); }", "the value assigned to `s`"),
            ("public fn f(c: bool): Result<uint,uint> { require(if c { return ok(1u); } else { true }, err(2u)); return ok(3u); }", "the condition of require"),
            ("readonly fn f(c: bool): uint { let y = if c { if c { return 1u; } else { return 2u; } } else { 3u }; return y; }", "the value of `y`"),
            ("readonly fn f(c: bool): uint { if c { return 1u; } else { 2u }; return 3u; }", "a statement whose branches end with values"),
        ] {
            let error = compile(body).expect_err(body);
            assert!(
                error.contains(&format!("return ends a block whose value is read (here: {reader})")),
                "{body} : {error}"
            );
        }
        // Every branch returns: what follows cannot run.
        let error = compile(
            "readonly fn f(c: bool): uint { if c { return 1u; } else { return 2u; }; return 3u; }",
        )
        .unwrap_err();
        assert!(
            error.contains("unreachable statement: all the preceding branches end with return"),
            "{error}"
        );
        // A guard in a block whose value is read leaves the function before the value (M4).
        assert!(compact(
            "readonly fn f(c: bool): uint { let y = if c { if c { return 1u; } 2u } else { 3u }; return y; }"
        )
        .contains("(let ((y (if c (begin (asserts! (not c) u1) u2) u3))) y)"));
    }
    #[test]
    fn return_keeps_its_meaning_in_terminal_branches() {
        assert!(compact(
            "readonly fn f(c: bool): uint { return if c { return 1u; } else { 2u }; }"
        )
        .contains("(if c u1 u2)"));
        assert!(compact(
            "readonly fn f(c: bool): uint { if c { return 1u; } else { return 2u; } }"
        )
        .contains("(if c u1 u2)"));
        assert!(compact(
            "readonly fn f(a: uint?, c: bool): uint {
                match a { some(v) => { if c { return v; } else { return 0u; } }, none => 9u } }"
        )
        .contains("(match a v (if c v u0) u9)"));
    }
    #[test]
    fn guards_lower_to_asserts_or_to_the_rest_as_else_branch() {
        let code = compact(
            "state s: uint = 0u;
             public fn f(n: uint, c: bool): Result<uint, uint> {
                 if n == 0u { return err(1u); }
                 if n != 4u { return err(2u); }
                 if !c { return err(3u); }
                 let twice = n * 2u;
                 if twice > 10u { s = twice; return ok(0u); }
                 s = 1u;
                 return ok(twice);
             }",
        );
        assert!(code.contains(
            "(begin (asserts! (not (is-eq n u0)) (err u1)) (asserts! (is-eq n u4) (err u2)) \
             (asserts! c (err u3)) (let ((twice (* n u2))) \
             (if (> twice u10) (begin (var-set s twice) (ok u0)) (begin (var-set s u1) (ok twice)))))"
        ));
        // A guard is accepted wherever the block value is the function result.
        let nested = compact(
            "readonly fn f(a: bool, b: bool): uint {
                 return if a { if b { return 1u; } 2u } else { 3u }; }",
        );
        assert!(nested.contains("(if a (begin (asserts! (not b) u1) u2) u3)"));
    }
    #[test]
    fn guards_and_returns_lower_in_every_instruction_block() {
        // Outside a terminal block, a guard is `asserts!` (N5, repro 17), and a branch that
        // returns after statements ends with `(asserts! false e)` (S2).
        for (body, expected) in [
            (
                "state s: uint = 0u; public fn f(c: bool): Result<uint,uint> { if c { if c { return ok(0u); } s = 1u; } return ok(2u); }",
                "(and c (begin (asserts! (not c) (ok u0)) (var-set s u1) true)) (ok u2)",
            ),
            (
                "public fn f(a: uint?): Result<uint,uint> { if let some(n) = a { if n > 1u { return ok(0u); } } return ok(2u); }",
                "(match a n (asserts! (not (> n u1)) (ok u0)) true) (ok u2)",
            ),
            (
                "state s: uint = 0u; public fn f(c: bool, d: bool): Result<uint,uint> { if d { if c { s = 1u; return ok(1u); } } return ok(2u); }",
                "(and d (asserts! (not c) (begin (var-set s u1) (ok u1)))) (ok u2)",
            ),
            (
                "public fn f(c: bool, d: bool, a: uint?): Result<uint,uint> { if d { if let some(n) = a { print(n); return ok(n); } } return ok(2u); }",
                "(and d (begin (match a n (begin (print n) (asserts! false (ok n))) true) true)) (ok u2)",
            ),
        ] {
            let code = compact(body);
            assert!(code.contains(expected), "{body}\n{code}");
        }
        // In a terminal block: a chain without else, a branch that returns and one that does
        // not, a chain whose branches all return.
        for (body, expected) in [
            (
                "public fn f(c: bool): Result<uint,uint> { if c { return ok(0u); } else if !c { return ok(1u); } return ok(2u); }",
                "(begin (asserts! (not c) (ok u0)) (asserts! c (ok u1)) (ok u2))",
            ),
            (
                "state s: uint = 0u; public fn f(c: bool): Result<uint,uint> { if c { s = 1u; } else { return ok(1u); } return ok(2u); }",
                "(if c (begin (var-set s u1) (ok u2)) (ok u1))",
            ),
            (
                "public fn f(a: uint?): Result<uint,uint> { if let some(n) = a { return ok(n); } return ok(2u); }",
                "(match a n (ok n) (ok u2))",
            ),
            (
                "public fn f(a: uint?): Result<uint,uint> { match a { some(n) => { return ok(n); }, none => { return err(1u); } } }",
                "(match a n (ok n) (err u1))",
            ),
        ] {
            let code = compact(body);
            assert!(code.contains(expected), "{body}\n{code}");
        }
        for (body, message) in [
            ("readonly fn f(c: bool): uint { if c { return 1u; } }", "expected a final value"),
            ("readonly fn f(c: bool): uint { if c { return 1u; print(2u); } return 3u; }", "unreachable statement: return ends the block"),
            ("readonly fn f(c: bool): uint { if c { return 1u; } else { return 2u; } print(3u); return 3u; }", "unreachable statement: all the preceding branches"),
        ] {
            let error = compile(body).expect_err(body);
            assert!(error.contains(message), "{body} : {error}");
        }
    }
    /// Runs `test` on a thread of 8 MB, the stack of `lucidc`'s main thread. A contract that
    /// nests deeply needs about 2 MB of stack to compile in a debug build, the whole stack of a
    /// test thread, and more on arm64.
    pub(crate) fn on_the_stack_of_lucidc(test: fn()) {
        std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(test)
            .expect("a thread")
            .join()
            .expect("the test");
    }
    #[test]
    fn an_if_whose_other_branch_is_true_or_false_is_and_or_or() {
        on_the_stack_of_lucidc(if_branches_true_or_false);
    }
    fn if_branches_true_or_false() {
        // A1 (v0.19): a statement `if` without `else` is `(and c …)`, its mirror `(or c …)`; a
        // value `if c { a } else { false }` of `bool` is `(and c a)`, `if c { true } else { b }`
        // `(or c b)`, a condition `&&` or `||` taking the branch as its last operand.
        let code = compact(
            "state s: uint = 0;
             public fn f(a: bool, b: bool, n: uint): Result<bool, uint> {
                 if a && b { s = n; }
                 if a { } else { s = 1; }
                 if a || b { } else { print(n); }
                 let x = if a && b { s = 2; n > 1 } else { false };
                 let y = if a { true } else { n > 3 };
                 let z = if a || b { true } else { b && n > 4 };
                 let w = if a { n > 5 } else { true };
                 let v = if a { false } else { n > 6 };
                 let u = if a { 1u } else { 0u };
                 return ok(x && y && z && w && v && u > 0);
             }",
        );
        for expected in [
            "(and a b (var-set s n))",
            "(or a (var-set s u1))",
            "(or a b (begin (print n) true))",
            "(let ((x (and a b (begin (var-set s u2) (> n u1)))) \
             (y (or a (> n u3))) \
             (z (or a b (and b (> n u4)))) \
             (w (if a (> n u5) true)) \
             (v (if a false (> n u6))) \
             (u (if a u1 u0)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // `if c { true } else { false }` is `c`; a branch kept that is a literal would be an
        // operand that Clarinet flags (`noop`), so that `if` stays.
        let code = compact(
            "readonly fn f(a: bool, b: bool): bool {
                 let p = if a { true } else { false };
                 let q = if a && b { true } else { false };
                 let r = if a { false } else { false };
                 let t = if a { true } else { true };
                 return p && q && r && t;
             }",
        );
        assert!(
            code.contains("(let ((p a) (q (and a b)) (r (if a false false)) (t (if a true true)))"),
            "{code}"
        );
        // An operand after the first that spans lines starts its own line; one on a line stays.
        let code = compile(
            "state s: uint = 0;
             public fn f(c: bool, n: uint): Result<bool, uint> {
                 if c && n > 1 { s = n; print(n); }
                 if c { s = 2; }
                 return ok(true);
             }",
        )
        .unwrap();
        assert!(
            code.contains(
                "    (and c (> n u1)\n      (begin\n        (var-set s n)\n        (print n)\n        true))\n    (and c (var-set s u2))\n"
            ),
            "{code}"
        );
        // A deep chain is printed in a time that grows with its length.
        let chain = (0..60).map(|i| format!("(n > {i} && ")).collect::<String>();
        let deep = format!(
            "readonly fn f(n: uint): bool {{ return {chain}true{}; }}",
            ")".repeat(60)
        );
        assert!(compile(&deep).is_ok());
    }
    #[test]
    fn if_without_else_is_a_statement_and_never_a_value() {
        let code = compact(
            "state s: uint = 0u;
             public fn f(n: uint): Result<bool, uint> {
                 if n > 5u { s = n; print(n); }
                 if n > 5u { }
                 if n > 5u { s = 1u; } else if n > 2u { s = 2u; } else { s = 3u; }
                 if n > 7u { s = 7u; } else if n > 6u { s = 6u; };
                 return ok(true);
             }",
        );
        for expected in [
            "(and (> n u5) (begin (var-set s n) (print n) true))",
            "(if (> n u5) true true)",
            "(if (> n u5) (var-set s u1) (if (> n u2) (var-set s u2) (var-set s u3)))",
            "(if (> n u7) (var-set s u7) (and (> n u6) (var-set s u6)))",
        ] {
            assert!(code.contains(expected), "{expected}");
        }
        for (body, message) in [
            ("readonly fn f(c: bool): uint { let y = if c { 1u }; return y; }", "expected `else`"),
            ("readonly fn f(c: bool): uint { return if c { 1u }; }", "expected `else`"),
            ("readonly fn f(c: bool): uint { let y = if c { 1u } else if c { 2u }; return y; }", "expected `else`"),
            ("readonly fn f(c: bool): bool { let y = if c { print(1u); }; return y; }", "is only used as a statement"),
            ("readonly fn f(c: bool): bool { return if c { print(1u); } else { print(2u); }; }", "is only used as a statement"),
            ("readonly fn f(c: bool): bool { return g(if c { print(1u); }); } readonly fn g(x: bool): bool { return x; }", "is only used as a statement"),
            ("readonly fn f(c: bool): uint { let y = if c { print(1u); } else { 2u }; return y; }", "inconsistent branches"),
            ("readonly fn f(c: bool): uint { if c { print(1u); } }", "expected a final value"),
            ("readonly fn f(a: uint?): uint { return if let some(n) = a { n }; }", "expected `else`: an if let used as a value"),
        ] {
            let error = compile(body).expect_err(body);
            assert!(error.contains(message), "{body} : {error}");
        }
    }
    #[test]
    fn else_if_chains_nest_and_stay_values() {
        on_the_stack_of_lucidc(else_if_chains_nest_and_stay_values_deep);
    }
    fn else_if_chains_nest_and_stay_values_deep() {
        let code = compact(
            "readonly fn f(n: uint): uint {
                 let grade = if n < 10u { 1u } else if n < 20u { 2u } else if n < 30u { 3u } else { 4u };
                 return grade + (if n == 0u { 0u } else { 1u });
             }",
        );
        assert!(code.contains(
            "(let ((grade (if (< n u10) u1 (if (< n u20) u2 (if (< n u30) u3 u4))))) \
             (+ grade (if (is-eq n u0) u0 u1)))"
        ));
        let chain = "if c { 1u } else ".repeat(64);
        let long = format!("readonly fn f(c: bool): uint {{ return {chain}{{ 0u }}; }}");
        assert!(compile(&long).is_ok());
        let longer = format!(
            "readonly fn f(c: bool): uint {{ return if c {{ 2u }} else {chain}{{ 0u }}; }}"
        );
        assert!(compile(&longer)
            .unwrap_err()
            .contains("else if chain too long"));
    }
    #[test]
    fn require_passes_the_error_value_as_written() {
        let code = compact(
            "const ERR_OWNER_ONLY = err(100u);
             const LIMIT = 5u;
             public fn f(n: uint): Result<uint, uint> {
                 require(tx.sender == contract.caller, ERR_OWNER_ONLY);
                 require(n > 0u, err(LIMIT));
                 require(n != 3u, ok(0u));
                 return ok(n);
             }
             readonly fn g(n: uint): uint { require(n < LIMIT, LIMIT); return n; }",
        );
        for expected in [
            "(define-constant ERR_OWNER_ONLY (err u100))",
            "(asserts! (is-eq tx-sender contract-caller) ERR_OWNER_ONLY)",
            "(asserts! (> n u0) (err LIMIT))",
            "(asserts! (not (is-eq n u3)) (ok u0))",
            "(define-read-only (g (n uint)) (begin (asserts! (< n LIMIT) LIMIT) n))",
        ] {
            assert!(code.contains(expected), "{expected}");
        }
    }
    #[test]
    fn a_bare_code_is_refused_as_the_exit_value_of_a_result_function() {
        let src = "contract Example { const OWNER_ONLY = 100u;
            public fn f(n: uint): Result<uint, uint> { require(n > 0u, OWNER_ONLY); return ok(n); } }";
        let error = lower::compile(src, 7).err().unwrap();
        assert!(error.message.contains("constant `OWNER_ONLY`"));
        assert!(error.message.contains("const E = err(100u);"));
        assert!(src[error.at..].starts_with("OWNER_ONLY); return"));
        for body in [
            "public fn f(n: uint): Result<uint, uint> { require(n > 0u, 5u); return ok(n); }",
            "public fn f(n: uint?): Result<uint, uint> { let v = n ?? return 5u; return ok(v); }",
            "const C = 5u; private fn f(n: uint?): Result<uint, uint> { return ok(n ?? return C); }",
        ] {
            let error = compile(body).expect_err(body);
            assert!(error.contains("must be a response"), "{body} : {error}");
        }
        // The type of a binding is left to Clarinet.
        assert!(compile(
            "const C = 5u; public fn f(n: uint, code: Result<uint, uint>): Result<uint, uint> {
                 require(n > 0u, code); return ok(n); }"
        )
        .is_ok());
    }
    #[test]
    fn exit_on_none_or_err_lowers_to_unwrap_in_any_expression_position() {
        let code = compact(
            "const ERR_UNKNOWN = err(404u);
             map ledger: Map<uint, uint>;
             state total: uint = 0u;
             private fn add(a: uint, b: uint): uint { return a + b; }
             public fn f(k: uint, r: Result<uint, bool>): Result<uint, uint> {
                 let balance = ledger[k] ?? return ERR_UNKNOWN;
                 let sum = add(balance, r ?? return err(1u));
                 total = ledger[sum] ?? return ok(0u);
                 if let some(n) = ledger[total] { total = ledger[n] ?? return err(2u); }
                 return ok({ v: ledger[1u] ?? ledger[2u] ?? return err(3u) }.v + (ledger[3u] ?? 4u));
             }
             readonly fn g(k: uint): uint { return (ledger[k] ?? return 0u) + 1u; }",
        );
        for expected in [
            "(let ((balance (unwrap! (map-get? ledger k) ERR_UNKNOWN)) (sum (add balance (unwrap! r (err u1)))))",
            "(var-set total (unwrap! (map-get? ledger sum) (ok u0)))",
            "(match (map-get? ledger (var-get total)) n (var-set total (unwrap! (map-get? ledger n) (err u2))) true)",
            "(match (map-get? ledger u1) lucid-opt-0 lucid-opt-0 (unwrap! (map-get? ledger u2) (err u3)))",
            "(default-to u4 (map-get? ledger u3))",
            "(define-read-only (g (k uint)) (+ (unwrap! (map-get? ledger k) u0) u1))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn exit_value_extends_to_the_end_of_the_expression() {
        // `??` has the lowest precedence on both sides, with or without `return`.
        let code = compact(
            "readonly fn f(a: uint?, b: uint): uint { return a ?? return b + 1u; }
             readonly fn g(a: uint?, b: uint?): uint { return a ?? return b ?? 2u; }",
        );
        // An addition may overflow: it is evaluated only when the function leaves.
        assert!(code.contains(
            "(let ((lucid-x-0 a)) (asserts! (is-some lucid-x-0) (+ b u1)) (unwrap-panic lucid-x-0))"
        ));
        assert!(code.contains("(unwrap! a (default-to u2 b))"));
    }
    #[test]
    fn exit_value_is_evaluated_only_when_the_function_leaves() {
        // `unwrap!` is a native function: the VM evaluates its exit value first. It keeps
        // the exit values whose evaluation cannot be observed.
        let code = compact(
            "const E = err(404u);
             state total: uint = 0u;
             map ledger: Map<uint, { amount: uint, tags: List<uint, 3> }>;
             public fn f(o: uint?, k: uint, c: bool): Result<uint, uint> {
                 let found = ledger[k];
                 let a = o ?? return E;
                 let b = o ?? return err(total);
                 let d = o ?? return err(k);
                 let g = o ?? return err((found ?? { amount: 1u, tags: [k, 2u] }).amount);
                 let i = o ?? return err(if c { 1u } else { 2u });
                 return ok(a + b + d + g + i);
             }
             readonly fn p(o: bool?, k: uint, c: bool): bool {
                 let v = o ?? return k > 2u && !c && tx.sender != contract.caller;
                 return v || (o ?? return ledger[k].is_some() == c);
             }",
        );
        for expected in [
            "(unwrap! o E)",
            "(unwrap! o (err (var-get total)))",
            "(unwrap! o (err k))",
            "(unwrap! o (err (get amount (default-to { amount: u1, tags: (list k u2) } found))))",
            "(let ((lucid-x-0 o)) (asserts! (is-some lucid-x-0) (err (if c u1 u2))) (unwrap-panic lucid-x-0))",
            "(unwrap! o (and (> k u2) (not c) (not (is-eq tx-sender contract-caller))))",
            "(let ((lucid-x-1 o)) (asserts! (is-some lucid-x-1) (is-eq (is-some (map-get? ledger k)) c)) (unwrap-panic lucid-x-1))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // Calls, writes, arithmetic, `!`, `?` and nested exits: `asserts!` evaluates the
        // value for `none` or `err(…)` only; `is-ok` tests a Result.
        let code = compact(
            "state notes: uint = 0u;
             private fn refuse(n: uint): Result<uint, uint> { notes = notes + 1u; return err(n); }
             public fn f(o: uint?, r: Result<uint, bool>, s: Result<uint, uint>): Result<uint, uint> {
                 let a = o ?? return refuse(1u);
                 let b = r ?? return refuse(2u);
                 let d = o ?? return err(s?);
                 let g = o ?? return err(r ?? return err(3u));
                 let h = o ?? return err(o! + 1u);
                 return ok(a + b + d + g + h);
             }",
        );
        for expected in [
            // Each binding joins the first `let`; the `let` of each exit stays in its value.
            "(let ((a (let ((lucid-x-0 o)) (asserts! (is-some lucid-x-0) (refuse u1)) (unwrap-panic lucid-x-0))) \
             (b (let ((lucid-x-1 r)) (asserts! (is-ok lucid-x-1) (refuse u2)) (unwrap-panic lucid-x-1)))",
            "(asserts! (is-some lucid-x-2) (err (try! s)))",
            "(asserts! (is-some lucid-x-3) (err (unwrap! r (err u3))))",
            "(asserts! (is-some lucid-x-4) (err (+ (unwrap-panic o) u1)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // Without the type of the value, `is-some` and `is-ok` cannot be told apart.
        let src = "clarity { (define-read-only (peek (n uint)) (if (> n u0) (some n) none)) }
             state notes: uint = 0u;
             private fn refuse(n: uint): Result<uint, uint> { notes = notes + 1u; return err(n); }
             public fn f(n: uint): Result<uint, uint> { let v = peek(n) ?? return refuse(n); return ok(v); }";
        assert!(compile(&src.replace("refuse(n)", "err(n)")).is_ok());
        let error = compile(src).expect_err(src);
        assert!(
            error.contains("the type of this value is not known"),
            "{error}"
        );
    }
    #[test]
    fn misplaced_or_empty_exits_are_refused() {
        for (body, message) in [
            ("map m: Map<uint, uint>; const C = m[1u] ?? return 4u;", "not accepted in a declaration"),
            ("map m: Map<uint, uint>; state s: uint = m[1u] ?? return 4u;", "not accepted in a declaration"),
            ("readonly fn f(a: uint?): uint { let v = a ?? return; return v; }", "expected an exit value"),
            ("readonly fn f(a: uint?): uint { return g(a ?? return); } readonly fn g(x: uint): uint { return x; }", "expected an exit value"),
            ("readonly fn f(a: uint?): uint { let v = return 1u; return v; }", "return is written at the start of a statement"),
            ("readonly fn f(a: uint, b: uint): uint { return a + return b; }", "`x ?? return e` leaves the function"),
            ("readonly fn f(a: uint?): uint { return a || return 1u; }", "return is written at the start of a statement"),
            ("readonly fn f(a: uint?): uint { return; }", "return expects a value"),
        ] {
            let error = compile(body).expect_err(body);
            assert!(error.contains(message), "{body} : {error}");
        }
    }
    // Diagnostics of a contract body, each with the source text at its position.
    fn refused(cases: &[(&str, &str, &str)]) {
        for (body, at, message) in cases {
            let (found, position) = failure(&crate::ast::example(body), None);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
    }
    #[test]
    fn context_roots_lower_to_keywords_and_stx_functions() {
        let code = compact(
            "import { reader as Reader } from .traits;
             public fn pay(amount: uint, to: principal): Result<bool, uint> {
                 stx.transfer(amount, tx.sender, to)?;
                 stx.transfer_memo(amount, contract.self, to, 0x01)?;
                 return stx.burn(amount, contract.caller);
             }
             readonly fn chain_info(who: principal): { a: uint, b: uint, c: uint, d: uint, e: uint, f: uint, g: bool, h: bool, i: principal? } {
                 return { a: stx.balance_of(who), b: stx.liquid_supply, c: block.height, d: block.time,
                          e: block.burn_height, f: block.tenure_height + chain.id, g: chain.is_mainnet,
                          h: chain.is_regtest, i: tx.sponsor };
             }
             readonly fn locked(who: principal): uint { return stx.account(who).locked + stx.balance_of(who) + block.burn_height; }
             public fn target(reader: Trait<Reader>): Result<principal, uint> { return ok(contract.of(reader)); }
             public fn alias(reader: Trait<Reader>): Result<bool, uint> { let same = reader; return ok(contract.of(same) == contract.self); }",
        );
        for expected in [
            "(try! (stx-transfer? amount tx-sender to))",
            "(try! (stx-transfer-memo? amount current-contract to 0x01))",
            "(stx-burn? amount contract-caller)",
            "{ a: (stx-get-balance who), b: stx-liquid-supply, c: stacks-block-height, d: stacks-block-time, \
             e: burn-block-height, f: (+ tenure-height chain-id), g: is-in-mainnet, h: is-in-regtest, i: tx-sponsor? }",
            "(+ (get locked (stx-account who)) (stx-get-balance who) burn-block-height)",
            "(ok (contract-of reader))",
            "(let ((same reader)) (ok (is-eq (contract-of same) current-contract)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn context_members_follow_the_target_version_of_clarity() {
        for (version, body, at, message) in [
            (3, "readonly fn f(): uint { return block.time; }", "block.time", "`block.time` (`stacks-block-time`) is unavailable in Clarity 3"),
            (3, "readonly fn f(): principal { return contract.self; }", "contract.self", "`contract.self` (`current-contract`) is unavailable in Clarity 3"),
            (2, "readonly fn f(): uint { return 1u + block.height; }", "block.height", "`block.height` (`stacks-block-height`) is unavailable in Clarity 2"),
            (2, "readonly fn f(): uint { return block.tenure_height; }", "block.tenure_height", "is unavailable in Clarity 2"),
            (1, "readonly fn f(): uint { return chain.id; }", "chain.id", "`chain.id` (`chain-id`) is unavailable in Clarity 1"),
            (1, "readonly fn f(): bool { return chain.is_mainnet; }", "chain.is_mainnet", "is unavailable in Clarity 1"),
            (1, "readonly fn f(): principal? { return tx.sponsor; }", "tx.sponsor", "`tx.sponsor` (`tx-sponsor?`) is unavailable in Clarity 1"),
            (1, "readonly fn f(p: principal): uint { return stx.account(p).locked; }", "stx.account(p)", "`stx.account` (`stx-account`) is unavailable in Clarity 1"),
            (1, "public fn f(p: principal): Result<bool, uint> { return stx.transfer_memo(1u, tx.sender, p, 0x01); }", "stx.transfer_memo(", "`stx.transfer_memo` (`stx-transfer-memo?`) is unavailable in Clarity 1"),
            (1, "readonly fn f(l: List<uint, 3>): uint? { return l.index_of(1u); }", "l.index_of", "`x.index_of(item)` (`index-of?`) is unavailable in Clarity 1"),
            (1, "readonly fn f(l: List<uint, 3>): uint? { return l.element_at(1u); }", "l.element_at", "(`element-at?`) is unavailable in Clarity 1"),
            (3, "readonly fn f(p: principal): bool { return clarity::is_standard(p) && clarity::`to-ascii?`(1u).is_ok(); }", "clarity::`to-ascii?`", "`to-ascii?` is unavailable in Clarity 3"),
        ] {
            let src = crate::ast::example(body);
            let error = lower::compile(&src, version).err().expect(body);
            assert!(error.message.contains(message), "{body} : {}", error.message);
            assert!(src[error.at..].starts_with(at), "{body} : {}", &src[error.at..]);
        }
        // Every member exists in Clarity 6 and 7; the oldest ones exist since Clarity 1.
        for version in [6, 7] {
            let src = "contract Example { readonly fn f(p: principal): uint {
                return block.height + block.time + block.burn_height + block.tenure_height + chain.id
                    + stx.liquid_supply + stx.balance_of(contract.self) + stx.account(p).locked; } }";
            assert!(lower::compile(src, version).is_ok());
        }
        let old = "contract Example { public fn f(p: principal): Result<bool, uint> {
            require(chain.is_regtest || block.burn_height > 0u || stx.balance_of(tx.sender) > stx.liquid_supply, err(1u));
            stx.burn(1u, contract.caller)?; return stx.transfer(1u, tx.sender, p); } }";
        assert!(lower::compile(old, 1).is_ok());
    }
    #[test]
    fn unknown_context_members_and_wrong_arities_are_refused() {
        refused(&[
            ("readonly fn f(): uint { return block.number; }", "number;",
             "`block.number` does not exist; available: block.height, block.time, block.burn_height, block.tenure_height"),
            ("readonly fn f(): uint { return stx.supply; }", "supply;",
             "available: stx.liquid_supply, stx.transfer(amount, sender, recipient), stx.transfer_memo(amount, sender, recipient, memo), stx.burn(amount, sender), stx.balance_of(who), stx.account(who)"),
            ("readonly fn f(): principal { return tx.origin; }", "origin;", "available: tx.sender, tx.sponsor"),
            ("readonly fn f(): principal { return contract.owner; }", "owner;", "available: contract.caller, contract.self, contract.of(target)"),
            ("readonly fn f(): uint { return chain.height; }", "height;", "available: chain.id, chain.is_mainnet, chain.is_regtest"),
            ("readonly fn f(): uint { return block.height(); }", "height()", "`block.height` is a value: write it without parentheses"),
            ("readonly fn f(): uint { return stx.liquid_supply(); }", "liquid_supply()", "is a value"),
            ("readonly fn f(): uint { return stx.balance_of; }", "balance_of;", "`stx.balance_of` is a function: call it with (who)"),
            ("readonly fn f(p: principal): uint { return stx.get_balance(p); }", "get_balance(p)", "`stx.get_balance` does not exist"),
            ("public fn f(p: principal): Result<bool, uint> { return stx.transfer(1u, p); }", "transfer(1u, p)",
             "`stx.transfer` expects 3 arguments (amount, sender, recipient), found 2"),
            ("public fn f(p: principal): Result<bool, uint> { return stx.transfer_memo(1u, p, p); }", "transfer_memo(", "expects 4 arguments (amount, sender, recipient, memo), found 3"),
            ("public fn f(p: principal): Result<bool, uint> { return stx.burn(1u); }", "burn(1u)", "`stx.burn` expects 2 arguments (amount, sender), found 1"),
            ("readonly fn f(p: principal): uint { return stx.balance_of(p, p); }", "balance_of(p, p)", "`stx.balance_of` expects 1 argument (who), found 2"),
            ("readonly fn f(): uint { return block; }", "block;", "expected a context field after `block`: block.height, block.time"),
            ("readonly fn f(): uint { return stx(1u); }", "stx(1u)", "expected a callable function or method"),
            // `contract-of` reads a trait reference: only a `Trait<I>` parameter is one.
            ("readonly fn f(p: principal): principal { return contract.of(p); }", "p); }", "`contract.of` expects the name of a parameter of type Trait<I>"),
            ("readonly fn f(): principal { return contract.of(.service); }", ".service); }", "parameter of type Trait<I>"),
            ("readonly fn f(): principal { return contract.of(); }", "of()", "`contract.of` expects 1 argument (target), found 0"),
        ]);
    }
    #[test]
    fn blocks_are_read_one_property_at_a_time() {
        let code = compact(
            "struct Pox { addrs: List<{ hashbytes: Buff<32>, version: Buff<1> }, 2>, payout: uint }
             readonly fn stacks(h: uint): { a: Buff<32>?, b: Buff<32>?, c: uint? } {
                 return { a: block.info(h).id_header_hash, b: block.info(h).header_hash, c: block.info(h).time };
             }
             readonly fn tenure(h: uint): { a: uint?, b: Buff<32>?, c: Buff<32>?, d: principal?, e: uint?, f: uint?, g: uint? } {
                 return { a: block.tenure_info(h).time, b: block.tenure_info(h).vrf_seed,
                          c: block.tenure_info(h).burnchain_header_hash, d: block.tenure_info(h).miner_address,
                          e: block.tenure_info(h).miner_spend_winner, f: block.tenure_info(h).miner_spend_total,
                          g: block.tenure_info(h).block_reward };
             }
             readonly fn burn(bh: uint): { a: Buff<32>?, b: Pox?, c: uint? } {
                 return { a: block.burn_info(bh).header_hash, b: block.burn_info(bh).pox_addrs,
                          c: block.burn_info(bh).pox_addrs.payout };
             }
             readonly fn previous(): uint { return block.info(block.height - 1).time ?? 0; }
             readonly fn earlier(n: uint): uint? { return block.info(10).time; }",
        );
        for expected in [
            "{ a: (get-stacks-block-info? id-header-hash h), b: (get-stacks-block-info? header-hash h), \
             c: (get-stacks-block-info? time h) }",
            "{ a: (get-tenure-info? time h), b: (get-tenure-info? vrf-seed h), c: (get-tenure-info? \
             burnchain-header-hash h), d: (get-tenure-info? miner-address h), e: (get-tenure-info? \
             miner-spend-winner h), f: (get-tenure-info? miner-spend-total h), g: (get-tenure-info? block-reward h) }",
            "{ a: (get-burn-block-info? header-hash bh), b: (get-burn-block-info? pox-addrs bh), \
             c: (get payout (get-burn-block-info? pox-addrs bh)) }",
            "(default-to u0 (get-stacks-block-info? time (- stacks-block-height u1)))",
            // A literal height is a uint.
            "(get-stacks-block-info? time u10)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // Every property is in the registry, with its type; the three families exist since
        // Clarity 3, Bitcoin blocks since Clarity 2.
        assert_eq!(
            lower::BLOCK_FAMILIES
                .iter()
                .map(|f| lower::properties(f.1).len())
                .collect::<Vec<_>>(),
            [3, 7, 2]
        );
        for (version, body, message) in [
            (2, "readonly fn f(h: uint): uint? { return block.info(h).time; }", "`block.info(height)` (`get-stacks-block-info?`) is unavailable in Clarity 2"),
            (2, "readonly fn f(h: uint): uint? { return block.tenure_info(h).time; }", "`block.tenure_info(height)` (`get-tenure-info?`) is unavailable in Clarity 2"),
            (1, "readonly fn f(h: uint): Buff<32>? { return block.burn_info(h).header_hash; }", "`block.burn_info(burn_height)` (`get-burn-block-info?`) is unavailable in Clarity 1"),
            (1, "readonly fn f(b: Buff<20>): uint? { return from_consensus_buff<uint>(b); }", "`from_consensus_buff<T>(buffer)` (`from-consensus-buff?`) is unavailable in Clarity 1"),
            (1, "readonly fn f(): Buff<17>? { return to_consensus_buff(1u); }", "`to_consensus_buff(value)` (`to-consensus-buff?`) is unavailable in Clarity 1"),
        ] {
            let src = crate::ast::example(body);
            let error = lower::compile(&src, version).err().expect(body);
            assert!(error.message.contains(message), "{body} : {}", error.message);
        }
        assert!(lower::compile("contract Example { readonly fn f(h: uint): Buff<32>? { return block.burn_info(h).header_hash; } }", 2).is_ok());
    }
    #[test]
    fn a_block_without_property_is_no_value() {
        refused(&[
            ("readonly fn f(h: uint): uint? { let b = block.info(h); return none; }", "block.info(h)",
             "`block.info(height)` is not a value: Clarity reads one property at a time, and charges each read. Write `block.info(height).time`"),
            ("readonly fn f(h: uint): bool { return block.burn_info(h).is_some(); }", "block.burn_info(h)",
             "Write `block.burn_info(burn_height).header_hash`; properties: header_hash, pox_addrs"),
            ("readonly fn f(): uint? { return block.tenure_info; }", "tenure_info;",
             "`block.tenure_info` reads a block at a height, one property at a time: write `block.tenure_info(height).time`"),
            ("readonly fn f(h: uint): principal? { return block.info(h).miner_address; }", "miner_address;",
             "`miner_address` is not a property of `block.info(height)`; properties: header_hash, id_header_hash, time; it is read on `block.tenure_info(height).miner_address`"),
            ("readonly fn f(h: uint): uint? { return block.info(h).tme; }", "tme;", "close name: time; write `block.info(height).time`"),
            ("readonly fn f(h: uint): uint? { return block.info(h).Time; }", "Time;", "`block.info(height).Time`: write `block.info(height).time`"),
            ("readonly fn f(h: uint): uint? { return block.info(h, h).time; }", "info(h, h)", "`block.info(height)` expects 1 argument (height), found 2"),
            ("readonly fn f(h: uint): uint? { return block.info(h).time(); }", "time()", "`block.info(height).time` is a value: write it without parentheses"),
            ("readonly fn f(h: uint): uint? { return block.burnInfo(h).time; }", "burnInfo(h)", "`block.burnInfo`: write `block.burn_info`"),
        ]);
    }
    #[test]
    fn values_are_decoded_and_encoded_with_their_type() {
        let code = compact(
            "struct Order { user: principal, amount: uint }
             trait feed { fn price(): Result<uint, uint>; }
             readonly fn decode(b: Buff<100>): Order? { return from_consensus_buff<Order>(b); }
             readonly fn words(b: Buff<100>): List<Ascii<4>, 3>? { return from_consensus_buff<List<Ascii<4>, 3>>(b); }
             readonly fn twice(b: Buff<100>): Result<uint, int>?? { return from_consensus_buff<Result<uint, int>?>(b); }
             readonly fn encode(o: Order): Buff<200>? { return to_consensus_buff(o); }
             readonly fn amount(b: Buff<100>): uint { return from_consensus_buff<Order>(b).amount ?? 0; }",
        );
        for expected in [
            "(from-consensus-buff? { user: principal, amount: uint } b)",
            "(from-consensus-buff? (list 3 (string-ascii 4)) b)",
            "(from-consensus-buff? (optional (response uint int)) b)",
            "(to-consensus-buff? o)",
            "(default-to u0 (get amount (from-consensus-buff? { user: principal, amount: uint } b)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        refused(&[
            ("trait feed { fn price(): Result<uint, uint>; } readonly fn f(b: Buff<9>): bool { return from_consensus_buff<Trait<feed>>(b).is_some(); }",
             "from_consensus_buff<Trait", "`from_consensus_buff` cannot decode a Trait<I> (here `Trait<feed>`)"),
            ("trait feed { fn price(): Result<uint, uint>; } struct Held { f: Trait<feed> } readonly fn f(b: Buff<9>): bool { return from_consensus_buff<Held?>(b).is_some(); }",
             "from_consensus_buff<Held", "returns none for every value that holds a contract"),
            ("readonly fn f(b: Buff<9>): uint? { return from_consensus_buff(b); }", "from_consensus_buff(b)",
             "`from_consensus_buff` takes the type to decode: write `from_consensus_buff<T>(buffer)`"),
            ("readonly fn f(b: Buff<9>): uint? { return from_consensus_buff<uint>(); }", ")",
             "`from_consensus_buff<T>(buffer)` takes one argument, the buffer to decode"),
            ("readonly fn f(n: uint): uint? { return from_consensus_buff<uint>(n); }", "n); }",
             "`from_consensus_buff` decodes a buffer (Buff<N>, at most 1048576 bytes), found uint"),
            ("readonly fn f(b: Buff<9>): uint? { return from_consensus_buff<uint?>(b); }", "from_consensus_buff<uint?>",
             "`from_consensus_buff<T>` already returns a T?: write `from_consensus_buff<uint>(…)`"),
            ("struct Order { user: principal, amount: uint } readonly fn f(o: Order): Buff<100>? { return to_consensus_buff(o); }",
             "to_consensus_buff(o)", "declared to return Buff<100>?, but this value is of type Buff<185>?"),
            ("readonly fn f(): Buff<5>? { return to_consensus_buff([]); }", "[])",
             "Clarity cannot size the encoding of an empty list `[]`"),
        ]);
    }
    #[test]
    fn the_functions_of_the_standard_library_are_reserved() {
        refused(&[
            ("readonly fn f(): uint { let to_consensus_buff = 1u; return 1u; }", "to_consensus_buff = 1u",
             "`to_consensus_buff` is a reserved function of Lucid (`to_consensus_buff(value)`); rename the binding"),
            ("private fn from_consensus_buff(): bool { return true; }", "from_consensus_buff()",
             "`from_consensus_buff` is a reserved function of Lucid (`from_consensus_buff<T>(buffer)`), not a name. To publish `from-consensus-buff`, write @name(\"from-consensus-buff\") before the declaration, which takes a Lucid name: for example `@name(\"from-consensus-buff\") from_consensus_buff_value`"),
            ("state to_consensus_buff: uint = 0;", "to_consensus_buff:", "reserved function"),
            ("readonly fn f(from_consensus_buff: uint): uint { return 1u; }", "from_consensus_buff: uint", "write @name(\"from-consensus-buff\") before the parameter"),
            ("readonly fn f(): bool { let g = to_consensus_buff; return true; }", "to_consensus_buff;",
             "`to_consensus_buff` is a function of the standard library: call it, `to_consensus_buff(value)`"),
        ]);
        // A Clarity name with this spelling is written between backticks.
        assert_eq!(names::writing("to-consensus-buff"), "`to-consensus-buff`");
        // The qualified forms name the Lucid ones.
        let (message, _) = failure("contract Example { readonly fn f(b: Buff<9>): bool { return clarity::`from-consensus-buff?`(b); } }", None);
        assert!(
            message.contains("use the Lucid form `from_consensus_buff<T>(buffer)`"),
            "{message}"
        );
        let (message, _) = failure("contract Example { readonly fn f(h: uint): bool { return clarity::`get-tenure-info?`(h); } }", None);
        assert!(
            message.contains("use the Lucid form `block.tenure_info(height).property`"),
            "{message}"
        );
    }
    #[test]
    fn context_roots_are_reserved_names() {
        refused(&[
            ("readonly fn f(): uint { let block = 1u; return block; }", "block = 1u",
             "`block` is a reserved root of Lucid (block.height, block.time, block.burn_height, block.tenure_height, block.info(height).property, \
              block.tenure_info(height).property, block.burn_info(burn_height).property); rename the binding"),
            ("readonly fn chain(): uint { return 1u; }", "chain()", "`chain` is a reserved root of Lucid (chain.id, chain.is_mainnet, chain.is_regtest), not a name. To publish `chain`, write @name(\"chain\") before the declaration, which takes a Lucid name: for example `@name(\"chain\") chain_value`"),
            ("readonly fn f(stx: uint): uint { return 1u; }", "stx: uint", "`stx` is a reserved root"),
            ("state tx: uint = 0u;", "tx: uint", "`tx` is a reserved root of Lucid (tx.sender, tx.sponsor)"),
            ("state contract: uint = 1u;", "contract: uint", "`contract` is a reserved root"),
            ("map block: Map<uint, uint>;", "block:", "reserved root"),
            ("token stx: Fungible;", "stx:", "reserved root"),
            ("token chain: NonFungible<uint>;", "chain:", "reserved root"),
            ("readonly fn f(o: uint?): uint { return match o { some(block) => block, none => 0u }; }", "block) =>", "rename the binding"),
            ("readonly fn f(o: uint?): uint { if let some(chain) = o { print(chain); } return 0u; }", "chain) =", "reserved root"),
            ("trait i { fn stx(): Result<bool, uint>; }", "stx()", "rename the method"),
            ("import tx from .traits; readonly fn f(): principal { return tx.sender; }", "tx from",
             "`tx` is a reserved root of Lucid (tx.sender, tx.sponsor); rename the imported contract"),
            ("import to_consensus_buff from .traits;", "to_consensus_buff from",
             "`to_consensus_buff` is a reserved function of Lucid (`to_consensus_buff(value)`); rename the imported contract"),
            // A root is no storage name either.
            ("public fn f(): Result<bool, uint> { block = 1u; return ok(true); }", "block = 1u", "`block = …`: `block` is a reserved root of Lucid (block.height, block.time, block.burn_height, block.tenure_height, block.info(height).property, \
              block.tenure_info(height).property, block.burn_info(burn_height).property), not a state variable"),
        ]);
        // `@name` publishes the name of a root, under another Lucid name; fields are never
        // reserved.
        let code = compact(
            "@name(\"block\") state block_count: uint = 7u;
             readonly fn f(@name(\"chain\") chain_number: uint, entry: { block: uint, stx: uint, tx: uint, contract: uint }): uint {
                 let stx_entry = { chain: chain_number };
                 return block_count + stx_entry.chain + entry.block + entry.stx + entry.tx + entry.contract + block.height;
             }",
        );
        assert!(code.contains("(define-data-var block uint u7)"), "{code}");
        assert!(code.contains(
            "(let ((stx-entry { chain: chain })) (+ (var-get block) (get chain stx-entry) (get block entry) (get stx entry) \
             (get tx entry) (get contract entry) stacks-block-height))"
        ), "{code}");
        // Another case is no ordinary name: a capital is refused with a spelling.
        assert!(compile("readonly fn f(Block: uint): uint { return Block; }")
            .unwrap_err()
            .contains("`Block`: capital letter in a name. Names are written in snake_case: write `block_value`"));
    }
    #[test]
    fn postfix_bang_forces_a_value_and_not_equal_keeps_priority() {
        let code = compact(
            "map m: Map<uint, { amount: uint }>;
             readonly fn a(x: uint?, y: uint?): bool { return x!=y; }
             readonly fn b(x: uint?, y: uint): bool { return x! == y; }
             readonly fn c(x: uint?, y: uint): bool { return (x!) == y; }
             readonly fn d(x: uint?, y: uint): bool { return x! != y; }
             readonly fn e(x: uint?, y: uint?): bool { return x != y; }
             readonly fn g(k: uint): uint { return m[k]!.amount + 1u; }
             readonly fn h(x: Result<uint??, uint>): uint { return x!!! * 2u; }
             readonly fn i(x: bool?): bool { return !x!; }
             readonly fn j(x: Result<uint?, uint>): Result<uint, uint> { return ok(x?! + (x! ?? 4u)); }",
        );
        for expected in [
            "(define-read-only (a (x (optional uint)) (y (optional uint))) (not (is-eq x y)))",
            "(define-read-only (b (x (optional uint)) (y uint)) (is-eq (unwrap-panic x) y))",
            "(define-read-only (c (x (optional uint)) (y uint)) (is-eq (unwrap-panic x) y))",
            "(define-read-only (d (x (optional uint)) (y uint)) (not (is-eq (unwrap-panic x) y)))",
            "(define-read-only (e (x (optional uint)) (y (optional uint))) (not (is-eq x y)))",
            "(+ (get amount (unwrap-panic (map-get? m k))) u1)",
            "(* (unwrap-panic (unwrap-panic (unwrap-panic x))) u2)",
            "(not (unwrap-panic x))",
            "(ok (+ (unwrap-panic (try! x)) (default-to u4 (unwrap-panic x))))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        refused(&[
            ("readonly fn f(x: uint?, y: uint): bool { return x!==y; }", "!==y",
             "`!==` is ambiguous: write `x! == y` or `(x!) == y` to compare the forced value, `x != y` for an inequality"),
            ("readonly fn f(x: uint?, y: uint): bool { return x !== y; }", "!== y", "`!==` is ambiguous"),
        ]);
        // A space before `!` does not change its meaning, and `! =` is not `!=`.
        assert!(
            compact("readonly fn f(x: uint?): uint { return x !; }").contains("(unwrap-panic x)")
        );
        assert!(compile("readonly fn f(x: uint?, y: uint): bool { return x! = y; }").is_err());
    }
    #[test]
    fn value_methods_lower_to_native_calls() {
        let code = compact(
            "map m: Map<uint, uint>;
             state items: List<uint, 5> = [1u];
             const LIMITS = [1u, 2u];
             private fn source(): Result<uint, uint> { return ok(1u); }
             readonly fn f(o: uint?, r: Result<uint, uint>, xs: List<uint, 4>, s: Ascii<5>, t: { tags: List<uint, 2> }): bool {
                 let n = xs.len() + s.len() + t.tags.len() + items.len() + LIMITS.len() + \"abc\".len() + [1u, 2u].len();
                 let at = xs.index_of(2u) ?? xs.index_of(3u) ?? 0u;
                 let first = xs.element_at(at)! + xs.element_at(0u)!;
                 let longer = xs.concat([n]).append(first).len();
                 return o.is_some() && !o.is_none() || r.is_ok() && r.is_err() || m[1u].is_none()
                     || source().is_ok() || (if longer > 2u { o } else { none }).is_some() || s.concat(\"!\").len() > 0u;
             }",
        );
        for expected in [
            "(+ (+ (+ (+ (+ (+ (len xs) (len s)) (len (get tags t))) (len (var-get items))) (len LIMITS)) (len \"abc\")) (len (list u1 u2)))",
            "(match (index-of? xs u2) lucid-opt-0 lucid-opt-0 (default-to u0 (index-of? xs u3)))",
            "(+ (unwrap-panic (element-at? xs at)) (unwrap-panic (element-at? xs u0)))",
            "(len (append (concat xs (list n)) first))",
            "(and (is-some o) (not (is-none o)))",
            "(and (is-ok r) (is-err r))",
            "(is-none (map-get? m u1))",
            "(is-ok (source))",
            "(is-some (if (> longer u2) o none))",
            "(> (len (concat s \"!\")) u0)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn value_methods_of_v014_lower_to_one_primitive() {
        // Hashes, conversions, integers and principals (v0.14, group B): the receiver first.
        let code = compact(
            "const ERR_X = err(9u);
             private fn g(n: uint): Result<uint, uint> { if n > 1u { return ok(n); } return err(n); }
             private fn exit(): Result<uint, uint> { print(1u); return err(2u); }
             readonly fn hashes(b: Buff<40>, n: uint): Buff<32> {
                 let a = b.hash160().sha256();
                 let c = n.keccak256().concat(b.sha512()).sha512_256();
                 return c;
             }
             readonly fn numbers(b: Buff<16>, s: Ascii<8>, u: Utf8<4>, n: uint, i: int): uint {
                 let x = b.to_uint_le() + b.to_uint_be() + i.to_uint() + n.sqrt() + n.log2();
                 let y = b.to_int_le() + b.to_int_be() + n.to_int();
                 let t = n.to_ascii().concat(i.to_ascii()).len() + n.to_utf8().len();
                 return x + t + (s.parse_uint() ?? 0u) + (u.parse_int() ?? y).to_uint();
             }
             readonly fn texts(p: principal, f: bool, b: Buff<2>, u: Utf8<3>): bool {
                 return p.is_standard() && p.destruct().is_ok() && p.to_ascii().is_ok() && f.to_ascii().is_ok()
                     && b.to_ascii().is_ok() && u.to_ascii().is_err();
             }
             readonly fn sides(n: uint): Result<uint, uint> {
                 let a = g(n).err()!;
                 let b = g(n).err() ?? return ERR_X;
                 let c = g(n).err() ?? return exit();
                 let d = (g(n).ok() ?? 1u) + (g(n).err() ?? 2u);
                 let e = g(n).ok();
                 let f = g(n).err();
                 return ok(a + b + c + d + (e ?? 0u) + (f ?? 0u));
             }",
        );
        for expected in [
            "(sha256 (hash160 b))",
            "(sha512/256 (concat (keccak256 n) (sha512 b)))",
            "(+ (+ (+ (+ (buff-to-uint-le b) (buff-to-uint-be b)) (to-uint i)) (sqrti n)) (log2 n))",
            "(+ (+ (buff-to-int-le b) (buff-to-int-be b)) (to-int n))",
            "(+ (len (concat (int-to-ascii n) (int-to-ascii i))) (len (int-to-utf8 n)))",
            "(default-to u0 (string-to-uint? s))",
            "(to-uint (default-to y (string-to-int? u)))",
            "(is-standard p)",
            "(is-ok (principal-destruct? p))",
            "(is-ok (to-ascii? p))",
            "(is-ok (to-ascii? f))",
            "(is-ok (to-ascii? b))",
            "(is-err (to-ascii? u))",
            "(a (unwrap-err-panic (g n)))",
            "(b (unwrap-err! (g n) ERR_X))",
            "(c (let ((lucid-x-0 (g n))) (asserts! (is-err lucid-x-0) (exit)) (unwrap-err-panic lucid-x-0)))",
            "(d (+ (match (g n) lucid-ok-1 lucid-ok-1 lucid-unused-2 u1) (match (g n) lucid-unused-3 u2 lucid-err-4 lucid-err-4)))",
            "(e (match (g n) lucid-ok-5 (some lucid-ok-5) lucid-unused-6 none))",
            "(f (match (g n) lucid-unused-7 none lucid-err-8 (some lucid-err-8)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        refused(&[
            ("private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): uint { return g().ok()!; }", "g().ok()",
             "`g().ok()!` is `g()!`: `!` already reads the value of a Result. Write `g()!`"),
            ("private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): Result<uint, uint> { let v = g().ok() ?? return err(2u); return ok(v); }", "g().ok()",
             "`g().ok() ?? return err(2u)` is `g() ?? return err(2u)`: `?? return` already reads the value of a Result. Write `g() ?? return err(2u)`"),
            ("readonly fn f(r: Result<uint, uint>): uint? { return r.ok(1u); }", "ok(1u)", "`ok()` expects 0 arguments, found 1"),
            ("readonly fn f(n: uint): Buff<32> { return n.sha256(1u); }", "sha256(1u)", "`sha256()` expects 0 arguments, found 1"),
            ("readonly fn f(t: { `ok`: uint }): uint { return t.ok; }", "ok; }", "`.ok` is the method `.ok()` of a Result: a field named `ok` is written between backticks, x.`ok`"),
            ("clarity { (define-read-only (g) u1) } readonly fn f(): Ascii<40> { return g().to_ascii(); }", "g()",
             "`.to_ascii()`: the type of this value is not known to the compiler"),
        ]);
        // A field named `ok`, between backticks, is still read.
        assert!(
            compact("readonly fn f(t: { `ok`: uint }): uint { return t.`ok`; }")
                .contains("(get ok t)")
        );
    }
    #[test]
    fn bitwise_operators_and_powers_lower_to_one_primitive() {
        let code = compact(
            "state flags: uint = 0;
             private fn bump(n: uint): uint { flags = n; return n; }
             private fn bits(a: uint, b: uint, c: uint): uint {
                 let x = a & b & c;
                 let y = a | b | bump(c);
                 let z = a ^ b;
                 let w = a ^ b ^ c;
                 let v = a ^ (b ^ c);
                 let s = ~a << 2 >> b;
                 return x + y + z + w + v + s;
             }
             readonly fn powers(a: uint, n: uint): uint {
                 return a ** n ** 2 + (a % 3) ** 2;
             }
             readonly fn lazy(o: uint?, a: uint): uint {
                 return (o ?? (a | 1)) + (o ?? a ** 2);
             }
             public fn set(m: uint): Result<bool, uint> {
                 flags &= m;
                 flags |= m;
                 flags ^= m;
                 flags <<= 1;
                 flags >>= 2;
                 return ok(true);
             }",
        );
        for expected in [
            // A chain of `&`, `|` or `^` is one call, whatever its operands: they cannot fail.
            "(x (bit-and a b c))",
            "(y (bit-or a b (bump c)))",
            "(z (xor a b))",
            "(w (bit-xor a b c))",
            "(v (xor a (xor b c)))",
            "(s (bit-shift-right (bit-shift-left (bit-not a) u2) b))",
            "(+ (pow a (pow n u2)) (pow (mod a u3) u2))",
            // Inert, a bitwise operation takes `default-to`; `**` can abort, so a `match`.
            "(default-to (bit-or a u1) o)",
            "(match o lucid-opt-0 lucid-opt-0 (pow a u2))",
            "(var-set flags (bit-and (var-get flags) m))",
            "(var-set flags (bit-or (var-get flags) m))",
            "(var-set flags (xor (var-get flags) m))",
            "(var-set flags (bit-shift-left (var-get flags) u1))",
            "(var-set flags (bit-shift-right (var-get flags) u2))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        refused(&[
            (
                "readonly fn f(x: int): int { return -x ** 2; }",
                "-x",
                "`-x ** 2` is ambiguous: write `(-x) ** 2` or `-(x ** 2)`",
            ),
            (
                "readonly fn f(): int { return 3 * -2 ** 2; }",
                "-2",
                "`-2 ** 2` is ambiguous: write `(-2) ** 2` or `-(2 ** 2)`",
            ),
            (
                "readonly fn f(x: int): int { return ~x ** 2; }",
                "~x",
                "`~x ** 2` is ambiguous: write `(~x) ** 2` or `~(x ** 2)`",
            ),
            // Rules of Lucid where Clarity would accept a program that does not do what it says.
            ("readonly fn f(x: uint): uint { return x << 130; }", "130", "shift by 130: Clarity takes the amount modulo 128, so `x << 130` is `x << 2`; write an amount below 128"),
            ("readonly fn f(x: uint): uint { return x >> 128u; }", "128u", "so `x >> 128` is `x`"),
            ("state s: uint = 1; public fn f(): Result<bool, uint> { s >>= 200; return ok(true); }", "200", "shift by 200: Clarity takes the amount modulo 128, so `s >> 200` is `s >> 72`"),
            ("readonly fn f(x: int): int { return x ** -1; }", "-1", "`**` with a negative exponent: Clarity aborts the transaction (an integer power has no fraction), unless the base is 0 or 1"),
            ("const M = 2 ** 127; readonly fn f(): int { return M; }", "2 ** 127", "`2 ** 127` overflows an int (at most 2^127 - 1): Clarity aborts the transaction (the deployment, in a constant); for a uint, annotate the declaration (`: uint`) or write the suffix `u`"),
            ("const M = 2u ** 128; readonly fn f(): uint { return M; }", "2u ** 128", "`2u ** 128` overflows a uint (at most 2^128 - 1)"),
            ("const M = 3 ** 4294967296; readonly fn f(): int { return M; }", "3 ** 4294967296", "overflows an int"),
        ]);
        // A base of 0 or 1 never overflows, and a uint takes the power that an int cannot hold.
        for src in [
            "const M = 1 ** 4294967296; readonly fn f(): int { return M; }",
            "const M: uint = 2 ** 127; readonly fn f(): uint { return M; }",
            "readonly fn f(): int { return (-2) ** 127; }",
        ] {
            assert!(compile(src).is_ok(), "{src}");
        }
        // The closing of nested type arguments: `>>` is two, `>>=` one then `>=`.
        assert!(compile(
            "readonly fn f(r: Result<uint, Buff<2>>): bool { let d: Result<uint, Result<uint, uint>>= ok(1u); return r.is_ok() && d.is_ok(); }"
        )
        .is_ok());
    }
    #[test]
    fn roots_of_v014_lower_to_one_primitive() {
        let code = compact(
            "readonly fn f(d: Buff<32>, s: Buff<65>, k: Buff<33>, m: Buff<8>, r: Buff<64>, e: Buff<32>, raw: Buff<300>, p: principal): bool {
                 return secp256k1.verify(d, s, k)
                     && secp256k1.recover(d, s).is_ok()
                     && secp256k1.decompress(k).is_ok()
                     && secp256r1.verify(d, r, k)
                     && ed25519.verify(m, r, e)
                     && bitcoin.tx_output(raw, 0).is_ok()
                     && bitcoin.verify_merkle_proof(d, d, 0, 1, [])
                     && contract.hash(p).is_ok()
                     && principal.construct(0x1a, k.slice(0, 20)!.as_max_len(20)!).is_ok()
                     && principal.construct(0x1a, 0x0000000000000000000000000000000000000000, \"vault\").is_ok()
                     && principal.of(k).is_ok();
             }",
        );
        for expected in [
            "(secp256k1-verify d s k)",
            "(is-ok (secp256k1-recover? d s))",
            "(is-ok (secp256k1-decompress? k))",
            "(secp256r1-verify d r k)",
            "(ed25519-verify m r e)",
            "(is-ok (get-bitcoin-tx-output? raw u0))",
            "(verify-merkle-proof d d u0 u1 (list))",
            "(is-ok (contract-hash? p))",
            "(principal-construct? 0x1a (unwrap-panic (as-max-len? (unwrap-panic (slice? k u0 u20)) u20)))",
            "(principal-construct? 0x1a 0x0000000000000000000000000000000000000000 \"vault\")",
            "(is-ok (principal-of? k))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        refused(&[
            ("readonly fn f(d: Buff<32>): bool { return secp256k1.sign(d); }", "sign(d)",
             "`secp256k1.sign` does not exist; available: secp256k1.verify(message_hash, signature, public_key), secp256k1.recover(message_hash, signature), secp256k1.decompress(public_key)"),
            ("readonly fn f(d: Buff<32>, s: Buff<65>): bool { return secp256k1.verify(d, s); }", "verify(d, s)",
             "`secp256k1.verify` expects 3 arguments (message_hash, signature, public_key), found 2"),
            ("readonly fn f(v: Buff<1>): bool { return principal.construct(v).is_ok(); }", "construct(v)",
             "`principal.construct` expects 2 or 3 arguments (version, hash_bytes[, name]), found 1"),
            ("readonly fn f(): bool { return ed25519.verify; }", "verify;", "`ed25519.verify` is a function: call it with (message, signature, public_key)"),
            ("readonly fn f(): bool { return principal; }", "principal", "expected a context field after `principal`: principal.construct(version, hash_bytes[, name]), principal.of(public_key)"),
            ("readonly fn f(secp256r1: uint): uint { return secp256r1; }", "secp256r1: uint",
             "`secp256r1` is a reserved root of Lucid (secp256r1.verify(message_hash, signature, public_key)), not a name. To publish `secp256r1`, write @name(\"secp256r1\") before the parameter"),
            ("readonly fn bitcoin(): uint { return 1u; }", "bitcoin()", "`bitcoin` is a reserved root of Lucid"),
        ]);
        // A tuple field may bear the name of a root.
        assert!(compile("readonly fn f(t: { bitcoin: uint, ed25519: uint }): uint { return t.bitcoin + t.ed25519; }").is_ok());
    }
    #[test]
    fn the_standard_library_is_written_one_way() {
        // Roots, methods of values, tokens and maps, allocations: one snake_case spelling.
        refused(&[
            ("readonly fn f(who: principal): uint { return stx.balanceOf(who); }", "balanceOf(",
             "`stx.balanceOf`: write `stx.balance_of` (the standard library is written one way only, in snake_case)"),
            ("readonly fn f(): uint { return block.burnHeight; }", "burnHeight", "`block.burnHeight`: write `block.burn_height`"),
            ("readonly fn f(): bool { return chain.IsMainnet; }", "IsMainnet", "write `chain.is_mainnet`"),
            ("readonly fn f(xs: List<uint, 3>): uint? { return xs.indexOf(1u); }", "indexOf(", "`x.indexOf`: write `x.index_of`"),
            ("readonly fn f(xs: List<uint, 3>): uint { return xs.Len(); }", "Len()", "write `x.len`"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3>? { return xs.asMaxLen(3); }", "asMaxLen(", "write `x.as_max_len`"),
            ("readonly fn f(xs: List<uint, 3>): uint? { return xs.elementAt(1u); }", "elementAt(", "write `x.element_at`"),
            ("readonly fn f(o: uint?): bool { return o.isSome(); }", "isSome()", "`x.isSome`: write `x.is_some`"),
            ("token coin: Fungible; readonly fn f(who: principal): uint { return coin.balanceOf(who); }", "balanceOf(",
             "`coin.balanceOf`: write `coin.balance_of`"),
            ("token coin: Fungible; readonly fn f(): uint { return coin.totalSupply(); }", "totalSupply(", "`coin.totalSupply`: write `coin.total_supply`"),
            ("token art: NonFungible<uint>; readonly fn f(): principal? { return art.ownerOf(1u); }", "ownerOf(", "`art.ownerOf`: write `art.owner_of`"),
            ("map m: Map<uint, uint>; public fn f(): Result<bool, uint> { m.Set(1u, 2u); return ok(true); }", "Set(", "`m.Set`: write `m.set`"),
            ("public fn f(): Result<bool, uint> { return as contract with allAssetsUnsafe { true }; }", "allAssetsUnsafe",
             "`allAssetsUnsafe`: write `all_assets_unsafe`"),
            ("public fn f(p: principal): Result<bool, uint> { return stx.transferMemo(1u, tx.sender, p, 0x01); }", "transferMemo(",
             "`stx.transferMemo`: write `stx.transfer_memo`"),
        ]);
    }
    #[test]
    fn other_methods_on_a_value_are_refused_at_the_method() {
        // Since v0.14, the methods that apply to the type of the receiver when it is known.
        let methods = "its value methods: len(), index_of(item), concat(other), append(item), element_at(index), slice(from, to), replace_at(index, item), map(f, …sequences), filter(f), fold(f, initial), as_max_len(bound).";
        let all = "on a value; value methods: is_some(), is_none(), is_ok(), is_err(), len(), index_of(item), concat(other), append(item), element_at(index), slice(from, to), replace_at(index, item), sha256(), hash160(), keccak256(), sha512(), sha512_256(), to_uint_le(), to_uint_be(), to_int_le(), to_int_be(), to_int(), to_uint(), to_ascii(), to_utf8(), parse_int(), parse_uint(), sqrt(), log2(), is_standard(), destruct(), ok(), err(), map(f, …sequences), filter(f), fold(f, initial), as_max_len(bound).";
        refused(&[
            ("readonly fn f(xs: List<uint, 4>): List<uint, 5> { return xs.push(1u); }", "push(1u)",
             "unknown method `push` on a value of type List<uint, 4>; a list is not modified: `xs.append(x)` returns a new list;"),
            ("readonly fn f(xs: List<uint, 4>): uint { return xs.length(); }", "length()", methods),
            ("readonly fn f(o: uint?): uint { return o.unwrap(); }", "unwrap()", "unknown method `unwrap` on a value of type uint?; its value methods: is_some(), is_none()."),
            ("readonly fn f(n: uint): uint { return n.frob(); }", "frob()", "its value methods: sha256(), hash160(), keccak256(), sha512(), sha512_256(), to_int(), to_ascii(), to_utf8(), sqrt(), log2()."),
            ("readonly fn f(p: principal): uint { return p.frob(); }", "frob()", "its value methods: to_ascii(), is_standard(), destruct()."),
            ("readonly fn f(r: Result<uint, int>): uint { return r.frob(); }", "frob()", "its value methods: is_ok(), is_err(), ok(), err()."),
            ("readonly fn f(t: { a: uint }): uint { return t.frob(); }", "frob()", "on a value of type { a: uint }; no value method applies to this type."),
            ("clarity { (define-read-only (g) u1) } readonly fn f(): uint { return g().frob(); }", "frob()", all),
            // No silent contract call on a value: a principal, a binding, a state, a constant.
            ("public fn f(token: principal): Result<bool, uint> { return token.transfer(1u); }", "transfer(1u)",
             "A contract call is written on a Trait<I> parameter, on a `.contract` literal or on a constant that holds one"),
            ("public fn f(): Result<bool, uint> { let token = .coin; return token.transfer(1u); }", "transfer(1u)", "unknown method `transfer` on a value"),
            ("state token: principal = tx.sender; public fn f(): Result<bool, uint> { return token.transfer(1u); }", "transfer(1u)", "unknown method `transfer`"),
            ("const OWNER = tx.sender; public fn f(): Result<bool, uint> { return OWNER.transfer(1u); }", "transfer(1u)", "unknown method `transfer`"),
            ("public fn f(o: { coin: principal }): Result<bool, uint> { return o.coin.transfer(1u); }", "transfer(1u)", "unknown method `transfer`"),
            ("readonly fn f(xs: List<uint, 4>): uint { return xs.len(1u); }", "len(1u)", "`len()` expects 0 arguments, found 1"),
            ("readonly fn f(xs: List<uint, 4>): uint? { return xs.index_of(); }", "index_of()", "`index_of(item)` expects 1 argument, found 0"),
            ("readonly fn f(xs: List<uint, 4>): List<uint, 9> { return xs.concat(xs, xs); }", "concat(xs, xs)", "`concat(other)` expects 1 argument, found 2"),
            ("readonly fn f(): uint { return unknown.len(); }", "unknown.len()", "unknown value `unknown`"),
            // The methods of assets and maps keep their own vocabulary.
            ("map m: Map<uint, uint>; readonly fn f(): uint { return m.len(); }", "m.len()", "unknown method `len`"),
            ("token coin: Fungible; readonly fn f(): bool { return coin.is_some(); }", "coin.is_some()", "unknown method `is_some`"),
        ]);
    }
    #[test]
    fn contract_receivers_keep_their_calls() {
        let known = known();
        let src = "import { sip_010_trait as Sip } from .traits;
            contract Example {
            const COIN = .clarity_coin;
            token coin: Fungible;
            map ledger: Map<uint, uint>;
            public fn f(token: Trait<Sip>, who: principal): Result<uint, uint> {
                let same = token;
                let again = same;
                COIN.transfer(1u)?;
                .clarity_coin.transfer(2u)?;
                again.transfer(3u, who, who)?;
                ledger.set(1u, coin.balance_of(who));
                return same.get_balance(who);
            }
        }";
        let code = lower::compile_with(src, 7, Some(&known))
            .unwrap()
            .program
            .text;
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        for expected in [
            "(let ((same token) (again same))",
            "(try! (contract-call? COIN transfer u1))",
            "(try! (contract-call? .clarity-coin transfer u2))",
            "(try! (contract-call? again transfer u3 who who))",
            "(map-set ledger u1 (ft-get-balance coin who))",
            "(contract-call? same get-balance who)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // A method called through a constant or an alias is resolved like the direct call.
        for (body, at, message) in [
            ("const COIN = .clarity_coin; public fn f(): Result<bool, uint> { return COIN.transfert(1u); }", "transfert(1u)",
             "`transfert` is absent from the public and readonly functions of `.clarity-coin`; close actual name: transfer; write `transfer`"),
            ("const COIN = .clarity_cion; public fn f(): Result<bool, uint> { return COIN.transfer(1u); }", "clarity_cion;", "unknown contract `clarity_cion`"),
            ("import { sip_010_trait as Sip } from .traits; public fn f(token: Trait<Sip>): Result<uint, uint> { let same = token; return same.len(); }", "len()",
             "`len` is absent from the trait `Sip`"),
            // A value method never applies to a trait reference, and the reverse.
            ("import { sip_010_trait as Sip } from .traits; public fn f(token: Trait<Sip>): Result<uint, uint> { let other = some(token); return other.get_balance(tx.sender); }", "get_balance(",
             "unknown method `get_balance` on a value"),
        ] {
            let (found, position) = failure(&crate::ast::example(body), Some(&known));
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
    }
    #[test]
    fn list_literals_lower_to_list() {
        let code = compact(
            "state queue: List<uint, 4> = [];
             readonly fn f(a: uint, who: principal): List<List<uint, 4>, 3> {
                 let owners = [who, tx.sender,];
                 let empty: List<uint, 2> = [];
                 return [[a, 1u, a + 2u], [], queue];
             }",
        );
        for expected in [
            "(define-data-var queue (list 4 uint) (list))",
            "(let ((owners (list who tx-sender)) (empty (list)))",
            "(list (list a u1 (+ a u2)) (list) (var-get queue))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn malformed_list_literals_are_refused() {
        refused(&[
            (
                "readonly fn f(a: uint): List<uint, 2> { return [a, 1u; }",
                "; }",
                "expected `,`, found `;`",
            ),
            (
                "readonly fn f(a: uint): List<uint, 2> { return [a 1u]; }",
                "1u];",
                "expected `,`",
            ),
            (
                "readonly fn f(a: uint): List<uint, 2> { return [,]; }",
                ",];",
                "expected an expression, found `,`",
            ),
            (
                "readonly fn f(a: uint): List<uint, 2> { return [a,, 1u]; }",
                ", 1u]",
                "expected an expression, found `,`",
            ),
            (
                "readonly fn f(): uint { return 1u +; }",
                "; }",
                "expected an expression, found `;`",
            ),
        ]);
    }
    #[test]
    fn brackets_read_a_map_or_an_item_of_a_sequence() {
        let code = compact(
            "map m: Map<uint, uint>;
             state items: List<uint, 5> = [];
             const LIMITS = [1u, 2u];
             readonly fn f(xs: List<uint, 4>, s: Ascii<5>, b: Buff<4>, t: { tags: List<uint, 2> }, i: uint): uint {
                 let first = xs[0] ?? 0;
                 let named = items[i] ?? LIMITS[1]!;
                 let nested = t.tags[i + 1] ?? [i, 2][0]!;
                 let text = s[0].is_some() && b[i].is_none();
                 return m[first] ?? xs.map(double)[0] ?? 0;
             }
             private fn double(n: uint): uint { return n * 2; }",
        );
        for expected in [
            "(default-to u0 (element-at? xs u0))",
            "(match (element-at? (var-get items) i) lucid-opt-0 lucid-opt-0 (unwrap-panic (element-at? LIMITS u1)))",
            "(match (element-at? (get tags t) (+ i u1)) lucid-opt-1 lucid-opt-1 (unwrap-panic (element-at? (list i u2) u0)))",
            "(and (is-some (element-at? s u0)) (is-none (element-at? b i)))",
            "(match (map-get? m first) lucid-opt-2 lucid-opt-2 (default-to u0 (element-at? (map double xs) u0)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        refused(&[
            ("token coin: Fungible; readonly fn f(): uint? { return coin[0u]; }", "coin[0u]",
             "`coin` is a token, not a value: brackets read a map (`m[key]`) or an element of a list"),
            ("private fn g(): uint { return 1u; } readonly fn f(): uint? { return g[0u]; }", "g[0u]", "`g` is a function, not a value"),
            ("readonly fn f(): uint? { return unknown[0u]; }", "unknown[0u]", "unknown value `unknown`"),
            // The type of the value decides: only a sequence has items.
            ("readonly fn f(n: uint): uint? { return n[0]; }", "n", "brackets read a map (`m[key]`) or an element of a list, a buffer or a string (`xs[i]`), but this value is of type uint"),
            ("readonly fn f(t: { a: uint }): uint? { return t[0]; }", "t", "but this value is of type { a: uint }; a tuple field is read `t.field`"),
            ("readonly fn f(xs: List<List<uint, 2>, 2>): uint? { return xs[0][1]; }", "xs[0]", "but this value is of type List<uint, 2>?; the value is optional: handle the absence first, for example `(xs[0] ?? [])[1]`, or with `?? return e`, `!` or `match`"),
            ("readonly fn f(xs: List<uint, 2>): uint? { return xs[-1]; }", "-1", "index of `xs[i]`: expected uint, found int; a negative literal cannot be a uint"),
            ("readonly fn f(xs: List<uint, 2>, i: int): uint? { return xs[i]; }", "i]", "index of `xs[i]`: expected uint, found int; convert with `i.to_uint()`"),
            ("readonly fn f(xs: List<uint, 2>): uint { return xs[0]; }", "xs[0]", "return type: `f` is declared to return uint, but this value is of type uint?; the value is optional"),
            ("map m: Map<uint, uint>; readonly fn f(): uint? { return m[true]; }", "true", "key of map `m`: expected uint, found bool"),
        ]);
    }
    // Storage (v0.11, 11b): an entry of a map and a `state` variable receive an assignment,
    // `x op= e` is `x = x op e`, `{ ...p, f: x }` is `merge`, the cap of a token is named.
    const STORAGE: &str = "const ERR = err(1); const CAP = 10;
        map balances: Map<principal, uint>;
        map notes: Map<uint, uint?>;
        map proposals: Map<uint, { executed: bool, votes: uint }>;
        state total: uint = 0;
        state drift: int = 0;
        state config: { fee: uint, inner: { low: uint, high: uint } } = { fee: 1, inner: { low: 0, high: 9 } };
        state journal: List<uint, 4> = [];";
    #[test]
    fn storage_assignments_lower_to_map_set_and_var_set() {
        let code = compact(&format!(
            "{STORAGE}
             token gold: Fungible<CAP>;
             token silver: Fungible<1_000>;
             token copper: Fungible;
             private fn key_of(who: principal): principal {{ print(1); return who; }}
             public fn f(who: principal, amount: uint, id: uint): Result<bool, uint> {{
                 balances[who] = amount;
                 balances[key_of(who)] = (balances[who] ?? 0) + amount;
                 notes[id] = none;
                 total += amount; total -= 1; total *= 2; total /= 3; total %= 4;
                 drift -= 5;
                 let proposal = proposals[id] ?? return ERR;
                 proposals[id] = {{ ...proposal, executed: true }};
                 config = {{ ...config, fee: 2, inner: {{ ...config.inner, high: amount }} }};
                 print({{ ...proposal, id: id }});
                 print({{ topic: \"vote\", id: id, ...proposal }});
                 config = {{ fee: 0, ...config }};
                 return ok(balances.set(who, 0));
             }}"
        ));
        for expected in [
            "(define-fungible-token gold CAP)",
            "(define-fungible-token silver u1000)",
            "(define-fungible-token copper)",
            "(map-set balances who amount)",
            "(map-set balances (key-of who) (+ (default-to u0 (map-get? balances who)) amount))",
            "(map-set notes id none)",
            "(var-set total (+ (var-get total) amount))",
            "(var-set total (- (var-get total) u1))",
            "(var-set total (* (var-get total) u2))",
            "(var-set total (/ (var-get total) u3))",
            "(var-set total (mod (var-get total) u4))",
            "(var-set drift (- (var-get drift) 5))",
            "(map-set proposals id (merge proposal { executed: true }))",
            "(var-set config (merge (var-get config) { fee: u2, inner: (merge (get inner (var-get config)) { high: amount }) }))",
            "(print (merge proposal { id: id }))",
            // The spread written last (v0.14): the fields first, those of the base winning.
            "(print (merge { topic: \"vote\", id: id } proposal))",
            "(var-set config (merge { fee: 0 } (var-get config)))",
            "(ok (map-set balances who u0))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn places_that_cannot_be_assigned_are_refused_with_the_rewrite() {
        let f = |body: &str| {
            format!("{STORAGE} public fn f(who: principal, a: uint, id: uint): Result<bool, uint> {{ {body} return ok(true); }}")
        };
        let cases = [
            ("a = 1;", "a = 1", "`a = …`: `a` is a parameter, immutable"),
            ("let b = a; b += 1;", "b += 1", "`b += …`: `b` is a binding, immutable"),
            ("ERR = err(2);", "ERR = ", "`ERR = …`: `ERR` is a constant, fixed at deployment"),
            ("balances = 1;", "balances = 1", "`balances` is a map; an entry is written `balances[key] = value;`"),
            ("journal[id] = a;", "journal[id]", "`journal[id] = …`: a list is a value and is not modified in place: write `journal = journal.replace_at(id, a) ?? return ERR;`"),
            ("config.fee = a;", "config.fee", "`config.fee = …`: Clarity always rewrites the whole value of a state variable: write `config = { ...config, fee: a };`"),
            ("config.inner.high += a;", "config.inner", "write `config = { ...config, inner: { ...config.inner, high: config.inner.high + a } };`"),
            ("proposals[id].votes = a;", "proposals[id]", "`proposals[id].votes = …`: the entry may be absent and Clarity rewrites it whole: write `let entry = proposals[id] ?? return ERR; proposals[id] = { ...entry, votes: a };`"),
            ("balances[who] += a;", "balances[who]", "`balances[who]` is of type uint? (the key may be absent): write `balances[who] = (balances[who] ?? 0) + a;`"),
            ("proposals[id] -= a;", "proposals[id]", "and `-=` applies to a numeric state variable (int or uint)"),
            ("_ = a;", "_ = a", "`_` receives no assignment: to ignore a value, write `let _ = …;`"),
            ("nope = 1;", "nope", "`nope = …`: `nope` is not declared"),
            ("tx.sender = who;", "tx.sender", "this expression receives no assignment"),
            ("let p = { ...proposals[id] ?? return ERR }; print(p);", "{ ...", "`{ ...proposals[id] ?? return ERR }` changes nothing"),
            ("let p = { fee: a, ...config, paused: true };", "...config, paused", "a spread is written first or last in a tuple, not between fields. Read in order, each part replacing the fields before it, this tuple is `{ ...{ fee: a, ...config }, paused: true }`"),
            ("let p = { ...config, fee: 1, ...config };", "...config }", "a single spread per tuple, first or last: `{ ...config, fee: 1 }` replaces or adds the fields written, `{ fee: 1, ...config }` keeps those of `config`. To join two whole tuples: `clarity::merge(config, config)`"),
            ("let p = { fee: 1, ...config, ...config };", "...config }", "a single spread per tuple, first or last"),
        ];
        let bodies: Vec<String> = cases.iter().map(|(body, ..)| f(body)).collect();
        refused(
            &cases
                .iter()
                .zip(&bodies)
                .map(|((_, at, message), body)| (body.as_str(), *at, *message))
                .collect::<Vec<_>>(),
        );
    }
    #[test]
    fn storage_type_errors_are_reported_in_lucid() {
        let f = |body: &str| {
            format!("{STORAGE} public fn f(who: principal, a: uint, id: uint): Result<bool, uint> {{ {body} return ok(true); }}")
        };
        let cases = [
            ("balances[who] = true;", "true", "assignment of `balances[who]`: map `balances` stores values of type uint, but this value is of type bool"),
            ("balances[a] = 1;", "a]", "key of map `balances`: expected principal, found uint"),
            ("total += -1;", "-1", "`total += …`: the state variable is declared uint, but this value is of type int; a negative literal cannot be a uint"),
            ("config += 1;", "config +=", "`config += …`: `+=` applies to a numeric state variable (int or uint), but `config` is declared { fee: uint, inner: { high: uint, low: uint } }"),
            ("let p = proposals[id] ?? return ERR; proposals[id] = { ...p, executd: true };", "executd", "`executd` is not a field of the values of map `proposals` (did you mean `executed`?)"),
            ("proposals[id] = { ...proposals[id], executed: true };", "proposals[id], ", "the base of a spread is optional: `proposals[id]` is of type { executed: bool, votes: uint }?. Handle the absence first: `let entry = proposals[id] ?? return ERR;`"),
            ("print({ ...a, b: 1 });", "a, b", "`{ ...a, … }` completes a tuple, but this value is of type uint"),
        ];
        let bodies: Vec<String> = cases.iter().map(|(body, ..)| f(body)).collect();
        refused(
            &cases
                .iter()
                .zip(&bodies)
                .map(|((_, at, message), body)| (body.as_str(), *at, *message))
                .collect::<Vec<_>>(),
        );
        refused(&[
            ("state n: uint = 0; readonly fn g(): uint { n += 1; return n; }", "n += 1", "`n += …` writes a state variable, but `g` is declared readonly: a readonly function writes nothing. Declare it `public` or `private`"),
            ("map m: Map<uint, uint>; readonly fn g(): bool { m[1] = 2; return true; }", "m[1] = 2", "`m[1] = …` writes to a map, but `g` is declared readonly"),
        ]);
    }
    #[test]
    fn the_cap_of_a_token_is_a_number_or_a_constant_and_not_an_initial_supply() {
        let cap = "the supply cap of a fungible token is a decimal number or a constant: \
                   `Fungible<1_000_000>`, `Fungible<MAX_SUPPLY>`; declare another expression as a \
                   constant";
        let kind = "a token is `Fungible`, with an optional supply cap, or `NonFungible<T>`";
        let former = "a token is declared with `token`, its kind as its type: write";
        for (body, at, message) in [
            ("token gold: Fungible = 1_000;", "= 1_000", "the supply cap is not an initial supply: the supply starts at 0 and a mint beyond it aborts the transaction; write `Fungible<1_000>`"),
            ("token gold: Fungible<1_000u>;", "1_000u", cap),
            ("token gold: Fungible<-5>;", "-5", cap),
            ("const A = 5u; token gold: Fungible<A * 2>;", "A * 2", cap),
            ("token gold: Fungible<(5)>;", "(5)", cap),
            ("token gold: Fungible<5, 6>;", "5, 6", cap),
            ("token gold: Fungible<uint>;", "uint", "a fungible token has no identifier type: `NonFungible<…>` declares a non-fungible token"),
            ("token gold: Fungible(max_supply: 5);", "(max_supply", "expected `;`"),
            ("token gold: Token;", "Token", kind),
            ("token art: NonFungible;", ";", "`NonFungible` requires the type of its identifiers: `NonFungible<uint>`"),
            ("token art: NonFungible<uint, 5>;", ", 5", "a non-fungible token has no supply cap"),
            ("state total: uint = 0; token gold: Fungible<total>;", "total>", "supply cap of token `gold`: `total` is not a constant"),
            ("const C = true; token gold: Fungible<C>;", "C>", "supply cap of token `gold`: expected uint, found bool"),
            ("fungible gold: Token(max_supply: 1_000u);", "fungible", &*format!("{former} `token gold: Fungible<1_000>`")),
            ("fungible gold: Token;", "fungible", &*format!("{former} `token gold: Fungible`")),
            ("nonfungible art: Token<{ id: uint }>;", "nonfungible", &*format!("{former} `token art: NonFungible<{{ id: uint }}>`")),
            ("fungible gold;", "fungible", "a token is declared with `token`, its kind as its type: `token gold: Fungible<1_000_000>;`"),
        ] {
            refused(&[(body, at, message)]);
        }
    }
    #[test]
    fn sequence_functions_lower_with_the_function_first() {
        let code = compact(
            "state total: uint = 0;
             struct Payment { to: principal, ustx: uint }
             private fn double(n: uint): uint { return n * 2; }
             readonly fn is_big(n: uint): bool { return n > 10; }
             private fn sum(n: uint, acc: uint): uint { return n + acc; }
             private fn pair(n: uint, byte: Buff<1>, flag: bool): { n: uint, byte: Buff<1>, flag: bool } { return { n: n, byte: byte, flag: flag }; }
             private fn send_stx(p: Payment): Result<bool, uint> { return stx.transfer(p.ustx, tx.sender, p.to); }
             private fn check_err(result: Result<bool, uint>, prior: Result<bool, uint>): Result<bool, uint> {
                 return match prior { ok(_v) => result, err(e) => err(e) };
             }
             private fn record(n: uint): bool { total = total + n; return true; }
             private fn unused(): bool { return true; }
             public fn pay(recipients: List<Payment, 200>): Result<bool, uint> {
                 return recipients.map(send_stx).fold(check_err, ok(true));
             }
             public fn f(xs: List<uint, 4>, bytes: Buff<3>, flags: List<bool, 2>): Result<uint, uint> {
                 xs.map(record);
                 let pairs = xs.map(pair, bytes, flags);
                 let big = xs.map(double).filter(is_big).len();
                 let native = xs.fold(clarity::`+`, 0) + [1, 2].map(double).fold(sum, 0);
                 let all = flags.fold(clarity::and, true) && xs.map(clarity::to_int).len() > 0;
                 return ok(xs.fold(sum, big) + pairs.len() + native);
             }",
        );
        for expected in [
            "(define-public (pay (recipients (list 200 { to: principal, ustx: uint }))) (fold check-err (map send-stx recipients) (ok true)))",
            "(begin (map record xs) (let ((pairs (map pair xs bytes flags)) (big (len (filter is-big (map double xs)))) \
             (native (+ (fold + xs u0) (fold sum (map double (list u1 u2)) u0))) \
             (all (and (fold and flags true) (> (len (map to-int xs)) u0))))",
            "(ok (+ (fold sum xs big) (len pairs) native))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn the_function_of_map_filter_and_fold_is_a_name() {
        let d = "const LIMIT = 3u; state total: uint = 0u; map m: Map<uint, uint>; token coin: Fungible; \
                 private fn double(n: uint): uint { return n * 2u; } private fn double_all(n: uint): uint { return n * 4u; }";
        let advice = "`map` expects the name of a function of the contract (private, readonly or public), or `clarity::name` for a simple native function";
        let cases: Vec<(String, &str, &str)> = [
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(triple); }", "triple)", "unknown function `triple`: `map` expects the name of a function of the contract"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(doubl); }", "doubl)", "close name: function `double` (line 1)"),
            ("readonly fn f(xs: List<uint, 3>, g: uint): List<uint, 3> { return xs.map(g); }", "g); }", "`g` is a local binding, not a function: Clarity has no function values."),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(LIMIT); }", "LIMIT)", "`LIMIT` is a constant of the contract, not a function."),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.filter(total); }", "total)", "`total` is a state variable of the contract, not a function. `filter` expects the name"),
            ("readonly fn f(xs: List<uint, 3>): uint { return xs.fold(coin, 0u); }", "coin,", "`coin` is a token of the contract, not a function. `fold` expects the name"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(double(1u)); }", "double(1u)", "without parentheses or arguments: the function is called for each element"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(1u); }", "1u)", "Clarity has neither anonymous functions nor function values: declare a private function and pass its name"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(clarity::len); }", "clarity::len", "`len` cannot be passed to `map`: Clarity accepts there only its simple native functions"),
            ("readonly fn f(xs: List<uint, 3>): List<uint?, 3> { return xs.map(clarity::some); }", "clarity::some", "Write a private function that calls it (Lucid form: `some(value)`)"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(clarity::is_eq); }", "clarity::is_eq", "`is-eq` cannot be passed to `map`"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(clarity::frobnicate); }", "clarity::frobnicate", "unknown Clarity primitive `frobnicate`"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(); }", "map()", "`map(f, …sequences)` expects at least 1 argument, the function to apply, found 0"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.filter(); }", "filter()", "`filter(f)` expects 1 argument, the function that decides, found 0"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.filter(double, xs); }", "filter(double", "`filter(f)` expects 1 argument, the function that decides, found 2"),
            ("readonly fn f(xs: List<uint, 3>): uint { return xs.fold(double); }", "fold(double)", "`fold(f, initial)` expects 2 arguments, the function then the initial value, found 1"),
            ("readonly fn f(xs: List<uint, 3>): uint { return unknown.fold(double, 0u); }", "unknown.fold", "unknown value `unknown`"),
            // Neither closures nor loops: the message says what to write instead.
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(x => x * 2u); }", "x => x * 2u", "Lucid has no anonymous functions: Clarity has neither closures nor functions as values"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map((x) => x * 2u); }", "x) => x * 2u", "Declare a private function and pass its name: `xs.map(double)`"),
            ("public fn f(xs: List<uint, 3>): Result<bool, uint> { for x in xs { total = total + x; } return ok(true); }", "for x in xs", "Lucid has no loops: Clarity has none. Walk a sequence with `xs.map(f)`, `xs.filter(f)` or `xs.fold(f, initial)`"),
            ("public fn f(xs: List<uint, 3>): Result<bool, uint> { while (total < 3u) { total = total + 1u; } return ok(true); }", "while (total", "Lucid has no loops"),
            // The map storage keeps its own methods, and `map` stays a reserved word elsewhere.
            ("readonly fn f(): uint { return m.map(double).len(); }", "m.map(double)", "unknown method `map`"),
            ("readonly fn f(map: uint): uint { return map; }", "map: uint", "`map` is a Lucid keyword, not a name"),
        ]
        .into_iter()
        .map(|(body, at, message)| (format!("{d} {body}"), at, message))
        .collect();
        let cases: Vec<(&str, &str, &str)> =
            cases.iter().map(|(b, a, m)| (b.as_str(), *a, *m)).collect();
        refused(&cases);
        let (message, _) = failure(&format!("contract Example {{ {d} readonly fn f(xs: List<uint, 3>): List<uint, 3> {{ return xs.map(triple); }} }}"), None);
        assert!(message.contains(advice), "{message}");
        // `for` and `while` stay ordinary names.
        assert!(
            compact("readonly fn f(while: uint): uint { let for = while + 1u; return for; }")
                .contains("(let ((for (+ while u1))) for)")
        );
    }
    #[test]
    fn as_max_len_takes_a_literal_bound() {
        let code = compact(
            "state approvals: List<principal, 20> = [];
             public fn approve(): Result<bool, uint> {
                 approvals = approvals.append(tx.sender).as_max_len(20) ?? return err(1);
                 return ok(true);
             }
             readonly fn f(xs: List<uint, 4>, s: Ascii<9>, b: Buff<9>): uint {
                 let wide = xs.as_max_len(10u)!;
                 let short = xs.as_max_len(2) ?? [];
                 return wide.len() + short.len() + (s.as_max_len(3) ?? \"\").len() + (b.as_max_len(0) ?? 0x).len();
             }",
        );
        for expected in [
            "(var-set approvals (unwrap! (as-max-len? (append (var-get approvals) tx-sender) u20) (err u1)))",
            "(let ((wide (unwrap-panic (as-max-len? xs u10))) (short (default-to (list) (as-max-len? xs u2))))",
            "(len (default-to \"\" (as-max-len? s u3)))",
            "(len (default-to 0x (as-max-len? b u0)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        let literal = "`as_max_len` expects a literal bound, from 0 to 4294967295: Clarity reads it at compile time, like the bound of a List<T, N> type. Write for example `xs.as_max_len(20)`";
        refused(&[
            ("readonly fn f(xs: List<uint, 4>, n: uint): List<uint, 4>? { return xs.as_max_len(n); }", "n); }", literal),
            ("const N = 4u; readonly fn f(xs: List<uint, 4>): List<uint, 4>? { return xs.as_max_len(N); }", "N); }", literal),
            ("readonly fn f(xs: List<uint, 4>): List<uint, 4>? { return xs.as_max_len(2 + 2); }", "2 + 2", literal),
            ("readonly fn f(xs: List<uint, 4>): List<uint, 4>? { return xs.as_max_len(-1); }", "-1", literal),
            ("readonly fn f(xs: List<uint, 4>): List<uint, 4>? { return xs.as_max_len(4294967296); }", "4294967296", literal),
            ("readonly fn f(xs: List<uint, 4>): List<uint, 4>? { return xs.as_max_len(); }", "as_max_len()", "`as_max_len(bound)` expects 1 argument, the wanted maximum length, found 0"),
            ("readonly fn f(xs: List<uint, 4>): List<uint, 4>? { return xs.as_max_len(2, 3); }", "as_max_len(2, 3)", "found 2"),
            ("readonly fn f(n: uint): uint? { return n.as_max_len(2); }", "n", "`.as_max_len(bound)` applies to a list, a buffer or a string, found uint"),
            // The value is optional: a variable of the same bound takes its content.
            ("state approvals: List<principal, 20> = []; public fn f(): Result<bool, uint> { approvals = approvals.append(tx.sender).as_max_len(20); return ok(true); }",
             "approvals.append(tx.sender).as_max_len(20)", "the state variable is declared List<principal, 20>, but this value is of type List<principal, 20>?; the value is optional"),
            ("state approvals: List<principal, 20> = []; public fn f(): Result<bool, uint> { approvals = approvals.append(tx.sender); return ok(true); }",
             "approvals.append(tx.sender)", "the maximum length of the value (21) exceeds the declared bound (20). `append` returns a list whose bound is the bound of the list plus one. To return to the declared bound: `xs.append(x).as_max_len(20)`, which returns an optional value (none if the list is already full), to handle with `?? return e`, `?? default` or `!`"),
            ("readonly fn f(a: Buff<3>, b: Buff<3>): Buff<4> { return a.concat(b); }", "a.concat(b)", "(6) exceeds the declared bound (4). To return to the declared bound: `.as_max_len(4)`, which returns an optional value (none if the actual length exceeds 4)"),
        ]);
    }
    #[test]
    fn qualified_calls_accept_every_function_with_evaluated_arguments() {
        let code = compact(
            "public fn pay(a: uint, to: principal): Result<bool, uint> {
                 clarity::`stx-transfer-memo?`(a, tx.sender, to, 0x)?;
                 clarity::`stx-burn?`(clarity::stx_get_balance(to), tx.sender)?;
                 return clarity::`stx-transfer?`(a, tx.sender, to);
             }
             readonly fn f(a: { x: uint }, b: { y: uint }, s: Ascii<8>, p: principal, h: Buff<32>, sig: Buff<65>, sig64: Buff<64>, key: Buff<33>): bool {
                 let merged = clarity::merge(a, b);
                 let xs = clarity::list(merged.x, clarity::len(s));
                 let longer = clarity::append(clarity::concat(xs, xs), 1u);
                 let part = clarity::`slice?`(s, 0u, 2u) ?? clarity::`replace-at?`(s, 0u, \"z\") ?? s;
                 let who = clarity::`principal-of?`(key) ?? return false;
                 let parts = clarity::`principal-destruct?`(p);
                 let built = clarity::`principal-construct?`(0x1a, clarity::hash160(key));
                 return clarity::is_standard(p) && clarity::secp256k1_verify(h, sig, key) && clarity::secp256r1_verify(h, sig64, key)
                     && clarity::`secp256k1-recover?`(h, sig).is_ok() && clarity::`to-ascii?`(1u).is_ok()
                     && clarity::`contract-hash?`(p).is_ok() && clarity::`<`(1u, 2u) && clarity::`>=`(clarity::print(2u), 1u)
                     && clarity::stx_account(p).locked == clarity::stx_get_balance(p) && clarity::is_none(clarity::`tx-sponsor?`)
                     && clarity::is_some(clarity::`tx-sponsor?`) && clarity::stacks_block_height > clarity::chain_id;
             }",
        );
        for expected in [
            "(try! (stx-transfer-memo? a tx-sender to 0x))",
            "(try! (stx-burn? (stx-get-balance to) tx-sender))",
            "(stx-transfer? a tx-sender to)",
            "(merge a b)",
            "(list (get x merged) (len s))",
            "(append (concat xs xs) u1)",
            "(match (slice? s u0 u2) lucid-opt-0 lucid-opt-0 (default-to s (replace-at? s u0 \"z\")))",
            "(unwrap! (principal-of? key) false)",
            "(principal-destruct? p)",
            "(principal-construct? 0x1a (hash160 key))",
            "(is-standard p) (secp256k1-verify h sig key) (secp256r1-verify h sig64 key)",
            "(is-ok (secp256k1-recover? h sig))",
            "(is-ok (to-ascii? u1))",
            "(is-ok (contract-hash? p))",
            "(< u1 u2)",
            "(>= (print u2) u1)",
            "(is-eq (get locked (stx-account p)) (stx-get-balance p))",
            "(is-none tx-sponsor?)",
            "(is-some tx-sponsor?)",
            "(> stacks-block-height chain-id)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn qualified_special_forms_are_refused_with_the_form_to_use() {
        let special = "special form with an argument that is not an evaluated expression";
        refused(&[
            ("private fn inc(n: uint): uint { return n + 1u; } readonly fn f(xs: List<uint, 3>): List<uint, 3> { return clarity::map(inc, xs); }", "clarity::map",
             "`map` requires its Clarity syntactic position (special form with an argument that is not an evaluated expression: use the Lucid form `sequence.map(f, …sequences)` or a clarity<T> { (map …) } block)"),
            ("readonly fn f(xs: List<uint, 3>): uint { return clarity::fold(clarity::`+`, xs, 0u); }", "clarity::fold", "use the Lucid form `sequence.fold(f, initial)` or a clarity<T> { (fold …) } block"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 3> { return clarity::filter(xs, xs); }", "clarity::filter", "use the Lucid form `sequence.filter(f)`"),
            ("readonly fn f(xs: List<uint, 3>): List<uint, 2>? { return clarity::`as-max-len?`(xs, 2u); }", "clarity::`as-max-len?`", "use the Lucid form `sequence.as_max_len(bound)` or a clarity<T> { (as-max-len? …) } block"),
            ("readonly fn f(b: Buff<17>): uint? { return clarity::`from-consensus-buff?`(b, b); }", "clarity::`from-consensus-buff?`", special),
            ("public fn f(): Result<uint, uint> { return clarity::`as-contract?`(1u, 2u); }", "clarity::`as-contract?`",
             "use the Lucid form `as contract with allowances { … }` or a clarity<T> { (as-contract? …) } block"),
            ("public fn f(): Result<uint, uint> { return clarity::`restrict-assets?`(tx.sender, 1u, 2u); }", "clarity::`restrict-assets?`",
             "use the Lucid form `restrict assets of owner with allowances { … }`"),
            ("readonly fn f(): bool { return clarity::with_stx(1u); }", "clarity::with_stx",
             "`with-stx` requires its Clarity syntactic position (allocation: write `stx(amount)` after `with`, in `as contract with … { … }`"),
            ("readonly fn f(): bool { return clarity::with_all_assets_unsafe(); }", "clarity::with_all", "allocation: write `all_assets_unsafe` after `with`"),
            ("readonly fn f(h: uint): uint? { return clarity::`get-stacks-block-info?`(h, h); }", "clarity::`get-stacks", special),
            ("readonly fn f(h: uint): uint? { return clarity::`get-burn-block-info?`(h, h); }", "clarity::`get-burn", special),
            ("readonly fn f(h: uint): uint? { return clarity::`get-tenure-info?`(h, h); }", "clarity::`get-tenure", special),
            ("token coin: Fungible; public fn f(): Result<bool, uint> { return clarity::`ft-burn?`(coin, 1u, tx.sender); }", "clarity::`ft-burn?`",
             "use the Lucid form `asset.burn(amount, owner)` or a clarity<T> { (ft-burn? …) } block"),
            // A special form that has a Lucid spelling names it.
            ("import { reader as R } from .traits; readonly fn f(t: Trait<R>): principal { return clarity::contract_of(t); }", "clarity::contract_of",
             "use the Lucid form `contract.of(target)` or a clarity<T> { (contract-of …) } block"),
            ("map m: Map<uint, uint>; public fn f(): Result<bool, uint> { return ok(clarity::map_set(m, 1u, 2u)); }", "clarity::map_set", "use the Lucid form `m[key] = value, m.set(key, value)`"),
            ("map m: Map<uint, uint>; readonly fn f(): uint? { return clarity::`map-get?`(m, 1u); }", "clarity::`map-get?`", "use the Lucid form `m[key]`"),
            ("token coin: Fungible; readonly fn f(): uint { return clarity::ft_get_supply(coin); }", "clarity::ft_get_supply", "use the Lucid form `asset.total_supply()`"),
            ("readonly fn f(): uint { return clarity::if(true, 1u, 2u); }", "clarity::if", "use the Lucid form `if cond { … } else { … }`"),
            ("readonly fn f(): bool { return clarity::and(true, false); }", "clarity::and", "use the Lucid form `a && b`"),
            ("readonly fn f(): bool { return clarity::or(true, false); }", "clarity::or", "use the Lucid form `a || b`"),
            ("readonly fn f(o: uint?): uint { return clarity::match(o, 1u, 2u); }", "clarity::match", "use the Lucid form `match value { … }"),
            ("readonly fn f(): uint { return clarity::let(1u, 2u); }", "clarity::let", "use the Lucid form `let name = expr;`"),
            ("public fn f(): Result<bool, uint> { return ok(clarity::`asserts!`(true, err(1u))); }", "clarity::`asserts!`", "use the Lucid form `require(test, thrown);`"),
            ("readonly fn f(a: { x: uint }): uint { return clarity::get(a, a); }", "clarity::get", "use the Lucid form `tuple.field`"),
            ("state s: uint = 0u; readonly fn f(): uint { return clarity::var_get(s); }", "clarity::var_get", "use the Lucid form `state_name`"),
            ("public fn f(): Result<bool, uint> { return clarity::`contract-call?`(1u, 2u); }", "clarity::`contract-call?`", special),
            // Keywords, functions and declarations each keep their own position.
            ("readonly fn f(): principal { return clarity::tx_sender(); }", "clarity::tx_sender", "`tx-sender` requires its Clarity syntactic position (keyword: write it without parentheses)"),
            ("readonly fn f(): uint { return clarity::len; }", "clarity::len", "`len` requires its Clarity syntactic position (function: call it with its arguments)"),
            ("readonly fn f(): uint { return clarity::define_map(1u); }", "clarity::define_map", "(declaration: write `map` or a clarity { (define-map …) } block at the level of the contract)"),
            ("readonly fn f(): uint { return clarity::define_constant; }", "clarity::define_constant", "declaration: write `const`"),
            // Unknown or unavailable names.
            ("readonly fn f(s: Ascii<4>): Ascii<4>? { return clarity::slice(s, 0u, 1u); }", "clarity::slice", "unknown Clarity primitive `slice`; close names: slice?"),
            ("readonly fn f(o: uint?): bool { return clarity::is_som(o); }", "clarity::is_som", "unknown Clarity primitive `is-som`; close names: is-some"),
            ("readonly fn f(): uint { return clarity::frobnicate_everything(); }", "clarity::frobnicate", "unknown Clarity primitive `frobnicate-everything`"),
            ("readonly fn f(): uint { return clarity::block_height; }", "clarity::block_height", "`block-height` is unavailable in Clarity 7"),
            ("readonly fn f(): uint { return clarity::at_block(0x, 1u); }", "clarity::at_block", "`at-block` is unavailable in Clarity 7"),
            // Backticks give a name without Lucid spelling only.
            ("readonly fn f(): uint { return clarity::`bit-and`(1u, 2u); }", "`bit-and`",
             "`` clarity::`bit-and` ``: backticks designate a name without a Lucid spelling; write `clarity::bit_and`"),
            ("readonly fn f(): uint { return clarity::bitAnd(1u, 2u); }", "bitAnd",
             "`clarity::bitAnd`: capital letter in a name. A primitive is written as in Clarity, each `-` turned into `_`: write `clarity::bit_and`"),
            ("readonly fn f(): uint { return clarity::bit_AND(1u, 2u); }", "bit_AND", "write `clarity::bit_and`"),
            ("readonly fn f(): bool { return clarity::isStandard(tx.sender); }", "isStandard", "write `clarity::is_standard`"),
            ("readonly fn f(): uint { return clarity::; }", "; }", "expected a primitive name after `clarity::`"),
            ("readonly fn f(): uint { return clarity::1u; }", "1u; }", "expected a primitive name"),
        ]);
    }
    #[test]
    fn the_registry_classifies_the_arguments_of_every_entry() {
        let registry: serde_json::Value =
            serde_json::from_str(include_str!("primitives.json")).unwrap();
        let entries = registry["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 153);
        let count = |kind: &str, args: &str| {
            entries
                .iter()
                .filter(|e| e["kind"] == kind && e["args"] == args)
                .count()
        };
        assert_eq!(count("function", "evaluated"), 81);
        assert_eq!(count("function", "special"), 45);
        assert_eq!(count("keyword", "none"), 16);
        assert_eq!(count("definition", "special"), 11);
        // The VM evaluates the arguments of a native function before the call.
        for e in entries {
            if matches!(e["dispatch"].as_str(), Some("Native" | "Native205")) {
                assert_eq!(e["args"], "evaluated", "{}", e["clarity_name"]);
            }
        }
        // Forms that read a name, a type, a callback or a list of allowances stay special.
        for name in [
            "map",
            "filter",
            "fold",
            "as-contract?",
            "restrict-assets?",
            "with-stx",
            "with-ft",
            "with-nft",
            "with-pox",
            "with-staking",
            "with-all-assets-unsafe",
            "contract-of",
            "from-consensus-buff?",
            "as-max-len?",
            "get-burn-block-info?",
            "get-tenure-info?",
            "get-stacks-block-info?",
            "let",
            "match",
            "if",
            "and",
            "or",
            "asserts!",
            "get",
            "tuple",
            "contract-call?",
            "var-get",
            "map-get?",
            "ft-mint?",
            "nft-burn?",
        ] {
            let entry = entries.iter().find(|e| e["clarity_name"] == name).unwrap();
            assert_eq!(entry["args"], "special", "{name}");
        }
    }
    fn compile(body: &str) -> Result<String, String> {
        lower::compile(&crate::ast::example(body), 7)
            .map(|code| code.program.text)
            .map_err(|error| error.message)
    }
    #[test]
    fn the_depth_of_the_published_clarity_is_measured_as_clarity_counts_it() {
        use clarity::{nesting, PARSED_DEPTH, PUBLISHED_DEPTH, SIMNET_DEPTH};
        let nest = |depth: usize, leaf: &str| {
            format!(
                "(define-public (f) {}{leaf}{})",
                "(begin ".repeat(depth - 1),
                ")".repeat(depth - 1)
            )
        };
        // The define is at 1; a value weighs 0 (a name, a number), 1 (a buffer, a standard
        // principal) or 2 (a string, a contract principal) beyond the list that holds it.
        for (leaf, weight) in [
            ("u1", 0),
            ("tx-sender", 0),
            ("0x01", 1),
            ("'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM", 1),
            ("\"a (b) ;; c\"", 2),
            ("u\"ab\"", 2),
            (".token", 2),
            ("'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.token", 2),
        ] {
            let limit = SIMNET_DEPTH - weight;
            let [kept] = nesting(&nest(limit, leaf)).try_into().ok().unwrap();
            assert_eq!((kept.depth, kept.simnet), (limit, SIMNET_DEPTH), "{leaf}");
            assert_eq!(kept.function.as_deref(), Some("f"));
            assert!(kept.beyond.is_none(), "{leaf}");
            let [beyond] = nesting(&nest(limit + 1, leaf)).try_into().ok().unwrap();
            let (_, depth, found) = beyond.beyond.expect(leaf);
            assert_eq!((depth, found), (limit + 1, weight), "{leaf}");
        }
        // A tuple `{ … }` counts as two lists for the simnet, as one for the checker of
        // publication; a comment counts nothing; a constant is not a function body.
        let [tuple] = nesting("(define-read-only (g) (ok {a: u1}))")
            .try_into()
            .ok()
            .unwrap();
        assert_eq!((tuple.depth, tuple.simnet), (3, 4));
        let commented = format!("{} ;; (((((\n", nest(3, "u1"));
        assert_eq!(nesting(&commented)[0].depth, 3);
        let constant = format!(
            "(define-constant C {}u1{})",
            "(+ u1 ".repeat(50),
            ")".repeat(50)
        );
        let [constant] = nesting(&constant).try_into().ok().unwrap();
        assert!(constant.function.is_none() && constant.beyond.is_none());
        // Publication: refused from 133 lists, at the first list too deep.
        let refused = |text: &str| nesting(text)[0].refused;
        assert_eq!(refused(&nest(PUBLISHED_DEPTH, "u1")), None);
        let text = nest(PUBLISHED_DEPTH + 1, "u1");
        assert_eq!(
            refused(&text),
            Some((
                text.rfind('(').unwrap(),
                PUBLISHED_DEPTH + 1,
                PUBLISHED_DEPTH
            ))
        );
        // A tuple `{ … }` is one level for the checker and two for the parser, which refuses
        // beyond 134 (stacks-core 4.1.0): 131 lists around `{a: u1}` are published (checker
        // 132, parser 133), 132 are refused by the checker.
        assert_eq!(refused(&nest(PUBLISHED_DEPTH - 1, "{a: u1}")), None);
        let text = nest(PUBLISHED_DEPTH, "{a: u1}");
        assert_eq!(
            refused(&text),
            Some((
                text.find('{').unwrap(),
                PUBLISHED_DEPTH + 1,
                PUBLISHED_DEPTH
            ))
        );
        // Braces along a path: 44 levels of `(get a {a: …})` are published (parser 133,
        // checker 89), 45 are refused by the parser at the 45th brace (136); the same 44
        // levels written `(tuple (a …))` nest 133 lists, refused by the checker. A tuple
        // literal is never refused where its list form is published.
        let gets = |n: usize| {
            let open = "(get a {a: ".repeat(n);
            format!("(define-constant c {open}u1{})", "})".repeat(n))
        };
        assert_eq!(refused(&gets(44)), None);
        let text = gets(45);
        let last = text.rfind('{').unwrap();
        assert_eq!(refused(&text), Some((last, PARSED_DEPTH + 2, PARSED_DEPTH)));
        let lists = |n: usize| {
            let open = "(get a (tuple (a ".repeat(n);
            format!("(define-constant c {open}u1{})", ")))".repeat(n))
        };
        let text = lists(44);
        assert_eq!(
            refused(&text),
            Some((text.rfind("(a ").unwrap(), 133, PUBLISHED_DEPTH))
        );
    }
    #[test]
    fn terminal_guards_are_lowered_flat_beyond_what_the_simnet_deploys() {
        let guards = |count: usize| {
            let mut body =
                String::from("state total: uint = 0; public fn f(n: uint): Result<uint, uint> {");
            for i in 1..=count {
                body += &format!(" if n == {i} {{ total = {i}; return ok({i}); }} total += 1;");
            }
            body + " return ok(total); }"
        };
        // Eighteen guards: S1, the rest of the function in the else branch, 40 lists deep.
        let kept = compact(&guards(18));
        assert!(kept.contains("(if (is-eq n u1) (begin (var-set total u1) (ok u1)) (begin"));
        assert!(!kept.contains("asserts!"));
        // Nineteen: 42 lists with S1, beyond the 41 of the simnet; each guard is an asserts!.
        let flat = compact(&guards(19));
        assert!(flat.contains(
            "(begin (asserts! (not (is-eq n u1)) (begin (var-set total u1) (ok u1))) \
             (var-set total (+ (var-get total) u1)) (asserts! (not (is-eq n u2))"
        ));
        assert!(!flat.contains("(if "));
        let output = lower::compile(&format!("contract Example {{ {} }}", guards(19)), 7).unwrap();
        assert!(output.deep.is_empty());
        // The probe makes the same choice.
        assert!(!output.probe.text.contains("(if (is-eq n u1)"));
    }
    #[test]
    fn nesting_too_deep_is_refused_or_reported_where_it_is_written() {
        on_the_stack_of_lucidc(nesting_too_deep_is_refused_or_reported_where_it_is_written_deep);
    }
    fn nesting_too_deep_is_refused_or_reported_where_it_is_written_deep() {
        let nested = |count: usize| {
            let mut body = String::from(
                "state total: uint = 0;\npublic fn f(n: uint): Result<uint, uint> {\n",
            );
            for i in 1..=count {
                body += &format!("if n > {i} {{\n");
            }
            body += "total += 1;\n";
            body += &"}\n".repeat(count);
            body + "return ok(total);\n}"
        };
        let src = |count| format!("contract Example {{\n{}\n}}", nested(count));
        // Eighteen nested ifs: 41 lists. Nineteen: the statement of the deepest one is the
        // first list beyond, reported where it is written.
        assert!(lower::compile(&src(18), 7).unwrap().deep.is_empty());
        let text = src(19);
        let output = lower::compile(&text, 7).unwrap();
        let [deep] = output.deep.try_into().ok().unwrap();
        assert_eq!(
            (deep.function.as_str(), deep.depth, deep.weight),
            ("f", 42, 0)
        );
        assert!(text[deep.at..].starts_with("total += 1;"));
        // 64: 132 lists, published (the statement of the deepest `if` is its branch, F3); 65:
        // 133, refused by Clarity, and by the compiler first.
        assert!(lower::compile(&src(64), 7).is_ok());
        let text = src(65);
        let error = lower::compile(&text, 7).err().unwrap();
        assert!(
            text[error.at..].starts_with("total += 1;"),
            "{}",
            &text[error.at..]
        );
        assert_eq!(
            error.message,
            "the Clarity produced nests 133 lists deep here, and Clarity refuses an expression \
             nested deeper than 132 (`AST has too deep of an expression nesting`): move part of \
             it into a private function"
        );
        // The warning, on the word written there, silenced by an `@allow` of the function.
        let warned = |text: &str| {
            let module = parser::Parser::parse(text).unwrap();
            let typed = typer::check(&module, None);
            let built = lower::lower(text, 7, &module, None, &typed).unwrap();
            lint::linted(&module, &typed, Some(&built.deep))
                .iter()
                .map(|d| (text[d.at..d.end].to_owned(), d.message.clone()))
                .collect::<Vec<_>>()
        };
        let [(word, message)] = warned(&src(19)).try_into().ok().unwrap();
        assert_eq!(word, "total");
        assert!(message.starts_with(
            "the Clarity of `f` nests 42 lists deep here, beyond the 41 that the simnet of \
             Clarinet 4.3.0 deploys in a function body"
        ));
        let allowed = src(19).replace("public fn f", "@allow(deep-nesting)\npublic fn f");
        assert!(warned(&allowed).is_empty());
        // A `clarity` block is measured as Clarity counts it, a tuple `{ … }` two levels for
        // the parser: 44 levels of `(get a {a: …})` are published, 45 refused at the 45th brace.
        let gets = |n: usize| {
            let open = "(get a {a: ".repeat(n);
            format!(
                "contract Example {{\nclarity {{\n(define-constant c {open}u1{})\n}}\n}}",
                "})".repeat(n)
            )
        };
        assert!(lower::compile(&gets(44), 7).is_ok());
        let text = gets(45);
        let error = lower::compile(&text, 7).err().unwrap();
        assert_eq!(error.at, text.match_indices('{').nth(46).unwrap().0);
        assert_eq!(
            error.message,
            "the Clarity produced nests 136 lists deep here, a tuple `{ … }` counting as two \
             lists, and Clarity refuses an expression nested deeper than 134 (`AST has too deep \
             of an expression nesting`): move part of it into a private function"
        );
    }
    #[test]
    fn tuples_are_written_with_braces_as_clarinet_format_spaces_them() {
        on_the_stack_of_lucidc(tuples_are_written_with_braces_as_clarinet_format_spaces_them_deep);
    }
    fn tuples_are_written_with_braces_as_clarinet_format_spaces_them_deep() {
        // Values and types, one field or several, nested, in a list, a spread, a map key; a
        // `clarity` block keeps what it writes.
        let code = compact(
            "struct Pair { a: uint, b: { c: bool } }
             map pairs: Map<{ owner: principal }, Pair>;
             public fn put(x: Pair): Result<bool, uint> {
                 pairs.set({ owner: tx.sender }, { ...x, a: 1u });
                 return ok(true);
             }
             readonly fn make(): List<Pair, 2> { return [{ a: 1u, b: { c: true } }]; }
             readonly fn raw(): uint { return clarity<uint> { (get a (tuple (a u1))) }; }",
        );
        for expected in [
            "(define-map pairs { owner: principal } { a: uint, b: { c: bool } })",
            "(define-public (put (x { a: uint, b: { c: bool } }))",
            "(map-set pairs { owner: tx-sender } (merge x { a: u1 }))",
            "(define-read-only (make) (list { a: u1, b: { c: true } }))",
            "(get a (tuple (a u1)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // Only `tuple` followed by pairs keyed by a name is a tuple.
        use clarity::{app, atom, list, Document, Form};
        let pair = |k: &str, v: &str| list(0, vec![atom(0, k), atom(0, v)]);
        let shown = |f: Form| Document::render(&[f]).text;
        assert_eq!(
            shown(app(0, "tuple", vec![pair("a", "u1")])),
            "{ a: u1 }\n\n"
        );
        let two = app(0, "tuple", vec![pair("a", "u1"), pair("b", "u2")]);
        assert_eq!(shown(two), "{ a: u1, b: u2 }\n\n");
        assert_eq!(shown(app(0, "tuple", vec![])), "(tuple)\n\n");
        assert_eq!(shown(app(0, "tuple", vec![atom(0, "x")])), "(tuple x)\n\n");
        let keyed = app(
            0,
            "tuple",
            vec![list(0, vec![pair("a", "u1"), atom(0, "u2")])],
        );
        assert_eq!(shown(keyed), "(tuple ((a u1) u2))\n\n");
        // The braces and each field map back to the source.
        let src = crate::ast::example("readonly fn f(n: uint): uint { return { a: 1u, b: n }.b; }");
        let program = lower::compile(&src, 7).unwrap().program;
        let at = |needle: &str| program.source_at(program.text.find(needle).unwrap());
        assert!(src[at("{ a:")..].starts_with("{ a: 1u"));
        assert!(src[at("u1")..].starts_with("1u"));
        assert!(src[at("n }")..].starts_with("n }"));
        // Depth: a tuple at the deepest point is one level for the checker of publication, so
        // 64 nested statement ifs around `pairs.set(n, { a: n + 1, b: n })` are published (the
        // `map-set` at 130 lists, `(+ n u1)` at 132 for the checker and 133 for the parser),
        // where `(tuple (a (+ n u1)) (b n))` nests 133 lists; at 65, the braces are refused.
        // For the simnet, a tuple is two lists and its word `tuple` stands one level above the
        // fields, as in the list form: the warning counts the same depth.
        let nested = |count: usize| {
            let mut body = String::from(
                "map pairs: Map<uint, { a: uint, b: uint }>;\npublic fn f(n: uint): Result<uint, uint> {\n",
            );
            for i in 1..=count {
                body += &format!("if n > {i} {{\n");
            }
            body += "pairs.set(n, { a: n + 1, b: n });\n";
            body += &"}\n".repeat(count);
            format!("contract Example {{\n{body}return ok(n);\n}}\n}}")
        };
        let output = lower::compile(&nested(64), 7).unwrap();
        assert!(output
            .program
            .text
            .contains("(map-set pairs n { a: (+ n u1), b: n })"));
        let text = nested(65);
        let error = lower::compile(&text, 7).err().unwrap();
        assert!(text[error.at..].starts_with("{ a: n + 1"));
        assert!(error
            .message
            .starts_with("the Clarity produced nests 133 lists deep here"));
        let [deep] = lower::compile(&nested(19), 7)
            .unwrap()
            .deep
            .try_into()
            .ok()
            .unwrap();
        assert_eq!((deep.depth, deep.weight), (42, 0));
        assert!(nested(19)[deep.at..].starts_with("{ a: n + 1"));
    }
    #[test]
    fn a_default_without_effect_lowers_to_default_to() {
        let code = compact(
            "const LIMIT = 9u;
             state total: uint = 0;
             map m: Map<uint, uint>;
             map pairs: Map<uint, { a: uint, b: bool }>;
             private fn fallback(): uint { total += 1; return 9; }
             public fn f(o: uint?, p: uint?, k: uint, a: uint): Result<uint, uint> {
                 let x = m[k] ?? 0;
                 let y = o ?? LIMIT;
                 let z = o ?? total;
                 let w = o ?? a;
                 let q = pairs[k] ?? { a: a, b: true };
                 let r = o ?? p ?? 4u;
                 let s = o ?? m[a] ?? k;
                 let calls = o ?? fallback();
                 let sums = o ?? a + 1;
                 let forced = o ?? p!;
                 let read = o ?? m[k]!;
                 return ok(x + y + z + w + q.a + r + s + calls + sums + forced + read);
             }",
        );
        for expected in [
            // An inert default: a literal, a constant, a `state`, a parameter, a tuple of them,
            // a chain of `??` (right-associative), a map read.
            "(x (default-to u0 (map-get? m k)))",
            "(y (default-to LIMIT o))",
            "(z (default-to (var-get total) o))",
            "(w (default-to a o))",
            "(q (default-to { a: a, b: true } (map-get? pairs k)))",
            "(r (default-to (default-to u4 p) o))",
            "(s (default-to (default-to k (map-get? m a)) o))",
            // `default-to` evaluates its default first, even for `some(…)`: a call, arithmetic
            // (an overflow), `!` (an abort) stay in the `none` branch of a `match`.
            "(calls (match o lucid-opt-0 lucid-opt-0 (fallback)))",
            "(sums (match o lucid-opt-1 lucid-opt-1 (+ a u1)))",
            "(forced (match o lucid-opt-2 lucid-opt-2 (unwrap-panic p)))",
            "(read (match o lucid-opt-3 lucid-opt-3 (unwrap-panic (map-get? m k))))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // On a value that is always `none`, `(default-to u0 (absent))` is valid Clarity, where
        // the `match` was not: the type checker refuses `??` there all the same, a rule of Lucid
        // since v0.13 (`tests/typing/invalid/default-always-none.luc` keeps a `match`).
        let src = crate::ast::example(
            "private fn absent(): uint? { return none; }
             readonly fn f(): uint { return absent() ?? 0u; }",
        );
        let error = lower::compile(&src, 7).err().unwrap();
        assert_eq!(
            error.message,
            "`??` on a value that is always none: the type of its content is undetermined"
        );
        assert!(src[error.at..].starts_with("absent() ?? 0u"));
        let module = parser::Parser::parse(&src).unwrap();
        let typed = typer::check(&module, None);
        let built = lower::lower(&src, 7, &module, None, &typed).unwrap();
        assert!(built
            .program
            .text
            .contains("(define-read-only (f)\n  (default-to u0 (absent)))"));
    }
    #[test]
    fn nested_operations_are_flattened_by_rule_c() {
        let code = compact(
            "map m: Map<uint, uint>;
             private fn g(n: uint): uint { return n; }
             readonly fn logic(a: bool, b: bool, c: bool, d: bool): bool {
                 return (a && b && c && d) || (a || b || c) || (a && b || c);
             }
             readonly fn sums(a: uint, b: uint, c: uint, d: uint, k: uint): uint {
                 let s = a + b + c + d;
                 let p = a * b * c;
                 let q = a - b - c;
                 let r = a / b / c;
                 let call = a + b + g(c);
                 let product = a + b + c * d;
                 let right = a + (b + c);
                 let forced = a + b + m[k]!;
                 let rest = a % b % c;
                 return s + p + q + r + call + product + right + forced + rest;
             }
             readonly fn signs(a: int, b: int, c: int): int { return -a - b - c; }
             readonly fn joined(s: Ascii<4>, t: Ascii<4>, u: Ascii<4>): Ascii<16> {
                 let tail = s.concat(t).concat(u);
                 return tail.concat(s).concat(clarity<Ascii<0>> { \"\" });
             }
             private fn hex(n: uint): Buff<1> { return 0x00; }
             private fn exit(o: Buff<1>?): Buff<1>? { let b = o?; return some(b); }
             public fn chains(acc: Buff<4>, n: uint, o: Buff<1>?, xs: List<uint, 2>, w: Utf8<2>): Result<uint, uint> {
                 let called = acc.concat(hex(n)).concat(hex(n + 1));
                 let exits = acc.concat(hex(n)).concat(o ?? return err(1u));
                 let mapped = xs.concat(xs).concat(xs.map(next)).concat([n]);
                 let text = w.concat(w).concat(clarity::int_to_utf8(n));
                 let right = acc.concat(hex(n).concat(hex(n)));
                 let split = (acc.concat(hex(n))).concat(hex(n));
                 return ok(called.len() + exits.len() + mapped.len() + text.len() + right.len() + split.len());
             }
             private fn next(n: uint): uint { return n + 1; }",
        );
        for expected in [
            // `and` and `or` take a left operand that is the same operation, always; a right
            // operand stays an argument.
            "(or (and a b c d) (or a b c) (or (and a b) c))",
            // Arithmetic takes an inert right operand: a name, a constant, a read; `concat`, any
            // operand (E11, v0.14), since it cannot fail.
            "(s (+ a b c d))",
            "(p (* a b c))",
            "(q (- a b c))",
            "(r (/ a b c))",
            "(tail (concat s t u))",
            // A call, arithmetic, `!`, a `clarity` block: the step before is checked first, so
            // it stays nested; a right nesting and `mod` are never flattened, and the unary
            // `(- a)` is an operand, never a subtraction that takes another.
            "(call (+ (+ a b) (g c)))",
            "(product (+ (+ a b) (* c d)))",
            "(right (+ a (+ b c)))",
            "(forced (+ (+ a b) (unwrap-panic (map-get? m k))))",
            "(rest (mod (mod a b) c))",
            "(- (- a) b c)",
            // `concat` cannot fail: whatever its last operand (a call, an exit, a `clarity`
            // block, arithmetic), a left chain is one call, its operands in the order written;
            // a right nesting stays as written.
            "(concat tail s \"\")",
            "(called (concat acc (hex n) (hex (+ n u1))))",
            "(exits (concat acc (hex n) (unwrap! o (err u1))))",
            "(mapped (concat xs xs (map next xs) (list n)))",
            "(text (concat w w (int-to-utf8 n)))",
            "(right (concat acc (concat (hex n) (hex n))))",
            "(split (concat acc (hex n) (hex n)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn postfix_precedes_lazy_right_associative_default() {
        let code=compile("private fn f(x: Result<uint?, uint>, y: uint?): Result<uint,uint> { return ok(x? ?? y ?? 4u); }").unwrap();
        assert!(code.contains("(default-to (default-to u4 y) (try! x))"));
    }
    #[test]
    fn nested_types_and_exact_abi_names() {
        let code=compile("readonly fn read_entry(x: List<Result<uint?,bool>,12>): uint { let y: List<Result<uint?,bool>,12>=x; return 0u; }").unwrap();
        assert!(code.contains("(read-entry (x (list 12 (response (optional uint) bool))))"));
    }
    #[test]
    fn native_braces_comments_and_strings_are_lexically_isolated() {
        let code = compile(
            r#"clarity {
            ;; } } fake closing delimiters
            (define-constant label u"}")
            (define-data-var counter uint u0)
        }
        readonly fn read(): uint { return clarity<uint> { (get n { n: (var-get counter) }) }; }"#,
        )
        .unwrap();
        assert!(code.contains("(define-constant label u\"}\")"));
        assert!(code.contains("(get n { n: (var-get counter) })"));
        assert!(compile("readonly fn f(): uint { return clarity<uint> { u1 u2 }; }").is_err());
    }
    #[test]
    fn fresh_names_avoid_lucid_and_native_bindings() {
        let code=compile("clarity { (define-constant lucid-opt-0 u9) } readonly fn f(x: uint?): uint { return x ?? lucid_opt_0; }").unwrap();
        assert!(code.contains("(default-to lucid-opt-0 x)"));
        // A Lucid spelling that converts to a generated name is avoided too.
        let code = compile(
            "readonly fn f(x: uint?, lucid_opt_0: uint): uint { return x ?? lucid_opt_0; }",
        )
        .unwrap();
        assert!(code.contains("(default-to lucid-opt-0 x)"));
    }
    #[test]
    fn escaped_names_and_context_are_distinct() {
        let code=compile("@name(\"tx\") const TX = { sender: 7u }; readonly fn f(): uint { return TX.sender; } readonly fn who(): principal { return tx.sender; }").unwrap();
        assert!(code.contains("(get sender tx)"));
        assert!(code.contains("tx-sender"));
    }
    #[test]
    fn integer_boundaries_and_separators() {
        for value in [
            "-170141183460469231731687303715884105728",
            "340282366920938463463374607431768211455u",
            "1_000u",
        ] {
            assert!(compile(&format!("const X = {value};")).is_ok());
        }
        for value in [
            "-170141183460469231731687303715884105729",
            "340282366920938463463374607431768211456u",
            "1__0u",
            "1_u",
            "0x0",
        ] {
            assert!(compile(&format!("const X = {value};")).is_err());
        }
    }
    #[test]
    fn unknown_forms_and_misplaced_names_produce_diagnostics() {
        for body in [
            "state x: unknowntype = 0u;",
            "const x = 1u; private fn f(): uint { x = 3u; return x; }",
            "struct A { x: A }",
            "private fn f(): bool { return 1u < 2u < 3u; }",
            "private fn f(): uint { return clarity::block_height; }",
            "private fn f(): uint { return clarity::if(true, 1u, 2u); }",
            "private fn f(): uint { return 1u; return 2u; }",
        ] {
            assert!(compile(body).is_err(), "{body}");
        }
    }
    #[test]
    fn aliases_expand_to_structural_tuple_types() {
        let code=compile("struct Entry { amount: uint, owner: principal } readonly fn amount_of(e: Entry): uint { return e.amount; }").unwrap();
        assert!(code.contains("{ amount: uint, owner: principal }"));
        assert!(code.contains("(get amount e)"));
    }
    #[test]
    fn type_aliases_are_replaced_by_their_type() {
        // Each use is the type, written in full; nothing is emitted for the alias.
        let with = compact(
            "type Memo = Buff<34>?; type Owner = principal; type Entry = { owner: Owner, memo: Memo };
             type Entries = List<Entry, 2>; struct Pay { entry: Entry, note: Memo }
             map pays: Map<Owner, Pay>; state last: Memo = none; token badge: NonFungible<Entry>;
             public fn pay(memo: Memo, entries: Entries): Result<Memo, uint> {
                 let first: Entry? = entries[0];
                 last = memo;
                 return ok(clarity<Memo> { none });
             }
             readonly fn decode(b: Buff<64>): Entry? { return from_consensus_buff<Entry>(b); }",
        );
        let without = compact(
            "struct Pay { entry: { owner: principal, memo: Buff<34>? }, note: Buff<34>? }
             map pays: Map<principal, Pay>; state last: Buff<34>? = none;
             token badge: NonFungible<{ owner: principal, memo: Buff<34>? }>;
             public fn pay(memo: Buff<34>?, entries: List<{ owner: principal, memo: Buff<34>? }, 2>): Result<Buff<34>?, uint> {
                 let first: { owner: principal, memo: Buff<34>? }? = entries[0];
                 last = memo;
                 return ok(clarity<Buff<34>?> { none });
             }
             readonly fn decode(b: Buff<64>): { owner: principal, memo: Buff<34>? }? {
                 return from_consensus_buff<{ owner: principal, memo: Buff<34>? }>(b);
             }",
        );
        assert_eq!(with, without);
        assert!(!with.contains("Memo") && !with.contains("Entry"), "{with}");
        // A trait reference through an alias, a public function that returns one.
        let traits = compact(
            "import { reader as Reader } from .traits; type Feed = Trait<Reader>;
             type Answer = Result<uint, uint>;
             public fn read(f: Feed): Answer { return f.read(1u); }",
        );
        assert!(
            traits.contains("(define-public (read (f <Reader>)) (contract-call? f read u1))"),
            "{traits}"
        );
        for (body, message) in [
            ("type A = List<B, 2>; type B = A?;", "recursive type alias `A`: a type alias is replaced by its type, which cannot contain the alias, directly or through another type"),
            ("type A = Missing;", "unknown type `Missing`"),
            ("struct A { x: uint } type A = uint;", "duplicate type name `A`: the struct `A` (line 1) already has it; rename the type alias"),
            ("type A = uint; type A = int;", "duplicate type name `A`: the type alias `A` (line 1) already has it; rename the type alias"),
            ("struct A { x: uint } struct A { y: uint }", "duplicate type name `A`: the struct `A` (line 1) already has it; rename the struct"),
            // A type name names a struct, an alias or a trait imported under an alias, not two.
            ("import { reader as Reader } from .traits; type Reader = uint;", "`Reader` is already the name of the imported trait `Reader` (line 1), which `Trait<Reader>` names; rename the type alias"),
            ("import { reader as Reader } from .traits; struct Reader { x: uint }", "`Reader` is already the name of the imported trait `Reader` (line 1), which `Trait<Reader>` names; rename the struct"),
            ("type Fee = uint; readonly fn f(): uint { return Fee; }", "`Fee` is a type alias (line 1), a type, not a value: it is written where a type is expected (`x: Fee`)"),
            ("type fee = uint;", "type alias `fee` is written in PascalCase, without `_`: `Fee`"),
            ("type Count = uint; public fn f(): Count { return 1; }", "a public function must declare Result<T,E>"),
        ] {
            assert_eq!(compile(body).err().as_deref(), Some(message), "{body}");
        }
    }
    #[test]
    fn match_orders_patterns_and_evaluates_nested_subject_once() {
        let code = compile(
            "private fn source(a: bool): Result<uint?, uint> { return if a { ok(some(1u)) } else { err(1u) }; }
             readonly fn f(): uint {
                 return match source(true) {
                     err(v) => v,
                     ok(v) => match v { none => 0u, some(n) => n },
                 };
             }",
        )
        .unwrap();
        let compact = code.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(compact.contains("(match (source true) v (match v n n u0) v v)"));
    }
    #[test]
    fn match_requires_two_complementary_patterns() {
        for patterns in [
            "",
            "none => 1u",
            "ok(x) => x, some(x) => x",
            "none => 1u, none => 2u",
            "ok(x) => x, err(y) => y, none => 0u",
        ] {
            let body =
                format!("private fn f(a: uint?): uint {{ return match a {{ {patterns} }}; }}");
            assert!(compile(&body).is_err(), "{patterns}");
        }
    }
    #[test]
    fn match_binding_is_local_to_its_arm() {
        for body in [
            "private fn f(a: uint?): uint { return match a { some(n) => n, none => n }; }",
            "private fn f(a: uint?): uint { match a { some(n) => n, none => 0u }; return n; }",
            "private fn f(a: uint?): uint { return match a { some(a) => a, none => 0u }; }",
        ] {
            assert!(compile(body).is_err(), "{body}");
        }
    }
    const ASSETS: &str = "token vault_share: Fungible; token art: NonFungible<uint>; \
        state log: uint = 0u; const ERR_LIMIT = err(900u); \
        import { ft as Ft } from .traits; ";
    #[test]
    fn as_contract_lowers_allowances_and_a_lucid_body() {
        let code = compact(&format!(
            "{ASSETS}
             public fn pay(amount: uint, to: principal): Result<bool, uint> {{
                 return as contract with stx(amount) {{ stx.transfer(amount, contract.self, to)? }};
             }}
             public fn several(amount: uint, id: uint, to: principal, token: Trait<Ft>): Result<uint, uint> {{
                 let moved = as contract with stx(amount), ft(vault_share, 5u), nft(art, [id, 2u]),
                         ft(.wrapped, \"wrapped-token\", amount), nft(contract.of(token), \"*\", []),
                         staking(amount), pox {{
                     log = log + 1u;
                     stx.transfer(amount, tx.sender, to)?;
                     let left = stx.balance_of(tx.sender);
                     require(left > 0u, ERR_LIMIT);
                     token.transfer(amount, tx.sender, to)?;
                     left
                 }} ?? return ERR_LIMIT;
                 as contract {{ print(contract.caller); }}?;
                 as contract with all_assets_unsafe {{ token.transfer(1u, tx.sender, to)?; }}?;
                 return match as contract {{ moved }} {{ ok(v) => ok(v), err(index) => err(index + 1000u) }};
             }}"
        ));
        for expected in [
            "(as-contract? ((with-stx amount)) (try! (stx-transfer? amount current-contract to)))",
            "(let ((moved (unwrap! (as-contract? ((with-stx amount) (with-ft current-contract \"vault-share\" u5) \
             (with-nft current-contract \"art\" (list id u2)) (with-ft .wrapped \"wrapped-token\" amount) \
             (with-nft (contract-of token) \"*\" (list)) (with-staking amount) (with-pox)) \
             (var-set log (+ (var-get log) u1)) (try! (stx-transfer? amount tx-sender to)) \
             (let ((left (stx-get-balance tx-sender))) (asserts! (> left u0) ERR_LIMIT) \
             (try! (contract-call? token transfer amount tx-sender to)) left)) ERR_LIMIT)))",
            "(try! (as-contract? () (print contract-caller) true))",
            "(try! (as-contract? ((with-all-assets-unsafe)) (try! (contract-call? token transfer u1 tx-sender to)) true))",
            "(match (as-contract? () moved) v (ok v) index (err (+ index u1000)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
    }
    #[test]
    fn restrict_assets_evaluates_its_owner_then_its_allowances() {
        let code = compact(
            "public fn swap(amount: uint, owner: principal): Result<uint, uint> {
                 restrict assets of tx.sender with stx(amount) { .dex.swap(amount)?; }?;
                 let got = restrict assets of owner { .dex.quote(amount)? }?;
                 return ok(got);
             }",
        );
        for expected in [
            "(try! (restrict-assets? tx-sender ((with-stx amount)) (try! (contract-call? .dex swap amount)) true))",
            "(let ((got (try! (restrict-assets? owner () (try! (contract-call? .dex quote amount))))))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // The words only open a form together: alone they stay ordinary names.
        assert!(compact(
            "readonly fn f(): uint { let as = 1u; let restrict = as + 1u; let assets = 2u; return restrict + assets; }"
        )
        .contains("(let ((as u1) (restrict (+ as u1)) (assets u2))"));
    }
    #[test]
    fn tokens_burn_through_their_declaration() {
        let code = compact(&format!(
            "{ASSETS} public fn burn(amount: uint, id: uint, owner: principal): Result<bool, uint> {{
                 vault_share.burn(amount, owner)?; return art.burn(id, owner); }}"
        ));
        assert!(code.contains(
            "(begin (try! (ft-burn? vault-share amount owner)) (nft-burn? art id owner))"
        ));
    }
    #[test]
    fn return_is_refused_in_an_asset_scope_at_the_keyword() {
        // The body is a block whose value is read: `return` cannot end it (v0.11).
        let message = "return is not accepted at the end of the body of `as contract`";
        refused(&[
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { return true; }; }",
             "return true;", message),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { if a > 1u { return err(1u); } else { return ok(true); } }; }",
             "return err(1u);", message),
        ]);
        // A block whose value is read inside the body says what reads it.
        let value = "return ends a block whose value is read (here: the value of `y`)";
        refused(&[
            ("public fn f(a: uint): Result<bool, uint> { return as contract { let y = if a > 1u { return ok(true); } else { false }; y }; }",
             "return ok(true);", value),
            ("public fn f(a: uint?): Result<uint, uint> { return as contract { let y = match a { some(v) => { return ok(v); }, none => 0u }; y }; }",
             "return ok(v);", value),
            ("public fn f(a: uint): Result<bool, uint> { as contract { true }?; let y = if a > 1u { return ok(true); } else { false }; return ok(y); }",
             "return ok(true);", value),
        ]);
        // A guard before the end of the body leaves the function, as anywhere (A2, repro 30).
        let code = compact(
            "public fn f(a: uint): Result<bool, uint> {
                 return as contract with stx(a) {
                     if a > 1u { return err(1u); }
                     if a == 0u { print(a); return err(2u); }
                     true
                 };
             }",
        );
        assert!(
            code.contains(
                "(as-contract? ((with-stx a)) (asserts! (not (> a u1)) (err u1)) \
                 (asserts! (not (is-eq a u0)) (begin (print a) (err u2))) true)"
            ),
            "{code}"
        );
        let code = compact(
            "const E = err(7u); public fn f(a: uint, o: uint?): Result<uint, uint> {
                 return as contract with stx(a) {
                     require(a > 0u, E);
                     stx.burn(a, tx.sender)?;
                     o ?? return E
                 };
             }",
        );
        assert!(code.contains(
            "(as-contract? ((with-stx a)) (asserts! (> a u0) E) (try! (stx-burn? a tx-sender)) (unwrap! o E))"
        ), "{code}");
    }
    // A body that ends with a response gives it inside the result of the block (v0.18, step
    // 18c): `(some r)` carried out of the form, then a `match`; under `?`, `!` and `?? return e`,
    // the operator on the form, then `unwrap-panic`. In `init` too.
    #[test]
    fn an_asset_scope_gives_the_response_that_ends_its_body() {
        let code = compact(&format!(
            "{ASSETS}
             const BENEFICIARY = 'ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG;
             private fn g(): Result<bool, uint> {{ return ERR_LIMIT; }}
             public fn whole(a: uint, to: principal): Result<Result<bool, uint>, uint> {{
                 return as contract with stx(a) {{ log = 1u; stx.transfer(a, contract.self, to) }};
             }}
             public fn tried(a: uint, to: principal): Result<bool, uint> {{
                 return as contract with stx(a) {{ stx.transfer(a, contract.self, to) }}?;
             }}
             public fn forced(): Result<bool, uint> {{ return as contract {{ g() }}!; }}
             public fn unwrapped(owner: principal): Result<bool, uint> {{
                 let r = restrict assets of owner {{ g() }} ?? return ERR_LIMIT;
                 return r;
             }}
             public fn lazy(): Result<bool, uint> {{ return as contract {{ g() }} ?? return g(); }}
             public fn nested(): Result<Result<Result<bool, uint>, uint>, uint> {{
                 return as contract {{ as contract {{ ok(true) }} }};
             }}
             public fn value(a: uint): Result<uint, uint> {{
                 return as contract with stx(a) {{ stx.transfer(a, contract.self, BENEFICIARY)?; a }};
             }}
             init {{
                 let _ = as contract with stx(1u) {{ stx.transfer(1u, contract.self, BENEFICIARY) }};
                 (as contract with stx(1u) {{ stx.transfer(1u, contract.self, BENEFICIARY) }}?)?;
             }}"
        ));
        for expected in [
            "(match (as-contract? ((with-stx a)) (var-set log u1) (some (stx-transfer? a current-contract to))) \
             lucid-ok-0 (ok (unwrap-panic lucid-ok-0)) lucid-err-1 (err lucid-err-1))",
            "(unwrap-panic (try! (as-contract? ((with-stx a)) (some (stx-transfer? a current-contract to)))))",
            "(unwrap-panic (unwrap-panic (as-contract? () (some (g)))))",
            "(let ((r (unwrap-panic (unwrap! (restrict-assets? owner () (some (g))) ERR_LIMIT)))) r)",
            "(unwrap-panic (let ((lucid-x-2 (as-contract? () (some (g))))) (asserts! (is-ok lucid-x-2) (g)) \
             (unwrap-panic lucid-x-2)))",
            "(match (as-contract? () (some (match (as-contract? () (some (ok true))) lucid-ok-3 \
             (ok (unwrap-panic lucid-ok-3)) lucid-err-4 (err lucid-err-4)))) lucid-ok-5 \
             (ok (unwrap-panic lucid-ok-5)) lucid-err-6 (err lucid-err-6))",
            // A body whose value is no response: the form alone, as before.
            "(as-contract? ((with-stx a)) (try! (stx-transfer? a current-contract BENEFICIARY)) a)",
            // `let _` in `init`, the form alone at the top level; `(x?)?`.
            "(match (as-contract? ((with-stx u1)) (some (stx-transfer? u1 current-contract BENEFICIARY))) \
             lucid-ok-7 (ok (unwrap-panic lucid-ok-7)) lucid-err-8 (err lucid-err-8)) \
             (try! (unwrap-panic (try! (as-contract? ((with-stx u1)) \
             (some (stx-transfer? u1 current-contract BENEFICIARY))))))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        assert!(code.ends_with("BENEFICIARY))))))"), "{code}");
        // A `return` still cannot end the body, a response or not; a body left unhandled is
        // refused with what propagates the error of its response.
        refused(&[
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { return stx.transfer(a, contract.self, tx.sender); }; }",
             "return stx.transfer(", "return is not accepted at the end of the body of `as contract`"),
            ("public fn f(a: uint): Result<bool, uint> { as contract with stx(a) { true }; return ok(true); }",
             "as contract with stx(a) { true };", "ignored result: this block returns a Result<T, uint> that says whether the allocations were respected; handle it with `?`, `?? return e`, `match` or `let _ = … ;`"),
            ("public fn f(a: uint, to: principal): Result<bool, uint> { as contract with stx(a) { stx.transfer(a, contract.self, to) }; return ok(true); }",
             "as contract with stx(a) {", "`let _ = … ;`. The body of `as contract` ends with a response, which the block gives as its value: to propagate its error, end the body with `stx.transfer(…)?`"),
            ("public fn f(a: uint): Result<bool, uint> { as contract with stx(a) { true } return ok(true); }",
             "return ok(true);", "the result of this block is a Result<T, uint>"),
        ]);
        let src = crate::ast::example(
            "public fn f(a: uint): Result<bool, uint> { as contract with stx(a) { true }; return ok(true); }",
        );
        assert!(failure(&src, None).0.ends_with("`let _ = … ;`"));
    }
    #[test]
    fn malformed_allowances_are_refused_at_their_position() {
        refused(&[
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a), all_assets_unsafe { true }; }",
             "all_assets_unsafe {", "`all_assets_unsafe` allows everything and is used alone"),
            ("public fn f(a: uint): Result<bool, uint> { return restrict assets of tx.sender with all_assets_unsafe { true }; }",
             "all_assets_unsafe {", "is accepted only by `as contract`"),
            ("public fn f(a: uint): Result<bool, uint> { return restrict assets tx.sender with stx(a) { true }; }",
             "tx.sender with", "expected `of`"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with gold(a) { true }; }",
             "gold(a)", "unknown allocation `gold`; allocations: stx(amount), ft(contract, name, amount), ft(token, amount), nft(contract, name, ids), nft(token, ids), staking(amount), pox, all_assets_unsafe"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with `stx`(a) { true }; }", "`stx`(a)", "unknown allocation"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with { true }; }", "{ true }", "expected an allocation"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) true; }", "true;", "expected `{`, found `true`"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx { true }; }", "stx {", "`stx(amount)` expects 1 argument, found 0"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a, a) { true }; }", "stx(a, a)", "expects 1 argument, found 2"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with pox() { true }; }", "pox()", "`pox` is written without parentheses"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with all_assets_unsafe(a) { true }; }", "all_assets_unsafe(a)", "without parentheses"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stacking(a) { true }; }", "stacking(a)",
             "`stacking(amount)` (`with-stacking`) is unavailable in Clarity 7; since Clarity 6 the allocation is written `staking(amount)`"),
            ("token coin: Fungible; public fn f(a: uint): Result<bool, uint> { return as contract with ft(coin, \"coin\", a) { true }; }",
             "ft(coin,", "`ft` on the token `coin` of this contract expects 2 arguments (coin, amount), found 3"),
            ("token art: NonFungible<uint>; public fn f(a: uint): Result<bool, uint> { return as contract with ft(art, a) { true }; }",
             "art, a)", "`art` is a non-fungible token: write `nft(art, …)`"),
            ("token coin: Fungible; public fn f(a: uint): Result<bool, uint> { return as contract with nft(coin, [a]) { true }; }",
             "coin, [a])", "`coin` is a fungible token: write `ft(coin, …)`"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with ft(a) { true }; }", "ft(a)",
             "`ft` expects 3 arguments (contract, name, amount) or, for a token declared in this contract, 2 arguments (token, amount), found 1"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with ft(.x, \"bad name\", a) { true }; }", "\"bad name\"", "invalid token name"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with nft(.x, \"\", [a]) { true }; }", "\"\"", "invalid token name"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(missing) { true }; }", "missing)", "unknown value `missing`"),
            ("token vault_share: Fungible; public fn f(a: uint): Result<bool, uint> { return as contract with ft(contract.self, \"vaultShare\", a) { true }; }",
             "\"vaultShare\"", "\"vaultShare\" is not a fungible token of this contract (declared: vault-share). Write `ft(token, amount)`"),
            ("token coin: Fungible; public fn f(a: uint): Result<bool, uint> { return as contract with nft(contract.self, \"coin\", [a]) { true }; }",
             "\"coin\"", "is not a non-fungible token of this contract (none is declared)"),
        ]);
        let many = vec!["stx(1u)"; 129].join(", ");
        let src = format!("contract Example {{ readonly fn f(): Result<bool, uint> {{ return as contract with {many} {{ true }}; }} }}");
        let error = lower::compile(&src, 7).err().unwrap();
        assert!(
            error
                .message
                .contains("`as contract` accepts 128 at most, found 129"),
            "{}",
            error.message
        );
        assert_eq!(src[..error.at].matches("stx(1u)").count(), 128);
        assert!(compact(
            "token vault_share: Fungible; readonly fn f(a: uint): Result<bool, uint> {
                 return as contract with ft(contract.self, \"vault-share\", a), ft(contract.self, \"*\", a) { true }; }"
        )
        .contains("((with-ft current-contract \"vault-share\" a) (with-ft current-contract \"*\" a))"));
        let most = vec!["stx(1u)"; 128].join(", ");
        assert!(compile(&format!(
            "readonly fn f(): Result<bool, uint> {{ return as contract with {most} {{ true }}; }}"
        ))
        .is_ok());
    }
    #[test]
    fn asset_scopes_follow_the_target_version_of_clarity() {
        for (version, body, at, message) in [
            (3, "readonly fn f(): Result<bool, uint> { return as contract { true }; }", "as contract {", "`as contract` (`as-contract?`) is unavailable in Clarity 3"),
            (3, "readonly fn f(): Result<bool, uint> { return restrict assets of tx.sender { true }; }", "restrict assets", "`restrict assets` (`restrict-assets?`) is unavailable in Clarity 3"),
            (5, "readonly fn f(): Result<bool, uint> { return as contract with staking(1u) { true }; }", "staking(1u)", "`staking(amount)` (`with-staking`) is unavailable in Clarity 5"),
            (4, "readonly fn f(): Result<bool, uint> { return as contract with pox { true }; }", "pox {", "`pox` (`with-pox`) is unavailable in Clarity 4"),
            (6, "readonly fn f(): Result<bool, uint> { return as contract with stacking(1u) { true }; }", "stacking(1u)", "is unavailable in Clarity 6; since Clarity 6"),
        ] {
            let src = crate::ast::example(body);
            let error = lower::compile(&src, version).err().expect(body);
            assert!(error.message.contains(message), "{body} : {}", error.message);
            assert!(src[error.at..].starts_with(at), "{body} : {}", &src[error.at..]);
        }
        let old =
            "contract Example { token coin: Fungible; readonly fn f(a: uint): Result<bool, uint> {
            return as contract with stx(a), ft(coin, a), stacking(a) { true }; } }";
        for version in [4, 5] {
            let code = lower::compile(old, version).unwrap().program.text;
            assert!(code.contains("(with-stacking a)"), "{code}");
        }
        let burn = "contract Example { token coin: Fungible; public fn f(a: uint): Result<bool, uint> { return coin.burn(a, tx.sender); } }";
        assert!(lower::compile(burn, 1).is_ok());
    }
    // ---- The code run at deployment (v0.18) ----

    #[test]
    fn init_runs_after_every_declaration_its_statements_as_top_level_forms() {
        // Its forms come last, after every definition, wherever the block is written: the
        // constant below it is computed before it, and does not see its write. A `let _` before
        // any other `let` is the form alone; after one, it is bound in its body, as in a
        // function. The final `true` of the block is dropped.
        let src = crate::ast::example(
            "const OWNER = tx.sender;
             token share: Fungible<1_000>;
             map admins: Map<principal, bool>;
             state count: uint = 0u;
             init {
                 admins[OWNER] = true;
                 share.mint(250u, OWNER)?;
                 print({ event: \"deployed\", owner: OWNER });
                 let _ = init();
                 let next = count + 1u;
                 count = next;
                 let _ = init();
             }
             const SNAP = count;
             public fn init(): Result<bool, uint> { count += 1u; return ok(true); }
             readonly fn snap(): uint { return SNAP; }",
        );
        let output = lower::compile(&src, 7).unwrap_or_else(|e| panic!("{}", e.message));
        let code = output
            .program
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            code.ends_with(
                "(define-read-only (snap) SNAP) (map-set admins OWNER true) \
                 (try! (ft-mint? share u250 OWNER)) (print { event: \"deployed\", owner: OWNER }) \
                 (init) (let ((next (+ (var-get count) u1))) (var-set count next) \
                 (let ((lucid-unused-0 (init))) true))"
            ),
            "{code}"
        );
        assert!(code.contains("(define-constant SNAP (var-get count)) (define-public (init)"));
        // The annotated copy: after the helpers that check the declared types.
        let probe = output.probe.text;
        let helper = probe.rfind("(define-private (lucid-").expect("a helper");
        assert!(
            probe.find("(map-set admins OWNER true)").unwrap() > helper,
            "{probe}"
        );
        // The exits stop the deployment: `?`, `require`, `?? return` and `!` lower as in a
        // function, with errors of any type; `as contract` as anywhere.
        let code = compact(
            "map m: Map<uint, uint>; state paid: bool = false;
             private fn check(n: uint): Result<bool, bool> { return if n > 0u { ok(true) } else { err(false) }; }
             init {
                 require(m[1u].is_none(), 5);
                 check(1u)?;
                 let v = m[2u] ?? return err(\"absent\");
                 m[3u] = m[4u]!;
                 @allow(unwrap-panic)
                 stx.transfer(100u, tx.sender, contract.self)?;
                 as contract with stx(10u) { stx.transfer(10u, contract.self, OWNER)?; }?;
                 paid = v > 0u;
             }
             const OWNER = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5;",
        );
        assert!(
            code.ends_with(
                "(asserts! (is-none (map-get? m u1)) 5) (try! (check u1)) \
                 (let ((v (unwrap! (map-get? m u2) (err \"absent\")))) \
                 (map-set m u3 (unwrap-panic (map-get? m u4))) \
                 (try! (stx-transfer? u100 tx-sender current-contract)) \
                 (try! (as-contract? ((with-stx u10)) (try! (stx-transfer? u10 current-contract OWNER)) true)) \
                 (var-set paid (> v u0)))"
            ),
            "{code}"
        );
        // An empty `init` adds nothing; the other forms of the contract keep their order, those
        // of a `clarity` block included.
        assert_eq!(
            compact("init {} clarity { (print u1) } const A = 1u;"),
            "(print u1) (define-constant A u1)"
        );
        assert_eq!(
            compact("init { print(A); } clarity { (print u1) } const A = 1u;"),
            "(print u1) (define-constant A u1) (print A)"
        );
    }
    #[test]
    fn init_is_a_word_of_the_language_only_before_a_block() {
        // A function, a binding, a parameter, a field, a variable may be named `init`, and
        // `init()` calls the function, from `init` itself.
        let code = compact(
            "private fn init(seed: uint): Result<uint, uint> { return ok(seed); }
             init { let _ = init(1u); }",
        );
        assert!(
            code.contains("(define-private (init (seed uint))"),
            "{code}"
        );
        assert!(code.ends_with("(init u1)"), "{code}");
        let code = compact(
            "private fn first(init: uint): uint { let next = { init: init }; return next.init; }
             init { let init = first(2u); print(init); }",
        );
        assert!(
            code.ends_with("(let ((init (first u2))) (print init))"),
            "{code}"
        );
        assert!(compile("state init: uint = 0u; init { init = 1u; }").is_ok());
    }
    #[test]
    fn init_is_refused_where_it_cannot_say_what_the_deployment_does() {
        let returns =
            "`init` has no result, and `return` cannot leave it: to stop the deployment, \
                       `require(c, e);` or `x?` (the contract is then not created)";
        refused(&[
            ("state n: uint = 0u; init { n = 1u; } init { n = 2u; }", "init { n = 2u",
             "a contract has one `init` block, at line 1: write these statements in it"),
            ("init { return true; }", "return true", returns),
            ("state n: uint = 0u; init { if n == 0u { return err(1u); } n = 1u; }", "return err", returns),
            ("map m: Map<uint, uint>; init { match m[1u] { some(v) => return v, none => print(1u) }; }", "return v", returns),
            ("init(owner: principal) { }", "(owner", "Clarity gives the deployment no arguments: `init { … }` takes none"),
            ("init;", ";", "expected `{`: `init { … }` holds the code run at deployment"),
            ("@name(\"x\") init { }", "@name", "`@name(\"…\")` is written before a published declaration"),
            ("state n: uint = 0u; init { n = 1u; n }", "n }", "the block of `init` has no value: end `n` with `;`"),
            ("token t: Fungible; init { let a = 1u; t.mint(a, tx.sender) }", "t.mint(a",
             "the block of `init` has no value: handle `t.mint(a, tx.sender)` with `?`, which stops \
              the deployment on an error, or ignore it with `let _ = …;`"),
            // A response left in `init` is refused, as in a function (D4 of v0.18), although
            // Clarity checks none at the top level.
            ("token t: Fungible; init { t.mint(1u, tx.sender); }", "t.mint(1u", "ignored response"),
            ("init { as contract { true }; }", "as contract", "ignored result"),
        ]);
        // A file without `contract` is not deployed.
        assert_eq!(
            refusal("const A = 1u;\ninit { }\n", None),
            (
                "a file without `contract` is not deployed and has no `init`: the code run at \
                 deployment belongs to the contract"
                    .to_owned(),
                "init { }\n".to_owned()
            )
        );
    }
    #[test]
    fn the_type_of_the_receiver_tells_a_contract_call_from_a_value_method() {
        let code = compact(
            "trait feed { fn get_price(asset: uint): Result<uint, uint>; }
             const ORACLE = .oracle;
             const SAME = ORACLE;
             public fn a(f: Trait<feed>): Result<uint, uint> { let x = f; let y = x; return y.get_price(1u); }
             public fn b(f: Trait<feed>?): Result<uint, uint> { return match f { some(known) => known.get_price(1u), none => err(0u) }; }
             public fn c(f: Trait<feed>?): Result<uint, uint> { if let some(known) = f { print(contract.of(known)); } return ok(1u); }
             public fn d(): Result<uint, uint> { return SAME.get_price(1u); }
             readonly fn e(xs: List<uint, 3>, o: uint?): bool { let ys = xs; return ys.len() > 0u && o.is_some(); }",
        );
        for expected in [
            "(let ((x f) (y x)) (contract-call? y get-price u1))",
            "(match f known (contract-call? known get-price u1) (err u0))",
            "(match f known (begin (print (contract-of known)) true) true)",
            "(define-public (d) (contract-call? SAME get-price u1))",
            "(let ((ys xs)) (and (> (len ys) u0) (is-some o)))",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        // A value that is not a contract keeps the value methods only.
        refused(&[(
            "public fn f(token: principal): Result<bool, uint> { let t = token; return t.transfer(1u); }",
            "transfer(1u)",
            "unknown method `transfer` on a value",
        )]);
    }
    #[test]
    fn type_errors_show_the_line_and_underline_the_expression() {
        let src =
            "contract Sample {\n\treadonly fn f(a: uint): uint {\n\t\treturn a + -1;\n\t}\n}\n";
        let module = parser::Parser::parse(src).unwrap();
        let typed = typer::check(&module, None);
        assert_eq!(typed.errors.len(), 1);
        assert_eq!(
            located(Path::new("A.luc"), src, &typed.errors[0]).human(),
            "A.luc:3:14: error: `+` expects operands of the same type: uint on one side, int \
             here; a negative literal cannot be a uint\n 3 |   return a + -1;\n   |              ^^"
        );
        // An expression over several lines is underlined up to the end of its first line.
        let src = "contract Sample { readonly fn f(c: bool): uint {\n  let x = if c { 1u } else {\n    -2 };\n  return 3u; } }";
        let module = parser::Parser::parse(src).unwrap();
        let typed = typer::check(&module, None);
        let shown = located(Path::new("A.luc"), src, &typed.errors[0]).human();
        assert!(
            shown.ends_with(
                "\n 2 |   let x = if c { 1u } else {\n   |           ^^^^^^^^^^^^^^^^^^"
            ),
            "{shown}"
        );
    }
    #[test]
    fn the_source_map_gives_the_lucid_source_of_each_form() {
        let src = "contract Sample {\n    struct Owner { who: principal }\n    map owners: Map<Owner, { since: uint }>;\n    readonly fn sum(a: uint, b: uint, c: uint): uint {\n        let d = a + b + c;\n        let e = d * 2;\n        return e + 0;\n    }\n    readonly fn native(x: uint): uint { return clarity<uint> { (+ x u0) }; }\n}\n";
        let program = lower::compile(src, 7).unwrap().program;
        let text = &program.text;
        // The Lucid source of the Clarity `clarity`, the first time the text writes it.
        let source = |clarity: &str| {
            let at = text.find(clarity).unwrap();
            let (start, end) = program.lucid_range(at, at + clarity.len()).unwrap();
            &src[start..end]
        };
        // Operations flattened by rule C, as the source writes them.
        assert_eq!(source("(+ a b c)"), "a + b + c");
        assert_eq!(source("(* d u2)"), "d * 2");
        assert_eq!(source("(+ e u0)"), "e + 0");
        assert_eq!(source("u2"), "2");
        // A struct type, at the braces of the struct; a tuple type written in place, at its own.
        assert_eq!(source("{ who: principal }"), "{ who: principal }");
        assert_eq!(source("{ since: uint }"), "{ since: uint }");
        // The text of a `clarity` block, character for character.
        assert_eq!(source("(+ x u0)"), "(+ x u0)");
        let raw = text.find("(+ x u0)").unwrap() + "(+ x ".len();
        let (start, end) = program.lucid_range(raw, raw + 2).unwrap();
        assert_eq!(&src[start..end], "u0");
        // The merged `let` has no range of its own: it starts where its first binding does.
        let at = text.find("(let ((d").unwrap();
        let (start, end) = program.lucid_range(at, at + "(let ((d".len()).unwrap();
        assert_eq!(start, end);
        assert!(src[start..].starts_with("let d = a + b + c;"));
        // The forms a form holds, in the order of the text.
        let at = text.find("(* d u2)").unwrap();
        let mut parts = program.parts(at, at + "(* d u2)".len());
        parts.sort_by_key(|(_, (start, _))| *start);
        let shown: Vec<&str> = parts.iter().map(|(clarity, _)| *clarity).collect();
        assert_eq!(shown, ["*", "d", "u2"]);
        // Every range of the map lies in the source, and covers what the source writes there.
        for span in program.spans() {
            let (start, end) = span.lucid;
            assert!(start <= end && end <= src.len(), "{span:?}");
            assert!(
                end == start || !src[start..end].trim().is_empty(),
                "{span:?}"
            );
            assert!(span.clarity.0 < span.clarity.1, "{span:?}");
        }
    }
    #[test]
    fn errors_are_introduced_by_error_and_warnings_by_their_name() {
        // An error at a position of a source, as gcc and clang print it.
        let src = "contract A {\n  x\n}";
        let error = diagnostic(
            Stage::Syntax,
            Path::new("A.luc"),
            src,
            15,
            "expected a declaration",
        );
        let location = error.0[0].location.as_ref().unwrap();
        assert_eq!((location.start.line, location.start.column), (2, 3));
        assert_eq!(error.0[0].origin, Stage::Syntax);
        assert_eq!(
            error.to_string(),
            "A.luc:2:3: error: expected a declaration\n 2 |   x\n   |   ^"
        );
        // An error without a position in a source.
        assert_eq!(
            Stage::Cli.fail("unknown option `-x`").to_string(),
            "lucidc: error: unknown option `-x`"
        );
        assert_eq!(
            Stage::Project
                .fail(format!("{}: invalid manifest", "lucid.json"))
                .to_string(),
            "lucidc: error: lucid.json: invalid manifest"
        );
        // A warning keeps its name; under --deny-warnings, the refusal is an error without a
        // position, after the warnings.
        let src = "contract Sample {\n  readonly fn f(x: uint?): uint {\n    return x!;\n  }\n}\n";
        let module = parser::Parser::parse(src).unwrap();
        let typed = typer::check(&module, None);
        let found = lint::linted(&module, &typed, Some(&[]));
        let warnings: Vec<String> = found
            .iter()
            .map(|d| located(Path::new("A.luc"), src, d).human())
            .collect();
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].starts_with("A.luc:3:12: warning[unwrap-panic]: `!` aborts"),
            "{}",
            warnings[0]
        );
        let contract = Contract {
            name: "sample".into(),
            path: PathBuf::from("A.luc"),
            source: src.into(),
            built: lower::compile(src, 7).unwrap(),
            interface: typed.interface,
            warnings: found,
            module,
            test_warnings: vec![],
            simnet_interface: None,
        };
        assert_eq!(
            report_warnings(std::slice::from_ref(&contract), &[], false),
            Ok(())
        );
        assert_eq!(
            report_warnings(std::slice::from_ref(&contract), &[], true)
                .unwrap_err()
                .to_string(),
            format!(
                "{}\nlucidc: error: compilation refused: 1 warning with --deny-warnings; fix \
                 it, or silence an intended warning with `@allow(name)`",
                warnings[0]
            )
        );
        // Their stage: Lucid's warnings and the refusal, a lint of Clarinet, a type error.
        let refused = report_warnings(std::slice::from_ref(&contract), &[], true).unwrap_err();
        let stages: Vec<Stage> = refused.0.iter().map(|d| d.origin).collect();
        assert_eq!(stages, [Stage::Lint, Stage::Lint]);
        let w = &contract.warnings[0];
        let mut relayed = typer::Diagnostic {
            at: w.at,
            end: w.end,
            message: w.message.clone(),
            severity: Severity::Warning("clarinet:noop"),
            code: None,
        };
        assert_eq!(
            located(Path::new("A.luc"), src, &relayed).origin,
            Stage::Clarinet
        );
        relayed.severity = Severity::Error;
        assert_eq!(
            located(Path::new("A.luc"), src, &relayed).origin,
            Stage::Types
        );
    }
    #[test]
    fn nested_block_comments_compile_and_an_unterminated_one_is_located() {
        let src = "/* Sample /* a comment of comment */ still a comment */
contract Sample {
    /*
    readonly fn old(): uint { return 1u; /* nested */ }
    // a line comment inside a block comment: */
    readonly fn label(): Ascii<32> { return \"/* not */ a // comment\"; }
    readonly fn product(a: uint, b: uint): uint { return a */* times */ b; }
}
";
        assert_eq!(
            lower::compile(src, 7).unwrap().program.text,
            "(define-read-only (label)\n  \"/* not */ a // comment\")\n\n\
             (define-read-only (product (a uint) (b uint))\n  (* a b))\n\n"
        );
        // Through the module loader, as `lucidc` reports it: at the outermost `/*` left open.
        let src = "contract Sample {\n    /* old\n    /* nested */\n    readonly fn f(): uint { return 1u; }\n}\n";
        let error = modules::Modules::default()
            .contract(Path::new("Sample.luc"), src)
            .err()
            .unwrap();
        assert_eq!(
            error.to_string(),
            "Sample.luc:2:5: error: unterminated comment: comments nest, and the `/*` at line \
             3, column 5 opens a comment inside this one; each `/*` needs its own `*/`\n \
             2 |     /* old\n   |     ^"
        );
    }
    fn project(sources: &[(&str, &str)]) -> (Vec<Parsed>, names::Externals) {
        let mut known = names::Externals::default();
        let parsed: Vec<Parsed> = sources
            .iter()
            .map(|(name, body)| {
                let source = format!("contract Probe {{ {body} }}");
                let module = parser::Parser::parse(&source).unwrap();
                let interface = names::Interface::from_module(&module);
                known.contracts.insert((*name).to_owned(), Some(interface));
                Parsed {
                    name: (*name).to_owned(),
                    path: PathBuf::from(format!("{name}.luc")),
                    source,
                    module,
                    entry: None,
                    tested: None,
                }
            })
            .collect();
        (parsed, known)
    }
    #[test]
    fn contracts_of_a_project_are_checked_after_the_ones_they_call() {
        let caller = "readonly fn f(): uint { return .library.label(); }";
        let library = "readonly fn label(): Ascii<16> { return \"lib\"; }";
        // Whatever the order of the manifest, the caller sees the type inferred for `label`.
        for sources in [
            [("caller", caller), ("library", library)],
            [("library", library), ("caller", caller)],
        ] {
            let (parsed, mut known) = project(&sources);
            let typed = check_types(&parsed, &mut known);
            let at = parsed.iter().position(|p| p.name == "caller").unwrap();
            assert_eq!(typed[1 - at].errors.len(), 0);
            assert_eq!(typed[at].errors.len(), 1);
            assert!(
                typed[at].errors[0]
                    .message
                    .contains("`f` is declared to return uint, but this value is of type Ascii<3>"),
                "{}",
                typed[at].errors[0].message
            );
            assert!(known.contracts.values().all(|i| i.as_ref().unwrap().ready));
        }
        // Three contracts in a chain, the last one first.
        let (parsed, mut known) = project(&[
            ("top", "public fn f(): Result<bool, uint> { return .middle.g(); }"),
            ("middle", "public fn g(): Result<uint, uint> { return .bottom.h(1u); }"),
            ("bottom", "public fn h(a: uint): Result<uint, uint> { require(a > 0u, err(1u)); return ok(a); }"),
        ]);
        let typed = check_types(&parsed, &mut known);
        assert!(typed[0].errors[0].message.contains(
            "`f` is declared to return Result<bool, uint>, but this value is of type Result<uint, uint>"
        ));
        assert!(typed[1].errors.is_empty() && typed[2].errors.is_empty());
        // A cycle is refused by Clarinet: here it ends, and nothing is reported.
        let (parsed, mut known) = project(&[
            ("ping", "readonly fn a(): uint { return .pong.b() + 1u; }"),
            ("pong", "readonly fn b(): uint { return .ping.a() + 1u; }"),
        ]);
        let typed = check_types(&parsed, &mut known);
        assert!(typed.iter().all(|t| t.errors.is_empty()));
    }

    // ---- Imports (v0.12) ----

    // The first error of a source, its message and the text from its position.
    fn refusal(src: &str, env: Option<&names::Externals>) -> (String, String) {
        let error = match parser::Parser::parse(src) {
            Err(e) => e,
            Ok(_) => lower::compile_with(src, 7, env).err().expect(src),
        };
        (error.message, src[error.at..].to_owned())
    }
    #[test]
    fn imports_stand_at_the_top_and_the_old_forms_give_the_new_ones() {
        let known = known();
        for (src, at, message) in [
            ("contract Example { use Sip from .traits::sip-010-trait; }", "use Sip",
             "`use` is replaced by an import at the top of the file since v0.12: `import { sip-010-trait as Sip } from .traits;`, before `contract`"),
            ("contract Example { implements .traits::sip_010_trait; }", "implements .",
             "`implements` is written in the header of the contract since v0.12: `contract Example implements .traits::sip_010_trait {`"),
            ("import type { Quote, Tag as Label } from \"./types.luc\"; contract Example {}", "import type",
             "`import type` is written `import` since v0.12, at the top of the file: `import { Quote, Tag as Label } from \"./types.luc\";`"),
            ("contract Example { import type { Quote } from \"./t.luc\"; }", "import type",
             "`import type` is written `import` since v0.12"),
            ("module Sale { struct Quote { a: uint } }", "module Sale",
             "`module` no longer exists since v0.12: a file without `contract` is a module"),
            ("contract Example { import coin from .clarity_coin; }", "import coin",
             "imports are written at the top of the file, before `contract`"),
            ("struct Quote { a: uint } import { X } from \"./a.luc\";", "import {",
             "imports are written at the top of the file, before the declarations"),
            ("struct Quote { a: uint } contract Example {}", "contract Example",
             "`contract` after declarations"),
            ("state total: uint = 0u;", "state", "a file without `contract` declares structs, constants and functions, for other files to import; a state variable belongs to a contract"),
            ("struct Quote { a: uint }\n@allow(xor-power) const X: uint = 10 ^ 2u;", "@allow",
             "`@allow(…)` is written before an import in a file without `contract`: the `allow` of lucid.json silences a warning of its declarations"),
            ("import coin from \"./a.luc\"; contract Example {}", "coin from",
             "a file is imported by the names it declares"),
            ("import { sip-010-trait } from .traits; contract Example {}", "sip-010-trait }",
             "a trait is imported under a type name, in PascalCase: `import { sip-010-trait as Sip010Trait } from .traits;`"),
            ("import { sip_010_trait as Sip } from .traits::sip_010_trait; contract Example {}", "::",
             "a trait is imported from its contract, by name: `import { sip_010_trait as Sip } from .traits;`"),
            ("import { sip_010_trait as sip } from .traits; contract Example {}", "sip }",
             "trait alias `sip` is written in PascalCase"),
            ("import { a-b as X } from \"./a.luc\"; contract Example {}", "a-b as",
             "`a-b`: a file shares its structs and its constants"),
            ("import Coin from .clarity_coin; contract Example {}", "Coin from",
             "`Coin`: capital letter in a name. Names are written in snake_case: write `coin`"),
            ("import coin from .clarity_coin; import coin from .odd; contract Example {}", "coin from .odd",
             "duplicate import `coin`: the name is already imported (line 1)"),
            ("import coin from .clarity_coin; import { t as T } from .clarity-coin; contract Example {}", "import { t",
             "duplicate import: `.clarity-coin` is already imported (line 1); import its name and its traits in one import"),
            ("import { my_trait as T, my_trait as U } from .odd; contract Example {}", "my_trait as U",
             "duplicate import: the trait `my-trait` of `.odd` is already imported"),
            ("contract Example implements Sip {}", "Sip {",
             "`Sip` is not an imported trait"),
            ("import { sip_010_trait as Sip } from .traits; contract Example implements Sip, .traits::sip-010-trait {}", ".traits::sip-010-trait {",
             "`.traits::sip-010-trait` is already in `implements`"),
            ("@abi(kebab) import coin from .clarity_coin; contract Example {}", "@abi",
             "`@abi(kebab)` is written before `contract`"),
            ("import coin from .clarity_coin; contract Example { readonly fn f(coin: uint): uint { return coin; } }", "coin: uint",
             "the parameter `coin` takes the name of the imported contract `coin` (line 1), which a reference could not tell from it: rename the parameter"),
            ("import coin from .clarity_coin; contract Example { readonly fn f(): uint { let coin = 1u; return coin; } }", "coin = 1u",
             "the binding `coin` takes the name of the imported contract `coin`"),
            ("import coin from .clarity_coin; contract Example { readonly fn coin(): uint { return 1u; } }", "coin()",
             "`coin` is already the name of the imported contract `coin` (line 1); rename the declaration, or import the contract under another name"),
            ("import { sip_010_trait as Sip } from .traits; import { my_trait as Sip } from .odd; contract Example {}", "Sip } from .odd",
             "duplicate import `Sip`"),
            ("import coin from .clarity_cion; contract Example {}", "clarity_cion;",
             "unknown contract `clarity_cion` (`clarity-cion`): neither a contract of the project nor a dependency of this name; close actual name: clarity-coin"),
            ("import stx from .clarity_coin; contract Example {}", "stx from", "`stx` is a reserved root of Lucid"),
            ("import {} from \"./a.luc\"; contract Example {}", "} from",
             "expected a name: an import names what it takes"),
        ] {
            let (found, position) = refusal(src, Some(&known));
            assert!(found.contains(message), "{src}\n  {found}");
            assert!(position.starts_with(at), "{src}\n  {position}");
        }
    }
    #[test]
    fn a_contract_imported_by_name_is_its_literal() {
        let known = known();
        let src = "import coin, { sip_010_trait as Sip } from .clarity_coin;
            import { sip-010-trait as Unused, my_trait as Implemented } from .traits;
            contract Example implements Implemented, .odd::my_trait {
                readonly fn balance(who: principal): Result<uint, uint> { return coin.get_balance(who); }
                readonly fn is_coin(who: principal): bool { return who == coin; }
                public fn pay(token: Trait<Sip>): Result<bool, uint> { return forward(coin, token); }
                private fn forward(target: principal, token: Trait<Sip>): Result<bool, uint> { return coin.transfer(1u); }
                const COIN = coin;
            }";
        let mut known = known;
        known.contracts.insert(
            "clarity-coin".into(),
            names::Interface::from_clarity("(define-public (transfer (amount uint)) (ok true)) (define-read-only (get-balance (who principal)) (ok u0)) (define-trait sip-010-trait ((transfer (uint) (response bool uint))))"),
        );
        known.contracts.insert(
            "traits".into(),
            names::Interface::from_clarity(
                "(define-trait sip-010-trait ()) (define-trait my-trait ())",
            ),
        );
        let code = lower::compile_with(src, 7, Some(&known))
            .unwrap()
            .program
            .text;
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        // `impl-trait` first, then the `use-trait` that a type needs: `Unused` and
        // `Implemented` name no type.
        assert!(
            code.starts_with("(impl-trait .traits.my-trait) (impl-trait .odd.my-trait) (use-trait Sip .clarity-coin.sip-010-trait) (define-read-only (balance"),
            "{code}"
        );
        for expected in [
            "(define-read-only (balance (who principal)) (contract-call? .clarity-coin get-balance who))",
            "(define-read-only (is-coin (who principal)) (is-eq who .clarity-coin))",
            "(define-public (pay (token <Sip>)) (forward .clarity-coin token))",
            "(contract-call? .clarity-coin transfer u1)",
            "(define-constant COIN .clarity-coin)",
        ] {
            assert!(code.contains(expected), "{expected}\n{code}");
        }
        assert!(
            !code.contains("Unused") && !code.contains("Implemented"),
            "{code}"
        );
    }
    // Compiles `main` among `files`, written in a temporary folder: its Clarity and the
    // messages of its warnings, or the first error.
    fn files(files: &[(&str, &str)], main: &str) -> Result<(String, Vec<String>), String> {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        }
        let path = dir.path().join(main);
        let source = fs::read_to_string(&path).unwrap();
        let mut modules = modules::Modules::default();
        // The diagnostics name the files from the folder.
        let folder = format!("{}/", dir.path().display());
        let module = modules
            .contract(&path, &source)
            .map_err(|f| f.to_string().replace(&folder, ""))?;
        let typed = typer::check(&module, None);
        let out = lower::lower(&module.source, 7, &module, None, &typed).map_err(|e| e.message)?;
        if let Some(e) = typed.errors.first() {
            return Err(placed(&path, &module, e).human().replace(&folder, ""));
        }
        let mut warnings: Vec<String> = modules
            .warnings
            .iter()
            .map(|w| w.human().replace(&folder, ""))
            .collect();
        warnings.extend(
            lint::linted(&module, &typed, Some(&out.deep))
                .into_iter()
                .map(|d| d.message),
        );
        Ok((out.program.text, warnings))
    }
    // A library of functions (v0.23, step 23h), and one that uses it.
    const MATH: &str = "const BPS = 10_000u;
struct Pair { a: uint, b: uint }
fn mul_div_down(a: uint, b: uint, c: uint): uint { return a * b / c; }
fn mul_div_up(a: uint, b: uint, c: uint): uint { return div_up(a * b, c); }
fn div_up(a: uint, b: uint): uint { return if a == 0u { 0u } else { (a - 1u) / b + 1u }; }
fn fee(amount: uint, bps: uint): uint { return mul_div_up(amount, bps, BPS); }
fn ratio(p: Pair): uint { return mul_div_down(p.a, BPS, p.b); }
fn pay(amount: uint, to: principal): Result<bool, uint> { return stx.transfer(amount, tx.sender, to); }
";
    const FEES: &str = "import { fee, mul_div_up as up } from \"./Math.luc\";
fn quote(amount: uint): uint { return fee(amount, 30u) + up(amount, 1u, 3u); }
";
    #[test]
    fn functions_of_a_module_are_copied_with_what_they_use_once() {
        let main = "import { quote } from \"./lib/Fees.luc\";
            import { mul_div_up as ceil, ratio } from \"./lib/Math.luc\";
            contract Example {
                state amount: uint = 0u;
                readonly fn f(x: uint): uint { return quote(x) + ceil(x, 2u, 3u) + ratio({ a: x, b: 2u }); }
            }";
        let lib = [("lib/Math.luc", MATH), ("lib/Fees.luc", FEES)];
        let (code, warnings) = files(&[lib[0], lib[1], ("main.luc", main)], "main.luc").unwrap();
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        // The constants first, then the functions, each after those it calls, once: `mul_div_up`
        // under its local name, which `fee` and `quote` call too; `amount`, a parameter of `fee`,
        // published under another name, as the contract declares `amount`.
        assert!(
            code.starts_with("(define-constant BPS u10000) (define-private (div-up (a uint) (b uint)) (if (is-eq a u0) u0 (+ (/ (- a u1) b) u1))) (define-private (ceil (a uint) (b uint) (c uint)) (div-up (* a b) c)) (define-private (fee (amount-1 uint) (bps uint)) (ceil amount-1 bps BPS)) (define-private (quote (amount-1 uint)) (+ (fee amount-1 u30) (ceil amount-1 u1 u3))) (define-private (mul-div-down (a uint) (b uint) (c uint)) (/ (* a b) c)) (define-private (ratio (p { a: uint, b: uint })) (mul-div-down (get a p) BPS (get b p))) (define-data-var amount uint u0)"),
            "{code}"
        );
        assert_eq!(code.matches("(define-private (ceil ").count(), 1, "{code}");
        assert!(warnings.is_empty(), "{warnings:?}");
        // A program that imports no function: its source is its text alone.
        let plain = "import { BPS } from \"./lib/Math.luc\"; contract Example { readonly fn f(): uint { return BPS; } }";
        let (code, _) = files(&[lib[0], ("main.luc", plain)], "main.luc").unwrap();
        assert!(!code.contains("define-private"), "{code}");
        for (main, message) in [
            // What only the copy says: a function that pays, called from a readonly function.
            ("import { pay } from \"./lib/Math.luc\"; contract Example { readonly fn f(): bool { return pay(1u, tx.sender).is_ok(); } }",
             "main.luc:1:89: error: `pay(1u, tx.sender)` writes: `pay` (line 1) transfers STX at line 8 of `Math.luc`, but `f` is declared readonly"),
            // A function copied for another is not in the scope of the contract.
            ("import { fee } from \"./lib/Math.luc\"; contract Example { readonly fn f(): uint { return div_up(1u, 2u); } }",
             "`div_up` is not imported: the imported function `mul_div_up` uses the function `div_up` of `Math.luc` (line 5), copied under this name. To read it, add it to the import of `mul_div_up`"),
            ("import { fee } from \"./lib/Math.luc\"; contract Example { private fn div_up(): uint { return 1u; } readonly fn f(): uint { return div_up() + fee(1u, 2u); } }",
             "`div_up` takes the Clarity name `div-up`, already held by the function `div_up` of `Math.luc` (line 5), copied because the imported function `mul_div_up` uses it; rename the declaration, or import `div_up` under another name with `as`"),
        ] {
            let error = files(&[lib[0], ("main.luc", main)], "main.luc").unwrap_err();
            assert!(error.contains(message), "{main}\n{error}");
        }
    }
    // A library checked alone (v0.23, step 23i): its errors stand in it under its own names,
    // whatever imports it, whether a function or not; `Modules::library` gives its warnings, and
    // accepts what only a copy refuses.
    #[test]
    fn a_module_is_checked_alone() {
        let wrong = format!(
            "{MATH}fn wrong(a: uint): bool {{\n    let unused = 1u;\n    return a + 1u;\n}}\n"
        );
        let lib = ("lib/Math.luc", wrong.as_str());
        let expected = "lib/Math.luc:11:12: error: return type: `wrong` is declared to return bool, but this value is of type uint";
        for main in [
            "import { wrong as w } from \"./lib/Math.luc\"; contract Example { readonly fn f(): bool { return w(1u); } }",
            "import { BPS } from \"./lib/Math.luc\"; contract Example { readonly fn f(): uint { return BPS; } }",
            "import { quote } from \"./lib/Fees.luc\"; contract Example { readonly fn f(): uint { return quote(1u); } }",
        ] {
            let error = files(&[lib, ("lib/Fees.luc", FEES), ("main.luc", main)], "main.luc").unwrap_err();
            assert!(error.starts_with(expected), "{main}\n{error}");
            assert_eq!(error.matches("error:").count(), 1, "{error}");
        }
        // Alone: its warnings at their place, through the file that imports it too; a function
        // that pays is no error.
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("lib")).unwrap();
        let unused = MATH.replace(
            "{ return a * b / c; }",
            "{ let unused = 1u; return a * b / c; }",
        );
        fs::write(dir.path().join("lib/Math.luc"), &unused).unwrap();
        fs::write(dir.path().join("lib/Fees.luc"), FEES).unwrap();
        for (file, functions) in [("lib/Math.luc", 1), ("lib/Fees.luc", 2)] {
            let mut modules = modules::Modules::default();
            modules.library(&dir.path().join(file)).unwrap();
            assert_eq!(modules.libraries.len(), functions);
            let checked = modules.libraries.last().unwrap();
            let warnings: Vec<String> = (checked.warnings.iter())
                .map(|d| placed(&checked.path, &checked.module, d).human())
                .collect();
            // `Fees.luc` copies `fee` and `mul_div_up`: the body of `mul_div_down` is `Math.luc`'s.
            let expected = usize::from(file == "lib/Math.luc");
            assert_eq!(warnings.len(), expected, "{warnings:?}");
            if let Some(w) = warnings.first() {
                assert!(
                    w.contains("lib/Math.luc:3:56: warning[unused-binding]"),
                    "{w}"
                );
            }
        }
        let mut modules = modules::Modules::default();
        let error = modules
            .library(&dir.path().join("lib/Missing.luc"))
            .unwrap_err();
        assert!(error.to_string().contains("Missing.luc"), "{error}");
        // The `@error` list of a function against the errors that it returns, once in a build,
        // with the warnings of the library.
        let errors = "const ERR_ZERO = err(100u);\nconst ERR_BIG = err(101u);\n/// Divides.\n/// \
                      @error ERR_BIG Too big.\nfn div(a: uint, b: uint): Result<uint, uint> {\n    \
                      if b == 0u {\n        return ERR_ZERO;\n    }\n    return ok(a / b);\n}\n";
        let main = "import { div } from \"./lib/E.luc\"; contract Example { readonly fn f(): Result<uint, uint> { return div(1u, 2u); } }";
        let (_, warnings) =
            files(&[("lib/E.luc", errors), ("main.luc", main)], "main.luc").unwrap();
        let first: Vec<&str> = warnings.iter().filter_map(|w| w.lines().next()).collect();
        assert_eq!(
            first,
            [
                "lib/E.luc:4:5: warning[doc-errors]: the doc of `div` lists its errors but not `ERR_ZERO`, which `div` returns at line 7 (`return ERR_ZERO;`): add `@error ERR_ZERO`",
                "lib/E.luc:4:12: warning[doc-errors]: `@error ERR_BIG`: `div` never returns it, neither directly nor through the functions it calls; remove the line",
            ]
        );
        // A function of the contract returns the errors of the copy whose response it returns.
        let fixed = errors.replace("@error ERR_BIG Too big.", "@error ERR_ZERO");
        let main = "import { div, ERR_ZERO } from \"./lib/E.luc\"; contract Example {\n/// Divides.\n/// @error ERR_ZERO\nreadonly fn f(b: uint): Result<uint, uint> { return div(1u, b); }\n/// Not.\n/// @error ERR_ZERO\nreadonly fn g(b: uint): Result<uint, uint> { return ok(b); } }";
        let (_, warnings) =
            files(&[("lib/E.luc", &fixed), ("main.luc", main)], "main.luc").unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].starts_with("`@error ERR_ZERO`: `g` never returns it"),
            "{warnings:?}"
        );
    }
    // A module that calls a deployed contract and takes a trait (v0.23, step 23k).
    const FEED: &str = "import oracle from 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.oracle;
import { sip_010_trait as Sip010 } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
const ORACLE = 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.oracle;
fn price(): uint { return oracle.get_price(); }
fn balance(t: Trait<Sip010>): Result<uint, uint> { return t.get_balance(tx.sender); }
fn issuer(t: Trait<Sip010>): principal { return contract.of(t); }
fn reset(): Result<bool, uint> { return ORACLE.set_price(1u); }
";
    #[test]
    fn a_function_of_a_module_calls_contracts_and_takes_traits() {
        const SIP010: &str =
            "'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait";
        let compiled = |main: &str, others: &[(&str, &str)]| {
            let mut all = vec![("lib/Feed.luc", FEED), ("main.luc", main)];
            all.extend_from_slice(others);
            let (code, warnings) = files(&all, "main.luc").unwrap();
            (
                code.split_whitespace().collect::<Vec<_>>().join(" "),
                warnings,
            )
        };
        // The contract imports the same trait: the copy names it by the contract's alias, one
        // `use-trait`; the oracle is called written out, as from the contract.
        let (code, warnings) = compiled(
            "import { sip_010_trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;
            import { price, balance, issuer } from \"./lib/Feed.luc\";
            contract Example {
                readonly fn p(): uint { return price(); }
                public fn b(t: Trait<Fungible>): Result<uint, uint> { return balance(t); }
                public fn i(t: Trait<Fungible>): Result<principal, uint> { return ok(issuer(t)); }
            }",
            &[],
        );
        assert!(
            code.starts_with(&format!("(use-trait Fungible {SIP010}) (define-private (price) (contract-call? 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.oracle get-price)) (define-private (balance (t <Fungible>)) (contract-call? t get-balance tx-sender)) (define-private (issuer (t <Fungible>)) (contract-of t))")),
            "{code}"
        );
        assert_eq!(code.matches("(use-trait ").count(), 1, "{code}");
        assert!(warnings.is_empty(), "{warnings:?}");
        // It imports none: the trait comes hidden, under the alias of the module; two modules that
        // import it under two aliases give one `use-trait`, the first.
        let other = "import { sip_010_trait as Token } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard;\nfn supply(t: Trait<Token>): Result<uint, uint> { return t.get_total_supply(); }\n";
        let (code, _) = compiled(
            "import { balance } from \"./lib/Feed.luc\";
            import { supply } from \"./lib/Other.luc\";
            contract Example {
                public fn b(): Result<uint, uint> { return ok(balance(.coin)? + supply(.coin)?); }
            }",
            &[("lib/Other.luc", other)],
        );
        assert!(
            code.starts_with(&format!(
                "(use-trait Sip010 {SIP010}) (define-private (balance (t <Sip010>))"
            )),
            "{code}"
        );
        assert!(
            code.contains("(define-private (supply (t <Sip010>))"),
            "{code}"
        );
        assert_eq!(code.matches("(use-trait ").count(), 1, "{code}");
        // What only a copy says, at its place in the contract.
        for (main, message) in [
            ("import { sip_010_trait as F } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard; import { balance } from \"./lib/Feed.luc\"; contract Example { readonly fn f(t: Trait<F>): Result<uint, uint> { return balance(t); } }",
             "`balance` (line 1) calls a contract through a trait at line 5 of `Feed.luc`, but `f` is declared readonly"),
            ("import { reset } from \"./lib/Feed.luc\"; contract Example { readonly fn f(): bool { return reset().is_ok(); } }",
             "`reset` (line 1) calls `'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.oracle` through constant `ORACLE` at line 7 of `Feed.luc`, but `f` is declared readonly"),
            ("import { balance } from \"./lib/Feed.luc\"; contract Example { public fn f(t: Trait<Sip010>): Result<uint, uint> { return balance(t); } }",
             "`Sip010` is not imported: the imported function `balance` uses the trait `Sip010` of `Feed.luc` (line 2), copied under this name. To name it, import the trait from its contract, as that file does"),
            ("import { nft_trait as Sip010 } from 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait; import { balance } from \"./lib/Feed.luc\"; contract Example { public fn f(t: Trait<Sip010>): Result<uint, uint> { return ok(1u); } }",
             "the trait `Sip010` of `Feed.luc` (line 2), copied because the imported function `balance` uses it, takes the Clarity name `Sip010`, already held by the imported trait `Sip010` (line 1); import `Sip010` under another name with `as`"),
        ] {
            let error = files(&[("lib/Feed.luc", FEED), ("main.luc", main)], "main.luc").unwrap_err();
            assert!(error.contains(message), "{main}\n{error}");
        }
        // A contract or a trait that no function names: `unused-import`, in the module.
        let unused = FEED.replace("fn price(): uint { return oracle.get_price(); }", "");
        let unused = unused
            .replace("t: Trait<Sip010>", "t: principal")
            .replace("t.get_balance(tx.sender)", "ok(1u)")
            .replace("contract.of(t)", "t");
        let (_, warnings) = compiled("import { reset } from \"./lib/Feed.luc\"; contract Example { public fn f(): Result<bool, uint> { return reset(); } }", &[("lib/Feed.luc", &unused)]);
        let first: Vec<&str> = warnings.iter().filter_map(|w| w.lines().next()).collect();
        assert_eq!(
            first,
            [
                "lib/Feed.luc:1:8: warning[unused-import]: `oracle` is imported and never used; remove it from the import",
                "lib/Feed.luc:2:27: warning[unused-import]: `Sip010` is imported and never used; remove it from the import",
            ]
        );
    }
    // Clarinet's `unused_trait` on the `use-trait` of a trait brought hidden for a copy is not
    // relayed: the contract has no import to change; on a trait that it imports, it is.
    #[test]
    fn unused_trait_is_not_relayed_for_a_trait_brought_for_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("lib")).unwrap();
        fs::write(dir.path().join("lib/Feed.luc"), FEED).unwrap();
        for (main, alias, relayed) in [
            ("import { balance } from \"./lib/Feed.luc\"; contract Example { public fn b(): Result<uint, uint> { return balance(.coin); } }", "Sip010", false),
            ("import { sip_010_trait as Fungible } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard; import { balance } from \"./lib/Feed.luc\"; contract Example { public fn b(): Result<uint, uint> { return balance(.coin); } }", "Fungible", true),
        ] {
            let path = dir.path().join("main.luc");
            fs::write(&path, main).unwrap();
            let module = modules::Modules::default().contract(&path, main).unwrap();
            let typed = typer::check(&module, None);
            let built = lower::lower(&module.source, 7, &module, None, &typed).unwrap();
            let text = &built.program.text;
            let at = text.find("(use-trait").unwrap();
            let line = text[..at].matches('\n').count() + 1;
            let lint = lint::Relayed {
                lint: "unused_trait".into(),
                message: format!("imported trait `{alias}` only appears in private functions, so cannot be used"),
                suggestion: None,
                line,
                column: 1,
                end_line: line,
                end_column: 10,
            };
            let found = lint::relay(&module, &built.program, "example", &[lint]);
            assert_eq!(found.len(), usize::from(relayed), "{main}");
        }
    }
    #[test]
    fn a_function_of_a_module_reads_the_names_of_its_module_only() {
        for (lib, message) in [
            ("fn f(a: uint): uint { return a + total; }", "lib/M.luc:1:34: error: unknown value `total`"),
            ("fn f(a: uint): uint { return helpr(a); }\nfn helper(a: uint): uint { return a; }", "lib/M.luc:1:30: error: unknown function `helpr`; close name: function `helper` (line 2)"),
            ("fn f(a: uint): uint { return clarity<uint> { (+ a u1) }; }", "lib/M.luc:1:30: error: a `clarity` block is not available in a function of a module"),
            // A contract that the build knows, a trait that the module imports (v0.23, step 23k).
            ("fn f(a: uint): Result<bool, uint> { return .coin.transfer(a); }", "lib/M.luc:1:45: error: unknown contract `coin`: neither a contract of the project nor a dependency of this name"),
            ("import coin from .coin;\nfn f(a: uint): Result<bool, uint> { return coin.transfer(a); }", "lib/M.luc:1:19: error: unknown contract `coin`"),
            ("fn f(t: Trait<Reader>): uint { return 1u; }", "lib/M.luc:1:15: error: unknown trait `Reader`"),
            ("const OWNER = tx.sender;\nfn f(): principal { return OWNER; }", "lib/M.luc:2:28: error: the constant `OWNER` cannot be copied with the function: its value is not fixed"),
            ("fn f(): uint { return 1u; }\nfn f(): uint { return 2u; }", "lib/M.luc:2:4: error: duplicate name `f`: the function `f` (line 1) already has it"),
            ("@allow(unused-binding)\nfn f(): uint { return 1u; }", "lib/M.luc:1:1: error: `@allow(…)` is written before an import in a file without `contract`"),
            ("fn f(): uint {\n    @allow(unused-binding)\n    let x = 1u;\n    return 2u;\n}", "lib/M.luc:2:12: error: `@allow(…)` is written before an import in a file without `contract`"),
            ("private fn f(): uint { return 1u; }", "lib/M.luc:1:1: error: a function of a file without `contract` is written `fn name(…): T { … }`, without `private`"),
        ] {
            let main = "import { f } from \"./lib/M.luc\"; contract Example { state total: uint = 0u; readonly fn g(): uint { return total; } }";
            let error = files(&[("lib/M.luc", lib), ("main.luc", main)], "main.luc").unwrap_err();
            assert!(error.contains(message), "{lib}\n{error}");
        }
        let error = files(
            &[(
                "main.luc",
                "contract Example { fn f(): uint { return 1u; } }",
            )],
            "main.luc",
        )
        .unwrap_err();
        assert!(
            error.contains(
                "main.luc:1:20: error: a function of a contract is written with its visibility"
            ),
            "{error}"
        );
    }
    const LIMITS: &str = "struct Range { low: uint, high: uint }
        const BASE = 10u;
        const STEP: int = 2;
        const RANGE: Range = { low: BASE, high: BASE * 10u };
        const ERR_RANGE = err(BASE + 1u);
        const OWNER = tx.sender;
        const LOOSE = err(7);
        const CALLED = to_consensus_buff(1u);
        const BAD_ANNOTATION: Missing = 1u;";
    #[test]
    fn a_file_shares_its_structs_and_its_pure_constants() {
        let main = "import { Range, RANGE, ERR_RANGE as ERR_OUT, STEP } from \"./lib/limits.luc\";
            contract Example {
                public fn check(n: uint, r: Range): Result<bool, uint> {
                    require(n <= RANGE.high && n >= r.low, ERR_OUT);
                    return ok(STEP > 0);
                }
            }";
        let (code, warnings) = files(
            &[("lib/limits.luc", LIMITS), ("main.luc", main)],
            "main.luc",
        )
        .unwrap();
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        // `BASE`, which the imported constants use, is copied first; `ERR_RANGE` under its
        // local name.
        assert!(
            code.starts_with("(define-constant BASE u10) (define-constant RANGE { low: BASE, high: (* BASE u10) }) (define-constant ERR_OUT (err (+ BASE u1))) (define-constant STEP 2) (define-public (check (n uint) (r { low: uint, high: uint }))"),
            "{code}"
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        // A constant imported by name and used by another one is copied once, under its name.
        let main = "import { RANGE, BASE as LIMIT_BASE } from \"./lib/limits.luc\";
            contract Example { const BASE = 1u; readonly fn f(): uint { return RANGE.high + BASE + LIMIT_BASE; } }";
        let (code, _) = files(
            &[("lib/limits.luc", LIMITS), ("main.luc", main)],
            "main.luc",
        )
        .unwrap();
        let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            code.starts_with("(define-constant LIMIT_BASE u10) (define-constant RANGE { low: LIMIT_BASE, high: (* LIMIT_BASE u10) }) (define-constant BASE u1)"),
            "{code}"
        );
        for (main, message) in [
            ("import { OWNER } from \"./lib/limits.luc\"; contract Example {}",
             "main.luc:1:10: error: constant `OWNER` of \"./lib/limits.luc\" cannot be imported: its value is not fixed: `tx.sender` (line 6) depends on the contract, the transaction or the block that evaluates it"),
            ("import { CALLED } from \"./lib/limits.luc\"; contract Example {}",
             "its value is not fixed: `to_consensus_buff(1u)` (line 8) is a call"),
            ("import { BAD_ANNOTATION } from \"./lib/limits.luc\"; contract Example {}",
             "constant `BAD_ANNOTATION` of \"./lib/limits.luc\" cannot be imported: unknown type `Missing`"),
            ("import { LOOSE } from \"./lib/limits.luc\"; contract Example {}",
             "main.luc:1:10: error: constant `LOOSE` of \"./lib/limits.luc\" (line 7) has an integer literal without a suffix, `7`: a shared constant gives the type of its literals, which would otherwise come from the uses in each file that imports it. Write `7u` for a uint, or annotate the constant with its type (`const LOOSE: … = …`)"),
            ("import { RANGE } from \"./lib/limits.luc\"; contract Example { readonly fn f(): uint { return BASE; } }",
             "`BASE` is not imported: the imported constant `RANGE` uses the constant `BASE` of `limits.luc` (line 2), copied under this name. To read it, add it to the import of `RANGE`"),
            ("import { RANGE } from \"./lib/limits.luc\"; contract Example { const BASE = 2u; }",
             "`BASE` takes the Clarity name `BASE`, already held by the constant `BASE` of `limits.luc` (line 2), copied because the imported constant `RANGE` uses it; rename the declaration, or import `BASE` under another name with `as`"),
            ("import { Range } from \"./lib/limits.luc\"; contract Example { struct Range { a: uint } }",
             "`Range` is already the name of the imported struct `Range` (line 1); rename the struct, or import it under another name with `as`"),
            ("import { Range as range } from \"./lib/limits.luc\"; contract Example {}",
             "imported struct `range` is written in PascalCase"),
            ("import { Rnage } from \"./lib/limits.luc\"; contract Example {}",
             "`Rnage` is not declared in \"./lib/limits.luc\"; close names: RANGE, Range"),
            ("import { Range } from \"./lib/limits.luc\"; import { BASE } from \"./lib/limits.luc\"; contract Example {}",
             "duplicate import: \"./lib/limits.luc\" is already imported (line 1); add the names to that import"),
            ("import { RANGE, RANGE as OTHER } from \"./lib/limits.luc\"; contract Example {}",
             "duplicate import: `RANGE` is already imported from \"./lib/limits.luc\""),
            ("import { Range } from \"./lib/missing.luc\"; contract Example {}",
             "main.luc:1:23: error: import \"./lib/missing.luc\": "),
        ] {
            let error = files(&[("lib/limits.luc", LIMITS), ("main.luc", main)], "main.luc").unwrap_err();
            assert!(error.contains(message), "{main}\n  {error}");
        }
        // Functions, state and traits stay in their contract.
        let seller = "contract Seller { const FEE = 1u; state total: uint = 0u; trait reader { fn read(): Result<uint, uint>; } public fn sell(): Result<bool, uint> { return ok(true); } }";
        for (name, message) in [
            ("sell", "`sell` is a function of \"./seller.luc\": a file shares its structs and its constants; a function, a variable, a map or a token belongs to a deployed contract: import the contract, `import name from .contract;`, and call it"),
            ("total", "`total` is a state variable of \"./seller.luc\""),
            ("reader", "`reader` is a trait of \"./seller.luc\": a file shares its structs and its constants; a trait is imported from the deployed contract that defines it, `import { reader as Reader } from .contract;`"),
        ] {
            let main = format!("import {{ {name} }} from \"./seller.luc\"; contract Example {{}}");
            let error = files(&[("seller.luc", seller), ("main.luc", &main)], "main.luc").unwrap_err();
            assert!(error.contains(message), "{error}");
        }
        let main = "import { FEE } from \"./seller.luc\"; contract Example { readonly fn f(): uint { return FEE; } }";
        let (code, _) = files(&[("seller.luc", seller), ("main.luc", main)], "main.luc").unwrap();
        assert!(code.starts_with("(define-constant FEE u1)"), "{code}");
    }
    #[test]
    fn cycles_and_unused_imports_between_files() {
        let error = files(
            &[
                ("a.luc", "import { B } from \"./b.luc\";\nstruct A { b: B }"),
                (
                    "b.luc",
                    "import { A } from \"./a.luc\";\nstruct B { a: uint }",
                ),
                (
                    "main.luc",
                    "import { A } from \"./a.luc\"; contract Example {}",
                ),
            ],
            "main.luc",
        )
        .unwrap_err();
        assert!(
            error.starts_with("b.luc:1:19: error: import cycle: "),
            "{error}"
        );
        assert!(
            error.ends_with(
                "main.luc → a.luc → b.luc → a.luc\n 1 | import { A } from \"./a.luc\";\n   \
                 |                   ^^^^^^^^^"
            ),
            "{error}"
        );
        // Through the contract compiled itself.
        let error = files(
            &[
                (
                    "a.luc",
                    "import { LIMIT } from \"./main.luc\";\nstruct A { b: uint }",
                ),
                (
                    "main.luc",
                    "import { A } from \"./a.luc\"; contract Example { const LIMIT = 1u; }",
                ),
            ],
            "main.luc",
        )
        .unwrap_err();
        assert!(
            error
                .lines()
                .next()
                .unwrap()
                .ends_with("main.luc → a.luc → main.luc"),
            "{error}"
        );
        // In a contract and in a library; `@allow` before an import or before `contract`.
        let (_, warnings) = files(
            &[
                ("lib.luc", "import { Range, BASE } from \"./limits.luc\";\n@allow(unused-import) import { X } from \"./x.luc\";\nstruct Wide { r: Range }"),
                ("limits.luc", LIMITS),
                ("x.luc", "const X = 1u;"),
                ("main.luc", "import { Wide } from \"./lib.luc\";\nimport { RANGE, STEP } from \"./limits.luc\";\nimport coin from .coin;\ncontract Example { readonly fn f(w: Wide): uint { return w.r.low + RANGE.high; } }"),
            ],
            "main.luc",
        )
        .unwrap();
        assert_eq!(
            warnings,
            [
                "lib.luc:1:17: warning[unused-import]: `BASE` is imported and never used; remove \
                 it from the import\n 1 | import { Range, BASE } from \"./limits.luc\";\n   |                 ^^^^",
                "`STEP` is imported and never used; remove it from the import",
                "`coin` is imported and never used; remove it from the import",
            ]
        );
        let (_, warnings) = files(
            &[
                ("limits.luc", LIMITS),
                ("main.luc", "import { RANGE, STEP } from \"./limits.luc\";\n@allow(unused-import)\ncontract Example { readonly fn f(): uint { return RANGE.high; } }"),
            ],
            "main.luc",
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        // A file without `contract` is imported, not compiled.
        let error = files(&[("limits.luc", LIMITS)], "limits.luc").unwrap_err();
        assert!(
            error.starts_with("limits.luc:1:1: error: this file has no `contract`: it is a module"),
            "{error}"
        );
    }
    #[test]
    fn a_list_closed_by_a_bracket_may_end_with_a_comma() {
        // Since v0.13 (13c-0b): arguments, parameters of a function or of a method, `require`,
        // `from_consensus_buff` and `@allow`, as lists, tuples, fields, imports, allowance
        // arguments and `match` arms already did. The Clarity is that of the list without it.
        let with = "trait feed { fn price(asset: uint, at: uint,): Result<uint, uint>; }
            private fn add(a: uint, b: uint,): uint { return a + b; }
            @allow(unwrap-panic,)
            public fn f(x: uint?, source: Trait<feed>,): Result<uint, uint> {
                require(add(1, 2,) > 0, err(1),);
                let y = x!;
                let d = from_consensus_buff<uint>(to_consensus_buff(y,)!,) ?? 0;
                match source.price(y, d,) {
                    ok(p) => require(p > 0, err(2),),
                    err(e) => require(e > 0, err(3),),
                }
                return ok(add(y + d, [1, 2,].len(),));
            }";
        let without = with.replace(",)", ")");
        assert_ne!(with, without);
        assert_eq!(compact(with), compact(&without));
        // An empty item is still refused, and so is a comma after the arguments of a type,
        // whose number is fixed; an extra item is reported at its comma, as before.
        for (body, at, message) in [
            (
                "private fn g(a: uint): uint { return a; } readonly fn f(): uint { return g(,); }",
                ",);",
                "expected an expression, found `,`",
            ),
            (
                "private fn g(a: uint): uint { return a; } readonly fn f(): uint { return g(1,,); }",
                ",); }",
                "expected an expression, found `,`",
            ),
            ("readonly fn f(,): uint { return 1; }", ",)", "expected an identifier"),
            ("map m: Map<uint, uint,>;", ",>", "expected `>`, found `,`"),
            (
                "readonly fn f(): bool { require(true, err(1), err(2)); return true; }",
                ", err(2)",
                "expected `)`, found `,`",
            ),
            (
                "readonly fn f(b: Buff<8>): uint? { return from_consensus_buff<uint>(b, b); }",
                ", b)",
                "`from_consensus_buff<T>(buffer)` takes one argument, the buffer to decode",
            ),
            (
                "@allow(,) readonly fn f(): uint { return 1; }",
                ",)",
                "expected a warning name in `@allow(…)`",
            ),
        ] {
            let (found, rest) = failure(&crate::ast::example(body), None);
            assert_eq!(found, message, "{body}");
            assert!(rest.starts_with(at), "{body}: {rest}");
        }
    }
    #[test]
    fn a_match_whose_branch_spans_lines_puts_each_part_on_its_own_line() {
        // F8 (v0.13): the `let` of a branch starts its line, its bindings near the margin; a
        // `match` that fits on its line stays there.
        let code = compile(
            "private fn g(o: uint?): uint { return match o { some(v) => { let a = v + 1; \
             let b = a * 2; b }, none => 0 }; }
             private fn h(o: uint?): uint { return match o { some(v) => v + 1, none => 0 }; }
             readonly fn f(o: uint?): uint { return g(o) + h(o); }",
        )
        .unwrap();
        assert!(
            code.contains(
                "(define-private (g (o (optional uint)))\n  (match o\n    v\n    (let ((a (+ v u1))\n          (b (* a u2)))\n      b)\n    u0))"
            ),
            "{code}"
        );
        assert!(
            code.contains("(define-private (h (o (optional uint)))\n  (match o v (+ v u1) u0))"),
            "{code}"
        );
        // A response: each binder and each branch.
        let code = compile(
            "private fn k(r: Result<uint, uint>): Result<uint, uint> { return match r { \
             ok(v) => { print(v); ok(v) }, err(e) => err(e) }; }
             readonly fn f(r: Result<uint, uint>): Result<uint, uint> { return k(r); }",
        )
        .unwrap();
        assert!(
            code.contains("  (match r\n    v\n    (begin\n      (print v)\n      (ok v))\n    e\n    (err e)))"),
            "{code}"
        );
    }

    // ---- The codes of the errors (v0.20) ----

    // An error has a code when something reads it, `lucidc import`: the number of arguments,
    // whichever stage counts them; the default of `??`, a tuple of other fields than the optional
    // value's, or an optional of one; two values joined whose tuples have other fields, one more
    // than the other; `fold` whose function's result alone takes the default; `replace_at` given
    // an empty element; `?` on a response that is always `ok(…)`. Any other error has none. The
    // JSON format gives it as `code`.
    #[test]
    fn an_error_has_a_code_when_something_reads_it() {
        let map = "map m: Map<uint, { a: bool, b: uint }>;";
        for (body, code) in [
            (
                "private fn g(a: uint): uint { return a; } readonly fn f(): uint { return g(); }",
                Some(diagnostics::ARITY),
            ),
            (
                "readonly fn f(): uint? { return some(); }",
                Some(diagnostics::ARITY),
            ),
            (
                "readonly fn f(xs: List<uint, 4>): uint { return xs.len(1u); }",
                Some(diagnostics::ARITY),
            ),
            (
                "readonly fn f(b: Buff<8>): uint? { return from_consensus_buff<uint>(b, b); }",
                Some(diagnostics::ARITY),
            ),
            (
                &format!(
                    "{map} readonly fn f(k: uint): bool {{ return (m[k] ?? {{ a: false }}).a; }}"
                ),
                Some(diagnostics::DEFAULT_FIELDS),
            ),
            (
                "private fn g(): Result<uint, uint> { return ok(1u); } \
                 public fn f(): Result<uint, uint> { let v = g()?; return ok(v); }",
                Some(diagnostics::PROPAGATION_ALWAYS_OK),
            ),
            (
                "readonly fn f(c: bool): { a: uint } { return if c { { a: 1u } } else { { a: 1u, b: true } }; }",
                Some(diagnostics::TUPLE_FIELDS),
            ),
            (
                "readonly fn f(): bool { return { a: 1u } == { a: 1u, b: true }; }",
                Some(diagnostics::TUPLE_FIELDS),
            ),
            (
                "readonly fn f(): bool { let x = [{ a: 1u }, { a: 1u, b: true }]; return x.len() == 2u; }",
                Some(diagnostics::TUPLE_FIELDS),
            ),
            (
                "private fn keep(x: Buff<1>, acc: Ascii<5>?): Ascii<5>? { return none; } \
                 readonly fn f(): uint { return 0x.fold(keep, some(\"hello\")) ?? 1u; }",
                Some(diagnostics::FOLD_INITIAL),
            ),
            (
                "readonly fn f(): Buff<2>? { return 0x0102.replace_at(0u, 0x); }",
                Some(diagnostics::EMPTY_ELEMENT),
            ),
            (
                "readonly fn f(): Utf8<2>? { return u\"ab\".replace_at(0u, u\"\"); }",
                Some(diagnostics::EMPTY_ELEMENT),
            ),
            // Tuples of other fields, neither the fields of the other: Clarity 2 refused them too.
            (
                "readonly fn f(c: bool): { a: uint } { return if c { { a: 1u } } else { { b: 1u } }; }",
                None,
            ),
            ("readonly fn f(o: uint?): uint { return o ?? -1; }", None),
            (
                "readonly fn f(o: uint?): { a: bool } { return o ?? { a: true }; }",
                None,
            ),
            ("readonly fn f(): uint { return totl; }", None),
        ] {
            let found = stages(Path::new("A.luc"), &ast::example(body)).expect_err(body);
            let error = (found.iter())
                .find(|d| d.severity == Severity::Error)
                .expect(body);
            assert_eq!(error.code, code, "{body}: {}", error.message);
            let json: serde_json::Value = serde_json::from_str(&error.json()).unwrap();
            assert_eq!(json["code"], serde_json::json!(code), "{body}");
        }
    }

    // ---- The warnings whatever the errors (v0.14, step 14b-2) ----

    // A source of the repository compiled alone through the stages of Lucid (no Clarinet): its
    // warnings when it compiles, every diagnostic of the failure otherwise.
    fn stages(path: &Path, source: &str) -> Result<Vec<Diagnostic>, Vec<Diagnostic>> {
        let mut modules = modules::Modules::default();
        let module = modules.contract(path, source).map_err(|f| f.0)?;
        let parsed = Parsed {
            name: names::label(&module.name.text),
            path: path.to_owned(),
            source: source.to_owned(),
            module,
            entry: None,
            tested: None,
        };
        match crate::compile(vec![parsed], &[], 7, None, &modules, 1) {
            Ok(contracts) => Ok(modules
                .warnings
                .iter()
                .cloned()
                .chain(
                    contracts[0]
                        .warnings
                        .iter()
                        .map(|d| located(path, source, d)),
                )
                .collect()),
            Err(failure) => Err(failure.0),
        }
    }
    // A warning as compared: its name, its place and its message.
    fn warning(d: &Diagnostic) -> (String, usize, usize, String) {
        let Severity::Warning(name) = d.severity else {
            panic!("a warning: {}", d.message)
        };
        let l = d.location.as_ref().expect("a warning has a position");
        (
            name.to_owned(),
            l.start.line,
            l.start.column,
            d.message.clone(),
        )
    }

    // In every source of the repository that compiles alone, each function is given an error in
    // turn, written after the `{` that ends its first line, so that no line moves: a type error,
    // or a name that names nothing. The warnings are those of the source without the error,
    // but `deep-nesting`, which needs the Clarity of a contract that the lowering refused, and
    // nothing else is reported but the error: a type error is held back while the lowering fails.
    #[test]
    fn the_warnings_are_computed_whatever_the_errors() {
        let header = |line: &str| {
            let t = line.trim_start();
            ["public fn ", "readonly fn ", "private fn "]
                .iter()
                .any(|k| t.starts_with(k))
                && line.trim_end().ends_with('{')
                // A brace after `:`, `<`, `(` or `,` opens a tuple type, not the body.
                && !line.trim_end()[..line.trim_end().len() - 1]
                    .trim_end()
                    .ends_with([':', '<', '(', ','])
        };
        let (mut files, mut cases, mut compared, mut deep, mut forced) = (0, 0, 0, 0, 0);
        for path in crate::fmt::tests::sources() {
            let source = fs::read_to_string(&path).expect("a source");
            let Ok(base) = stages(&path, &source) else {
                continue;
            };
            let lines: Vec<&str> = source.split('\n').collect();
            let functions: Vec<usize> = (0..lines.len()).filter(|&i| header(lines[i])).collect();
            if functions.is_empty() {
                continue;
            }
            files += 1;
            for (at, (inserted, stage, unknown)) in functions.iter().flat_map(|&at| {
                [
                    (" let _t: uint = \"x\";", Stage::Types, false),
                    (" let _n = zz_unknown;", Stage::Names, true),
                ]
                .map(|variant| (at, variant))
            }) {
                cases += 1;
                let mut changed = lines.clone();
                let line = format!("{}{inserted}", lines[at].trim_end());
                changed[at] = &line;
                let text = changed.join("\n");
                let label = format!("{} (line {}): {inserted}", path.display(), at + 1);
                let found = stages(&path, &text).expect_err(&label);
                let errors: Vec<&Diagnostic> = found
                    .iter()
                    .filter(|d| d.severity == Severity::Error)
                    .collect();
                assert!(
                    !errors.is_empty() && errors.iter().all(|d| d.origin == stage),
                    "{label}: {errors:?}"
                );
                // The errors first, then the warnings.
                assert!(found[..errors.len()]
                    .iter()
                    .all(|d| d.severity == Severity::Error));
                let mut after: Vec<_> = found[errors.len()..].iter().map(warning).collect();
                let expected: Vec<_> = base
                    .iter()
                    .map(warning)
                    // The warnings of the line written after are compared by their name.
                    .filter(|w| !(unknown && w.0 == lint::DEEP_NESTING))
                    .collect();
                // A function with a type error has its declared type for its callers: `x!` on a
                // call to it, silent when the function returns no `err` (v0.15), warns then.
                let before = after.len();
                after.retain(|w| {
                    w.0 != lint::UNWRAP_PANIC
                        || expected
                            .iter()
                            .any(|e| (&e.0, e.1, e.2) == (&w.0, w.1, w.2))
                });
                forced += before - after.len();
                let same_line = |w: &(String, usize, usize, String)| w.1 == at + 1;
                let strip = |list: &[(String, usize, usize, String)]| -> Vec<_> {
                    list.iter()
                        .map(|w| {
                            if same_line(w) {
                                (w.0.clone(), w.1, 0, String::new())
                            } else {
                                w.clone()
                            }
                        })
                        .collect()
                };
                assert_eq!(strip(&after), strip(&expected), "{label}");
                compared += expected.len();
                if unknown {
                    deep += base.len() - expected.len();
                }
            }
        }
        assert!(
            files > 60 && cases > 1000 && compared > 1000 && deep > 0,
            "{files} files, {cases} cases, {compared} warnings compared, {deep} deep-nesting"
        );
        // When written: `accepted()!` twice in tests/typing/valid/Undetermined.luc, when the
        // error is written in `accepted`.
        assert!(
            forced == 2,
            "{forced} `!` that warn only beside a type error"
        );
    }

    // The refused programs of the repository (`tests/*/invalid`), compiled alone when they need
    // no dependency: one error each. A type error is not reported next to an error of the lowering
    // of the same contract, which it would only repeat.
    #[test]
    fn a_refused_program_has_one_error() {
        let mut programs = 0;
        for path in crate::fmt::tests::sources() {
            let shown = path.display().to_string();
            if !shown.contains("/invalid/") {
                continue;
            }
            let source = fs::read_to_string(&path).expect("a source");
            if source.contains("// --dep ") || shown.contains("/recovery/") {
                continue;
            }
            let Err(found) = stages(&path, &source) else {
                continue;
            };
            let errors: Vec<&Diagnostic> = found
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .collect();
            assert_eq!(errors.len(), 1, "{shown}: {errors:?}");
            programs += 1;
        }
        assert!(programs > 300, "{programs} programs");
    }

    // ---- Names (v0.14, step 14b-3) ----

    // A name that names nothing, at each of the five places where the lowering suggests the
    // declaration close to it (a call since v0.15), and the spellings it already corrected: the
    // error of the stage `names`, its message, the name to write in place of its range and the
    // declaration named.
    #[test]
    fn a_name_that_names_nothing_gets_the_close_declaration() {
        let header = "contract Names {\n    state total: uint = 0;\n    map balances: Map<principal, uint>;\n    private fn double(n: uint): uint { return n * 2; }\n";
        // The body of a function, the message, and the name suggested with the line of its
        // declaration.
        type Case<'a> = (&'a str, &'a str, Option<(&'a str, usize)>);
        let cases: &[Case] = &[
            // An unknown value: a binding, a parameter or a definition read as a value.
            ("    readonly fn f(amount: uint): uint { return amout + totl; }", "unknown value `amout`; close name: parameter `amount` (line 5)", Some(("amount", 5))),
            ("    readonly fn f(): uint { let count = 1; return cout; }", "unknown value `cout`; close name: binding `count` (line 5)", Some(("count", 5))),
            ("    readonly fn f(): uint { return balnces[tx.sender] ?? 0; }", "unknown value `balnces`; close name: map `balances` (line 3)", Some(("balances", 3))),
            // An assignment, and a map entry assigned.
            ("    public fn f(): Result<bool, uint> { totl = 1; return ok(true); }", "`totl = …`: `totl` is not declared; close name: state variable `total` (line 2)", Some(("total", 2))),
            ("    public fn f(): Result<bool, uint> { balnces[tx.sender] = 1; return ok(true); }", "`balnces[tx.sender] = …`: `balnces` is not declared; close name: map `balances` (line 3)", Some(("balances", 3))),
            // A function given to `map`, `filter` or `fold`.
            ("    readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(doubel); }", "close name: function `double` (line 4)", Some(("double", 4))),
            // A function called (v0.15).
            ("    readonly fn f(): uint { return doubel(1); }", "unknown function `doubel`; close name: function `double` (line 4)", Some(("double", 4))),
            // Nothing close: no suggestion, what was said before.
            ("    readonly fn f(): uint { return zzz; }", "unknown value `zzz`", None),
            ("    public fn f(): Result<bool, uint> { zzz = 1; return ok(true); }", "`zzz = …`: `zzz` is not declared. Only a state variable", None),
            ("    readonly fn f(xs: List<uint, 3>): List<uint, 3> { return xs.map(zzz); }", "; available names: double", None),
            ("    readonly fn f(): uint { return zzz(1); }", "unknown function `zzz`", None),
            // The spellings corrected since v0.11, now of the stage `names`.
            ("    readonly fn f(): uint { return Total; }", "`Total` is not declared; close name: state variable `total` (line 2); write `total`", Some(("total", 2))),
        ];
        for (body, message, suggested) in cases {
            let src = format!("{header}{body}\n}}\n");
            let found = stages(Path::new("Names.luc"), &src).expect_err(body);
            let error = &found[0];
            assert_eq!(error.origin, Stage::Names, "{body}");
            assert!(error.message.contains(message), "{body}: {}", error.message);
            match suggested {
                Some((name, line)) => {
                    assert_eq!(error.replacement.as_deref(), Some(*name), "{body}");
                    // Close, not exact: `lucidc check --fix` leaves it (fix.rs).
                    assert!(!error.exact, "{body}");
                    let (place, what) = &error.related[0];
                    assert_eq!(
                        (place.start.line, &src[place.start.offset..place.end.offset]),
                        (*line, *name),
                        "{body}"
                    );
                    assert!(
                        what.ends_with(&format!("`{name}` is declared here")),
                        "{what}"
                    );
                }
                None => assert!(
                    error.replacement.is_none() && error.related.is_empty(),
                    "{body}"
                ),
            }
        }
        // A function of the standard library misspelt (v0.15): its name, and no declaration.
        let body = "    public fn f(): Result<bool, uint> { prnt(1); return ok(true); }";
        let found = stages(Path::new("Names.luc"), &format!("{header}{body}\n}}\n"));
        let error = &found.expect_err(body)[0];
        assert_eq!(
            (
                &error.origin,
                error.message.as_str(),
                error.replacement.as_deref()
            ),
            (
                &Stage::Names,
                "unknown function `prnt`; close name: `print` of the standard library",
                Some("print")
            )
        );
        assert!(error.related.is_empty());
        // As close to a function of the contract as to one of the standard library: neither.
        let src = "contract Names {\n    private fn paint(): uint { return 1; }\n    readonly fn f(): uint { return pint(); }\n}\n";
        let error = &stages(Path::new("Names.luc"), src).expect_err("pint")[0];
        assert_eq!(error.message, "unknown function `pint`");
        assert!(error.replacement.is_none() && error.related.is_empty());
    }
}
