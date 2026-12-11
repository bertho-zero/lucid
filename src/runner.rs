// `lucidc test` (v0.20): the properties and the invariants of the test files of a project, run by
// Rendezvous on a copy of the validated build, each failure reported at its line in Lucid.
// Rendezvous (stx-labs, GPL-3.0) is an external program, found as Clarinet is and run as a
// process; nothing of it is linked into lucidc. Its conventions are those of its version 1.2.0,
// which the lowering writes (lower.rs, `tests`) and which `rv --help` checks here.
use crate::diagnostics::{Diagnostic, Location, Severity, Stage};
use crate::lower::{Simnet, TestName};
use crate::{project, Contract, Failure};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// The version of Rendezvous whose conventions the lowering follows, and whose seeds replay a run.
pub const RENDEZVOUS: &str = "1.2.0";

const HELP: &str =
    "Usage: lucidc test [--manifest lucid.json] [--runs N] [--seed N] [--bail] [--regr]
                   [--rv PATH] [--clarinet PATH] [--message-format human|json]

Compiles and validates the project as `lucidc check` does, writing nothing, then runs the
properties and the invariants of its test files with Rendezvous 1.2.0 on a copy of the validated
Clarinet project: `rv <copy> <contract> test` for each contract with properties, and `rv <copy>
<contract> invariant` for each contract with invariants. A property or an invariant that
Rendezvous never checks, every case discarded or never selected, fails, as with its option
--fail-on-unchecked. Each failure is reported at its line in its test file. Rendezvous runs in
the folder of the manifest, where it keeps each failure in .rendezvous-regressions/ for --regr.
The exit status is 0 when every property and every invariant holds.

Options:
  --manifest PATH  the manifest of the project (default: lucid.json)
  --runs N         how many cases, or runs of the invariant mode, for each contract
                   (default: 100)
  --seed N         the seed of the cases, which replays a run of the same version
  --bail           stop at the first failure, without reducing it to a smaller case
  --regr           replay the failures kept in .rendezvous-regressions/
  --rv PATH        Rendezvous's `rv`; without it, the RV variable, then node_modules/.bin/rv
                   beside the manifest, then rv in the PATH
  --clarinet PATH  the Clarinet 4.2.0 binary; without it, the CLARINET variable, then clarinet
                   in the PATH
  --message-format FORMAT
                   human (the default), or json: each diagnostic as one JSON object per line,
                   on standard error
  -h, --help       print this help

