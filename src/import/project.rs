// The project that `lucidc import` writes (v0.17, step 17e), out of the feature `cli` since step
// 17g so that the playground writes the same one: the contract imported and where it comes from,
// the files of the project, its check (D12) and the report. The network, the disk and
// the options of the command line are the caller's: import/cli.rs asks the node with curl and
// writes the folder; playground.rs (`lucid_import`) is given the node's answers and the files by
// the page, which writes nothing either until the project is decided.
//
// The check (D12): the project is compiled as `lucidc build` compiles it, Clarinet apart, from the
// very files to write, given to the stages of Lucid in place of the disk; the interface that the
// type checker gives of the contract is compared with the original's, the node's or the one given
// (`--interface`). Clarinet is left to the command, which has it check the project when it finds
// it (import/cli.rs, step 23d), to `lucidc build` in the folder written, or to Clarinet's check in
// the page: what is decided here depends on none of them. Each `clarity` block that keeps the
// lines of the original says where they stand (`Imported::blocks`), for the errors of Clarinet.
//
// Into a project (step 17j, `--into lucid.json`, the page's *Convert in this project*): the same
// import, its Lucid added to the contracts of an existing project, in place of the Clarity it
// converts. A deployed contract keeps its id, which names the Lucid contract in the manifest: the
// build deploys it there, so that each contract that names it is unchanged; its interface stays
// in the project, `deps/ID.json`, which no entry lists (step 17m). Its Lucid is in `deps/`, which
// holds what the project calls without owning, Clarity or Lucid; `src/`, the project's own
// contracts. A file keeps its name, its Lucid in `src/`. The project's own files give what a file
// needs (`into`).
//
// What the import did is said in the Lucid, and in the report at the time of the import (step
// 17l): its first line, where it comes from, `// Imported from SP….vault.` or `// Imported from
// vault.clar.`, which no edit makes false; a definition kept in a `clarity` block, a migration and
// a constant renamed beyond the rule of Naming at their line (import.rs). No file of notes: they
// were one more file to open, and went stale at the first edit. Whether the interface is still
// the original's is computed, never written (`same_interface`).
use super::{import, Constant, Dependency, Imported, Input, Kind, Refusal};
use crate::analysis::Sources;
use crate::diagnostics::{Diagnostic, Severity, Stage};
use crate::verify::Change;
use crate::{fetch, manifest, names, types, verify, Failure};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
    // A deployed contract's interface as the node served it, which a conversion into a project
    // keeps (step 17m).
    pub served: Option<Vec<u8>>,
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
    // each one that a source names, a contract that a source names and that the node does not
    // have recorded as not deployed (D13, step 17i).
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
            served: Some(contract.served.clone()),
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
    // Into a project (step 17j), `lucid` gives its contracts written in Lucid, their Clarity and
    // their interface, which the file may call too; `deps`, its Clarity dependencies.
    pub fn file(
        file: File,
        deps: &[(String, String)],
        lucid: Vec<Dependency>,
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
        if let Some(why) = names::name_problem(name) {
            return Err(format!(
                "`{name}` is not the name of a contract, as {why}: give one with --name"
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
            served: None,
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
            // Its interface, or its epoch and version alone, which the import reads too.
            let interface = json
                .as_ref()
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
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
        original.dependencies.extend(lucid);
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
// to write, and the differences of the interface from the original's when one was compared.
pub struct Project {
    pub imported: Imported,
    pub lucid: String,
    pub files: Vec<(String, Vec<u8>)>,
    pub differences: Option<Vec<String>>,
    // Into a project (step 17j): the files that the Lucid replaces, removed, by their path from the
    // folder of the manifest; `None` for a new project.
    pub removed: Option<Vec<String>>,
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
    let imported = provenance(original, imported);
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
                 --allow-abi-change writes the project with these differences, which its report \
                 lists",
                original.shown,
                found.join("; ")
            )));
        }
    }
    Ok(Project {
        imported,
        lucid,
        files,
        differences,
        removed: None,
    })
}

// The project that a conversion goes into (step 17j): its manifest, by its path and its text, and
// its files, read through `sources`: the texts that the page gives, or the disk.
pub struct Target {
    pub manifest: PathBuf,
    // The manifest as the messages name it: as given.
    pub shown: String,
    pub text: String,
    pub sources: Sources,
}
impl Target {
    pub(crate) fn root(&self) -> &Path {
        self.manifest.parent().unwrap_or(Path::new(""))
    }
    // A file of the project, by its path from the folder of the manifest.
    pub(crate) fn read(&self, path: &str) -> Option<String> {
        self.sources.read(&self.root().join(path)).ok()
    }
}
// What a conversion into a project converts: a deployed contract, fetched with the contracts that
// its source names (`Original::fetched`); or a Clarity file, by its path as given (`path`) and from
// the folder of the manifest (`within`, none outside it), with its version, its name and its
// interface when given, which its entry in the manifest and the `.json` beside it give otherwise.
pub enum Converting {
    Deployed(Box<Original>),
    File {
        file: File,
        within: Option<String>,
        named: bool,
    },
}

// `path` written plainly, as the page writes the paths of a project: no `.` nor empty step, a
// `..` folded into the step before it.
pub fn plain(path: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for step in path.split('/') {
        match step {
            "" | "." => {}
            ".." if out.last().is_some_and(|s| *s != "..") => {
                out.pop();
            }
            _ => out.push(step),
        }
    }
    out.join("/")
}

// The `.json` beside a Clarity source, `deps/feed.json` for `deps/feed.clar`.
fn beside(source: &str) -> String {
    format!("{}.json", source.strip_suffix(".clar").unwrap_or(source))
}

