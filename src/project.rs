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
Clarinet.toml. build/<epoch>/CURRENT names the active generation, and PREVIOUS the one
before it; older generations are removed. With `\"out_dir\"` in the manifest, each
contract is also written there as <name>.clar, the files to publish. `\"lucidc\":
\"VERSION\"` pins the compiler: another version refuses the manifest. `lucidc check`
does the same and writes nothing.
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
// pre-release (`0.16.0-dev`, a build between two releases), which must be this one.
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

// What the command does with a project once it is validated: `lucidc build` publishes a
// generation (and `--check` compares the files of `out_dir`); `lucidc check` (v0.14) writes
// nothing.
#[derive(Clone, Copy, PartialEq)]
pub enum Command {
    Build,
    Check,
}
impl Command {
    fn name(self) -> &'static str {
        match self {
            Command::Build => "build",
            Command::Check => "check",
        }
    }
}

pub fn build(mut args: impl Iterator<Item = String>, command: Command) -> Result<(), Failure> {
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
            "--check" if command == Command::Check => {
                return Err(Stage::Cli.fail(
                    "`lucidc check` compares nothing: `lucidc build --check` compares the files \
                     of `out_dir` with the Clarity compiled now",
                ))
            }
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
            _ => {
                return Err(
                    Stage::Cli.fail(format!("unknown argument for {} `{arg}`", command.name()))
                )
            }
        }
    }
    if let Some(path) = compile_project(&manifest, epoch, &tool, deny, check, command)? {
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
// Clarity compiled (`None` when they are the same); `Command::Check` writes nothing and compares
// nothing (`None`).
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

fn compile_project(
    path: &Path,
    override_epoch: Option<String>,
    tool: &Path,
    deny: bool,
    check: bool,
    command: Command,
) -> Result<Option<PathBuf>, Failure> {
    let path = path
        .canonicalize()
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let root = path
        .parent()
        .ok_or_else(|| Stage::Project.fail("directory of the manifest not found"))?;
    let text = fs::read_to_string(&path)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let setup = setup(&path, &text, override_epoch, check)?;
    let pinned_here = setup.pinned;
    let out_dir = setup.out_dir.clone();
    let epoch = setup.epoch.clone();
    let deps = setup.deps.clone();
    let mut modules = crate::modules::Modules::default();
    let parsed = crate::gathered(read(&setup, &mut modules))?;
    let mut contracts = compile(
        parsed,
        &deps,
        setup.version,
        Stage::Project,
        &modules,
        usize::MAX,
    )?;
    let work = tempfile::tempdir().map_err(|e| Stage::Project.fail(e.to_string()))?;
    let (checked, lints) = validate::validate(
        tool,
        &epoch,
        &contracts,
        &deps,
        work.path(),
        Stage::Project,
        None,
    )
    .map_err(|f| crate::with_warnings(f, &contracts, &modules.warnings))?;
    crate::relay(&mut contracts, &lints);
    crate::record_for_oracle(&checked, &contracts).map_err(|e| Stage::Project.fail(e))?;
    crate::report_warnings(&contracts, &modules.warnings, deny || setup.deny_warnings)?;
    if command == Command::Check {
        return Ok(None);
    }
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

// The name of a generation, as `publish` makes it: `gen-` and 12 letters or digits.
fn is_generation(name: &str) -> bool {
    name.strip_prefix("gen-")
        .is_some_and(|s| s.len() == 12 && s.bytes().all(|c| c.is_ascii_alphanumeric()))
}

// The generation that `CURRENT` or `PREVIOUS` names, `None` without the file. Only a file in the
// format this command writes is read, and so replaced.
fn named_generation(pointer: &Path) -> Result<Option<String>, String> {
    let label = pointer.file_name().unwrap_or_default().to_string_lossy();
    match fs::symlink_metadata(pointer) {
        Ok(meta) if meta.is_file() => {
            let text =
                fs::read_to_string(pointer).map_err(|e| format!("{}: {e}", pointer.display()))?;
            match text.strip_suffix('\n').filter(|name| is_generation(name)) {
                Some(name) => Ok(Some(name.to_owned())),
                None => Err(format!(
                    "existing {label} file not recognized: {}",
                    pointer.display()
                )),
            }
        }
        Ok(_) => Err(format!(
            "{label} must be a regular file: {}",
            pointer.display()
        )),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", pointer.display())),
    }
}

// Writes `name` in `pointer` atomically: beside it, then moved over it.
fn point(destination: &Path, pointer: &Path, name: &str) -> Result<(), String> {
    let mut next = tempfile::NamedTempFile::new_in(destination).map_err(|e| e.to_string())?;
    writeln!(next, "{name}").map_err(|e| e.to_string())?;
    next.persist(pointer)
        .map_err(|e| format!("{}: {e}", pointer.display()))?;
    Ok(())
}

// Publishes a validated workspace as a new generation of `destination` (`build/<epoch>`), which
// `CURRENT` then names, and returns its Clarinet.toml. `PREVIOUS` names the generation that was
// active before; every other generation is removed (v0.14). Builds validate in parallel, but
// publish one at a time, under an exclusive lock on `destination/.lock` held from the creation of
// the generation to the removal of the older ones: no build removes a generation that another one
// is writing. The lock goes with the process, so a build that stops leaves no lock behind, and
// the folder it was writing is removed by the next build.
fn publish(checked: &Path, destination: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(destination).map_err(|e| format!("{}: {e}", destination.display()))?;
    let path = destination.join(".lock");
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    lock.lock()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let pointer = destination.join("CURRENT");
    let before = destination.join("PREVIOUS");
    let previous = named_generation(&pointer)?;
    named_generation(&before)?;
    let generation = tempfile::Builder::new()
        .prefix("gen-")
        .rand_bytes(12)
        .tempdir_in(destination)
        .map_err(|e| e.to_string())?;
    let dir = generation.path();
    copy_workspace(checked, dir)?;
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    match &previous {
        Some(previous) => point(destination, &before, previous)?,
        // Without an active generation, there is no previous one.
        None if before.exists() => {
            fs::remove_file(&before).map_err(|e| format!("{}: {e}", before.display()))?
        }
        None => {}
    }
    point(destination, &pointer, &name)?;
    let kept = generation.keep();
    prune(destination, &[Some(name), previous]);
    drop(lock);
    Ok(kept.join("Clarinet.toml"))
}

// Removes the generations of `destination` but those of `keep`: the folders that earlier builds
// published, and the folder of a build that stopped before publishing it. Only folders named as
// `publish` names them are removed, never a link; one that cannot be removed stays until a later
// build, as a temporary folder would.
fn prune(destination: &Path, keep: &[Option<String>]) {
    let Ok(entries) = fs::read_dir(destination) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let kept = keep.iter().flatten().any(|k| *k == name);
        // `file_type` does not follow a link.
        if is_generation(&name) && !kept && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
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
    // A validated workspace, as `validate` leaves it, for `publish`.
    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Clarinet.toml"), "[project]\n").unwrap();
        fs::create_dir_all(dir.path().join("contracts")).unwrap();
        fs::write(
            dir.path().join("contracts/a.clar"),
            "(define-constant A u1)\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("settings")).unwrap();
        fs::write(dir.path().join("settings/Devnet.toml"), "").unwrap();
        dir
    }
    // The generation of a path that `publish` returned.
    fn generation(manifest: &Path) -> String {
        let dir = manifest.parent().unwrap();
        dir.file_name().unwrap().to_string_lossy().into_owned()
    }
    fn read(destination: &Path, pointer: &str) -> String {
        fs::read_to_string(destination.join(pointer))
            .unwrap()
            .trim_end()
            .to_owned()
    }
    // The generations left in `destination`, sorted.
    fn generations(destination: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(destination)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| is_generation(n))
            .collect();
        out.sort();
        out
    }
    #[test]
    fn generation_names_are_those_publish_gives() {
        assert!(is_generation("gen-aZ09aZ09aZ09"));
        for other in [
            "gen-",
            "gen-aZ09aZ09aZ0",
            "gen-aZ09aZ09aZ09a",
            "gen-aZ09aZ09aZ0-",
            "x-aZ09aZ09aZ09",
            "CURRENT",
        ] {
            assert!(!is_generation(other), "{other}");
        }
    }
    #[test]
    fn a_build_keeps_the_active_generation_and_the_previous_one() {
        let checked = workspace();
        let build = tempfile::tempdir().unwrap();
        let destination = build.path().join("4.1");
        // What an earlier compiler left, and what is not a generation of `publish`.
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(destination.join("gen-older0000001/contracts")).unwrap();
        fs::create_dir_all(destination.join("gen-older0000002")).unwrap();
        fs::create_dir_all(destination.join("notes")).unwrap();
        fs::write(destination.join("gen-aplainfile12"), "").unwrap();
        std::os::unix::fs::symlink(outside.path(), destination.join("gen-alinktoadir1")).unwrap();
        fs::write(outside.path().join("kept"), "").unwrap();
        fs::write(destination.join("CURRENT"), "gen-older0000002\n").unwrap();
        let first = generation(&publish(checked.path(), &destination).unwrap());
        assert_eq!(read(&destination, "CURRENT"), first);
        assert_eq!(read(&destination, "PREVIOUS"), "gen-older0000002");
        let mut both = vec![
            "gen-alinktoadir1".to_owned(),
            "gen-aplainfile12".to_owned(),
            first.clone(),
            "gen-older0000002".to_owned(),
        ];
        both.sort();
        assert_eq!(generations(&destination), both);
        let second = generation(&publish(checked.path(), &destination).unwrap());
        let third = publish(checked.path(), &destination).unwrap();
        assert!(third.is_file());
        let third = generation(&third);
        assert_eq!(read(&destination, "CURRENT"), third);
        assert_eq!(read(&destination, "PREVIOUS"), second);
        let mut left = vec![
            "gen-alinktoadir1".to_owned(),
            "gen-aplainfile12".to_owned(),
            second,
            third,
        ];
        left.sort();
        assert_eq!(generations(&destination), left);
        // A link is never followed nor removed, nor a file, nor another folder.
        assert!(outside.path().join("kept").exists());
        assert!(destination.join("notes").is_dir());
    }
    #[test]
    fn pointers_in_another_format_are_refused() {
        let checked = workspace();
        let build = tempfile::tempdir().unwrap();
        let destination = build.path().join("4.1");
        fs::create_dir_all(destination.join("gen-older0000001")).unwrap();
        fs::write(destination.join("PREVIOUS"), "something else\n").unwrap();
        let refused = publish(checked.path(), &destination).unwrap_err();
        assert!(
            refused.starts_with("existing PREVIOUS file not recognized: "),
            "{refused}"
        );
        // Nothing was written or removed.
        assert_eq!(generations(&destination), ["gen-older0000001"]);
        assert!(!destination.join("CURRENT").exists());
        // Without an active generation, there is no previous one: PREVIOUS goes.
        fs::write(destination.join("PREVIOUS"), "gen-older0000001\n").unwrap();
        let only = generation(&publish(checked.path(), &destination).unwrap());
        assert!(!destination.join("PREVIOUS").exists());
        assert_eq!(generations(&destination), [only]);
    }
    #[test]
    fn concurrent_builds_publish_one_at_a_time() {
        let checked = workspace();
        let build = tempfile::tempdir().unwrap();
        let destination = build.path().join("4.1");
        for threads in [2, 6] {
            let published: Vec<String> = std::thread::scope(|scope| {
                let handles: Vec<_> = (0..threads)
                    .map(|_| scope.spawn(|| publish(checked.path(), &destination).unwrap()))
                    .collect();
                handles
                    .into_iter()
                    .map(|h| generation(&h.join().unwrap()))
                    .collect()
            });
            let (current, previous) = (
                read(&destination, "CURRENT"),
                read(&destination, "PREVIOUS"),
            );
            assert!(
                published.contains(&current)
                    && published.contains(&previous)
                    && current != previous
            );
            let mut kept = vec![current, previous];
            kept.sort();
            // Two builds at once: each finds its own generation, the active one or the previous one.
            assert_eq!(generations(&destination), kept);
            if threads == 2 {
                kept.sort();
                let mut both = published.clone();
                both.sort();
                assert_eq!(both, kept);
            }
        }
    }
    #[test]
    fn a_build_waits_for_the_one_that_publishes() {
        let checked = workspace();
        let build = tempfile::tempdir().unwrap();
        let destination = build.path().join("4.1");
        let first = generation(&publish(checked.path(), &destination).unwrap());
        // Another build holds the lock, as while it writes its generation: nothing is created or
        // removed until it lets it go.
        let held = fs::OpenOptions::new()
            .write(true)
            .open(destination.join(".lock"))
            .unwrap();
        held.lock().unwrap();
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| publish(checked.path(), &destination).unwrap());
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!waiting.is_finished());
            assert_eq!(generations(&destination), [first.as_str()]);
            held.unlock().unwrap();
            let second = generation(&waiting.join().unwrap());
            assert_eq!(read(&destination, "CURRENT"), second);
            assert_eq!(read(&destination, "PREVIOUS"), first);
        });
    }
}
