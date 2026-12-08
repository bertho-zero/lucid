// `lucidc deps add` and `lucidc deps check` (v0.15, step 15c-1): the Clarity dependencies of a
// project, fetched from a Stacks node. They are the only commands of the compiler that use the
// network, through curl, which `lucidc` runs as it runs Clarinet; `build`, `check` and `lsp` read
// the files that they write.
use crate::diagnostics::{Diagnostic, Stage};
use crate::{ast::Sexp, lexer::Lexer, manifest, names, validate, Failure};
use serde_json::Value;
use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const HELP: &str = "Usage: lucidc deps add ID [--api URL] [--manifest lucid.json]
       lucidc deps check [--api URL] [--manifest lucid.json]

`lucidc deps add ADDRESS.name` fetches a deployed contract from a Stacks node: its source,
written to deps/ADDRESS.name.clar beside the manifest, and its interface, written beside it
as .json, which types its results. Each contract that its source calls, but those that the
compiler knows, is fetched with it, with its epoch and its Clarity version but no
interface. Each one is added to the `dependencies` of the manifest, with the height of the
block that published it. A contract that the compiler knows, a contract that the node does
not have, and a source that does not declare what its interface says are refused: nothing
is written then.

`lucidc deps check` fetches the dependencies of the manifest again and compares them with
their files: the source byte for byte, the interface or the epoch and version, the height.
It writes nothing, and fails on a difference.

These are the only commands that use the network: they run curl, which must be in the
PATH. The other commands read the files that they write.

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

// A deployed contract, as the node serves it.
struct Fetched {
    id: String,
    source: String,
    publish_height: u64,
    // The interface, as served, and read.
    served: Vec<u8>,
    interface: Value,
}

