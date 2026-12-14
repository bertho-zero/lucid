// `lucidc import ADDRESS.name | FILE.clar` (v0.17, step 17e): a Clarity contract written as a Lucid
// project. What the Lucid is, the core decides (import.rs); what the project holds, its check and
// its report, import/project.rs, which the playground shares (step 17g). Here are the options, the
// network, through deps.rs as `lucidc deps add` fetches, the folder written and the report printed.
// Everything is decided before anything is written: a refusal, an error of the network, a project
// that does not compile, an interface that differs or a project that Clarinet refuses (step 23d)
// leave the disk as it was.
use super::project::{self, Original};
use super::Imported;
use crate::analysis::Sources;
use crate::diagnostics::{Diagnostic, Format, Stage};
use crate::{deps, fetch, names, Failure};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub const HELP: &str = "Usage: lucidc import ADDRESS.name [--api URL] [OPTIONS]
       lucidc import FILE.clar [--interface FILE.json] [--clarity-version N] [--name NAME]
                     [--dep NAME=FILE.clar]… [OPTIONS]
       lucidc import ADDRESS.name…|FILE.clar --into lucid.json [OPTIONS]

Writes a Lucid project from a Clarity contract: a deployed one, ADDRESS.name, fetched from a
Stacks node with the contracts that it names, as `lucidc deps add` fetches them; or a file,
FILE.clar. The project is what `lucidc new` and `lucidc deps add` write: lucid.json, pinned
to this compiler, with `\"out_dir\": \"contracts\"`; the contract in src/, laid out by
`lucidc fmt`; the contracts that it names in deps/, with their interfaces; and a .gitignore.
The first line of the contract says where it comes from, `// Imported from ADDRESS.name.` or
`// Imported from FILE.clar.`; each definition kept in a `clarity { }` block, form of
Clarity 1 to 3 migrated and constant renamed beyond each `-` written `_` has a comment at its
line, which says why.

Every version of Clarity is read, and the Lucid compiles to Clarity 7. What has no exact
form in Clarity 7 refuses the import, at its line: `at-block`, `get-block-info?` of
Clarity 1 and 2, `with-stacking`, a name that Clarity 7 reserves, and what Clarity 7
refuses of the Clarity that the original's version admitted. A definition that Lucid
cannot write is kept whole in a `clarity { }` block. The published names are kept; the
constants take the spelling of Lucid, ERR_NOT_FOUND for err-not-found, unless --keep-names.

The project is then compiled, Clarinet apart, and the interface that the type checker gives
of the contract is compared with the original's: the node's, or the one of --interface
(without it, none is compared). A difference refuses the import, unless --allow-abi-change.
Where it finds Clarinet 4.3.0, as `lucidc build` finds it, Clarinet then checks the project
as the build does. When the errors that it finds are all in the Lucid written, they refuse
the import, each at the line of the original when it stands in a `clarity` block that keeps
the lines of the original, at the line of the Lucid otherwise. Its lints, its errors elsewhere,
in another contract or a dependency, and a deployment that the chain of its check stops
refuse nothing: `lucidc build` reports them. A refused import writes nothing. In the folder
written, `lucidc build` compiles the project and has Clarinet validate it.

In a deployed contract, `.name`, a contract of its deployer, is written 'ADDRESS.name, which
names the same contract, and fetched as a dependency. In a file, `.name` stays a contract of
the project's deployer: each contract that the file calls, but those that the compiler
knows, must be given with --dep.

--into converts the contract into the project of that manifest instead: its Lucid in the
contracts of the manifest, in place of the Clarity that it converts, whose files are
removed. A deployed contract keeps its id, which names it in the manifest, and its Lucid
goes in deps/, beside the other contracts that the project calls: the build deploys it at
that id in Clarinet's simnet, so that every contract that names it is unchanged; on chain,
only the owner of the address can deploy it there, and `lucidc own` makes a copy of it the
project's own. Its interface stays in deps/ADDRESS.name.json, which no entry lists, to compare the
Lucid's with. A file keeps the name that the manifest gives it, or its file name, its Lucid
in src/. The project gives what a file calls, its version and its interface beside it,
FILE.json, unless given. The contracts that the Lucid names and the project lacks are added
as `lucidc deps add` adds them. The project must compile, and the import is refused as
above. A contract that a Clarity dependency deployed before epoch 4.1 uses is refused until
that dependency is converted. Given several ids, --into converts them together, each after
the dependencies that use it, each into the project that the one before it left: all of
them, or nothing is written.

Options:
  --out DIR              the folder to write, which must not exist (default: the name of the
                         contract)
  --into lucid.json      the project to convert the contract, or several deployed ones, into,
                         in place of --out
  --keep-names           the constants keep their Clarity names, through @name
  --allow-abi-change     write the project even when its interface differs from the
                         original's, the differences listed in the output
  --clarinet PATH        the Clarinet 4.3.0 binary that checks the project; without it, the
                         CLARINET variable, then clarinet in the PATH, when one is Clarinet
                         4.3.0
  --api URL              for ADDRESS.name, the node: https://… (default:
                         https://api.hiro.so for an SP or SM address,
                         https://api.testnet.hiro.so for ST or SN), or file://… for a copy
                         of its answers on disk
  --interface FILE.json  the interface of FILE.clar, as Clarinet writes it: the return types
                         of its functions, and the interface compared
  --clarity-version N    the Clarity version of FILE.clar, 1 to 7 (default: the one of
                         --interface)
  --name NAME            the deployment name of FILE.clar (default: its file name)
  --dep NAME=FILE.clar   a contract that FILE.clar names, NAME being a local name or
                         ADDRESS.name; a FILE.json beside it gives its interface, or its
                         epoch and Clarity version. Can be repeated
  --message-format FORMAT
                         human (the default), or json: what was written as one JSON
                         object on standard output, an error as the JSON diagnostics of
                         every command
  -h, --help             print this help";

