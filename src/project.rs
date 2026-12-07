use crate::diagnostics::Stage;
use crate::{clarinet_tool, clarity_version, compile, validate, Diagnostic, Failure, Parsed};
use serde::Deserialize;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

const HELP: &str = "Usage: lucidc build [--manifest lucid.json] [--epoch 4.1] [--clarinet PATH] \
                    [--deny-warnings] [--check] [--message-format human|json]

Compiles and validates every contract of the project. The paths of the manifest are
relative to its directory. Standard output gives the path of the validated
Clarinet.toml. build/<epoch>/CURRENT names the active generation; with `\"out_dir\"`
in the manifest, each contract is also written there as <name>.clar, the files to
publish. `\"lucidc\": \"VERSION\"` pins the compiler: another version refuses the
manifest.
The only target is epoch 4.1 (Clarity 7). A dependency already deployed with an
earlier version of Clarity declares it in a .json file beside its .clar.

Options:
  --manifest PATH  the manifest of the project (default: lucid.json)
  --epoch 4.1      the target, instead of the `epoch` field of the manifest: epoch 4.1
                   (Clarity 7), the only accepted value
  --clarinet PATH  the Clarinet 4.2.0 binary; without it, the CLARINET variable, then
                   clarinet in the PATH
  --deny-warnings  turn warnings into errors, like `\"deny_warnings\": true` in the
                   manifest
  --check          write nothing, and fail if a file of `out_dir` differs from the
                   Clarity compiled now, or is missing: for continuous integration
  --message-format FORMAT
                   human (the default), or json: each diagnostic as one JSON object per
                   line, on standard error
  -h, --help       print this help

`\"allow\": [\"name\", …]` in the manifest silences warnings in every contract of the
project, like `@allow(name)` before each `contract`; a lint of Clarinet is named
`clarinet:<lint>`. `\"doc_comments\": \"summary\"` or `\"full\"` copies the `///` doc
comments into the published Clarity (default: `\"none\"`).";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    #[serde(default = "default_epoch")]
    epoch: String,
    contracts: Vec<Entry>,
    #[serde(default)]
    dependencies: Vec<Entry>,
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
    lucidc: Option<String>,
    // What the published Clarity holds of the doc comments (v0.13): `none` (the default),
    // `summary` or `full`.
    #[serde(default)]
    doc_comments: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    source: PathBuf,
}
fn default_epoch() -> String {
    crate::EPOCH.into()
}

