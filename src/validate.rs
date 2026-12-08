use crate::{
    clarity::Document,
    diagnostics::{Location, Stage},
    lint::Relayed,
    lower, Contract, Diagnostic, Failure, Severity,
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
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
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
// Whether `id` is the identifier of a deployed contract, `ADDRESS.name`, on mainnet (SP, SM) or
// on a testnet (ST, SN).
pub fn contract_id(id: &str) -> bool {
    let Some((issuer, contract)) = id.split_once('.') else {
        return false;
    };
    let alphabet = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    valid_name(contract)
        && (3..=41).contains(&issuer.len())
        && ["SP", "ST", "SM", "SN"]
            .iter()
            .any(|prefix| issuer.starts_with(prefix))
        && issuer.bytes().all(|c| alphabet.contains(&c))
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
// What Clarinet validates of a contract written in Lucid: a contract of a build, or the copy of
// it that the language server hands to the thread that runs Clarinet (v0.14).
pub trait Validated {
    fn name(&self) -> &str;
    fn path(&self) -> &Path;
    fn source(&self) -> &str;
    fn built(&self) -> &lower::Output;
}
impl Validated for Contract {
    fn name(&self) -> &str {
        &self.name
    }
    fn path(&self) -> &Path {
        &self.path
    }
    fn source(&self) -> &str {
        &self.source
    }
    fn built(&self) -> &lower::Output {
        &self.built
    }
}
fn document(contract: &impl Validated, annotations: bool) -> &Document {
    if annotations {
        &contract.built().probe
    } else {
        &contract.built().program
    }
}
fn write_contracts(dir: &Path, contracts: &[impl Validated], annotations: bool) -> Result<()> {
    for contract in contracts {
        let path = dir
            .join("contracts")
            .join(format!("{}.clar", contract.name()));
        fs::write(&path, &document(contract, annotations).text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
// The lints of the contracts written in Lucid, by contract: what Clarinet reports besides the
// errors, in the generated contract (not in the annotated copy).
type Lints = BTreeMap<String, Vec<Relayed>>;
fn check(
    dir: &Path,
    tool: &Path,
    contracts: &[impl Validated],
    deps: &[(String, PathBuf)],
    annotations: bool,
    stop: Stop,
) -> std::result::Result<Lints, Failure> {
    let kind = if annotations {
        "Lucid annotation"
    } else {
        "generated contract"
    };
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
    if output.status.success() && report["success"] == true {
        let mut lints = Lints::new();
        let files = report["diagnostics"].as_object().into_iter().flatten();
        for (file, group) in files.filter(|_| !annotations) {
            let name = Path::new(file)
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or(file);
            if !contracts.iter().any(|c| c.name() == name) {
                continue;
            }
            for d in group.as_array().into_iter().flatten() {
                let (Some(lint), Some(message)) = (d["lint_name"].as_str(), d["message"].as_str())
                else {
                    continue;
                };
                let span = &d["spans"][0];
                let at = |key: &str| span[key].as_u64().unwrap_or(1) as usize;
                lints.entry(name.to_owned()).or_default().push(Relayed {
                    lint: lint.to_owned(),
                    message: message.to_owned(),
                    suggestion: d["suggestion"].as_str().map(str::to_owned),
                    line: at("start_line"),
                    column: at("start_column"),
                    end_line: at("end_line"),
                    end_column: at("end_column"),
                });
            }
        }
        return Ok(lints);
    }
    let mut messages = Vec::new();
    if let Some(files) = report["diagnostics"].as_object() {
        for (file, group) in files {
            let Some(diags) = group.as_array() else {
                continue;
            };
            let name = Path::new(file)
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or(file);
            let source = contracts.iter().find(|c| c.name() == name);
            let dependency = deps
                .iter()
                .find(|(id, _)| id == name)
                .map_or(Path::new(file), |(_, p)| p.as_path());
            for d in diags.iter().filter(|d| d["level"] == "Error") {
                let message = d["message"].as_str().unwrap_or("Clarity error");
                let span = &d["spans"][0];
                let number = |key: &str| span[key].as_u64().unwrap_or(1) as usize;
                let (line, col) = (number("start_line"), number("start_column"));
                let diagnostic = if let Some(c) = source {
                    // At the Lucid source of the flagged Clarity: its start, as before the source
                    // map, and the range the map gives from there, or the token there.
                    let document = document(c, annotations);
                    let at = document.origin(line, col);
                    let from = document.offset(line, col);
                    let to = document.offset(number("end_line"), number("end_column") + 1);
                    let end = match document.lucid_range(from, to.max(from)) {
                        Some((start, end)) if start == at && end > at => end,
                        _ => crate::lexer::Lexer::token_end(c.source(), at),
                    };
                    let message = format!("{kind}: {message}");
                    let range = (at, end);
                    Diagnostic::at(
                        c.path(),
                        c.source(),
                        range,
                        Severity::Error,
                        Stage::Clarinet,
                        message,
                    )
                } else {
                    // A Clarity dependency, at Clarinet's range in the file it checked, a copy of
                    // the dependency; Clarinet's end column is the last one of the range.
                    let checked = fs::read_to_string(dir.join(file)).unwrap_or_default();
                    let end = (number("end_line"), number("end_column") + 1);
                    let location = Location::lines(dependency, &checked, (line, col), end);
                    Diagnostic {
                        severity: Severity::Error,
                        origin: Stage::Clarinet,
                        message: message.to_owned(),
                        location: Some(location),
                        replacement: None,
                        related: vec![],
                    }
                };
                messages.push(diagnostic);
            }
        }
    }
    if !messages.is_empty() {
        return Err(Failure(messages));
    }
    Err(Stage::Clarinet.fail(format!("validation failed ({kind}): {report}")))
}

// The `[linter]` section of the Clarinet.toml of a build: the lints of the contracts written in
// Lucid only, without those that Lucid does not relay (lint.rs, `NOT_RELAYED`).
fn linter(contracts: &[impl Validated]) -> String {
    let files: Vec<String> = contracts
        .iter()
        .map(|c| format!("\"contracts/{}.clar\"", c.name()))
        .collect();
    let mut out = format!(
        "\n[linter]\ninclude = [{}]\n\n[linter.lints]\n",
        files.join(", ")
    );
    for (lint, _) in crate::lint::NOT_RELAYED {
        out.push_str(&format!("{lint} = false\n"));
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
        if !valid_name(c.name()) {
            return Err(setup.fail(format!("invalid deployment name `{}`", c.name())));
        }
        if !names.insert(c.name()) {
            return Err(setup.fail(format!("duplicate contract `{}`", c.name())));
        }
        local_contract(&mut manifest, c.name(), epoch, None);
    }
    for (id, path) in deps {
        if !names.insert(id) {
            return Err(setup.fail(format!("duplicate dependency `{id}`")));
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
    use super::deployment;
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
}