// The options of the command line.
#[derive(Default)]
struct Options {
    // The contract, or with --into, deployed contracts converted together.
    inputs: Vec<String>,
    out: Option<PathBuf>,
    into: Option<PathBuf>,
    keep_names: bool,
    allow_abi_change: bool,
    api: Option<String>,
    interface: Option<PathBuf>,
    version: Option<u8>,
    name: Option<String>,
    deps: Vec<(String, PathBuf)>,
    // --clarinet; then, once the options are read, the Clarinet that checks the project, if any.
    clarinet: Option<PathBuf>,
    format: Format,
}

pub fn run(args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let Some(mut options) = parse(args)? else {
        println!("{HELP}");
        return Ok(());
    };
    // An id given twice is converted once, as `lucidc own` makes it yours once.
    let mut inputs: Vec<String> = vec![];
    for input in options.inputs.drain(..) {
        if !inputs.contains(&input) {
            inputs.push(input);
        }
    }
    options.inputs = inputs;
    let cli = |message: String| Stage::Cli.fail(message);
    let input = options.inputs.first().cloned().ok_or_else(|| {
        cli(
            "`lucidc import` takes the id of a deployed contract, ADDRESS.name, or a Clarity \
             file, FILE.clar"
                .into(),
        )
    })?;
    if options.inputs.len() > 1 {
        if options.into.is_none() {
            return Err(cli(format!(
                "`lucidc import` writes one contract into a new project; --into lucid.json \
                 converts several deployed contracts into a project: `{}` is one too many",
                options.inputs[1]
            )));
        }
        if let Some(file) =
            (options.inputs.iter()).find(|i| !names::contract_id(i) || Path::new(i).exists())
        {
            return Err(cli(format!(
                "--into converts one Clarity file, or deployed contracts by their ids, \
                 ADDRESS.name: `{file}` is not an id"
            )));
        }
    }
    let deployed = names::contract_id(&input) && !Path::new(&input).exists();
    // The options of the other form, refused before anything is read or asked.
    let other = if deployed {
        [
            ("--interface", options.interface.is_some()),
            ("--clarity-version", options.version.is_some()),
            ("--name", options.name.is_some()),
            ("--dep", !options.deps.is_empty()),
        ]
        .into_iter()
        .find(|(_, given)| *given)
        .map(|(option, _)| {
            format!(
                "{option} is for a Clarity file: the node gives the source of `{input}`, its \
                 interface, its version and the contracts that it names"
            )
        })
    } else {
        options
            .api
            .as_ref()
            .map(|_| format!("--api is for a deployed contract, ADDRESS.name; `{input}` is a file"))
    };
    if let Some(message) = other {
        return Err(cli(message));
    }
    if let Some(api) = &options.api {
        if !api.starts_with("https://") && !api.starts_with("file://") {
            return Err(cli(format!(
                "--api takes the URL of a node, https://…, not `{api}`"
            )));
        }
    }
    // The Clarinet that checks the project, refused before anything is read or asked.
    options.clarinet = clarinet(&options)?;
    if let Some(into) = options.into.clone() {
        if options.inputs.len() > 1 {
            return run_into_all(&into, &options);
        }
        return run_into(&input, deployed, &into, &options);
    }
    // The folder, refused before any request when it exists.
    let name = if deployed {
        input.split_once('.').expect("an id").1.to_owned()
    } else {
        project::file_name(&input, options.name.as_deref())
    };
    let out = options.out.clone().unwrap_or_else(|| PathBuf::from(&name));
    if out.exists() {
        return Err(cli(format!(
            "{}: the folder exists; `lucidc import` writes a new one, which --out names",
            out.display()
        )));
    }
    let original = if deployed {
        from_node(&input, options.api.as_deref())?
    } else {
        from_file(&input, &name, &options)?
    };
    let decided = project::project(
        &original,
        options.keep_names,
        options.allow_abi_change,
        &out,
    )?;
    if let Some(tool) = &options.clarinet {
        let mut sources = Sources::default();
        for (path, bytes) in &decided.files {
            sources.open(&out.join(path), String::from_utf8_lossy(bytes));
        }
        let note = format!(
            "Clarinet refuses the project imported, and nothing is written in {}",
            out.display()
        );
        let text = String::from_utf8_lossy(&decided.files[0].1);
        let converted = [(&original, &decided.imported)];
        checked(
            tool,
            &out.join("lucid.json"),
            &text,
            sources,
            &converted,
            note,
        )?;
    }
    write(&out, &decided.files)?;
    let paths: Vec<&str> = decided
        .files
        .iter()
        .map(|(path, _)| path.as_str())
        .collect();
    match options.format {
        Format::Json => println!(
            "{}",
            project::json_report(&original, &decided, Some(&out), paths.into())
        ),
        Format::Human => print!("{}", human_report(&original, &decided, &out)),
    }
    Ok(())
}

