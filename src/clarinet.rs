// What Clarinet reports on the contracts of a build, read and placed at their Lucid source (v0.14,
// in validate.rs; v0.16, step 16f: out of the feature `cli`, for the playground). The command line
// runs `clarinet check --output json` (validate.rs); the page of the playground runs Clarinet's
// check built for WebAssembly (wasm/clarinet) and gives what it found to the module
// (playground.rs, the field `clarinet` of `build`). Both read it here, the same way: the lints of
// a report that accepts every contract, relayed by lint.rs; the errors of one that refuses a
// contract, at the Lucid source of the flagged Clarity, or in a Clarity dependency at Clarinet's
// range.
use crate::{
    clarity::Document,
    diagnostics::{Location, Stage},
    lint::Relayed,
    lower, Contract, Diagnostic, Severity,
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

// What Clarinet validates of a contract written in Lucid: a contract of a build, or the copy of
// it that the language server hands to the thread that runs Clarinet (v0.14).
pub trait Validated {
    fn name(&self) -> &str;
    fn path(&self) -> &Path;
    fn source(&self) -> &str;
    fn built(&self) -> &lower::Output;
}
impl Validated for Contract {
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
// The Clarity of a contract that Clarinet checks: the generated contract, or, with `annotations`,
// its copy that checks the Lucid annotations (lower.rs, `probe`).
pub fn document(contract: &impl Validated, annotations: bool) -> &Document {
    if annotations {
        &contract.built().probe
    } else {
        &contract.built().program
    }
}
// What an error of Clarinet is about, before its message.
pub fn kind(annotations: bool) -> &'static str {
    if annotations {
        "Lucid annotation"
    } else {
        "generated contract"
    }
}

// The lints of the contracts written in Lucid, by contract: what Clarinet reports besides the
// errors, in the generated contract (not in the annotated copy).
pub type Lints = BTreeMap<String, Vec<Relayed>>;

// What Clarinet reports on one file of a build: the deployment name of its contract, the stem of
// the file; the file as Clarinet names it; its diagnostics, as `clarinet check --output json`
// writes them.
pub struct Reported<'a> {
    pub name: &'a str,
    pub file: &'a str,
    pub diagnostics: &'a [Value],
}
impl<'a> Reported<'a> {
    // The files of a report of `clarinet check --output json`, in its order.
    pub fn of_report(report: &'a Value) -> Vec<Self> {
        let files = report["diagnostics"].as_object().into_iter().flatten();
        files
            .filter_map(|(file, group)| {
                let name = Path::new(file)
                    .file_stem()
                    .and_then(|v| v.to_str())
                    .unwrap_or(file);
                Some(Reported {
                    name,
                    file,
                    diagnostics: group.as_array()?,
                })
            })
            .collect()
    }
}

// Whether Clarinet refused a contract: one of its diagnostics is an error. A contract that
// Clarinet refuses has one, and one that it deploys has none, a lint included: a lint that is an
// error refuses the contract.
pub fn refuses(reported: &[Reported]) -> bool {
    reported
        .iter()
        .any(|r| r.diagnostics.iter().any(|d| d["level"] == "Error"))
}

// The lints that Clarinet reports on the contracts written in Lucid, once it has accepted them,
// each at its place in the generated contract (lint.rs, `relay`, places them at the Lucid source).
pub fn lints(reported: &[Reported], contracts: &[impl Validated]) -> Lints {
    let mut lints = Lints::new();
    for r in reported {
        if !contracts.iter().any(|c| c.name() == r.name) {
            continue;
        }
        for d in r.diagnostics {
            let (Some(lint), Some(message)) = (d["lint_name"].as_str(), d["message"].as_str())
            else {
                continue;
            };
            let span = &d["spans"][0];
            let at = |key: &str| span[key].as_u64().unwrap_or(1) as usize;
            lints.entry(r.name.to_owned()).or_default().push(Relayed {
                lint: lint.to_owned(),
                message: message.to_owned(),
                suggestion: d["suggestion"].as_str().map(str::to_owned),
                line: at("start_line"),
                column: at("start_column"),
                end_line: at("end_line"),
                end_column: at("end_column"),
            });
        }
    }
    lints
}

// The errors that Clarinet reports, once it has refused a contract: in a contract written in Lucid,
// at the Lucid source of the flagged Clarity (`annotations`: of its annotated copy); in a Clarity
// dependency of `deps` (by name), at Clarinet's range in the file that Clarinet checked, a copy of
// the dependency, whose text `read` gives.
pub fn errors(
    reported: &[Reported],
    contracts: &[impl Validated],
    deps: &[(String, PathBuf)],
    annotations: bool,
    read: impl Fn(&Reported) -> String,
) -> Vec<Diagnostic> {
    let kind = kind(annotations);
    let mut messages = Vec::new();
    for r in reported {
        let source = contracts.iter().find(|c| c.name() == r.name);
        let dependency = deps
            .iter()
            .find(|(id, _)| id == r.name)
            .map_or(Path::new(r.file), |(_, p)| p.as_path());
        for d in r.diagnostics.iter().filter(|d| d["level"] == "Error") {
            let message = d["message"].as_str().unwrap_or("Clarity error");
            let span = &d["spans"][0];
            let number = |key: &str| span[key].as_u64().unwrap_or(1) as usize;
            let (line, col) = (number("start_line"), number("start_column"));
            let diagnostic = if let Some(c) = source {
                // At the Lucid source of the flagged Clarity: its start, as before the source
                // map, and the range the map gives from there, or the token there.
                let document = document(c, annotations);
                let at = document.origin(line, col);
                let from = document.offset(line, col);
                let to = document.offset(number("end_line"), number("end_column") + 1);
                let end = match document.lucid_range(from, to.max(from)) {
                    Some((start, end)) if start == at && end > at => end,
                    _ => crate::lexer::Lexer::token_end(c.source(), at),
                };
                let message = format!("{kind}: {message}");
                let range = (at, end);
                Diagnostic::at(
                    c.path(),
                    c.source(),
                    range,
                    Severity::Error,
                    Stage::Clarinet,
                    message,
                )
            } else {
                // A Clarity dependency, at Clarinet's range in the file it checked, a copy of
                // the dependency; Clarinet's end column is the last one of the range.
                let checked = read(r);
                let end = (number("end_line"), number("end_column") + 1);
                let location = Location::lines(dependency, &checked, (line, col), end);
                Diagnostic {
                    severity: Severity::Error,
                    origin: Stage::Clarinet,
                    message: message.to_owned(),
                    location: Some(location),
                    replacement: None,
                    related: vec![],
                }
            };
            messages.push(diagnostic);
        }
    }
    messages
}