What Rendezvous writes goes to standard output, its report of a failure to standard error.";

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let mut manifest = PathBuf::from("lucid.json");
    let mut tool = crate::clarinet_tool();
    let mut given = None;
    let mut options = vec![];
    while let Some(arg) = args.next() {
        let mut next = || {
            args.next()
                .ok_or_else(|| Stage::Cli.fail(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "--manifest" => manifest = next()?.into(),
            "--clarinet" => tool = next()?.into(),
            "--rv" => given = Some(PathBuf::from(next()?)),
            "--runs" => {
                let value = next()?;
                if !value.parse::<u32>().is_ok_and(|n| n > 0) {
                    return Err(
                        Stage::Cli.fail(format!("--runs takes a positive number, not `{value}`"))
                    );
                }
                options.push(format!("--runs={value}"));
            }
            "--seed" => {
                let value = next()?;
                if value.parse::<i32>().is_err() {
                    return Err(Stage::Cli
                        .fail(format!("--seed takes an integer of 32 bits, not `{value}`")));
                }
                options.push(format!("--seed={value}"));
            }
            "--bail" | "--regr" => options.push(arg),
            // Read before the other arguments (main.rs, `message_format`).
            "--message-format" => {
                next()?;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(Stage::Cli.fail(format!("unknown argument for test `{arg}`"))),
        }
    }
    let folder = std::path::absolute(&manifest)
        .ok()
        .and_then(|m| m.parent().map(Path::to_owned))
        .ok_or_else(|| Stage::Project.fail("directory of the manifest not found"))?;
    let rv = rendezvous(given, &folder)?;
    let work = tempfile::tempdir().map_err(|e| Stage::Project.fail(e.to_string()))?;
    let built = project::validated(&manifest, None, &tool, false, false, work.path())?;
    let root = built.path.parent().unwrap_or(&folder).to_owned();
    let tested: Vec<&Contract> = (built.contracts.iter())
        .filter(|c| c.built.simnet.is_some())
        .collect();
    if tested.is_empty() {
        return Err(Stage::Project.fail(format!(
            "{}: no contract of the project has a test file; `\"tests\": [\"src/Name.test.luc\"]` \
             in its entry attaches one",
            built.path.display()
        )));
    }
    let mut found = vec![];
    for c in tested {
        let simnet = c.built.simnet.as_ref().expect("a contract with tests");
        for (mode, property) in [("test", true), ("invariant", false)] {
            if !simnet.names.iter().any(|n| n.property == property) {
                continue;
            }
            let copy = tempfile::tempdir().map_err(|e| Stage::Project.fail(e.to_string()))?;
            project::copy_workspace(&built.checked, copy.path())
                .map_err(|e| Stage::Project.fail(e))?;
            let mut command = Command::new(&rv);
            command
                .arg(copy.path())
                .arg(&c.name)
                .arg(mode)
                .args(&options)
                .arg("--fail-on-unchecked")
                .current_dir(&root)
                .env("NO_COLOR", "1");
            let ran = Ran::of(&mut command)
                .map_err(|e| Stage::Test.fail(format!("Rendezvous ({}): {e}", rv.display())))?;
            found.extend(failures(c, simnet, mode, &ran));
            // A project that Rendezvous cannot deploy: the other mode would say the same.
            if !ran.success && !deployed(&ran) {
                break;
            }
        }
    }
    if found.is_empty() {
        Ok(())
    } else {
        Err(Failure(found))
    }
}

// Rendezvous's `rv`: `--rv`, the variable RV, `node_modules/.bin/rv` beside the manifest, then
// the PATH; refused unless `rv --help` gives the version of `RENDEZVOUS`.
fn rendezvous(given: Option<PathBuf>, folder: &Path) -> Result<PathBuf, Failure> {
    let local = folder.join("node_modules/.bin/rv");
    let rv = given
        .or_else(|| std::env::var_os("RV").map(PathBuf::from))
        .or_else(|| local.is_file().then_some(local))
        .unwrap_or_else(|| PathBuf::from("rv"));
    let install = format!(
        "install it beside lucid.json, `npm install --save-dev --save-exact \
         @stacks/rendezvous@{RENDEZVOUS}`, or give its `rv` with --rv PATH"
    );
    let help = Command::new(&rv)
        .arg("--help")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            Stage::Test.fail(format!(
                "Rendezvous {RENDEZVOUS} required ({}: {e}): {install}",
                rv.display()
            ))
        })?;
    let text = String::from_utf8_lossy(&help.stdout);
    let version = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("rv v"))
        .map(str::trim);
    if version != Some(RENDEZVOUS) {
        let found = version.map_or("no version".to_owned(), |v| format!("version {v}"));
        return Err(Stage::Test.fail(format!(
            "this edition of the compiler runs Rendezvous {RENDEZVOUS}, and `{} --help` gives \
             {found}: the properties are written to its conventions, and its seeds replay its \
             runs; {install}",
            rv.display()
        )));
    }
    Ok(rv)
}

// What a run of Rendezvous wrote, each line shown as it comes: its output on standard output,
// its errors on standard error, or on standard output too when the diagnostics are JSON.
struct Ran {
    out: String,
    err: String,
    success: bool,
    status: String,
}
impl Ran {
    fn of(command: &mut Command) -> std::io::Result<Ran> {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        fn tee(
            pipe: Option<impl Read + Send + 'static>,
            error: bool,
        ) -> std::thread::JoinHandle<String> {
            std::thread::spawn(move || {
                let mut kept = String::new();
                let Some(pipe) = pipe else { return kept };
                for line in BufReader::new(pipe).lines() {
                    let Ok(line) = line else { break };
                    if error && !crate::diagnostics::json() {
                        let _ = writeln!(std::io::stderr(), "{line}");
                    } else {
                        let _ = writeln!(std::io::stdout(), "{line}");
                    }
                    kept.push_str(&line);
                    kept.push('\n');
                }
                kept
            })
        }
        let out = tee(child.stdout.take(), false);
        let err = tee(child.stderr.take(), true);
        let status = child.wait()?;
        Ok(Ran {
            out: out.join().unwrap_or_default(),
            err: err.join().unwrap_or_default(),
            success: status.success(),
            status: status.to_string(),
        })
    }
}