// The options, or `None` for the help.
fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<Options>, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| cli(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "--out" => options.out = Some(value()?.into()),
            "--into" => options.into = Some(value()?.into()),
            "--keep-names" => options.keep_names = true,
            "--allow-abi-change" => options.allow_abi_change = true,
            "--api" => options.api = Some(value()?),
            "--interface" => options.interface = Some(value()?.into()),
            "--clarity-version" => {
                let v = value()?;
                options.version = Some(
                    v.parse::<u8>()
                        .ok()
                        .filter(|n| (1..=7).contains(n))
                        .ok_or_else(|| cli(format!("--clarity-version takes 1 to 7, not `{v}`")))?,
                );
            }
            "--name" => options.name = Some(value()?),
            "--clarinet" => options.clarinet = Some(value()?.into()),
            "--dep" => {
                let v = value()?;
                let (name, path) = v.split_once('=').ok_or_else(|| {
                    cli(format!(
                        "--dep {v}: expected NAME=FILE.clar, the name first"
                    ))
                })?;
                options.deps.push((name.to_owned(), path.into()));
            }
            // Read before the other arguments too (lib.rs, `message_format`).
            "--message-format" => options.format = Format::parse(&value()?).map_err(cli)?,
            "-h" | "--help" => return Ok(None),
            _ if !arg.starts_with('-') => options.inputs.push(arg),
            _ => return Err(cli(format!("unknown argument for import `{arg}`"))),
        }
    }
    Ok(Some(options))
}

// A deployed contract, fetched with the contracts that it names as `lucidc deps add` fetches
// them (project.rs, `Original::fetched`).
fn from_node(id: &str, api: Option<&str>) -> Result<Original, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let mut adding = fetch::Add::import(id).map_err(cli)?;
    while let Some((next, _)) = adding.next().cloned() {
        let (base, served, body) = deps::ask(&next, api).map_err(cli)?;
        adding.take(&base, served, body.as_deref()).map_err(cli)?;
    }
    Original::fetched(id, api, &adding).map_err(cli)
}

// A Clarity file, its interface and its version, and the contracts given with `--dep`, read from
// the disk (project.rs, `Original::file`).
fn from_file(path: &str, name: &str, options: &Options) -> Result<Original, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let read =
        |file: &Path| fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
    let source = read(Path::new(path)).map_err(cli)?;
    let interface = interface_of(options)?;
    let deps: Vec<(String, String)> = (options.deps.iter())
        .map(|(name, file)| (name.clone(), file.display().to_string()))
        .collect();
    let beside = |file: &Path| fs::read(file).ok();
    let file = project::File {
        path: path.to_owned(),
        name: name.to_owned(),
        source,
        version: options.version,
        interface,
    };
    Original::file(file, &deps, vec![], &read, &beside).map_err(cli)
}
// The interface of --interface, read.
fn interface_of(options: &Options) -> Result<Option<Value>, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let Some(file) = &options.interface else {
        return Ok(None);
    };
    let text = fs::read_to_string(file).map_err(|e| cli(format!("{}: {e}", file.display())))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| cli(format!("{}: {e}", file.display())))?;
    project::interface_given(value, &file.display().to_string())
        .map(Some)
        .map_err(cli)
}

// The project of `--into`, its manifest read, the options of a new project refused.
fn target_of(into: &Path, options: &Options) -> Result<project::Target, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    if options.out.is_some() {
        return Err(cli(
            "--out writes a new project; --into converts into one: give one of them".into(),
        ));
    }
    if !options.deps.is_empty() {
        return Err(cli("--dep is for a new project: with --into, the project gives the contracts that the file calls".into()));
    }
    let manifest = into
        .canonicalize()
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", into.display())))?;
    let text = fs::read_to_string(&manifest)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", manifest.display())))?;
    Ok(project::Target {
        manifest,
        shown: into.display().to_string(),
        text,
        sources: crate::analysis::Sources::default(),
    })
}

// `--into` given several ids (step 23b): the contracts converted together, as the playground's
// *Convert all to Lucid* converts them (project.rs, `into_all`): each id checked, then each
// fetched, then all converted in their order, each into the project that the one before it
// left; written only once all are.
fn run_into_all(into: &Path, options: &Options) -> Result<(), Failure> {
    let target = target_of(into, options)?;
    for id in &options.inputs {
        project::convertible(&target, id)?;
    }
    let mut originals = vec![];
    for id in &options.inputs {
        originals.push(from_node(id, options.api.as_deref())?);
    }
    let converted = project::into_all(
        &target,
        originals,
        options.keep_names,
        options.allow_abi_change,
    )?;
    if let Some(tool) = &options.clarinet {
        let each: Vec<(&Original, &Imported)> = (converted.each.iter())
            .map(|(original, decided)| (original, &decided.imported))
            .collect();
        let shown: Vec<&str> = each.iter().map(|(o, _)| o.shown.as_str()).collect();
        into_checked(
            tool,
            &target,
            &converted.files,
            &converted.removed,
            &each,
            &shown,
        )?;
    }
    write_into(target.root(), &converted.files, &converted.removed)?;
    let paths = |files: &[(String, Vec<u8>)]| -> Vec<String> {
        files.iter().map(|(path, _)| path.clone()).collect()
    };
    match options.format {
        Format::Json => {
            let imports: Vec<Value> = (converted.each.iter())
                .map(|(original, decided)| {
                    let mut report =
                        project::json_report(original, decided, None, paths(&decided.files).into());
                    for key in ["schema", "type", "compiler"] {
                        report.as_object_mut().expect("an object").remove(key);
                    }
                    report
                })
                .collect();
            let report = serde_json::json!({
                "schema": 1,
                "type": "import",
                "compiler": crate::manifest::VERSION,
                "into": into.display().to_string(),
                "files": paths(&converted.files),
                "removed": converted.removed,
                "imports": imports,
            });
            println!("{report}");
        }
        Format::Human => {
            let mut text = String::new();
            for (original, decided) in &converted.each {
                text.push_str(&human_into(original, decided, into));
            }
            let ids: Vec<&str> = (converted.each.iter())
                .filter_map(|(original, _)| original.id.as_deref())
                .collect();
            text.push_str(&built_at(&ids));
            print!("{text}");
        }
    }
    Ok(())
}

