// The project that `lucidc import` writes (v0.17, step 17e), out of the feature `cli` since step
// 17g so that the playground writes the same one: the contract imported and where it comes from,
// the files of the project, its check (D12), `IMPORT.md` and the report. The network, the disk and
// the options of the command line are the caller's: import/cli.rs asks the node with curl and
// writes the folder; playground.rs (`lucid_import`) is given the node's answers and the files by
// the page, which writes nothing either until the project is decided.
//
// The check (D12): the project is compiled as `lucidc build` compiles it, Clarinet apart, from the
// very files to write, given to the stages of Lucid in place of the disk; the interface that the
// type checker gives of the contract is compared with the original's, the node's or the one given
// (`--interface`). Clarinet is left to `lucidc build` in the folder written, or to Clarinet's check
// in the page: the import depends on neither.
use super::{import, Constant, Dependency, Imported, Input, Kind, Refusal};
use crate::diagnostics::{Diagnostic, Severity, Stage};
use crate::{fetch, manifest, names, types, verify, Failure};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::path::Path;

// The contract imported, where it comes from, and what the project holds besides the Lucid.
pub struct Original {
    // A deployed contract: its id, the node that served it, the height that published it. A
    // file: its path.
    pub id: Option<String>,
    pub api: Option<String>,
    pub publish_height: Option<u64>,
    pub file: Option<String>,
    // What the diagnostics name it: the id, or the path.
    pub shown: String,
    pub name: String,
    pub version: u8,
    pub source: String,
    pub interface: Option<Value>,
    pub deployer: Option<String>,
    pub dependencies: Vec<Dependency>,
    // The dependencies written: their files, by their path in the project, their entries in the
    // manifest, and a line for each one.
    pub files: Vec<(String, Vec<u8>)>,
    pub entries: Vec<Map<String, Value>>,
    pub lines: Vec<String>,
}

// The deployment name of a file: the one given (`--name`), or its file name.
pub fn file_name(path: &str, name: Option<&str>) -> String {
    name.map(str::to_owned).unwrap_or_else(|| {
        Path::new(path)
            .file_stem()
            .map_or("contract".into(), |s| s.to_string_lossy().into_owned())
    })
}

// `ClarityN` of an interface: N.
pub fn clarity_version(value: &Value) -> Option<u8> {
    value.as_str()?.strip_prefix("Clarity")?.parse().ok()
}

// The interface of a file, as given: refused when it is not one, which has `functions`.
pub fn interface_given(value: Value, shown: &str) -> Result<Value, String> {
    if value.get("functions").is_none() {
        return Err(format!(
            "{shown}: not the interface of a contract, which has `functions`"
        ));
    }
    Ok(value)
}

// A Clarity file to import, as the command or the page gives it: its path, its deployment name
// (`--name`, or `file_name`), its text, and its version and interface when given
// (`--clarity-version`, `--interface`).
pub struct File {
    pub path: String,
    pub name: String,
    pub source: String,
    pub version: Option<u8>,
    pub interface: Option<Value>,
}

impl Original {
    // A deployed contract, once `adding` (`fetch::Add::import`) has fetched it with the contracts
    // that its source names, as `lucidc deps add` fetches them: the contract and its interface, and
    // each one that a source names, a contract that a source names as a value and that the node
    // does not have recorded as not deployed (D13).
    pub fn fetched(id: &str, api: Option<&str>, adding: &fetch::Add) -> Result<Original, String> {
        let (contract, named) = adding.imported().expect("the contract imported, fetched");
        let version = clarity_version(&contract.interface["clarity_version"]).ok_or_else(|| {
            format!(
                "the interface of `{id}` gives no Clarity version that lucidc reads: {}",
                contract.interface["clarity_version"]
            )
        })?;
        let dependencies = named
            .iter()
            .map(|c| Dependency {
                name: c.id.clone(),
                source: c.source.clone(),
                interface: Some(c.interface.clone()),
            })
            .collect();
        let written = adding.written();
        let (address, name) = id.split_once('.').expect("an id");
        Ok(Original {
            id: Some(id.to_owned()),
            api: Some(fetch::node(id, api)),
            publish_height: Some(contract.publish_height),
            file: None,
            shown: id.to_owned(),
            name: name.to_owned(),
            version,
            source: contract.source.clone(),
            interface: Some(contract.interface.clone()),
            deployer: Some(address.to_owned()),
            dependencies,
            files: written.files,
            entries: written.entries,
            lines: written.lines,
        })
    }

