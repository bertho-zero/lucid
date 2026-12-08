// The playground (v0.15, step 15d-3a): the stages of Lucid on a source given as text, as
// `lucidc FILE.luc --message-format json` runs them, Clarinet apart, with no filesystem and no
// network. The contracts that the compiler knows and the SIP traits come with it, as natively.
//
// Input, JSON:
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
// In WebAssembly (wasm/build.sh), three functions: `lucid_alloc(len)` gives a buffer for the
// input, `lucid_compile(ptr, len)` takes it and returns a buffer, a length of 4 bytes, little
// endian, then the output, which `lucid_free(ptr, 4 + length)` releases (wasm/lucidc.mjs).
use crate::diagnostics::{Diagnostic, Stage};
use crate::{clarity_version, compile_input, docs, modules, warnings_of, EPOCH};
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

// The output for an input, both JSON.
pub fn compile(input: &str) -> String {
    let (contracts, diagnostics) = match serde_json::from_str::<Input>(input) {
        Ok(input) => run(input),
        Err(e) => (
            vec![],
            vec![Diagnostic::error(
                Stage::Cli,
                format!("the input of the playground: {e}"),
            )],
        ),
    };
    // Each diagnostic as `--message-format json` writes it, its fields in their order.
    let diagnostics: Vec<String> = diagnostics.iter().map(Diagnostic::json).collect();
    format!(
        r#"{{"validated":false,"contracts":{},"diagnostics":[{}]}}"#,
        serde_json::Value::Array(contracts),
        diagnostics.join(",")
    )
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
            let contracts = contracts
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "name": c.name,
                        "file": c.path.display().to_string(),
                        "clarity": c.built.program.text,
                    })
                })
                .collect();
            (contracts, warnings)
        }
        Err(failure) => (vec![], failure.0),
    }
}

// The functions of the WebAssembly module.
#[cfg(target_arch = "wasm32")]
mod exports {
    #[no_mangle]
    pub extern "C" fn lucid_alloc(len: usize) -> *mut u8 {
        let mut buffer = std::mem::ManuallyDrop::new(Vec::<u8>::with_capacity(len));
        buffer.as_mut_ptr()
    }
    // Takes the input written at `ptr` by the caller, `len` bytes from `lucid_alloc(len)`.
    #[no_mangle]
    pub extern "C" fn lucid_compile(ptr: *mut u8, len: usize) -> *mut u8 {
        let input = unsafe { Vec::from_raw_parts(ptr, len, len) };
        let output = super::compile(&String::from_utf8_lossy(&input));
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
}
