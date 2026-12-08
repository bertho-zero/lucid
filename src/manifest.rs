// The manifest of a project, `lucid.json`: its parsing, the pin of the compiler, the setup of a
// build, checked in the order of `lucidc build`, and the reading of its contracts through the
// `Sources` of `modules`, the only files it reads. Out of project.rs and of the feature `cli` since
// v0.16 (step 16a), so that the playground builds a project as `lucidc build` does, its files
// given as `Sources`.
use crate::diagnostics::Stage;
use crate::{clarity_version, Failure, Parsed};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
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
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency {
    name: String,
    source: PathBuf,
    // The block that published it, written by `lucidc deps add` (v0.15): its provenance, which
    // `lucidc deps check` compares with the node; the build does not read it.
    #[serde(default)]
    #[allow(dead_code)]
    publish_height: Option<u64>,
}
fn default_epoch() -> String {
    crate::EPOCH.into()
}

// The keys are written in snake_case, as in Clarinet.toml and the `.json` beside a
// dependency. `denyWarnings`, the spelling until 0.10, gets its own message rather than
// serde's `unknown field`.
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let legacy = serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|value| value.get("denyWarnings").is_some());
    if legacy {
        return Err("`denyWarnings` is written `deny_warnings` since 0.11".into());
    }
    serde_json::from_str(text).map_err(|e| e.to_string())
}

// The version of this compiler, as `lucidc --version` prints it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
// The `lucidc` field of a manifest: an exact version, `MAJOR.MINOR.PATCH` with an optional
// pre-release (`0.16.0-dev`, a build between two releases), which must be this one.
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
    pub deps: Vec<(String, PathBuf)>,
    pub epoch: String,
    pub version: u8,
    pub emission: crate::docs::Mode,
    pub allow: Vec<String>,
    pub deny_warnings: bool,
    pub out_dir: Option<PathBuf>,
    pub pinned: bool,
}
// The setup of the manifest `path`, canonical, whose text is `text`, checked as `lucidc build`
// checks it, in this order: its JSON, the pin of the compiler, `out_dir` for `--check`, its
// contracts, its `allow`, `doc_comments`, the target (`--epoch` on the command line,
// `override_epoch`), and its dependencies.
pub fn setup(
    path: &Path,
    text: &str,
    override_epoch: Option<String>,
    check: bool,
) -> Result<Setup, Failure> {
    let refused =
        |e: &dyn std::fmt::Display| Stage::Project.fail(format!("{}: {e}", path.display()));
    let root = path
        .parent()
        .ok_or_else(|| Stage::Project.fail("directory of the manifest not found"))?;
    let manifest = parse_manifest(text).map_err(|e| refused(&e))?;
    // Before any source is read: another compiler would not give the published Clarity.
    if let Some(version) = &manifest.lucidc {
        pinned(version, false).map_err(|e| refused(&e))?;
    }
    let out_dir = manifest.out_dir.as_ref().map(|dir| root.join(dir));
    if check && out_dir.is_none() {
        return Err(refused(
            &"`--check` compares the Clarity with the files of `out_dir`, which this manifest \
              does not set; add `\"out_dir\": \"contracts\"`, for example, and run `lucidc build`",
        ));
    }
    if manifest.contracts.is_empty() {
        return Err(Stage::Project.fail("the project must declare at least one contract"));
    }
    for name in &manifest.allow {
        known_warning(name).map_err(|e| refused(&e))?;
    }
    let emission = match manifest.doc_comments.as_deref() {
        None => crate::docs::Mode::None,
        Some(mode) => crate::docs::Mode::parse(mode).ok_or_else(|| {
            refused(&format!(
                "`doc_comments` is \"none\" (the default), \"summary\" or \"full\", not \
                 `{mode}`"
            ))
        })?,
    };
    // `--epoch` is given on the command line, `epoch` in the manifest.
    let epoch_stage = if override_epoch.is_some() {
        Stage::Cli
    } else {
        Stage::Project
    };
    let epoch = override_epoch.unwrap_or(manifest.epoch);
    let version = clarity_version(&epoch).map_err(|e| epoch_stage.fail(e))?;
    if let Some(lucid) = manifest
        .dependencies
        .iter()
        .find(|d| d.source.extension().is_some_and(|e| e == "luc"))
    {
        return Err(refused(&format!(
            "the dependency `{}` is a Lucid source, {}: a contract written in Lucid is \
             declared in `contracts`, which compiles it with the project; `dependencies` \
             gives Clarity sources",
            lucid.name,
            lucid.source.display()
        )));
    }
    Ok(Setup {
        contracts: manifest
            .contracts
            .into_iter()
            .map(|c| (c.name, root.join(c.source)))
            .collect(),
        deps: manifest
            .dependencies
            .into_iter()
            .map(|d| (d.name, root.join(d.source)))
            .collect(),
        epoch,
        version,
        emission,
        allow: manifest.allow,
        deny_warnings: manifest.deny_warnings,
        out_dir,
        pinned: manifest.lucidc.is_some(),
    })
}

// The contracts of a setup read through `modules`, each one even when another fails (v0.14),
// with what the manifest sets for each: the doc comments it publishes, the warnings it allows.
pub fn read(setup: &Setup, modules: &mut crate::modules::Modules) -> Vec<Result<Parsed, Failure>> {
    modules.allow = setup.allow.clone();
    modules.emission = setup.emission;
    setup
        .contracts
        .iter()
        .map(|(name, source)| {
            let mut p = Parsed::load(source.clone(), Some(name.clone()), modules, Stage::Project)?;
            p.module.emission = setup.emission;
            // Never reported by `unused-allow`: a setting of the whole project.
            p.module.allow.extend(
                setup
                    .allow
                    .iter()
                    .map(|name| crate::ast::Allow::implied(name)),
            );
            Ok(p)
        })
        .collect()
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
        // The spelling until 0.10 is refused with the new one, whatever its value.
        for old in [
            r#"{"contracts": [], "denyWarnings": true}"#,
            r#"{"contracts": [], "denyWarnings": false, "deny_warnings": true}"#,
            r#"{"denyWarnings": "yes"}"#,
        ] {
            assert_eq!(
                parse_manifest(old).err().as_deref(),
                Some("`denyWarnings` is written `deny_warnings` since 0.11"),
                "{old}"
            );
        }
        // Any other unknown key keeps serde's message, which lists the keys in snake_case.
        let other = parse_manifest(r#"{"contracts": [], "denywarnings": true}"#)
            .err()
            .unwrap();
        assert!(other.starts_with("unknown field `denywarnings`"), "{other}");
        assert!(other.contains("`deny_warnings`"), "{other}");
        assert!(!other.contains("denyWarnings"), "{other}");
        // A malformed manifest keeps serde's message too.
        let broken = parse_manifest(r#"{"contracts": [] "denyWarnings": true}"#)
            .err()
            .unwrap();
        assert!(broken.starts_with("expected `,` or `}`"), "{broken}");
    }
}
