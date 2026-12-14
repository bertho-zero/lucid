// What `lucidc` reports, kept as a structure from the place where a problem is found to the
// place where it is printed: an error or a warning, its message, and where it is in a source.
// Printing is the last step, so that every diagnostic of a run is written in the same format.
//
// The human format is the one of gcc and clang: `file:line:column: error: message`, or
// `warning[name]:` for a warning, then the line of the source with the range underlined;
// `lucidc: error: message` for an error without a position in a source (the command line, a file
// that cannot be read, Clarinet). An error of the manifest stands at its place in it since v0.16
// (manifest.rs).
//
// `--message-format json` writes each diagnostic as one JSON object per line (JSON Lines), on the
// error output too: the standard output keeps the Clarity, or the path of the Clarinet.toml of a
// build. The schema is versioned by its field `schema`; a field may be added without changing
// it. Each diagnostic says there which stage of `lucidc` produced it (`origin`), and its code
// (`code`): the name of a warning, the code of an error that has one (v0.20). Of these, the human
// format shows only the name of a warning.
use crate::ast::At;
use serde::Serialize;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// An error stops the build. A warning (lint.rs) is shown under its stable name and lets the
// build go on, unless `--deny-warnings` is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Severity {
    Error,
    Warning(&'static str),
}
// The codes of the errors that have one (v0.20): a stable name, in kebab-case as the name of a
// warning, which the JSON format gives as `code`, so that a script tells an error from another
// without reading its words. An error has a code when something reads it: `lucidc import`
// (import.rs, `clarity7_refuses`), for what Clarity 7 refuses of the Clarity that an older version
// admitted.
// A call, or a form, given another number of arguments than it takes.
pub const ARITY: &str = "arity";
// The default of `??` and what the optional holds, tuples of other fields, or optionals of such.
pub const DEFAULT_FIELDS: &str = "default-fields";
// `?` on a response that is always `ok(…)`: the type of its error is undetermined.
pub const PROPAGATION_ALWAYS_OK: &str = "propagation-always-ok";
// Two values that need a common type and have none because tuples in them have other fields,
// one the fields of the other and more (branches, the elements of a list, `==`, `append`,
// `concat`, an exit value): Clarity 2 joined them on the fewer fields.
pub const TUPLE_FIELDS: &str = "tuple-fields";
// `fold`, whose result is that of its function or its initial value, an empty sequence giving
// the latter, used where only the function's result fits: Clarity 2 typed it by the function's.
pub const FOLD_INITIAL: &str = "fold-initial";
// `replace_at` on a buffer or a string given an empty element, which its type admits.
pub const EMPTY_ELEMENT: &str = "empty-element";
// The stage of `lucidc` that produced a diagnostic, `origin` in the JSON format: an editor tells
// the errors of a source from those of the command line or of the manifest, a script the
// refusals of the type checker from those of the syntax or of the lowering. A compilation stops at
// the first of these stages that refuses it, in this order: the type checker runs before the
// lowering, but reports after it (main.rs, `compile`), since a type error on a misread program
// would mislead. The warnings are reported once Clarinet has validated the contracts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    // The command line: an option, an argument, the deployment name, a dependency given with
    // `--dep`, a file it names that cannot be read or written.
    Cli,
    // The manifest, `lucid.json`, read by `lucidc build` and `lucidc fmt`: its fields, the pin,
    // the contracts and the dependencies it lists, the files it names; an error of its text at
    // its place in it (v0.16).
    Project,
    // The lexer and the parser, the spelling of the names that a source declares or reads
    // included (parser.rs).
    Syntax,
    // The files that a source imports (modules.rs): finding and reading them, the names
    // imported, the structs, type aliases and constants they share.
    Imports,
    // The names (v0.14, step 14b-3): a name that names nothing in scope (a value, a function, a
    // type, a trait, a contract), or that is not written as its declaration; found while
    // translating into Clarity (lower.rs), with the close declaration as a suggestion.
    Names,
    // The translation into Clarity (lower.rs): a form refused, the depth of the Clarity
    // produced, a doc comment that cannot be published.
    Lowering,
    // The type checker (typer.rs), effects of `readonly` functions included, and the cycles of
    // definitions that Clarity refuses (recursion.rs, v0.16).
    Types,
    // The warnings of Lucid (lint.rs, docs.rs), and the refusal of `--deny-warnings`.
    Lint,
    // Clarinet: an error it finds in the generated contract or in a Clarity dependency, a lint
    // it reports (`clarinet:<lint>`), a failure to run it.
    Clarinet,
    // `--check`: a published or a source file that is not what `lucidc` would write, and the
    // count of them.
    Check,
    // A fault of the formatter, which leaves the source as it is (fmt/mod.rs).
    Format,
    // `lucidc import` (v0.17, step 17e): a form of the Clarity imported that has no exact form in
    // Clarity 7, at its line, and an interface of the Lucid that is not the original's.
    Import,
    // `lucidc test` (v0.20): a property or an invariant that Rendezvous finds false or never
    // checks, at its line; Rendezvous that cannot run.
    Test,
}
impl Stage {
    // Its name in the JSON format.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Cli => "cli",
            Stage::Project => "project",
            Stage::Syntax => "syntax",
            Stage::Imports => "imports",
            Stage::Names => "names",
            Stage::Lowering => "lowering",
            Stage::Types => "types",
            Stage::Lint => "lint",
            Stage::Clarinet => "clarinet",
            Stage::Check => "check",
            Stage::Format => "format",
            Stage::Import => "import",
            Stage::Test => "test",
        }
    }
    // The stage of a warning: Clarinet for a lint that it reports, Lucid's warnings otherwise.
    pub fn of_warning(name: &str) -> Self {
        if name.starts_with("clarinet:") {
            Stage::Clarinet
        } else {
            Stage::Lint
        }
    }
    // An error of this stage without a position in a source.
    pub fn fail(self, message: impl Into<String>) -> Failure {
        Diagnostic::error(self, message).into()
    }
}
// A place in a text: the line and the column from 1, the column counting characters (Unicode
// scalar values), and the offset in bytes from 0.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
    pub offset: usize,
}
impl Position {
    // The position of the byte `at` of `src`; beyond its end, the end.
    pub fn of(src: &str, at: At) -> Self {
        let offset = at.min(src.len());
        let before = &src[..offset];
        Self {
            line: before.bytes().filter(|&b| b == b'\n').count() + 1,
            column: before.rsplit('\n').next().unwrap_or("").chars().count() + 1,
            offset,
        }
    }
    // The position of a line and a column, both from 1, as Clarinet gives them in a Clarity
    // text; the offset is found in `src` (its end if the place is not in it).
    pub fn at_line(src: &str, line: usize, column: usize) -> Self {
        let start: usize = src
            .split_inclusive('\n')
            .take(line.saturating_sub(1))
            .map(str::len)
            .sum();
        let rest = src.get(start..).unwrap_or("");
        let within = rest
            .split('\n')
            .next()
            .unwrap_or("")
            .char_indices()
            .nth(column.saturating_sub(1))
            .map_or_else(|| rest.split('\n').next().unwrap_or("").len(), |(i, _)| i);
        Self {
            line,
            column,
            offset: (start + within).min(src.len()),
        }
    }
}
// Where a diagnostic is: a file, a range of its text (`end` excluded), and the line of the
// start, for the excerpt.
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub file: PathBuf,
    pub start: Position,
    pub end: Position,
    pub line_text: String,
}
impl Location {
    // The range `at..end` of the source `src` of `file`. An end before the start is the start.
    pub fn new(file: &Path, src: &str, at: At, end: At) -> Self {
        let start = Position::of(src, at);
        Self {
            file: file.to_owned(),
            start,
            end: Position::of(src, end.max(start.offset)),
            line_text: line_of(src, start.offset).to_owned(),
        }
    }
    // A range that Clarinet gives by lines and columns in a Clarity text, `end` excluded.
    pub fn lines(file: &Path, src: &str, start: (usize, usize), end: (usize, usize)) -> Self {
        let start = Position::at_line(src, start.0, start.1);
        let end = Position::at_line(src, end.0, end.1);
        Self {
            file: file.to_owned(),
            start,
            end: if end.offset < start.offset {
                start
            } else {
                end
            },
            line_text: line_of(src, start.offset).to_owned(),
        }
    }
}
// The line of `src` that holds the byte `at`, without its newline.
fn line_of(src: &str, at: usize) -> &str {
    let start = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let stop = src[at..].find('\n').map_or(src.len(), |i| at + i);
    &src[start..stop]
}
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub origin: Stage,
    pub message: String,
    // The code of an error that has one (`ARITY`…); a warning has its name.
    pub code: Option<&'static str>,
    // `None`: an error without a position in a source.
    pub location: Option<Location>,
    // The text that fixes the diagnostic, written in place of its range (v0.14, step 14b-3):
    // `suggestions` in the JSON format. The human format says it in the message.
    pub replacement: Option<String>,
    // The replacement writes the declaration that the reference names by its Clarity name, the
    // Clarity unchanged (ast.rs, `Names::exact`): `lucidc check --fix` applies it (fix.rs).
    pub exact: bool,
    // The places that the message names, each with what it is: `related` in the JSON format.
    pub related: Vec<(Location, String)>,
}
impl Diagnostic {
    // An error without a position in a source.
    pub fn error(origin: Stage, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            origin,
            message: message.into(),
            code: None,
            location: None,
            replacement: None,
            exact: false,
            related: vec![],
        }
    }
    // An error or a warning at the range `at..end` of the source `src` of `file`.
    pub fn at(
        file: &Path,
        src: &str,
        (at, end): (At, At),
        severity: Severity,
        origin: Stage,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            origin,
            message: message.into(),
            code: None,
            location: Some(Location::new(file, src, at, end)),
            replacement: None,
            exact: false,
            related: vec![],
        }
    }
    // The human format: the first line, then, for a diagnostic with a position, the line of the
    // source with the range underlined up to the end of that line, a tab shown as one space.
    pub fn human(&self) -> String {
        let severity = match self.severity {
            Severity::Error => "error".to_owned(),
            Severity::Warning(name) => format!("warning[{name}]"),
        };
        let Some(l) = &self.location else {
            return format!("lucidc: {severity}: {}", self.message);
        };
        let first = format!(
            "{}:{}:{}: {severity}: {}",
            l.file.display(),
            l.start.line,
            l.start.column,
            self.message
        );
        let width = if l.end.line == l.start.line {
            l.end.column.saturating_sub(l.start.column)
        } else {
            (l.line_text.chars().count() + 1).saturating_sub(l.start.column)
        };
        let gutter = l.start.line.to_string();
        format!(
            "{first}\n {gutter} | {}\n {} | {}{}",
            l.line_text.replace('\t', " "),
            " ".repeat(gutter.len()),
            " ".repeat(l.start.column.saturating_sub(1)),
            "^".repeat(width.max(1))
        )
    }
}
// The version of the JSON schema of a diagnostic.
pub const SCHEMA: u32 = 1;
#[derive(Serialize)]
struct Json<'a> {
    schema: u32,
    #[serde(rename = "type")]
    kind: &'static str,
    severity: &'static str,
    name: Option<&'static str>,
    // The name of a warning, or the code of an error that has one (v0.20).
    code: Option<&'static str>,
    // The address of the section of the documentation that describes it, for one that has a
    // name or a code described there (manual.rs, `diagnostic_section`).
    url: Option<String>,
    origin: &'static str,
    message: &'a str,
    file: Option<String>,
    range: Option<Range>,
    // Edits that fix the diagnostic, and other places it refers to (v0.14, step 14b-3: an error
    // of names, the close declaration).
    suggestions: Vec<Suggestion<'a>>,
    related: Vec<Related<'a>>,
    rendered: String,
}
// An edit that fixes a diagnostic: the text to write in place of a range of its file, and
// whether it is exact, the edit that `lucidc check --fix` applies.
#[derive(Serialize)]
struct Suggestion<'a> {
    message: String,
    range: Range,
    replacement: &'a str,
    exact: bool,
}
// Another place that a diagnostic names, and what it is.
#[derive(Serialize)]
struct Related<'a> {
    message: &'a str,
    file: String,
    range: Range,
}
#[derive(Serialize)]
struct Range {
    start: Position,
    end: Position,
}
impl Diagnostic {
    // The diagnostic as one line of JSON.
    pub fn json(&self) -> String {
        let (severity, name) = match self.severity {
            Severity::Error => ("error", None),
            Severity::Warning(name) => ("warning", Some(name)),
        };
        let json = Json {
            schema: SCHEMA,
            kind: "diagnostic",
            severity,
            name,
            code: name.or(self.code),
            url: name.or(self.code).and_then(crate::manual::diagnostic_url),
            origin: self.origin.name(),
            message: &self.message,
            file: self.location.as_ref().map(|l| l.file.display().to_string()),
            range: self.location.as_ref().map(|l| Range {
                start: l.start,
                end: l.end,
            }),
            suggestions: self
                .location
                .iter()
                .zip(&self.replacement)
                .map(|(l, replacement)| Suggestion {
                    message: format!("write {}", crate::names::code(replacement)),
                    range: Range {
                        start: l.start,
                        end: l.end,
                    },
                    replacement,
                    exact: self.exact,
                })
                .collect(),
            related: self
                .related
                .iter()
                .map(|(l, message)| Related {
                    message,
                    file: l.file.display().to_string(),
                    range: Range {
                        start: l.start,
                        end: l.end,
                    },
                })
                .collect(),
            rendered: self.human(),
        };
        serde_json::to_string(&json).expect("a diagnostic is serialisable")
    }
}
// How diagnostics are written: `--message-format human` (the default) or `json`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Format {
    #[default]
    Human,
    Json,
}
impl Format {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "human" => Ok(Self::Human),
            "json" => Ok(Self::Json),
            _ => Err(format!(
                "unknown message format `{value}`: `human` or `json`"
            )),
        }
    }
}
static FORMAT: OnceLock<Format> = OnceLock::new();
// Chosen once, from the command line, before anything is reported.
pub fn set_format(format: Format) {
    let _ = FORMAT.set(format);
}
// Why `lucidc` stops: one or more diagnostics, the last one an error.
#[derive(Debug, PartialEq)]
pub struct Failure(pub Vec<Diagnostic>);
impl From<Diagnostic> for Failure {
    fn from(diagnostic: Diagnostic) -> Self {
        Self(vec![diagnostic])
    }
}
impl fmt::Display for Failure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&render(&self.0))
    }
}
// Diagnostics in the human format, one after the other.
pub fn render(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(Diagnostic::human)
        .collect::<Vec<_>>()
        .join("\n")
}
// Whether the diagnostics are written as JSON (`--message-format json`).
pub fn json() -> bool {
    FORMAT.get() == Some(&Format::Json)
}
// Writes diagnostics on the error output, in the format of the command line.
pub fn print(diagnostics: &[Diagnostic]) {
    if diagnostics.is_empty() {
        return;
    }
    match FORMAT.get().copied().unwrap_or(Format::Human) {
        Format::Human => eprintln!("{}", render(diagnostics)),
        Format::Json => {
            let lines: Vec<String> = diagnostics.iter().map(Diagnostic::json).collect();
            eprintln!("{}", lines.join("\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The JSON Schema of a diagnostic (schemas/output.schema.json): the fields that `json` writes,
    // each stage as its `origin`, and the codes of the errors.
    #[test]
    fn the_schema_of_a_diagnostic_has_its_fields_its_origins_and_its_codes() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../schemas/output.schema.json")).unwrap();
        let defs = &schema["$defs"];
        let diagnostic = Diagnostic::error(Stage::Cli, "x");
        let written: serde_json::Value = serde_json::from_str(&diagnostic.json()).unwrap();
        let mut fields: Vec<&str> = written
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut required: Vec<&str> = (defs["diagnostic"]["required"].as_array().unwrap().iter())
            .map(|k| k.as_str().unwrap())
            .collect();
        fields.sort();
        required.sort();
        assert_eq!(fields, required);
        // Every stage: a new one fails to compile here until it is listed.
        let stage = |s: Stage| match s {
            Stage::Cli
            | Stage::Project
            | Stage::Syntax
            | Stage::Imports
            | Stage::Names
            | Stage::Lowering
            | Stage::Types
            | Stage::Lint
            | Stage::Clarinet
            | Stage::Check
            | Stage::Format
            | Stage::Import
            | Stage::Test => s.name(),
        };
        let stages: Vec<&str> = [
            Stage::Cli,
            Stage::Project,
            Stage::Syntax,
            Stage::Imports,
            Stage::Names,
            Stage::Lowering,
            Stage::Types,
            Stage::Lint,
            Stage::Clarinet,
            Stage::Check,
            Stage::Format,
            Stage::Import,
            Stage::Test,
        ]
        .into_iter()
        .map(stage)
        .collect();
        let listed = |value: &serde_json::Value| -> Vec<String> {
            (value.as_array().unwrap().iter())
                .map(|v| v.as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(
            listed(&defs["diagnostic"]["properties"]["origin"]["enum"]),
            stages
        );
        let codes = [
            ARITY,
            DEFAULT_FIELDS,
            TUPLE_FIELDS,
            FOLD_INITIAL,
            EMPTY_ELEMENT,
            PROPAGATION_ALWAYS_OK,
            "property",
            "invariant",
        ];
        assert_eq!(listed(&defs["error-code"]["enum"]), codes);
        assert_eq!(defs["schema"]["const"], SCHEMA);
    }

    #[test]
    fn positions_count_lines_and_characters_from_1_and_bytes_from_0() {
        let src = "ab\ncé\td\n";
        assert_eq!(
            Position::of(src, 0),
            Position {
                line: 1,
                column: 1,
                offset: 0
            }
        );
        // `é` is two bytes and one character.
        assert_eq!(
            Position::of(src, 6),
            Position {
                line: 2,
                column: 3,
                offset: 6
            }
        );
        assert_eq!(
            Position::of(src, 100),
            Position {
                line: 3,
                column: 1,
                offset: 9
            }
        );
        assert_eq!(Position::at_line(src, 2, 3).offset, 6);
        assert_eq!(Position::at_line(src, 2, 4).offset, 7);
        assert_eq!(Position::at_line(src, 9, 1).offset, 9);
        let range = Location::lines(Path::new("d.clar"), src, (2, 2), (2, 4));
        assert_eq!((range.start.offset, range.end.offset), (4, 7));
    }
    #[test]
    fn the_human_format_is_the_one_of_gcc() {
        let src = "contract A {\n\tx + 1\n}";
        let file = Path::new("A.luc");
        let plain = Diagnostic::at(
            file,
            src,
            (14, 15),
            Severity::Error,
            Stage::Syntax,
            "unknown",
        );
        assert_eq!(
            plain.human(),
            "A.luc:2:2: error: unknown\n 2 |  x + 1\n   |  ^"
        );
        let shown = Diagnostic::at(
            file,
            src,
            (14, 19),
            Severity::Warning("w"),
            Stage::Lint,
            "sum",
        );
        assert_eq!(
            shown.human(),
            "A.luc:2:2: warning[w]: sum\n 2 |  x + 1\n   |  ^^^^^"
        );
        // Over several lines: underlined to the end of the first; an empty range gets one caret.
        let long = Diagnostic::at(file, src, (14, 21), Severity::Error, Stage::Types, "m");
        assert!(long.human().ends_with("\n   |  ^^^^^"), "{}", long.human());
        let empty = Diagnostic::at(file, src, (16, 10), Severity::Error, Stage::Types, "m");
        assert!(empty.human().ends_with("\n   |    ^"), "{}", empty.human());
        assert_eq!(
            Stage::Cli.fail("no input file").to_string(),
            "lucidc: error: no input file"
        );
        assert_eq!(
            Failure(vec![plain, Diagnostic::error(Stage::Lint, "refused")]).to_string(),
            "A.luc:2:2: error: unknown\n 2 |  x + 1\n   |  ^\nlucidc: error: refused"
        );
    }
    #[test]
    fn a_diagnostic_is_one_line_of_json() {
        let src = "contract A {\n  \"é\\\"\" + 1\n}";
        let file = Path::new("dir/A \"b\".luc");
        let warning = Diagnostic::at(
            file,
            src,
            (15, 20),
            Severity::Warning("w-x"),
            Stage::Lint,
            "a `b`\n\"c\"",
        );
        let line = warning.json();
        assert!(!line.contains('\n'), "{line}");
        assert!(
            line.starts_with(
                "{\"schema\":1,\"type\":\"diagnostic\",\"severity\":\"warning\",\"name\":\"w-x\",\
                 \"code\":\"w-x\",\"url\":null,\"origin\":\"lint\",\"message\":"
            ),
            "{line}"
        );
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["message"], "a `b`\n\"c\"");
        assert_eq!(value["file"], "dir/A \"b\".luc");
        assert_eq!(
            value["range"]["start"],
            serde_json::json!({"line": 2, "column": 3, "offset": 15})
        );
        // `é` is one character and two bytes; the end is excluded.
        assert_eq!(
            value["range"]["end"],
            serde_json::json!({"line": 2, "column": 7, "offset": 20})
        );
        assert_eq!(value["suggestions"], serde_json::json!([]));
        assert_eq!(value["related"], serde_json::json!([]));
        assert_eq!(value["rendered"], warning.human());
        // A warning of the compiler: the address of its section.
        let known = Diagnostic::at(
            file,
            src,
            (15, 20),
            Severity::Warning("unwrap-panic"),
            Stage::Lint,
            "m",
        );
        let known: serde_json::Value = serde_json::from_str(&known.json()).unwrap();
        assert_eq!(
            known["url"],
            "https://bertho-zero.github.io/lucid/docs/warnings/#unwrap-panic"
        );
        // An error of names (v0.14): the name to write at its range, the declaration it names.
        let src = "contract A {\n    state total: uint = 0;\n    x = totl;\n}";
        let file = Path::new("A.luc");
        let mut named = Diagnostic::at(file, src, (48, 52), Severity::Error, Stage::Names, "m");
        named.replacement = Some("total".into());
        named.related.push((
            Location::new(file, src, 23, 28),
            "the state variable `total` is declared here".into(),
        ));
        let value: serde_json::Value = serde_json::from_str(&named.json()).unwrap();
        assert_eq!(value["origin"], "names");
        let range = |line: usize, column: usize, offset: usize, length: usize| {
            serde_json::json!({
                "start": {"line": line, "column": column, "offset": offset},
                "end": {"line": line, "column": column + length, "offset": offset + length},
            })
        };
        assert_eq!(
            value["suggestions"],
            serde_json::json!([{"message": "write `total`", "range": range(3, 9, 48, 4), "replacement": "total", "exact": false}])
        );
        assert_eq!(
            value["related"],
            serde_json::json!([{"message": "the state variable `total` is declared here", "file": "A.luc", "range": range(2, 11, 23, 5)}])
        );
        assert_eq!(&src[48..52], "totl");
        assert_eq!(&src[23..28], "total");
        let error: serde_json::Value =
            serde_json::from_str(&Diagnostic::error(Stage::Cli, "no input file").json()).unwrap();
        assert_eq!(error["severity"], "error");
        assert_eq!(error["name"], serde_json::Value::Null);
        assert_eq!(error["code"], serde_json::Value::Null);
        assert_eq!(error["origin"], "cli");
        assert_eq!(error["file"], serde_json::Value::Null);
        assert_eq!(error["range"], serde_json::Value::Null);
        assert_eq!(error["rendered"], "lucidc: error: no input file");
        // An error that has a code (v0.20): `code`, and no name.
        let coded = Diagnostic {
            code: Some(ARITY),
            ..Diagnostic::error(Stage::Types, "`g` expects 1 argument, found 2")
        };
        let value: serde_json::Value = serde_json::from_str(&coded.json()).unwrap();
        assert_eq!(value["name"], serde_json::Value::Null);
        assert_eq!(value["code"], "arity");
        assert_eq!(
            value["rendered"],
            "lucidc: error: `g` expects 1 argument, found 2"
        );
        assert_eq!(Format::parse("json"), Ok(Format::Json));
        assert!(Format::parse("github")
            .unwrap_err()
            .contains("`human` or `json`"));
    }
    #[test]
    fn each_stage_has_its_own_name_and_a_lint_of_clarinet_is_of_clarinet() {
        let stages = [
            Stage::Cli,
            Stage::Project,
            Stage::Syntax,
            Stage::Imports,
            Stage::Names,
            Stage::Lowering,
            Stage::Types,
            Stage::Lint,
            Stage::Clarinet,
            Stage::Check,
            Stage::Format,
            Stage::Import,
        ];
        let names: Vec<&str> = stages.iter().map(|s| s.name()).collect();
        assert_eq!(
            names,
            [
                "cli", "project", "syntax", "imports", "names", "lowering", "types", "lint",
                "clarinet", "check", "format", "import"
            ]
        );
        assert_eq!(Stage::of_warning("unwrap-panic"), Stage::Lint);
        assert_eq!(Stage::of_warning("doc-errors"), Stage::Lint);
        assert_eq!(Stage::of_warning("clarinet:noop"), Stage::Clarinet);
        let failure = Stage::Project.fail("lucid.json: invalid");
        assert_eq!(failure.0[0].origin, Stage::Project);
        assert_eq!(failure.0[0].severity, Severity::Error);
    }
}
