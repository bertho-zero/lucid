// `lucidc deps add` and `lucidc deps check` (v0.15, step 15c-1): the Clarity dependencies of a
// project, fetched from a Stacks node. They are the only commands of the compiler that use the
// network, with `lucidc verify` and `lucidc import` (v0.17) and `lucidc abi diff` (v0.21), through
// curl, which `lucidc` runs as it runs Clarinet; `build`, `check` and `lsp` read the files that
// they write. What they decide, the node, the checks of its answers, what remains to fetch and
// what is written, is fetch.rs, which the playground shares (v0.16, step 16b-3), and the verdicts
// of `verify` and `abi diff` are verify.rs; here are the network and the disk.
use crate::diagnostics::{Diagnostic, Format, Stage};
use crate::{docs, fetch, import, manifest, names, verify, Failure};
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

These commands, `lucidc verify`, `lucidc import` and `lucidc abi diff` are the only ones
that use the network: they run curl, which must be in the PATH. The other commands read the
files that they write.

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
                 too; the same text deployed in another version of Clarity is different.
                 For a conversion, each change of its interface, breaking or compatible
                 as `lucidc abi diff` classes it
  converted   4  a conversion of the deployed contract by `lucidc import`, whose first
                 line, `// Imported from ADDRESS.name.`, names it: its interface is the
                 deployed one, each constant under the name that the import gave it. Its
                 bytes are not compared: lucidc wrote them, not the deployer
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
// deployed one fetched, and the verdict printed; its exit status, 0, 3, 2 or 4 (verify.rs,
// `Verdict`). The project compiles before anything is asked of the node: its errors and the pin
// cost no request. A conversion of the deployed contract (v0.21), whose first line names it, is
// compared by its interface, as the import's check compares it.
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
    let contract = compiled(&setup, &name)?;
    let (clarity, interface) = (contract.built.program.text, contract.interface);
    let (base, served, body) = ask(&id, api.as_deref()).map_err(cli)?;
    let deployed = fetch::read(&id, &base, served, body.as_deref()).map_err(cli)?;
    let shown = path.display().to_string();
    if import::project::provenance_id(&contract.source).as_deref() == Some(id.as_str()) {
        let sides = ("deployed contract", "Lucid");
        let changes = import::project::interface_changes(&interface, &deployed.interface, sides);
        let report =
            verify::Report::converted(&id, &name, &deployed, &clarity, changes, manifest_mode);
        match format {
            Format::Json => println!("{}", report.json()),
            Format::Human => println!("{}", report.text(&shown, setup.pinned)),
        }
        return Ok(report.verdict.status());
    }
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
            if compiled(&setup, &name).is_ok_and(|c| c.built.program.text == deployed.source) {
                report.identical_with(mode);
            }
        }
    }
    match format {
        Format::Json => println!("{}", report.json()),
        Format::Human => println!("{}", report.text(&shown, setup.pinned)),
    }
    Ok(report.verdict.status())
}

// The contract `name` of the project of `setup`, compiled as `lucidc build` compiles it, Clarinet
// apart: its source, its Clarity, and its interface as the type checker infers it.
fn compiled(setup: &manifest::Setup, name: &str) -> Result<crate::Contract, Failure> {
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
    Ok(contract)
}

pub const ABI_HELP: &str = "Usage: lucidc abi diff OLD NEW [--manifest lucid.json] [--api URL]
                       [--message-format human|json]