    // A Clarity file, its version (`--clarity-version`, or that of its interface), and the
    // contracts given with it (`--dep NAME=FILE.clar`), each read by `read`, the `FILE.json` beside
    // it by `beside`, which gives none when there is none: each contract that the file or one of
    // them calls must be given, or known to the compiler, for the project to build. A contract
    // named only as a value needs nothing.
    pub fn file(
        file: File,
        deps: &[(String, String)],
        read: &dyn Fn(&Path) -> Result<String, String>,
        beside: &dyn Fn(&Path) -> Option<Vec<u8>>,
    ) -> Result<Original, String> {
        let File {
            path,
            name,
            source,
            version,
            interface,
        } = file;
        let (path, name) = (path.as_str(), name.as_str());
        let given = interface
            .as_ref()
            .and_then(|i| clarity_version(&i["clarity_version"]));
        let version = match (version, given) {
            (Some(v), _) | (None, Some(v)) => v,
            (None, None) => {
                return Err(format!(
                    "{path}: its version of Clarity, which changes how it reads: \
                     --clarity-version N, 1 to 7, or an interface that gives it (--interface)"
                ))
            }
        };
        if !names::valid_name(name) {
            return Err(format!(
                "`{name}` is not the name of a contract: give one with --name"
            ));
        }
        let mut original = Original {
            id: None,
            api: None,
            publish_height: None,
            file: Some(path.to_owned()),
            shown: path.to_owned(),
            name: name.to_owned(),
            version,
            source,
            interface,
            deployer: None,
            dependencies: vec![],
            files: vec![],
            entries: vec![],
            lines: vec![],
        };
        for (dependency, file) in deps {
            let id = names::contract_id(dependency);
            if !id && !names::valid_name(dependency) {
                return Err(format!(
                    "--dep {dependency}: not a contract name, nor ADDRESS.name"
                ));
            }
            if dependency == name || original.dependencies.iter().any(|d| d.name == *dependency) {
                return Err(format!(
                    "--dep {dependency}: given twice, or the contract imported"
                ));
            }
            let file = Path::new(file);
            let text = read(file)?;
            let json_path = file.with_extension("json");
            let json = beside(&json_path);
            if id && json.is_none() {
                return Err(format!(
                    "--dep {dependency}: {} is missing, which gives a deployed contract its \
                     Clarity version: its interface, or {{\"epoch\":…,\"clarity_version\":…}}",
                    json_path.display()
                ));
            }
            let interface = json
                .as_ref()
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
                .filter(|i| i.get("functions").is_some());
            let at = format!("deps/{dependency}.clar");
            original.files.push((at.clone(), text.clone().into_bytes()));
            if let Some(bytes) = json {
                original
                    .files
                    .push((format!("deps/{dependency}.json"), bytes));
            }
            let mut entry = Map::new();
            entry.insert("name".into(), dependency.as_str().into());
            entry.insert("source".into(), at.as_str().into());
            original.entries.push(entry);
            original
                .lines
                .push(format!("{at}: {dependency}, from {}", file.display()));
            original.dependencies.push(Dependency {
                name: dependency.clone(),
                source: text,
                interface,
            });
        }
        // Each contract called, by the file or by a contract given: given, known, or the one
        // imported.
        let given: BTreeSet<&str> = original
            .dependencies
            .iter()
            .map(|d| d.name.as_str())
            .collect();
        let mut missing = vec![];
        let callers = std::iter::once((path.to_owned(), original.source.as_str(), None)).chain(
            original.dependencies.iter().map(|d| {
                let deployer = d.name.split_once('.').map(|(address, _)| address);
                (format!("`{}`", d.name), d.source.as_str(), deployer)
            }),
        );
        for (caller, text, deployer) in callers {
            for (contract, calls) in fetch::references(text, deployer) {
                let needed = calls
                    && contract != name
                    && !given.contains(contract.as_str())
                    && names::provided(&contract).is_none();
                let shown = if names::contract_id(&contract) {
                    format!("`{contract}`")
                } else {
                    format!("`.{contract}`")
                };
                if needed && !missing.iter().any(|(c, _)| *c == shown) {
                    missing.push((shown, caller.clone()));
                }
            }
        }
        if !missing.is_empty() {
            let all: Vec<String> = missing
                .iter()
                .map(|(contract, caller)| format!("{contract}, called by {caller}"))
                .collect();
            return Err(format!(
                "contracts called and not given: {}; give the source of each one with --dep \
                 NAME=FILE.clar, its interface beside it as FILE.json",
                all.join("; ")
            ));
        }
        Ok(original)
    }
}

