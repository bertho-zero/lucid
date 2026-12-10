use crate::{
    clarinet::{self, document, Lints, Reported, Validated},
    diagnostics::Stage,
    names::{contract_id, valid_name},
    Failure,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

// When to stop Clarinet (v0.15): the language server stops a run when a newer save of the same
// scope arrives, or when it ends; the commands never stop it.
pub type Stop<'a> = Option<&'a dyn Fn() -> bool>;
// The output of `command`; `None` when `stop` says to stop it first: then killed and waited for,
// so that it leaves no process.
fn run(command: &mut Command, stop: Stop) -> std::io::Result<Option<Output>> {
    let Some(stop) = stop else {
        return command.output().map(Some);
    };
    // Its output read while it runs, so that a full pipe never blocks it.
    fn drain(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut bytes = vec![];
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (stdout, stderr) = (drain(child.stdout.take()), drain(child.stderr.take()));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(Some(Output {
                    status,
                    stdout: stdout.join().unwrap_or_default(),
                    stderr: stderr.join().unwrap_or_default(),
                }))
            }
            Ok(None) if !stop() => std::thread::sleep(std::time::Duration::from_millis(1)),
            // Stopped, or not to be waited for: its readers end with its pipes.
            other => {
                let _ = child.kill();
                child.wait()?;
                return other.map(|_| None);
            }
        }
    }
}

