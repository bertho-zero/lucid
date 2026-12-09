// `lucidc import ADDRESS.name | FILE.clar` (v0.17, step 17e): a Clarity contract written as a Lucid
// project. What the Lucid is, the core decides (import.rs); what the project holds, its check and
// its report, import/project.rs, which the playground shares (step 17g). Here are the options, the
// network, through deps.rs as `lucidc deps add` fetches, the folder written and the report printed.
// Everything is decided before anything is written: a refusal, an error of the network, a project
// that does not compile or an interface that differs leave the disk as it was.
use super::project::{self, Original};
use crate::diagnostics::{Format, Stage};
use crate::{deps, fetch, names, Failure};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub const HELP: &str = "Usage: lucidc import ADDRESS.name [--api URL] [OPTIONS]
       lucidc import FILE.clar [--interface FILE.json] [--clarity-version N] [--name NAME]
                     [--dep NAME=FILE.clar]… [OPTIONS]

Writes a Lucid project from a Clarity contract: a deployed one, ADDRESS.name, fetched from a
Stacks node with the contracts that it names, as `lucidc deps add` fetches them; or a file,
FILE.clar. The project is what `lucidc new` and `lucidc deps add` write: lucid.json, pinned
to this compiler, with `\"out_dir\": \"contracts\"`; the contract in src/, laid out by
`lucidc fmt`; the contracts that it names in deps/, with their interfaces; a .gitignore; and
IMPORT.md, which says where the contract comes from and lists each definition kept in a
`clarity { }` block and each form of Clarity 1 to 3 migrated, with its line and its reason.

Every version of Clarity is read, and the Lucid compiles to Clarity 7. What has no exact
form in Clarity 7 refuses the import, at its line: `at-block`, `get-block-info?` of
Clarity 1 and 2, `with-stacking`, a name that Clarity 7 reserves. A definition that Lucid
cannot write is kept whole in a `clarity { }` block. The published names are kept; the
constants take the spelling of Lucid, ERR_NOT_FOUND for err-not-found, unless --keep-names.

The project is then compiled, Clarinet apart, and the interface that the type checker gives
of the contract is compared with the original's: the node's, or the one of --interface
(without it, none is compared). A difference refuses the import, unless --allow-abi-change.
A refused import writes nothing. In the folder written, `lucidc build` compiles the project
and has Clarinet validate it.

In a deployed contract, `.name`, a contract of its deployer, is written 'ADDRESS.name, which
names the same contract, and fetched as a dependency. In a file, `.name` stays a contract of
the project's deployer: each contract that the file calls, but those that the compiler
knows, must be given with --dep.

Options:
  --out DIR              the folder to write, which must not exist (default: the name of the
                         contract)
  --keep-names           the constants keep their Clarity names, through @name
  --allow-abi-change     write the project even when its interface differs from the
                         original's, the differences listed in IMPORT.md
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
    input: Option<String>,
    out: Option<PathBuf>,
    keep_names: bool,
    allow_abi_change: bool,
    api: Option<String>,
    interface: Option<PathBuf>,
    version: Option<u8>,
    name: Option<String>,
    deps: Vec<(String, PathBuf)>,
    format: Format,
}

pub fn run(args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let Some(options) = parse(args)? else {
        println!("{HELP}");
        return Ok(());
    };
    let cli = |message: String| Stage::Cli.fail(message);
    let input = options.input.clone().ok_or_else(|| {
        cli(
            "`lucidc import` takes the id of a deployed contract, ADDRESS.name, or a Clarity \
             file, FILE.clar"
                .into(),
        )
    })?;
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
            _ if options.input.is_none() && !arg.starts_with('-') => options.input = Some(arg),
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
    let interface = match &options.interface {
        None => None,
        Some(file) => {
            let value: Value = serde_json::from_str(&read(file).map_err(cli)?)
                .map_err(|e| cli(format!("{}: {e}", file.display())))?;
            Some(project::interface_given(value, &file.display().to_string()).map_err(cli)?)
        }
    };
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
    Original::file(file, &deps, &read, &beside).map_err(cli)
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
    what.push(plural(c.migrations, "migration", "migrations"));
    let mut text = format!(
        "{}: imported {}\n  lucid.json\n  {lucid}: {}\n",
        out.display(),
        project::origin(original),
        what.join(", ")
    );
    for line in &original.lines {
        text.push_str(&format!("  {line}\n"));
    }
    let notes = imported.notes.len();
    text.push_str(&format!(
        "  IMPORT.md: where the contract comes from{}\n",
        match notes {
            0 => String::new(),
            1 => ", and the note of the Lucid, with its line and its reason".into(),
            _ => format!(", and the {notes} notes of the Lucid, each with its line and its reason"),
        }
    ));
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