// The node that serves `id`: the one given, or the API of Hiro on the network of its address.
fn node(id: &str, api: Option<&str>) -> String {
    match api {
        Some(api) => api.trim_end_matches('/').to_owned(),
        None if id.starts_with("ST") || id.starts_with("SN") => {
            "https://api.testnet.hiro.so".into()
        }
        None => "https://api.hiro.so".into(),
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
            std::io::ErrorKind::NotFound => "`lucidc deps` fetches with curl, which is not in \
                                             the PATH: install it (macOS and Windows 10 or later \
                                             ship it)"
                .to_owned(),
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

// The source and the interface of `id`, the source checked against the interface: the same
// public and read-only functions, with parameters of the same types.
fn fetch(id: &str, api: Option<&str>) -> Result<Fetched, String> {
    let (address, name) = id.split_once('.').expect("a contract id");
    let base = node(id, api);
    let missing = || format!("`{id}` is not deployed: {base} does not have it");
    let served =
        get(&format!("{base}/v2/contracts/interface/{address}/{name}"))?.ok_or_else(missing)?;
    let body = get(&format!(
        "{base}/v2/contracts/source/{address}/{name}?proof=0"
    ))?
    .ok_or_else(missing)?;
    let interface: Value = serde_json::from_slice(&served)
        .map_err(|e| format!("the interface of `{id}` from {base}: {e}"))?;
    let body: Value = serde_json::from_slice(&body)
        .map_err(|e| format!("the source of `{id}` from {base}: {e}"))?;
    let (Some(source), Some(publish_height)) =
        (body["source"].as_str(), body["publish_height"].as_u64())
    else {
        return Err(format!(
            "the answer for the source of `{id}` from {base} has no `source` or no \
             `publish_height`"
        ));
    };
    for key in ["epoch", "clarity_version"] {
        if !interface[key].is_string() {
            return Err(format!(
                "the interface of `{id}` from {base} has no `{key}`"
            ));
        }
    }
    let declared = names::Interface::from_clarity(source)
        .ok_or_else(|| format!("the source of `{id}` from {base} is not readable Clarity"))?;
    let typed = names::Interface::from_contract_interface(&interface)
        .map_err(|e| format!("the interface of `{id}` from {base}: {e}"))?;
    declared.typed_by(typed).map_err(|e| {
        let what = e.trim_start_matches("this interface does not match the source beside it: ");
        format!("the source of `{id}` from {base} does not match its interface: {what}")
    })?;
    Ok(Fetched {
        id: id.to_owned(),
        source: source.to_owned(),
        publish_height,
        served,
        interface,
    })
}

// The epoch and the Clarity version of a contract: the `.json` of a contract fetched because
// another one calls it, which no Lucid source calls, so that Lucid need not type it.
fn metadata(interface: &Value) -> String {
    let metadata = serde_json::json!({
        "epoch": interface["epoch"],
        "clarity_version": interface["clarity_version"],
    });
    format!("{metadata}\n")
}

// The contracts that a Clarity source names, `'ADDRESS.name` and `.name` (of its deployer), with
// a trait after them or not; not in a comment nor in a string.
fn references(source: &str, deployer: &str) -> BTreeSet<String> {
    fn walk(form: &Sexp, deployer: &str, out: &mut BTreeSet<String>) {
        if form.items.is_empty() {
            let text = form.text.as_str();
            let id = if let Some(qualified) = text.strip_prefix('\'') {
                qualified.split('.').take(2).collect::<Vec<_>>().join(".")
            } else if let Some(local) = text.strip_prefix('.') {
                format!("{deployer}.{}", local.split('.').next().unwrap_or(""))
            } else {
                String::new()
            };
            if validate::contract_id(&id) {
                out.insert(id);
            }
        }
        for item in &form.items {
            walk(item, deployer, out);
        }
    }
    let mut out = BTreeSet::new();
    let closed = format!("{source}\n}}");
    for form in Lexer::new(&closed).native_forms(0).unwrap_or_default() {
        walk(&form, deployer, &mut out);
    }
    out
}

// The text of a manifest and its dependencies. Its errors stand at their place in it (v0.16).
fn manifest(path: &Path) -> Result<(String, Vec<Value>), Failure> {
    let text = fs::read_to_string(path)
        .map_err(|e| Stage::Project.fail(format!("{}: {e}", path.display())))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| manifest::Refusal::json(&text, &e).at(path, &text))?;
    let dependencies = match value.get("dependencies") {
        None => vec![],
        Some(Value::Array(list)) => list.clone(),
        Some(_) => {
            let message = "`dependencies` is not a list".to_owned();
            let at = [manifest::key("dependencies")];
            return Err(manifest::value_error(path, &text, &at, message));
        }
    };
    Ok((text, dependencies))
}
// The path of the field `field` of the dependency `index` in the manifest.
fn field(index: usize, field: &str) -> [manifest::Step; 3] {
    [
        manifest::key("dependencies"),
        manifest::Step::Index(index),
        manifest::key(field),
    ]
}

fn add(path: &Path, id: &str, api: Option<&str>) -> Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let project = |message: String| Stage::Project.fail(message);
    if !validate::contract_id(id) {
        return Err(cli(format!(
            "`{id}` is not the id of a deployed contract, ADDRESS.name"
        )));
    }
    if let Some(reason) = names::provided(id) {
        return Err(cli(format!(
            "`{id}` is known to the compiler, and {reason}: a source imports it with no \
             dependency"
        )));
    }
    let (text, dependencies) = manifest(path)?;
    let mut seen: BTreeSet<String> = dependencies
        .iter()
        .filter_map(|d| d["name"].as_str().map(str::to_owned))
        .collect();
    if !seen.insert(id.to_owned()) {
        let message = format!(
            "`{id}` is already a dependency; `lucidc deps check` compares it with the deployed \
             contract"
        );
        let index = dependencies.iter().position(|d| d["name"] == id);
        let at = field(index.expect("a name of the dependencies"), "name");
        return Err(manifest::value_error(path, &text, &at, message));
    }
    // The contract, then each one that a fetched source names but those that the compiler knows
    // and those already there, with the contract that calls it.
    let mut queue = VecDeque::from([(id.to_owned(), None::<String>)]);
    let mut fetched = vec![];
    while let Some((next, caller)) = queue.pop_front() {
        let contract = fetch(&next, api).map_err(cli)?;
        let deployer = next.split_once('.').map_or("", |(address, _)| address);
        for called in references(&contract.source, deployer) {
            if names::provided(&called).is_none() && seen.insert(called.clone()) {
                queue.push_back((called, Some(next.clone())));
            }
        }
        fetched.push((contract, caller));
    }
    // Written once everything is fetched and checked: a refusal writes nothing.
    let root = path.parent().unwrap_or(Path::new(""));
    let write = |file: &Path, bytes: &[u8]| {
        fs::write(file, bytes).map_err(|e| project(format!("{}: {e}", file.display())))
    };
    let folder = root.join("deps");
    fs::create_dir_all(&folder).map_err(|e| project(format!("{}: {e}", folder.display())))?;
    let mut entries = vec![];
    let mut written = vec![];
    for (contract, caller) in &fetched {
        let source = format!("deps/{}.clar", contract.id);
        write(&root.join(&source), contract.source.as_bytes())?;
        let beside = root.join(format!("deps/{}.json", contract.id));
        match caller {
            None => write(&beside, &contract.served)?,
            Some(_) => write(&beside, metadata(&contract.interface).as_bytes())?,
        }
        entries.push(format!(
            "{{ \"name\": {}, \"source\": {}, \"publish_height\": {} }}",
            Value::from(contract.id.as_str()),
            Value::from(source.as_str()),
            contract.publish_height
        ));
        let called = caller
            .as_ref()
            .map_or(String::new(), |c| format!(", called by {c}"));
        written.push(format!(
            "{source}: {}, published at height {}{called}",
            contract.id, contract.publish_height
        ));
    }
    let edited = manifest::with_entries(&text, "dependencies", &entries).map_err(|e| {
        project(format!(
            "{}: {e}; add to its `dependencies`: {}",
            path.display(),
            entries.join(", ")
        ))
    })?;
    write(path, edited.as_bytes())?;
    for line in written {
        println!("{line}");
    }
    Ok(())
}

