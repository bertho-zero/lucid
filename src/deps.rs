// `lucidc deps add` and `lucidc deps check` (v0.15, step 15c-1): the Clarity dependencies of a
// project, fetched from a Stacks node. They are the only commands of the compiler that use the
// network, with `lucidc verify` and `lucidc import` (v0.17), through curl, which `lucidc` runs as
// it runs Clarinet; `build`, `check` and `lsp` read the files that they write. What they decide,
// the node, the checks of its answers, what remains to fetch and what is written, is fetch.rs,
// which the playground shares (v0.16, step 16b-3), and the verdict of `verify` is verify.rs; here
// are the network and the disk.
use crate::diagnostics::{Diagnostic, Format, Stage};
use crate::{docs, fetch, manifest, names, verify, Failure};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const HELP: &str = "Usage: lucidc deps add ID [--api URL] [--manifest lucid.json]
       lucidc deps check [--api URL] [--manifest lucid.json]

`lucidc deps add ADDRESS.name` fetches a deployed contract from a Stacks node: its source,
written to deps/ADDRESS.name.clar beside the manifest, and its interface, written beside it
as .json, which types its results. Each contract that its source names, but those that the
compiler knows, is fetched with it, with its epoch and its Clarity version but no
interface. Each one is added to the `dependencies` of the manifest, with the height of the
block that published it. A contract that a source names and that the node does not have is
recorded there as not deployed, its `deployed` false, and not fetched: the chain deployed
the source without it. A contract that the compiler knows, the contract asked for when the
node does not have it, and a source that does not declare what its interface says are
refused: nothing is written then.

`lucidc deps check` fetches the dependencies of the manifest again and compares them with
their files: the source byte for byte, the interface or the epoch and version, the height;
a contract recorded as not deployed, it checks that the node still does not have. It
writes nothing, and fails on a difference.

These commands, `lucidc verify` and `lucidc import` are the only ones that use the
network: they run curl, which must be in the PATH. The other commands read the files that
they write.

Options:
  --api URL        the node: https://… (default: https://api.hiro.so for an SP or SM
                   address, https://api.testnet.hiro.so for ST or SN), or file://… for a
                   copy of its answers on disk
  --manifest PATH  the manifest of the project (default: lucid.json)
  -h, --help       print this help";

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let command = args.next().unwrap_or_default();
    if matches!(command.as_str(), "" | "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    let mut id = None;
    let mut api = None;
    let mut manifest = PathBuf::from("lucid.json");
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| cli(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "--api" => api = Some(value()?),
            "--manifest" => manifest = value()?.into(),
            // Read before the other arguments (main.rs, `message_format`).
            "--message-format" => {
                value()?;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ if command == "add" && id.is_none() && !arg.starts_with('-') => id = Some(arg),
            _ => return Err(cli(format!("unknown argument for deps {command} `{arg}`"))),
        }
    }
    if let Some(api) = &api {
        if !api.starts_with("https://") && !api.starts_with("file://") {
            return Err(cli(format!(
                "--api takes the URL of a node, https://…, not `{api}`"
            )));
        }
    }
    match command.as_str() {
        "add" => {
            let id = id.ok_or_else(|| {
                cli("`lucidc deps add` takes the id of a deployed contract, ADDRESS.name".into())
            })?;
            add(&manifest, &id, api.as_deref())
        }
        "check" => check(&manifest, api.as_deref()),
        _ => Err(cli(format!(
            "unknown command `deps {command}`: `lucidc deps add ID` or `lucidc deps check`"
        ))),
    }
}

// The body at `url`, through curl; `None` when there is none: a 404, or a missing file for a
// node copied on disk (`file://`, the tests).
fn get(url: &str) -> Result<Option<Vec<u8>>, String> {
    let proto = if url.starts_with("file://") {
        "=file"
    } else {
        "=https"
    };
    let agent = concat!("lucidc/", env!("CARGO_PKG_VERSION"));
    let output = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--max-time", "60"])
        .args(["--proto", proto, "--user-agent", agent, url])
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                let missing = "lucidc fetches with curl, which is not in the PATH: install it \
                               (macOS and Windows 10 or later ship it)";
                missing.to_owned()
            }
            _ => format!("curl: {e}"),
        })?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    match output.status.code() {
        Some(0) => Ok(Some(output.stdout)),
        Some(22) if stderr.contains(" 404") => Ok(None),
        Some(37) => Ok(None),
        _ => Err(format!("{url}: {}", stderr.trim())),
    }
}

