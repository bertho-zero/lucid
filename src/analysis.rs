// One analysis behind `lucidc build`, `lucidc check`, `lucidc FILE.luc` and the language server
// (v0.14, step 14b-4): the stages of Lucid on the contracts of a build, Clarinet apart, with the
// result of each contract; the commands print these results in their order (main.rs, `compile`).
// The sources are read through `Sources`: the texts that an editor holds open, the disk otherwise.
use crate::diagnostics::{Diagnostic, Failure, Stage};
use crate::manifest::Setup;
use crate::{
    ast, check_types, docs, exits, failure, lint, located, lower, names, recursion, typer,
    typer_reports,
};
use crate::{Contract, Parsed};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

// The sources of a build: the text given for a file, which an editor holds and has perhaps not
// saved, or else the file on disk. A file is known by its path as `key` gives it.
#[derive(Clone, Default)]
pub struct Sources {
    open: BTreeMap<PathBuf, String>,
    // The files asked for, those missing included, shared by the copies (v0.15): those whose
    // change on disk the language server analyses a scope again for.
    asked: Rc<RefCell<BTreeSet<PathBuf>>>,
    // The texts given and nothing else, the disk never read (v0.22, step 22h): the files of the
    // playground's module and of an agent's tool, which a native process reads as the module does.
    closed: bool,
    // The files removed (`remove`).
    removed: BTreeSet<PathBuf>,
}
impl Sources {
    // Only the texts given: a file that is not one is missing, as in WebAssembly.
    pub fn closed() -> Self {
        Self {
            closed: true,
            ..Self::default()
        }
    }
    // The text of a file, read in place of the disk.
    pub fn open(&mut self, path: &Path, text: impl Into<String>) {
        let key = key(path);
        self.removed.remove(&key);
        self.open.insert(key, text.into());
    }
    // A file removed, missing whatever the disk holds: a conversion of several contracts into a
    // project (import/project.rs, `into_all`) removes the files that each one replaces before the
    // next one reads the project.
    pub fn remove(&mut self, path: &Path) {
        let key = key(path);
        self.open.remove(&key);
        self.removed.insert(key);
    }
    // The text of a file: the one given, or the one on disk.
    pub fn read(&self, path: &Path) -> io::Result<String> {
        let key = key(path);
        self.asked.borrow_mut().insert(key.clone());
        match self.open.get(&key) {
            Some(text) => Ok(text.clone()),
            None if self.closed || self.removed.contains(&key) => Err(missing()),
            None => Self::disk(std::fs::read_to_string(path)),
        }
    }
    // The canonical path of a file, which imports compare: a file given and not on disk is its
    // key.
    pub fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        let key = key(path);
        self.asked.borrow_mut().insert(key.clone());
        if self.closed || self.removed.contains(&key) {
            return match self.open.contains_key(&key) {
                true => Ok(key),
                false => Err(missing()),
            };
        }
        path.canonicalize().or_else(|e| {
            if self.open.contains_key(&key) {
                Ok(key)
            } else {
                Self::disk(Err(e))
            }
        })
    }
    // A file that is neither given nor on disk. In WebAssembly, which has no disk (the playground,
    // v0.16), it is missing with the message that the disk gives, not "operation not supported
    // on this platform", so that a file that a project does not hold reads as on the command line.
    fn disk<T>(result: io::Result<T>) -> io::Result<T> {
        if cfg!(target_arch = "wasm32") {
            result.map_err(|_| missing())
        } else {
            result
        }
    }
    pub fn asked(&self) -> BTreeSet<PathBuf> {
        self.asked.borrow().clone()
    }
}
// A file missing, with the message of the disk.
fn missing() -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        "No such file or directory (os error 2)",
    )
}
// A file as the stages and the language server know it: its canonical path; for a file not on
// disk, such as a document that an editor has not saved yet, the canonical path of its nearest
// folder on disk followed by the rest, so that a folder reached through a link (macOS's
// temporary folder, under /var, is /private/var) gives one path; its absolute path otherwise.
pub fn key(path: &Path) -> PathBuf {
    if let Ok(path) = path.canonicalize() {
        return path;
    }
    for folder in path.ancestors().skip(1) {
        if let (Ok(canonical), Ok(rest)) = (folder.canonicalize(), path.strip_prefix(folder)) {
            return canonical.join(rest);
        }
    }
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

// What the stages of Lucid give of one contract.
pub struct Analysed {
    pub name: String,
    pub path: PathBuf,
    pub source: String,
    pub module: ast::Module,
    // The types of its expressions, keyed by the address of each node of `module`.
    pub typed: typer::Typed,
    // The contract lowered to Clarity; `None` when the names or the lowering refuse it.
    pub built: Option<lower::Output>,
    // Its errors: of the names or of the lowering, or else of the type checker, which is held
    // back while the lowering fails (a type error on a misread program would mislead).
    pub errors: Vec<Diagnostic>,
    // Its warnings, computed whatever its errors (v0.14), but `deep-nesting` without `built`.
    pub warnings: Vec<typer::Diagnostic>,
    // The error set of each of its functions, by Lucid name (exits.rs): for `doc-errors`, the
    // reference and the hover (v0.21).
    pub exits: BTreeMap<String, exits::ErrorSet>,
    // The warnings of its test files (v0.20), each in its file, and the interface of its simnet
    // copy, which holds their functions; with no test file, nothing and `None`.
    pub test_warnings: Vec<Diagnostic>,
    pub simnet_interface: Option<serde_json::Value>,
    // The contract merged with its test files and its types, for the index of the language
    // server.
    pub tested: Option<(ast::Module, typer::Typed)>,
}

// The contracts of a build, each through the names, the lowering, the type checker and the
// warnings, whatever the others give: against each other, against the Clarity dependencies
// `deps`, and against the contracts of the build that could not be read, `unread`, known by
// their name only. A deployment name that is invalid or given twice refuses the build.
// `manifest`: the setup of the manifest that names the contracts and the dependencies, `deps` in
// its order, where such an error stands at the name (v0.16); `None` on the command line, which
// gives the names.
pub fn analyse(
    mut parsed: Vec<Parsed>,
    unread: &[String],
    deps: &[(String, PathBuf)],
    version: u8,
    manifest: Option<&Setup>,
    sources: &Sources,
) -> Result<Vec<Analysed>, Failure> {
    let setup = if manifest.is_some() {
        Stage::Project
    } else {
        Stage::Cli
    };
    // An error of the name of the entry `index` of `list` in the manifest.
    let refused = |list: &str, index: Option<usize>, message: String| -> Failure {
        match manifest.zip(index) {
            Some((manifest, i)) => manifest.entry_error(list, i, "name", message).into(),
            None => setup.fail(message),
        }
    };
    let mut known = names::Externals::default();
    for p in &mut parsed {
        // A contract deployed at the id of a deployed contract that the project replaces (v0.17,
        // step 17j), as Clarinet deploys a dependency: not one that Clarinet deploys there itself.
        let id = names::contract_id(&p.name);
        if !names::valid_name(&p.name) && !id {
            let message = names::invalid_deployment(&p.name);
            return Err(refused("contracts", p.entry, message));
        }
        if id && names::known_to_clarinet(&p.name) {
            let message = format!(
                "`{}` is deployed by Clarinet at its id, where no contract of the project can \
                 stand",
                p.name
            );
            return Err(refused("contracts", p.entry, message));
        }
        p.module.issuer = id.then(|| p.name.split_once('.').expect("an id").0.to_owned());
        let interface = names::Interface::from_module(&p.module);
        if known
            .contracts
            .insert(p.name.clone(), Some(interface))
            .is_some()
        {
            let message = format!("duplicate contract `{}`", p.name);
            return Err(refused("contracts", p.entry, message));
        }
    }
    for name in unread {
        known.contracts.entry(name.clone()).or_insert(None);
    }
    for (i, (id, path)) in deps.iter().enumerate() {
        // A contract that the compiler knows (v0.15): Clarinet provides it, or the compiler gives
        // Clarinet its source.
        if let Some(reason) = names::provided(id) {
            let message = format!(
                "`{id}` is known to the compiler, and {reason}: remove it from the dependencies"
            );
            return Err(refused("dependencies", Some(i), message));
        }
        // A file that the dependency lacks refuses the build here, in the module as natively,
        // where Clarinet's workspace found it missing (v0.16, step 16b-2): its source, and the
        // interface of a deployed contract, which `lucidc deps add` fetches with it. At the
        // dependency's `source` in the manifest.
        let source = sources.read(path);
        let beside = path.with_extension("json");
        let fetched = |file: &Path| {
            format!(
                "{}: missing; `lucidc deps add {id}` fetches the source and the interface of the \
                 deployed contract",
                file.display()
            )
        };
        let missing = match (&source, id.contains('.')) {
            (Err(e), false) => Some(format!("{}: {e}", path.display())),
            (Err(_), true) => Some(fetched(path)),
            (Ok(_), true) if sources.read(&beside).is_err() => Some(fetched(&beside)),
            _ => None,
        };
        if let Some(message) = missing {
            return Err(match manifest {
                Some(manifest) => manifest
                    .entry_error("dependencies", i, "source", message)
                    .into(),
                None => setup.fail(message),
            });
        }
        let interface = dependency(source.ok(), &beside, sources)
            .map_err(|e| setup.fail(format!("{}: {e}", beside.display())))?;
        if known.contracts.insert(id.clone(), interface).is_some() {
            let message = if names::contract_id(id) && parsed.iter().any(|p| p.name == *id) {
                format!(
                    "`{id}` is a contract of the project, written in Lucid and deployed at its id: \
                     remove it from the dependencies"
                )
            } else {
                format!("duplicate dependency `{id}`")
            };
            return Err(refused("dependencies", Some(i), message));
        }
    }
    Ok(analysed(parsed, known, version))
}
// The interface of a dependency, from its Clarity source and the `.json` beside it, `beside`.
fn dependency(
    source: Option<String>,
    beside: &Path,
    sources: &Sources,
) -> Result<Option<names::Interface>, String> {
    let interface = source.and_then(|source| names::Interface::from_clarity(&source));
    // The `.json` beside the source types its results when it is the contract's interface,
    // which holds `functions` (v0.15); without them, it gives the epoch and the version only.
    let json = sources
        .read(beside)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let typed = json
        .as_ref()
        .filter(|json| json.get("functions").is_some())
        .map(names::Interface::from_contract_interface);
    let interface = match (interface, typed) {
        (_, Some(Err(e))) => Err(e),
        (Some(interface), Some(Ok(typed))) => interface.typed_by(typed).map(Some),
        (interface, _) => Ok(interface),
    }?;
    // Its version of Clarity, which the `.json` gives in both forms.
    Ok(interface.map(|i| names::Interface {
        clarity: json.as_ref().and_then(names::clarity_version),
        ..i
    }))
}
// The contracts of a build as a module that imports a contract or a trait is checked against
// alone (v0.23, step 23k; modules.rs): those of the project by name, whose interface is that of
// their Lucid, read later, and the dependencies with theirs. A dependency that cannot be read is
// known by name only there: the build reports it, once.
pub fn externals(
    contracts: &[String],
    deps: &[(String, PathBuf)],
    sources: &Sources,
) -> names::Externals {
    let mut known = names::Externals::default();
    for name in contracts {
        known.contracts.insert(name.clone(), None);
    }
    for (id, path) in deps {
        if names::provided(id).is_some() {
            continue;
        }
        let beside = path.with_extension("json");
        let interface = dependency(sources.read(path).ok(), &beside, sources);
        known.contracts.insert(id.clone(), interface.ok().flatten());
    }
    known
}
// The contracts parsed, checked, lowered and linted against the contracts `known`, each with its
// test files.
pub fn analysed(parsed: Vec<Parsed>, mut known: names::Externals, version: u8) -> Vec<Analysed> {
    let typed = check_types(&parsed, &mut known);
    let mut analysed = vec![];
    for (p, typed) in parsed.into_iter().zip(typed) {
        // The source of the contract, followed by the libraries whose functions it copies
        // (v0.23), where a diagnostic of a copy stands in its file.
        let src = &p.module.source;
        let files = &p.module.segments;
        let mut built = lower::lower(src, version, &p.module, Some(&known), &typed);
        let mut errors = match &built {
            Err(e) => (failure(Stage::Lowering, &p.path, src, e).0.into_iter())
                .map(|d| relocated(d, &p.path, files))
                .collect(),
            // The type errors, then the cycles that Clarity would refuse (v0.16, step 16e),
            // found in the Clarity of the contract.
            Ok(built) if typer_reports() => typed
                .errors
                .iter()
                .chain(&recursion::check(&p.module, &built.program))
                .map(|d| crate::placed(&p.path, &p.module, d))
                .collect(),
            Ok(_) => vec![],
        };
        let exits = exits::sets(&p.module, &typed, &docs::Scope::of(&p.module));
        // With a type error left to Clarinet (`LUCID_TYPER=off`), there is nothing sound to say.
        let warnings = if typed.errors.is_empty() || typer_reports() {
            let deep = built.as_ref().ok().map(|b| b.deep.as_slice());
            lint::lint(&p.module, &typed, deep, &exits)
        } else {
            vec![]
        };
        // The test files (v0.20), once the contract has no error.
        let mut test_warnings = vec![];
        let mut simnet_interface = None;
        let mut merged = None;
        if let (Some(tested), Ok(built), true) = (&p.tested, &mut built, errors.is_empty()) {
            let outcome = self::tested(tested, &p.path, version, &known);
            merged = Some(outcome.typed);
            errors.extend(outcome.errors);
            test_warnings = outcome.warnings;
            if let Some((forms, interface)) = outcome.built {
                let names = (tested.decls.iter())
                    .filter_map(|d| match &d.kind {
                        ast::DeclKind::Property(n, params, _) => Some(lower::TestName {
                            clarity: format!("test-{}", n.clarity()),
                            lucid: n.text.clone(),
                            property: true,
                            range: (n.at, n.end()),
                            params: params.iter().map(|(p, _)| p.text.clone()).collect(),
                        }),
                        ast::DeclKind::Invariant(n, _) => Some(lower::TestName {
                            clarity: format!("invariant-{}", n.clarity()),
                            lucid: n.text.clone(),
                            property: false,
                            range: (n.at, n.end()),
                            params: vec![],
                        }),
                        _ => None,
                    })
                    .collect();
                built.simnet = Some(lower::Simnet {
                    program: built.program.joined(&forms.program),
                    probe: built.probe.joined(&forms.probe),
                    files: tested.tests.as_ref().map_or(vec![], |t| t.files.clone()),
                    names,
                });
                simnet_interface = Some(interface);
            }
        }
        analysed.push(Analysed {
            name: p.name,
            path: p.path,
            source: p.source,
            module: p.module,
            typed,
            built: built.ok(),
            errors,
            warnings,
            exits,
            test_warnings,
            simnet_interface,
            tested: p.tested.zip(merged),
        });
    }
    analysed
}

// What the test files of a contract give (v0.20): their forms and the interface of the simnet
// copy, when Lucid accepts them; their errors, else; their warnings in any case. Each diagnostic
// stands in its test file.
struct Tested {
    built: Option<(lower::TestForms, serde_json::Value)>,
    errors: Vec<Diagnostic>,
    warnings: Vec<Diagnostic>,
    typed: typer::Typed,
}
// The test files of the contract of `path`, merged with it in `module` (modules.rs, `tested`):
// checked, lowered and linted in the scope of the contract, against the contracts `known`.
fn tested(module: &ast::Module, path: &Path, version: u8, known: &names::Externals) -> Tested {
    let src = module.source.clone();
    let Some(tests) = module.tests.as_ref() else {
        unreachable!("a contract merged with its test files")
    };
    let typed = typer::check(module, Some(known));
    let lowered = lower::tests(&src, version, module, Some(known), &typed);
    let files = module.files();
    let place = |d: Diagnostic| relocated(d, path, &files);
    let errors: Vec<Diagnostic> = match &lowered {
        Err(e) => failure(Stage::Lowering, path, &src, e).0,
        Ok(_) if typer_reports() => (typed.errors.iter())
            .map(|d| located(path, &src, d))
            .collect(),
        Ok(_) => vec![],
    };
    // Only those of the test files: the contract's are its own.
    let from = tests.files.first().map_or(src.len(), |f| f.base);
    let warnings = if typed.errors.is_empty() || typer_reports() {
        let exits = exits::sets(module, &typed, &docs::Scope::of(module));
        (lint::lint(module, &typed, Some(&[]), &exits).iter())
            .filter(|d| d.at >= from)
            .map(|d| place(located(path, &src, d)))
            .collect()
    } else {
        vec![]
    };
    let errors: Vec<Diagnostic> = errors.into_iter().map(place).collect();
    let built = match lowered {
        Ok(forms) if errors.is_empty() => {
            let interface = simnet_interface(typed.interface.clone(), &forms);
            Some((forms, interface))
        }
        _ => None,
    };
    Tested {
        built,
        errors,
        warnings,
        typed,
    }
}
// The interface of the simnet copy (v0.20): that of the type checker on the contract and its test
// files, each property's error type given by its failures, and the context of Rendezvous with an
// invariant (lower.rs, `context_forms`).
fn simnet_interface(
    mut interface: serde_json::Value,
    forms: &lower::TestForms,
) -> serde_json::Value {
    use serde_json::json;
    let functions = interface["functions"].as_array_mut().expect("functions");
    for f in functions.iter_mut() {
        let name = f["name"].as_str().unwrap_or_default();
        if let Some((_, longest)) = forms.properties.iter().find(|(n, _)| n == name) {
            let error = match longest {
                Some(n) => json!({ "string-ascii": { "length": n } }),
                None => json!("none"),
            };
            f["outputs"]["type"] = json!({ "response": { "ok": "bool", "error": error } });
        }
    }
    if !forms.invariants.is_empty() {
        let key = json!({ "string-ascii": { "length": 128 } });
        functions.push(json!({
            "name": "update-context", "access": "private",
            "args": [
                { "name": "function-name", "type": key },
                { "name": "called", "type": "uint128" }
            ],
            "outputs": { "type": { "response": { "ok": "bool", "error": "none" } } }
        }));
        interface["maps"].as_array_mut().expect("maps").push(json!({
            "name": "context", "key": key,
            "value": { "tuple": [{ "name": "called", "type": "uint128" }] }
        }));
    }
    interface
}
// A diagnostic of a contract merged with the files of `files`, its test files and the libraries
// whose functions it copies (v0.23), moved into the file that holds it, with the places it names;
// one of the contract's text stays there.
pub fn relocated(mut d: Diagnostic, path: &Path, files: &[ast::TestFile]) -> Diagnostic {
    let moved = |l: &mut crate::diagnostics::Location| {
        if l.file != path {
            return;
        }
        let Some(file) = ast::placed(files, l.start.offset) else {
            return;
        };
        let start = l.start.offset - file.base;
        let end = l.end.offset.clamp(file.base, file.end) - file.base;
        *l = crate::diagnostics::Location::new(&file.path, &file.source, start, end);
    };
    if let Some(l) = &mut d.location {
        moved(l);
    }
    for (l, _) in &mut d.related {
        moved(l);
    }
    d
}

// The contracts to validate with Clarinet, when no contract has an error; otherwise every error,
// then the warnings, in the order of `report_warnings`: those of `libraries`, the files without
// `contract` that the contracts import, then those of the first `reported` contracts (the input
// of `lucidc FILE.luc`, every contract of a project).
pub fn outcome(
    analysed: Vec<Analysed>,
    libraries: &[Diagnostic],
    reported: usize,
) -> Result<Vec<Contract>, Failure> {
    if analysed.iter().all(|a| a.errors.is_empty()) {
        return Ok(analysed
            .into_iter()
            .map(|a| Contract {
                warnings: a.warnings,
                test_warnings: a.test_warnings,
                simnet_interface: a.simnet_interface,
                name: a.name,
                path: a.path,
                source: a.source,
                built: a.built.expect("a contract without error is lowered"),
                interface: a.typed.interface,
                module: a.module,
            })
            .collect());
    }
    let warnings: Vec<Diagnostic> = analysed
        .iter()
        .take(reported)
        .flat_map(|a| {
            let own = (a.warnings.iter()).map(|d| crate::placed(&a.path, &a.module, d));
            own.chain(a.test_warnings.iter().cloned())
        })
        .collect();
    // A diagnostic of the copy of a function of a library (v0.23) that two contracts give alike
    // is reported once.
    Err(Failure(crate::once(
        analysed
            .into_iter()
            .flat_map(|a| a.errors)
            .chain(libraries.iter().cloned())
            .chain(warnings),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::Modules;
    use std::fs;

    // A contract read through `modules`, and the analysis of the contracts.
    fn analysed(
        modules: &mut Modules,
        files: &[(&str, &Path)],
        unread: &[String],
    ) -> Result<Vec<Analysed>, Failure> {
        let mut parsed = vec![];
        for (name, path) in files {
            parsed.push(Parsed::load(
                path.to_path_buf(),
                Some(name.to_string()),
                modules,
                Stage::Cli,
            )?);
        }
        analyse(parsed, unread, &[], 7, None, &modules.sources)
    }

    // A folder reached through a link, as macOS's temporary folder is: a file on disk and a file
    // not on disk have the same folder.
    #[cfg(unix)]
    #[test]
    fn a_file_through_a_link_has_one_key() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, dir.path().join("link")).unwrap();
        fs::write(real.join("lucid.json"), "{}").unwrap();
        let canonical = real.canonicalize().unwrap();
        let link = dir.path().join("link");
        assert_eq!(key(&link.join("lucid.json")), canonical.join("lucid.json"));
        assert_eq!(key(&link.join("Draft.luc")), canonical.join("Draft.luc"));
        assert_eq!(
            key(&link.join("new/Draft.luc")),
            canonical.join("new/Draft.luc")
        );
    }

    // The texts given are read in place of the disk: a contract and the module it imports, saved
    // or not, and a module that is not on disk.
    #[test]
    fn the_sources_given_are_read_in_place_of_the_disk() {
        let dir = tempfile::tempdir().expect("a folder");
        let vault = dir.path().join("Vault.luc");
        let shared = dir.path().join("Shared.luc");
        fs::write(
            &vault,
            "import { LIMIT } from \"./Shared.luc\";\ncontract Vault {\n    readonly fn limit(): uint {\n        return LIMIT;\n    }\n}\n",
        )
        .unwrap();
        fs::write(&shared, "const LIMIT = 10u;\n").unwrap();
        // The disk: no error.
        let mut modules = Modules::default();
        let found = analysed(&mut modules, &[("vault", &vault)], &[]).expect("read");
        assert!(found[0].errors.is_empty() && found[0].built.is_some());
        // The module given, not saved: its constant is a bool.
        let mut modules = Modules::default();
        modules.sources.open(&shared, "const LIMIT = true;\n");
        let found = analysed(&mut modules, &[("vault", &vault)], &[]).expect("read");
        assert_eq!(found[0].errors.len(), 1);
        assert!(found[0].errors[0]
            .message
            .contains("but this value is of type bool"));
        assert!(found[0].built.is_some());
        // The contract given, which imports a module that exists only as a text given.
        let mut modules = Modules::default();
        let fresh = dir.path().join("Fresh.luc");
        modules.sources.open(
            &vault,
            "import { CAP } from \"./Fresh.luc\";\ncontract Vault {\n    readonly fn cap(): uint {\n        return CAP;\n    }\n}\n",
        );
        modules.sources.open(&fresh, "const CAP = 3u;\n");
        let found = analysed(&mut modules, &[("vault", &vault)], &[]).expect("read");
        assert!(found[0].errors.is_empty(), "{:?}", found[0].errors);
        assert!(found[0]
            .built
            .as_ref()
            .unwrap()
            .program
            .text
            .contains("CAP u3"));
        // Without the text given, the module is missing, as on disk.
        let mut modules = Modules::default();
        modules.sources.open(
            &vault,
            "import { CAP } from \"./Fresh.luc\";\ncontract Vault {\n}\n",
        );
        let missing = analysed(&mut modules, &[("vault", &vault)], &[]);
        assert!(missing.is_err());
        modules.sources.open(&fresh, "const CAP = 3u;\n");
        assert_eq!(modules.sources.read(&fresh).unwrap(), "const CAP = 3u;\n");
        // Not on disk: its folder canonical, then its name.
        assert_eq!(
            modules.sources.canonical(&fresh).unwrap(),
            dir.path().canonicalize().unwrap().join("Fresh.luc")
        );
    }

    // Each contract has its own result, whatever the others give; a contract that could not be
    // read is known by its name, and a call to it is no unknown contract.
    #[test]
    fn each_contract_has_its_result() {
        let dir = tempfile::tempdir().expect("a folder");
        let good = dir.path().join("Good.luc");
        let bad = dir.path().join("Bad.luc");
        let caller = dir.path().join("Caller.luc");
        fs::write(
            &good,
            "contract Good {\n    readonly fn one(): uint {\n        return 1u;\n    }\n}\n",
        )
        .unwrap();
        fs::write(
            &bad,
            "contract Bad {\n    readonly fn two(): uint {\n        return nothing;\n    }\n}\n",
        )
        .unwrap();
        fs::write(&caller, "contract Caller {\n    public fn call(): Result<uint, uint> {\n        return .absent.read();\n    }\n}\n").unwrap();
        let mut modules = Modules::default();
        let found = analysed(&mut modules, &[("good", &good), ("bad", &bad)], &[]).expect("read");
        assert_eq!(found.len(), 2);
        assert!(found[0].errors.is_empty() && found[0].built.is_some());
        assert_eq!(found[1].errors[0].origin, Stage::Names);
        assert!(found[1].built.is_none());
        // The failure of the build: the errors, in the order of the contracts.
        let failure = outcome(found, &[], usize::MAX).err().expect("refused");
        assert_eq!(failure.0.len(), 1);
        // `absent` could not be read: known by its name only.
        let mut modules = Modules::default();
        let unknown = analysed(&mut modules, &[("caller", &caller)], &[]).expect("read");
        assert!(unknown[0].errors[0].message.contains("unknown contract"));
        let known =
            analysed(&mut modules, &[("caller", &caller)], &["absent".into()]).expect("read");
        assert!(known[0].errors.is_empty(), "{:?}", known[0].errors);
    }

    // A Clarity dependency typed by the interface beside its source (v0.15, E2): the result of
    // `get-x` types the literal next to it; the metadata alone leaves it to Clarinet, as before.
    #[test]
    fn the_interface_beside_a_dependency_types_its_results() {
        let dir = tempfile::tempdir().expect("a folder");
        let (caller, dep, beside) = (
            dir.path().join("D.luc"),
            dir.path().join("dep.clar"),
            dir.path().join("dep.json"),
        );
        let lucid = "contract D {\n    readonly fn next(): uint {\n        return .dep.get_x() + 1;\n    }\n}\n";
        let interface = r#"{"functions":[{"name":"get-x","access":"read_only","args":[],"outputs":{"type":"uint128"}}],"variables":[],"maps":[],"fungible_tokens":[],"non_fungible_tokens":[],"epoch":"Epoch33","clarity_version":"Clarity4"}"#;
        let run = |json: Option<&str>| {
            let mut modules = Modules::default();
            modules.sources.open(&caller, lucid);
            modules
                .sources
                .open(&dep, "(define-read-only (get-x) u5)\n");
            if let Some(json) = json {
                modules.sources.open(&beside, json);
            }
            let parsed =
                Parsed::load(caller.clone(), Some("d".into()), &mut modules, Stage::Cli).unwrap();
            let deps = [("dep".to_owned(), dep.clone())];
            analyse(vec![parsed], &[], &deps, 7, None, &modules.sources)
        };
        let clarity = |found: Vec<Analysed>| {
            assert!(found[0].errors.is_empty(), "{:?}", found[0].errors);
            found[0].built.as_ref().unwrap().program.text.clone()
        };
        assert!(
            clarity(run(Some(interface)).unwrap()).contains("(+ (contract-call? .dep get-x) u1)")
        );
        for untyped in [
            None,
            Some(r#"{"epoch":"Epoch33","clarity_version":"Clarity4"}"#),
        ] {
            assert!(clarity(run(untyped).unwrap()).contains("(+ (contract-call? .dep get-x) 1)"));
        }
        // An interface that is not Clarinet's is refused, with its file and what was found.
        let refused = |json: &str| run(Some(json)).err().unwrap().0[0].message.clone();
        let file = beside.display();
        assert_eq!(
            refused(&interface.replace("\"uint128\"", "\"uint256\"")),
            format!("{file}: unknown type `\"uint256\"` in the result of `get-x`")
        );
        // A contract that Clarinet provides is known to the compiler, never a dependency (v0.15);
        // the error stands at its name in the manifest (v0.16).
        let mut modules = Modules::default();
        modules.sources.open(&caller, lucid);
        let manifest = dir.path().join("lucid.json");
        let text = r#"{"contracts": [{"name": "d", "source": "D.luc"}], "dependencies": [{"name": "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token", "source": "dep.clar"}]}"#;
        let setup = crate::manifest::setup(&manifest, text, None, false).unwrap();
        let parsed = crate::manifest::read(&setup, &mut modules);
        let parsed = parsed.into_iter().map(Result::unwrap).collect();
        let failure = analyse(parsed, &[], &setup.deps, 7, Some(&setup), &modules.sources)
            .err()
            .unwrap();
        assert_eq!(
            (failure.0[0].origin, failure.0[0].message.as_str()),
            (Stage::Project, "`SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token` is known to the compiler, and Clarinet provides it: remove it from the dependencies")
        );
        let location = failure.0[0].location.as_ref().unwrap();
        assert_eq!(location.file, manifest);
        let at = text.find("\"SM3").unwrap();
        assert_eq!(
            (location.start.offset, location.end.offset),
            (
                at,
                at + "\"SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token\"".len()
            )
        );
        assert_eq!(
            refused(&interface.replace("get-x", "get-y")),
            format!("{file}: this interface does not match the source beside it: the source has a function that the interface lacks, `get-x`")
        );
    }
    // A contract deployed at the id of a deployed contract that the project replaces (step 17j):
    // named by that id, which another contract calls; `.name` refused in it, which Clarity reads as
    // a contract of that address; not an id that Clarinet deploys itself.
    #[test]
    fn a_contract_is_deployed_at_an_id() {
        let dir = tempfile::tempdir().expect("a folder");
        let id = "SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.price-feed";
        let feed = dir.path().join("Feed.luc");
        let main = dir.path().join("Main.luc");
        let mut modules = Modules::default();
        modules.sources.open(
            &feed,
            format!("contract Feed {{\n    readonly fn get_price(): uint {{\n        return 1;\n    }}\n    readonly fn me(): bool {{\n        return contract.self == '{id};\n    }}\n}}\n"),
        );
        modules.sources.open(
            &main,
            format!("import feed from '{id};\ncontract Main {{\n    readonly fn price(): uint {{\n        return feed.get_price();\n    }}\n}}\n"),
        );
        let found = analysed(&mut modules, &[("main", &main), (id, &feed)], &[]).expect("read");
        assert!(
            found.iter().all(|a| a.errors.is_empty()),
            "{:?}",
            found.iter().map(|a| &a.errors).collect::<Vec<_>>()
        );
        let clarity = &found[0].built.as_ref().unwrap().program.text;
        assert!(
            clarity.contains(&format!("(contract-call? '{id} get-price)")),
            "{clarity}"
        );
        modules.sources.open(&feed, "contract Feed {\n    readonly fn me(): bool {\n        return contract.self == .main;\n    }\n}\n");
        let found = analysed(&mut modules, &[(id, &feed)], &[]).expect("read");
        assert_eq!(
            found[0].errors[0].message,
            "this contract is deployed at the address `SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF`, as lucid.json names it, where `.main` names a contract of that address, not one of the project: write its id, `'SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.main`"
        );
        let sbtc = "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token";
        let Err(Failure(refused)) = analysed(&mut modules, &[(sbtc, &main)], &[]) else {
            panic!("a contract at the id of a contract that Clarinet deploys");
        };
        assert_eq!(
            refused[0].message,
            format!("`{sbtc}` is deployed by Clarinet at its id, where no contract of the project can stand")
        );
    }

    // A test file (v0.20): the contract with and without it publishes the same Clarity; the
    // simnet copy adds its forms after it, each under `;; #[env(simnet)]`; its errors and its
    // warnings stand in it; a name that Rendezvous reads is refused in the contract.
    #[test]
    fn a_test_file_extends_its_contract_in_the_simnet_only() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("Vault.luc");
        let tests = dir.path().join("Vault.test.luc");
        let contract = "contract Vault {\n    const ERR_LOW = err(1);\n    state total: uint = 0;\n    map seen: Map<uint, bool>;\n\n    public fn deposit(amount: uint): Result<bool, uint> {\n        require(amount > 0, ERR_LOW);\n        total += amount;\n        return ok(true);\n    }\n}\n";
        fs::write(&path, contract).unwrap();
        let analyse_with = |test: &str| {
            let mut modules = Modules::default();
            let mut p = Parsed::load(path.clone(), Some("vault".into()), &mut modules, Stage::Cli)?;
            let files = [(
                tests.clone(),
                "src/Vault.test.luc".to_owned(),
                test.to_owned(),
            )];
            p.tested = Some(modules.tested(&p.path, &p.source, &files)?);
            analyse(vec![p], &[], &[], 7, None, &modules.sources)
        };
        let test = "test Vault {\n    property adds(amount: uint) {\n        assume(amount < 100);\n        let before = total;\n        deposit(amount)?;\n        assert(total == before + amount);\n    }\n\n    invariant counted {\n        called(deposit) == 0 || (seen[0] ?? true)\n    }\n\n    property found(k: uint) {\n        let _ = seen[k]?;\n    }\n}\n";
        let found = analyse_with(test).expect("read");
        assert!(found[0].errors.is_empty(), "{:?}", found[0].errors);
        let built = found[0].built.as_ref().expect("built");
        let mut modules = Modules::default();
        let alone = analysed(&mut modules, &[("vault", &path)], &[]).expect("read");
        assert_eq!(
            built.program.text,
            alone[0].built.as_ref().unwrap().program.text
        );
        let simnet = built.simnet.as_ref().expect("a simnet copy");
        let forms = simnet
            .program
            .text
            .strip_prefix(&built.program.text)
            .expect("after it");
        let deposit = "(concat \"src/Vault.test.luc:5:9: deposit(amount)? gave (err u\" (concat \
                       (int-to-ascii (unwrap-err-panic lucid-x-t0)) \")\"))";
        assert_eq!(
            forms,
            format!(
                ";; #[env(simnet)]\n(define-private (test-adds (amount uint))\n  (begin\n    \
                 (asserts! (< amount u100) (ok false))\n    (let ((before (var-get total)))\n      \
                 (let ((lucid-x-t0 (deposit amount)))\n        (asserts! (is-ok lucid-x-t0) (err \
                 {deposit}))\n        (unwrap-panic lucid-x-t0))\n      (asserts! (is-eq (var-get \
                 total) (+ before amount)) (err \"src/Vault.test.luc:6:9: assert(total == before + \
                 amount)\"))\n      (ok true))))\n\n;; #[env(simnet)]\n(define-read-only \
                 (invariant-counted)\n  (or (is-eq (default-to u0 (get called (map-get? context \
                 \"deposit\"))) u0) (default-to true (map-get? seen u0))))\n\n;; #[env(simnet)]\n\
                 (define-private (test-found (k uint))\n  (let ((lucid-unused-t1 (unwrap! (map-get? \
                 seen k) (err \"src/Vault.test.luc:14:17: seen[k]? gave none\"))))\n    (ok \
                 true)))\n\n;; #[env(simnet)]\n(define-map context (string-ascii 128) {{ called: \
                 uint }})\n\n;; #[env(simnet)]\n(define-private (update-context (function-name \
                 (string-ascii 128)) (called uint))\n  (ok (map-set context function-name {{ \
                 called: called }})))\n\n"
            )
        );
        // The error type of each property: its longest failure, in the interface.
        let functions = found[0].simnet_interface.as_ref().unwrap()["functions"].clone();
        let output = |name: &str| {
            let f = functions
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["name"] == name)
                .unwrap();
            f["outputs"]["type"]["response"]["error"].to_string()
        };
        let longest = "src/Vault.test.luc:5:9: deposit(amount)? gave (err u".len() + 41;
        assert_eq!(
            output("test-adds"),
            format!(r#"{{"string-ascii":{{"length":{longest}}}}}"#)
        );
        // An error and a warning of the test file, in it.
        let wrong = "test Vault {\n    property p(a: uint) {\n        let unused = a;\n        assert(a);\n    }\n}\n";
        let found = analyse_with(wrong).expect("read");
        let shown: Vec<String> = (found[0].errors.iter().chain(&found[0].test_warnings))
            .map(|d| {
                let l = d.location.as_ref().unwrap();
                let file = l.file.file_name().unwrap().to_string_lossy().into_owned();
                format!("{file}:{}:{}", l.start.line, l.start.column)
            })
            .collect();
        assert_eq!(shown, ["Vault.test.luc:4:16", "Vault.test.luc:3:13"]);
        // A name that Rendezvous reads, in the contract; a test file that is a contract.
        fs::write(&path, contract.replace("seen", "context")).unwrap();
        let found = analyse_with(test.replace("seen", "context").as_str()).expect("read");
        let l = found[0].errors[0].location.as_ref().unwrap();
        assert_eq!(
            (l.file.clone(), l.start.line, l.start.column),
            (path.clone(), 4, 9)
        );
        assert!(found[0].errors[0]
            .message
            .starts_with("the Clarity name `context` is one that Rendezvous reads"));
        // A character outside printable ASCII in the text of a failure, written `\u{…}`.
        fs::write(&path, contract).unwrap();
        let found = analyse_with("test Vault {\n    property named(n: Utf8<4>) {\n        assert(n != u\"é\");\n    }\n}\n").expect("read");
        let simnet = found[0].built.as_ref().unwrap().simnet.as_ref().unwrap();
        assert!(
            simnet
                .program
                .text
                .contains(r#"(err "src/Vault.test.luc:3:9: assert(n != u\"\\u{e9}\")")"#),
            "{}",
            simnet.program.text
        );
        let refused = analyse_with("contract Other {\n}\n")
            .err()
            .expect("refused");
        assert!(
            refused.0[0].message.contains("but it is no test file"),
            "{:?}",
            refused.0
        );
    }
}