fn check(path: &Path, api: Option<&str>) -> Result<(), Failure> {
    let (text, dependencies) = manifest(path)?;
    let root = path.parent().unwrap_or(Path::new(""));
    let mut problems = vec![];
    let mut checked = 0;
    // A problem of a file of the dependency, without a position.
    let problem = |message: String| Diagnostic::error(Stage::Project, message);
    for (index, dependency) in dependencies.iter().enumerate() {
        let (Some(id), Some(source)) = (dependency["name"].as_str(), dependency["source"].as_str())
        else {
            continue;
        };
        // A contract of the same deployer, given by its name, is fetched from nowhere.
        if !validate::contract_id(id) {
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
                serde_json::from_str(&metadata(&contract.interface)).expect("written as JSON")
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
                let at = field(index, "publish_height");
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
        println!("{checked} {noun} of {}, as deployed", path.display());
        return Ok(());
    }
    Err(Failure(problems))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The contracts named in code, qualified or of the deployer, a trait after them or not;
    // not those of a comment or a string, nor a standard principal.
    #[test]
    fn a_source_names_the_contracts_it_calls() {
        let source = "(use-trait ft 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)\n\
            ;; 'SP000000000000000000002Q6VF78.in-a-comment\n\
            (define-constant NOTE \"'SP000000000000000000002Q6VF78.in-a-string\")\n\
            (define-read-only (f) (contract-call? .registry get u1))\n\
            (define-read-only (g) (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token get-balance tx-sender))\n\
            (define-read-only (h) (is-eq tx-sender 'SP000000000000000000002Q6VF78))";
        let found = references(source, "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00");
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            [
                "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token",
                "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard",
                "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.registry",
            ]
        );
    }
}