// The answers of the node that serves `id` (fetch.rs, `node`): its interface, then its source
// when it has the interface; `None` for one that it does not have.
pub type Answers = (String, Option<Vec<u8>>, Option<Vec<u8>>);
pub fn ask(id: &str, api: Option<&str>) -> Result<Answers, String> {
    let base = fetch::node(id, api);
    let (interface, source) = fetch::urls(&base, id);
    let served = get(&interface)?;
    let body = match served {
        Some(_) => get(&source)?,
        None => None,
    };
    Ok((base, served, body))
}
// The source and the interface of `id`, the source checked against the interface (fetch.rs).
fn fetch(id: &str, api: Option<&str>) -> Result<fetch::Fetched, String> {
    let (base, served, body) = ask(id, api)?;
    fetch::read(id, &base, served, body.as_deref())
}

// The text of a manifest and its dependencies. Its errors stand at their place in it (v0.16).
fn manifest(path: &Path) -> Result<(String, Vec<Value>), Failure> {
    let text = read(path)?;
    let dependencies = fetch::dependencies(&text).map_err(|r| r.at(path, &text))?;
    Ok((text, dependencies))
}
fn read(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))
}

// The contract, then each one that a fetched source names but those that the compiler knows and
// those already there, with the contract that calls it (fetch.rs, `Add`); written once everything
// is fetched and checked: a refusal writes nothing.
fn add(path: &Path, id: &str, api: Option<&str>) -> Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let project = |message: String| Stage::Project.fail(message);
    if let Some(refusal) = fetch::refused(id) {
        return Err(cli(refusal));
    }
    let text = read(path)?;
    let mut adding = fetch::Add::new(&text, id).map_err(|refused| match refused {
        fetch::Refused::Id(message) => cli(message),
        fetch::Refused::Manifest(refusal) => refusal.at(path, &text),
    })?;
    while let Some((next, _)) = adding.next().cloned() {
        let (base, served, body) = ask(&next, api).map_err(cli)?;
        adding.take(&base, served, body.as_deref()).map_err(cli)?;
    }
    let written = adding.written();
    let root = path.parent().unwrap_or(Path::new(""));
    let write = |file: &Path, bytes: &[u8]| {
        fs::write(file, bytes).map_err(|e| project(format!("{}: {e}", file.display())))
    };
    let folder = root.join("deps");
    fs::create_dir_all(&folder).map_err(|e| project(format!("{}: {e}", folder.display())))?;
    for (file, bytes) in &written.files {
        write(&root.join(file), bytes)?;
    }
    let entries: Vec<String> = written.entries.iter().map(manifest::entry_text).collect();
    let edited = manifest::with_entries(&text, "dependencies", &entries).map_err(|e| {
        project(format!(
            "{}: {e}; add to its `dependencies`: {}",
            path.display(),
            entries.join(", ")
        ))
    })?;
    write(path, edited.as_bytes())?;
    for line in written.lines {
        println!("{line}");
    }
    Ok(())
}