// What Rendezvous says of a counterexample, read from its report on standard error.
#[derive(Default)]
struct Report {
    seed: Option<String>,
    test: Option<String>,
    arguments: Option<String>,
    caller: Option<String>,
    functions: Option<String>,
    calls: Option<String>,
    callers: Option<String>,
    invariant: Option<String>,
    returned: Option<String>,
}
// The counterexamples of Rendezvous's report: one, or one per regression replayed.
fn reports(err: &str) -> Vec<Report> {
    let mut out: Vec<Report> = vec![];
    let mut lines = err.lines().peekable();
    while let Some(line) = lines.next() {
        if line.starts_with("Error: Property failed after ") {
            out.push(Report::default());
            continue;
        }
        let Some(r) = out.last_mut() else { continue };
        let field = |key: &str| line.strip_prefix(key).map(|v| v.trim().to_owned());
        // A name followed by its access, `test-a (private)`, or names followed by theirs.
        let named = |value: String| match value.rfind(" (") {
            Some(at) => value[..at].to_owned(),
            None => value,
        };
        if let Some(v) = field("Seed : ") {
            r.seed = Some(v);
        } else if let Some(v) = field("- Test Function : ") {
            r.test = Some(named(v));
        } else if let Some(v) = field("- Arguments     : ") {
            r.arguments = Some(v);
        } else if let Some(v) = field("- Caller        : ") {
            r.caller = Some(v);
        } else if let Some(v) = field("- Functions: ") {
            r.functions = Some(named(v));
        } else if let (Some(v), None) = (field("- Arguments: "), &r.invariant) {
            r.calls = Some(v);
        } else if let Some(v) = field("- Callers  : ") {
            r.callers = Some(v);
        } else if let Some(v) = field("- Invariant: ") {
            r.invariant = Some(named(v));
        } else if line.ends_with("\" returned:") {
            let mut value = vec![];
            while lines.peek().is_some_and(|l| l.trim().is_empty()) {
                lines.next();
            }
            while let Some(l) = lines.next_if(|l| l.starts_with("    ")) {
                value.push(l.trim().to_owned());
            }
            r.returned = Some(value.join(" "));
        }
    }
    out
}

