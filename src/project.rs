use crate::{clarinet_tool, clarity_version, compile, validate, Failure, Parsed};
use serde::Deserialize;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

const HELP: &str = "Usage: lucidc build [--manifest lucid.json] [--epoch 4.1] [--clarinet PATH] \
                    [--deny-warnings] [--message-format human|json]

Compiles and validates every contract of the project. The paths of the manifest are
relative to its directory. Standard output gives the path of the validated
Clarinet.toml. build/<epoch>/CURRENT names the active generation.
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
  --message-format FORMAT
                   human (the default), or json: each diagnostic as one JSON object per
                   line, on standard error
  -h, --help       print this help

`\"allow\": [\"name\", …]` in the manifest silences warnings in every contract of the
project, like `@allow(name)` before each `contract`; a lint of Clarinet is named
`clarinet:<lint>`.";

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

pub fn build(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let mut manifest = PathBuf::from("lucid.json");
    let mut epoch = None;
    let mut tool = clarinet_tool();
    let mut deny = false;
    while let Some(arg) = args.next() {
        let mut next = || {
            args.next()
                .ok_or_else(|| format!("expected a value for {arg}"))
        };
        match arg.as_str() {
            "--manifest" => manifest = next()?.into(),
            "--epoch" => epoch = Some(next()?),
            "--clarinet" => tool = next()?.into(),
            "--deny-warnings" => deny = true,
            // Read before the other arguments (main.rs, `message_format`).
            "--message-format" => {
                next()?;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(format!("unknown argument for build `{arg}`").into()),
        }
    }
    let path = compile_project(&manifest, epoch, &tool, deny)?;
    println!("{}", path.display());
    Ok(())
}

fn compile_project(
    path: &Path,
    override_epoch: Option<String>,
    tool: &Path,
    deny: bool,
) -> Result<PathBuf, Failure> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let root = path.parent().ok_or("directory of the manifest not found")?;
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let manifest = parse_manifest(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if manifest.contracts.is_empty() {
        return Err("the project must declare at least one contract".into());
    }
    for name in &manifest.allow {
        known_warning(name).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let epoch = override_epoch.unwrap_or(manifest.epoch);
    let version = clarity_version(&epoch)?;
    if let Some(lucid) = manifest
        .dependencies
        .iter()
        .find(|d| d.source.extension().is_some_and(|e| e == "luc"))
    {
        return Err(format!(
            "{}: the dependency `{}` is a Lucid source, {}: a contract written in Lucid is \
             declared in `contracts`, which compiles it with the project; `dependencies` \
             gives Clarity sources",
            path.display(),
            lucid.name,
            lucid.source.display()
        )
        .into());
    }
    let mut modules = crate::modules::Modules::default();
    modules.allow = manifest.allow.clone();
    let mut parsed = manifest
        .contracts
        .into_iter()
        .map(|c| Parsed::load(root.join(c.source), Some(c.name), &mut modules))
        .collect::<Result<Vec<_>, _>>()?;
    for p in &mut parsed {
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
    let mut contracts = compile(parsed, &deps, version)?;
    let work = tempfile::tempdir().map_err(|e| e.to_string())?;
    let (checked, lints) = validate::validate(tool, &epoch, &contracts, &deps, work.path())?;
    crate::relay(&mut contracts, &lints);
    crate::record_for_oracle(&checked, &contracts)?;
    crate::report_warnings(
        &contracts,
        &modules.warnings,
        deny || manifest.deny_warnings,
    )?;
    let destination = root.join("build").join(epoch);
    let current = destination.join("CURRENT");
    // A project may use an arbitrary filename for a dependency or even the manifest.
    if let Ok(target) = current.canonicalize() {
        let inputs = contracts
            .iter()
            .map(|c| c.path.clone())
            .chain(deps.iter().map(|(_, p)| p.clone()))
            .chain(deps.iter().map(|(_, p)| p.with_extension("json")))
            .chain(modules.inputs().cloned())
            .chain(std::iter::once(path));
        if inputs
            .into_iter()
            .any(|p| p.canonicalize().is_ok_and(|s| s == target))
        {
            return Err(
                format!("the output would overwrite an input: {}", current.display()).into(),
            );
        }
    }
    publish(&checked, &destination).map_err(Failure::from)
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
                 unused-import, unchecked-sender, unused-allow"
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