// The Clarinet that checks the project before anything is written (step 23d): the one of
// --clarinet, which must be Clarinet 4.3.0; otherwise Clarinet 4.3.0 where `lucidc build` finds
// it, the CLARINET variable, then clarinet in the PATH; or none, and the import is what it is
// without Clarinet. None in the unit tests, which give --clarinet, so that they do not depend on
// the machine.
fn clarinet(options: &Options) -> Result<Option<PathBuf>, Failure> {
    if let Some(tool) = &options.clarinet {
        if !crate::clarinet_found(tool) {
            return Err(Stage::Clarinet.fail(format!(
                "--clarinet {}: not Clarinet 4.3.0, which checks the project before the import \
                 writes it",
                tool.display()
            )));
        }
        return Ok(Some(tool.clone()));
    }
    let tool = crate::clarinet_tool();
    Ok((!cfg!(test) && crate::clarinet_found(&tool)).then_some(tool))
}

// Clarinet's check of a conversion into the project `target`: its files, `files`, by their path
// from the folder of the manifest, the manifest first, read in place of the disk, and `removed`
// missing.
fn into_checked(
    tool: &Path,
    target: &project::Target,
    files: &[(String, Vec<u8>)],
    removed: &[String],
    converted: &[(&Original, &Imported)],
    shown: &[&str],
) -> Result<(), Failure> {
    let root = target.root();
    let mut sources = target.sources.clone();
    for (path, bytes) in files {
        sources.open(&root.join(path), String::from_utf8_lossy(bytes));
    }
    for path in removed {
        sources.remove(&root.join(path));
    }
    let names = match shown {
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
        [] => String::new(),
    };
    let note = format!(
        "Clarinet refuses the project with the Lucid of {names}, and nothing is converted into {}",
        target.shown
    );
    let text = String::from_utf8_lossy(&files[0].1);
    checked(tool, &target.manifest, &text, sources, converted, note)
}

// The project decided, its manifest `manifest` whose text is `text`, its files read through
// `sources`, checked by Clarinet as `lucidc build` checks it, in a temporary folder (step 23d).
// The errors that Clarinet finds in the Lucid of the contracts `converted` refuse the import, when
// they are all that it finds: each at its line of the original when it stands in a `clarity`
// block that keeps the original's lines, a refusal of the import as those of its core are, or
// Clarinet's at its line of the Lucid otherwise; then `note`. What
// else Clarinet reports is the build's, which reports it, and the import is then written as
// without Clarinet: its lints, an error of another contract or of a dependency, and a deployment
// that the chain of the check stops, which the code at deployment of the original does as well
// when another address deploys it.
fn checked(
    tool: &Path,
    manifest: &Path,
    text: &str,
    sources: Sources,
    converted: &[(&Original, &Imported)],
    note: String,
) -> Result<(), Failure> {
    let fail = |e: String| Stage::Clarinet.fail(e);
    let (setup, contracts) = project::compiled_with_setup(manifest, text, sources.clone(), &note)?;
    let work = tempfile::tempdir().map_err(|e| fail(e.to_string()))?;
    // The Clarity dependencies, and the `.json` beside each one, written where the check reads
    // them from the disk.
    let mut deps = vec![];
    for (i, (id, path)) in setup.deps.iter().enumerate() {
        let folder = work.path().join("deps").join(i.to_string());
        fs::create_dir_all(&folder).map_err(|e| fail(e.to_string()))?;
        let copy = folder.join(path.file_name().unwrap_or(std::ffi::OsStr::new(id)));
        for (from, to) in [(path.clone(), copy.clone())]
            .into_iter()
            .chain([(path.with_extension("json"), copy.with_extension("json"))])
        {
            if let Ok(text) = sources.read(&from) {
                fs::write(&to, text).map_err(|e| fail(format!("{}: {e}", to.display())))?;
            }
        }
        deps.push((id.clone(), copy));
    }
    let check = work.path().join("check");
    fs::create_dir(&check).map_err(|e| fail(e.to_string()))?;
    let found = crate::validate::validate(
        tool,
        &setup.epoch,
        &contracts,
        &deps,
        &setup.heights,
        &check,
        Stage::Project,
        None,
    );
    let Err(Failure(found)) = found else {
        return Ok(());
    };
    let generated = format!("{}: ", crate::clarinet::kind(false));
    let lucid = |name: &str| contracts.iter().find(|c| c.name == name).map(|c| &c.path);
    let mut refusals: Vec<Diagnostic> = vec![];
    for d in found {
        // An error of Clarinet in a contract converted, found by reading it: the import's.
        let converted = (d.location.as_ref())
            .filter(|_| d.origin == Stage::Clarinet && !crate::clarinet::at_deployment(&d.message))
            .and_then(|location| {
                let found = (converted.iter())
                    .find(|(original, _)| lucid(&original.name) == Some(&location.file))?;
                Some((found, location.start.line))
            });
        // Any other failure, and the check is the build's: a contract that does not deploy
        // there, a dependency given without its version for instance, leaves those that use it
        // unresolved.
        let Some(((original, imported), at)) = converted else {
            return Ok(());
        };
        let d = match imported.original_line(at) {
            Some(line) => {
                let said = d.message.strip_prefix(&generated).unwrap_or(&d.message);
                project::at_line(
                    original,
                    line,
                    format!(
                        "the import is refused: Clarinet refuses this Clarity in Clarity 7: {said}"
                    ),
                )
            }
            None => d,
        };
        if !refusals.contains(&d) {
            refusals.push(d);
        }
    }
    if refusals.is_empty() {
        return Ok(());
    }
    refusals.push(Diagnostic::error(Stage::Import, note));
    Err(Failure(refusals))
}

