// One analysis behind `lucidc build`, `lucidc check`, `lucidc FILE.luc` and the language server
// (v0.14, step 14b-4): the stages of Lucid on the contracts of a build, Clarinet apart, with the
// result of each contract; the commands print these results in their order (main.rs, `compile`).
// The sources are read through `Sources`: the texts that an editor holds open, the disk otherwise.
use crate::diagnostics::{Diagnostic, Failure, Stage};
use crate::manifest::Setup;
use crate::{
    ast, check_types, failure, lint, located, lower, names, recursion, typer, typer_reports,
};
use crate::{Contract, Parsed};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

// The sources of a build: the text given for a file, which an editor holds and has perhaps not
// saved, or else the file on disk. A file is known by its canonical path, or by its absolute
// path when it is not on disk.
#[derive(Clone, Default)]
pub struct Sources {
    open: BTreeMap<PathBuf, String>,
    // The files asked for, those missing included, shared by the copies (v0.15): those whose
    // change on disk the language server analyses a scope again for.
    asked: Rc<RefCell<BTreeSet<PathBuf>>>,
}
impl Sources {
    // The text of a file, read in place of the disk.
    pub fn open(&mut self, path: &Path, text: impl Into<String>) {
        self.open.insert(Self::key(path), text.into());
    }
    // The text of a file: the one given, or the one on disk.
    pub fn read(&self, path: &Path) -> io::Result<String> {
        let key = Self::key(path);
        self.asked.borrow_mut().insert(key.clone());
        match self.open.get(&key) {
            Some(text) => Ok(text.clone()),
            None => Self::disk(std::fs::read_to_string(path)),
        }
    }
    // The canonical path of a file, which imports compare: a file given and not on disk is its
    // absolute path.
    pub fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        let key = Self::key(path);
        self.asked.borrow_mut().insert(key.clone());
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
            result.map_err(|_| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "No such file or directory (os error 2)",
                )
            })
        } else {
            result
        }
    }
    pub fn asked(&self) -> BTreeSet<PathBuf> {
        self.asked.borrow().clone()
    }
    fn key(path: &Path) -> PathBuf {
        path.canonicalize()
            .or_else(|_| std::path::absolute(path))
            .unwrap_or_else(|_| path.to_owned())
    }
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
            let message = format!("invalid deployment name `{}`", p.name);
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
        let interface = source
            .ok()
            .and_then(|source| names::Interface::from_clarity(&source));
        // The `.json` beside the source types its results when it is the contract's interface,
        // which holds `functions` (v0.15); without them, it gives the epoch and the version only.
        let typed = sources
            .read(&beside)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .filter(|json| json.get("functions").is_some())
            .map(|json| names::Interface::from_contract_interface(&json));
        let interface = match (interface, typed) {
            (_, Some(Err(e))) => Err(e),
            (Some(interface), Some(Ok(typed))) => interface.typed_by(typed).map(Some),
            (interface, _) => Ok(interface),
        }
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
    let typed = check_types(&parsed, &mut known);
    let mut analysed = vec![];
    for (p, typed) in parsed.into_iter().zip(typed) {
        let built = lower::lower(&p.source, version, &p.module, Some(&known), &typed);
        let errors = match &built {
            Err(e) => failure(Stage::Lowering, &p.path, &p.source, e).0,
            // The type errors, then the cycles that Clarity would refuse (v0.16, step 16e),
            // found in the Clarity of the contract.
            Ok(built) if typer_reports() => typed
                .errors
                .iter()
                .chain(&recursion::check(&p.module, &built.program))
                .map(|d| located(&p.path, &p.source, d))
                .collect(),
            Ok(_) => vec![],
        };
        // With a type error left to Clarinet (`LUCID_TYPER=off`), there is nothing sound to say.
        let warnings = if typed.errors.is_empty() || typer_reports() {
            let deep = built.as_ref().ok().map(|b| b.deep.as_slice());
            lint::lint(&p.module, &typed, deep)
        } else {
            vec![]
        };
        analysed.push(Analysed {
            name: p.name,
            path: p.path,
            source: p.source,
            module: p.module,
            typed,
            built: built.ok(),
            errors,
            warnings,
        });
    }
    Ok(analysed)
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
        .flat_map(|a| a.warnings.iter().map(|d| located(&a.path, &a.source, d)))
        .collect();
    Err(Failure(
        analysed
            .into_iter()
            .flat_map(|a| a.errors)
            .chain(libraries.iter().cloned())
            .chain(warnings)
            .collect(),
    ))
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
        assert_eq!(
            modules.sources.canonical(&fresh).unwrap(),
            std::path::absolute(&fresh).unwrap()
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
}