// A conversion into the project `target` (`lucidc import … --into lucid.json`, *Convert in this
// project*), decided before anything is written: the original, its Lucid, its entry in
// `contracts` in place of its entry in `dependencies`, the files of that entry removed, and the
// contracts that it names and the project lacks added as `lucidc deps add` adds them. A deployed
// contract is named by its id, where the build deploys it, its Lucid in `deps/` and its interface
// kept, `deps/ID.json`, in no entry; a file keeps its name, its Lucid in `src/`.
// The project must compile before, and does after, its interface the original's unless
// `allow_abi_change`. Refused: a contract that Clarinet deploys itself, one that the project has
// in Lucid already, a file of a deployed dependency (converted by its id), and a contract that a
// dependency deployed in an earlier epoch needs before it, which Clarinet could not deploy after
// the Lucid, in epoch 4.1.
pub fn into(
    target: &Target,
    converting: Converting,
    keep_names: bool,
    allow_abi_change: bool,
) -> Result<(Original, Project), Failure> {
    let fail = |message: String| Stage::Import.fail(message);
    let shown = &target.shown;
    // The project as it is, compiled: its contracts written in Lucid, which a file may call.
    let note = format!(
        "{shown}: the project does not compile, and nothing is converted into it: a conversion \
         goes into a project that compiles"
    );
    let built = compiled(
        &target.manifest,
        &target.text,
        target.sources.clone(),
        &note,
    )?;
    let deps =
        fetch::dependencies(&target.text).map_err(|r| r.at(&target.manifest, &target.text))?;
    let contracts = fetch::contracts(&target.text);
    let name_of = |v: &Value| v["name"].as_str().unwrap_or_default().to_owned();
    let is_contract = |name: &str| contracts.iter().any(|c| c["name"] == name);
    let source_of = |v: &Value| v["source"].as_str().map(plain);
    // The contract converted, its name in the project, and its entry among the dependencies.
    // The file converted, by its path in the project, when it is in it and listed nowhere.
    let mut unlisted: Option<String> = None;
    let (mut original, name, replaced) = match converting {
        Converting::Deployed(original) => {
            let mut original = *original;
            let id = original.id.clone().expect("a deployed contract");
            convertible(target, &id)?;
            let replaced = deps.iter().position(|d| d["name"] == id.as_str());
            // Named by its id, `.name` written by its id too (import.rs, `of_deployer`).
            original.name = id.clone();
            (original, id, replaced)
        }
        Converting::File {
            mut file,
            within,
            named,
        } => {
            let replaced = within
                .as_ref()
                .and_then(|w| deps.iter().position(|d| source_of(d).as_ref() == Some(w)));
            if let Some(i) = replaced {
                let listed = name_of(&deps[i]);
                if names::contract_id(&listed) {
                    return Err(fail(format!(
                        "{}: the source of `{listed}`, a deployed contract: convert it by its \
                         id, `lucidc import {listed} --into {shown}`, which keeps it",
                        file.path
                    )));
                }
                if named && file.name != listed {
                    return Err(fail(format!(
                        "--name {}: {shown} names {} `{listed}`",
                        file.name, file.path
                    )));
                }
                file.name = listed;
            } else if is_contract(&file.name)
                || deps.iter().any(|d| d["name"] == file.name.as_str())
            {
                return Err(fail(format!(
                    "`{}` is a contract of {shown} already: rename the file, or give another \
                     name with --name",
                    file.name
                )));
            }
            // Its version and its interface, from the `.json` beside it when not given.
            let meta = within.as_ref().and_then(|w| {
                let text = target.read(&beside(w))?;
                serde_json::from_str::<Value>(&text).ok()
            });
            if file.version.is_none() {
                file.version = meta
                    .as_ref()
                    .and_then(|b| clarity_version(&b["clarity_version"]));
            }
            if file.interface.is_none() {
                file.interface = meta.filter(|b| b.get("functions").is_some());
            }
            // The Clarity dependencies of the project, and its contracts written in Lucid that
            // the file names, given to the import.
            let given: Vec<(String, String)> = (deps.iter().enumerate())
                .filter(|(i, d)| Some(*i) != replaced && d["source"].is_string())
                .filter_map(|(_, d)| Some((name_of(d), source_of(d)?)))
                .collect();
            let named_here: BTreeSet<String> = fetch::references(&file.source, None)
                .into_iter()
                .map(|(c, _)| c)
                .collect();
            let lucid = (built.iter())
                .filter(|c| named_here.contains(&c.name))
                .map(|c| Dependency {
                    name: c.name.clone(),
                    source: c.built.program.text.clone(),
                    interface: Some(c.interface.clone()),
                })
                .collect();
            let root = target.root();
            let read = |path: &Path| {
                target
                    .sources
                    .read(&root.join(path))
                    .map_err(|e| format!("{}: {e}", path.display()))
            };
            let json = |path: &Path| {
                target
                    .sources
                    .read(&root.join(path))
                    .ok()
                    .map(String::into_bytes)
            };
            let name = file.name.clone();
            let original = Original::file(file, &given, lucid, &read, &json).map_err(fail)?;
            unlisted = within.filter(|_| replaced.is_none());
            (original, name, replaced)
        }
    };
    // A dependency deployed before epoch 4.1 that needs the contract deployed before it, to call
    // it or for a trait: Clarinet deploys a contract after those it uses, and the Lucid deploys
    // in epoch 4.1, which takes Clarity 7 only (step 17k: "Clarity 2 can not be used with 4.1",
    // in `clarinet check`, the playground's check and the SDK), so that dependency cannot follow
    // it there.
    for older in older(target, &deps) {
        if Some(older.index) != replaced && older.needed.contains(&name) {
            let caller = &older.name;
            return Err(fail(format!(
                "`{caller}` (epoch {}) uses `{name}`: convert `{caller}` first",
                older.epoch
            )));
        }
    }
    let imported = import(&Input {
        source: &original.source,
        version: original.version,
        name: &original.name,
        interface: original.interface.as_ref(),
        dependencies: &original.dependencies,
        keep_names,
        deployer: original.deployer.as_deref(),
    })
    .map_err(|refusal| refused(&original, refusal))?;
    let imported = provenance(&original, imported);
    // Its Lucid under a path that the project does not hold, named after its label as `src/`
    // names a contract: in `deps/` for a deployed contract, which the project calls without owning
    // it (`deps/AlexVault.luc` beside `src/AlexVault.luc`, the visitor's `alex-vault`); in `src/`
    // for a file, a contract of the project's deployer.
    let label = &imported.label;
    let folder = if original.id.is_some() { "deps" } else { "src" };
    let lucid = (1..)
        .map(|n| match n {
            1 => format!("{folder}/{label}.luc"),
            _ => format!("{folder}/{label}{n}.luc"),
        })
        .find(|path| target.read(path).is_none())
        .expect("a free path");
    // The files of the entry replaced, and those of the file converted when it is in the project.
    // A deployed contract leaves its interface (step 17m): `deps/ID.json`, as `lucidc deps add`
    // writes it beside a contract, listed by no entry, so that the build of the playground still
    // compares the Lucid's interface with it; the Lucid deploys at the id.
    let kept = original.id.as_ref().map(|id| format!("deps/{id}.json"));
    let mut removed: Vec<String> = vec![];
    let replaced_source = replaced.and_then(|i| source_of(&deps[i]));
    for source in replaced_source.iter().chain(&unlisted) {
        for path in [source.clone(), beside(source)] {
            if target.read(&path).is_some()
                && !removed.contains(&path)
                && kept.as_deref() != Some(path.as_str())
            {
                removed.push(path);
            }
        }
    }
    // The contracts that it names: those that the project lacks, added as `lucidc deps add` adds
    // them; the interface of one that the project has with its epoch and version only, written as
    // served, for the Lucid's calls (D5).
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut entries = vec![];
    let mut lines = vec![];
    for (entry, line) in original.entries.iter().zip(&original.lines) {
        let named = entry["name"].as_str().unwrap_or_default();
        let theirs = |path: &str| {
            original
                .files
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, b)| b)
        };
        let present = deps.iter().find(|d| d["name"] == named);
        // The original itself, which a dependency calls back (fetch.rs, `written`): the Lucid
        // takes its id here, and that dependency calls the Lucid.
        if is_contract(named) || named == name {
            continue;
        }
        if let Some(present) = present {
            let (Some(source), Some(served)) =
                (source_of(present), theirs(&format!("deps/{named}.json")))
            else {
                continue;
            };
            let json = beside(&source);
            let typed = |text: &str| {
                serde_json::from_str::<Value>(text).is_ok_and(|v| v.get("functions").is_some())
            };
            let ours = target.read(&json);
            if original.id.is_some()
                && !ours.as_deref().is_some_and(typed)
                && typed(&String::from_utf8_lossy(served))
            {
                files.push((json.clone(), served.clone()));
                lines.push(format!(
                    "{json}: the interface of {named}, which the Lucid calls"
                ));
            }
            continue;
        }
        for path in [format!("deps/{named}.clar"), format!("deps/{named}.json")] {
            if let Some(bytes) = theirs(&path) {
                files.push((path, bytes.clone()));
            }
        }
        entries.push(entry.clone());
        lines.push(line.clone());
    }
    if let (Some(path), Some(served)) = (&kept, &original.served) {
        files.push((path.clone(), served.clone()));
    }
    // The manifest: the entry replaced removed, the list too when it is left empty; the contract
    // added; the dependencies added.
    let edit = |e: String| {
        fail(format!(
            "{shown} could not be edited ({e}): nothing is written"
        ))
    };
    let mut text = target.text.clone();
    if let Some(i) = replaced {
        let path = if deps.len() == 1 {
            vec![manifest::key("dependencies")]
        } else {
            vec![manifest::key("dependencies"), manifest::Step::Index(i)]
        };
        text = manifest::without(&text, &path).map_err(edit)?;
    }
    let mut contract = Map::new();
    contract.insert("name".into(), name.as_str().into());
    contract.insert("source".into(), lucid.as_str().into());
    text = manifest::with_entries(&text, "contracts", &[manifest::entry_text(&contract)])
        .map_err(edit)?;
    if !entries.is_empty() {
        let added: Vec<String> = entries.iter().map(manifest::entry_text).collect();
        text = manifest::with_entries(&text, "dependencies", &added).map_err(edit)?;
    }
    let shown_manifest = target
        .manifest
        .file_name()
        .map_or("lucid.json".into(), |f| f.to_string_lossy().into_owned());
    files.insert(0, (lucid.clone(), imported.lucid.clone().into_bytes()));
    files.insert(0, (shown_manifest.clone(), text.clone().into_bytes()));
    // D12: the project built from these files, and the interface of the contract compared with
    // the original's.
    let mut sources = target.sources.clone();
    for (path, bytes) in &files {
        sources.open(&target.root().join(path), String::from_utf8_lossy(bytes));
    }
    let note = format!(
        "the project with the Lucid of {} does not compile, and nothing is written: a fault of \
         lucidc import, or a contract of the project that needs the original",
        original.shown
    );
    let after = compiled(&target.manifest, &text, sources, &note)?;
    let interface = after
        .into_iter()
        .find(|c| c.name == name)
        .expect("the contract converted")
        .interface;
    let differences = original
        .interface
        .as_ref()
        .map(|theirs| differences(&interface, theirs, &imported.constants));
    if let Some(found) = differences.as_ref().filter(|d| !d.is_empty()) {
        if !allow_abi_change {
            return Err(fail(format!(
                "the interface of {lucid} is not that of {}: {}; nothing is written, and \
                 --allow-abi-change converts it with these differences, which its report lists",
                original.shown,
                found.join("; ")
            )));
        }
    }
    original.entries = entries;
    original.lines = lines;
    Ok((
        original,
        Project {
            imported,
            lucid,
            files,
            differences,
            removed: Some(removed),
        },
    ))
}