// Each file, the manifest last, then the files that the Lucid replaces removed.
fn write_into(root: &Path, files: &[(String, Vec<u8>)], removed: &[String]) -> Result<(), Failure> {
    let fail = |path: &Path, e: std::io::Error| Stage::Cli.fail(format!("{}: {e}", path.display()));
    for (path, bytes) in files.iter().skip(1).chain(files.first()) {
        let file = root.join(path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(|e| fail(parent, e))?;
        }
        fs::write(&file, bytes).map_err(|e| fail(&file, e))?;
    }
    for path in removed {
        let file = root.join(path);
        fs::remove_file(&file).map_err(|e| fail(&file, e))?;
    }
    Ok(())
}

// What `lucidc build` does with the contracts converted at their ids, `ids`, and who deploys
// them there on chain; for a file, that it compiles the project.
fn built_at(ids: &[&str]) -> String {
    let mut addresses: Vec<&str> = vec![];
    for id in ids {
        let (address, _) = id.split_once('.').expect("an id");
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    match (ids, addresses.as_slice()) {
        ([], _) => "`lucidc build` compiles the project and has Clarinet validate it.\n".into(),
        ([id], [address]) => format!(
            "`lucidc build` deploys it at {id} in Clarinet's simnet, in place of the original: \
             the contracts that name it are unchanged. On chain, only the owner of {address} can \
             deploy a contract there.\n"
        ),
        (_, [address]) => format!(
            "`lucidc build` deploys each at its id in Clarinet's simnet, in place of the \
             original: the contracts that name them are unchanged. On chain, only the owner of \
             {address} can deploy a contract there.\n"
        ),
        _ => "`lucidc build` deploys each at its id in Clarinet's simnet, in place of the \
              original: the contracts that name them are unchanged. On chain, only the owner of \
              an address can deploy a contract there.\n"
            .into(),
    }
}
// `--into lucid.json` (step 17j): the contract converted into that project, as the page's *Convert
// in this project* converts it (project.rs, `into`): decided, then written, the files that the
// Lucid replaces removed.
fn run_into(input: &str, deployed: bool, into: &Path, options: &Options) -> Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let target = target_of(into, options)?;
    let root = target.root().to_owned();
    let converting = if deployed {
        project::Converting::Deployed(Box::new(from_node(input, options.api.as_deref())?))
    } else {
        let source = fs::read_to_string(input).map_err(|e| cli(format!("{input}: {e}")))?;
        // Its path from the folder of the manifest, when it is in it.
        let within = Path::new(input)
            .canonicalize()
            .ok()
            .and_then(|p| p.strip_prefix(&root).ok().map(Path::to_owned))
            .map(|p| {
                p.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            });
        let file = project::File {
            path: input.to_owned(),
            name: project::file_name(input, options.name.as_deref()),
            source,
            version: options.version,
            interface: interface_of(options)?,
        };
        project::Converting::File {
            file,
            within,
            named: options.name.is_some(),
        }
    };
    let (original, decided) = project::into(
        &target,
        converting,
        options.keep_names,
        options.allow_abi_change,
    )?;
    if let Some(tool) = &options.clarinet {
        let removed = decided.removed.as_deref().unwrap_or_default();
        let converted = [(&original, &decided.imported)];
        let shown = [original.shown.as_str()];
        into_checked(tool, &target, &decided.files, removed, &converted, &shown)?;
    }
    write_into(
        &root,
        &decided.files,
        decided.removed.as_deref().unwrap_or_default(),
    )?;
    let paths: Vec<&str> = decided
        .files
        .iter()
        .map(|(path, _)| path.as_str())
        .collect();
    match options.format {
        Format::Json => {
            let mut report = project::json_report(&original, &decided, None, paths.into());
            report["into"] = into.display().to_string().into();
            println!("{report}");
        }
        Format::Human => {
            let ids: Vec<&str> = original.id.as_deref().into_iter().collect();
            print!(
                "{}{}",
                human_into(&original, &decided, into),
                built_at(&ids)
            );
        }
    }
    Ok(())
}

// What a conversion into a project did, but what the build then does (`built_at`).
fn human_into(original: &Original, decided: &project::Project, into: &Path) -> String {
    use project::plural;
    let (imported, lucid) = (&decided.imported, &decided.lucid);
    let c = project::counts(imported);
    let mut what = vec![
        plural(c.lucid, "definition in Lucid", "definitions in Lucid"),
        format!("{} in `clarity` blocks", c.clarity),
    ];
    if c.deployment > 0 {
        what.push(format!(
            "{} run at deployment in blocks",
            plural(c.deployment, "form", "forms")
        ));
    }
    if c.init > 0 {
        what.push(format!(
            "{} run at deployment in `init`",
            plural(c.init, "form", "forms")
        ));
    }
    what.push(plural(c.migrations, "migration", "migrations"));
    let name = &original.name;
    let removed = decided.removed.as_deref().unwrap_or_default();
    let at = if original.id.is_some() {
        " at its id"
    } else {
        ""
    };
    let mut text = format!(
        "{}: {}, converted into the project{at}\n  {}: `{name}` among the contracts, written in \
         Lucid\n  {lucid}: {}\n",
        into.display(),
        project::origin(original),
        decided.files[0].0,
        what.join(", ")
    );
    for line in &original.lines {
        text.push_str(&format!("  {line}\n"));
    }
    if !removed.is_empty() {
        let whence = if original.id.is_some() {
            "the original stays on chain"
        } else {
            "the Lucid replaces it"
        };
        text.push_str(&format!("  removed: {}; {whence}\n", removed.join(", ")));
    }
    if let Some(id) = &original.id {
        text.push_str(&format!(
            "  deps/{id}.json: the interface of the original, kept to compare with; no dependency\n"
        ));
    }
    match decided.differences.as_deref() {
        None => text.push_str(&format!(
            "The interface is not compared: no interface of {} is given (--interface).\n",
            original.shown
        )),
        Some([]) => text.push_str(&format!(
            "The type checker gives {lucid} the interface of {}.\n",
            original.shown
        )),
        Some(found) => {
            text.push_str(&format!(
                "The interface of {lucid} is not that of {}, written as --allow-abi-change \
                 lets it:\n",
                original.shown
            ));
            for d in found {
                text.push_str(&format!("  {d}\n"));
            }
        }
    }
    text
}

