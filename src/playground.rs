// The playground (v0.15, step 15d-3a): the stages of Lucid on a source given as text, as
// `lucidc FILE.luc --message-format json` runs them, Clarinet apart, with no filesystem and no
// network; and on a project (v0.16, step 16a), as `lucidc build` builds it. The contracts that
// the compiler knows and the SIP traits come with it, as natively.
//
// `compile`, a source. Input, JSON:
//   {"file": "Main.luc", "source": "contract Main { … }",
//    "files": {"types/Sale.luc": "…", "Coin.luc": "…", "deps/oracle.clar": "…"},
//    "dependencies": [{"name": "coin", "file": "Coin.luc"}],   as `--dep NAME=FILE`
//    "contract_name": "main",                                  as `--contract-name`, optional
//    "doc_comments": "summary"}                                as `--doc-comments`, optional
// `files` holds what the source imports and the sources of its dependencies (a `.json` beside a
// `.clar` included), by their path relative to `file`'s folder, as the imports write them.
//
// Output, JSON:
//   {"validated": false,
//    "contracts": [{"name": "main", "file": "Main.luc", "clarity": "…"}, …],
//    "diagnostics": [ … ]}
// The contracts are the input, then its dependencies written in Lucid; none when a stage refuses
// them. The diagnostics are those of `--message-format json`, objects in the same form, ranges
// included: the errors, then the warnings. Clarinet has not validated the Clarity
// (`validated: false`): no error of Clarinet, no lint of Clarinet.
//
// `build`, a project. Input, JSON:
//   {"manifest": "lucid.json",                                 optional, lucid.json by default
//    "files": {"lucid.json": "{ \"contracts\": [ … ] }", "src/Token.luc": "…",
//              "src/types/Sale.luc": "…", "../deps/oracle.clar": "…"},
//    "clarinet": {"token": [ … ], "oracle": [ … ]},             optional (v0.16, step 16f)
//    "clarinet_annotated": {"token": [ … ]}}                   optional
// `files` holds the manifest and the files that the build reads, all by their path from one
// folder, as `manifest` is written: with `lucid.json`, the folder of the manifest, from which a
// dependency outside it is `../deps/oracle.clar`. A file that the project does not hold is
// missing, with the message of the disk. The manifest is read and refused as `lucidc build` reads
// it (manifest.rs), its pin included; every contract that it lists is compiled, and
// `deny_warnings` refuses the build on a warning.
// `clarinet`: what Clarinet's check (wasm/clarinet) found in the Clarity of the contracts and of
// the Clarity dependencies, by deployment name (`SP….name` for a deployed contract), each
// diagnostic as `clarinet check --output json` writes it; Clarinet given the lints of `linter`.
// `clarinet_annotated`: the same for the annotated copy of each contract (`annotated` in the
// output), once Clarinet has accepted the contracts. They are read as `lucidc build` reads the
// report of `clarinet check` (clarinet.rs): its errors, at the Lucid source of the flagged
// Clarity or in the dependency, then the warnings of Lucid; or, when it accepts the contracts, its
// lints relayed as warnings at their Lucid source (lint.rs, `relay`), `@allow` and `unused-allow`
// included, before `deny_warnings`.
// Output, JSON: as `compile`'s, the contracts in the order of the manifest, each with its file
// (`src/Token.luc`), and `annotated`, the copy of its Clarity that checks the Lucid annotations,
// when it differs; none when a stage of Lucid or `deny_warnings` refuses the build. `validated`:
// true when `clarinet` is given and accepts the contracts, and `clarinet_annotated` too when a
// contract has an annotated copy. For the run panel (v0.16, step 16c), each contract has its
// `functions`, and `dependencies` lists the Clarity dependencies of the manifest, each with its
// `name` and its `functions`, once the contracts are built:
//   {"name": "set_fee", "clarity": "set-fee", "access": "public",
//    "args": [{"name": "fee", "clarity": "fee", "type": TYPE}], "result": TYPE}
// the public and read-only functions in the order of the source (of the interface for a
// dependency), each by its Lucid name and the name that it publishes, `@name` included, and its
// parameters likewise; a TYPE is {"abi": …, "lucid": "uint", "clarity": "uint"}, the type as
// Clarinet writes it in an interface and as each language writes it. The types are those that
// the type checker infers, in the interface that tests/oracle.mjs compares with Clarinet's; a
// dependency's are those of its interface, `deps/ID.json`, or of its source, its results then
// unknown, as the compiler types its calls. Each contract of `build` has `errors` too, the error
// catalogue of its reference (reference.rs), by value, for the run panel to name the error that a
// call returns (v0.21, step 21e):
//   {"name": "OWNER_ONLY", "clarity": "OWNER_ONLY",
//    "value": {"lucid": "err(100)", "clarity": "(err u100)"}, "code": false, "summary": "…"}
// `code` for an error code, a constant that holds an integer and that a function returns as
// `err(C)`; `summary`, the first paragraph of its doc, each link as code, or null. For Clarinet's
// check of the page (v0.19), `order`, once the contracts are built, gives the Clarity dependencies
// and the contracts by their ids, those of the deployer
// `ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.name`, in the order of the chain of `lucidc build`'s
// check within an epoch (clarinet.rs, `check_order`); the page deploys them epoch by epoch in that
// order (wasm/clarinet/clarinet.mjs, `deployments`).
//
// `linter`, the settings of Clarinet's linter that a build gives Clarinet, the `[linter.lints]` of
// its Clarinet.toml (validate.rs), for Clarinet's check (v0.16, step 16f). Output, JSON:
//   {"lints": {"panic": false, "unused_binding": false, …}}
//
// `edit`, the text of a manifest changed as the files of the playground change (v0.16, step
// 16b-2), its layout kept as `lucidc deps add` keeps it (manifest.rs): an entry added to a list,
// a value set, or added at the root or to an entry, an entry or a key removed. Input, JSON, one
// change:
//   {"manifest": "{ … }", "add": ["contracts", {"name": "vault", "source": "src/Vault.luc"}]}
//   {"manifest": "{ … }", "set": [["contracts", 1, "source"], "src/Safe.luc"]}
//   {"manifest": "{ … }", "remove": ["contracts", 1]}
//   {"manifest": "{ … }", "remove": ["deny_warnings"]}
// Output, JSON: {"manifest": "{ … }"}, the text edited, or {"error": "…"}, why it was not.
// `add` takes several entries after the list, added in their order.
//
// `deps`, a dependency fetched as `lucidc deps add` fetches it (v0.16, step 16b-3), the network
// left to the caller: the module says what to fetch next, then what to write (fetch.rs). Input,
// JSON:
//   {"add": "SP….name", "manifest": "{ … }",
//    "answers": {"SP….name": {"interface": "{ … }", "source": "{ … }"}, …},
//    "api": "https://…"}                                       optional, as `--api`
// `add` the contract asked for, or `fetch` instead, a dependency that the manifest names and whose
// files the project lacks, fetched into its `source`, its entry kept; `answers` the bodies that the
// node gave for each contract fetched so far, `null` for one that it does not have (a 404).
// Output, JSON, one of:
//   {"error": "…"}                                             a refusal of `deps add`
//   {"next": {"id": "…", "caller": "…" | null, "interface": URL, "source": URL},
//    "done": 1, "known": 2}                                    the contract to fetch next
//   {"files": [["deps/SP….name.clar", "…"], …], "add": ["dependencies", {…}, …] | null,
//    "set": [["dependencies", 0, "publish_height"], 41] | null, "written": ["…", …]}
// The last, once every contract is fetched and checked: the files to write, each path and text,
// in the order of `deps add` (the contract asked for first), and the changes of the manifest to
// make with `edit`; nothing is written before.
//
// `value`, a value of the run panel (v0.16, step 16c), from one of five forms, each with
// `"deployer": "ST…"`, the address under which `.name` is a contract (value.rs). Input, JSON:
//   {"lucid": "100", "type": TYPE}     a Lucid literal, compiled as a constant of that type
//   {"clarity": "u100", "type": TYPE}  a Clarity value, as in Clarinet's console, checked against it
//   {"value": VALUE, "type": TYPE}     a value that the SDK gives, `type` optional
//   {"sample": TYPE}                   a value to start from, for a parameter of that type
//   {"event": EVENT}                   an event of a call, as the SDK gives it
//   {"name": "clarity-coin"}           a name of Clarity, a token's, as each language writes it
// TYPE is the `abi` of a type of `build`, a type as Clarinet writes it in an interface; VALUE a
// value in the JSON of @stacks/transactions, the SDK's (`{"type": "uint", "value": "100"}`).
// Output, JSON: {"value": VALUE, "lucid": "100", "clarity": "u100"}, the value and how each
// language writes it where TYPE stands, a uint without its `u` in Lucid where TYPE is known; for an
// event, {"lucid": "clarity_coin.mint(100, …)", "clarity": "(ft-mint? clarity-coin u100 …)"},
// the operation that emits it, or {} for an event of another kind; for a name,
// {"lucid": "clarity_coin", "clarity": "clarity-coin"}; or {"error": "…", "at":
// [start, end]}, why not, and the range of the text given where, in characters, when it has one.
// A Lucid literal is compiled as the compiler compiles `const VALUE: T = <literal>;`, its errors
// those of the compiler, then read from the Clarity written for it: an expression that is not a
// literal is refused. A trait reference takes a contract.
//
// `format`, a Lucid source formatted as `lucidc fmt` formats a file (v0.16, step 16d), in the one
// layout of Lucid (fmt/mod.rs); the manifest is not read, as for a file given to `lucidc fmt`.
// Input, JSON:
//   {"file": "src/Token.luc", "source": "contract Token { … }"}
// Output, JSON: {"formatted": "…"}, the text formatted, the same as `source` when it is formatted
// already; or {"diagnostics": [ … ]}, why not, as `lucidc fmt --message-format json` writes them:
// the syntax errors of the source at their range in `file`, or a fault of the formatter.
//
// `import`, a Clarity contract written as a Lucid project as `lucidc import` writes it (v0.17, step
// 17g), the network and the disk left to the caller (import/project.rs): a deployed contract
// fetched as `deps` fetches one, the module saying what to fetch next, or a Clarity file given
// with its version and the contracts that it calls. Input, JSON, one of:
//   {"import": "SP….name", "answers": {"SP….name": {"interface": "{ … }", "source": "{ … }"}, …},
//    "api": "https://…"}                                       `api` optional, as `--api`
//   {"file": "counter.clar", "source": "(define-…", "clarity_version": 2,
//    "name": "counter",                                         optional, as `--name`
//    "interface": { … },                                        optional, as `--interface`
//    "dependencies": [{"name": "feed", "file": "deps/feed.clar"}],   as `--dep NAME=FILE`
//    "files": {"deps/feed.clar": "…", "deps/feed.json": "…"}}  their texts, a `.json` beside
// and with either, `"keep_names": true` and `"allow_abi_change": true`, as the options. With
// `into`, the files of a project as `build` takes them, the contract is converted into it as
// `lucidc import … --into lucid.json` converts it; and `{"order": ["SP….name", …], "into": {…}}`
// gives `{"order": [ … ]}`, the order in which `lucidc import ID… --into` converts these ids
// (step 23b), each into the project that the one before it left, as *Convert all to Lucid* does,
// or the refusal of the first id that the command refuses before anything is fetched (step 23c).
// Output, JSON, one of:
//   {"next": {"id": "…", "caller": "…" | null, "interface": URL, "source": URL},
//    "done": 1, "known": 2}                                    the contract to fetch next
//   {"diagnostics": [ … ]}                                     why not, as `--message-format json`
//                                                              writes them: a refusal at its line
//                                                              in the original (`file`: the id, or
//                                                              the path given)
//   {"schema": 1, "type": "import", …, "files": [["lucid.json", "{…}"], …], "written": ["…"]}
// The last is the report of `lucidc import --message-format json`, its `files` the path and the
// text of each file to write, in its order, without `out`; `written` the lines that the command
// prints for the dependencies.
// Nothing is decided before every contract is fetched and checked.
//
// `own`, contracts that a project holds in Lucid at the ids of deployed contracts made its own as
// `lucidc own` makes them (v0.22, step 22e, import/own.rs). Input, JSON:
//   {"own": ["SP….vault", …], "files": {"lucid.json": "{ … }", "deps/Vault.luc": "…", …}}
// the files of the project by their path from the folder of its manifest, `lucid.json`, as
// `build` takes them. Output, JSON, one of:
//   {"diagnostics": [ … ]}                                     why not, as `--message-format json`
//                                                              writes them
//   {"schema": 1, "type": "own", …, "files": [["lucid.json", "{…}"], …], "removed": ["…"]}
// The last is the report of `lucidc own --message-format json`, its `files` the path and the text
// of each file to write, the manifest first; `removed`, the files to remove.
//
// `hover` and `complete`, the hover and the completion of the language server (v0.21, step 21c),
// the same functions (ide.rs), from what the last `build` kept: the files it was given, the index
// of each file that its analysis read, and where its contracts and dependencies are. Input, JSON:
//   {"file": "src/Token.luc", "line": 3, "column": 12, "text": "contract Token { … }"}
// a place of a file of the build, its line and its column from 1, the column in characters, as
// the ranges of the diagnostics count them; `text`, the file as the editor holds it, which may be
// ahead of the build (optional for `hover`). Output, JSON: for `hover`,
//   {"markdown": "```lucid\npublic fn mint(…)…", "range": {"start": {…}, "end": {…}}}
// the Markdown of the language server and the range of the name; for `complete`,
//   {"items": [{"label": "sender", "kind": "property", "detail": "tx.sender"}, …], "range": …}
// what may be written there, and the range of the word being written, which an item replaces; `{}`
// where there is nothing, before the first build, and in a comment or a string for `complete`.
//
// `lucid_tools` and `lucid_call`, the tools of an agent (v0.22, step 22h), the same as those of
// `lucidc mcp` (tools.rs): the tools of the site, as WebMCP registers them (step 22i), and a call,
// `{"name": "lucid_check", "arguments": {…}}`, which gives `{"result": …}` or `{"error": …}`. A
// build of a tool keeps nothing for `hover` and `complete`.
//
// In WebAssembly (wasm/build.sh), seventeen functions: `lucid_alloc(len)` gives a buffer for the
// input, `lucid_compile(ptr, len)`, `lucid_build(ptr, len)`, `lucid_edit(ptr, len)`,
// `lucid_deps(ptr, len)`, `lucid_linter(ptr, len)`, `lucid_value(ptr, len)`, `lucid_format(ptr,
// len)`, `lucid_import(ptr, len)`, `lucid_hover(ptr, len)`, `lucid_complete(ptr, len)`,
// `lucid_docs_load(ptr, len)`, `lucid_docs_search(ptr, len)`, `lucid_docs_read(ptr, len)`,
// `lucid_tools(ptr, len)` and `lucid_call(ptr, len)` take it and return a buffer, a length of 4
// bytes, little endian, then the output, which `lucid_free(ptr, 4 + length)` releases
// (wasm/lucidc.mjs).
use crate::clarinet::{self, Reported};
use crate::diagnostics::{Diagnostic, Failure, Position, Severity, Stage};
use crate::index::{Deployed, Index};
use crate::types::{self, Ty};
use crate::value;
use crate::{
    analysis, clarity_version, compile_input, docs, fetch, ide, manifest, modules, names,
    reference, warnings_of, Contract, EPOCH,
};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    file: String,
    source: String,
    #[serde(default)]
    files: BTreeMap<String, String>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
    contract_name: Option<String>,
    doc_comments: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency {
    name: String,
    file: String,
}