// The project decided: the Lucid and what the import did, the path of the Lucid source, the files
// to write, `IMPORT.md` last, and the differences of the interface from the original's when one was
// compared.
pub struct Project {
    pub imported: Imported,
    pub lucid: String,
    pub files: Vec<(String, Vec<u8>)>,
    pub differences: Option<Vec<String>>,
}

// The project of `original`, to be written in `out`, decided before anything is: the Lucid, the
// files, the project compiled from them and its interface compared with the original's. A refusal
// of the core stands at its line of the original; a project that does not compile, or whose
// interface differs without `allow_abi_change`, is refused.
pub fn project(
    original: &Original,
    keep_names: bool,
    allow_abi_change: bool,
    out: &Path,
) -> Result<Project, Failure> {
    let imported = import(&Input {
        source: &original.source,
        version: original.version,
        name: &original.name,
        interface: original.interface.as_ref(),
        dependencies: &original.dependencies,
        keep_names,
        deployer: original.deployer.as_deref(),
    })
    .map_err(|refusal| refused(original, refusal))?;
    let lucid = format!("src/{}.luc", imported.label);
    let mut files: Vec<(String, Vec<u8>)> = vec![
        (
            "lucid.json".into(),
            manifest_text(&original.name, &lucid, &original.entries).into_bytes(),
        ),
        (lucid.clone(), imported.lucid.clone().into_bytes()),
    ];
    files.extend(original.files.iter().cloned());
    files.push((".gitignore".into(), manifest::IGNORED.into()));
    // D12: the project built from these files, and its interface compared with the original's.
    let interface = built(out, &files, &original.name)?;
    let differences = original
        .interface
        .as_ref()
        .map(|theirs| differences(&interface, theirs, &imported.constants));
    if let Some(found) = differences.as_ref().filter(|d| !d.is_empty()) {
        if !allow_abi_change {
            return Err(Stage::Import.fail(format!(
                "the interface of {lucid} is not that of {}: {}; nothing is written, and \
                 --allow-abi-change writes the project with these differences listed in \
                 IMPORT.md",
                original.shown,
                found.join("; ")
            )));
        }
    }
    files.push((
        "IMPORT.md".into(),
        report_file(original, &imported, &lucid, differences.as_deref()).into_bytes(),
    ));
    Ok(Project {
        imported,
        lucid,
        files,
        differences,
    })
}

// A refusal of the core, at its line of the original when it has one.
fn refused(original: &Original, refusal: Refusal) -> Failure {
    let message = format!("the import is refused: {}", refusal.reason);
    let Some(line) = refusal.line else {
        return Stage::Import.fail(format!("{}: {message}", original.shown));
    };
    let src = &original.source;
    let start: usize = src
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum();
    let text = src[start..].split('\n').next().unwrap_or("");
    let at = start + (text.len() - text.trim_start().len());
    let end = start + text.trim_end().len();
    Diagnostic::at(
        Path::new(&original.shown),
        src,
        (at, end.max(at)),
        Severity::Error,
        Stage::Import,
        message,
    )
    .into()
}