// Each file, in a folder that did not exist; on a failure, the folder created is removed, so that
// a refused import leaves nothing.
fn write(out: &Path, files: &[(String, Vec<u8>)]) -> Result<(), Failure> {
    let fail = |path: &Path, e: std::io::Error| Stage::Cli.fail(format!("{}: {e}", path.display()));
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| fail(parent, e))?;
    }
    fs::create_dir(out).map_err(|e| fail(out, e))?;
    let all = || -> Result<(), Failure> {
        for (path, bytes) in files {
            let file = out.join(path);
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent).map_err(|e| fail(parent, e))?;
            }
            fs::write(&file, bytes).map_err(|e| fail(&file, e))?;
        }
        Ok(())
    };
    all().inspect_err(|_| {
        let _ = fs::remove_dir_all(out);
    })
}

// What was written, the counts, the check, and what to run next.
fn human_report(original: &Original, decided: &project::Project, out: &Path) -> String {
    use project::plural;
    let (imported, lucid) = (&decided.imported, &decided.lucid);
    let differences = decided.differences.as_deref();
    let c = project::counts(imported);
    let mut what = vec![
        plural(c.lucid, "definition in Lucid", "definitions in Lucid"),
        format!("{} in `clarity` blocks", c.clarity),
    ];
    if c.deployment > 0 {
        what.push(format!(
            "{} run at deployment in blocks",
            plural(c.deployment, "form", "forms")
        ));
    }
    if c.init > 0 {
        what.push(format!(
            "{} run at deployment in `init`",
            plural(c.init, "form", "forms")
        ));
    }
    what.push(plural(c.migrations, "migration", "migrations"));
    let mut text = format!(
        "{}: imported {}\n  lucid.json\n  {lucid}: {}\n",
        out.display(),
        project::origin(original),
        what.join(", ")
    );
    // The principals of the original's deployer, kept (step 22d).
    let addressed = project::addressed(imported);
    if !addressed.is_empty() {
        text.push_str(&format!(
            "  {lucid}: the address of the original's deployer, at {}: a copy deployed from \
             another address still names it\n",
            project::at_lines(&addressed)
        ));
    }
    for line in &original.lines {
        text.push_str(&format!("  {line}\n"));
    }
    match differences {
        None => text.push_str(&format!(
            "The interface is not compared: no interface of {} is given (--interface).\n",
            original.shown
        )),
        Some([]) => text.push_str(&format!(
            "The type checker gives {lucid} the interface of {}.\n",
            original.shown
        )),
        Some(found) => {
            text.push_str(&format!(
                "The interface of {lucid} is not that of {}, written as --allow-abi-change \
                 lets it:\n",
                original.shown
            ));
            for d in found {
                text.push_str(&format!("  {d}\n"));
            }
        }
    }
    text.push_str(&format!(
        "In {}, `lucidc build` compiles the project and has Clarinet validate it.\n",
        out.display()
    ));
    text
}

pub const OWN_HELP: &str = "Usage: lucidc own ADDRESS.name… [--manifest lucid.json]
                 [--message-format human|json]

Makes a copy of contracts that the project holds in Lucid at the id of a deployed contract,
as `lucidc import ADDRESS.name --into lucid.json` converts one, the project's own, deployed
from its deployer's address. For each one:
  - a contract of the project named after it, `vault` for ADDRESS.vault, its source in
    src/, where `lucidc import ADDRESS.name` writes it in a new project: the Lucid at the
    id, each 'ADDRESS.name of a contract that is yours written .name; a contract of the
    project with that name and the interface of the id is its copy already;
  - each 'ADDRESS.name in the project's own Lucid sources, in `clarity` blocks too, is
    written .name, so that they call the copy; comments and strings are left as they are.
The contracts at an id are left as they are: they call the originals, as on chain. The
entry of the original stays while a contract left at its id, Lucid or Clarity, names it;
otherwise the copy takes it, its source moves from deps/ to src/, and the Clarity published
for the id, out_dir/ADDRESS.name.clar, is removed. Its interface stays in
deps/ADDRESS.name.json, to compare with. Every other original whose copy is a contract of
the project, the same name and the same interface, goes the same way once no contract left
at an id names it.

Refused, and nothing is written: an id that the project does not hold in Lucid; a name
that a dependency of the project has, or a contract of another interface. The project
must compile before and after, each copy with the interface of its id.

The address of the original's deployer that a copy still writes, and the contracts of that
address that are not yours, are listed: a copy deployed from another address still names
them.

Options:
  --manifest PATH        the manifest of the project (default: lucid.json)
  --message-format FORMAT
                         human (the default), or json: what was done as one JSON object on
                         standard output, an error as the JSON diagnostics of every command
  -h, --help             print this help";