// The input of `build`: a project, its files by their path, and what Clarinet's check found in
// its Clarity, by contract.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    #[serde(default = "lucid_json")]
    manifest: String,
    files: BTreeMap<String, String>,
    clarinet: Option<Found>,
    clarinet_annotated: Option<Found>,
}
type Found = BTreeMap<String, Vec<serde_json::Value>>;
fn lucid_json() -> String {
    "lucid.json".into()
}

// The output for an input, both JSON.
pub fn compile(input: &str) -> String {
    output(
        serde_json::from_str::<Input>(input).map(|input| (run(input), false)),
        None,
    )
}
// The output for a file without `contract`, checked alone as `lucidc check Math.luc` checks it,
// Clarinet apart: its diagnostics, and no contract. `lucid_check` given a module (tools.rs).
pub fn check_module(input: &str) -> String {
    output(
        serde_json::from_str::<Input>(input).map(|input| (run_module(input), false)),
        None,
    )
}
// The output of `build` for an input, both JSON.
pub fn build(input: &str) -> String {
    build_as(input, Reading::Page)
}
// How a build reads its files and what it keeps (v0.22, step 22h): the page's, the files given
// only and the analysis kept for its hover and completion; an agent's tool, the files given only,
// or the disk under the manifest's folder (natively), and nothing kept, so that a tool of the page
// leaves the hover of its editor as it was.
#[derive(Clone, Copy, PartialEq)]
pub enum Reading {
    Page,
    Given,
    Disk,
}
pub fn build_as(input: &str, reading: Reading) -> String {
    let (mut dependencies, mut order) = (vec![], vec![]);
    let built = serde_json::from_str::<Project>(input)
        .map(|p| build_project(p, reading, &mut dependencies, &mut order));
    output(built, Some((dependencies, order)))
}
// The output of `linter`, whatever the input.
pub fn linter(_input: &str) -> String {
    let lints: serde_json::Map<String, serde_json::Value> = crate::lint::clarinet_lints()
        .map(|(lint, on)| (lint.to_owned(), on.into()))
        .collect();
    serde_json::json!({ "lints": lints }).to_string()
}
// The output of `edit` for an input, both JSON.
pub fn edit(input: &str) -> String {
    let (key, value) = match edit_manifest(input) {
        Ok(text) => ("manifest", text),
        Err(e) => ("error", e),
    };
    format!(r#"{{"{key}":{}}}"#, serde_json::Value::from(value))
}
// The output of `value` for an input, both JSON.
pub fn value(input: &str) -> String {
    run_value(input).unwrap_or_else(|(message, at)| match at {
        Some((start, end)) => format!(
            r#"{{"error":{},"at":[{start},{end}]}}"#,
            value::text(&message)
        ),
        None => format!(r#"{{"error":{}}}"#, value::text(&message)),
    })
}
type Refusal = (String, Option<(usize, usize)>);
fn run_value(input: &str) -> Result<String, Refusal> {
    use serde_json::Value as Json;
    let wrong = |what: &str| (format!("the input of the playground: {what}"), None);
    let input: Json = serde_json::from_str(input).map_err(|e| wrong(&e.to_string()))?;
    let fields = input.as_object().ok_or_else(|| wrong("not an object"))?;
    let keys = [
        "lucid", "clarity", "value", "sample", "event", "name", "type", "deployer",
    ];
    if let Some(key) = fields.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(wrong(&format!("unknown field `{key}`")));
    }
    let deployer = fields.get("deployer").and_then(Json::as_str);
    let ty = fields.get("type").map_or(Ty::Unknown, types::from_written);
    let text = |key: &str| fields.get(key).and_then(Json::as_str);
    // The two spellings of a value, an event or a name.
    let pair = |lucid: &str, clarity: &str| {
        format!(
            r#"{{"lucid":{},"clarity":{}}}"#,
            value::text(lucid),
            value::text(clarity)
        )
    };
    let found = if let Some(literal) = text("lucid") {
        from_lucid(literal, &ty, deployer)?
    } else if let Some(written) = text("clarity") {
        let read =
            value::read(written, deployer).map_err(|(why, from, to)| (why, Some((from, to))))?;
        let whole = (0, written.chars().count());
        value::fits(&read, &ty).map_err(|why| (why, Some(whole)))?;
        read
    } else if let Some(given) = fields.get("value") {
        value::from_sdk(given).map_err(|why| (why, None))?
    } else if let Some(sample) = fields.get("sample") {
        let ty = types::from_written(sample);
        let found = value::sample(&ty, deployer.unwrap_or_default());
        return Ok(written(&found, &ty, deployer));
    } else if let Some(event) = fields.get("event") {
        return Ok(match value::event(event, deployer) {
            Some((lucid, clarity)) => pair(&lucid, &clarity),
            None => "{}".into(),
        });
    } else if let Some(name) = text("name") {
        return Ok(pair(&names::writing(name), name));
    } else {
        return Err(wrong(
            "`lucid`, `clarity`, `value`, `sample`, `event` or `name`",
        ));
    };
    Ok(written(&found, &ty, deployer))
}
fn written(found: &value::Value, ty: &Ty, deployer: Option<&str>) -> String {
    format!(
        r#"{{"value":{},"lucid":{},"clarity":{}}}"#,
        value::to_sdk(found),
        value::text(&value::lucid(found, ty, deployer)),
        value::text(&value::clarity(found)),
    )
}
const EXPRESSION: &str = "a literal is expected, such as `1`, `some(1)`, `[1, 2]` or `{ a: 1 }`: \
                          the panel does not compute an expression";
// A Lucid literal of type `ty`, compiled as the compiler compiles a constant of that type, alone
// in a contract, then read from the Clarity that it writes for it: the errors of the compiler at
// their range in the literal; an expression that is not a literal refused, as the Clarity written
// for it is no value.
fn from_lucid(text: &str, ty: &Ty, deployer: Option<&str>) -> Result<value::Value, Refusal> {
    let head = format!(
        "contract Value {{\n    const VALUE: {} =\n",
        value::declarable(ty)
    );
    let source = format!("{head}{text}\n;\n}}\n");
    let (contracts, diagnostics) = run(Input {
        file: "Value.luc".into(),
        source,
        files: BTreeMap::new(),
        dependencies: vec![],
        contract_name: None,
        doc_comments: None,
    });
    let chars = |bytes: usize| text.get(..bytes).map_or(0, |t| t.chars().count());
    let whole = Some((0, text.chars().count()));
    if text.trim().is_empty() {
        return Err(("a value is expected".to_owned(), whole));
    }
    if let Some(error) = diagnostics
        .iter()
        .find(|d| matches!(d.severity, Severity::Error))
    {
        let inside = |offset: usize| (head.len()..=head.len() + text.len()).contains(&offset);
        let at = error
            .location
            .as_ref()
            .filter(|l| inside(l.start.offset) && inside(l.end.offset));
        let at = at.map(|l| {
            (
                chars(l.start.offset - head.len()),
                chars(l.end.offset - head.len()),
            )
        });
        // The type expected, then what the compiler found; its advice is for a source.
        let mut message = error
            .message
            .replace("constant `VALUE` is annotated ", "the parameter is ");
        for advice in [
            "; the value is optional: ",
            ". To return to the declared bound",
        ] {
            if let Some(at) = message.find(advice) {
                message.truncate(at);
            }
        }
        return Err((message, at.or(whole)));
    }
    let clarity = contracts
        .first()
        .and_then(|c| c["clarity"].as_str())
        .unwrap_or_default();
    let written = clarity
        .trim_end()
        .strip_prefix("(define-constant VALUE ")
        .and_then(|t| t.strip_suffix(')'));
    // What the Clarity holds that no value is: an expression, or a character that Clarinet
    // refuses in an ASCII string.
    let found = written.map(|t| value::read(t, deployer)).map_or_else(
        || Err(EXPRESSION.to_owned()),
        |read| match read {
            Ok(found) => Ok(found),
            Err((why, ..)) if why == value::NOT_ASCII => Err(why),
            Err(_) => Err(EXPRESSION.to_owned()),
        },
    );
    let found = found.map_err(|why| (why, whole))?;
    value::fits(&found, ty).map_err(|why| {
        let why = if why == value::CONTRACT_EXPECTED {
            why
        } else {
            format!("the value: {why}")
        };
        (why, whole)
    })?;
    Ok(found)
}

// The output of `format` for an input, both JSON.
pub fn format(input: &str) -> String {
    match formatting(input) {
        Ok(text) => format!(r#"{{"formatted":{}}}"#, value::text(&text)),
        Err(failure) => {
            let diagnostics: Vec<String> = failure.0.iter().map(Diagnostic::json).collect();
            format!(r#"{{"diagnostics":[{}]}}"#, diagnostics.join(","))
        }
    }
}
// A source formatted as `lucidc fmt` formats a file, or its refusal. The input is read as JSON
// without a type of its own, as `deps`'s.
fn formatting(input: &str) -> Result<String, Failure> {
    use serde_json::Value;
    let wrong = |what: &str| Stage::Cli.fail(format!("the input of the playground: {what}"));
    let input: Value = serde_json::from_str(input).map_err(|e| wrong(&e.to_string()))?;
    let fields = input.as_object().ok_or_else(|| wrong("not an object"))?;
    if let Some(key) = fields
        .keys()
        .find(|k| !["file", "source"].contains(&k.as_str()))
    {
        return Err(wrong(&format!("unknown field `{key}`")));
    }
    let text = |key: &str| fields.get(key).and_then(Value::as_str);
    match (text("file"), text("source")) {
        (Some(file), Some(source)) => crate::fmt::formatted(Path::new(file), source),
        _ => Err(wrong("`file`, its path, and `source`, its text")),
    }
}

// The output of `deps` for an input, both JSON.
pub fn deps(input: &str) -> String {
    let out = fetching(input).unwrap_or_else(|e| serde_json::json!({ "error": e }));
    out.to_string()
}
// A dependency added (or fetched into the files that the manifest names), as far as the answers
// of the input go: the contract to fetch next, or what to write. The input is read as JSON, as
// `edit`'s, without a type of its own: smaller in the module.
fn fetching(input: &str) -> Result<serde_json::Value, String> {
    use serde_json::{json, Value};
    let wrong = |what: &str| format!("the input of the playground: {what}");
    let input: Value = serde_json::from_str(input).map_err(|e| wrong(&e.to_string()))?;
    let fields = input.as_object().ok_or_else(|| wrong("not an object"))?;
    let keys = ["manifest", "add", "fetch", "answers", "api"];
    if let Some(key) = fields.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(wrong(&format!("unknown field `{key}`")));
    }
    let text = |key: &str| fields.get(key).and_then(Value::as_str);
    let manifest =
        text("manifest").ok_or_else(|| wrong("`manifest` is the text of the manifest"))?;
    let (id, start): (_, fn(&str, &str) -> _) = match (text("add"), text("fetch")) {
        (Some(id), None) => (id, fetch::Add::new),
        (None, Some(id)) => (id, fetch::Add::missing),
        _ => return Err(wrong("`add` or `fetch`, the id of a contract")),
    };
    let mut adding = start(manifest, id).map_err(|refused| match refused {
        fetch::Refused::Id(message) => message,
        fetch::Refused::Manifest(refusal) => format!("lucid.json: {}", refusal.message),
    })?;
    while let Some((next, caller)) = adding.next().cloned() {
        let base = fetch::node(&next, text("api"));
        let Some(answer) = fields.get("answers").and_then(|a| a.get(&next)) else {
            let (interface, source) = fetch::urls(&base, &next);
            let (done, known) = adding.count();
            return Ok(json!({
                "next": {"id": next, "caller": caller, "interface": interface, "source": source},
                "done": done,
                "known": known,
            }));
        };
        // A body, or none: the node does not have it.
        let body = |key: &str| match answer.get(key) {
            Some(Value::String(body)) => Ok(Some(body.as_bytes())),
            None | Some(Value::Null) => Ok(None),
            Some(_) => Err(wrong("an answer is the text of a body, or null")),
        };
        let served = body("interface")?.map(<[u8]>::to_vec);
        adding.take(&base, served, body("source")?)?;
    }
    let written = adding.written();
    let files: Vec<Value> = written
        .files
        .into_iter()
        .map(|(path, bytes)| json!([path, String::from_utf8_lossy(&bytes)]))
        .collect();
    let add = (!written.entries.is_empty()).then(|| {
        let entries = written.entries.into_iter().map(Value::Object);
        Value::Array(
            std::iter::once("dependencies".into())
                .chain(entries)
                .collect(),
        )
    });
    let set = written
        .height
        .map(|(index, height)| json!([["dependencies", index, "publish_height"], height]));
    Ok(json!({"files": files, "add": add, "set": set, "written": written.lines}))
}

// The output of `import` for an input, both JSON.
pub fn import(input: &str) -> String {
    match importing(input) {
        Ok(out) => out.to_string(),
        Err(failure) => {
            let diagnostics: Vec<String> = failure.0.iter().map(Diagnostic::json).collect();
            format!(r#"{{"diagnostics":[{}]}}"#, diagnostics.join(","))
        }
    }
}
// A Clarity contract imported as `lucidc import` imports it (import/project.rs): a deployed one, as
// far as the answers of the input go, or a file; the contract to fetch next, or the project. The
// input is read as JSON without a type of its own, as `deps`'s.
fn importing(input: &str) -> Result<serde_json::Value, Failure> {
    use crate::import::project::{self, Original};
    use serde_json::{json, Value};
    let cli = |message: String| Stage::Cli.fail(message);
    let wrong = |what: &str| cli(format!("the input of the playground: {what}"));
    let input: Value = serde_json::from_str(input).map_err(|e| wrong(&e.to_string()))?;
    let fields = input.as_object().ok_or_else(|| wrong("not an object"))?;
    let keys = [
        "import",
        "answers",
        "api",
        "file",
        "source",
        "clarity_version",
        "name",
        "interface",
        "dependencies",
        "files",
        "keep_names",
        "allow_abi_change",
        "into",
        "order",
    ];
    if let Some(key) = fields.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(wrong(&format!("unknown field `{key}`")));
    }
    // Into a project (step 17j): its files, by their path from the folder of its manifest,
    // `lucid.json`, as `build` takes them.
    let into = match fields.get("into") {
        None | Some(Value::Null) => None,
        Some(Value::Object(files)) => {
            let mut sources = crate::analysis::Sources::closed();
            let mut texts = std::collections::BTreeMap::new();
            for (path, text) in files {
                let text = text
                    .as_str()
                    .ok_or_else(|| wrong("`into` gives the text of each file"))?;
                sources.open(Path::new(path), text);
                texts.insert(path.clone(), text.to_owned());
            }
            let text = texts
                .get("lucid.json")
                .cloned()
                .ok_or_else(|| wrong("`into` holds lucid.json"))?;
            if fields.contains_key("dependencies") || fields.contains_key("files") {
                return Err(wrong(
                    "with `into`, the project gives the contracts that the file calls",
                ));
            }
            Some((
                project::Target {
                    manifest: PathBuf::from("lucid.json"),
                    shown: "lucid.json".into(),
                    text,
                    sources,
                },
                texts,
            ))
        }
        Some(_) => return Err(wrong("`into` is the files of a project")),
    };
    // The order in which deployed contracts convert into the project (step 23b), as `lucidc import
    // ID… --into` converts them; an id that it refuses before anything is fetched, refused.
    if let Some(order) = fields.get("order") {
        let ids: Option<Vec<String>> = (order.as_array()).and_then(|ids| {
            ids.iter()
                .map(|id| id.as_str().map(str::to_owned))
                .collect()
        });
        let (Some(ids), Some((target, _))) = (ids, &into) else {
            return Err(wrong(
                "`order` is the ids of deployed contracts, with `into`",
            ));
        };
        for id in &ids {
            project::convertible(target, id)?;
        }
        return Ok(json!({"order": project::order(target, &ids)}));
    }
    let text = |key: &str| fields.get(key).and_then(Value::as_str);
    let flag = |key: &str| match fields.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(on)) => Ok(*on),
        Some(_) => Err(wrong(&format!("`{key}` is true or false"))),
    };
    let original = match (text("import"), text("file")) {
        (Some(id), None) => {
            let api = text("api");
            let mut adding = fetch::Add::import(id).map_err(cli)?;
            while let Some((next, caller)) = adding.next().cloned() {
                let base = fetch::node(&next, api);
                let Some(answer) = fields.get("answers").and_then(|a| a.get(&next)) else {
                    let (interface, source) = fetch::urls(&base, &next);
                    let (done, known) = adding.count();
                    return Ok(json!({
                        "next": {"id": next, "caller": caller, "interface": interface, "source": source},
                        "done": done,
                        "known": known,
                    }));
                };
                // A body, or none: the node does not have it.
                let body = |key: &str| match answer.get(key) {
                    Some(Value::String(body)) => Ok(Some(body.as_bytes())),
                    None | Some(Value::Null) => Ok(None),
                    Some(_) => Err(wrong("an answer is the text of a body, or null")),
                };
                let served = body("interface")?.map(<[u8]>::to_vec);
                adding.take(&base, served, body("source")?).map_err(cli)?;
            }
            Original::fetched(id, api, &adding).map_err(cli)?
        }
        (None, Some(file)) => {
            let given = into.as_ref().and_then(|(_, texts)| texts.get(file));
            let source = text("source")
                .or(given.map(String::as_str))
                .ok_or_else(|| wrong("`source` is the text of the file"))?;
            let version = match fields.get("clarity_version") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_u64()
                        .filter(|n| (1..=7).contains(n))
                        .map(|n| n as u8)
                        .ok_or_else(|| cli(format!("--clarity-version takes 1 to 7, not `{v}`")))?,
                ),
            };
            let interface = match fields.get("interface") {
                None | Some(Value::Null) => None,
                Some(given) => {
                    Some(project::interface_given(given.clone(), "the interface").map_err(cli)?)
                }
            };
            let mut deps = vec![];
            for d in fields
                .get("dependencies")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                match (d["name"].as_str(), d["file"].as_str()) {
                    (Some(name), Some(file)) => deps.push((name.to_owned(), file.to_owned())),
                    _ => return Err(wrong("a dependency is {\"name\": …, \"file\": …}")),
                }
            }
            let files = fields.get("files");
            let given = |path: &Path| {
                let path = path.to_string_lossy();
                files
                    .and_then(|f| f.get(path.as_ref()))
                    .and_then(Value::as_str)
            };
            let read = |path: &Path| {
                given(path).map(str::to_owned).ok_or_else(|| {
                    format!("{}: No such file or directory (os error 2)", path.display())
                })
            };
            let beside = |path: &Path| given(path).map(|t| t.as_bytes().to_vec());
            let file = project::File {
                path: file.to_owned(),
                name: project::file_name(file, text("name")),
                source: source.to_owned(),
                version,
                interface,
            };
            if let Some((target, _)) = &into {
                let converting = project::Converting::File {
                    within: Some(project::plain(&file.path)),
                    file,
                    named: text("name").is_some(),
                };
                return converted(
                    target,
                    converting,
                    flag("keep_names")?,
                    flag("allow_abi_change")?,
                );
            }
            Original::file(file, &deps, vec![], &read, &beside).map_err(cli)?
        }
        _ => {
            return Err(wrong(
                "`import`, the id of a deployed contract, or `file`, the path of a Clarity file",
            ))
        }
    };
    if let Some((target, _)) = &into {
        let converting = project::Converting::Deployed(Box::new(original));
        return converted(
            target,
            converting,
            flag("keep_names")?,
            flag("allow_abi_change")?,
        );
    }
    let out = Path::new(&original.name);
    let decided = project::project(
        &original,
        flag("keep_names")?,
        flag("allow_abi_change")?,
        out,
    )?;
    let files = (decided.files.iter())
        .map(|(path, bytes)| json!([path, String::from_utf8_lossy(bytes)]))
        .collect();
    let mut report = project::json_report(&original, &decided, None, Value::Array(files));
    report["written"] = json!(original.lines);
    Ok(report)
}