// The manifest, as `lucidc new` lays one out: the pin, the target, `out_dir`, the contract, and
// the dependencies as `lucidc deps add` writes them.
fn manifest_text(name: &str, source: &str, entries: &[Map<String, Value>]) -> String {
    let mut contract = Map::new();
    contract.insert("name".into(), name.into());
    contract.insert("source".into(), source.into());
    let mut text = format!(
        "{{\n  \"lucidc\": \"{}\",\n  \"epoch\": \"4.1\",\n  \"out_dir\": \"contracts\",\n  \
         \"contracts\": [\n    {}\n  ]",
        manifest::VERSION,
        manifest::entry_text(&contract)
    );
    if !entries.is_empty() {
        let entries: Vec<String> = entries
            .iter()
            .map(|e| format!("    {}", manifest::entry_text(e)))
            .collect();
        text.push_str(&format!(
            ",\n  \"dependencies\": [\n{}\n  ]",
            entries.join(",\n")
        ));
    }
    text.push_str("\n}\n");
    text
}

// The project of `files`, to be written in `out`, compiled as `lucidc build` compiles it, Clarinet
// apart: the interface that the type checker gives of the contract `name`. The files are given to
// the stages of Lucid in place of the disk, where nothing is written yet.
fn built(out: &Path, files: &[(String, Vec<u8>)], name: &str) -> Result<Value, Failure> {
    let mut modules = crate::modules::Modules::default();
    for (path, bytes) in files {
        if let Ok(text) = std::str::from_utf8(bytes) {
            modules.sources.open(&out.join(path), text);
        }
    }
    let path = out.join("lucid.json");
    let text = String::from_utf8_lossy(&files[0].1).into_owned();
    let unbuilt = |Failure(mut found): Failure| {
        found.push(Diagnostic::error(
            Stage::Import,
            format!(
                "the project imported does not compile, and nothing is written in {}: a fault \
                 of lucidc import, or a dependency given without what it needs",
                out.display()
            ),
        ));
        Failure(found)
    };
    let setup = manifest::setup(&path, &text, None, false).map_err(unbuilt)?;
    let parsed = crate::gathered(manifest::read(&setup, &mut modules)).map_err(unbuilt)?;
    let contracts = crate::compile(
        parsed,
        &setup.deps,
        setup.version,
        Some(&setup),
        &modules,
        usize::MAX,
    )
    .map_err(unbuilt)?;
    let contract = contracts
        .into_iter()
        .find(|c| c.name == name)
        .expect("the contract imported");
    Ok(contract.interface)
}

