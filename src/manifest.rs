// The manifest of a project, `lucid.json`: its parsing, the pin of the compiler, the setup of a
// build, checked in the order of `lucidc build`, and the reading of its contracts through the
// `Sources` of `modules`, the only files it reads. Out of project.rs and of the feature `cli` since
// v0.16 (step 16a), so that the playground builds a project as `lucidc build` does, its files
// given as `Sources`. Its errors stand at their place in its text since step 16b-1, in the
// command line, the language server and the playground alike.
use crate::diagnostics::{Diagnostic, Severity, Stage};
use crate::{clarity_version, names, Failure, Parsed};
use serde::Deserialize;
use serde_json::error::Category;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    // The address of the JSON Schema of the manifest (schemas/lucid.schema.json), which an editor
    // reads to complete and check it; the build ignores it.
    #[serde(default, rename = "$schema")]
    _schema: Option<String>,
    #[serde(default = "default_epoch")]
    epoch: String,
    pub contracts: Vec<Entry>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
    // Warnings stop the build, as with `--deny-warnings`.
    #[serde(default)]
    deny_warnings: bool,
    // Warnings silenced in every contract of the project, as `@allow(…)` before each
    // `contract`: `deny_warnings` does not stop the build on them.
    #[serde(default)]
    allow: Vec<String>,
    // The folder, relative to the manifest, where `lucidc build` writes each contract as
    // `<name>.clar`, the files to publish, and that `lucidc build --check` compares (v0.13).
    #[serde(default)]
    out_dir: Option<PathBuf>,
    // The exact version of the compiler that builds the project (v0.13): any other one refuses
    // the manifest, so that the published Clarity can be rebuilt byte for byte.
    #[serde(default)]
    pub lucidc: Option<String>,
    // What the published Clarity holds of the doc comments (v0.13): `none` (the default),
    // `summary` or `full`.
    #[serde(default)]
    doc_comments: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    name: String,
    pub source: PathBuf,
    // The test files of the contract (v0.20): properties and invariants written in Lucid, which
    // its simnet copy holds, never its published Clarity.
    #[serde(default)]
    pub tests: Vec<PathBuf>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency {
    name: String,
    // None for a contract recorded as not deployed.
    #[serde(default)]
    source: Option<PathBuf>,
    // The block that published it, written by `lucidc deps add` (v0.15): its provenance, which
    // `lucidc deps check` compares with the node, and the order of the publishes in the chain of
    // the build's check (v0.18, validate.rs).
    #[serde(default)]
    publish_height: Option<u64>,
    // `false`: a contract that a dependency names as a value and that the node did not have,
    // recorded by `lucidc deps add` (v0.17), `{ "name": "SP….dex", "deployed": false }`. The
    // build does not give it to Clarinet, which needs only the contracts that a source calls.
    #[serde(default)]
    deployed: Option<bool>,
}
fn default_epoch() -> String {
    crate::EPOCH.into()
}

// The keys are written in snake_case, as in Clarinet.toml and the `.json` beside a
// dependency. `denyWarnings`, the spelling until 0.10, gets its own message rather than
// serde's `unknown field`.
pub fn parse_manifest(text: &str) -> Result<Manifest, Refusal> {
    let legacy = serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|value| value.get("denyWarnings").is_some());
    if legacy {
        return Err(Refusal {
            message: "`denyWarnings` is written `deny_warnings` since 0.11".into(),
            range: find(text, &[key("denyWarnings")], Part::Key),
        });
    }
    serde_json::from_str(text).map_err(|e| Refusal::json(text, &e))
}
// The manifest `path`, whose text is `text`, read and its pin checked (`format`: for
// `lucidc fmt`), before anything else: another compiler would not give the published Clarity.
pub fn checked(path: &Path, text: &str, format: bool) -> Result<Manifest, Failure> {
    let manifest = parse_manifest(text).map_err(|r| r.at(path, text))?;
    if let Some(version) = &manifest.lucidc {
        pinned(version, format).map_err(|e| value_error(path, text, &[key("lucidc")], e))?;
    }
    Ok(manifest)
}

// Why a manifest is refused: the message, and the range of its text that it is about, when one
// is found (v0.16, step 16b-1).
#[derive(Debug, PartialEq)]
pub struct Refusal {
    pub message: String,
    pub range: Option<(usize, usize)>,
}
impl Refusal {
    // An error of serde_json on the JSON `text`: its message without the line and the column
    // that it ends with, which its range gives; its message whole when no range is found.
    pub fn json(text: &str, e: &serde_json::Error) -> Self {
        let whole = e.to_string();
        let range = json_range(text, e);
        let message = match range {
            Some(_) => whole
                .strip_suffix(&format!(" at line {} column {}", e.line(), e.column()))
                .unwrap_or(&whole)
                .to_owned(),
            None => whole,
        };
        Self { message, range }
    }
    // The error of the manifest `path`, whose text is `text`: at its range, as an error of a
    // source; without one, an error without a position, its message after the path.
    pub fn at(self, path: &Path, text: &str) -> Failure {
        self.diagnostic(path, text).into()
    }
    fn diagnostic(self, path: &Path, text: &str) -> Diagnostic {
        match self.range {
            Some(range) => Diagnostic::at(
                path,
                text,
                range,
                Severity::Error,
                Stage::Project,
                self.message,
            ),
            None => Diagnostic::error(
                Stage::Project,
                format!("{}: {}", path.display(), self.message),
            ),
        }
    }
}

