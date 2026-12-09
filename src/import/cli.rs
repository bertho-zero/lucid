// `lucidc import ADDRESS.name | FILE.clar` (v0.17, step 17e): a Clarity contract written as a Lucid
// project. What the Lucid is, the core decides (import.rs); here are the network, through deps.rs
// as `lucidc deps add` fetches, the project, written as `lucidc new` and `lucidc deps add` write
// theirs, its check, and the report. Everything is decided before anything is written: a refusal,
// an error of the network, a project that does not compile or an interface that differs leave the
// disk as it was.
//
// The check (D12): the project is compiled as `lucidc build` compiles it, Clarinet apart, from the
// very files to write, given to the stages of Lucid in place of the disk; the interface that the
// type checker gives of the contract is compared with the original's, the node's or the one of
// `--interface`. Clarinet is left to `lucidc build`, in the folder written: the import does not
// depend on it, nor on Node, which its simnet would need.
use super::{import, Dependency, Imported, Input, Kind, Refusal};
use crate::diagnostics::{Diagnostic, Format, Severity, Stage};
use crate::{deps, fetch, manifest, names, types, verify, Failure};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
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

// The contract imported, where it comes from, and what the project holds besides the Lucid.
struct Original {
    // A deployed contract: its id, the node that served it, the height that published it. A
    // file: its path.
    id: Option<String>,
    api: Option<String>,
    publish_height: Option<u64>,
    file: Option<String>,
    // What the diagnostics name it: the id, or the path.
    shown: String,
    name: String,
    version: u8,
    source: String,
    interface: Option<Value>,
    deployer: Option<String>,
    dependencies: Vec<Dependency>,
    // The dependencies written: their files, by their path in the project, their entries in the
    // manifest, and a line for each one.
    files: Vec<(String, Vec<u8>)>,
    entries: Vec<Map<String, Value>>,
    lines: Vec<String>,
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
        file_name(&input, options.name.as_deref())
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
    let imported = import(&Input {
        source: &original.source,
        version: original.version,
        name: &original.name,
        interface: original.interface.as_ref(),
        dependencies: &original.dependencies,
        keep_names: options.keep_names,
        deployer: original.deployer.as_deref(),
    })
    .map_err(|refusal| refused(&original, refusal))?;
    let lucid = format!("src/{}.luc", imported.label);
    let mut files: Vec<(String, Vec<u8>)> = vec![
        (
            "lucid.json".into(),
            manifest_text(&original.name, &lucid, &original.entries).into_bytes(),
        ),
        (lucid.clone(), imported.lucid.clone().into_bytes()),
    ];
    files.extend(original.files.iter().cloned());
    files.push((".gitignore".into(), crate::new::IGNORED.into()));
    // D12: the project built from these files, and its interface compared with the original's.
    let interface = built(&out, &files, &original.name)?;
    let differences = original
        .interface
        .as_ref()
        .map(|theirs| differences(&interface, theirs));
    if let Some(found) = differences.as_ref().filter(|d| !d.is_empty()) {
        if !options.allow_abi_change {
            return Err(Stage::Import.fail(format!(
                "the interface of {lucid} is not that of {}: {}; nothing is written, and \
                 --allow-abi-change writes the project with these differences listed in \
                 IMPORT.md",
                original.shown,
                found.join("; ")
            )));
        }
    }
    files.push((
        "IMPORT.md".into(),
        report_file(&original, &imported, &lucid, differences.as_deref()).into_bytes(),
    ));
    write(&out, &files)?;
    let paths: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
    match options.format {
        Format::Json => println!(
            "{}",
            json_report(&original, &imported, &out, &paths, differences.as_deref())
        ),
        Format::Human => print!(
            "{}",
            human_report(&original, &imported, &out, &lucid, differences.as_deref())
        ),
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

// The deployment name of a file: `--name`, or its file name.
fn file_name(path: &str, name: Option<&str>) -> String {
    name.map(str::to_owned).unwrap_or_else(|| {
        Path::new(path)
            .file_stem()
            .map_or("contract".into(), |s| s.to_string_lossy().into_owned())
    })
}

// `ClarityN` of an interface: N.
fn clarity_version(value: &Value) -> Option<u8> {
    value.as_str()?.strip_prefix("Clarity")?.parse().ok()
}

// A deployed contract, fetched with the contracts that it names as `lucidc deps add` fetches
// them: the contract and its interface, and each one that a source names, a contract that a
// source names as a value and that the node does not have recorded as not deployed (D13).
fn from_node(id: &str, api: Option<&str>) -> Result<Original, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let mut adding = fetch::Add::import(id).map_err(cli)?;
    while let Some((next, _)) = adding.next().cloned() {
        let (base, served, body) = deps::ask(&next, api).map_err(cli)?;
        adding.take(&base, served, body.as_deref()).map_err(cli)?;
    }
    let (contract, named) = adding.imported().expect("the contract imported, fetched");
    let version = clarity_version(&contract.interface["clarity_version"]).ok_or_else(|| {
        cli(format!(
            "the interface of `{id}` gives no Clarity version that lucidc reads: {}",
            contract.interface["clarity_version"]
        ))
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
        deployer: Some(address.to_owned()),
        dependencies,
        files: written.files,
        entries: written.entries,
        lines: written.lines,
    })
}

// A Clarity file, its interface and its version, and the contracts given with `--dep`: each
// contract that the file or one of them calls must be given, or known to the compiler, for the
// project to build. A contract named only as a value needs nothing.
fn from_file(path: &str, name: &str, options: &Options) -> Result<Original, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let read =
        |file: &Path| fs::read_to_string(file).map_err(|e| cli(format!("{}: {e}", file.display())));
    let source = read(Path::new(path))?;
    let interface = match &options.interface {
        None => None,
        Some(file) => {
            let value: Value = serde_json::from_str(&read(file)?)
                .map_err(|e| cli(format!("{}: {e}", file.display())))?;
            if value.get("functions").is_none() {
                return Err(cli(format!(
                    "{}: not the interface of a contract, which has `functions`",
                    file.display()
                )));
            }
            Some(value)
        }
    };
    let given = interface
        .as_ref()
        .and_then(|i| clarity_version(&i["clarity_version"]));
    let version = match (options.version, given) {
        (Some(v), _) | (None, Some(v)) => v,
        (None, None) => {
            return Err(cli(format!(
                "{path}: its version of Clarity, which changes how it reads: --clarity-version N, \
                 1 to 7, or an interface that gives it (--interface)"
            )))
        }
    };
    if !names::valid_name(name) {
        return Err(cli(format!(
            "`{name}` is not the name of a contract: give one with --name"
        )));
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
        deployer: None,
        dependencies: vec![],
        files: vec![],
        entries: vec![],
        lines: vec![],
    };
    for (dependency, file) in &options.deps {
        let id = names::contract_id(dependency);
        if !id && !names::valid_name(dependency) {
            return Err(cli(format!(
                "--dep {dependency}: not a contract name, nor ADDRESS.name"
            )));
        }
        if dependency == name || original.dependencies.iter().any(|d| d.name == *dependency) {
            return Err(cli(format!(
                "--dep {dependency}: given twice, or the contract imported"
            )));
        }
        let text = read(file)?;
        let beside = file.with_extension("json");
        let json = fs::read(&beside).ok();
        if id && json.is_none() {
            return Err(cli(format!(
                "--dep {dependency}: {} is missing, which gives a deployed contract its Clarity \
                 version: its interface, or {{\"epoch\":…,\"clarity_version\":…}}",
                beside.display()
            )));
        }
        let interface = json
            .as_ref()
            .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            .filter(|i| i.get("functions").is_some());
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
    // Each contract called, by the file or by a contract given: given, known, or the one imported.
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
        return Err(cli(format!(
            "contracts called and not given: {}; give the source of each one with --dep \
             NAME=FILE.clar, its interface beside it as FILE.json",
            all.join("; ")
        )));
    }
    Ok(original)
}