Compares two interfaces of a contract, to tell whether NEW can stand wherever OLD stood.
Each side is one of:
  ADDRESS.name  a deployed contract: the interface that the node serves, and the traits
                that its source implements
  FILE.json     an interface in Clarinet's format, as a node serves it or as `lucidc deps
                add` writes it beside a dependency; it does not say the traits
  FILE.luc      the contract of the project of the manifest whose source is that file,
                compiled as `lucidc build` compiles it, Clarinet apart, or the file alone
                when the manifest does not list it: the interface that the type checker
                infers, and the traits that it implements
A Clarity source does not give the result types of its functions: give its interface.

A change is breaking when a caller of OLD may fail on NEW: a public or read-only function
removed, its access changed, another number of parameters, a parameter whose new type does
not take what the old took, a result that the old type does not admit; a map, a variable or
a token removed or of another type. An item added, a parameter renamed or widened and a
result narrowed are compatible, and so is every change of a constant, which no other
contract nor transaction reads, and a trait no longer declared, since Clarity 7 admits a
contract where a trait is expected by the signatures of its functions alone. Private
functions are not compared.

The verdict, on standard output, then each change with its class, and the exit status:
  same        0  the same interface
  compatible  3  compatible changes only
  breaking    2  a breaking change
An error exits with 1.

`lucidc abi diff` uses the network for a deployed contract, as `lucidc deps` does, through
curl.

Options:
  --manifest PATH  the manifest of the project of a FILE.luc (default: lucid.json)
  --api URL        the node: https://… (default: https://api.hiro.so for an SP or SM
                   address, https://api.testnet.hiro.so for ST or SN), or file://… for a
                   copy of its answers on disk
  --message-format FORMAT
                   human (the default), or json: the verdict as one JSON object on
                   standard output, an error as the JSON diagnostics of every command
  -h, --help       print this help";

// A side of `lucidc abi diff`, as given.
enum Given {
    Deployed(String),
    Interface(PathBuf),
    Lucid(PathBuf),
}
// Its interface, and its traits when it says them.
type Read = (verify::Side, Value, Option<Vec<String>>);

// `lucidc abi diff OLD NEW` (v0.21): both sides read, the sources of Lucid compiled before
// anything is asked of the node, and the verdict printed; its exit status, 0, 3 or 2 (verify.rs,
// `AbiVerdict`).
pub fn abi(mut args: impl Iterator<Item = String>) -> Result<u8, Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let command = args.next().unwrap_or_default();
    match command.as_str() {
        "" | "-h" | "--help" => {
            println!("{ABI_HELP}");
            return Ok(0);
        }
        "diff" => {}
        _ => {
            return Err(cli(format!(
                "unknown command `abi {command}`: `lucidc abi diff OLD NEW`"
            )))
        }
    }
    let mut sides = vec![];
    let mut api = None;
    let mut manifest = None;
    let mut format = Format::Human;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| cli(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "--api" => api = Some(value()?),
            "--manifest" => manifest = Some(PathBuf::from(value()?)),
            // Read before the other arguments too (main.rs, `message_format`).
            "--message-format" => format = Format::parse(&value()?).map_err(cli)?,
            "-h" | "--help" => {
                println!("{ABI_HELP}");
                return Ok(0);
            }
            _ if sides.len() < 2 && !arg.starts_with('-') => sides.push(arg),
            _ => return Err(cli(format!("unknown argument for abi diff `{arg}`"))),
        }
    }
    if let Some(api) = &api {
        if !api.starts_with("https://") && !api.starts_with("file://") {
            return Err(cli(format!(
                "--api takes the URL of a node, https://…, not `{api}`"
            )));
        }
    }
    let [old, new] = <[String; 2]>::try_from(sides).map_err(|_| {
        cli(
            "`lucidc abi diff` takes two sides, OLD and NEW: each a deployed contract, \
             ADDRESS.name, an interface, FILE.json, or a Lucid source, FILE.luc"
                .into(),
        )
    })?;
    let given = |arg: &str| -> Result<Given, Failure> {
        if names::contract_id(arg) {
            return Ok(Given::Deployed(arg.to_owned()));
        }
        match Path::new(arg).extension().and_then(|e| e.to_str()) {
            Some("luc") => Ok(Given::Lucid(arg.into())),
            Some("json") => Ok(Given::Interface(arg.into())),
            Some("clar") => Err(cli(format!(
                "{arg}: a Clarity source does not give the result types of its functions: give \
                 its interface, FILE.json"
            ))),
            _ => Err(cli(format!(
                "`{arg}` is neither the id of a deployed contract, ADDRESS.name, nor an \
                 interface, FILE.json, nor a Lucid source, FILE.luc"
            ))),
        }
    };
    let (old, new) = ((given(&old)?, old), (given(&new)?, new));
    // The sources of Lucid first, then the files, then the node.
    let mut read: [Option<Read>; 2] = [None, None];
    for pass in 0..3 {
        for (i, (side, input)) in [&old, &new].into_iter().enumerate() {
            let done = match (pass, side) {
                (0, Given::Lucid(file)) => lucid(input, file, manifest.as_deref())?,
                (1, Given::Interface(file)) => interface(input, file)?,
                (2, Given::Deployed(id)) => deployed(id, api.as_deref()).map_err(cli)?,
                _ => continue,
            };
            read[i] = Some(done);
        }
    }
    let [Some(old), Some(new)] = read else {
        unreachable!("each side read")
    };
    let report = verify::AbiReport::new((old.0, &old.1, old.2), (new.0, &new.1, new.2));
    match format {
        Format::Json => println!("{}", report.json()),
        Format::Human => println!("{}", report.text()),
    }
    Ok(report.verdict.status())
}
// A deployed contract: the interface that the node serves, and the traits of its source.
fn deployed(id: &str, api: Option<&str>) -> Result<Read, String> {
    let contract = fetch(id, api)?;
    let deployer = id.split_once('.').map(|(address, _)| address);
    let traits = verify::implemented(&contract.source, deployer);
    let side = verify::Side {
        input: id.to_owned(),
        kind: "deployed",
        contract: Some(id.to_owned()),
    };
    Ok((side, contract.interface, Some(traits)))
}
// An interface in Clarinet's format; it does not say the traits.
fn interface(input: &str, file: &Path) -> Result<Read, Failure> {
    let text = read(file)?;
    let value = serde_json::from_str::<Value>(&text)
        .ok()
        .filter(|v| v["functions"].is_array())
        .ok_or_else(|| {
            Stage::Project.fail(format!(
                "{input}: not an interface in Clarinet's format, which lists the `functions` of \
                 the contract"
            ))
        })?;
    let side = verify::Side {
        input: input.to_owned(),
        kind: "interface",
        contract: None,
    };
    Ok((side, value, None))
}
// A Lucid source: the contract of the manifest whose source it is, compiled in its project, or
// the file alone when no manifest lists it; the interface that the type checker infers, and the
// traits that its Clarity implements. A contract deployed at its id implements those of its
// deployer under it.
fn lucid(input: &str, file: &Path, manifest: Option<&Path>) -> Result<Read, Failure> {
    let canonical = |p: &Path| fs::canonicalize(p).ok();
    let wanted = fs::canonicalize(file).map_err(|e| Stage::Cli.fail(format!("{input}: {e}")))?;
    let path = manifest.map_or_else(|| PathBuf::from("lucid.json"), Path::to_owned);
    let mut found = None;
    if manifest.is_some() || path.exists() {
        let text = read(&path)?;
        let setup = manifest::setup(&path, &text, None, false)?;
        let named = (setup.contracts.iter())
            .find(|(_, source)| canonical(source).as_ref() == Some(&wanted))
            .map(|(name, _)| name.clone());
        if let Some(name) = named {
            found = Some(compiled(&setup, &name)?);
        }
    }
    let contract = match found {
        Some(contract) => contract,
        None => {
            let mut modules = crate::modules::Modules::default();
            let version = crate::clarity_version(crate::EPOCH).expect("the target");
            let (contracts, ..) =
                crate::compile_input(file, None, vec![], version, docs::Mode::None, &mut modules)?;
            contracts.into_iter().next().expect("the input")
        }
    };
    let deployer = contract.name.split_once('.').map(|(address, _)| address);
    let traits = verify::implemented(&contract.built.program.text, deployer);
    let side = verify::Side {
        input: input.to_owned(),
        kind: "lucid",
        contract: Some(contract.name.clone()),
    };
    Ok((side, contract.interface, Some(traits)))
}