// Where the errors of a manifest are (v0.16, step 16b-1). serde_json gives the line and the
// column of an error that it finds, the last byte that it read, but no range; and an error
// found once the manifest is read, a source missing or a name given twice, is about an entry
// that serde_json no longer knows. Both are found again in the text: its keys and values are
// walked as JSON, each with its path from the root, up to what is looked for. serde_json gives
// no spans (its `RawValue` gives the text of a value, not of its key, and only under a feature
// this crate does not build), and the walk runs only for an error.
type Range = (usize, usize);
// A step of a path from the root of a JSON text: a key of an object, an index of an array.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Key(String),
    Index(usize),
}
pub fn key(name: &str) -> Step {
    Step::Key(name.to_owned())
}
// An error of the manifest `path`, whose text is `text`, about the value at the path `at`.
pub fn value_error(path: &Path, text: &str, at: &[Step], message: String) -> Failure {
    value_refusal(text, at, message).at(path, text)
}
// The refusal of a manifest whose text is `text`, about the value at the path `at`.
pub fn value_refusal(text: &str, at: &[Step], message: String) -> Refusal {
    let range = find(text, at, Part::Value);
    Refusal { message, range }
}
// What a path names: the key of a member, or its value.
#[derive(Clone, Copy)]
enum Part {
    Key,
    Value,
}
// A value of a JSON text: its path, the range of its key in an object, and its own range.
struct Place {
    path: Vec<Step>,
    key: Option<Range>,
    value: Range,
}
// Each value of the JSON `text`, in the order where each one ends, up to the first byte that
// is not JSON, where the values still open are not given; nothing deeper than 128 levels, the
// limit of serde_json.
fn places(text: &str) -> Vec<Place> {
    let mut out = vec![];
    walk(text, blank(text, 0), &mut vec![], None, &mut out);
    out
}
// `at` past the blanks of JSON.
fn blank(text: &str, at: usize) -> usize {
    let rest = &text[at..];
    at + rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len()
}
// The value that starts at `start`, after its key `key` in an object, and the values it holds:
// where it ends.
fn walk(
    text: &str,
    start: usize,
    path: &mut Vec<Step>,
    key: Option<Range>,
    out: &mut Vec<Place>,
) -> Option<usize> {
    let bytes = text.as_bytes();
    let end = match *bytes.get(start)? {
        b'"' => string(bytes, start)?,
        open @ (b'{' | b'[') if path.len() < 128 => {
            let close = if open == b'{' { b'}' } else { b']' };
            let mut at = blank(text, start + 1);
            let mut index = 0;
            if bytes.get(at) != Some(&close) {
                loop {
                    let (step, member, from) = if open == b'{' {
                        let end = string(bytes, at)?;
                        let name = serde_json::from_str(&text[at..end]).ok()?;
                        let colon = blank(text, end);
                        (bytes.get(colon) == Some(&b':')).then_some(())?;
                        (Step::Key(name), Some((at, end)), blank(text, colon + 1))
                    } else {
                        (Step::Index(index), None, at)
                    };
                    path.push(step);
                    let end = walk(text, from, path, member, out);
                    path.pop();
                    at = blank(text, end?);
                    index += 1;
                    match *bytes.get(at)? {
                        b',' => at = blank(text, at + 1),
                        b if b == close => break,
                        _ => return None,
                    }
                }
            }
            at + 1
        }
        b'{' | b'[' => return None,
        _ => {
            let length = bytes[start..]
                .iter()
                .position(|b| b",:[]{}\" \t\n\r".contains(b))
                .unwrap_or(bytes.len() - start);
            (length > 0).then_some(start + length)?
        }
    };
    out.push(Place {
        path: path.clone(),
        key,
        value: (start, end),
    });
    Some(end)
}
// The end of the string that starts at `start`, past its closing quote.
fn string(bytes: &[u8], start: usize) -> Option<usize> {
    (bytes.get(start) == Some(&b'"')).then_some(())?;
    let mut at = start + 1;
    loop {
        match *bytes.get(at)? {
            b'\\' => at += 2,
            b'"' => return Some(at + 1),
            _ => at += 1,
        }
    }
}
// The range of the key or of the value that `path` names in the JSON `text`.
fn find(text: &str, path: &[Step], part: Part) -> Option<Range> {
    let place = places(text).into_iter().find(|p| p.path == path)?;
    match part {
        Part::Key => place.key,
        Part::Value => Some(place.value),
    }
}
// The range of an error of serde_json in `text`. Its line and its column, in bytes, give the
// byte after the last one that it read: an error of syntax is about that last character, one
// of an early end at the end of the text; an error of the data is about the key or the value
// that ends there (a key unknown or given twice, a value of the wrong type, an object that lacks
// a key), or about the object or the list that starts there, which serde_json saw without
// reading it (a list where an object is expected).
fn json_range(text: &str, e: &serde_json::Error) -> Option<Range> {
    let line: usize = text
        .split_inclusive('\n')
        .take(e.line().checked_sub(1)?)
        .map(str::len)
        .sum();
    let mut at = (line + e.column()).min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    match e.classify() {
        Category::Eof => Some((text.len(), text.len())),
        Category::Syntax | Category::Io => {
            let (last, c) = text[..at].char_indices().next_back()?;
            Some((last, last + c.len_utf8()))
        }
        Category::Data => {
            let end = text[..at].trim_end_matches([' ', '\t', '\n', '\r']).len();
            let places = places(text);
            let ending = places
                .iter()
                .flat_map(|p| p.key.into_iter().chain([p.value]))
                .find(|range| range.1 == end);
            ending.or_else(|| places.iter().map(|p| p.value).find(|range| range.0 == at))
        }
    }
}