// `lucidc own ID…` (step 22e): the contracts made the project's own (own.rs), decided, then
// written: the files, the manifest last, then the files removed.
pub fn own(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let mut ids = vec![];
    let mut manifest = PathBuf::from("lucid.json");
    let mut format = Format::Human;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| cli(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "--manifest" => manifest = value()?.into(),
            // Read before the other arguments too (lib.rs, `message_format`).
            "--message-format" => format = Format::parse(&value()?).map_err(cli)?,
            "-h" | "--help" => {
                println!("{OWN_HELP}");
                return Ok(());
            }
            _ if !arg.starts_with('-') => ids.push(arg),
            _ => return Err(cli(format!("unknown argument for own `{arg}`"))),
        }
    }
    if ids.is_empty() {
        return Err(cli(
            "`lucidc own` takes the id of each contract to make yours, ADDRESS.name".into(),
        ));
    }
    let path = manifest
        .canonicalize()
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", manifest.display())))?;
    let text = fs::read_to_string(&path)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let root = path.parent().expect("a folder").to_owned();
    let shown = manifest.display().to_string();
    let target = project::Target {
        manifest: path,
        shown: shown.clone(),
        text,
        sources: crate::analysis::Sources::default(),
    };
    let owned = super::own::own(&target, &ids)?;
    let fail = |path: &Path, e: std::io::Error| Stage::Cli.fail(format!("{}: {e}", path.display()));
    for (path, bytes) in owned.files.iter().skip(1).chain(owned.files.first()) {
        let file = root.join(path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(|e| fail(parent, e))?;
        }
        fs::write(&file, bytes).map_err(|e| fail(&file, e))?;
    }
    for path in &owned.removed {
        let file = root.join(path);
        fs::remove_file(&file).map_err(|e| fail(&file, e))?;
    }
    match format {
        Format::Json => {
            let paths: Vec<&str> = owned.files.iter().map(|(p, _)| p.as_str()).collect();
            println!("{}", super::own::json_report(&owned, &shown, paths.into()));
        }
        Format::Human => print!("{}", super::own::human_report(&owned, &shown)),
    }
    Ok(())
}