fn check(path: &Path, api: Option<&str>) -> Result<(), Failure> {
    let (text, dependencies) = manifest(path)?;
    let root = path.parent().unwrap_or(Path::new(""));
    let mut problems = vec![];
    let (mut checked, mut absent) = (0, 0);
    // A problem of a file of the dependency, without a position.
    let problem = |message: String| Diagnostic::error(Stage::Project, message);
    for (index, dependency) in dependencies.iter().enumerate() {
        // A contract recorded as not deployed (v0.17): the node still does not have it.
        if let (Some(id), Some(false)) = (
            dependency["name"].as_str(),
            dependency["deployed"].as_bool(),
        ) {
            if !names::contract_id(id) {
                continue;
            }
            absent += 1;
            let deployed = ask(id, api).and_then(|(base, served, body)| match (&served, &body) {
                (Some(_), Some(_)) => fetch::read(id, &base, served, body.as_deref()).map(Some),
                _ => Ok(None),
            });
            match deployed {
                Ok(None) => {}
                Ok(Some(contract)) => {
                    let message = format!(
                        "`{id}` is recorded as not deployed, and the node has it, published at \
                         height {}: remove its entry, then `lucidc deps add {id}` fetches it",
                        contract.publish_height
                    );
                    let at = fetch::field(index, "deployed");
                    problems.extend(manifest::value_error(path, &text, &at, message).0);
                }
                Err(e) => problems.push(problem(e)),
            }
            continue;
        }
        let (Some(id), Some(source)) = (dependency["name"].as_str(), dependency["source"].as_str())
        else {
            continue;
        };
        // A contract of the same deployer, given by its name, is fetched from nowhere.
        if !names::contract_id(id) {
            continue;
        }
        checked += 1;
        let contract = match fetch(id, api) {
            Ok(contract) => contract,
            Err(e) => {
                problems.push(problem(e));
                continue;
            }
        };
        let file = root.join(source);
        match fs::read(&file) {
            Err(e) => problems.push(problem(format!("{}: {e}", file.display()))),
            Ok(bytes) if bytes != contract.source.as_bytes() => {
                let line = bytes
                    .iter()
                    .zip(contract.source.as_bytes())
                    .take_while(|(a, b)| a == b)
                    .filter(|(a, _)| **a == b'\n')
                    .count()
                    + 1;
                problems.push(problem(format!(
                    "{}: not the source deployed as `{id}`, from line {line}",
                    file.display()
                )));
            }
            Ok(_) => {}
        }
        // The interface written by `deps add`, or the epoch and the version of a contract fetched
        // for another one: compared as JSON, which another node may lay out otherwise.
        let beside = file.with_extension("json");
        let local = fs::read(&beside)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let expected = match &local {
            Some(local) if local.get("functions").is_none() => {
                serde_json::from_str(&fetch::metadata(&contract.interface))
                    .expect("written as JSON")
            }
            _ => contract.interface.clone(),
        };
        if local.as_ref() != Some(&expected) {
            problems.push(problem(format!(
                "{}: not the interface of the contract deployed as `{id}`",
                beside.display()
            )));
        }
        // The height that the manifest writes, at its place in it (v0.16).
        if let Some(height) = dependency["publish_height"].as_u64() {
            if height != contract.publish_height {
                let message = format!(
                    "`{id}` was published at height {}, not {height}",
                    contract.publish_height
                );
                let at = fetch::field(index, "publish_height");
                problems.extend(manifest::value_error(path, &text, &at, message).0);
            }
        }
    }
    if problems.is_empty() {
        let noun = if checked == 1 {
            "dependency"
        } else {
            "dependencies"
        };
        let recorded = match absent {
            0 => String::new(),
            1 => "; 1 contract recorded as not deployed, still not deployed".to_owned(),
            n => format!("; {n} contracts recorded as not deployed, still not deployed"),
        };
        println!(
            "{checked} {noun} of {}, as deployed{recorded}",
            path.display()
        );
        return Ok(());
    }
    Err(Failure(problems))
}

pub const VERIFY_HELP: &str =
    "Usage: lucidc verify ADDRESS.name [--contract NAME] [--api URL] [--manifest lucid.json]
                     [--message-format human|json]

Compares a deployed contract with the Clarity that this compiler writes from the project
of the manifest: the contract named ADDRESS.name, or else the one whose name is the name
of ADDRESS.name, or the one of --contract, compiled as `lucidc build` compiles it, in the `doc_comments` of the manifest.
A manifest that pins another version of lucidc is refused: verify it with that version.
The node gives the source deployed, its Clarity version and the height that published
it. Clarinet is not run: the Clarity text does not depend on it.

The verdict, on standard output, and the exit status:
  identical   0  the source deployed is that Clarity, byte for byte, deployed in Clarity 7
  equivalent  3  the same tokens of Clarity, comments, whitespace and the commas of
                 tuples aside: the same code, which behaves the same, in another length,
                 which each call that loads the contract pays for in read_length and in
                 runtime. When another mode of `doc_comments` gives the bytes deployed,
                 it says so
  different   2  the first definition that differs, and whether the interface differs
                 too; the same text deployed in another version of Clarity is different
An error exits with 1: a contract that the node does not have, the network, a project that
does not compile, the pin.

`lucidc verify` uses the network as `lucidc deps` does, through curl.

Options:
  --contract NAME  the contract of the manifest deployed as ADDRESS.name (default: the
                   one named ADDRESS.name, or else the one named name)
  --api URL        the node: https://… (default: https://api.hiro.so for an SP or SM
                   address, https://api.testnet.hiro.so for ST or SN), or file://… for a
                   copy of its answers on disk
  --manifest PATH  the manifest of the project (default: lucid.json)
  --message-format FORMAT
                   human (the default), or json: the verdict as one JSON object on
                   standard output, an error as the JSON diagnostics of every command
  -h, --help       print this help";