// Whether the deployed contract `id` converts into the project `target` at its id: not one that
// Clarinet deploys itself, nor one that the project has in Lucid already.
pub fn convertible(target: &Target, id: &str) -> Result<(), Failure> {
    let fail = |message: String| Stage::Import.fail(message);
    if names::known_to_clarinet(id) {
        return Err(fail(format!(
            "`{id}` is deployed by Clarinet at its id, where its Lucid cannot stand: convert it \
             to a new project, without --into"
        )));
    }
    if fetch::contracts(&target.text)
        .iter()
        .any(|c| c["name"] == id)
    {
        return Err(fail(format!(
            "`{id}` is a contract of {} already, written in Lucid",
            target.shown
        )));
    }
    Ok(())
}

// A Clarity dependency of a project deployed before epoch 4.1: its place among the dependencies,
// its name, its epoch as the messages write it (2.05), and the contracts that it needs deployed
// before it (`fetch::needed`), which Clarinet cannot deploy after it once they are in Lucid.
struct Older {
    index: usize,
    name: String,
    epoch: String,
    needed: BTreeSet<String>,
}
// The Clarity dependencies `deps` of `target` deployed before epoch 4.1, by the epoch of the
// `.json` beside each source (4.1 without one).
fn older(target: &Target, deps: &[Value]) -> Vec<Older> {
    let mut found = vec![];
    for (index, d) in deps.iter().enumerate() {
        let Some(source) = d["source"].as_str().map(plain) else {
            continue;
        };
        let meta = target
            .read(&beside(&source))
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let epoch = meta
            .as_ref()
            .and_then(|m| m["epoch"].as_str())
            .unwrap_or("Epoch41");
        let (Some(text), true) = (target.read(&source), epoch != "Epoch41") else {
            continue;
        };
        let name = d["name"].as_str().unwrap_or_default().to_owned();
        let deployer = name.split_once('.').map(|(address, _)| address);
        // `Epoch30` as 3.0, `Epoch2_05` as 2.05.
        let digits = epoch.trim_start_matches("Epoch");
        let epoch = match digits.split_once('_') {
            Some((major, minor)) => format!("{major}.{minor}"),
            None if digits.len() == 2 => format!("{}.{}", &digits[..1], &digits[1..]),
            None => digits.to_owned(),
        };
        let needed = fetch::needed(&text, deployer);
        found.push(Older {
            index,
            name,
            epoch,
            needed,
        });
    }
    found
}