type Result<T> = std::result::Result<T, String>;
// The address that deploys the contracts of a build in the simnet of Clarinet: the account
// `deployer` of the settings that `clarinet new` writes.
const SIMNET_DEPLOYER: &str = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM";
fn local_contract(manifest: &mut String, name: &str, epoch: &str, clarity: Option<u8>) {
    manifest.push_str(&format!(
        "\n[contracts.{name}]\npath = \"contracts/{name}.clar\"\n"
    ));
    if let Some(version) = clarity {
        manifest.push_str(&format!("clarity_version = {version}\n"));
    }
    manifest.push_str(&format!("epoch = \"{epoch}\"\n"));
}
// The epoch and the version of Clarity a dependency was deployed with, read from the file
// Clarinet keeps beside a requirement: {"epoch":"Epoch24","clarity_version":"Clarity2"}.
// An already deployed contract keeps its version for ever: BNS-V2 stays a Clarity 2 contract.
fn deployment(path: &Path) -> Result<(String, u8)> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let read = || {
        let value: Value = serde_json::from_str(&text).ok()?;
        let version = value["clarity_version"].as_str()?.strip_prefix("Clarity")?;
        let version = version.parse().ok().filter(|v| (1..=7).contains(v))?;
        // Epoch2_05 is 2.05; every other epoch is written as two digits, Epoch24 for 2.4.
        let epoch = value["epoch"].as_str()?.strip_prefix("Epoch")?;
        let (major, minor) = epoch
            .split_once('_')
            .or_else(|| (epoch.len() == 2 && epoch.is_ascii()).then(|| epoch.split_at(1)))?;
        (digits(major) && digits(minor)).then(|| (format!("{major}.{minor}"), version))
    };
    read().ok_or_else(|| {
        format!(
            "{}: invalid dependency metadata; expected form: \
             {{\"epoch\":\"Epoch24\",\"clarity_version\":\"Clarity2\"}} (Clarity 1 to 7)",
            path.display()
        )
    })
}
pub fn copy_file(from: &Path, to: &Path) -> Result<()> {
    fs::copy(from, to).map_err(|e| format!("{} → {}: {e}", from.display(), to.display()))?;
    Ok(())
}
fn dependency(dir: &Path, manifest: &mut String, id: &str, path: &Path, epoch: &str) -> Result<()> {
    if id.contains('.') {
        if !contract_id(id) {
            return Err(format!("invalid dependency identifier `{id}`"));
        }
        // A deployed contract whose files are missing: `lucidc deps add` fetches them (v0.15).
        for file in [path.to_owned(), path.with_extension("json")] {
            if !file.exists() {
                return Err(format!(
                    "{}: missing; `lucidc deps add {id}` fetches the source and the interface of \
                     the deployed contract",
                    file.display()
                ));
            }
        }
        let cache = dir.join(".cache/requirements");
        fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
        copy_file(path, &cache.join(format!("{id}.clar")))?;
        copy_file(
            &path.with_extension("json"),
            &cache.join(format!("{id}.json")),
        )?;
        manifest.push_str(&format!(
            "\n[[project.requirements]]\ncontract_id = \"{id}\"\n"
        ));
    } else {
        if !valid_name(id) {
            return Err(format!("invalid dependency name `{id}`"));
        }
        // Without metadata, a local dependency is deployed like the contracts of the build.
        let metadata = path.with_extension("json");
        if metadata.is_file() {
            let (epoch, version) = deployment(&metadata)?;
            local_contract(manifest, id, &epoch, Some(version));
        } else {
            local_contract(manifest, id, epoch, None);
        }
        copy_file(path, &dir.join(format!("contracts/{id}.clar")))?;
    }
    Ok(())
}
// Where Clarinet reads the Clarity of a contract of the build: `contracts/NAME.clar`, or, for one
// deployed at the id of a contract that the project replaces (v0.17, step 17j), the source of that
// requirement in Clarinet's cache, `.cache/requirements/ID.clar`.
fn checked_file(dir: &Path, name: &str) -> PathBuf {
    if contract_id(name) {
        dir.join(".cache/requirements").join(format!("{name}.clar"))
    } else {
        dir.join("contracts").join(format!("{name}.clar"))
    }
}
// A contract of the build deployed at an id, `SP….name` (v0.17, step 17j): given to Clarinet as a
// requirement, as a deployed dependency is, its source in the cache the Clarity compiled
// (`write_contracts`), deployed in the target's epoch and version. Clarinet's simnet deploys a
// requirement at its id, its address the sender; it lints none, and reports no error of one.
fn at_id(dir: &Path, manifest: &mut String, id: &str, epoch: &str) -> Result<()> {
    let cache = dir.join(".cache/requirements");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let version = crate::clarity_version(epoch)?;
    let metadata = format!(
        "{{\"epoch\":\"Epoch{}\",\"clarity_version\":\"Clarity{version}\"}}\n",
        epoch.replace('.', "")
    );
    let path = cache.join(format!("{id}.json"));
    fs::write(&path, metadata).map_err(|e| format!("{}: {e}", path.display()))?;
    manifest.push_str(&format!(
        "\n[[project.requirements]]\ncontract_id = \"{id}\"\n"
    ));
    Ok(())
}
// The simnet plan of the check (v0.18, step 18e), where Clarinet reads it: its chain is that of
// mainnet, as far as the project gives it. Clarinet generates the plan; lucidc then gives each
// address that publishes a contract a genesis wallet funded as Clarinet's `deployer`, and orders
// the publishes of each epoch: the requirements by their height on mainnet (`publish_height`), one
// without a height first, a SIP trait that lucidc ships, unless it needs another (`needed_heights`);
// the contracts of the project after them, in Clarinet's order. Clarinet orders the requirements
// by the dependencies that its detector finds, which misses a contract given to a trait parameter
// through a constant, and funds no address but its own accounts, where a dependency may pay at
// deployment.
const PLAN: &str = "deployments/default.simnet-plan.yaml";
// The heights of the requirements, with one for each requirement without a height that needs
// another deployed before it (v0.18, step 18f): a contract that Clarinet fetches from Hiro's API
// because a dependency calls it, which the manifest does not record (the original of a contract
// that the project converts at its id, called back by a dependency). It takes the height of the
// last requirement that its source needs (`fetch::needed`, as Clarinet orders a deployment), so
// that it comes after them, and Clarinet's order, which put it after what its detector found,
// decides between equal heights; one that needs none with a height, a SIP trait that lucidc ships,
// stays first. `sources`: the id and the Clarity of each requirement without a height.
fn needed_heights(sources: &[(String, String)], order: &Order) -> BTreeMap<String, u64> {
    let mut heights = order.heights.clone();
    let needs: Vec<(&str, BTreeSet<String>)> = sources
        .iter()
        .filter(|(id, _)| !heights.contains_key(id) && !order.own.contains(id))
        .map(|(id, source)| {
            let deployer = id.split_once('.').map(|(address, _)| address);
            (id.as_str(), crate::fetch::needed(source, deployer))
        })
        .collect();
    // One may need another: to a fixed point, the heights only growing.
    loop {
        let mut grown = false;
        for (id, needed) in &needs {
            let last = needed.iter().filter_map(|n| heights.get(n)).max().copied();
            if let Some(h) = last.filter(|h| heights.get(*id).is_none_or(|old| old < h)) {
                heights.insert((*id).to_owned(), h);
                grown = true;
            }
        }
        if !grown {
            return heights;
        }
    }
}
// The Clarity of each requirement of the workspace `dir` that has no height, as Clarinet keeps it
// in its cache, the contracts that it fetched included.
fn unranked_sources(dir: &Path, order: &Order) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(dir.join(".cache/requirements")) else {
        return vec![];
    };
    let mut sources: Vec<(String, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let id = path
                .file_name()?
                .to_str()?
                .strip_suffix(".clar")?
                .to_owned();
            if order.heights.contains_key(&id) || order.own.contains(&id) || !contract_id(&id) {
                return None;
            }
            Some((id, fs::read_to_string(&path).ok()?))
        })
        .collect();
    sources.sort();
    sources
}
// How the publishes of an epoch are ordered: the contracts of the project, `own`, by their ids,
// and the height of each dependency that the manifest gives.
struct Order<'a> {
    own: BTreeSet<String>,
    heights: &'a BTreeMap<String, u64>,
}
impl Order<'_> {
    // A requirement without a height, those with one by their height, then a contract of the
    // project. A requirement is any other publish: a dependency, a SIP trait, or a contract that
    // Clarinet adds because a dependency calls it.
    fn rank(&self, id: &str) -> (u8, u64) {
        match self.heights.get(id) {
            _ if self.own.contains(id) => (2, 0),
            Some(height) => (1, *height),
            None => (0, 0),
        }
    }
}
// The plan that Clarinet 4.2.0 generated, `text`, edited as above. It is read line by line, as
// Clarinet writes it: any other line is refused, never guessed at.
fn edit_plan(text: &str, order: &Order) -> Result<String> {
    let lines: Vec<&str> = text.lines().collect();
    let refused = |at: usize| {
        let line = lines.get(at).copied().unwrap_or("the end of the file");
        format!(
            "{PLAN}, line {}: not what Clarinet 4.2.0 writes there, `{line}`; the plan is \
             not edited",
            at + 1
        )
    };
    let expect = |at: usize, line: &str| {
        if lines.get(at) == Some(&line) {
            Ok(at + 1)
        } else {
            Err(refused(at))
        }
    };
    // The lines of the entry that starts at `at`: those below it indented by `indent`.
    let entry = |at: usize, indent: &str| {
        (at + 1..lines.len())
            .find(|&i| !lines[i].starts_with(indent))
            .unwrap_or(lines.len())
    };
    let genesis = lines.iter().position(|l| *l == "genesis:");
    // The wallets: a name, an address, then the balances.
    let mut at = expect(genesis.map_or(lines.len(), |g| g + 1), "  wallets:")?;
    let mut addresses = BTreeSet::new();
    let mut funded = None;
    while let Some(name) = lines.get(at).and_then(|l| l.strip_prefix("  - name: ")) {
        let address = (lines.get(at + 1))
            .and_then(|l| l.strip_prefix("    address: "))
            .ok_or_else(|| refused(at + 1))?;
        let end = entry(at, "    ");
        addresses.insert(address);
        if name == "deployer" {
            funded = Some(&lines[at + 2..end]);
        }
        at = end;
    }
    let wallets = at;
    let funded = funded.ok_or_else(|| refused(wallets))?;
    at = expect(at, "  contracts:")?;
    while lines.get(at).is_some_and(|l| l.starts_with("  - ")) {
        at += 1;
    }
    at = expect(expect(at, "plan:")?, "  batches:")?;
    let start = at;
    // The batches: their epoch, and their publishes, each its id and its lines.
    type Publish<'a> = (String, &'a [&'a str]);
    let mut batches: Vec<(&str, Vec<Publish>)> = vec![];
    while at < lines.len() {
        at = expect(at, &format!("  - id: {}", batches.len()))?;
        at = expect(at, "    transactions:")?;
        let mut publishes = vec![];
        while lines.get(at) == Some(&"    - transaction-type: emulated-contract-publish") {
            let end = entry(at, "      ");
            let publish = &lines[at..end];
            // A value that YAML would read as another type is quoted.
            let value = |key: &str| {
                let found = publish.iter().find_map(|l| l.strip_prefix(key));
                found.map(|v| v.trim_matches('\''))
            };
            let sender = value("      emulated-sender: ").ok_or_else(|| refused(at))?;
            let name = value("      contract-name: ").ok_or_else(|| refused(at))?;
            let id = format!("{sender}.{name}");
            if !contract_id(&id) {
                return Err(refused(at));
            }
            publishes.push((id, publish));
            at = end;
        }
        let epoch = (lines.get(at))
            .and_then(|l| l.strip_prefix("    epoch: "))
            .filter(|_| !publishes.is_empty())
            .ok_or_else(|| refused(at))?;
        batches.push((epoch, publishes));
        at += 1;
    }
    // The publishes of each epoch in their order, then back into its batches, whose sizes are
    // kept.
    let mut edited = vec![];
    let mut first = 0;
    while first < batches.len() {
        let epoch = batches[first].0;
        let next = (first..batches.len())
            .find(|&i| batches[i].0 != epoch)
            .unwrap_or(batches.len());
        let mut publishes: Vec<_> = batches[first..next]
            .iter()
            .flat_map(|(_, p)| p.iter())
            .collect();
        publishes.sort_by_key(|(id, _)| order.rank(id));
        let mut publishes = publishes.into_iter();
        for (_, batch) in &batches[first..next] {
            let batch: Vec<_> = publishes.by_ref().take(batch.len()).collect();
            edited.push((epoch, batch));
        }
        first = next;
    }
    // A wallet for each address that publishes and has none, in the order of the plan.
    let mut out: Vec<String> = lines[..wallets].iter().map(|l| l.to_string()).collect();
    let publishers = edited.iter().flat_map(|(_, p)| p.iter());
    let mut count = 0;
    for (id, _) in publishers {
        let (address, _) = id.split_once('.').expect("a contract id");
        if addresses.insert(address) {
            count += 1;
            out.push(format!("  - name: dependency_{count}"));
            out.push(format!("    address: {address}"));
            out.extend(funded.iter().map(|l| l.to_string()));
        }
    }
    out.extend(lines[wallets..start].iter().map(|l| l.to_string()));
    for (n, (epoch, publishes)) in edited.iter().enumerate() {
        out.push(format!("  - id: {n}"));
        out.push("    transactions:".into());
        out.extend(
            publishes
                .iter()
                .flat_map(|(_, p)| p.iter().map(|l| l.to_string())),
        );
        out.push(format!("    epoch: {epoch}"));
    }
    Ok(out.join("\n") + "\n")
}
// Generates the plan of the check in the workspace `dir`, then edits it (`edit_plan`).
fn plan(dir: &Path, tool: &Path, order: &Order, stop: Stop) -> std::result::Result<(), Failure> {
    let clarinet = |e: String| Stage::Clarinet.fail(e);
    let generated = run(
        Command::new(tool)
            .args(["deployments", "generate", "--simnet"])
            .current_dir(dir),
        stop,
    )
    .map_err(|e| clarinet(e.to_string()))?
    .ok_or_else(stopped)?;
    if !generated.status.success() {
        return Err(clarinet(format!(
            "Clarinet did not generate the plan of the check: {}",
            String::from_utf8_lossy(&generated.stderr).trim()
        )));
    }
    let path = dir.join(PLAN);
    let text = fs::read_to_string(&path).map_err(|e| clarinet(format!("{PLAN}: {e}")))?;
    let heights = needed_heights(&unranked_sources(dir, order), order);
    let order = Order {
        own: order.own.clone(),
        heights: &heights,
    };
    let edited = edit_plan(&text, &order).map_err(clarinet)?;
    fs::write(&path, edited).map_err(|e| clarinet(format!("{PLAN}: {e}")))
}
fn write_contracts(dir: &Path, contracts: &[impl Validated], annotations: bool) -> Result<()> {
    for contract in contracts {
        let path = checked_file(dir, contract.name());
        fs::write(&path, &document(contract, annotations).text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
// Runs `clarinet check` on the workspace, in the chain of the plan on disk (`plan`): the lints of
// the contracts written in Lucid when it accepts them, or its errors, read and placed as the
// playground places them (clarinet.rs).
fn check(
    dir: &Path,
    tool: &Path,
    contracts: &[impl Validated],
    deps: &[(String, PathBuf)],
    annotations: bool,
    stop: Stop,
) -> std::result::Result<Lints, Failure> {
    let kind = clarinet::kind(annotations);
    let output = run(
        Command::new(tool)
            .args(["check", "--output", "json", "--use-on-disk-deployment-plan"])
            .current_dir(dir),
        stop,
    )
    .map_err(|e| Stage::Clarinet.fail(e.to_string()))?
    .ok_or_else(stopped)?;
    let report: Value = serde_json::from_slice(&output.stdout).map_err(|_| {
        Stage::Clarinet.fail(format!(
            "Clarinet ({kind}): {} {}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        ))
    })?;
    let reported = Reported::of_report(&report);
    if output.status.success() && report["success"] == true {
        if annotations {
            return Ok(Lints::new());
        }
        return Ok(clarinet::lints(&reported, contracts));
    }
    let read = |r: &Reported| fs::read_to_string(dir.join(r.file)).unwrap_or_default();
    let messages = clarinet::errors(&reported, contracts, deps, annotations, read);
    if !messages.is_empty() {
        return Err(Failure(messages));
    }
    Err(Stage::Clarinet.fail(format!(
        "validation failed ({kind}): {}",
        silent_failure(&output.stderr, &report)
    )))
}
// What a check that fails without an error says (step 17h): Clarinet's own words, if any, and its
// report. With the plan on disk (v0.18), Clarinet reports the error of every contract that it
// publishes, a dependency included, which it did not when it computed the plan itself.
fn silent_failure(stderr: &[u8], report: &Value) -> String {
    let mut message = "Clarinet refuses the deployment without an error".to_owned();
    let said = String::from_utf8_lossy(stderr);
    if !said.trim().is_empty() {
        message.push_str(&format!("; Clarinet says: {}", said.trim()));
    }
    message.push_str(&format!("; its report: {report}"));
    message
}

// The `[linter]` section of the Clarinet.toml of a build: the lints of the contracts written in
// Lucid only, as lint.rs sets them (`clarinet_lints`, which the playground gives its check too).
fn linter(contracts: &[impl Validated]) -> String {
    let files: Vec<String> = contracts
        .iter()
        .filter(|c| !contract_id(c.name()))
        .map(|c| format!("\"contracts/{}.clar\"", c.name()))
        .collect();
    let mut out = format!(
        "\n[linter]\ninclude = [{}]\n\n[linter.lints]\n",
        files.join(", ")
    );
    for (lint, on) in crate::lint::clarinet_lints() {
        out.push_str(&format!("{lint} = {on}\n"));
    }
    out
}
// A run that the language server stopped: its result is never shown.
fn stopped() -> Failure {
    Stage::Clarinet.fail("Clarinet stopped")
}
// Only real generated contracts are left in this private workspace on success. Gives the
// workspace, and the lints of Clarinet on each Lucid contract. `heights`: the height that
// published each dependency on mainnet, which the manifest records (v0.18). `setup`: where the
// contracts and the dependencies are given, the command line or the manifest, for the errors of
// their names and of the files of the dependencies.
#[allow(clippy::too_many_arguments)]
pub fn validate(
    tool: &Path,
    epoch: &str,
    contracts: &[impl Validated],
    deps: &[(String, PathBuf)],
    heights: &BTreeMap<String, u64>,
    work: &Path,
    setup: Stage,
    stop: Stop,
) -> std::result::Result<(PathBuf, Lints), Failure> {
    let clarinet = |e: String| Stage::Clarinet.fail(e);
    let tool = if tool.components().count() > 1 {
        fs::canonicalize(tool).map_err(|e| clarinet(format!("{}: {e}", tool.display())))?
    } else {
        tool.to_owned()
    };
    let version = run(Command::new(&tool).arg("--version"), stop)
        .map_err(|e| clarinet(format!("Clarinet required ({e}); use --clarinet PATH")))?
        .ok_or_else(stopped)?;
    if !version.status.success()
        || String::from_utf8_lossy(&version.stdout).trim() != "clarinet 4.2.0"
    {
        return Err(clarinet(
            "this edition of the compiler targets Clarinet 4.2.0".into(),
        ));
    }
    let scaffold = run(
        Command::new(&tool)
            .args(["new", "workspace"])
            .current_dir(work),
        stop,
    )
    .map_err(|e| clarinet(e.to_string()))?
    .ok_or_else(stopped)?;
    if !scaffold.status.success() {
        return Err(clarinet(
            String::from_utf8_lossy(&scaffold.stderr).into_owned(),
        ));
    }
    let dir = work.join("workspace");
    let mut names = BTreeSet::new();
    let mut manifest =
        String::from("[project]\nname = \"lucid-project\"\ncache_dir = \"./.cache\"\n");
    for c in contracts {
        let id = contract_id(c.name());
        if !valid_name(c.name()) && !id {
            return Err(setup.fail(format!("invalid deployment name `{}`", c.name())));
        }
        if !names.insert(c.name()) {
            return Err(setup.fail(format!("duplicate contract `{}`", c.name())));
        }
        if id {
            at_id(&dir, &mut manifest, c.name(), epoch).map_err(clarinet)?;
        } else {
            local_contract(&mut manifest, c.name(), epoch, None);
        }
    }
    let built = names.clone();
    for (id, path) in deps {
        if !names.insert(id) {
            return Err(setup.fail(format!("duplicate dependency `{id}`")));
        }
        // A deployed contract at the id that a contract of the build takes in the simnet (v0.17),
        // fetched because another dependency names it: an earlier version. Clarinet would refuse
        // the two; the contract being built stands there, and the dependency that names it back
        // gets it.
        let replaced = id
            .strip_prefix(SIMNET_DEPLOYER)
            .and_then(|rest| rest.strip_prefix('.'))
            .is_some_and(|name| built.contains(name));
        if replaced {
            continue;
        }
        dependency(&dir, &mut manifest, id, path, epoch).map_err(|e| setup.fail(e))?;
    }
    // The SIP traits that the compiler ships (v0.15), given to Clarinet when a contract of the
    // build or a dependency names one: in its cache, offline, and as a requirement.
    let sources: Vec<String> = deps
        .iter()
        .filter_map(|(_, path)| fs::read_to_string(path).ok())
        .collect();
    for (id, source, metadata) in crate::names::SHIPPED {
        let named = contracts
            .iter()
            .any(|c| c.built().program.text.contains(id))
            || sources.iter().any(|s| s.contains(id));
        if !named || names.contains(id) {
            continue;
        }
        let cache = dir.join(".cache/requirements");
        fs::create_dir_all(&cache).map_err(|e| clarinet(e.to_string()))?;
        fs::write(cache.join(format!("{id}.clar")), source).map_err(|e| clarinet(e.to_string()))?;
        fs::write(cache.join(format!("{id}.json")), metadata)
            .map_err(|e| clarinet(e.to_string()))?;
        manifest.push_str(&format!(
            "\n[[project.requirements]]\ncontract_id = \"{id}\"\n"
        ));
    }
    manifest.push_str(&linter(contracts));
    fs::write(dir.join("Clarinet.toml"), manifest).map_err(|e| clarinet(e.to_string()))?;
    write_contracts(&dir, contracts, false).map_err(clarinet)?;
    // The contracts of the Clarinet project: those of the build, and the local dependencies,
    // which the deployer publishes.
    let locals = deps
        .iter()
        .map(|(id, _)| id.as_str())
        .filter(|id| !id.contains('.'));
    let own = (built.iter().copied().chain(locals))
        .map(|name| match contract_id(name) {
            true => name.to_owned(),
            false => format!("{SIMNET_DEPLOYER}.{name}"),
        })
        .collect();
    plan(&dir, &tool, &Order { own, heights }, stop)?;
    let lints = check(&dir, &tool, contracts, deps, false, stop)?;
    if contracts
        .iter()
        .any(|c| c.built().program.text != c.built().probe.text)
    {
        write_contracts(&dir, contracts, true).map_err(clarinet)?;
        check(&dir, &tool, contracts, deps, true, stop)?;
        write_contracts(&dir, contracts, false).map_err(clarinet)?;
    }
    Ok((dir, lints))
}

#[cfg(test)]
mod tests {
    use super::{deployment, edit_plan, needed_heights, silent_failure, Order};
    use std::collections::BTreeMap;
    use std::io::Write;
    fn read(text: &str) -> Result<(String, u8), String> {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(text.as_bytes()).unwrap();
        deployment(file.path())
    }
    #[test]
    fn dependency_metadata_gives_the_epoch_and_the_version_of_clarity() {
        for (epoch, version, expected) in [
            ("Epoch20", 1, "2.0"),
            ("Epoch2_05", 1, "2.05"),
            ("Epoch21", 2, "2.1"),
            ("Epoch24", 2, "2.4"),
            ("Epoch25", 2, "2.5"),
            ("Epoch30", 3, "3.0"),
            ("Epoch33", 4, "3.3"),
            ("Epoch40", 6, "4.0"),
            ("Epoch41", 7, "4.1"),
        ] {
            let text =
                format!("{{\"epoch\":\"{epoch}\",\"clarity_version\":\"Clarity{version}\"}}");
            assert_eq!(read(&text), Ok((expected.to_owned(), version)), "{text}");
        }
        for text in [
            "",
            "[]",
            "{}",
            "{\"epoch\":\"Epoch24\"}",
            "{\"clarity_version\":\"Clarity2\"}",
            "{\"epoch\":\"2.4\",\"clarity_version\":\"Clarity2\"}",
            "{\"epoch\":\"Epoch24\",\"clarity_version\":2}",
            "{\"epoch\":\"Epoch24\",\"clarity_version\":\"Clarity0\"}",
            "{\"epoch\":\"Epoch24\",\"clarity_version\":\"Clarity8\"}",
            "{\"epoch\":\"Epoch2\",\"clarity_version\":\"Clarity2\"}",
            "{\"epoch\":\"Epoch2x\",\"clarity_version\":\"Clarity2\"}",
            "{\"epoch\":\"Epoch_05\",\"clarity_version\":\"Clarity2\"}",
            "{\"epoch\":\"Epoché\",\"clarity_version\":\"Clarity2\"}",
        ] {
            let error = read(text).unwrap_err();
            assert!(
                error.contains("invalid dependency metadata"),
                "{text}: {error}"
            );
        }
    }
    // A check that fails without an error (step 17h): Clarinet's words, then its report.
    #[test]
    fn a_silent_failure_gives_what_clarinet_said() {
        let report = serde_json::json!({"success": false, "diagnostics": {}});
        let message = silent_failure(b"error: boom\n", &report);
        assert_eq!(
            message,
            format!(
                "Clarinet refuses the deployment without an error; Clarinet says: error: boom; \
                 its report: {report}"
            )
        );
        let quiet = silent_failure(b"", &report);
        assert_eq!(
            quiet,
            format!("Clarinet refuses the deployment without an error; its report: {report}")
        );
    }
    // A plan as Clarinet 4.2.0 writes it: its genesis, then batches of publishes by epoch.
    const D: &str = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM";
    const A: &str = "SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR";
    const T: &str = "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE";
    fn publish(sender: &str, name: &str) -> String {
        let path = if sender == D {
            format!("contracts/{name}.clar")
        } else {
            format!(">-\n        .cache/requirements/{sender}.{name}.clar")
        };
        format!(
            "    - transaction-type: emulated-contract-publish\n      contract-name: {name}\n      \
             emulated-sender: {sender}\n      path: {path}\n      clarity-version: 2\n"
        )
    }
    fn plan(batches: &[(&str, &[(&str, &str)])]) -> String {
        let mut text = format!(
            "id: 0\nname: >-\n  Simulated deployment\nnetwork: simnet\ngenesis:\n  wallets:\n  - \
             name: deployer\n    address: {D}\n    balance: \"100000000000000\"\n    sbtc-balance: \
             \"1000000000\"\n  - name: faucet\n    address: STNHKEPYEPJ8ET55ZZ0M5A34J0R3N5FM2CMMMAZ6\n    \
             balance: \"100000000000000\"\n    sbtc-balance: \"1000000000\"\n  contracts:\n  - genesis\n  \
             - pox-4\nplan:\n  batches:\n"
        );
        for (n, (epoch, publishes)) in batches.iter().enumerate() {
            text.push_str(&format!("  - id: {n}\n    transactions:\n"));
            for (sender, name) in *publishes {
                text.push_str(&publish(sender, name));
            }
            text.push_str(&format!("    epoch: \"{epoch}\"\n"));
        }
        text
    }
    // The plan of the check (v0.18): a wallet funded as the deployer for each address that
    // publishes and has none; in each epoch, a requirement without a height first, the others by
    // their height, the contracts of the project after them in Clarinet's order, the batches of
    // the epoch keeping their sizes; anything else refused.
    #[test]
    fn the_plan_of_the_check_funds_and_orders_the_requirements() {
        let heights: BTreeMap<String, u64> = [
            (format!("{A}.token"), 30),
            (format!("{A}.pool"), 20),
            (format!("{A}.oracle"), 10),
            (format!("{A}.vault"), 40),
        ]
        .into_iter()
        .collect();
        let own = [format!("{D}.main"), format!("{D}.helper")]
            .into_iter()
            .collect();
        let order = Order {
            own,
            heights: &heights,
        };
        let generated = plan(&[
            ("2.1", &[(A, "token"), (T, "sip-010-trait-ft-standard")]),
            ("2.1", &[(A, "pool"), (A, "oracle")]),
            ("3.0", &[(A, "vault")]),
            ("4.1", &[(D, "main"), (D, "helper")]),
        ]);
        let expected = plan(&[
            ("2.1", &[(T, "sip-010-trait-ft-standard"), (A, "oracle")]),
            ("2.1", &[(A, "pool"), (A, "token")]),
            ("3.0", &[(A, "vault")]),
            ("4.1", &[(D, "main"), (D, "helper")]),
        ])
        .replace(
            "  contracts:\n",
            &format!(
                "  - name: dependency_1\n    address: {T}\n    balance: \"100000000000000\"\n    \
                 sbtc-balance: \"1000000000\"\n  - name: dependency_2\n    address: {A}\n    \
                 balance: \"100000000000000\"\n    sbtc-balance: \"1000000000\"\n  contracts:\n"
            ),
        );
        assert_eq!(edit_plan(&generated, &order), Ok(expected));
        // Nothing to fund or to move: the plan as Clarinet wrote it.
        let alone = plan(&[("4.1", &[(D, "main"), (D, "helper")])]);
        assert_eq!(edit_plan(&alone, &order), Ok(alone.clone()));
        // A line that Clarinet 4.2.0 does not write there.
        for (from, to, line) in [
            ("emulated-contract-publish", "emulated-contract-call", 22),
            ("  wallets:", "  accounts:", 6),
            ("    epoch: \"4.1\"", "    epoch: \"4.1\"\n  - id: 7", 33),
            ("plan:\n", "", 18),
        ] {
            let refused = edit_plan(&alone.replacen(from, to, 1), &order).unwrap_err();
            assert!(
                refused.starts_with(&format!(
                    "deployments/default.simnet-plan.yaml, line {line}: "
                )),
                "{from}: {refused}"
            );
        }
    }
    // Step 18f: a requirement without a height that needs another comes after it.
    #[test]
    fn a_requirement_that_clarinet_fetches_comes_after_what_it_needs() {
        let heights: BTreeMap<String, u64> = [
            (format!("{A}.token"), 30),
            (format!("{A}.pool"), 20),
            (format!("{A}.oracle"), 10),
            (format!("{A}.vault"), 40),
        ]
        .into_iter()
        .collect();
        let own = [format!("{D}.main"), format!("{D}.helper")]
            .into_iter()
            .collect();
        let order = Order {
            own,
            heights: &heights,
        };
        // A contract that Clarinet fetched because a dependency calls it, `reserve`, the
        // original of a contract converted at its id, has no height; its source needs `pool`
        // (`contract-call?`) and `oracle` (`use-trait`), so it takes the height of `pool` and
        // comes after it, Clarinet's order between the two; `vault`, which calls it, after it. A
        // SIP trait, which needs nothing, stays first; a requirement that names another only as a
        // value needs nothing either.
        let sources = [
            (
                format!("{A}.reserve"),
                format!(
                    "(use-trait o '{A}.oracle.oracle-trait)\n(define-public (f) (contract-call? \
                     '{A}.pool swap u1))\n(define-constant OWNER '{A}.vault)"
                ),
            ),
            (
                format!("{A}.helper"),
                format!("(define-constant P '{A}.vault)"),
            ),
            (
                format!("{D}.main"),
                format!("(contract-call? '{A}.vault f)"),
            ),
            (
                format!("{T}.sip-010-trait-ft-standard"),
                "(define-trait sip-010-trait ((get-decimals () (response uint uint))))".into(),
            ),
        ];
        let derived = needed_heights(&sources, &order);
        assert_eq!(derived.get(&format!("{A}.reserve")), Some(&20));
        assert_eq!(derived.get(&format!("{A}.helper")), None);
        assert_eq!(derived.get(&format!("{D}.main")), None);
        assert_eq!(derived.get(&format!("{T}.sip-010-trait-ft-standard")), None);
        assert_eq!(derived.len(), heights.len() + 1);
        let fetched = Order {
            own: order.own.clone(),
            heights: &derived,
        };
        let generated = plan(&[
            ("2.1", &[(A, "token"), (T, "sip-010-trait-ft-standard")]),
            ("2.1", &[(A, "pool"), (A, "oracle"), (A, "reserve")]),
            ("3.0", &[(A, "vault")]),
            ("4.1", &[(D, "main"), (D, "helper")]),
        ]);
        let edited = edit_plan(&generated, &fetched).unwrap();
        let ids: Vec<&str> = (edited.lines())
            .filter_map(|l| l.strip_prefix("      contract-name: "))
            .collect();
        assert_eq!(
            ids,
            [
                "sip-010-trait-ft-standard",
                "oracle",
                "pool",
                "reserve",
                "token",
                "vault",
                "main",
                "helper"
            ]
        );
        // The batches keep their sizes: 2, 3, 1 and 2 publishes.
        let batches: Vec<&str> = edited.split("  - id: ").skip(1).collect();
        let sizes: Vec<usize> = (batches.iter())
            .map(|b| b.matches("contract-name: ").count())
            .collect();
        assert_eq!(sizes, [2, 3, 1, 2]);
        // Without that height, as 18e did: first, before what it needs.
        let first = edit_plan(&generated, &order).unwrap();
        let ids: Vec<&str> = (first.lines())
            .filter_map(|l| l.strip_prefix("      contract-name: "))
            .collect();
        assert_eq!(ids[..3], ["sip-010-trait-ft-standard", "reserve", "oracle"]);
    }
}
