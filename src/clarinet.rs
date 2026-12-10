// What Clarinet reports on the contracts of a build, read and placed at their Lucid source (v0.14,
// in validate.rs; v0.16, step 16f: out of the feature `cli`, for the playground). The command line
// runs `clarinet check --output json` (validate.rs); the page of the playground runs Clarinet's
// check built for WebAssembly (wasm/clarinet) and gives what it found to the module
// (playground.rs, the field `clarinet` of `build`). Both read it here, the same way: the lints of
// a report that accepts every contract, relayed by lint.rs; the errors of one that refuses a
// contract, at the Lucid source of the flagged Clarity, an exit of `init` that stops the
// deployment at `init` (v0.18), or in a Clarity dependency at Clarinet's range.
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
            let stopped =
                source.and_then(|c| Some((c, c.built().init?, stopped(message, c.name())?)));
            let diagnostic = if let Some((c, keyword, said)) = stopped {
                // An exit of `init` that stops the deployment, at its keyword (v0.18).
                let range = (keyword, keyword + "init".len());
                Diagnostic::at(
                    c.path(),
                    c.source(),
                    range,
                    Severity::Error,
                    Stage::Clarinet,
                    said,
                )
            } else if let Some(c) = source {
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

// An exit of `init { … }` that stops the deployment of `name` in the chain of Clarinet's check
// (v0.18), which Clarinet reports without a position: `Runtime Error: Runtime error while
// interpreting ADDRESS.name: EarlyReturn(AssertionFailed(VALUE))` for `asserts!` (`require`),
// `EarlyReturn(UnwrapFailed(VALUE))` for `try!` and `unwrap!` (`?`, `?? return`). Only a form at
// the top level exits so, and those of a contract written in Lucid are its `init`'s when no
// `clarity` block runs code at deployment (lower.rs, `Output::init`). Its message names the
// deployer, `tx.sender` in `init`, and the value in Lucid when Clarinet's text gives a plain one,
// Clarinet's words otherwise.
fn stopped(message: &str, name: &str) -> Option<String> {
    let (_, rest) = message.split_once("Runtime error while interpreting ")?;
    let (id, error) = rest.split_once(": ")?;
    let (deployer, contract) = id.split_once('.')?;
    if contract != name {
        return None;
    }
    let exit = error.strip_prefix("EarlyReturn(")?;
    let value = exit
        .strip_prefix("AssertionFailed(")
        .or_else(|| exit.strip_prefix("UnwrapFailed("))?;
    let exits = match debug_value(value) {
        Some((v, "))")) => format!(
            "exits with {}",
            crate::value::lucid(&v, &crate::types::Ty::Unknown, Some(deployer))
        ),
        _ => format!("exits: {error}"),
    };
    Some(format!(
        "the deployment stops in the chain of the check: `init`, run by {deployer}, {exits}"
    ))
}
// A value as Clarity's `Debug` writes it in a message of Clarinet, when it is a plain one: an
// integer, a boolean, a standard principal, or an optional or a response of one; and the text
// after it.
fn debug_value(text: &str) -> Option<(crate::value::Value, &str)> {
    use crate::value::Value;
    let (head, rest) = text.split_once('(')?;
    match head {
        "Int" | "UInt" | "Bool" => {
            let (written, rest) = rest.split_once(')')?;
            let v = match head {
                "Int" => Value::Int(written.parse().ok()?),
                "UInt" => Value::Uint(written.parse().ok()?),
                _ => Value::Bool(written.parse().ok()?),
            };
            Some((v, rest))
        }
        "Principal" => {
            let rest = rest.strip_prefix("Standard(StandardPrincipalData(")?;
            let (address, rest) = rest.split_once(")))")?;
            Some((Value::Principal(address.to_owned()), rest))
        }
        "Optional" => {
            let rest = rest.strip_prefix("OptionalData { data: ")?;
            if let Some(rest) = rest.strip_prefix("None })") {
                return Some((Value::Optional(None), rest));
            }
            let (v, rest) = debug_value(rest.strip_prefix("Some(")?)?;
            Some((
                Value::Optional(Some(Box::new(v))),
                rest.strip_prefix(") })")?,
            ))
        }
        "Response" => {
            let rest = rest.strip_prefix("ResponseData { committed: ")?;
            let (committed, rest) = rest.split_once(", data: ")?;
            let (v, rest) = debug_value(rest)?;
            let ok = committed.parse().ok()?;
            Some((Value::Response(ok, Box::new(v)), rest.strip_prefix(" })")?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::stopped;

    // An exit of `init` in Clarinet's words (v0.18): its value in Lucid, the deployer named; a
    // value that is not a plain one in Clarinet's words; any other error, or another contract's,
    // left where it was.
    #[test]
    fn an_exit_of_init_is_said_in_lucid() {
        let said = |error: &str| {
            let message = format!(
                "Runtime Error: Runtime error while interpreting \
                 ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.aborts: {error}"
            );
            stopped(&message, "aborts")
        };
        let run = "the deployment stops in the chain of the check: `init`, run by \
                   ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM,";
        let cases = [
            (
                "EarlyReturn(AssertionFailed(Response(ResponseData { committed: false, data: \
                 UInt(500) })))",
                "exits with err(500u)",
            ),
            (
                "EarlyReturn(UnwrapFailed(Response(ResponseData { committed: false, data: \
                 Int(-3) })))",
                "exits with err(-3)",
            ),
            (
                "EarlyReturn(UnwrapFailed(Optional(OptionalData { data: None })))",
                "exits with none",
            ),
            (
                "EarlyReturn(AssertionFailed(Response(ResponseData { committed: false, data: \
                 Optional(OptionalData { data: Some(Principal(Standard(StandardPrincipalData(\
                 ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM)))) }) })))",
                "exits with err(some('ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM))",
            ),
            (
                "EarlyReturn(AssertionFailed(Bool(false)))",
                "exits with false",
            ),
            (
                "EarlyReturn(AssertionFailed(Sequence(String(ASCII(\"no\")))))",
                "exits: EarlyReturn(AssertionFailed(Sequence(String(ASCII(\"no\")))))",
            ),
        ];
        for (error, exits) in cases {
            assert_eq!(said(error), Some(format!("{run} {exits}")), "{error}");
        }
        assert_eq!(said("Runtime(DivisionByZero, Some([]))"), None);
        let other = "Runtime Error: Runtime error while interpreting ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.other: EarlyReturn(AssertionFailed(Bool(false)))";
        assert_eq!(stopped(other, "aborts"), None);
        assert_eq!(stopped("use of unresolved function 'f'", "aborts"), None);
    }
}