// The order in which deployed contracts convert into the project `target` at their ids
// (`lucidc import ID… --into`, the playground's *Convert all to Lucid*): each id once, those
// that a dependency deployed before epoch 4.1 needs after it (`into` refuses them before), and
// otherwise in the order given. A cycle, which the chain does not allow, leaves the first
// remaining one next, which `into` then refuses.
pub fn order(target: &Target, ids: &[String]) -> Vec<String> {
    let mut left: Vec<String> = vec![];
    for id in ids {
        if !left.contains(id) {
            left.push(id.clone());
        }
    }
    let older = fetch::dependencies(&target.text)
        .map(|deps| older(target, &deps))
        .unwrap_or_default();
    let needs =
        |user: &str, id: &str| (older.iter()).any(|o| o.name == user && o.needed.contains(id));
    let mut order = vec![];
    while !left.is_empty() {
        let next = (left.iter())
            .position(|id| !left.iter().any(|o| o != id && needs(o, id)))
            .unwrap_or(0);
        order.push(left.remove(next));
    }
    order
}

// Several deployed contracts converted into the project `target` at their ids, each as `into`
// converts one, in their `order`, each into the project that the one before it left; decided
// before anything is written, and all of them or none: the first refusal refuses the whole.
pub struct Converted {
    // Each contract, its original and its conversion, in the order converted.
    pub each: Vec<(Original, Project)>,
    // The files to write, the manifest first, each once, as the last conversion that wrote it
    // left it; the files of the project to remove.
    pub files: Vec<(String, Vec<u8>)>,
    pub removed: Vec<String>,
}
pub fn into_all(
    target: &Target,
    originals: Vec<Original>,
    keep_names: bool,
    allow_abi_change: bool,
) -> Result<Converted, Failure> {
    let ids: Vec<String> = (originals.iter())
        .map(|o| o.id.clone().expect("a deployed contract"))
        .collect();
    let mut originals: Vec<Option<Original>> = originals.into_iter().map(Some).collect();
    let mut step = Target {
        manifest: target.manifest.clone(),
        shown: target.shown.clone(),
        text: target.text.clone(),
        sources: target.sources.clone(),
    };
    let root = target.root().to_owned();
    // Each path written or removed, in the order first touched: its bytes, or `None` once removed.
    let mut touched: Vec<(String, Option<Vec<u8>>)> = vec![];
    let mut each = vec![];
    for id in order(target, &ids) {
        let i = ids.iter().position(|o| *o == id).expect("an id given");
        let original = originals[i].take().expect("each id once");
        let (original, project) = into(
            &step,
            Converting::Deployed(Box::new(original)),
            keep_names,
            allow_abi_change,
        )?;
        let mut touch = |path: &str, bytes: Option<Vec<u8>>| match touched
            .iter_mut()
            .find(|(p, _)| p == path)
        {
            Some(found) => found.1 = bytes,
            None => touched.push((path.to_owned(), bytes)),
        };
        for (path, bytes) in &project.files {
            step.sources
                .open(&root.join(path), String::from_utf8_lossy(bytes));
            touch(path, Some(bytes.clone()));
        }
        for path in project.removed.iter().flatten() {
            step.sources.remove(&root.join(path));
            touch(path, None);
        }
        step.text = String::from_utf8_lossy(&project.files[0].1).into_owned();
        each.push((original, project));
    }
    let manifest = each.first().map(|(_, p)| p.files[0].0.clone());
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut removed = vec![];
    for (path, bytes) in touched {
        match bytes {
            Some(bytes) if Some(&path) == manifest.as_ref() => files.insert(0, (path, bytes)),
            Some(bytes) => files.push((path, bytes)),
            // A file of the project before, not one that a conversion wrote then removed.
            None if target.read(&path).is_some() => removed.push(path),
            None => {}
        }
    }
    Ok(Converted {
        each,
        files,
        removed,
    })
}

// A refusal of the core, at its line of the original when it has one.
fn refused(original: &Original, refusal: Refusal) -> Failure {
    let message = format!("the import is refused: {}", refusal.reason);
    let Some(line) = refusal.line else {
        return Stage::Import.fail(format!("{}: {message}", original.shown));
    };
    at_line(original, line, message).into()
}
// A refusal of the import at the line `line` of the original, from its first character to its
// last: of its core, or of Clarinet's check of the import (import/cli.rs, step 23d).
pub(crate) fn at_line(original: &Original, line: usize, message: String) -> Diagnostic {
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
}

// The Lucid of `original` with its provenance as its first line (step 17l), `// Imported from
// SP….vault.` or `// Imported from vault.clar.`, the notes at their lines under it: where the
// contract comes from, which no edit makes false. Neither its interface nor its counts, which an
// edit may.
fn provenance(original: &Original, mut imported: Imported) -> Imported {
    let whence = match (&original.id, &original.file) {
        (Some(id), _) => id.clone(),
        (None, Some(file)) => Path::new(file)
            .file_name()
            .map_or(file.clone(), |f| f.to_string_lossy().into_owned()),
        (None, None) => original.shown.clone(),
    };
    let whence = whence.replace(['\n', '\r'], " ");
    imported.lucid = format!("// Imported from {whence}.\n\n{}", imported.lucid);
    for note in &mut imported.notes {
        note.lucid_line += 2;
    }
    for block in &mut imported.blocks {
        block.lucid_line += 2;
    }
    imported
}

// The deployed contract that a Lucid source was converted from, which its first line names:
// `// Imported from SP….vault.`; `None` for a conversion of a file, or another first line.
pub fn provenance_id(source: &str) -> Option<String> {
    let line = source.lines().next()?;
    let id = line.strip_prefix("// Imported from ")?.strip_suffix('.')?;
    names::contract_id(id).then(|| id.to_owned())
}