// The edits of a manifest's text that keep its layout (v0.15 for `lucidc deps add`; v0.16, step
// 16b-2, for the playground's files): an entry added to a list, a value set, an entry or a key
// removed. The rest of the text is kept byte for byte, and each result is read again: an edit
// that does not give the manifest with this change, and nothing else, is refused.
//
// The manifest `text` with `entries` added to its list `list` (`contracts`, `dependencies`),
// written as its entries are: on their own lines at their indentation, or on the line of the
// list; the list added after the last key when there is none, its entries on their own lines
// when the keys are.
pub fn with_entries(text: &str, list: &str, entries: &[String]) -> Result<String, String> {
    // The keys of the root object: where the last one starts, where the list `list` opens and
    // closes, where the value of the last key ends, and where the object closes.
    let bytes = text.as_bytes();
    let (mut depth, mut string, mut escaped) = (0usize, false, false);
    let mut quote = None;
    let mut last_key = None;
    let mut pending = None;
    let mut found: Option<(usize, usize, Option<usize>)> = None;
    let mut value_end = None;
    let mut root_end = None;
    for (i, &b) in bytes.iter().enumerate() {
        if string {
            match b {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => {
                    string = false;
                    if let Some(start) = quote.take() {
                        if text[i + 1..].trim_start().starts_with(':') {
                            last_key = Some(start);
                            pending = (&text[start + 1..i] == list).then_some(start);
                        } else {
                            value_end = Some(i);
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => {
                string = true;
                if depth == 1 {
                    quote = Some(i);
                    pending = None;
                }
            }
            b'[' | b'{' => {
                if depth == 1 {
                    if let (b'[', Some(start)) = (b, pending) {
                        found = Some((start, i, None));
                    }
                    pending = None;
                }
                depth += 1;
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                match depth {
                    0 => {
                        root_end = Some(i);
                        break;
                    }
                    1 => {
                        value_end = Some(i);
                        if let Some((start, open, None)) = found {
                            found = Some((start, open, Some(i)));
                        }
                    }
                    _ => {}
                }
            }
            b',' | b':' => {}
            _ if depth == 1 && !b.is_ascii_whitespace() => {
                value_end = Some(i);
                pending = None;
            }
            _ => {}
        }
    }
    root_end.ok_or("its root is not an object")?;
    // The spaces before `at` on its line, when nothing else is before it.
    let indent_of = |at: usize| -> Option<&str> {
        let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
        let prefix = &text[line..at];
        prefix.trim().is_empty().then_some(prefix)
    };
    let lines = |indent: &str| -> String {
        entries
            .iter()
            .map(|entry| format!("\n{indent}{entry}"))
            .collect::<Vec<_>>()
            .join(",")
    };
    let out = match found {
        Some((_, open, Some(close))) if !text[open + 1..close].trim().is_empty() => {
            let inside = &text[open + 1..close];
            let first = open + 1 + (inside.len() - inside.trim_start().len());
            let last = text[..close].trim_end().len();
            let added = match indent_of(first) {
                Some(indent) => format!(",{}", lines(indent).trim_start_matches(',')),
                None => format!(", {}", entries.join(", ")),
            };
            format!("{}{added}{}", &text[..last], &text[last..])
        }
        Some((start, open, Some(close))) => {
            let added = match indent_of(start) {
                Some(indent) => format!("{}\n{indent}", lines(&format!("{indent}  "))),
                None => format!(" {} ", entries.join(", ")),
            };
            format!("{}{added}{}", &text[..open + 1], &text[close..])
        }
        Some((_, _, None)) => return Err(format!("its `{list}` is not closed")),
        None => {
            let end = value_end.ok_or("it has no key")? + 1;
            let added = match last_key.and_then(indent_of) {
                Some(indent) => format!(
                    ",\n{indent}\"{list}\": [{}\n{indent}]",
                    lines(&format!("{indent}  "))
                ),
                None => format!(", \"{list}\": [ {} ]", entries.join(", ")),
            };
            format!("{}{added}{}", &text[..end], &text[end..])
        }
    };
    // The manifest with these entries, and nothing else changed.
    let mut expected: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let added = entries
        .iter()
        .map(|e| serde_json::from_str::<Value>(e).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    match expected.get_mut(list) {
        Some(Value::Array(values)) => values.extend(added),
        _ => expected[list] = Value::Array(added),
    }
    read_again(&out, &expected)
}

// The manifest `text` with the value at `path` set to `value`, written on one line; a key that
// the root object lacks (`lucidc`, for the pin) is added before its first key, on its own line
// when the keys are; a key that an entry lacks (the `publish_height` of a dependency fetched by
// the playground, v0.16, step 16b-3) after its last one, on the line of its keys or on its own.
pub fn with_value(text: &str, path: &[Step], value: &Value) -> Result<String, String> {
    let mut expected: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let written = value.to_string();
    let places = places(text);
    let out = match places.iter().find(|p| p.path == path) {
        Some(place) => {
            let (start, end) = place.value;
            format!("{}{written}{}", &text[..start], &text[end..])
        }
        None if path.len() > 1 => {
            let Some((Step::Key(name), parent)) = path.split_last() else {
                return Err("it has no such value".into());
            };
            if !value_at(&mut expected.clone(), parent).is_some_and(|v| v.is_object()) {
                return Err("it has no such value".into());
            }
            let member = format!("{}: {written}", Value::from(name.as_str()));
            let object = places
                .iter()
                .find(|p| p.path == parent)
                .map(|p| p.value)
                .ok_or("it has no such value")?;
            let last = places
                .iter()
                .filter(|p| p.path.len() == path.len() && p.path.starts_with(parent))
                .max_by_key(|p| p.value.1);
            match last.and_then(|p| Some((p.key?.0, p.value.1))) {
                Some((key, end)) => {
                    let line = text[..key].rfind('\n').map_or(0, |n| n + 1);
                    let indent = &text[line..key];
                    let gap = if line > object.0 && indent.trim().is_empty() {
                        format!(",\n{indent}")
                    } else {
                        ", ".into()
                    };
                    format!("{}{gap}{member}{}", &text[..end], &text[end..])
                }
                None => format!("{}{member}{}", &text[..object.0 + 1], &text[object.0 + 1..]),
            }
        }
        None => {
            let ([Step::Key(name)], Value::Object(_)) = (path, &expected) else {
                return Err("it has no such value".into());
            };
            let member = format!("{}: {written}", Value::from(name.as_str()));
            let open = places
                .iter()
                .find(|p| p.path.is_empty())
                .map(|p| p.value.0 + 1)
                .ok_or("its root is not an object")?;
            let first = places
                .iter()
                .filter(|p| p.path.len() == 1)
                .filter_map(|p| p.key)
                .map(|(start, _)| start)
                .min();
            match first {
                Some(at) => {
                    let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
                    let indent = &text[line..at];
                    let gap = if line >= open && indent.trim().is_empty() {
                        format!(",\n{indent}")
                    } else {
                        ", ".into()
                    };
                    format!("{}{member}{gap}{}", &text[..at], &text[at..])
                }
                None => format!("{}{member}{}", &text[..open], &text[open..]),
            }
        }
    };
    let target = match path.split_last() {
        Some((Step::Key(name), parent)) => value_at(&mut expected, parent)
            .and_then(Value::as_object_mut)
            .map(|object| object.entry(name.clone()).or_insert(Value::Null)),
        _ => value_at(&mut expected, path),
    };
    *target.ok_or("it has no such value")? = value.clone();
    read_again(&out, &expected)
}

// The manifest `text` without the entry at `path`, an index in a list, or without the key at
// `path` and its value (the `deny_warnings` that the playground leaves out of the manifests of
// `lucidc new`, v0.16): the entries or the keys after it keep their place, and the last one its
// separator.
pub fn without(text: &str, path: &[Step]) -> Result<String, String> {
    let Some((step, parent)) = path.split_last() else {
        return Err("it has no such entry".into());
    };
    let mut expected: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let places = places(text);
    // The entries of the list or the keys of the object, each from its start, its key for a key,
    // to the end of its value: in the order of the text, as `places` gives the values in the
    // order where each one ends.
    let members: Vec<(&Step, Range)> = places
        .iter()
        .filter(|p| p.path.len() == path.len() && p.path.starts_with(parent))
        .map(|p| {
            let start = p.key.map_or(p.value.0, |(start, _)| start);
            (&p.path[parent.len()], (start, p.value.1))
        })
        .collect();
    let whole = places
        .iter()
        .find(|p| p.path == parent)
        .map(|p| p.value)
        .ok_or("it has no such list")?;
    let at = members
        .iter()
        .position(|(s, _)| *s == step)
        .ok_or("it has no such entry")?;
    let this = members[at].1;
    let previous = at.checked_sub(1).map(|i| members[i].1);
    let out = match (previous, members.get(at + 1).map(|(_, range)| *range)) {
        (_, Some(next)) => format!("{}{}", &text[..this.0], &text[next.0..]),
        (Some(previous), None) => format!("{}{}", &text[..previous.1], &text[this.1..]),
        (None, None) => format!("{}{}", &text[..whole.0 + 1], &text[whole.1 - 1..]),
    };
    match (step, value_at(&mut expected, parent)) {
        (Step::Index(index), Some(Value::Array(values))) if *index < values.len() => {
            values.remove(*index);
            read_again(&out, &expected)
        }
        // A key is put back into what `out` reads as, rather than removed from what `text` reads
        // as: the same check, without the code of a removal from a map, 3.8 kB of the module of
        // the playground.
        (Step::Key(name), Some(Value::Object(keys))) => {
            let value = keys.get(name).cloned().ok_or("it has no such entry")?;
            let mut written: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
            let back = value_at(&mut written, parent)
                .and_then(Value::as_object_mut)
                .map(|keys| keys.insert(name.clone(), value));
            if back != Some(None) || written != expected {
                return Err("it could not be edited in place".into());
            }
            Ok(out)
        }
        _ => Err("it has no such entry".into()),
    }
}

// An entry of a list of the manifest, on one line, as `lucidc new` and `lucidc deps add` write
// them, `name` and `source` first: `{ "name": "vault", "source": "src/Vault.luc" }`,
// `{ "name": "SP….token", "source": "deps/SP….token.clar", "publish_height": 7 }`.
pub fn entry_text(entry: &serde_json::Map<String, Value>) -> String {
    if entry.is_empty() {
        return "{}".into();
    }
    let first = ["name", "source"];
    let members: Vec<String> = first
        .iter()
        .filter_map(|k| entry.get_key_value(*k))
        .chain(entry.iter().filter(|(k, _)| !first.contains(&k.as_str())))
        .map(|(k, v)| format!("{}: {v}", Value::from(k.as_str())))
        .collect();
    format!("{{ {} }}", members.join(", "))
}
// The value at `path` in `value`.
fn value_at<'a>(value: &'a mut Value, path: &[Step]) -> Option<&'a mut Value> {
    path.iter().try_fold(value, |value, step| match step {
        Step::Key(name) => value.get_mut(name.as_str()),
        Step::Index(i) => value.get_mut(*i),
    })
}
// `out`, an edit of a manifest, if it reads as `expected`.
fn read_again(out: &str, expected: &Value) -> Result<String, String> {
    let written: Value = serde_json::from_str(out).map_err(|e| e.to_string())?;
    if written != *expected {
        return Err("it could not be edited in place".into());
    }
    Ok(out.to_owned())
}

// The version of this compiler, as `lucidc --version` prints it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
// The .gitignore of a project, which `lucidc new` and `lucidc import` write beside the manifest:
// the generations of `lucidc build`.
pub const IGNORED: &str = "build/\n";
// The `lucidc` field of a manifest: an exact version, `MAJOR.MINOR.PATCH` with an optional
// pre-release (`0.24.0-dev`, a build between two releases), which must be this one.
// `format`: for `lucidc fmt`, whose layout may change between versions as the Clarity may.
pub fn pinned(version: &str, format: bool) -> Result<(), String> {
    let (core, pre) = version.split_once('-').unwrap_or((version, ""));
    let numbers: Vec<&str> = core.split('.').collect();
    let number = |n: &&str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let prerelease = version.contains('-').then(|| {
        !pre.is_empty()
            && pre
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    });
    if numbers.len() != 3 || !numbers.iter().all(number) || prerelease == Some(false) {
        return Err(format!(
            "`lucidc` is the exact version of the compiler that builds the project, such as \
             \"{VERSION}\", not `{version}`"
        ));
    }
    if version != VERSION && format {
        return Err(format!(
            "this project pins lucidc {version}, and this is lucidc {VERSION}: another version \
             may lay out its sources otherwise. Format them with lucidc {version}, or change the \
             pin and review the differences with `lucidc fmt --check`"
        ));
    }
    if version != VERSION {
        return Err(format!(
            "this project pins lucidc {version}, and this is lucidc {VERSION}: another version \
             may produce other Clarity. Build it with lucidc {version}, or change the pin and \
             review the differences with `lucidc build --check`"
        ));
    }
    Ok(())
}

// What a manifest sets for a build (v0.14: read by `lucidc build`, `lucidc check` and the language
// server): its contracts and their deployment names, its Clarity dependencies, its target, and
// what the contracts are compiled with.
pub struct Setup {
    pub contracts: Vec<(String, PathBuf)>,
    // The test files of each contract, in the order of `contracts` (v0.20): each path, and how a
    // failure names it, relative to the manifest with `/` between its folders.
    pub tests: Vec<Vec<(PathBuf, String)>>,
    pub deps: Vec<(String, PathBuf)>,
    // The height that published each dependency, when the manifest records it.
    pub heights: BTreeMap<String, u64>,
    pub epoch: String,
    pub version: u8,
    pub emission: crate::docs::Mode,
    pub allow: Vec<String>,
    pub deny_warnings: bool,
    pub out_dir: Option<PathBuf>,
    pub pinned: bool,
    // The manifest and its text, where the errors of its entries stand (v0.16, step 16b-1).
    file: PathBuf,
    text: String,
}
impl Setup {
    // An error about the entry `index` of `list` (`contracts` or `dependencies`), at the value
    // of its `field` in the manifest.
    pub fn entry_error(
        &self,
        list: &str,
        index: usize,
        field: &str,
        message: String,
    ) -> Diagnostic {
        let range = find(
            &self.text,
            &[key(list), Step::Index(index), key(field)],
            Part::Value,
        );
        Refusal { message, range }.diagnostic(&self.file, &self.text)
    }
}
// The setup of the manifest `path`, canonical, whose text is `text`, checked as `lucidc build`
// checks it, in this order: its JSON, the pin of the compiler, `out_dir` for `--check`, its
// contracts, its `allow`, `doc_comments`, the target (`--epoch` on the command line,
// `override_epoch`), and its dependencies. Each error of the manifest stands at the key or the
// value that it is about, but that of `--check`, about a key that the manifest lacks.
pub fn setup(
    path: &Path,
    text: &str,
    override_epoch: Option<String>,
    check: bool,
) -> Result<Setup, Failure> {
    let refused = |at: &[Step], message: String| value_error(path, text, at, message);
    let root = path
        .parent()
        .ok_or_else(|| Stage::Project.fail("directory of the manifest not found"))?;
    let manifest = checked(path, text, false)?;
    let out_dir = manifest.out_dir.as_ref().map(|dir| root.join(dir));
    if check && out_dir.is_none() {
        return Err(Stage::Project.fail(format!(
            "{}: `--check` compares the Clarity with the files of `out_dir`, which this manifest \
             does not set; add `\"out_dir\": \"contracts\"`, for example, and run `lucidc build`",
            path.display()
        )));
    }
    if manifest.contracts.is_empty() {
        return Err(refused(
            &[key("contracts")],
            "the project must declare at least one contract".into(),
        ));
    }
    for (i, name) in manifest.allow.iter().enumerate() {
        known_warning(name).map_err(|e| refused(&[key("allow"), Step::Index(i)], e))?;
    }
    // A test file belongs to one contract, and is no contract.
    let sources: Vec<PathBuf> = (manifest.contracts.iter())
        .map(|c| lexical(&root.join(&c.source)))
        .collect();
    let mut seen: Vec<PathBuf> = vec![];
    for (i, c) in manifest.contracts.iter().enumerate() {
        for (j, test) in c.tests.iter().enumerate() {
            let at = [
                key("contracts"),
                Step::Index(i),
                key("tests"),
                Step::Index(j),
            ];
            let path = lexical(&root.join(test));
            if sources.contains(&path) {
                return Err(refused(
                    &at,
                    format!(
                        "{} is a contract of the project: a test file holds `test Contract {{ \
                         … }}`",
                        test.display()
                    ),
                ));
            }
            if seen.contains(&path) {
                return Err(refused(
                    &at,
                    format!("{} is already a test file of the project", test.display()),
                ));
            }
            seen.push(path);
        }
    }
    let emission = match manifest.doc_comments.as_deref() {
        None => crate::docs::Mode::None,
        Some(mode) => crate::docs::Mode::parse(mode).ok_or_else(|| {
            refused(
                &[key("doc_comments")],
                format!(
                    "`doc_comments` is \"none\" (the default), \"summary\" or \"full\", not \
                     `{mode}`"
                ),
            )
        })?,
    };
    // `--epoch` is given on the command line, `epoch` in the manifest.
    let version = match override_epoch.as_deref() {
        Some(epoch) => clarity_version(epoch).map_err(|e| Stage::Cli.fail(e))?,
        None => clarity_version(&manifest.epoch).map_err(|e| refused(&[key("epoch")], e))?,
    };
    let epoch = override_epoch.unwrap_or(manifest.epoch);
    for (i, d) in manifest.dependencies.iter().enumerate() {
        let at = |field: &str| [key("dependencies"), Step::Index(i), key(field)];
        let name = &d.name;
        match (d.deployed, &d.source) {
            (Some(true), _) => {
                return Err(refused(
                    &at("deployed"),
                    "`deployed` is written only `false`, for a contract that a dependency \
                     names and that is not deployed; a deployed dependency has a `source`"
                        .into(),
                ))
            }
            (Some(false), _) if !names::contract_id(name) => {
                return Err(refused(
                    &at("name"),
                    format!(
                        "`{name}` is recorded as not deployed: only a contract of an address, \
                         ADDRESS.name, is"
                    ),
                ))
            }
            (Some(false), _) if d.publish_height.is_some() => {
                return Err(refused(
                    &at("publish_height"),
                    format!("`{name}` is recorded as not deployed: no height published it"),
                ))
            }
            (Some(false), Some(_)) => {
                return Err(refused(
                    &at("source"),
                    format!("`{name}` is recorded as not deployed: it has no `source`"),
                ))
            }
            (None, None) => {
                return Err(refused(
                    &[key("dependencies"), Step::Index(i)],
                    format!("the dependency `{name}` has no `source`"),
                ))
            }
            (None, Some(source)) if source.extension().is_some_and(|e| e == "luc") => {
                return Err(refused(
                    &at("source"),
                    format!(
                        "the dependency `{name}` is a Lucid source, {}: a contract written in \
                         Lucid is declared in `contracts`, which compiles it with the project; \
                         `dependencies` gives Clarity sources",
                        source.display()
                    ),
                ));
            }
            _ => {}
        }
    }
    Ok(Setup {
        tests: (manifest.contracts.iter())
            .map(|c| {
                let shown = |test: &Path| {
                    let parts: Vec<String> = (test.components())
                        .filter(|p| !matches!(p, std::path::Component::CurDir))
                        .map(|p| p.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    parts.join("/")
                };
                (c.tests.iter())
                    .map(|test| (root.join(test), shown(test)))
                    .collect()
            })
            .collect(),
        contracts: manifest
            .contracts
            .into_iter()
            .map(|c| (c.name, root.join(c.source)))
            .collect(),
        heights: (manifest.dependencies.iter())
            .filter_map(|d| Some((d.name.clone(), d.publish_height?)))
            .collect(),
        // A contract recorded as not deployed is no dependency of the build (v0.17).
        deps: manifest
            .dependencies
            .into_iter()
            .filter_map(|d| Some((d.name, root.join(d.source?))))
            .collect(),
        epoch,
        version,
        emission,
        allow: manifest.allow,
        deny_warnings: manifest.deny_warnings,
        out_dir,
        pinned: manifest.lucidc.is_some(),
        file: path.to_owned(),
        text: text.to_owned(),
    })
}

// The contracts of a setup read through `modules`, each one even when another fails (v0.14),
// with what the manifest sets for each: the doc comments it publishes, the warnings it allows.
// A source that cannot be read, the only error of the stage of the manifest that `Parsed::load`
// gives, stands at its `source` in the manifest (v0.16).
pub fn read(setup: &Setup, modules: &mut crate::modules::Modules) -> Vec<Result<Parsed, Failure>> {
    modules.allow = setup.allow.clone();
    modules.emission = setup.emission;
    // What a module that imports a contract or a trait is checked against (v0.23, step 23k).
    modules.contracts = setup
        .contracts
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    modules.dependencies = setup.deps.clone();
    setup
        .contracts
        .iter()
        .enumerate()
        .map(|(i, (name, source))| {
            let unread = |d: Diagnostic| match d.location {
                None if d.origin == Stage::Project => {
                    setup.entry_error("contracts", i, "source", d.message)
                }
                _ => d,
            };
            let mut p =
                Parsed::load(source.clone(), Some(name.clone()), modules, Stage::Project)
                    .map_err(|Failure(found)| Failure(found.into_iter().map(unread).collect()))?;
            p.entry = Some(i);
            p.module.emission = setup.emission;
            // Never reported by `unused-allow`: a setting of the whole project.
            let allowed = || {
                setup
                    .allow
                    .iter()
                    .map(|name| crate::ast::Allow::implied(name))
            };
            p.module.allow.extend(allowed());
            // Its test files (v0.20), each read, then merged with it.
            let tests = setup.tests.get(i).map_or(&[][..], Vec::as_slice);
            if !tests.is_empty() {
                let mut files = vec![];
                for (j, (path, shown)) in tests.iter().enumerate() {
                    let text = modules.sources.read(path).map_err(|e| {
                        let at = [
                            key("contracts"),
                            Step::Index(i),
                            key("tests"),
                            Step::Index(j),
                        ];
                        let range = find(&setup.text, &at, Part::Value);
                        let message = format!("{}: {e}", path.display());
                        Refusal { message, range }.diagnostic(&setup.file, &setup.text)
                    })?;
                    files.push((path.clone(), shown.clone(), text));
                }
                let mut tested = modules.tested(&p.path, &p.source, &files)?;
                tested.emission = setup.emission;
                tested.allow.extend(allowed());
                p.tested = Some(tested);
            }
            Ok(p)
        })
        .collect()
}

// A path without its `.` and with each `..` applied, to compare two paths of the manifest
// whether or not they exist.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}
// A name of `allow` in the manifest: the stable name of a warning or of a relayed lint of
// Clarinet, as in `@allow(…)`.
fn known_warning(name: &str) -> Result<(), String> {
    crate::lint::known(name, "`allow`", true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint::WARNINGS;

    #[test]
    fn the_manifest_allows_known_warnings_only() {
        for (name, _) in WARNINGS {
            assert_eq!(known_warning(name), Ok(()), "{name}");
        }
        let close = known_warning("unwrap_panic").unwrap_err();
        assert!(
            close.starts_with(
                "unknown warning `unwrap_panic` in `allow`; close name: unwrap-panic; \
                 warnings: unwrap-panic, "
            ),
            "{close}"
        );
        let far = known_warning("everything").unwrap_err();
        assert!(far.contains("`allow`; warnings: "), "{far}");
        assert!(
            far.ends_with(
                "unchecked-insert, fold-order, unreadable-height, height-domain, deep-nesting, \
                 unused-import, unchecked-sender, unused-doc, doc-tag, doc-reference, \
                 doc-errors, xor-power, unused-allow"
            ),
            "{far}"
        );
        // Retired in 0.11: the names are written in snake_case, a capital is an error.
        let retired = known_warning("non-camel-case").unwrap_err();
        assert!(
            retired.starts_with(
                "unknown warning `non-camel-case` in `allow` (removed in 0.11: names are \
                 written in snake_case); warnings: unwrap-panic, "
            ),
            "{retired}"
        );
        let manifest = parse_manifest(r#"{"contracts": [], "allow": ["unwrap-panic"]}"#).unwrap();
        assert_eq!(manifest.allow, ["unwrap-panic"]);
        let manifest = parse_manifest(r#"{"contracts": []}"#).unwrap();
        assert!(manifest.allow.is_empty());
    }

    #[test]
    fn the_manifest_pins_the_compiler_and_names_out_dir() {
        let manifest =
            parse_manifest(r#"{"contracts": [], "out_dir": "contracts", "lucidc": "0.13.0"}"#)
                .unwrap();
        assert_eq!(manifest.out_dir, Some(PathBuf::from("contracts")));
        assert_eq!(manifest.lucidc.as_deref(), Some("0.13.0"));
        let manifest = parse_manifest(r#"{"contracts": []}"#).unwrap();
        assert_eq!((manifest.out_dir, manifest.lucidc), (None, None));
        // The version of this compiler, exactly; any other is refused, and so is a range.
        assert_eq!(pinned(VERSION, false), Ok(()));
        assert_eq!(pinned(VERSION, true), Ok(()));
        // The development build of a version is not that version.
        let others = [
            "0.12.0",
            "0.13.0",
            "0.13.0-dev",
            "0.13.1",
            "0.14.0",
            "0.14.0-dev",
            "0.14.1",
            "0.15.0",
            "0.15.0-dev",
            "0.15.1",
            "0.16.0",
            "0.16.0-dev",
            "0.16.1",
            "0.17.0",
            "0.17.0-dev",
            "0.17.1",
            "0.18.0",
            "0.18.0-dev",
            "0.18.1",
            "0.19.0",
            "0.19.0-dev",
            "0.19.1",
            "0.20.0",
            "0.20.0-dev",
            "0.20.1",
            "0.21.0",
            "0.21.0-dev",
            "0.21.1",
            "0.22.0",
            "0.22.0-dev",
            "0.22.1",
            "0.23.0-dev",
            "0.23.1",
            "0.24.0-dev",
            "1.0.0",
        ];
        for other in others.into_iter().filter(|v| *v != VERSION) {
            let refused = pinned(other, false).unwrap_err();
            assert!(
                refused.starts_with(&format!(
                    "this project pins lucidc {other}, and this is lucidc {VERSION}: "
                )),
                "{refused}"
            );
            assert!(refused.contains("`lucidc build --check`"), "{refused}");
            // `lucidc fmt` honours the pin too: its layout may change with the version.
            let refused = pinned(other, true).unwrap_err();
            assert!(refused.contains("`lucidc fmt --check`"), "{refused}");
        }
        for malformed in [
            "", "latest", "0.13", "^0.13.0", "~0.13.0", ">=0.13.0", "0.13.0-", "0.13.x", "v0.13.0",
            "0.13.0 ",
        ] {
            let refused = pinned(malformed, false).unwrap_err();
            assert!(
                refused.starts_with("`lucidc` is the exact version of the compiler"),
                "{malformed}: {refused}"
            );
        }
    }
    #[test]
    fn the_manifest_keys_are_snake_case() {
        let manifest = parse_manifest(r#"{"contracts": [], "deny_warnings": true}"#).unwrap();
        assert!(manifest.deny_warnings);
        assert!(
            !parse_manifest(r#"{"contracts": []}"#)
                .unwrap()
                .deny_warnings
        );
        // The spelling until 0.10 is refused with the new one, whatever its value, at the key.
        for old in [
            r#"{"contracts": [], "denyWarnings": true}"#,
            r#"{"contracts": [], "denyWarnings": false, "deny_warnings": true}"#,
            r#"{"denyWarnings": "yes"}"#,
        ] {
            let refused = parse_manifest(old).err().unwrap();
            assert_eq!(
                refused.message, "`denyWarnings` is written `deny_warnings` since 0.11",
                "{old}"
            );
            let (start, end) = refused.range.unwrap();
            assert_eq!(&old[start..end], "\"denyWarnings\"");
        }
        // Any other unknown key keeps serde's message, which lists the keys in snake_case.
        let other = parse_manifest(r#"{"contracts": [], "denywarnings": true}"#)
            .err()
            .unwrap()
            .message;
        assert!(other.starts_with("unknown field `denywarnings`"), "{other}");
        assert!(other.contains("`deny_warnings`"), "{other}");
        assert!(!other.contains("denyWarnings"), "{other}");
        // A malformed manifest keeps serde's message too.
        let broken = parse_manifest(r#"{"contracts": [] "denyWarnings": true}"#)
            .err()
            .unwrap()
            .message;
        assert_eq!(broken, "expected `,` or `}`");
    }

    // The JSON Schema of the manifest (schemas/lucid.schema.json) has the keys that the parser
    // takes, those of serde's message for an unknown key, refused alike, and the warnings that
    // `allow` takes; `$schema`, its address, is read and ignored.
    #[test]
    fn the_schema_of_the_manifest_has_its_keys() {
        let schema: Value =
            serde_json::from_str(include_str!("../schemas/lucid.schema.json")).unwrap();
        let keys = |at: &Value| -> Vec<String> {
            let mut keys: Vec<String> = at["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
            keys.sort();
            keys
        };
        let expected = |text: &str| -> Vec<String> {
            let message = parse_manifest(text).err().unwrap().message;
            let (_, list) = message.split_once("expected one of ").unwrap();
            let mut keys: Vec<String> = list
                .split(", ")
                .map(|k| k.trim_matches('`').into())
                .collect();
            keys.sort();
            keys
        };
        let defs = &schema["$defs"];
        for (at, text) in [
            (&schema, r#"{"contracts": [], "x": 1}"#),
            (&defs["contract"], r#"{"contracts": [{"x": 1}]}"#),
            (
                &defs["dependency"],
                r#"{"contracts": [], "dependencies": [{"x": 1}]}"#,
            ),
        ] {
            assert_eq!(keys(at), expected(text), "{text}");
            assert_eq!(at["additionalProperties"], false, "{text}");
        }
        let warnings: Vec<&str> = (defs["warning"]["enum"].as_array().unwrap().iter())
            .map(|w| w.as_str().unwrap())
            .collect();
        let known: Vec<&str> = (crate::lint::WARNINGS.iter().map(|w| w.0))
            .chain(crate::lint::RELAYED.iter().copied())
            .collect();
        assert_eq!(warnings, known);
        assert_eq!(schema["properties"]["epoch"]["const"], crate::EPOCH);
        let address = r#"{"$schema": "https://bertho-zero.github.io/lucid/schemas/lucid.schema.json", "contracts": []}"#;
        assert!(parse_manifest(address).is_ok());
    }

    // The first error of the project of the manifest `text`, built as the playground builds it
    // with the files `files` (manifest.rs, then `crate::compile`), Clarinet apart: its message,
    // and the text that it underlines in the manifest, `None` without a position. `check`: as
    // `lucidc build --check`; `epoch`: given on the command line.
    fn refused(text: &str, files: &[(&str, &str)], check: bool, epoch: Option<&str>) -> Refused {
        let folder = Path::new("/lucid-manifest-test");
        let path = folder.join("lucid.json");
        let mut modules = crate::modules::Modules::default();
        for (file, source) in files {
            modules.sources.open(&folder.join(file), *source);
        }
        let failure = (|| {
            let setup = setup(&path, text, epoch.map(str::to_owned), check)?;
            let parsed = crate::gathered(read(&setup, &mut modules))?;
            crate::compile(parsed, &setup.deps, 7, Some(&setup), &modules, usize::MAX)
        })()
        .err()
        .expect("refused");
        let first = &failure.0[0];
        let underlined = first.location.as_ref().map(|l| {
            assert_eq!(l.file, path);
            assert!(l.start.offset <= l.end.offset && l.end.offset <= text.len());
            (
                l.start.line,
                l.start.column,
                text[l.start.offset..l.end.offset].to_owned(),
            )
        });
        (first.origin, first.message.clone(), underlined)
    }
    type Refused = (Stage, String, Option<(usize, usize, String)>);

    // A contract recorded as not deployed (v0.17) is no dependency of the build: Clarinet is not
    // given it.
    #[test]
    fn a_contract_recorded_as_not_deployed_is_no_dependency_of_the_build() {
        let folder = Path::new("/lucid-manifest-test");
        let text = r#"{"contracts": [{"name": "alpha", "source": "A.luc"}], "dependencies": [
            {"name": "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.dex", "deployed": false},
            {"name": "dep", "source": "dep.clar"}]}"#;
        let built = setup(&folder.join("lucid.json"), text, None, false)
            .ok()
            .unwrap();
        assert_eq!(built.deps, [("dep".to_owned(), folder.join("dep.clar"))]);
    }
    // Each error of a manifest stands at the key or the value that it is about (v0.16, step
    // 16b-1), its line and its column counted as in a source: the errors of serde_json, of the
    // setup, a source that cannot be read, and a name refused by the analysis.
    #[test]
    fn each_error_of_a_manifest_stands_at_its_place() {
        const A: &str =
            "contract Alpha {\n    readonly fn f(): uint {\n        return 1;\n    }\n}\n";
        const B: &str =
            "contract Beta {\n    readonly fn g(): uint {\n        return 2;\n    }\n}\n";
        let files = [
            ("A.luc", A),
            ("B.luc", B),
            ("dep.clar", "(define-read-only (h) u1)\n"),
        ];
        let alpha = r#"{"name": "alpha", "source": "A.luc"}"#;
        const X: &str = "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.dex";
        let cases: Vec<(String, &str, usize, usize, &str)> = vec![
            // Errors of serde_json: the character it stopped at, the end of the text, the key or
            // the value that it refused, the object that lacks a key.
            (r#"{"contracts": [] "x": 1}"#.into(), "expected `,` or `}`", 1, 18, "\""),
            (r#"{"contracts": ["#.into(), "EOF while parsing a list", 1, 16, ""),
            (format!(r#"{{"contracts": [{alpha}]}} x"#), "trailing characters", 1, 55, "x"),
            (format!(r#"{{"contracts": [{alpha}], "colour": 1}}"#), "unknown field `colour`, expected one of", 1, 55, "\"colour\""),
            (r#"{"contracts": [{"name": "a", "source": "A.luc", "x": 1}]}"#.into(), "unknown field `x`, expected one of `name`, `source`, `tests`", 1, 49, "\"x\""),
            (r#"{"contracts": [{"name": 1, "source": "A.luc"}]}"#.into(), "invalid type: integer `1`, expected a string", 1, 25, "1"),
            (r#"{"contracts": {"name": "a"}}"#.into(), "invalid type: map, expected a sequence", 1, 15, r#"{"name": "a"}"#),
            (format!(r#"{{"contracts": [{alpha}], "deny_warnings": "yes"}}"#), "invalid type: string \"yes\", expected a boolean", 1, 72, "\"yes\""),
            (r#"{"contracts": [{"name": "alpha"}]}"#.into(), "missing field `source`", 1, 16, r#"{"name": "alpha"}"#),
            (r#"{"out_dir": "out"}"#.into(), "missing field `contracts`", 1, 1, r#"{"out_dir": "out"}"#),
            (r#"{"contracts": [], "contracts": []}"#.into(), "duplicate field `contracts`", 1, 19, "\"contracts\""),
            // The errors of the setup, in its order.
            (format!(r#"{{"contracts": [{alpha}], "denyWarnings": true}}"#), "`denyWarnings` is written", 1, 55, "\"denyWarnings\""),
            (format!(r#"{{"lucidc": "latest", "contracts": [{alpha}]}}"#), "`lucidc` is the exact version", 1, 12, "\"latest\""),
            (format!(r#"{{"lucidc": "0.0.1", "contracts": [{alpha}]}}"#), "this project pins lucidc 0.0.1", 1, 12, "\"0.0.1\""),
            (r#"{"contracts": []}"#.into(), "the project must declare at least one contract", 1, 15, "[]"),
            (format!(r#"{{"allow": ["unused-binding", "nope"], "contracts": [{alpha}]}}"#), "unknown warning `nope` in `allow`", 1, 30, "\"nope\""),
            (format!(r#"{{"doc_comments": "some", "contracts": [{alpha}]}}"#), "`doc_comments` is", 1, 18, "\"some\""),
            (format!(r#"{{"epoch": "4.0", "contracts": [{alpha}]}}"#), "epoch 4.0 (Clarity 6) is retired", 1, 11, "\"4.0\""),
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "beta", "source": "B.luc"}}]}}"#), "the dependency `beta` is a Lucid source", 1, 99, "\"B.luc\""),
            // A contract recorded as not deployed (v0.17): `deployed` only `false`, an id, no file.
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "beta"}}]}}"#), "the dependency `beta` has no `source`", 1, 72, "{\"name\": \"beta\"}"),
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "{X}", "deployed": true}}]}}"#), "`deployed` is written only `false`", 1, 142, "true"),
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "beta", "deployed": false}}]}}"#), "`beta` is recorded as not deployed: only a contract of an address", 1, 81, "\"beta\""),
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "{X}", "source": "dep.clar", "deployed": false}}]}}"#), "`SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.dex` is recorded as not deployed: it has no `source`", 1, 140, "\"dep.clar\""),
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "{X}", "publish_height": 7, "deployed": false}}]}}"#), "`SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.dex` is recorded as not deployed: no height published it", 1, 148, "7"),
            // Test files (v0.20): one that is a contract, one listed twice, one that cannot be
            // read, at its place in `tests`.
            (format!(r#"{{"contracts": [{alpha}, {{"name": "beta", "source": "B.luc", "tests": ["./A.luc"]}}]}}"#), "./A.luc is a contract of the project", 1, 100, "\"./A.luc\""),
            (r#"{"contracts": [{"name": "a", "source": "A.luc", "tests": ["T.luc", "T.luc"]}]}"#.into(), "T.luc is already a test file of the project", 1, 68, "\"T.luc\""),
            (r#"{"contracts": [{"name": "alpha", "source": "A.luc", "tests": ["Missing.test.luc"]}]}"#.into(), "/lucid-manifest-test/Missing.test.luc: No such file or directory", 1, 63, "\"Missing.test.luc\""),
            // A source that cannot be read, at its `source`.
            (format!(r#"{{"contracts": [{alpha}, {{"name": "gamma", "source": "Missing.luc"}}]}}"#), "/lucid-manifest-test/Missing.luc: No such file or directory", 1, 82, "\"Missing.luc\""),
            // The names refused by the analysis, at the name.
            (r#"{"contracts": [{"name": "../bad", "source": "A.luc"}]}"#.into(), "invalid deployment name `../bad`", 1, 25, "\"../bad\""),
            (format!(r#"{{"contracts": [{alpha}, {{"name": "alpha", "source": "B.luc"}}]}}"#), "duplicate contract `alpha`", 1, 63, "\"alpha\""),
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "SP000000000000000000002Q6VF78.pox-5", "source": "dep.clar"}}]}}"#), "`SP000000000000000000002Q6VF78.pox-5` is known to the compiler", 1, 81, "\"SP000000000000000000002Q6VF78.pox-5\""),
            (format!(r#"{{"contracts": [{alpha}], "dependencies": [{{"name": "dep", "source": "dep.clar"}}, {{"name": "alpha", "source": "dep.clar"}}]}}"#), "duplicate dependency `alpha`", 1, 120, "\"alpha\""),
            // Over several lines, a key, its string escaped, and a value, a character of two
            // bytes before them: columns in characters.
            ("{\n  \"contracts\": [\n    {\"name\": \"\u{e9}t\u{e9}\", \"source\": \"A.luc\", \"so\\u0075rce\": 1}\n  ]\n}\n".into(), "duplicate field `source`", 3, 40, "\"so\\u0075rce\""),
            ("{\n  \"contracts\": [\n    {\"name\": \"\u{e9}t\u{e9}\", \"source\": \"A.luc\"}\n  ],\n  \"allow\": [\"x\\\"y\"]\n}\n".into(), "unknown warning `x\"y`", 5, 13, "\"x\\\"y\""),
            ("{\n  \"contracts\": [\n    {\"name\": \"\u{e9}t\u{e9}\", \"source\": \"A.luc\"}\n  ]\n}\n".into(), "invalid deployment name `\u{e9}t\u{e9}`", 3, 14, "\"\u{e9}t\u{e9}\""),
        ];
        for (text, message, line, column, underlined) in &cases {
            let (origin, found, at) = refused(text, &files, false, None);
            assert_eq!(origin, Stage::Project, "{text}");
            assert!(found.starts_with(message), "{text}: {found}");
            assert!(!found.contains("at line"), "{text}: {found}");
            assert_eq!(
                at,
                Some((*line, *column, underlined.to_string())),
                "{text}: {found}"
            );
        }
        // Without a place: `--check` without `out_dir`, a key that the manifest lacks; and the
        // epoch of the command line.
        let text = format!(r#"{{"contracts": [{alpha}]}}"#);
        let (origin, found, at) = refused(&text, &files, true, None);
        assert_eq!((origin, at), (Stage::Project, None));
        assert!(
            found.starts_with("/lucid-manifest-test/lucid.json: `--check` compares"),
            "{found}"
        );
        let (origin, found, at) = refused(&text, &files, false, Some("4.0"));
        assert_eq!((origin, at), (Stage::Cli, None));
        assert!(
            found.starts_with("epoch 4.0 (Clarity 6) is retired"),
            "{found}"
        );
        // The human format: the manifest, the line and the column, then the line underlined.
        let failure = setup(Path::new("lucid.json"), r#"{"contracts": []}"#, None, false);
        assert_eq!(
            failure.err().unwrap().to_string(),
            "lucid.json:1:15: error: the project must declare at least one contract\n 1 | {\"contracts\": []}\n   |               ^^"
        );
    }

    // The walk of a JSON text: its strings skipped whole, quotes and braces escaped or quoted
    // included; a key unescaped; a path that names nothing, or a text that stops being JSON
    // before it, has no range.
    #[test]
    fn the_places_of_a_json_text_are_found_whole() {
        let text = r#"{"a\"}": "}{\\", "b": [1, {"c": [true, null]}, -2.5e3], "\u0064": {}}"#;
        let value = |path: &[Step]| find(text, path, Part::Value).map(|(s, e)| &text[s..e]);
        assert_eq!(value(&[key("a\"}")]), Some(r#""}{\\""#));
        assert_eq!(value(&[key("b"), Step::Index(2)]), Some("-2.5e3"));
        assert_eq!(
            value(&[key("b"), Step::Index(1), key("c"), Step::Index(1)]),
            Some("null")
        );
        assert_eq!(value(&[key("d")]), Some("{}"));
        assert_eq!(value(&[]), Some(text));
        assert_eq!(value(&[key("e")]), None);
        assert_eq!(value(&[key("b"), Step::Index(3)]), None);
        let (start, end) = find(text, &[key("b")], Part::Key).unwrap();
        assert_eq!(&text[start..end], "\"b\"");
        // Not JSON after the list: what ends before it is found, what holds it is not.
        let broken = r#"{"a": [1, 2], "b": [3 4]}"#;
        assert_eq!(find(broken, &[key("a")], Part::Value), Some((6, 12)));
        assert_eq!(
            find(broken, &[key("b"), Step::Index(0)], Part::Value),
            Some((20, 21))
        );
        assert_eq!(find(broken, &[key("b")], Part::Value), None);
        assert_eq!(find(broken, &[], Part::Value), None);
        // Deeper than serde_json reads: no place, and no overflow.
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        assert!(places(&deep).is_empty());
    }
    // The entries added as the others are written: on their lines, inline, in an empty list, in
    // a list added after the last key, on its lines or inline; a bracket or a key in a string.
    #[test]
    fn the_manifest_keeps_its_layout() {
        let entry =
            r#"{ "name": "SP2.x", "source": "deps/SP2.x.clar", "publish_height": 7 }"#.to_owned();
        let cases = [
            (
                "{ \"contracts\": [ { \"name\": \"a\", \"source\": \"A.luc\" } ],\n  \"dependencies\": [\n    { \"name\": \"b\", \"source\": \"b.clar\" } ] }\n",
                "{ \"contracts\": [ { \"name\": \"a\", \"source\": \"A.luc\" } ],\n  \"dependencies\": [\n    { \"name\": \"b\", \"source\": \"b.clar\" },\n    ENTRY ] }\n",
            ),
            (
                "{\"contracts\": [], \"dependencies\": [{\"name\": \"b\", \"source\": \"b.clar\"}]}",
                "{\"contracts\": [], \"dependencies\": [{\"name\": \"b\", \"source\": \"b.clar\"}, ENTRY]}",
            ),
            (
                "{\n  \"contracts\": [],\n  \"dependencies\": []\n}\n",
                "{\n  \"contracts\": [],\n  \"dependencies\": [\n    ENTRY\n  ]\n}\n",
            ),
            (
                "{\n  \"lucidc\": \"0.23.0\",\n  \"contracts\": [\n    { \"name\": \"a\", \"source\": \"A.luc\" }\n  ]\n}\n",
                "{\n  \"lucidc\": \"0.23.0\",\n  \"contracts\": [\n    { \"name\": \"a\", \"source\": \"A.luc\" }\n  ],\n  \"dependencies\": [\n    ENTRY\n  ]\n}\n",
            ),
            (
                "{\"contracts\": [{\"name\": \"a]\", \"source\": \"dependencies\"}]}",
                "{\"contracts\": [{\"name\": \"a]\", \"source\": \"dependencies\"}], \"dependencies\": [ ENTRY ]}",
            ),
        ];
        for (before, after) in cases {
            let edited = with_entries(before, "dependencies", std::slice::from_ref(&entry));
            assert_eq!(
                edited.as_deref(),
                Ok(after.replace("ENTRY", &entry).as_str()),
                "{before}"
            );
        }
        // Two entries on the lines of the list.
        let two = [entry.clone(), entry.replace("SP2.x", "SP2.y")];
        let edited = with_entries(
            "{\n  \"contracts\": [],\n  \"dependencies\": []\n}\n",
            "dependencies",
            &two,
        );
        assert_eq!(
            edited.as_deref(),
            Ok(format!(
                "{{\n  \"contracts\": [],\n  \"dependencies\": [\n    {},\n    {}\n  ]\n}}\n",
                two[0], two[1]
            )
            .as_str())
        );
    }

    // A contract added to `contracts` as `lucidc new` writes them, then its source renamed, then
    // entries removed: the first, the last, the only one; a key removed; a pin set and added, on
    // the lines of the keys or inline. Each edit leaves the rest of the text as it was.
    #[test]
    fn the_edits_of_the_playground_keep_the_layout() {
        let new = "{\n  \"lucidc\": \"0.23.0\",\n  \"out_dir\": \"contracts\",\n  \"deny_warnings\": true,\n  \"contracts\": [\n    { \"name\": \"clarity-coin\", \"source\": \"src/ClarityCoin.luc\" }\n  ]\n}\n";
        let mut entry = serde_json::Map::new();
        entry.insert("name".into(), "vault".into());
        entry.insert("source".into(), "src/Vault.luc".into());
        let entry = entry_text(&entry);
        assert_eq!(entry, r#"{ "name": "vault", "source": "src/Vault.luc" }"#);
        let added = with_entries(new, "contracts", std::slice::from_ref(&entry)).unwrap();
        assert_eq!(
            added,
            new.replace(
                "ClarityCoin.luc\" }\n",
                "ClarityCoin.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" }\n"
            )
        );
        let source = [key("contracts"), Step::Index(1), key("source")];
        let renamed = with_value(&added, &source, &"src/Safe.luc".into()).unwrap();
        assert_eq!(renamed, added.replace("src/Vault.luc", "src/Safe.luc"));
        let first = without(&renamed, &[key("contracts"), Step::Index(0)]).unwrap();
        assert_eq!(
            first,
            new.replace(
                "{ \"name\": \"clarity-coin\", \"source\": \"src/ClarityCoin.luc\" }",
                "{ \"name\": \"vault\", \"source\": \"src/Safe.luc\" }"
            )
        );
        let last = without(&renamed, &[key("contracts"), Step::Index(1)]).unwrap();
        assert_eq!(last, new);
        let none = without(new, &[key("contracts"), Step::Index(0)]).unwrap();
        assert_eq!(
            none,
            "{\n  \"lucidc\": \"0.23.0\",\n  \"out_dir\": \"contracts\",\n  \"deny_warnings\": true,\n  \"contracts\": []\n}\n"
        );
        let inline = r#"{"contracts": [{"name": "a", "source": "A.luc"}, {"name": "b", "source": "B.luc"}, {"name": "c", "source": "C.luc"}]}"#;
        let middle = without(inline, &[key("contracts"), Step::Index(1)]).unwrap();
        assert_eq!(
            middle,
            inline.replace(r#"{"name": "b", "source": "B.luc"}, "#, "")
        );
        assert!(without(inline, &[key("contracts"), Step::Index(3)]).is_err());
        assert!(without("{\"contracts\": [", &[key("contracts"), Step::Index(0)]).is_err());
        // A key removed with its value, as the playground removes `deny_warnings` (v0.16): from
        // the lines of the keys, the last one, the only one, inline; a key that is not there, or
        // a key of a list, refused.
        let deny = [key("deny_warnings")];
        assert_eq!(
            without(new, &deny).unwrap(),
            new.replace("  \"deny_warnings\": true,\n", "")
        );
        let last = "{\n  \"contracts\": [],\n  \"deny_warnings\": true\n}\n";
        assert_eq!(without(last, &deny).unwrap(), "{\n  \"contracts\": []\n}\n");
        assert_eq!(without("{ \"deny_warnings\": true }", &deny).unwrap(), "{}");
        assert_eq!(
            without(r#"{"deny_warnings": true, "contracts": []}"#, &deny).unwrap(),
            r#"{"contracts": []}"#
        );
        assert!(without(&without(new, &deny).unwrap(), &deny).is_err());
        assert!(without(new, &[key("contracts"), key("deny_warnings")]).is_err());
        // The pin: set where it is, added before the first key where it is not.
        let pin = [key("lucidc")];
        let version = Value::from("0.23.1");
        assert_eq!(
            with_value(new, &pin, &version).unwrap(),
            new.replace("0.23.0", "0.23.1")
        );
        let unpinned = new.replace("  \"lucidc\": \"0.23.0\",\n", "");
        assert_eq!(
            with_value(&unpinned, &pin, &version).unwrap(),
            new.replace("0.23.0", "0.23.1")
        );
        assert_eq!(
            with_value(r#"{"contracts": []}"#, &pin, &version).unwrap(),
            r#"{"lucidc": "0.23.1", "contracts": []}"#
        );
        assert_eq!(
            with_value("{}", &pin, &version).unwrap(),
            r#"{"lucidc": "0.23.1"}"#
        );
        assert!(with_value("[]", &pin, &version).is_err());
        assert!(with_value(new, &[key("contracts"), Step::Index(4)], &version).is_err());
        // A key that an entry lacks, after its last one (v0.16, step 16b-3): on the line of its
        // keys, or on its own line when they are.
        let height = [key("dependencies"), Step::Index(0), key("publish_height")];
        let fetched = "{\n  \"contracts\": [],\n  \"dependencies\": [\n    { \"name\": \"SP2.x\", \"source\": \"deps/SP2.x.clar\" }\n  ]\n}\n";
        assert_eq!(
            with_value(fetched, &height, &Value::from(7)).unwrap(),
            fetched.replace(".clar\" }", ".clar\", \"publish_height\": 7 }")
        );
        let lines = "{\"dependencies\": [\n  {\n    \"name\": \"SP2.x\",\n    \"source\": \"x.clar\"\n  }\n]}";
        assert_eq!(
            with_value(lines, &height, &Value::from(7)).unwrap(),
            lines.replace("x.clar\"\n", "x.clar\",\n    \"publish_height\": 7\n")
        );
        assert_eq!(
            with_value(r#"{"dependencies": [{}]}"#, &height, &Value::from(7)).unwrap(),
            r#"{"dependencies": [{"publish_height": 7}]}"#
        );
        let listed = [key("contracts"), Step::Index(0), key("source"), key("x")];
        assert!(with_value(new, &listed, &version).is_err());
        assert!(with_value(fetched, &[key("dependencies"), key("x")], &version).is_err());
    }
}