// A conversion into the project `target` (step 17j), as `lucidc import --into` converts it: the
// report, its `files` the path and the text of each file to write, the manifest first, and
// `removed`, the files that the Lucid replaces.
fn converted(
    target: &crate::import::project::Target,
    converting: crate::import::project::Converting,
    keep_names: bool,
    allow_abi_change: bool,
) -> Result<serde_json::Value, Failure> {
    use crate::import::project;
    use serde_json::json;
    let (original, decided) = project::into(target, converting, keep_names, allow_abi_change)?;
    let files = (decided.files.iter())
        .map(|(path, bytes)| json!([path, String::from_utf8_lossy(bytes)]))
        .collect();
    let mut report =
        project::json_report(&original, &decided, None, serde_json::Value::Array(files));
    report["written"] = json!(original.lines);
    Ok(report)
}

// The output of `own` for an input, both JSON.
pub fn own(input: &str) -> String {
    match owning(input) {
        Ok(out) => out.to_string(),
        Err(failure) => {
            let diagnostics: Vec<String> = failure.0.iter().map(Diagnostic::json).collect();
            format!(r#"{{"diagnostics":[{}]}}"#, diagnostics.join(","))
        }
    }
}
// Contracts of a project made its own as `lucidc own` makes them (import/own.rs), the project given
// as files, as `import`'s `into`.
fn owning(input: &str) -> Result<serde_json::Value, Failure> {
    use crate::import::{own, project};
    use serde_json::{json, Value};
    let wrong = |what: &str| Stage::Cli.fail(format!("the input of the playground: {what}"));
    let input: Value = serde_json::from_str(input).map_err(|e| wrong(&e.to_string()))?;
    let fields = input.as_object().ok_or_else(|| wrong("not an object"))?;
    if let Some(key) = fields
        .keys()
        .find(|k| !["own", "files"].contains(&k.as_str()))
    {
        return Err(wrong(&format!("unknown field `{key}`")));
    }
    let ids: Vec<String> = match fields.get("own") {
        Some(Value::Array(ids)) if ids.iter().all(Value::is_string) => (ids.iter())
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => return Err(wrong("`own` is the list of the ids to make yours")),
    };
    let Some(Value::Object(files)) = fields.get("files") else {
        return Err(wrong("`files` is the files of a project"));
    };
    let mut sources = crate::analysis::Sources::closed();
    for (path, text) in files {
        let text = text
            .as_str()
            .ok_or_else(|| wrong("`files` gives the text of each file"))?;
        sources.open(Path::new(path), text);
    }
    let text = (files.get("lucid.json").and_then(Value::as_str))
        .ok_or_else(|| wrong("`files` holds lucid.json"))?;
    let target = project::Target {
        manifest: PathBuf::from("lucid.json"),
        shown: "lucid.json".into(),
        text: text.to_owned(),
        sources,
    };
    let owned = own::own(&target, &ids)?;
    let files = (owned.files.iter())
        .map(|(path, bytes)| json!([path, String::from_utf8_lossy(bytes)]))
        .collect();
    Ok(own::json_report(&owned, "lucid.json", Value::Array(files)))
}

// The input of `edit`, a manifest and one change, read and made.
fn edit_manifest(input: &str) -> Result<String, String> {
    use serde_json::Value;
    let wrong = |what: &str| format!("the input of the playground: {what}");
    let input: Value = serde_json::from_str(input).map_err(|e| wrong(&e.to_string()))?;
    let fields = input.as_object().ok_or_else(|| wrong("not an object"))?;
    let text = fields
        .get("manifest")
        .and_then(Value::as_str)
        .ok_or_else(|| wrong("`manifest` is the text of the manifest"))?;
    let changes: Vec<(&String, &Value)> = fields.iter().filter(|(k, _)| *k != "manifest").collect();
    // A path of the manifest, its keys as strings and its indexes as numbers.
    let path = |steps: &Value| -> Result<Vec<manifest::Step>, String> {
        let steps = steps.as_array().ok_or_else(|| wrong("a path is a list"))?;
        steps
            .iter()
            .map(|step| match step {
                Value::String(name) => Ok(manifest::Step::Key(name.clone())),
                _ => step
                    .as_u64()
                    .map(|i| manifest::Step::Index(i as usize))
                    .ok_or_else(|| wrong(&format!("not a key nor an index: {step}"))),
            })
            .collect()
    };
    let edited = match changes[..] {
        [(change, Value::Array(args))] => match (change.as_str(), &args[..]) {
            ("add", [Value::String(list), entries @ ..])
                if !entries.is_empty() && entries.iter().all(Value::is_object) =>
            {
                let entries: Vec<String> = entries
                    .iter()
                    .filter_map(Value::as_object)
                    .map(manifest::entry_text)
                    .collect();
                manifest::with_entries(text, list, &entries)
            }
            ("set", [at, value]) => manifest::with_value(text, &path(at)?, value),
            ("remove", _) => manifest::without(text, &path(&Value::Array(args.clone()))?),
            _ => {
                return Err(wrong(&format!(
                    "`{change}` is not a change of the manifest"
                )))
            }
        },
        _ => return Err(wrong("one change: add, set or remove")),
    };
    edited.map_err(|e| format!("lucid.json: {e}"))
}

// What an entry gives: its contracts and its diagnostics, and whether Clarinet validated them.
type Built = ((Vec<serde_json::Value>, Vec<Diagnostic>), bool);
fn output(
    result: serde_json::Result<Built>,
    deployed: Option<(Vec<serde_json::Value>, Vec<String>)>,
) -> String {
    let ((contracts, diagnostics), validated) = result.unwrap_or_else(|e| {
        let refusal = Diagnostic::error(Stage::Cli, format!("the input of the playground: {e}"));
        ((vec![], vec![refusal]), false)
    });
    // Each diagnostic as `--message-format json` writes it, its fields in their order.
    let diagnostics: Vec<String> = diagnostics.iter().map(Diagnostic::json).collect();
    let deployed = deployed
        .map(|(d, order)| {
            let (d, order) = (serde_json::Value::Array(d), serde_json::Value::from(order));
            format!(r#","dependencies":{d},"order":{order}"#)
        })
        .unwrap_or_default();
    format!(
        r#"{{"validated":{validated},"contracts":{},"diagnostics":[{}]{deployed}}}"#,
        serde_json::Value::Array(contracts),
        diagnostics.join(",")
    )
}
// The contracts of the output: name, file and Clarity, and the annotated copy of the Clarity when
// it differs; the functions that the run panel calls, and the catalogue of the errors that it
// names, when the build gives it.
fn contracts_of(contracts: &[Contract], catalogues: &Catalogues) -> Vec<serde_json::Value> {
    contracts
        .iter()
        .map(|c| {
            let mut out = serde_json::json!({
                "name": c.name,
                "file": c.path.display().to_string(),
                "clarity": c.built.program.text,
                "functions": functions_of(c),
            });
            if c.built.probe.text != c.built.program.text {
                out["annotated"] = c.built.probe.text.clone().into();
            }
            if let Some(errors) = catalogues.get(&c.name) {
                out["errors"] = errors.clone();
            }
            out
        })
        .collect()
}
// The error catalogue of each contract of a build, by its deployment name (step 21e): that of its
// reference (reference.rs), by value, each error by its names, its value in both languages,
// whether it is an error code, and the summary of its doc, each link as code.
type Catalogues = BTreeMap<String, serde_json::Value>;
fn catalogue(r: &reference::Reference) -> serde_json::Value {
    (r.errors.iter())
        .map(|e| {
            serde_json::json!({ "name": e.name, "clarity": e.clarity, "value": e.value,
                "code": e.code, "summary": e.summary() })
        })
        .collect()
}
// The public and read-only functions of a contract written in Lucid, those of a `clarity` block
// left out: their reference (reference.rs), with their Lucid names and those they publish, and
// their types as the type checker infers them, in the interface that Clarinet writes.
fn functions_of(c: &Contract) -> Vec<serde_json::Value> {
    (reference::functions(&c.module, &c.interface).into_iter())
        .filter(|f| !f.clarity_block)
        .map(|f| {
            let args = (f.args.into_iter())
                .map(|a| argument(a.name, &a.clarity, serde_json::json!(a.ty)))
                .collect();
            let result = serde_json::json!(f.result);
            function(f.name, &f.clarity, &f.access, args, result)
        })
        .collect()
}
// A function of the run panel, and a parameter.
fn function(
    name: String,
    clarity: &str,
    access: &str,
    args: Vec<serde_json::Value>,
    result: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({ "name": name, "clarity": clarity, "access": access, "args": args, "result": result })
}
fn argument(name: String, clarity: &str, ty: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "name": name, "clarity": clarity, "type": ty })
}
// A type of an interface, and how each language writes it (reference.rs).
fn typed(abi: &serde_json::Value, lucid: Option<String>) -> serde_json::Value {
    serde_json::json!(reference::typed(abi, lucid))
}
// The Clarity dependencies of a manifest, each with its public and read-only functions: those of
// its interface, beside it, when it holds them, or those of its source, their results unknown;
// each named in Lucid as a source calls it (`get_last_token_id`), between backticks when no Lucid
// spelling gives its name.
fn dependencies_of(setup: &manifest::Setup, modules: &modules::Modules) -> Vec<serde_json::Value> {
    let read = |path: &Path| modules.sources.read(path).ok();
    let functions = |path: &Path| match read(&path.with_extension("json")) {
        Some(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(interface) if interface["functions"].is_array() => Some(interfaced(&interface)),
            _ => read(path).map(|source| from_source(&source)),
        },
        None => read(path).map(|source| from_source(&source)),
    };
    setup
        .deps
        .iter()
        .map(|(id, path)| {
            let functions = functions(path).unwrap_or_default();
            serde_json::json!({ "name": id, "functions": functions })
        })
        .collect()
}
// The order in which the page's check deploys the project, as `lucidc build` has Clarinet publish
// it (clarinet.rs, `check_order`): its Clarity dependencies and its contracts, each by its id, a
// contract of the project or a local dependency at the deployer's address. A dependency at the id
// of a contract of the project gives way to it, as in validate.rs.
fn order_of(
    setup: &manifest::Setup,
    contracts: &[Contract],
    modules: &modules::Modules,
) -> Vec<String> {
    let id = |name: &str| match names::contract_id(name) {
        true => name.to_owned(),
        false => format!("{}.{name}", clarinet::SIMNET_DEPLOYER),
    };
    let built: Vec<(String, String)> = contracts
        .iter()
        .map(|c| (id(&c.name), c.built.program.text.clone()))
        .collect();
    let mut own: BTreeSet<String> = built.iter().map(|(id, _)| id.clone()).collect();
    let mut sources = vec![];
    for (name, path) in &setup.deps {
        let Ok(source) = modules.sources.read(path) else {
            continue;
        };
        if own.contains(&id(name)) {
            continue;
        }
        if !name.contains('.') {
            own.insert(id(name));
        }
        sources.push((id(name), source));
    }
    sources.extend(built);
    clarinet::check_order(
        &sources,
        &clarinet::Order {
            own,
            heights: &setup.heights,
        },
    )
}
// The functions of an interface as Clarinet writes it.
fn interfaced(interface: &serde_json::Value) -> Vec<serde_json::Value> {
    let listed = interface["functions"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let callable = listed.iter().filter(|f| f["access"] != "private");
    callable
        .map(|f| {
            let clarity = f["name"].as_str().unwrap_or_default();
            let args = f["args"].as_array().map_or(&[][..], Vec::as_slice).iter();
            let args = args.map(|a| {
                let name = a["name"].as_str().unwrap_or_default();
                argument(names::writing(name), name, typed(&a["type"], None))
            });
            let result = typed(&f["outputs"]["type"], None);
            let access = f["access"].as_str().unwrap_or_default();
            function(
                names::designated_writing(clarity),
                clarity,
                access,
                args.collect(),
                result,
            )
        })
        .collect()
}
// The functions of a Clarity source, as the compiler reads them: their parameters typed, their
// results unknown.
fn from_source(source: &str) -> Vec<serde_json::Value> {
    let Some(read) = names::Interface::from_clarity(source) else {
        return vec![];
    };
    let functions = read.signatures.functions.iter();
    functions
        .map(|(clarity, signature)| {
            let args = signature.params.iter().map(|(lucid, ty)| {
                // The reader names a parameter by the Lucid writing of its Clarity name.
                let name = (lucid.strip_prefix('`').and_then(|n| n.strip_suffix('`')))
                    .map_or_else(|| names::publish(lucid), str::to_owned);
                argument(lucid.clone(), &name, typed(&types::interface(ty), None))
            });
            let access = if read.read_only.contains(clarity) {
                "read_only"
            } else {
                "public"
            };
            let result = typed(&types::interface(&signature.result), None);
            function(
                names::designated_writing(clarity),
                clarity,
                access,
                args.collect(),
                result,
            )
        })
        .collect()
}

fn run(input: Input) -> (Vec<serde_json::Value>, Vec<Diagnostic>) {
    let emission = match input.doc_comments.as_deref().map(docs::Mode::parse) {
        None => docs::Mode::None,
        Some(Some(mode)) => mode,
        Some(None) => {
            let mode = input.doc_comments.unwrap_or_default();
            let refusal =
                format!("doc_comments takes none (the default), summary or full, not `{mode}`");
            return (vec![], vec![Diagnostic::error(Stage::Cli, refusal)]);
        }
    };
    let mut modules = modules::Modules::default();
    modules.sources = analysis::Sources::closed();
    for (file, text) in &input.files {
        modules.sources.open(Path::new(file), text.as_str());
    }
    let file = PathBuf::from(&input.file);
    modules.sources.open(&file, input.source);
    let version = clarity_version(EPOCH).expect("the target");
    let deps = input
        .dependencies
        .into_iter()
        .map(|d| (d.name, PathBuf::from(d.file)))
        .collect();
    match compile_input(
        &file,
        input.contract_name,
        deps,
        version,
        emission,
        &mut modules,
    ) {
        Ok((contracts, _, _)) => {
            let warnings = warnings_of(&contracts[..1], &modules.warnings);
            (contracts_of(&contracts, &Catalogues::new()), warnings)
        }
        Err(failure) => (vec![], failure.0),
    }
}

// A module given with the files it imports, checked alone (lib.rs, `module_warnings`): its errors,
// or its warnings and those of the files it reads.
fn run_module(input: Input) -> (Vec<serde_json::Value>, Vec<Diagnostic>) {
    let mut modules = modules::Modules::default();
    modules.sources = analysis::Sources::closed();
    for (file, text) in &input.files {
        modules.sources.open(Path::new(file), text.as_str());
    }
    let file = PathBuf::from(&input.file);
    modules.sources.open(&file, input.source);
    // The contracts that it calls (v0.23, step 23k), as `lucidc check Math.luc --dep` gives them.
    let (lucid, deps): (Vec<_>, Vec<_>) = (input.dependencies.into_iter())
        .map(|d| (d.name, PathBuf::from(d.file)))
        .partition(|(_, path)| path.extension().is_some_and(|e| e == "luc"));
    crate::known_to_modules(&mut modules, lucid.iter().map(|(n, _)| n), &deps);
    match crate::module_warnings(&file, &mut modules) {
        Ok(warnings) => (vec![], warnings),
        Err(failure) => (vec![], failure.0),
    }
}

// A project, as `lucidc build` builds it (project.rs, `compile_project`): its contracts and their
// warnings, refused under `deny_warnings`; with what Clarinet's check found, its errors or its
// lints, read as the command line reads `clarinet check` (clarinet.rs, validate.rs). Whether
// Clarinet validated the contracts.
fn build_project(
    project: Project,
    reading: Reading,
    dependencies: &mut Vec<serde_json::Value>,
    order: &mut Vec<String>,
) -> Built {
    let mut modules = modules::Modules::default();
    if reading != Reading::Disk {
        modules.sources = analysis::Sources::closed();
    }
    for (file, text) in &project.files {
        modules.sources.open(Path::new(file), text.as_str());
    }
    let keep = reading == Reading::Page;
    if keep {
        given(&project.files);
    }
    let manifest = Path::new(&project.manifest);
    let root = manifest.parent().unwrap_or(Path::new(""));
    let built = project_contracts(manifest, &mut modules, keep);
    let (mut contracts, setup, catalogues) = match built {
        Ok(built) => built,
        Err(failure) => return ((vec![], failure.0), false),
    };
    *dependencies = dependencies_of(&setup, &modules);
    *order = order_of(&setup, &contracts, &modules);
    let mut validated = false;
    if let Some(found) = &project.clarinet {
        // As validate.rs: the contracts, then their annotated copies once Clarinet accepts the
        // contracts, if one differs; the lints of the contracts once it accepts both.
        let annotated = contracts
            .iter()
            .any(|c| c.built.probe.text != c.built.program.text);
        let checked = files(found);
        let program = reported(&checked);
        let copies = project.clarinet_annotated.as_ref().filter(|_| annotated);
        let copies = copies.map(files);
        let copied = copies.as_deref().map(reported);
        // The text of a Clarity dependency that Clarinet checked, or of a SIP trait.
        let read = |r: &Reported| {
            let given = setup.deps.iter().find(|(id, _)| id == r.name);
            let text = given.and_then(|(_, path)| modules.sources.read(path).ok());
            let shipped = crate::names::SHIPPED.iter().find(|(id, ..)| *id == r.name);
            text.or_else(|| shipped.map(|(_, source, _)| (*source).to_owned()))
                .unwrap_or_default()
        };
        let errors = if clarinet::refuses(&program) {
            clarinet::errors(&program, &contracts, &setup.deps, false, read)
        } else if let Some(copied) = copied.as_deref().filter(|c| clarinet::refuses(c)) {
            clarinet::errors(copied, &contracts, &setup.deps, true, read)
        } else {
            vec![]
        };
        if !errors.is_empty() {
            // A build refused by Clarinet: its errors, then the warnings of Lucid, never refused
            // by `deny_warnings` (lib.rs, `with_warnings`); the Clarity that it refused.
            let warnings = warnings_of(&contracts, &modules.warnings);
            let diagnostics = errors.into_iter().chain(warnings).collect();
            let built = contracts_of(&contracts, &catalogues);
            let built = originals(built, &contracts, &setup, &modules, root);
            return ((built, diagnostics), false);
        }
        let lints = clarinet::lints(&program, &contracts);
        crate::relay(&mut contracts, &lints);
        validated = !annotated || copied.is_some();
    }
    let mut warnings = warnings_of(&contracts, &modules.warnings);
    if setup.deny_warnings && !warnings.is_empty() {
        warnings.push(crate::deny_refusal(warnings.len()));
        return ((vec![], warnings), false);
    }
    let built = contracts_of(&contracts, &catalogues);
    let built = originals(built, &contracts, &setup, &modules, root);
    ((built, warnings), validated)
}
// A contract converted from a deployed one (v0.17, step 17l), which its first line says, `//
// Imported from SP….vault.`, whose original's interface the project holds: beside the dependency
// of that id, or, once the original has left the project (a conversion into it, step 17m),
// `deps/ID.json`, which no entry lists. `"original": {"id": …, "same_interface": …}`, whether the
// interface that the type checker gives it now is the original's, as the import compares them.
// Computed at each build, never written: an edit that changes the interface takes it away.
fn originals(
    mut built: Vec<serde_json::Value>,
    contracts: &[Contract],
    setup: &manifest::Setup,
    modules: &modules::Modules,
    root: &Path,
) -> Vec<serde_json::Value> {
    for (out, c) in built.iter_mut().zip(contracts) {
        let first = modules.sources.read(&c.path).ok();
        let id = first
            .as_deref()
            .and_then(crate::import::project::provenance_id);
        let Some(id) = id else { continue };
        let path = match setup.deps.iter().find(|(name, _)| *name == id) {
            Some((_, source)) => source.with_extension("json"),
            None => root.join(format!("deps/{id}.json")),
        };
        let interface = (modules.sources.read(&path).ok())
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .filter(|i| i["functions"].is_array());
        if let Some(theirs) = interface {
            let same = crate::import::project::same_interface(&c.interface, &theirs);
            out["original"] = serde_json::json!({ "id": id, "same_interface": same });
        }
    }
    built
}
// What Clarinet's check found, by contract, as `clarinet check` names the files that it checks:
// `contracts/NAME.clar`, or `.cache/requirements/ID.clar` for a deployed contract; in the order
// of those paths, as the command line reads them.
fn files(found: &Found) -> Vec<(String, &str, &[serde_json::Value])> {
    let mut files: Vec<_> = found
        .iter()
        .map(|(name, diagnostics)| {
            let file = if name.contains('.') {
                format!(".cache/requirements/{name}.clar")
            } else {
                format!("contracts/{name}.clar")
            };
            (file, name.as_str(), diagnostics.as_slice())
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}
fn reported<'a>(files: &'a [(String, &'a str, &'a [serde_json::Value])]) -> Vec<Reported<'a>> {
    files
        .iter()
        .map(|(file, name, diagnostics)| Reported {
            name,
            file,
            diagnostics,
        })
        .collect()
}
// The manifest at `path` read and set up, then every contract that it lists read and compiled.
fn project_contracts(
    path: &Path,
    modules: &mut modules::Modules,
    keep_analysis: bool,
) -> Result<(Vec<Contract>, manifest::Setup, Catalogues), Failure> {
    let text = modules
        .sources
        .read(path)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let setup = manifest::setup(path, &text, None, false)?;
    // As lib.rs compiles them (`gathered`, `compile`), the analysis kept for the hover and the
    // completion on the way (`keep`). When a contract does not parse, the build fails with the
    // errors of each one, and the others are analysed for the hover and the completion alone,
    // knowing it by its name, as the language server analyses them.
    let read = manifest::read(&setup, modules);
    let names: Vec<String> = (setup.contracts.iter().zip(&read))
        .filter(|(_, r)| r.is_err())
        .map(|((name, _), _)| name.clone())
        .collect();
    let (parsed, failed): (Vec<_>, Vec<_>) = read.into_iter().partition(Result::is_ok);
    let parsed: Vec<crate::Parsed> = parsed.into_iter().flatten().collect();
    let failure = crate::gathered(failed).err();
    let unread = if failure.is_some() { names } else { vec![] };
    let places = (setup.deps.iter().cloned())
        .chain(parsed.iter().map(|p| (p.name.clone(), p.path.clone())))
        .collect();
    let analysed = analysis::analyse(
        parsed,
        &unread,
        &setup.deps,
        setup.version,
        Some(&setup),
        &modules.sources,
    );
    let catalogues = keep(
        analysed.as_deref().ok(),
        &modules.libraries,
        places,
        keep_analysis,
    );
    if let Some(failure) = failure {
        return Err(failure);
    }
    let contracts = analysis::outcome(analysed?, &modules.warnings, usize::MAX)?;
    Ok((contracts, setup, catalogues))
}

// What the last build kept (v0.21, step 21c), which `hover` and `complete` read as the language
// server reads its own (ide.rs): the files of the project, as `build` gave them; the index of each
// file that its analysis read, with the text it read, one that the analysis did not reach keeping
// that of its last analysis, so that a line being typed completes from it; and where its
// contracts and dependencies are, by their names. Each path as the page names it, `./` and `..`
// folded. A new instance of the module, after a trap, has nothing until its first build.
#[derive(Default)]
struct Kept {
    texts: BTreeMap<PathBuf, String>,
    indexes: BTreeMap<PathBuf, (String, Rc<Index>)>,
    places: BTreeMap<String, PathBuf>,
}
thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
}
impl ide::Workspace for Kept {
    fn text(&self, path: &Path) -> Option<String> {
        self.texts.get(&plain(path)).cloned()
    }
    fn analysed(&self, path: &Path) -> Option<(String, Rc<Index>)> {
        self.indexes.get(&plain(path)).cloned()
    }
    fn place(&self, _: &Path, contract: &Deployed) -> Option<PathBuf> {
        let id = match &contract.address {
            Some(address) => format!("{address}.{}", contract.name),
            None => contract.name.clone(),
        };
        self.places.get(&id).cloned()
    }
}
// A path with its `.` and its `name/..` folded, as the page names the files (project.js, `plain`).
fn plain(path: &Path) -> PathBuf {
    let mut out: Vec<&std::ffi::OsStr> = vec![];
    for step in path.iter() {
        match step.to_str() {
            Some(".") => {}
            Some("..") if out.last().is_some_and(|last| *last != "..") => {
                out.pop();
            }
            _ => out.push(step),
        }
    }
    out.iter().collect()
}
// The files of a build, kept before it reads them; the index of a file that it does not hold
// goes.
fn given(files: &BTreeMap<String, String>) {
    KEPT.with_borrow_mut(|kept| {
        kept.texts = (files.iter())
            .map(|(path, text)| (plain(Path::new(path)), text.clone()))
            .collect();
        let texts = &kept.texts;
        kept.indexes.retain(|path, _| texts.contains_key(path));
        kept.places.clear();
    });
}
// What the analysis of a build gives: the index of each file analysed, and the contracts read
// and the dependencies by their names; and the error catalogue of each contract analysed, from
// the reference that its index reads.
// `remember`: false for a build that keeps nothing, an agent's tool (step 22h).
fn keep(
    analysed: Option<&[analysis::Analysed]>,
    libraries: &[analysis::Analysed],
    places: Vec<(String, PathBuf)>,
    remember: bool,
) -> Catalogues {
    let analysed = analysed.unwrap_or_default();
    let references = ide::references(analysed);
    if remember {
        let mut indexes = ide::indexed(analysed, &references);
        // The libraries with functions, each checked alone (v0.23, step 23i).
        indexes.extend(ide::libraries(libraries));
        KEPT.with_borrow_mut(|kept| {
            for (path, text, index) in indexes {
                kept.indexes.insert(plain(&path), (text, Rc::new(index)));
            }
            kept.places = (places.into_iter())
                .map(|(name, path)| (name, plain(&path)))
                .collect();
        });
    }
    (references.iter())
        .map(|r| (r.name.clone(), catalogue(r)))
        .collect()
}

