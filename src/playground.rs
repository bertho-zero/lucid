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
//              "src/types/Sale.luc": "…", "../deps/oracle.clar": "…"}}
// `files` holds the manifest and the files that the build reads, all by their path from one
// folder, as `manifest` is written: with `lucid.json`, the folder of the manifest, from which a
// dependency outside it is `../deps/oracle.clar`. A file that the project does not hold is
// missing, with the message of the disk. The manifest is read and refused as `lucidc build` reads
// it (manifest.rs), its pin included; every contract that it lists is compiled, and
// `deny_warnings` refuses the build on a warning.
// Output, JSON: as `compile`'s, the contracts in the order of the manifest, each with its file
// (`src/Token.luc`); none when a stage of Lucid or `deny_warnings` refuses the build.
//
// `edit`, the text of a manifest changed as the files of the playground change (v0.16, step
// 16b-2), its layout kept as `lucidc deps add` keeps it (manifest.rs): an entry added to a list,
// a value set or added at the root, an entry removed. Input, JSON, one change:
//   {"manifest": "{ … }", "add": ["contracts", {"name": "vault", "source": "src/Vault.luc"}]}
//   {"manifest": "{ … }", "set": [["contracts", 1, "source"], "src/Safe.luc"]}
//   {"manifest": "{ … }", "remove": ["contracts", 1]}
// Output, JSON: {"manifest": "{ … }"}, the text edited, or {"error": "…"}, why it was not.
//
// In WebAssembly (wasm/build.sh), five functions: `lucid_alloc(len)` gives a buffer for the
// input, `lucid_compile(ptr, len)`, `lucid_build(ptr, len)` and `lucid_edit(ptr, len)` take it
// and return a buffer, a length of 4 bytes, little endian, then the output, which
// `lucid_free(ptr, 4 + length)` releases (wasm/lucidc.mjs).
use crate::diagnostics::{Diagnostic, Failure, Stage};
use crate::{
    clarity_version, compile_input, docs, manifest, modules, warnings_of, Contract, EPOCH,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

// The input of `build`: a project, its files by their path.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    #[serde(default = "lucid_json")]
    manifest: String,
    files: BTreeMap<String, String>,
}
fn lucid_json() -> String {
    "lucid.json".into()
}

// The output for an input, both JSON.
pub fn compile(input: &str) -> String {
    output(serde_json::from_str::<Input>(input).map(run))
}
// The output of `build` for an input, both JSON.
pub fn build(input: &str) -> String {
    output(serde_json::from_str::<Project>(input).map(build_project))
}
// The output of `edit` for an input, both JSON.
pub fn edit(input: &str) -> String {
    let (key, value) = match edit_manifest(input) {
        Ok(text) => ("manifest", text),
        Err(e) => ("error", e),
    };
    format!(r#"{{"{key}":{}}}"#, serde_json::Value::from(value))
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
            ("add", [Value::String(list), Value::Object(entry)]) => {
                manifest::with_entries(text, list, &[manifest::entry_text(entry)])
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

fn output(result: serde_json::Result<(Vec<serde_json::Value>, Vec<Diagnostic>)>) -> String {
    let (contracts, diagnostics) = result.unwrap_or_else(|e| {
        let refusal = format!("the input of the playground: {e}");
        (vec![], vec![Diagnostic::error(Stage::Cli, refusal)])
    });
    // Each diagnostic as `--message-format json` writes it, its fields in their order.
    let diagnostics: Vec<String> = diagnostics.iter().map(Diagnostic::json).collect();
    format!(
        r#"{{"validated":false,"contracts":{},"diagnostics":[{}]}}"#,
        serde_json::Value::Array(contracts),
        diagnostics.join(",")
    )
}
// The contracts of the output: name, file and Clarity.
fn contracts_of(contracts: &[Contract]) -> Vec<serde_json::Value> {
    contracts
        .iter()
        .map(|c| {
            serde_json::json!({
                "name": c.name,
                "file": c.path.display().to_string(),
                "clarity": c.built.program.text,
            })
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
            (contracts_of(&contracts), warnings)
        }
        Err(failure) => (vec![], failure.0),
    }
}

// A project, as `lucidc build` builds it until Clarinet (project.rs, `compile_project`): its
// contracts and their warnings, refused under `deny_warnings`.
fn build_project(project: Project) -> (Vec<serde_json::Value>, Vec<Diagnostic>) {
    let mut modules = modules::Modules::default();
    for (file, text) in &project.files {
        modules.sources.open(Path::new(file), text.as_str());
    }
    match project_contracts(Path::new(&project.manifest), &mut modules) {
        Ok((contracts, deny)) => {
            let mut warnings = warnings_of(&contracts, &modules.warnings);
            if deny && !warnings.is_empty() {
                warnings.push(crate::deny_refusal(warnings.len()));
                return (vec![], warnings);
            }
            (contracts_of(&contracts), warnings)
        }
        Err(failure) => (vec![], failure.0),
    }
}
// The manifest at `path` read and set up, then every contract that it lists read and compiled;
// and whether it denies warnings.
fn project_contracts(
    path: &Path,
    modules: &mut modules::Modules,
) -> Result<(Vec<Contract>, bool), Failure> {
    let text = modules
        .sources
        .read(path)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let setup = manifest::setup(path, &text, None, false)?;
    let parsed = crate::gathered(manifest::read(&setup, modules))?;
    let contracts = crate::compile(
        parsed,
        &setup.deps,
        setup.version,
        Some(&setup),
        modules,
        usize::MAX,
    )?;
    Ok((contracts, setup.deny_warnings))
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
    }
}