// Whether the interface `lucid` that the type checker gives of a contract converted by the import
// is still the interface `original` of the contract it was converted from (step 17l), as the
// import's check compares them (D12). The playground computes it at each build, so that it says
// it only while it is true.
pub fn same_interface(lucid: &Value, original: &Value) -> bool {
    interface_changes(lucid, original, ("original", "Lucid")).is_empty()
}
// The changes of the interface `lucid` from the interface `original` of the contract it was
// converted from, private functions included, each constant of the original under its own name,
// or under the spelling of Lucid that the import gives it, `ERR_TOO_BIG` for `err-too-big`;
// `sides`, what the words call each one (verify.rs, `changes`).
pub fn interface_changes(lucid: &Value, original: &Value, sides: (&str, &str)) -> Vec<Change> {
    let published = |name: &str| {
        (lucid["variables"].as_array().into_iter().flatten())
            .any(|v| v["name"] == name && v["access"] == "constant")
    };
    let renamed: Vec<(String, String)> = (original["variables"].as_array().into_iter().flatten())
        .filter(|v| v["access"] == "constant")
        .filter_map(|v| {
            let name = v["name"].as_str()?;
            let spelling = super::constant_of(name);
            (!published(name) && published(&spelling)).then(|| (name.to_owned(), spelling))
        })
        .collect();
    let options = verify::Options {
        private_functions: true,
        renamed: Some(&renamed),
        traits: None,
        sides,
    };
    verify::changes(original, lucid, &options)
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
    let mut sources = Sources::default();
    for (path, bytes) in files {
        if let Ok(text) = std::str::from_utf8(bytes) {
            sources.open(&out.join(path), text);
        }
    }
    let path = out.join("lucid.json");
    let text = String::from_utf8_lossy(&files[0].1).into_owned();
    let note = format!(
        "the project imported does not compile, and nothing is written in {}: a fault of lucidc \
         import, or a dependency given without what it needs",
        out.display()
    );
    let contracts = compiled(&path, &text, sources, &note)?;
    let contract = contracts
        .into_iter()
        .find(|c| c.name == name)
        .expect("the contract imported");
    Ok(contract.interface)
}
// The contracts of the manifest `path` whose text is `text`, its files read through `sources`,
// compiled as `lucidc build` compiles them, Clarinet apart; a failure ends with `note`.
pub(crate) fn compiled(
    path: &Path,
    text: &str,
    sources: Sources,
    note: &str,
) -> Result<Vec<crate::Contract>, Failure> {
    compiled_with_setup(path, text, sources, note).map(|(_, contracts)| contracts)
}
// The same, with the setup of the manifest, which Clarinet's check of the import reads too
// (import/cli.rs, step 23d).
pub(crate) fn compiled_with_setup(
    path: &Path,
    text: &str,
    sources: Sources,
    note: &str,
) -> Result<(manifest::Setup, Vec<crate::Contract>), Failure> {
    let unbuilt = |Failure(mut found): Failure| {
        found.push(Diagnostic::error(Stage::Import, note.to_owned()));
        Failure(found)
    };
    let mut modules = crate::modules::Modules::default();
    modules.sources = sources;
    let setup = manifest::setup(path, text, None, false).map_err(unbuilt)?;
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
    Ok((setup, contracts))
}