// `lucidc verify ADDRESS.name` (v0.17, step 17b): the contract of the project compiled, the
// deployed one fetched, and the verdict printed; its exit status, 0, 3 or 2 (verify.rs, `Verdict`).
// The project compiles before anything is asked of the node: its errors and the pin cost no request.
pub fn verify(mut args: impl Iterator<Item = String>) -> Result<u8, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let mut id = None;
    let mut contract = None;
    let mut api = None;
    let mut path = PathBuf::from("lucid.json");
    let mut format = Format::Human;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| cli(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "--contract" => contract = Some(value()?),
            "--api" => api = Some(value()?),
            "--manifest" => path = value()?.into(),
            // Read before the other arguments too (main.rs, `message_format`).
            "--message-format" => format = Format::parse(&value()?).map_err(cli)?,
            "-h" | "--help" => {
                println!("{VERIFY_HELP}");
                return Ok(0);
            }
            _ if id.is_none() && !arg.starts_with('-') => id = Some(arg),
            _ => return Err(cli(format!("unknown argument for verify `{arg}`"))),
        }
    }
    if let Some(api) = &api {
        if !api.starts_with("https://") && !api.starts_with("file://") {
            return Err(cli(format!(
                "--api takes the URL of a node, https://…, not `{api}`"
            )));
        }
    }
    let id = id.ok_or_else(|| {
        cli("`lucidc verify` takes the id of a deployed contract, ADDRESS.name".into())
    })?;
    if !names::contract_id(&id) {
        return Err(cli(format!(
            "`{id}` is not the id of a deployed contract, ADDRESS.name"
        )));
    }
    let text = read(&path)?;
    let mut setup = manifest::setup(&path, &text, None, false)?;
    let named = contract.is_none();
    // The contract of the manifest named by the id itself, deployed there (v0.17, step 17j), or
    // the one named as the id's name.
    let at_id = setup.contracts.iter().any(|(n, _)| *n == id);
    let name = contract.unwrap_or_else(|| match at_id {
        true => id.clone(),
        false => id.split_once('.').expect("an id").1.to_owned(),
    });
    if !setup.contracts.iter().any(|(n, _)| *n == name) {
        let all: Vec<String> = setup
            .contracts
            .iter()
            .map(|(n, _)| format!("`{n}`"))
            .collect();
        let (whose, hint) = if named {
            (
                format!(", the name of `{id}`"),
                format!("; `--contract NAME` gives the one deployed as `{id}`"),
            )
        } else {
            (String::new(), String::new())
        };
        return Err(cli(format!(
            "{} has no contract named `{name}`{whose}: its contracts are {}{hint}",
            path.display(),
            all.join(", ")
        )));
    }
    let manifest_mode = setup.emission;
    let (clarity, interface) = compiled(&setup, &name)?;
    let (base, served, body) = ask(&id, api.as_deref()).map_err(cli)?;
    let deployed = fetch::read(&id, &base, served, body.as_deref()).map_err(cli)?;
    let mut report = verify::Report::new(
        &id,
        &name,
        &deployed,
        &clarity,
        &interface,
        setup.version,
        manifest_mode,
    );
    // The same tokens in other bytes: another mode of the doc comments may give the bytes
    // deployed. A mode in which the project does not compile does not.
    if report.verdict == verify::Verdict::Equivalent {
        for mode in [docs::Mode::None, docs::Mode::Summary, docs::Mode::Full] {
            if mode == manifest_mode {
                continue;
            }
            setup.emission = mode;
            if compiled(&setup, &name).is_ok_and(|(other, _)| other == deployed.source) {
                report.identical_with(mode);
            }
        }
    }
    match format {
        Format::Json => println!("{}", report.json()),
        Format::Human => println!("{}", report.text(&path.display().to_string(), setup.pinned)),
    }
    Ok(report.verdict.status())
}

// The contract `name` of the project of `setup`, compiled as `lucidc build` compiles it, Clarinet
// apart: its Clarity, and its interface as the type checker infers it.
fn compiled(setup: &manifest::Setup, name: &str) -> Result<(String, Value), Failure> {
    let mut modules = crate::modules::Modules::default();
    let parsed = crate::gathered(manifest::read(setup, &mut modules))?;
    let contracts = crate::compile(
        parsed,
        &setup.deps,
        setup.version,
        Some(setup),
        &modules,
        usize::MAX,
    )?;
    let contract = contracts
        .into_iter()
        .find(|c| c.name == name)
        .expect("a contract of the manifest");
    Ok((contract.built.program.text, contract.interface))
}