// The input of `hover` and `complete`: a place in a file of the last build, its line and column
// from 1, the column in characters; and the text of the file in the editor, which may be ahead of
// the build (optional for `hover`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    file: String,
    line: usize,
    column: usize,
    text: Option<String>,
}
// The path asked, its text and the byte of the place, the text given kept for the file.
fn asked(input: &str) -> Option<(PathBuf, String, usize)> {
    let asked = serde_json::from_str::<Asked>(input).ok()?;
    let path = plain(Path::new(&asked.file));
    let text = KEPT.with_borrow_mut(|kept| match asked.text {
        Some(text) if kept.texts.contains_key(&path) => {
            kept.texts.insert(path.clone(), text.clone());
            Some(text)
        }
        _ => kept.texts.get(&path).cloned(),
    })?;
    let at = Position::at_line(&text, asked.line, asked.column).offset;
    Some((path, text, at))
}
// A range of a text, as the diagnostics give theirs.
fn range(text: &str, at: usize, end: usize) -> serde_json::Value {
    serde_json::json!({ "start": Position::of(text, at), "end": Position::of(text, end) })
}
// The output of `hover` for an input, both JSON: the hover of the name at the place, as the
// language server gives it, and its range; `{}` when there is none.
pub fn hover(input: &str) -> String {
    let found = asked(input).and_then(|(path, text, at)| {
        let found = KEPT.with_borrow(|kept| ide::hover(kept, &path, at))?;
        Some(serde_json::json!({ "markdown": found.markdown, "range": range(&text, found.at, found.end) }))
    });
    found.map_or_else(|| "{}".to_owned(), |found| found.to_string())
}
// The output of `complete` for an input, both JSON: what may be written at the place, as the
// language server proposes it, and the range of the word being written, which an item replaces;
// `{}` in a comment or a string.
pub fn complete(input: &str) -> String {
    let found = asked(input).and_then(|(path, text, at)| {
        let (start, items) = KEPT.with_borrow(|kept| ide::completion(kept, &path, &text, at))?;
        let items: Vec<serde_json::Value> = (items.into_iter())
            .map(|i| serde_json::json!({ "label": i.label, "kind": i.kind.name(), "detail": i.detail }))
            .collect();
        Some(serde_json::json!({ "items": items, "range": range(&text, start, at) }))
    });
    found.map_or_else(|| "{}".to_owned(), |found| found.to_string())
}