// A refusal of the core, at its line of the original when it has one.
fn refused(original: &Original, refusal: Refusal) -> Failure {
    let message = format!("the import is refused: {}", refusal.reason);
    let Some(line) = refusal.line else {
        return Stage::Import.fail(format!("{}: {message}", original.shown));
    };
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
    .into()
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
    let mut modules = crate::modules::Modules::default();
    for (path, bytes) in files {
        if let Ok(text) = std::str::from_utf8(bytes) {
            modules.sources.open(&out.join(path), text);
        }
    }
    let path = out.join("lucid.json");
    let text = String::from_utf8_lossy(&files[0].1).into_owned();
    let unbuilt = |Failure(mut found): Failure| {
        found.push(Diagnostic::error(
            Stage::Import,
            format!(
                "the project imported does not compile, and nothing is written in {}: a fault \
                 of lucidc import, or a dependency given without what it needs",
                out.display()
            ),
        ));
        Failure(found)
    };
    let setup = manifest::setup(&path, &text, None, false).map_err(unbuilt)?;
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
    let contract = contracts
        .into_iter()
        .find(|c| c.name == name)
        .expect("the contract imported");
    Ok(contract.interface)
}

// The differences of the interface of the Lucid from the original's, in words. The constants are
// compared by their name up to case and separators, the import spelling them as Lucid does
// (`err-not-found`, `ERR_NOT_FOUND`).
fn differences(lucid: &Value, original: &Value) -> Vec<String> {
    let constants = |interface: &Value| {
        let mut interface = interface.clone();
        for v in interface["variables"].as_array_mut().into_iter().flatten() {
            if v["access"] == "constant" {
                let name = v["name"].as_str().unwrap_or_default();
                v["name"] = name.to_uppercase().replace('-', "_").into();
            }
        }
        interface
    };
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
    let items = verify::interface_differences(&constants(lucid), &constants(original));
    items
        .into_iter()
        .map(|item| {
            let what = format!("the {} `{}`", item.noun, item.name);
            let (ours, theirs) = match (&item.compiled, &item.deployed) {
                (None, _) => return format!("{what}, which the original has and the Lucid not"),
                (_, None) => return format!("{what}, which the Lucid has and the original not"),
                (Some(a), Some(b)) => (a, b),
            };
            let (a, b) = match item.noun {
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

// What the import counted: the definitions in Lucid and in blocks, the forms run at deployment
// kept in blocks, the migrations.
struct Counts {
    lucid: usize,
    clarity: usize,
    deployment: usize,
    migrations: usize,
}
fn counts(imported: &Imported) -> Counts {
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
        migrations,
    }
}
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

// Where the contract comes from, in a sentence: `SP….token, deployed in Clarity 2 at height 7`.
fn origin(original: &Original) -> String {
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

// What was written, the counts, the check, and what to run next.
fn human_report(
    original: &Original,
    imported: &Imported,
    out: &Path,
    lucid: &str,
    differences: Option<&[String]>,
) -> String {
    let c = counts(imported);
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
        origin(original),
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

// The report as one JSON object, `{"schema":1,"type":"import",…}`.
fn json_report(
    original: &Original,
    imported: &Imported,
    out: &Path,
    files: &[&str],
    differences: Option<&[String]>,
) -> String {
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
    put("out", json!(out.display().to_string()));
    put("files", json!(files));
    put("dependencies", json!(original.entries));
    put(
        "definitions",
        json!({ "lucid": c.lucid, "clarity": c.clarity, "deployment": c.deployment }),
    );
    put("migrations", json!(c.migrations));
    put("notes", Value::Array(notes));
    put(
        "comments",
        json!({ "kept": imported.comments.0, "total": imported.comments.1 }),
    );
    put(
        "interface",
        json!({
            "compared": differences.is_some(),
            "same": differences.map(<[String]>::is_empty),
            "differences": differences.unwrap_or_default(),
        }),
    );
    Value::Object(report).to_string()
}

// IMPORT.md, beside the manifest: where the contract comes from, how to check it, and each note
// of the Lucid with its line, in the Lucid and in the original, and its reason.
fn report_file(
    original: &Original,
    imported: &Imported,
    lucid: &str,
    differences: Option<&[String]>,
) -> String {
    let cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
    let mut md = format!("# The import of `{}`\n\n", original.name);
    let whence = match (&original.id, &original.api, original.publish_height) {
        (Some(id), Some(api), Some(height)) => format!(
            "the contract `{id}`, deployed in Clarity {} at height {height}, as {api} serves it",
            original.version
        ),
        _ => format!(
            "the Clarity of `{}`, read as Clarity {}, deployed as `{}`",
            original.shown, original.version, original.name
        ),
    };
    md.push_str(&format!(
        "[{lucid}]({lucid}) is the Lucid of {whence}, written by `lucidc import` (lucidc {}). \
         It compiles to Clarity 7.\n\n",
        manifest::VERSION
    ));
    match differences {
        None => md.push_str(
            "Its interface is not compared with the original's: none was given (`--interface`).\n\n",
        ),
        Some([]) => md.push_str(
            "The type checker gives it the interface of the original: the same functions, with \
             the same parameters and results, the same maps, variables and tokens, and the \
             constants, by their name up to case and separators.\n\n",
        ),
        Some(found) => {
            md.push_str(
                "Its interface is not the original's, which `--allow-abi-change` let through:\n\n",
            );
            for d in found {
                md.push_str(&format!("- {d}\n"));
            }
            md.push('\n');
        }
    }
    md.push_str("## Checking it\n\n");
    md.push_str(
        "- `lucidc build` compiles the project, has Clarinet validate it with its \
         dependencies, and writes the Clarity to `contracts/`.\n\
         - That Clarity is not the original's: it is written by lucidc, in Clarity 7. Compare \
         their behaviour: run the tests of the original against both, or the same calls in a \
         simnet.\n\
         - Read each definition kept in Clarity and each migration below against the original.\n",
    );
    if original.id.is_some() && !original.entries.is_empty() {
        md.push_str(
            "- `lucidc deps check` compares the contracts of `deps/` with the node, and checks \
             that those recorded as not deployed still are not.\n",
        );
    }
    let rows = |kind: Kind| {
        let mut rows = String::new();
        for n in imported.notes.iter().filter(|n| n.kind == kind) {
            let definition = n
                .definition
                .as_ref()
                .map_or("—".to_owned(), |d| format!("`{d}`"));
            rows.push_str(&format!(
                "| [{line}]({lucid}#L{line}) | {} | {} | {} |\n",
                n.line,
                cell(&definition),
                cell(&n.reason),
                line = n.lucid_line
            ));
        }
        rows
    };
    md.push_str("\n## Kept in Clarity\n\n");
    let kept = rows(Kind::Clarity);
    if kept.is_empty() {
        md.push_str("Nothing: every definition is written in Lucid.\n");
    } else {
        md.push_str(
            "Each is in a `clarity { }` block, the Clarity of the original migrated to Clarity \
             7, under a `// lucidc import:` line that gives its reason.\n\n\
             | Line | Original | Definition | Reason |\n|---|---|---|---|\n",
        );
        md.push_str(&kept);
    }
    md.push_str("\n## Migrated\n\n");
    let migrated = rows(Kind::Migration);
    if migrated.is_empty() {
        md.push_str("Nothing: no form of Clarity 1 to 3 needed another form in Clarity 7.\n");
    } else {
        md.push_str(
            "Each is a form of Clarity 1 to 3 written as Clarity 7 has it.\n\n\
             | Line | Original | Definition | What changed |\n|---|---|---|---|\n",
        );
        md.push_str(&migrated);
    }
    md
}
