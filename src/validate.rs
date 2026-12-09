use crate::{
    clarinet::{self, document, Lints, Reported, Validated},
    diagnostics::Stage,
    names::{contract_id, valid_name},
    Failure,
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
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
fn write_contracts(dir: &Path, contracts: &[impl Validated], annotations: bool) -> Result<()> {
    for contract in contracts {
        let path = checked_file(dir, contract.name());
        fs::write(&path, &document(contract, annotations).text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
// Runs `clarinet check` on the workspace: the lints of the contracts written in Lucid when it
// accepts them, or its errors, read and placed as the playground places them (clarinet.rs).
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
            .args(["check", "--output", "json"])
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
        silent_failure(
            &contracts.iter().map(|c| c.name()).collect::<Vec<_>>(),
            deps,
            &output.stderr,
            &report
        )
    )))
}
// What a check that fails without an error says (step 17h). Clarinet deploys the dependencies
// before the contracts, in a chain of its own, and reports no error of a dependency that does not
// deploy: the check fails with no diagnostic. The causes that the dependencies show are named:
// a contract that one calls and that the project does not have, or a dependency that runs code at
// deployment, which may abort in that empty chain; then Clarinet's own words, if any, and its
// report.
fn silent_failure(
    contracts: &[&str],
    deps: &[(String, PathBuf)],
    stderr: &[u8],
    report: &Value,
) -> String {
    let given: BTreeSet<&str> = deps.iter().map(|(id, _)| id.as_str()).collect();
    let built: BTreeSet<&str> = contracts.iter().copied().collect();
    let mut causes = vec![];
    // A contract of the build deployed at its id (step 17j), which Clarinet deploys as a
    // dependency.
    for id in contracts.iter().filter(|c| contract_id(c)) {
        causes.push(format!(
            "`{id}`, written in Lucid, is deployed at its id as Clarinet deploys a dependency, \
             and Clarinet reports no error of it"
        ));
    }
    for (id, path) in deps {
        let Ok(source) = fs::read_to_string(path) else {
            continue;
        };
        let deployer = id.split_once('.').map(|(address, _)| address);
        for (called, calls) in crate::fetch::references(&source, deployer) {
            let boot = called.starts_with("SP000000000000000000002Q6VF78.")
                || called.starts_with("ST000000000000000000002AMW42H.");
            let known = given.contains(called.as_str())
                || built.contains(called.as_str())
                || crate::names::provided(&called).is_some()
                || boot
                || called == *id;
            if calls && !known {
                causes.push(format!(
                    "`{id}` calls `{called}`, which is not among the dependencies (`lucidc deps \
                     add {called}` fetches it, unless the manifest records it as not deployed)"
                ));
            }
        }
        let Ok(read) = crate::lexer::Lexer::clarity_source(&source) else {
            continue;
        };
        let deploying = read.forms.iter().any(|f| {
            let head = f.head();
            !(head.starts_with("define-") || matches!(head, "use-trait" | "impl-trait"))
        });
        if deploying {
            causes.push(format!(
                "`{id}` runs code at deployment, which may abort in the empty chain of the check"
            ));
        }
    }
    let mut message = "Clarinet refuses the deployment without an error: it deploys the \
                       dependencies first, and does not say which one fails"
        .to_owned();
    if causes.is_empty() {
        message.push_str("; the dependencies show no cause");
    } else {
        message.push_str(&format!("; possible causes: {}", causes.join("; ")));
    }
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
// workspace, and the lints of Clarinet on each Lucid contract. `setup`: where the contracts and
// the dependencies are given, the command line or the manifest, for the errors of their names
// and of the files of the dependencies.
pub fn validate(
    tool: &Path,
    epoch: &str,
    contracts: &[impl Validated],
    deps: &[(String, PathBuf)],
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
    use super::{deployment, silent_failure};
    use std::fs;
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
    // A check that fails without an error (step 17h) names what the dependencies show: a
    // contract one calls that the project does not have, a dependency that runs code at
    // deployment; then Clarinet's words and its report.
    #[test]
    fn a_silent_failure_names_its_possible_causes() {
        let dir = tempfile::tempdir().expect("a folder");
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::write(&path, text).expect("written");
            path
        };
        const A: &str = "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00";
        let router = write(
            "router.clar",
            "(define-public (swap) (contract-call? .pools route              (list {pool: 'SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.pool-a, n: u1})))",
        );
        let pools = write(
            "pools.clar",
            "(define-public (route (xs (list 2 {pool: principal, n: uint}))) (ok true))\n\
             (map-set seen u1 true)",
        );
        let deps = [
            (format!("{A}.router"), router),
            (format!("{A}.pools"), pools),
        ];
        let report = serde_json::json!({"success": false, "diagnostics": {}});
        let message = silent_failure(&["main"], &deps, b"", &report);
        assert!(
            message.starts_with("Clarinet refuses the deployment without an error"),
            "{message}"
        );
        assert!(
            message.contains(&format!(
                "`{A}.router` calls `{A}.pool-a`, which is not among the dependencies"
            )),
            "{message}"
        );
        assert!(
            message.contains(&format!("`{A}.pools` runs code at deployment")),
            "{message}"
        );
        assert!(
            !message.contains(&format!("calls `{A}.pools`")),
            "{message}"
        );
        assert!(
            message.ends_with(&format!("; its report: {report}")),
            "{message}"
        );
        let quiet = silent_failure(&["main"], &[], b"error: boom\n", &report);
        assert!(
            quiet.contains("the dependencies show no cause; Clarinet says: error: boom"),
            "{quiet}"
        );
    }
}