// The keys are written in snake_case, as in Clarinet.toml and the `.json` beside a
// dependency. `denyWarnings`, the spelling until 0.10, gets its own message rather than
// serde's `unknown field`.
fn parse_manifest(text: &str) -> Result<Manifest, String> {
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
// pre-release (`0.14.0-dev`, a build between two releases), which must be this one.
// `format`: for `lucidc fmt`, whose layout may change between versions as the Clarity may.
fn pinned(version: &str, format: bool) -> Result<(), String> {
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

pub fn build(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let mut manifest = PathBuf::from("lucid.json");
    let mut epoch = None;
    let mut tool = clarinet_tool();
    let mut deny = false;
    let mut check = false;
    while let Some(arg) = args.next() {
        let mut next = || {
            args.next()
                .ok_or_else(|| Stage::Cli.fail(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "--manifest" => manifest = next()?.into(),
            "--epoch" => epoch = Some(next()?),
            "--clarinet" => tool = next()?.into(),
            "--deny-warnings" => deny = true,
            "--check" => check = true,
            "--doc-comments" => {
                next()?;
                return Err(Stage::Cli.fail(
                    "the doc comments of a project are set in lucid.json, \
                     `\"doc_comments\": \"none\" | \"summary\" | \"full\"`, so that \
                     `lucidc build --check` compiles the published Clarity again with them; \
                     `--doc-comments` is for a contract compiled alone",
                ));
            }
            // Read before the other arguments (main.rs, `message_format`).
            "--message-format" => {
                next()?;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(Stage::Cli.fail(format!("unknown argument for build `{arg}`"))),
        }
    }
    if let Some(path) = compile_project(&manifest, epoch, &tool, deny, check)? {
        println!("{}", path.display());
    }
    Ok(())
}

// The Lucid sources of the contracts of a project, for `lucidc fmt`, relative to the folder of
// the current directory as the manifest path is. The manifest is read as for a build, its pin
// included: another version of the compiler may format otherwise.
pub fn sources(path: &Path) -> Result<Vec<PathBuf>, Failure> {
    let refused =
        |e: &dyn std::fmt::Display| Stage::Project.fail(format!("{}: {e}", path.display()));
    let text = fs::read_to_string(path).map_err(|e| refused(&e))?;
    let manifest = parse_manifest(&text).map_err(|e| refused(&e))?;
    if let Some(version) = &manifest.lucidc {
        pinned(version, true).map_err(|e| refused(&e))?;
    }
    let root = path.parent().unwrap_or(Path::new(""));
    Ok(manifest
        .contracts
        .into_iter()
        .map(|c| root.join(c.source))
        .collect())
}

// Builds the project; with `check`, writes nothing and compares the files of `out_dir` with the
// Clarity compiled (`None` when they are the same).
fn compile_project(
    path: &Path,
    override_epoch: Option<String>,
    tool: &Path,
    deny: bool,
    check: bool,
) -> Result<Option<PathBuf>, Failure> {
    let path = path
        .canonicalize()
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let refused =
        |e: &dyn std::fmt::Display| Stage::Project.fail(format!("{}: {e}", path.display()));
    let root = path
        .parent()
        .ok_or_else(|| Stage::Project.fail("directory of the manifest not found"))?;
    let text = fs::read_to_string(&path).map_err(|e| refused(&e))?;
    let manifest = parse_manifest(&text).map_err(|e| refused(&e))?;
    // Before any source is read: another compiler would not give the published Clarity.
    if let Some(version) = &manifest.lucidc {
        pinned(version, false).map_err(|e| refused(&e))?;
    }
    let pinned_here = manifest.lucidc.is_some();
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
    let mut modules = crate::modules::Modules::default();
    modules.allow = manifest.allow.clone();
    modules.emission = emission;
    let mut parsed = manifest
        .contracts
        .into_iter()
        .map(|c| {
            Parsed::load(
                root.join(c.source),
                Some(c.name),
                &mut modules,
                Stage::Project,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    for p in &mut parsed {
        p.module.emission = emission;
        // Never reported by `unused-allow`: a setting of the whole project.
        p.module.allow.extend(
            manifest
                .allow
                .iter()
                .map(|name| crate::ast::Allow::implied(name)),
        );
    }
    let deps: Vec<_> = manifest
        .dependencies
        .into_iter()
        .map(|d| (d.name, root.join(d.source)))
        .collect();
    let mut contracts = compile(parsed, &deps, version, Stage::Project)?;
    let work = tempfile::tempdir().map_err(|e| Stage::Project.fail(e.to_string()))?;
    let (checked, lints) =
        validate::validate(tool, &epoch, &contracts, &deps, work.path(), Stage::Project)?;
    crate::relay(&mut contracts, &lints);
    crate::record_for_oracle(&checked, &contracts).map_err(|e| Stage::Project.fail(e))?;
    crate::report_warnings(
        &contracts,
        &modules.warnings,
        deny || manifest.deny_warnings,
    )?;
    if check {
        // Nothing is written: each file of `out_dir` is compared with the Clarity compiled now.
        let out_dir = out_dir.expect("checked above");
        let mut differences: Vec<Diagnostic> = contracts
            .iter()
            .filter_map(|c| {
                let file = out_dir.join(format!("{}.clar", c.name));
                crate::published(&file, &c.built.program.text, &c.path)
            })
            .collect();
        if differences.is_empty() {
            return Ok(None);
        }
        let n = differences.len();
        let mut summary = if n == 1 {
            "1 published file is not the Clarity compiled now: `lucidc build` rewrites it"
                .to_owned()
        } else {
            format!(
                "{n} published files are not the Clarity compiled now: `lucidc build` rewrites \
                 them"
            )
        };
        if !pinned_here {
            summary.push_str(&format!(
                "; the manifest pins no compiler: pin this one, `\"lucidc\": \"{VERSION}\"`, so \
                 that the published Clarity can always be rebuilt byte for byte"
            ));
        }
        differences.push(Diagnostic::error(Stage::Check, summary));
        return Err(Failure(differences));
    }
    let destination = root.join("build").join(epoch);
    let current = destination.join("CURRENT");
    let published: Vec<PathBuf> = out_dir
        .iter()
        .flat_map(|dir| {
            contracts
                .iter()
                .map(move |c| dir.join(format!("{}.clar", c.name)))
        })
        .collect();
    // A project may use an arbitrary filename for a dependency or even the manifest.
    let inputs: Vec<PathBuf> = contracts
        .iter()
        .map(|c| c.path.clone())
        .chain(deps.iter().map(|(_, p)| p.clone()))
        .chain(deps.iter().map(|(_, p)| p.with_extension("json")))
        .chain(modules.inputs().cloned())
        .chain(std::iter::once(path.clone()))
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    for output in std::iter::once(&current).chain(&published) {
        if output
            .canonicalize()
            .is_ok_and(|target| inputs.contains(&target))
        {
            return Err(Stage::Project.fail(format!(
                "the output would overwrite an input: {}",
                output.display()
            )));
        }
    }
    let generation = publish(&checked, &destination).map_err(|e| Stage::Project.fail(e))?;
    if let Some(dir) = &out_dir {
        write_published(dir, &contracts).map_err(|e| Stage::Project.fail(e))?;
    }
    Ok(Some(generation))
}

// Writes each contract in `dir` as `<name>.clar`, the files to publish; a file whose bytes are
// already those is left untouched. Every file is written beside its target, then moved in place.
fn write_published(dir: &Path, contracts: &[crate::Contract]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut ready = vec![];
    for c in contracts {
        let target = dir.join(format!("{}.clar", c.name));
        let text = &c.built.program.text;
        if fs::read(&target).is_ok_and(|bytes| bytes == text.as_bytes()) {
            continue;
        }
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes())
            .map_err(|e| format!("{}: {e}", target.display()))?;
        ready.push((file, target));
    }
    for (file, target) in ready {
        file.persist(&target)
            .map_err(|e| format!("{}: {e}", target.display()))?;
    }
    Ok(())
}

// A name of `allow` in the manifest: the stable name of a warning or of a relayed lint of
// Clarinet, as in `@allow(…)`.
fn known_warning(name: &str) -> Result<(), String> {
    crate::lint::known(name, "`allow`", true)
}

fn copy_directory(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        validate::copy_file(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

// What a validated Clarinet workspace needs to be opened again elsewhere.
pub fn copy_workspace(checked: &Path, dir: &Path) -> Result<(), String> {
    validate::copy_file(&checked.join("Clarinet.toml"), &dir.join("Clarinet.toml"))?;
    copy_directory(&checked.join("contracts"), &dir.join("contracts"))?;
    fs::create_dir(dir.join("settings")).map_err(|e| e.to_string())?;
    validate::copy_file(
        &checked.join("settings/Devnet.toml"),
        &dir.join("settings/Devnet.toml"),
    )?;
    let cache = checked.join(".cache/requirements");
    if cache.is_dir() {
        copy_directory(&cache, &dir.join(".cache/requirements"))?;
    }
    Ok(())
}

fn publish(checked: &Path, destination: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(destination).map_err(|e| format!("{}: {e}", destination.display()))?;
    let pointer = destination.join("CURRENT");
    // Only replace an absent marker or one in the format written by this command.
    match fs::symlink_metadata(&pointer) {
        Ok(meta) if meta.is_file() => {
            let previous =
                fs::read_to_string(&pointer).map_err(|e| format!("{}: {e}", pointer.display()))?;
            if !previous
                .strip_suffix('\n')
                .and_then(|s| s.strip_prefix("gen-"))
                .is_some_and(|s| s.len() == 12 && s.bytes().all(|c| c.is_ascii_alphanumeric()))
            {
                return Err(format!(
                    "existing CURRENT file not recognized: {}",
                    pointer.display()
                ));
            }
        }
        Ok(_) => {
            return Err(format!(
                "CURRENT must be a regular file: {}",
                pointer.display()
            ))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", pointer.display())),
    }
    let generation = tempfile::Builder::new()
        .prefix("gen-")
        .rand_bytes(12)
        .tempdir_in(destination)
        .map_err(|e| e.to_string())?;
    let dir = generation.path();
    copy_workspace(checked, dir)?;
    let mut next = tempfile::NamedTempFile::new_in(destination).map_err(|e| e.to_string())?;
    let name = dir.file_name().unwrap().to_string_lossy();
    writeln!(next, "{name}").map_err(|e| e.to_string())?;
    next.persist(&pointer)
        .map_err(|e| format!("{}: {e}", pointer.display()))?;
    Ok(generation.keep().join("Clarinet.toml"))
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
                 doc-errors, unused-allow"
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
        for other in ["0.12.0", "0.13.0-dev", "0.13.1", "1.0.0", "0.13.0-rc.1"] {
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