// The differences of the interface of the Lucid from the original's, in words. Each constant of
// the original is compared under the name that the import publishes it with (step 17h): its
// own, or the spelling of Lucid it renamed it to (`err-not-found`, `ERR_NOT_FOUND`), so that a
// constant renamed matches its original and nothing else.
fn differences(lucid: &Value, original: &Value, renamed: &[Constant]) -> Vec<String> {
    let renamed: Vec<(String, String)> = (renamed.iter())
        .map(|c| (c.clarity.clone(), c.published.clone()))
        .collect();
    let options = verify::Options {
        private_functions: true,
        renamed: Some(&renamed),
        traits: None,
        sides: ("original", "Lucid"),
    };
    let mut changes = verify::changes(original, lucid, &options);
    // One difference by item: a function whose parameters and result changed is one.
    changes.dedup_by(|a, b| (a.item, &a.name) == (b.item, &b.name));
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
    changes
        .into_iter()
        .map(|change| {
            // A variable of the original that the Lucid declares a constant is a constant here.
            let declared = change.new.as_ref().and_then(|n| n["access"].as_str());
            let noun = match (change.item, declared) {
                ("variable", Some("constant")) => "constant",
                (item, _) => item,
            };
            let what = format!("the {noun} `{}`", change.name);
            let (ours, theirs) = match (&change.new, &change.old) {
                (None, _) => return format!("{what}, which the original has and the Lucid not"),
                (_, None) => return format!("{what}, which the Lucid has and the original not"),
                (Some(a), Some(b)) => (a, b),
            };
            let (a, b) = match change.item {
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
// kept in blocks and those written in `init` (step 18d), the migrations.
pub struct Counts {
    pub lucid: usize,
    pub clarity: usize,
    pub deployment: usize,
    pub init: usize,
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
        init: imported.init,
        migrations,
    }
}
// The lines of the Lucid that name the original's deployer, kept in a contract imported from its
// id into a new project (step 22d), in their order.
pub fn addressed(imported: &Imported) -> Vec<usize> {
    let lines: BTreeSet<usize> = (imported.notes.iter())
        .filter(|n| n.kind == Kind::Address)
        .map(|n| n.lucid_line)
        .collect();
    lines.into_iter().collect()
}
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
// Lines in words: `line 6`, `lines 6 and 12`, `lines 6, 12 and 19`.
pub fn at_lines(lines: &[usize]) -> String {
    match lines.split_last() {
        None => String::new(),
        Some((last, [])) => format!("line {last}"),
        Some((last, others)) => {
            let others: Vec<String> = others.iter().map(usize::to_string).collect();
            format!("lines {} and {last}", others.join(", "))
        }
    }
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
    if let Some(removed) = &project.removed {
        put("removed", json!(removed));
    }
    put("dependencies", json!(original.entries));
    put(
        "definitions",
        json!({ "lucid": c.lucid, "clarity": c.clarity, "deployment": c.deployment, "init": c.init }),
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

#[cfg(test)]
mod tests {
    use super::*;

    const DEPLOYER: &str = "SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF";
    const FEED: &str =
        ";; A price feed.\n(define-read-only (get-price) (if (> u2 u1) (ok u100) (err u1)))\n";
    const ORACLE: &str = ";; Reads the feed of its deployer.\n(define-read-only (get-price) (contract-call? .price-feed get-price))\n(define-read-only (is-me (p principal)) (is-eq p .price-oracle))\n";
    // The interface that a node serves, in epoch 3.0, of a contract whose functions take nothing
    // and give `(response uint uint)`, but `is-me`.
    fn served(functions: &[&str]) -> Value {
        let function = |name: &&str| match *name {
            "is-me" => {
                json!({"name": name, "access": "read_only", "args": [{"name": "p", "type": "principal"}], "outputs": {"type": "bool"}})
            }
            _ => {
                json!({"name": name, "access": "read_only", "args": [], "outputs": {"type": {"response": {"ok": "uint128", "error": "uint128"}}}})
            }
        };
        json!({"functions": functions.iter().map(function).collect::<Vec<_>>(), "variables": [],
            "maps": [], "fungible_tokens": [], "non_fungible_tokens": [], "epoch": "Epoch30",
            "clarity_version": "Clarity3"})
    }
    // A deployed contract fetched with what it names, as `lucidc import ID` fetches it.
    fn fetched(id: &str, node: &[(&str, &str, Value)]) -> Original {
        let mut adding = fetch::Add::import(id).unwrap();
        while let Some((next, _)) = adding.next().cloned() {
            let (_, source, interface) = node.iter().find(|(i, ..)| *i == next).unwrap();
            let body = json!({"source": source, "publish_height": 41, "proof": ""}).to_string();
            let base = "https://api.hiro.so";
            adding
                .take(
                    base,
                    Some(interface.to_string().into_bytes()),
                    Some(body.as_bytes()),
                )
                .unwrap();
        }
        Original::fetched(id, None, &adding).unwrap()
    }
    // A project, its files given in place of the disk.
    fn target(files: &[(&str, &str)]) -> Target {
        let mut sources = Sources::default();
        for (path, text) in files {
            sources.open(Path::new(path), *text);
        }
        let text = files.iter().find(|(p, _)| *p == "lucid.json").unwrap().1;
        Target {
            manifest: PathBuf::from("lucid.json"),
            shown: "lucid.json".into(),
            text: text.to_owned(),
            sources,
        }
    }

    // Into a project (step 17j): a deployed dependency converted at its id, its Lucid in `deps/`,
    // its source removed and its interface kept (step 17m), its entry moved to the contracts, the
    // interface of what it calls written as served, where it comes from on the first line of its
    // Lucid (step 17l); `.price-oracle`, itself, written by its id. The feed, which the oracle
    // deployed in epoch 3.0 calls, is refused until the oracle is converted; then converted, under
    // a path of `deps/` that the project does not hold, the dependencies left empty go.
    #[test]
    fn a_deployed_dependency_is_converted_into_the_project_at_its_id() {
        let oracle = format!("{DEPLOYER}.price-oracle");
        let feed = format!("{DEPLOYER}.price-feed");
        let node = [
            (oracle.as_str(), ORACLE, served(&["get-price", "is-me"])),
            (feed.as_str(), FEED, served(&["get-price"])),
        ];
        let manifest = format!(
            "{{\n  \"contracts\": [\n    {{ \"name\": \"main\", \"source\": \"src/Main.luc\" }}\n  ],\n  \"dependencies\": [\n    {{ \"name\": \"{oracle}\", \"source\": \"deps/{oracle}.clar\", \"publish_height\": 41 }},\n    {{ \"name\": \"{feed}\", \"source\": \"deps/{feed}.clar\", \"publish_height\": 41 }}\n  ]\n}}\n"
        );
        let main = format!("import oracle from '{oracle};\n\ncontract Main {{\n    readonly fn price(): Result<uint, uint> {{\n        return oracle.get_price();\n    }}\n}}\n");
        let oracle_json = served(&["get-price", "is-me"]).to_string();
        let metadata = "{\"clarity_version\":\"Clarity3\",\"epoch\":\"Epoch30\"}\n";
        let files = [
            ("lucid.json", manifest.as_str()),
            ("src/Main.luc", main.as_str()),
            (&format!("deps/{oracle}.clar"), ORACLE),
            (&format!("deps/{oracle}.json"), oracle_json.as_str()),
            (&format!("deps/{feed}.clar"), FEED),
            (&format!("deps/{feed}.json"), metadata),
        ]
        .map(|(p, t)| (p.to_owned(), t));
        let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
        let project = target(&files);
        let Err(Failure(refused)) = into(
            &project,
            Converting::Deployed(Box::new(fetched(&feed, &node))),
            false,
            false,
        ) else {
            panic!("the feed converted before the oracle that calls it");
        };
        assert_eq!(
            refused[0].message,
            format!("`{oracle}` (epoch 3.0) uses `{feed}`: convert `{oracle}` first")
        );
        let (original, decided) = into(
            &project,
            Converting::Deployed(Box::new(fetched(&oracle, &node))),
            false,
            false,
        )
        .unwrap();
        assert_eq!(original.name, oracle);
        let paths: Vec<&str> = decided.files.iter().map(|(p, _)| p.as_str()).collect();
        let feed_json = format!("deps/{feed}.json");
        let oracle_kept = format!("deps/{oracle}.json");
        assert_eq!(
            paths,
            [
                "lucid.json",
                "deps/PriceOracle.luc",
                &feed_json,
                &oracle_kept
            ]
        );
        assert_eq!(
            decided.removed.as_deref().unwrap(),
            [format!("deps/{oracle}.clar")]
        );
        // Its interface kept as served (step 17m), which no entry lists.
        assert_eq!(decided.files[3].1, oracle_json.as_bytes());
        let text = String::from_utf8_lossy(&decided.files[0].1);
        assert_eq!(
            text,
            format!("{{\n  \"contracts\": [\n    {{ \"name\": \"main\", \"source\": \"src/Main.luc\" }},\n    {{ \"name\": \"{oracle}\", \"source\": \"deps/PriceOracle.luc\" }}\n  ],\n  \"dependencies\": [\n    {{ \"name\": \"{feed}\", \"source\": \"deps/{feed}.clar\", \"publish_height\": 41 }}\n  ]\n}}\n")
        );
        let lucid = String::from_utf8_lossy(&decided.files[1].1);
        assert!(
            lucid.starts_with(&format!(
                "// Imported from {oracle}.\n\ncontract PriceOracle {{"
            )),
            "{lucid}"
        );
        assert!(
            lucid.contains(&format!("return p == '{oracle};")),
            "{lucid}"
        );
        assert!(lucid.contains(&format!("'{feed}.get_price()")), "{lucid}");
        assert_eq!(
            decided.files[2].1,
            served(&["get-price"]).to_string().into_bytes()
        );
        assert_eq!(decided.differences.as_deref(), Some(&[][..]));
        // Then the feed, which only Lucid calls now, beside a file of `deps/` that has its name.
        let mut after: Vec<(String, String)> = files
            .iter()
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect();
        after.retain(|(p, _)| !decided.removed.as_ref().unwrap().contains(p));
        for (path, bytes) in &decided.files {
            after.retain(|(p, _)| p != path);
            after.push((path.clone(), String::from_utf8_lossy(bytes).into_owned()));
        }
        after.push(("deps/PriceFeed.luc".into(), "contract Taken {}\n".into()));
        let after: Vec<(&str, &str)> = after
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let (_, last) = into(
            &target(&after),
            Converting::Deployed(Box::new(fetched(&feed, &node))),
            false,
            false,
        )
        .unwrap();
        assert!(!String::from_utf8_lossy(&last.files[0].1).contains("dependencies"));
        assert_eq!(last.files[1].0, "deps/PriceFeed2.luc");
        // The feed's interface written as served over its epoch and version, and kept.
        assert_eq!(
            last.removed.as_deref().unwrap(),
            [format!("deps/{feed}.clar")]
        );
        let feed_served = served(&["get-price"]).to_string().into_bytes();
        assert_eq!(
            last.files.last().unwrap(),
            &(feed_json.clone(), feed_served)
        );
        // Not one that Clarinet deploys itself, nor one that the project has in Lucid.
        let sbtc = "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token";
        let mut known = fetched(&feed, &node);
        known.id = Some(sbtc.into());
        let Err(Failure(found)) = into(
            &project,
            Converting::Deployed(Box::new(known)),
            false,
            false,
        ) else {
            panic!("a contract that Clarinet deploys converted");
        };
        assert!(found[0]
            .message
            .starts_with(&format!("`{sbtc}` is deployed by Clarinet at its id")));
        let Err(Failure(found)) = into(
            &target(&after),
            Converting::Deployed(Box::new(fetched(&oracle, &node))),
            false,
            false,
        ) else {
            panic!("a contract converted twice");
        };
        assert_eq!(
            found[0].message,
            format!("`{oracle}` is a contract of lucid.json already, written in Lucid")
        );
    }

    // Several deployed dependencies converted together (step 23b): the feed, which names the
    // oracle as a value, and the oracle deployed in epoch 3.0, which calls the feed, a cycle of
    // names; given the feed first, the oracle converts first, then the feed, the same files as one
    // `into` after the other in that order, each once, the manifest first, the two sources
    // removed. All or nothing: with a reader deployed in epoch 3.0 that calls the feed and is not
    // converted, the oracle converts and the feed is refused, which refuses the whole. A cycle of
    // calls, which the chain does not allow, keeps the order given; an id given twice converts
    // once; one that the project holds in Lucid is refused.
    #[test]
    fn several_deployed_dependencies_convert_together_in_their_order() {
        let oracle = format!("{DEPLOYER}.price-oracle");
        let feed = format!("{DEPLOYER}.price-feed");
        let reader = format!("{DEPLOYER}.reader");
        let feed_back = format!("{FEED}(define-read-only (oracle) (ok .price-oracle))\n");
        let reader_source = ";; Reads the feed.\n(define-read-only (price) (contract-call? .price-feed get-price))\n";
        let mut fed = served(&["get-price"]);
        fed["functions"].as_array_mut().unwrap().push(json!({"name": "oracle", "access": "read_only", "args": [], "outputs": {"type": {"response": {"ok": "principal", "error": "none"}}}}));
        let node = [
            (oracle.as_str(), ORACLE, served(&["get-price", "is-me"])),
            (feed.as_str(), feed_back.as_str(), fed),
        ];
        let entry = |id: &str| {
            format!("    {{ \"name\": \"{id}\", \"source\": \"deps/{id}.clar\", \"publish_height\": 41 }}")
        };
        let manifest = |ids: &[&str]| {
            let entries: Vec<String> = ids.iter().map(|id| entry(id)).collect();
            format!(
                "{{\n  \"contracts\": [\n    {{ \"name\": \"main\", \"source\": \"src/Main.luc\" }}\n  ],\n  \"dependencies\": [\n{}\n  ]\n}}\n",
                entries.join(",\n")
            )
        };
        let main = format!("import oracle from '{oracle};\n\ncontract Main {{\n    readonly fn price(): Result<uint, uint> {{\n        return oracle.get_price();\n    }}\n}}\n");
        let metadata = "{\"clarity_version\":\"Clarity3\",\"epoch\":\"Epoch30\"}\n";
        let two = manifest(&[&oracle, &feed]);
        let mut files: Vec<(String, String)> = vec![
            ("lucid.json".into(), two.clone()),
            ("src/Main.luc".into(), main.clone()),
            (format!("deps/{oracle}.clar"), ORACLE.into()),
            (format!("deps/{oracle}.json"), metadata.into()),
            (format!("deps/{feed}.clar"), feed_back.clone()),
            (format!("deps/{feed}.json"), metadata.into()),
        ];
        let project_of = |files: &[(String, String)]| {
            let pairs: Vec<(&str, &str)> = files
                .iter()
                .map(|(p, t)| (p.as_str(), t.as_str()))
                .collect();
            target(&pairs)
        };
        let project = project_of(&files);
        let ids = [feed.clone(), oracle.clone(), feed.clone()];
        assert_eq!(order(&project, &ids), [oracle.clone(), feed.clone()]);
        let all = into_all(
            &project,
            vec![fetched(&feed, &node), fetched(&oracle, &node)],
            false,
            false,
        )
        .unwrap();
        let converted: Vec<&str> = (all.each.iter())
            .map(|(o, _)| o.id.as_deref().unwrap())
            .collect();
        assert_eq!(converted, [oracle.as_str(), feed.as_str()]);
        // One after the other, applied to the files.
        let mut after = files.clone();
        for id in [&oracle, &feed] {
            let (_, decided) = into(
                &project_of(&after),
                Converting::Deployed(Box::new(fetched(id, &node))),
                false,
                false,
            )
            .unwrap();
            after.retain(|(p, _)| !decided.removed.as_ref().unwrap().contains(p));
            for (path, bytes) in &decided.files {
                after.retain(|(p, _)| p != path);
                after.push((path.clone(), String::from_utf8_lossy(bytes).into_owned()));
            }
        }
        let mut applied = files.clone();
        applied.retain(|(p, _)| !all.removed.contains(p));
        for (path, bytes) in &all.files {
            applied.retain(|(p, _)| p != path);
            applied.push((path.clone(), String::from_utf8_lossy(bytes).into_owned()));
        }
        after.sort();
        applied.sort();
        assert_eq!(applied, after);
        assert_eq!(all.files[0].0, "lucid.json");
        let mut paths: Vec<&str> = all.files.iter().map(|(p, _)| p.as_str()).collect();
        paths.dedup();
        assert_eq!(paths.len(), all.files.len());
        assert_eq!(
            all.removed,
            [format!("deps/{oracle}.clar"), format!("deps/{feed}.clar")]
        );
        // A reader that calls the feed, not converted: the whole refused.
        files[0].1 = manifest(&[&oracle, &feed, &reader]);
        files.push((format!("deps/{reader}.clar"), reader_source.into()));
        files.push((format!("deps/{reader}.json"), metadata.into()));
        let Err(Failure(refused)) = into_all(
            &project_of(&files),
            vec![fetched(&feed, &node), fetched(&oracle, &node)],
            false,
            false,
        ) else {
            panic!("the feed converted while the reader calls it");
        };
        assert_eq!(
            refused[0].message,
            format!("`{reader}` (epoch 3.0) uses `{feed}`: convert `{reader}` first")
        );
        // A cycle of calls keeps the order given.
        let caller =
            format!("{FEED}(define-read-only (back) (contract-call? .price-oracle get-price))\n");
        files[4].1 = caller;
        assert_eq!(
            order(&project_of(&files), &[feed.clone(), oracle.clone()]),
            [feed.clone(), oracle.clone()]
        );
        // One that the project holds in Lucid.
        let Err(Failure(found)) = into_all(
            &project_of(&after),
            vec![fetched(&oracle, &node)],
            false,
            false,
        ) else {
            panic!("a contract converted twice");
        };
        assert_eq!(
            found[0].message,
            format!("`{oracle}` is a contract of lucid.json already, written in Lucid")
        );
    }

    // A file of the project converted in it (step 17j): it keeps the name that the manifest gives
    // it, its version from the `.json` beside it, and calls a contract written in Lucid; the file
    // and its `.json` removed; its migration said at its line, and its file on the first line
    // (step 17l). The file of a deployed dependency is converted by its id.
    #[test]
    fn a_clarity_file_is_converted_into_the_project_under_its_name() {
        let manifest = "{\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" }\n  ],\n  \"dependencies\": [\n    { \"name\": \"service\", \"source\": \"./contracts/service.clar\" }\n  ]\n}\n";
        let service = ";; Reads main (Clarity 2).\n(define-read-only (total (n uint)) (+ n (contract-call? .main base)))\n(define-read-only (height) block-height)\n";
        let files = [
            ("lucid.json", manifest),
            (
                "src/Main.luc",
                "contract Main {\n    readonly fn base(): uint {\n        return 40;\n    }\n}\n",
            ),
            ("contracts/service.clar", service),
            (
                "contracts/service.json",
                "{\"epoch\":\"Epoch24\",\"clarity_version\":\"Clarity2\"}\n",
            ),
            ("src/Service.luc", "contract Taken {}\n"),
        ];
        let project = target(&files);
        let file = |name: &str| File {
            path: "contracts/service.clar".into(),
            name: name.into(),
            source: service.into(),
            version: None,
            interface: None,
        };
        let converting = |name: &str, named: bool| Converting::File {
            file: file(name),
            within: Some("contracts/service.clar".into()),
            named,
        };
        let (original, decided) =
            into(&project, converting("service", false), false, false).unwrap();
        assert_eq!((original.name.as_str(), original.version), ("service", 2));
        let paths: Vec<&str> = decided.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["lucid.json", "src/Service2.luc"]);
        assert_eq!(
            decided.removed.as_deref().unwrap(),
            ["contracts/service.clar", "contracts/service.json"]
        );
        let lucid = String::from_utf8_lossy(&decided.files[1].1);
        assert!(lucid.contains("return n + .main.base();"), "{lucid}");
        assert!(
            lucid.starts_with("// Imported from service.clar.\n\ncontract Service {"),
            "{lucid}"
        );
        let migrated = "        // lucidc import: `block-height` (Clarity 1–2) written \
                        `block.tenure_height`: since epoch 3.0 it reads the tenure height\n        \
                        return block.tenure_height;";
        assert!(lucid.contains(migrated), "{lucid}");
        let note = &decided.imported.notes[0];
        let at = lucid.lines().nth(note.lucid_line - 1).unwrap_or_default();
        assert_eq!(at.trim(), "return block.tenure_height;", "{lucid}");
        assert_eq!(
            String::from_utf8_lossy(&decided.files[0].1),
            "{\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"service\", \"source\": \"src/Service2.luc\" }\n  ]\n}\n"
        );
        let Err(Failure(found)) = into(&project, converting("other", true), false, false) else {
            panic!("a file converted under another name than its entry's");
        };
        assert_eq!(
            found[0].message,
            "--name other: lucid.json names contracts/service.clar `service`"
        );
        let deployed = manifest.replace("\"service\"", &format!("\"{DEPLOYER}.service\""));
        let files = [
            ("lucid.json", deployed.as_str()),
            files[1],
            files[2],
            files[3],
        ];
        let Err(Failure(found)) = into(&target(&files), converting("service", false), false, false)
        else {
            panic!("the file of a deployed dependency converted as a file");
        };
        assert!(found[0].message.starts_with(&format!("contracts/service.clar: the source of `{DEPLOYER}.service`, a deployed contract: convert it by its id")), "{}", found[0].message);
    }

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
                "the constant `ZUSDC`, which the original has and the Lucid not",
                "the constant `Z_USDC`, which the Lucid has and the original not",
            ]
        );
        assert_eq!(
            differences(&interface(&["ZUSDC", "ERR_X", "SBTC"]), &original, &renamed),
            [
                "the constant `SBTC`, which the Lucid has and the original not",
                "the constant `sBTC`, which the original has and the Lucid not",
            ]
        );
        // Computed again after the import (step 17l), by the same rule: each constant under its
        // own name or the spelling the import gives it; another name, or a constant gone, not.
        assert!(same_interface(
            &interface(&["ZUSDC", "ERR_X", "sBTC"]),
            &original
        ));
        assert!(!same_interface(
            &interface(&["Z_USDC", "ERR_X", "sBTC"]),
            &original
        ));
        assert!(!same_interface(&interface(&["ZUSDC", "sBTC"]), &original));
    }

    // The deployed contract that a source was converted from, which its first line names; a
    // conversion of a file, a source without the line, or a line that names no id, none.
    #[test]
    fn the_first_line_names_the_contract_converted() {
        let id = "SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.vault";
        assert_eq!(
            provenance_id(&format!("// Imported from {id}.\n\ncontract Vault {{}}\n")).as_deref(),
            Some(id)
        );
        assert_eq!(provenance_id("// Imported from vault.clar.\n"), None);
        assert_eq!(provenance_id("contract Vault {}\n"), None);
        assert_eq!(provenance_id(&format!("\n// Imported from {id}.\n")), None);
        assert_eq!(
            provenance_id("// Imported from SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.\n"),
            None
        );
        assert_eq!(provenance_id(&format!("// Imported from {id}\n")), None);
    }
}