// The functions of the WebAssembly module.
#[cfg(target_arch = "wasm32")]
mod exports {
    #[no_mangle]
    pub extern "C" fn lucid_alloc(len: usize) -> *mut u8 {
        let mut buffer = std::mem::ManuallyDrop::new(Vec::<u8>::with_capacity(len));
        buffer.as_mut_ptr()
    }
    // Each takes the input written at `ptr` by the caller, `len` bytes from `lucid_alloc(len)`.
    #[no_mangle]
    pub extern "C" fn lucid_compile(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::compile)
    }
    #[no_mangle]
    pub extern "C" fn lucid_build(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::build)
    }
    #[no_mangle]
    pub extern "C" fn lucid_edit(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::edit)
    }
    #[no_mangle]
    pub extern "C" fn lucid_deps(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::deps)
    }
    #[no_mangle]
    pub extern "C" fn lucid_linter(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::linter)
    }
    #[no_mangle]
    pub extern "C" fn lucid_value(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::value)
    }
    #[no_mangle]
    pub extern "C" fn lucid_format(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::format)
    }
    #[no_mangle]
    pub extern "C" fn lucid_import(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::import)
    }
    #[no_mangle]
    pub extern "C" fn lucid_own(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::own)
    }
    #[no_mangle]
    pub extern "C" fn lucid_hover(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::hover)
    }
    #[no_mangle]
    pub extern "C" fn lucid_complete(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, super::complete)
    }
    #[no_mangle]
    pub extern "C" fn lucid_docs_load(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, crate::manual::load_entry)
    }
    #[no_mangle]
    pub extern "C" fn lucid_docs_search(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, crate::manual::search_entry)
    }
    #[no_mangle]
    pub extern "C" fn lucid_docs_read(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, crate::manual::read_entry)
    }
    #[no_mangle]
    pub extern "C" fn lucid_tools(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, crate::tools::web_tools)
    }
    #[no_mangle]
    pub extern "C" fn lucid_call(ptr: *mut u8, len: usize) -> *mut u8 {
        reply(ptr, len, crate::tools::web_call)
    }
    // The output of `entry` for the input at `ptr`, after its length.
    fn reply(ptr: *mut u8, len: usize, entry: fn(&str) -> String) -> *mut u8 {
        let input = unsafe { Vec::from_raw_parts(ptr, len, len) };
        let output = entry(&String::from_utf8_lossy(&input));
        let mut buffer = Vec::with_capacity(4 + output.len());
        buffer.extend_from_slice(&(output.len() as u32).to_le_bytes());
        buffer.extend_from_slice(output.as_bytes());
        std::mem::ManuallyDrop::new(buffer.into_boxed_slice()).as_mut_ptr()
    }
    #[no_mangle]
    pub extern "C" fn lucid_free(ptr: *mut u8, len: usize) {
        drop(unsafe { Vec::from_raw_parts(ptr, len, len) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(input: serde_json::Value) -> serde_json::Value {
        serde_json::from_str(&compile(&input.to_string())).expect("JSON")
    }

    // A contract and the file it imports, given as text: the Clarity of the command line,
    // unvalidated, and the warning of the input at its range.
    #[test]
    fn a_source_and_its_imports_compile_as_on_the_command_line() {
        let found = output(serde_json::json!({
            "file": "Playground.luc",
            "source": "import { CAP } from \"./lib/Caps.luc\";\ncontract Playground {\n    readonly fn cap(): uint { let unused = 1; return CAP; }\n}\n",
            "files": {"lib/Caps.luc": "const CAP = 3u;\n"},
        }));
        assert_eq!(found["validated"], false);
        assert_eq!(found["contracts"][0]["name"], "playground");
        let clarity = found["contracts"][0]["clarity"].as_str().unwrap();
        assert!(clarity.contains("(define-constant CAP u3)"), "{clarity}");
        let warning = &found["diagnostics"][0];
        assert_eq!(warning["name"], "unused-binding");
        assert_eq!(warning["file"], "Playground.luc");
        assert_eq!(warning["range"]["start"]["line"], 3);
    }

    // A refusal: no contract, the error at its range; an import that is not given; an input
    // that is not the playground's.
    #[test]
    fn a_refusal_gives_the_diagnostics_of_the_command_line() {
        let found = output(serde_json::json!({
            "file": "Refused.luc",
            "source": "contract Refused {\n    readonly fn f(): uint { return true; }\n}\n",
        }));
        assert_eq!(found["contracts"], serde_json::json!([]));
        assert_eq!(found["diagnostics"][0]["origin"], "types");
        let found = output(serde_json::json!({
            "file": "Alone.luc",
            "source": "import { X } from \"./missing-from-the-playground.luc\";\ncontract Alone {}\n",
        }));
        assert_eq!(found["diagnostics"][0]["origin"], "imports");
        let found = output(serde_json::json!({"source": "contract A {}"}));
        assert_eq!(found["diagnostics"][0]["origin"], "cli");
        assert!(found["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("missing field `file`"));
    }

    fn built(input: serde_json::Value) -> serde_json::Value {
        serde_json::from_str(&build(&input.to_string())).expect("JSON")
    }

    // A project given as files, built as `lucidc build` builds it, Clarinet apart: its contracts
    // in the order of the manifest, a module imported from a folder, a Clarity dependency outside
    // the folder of the manifest, the warnings; then `deny_warnings`, a manifest refused, a source
    // and a manifest that the project does not hold, an input that is not the playground's. The
    // errors of the manifest stand at their place in it.
    #[test]
    fn a_project_builds_as_on_the_command_line() {
        let eta = "import { CAP } from \"./lib/Caps.luc\";\nimport service from .service;\n\
                   contract Eta {\n    readonly fn cap(): uint { return CAP; }\n    \
                   readonly fn price(): Result<uint, uint> { return service.price(); }\n}\n";
        let zeta = "contract Zeta {\n    readonly fn f(): uint { let unused = 1; return 2; }\n}\n";
        let project = |manifest: &str| {
            serde_json::json!({"files": {
                "lucid.json": manifest,
                "src/Eta.luc": eta,
                "src/lib/Caps.luc": "const CAP = 5u;\n",
                "src/Zeta.luc": zeta,
                "../deps/service.clar": "(define-read-only (price) (ok u7))\n",
            }})
        };
        let contracts = r#""contracts": [{"name": "zeta", "source": "src/Zeta.luc"},
            {"name": "eta", "source": "src/Eta.luc"}],
            "dependencies": [{"name": "service", "source": "../deps/service.clar"}]"#;
        let found = built(project(&format!("{{{contracts}}}")));
        assert_eq!(found["validated"], false);
        assert_eq!(found["contracts"][0]["name"], "zeta");
        assert_eq!(found["contracts"][1]["name"], "eta");
        assert_eq!(found["contracts"][1]["file"], "src/Eta.luc");
        let clarity = found["contracts"][1]["clarity"].as_str().unwrap();
        assert!(clarity.contains("(define-constant CAP u5)"), "{clarity}");
        assert!(
            clarity.contains("(contract-call? .service price)"),
            "{clarity}"
        );
        assert_eq!(found["diagnostics"][0]["name"], "unused-binding");
        assert_eq!(found["diagnostics"][0]["file"], "src/Zeta.luc");
        assert_eq!(found["diagnostics"].as_array().unwrap().len(), 1);

        let found = built(project(&format!(
            r#"{{"deny_warnings": true, {contracts}}}"#
        )));
        assert_eq!(found["contracts"], serde_json::json!([]));
        assert_eq!(found["diagnostics"][1]["origin"], "lint");
        let refusal = found["diagnostics"][1]["message"].as_str().unwrap();
        assert!(
            refusal.starts_with("compilation refused: 1 warning"),
            "{refusal}"
        );

        // The errors of the manifest stand at their place in it (v0.16, step 16b-1).
        let range = |found: &serde_json::Value| {
            let range = &found["diagnostics"][0]["range"];
            let at = |end: &str| range[end]["offset"].as_u64().unwrap() as usize;
            (at("start"), at("end"))
        };
        let pinned = format!(r#"{{"lucidc": "0.1.0", {contracts}}}"#);
        let found = built(project(&pinned));
        assert_eq!(found["diagnostics"][0]["origin"], "project");
        assert_eq!(found["diagnostics"][0]["file"], "lucid.json");
        let refusal = found["diagnostics"][0]["message"].as_str().unwrap();
        assert!(
            refusal.starts_with("this project pins lucidc 0.1.0"),
            "{refusal}"
        );
        let (start, end) = range(&found);
        assert_eq!(&pinned[start..end], "\"0.1.0\"");

        let missing = r#"{"contracts": [{"name": "gone", "source": "src/Gone.luc"}]}"#;
        let found = built(project(missing));
        assert_eq!(found["diagnostics"][0]["file"], "lucid.json");
        let refusal = found["diagnostics"][0]["message"].as_str().unwrap();
        assert_eq!(
            refusal,
            "src/Gone.luc: No such file or directory (os error 2)"
        );
        let (start, end) = range(&found);
        assert_eq!(&missing[start..end], "\"src/Gone.luc\"");
        // A Clarity dependency that the project lacks, refused at its source (v0.16, step
        // 16b-2), as natively, where Clarinet's workspace found it missing.
        let lacking = format!(
            "{{{}}}",
            contracts.replace("../deps/service.clar", "deps/gone.clar")
        );
        let found = built(project(&lacking));
        assert!(found["contracts"].as_array().unwrap().is_empty());
        let refusal = found["diagnostics"][0]["message"].as_str().unwrap();
        assert_eq!(
            refusal,
            "deps/gone.clar: No such file or directory (os error 2)"
        );
        let (start, end) = range(&found);
        assert_eq!(&lacking[start..end], "\"deps/gone.clar\"");
        let found = built(serde_json::json!({"manifest": "elsewhere/lucid.json", "files": {}}));
        let refusal = found["diagnostics"][0]["message"].as_str().unwrap();
        assert_eq!(
            refusal,
            "elsewhere/lucid.json: No such file or directory (os error 2)"
        );
        let found = built(serde_json::json!({"manifest": "lucid.json"}));
        assert_eq!(found["diagnostics"][0]["origin"], "cli");
    }

    // What Clarinet's check found, given to `build` (v0.16, step 16f), read as `lucidc build`
    // reads the report of `clarinet check`: a lint relayed at the Lucid declaration, then silenced
    // by `@allow`, and an `@allow` that silences nothing; an error at the Lucid source of the
    // flagged Clarity, the Clarity still given; an error of a Clarity dependency in its file; an
    // annotated copy refused once the contracts are accepted. `linter`, the lints that a build
    // turns off.
    #[test]
    fn what_clarinet_found_is_placed_as_lucidc_build_places_it() {
        let source = "contract Zeta {\n    const SPARE = 5u;\n    readonly fn one(x: uint): uint {\n        return clarity<uint> { (+ x u1) };\n    }\n}\n";
        let project = |source: &str, clarinet: serde_json::Value| {
            built(serde_json::json!({"files": {
                "lucid.json": r#"{"contracts": [{"name": "zeta", "source": "src/Zeta.luc"}],
                    "dependencies": [{"name": "feed", "source": "deps/feed.clar"}]}"#,
                "src/Zeta.luc": source,
                "deps/feed.clar": "(define-read-only (price)\n  (ok (+ u1 1)))\n",
            }, "clarinet": clarinet, "clarinet_annotated": {}}))
        };
        let first = project(source, serde_json::json!({}));
        assert_eq!(first["validated"], true);
        let clarity = first["contracts"][0]["clarity"].as_str().unwrap();
        // A span of the generated contract: the line and the columns of `part` in it.
        let span = |part: &str| {
            let (line, text) = (clarity.lines().enumerate())
                .find(|(_, l)| l.contains(part))
                .unwrap();
            let column = text.find(part).unwrap() + 1;
            serde_json::json!([{"start_line": line + 1, "start_column": column,
                "end_line": line + 1, "end_column": column + part.chars().count() - 1}])
        };
        let unused = serde_json::json!({"zeta": [{"level": "Warning", "lint_name": "unused_const",
            "message": "constant `SPARE` never used", "spans": span("(define-constant SPARE u5)"),
            "suggestion": "Remove this expression"}]});
        let found = project(source, unused.clone());
        assert_eq!(found["validated"], true);
        let warning = &found["diagnostics"][0];
        assert_eq!(warning["name"], "clarinet:unused_const");
        assert_eq!(warning["origin"], "clarinet");
        assert_eq!(warning["range"]["start"]["line"], 2);
        assert_eq!(warning["message"], "constant `SPARE` is never used");
        let allowed = format!("@allow(clarinet:unused_const)\n{source}");
        assert_eq!(
            project(&allowed, unused.clone())["diagnostics"],
            serde_json::json!([])
        );
        let idle = format!("@allow(clarinet:noop)\n{source}");
        let found = project(&idle, unused);
        assert_eq!(found["diagnostics"][0]["name"], "unused-allow");
        assert_eq!(found["diagnostics"][0]["range"]["start"]["line"], 1);
        assert_eq!(found["diagnostics"][1]["name"], "clarinet:unused_const");

        let refused = serde_json::json!({"zeta": [{"level": "Error",
            "message": "expecting expression of type 'uint', found 'int'",
            "spans": span("(+ x u1)"), "suggestion": null}]});
        let found = project(source, refused);
        assert_eq!(found["validated"], false);
        assert_eq!(found["contracts"][0]["name"], "zeta");
        let error = &found["diagnostics"][0];
        assert_eq!(error["origin"], "clarinet");
        assert_eq!(
            error["message"],
            "generated contract: expecting expression of type 'uint', found 'int'"
        );
        assert_eq!(error["range"]["start"]["line"], 4);
        assert_eq!(error["range"]["start"]["column"], 32);
        let dependency = serde_json::json!({"feed": [{"level": "Error",
            "message": "expecting expression of type 'uint', found 'int'",
            "spans": [{"start_line": 2, "start_column": 7, "end_line": 2, "end_column": 14}],
            "suggestion": null}], "zeta": []});
        let error = &project(source, dependency)["diagnostics"][0];
        assert_eq!(error["file"], "deps/feed.clar");
        assert_eq!(error["range"]["start"]["column"], 7);
        assert_eq!(error["range"]["end"]["column"], 15);

        // An annotated copy: given once the contracts are accepted, its error is a Lucid
        // annotation's; without it, the contracts are not validated.
        let annotated = "contract Mu {\n    public fn shout(x: uint): Result<bool, uint> {\n        let shown: int = clarity<int> { (+ x u0) };\n        print(shown);\n        return ok(true);\n    }\n}\n";
        let files = serde_json::json!({
            "lucid.json": r#"{"contracts": [{"name": "mu", "source": "M.luc"}]}"#,
            "M.luc": annotated,
        });
        let accepted = built(serde_json::json!({"files": files, "clarinet": {"mu": []}}));
        assert_eq!(
            accepted["validated"], false,
            "the annotated copy is not checked"
        );
        let copy = accepted["contracts"][0]["annotated"].as_str().unwrap();
        let mut lines = copy.lines().enumerate();
        let (at, text) = lines.find(|(_, l)| l.contains("(+ x u0)")).unwrap();
        let (line, column) = (at + 1, text.find("(+ x u0)").unwrap() + 1);
        let input = serde_json::json!({"files": files, "clarinet": {"mu": []},
            "clarinet_annotated": {"mu": [{"level": "Error",
            "message": "expecting expression of type 'int', found 'uint'",
            "spans": [{"start_line": line, "start_column": column, "end_line": line,
                "end_column": column + 7}], "suggestion": null}]}});
        let error = &built(input)["diagnostics"][0];
        assert_eq!(
            error["message"],
            "Lucid annotation: expecting expression of type 'int', found 'uint'"
        );
        assert_eq!(error["range"]["start"]["line"], 3);

        let lints: serde_json::Value = serde_json::from_str(&linter("")).unwrap();
        let lints = lints["lints"].as_object().unwrap();
        assert_eq!(lints.len(), crate::lint::NOT_RELAYED.len());
        assert_eq!(lints["panic"], false);
    }

    // The manifest edited as the files of the playground change, its layout kept; an edit that
    // cannot be made, and an input that is not the playground's, say why.
    #[test]
    fn a_manifest_is_edited_in_place() {
        let edited = |input: serde_json::Value| -> serde_json::Value {
            serde_json::from_str(&edit(&input.to_string())).expect("JSON")
        };
        let text =
            "{\n  \"contracts\": [\n    { \"name\": \"a\", \"source\": \"src/A.luc\" }\n  ]\n}\n";
        let added = edited(serde_json::json!({"manifest": text,
            "add": ["contracts", {"name": "b", "source": "src/B.luc"}]}));
        let added = added["manifest"].as_str().unwrap();
        assert_eq!(
            added,
            text.replace(
                "A.luc\" }\n",
                "A.luc\" },\n    { \"name\": \"b\", \"source\": \"src/B.luc\" }\n"
            )
        );
        let renamed = edited(serde_json::json!({"manifest": added,
            "set": [["contracts", 1, "source"], "src/C.luc"]}));
        assert_eq!(renamed["manifest"], added.replace("src/B.luc", "src/C.luc"));
        let removed = edited(serde_json::json!({"manifest": added, "remove": ["contracts", 1]}));
        assert_eq!(removed["manifest"], text);
        // A key removed, as the site removes the `deny_warnings` of `lucidc new` (v0.16).
        let denying = text.replace("{\n", "{\n  \"deny_warnings\": true,\n");
        let allowing =
            edited(serde_json::json!({"manifest": denying, "remove": ["deny_warnings"]}));
        assert_eq!(allowing["manifest"], text);
        let broken = edited(serde_json::json!({"manifest": "{\"contracts\": [",
            "remove": ["contracts", 0]}));
        assert!(broken["error"]
            .as_str()
            .unwrap()
            .starts_with("lucid.json: "));
        let both = edited(
            serde_json::json!({"manifest": text, "remove": ["contracts", 0],
            "set": [["lucidc"], "0.16.0"]}),
        );
        assert!(both["error"]
            .as_str()
            .unwrap()
            .contains("one change: add, set or remove"));
        let wrong = edited(serde_json::json!({"text": text}));
        assert!(wrong["error"]
            .as_str()
            .unwrap()
            .starts_with("the input of the playground: "));
        // Several entries at once, in their order (v0.16, step 16b-3), `name` and `source` first.
        let two = edited(serde_json::json!({"manifest": text, "add": ["dependencies",
            {"publish_height": 7, "source": "deps/SP2.x.clar", "name": "SP2.x"},
            {"name": "SP2.y", "source": "deps/SP2.y.clar", "publish_height": 8}]}));
        assert_eq!(
            two["manifest"],
            text.replace(
                "  ]\n}",
                "  ],\n  \"dependencies\": [\n    { \"name\": \"SP2.x\", \"source\": \"deps/SP2.x.clar\", \"publish_height\": 7 },\n    { \"name\": \"SP2.y\", \"source\": \"deps/SP2.y.clar\", \"publish_height\": 8 }\n  ]\n}"
            )
        );
    }

    // The functions that the run panel calls (v0.16, step 16c): those of a contract, in the order
    // of its source, by their Lucid names and those they publish (`@name` included), typed as the
    // type checker infers them, a trait reference as the source writes it; those of a Clarity
    // dependency, from its interface beside it, or from its source, its results unknown.
    #[test]
    fn the_functions_of_a_project_are_given_in_both_languages() {
        let source = "contract Shop {\n    \
                      trait feed { fn price(): Result<uint, uint>; }\n    \
                      @name(\"set-fee!\") public fn set_fee(@name(\"new\") new_fee: uint, source: Trait<feed>): Result<bool, uint> { return ok(true); }\n    \
                      readonly fn quote(item: { unit_price: uint, count: uint }): uint { return item.unit_price * item.count; }\n    \
                      @allow(unused-private) private fn hidden(): uint { return 1; }\n}\n";
        let interface = serde_json::json!({"functions": [
            {"name": "get-last-token-id", "access": "read_only", "args": [],
             "outputs": {"type": {"response": {"ok": "uint128", "error": "uint128"}}}},
            {"name": "transfer", "access": "public", "args": [{"name": "id", "type": "uint128"}],
             "outputs": {"type": {"response": {"ok": "bool", "error": "uint128"}}}},
            {"name": "helper", "access": "private", "args": [], "outputs": {"type": "bool"}}],
            "epoch": "Epoch30", "clarity_version": "Clarity3"});
        let found = built(serde_json::json!({"files": {
            "lucid.json": r#"{"contracts": [{"name": "shop", "source": "Shop.luc"}], "dependencies": [
                {"name": "SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF.BNS-V2", "source": "deps/bns.clar"},
                {"name": "local", "source": "deps/local.clar"}]}"#,
            "Shop.luc": source,
            "deps/bns.clar": "(define-read-only (get-last-token-id) (ok u0))\n(define-public (transfer (id uint)) (ok true))\n(define-private (helper) true)\n",
            "deps/bns.json": interface.to_string(),
            "deps/local.clar": "(define-public (set-price (new-price uint) (list (list 2 uint))) (ok true))\n",
        }}));
        assert_eq!(found["diagnostics"], serde_json::json!([]), "{found}");
        let functions = &found["contracts"][0]["functions"];
        assert_eq!(functions.as_array().unwrap().len(), 2, "{functions}");
        assert_eq!(functions[0]["name"], "set_fee");
        assert_eq!(functions[0]["clarity"], "set-fee!");
        assert_eq!(functions[0]["access"], "public");
        assert_eq!(
            functions[0]["args"][0],
            serde_json::json!({"name": "new_fee", "clarity": "new",
            "type": {"abi": "uint128", "lucid": "uint", "clarity": "uint"}})
        );
        assert_eq!(
            functions[0]["args"][1]["type"],
            serde_json::json!({"abi": "trait_reference",
            "lucid": "Trait<feed>", "clarity": "<trait>"})
        );
        assert_eq!(functions[0]["result"]["clarity"], "(response bool _)");
        assert_eq!(functions[1]["access"], "read_only");
        assert_eq!(
            functions[1]["args"][0]["type"]["lucid"],
            "{ count: uint, unit_price: uint }"
        );
        assert_eq!(
            functions[1]["args"][0]["type"]["clarity"],
            "{ count: uint, unit-price: uint }"
        );
        let dependencies = &found["dependencies"];
        assert_eq!(
            dependencies[0]["name"],
            "SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF.BNS-V2"
        );
        let bns = dependencies[0]["functions"].as_array().unwrap();
        assert_eq!(
            bns.len(),
            2,
            "a private function of the interface is not callable"
        );
        assert_eq!(bns[0]["name"], "get_last_token_id");
        assert_eq!(bns[0]["result"]["lucid"], "Result<uint, uint>");
        let local = &dependencies[1]["functions"][0];
        assert_eq!(local["name"], "set_price");
        assert_eq!(
            local["args"][0],
            serde_json::json!({"name": "new_price", "clarity": "new-price",
            "type": {"abi": "uint128", "lucid": "uint", "clarity": "uint"}})
        );
        assert_eq!(local["args"][1]["clarity"], "list");
        assert_eq!(local["result"]["lucid"], "Result<…, …>");
        // Refused, the project gives no function, and no dependency.
        let refused = built(serde_json::json!({"files": {"lucid.json": "{", "Shop.luc": source}}));
        assert_eq!(refused["dependencies"], serde_json::json!([]));
    }

    // The error catalogue of each contract of a build, for the run panel (step 21e): that of
    // `lucidc doc`, by value, each error by its names and its value in both languages, its doc's
    // summary with its links as code; an error code, `err(C)` where `C` holds an integer; two
    // constants of one value. A source compiled alone gives none.
    #[test]
    fn the_errors_of_a_project_are_given_by_value() {
        let source = "contract Vault {\n    \
                      /// The amount is zero; see [withdraw].\n    \
                      const ERR_ZERO = err(100);\n    \
                      @name(\"err-low\") const ERR_LOW = err(101);\n    \
                      /// Also 100.\n    \
                      const ERR_NONE = err(100);\n    \
                      const NOT_FOUND = 404;\n    \
                      /// @error ERR_ZERO\n    \
                      /// @error ERR_LOW\n    \
                      /// @error ERR_NONE\n    \
                      public fn withdraw(amount: uint): Result<bool, uint> {\n        \
                      require(amount > 0, ERR_ZERO);\n        \
                      require(amount > 1, ERR_LOW);\n        \
                      require(amount > 2, ERR_NONE);\n        \
                      require(amount > 3, err(NOT_FOUND));\n        \
                      return ok(true);\n    }\n}\n";
        let files = serde_json::json!({
            "lucid.json": r#"{"contracts": [{"name": "vault", "source": "Vault.luc"}]}"#,
            "Vault.luc": source,
        });
        let found = built(serde_json::json!({ "files": files }));
        assert_eq!(found["diagnostics"], serde_json::json!([]), "{found}");
        let named = |name: &str, clarity: &str, value: (&str, &str), code: bool, summary| {
            serde_json::json!({"name": name, "clarity": clarity,
                "value": {"lucid": value.0, "clarity": value.1}, "code": code, "summary": summary})
        };
        assert_eq!(
            found["contracts"][0]["errors"],
            serde_json::json!([
                named(
                    "ERR_NONE",
                    "ERR_NONE",
                    ("err(100)", "(err u100)"),
                    false,
                    Some("Also 100.")
                ),
                named(
                    "ERR_ZERO",
                    "ERR_ZERO",
                    ("err(100)", "(err u100)"),
                    false,
                    Some("The amount is zero; see `withdraw`.")
                ),
                named(
                    "ERR_LOW",
                    "err-low",
                    ("err(101)", "(err u101)"),
                    false,
                    None
                ),
                named(
                    "NOT_FOUND",
                    "NOT_FOUND",
                    ("err(404)", "(err u404)"),
                    true,
                    None
                ),
            ])
        );
        let alone = output(serde_json::json!({"file": "Vault.luc", "source": source}));
        assert_eq!(alone["contracts"][0]["errors"], serde_json::Value::Null);
    }

    // A value of the run panel (v0.16, step 16c): a Lucid literal compiled as a constant of its
    // type, its errors those of the compiler at their range in the literal, an expression refused,
    // a trait reference that takes a contract; a Clarity value checked against its type; a value
    // of the SDK written in both languages, a value to start from, an event, a name; an input that
    // is not the playground's.
    #[test]
    fn a_value_of_the_run_panel_goes_through_the_compiler() {
        let value = |mut input: serde_json::Value| -> serde_json::Value {
            input["deployer"] = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM".into();
            serde_json::from_str(&super::value(&input.to_string())).expect("JSON")
        };
        let quote = serde_json::json!({"tuple": [{"name": "amount-due", "type": "uint128"},
            {"name": "memo", "type": {"optional": {"buffer": {"length": 4}}}},
            {"name": "seller", "type": "principal"}]});
        let out = value(serde_json::json!({"type": quote,
            "lucid": "{ seller: .clarity_coin, memo: some(0x0102), amount_due: 1_000 }"}));
        assert_eq!(
            out["lucid"],
            "{ amount_due: 1000, memo: some(0x0102), seller: .clarity_coin }"
        );
        assert_eq!(out["clarity"], "{ amount-due: u1000, memo: (some 0x0102), seller: 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.clarity-coin }");
        assert_eq!(
            out["value"]["value"]["amount-due"],
            serde_json::json!({"type": "uint", "value": "1000"})
        );
        let refused = |literal: &str, ty: serde_json::Value| {
            value(serde_json::json!({"lucid": literal, "type": ty}))
        };
        assert_eq!(
            refused("-1", "uint128".into()),
            serde_json::json!({"error":
            "the parameter is uint, but its value is of type int; a negative literal cannot be a uint", "at": [0, 2]})
        );
        assert_eq!(
            refused(
                "[none]",
                serde_json::json!({"list": {"type": "uint128", "length": 2}})
            )["error"],
            "the parameter is List<uint, 2>, but its value is of type List<_?, 1>"
        );
        assert_eq!(
            refused("some(nope)", serde_json::json!({"optional": "uint128"})),
            serde_json::json!({"error": "unknown value `nope`", "at": [5, 9]})
        );
        assert_eq!(
            refused("1 + 2", "int128".into())["at"],
            serde_json::json!([0, 5])
        );
        assert!(refused("block.height", "uint128".into())["error"]
            .as_str()
            .unwrap()
            .starts_with("a literal is expected"));
        assert_eq!(
            refused(" ", "uint128".into())["error"],
            "a value is expected"
        );
        assert_eq!(
            refused("1;\n const OTHER: uint = 2", "uint128".into())["at"],
            serde_json::json!([0, 25])
        );
        assert_eq!(
            refused(
                "'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5",
                "trait_reference".into()
            )["error"],
            value::CONTRACT_EXPECTED
        );
        assert_eq!(
            value(serde_json::json!({"lucid": ".token", "type": "trait_reference"}))["clarity"],
            "'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.token"
        );
        let clarity = value(
            serde_json::json!({"clarity": "(list u1 u2)", "type": {"list": {"type": "uint128", "length": 2}}}),
        );
        assert_eq!(clarity["lucid"], "[1, 2]");
        assert_eq!(
            value(serde_json::json!({"clarity": "u5", "type": "int128"})),
            serde_json::json!({"error": "int is expected, not a uint", "at": [0, 2]})
        );
        assert_eq!(
            value(serde_json::json!({"clarity": "(some u5", "type": "int128"}))["at"],
            serde_json::json!([8, 8])
        );
        let given = value(
            serde_json::json!({"value": {"type": "ok", "value": {"type": "uint", "value": "5"}},
            "type": {"response": {"ok": "uint128", "error": "uint128"}}}),
        );
        assert_eq!(
            (&given["lucid"], &given["clarity"]),
            (&"ok(5)".into(), &"(ok u5)".into())
        );
        assert_eq!(
            value(serde_json::json!({"value": {"type": "uint", "value": "5"}}))["lucid"],
            "5u"
        );
        assert_eq!(
            value(serde_json::json!({"sample": quote}))["lucid"],
            "{ amount_due: 1, memo: none, seller: 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM }"
        );
        let event = serde_json::json!({"event": "ft_burn_event", "data": {"amount": "3",
            "asset_identifier": "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.coin::clarity-coin",
            "sender": "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM"}});
        assert_eq!(
            value(serde_json::json!({"event": event})),
            serde_json::json!({
            "lucid": "clarity_coin.burn(3, 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM)",
            "clarity": "(ft-burn? clarity-coin u3 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM)"})
        );
        assert_eq!(
            value(serde_json::json!({"name": "Megapont-Ape-Club"}))["lucid"],
            "`Megapont-Ape-Club`"
        );
        assert!(value(serde_json::json!({"text": "1"}))["error"]
            .as_str()
            .unwrap()
            .starts_with("the input of the playground: unknown field"));
        assert!(value(serde_json::json!({"type": "uint128"}))["error"]
            .as_str()
            .unwrap()
            .contains("`lucid`, `clarity`"));
    }

    // A dependency fetched as `lucidc deps add` fetches it, the network left to the caller: the
    // contract to fetch, then the one that its source names, then what to write; a refusal of
    // `deps add`, a 404, an input that is not the playground's.
    #[test]
    fn a_dependency_is_fetched_as_deps_add_fetches_it() {
        let deps = |input: serde_json::Value| -> serde_json::Value {
            serde_json::from_str(&super::deps(&input.to_string())).expect("JSON")
        };
        let manifest =
            "{\n  \"contracts\": [\n    { \"name\": \"reader\", \"source\": \"Reader.luc\" }\n  ]\n}\n";
        let deployer = "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00";
        let (oracle, feed) = (
            format!("{deployer}.price-oracle"),
            format!("{deployer}.price-feed"),
        );
        let answer = |source: &str, height: u64| {
            let interface = serde_json::json!({"functions": [{"name": "get-price",
                "access": "read_only", "args": [], "outputs": {"type": {"response":
                {"ok": "uint128", "error": "uint128"}}}}], "epoch": "Epoch30",
                "clarity_version": "Clarity3"});
            serde_json::json!({"interface": interface.to_string(),
                "source": serde_json::json!({"source": source, "publish_height": height}).to_string()})
        };
        let oracle_source =
            "(define-read-only (get-price) (contract-call? .price-feed get-price))\n";
        let feed_source = "(define-read-only (get-price) (ok u1))\n";
        let first = deps(serde_json::json!({"add": oracle, "manifest": manifest}));
        assert_eq!(first["next"]["id"], oracle.as_str());
        assert_eq!(first["next"]["caller"], serde_json::Value::Null);
        assert_eq!(
            first["next"]["interface"],
            format!("https://api.hiro.so/v2/contracts/interface/{deployer}/price-oracle")
        );
        assert_eq!((&first["done"], &first["known"]), (&0.into(), &1.into()));
        let mut answers = serde_json::Map::new();
        answers.insert(oracle.clone(), answer(oracle_source, 42));
        let second =
            deps(serde_json::json!({"add": oracle, "manifest": manifest, "answers": answers}));
        assert_eq!(second["next"]["id"], feed.as_str());
        assert_eq!(second["next"]["caller"], oracle.as_str());
        assert_eq!((&second["done"], &second["known"]), (&1.into(), &2.into()));
        answers.insert(feed.clone(), answer(feed_source, 41));
        let done =
            deps(serde_json::json!({"add": oracle, "manifest": manifest, "answers": answers}));
        assert_eq!(
            done["files"][0],
            serde_json::json!([format!("deps/{oracle}.clar"), oracle_source])
        );
        assert_eq!(
            done["files"][3],
            serde_json::json!([
                format!("deps/{feed}.json"),
                "{\"clarity_version\":\"Clarity3\",\"epoch\":\"Epoch30\"}\n"
            ])
        );
        assert_eq!(done["add"][0], "dependencies");
        assert_eq!(done["add"][2]["publish_height"], 41);
        assert_eq!(done["set"], serde_json::Value::Null);
        assert_eq!(
            done["written"][1],
            format!("deps/{feed}.clar: {feed}, published at height 41, called by {oracle}")
        );
        let edited =
            edit(&serde_json::json!({"manifest": manifest, "add": done["add"]}).to_string());
        let edited: serde_json::Value = serde_json::from_str(&edited).unwrap();
        assert!(edited["manifest"].as_str().unwrap().contains(&format!(
            "    {{ \"name\": \"{oracle}\", \"source\": \"deps/{oracle}.clar\", \"publish_height\": 42 }},\n"
        )));

        // Refusals: the messages of `deps add`, a manifest's after its name.
        let known = deps(
            serde_json::json!({"add": "SP000000000000000000002Q6VF78.pox-4", "manifest": manifest}),
        );
        assert_eq!(known["error"], "`SP000000000000000000002Q6VF78.pox-4` is known to the compiler, and Clarinet provides it: a source imports it with no dependency");
        let missing = deps(serde_json::json!({"add": oracle, "manifest": manifest,
            "answers": {&oracle: {"interface": null, "source": null}}}));
        assert_eq!(
            missing["error"],
            format!("`{oracle}` is not deployed: https://api.hiro.so does not have it")
        );
        let twice = deps(serde_json::json!({"add": oracle, "manifest": edited["manifest"]}));
        assert!(twice["error"]
            .as_str()
            .unwrap()
            .starts_with(&format!("lucid.json: `{oracle}` is already a dependency")));
        // Fetched into the files that the manifest names, its height set.
        let named = deps(
            serde_json::json!({"fetch": feed, "manifest": edited["manifest"],
            "answers": {&feed: answer(feed_source, 41)}}),
        );
        assert_eq!(
            named["files"][0],
            serde_json::json!([format!("deps/{feed}.clar"), feed_source])
        );
        assert_eq!(named["add"], serde_json::Value::Null);
        assert_eq!(named["set"], serde_json::Value::Null);
        let wrong = deps(serde_json::json!({"add": oracle}));
        assert!(wrong["error"]
            .as_str()
            .unwrap()
            .starts_with("the input of the playground: "));
        let both = deps(serde_json::json!({"add": oracle, "fetch": oracle, "manifest": manifest}));
        assert!(both["error"].as_str().unwrap().contains("`add` or `fetch`"));
    }

    // A Clarity contract imported through `import` as `lucidc import` imports it (v0.17, step 17g):
    // a deployed one, the next contract to fetch given the answers so far, then the project, its
    // `.feed` written by its id and fetched with its interface, the original's interface found the
    // same; a file, its version and the contract that it calls given, the project, its block under
    // its reason, where it comes from on its first line (step 17l); a refusal at its line of the
    // original; a file without its version, a contract called and not given; an input that is not
    // the playground's. Then the build of the project converted, the original beside it: its
    // interface the original's, computed, until an edit changes it (step 17l); and after its
    // original left and its dependency was converted into it, its interface kept (step 17m).
    #[test]
    fn a_contract_is_imported_as_lucidc_import_imports_it() {
        let import = |input: serde_json::Value| -> serde_json::Value {
            serde_json::from_str(&super::import(&input.to_string())).expect("JSON")
        };
        let deployer = "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00";
        let (vault, feed) = (format!("{deployer}.vault"), format!("{deployer}.feed"));
        let price = serde_json::json!({"name": "get-price", "access": "read_only", "args": [],
            "outputs": {"type": {"response": {"ok": "uint128", "error": "uint128"}}}});
        let answer = |source: &str, height: u64| {
            let interface = serde_json::json!({"functions": [price], "variables": [], "maps": [],
                "fungible_tokens": [], "non_fungible_tokens": [], "epoch": "Epoch21",
                "clarity_version": "Clarity2"});
            serde_json::json!({"interface": interface.to_string(),
                "source": serde_json::json!({"source": source, "publish_height": height}).to_string()})
        };
        let vault_source = ";; Reads the feed of its deployer.\n(define-read-only (get-price) (contract-call? .feed get-price))\n";
        let feed_source = "(define-read-only (get-price) (if (> u2 u1) (ok u1) (err u2)))\n";
        let first = import(serde_json::json!({"import": vault}));
        assert_eq!(first["next"]["id"], vault.as_str());
        assert_eq!((&first["done"], &first["known"]), (&0.into(), &1.into()));
        let mut answers = serde_json::Map::new();
        answers.insert(vault.clone(), answer(vault_source, 42));
        let second = import(serde_json::json!({"import": vault, "answers": answers}));
        assert_eq!(second["next"]["id"], feed.as_str());
        assert_eq!(second["next"]["caller"], vault.as_str());
        answers.insert(feed.clone(), answer(feed_source, 41));
        let done = import(serde_json::json!({"import": vault, "answers": answers}));
        let paths: Vec<&str> = (done["files"].as_array().unwrap().iter())
            .map(|f| f[0].as_str().unwrap())
            .collect();
        let deps = (format!("deps/{feed}.clar"), format!("deps/{feed}.json"));
        assert_eq!(
            paths,
            [
                "lucid.json",
                "src/Vault.luc",
                &deps.0,
                &deps.1,
                ".gitignore"
            ]
        );
        let lucid = done["files"][1][1].as_str().unwrap();
        assert!(
            lucid.contains(&format!("return '{feed}.get_price();")),
            "{lucid}"
        );
        assert!(lucid.starts_with(&format!("// Imported from {vault}.\n\n")));
        assert_eq!(done["original"]["id"], vault.as_str());
        assert_eq!(done["original"]["publish_height"], 42);
        assert_eq!(done["interface"]["same"], true);
        assert_eq!(done["dependencies"][0]["publish_height"], 41);
        assert_eq!(
            done["written"][0],
            format!(
                "{}: {feed}, published at height 41, called by {vault}",
                deps.0
            )
        );

        // A file, the contract that it calls given with its interface.
        let counter = "(define-data-var count uint u0)\n(var-set count block-height)\n\
                       (define-read-only (price) (contract-call? .feed get-price))\n";
        let interface = serde_json::json!({"functions": [price]}).to_string();
        let file = import(
            serde_json::json!({"file": "counter.clar", "source": counter,
            "clarity_version": 2, "dependencies": [{"name": "feed", "file": "deps/feed.clar"}],
            "files": {"deps/feed.clar": feed_source, "deps/feed.json": interface}}),
        );
        assert_eq!(file["contract"], "counter");
        assert_eq!(
            file["files"][2],
            serde_json::json!(["deps/feed.clar", feed_source])
        );
        assert_eq!(
            file["files"][3],
            serde_json::json!(["deps/feed.json", interface])
        );
        assert_eq!(file["definitions"]["deployment"], 0);
        assert_eq!(file["definitions"]["init"], 1);
        assert_eq!(file["notes"][0]["kind"], "migration");
        assert_eq!(
            file["files"].as_array().unwrap().last().unwrap()[0],
            ".gitignore"
        );
        let lucid = file["files"][1][1].as_str().unwrap();
        assert!(lucid.starts_with("// Imported from counter.clar.\n\ncontract Counter {"));
        assert!(lucid.contains("    init {\n        // lucidc import: `block-height` (Clarity 1–2) written `block.tenure_height`: since epoch 3.0 it reads the tenure height\n        count = block.tenure_height;\n    }\n"), "{lucid}");
        assert_eq!(file["interface"]["compared"], false);
        let manifest = file["files"][0][1].as_str().unwrap();
        assert!(manifest.contains(r#"{ "name": "feed", "source": "deps/feed.clar" }"#));

        // Refused: at its line of the original; without a version; a contract called and not
        // given; an input that is not the playground's.
        let past = "(define-data-var n uint u0)\n(define-read-only (past) (at-block 0x0000000000000000000000000000000000000000000000000000000000000000 (var-get n)))\n";
        let refused = import(serde_json::json!({"file": "past.clar", "source": past,
            "clarity_version": 2}));
        let refusal = &refused["diagnostics"][0];
        assert_eq!(refusal["origin"], "import");
        assert_eq!(refusal["file"], "past.clar");
        assert_eq!(refusal["range"]["start"]["line"], 2);
        assert!(refusal["message"]
            .as_str()
            .unwrap()
            .starts_with("the import is refused: `at-block`"));
        let unversioned = import(serde_json::json!({"file": "past.clar", "source": past}));
        assert!(unversioned["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .starts_with("past.clar: its version of Clarity"));
        let alone = import(
            serde_json::json!({"file": "counter.clar", "source": counter,
            "clarity_version": 2}),
        );
        assert!(alone["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .starts_with("contracts called and not given: `.feed`, called by counter.clar"));
        let wrong = import(serde_json::json!({"import": vault, "file": "x.clar"}));
        assert!(wrong["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .starts_with("the input of the playground: "));

        // The project of the vault built, the original beside it at its id, as the playground
        // writes it: the interface the original's, then not, once a function is added.
        let mut files: serde_json::Map<String, serde_json::Value> =
            (done["files"].as_array().unwrap().iter())
                .map(|f| (f[0].as_str().unwrap().to_owned(), f[1].clone()))
                .collect();
        let manifest = files["lucid.json"].as_str().unwrap().replace(
            "  \"dependencies\": [\n",
            &format!("  \"dependencies\": [\n    {{ \"name\": \"{vault}\", \"source\": \"deps/{vault}.clar\" }},\n"),
        );
        files.insert("lucid.json".into(), manifest.into());
        files.insert(format!("deps/{vault}.clar"), vault_source.into());
        files.insert(
            format!("deps/{vault}.json"),
            answers[&vault]["interface"].clone(),
        );
        let built = |files: &serde_json::Map<String, serde_json::Value>| -> serde_json::Value {
            let out = super::build(&serde_json::json!({ "files": files }).to_string());
            serde_json::from_str(&out).expect("JSON")
        };
        let out = built(&files);
        assert_eq!(
            out["contracts"][0]["original"],
            serde_json::json!({"id": vault, "same_interface": true}),
            "{out}"
        );
        let added = done["files"][1][1].as_str().unwrap().replace(
            "readonly fn get_price()",
            "readonly fn other(): uint {\n        return 1;\n    }\n\n    readonly fn get_price()",
        );
        files.insert("src/Vault.luc".into(), added.into());
        let out = built(&files);
        assert_eq!(
            out["contracts"][0]["original"]["same_interface"], false,
            "{out}"
        );

        // The original out of the project, its interface kept, as *Convert its N dependencies
        // too* leaves it, and the feed converted into the project at its id (step 17m): each
        // original's interface in `deps/ID.json`, which no entry lists, the two interfaces said
        // the original's; an edit that changes one takes its mark away.
        files.insert("src/Vault.luc".into(), done["files"][1][1].clone());
        files.insert("lucid.json".into(), done["files"][0][1].clone());
        files.remove(&format!("deps/{vault}.clar"));
        // The order of several ids (step 23b), each once; with the files of a project only.
        let order = import(serde_json::json!({"order": [feed, feed], "into": files}));
        assert_eq!(order, serde_json::json!({"order": [feed]}));
        // An id that `--into` refuses before anything is fetched, refused for the whole (23c).
        let pox = "SP000000000000000000002Q6VF78.pox-4";
        let order = import(serde_json::json!({"order": [feed, pox], "into": files}));
        assert_eq!(
            order["diagnostics"][0]["message"],
            format!("`{pox}` is deployed by Clarinet at its id, where its Lucid cannot stand: convert it to a new project, without --into"),
            "{order}"
        );
        let order = import(serde_json::json!({"order": [feed]}));
        assert_eq!(
            order["diagnostics"][0]["message"],
            "the input of the playground: `order` is the ids of deployed contracts, with `into`"
        );
        let into = import(serde_json::json!({"import": feed, "answers": answers, "into": files}));
        let removed = into["removed"].as_array().expect("removed");
        assert_eq!(removed, &[serde_json::json!(deps.0)], "{into}");
        for path in removed {
            files.remove(path.as_str().unwrap());
        }
        for f in into["files"].as_array().unwrap() {
            files.insert(f[0].as_str().unwrap().to_owned(), f[1].clone());
        }
        assert_eq!(files[&deps.1], answers[&feed]["interface"]);
        let out = built(&files);
        assert_eq!(out["contracts"][1]["name"], feed.as_str(), "{out}");
        for (contract, id) in [(0, &vault), (1, &feed)] {
            assert_eq!(
                out["contracts"][contract]["original"],
                serde_json::json!({"id": id, "same_interface": true}),
                "{out}"
            );
        }
        let feed_lucid = files["deps/Feed.luc"].as_str().unwrap().replace(
            "readonly fn get_price()",
            "readonly fn other(): uint {\n        return 1;\n    }\n\n    readonly fn get_price()",
        );
        files.insert("deps/Feed.luc".into(), feed_lucid.into());
        let out = built(&files);
        assert_eq!(out["contracts"][1]["original"]["same_interface"], false);
        assert_eq!(out["contracts"][0]["original"]["same_interface"], true);
    }

    // A source formatted as `lucidc fmt` formats a file: the text of the formatter, the same
    // text when it is formatted; a syntax error refused at its range in the file, as the command
    // reports it; an input that is not the playground's.
    #[test]
    fn a_source_is_formatted_as_lucidc_fmt_formats_a_file() {
        let formatted = |input: serde_json::Value| -> serde_json::Value {
            serde_json::from_str(&format(&input.to_string())).expect("JSON")
        };
        let source = "contract Counter{\n  state count:uint=0;\n}\n";
        let expected = "contract Counter {\n    state count: uint = 0;\n}\n";
        let out = formatted(serde_json::json!({"file": "src/Counter.luc", "source": source}));
        assert_eq!(out, serde_json::json!({ "formatted": expected }));
        let again = formatted(serde_json::json!({"file": "src/Counter.luc", "source": expected}));
        assert_eq!(again["formatted"], expected);
        let broken =
            "contract Broken {\n    readonly fn f(): uint {\n        return 1 +;\n    }\n}\n";
        let out = formatted(serde_json::json!({"file": "src/Broken.luc", "source": broken}));
        let errors = crate::fmt::formatted(Path::new("src/Broken.luc"), broken).unwrap_err();
        let expected: Vec<serde_json::Value> = errors
            .0
            .iter()
            .map(|d| serde_json::from_str(&d.json()).expect("JSON"))
            .collect();
        assert_eq!(out, serde_json::json!({ "diagnostics": expected }));
        assert_eq!(out["diagnostics"][0]["origin"], "syntax");
        assert_eq!(out["diagnostics"][0]["file"], "src/Broken.luc");
        assert_eq!(out["diagnostics"][0]["range"]["start"]["line"], 3);
        for input in [
            serde_json::json!({"source": source}),
            serde_json::json!({"file": "A.luc", "source": source, "manifest": "{}"}),
        ] {
            let out = formatted(input);
            assert_eq!(out["diagnostics"][0]["origin"], "cli");
            assert!(out["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .starts_with("the input of the playground: "));
        }
    }

    // The hover and the completion (v0.21, step 21c), from what the last build kept: nothing
    // before a build; then the hover of a function with its errors and of an error constant with
    // its value, at their ranges, `./` folded in the path; a text ahead of the build, read for the
    // hover and completed from the last analysis while it does not parse; a contract that does not
    // parse, the other analysed knowing it by its name; a file that the build does not hold, nothing
    // in a comment, an input that is not the playground's; a build without the file, and a new
    // instance of the module, which have nothing.
    #[test]
    fn hover_and_completion_answer_from_the_last_build() {
        let ask = |entry: fn(&str) -> String, input: serde_json::Value| -> serde_json::Value {
            serde_json::from_str(&entry(&input.to_string())).expect("JSON")
        };
        let at = |file: &str, line: usize, column: usize| serde_json::json!({"file": file, "line": line, "column": column});
        let vault =
            "contract Vault {\n    const ERR_ZERO = err(100);\n\n    /// Takes [amount].\n    \
                     public fn take(amount: uint): Result<bool, uint> {\n        \
                     require(amount > 0, ERR_ZERO);\n        return ok(true);\n    }\n}\n";
        let user =
            "import vault from .vault;\n\ncontract User {\n    public fn run(): Result<bool, \
                    uint> {\n        return vault.take(1);\n    }\n}\n";
        let manifest = r#"{"contracts": [{"name": "vault", "source": "./src/Vault.luc"}, {"name": "user", "source": "src/User.luc"}]}"#;
        let files = serde_json::json!({"lucid.json": manifest, "src/Vault.luc": vault, "src/User.luc": user});
        assert_eq!(
            ask(hover, at("src/Vault.luc", 5, 16)),
            serde_json::json!({})
        );
        assert!(built(serde_json::json!({ "files": files }))["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty());
        let take = "```lucid\npublic fn take(amount: uint): Result<bool, uint>\n```\n\nTakes \
                    `amount`.\n\nErrors:\n\n- `ERR_ZERO`, `(err u100)`";
        let found = ask(hover, at("src/Vault.luc", 5, 16));
        assert_eq!(found["markdown"], take);
        let range = &found["range"];
        assert_eq!(
            (&range["start"]["line"], &range["start"]["column"]),
            (&5.into(), &15.into())
        );
        assert_eq!(
            (&range["end"]["line"], &range["end"]["column"]),
            (&5.into(), &19.into())
        );
        assert_eq!(ask(hover, at("./src/User.luc", 5, 23))["markdown"], take);
        assert_eq!(
            ask(hover, at("src/Vault.luc", 2, 12))["markdown"],
            "```lucid\nconst ERR_ZERO: Result<_, uint>\n```\n\n`(err u100)`, returned by `take`."
        );
        // A line being typed in User.luc, ahead of the build: the functions of the vault, then,
        // built, the same from the analysis kept.
        let typing = user.replace("return vault.take(1);", "vault.");
        let mut asked = at("src/User.luc", 5, 15);
        asked["text"] = typing.as_str().into();
        let labels = |found: &serde_json::Value| -> Vec<String> {
            let items = found["items"].as_array().unwrap().iter();
            items
                .map(|i| i["label"].as_str().unwrap().to_owned())
                .collect()
        };
        let found = ask(complete, asked.clone());
        assert_eq!(labels(&found), ["take"]);
        assert_eq!(found["items"][0]["kind"], "function");
        assert_eq!(found["range"]["start"], found["range"]["end"]);
        let mut changed = files.clone();
        changed["src/User.luc"] = typing.as_str().into();
        assert!(
            !built(serde_json::json!({ "files": changed }))["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(labels(&ask(complete, asked)), ["take"]);
        assert_eq!(ask(hover, at("src/Vault.luc", 5, 16))["markdown"], take);
        // In a comment, nothing; a file that the build does not hold, and an input that is not
        // the playground's, nothing.
        let mut asked = at("src/Vault.luc", 1, 3);
        asked["text"] = format!("// vault.\n{vault}").into();
        assert_eq!(ask(complete, asked), serde_json::json!({}));
        assert_eq!(ask(hover, at("src/Other.luc", 1, 1)), serde_json::json!({}));
        assert_eq!(
            ask(hover, serde_json::json!({"file": "src/Vault.luc"})),
            serde_json::json!({})
        );
        // A new instance of the module: nothing until its first build, then the vault analysed
        // while the other contract does not parse.
        let fresh = std::thread::spawn(move || {
            let before = ask(hover, at("src/Vault.luc", 5, 16));
            built(serde_json::json!({ "files": changed }));
            (before, ask(hover, at("src/Vault.luc", 5, 16)))
        });
        let (before, after) = fresh.join().unwrap();
        assert_eq!(before, serde_json::json!({}));
        assert_eq!(after["markdown"], take);
        // A build without the file: its analysis goes with it.
        let alone = serde_json::json!({"lucid.json": r#"{"contracts": [{"name": "user", "source": "src/User.luc"}]}"#, "src/User.luc": user});
        built(serde_json::json!({ "files": alone }));
        assert_eq!(
            ask(hover, at("src/Vault.luc", 5, 16)),
            serde_json::json!({})
        );
    }

    // A contract at an id made the project's own as `lucidc own` makes it (step 22e): the files
    // to write, the manifest first, and those to remove; an input that is not the playground's,
    // and a refusal, as diagnostics.
    #[test]
    fn a_contract_at_an_id_is_made_yours_as_on_the_command_line() {
        let own = |input: serde_json::Value| -> serde_json::Value {
            serde_json::from_str(&super::own(&input.to_string())).expect("JSON")
        };
        let id = "SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.vault";
        let files = serde_json::json!({
            "lucid.json": format!("{{\n  \"contracts\": [\n    {{ \"name\": \"main\", \"source\": \"src/Main.luc\" }},\n    {{ \"name\": \"{id}\", \"source\": \"deps/Vault.luc\" }}\n  ]\n}}\n"),
            "src/Main.luc": format!("import vault from '{id};\n\ncontract Main {{\n    readonly fn f(): uint {{\n        return vault.f();\n    }}\n}}\n"),
            "deps/Vault.luc": "contract Vault {\n    readonly fn f(): uint {\n        return 1;\n    }\n}\n",
        });
        let done = own(serde_json::json!({"own": [id], "files": files}));
        assert_eq!(done["type"], "own", "{done}");
        let paths: Vec<&str> = (done["files"].as_array().unwrap().iter())
            .map(|f| f[0].as_str().unwrap())
            .collect();
        assert_eq!(paths, ["lucid.json", "src/Vault.luc", "src/Main.luc"]);
        assert_eq!(done["files"][2][1], "import vault from .vault;\n\ncontract Main {\n    readonly fn f(): uint {\n        return vault.f();\n    }\n}\n");
        assert_eq!(done["removed"], serde_json::json!(["deps/Vault.luc"]));
        let refused = own(
            serde_json::json!({"own": ["SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.feed"], "files": files}),
        );
        assert_eq!(refused["diagnostics"][0]["origin"], "project");
        let wrong = own(serde_json::json!({"own": id, "files": files}));
        assert_eq!(
            wrong["diagnostics"][0]["message"],
            "the input of the playground: `own` is the list of the ids to make yours"
        );
    }
}