// The differences of the interface of the Lucid from the original's, in words. Each constant of
// the original is compared under the name that the import publishes it with (step 17h): its
// own, or the spelling of Lucid it renamed it to (`err-not-found`, `ERR_NOT_FOUND`), so that a
// constant renamed matches its original and nothing else.
fn differences(lucid: &Value, original: &Value, renamed: &[Constant]) -> Vec<String> {
    let mut theirs = original.clone();
    for v in theirs["variables"].as_array_mut().into_iter().flatten() {
        let name = v["name"].as_str().unwrap_or_default();
        let published = renamed.iter().find(|c| c.clarity == name);
        if let Some(c) = published.filter(|_| v["access"] == "constant") {
            v["name"] = c.published.as_str().into();
        }
    }
    let shown = |ty: &Value| format!("`{}`", types::from_written(ty));
    let access = |a: &Value| a.as_str().unwrap_or_default().replace('_', "-");
    let parameters = |f: &Value| {
        let all: Vec<String> = (f["args"].as_array().into_iter().flatten())
            .map(|p| {
                let name = p["name"].as_str().unwrap_or_default();
                format!("{name}: {}", types::from_written(&p["type"]))
            })
            .collect();
        format!("`({})`", all.join(", "))
    };
    let items = verify::interface_differences(lucid, &theirs);
    items
        .into_iter()
        .map(|item| {
            let what = format!("the {} `{}`", item.noun, item.name);
            let (ours, theirs) = match (&item.compiled, &item.deployed) {
                (None, _) => return format!("{what}, which the original has and the Lucid not"),
                (_, None) => return format!("{what}, which the Lucid has and the original not"),
                (Some(a), Some(b)) => (a, b),
            };
            let (a, b) = match item.noun {
                "function" if ours["access"] != theirs["access"] => {
                    (access(&ours["access"]), access(&theirs["access"]))
                }
                "function" if parameters(ours) != parameters(theirs) => {
                    (parameters(ours), parameters(theirs))
                }
                "function" => (
                    shown(&ours["outputs"]["type"]),
                    shown(&theirs["outputs"]["type"]),
                ),
                "map" => {
                    let map = |m: &Value| {
                        format!(
                            "`Map<{}, {}>`",
                            types::from_written(&m["key"]),
                            types::from_written(&m["value"])
                        )
                    };
                    (map(ours), map(theirs))
                }
                _ => (shown(&ours["type"]), shown(&theirs["type"])),
            };
            format!("{what}: {a} in the Lucid, {b} in the original")
        })
        .collect()
}

// What the import counted: the definitions in Lucid and in blocks, the forms run at deployment
// kept in blocks, the migrations.
pub struct Counts {
    pub lucid: usize,
    pub clarity: usize,
    pub deployment: usize,
    pub migrations: usize,
}
pub fn counts(imported: &Imported) -> Counts {
    let blocks = imported.notes.iter().filter(|n| n.kind == Kind::Clarity);
    let defined: BTreeSet<&str> = blocks
        .clone()
        .filter_map(|n| n.definition.as_deref())
        .collect();
    let deployment = blocks.filter(|n| n.definition.is_none()).count();
    let migrations = (imported.notes.iter())
        .filter(|n| n.kind == Kind::Migration)
        .count();
    Counts {
        lucid: imported.definitions - defined.len(),
        clarity: defined.len(),
        deployment,
        migrations,
    }
}
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

// Where the contract comes from, in a sentence: `SP….token, deployed in Clarity 2 at height 7`.
pub fn origin(original: &Original) -> String {
    match (&original.id, original.publish_height) {
        (Some(id), Some(height)) => format!(
            "{id}, deployed in Clarity {} at height {height}",
            original.version
        ),
        _ => format!(
            "{}, in Clarity {}, deployed as `{}`",
            original.shown, original.version, original.name
        ),
    }
}

// The report as one JSON object, `{"schema":1,"type":"import",…}`: the command's, whose `files`
// are the paths written and `out` the folder; the playground's, whose `files` are the paths and
// the texts, `[["lucid.json", "{…}"], …]`, and which has no folder.
pub fn json_report(
    original: &Original,
    project: &Project,
    out: Option<&Path>,
    files: Value,
) -> Value {
    let imported = &project.imported;
    let differences = project.differences.as_deref();
    let c = counts(imported);
    let notes: Vec<Value> = imported
        .notes
        .iter()
        .map(|n| {
            json!({
                "kind": n.kind.name(),
                "line": n.line,
                "lucid_line": n.lucid_line,
                "definition": n.definition,
                "reason": n.reason,
            })
        })
        .collect();
    let mut report = Map::new();
    let mut put = |key: &str, value: Value| {
        report.insert(key.into(), value);
    };
    put("schema", json!(1));
    put("type", json!("import"));
    put("compiler", json!(manifest::VERSION));
    put(
        "original",
        json!({
            "id": original.id,
            "file": original.file,
            "api": original.api,
            "clarity_version": original.version,
            "publish_height": original.publish_height,
        }),
    );
    put("contract", json!(original.name));
    put("label", json!(imported.label));
    if let Some(out) = out {
        put("out", json!(out.display().to_string()));
    }
    put("files", files);
    put("dependencies", json!(original.entries));
    put(
        "definitions",
        json!({ "lucid": c.lucid, "clarity": c.clarity, "deployment": c.deployment }),
    );
    put("migrations", json!(c.migrations));
    put("notes", Value::Array(notes));
    put(
        "comments",
        json!({ "kept": imported.comments.0, "total": imported.comments.1 }),
    );
    let constants: Vec<Value> = (imported.constants.iter())
        .map(|c| {
            json!({
                "name": c.clarity,
                "lucid": c.lucid,
                "published": c.published,
                "taken": c.taken,
            })
        })
        .collect();
    put("constants", Value::Array(constants));
    put(
        "interface",
        json!({
            "compared": differences.is_some(),
            "same": differences.map(<[String]>::is_empty),
            "differences": differences.unwrap_or_default(),
        }),
    );
    Value::Object(report)
}