// The text of a string of Clarity written `"…"`, its escapes read.
fn unquoted(written: &str) -> Option<String> {
    let inner = written.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                '0' => out.push('\0'),
                other => out.push(other),
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

// The failures of a run of Rendezvous on the contract `c`, in the mode `mode`, each at its place
// in a test file: a counterexample, a property or an invariant never checked, a run that stopped.
fn failures(c: &Contract, simnet: &Simnet, mode: &str, ran: &Ran) -> Vec<Diagnostic> {
    let named = |clarity: &str| simnet.names.iter().find(|n| n.clarity == clarity);
    let at_name = |n: &TestName, message: String| -> Diagnostic {
        match simnet.place(n.range) {
            Some((file, range)) => Diagnostic::at(
                &file.path,
                &file.source,
                range,
                Severity::Error,
                Stage::Test,
                message,
            ),
            None => Diagnostic::error(Stage::Test, message),
        }
    };
    let replay = |seed: &Option<String>| match seed {
        Some(seed) => format!("; `lucidc test --seed {seed}` replays it"),
        None => String::new(),
    };
    let mut out = vec![];
    for r in reports(&ran.err) {
        if let Some(n) = r.test.as_deref().and_then(named) {
            let with = with(n, r.arguments.as_deref(), r.caller.as_deref());
            let said = r.returned.clone().unwrap_or_default();
            let located = said
                .strip_prefix("(err ")
                .and_then(|s| s.strip_suffix(')'))
                .and_then(unquoted)
                .and_then(|text| failure_place(simnet, &text));
            let mut d = match located {
                Some((location, text)) => Diagnostic {
                    location: Some(location),
                    ..Diagnostic::error(
                        Stage::Test,
                        format!("the property `{}` fails{with}: {text}", n.lucid),
                    )
                },
                None => at_name(
                    n,
                    format!(
                        "the property `{}` fails{with}: Rendezvous says {}",
                        n.lucid,
                        crate::names::code(&said)
                    ),
                ),
            };
            d.message.push_str(&replay(&r.seed));
            d.code = Some("property");
            out.push(d);
        } else if let Some(n) = r.invariant.as_deref().and_then(named) {
            let calls = calls(c, &r);
            let said = r.returned.clone().unwrap_or_default();
            let what = if said == "false" {
                "is false".to_owned()
            } else {
                format!("fails, Rendezvous says {}", crate::names::code(&said))
            };
            let mut d = at_name(
                n,
                format!(
                    "the invariant `{}` {what}{calls}{}",
                    n.lucid,
                    replay(&r.seed)
                ),
            );
            d.code = Some("invariant");
            out.push(d);
        }
    }
    // Never checked (`--fail-on-unchecked`).
    let all = format!("{}{}", ran.out, ran.err);
    for line in all.lines() {
        let Some(rest) = line.strip_prefix("Warning: not checked after ") else {
            continue;
        };
        let Some((runs, names)) = rest.split_once(" runs: ") else {
            continue;
        };
        for name in names.trim_end_matches('.').split(", ") {
            let Some(n) = named(name.trim()) else {
                continue;
            };
            let message = if n.property {
                format!(
                    "the property `{}` is never checked in {runs} cases: each of its cases is \
                     discarded, or none is drawn; more cases with --runs, or an `assume` that \
                     discards fewer",
                    n.lucid
                )
            } else {
                format!(
                    "the invariant `{}` is never checked in {runs} runs: more runs with --runs",
                    n.lucid
                )
            };
            out.push(at_name(n, message));
        }
    }
    let first = |property: bool| simnet.names.iter().find(|n| n.property == property);
    if all.contains("Warning: inconclusive after ") {
        if let Some(n) = first(false) {
            out.push(at_name(
                n,
                format!(
                    "the invariants of `{}` are never checked: every call of a public function \
                     aborted",
                    c.name
                ),
            ));
        }
    }
    if all.contains("No public functions found for the ") {
        if let Some(n) = first(false) {
            out.push(at_name(
                n,
                format!(
                    "the invariants of `{}` are never checked: Rendezvous checks them between \
                     calls of the public functions of the contract, and it has none",
                    c.name
                ),
            ));
        }
    }
    if all.contains("Found 0 regressions") {
        out.push(Diagnostic::error(
            Stage::Test,
            format!(
                "--regr replays the failures that .rendezvous-regressions/ keeps, and it keeps \
                 none of `{}` in the mode `{mode}`",
                c.name
            ),
        ));
    }
    if !ran.success && out.is_empty() {
        out.push(stopped(c, mode, ran));
    }
    out
}

// Where a failure of a property stands, from its message `F:L:C: text`: `F` the test file as
// the manifest names it, `L:C` its line and its column; the range of `text` there when the line
// holds it, of the token there otherwise.
fn failure_place(simnet: &Simnet, message: &str) -> Option<(Location, String)> {
    let (place, text) = message.split_once(": ")?;
    let mut parts = place.rsplitn(3, ':');
    let column: usize = parts.next()?.parse().ok()?;
    let line: usize = parts.next()?.parse().ok()?;
    let shown = parts.next()?;
    let file = simnet.files.iter().find(|f| f.shown == shown)?;
    let start = crate::diagnostics::Position::at_line(&file.source, line, column).offset;
    // `assert(c)`, or `x?` before what it gave.
    let written = text.split(" gave ").next().unwrap_or(text);
    let end = if file.source[start..].starts_with(written) {
        start + written.len()
    } else {
        crate::lexer::Lexer::token_end(&file.source, start)
    };
    let location = Location::new(&file.path, &file.source, start, end);
    Some((location, text.to_owned()))
}

// ` with amount = u1, called by wallet_4`: the arguments of a property's counterexample, by the
// names of its parameters when each has one.
fn with(n: &TestName, arguments: Option<&str>, caller: Option<&str>) -> String {
    let mut out = String::new();
    let values: Vec<&str> = arguments
        .unwrap_or_default()
        .split(' ')
        .filter(|v| !v.is_empty())
        .collect();
    if !n.params.is_empty() {
        if values.len() == n.params.len() {
            let named: Vec<String> = (n.params.iter().zip(&values))
                .map(|(p, v)| format!("{p} = {v}"))
                .collect();
            out.push_str(&format!(" with {}", named.join(", ")));
        } else if let Some(arguments) = arguments {
            out.push_str(&format!(" with {arguments}"));
        }
    }
    if let Some(caller) = caller {
        out.push_str(&format!(", called by {caller}"));
    }
    out
}

// ` after deposit(u5) by wallet_1, borrow(u7) by deployer`: the public calls of an invariant's
// counterexample, under their Lucid names, when Rendezvous's lists split one by one.
fn calls(c: &Contract, r: &Report) -> String {
    let split = |v: &Option<String>| -> Vec<String> {
        v.as_deref()
            .unwrap_or_default()
            .split(", ")
            .map(str::to_owned)
            .collect()
    };
    let (functions, arguments, callers) = (split(&r.functions), split(&r.calls), split(&r.callers));
    if r.functions.is_none()
        || functions.len() != arguments.len()
        || functions.len() != callers.len()
    {
        return String::new();
    }
    let lucid = |clarity: &str| {
        (c.module.decls.iter())
            .find_map(|d| match &d.kind {
                crate::ast::DeclKind::Fn(_, n, ..) if n.clarity() == clarity => {
                    Some(n.text.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| clarity.to_owned())
    };
    let each: Vec<String> = (functions.iter().zip(&arguments).zip(&callers))
        .map(|((f, a), by)| {
            format!(
                "{}({}) by {by}",
                lucid(f),
                a.split(' ').collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    format!(" after {}", each.join(", "))
}

// A run that stopped with no counterexample: the Clarinet SDK's own plan of deployment, which
// Rendezvous deploys the project with, could not deploy it, or Rendezvous failed otherwise; with
// its last words.
fn stopped(c: &Contract, mode: &str, ran: &Ran) -> Diagnostic {
    let said: Vec<&str> = ran.err.lines().filter(|l| !l.trim().is_empty()).collect();
    // The reason of an error that Node reports, `… with the reason "error: …"`, or its last line.
    let reason = said.iter().find_map(|l| {
        let (_, rest) = l.split_once("with the reason \"")?;
        Some(
            rest.trim_start_matches("error: ")
                .trim_end_matches(['"', '.']),
        )
    });
    let last = reason.unwrap_or_else(|| {
        said.iter()
            .rev()
            .find(|l| !l.trim_start().starts_with("at ") && !l.starts_with("Node.js "))
            .map_or("", |l| l.trim())
    });
    let message = if deployed(ran) {
        format!(
            "Rendezvous stopped on `{}` in the mode `{mode}` ({}) without reporting a \
             counterexample: {last}",
            c.name, ran.status
        )
    } else {
        format!(
            "Rendezvous cannot deploy the project to run the tests of `{}`: {last}. It deploys \
             it with the Clarinet SDK's own plan, where the deployers of the dependencies hold \
             no STX and Clarinet orders the dependencies, unlike the chain that `lucidc build` \
             checks",
            c.name
        )
    };
    Diagnostic::error(Stage::Test, message)
}
// Whether Rendezvous deployed the project and started its cases or its regressions.
fn deployed(ran: &Ran) -> bool {
    ran.out.contains("Starting fresh round") || ran.out.contains("Regressions loaded from")
}

#[cfg(test)]
mod tests {
    use super::*;

    // The report of a counterexample, as Rendezvous 1.2.0 writes it on standard error: a property
    // that fails at an `assert`, then an invariant, each read whole.
    #[test]
    fn a_report_of_rendezvous_is_read() {
        let err = "\nError: Property failed after 50 tests.\nSeed : 1\nCounterexample path : 49:2\n\n\
                   Counterexample:\n- Contract : stx-defi\n- Test Function : test-borrow-adds (private)\n\
                   - Arguments     : u1\n- Caller        : wallet_5\n- Outputs       : {}\n\n\
                   What happened? Rendezvous went on a rampage and found a weak spot:\n\n\
                   The test function \"test-borrow-adds\" returned:\n\n    \
                   (err \"src/StxDefi.test.luc:16:9: assert(loan_of(tx.sender).amount == before + amount)\")\n\n\
                   Error: Property failed after 650 tests.\nSeed : 2\n\nCounterexample:\n\
                   - Contract : stx-defi\n- Functions: deposit, borrow (public, public)\n\
                   - Arguments: u5, u0\n- Callers  : wallet_1, deployer\n- Outputs  : {}, {}\n\
                   - Invariant: invariant-half-stays (read-only)\n- Arguments: \n- Caller   : deployer\n\n\
                   The invariant \"invariant-half-stays\" returned:\n\n    false\n\n";
        let reports = reports(err);
        assert_eq!(reports.len(), 2);
        let r = &reports[0];
        assert_eq!(
            (
                r.seed.as_deref(),
                r.test.as_deref(),
                r.arguments.as_deref(),
                r.caller.as_deref()
            ),
            (
                Some("1"),
                Some("test-borrow-adds"),
                Some("u1"),
                Some("wallet_5")
            )
        );
        let said = r.returned.as_deref().unwrap();
        let text = unquoted(
            said.strip_prefix("(err ")
                .unwrap()
                .strip_suffix(')')
                .unwrap(),
        );
        assert_eq!(
            text.as_deref(),
            Some("src/StxDefi.test.luc:16:9: assert(loan_of(tx.sender).amount == before + amount)")
        );
        let r = &reports[1];
        assert_eq!(r.invariant.as_deref(), Some("invariant-half-stays"));
        assert_eq!(r.functions.as_deref(), Some("deposit, borrow"));
        assert_eq!(r.calls.as_deref(), Some("u5, u0"));
        assert_eq!(r.callers.as_deref(), Some("wallet_1, deployer"));
        assert_eq!(r.returned.as_deref(), Some("false"));
        assert_eq!(
            unquoted(r#""a \"b\" \\u{e9}""#).as_deref(),
            Some(r#"a "b" \u{e9}"#)
        );
    }
}