// The stand-ins for Clarinet are shell scripts, as in lsp.rs.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    // What a stand-in for Clarinet answers to `deployments generate --simnet`, as in lsp.rs.
    const GENERATE: &str =
        "deployments) mkdir -p deployments && printf 'genesis:\\n  wallets:\\n  \
         - name: deployer\\n    address: ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM\\n    \
         balance: \"100000000000000\"\\n  contracts:\\nplan:\\n  batches:\\n' > \
         deployments/default.simnet-plan.yaml ;;\n";
    // A contract of Clarity 2 whose read-only function stays in a `clarity` block, lines 2 to 4.
    const BLOCK: &str = "(define-data-var n uint u0)\n(define-read-only (h)\n  \
                         (+ (let ((a u1)) a)\n     1))\n(define-public (g) (ok (var-get n)))\n";
    // A stand-in for Clarinet 4.3.0 in `dir`, whose check reports `level` and `message` on the
    // first line of the Clarity checked of `name` that holds `text`, a message without `'`, and
    // the files of `also`; `success`, its verdict.
    fn clarinet(
        dir: &Path,
        name: &str,
        text: &str,
        level: &str,
        message: &str,
        success: bool,
        also: &str,
    ) -> PathBuf {
        let tool = dir.join("clarinet");
        let diagnostic = format!(
            "{{\"level\":\"{level}\",\"message\":\"{message}\",\"lint_name\":\"unused_binding\",\
             \"suggestion\":null,\"spans\":[{{\"start_line\":%s,\"start_column\":3,\"end_line\":%s,\
             \"end_column\":9}}]}}"
        );
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) echo 'clarinet 4.3.0' ;;\n\
             new) mkdir -p \"$2/contracts\" ;;\n{GENERATE}check) line=$(grep -n -F '{text}' \
             contracts/{name}.clar | head -n 1 | cut -d: -f1)\n    printf '{{\"success\":{success},\
             \"diagnostics\":{{\"contracts/{name}.clar\":[{diagnostic}]{also}}}}}\\n' \"$line\" \"$line\" ;;\n\
             esac\n"
        );
        fs::write(&tool, script).unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        // A process that another test forks while the script is being written holds it open for
        // writing until it runs its program, and the script cannot run meanwhile (ETXTBSY): wait
        // until it runs once, after which no process can hold it so.
        for _ in 0..1000 {
            match std::process::Command::new(&tool).arg("--version").output() {
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(5))
                }
                _ => break,
            }
        }
        tool
    }
    fn args(list: &[&Path]) -> impl Iterator<Item = String> {
        let words: Vec<String> = list.iter().map(|p| p.display().to_string()).collect();
        words.into_iter()
    }
    fn import(dir: &Path, tool: &Path, out: &Path) -> Result<(), Failure> {
        let file = dir.join("blk.clar");
        fs::write(&file, BLOCK).unwrap();
        let (version, opt) = (Path::new("--clarity-version"), Path::new("2"));
        run(args(&[
            &file,
            version,
            opt,
            Path::new("--out"),
            out,
            Path::new("--clarinet"),
            tool,
        ]))
    }

    // Step 23d: an error that Clarinet finds in a `clarity` block that keeps the lines of the
    // original refuses the import at its line of the original, the Clarity of Clarity 2 that
    // Clarity 7 refuses; nothing is written.
    #[test]
    fn an_error_of_clarinet_in_a_block_refuses_the_import_at_the_line_of_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let message = "expecting expression of type uint, found int";
        let tool = clarinet(
            dir.path(),
            "blk",
            "(+ (let ((a u1)) a)",
            "Error",
            message,
            false,
            "",
        );
        let out = dir.path().join("blk");
        let Err(Failure(found)) = import(dir.path(), &tool, &out) else {
            panic!("imported");
        };
        assert!(!out.exists());
        let at = found[0].location.as_ref().expect("a place");
        assert_eq!(at.file, dir.path().join("blk.clar"));
        assert_eq!(
            (at.start.line, at.line_text.trim()),
            (3, "(+ (let ((a u1)) a)")
        );
        assert_eq!(found[0].origin, Stage::Import);
        assert_eq!(
            found[0].message,
            format!("the import is refused: Clarinet refuses this Clarity in Clarity 7: {message}")
        );
        let note = format!(
            "Clarinet refuses the project imported, and nothing is written in {}",
            out.display()
        );
        assert_eq!(found[1].message, note);
        assert_eq!(found.len(), 2, "{found:?}");
    }

    // An error that Clarinet finds in the Lucid stands at its line of the Lucid, which is not
    // written.
    #[test]
    fn an_error_of_clarinet_in_the_lucid_stands_at_its_line_of_the_lucid() {
        let dir = tempfile::tempdir().unwrap();
        let tool = clarinet(
            dir.path(),
            "blk",
            "(define-public (g)",
            "Error",
            "a fault",
            false,
            "",
        );
        let out = dir.path().join("blk");
        let Err(Failure(found)) = import(dir.path(), &tool, &out) else {
            panic!("imported");
        };
        assert!(!out.exists());
        let at = found[0].location.as_ref().expect("a place");
        assert!(
            at.file.ends_with("blk/src/Blk.luc"),
            "{}",
            at.file.display()
        );
        assert!(at.line_text.contains("public fn g()"), "{}", at.line_text);
        assert_eq!(found[0].message, "generated contract: a fault");
        assert_eq!(found.len(), 2, "{found:?}");
    }

    // What is the build's refuses nothing: a lint, and a deployment that the chain of the check
    // stops; the project is written.
    #[test]
    fn a_lint_and_a_deployment_stopped_by_the_check_refuse_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let tool = clarinet(
            dir.path(),
            "blk",
            "(let ((a u1))",
            "Warning",
            "unused",
            true,
            "",
        );
        let out = dir.path().join("linted");
        import(dir.path(), &tool, &out).expect("imported");
        assert!(out.join("src/Blk.luc").is_file());
        let stopped = "Runtime Error: Runtime error while interpreting \
                       ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.blk: \
                       EarlyReturn(AssertionFailed(UInt(500)))";
        let tool = clarinet(
            dir.path(),
            "blk",
            "(define-data-var",
            "Error",
            stopped,
            false,
            "",
        );
        let out = dir.path().join("stopped");
        import(dir.path(), &tool, &out).expect("imported");
        assert!(out.join("src/Blk.luc").is_file());
    }

    // An error in the contract converted, when Clarinet fails elsewhere too: the check is the
    // build's, as when a dependency that does not deploy there leaves the contract unresolved.
    #[test]
    fn an_error_elsewhere_too_leaves_the_check_to_the_build() {
        let dir = tempfile::tempdir().unwrap();
        let feed = ",\"contracts/feed.clar\":[{\"level\":\"Error\",\"message\":\"a fault of \
                    the feed\",\"suggestion\":null,\"spans\":[]}]";
        let tool = clarinet(
            dir.path(),
            "blk",
            "(+ (let ((a u1)) a)",
            "Error",
            "use of unresolved contract",
            false,
            feed,
        );
        let out = dir.path().join("blk");
        import(dir.path(), &tool, &out).expect("imported");
        assert!(out.join("src/Blk.luc").is_file());
    }

    // --clarinet names Clarinet 4.3.0, or the import is refused before anything is read.
    #[test]
    fn clarinet_given_must_be_clarinet() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("blk");
        let Err(Failure(found)) = import(dir.path(), &dir.path().join("none"), &out) else {
            panic!("imported");
        };
        assert!(!out.exists());
        assert!(found[0].message.contains("not Clarinet 4.3.0"), "{found:?}");
    }

    // Into a project, the same refusal at the line of the original, and the project unchanged.
    #[test]
    fn a_conversion_into_a_project_is_refused_at_the_line_of_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("lucid.json");
        let text = "{\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" }\n  ]\n}\n";
        fs::write(&manifest, text).unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        let main = "contract Main {\n    readonly fn f(): uint {\n        return 1;\n    }\n}\n";
        fs::write(dir.path().join("src/Main.luc"), main).unwrap();
        let file = dir.path().join("blk.clar");
        fs::write(&file, BLOCK).unwrap();
        let tool = clarinet(
            dir.path(),
            "blk",
            "(+ (let ((a u1)) a)",
            "Error",
            "refused",
            false,
            "",
        );
        let words = [
            file.as_path(),
            Path::new("--clarity-version"),
            Path::new("2"),
            Path::new("--into"),
            &manifest,
            Path::new("--clarinet"),
            &tool,
        ];
        let Err(Failure(found)) = run(args(&words)) else {
            panic!("converted");
        };
        let at = found[0].location.as_ref().expect("a place");
        assert_eq!((at.file.as_path(), at.start.line), (file.as_path(), 3));
        assert!(found[1]
            .message
            .starts_with("Clarinet refuses the project with the Lucid of"));
        assert_eq!(fs::read_to_string(&manifest).unwrap(), text);
        assert!(file.is_file() && !dir.path().join("src/Blk.luc").exists());
    }
}