// IMPORT.md, beside the manifest: where the contract comes from, how to check it, and each note
// of the Lucid with its line, in the Lucid and in the original, and its reason.
fn report_file(
    original: &Original,
    imported: &Imported,
    lucid: &str,
    differences: Option<&[String]>,
) -> String {
    let cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
    let mut md = format!("# The import of `{}`\n\n", original.name);
    let whence = match (&original.id, &original.api, original.publish_height) {
        (Some(id), Some(api), Some(height)) => format!(
            "the contract `{id}`, deployed in Clarity {} at height {height}, as {api} serves it",
            original.version
        ),
        _ => format!(
            "the Clarity of `{}`, read as Clarity {}, deployed as `{}`",
            original.shown, original.version, original.name
        ),
    };
    md.push_str(&format!(
        "[{lucid}]({lucid}) is the Lucid of {whence}, written by `lucidc import` (lucidc {}). \
         It compiles to Clarity 7.\n\n",
        manifest::VERSION
    ));
    match differences {
        None => md.push_str(
            "Its interface is not compared with the original's: none was given (`--interface`).\n\n",
        ),
        Some([]) => md.push_str(
            "The type checker gives it the interface of the original: the same functions, with \
             the same parameters and results, the same maps, variables and tokens, and the \
             constants, each under the name that the Lucid publishes (below).\n\n",
        ),
        Some(found) => {
            md.push_str(
                "Its interface is not the original's, which `--allow-abi-change` let through:\n\n",
            );
            for d in found {
                md.push_str(&format!("- {d}\n"));
            }
            md.push('\n');
        }
    }
    md.push_str("## Checking it\n\n");
    md.push_str(
        "- `lucidc build` compiles the project, has Clarinet validate it with its \
         dependencies, and writes the Clarity to `contracts/`.\n\
         - That Clarity is not the original's: it is written by lucidc, in Clarity 7. Compare \
         their behaviour: run the tests of the original against both, or the same calls in a \
         simnet.\n\
         - Read each definition kept in Clarity and each migration below against the original.\n",
    );
    if original.id.is_some() && !original.entries.is_empty() {
        md.push_str(
            "- `lucidc deps check` compares the contracts of `deps/` with the node, and checks \
             that those recorded as not deployed still are not.\n",
        );
    }
    let rows = |kind: Kind| {
        let mut rows = String::new();
        for n in imported.notes.iter().filter(|n| n.kind == kind) {
            let definition = n
                .definition
                .as_ref()
                .map_or("—".to_owned(), |d| format!("`{d}`"));
            rows.push_str(&format!(
                "| [{line}]({lucid}#L{line}) | {} | {} | {} |\n",
                n.line,
                cell(&definition),
                cell(&n.reason),
                line = n.lucid_line
            ));
        }
        rows
    };
    md.push_str("\n## Kept in Clarity\n\n");
    let kept = rows(Kind::Clarity);
    if kept.is_empty() {
        md.push_str("Nothing: every definition is written in Lucid.\n");
    } else {
        md.push_str(
            "Each is in a `clarity { }` block, the Clarity of the original migrated to Clarity \
             7, under a `// lucidc import:` line that gives its reason.\n\n\
             | Line | Original | Definition | Reason |\n|---|---|---|---|\n",
        );
        md.push_str(&kept);
    }
    let renamed: Vec<&Constant> = (imported.constants.iter())
        .filter(|c| c.published != c.clarity)
        .collect();
    let kept: Vec<&Constant> = (imported.constants.iter())
        .filter(|c| c.published == c.clarity)
        .collect();
    if !imported.constants.is_empty() {
        md.push_str("\n## Constants\n\n");
    }
    if !renamed.is_empty() {
        md.push_str(
            "Each takes the spelling of Lucid, which publishes it under that name: a constant \
             is part of the interface, and a caller that reads it by its old name reads nothing.\n\n\
             | Original | Lucid and published |\n|---|---|\n",
        );
        for c in &renamed {
            md.push_str(&format!(
                "| `{}` | `{}` |\n",
                cell(&c.clarity),
                cell(&c.lucid)
            ));
        }
    }
    if !kept.is_empty() {
        if !renamed.is_empty() {
            md.push('\n');
        }
        md.push_str(
            "Each keeps its name through `@name`, under a spelling of its own: the spelling of \
             Lucid it would take is that of another constant or definition.\n\n\
             | Original | Lucid | Spelling taken |\n|---|---|---|\n",
        );
        for c in &kept {
            md.push_str(&format!(
                "| `{}` | `{}` | `{}` |\n",
                cell(&c.clarity),
                cell(&c.lucid),
                cell(c.taken.as_deref().unwrap_or_default())
            ));
        }
    }
    md.push_str("\n## Migrated\n\n");
    let migrated = rows(Kind::Migration);
    if migrated.is_empty() {
        md.push_str("Nothing: no form of Clarity 1 to 3 needed another form in Clarity 7.\n");
    } else {
        md.push_str(
            "Each is a form of Clarity 1 to 3 written as Clarity 7 has it.\n\n\
             | Line | Original | Definition | What changed |\n|---|---|---|---|\n",
        );
        md.push_str(&migrated);
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each constant of the original is compared under the name the import gave it (step 17h):
    // `zUSDC` renamed `ZUSDC` matches it, `sBTC` kept through `@name` matches itself, and a
    // constant under another name is a difference, which comparing up to case and separators
    // missed or invented.
    #[test]
    fn the_constants_are_compared_through_the_renames_of_the_import() {
        let constant =
            |name: &str| json!({ "name": name, "type": "uint128", "access": "constant" });
        let interface = |names: &[&str]| {
            json!({
                "functions": [],
                "variables": names.iter().map(|n| constant(n)).collect::<Vec<_>>(),
                "maps": [], "fungible_tokens": [], "non_fungible_tokens": [],
            })
        };
        let renamed = [
            Constant {
                clarity: "zUSDC".into(),
                lucid: "ZUSDC".into(),
                published: "ZUSDC".into(),
                taken: None,
            },
            Constant {
                clarity: "err-x".into(),
                lucid: "ERR_X".into(),
                published: "ERR_X".into(),
                taken: None,
            },
        ];
        let original = interface(&["zUSDC", "err-x", "sBTC"]);
        assert!(
            differences(&interface(&["ZUSDC", "ERR_X", "sBTC"]), &original, &renamed).is_empty()
        );
        assert_eq!(
            differences(
                &interface(&["Z_USDC", "ERR_X", "sBTC"]),
                &original,
                &renamed
            ),
            [
                "the variable `ZUSDC`, which the original has and the Lucid not",
                "the variable `Z_USDC`, which the Lucid has and the original not",
            ]
        );
        assert_eq!(
            differences(&interface(&["ZUSDC", "ERR_X", "SBTC"]), &original, &renamed),
            [
                "the variable `SBTC`, which the Lucid has and the original not",
                "the variable `sBTC`, which the original has and the Lucid not",
            ]
        );
    }
}
