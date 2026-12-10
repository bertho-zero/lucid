// What Clarinet reports on the contracts of a build, read and placed at their Lucid source (v0.14,
// in validate.rs; v0.16, step 16f: out of the feature `cli`, for the playground). The command line
// runs `clarinet check --output json` (validate.rs); the page of the playground runs Clarinet's
// check built for WebAssembly (wasm/clarinet) and gives what it found to the module
// (playground.rs, the field `clarinet` of `build`). Both read it here, the same way: the lints of
// a report that accepts every contract, relayed by lint.rs; the errors of one that refuses a
// contract, at the Lucid source of the flagged Clarity, an exit of `init` that stops the
// deployment at `init` (v0.18), or in a Clarity dependency at Clarinet's range, one deployed at
// its id named (v0.18).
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
            // Clarinet writes a span without a position as line 0, column 0.
            let span = &d["spans"][0];
            let number = |key: &str| span[key].as_u64().filter(|&n| n > 0).unwrap_or(1) as usize;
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
                // the dependency; Clarinet's end column is the last one of the range. One
                // deployed at its id, which the chain of the check publishes before the project,
                // is named (v0.18).
                let checked = read(r);
                let end = (number("end_line"), number("end_column") + 1);
                let location = Location::lines(dependency, &checked, (line, col), end);
                let message = if crate::names::contract_id(r.name) {
                    undeployed(message, r.name)
                } else {
                    message.to_owned()
                };
                Diagnostic {
                    severity: Severity::Error,
                    origin: Stage::Clarinet,
                    message,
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
    // A contract of the build is named by its name, or by its id when deployed there (v0.17).
    if contract != name && id != name {
        return None;
    }
    let exits = match exit(error)? {
        Some(v) => format!(
            "exits with {}",
            crate::value::lucid(&v, &crate::types::Ty::Unknown, Some(deployer))
        ),
        None => format!("exits: {error}"),
    };
    Some(format!(
        "the deployment stops in the chain of the check: `init`, run by {deployer}, {exits}"
    ))
}
// The value of an exit at the top level in Clarinet's words, `EarlyReturn(AssertionFailed(VALUE))`
// or `EarlyReturn(UnwrapFailed(VALUE))`: `Some(None)` when it is not a plain one.
fn exit(error: &str) -> Option<Option<crate::value::Value>> {
    let exit = error.strip_prefix("EarlyReturn(")?;
    let value = exit
        .strip_prefix("AssertionFailed(")
        .or_else(|| exit.strip_prefix("UnwrapFailed("))?;
    Some(match debug_value(value) {
        Some((v, "))")) => Some(v),
        _ => None,
    })
}
// The error of a Clarity dependency deployed at its id, `id`, which does not deploy in the chain
// of the check (v0.18): Clarinet's message without the words that name it again, an exit of its
// code at deployment with its value in Clarity.
fn undeployed(message: &str, id: &str) -> String {
    let running = format!("Runtime Error: Runtime error while interpreting {id}: ");
    let error = message.strip_prefix(&running).unwrap_or(message);
    let said = match exit(error) {
        Some(Some(v)) => format!(
            "its code at deployment exits with {}",
            crate::value::clarity(&v)
        ),
        _ => error.to_owned(),
    };
    format!("the dependency `{id}` does not deploy in the chain of the check: {said}")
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
    use super::{stopped, undeployed};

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
        // A contract deployed at an id (v0.17), named by it.
        let id = "SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ.gate";
        let at_id = format!(
            "Runtime Error: Runtime error while interpreting {id}: \
             EarlyReturn(AssertionFailed(Bool(false)))"
        );
        assert_eq!(
            stopped(&at_id, id),
            Some(
                "the deployment stops in the chain of the check: `init`, run by \
                 SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ, exits with false"
                    .into()
            )
        );
    }
    // A dependency deployed at its id that does not deploy in the chain of the check (v0.18):
    // named; an exit of its code at deployment with its value in Clarity, any other error in
    // Clarinet's words.
    #[test]
    fn a_dependency_that_does_not_deploy_is_named() {
        let id = "SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ.vault";
        let head = format!("the dependency `{id}` does not deploy in the chain of the check: ");
        let running = format!("Runtime Error: Runtime error while interpreting {id}: ");
        for (message, said) in [
            (
                format!(
                    "{running}EarlyReturn(UnwrapFailed(Response(ResponseData {{ committed: \
                     false, data: UInt(1) }})))"
                ),
                "its code at deployment exits with (err u1)",
            ),
            (
                format!("{running}Runtime(DivisionByZero, Some([]))"),
                "Runtime(DivisionByZero, Some([]))",
            ),
            (
                "use of unresolved contract 'SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ.token'"
                    .into(),
                "use of unresolved contract 'SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ.token'",
            ),
        ] {
            assert_eq!(
                undeployed(&message, id),
                format!("{head}{said}"),
                "{message}"
            );
        }
    }
}
