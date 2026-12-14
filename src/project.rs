use crate::diagnostics::Stage;
// The manifest and the setup of a build, moved to manifest.rs in v0.16 for the playground, which
// builds a project too.
pub use crate::manifest::{read, setup, VERSION};
use crate::{clarinet_tool, compile, validate, Diagnostic, Failure};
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
  --clarinet PATH  the Clarinet 4.3.0 binary; without it, the CLARINET variable, then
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

// The options of `lucidc build` and `lucidc check` on a project.
pub struct Options {
    pub manifest: PathBuf,
    pub epoch: Option<String>,
    pub tool: PathBuf,
    pub deny: bool,
    pub check: bool,
}
pub fn build(args: impl Iterator<Item = String>, command: Command) -> Result<(), Failure> {
    match options(args, command)? {
        Some(options) => run(options, command),
        None => Ok(()),
    }
}
// The options read from the command line; `None` when it asks for the help, printed.
pub fn options(
    mut args: impl Iterator<Item = String>,
    command: Command,
) -> Result<Option<Options>, Failure> {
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
                return Ok(None);
            }
            _ => {
                return Err(
                    Stage::Cli.fail(format!("unknown argument for {} `{arg}`", command.name()))
                )
            }
        }
    }
    Ok(Some(Options {
        manifest,
        epoch,
        tool,
        deny,
        check,
    }))
}
pub fn run(options: Options, command: Command) -> Result<(), Failure> {
    let Options {
        manifest,
        epoch,
        tool,
        deny,
        check,
    } = options;
    if let Some(path) = compile_project(&manifest, epoch, &tool, deny, check, command)? {
        println!("{}", path.display());
    }
    Ok(())
}

// `lucidc check --fix` on a project (v0.23, step 23e): the stages of Lucid, Clarinet apart, run
// again after each round of edits (fix.rs). Only the Lucid sources of the project are edited:
// in the folder of the manifest, out of deps/, never the source of a contract deployed at an id.
pub fn fix(options: &Options) -> Result<crate::fix::Fixed, Failure> {
    let opened = || -> Option<(PathBuf, crate::manifest::Setup)> {
        let path = options.manifest.canonicalize().ok()?;
        let text = fs::read_to_string(&path).ok()?;
        let setup = setup(&path, &text, options.epoch.clone(), false).ok()?;
        Some((path, setup))
    };
    // The check reports what keeps the project from being read.
    let Some((path, setup)) = opened() else {
        return Ok(crate::fix::Fixed::default());
    };
    let root = path.parent().expect("a folder").to_owned();
    let deps = root.join("deps");
    let at_ids: Vec<PathBuf> = (setup.contracts.iter())
        .filter(|(name, _)| crate::names::contract_id(name))
        .filter_map(|(_, source)| source.canonicalize().ok())
        .collect();
    let editable = |file: &Path| {
        file.canonicalize().is_ok_and(|f| {
            f.starts_with(&root)
                && !f.starts_with(&deps)
                && f.extension().is_some_and(|e| e == "luc")
                && !at_ids.contains(&f)
        })
    };
    let stages = || {
        let mut modules = crate::modules::Modules::default();
        let parsed = crate::gathered(read(&setup, &mut modules))?;
        compile(
            parsed,
            &setup.deps,
            setup.version,
            Some(&setup),
            &modules,
            usize::MAX,
        )
        .map(|_| ())
    };
    crate::fix::fix(stages, editable)
}

// The Lucid sources of the contracts of a project, for `lucidc fmt`, relative to the folder of
// the current directory as the manifest path is. The manifest is read as for a build, its pin
// included: another version of the compiler may format otherwise.
pub fn sources(path: &Path) -> Result<Vec<PathBuf>, Failure> {
    let text = fs::read_to_string(path)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let manifest = crate::manifest::checked(path, &text, true)?;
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
// A project compiled and validated by Clarinet in `work`, its warnings reported: what `lucidc
// build`, `lucidc check` and `lucidc test` (v0.20) start from.
pub struct Validated {
    pub path: PathBuf,
    pub setup: crate::manifest::Setup,
    pub contracts: Vec<crate::Contract>,
    // The Clarinet workspace that Clarinet validated, in `work`.
    pub checked: PathBuf,
    pub inputs: Vec<PathBuf>,
}
pub fn validated(
    path: &Path,
    override_epoch: Option<String>,
    tool: &Path,
    deny: bool,
    check: bool,
    work: &Path,
) -> Result<Validated, Failure> {
    let path = path
        .canonicalize()
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let text = fs::read_to_string(&path)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let setup = setup(&path, &text, override_epoch, check)?;
    let deps = setup.deps.clone();
    let mut modules = crate::modules::Modules::default();
    let parsed = crate::gathered(read(&setup, &mut modules))?;
    let mut contracts = compile(
        parsed,
        &deps,
        setup.version,
        Some(&setup),
        &modules,
        usize::MAX,
    )?;
    let (checked, lints) = validate::validate(
        tool,
        &setup.epoch,
        &contracts,
        &deps,
        &setup.heights,
        work,
        Stage::Project,
        None,
    )
    .map_err(|f| crate::with_warnings(f, &contracts, &modules.warnings))?;
    crate::relay(&mut contracts, &lints);
    crate::record_for_oracle(&checked, &contracts).map_err(|e| Stage::Project.fail(e))?;
    crate::report_warnings(&contracts, &modules.warnings, deny || setup.deny_warnings)?;
    let inputs = modules.inputs().cloned().collect();
    Ok(Validated {
        path,
        setup,
        contracts,
        checked,
        inputs,
    })
}

fn compile_project(
    path: &Path,
    override_epoch: Option<String>,
    tool: &Path,
    deny: bool,
    check: bool,
    command: Command,
) -> Result<Option<PathBuf>, Failure> {
    let work = tempfile::tempdir().map_err(|e| Stage::Project.fail(e.to_string()))?;
    let Validated {
        path,
        setup,
        contracts,
        checked,
        inputs,
    } = validated(path, override_epoch, tool, deny, check, work.path())?;
    let root = path
        .parent()
        .ok_or_else(|| Stage::Project.fail("directory of the manifest not found"))?;
    let pinned_here = setup.pinned;
    let out_dir = setup.out_dir.clone();
    let epoch = setup.epoch.clone();
    let deps = setup.deps.clone();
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
        .chain(inputs)
        .chain(setup.tests.iter().flatten().map(|(p, _)| p.clone()))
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

fn copy_directory(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        validate::copy_file(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

// What a validated Clarinet workspace needs to be opened again elsewhere, and the simnet plan of
// its check (v0.18), which `clarinet console -d` deploys.
pub fn copy_workspace(checked: &Path, dir: &Path) -> Result<(), String> {
    validate::copy_file(&checked.join("Clarinet.toml"), &dir.join("Clarinet.toml"))?;
    copy_directory(&checked.join("contracts"), &dir.join("contracts"))?;
    fs::create_dir(dir.join("settings")).map_err(|e| e.to_string())?;
    validate::copy_file(
        &checked.join("settings/Devnet.toml"),
        &dir.join("settings/Devnet.toml"),
    )?;
    let plan = checked.join("deployments");
    if plan.is_dir() {
        copy_directory(&plan, &dir.join("deployments"))?;
    }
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
    // With a symbolic link among the generations: Unix only.
    #[cfg(unix)]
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
