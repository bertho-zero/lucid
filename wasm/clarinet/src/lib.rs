// Clarinet's check in the playground (v0.16, step 16f): what `clarinet check --output json` finds
// in the contracts of a project, errors and lints, for the page, which gives it to lucidc to place
// at the Lucid source (src/playground.rs, the field `clarinet` of `build`). Clarinet 4.3.0 does
// the work, through its crate clarity-repl: a session of its simnet, in which each contract is
// deployed as `clarinet check` deploys it, under the settings of its linter.
//
//   check(input) -> output, both JSON
//
// Input:
//   {"lints": {"panic": false, …},
//    "traits": [{"id": "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait", "source": "…",
//                "version": 1, "epoch": "2.05"}],
//    "contracts": [{"name": "token", "source": "…"},
//                  {"name": "price-feed", "issuer": "SP…", "source": "…", "version": 3,
//                   "epoch": "3.0", "lint": false}]}
// `lints`: the `[linter.lints]` of a Clarinet.toml, read as Clarinet reads that section; lucidc
// gives those of a build (`linter` in wasm/lucidc.mjs). `traits`: contracts deployed first, at
// their address, neither linted nor reported, as the SIP traits beside a build. `contracts`:
// deployed in their order, by the deployer of Clarinet's devnet unless `issuer` names another, in
// Clarity `version` (7 unless given) at `epoch` (4.1), the session moved forward to it if it is
// later; `lint: false` leaves out the linter, as a build leaves out its Clarity dependencies. The
// deployer and each issuer hold first what Clarinet's deployer holds (v0.18), as in the chain of
// `lucidc build`'s check, where a dependency may pay at deployment.
//
// Output:
//   {"contracts": {"token": {"deployed": true, "diagnostics": [ … ]},
//                  "SP….price-feed": {"deployed": true, "diagnostics": []}}}
// each contract by its name, or `issuer.name` when the input names its issuer; each diagnostic as
// `clarinet check --output json` writes it: `level` (`Error`, `Warning`, `Note`), `message`,
// `spans` (lines and columns from 1, the end column the last of the range), `suggestion`, and
// `lint_name` for a lint; those of the deployment first, then the lints. A contract that Clarinet
// refuses is not deployed. An input that is not one gives {"error": "…"}.
use clarity::types::StacksEpochId;
use clarity::vm::types::PrincipalData;
use clarity::vm::ClarityVersion;
use clarity_repl::analysis::{LintDiagnostic, Settings, SettingsFile};
use clarity_repl::repl::post_conditions::PostConditionCheck;
use clarity_repl::repl::{
    ClarityCodeSource, ClarityContract, ContractDeployer, Epoch, Session, SessionSettings,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::wasm_bindgen;

// The deployer of Clarinet's devnet, which `clarinet new` writes in settings/Devnet.toml, and
// its balance there, in µSTX.
const DEPLOYER: &str = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM";
const BALANCE: u64 = 100_000_000_000_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(default)]
    lints: Value,
    #[serde(default)]
    traits: Vec<Trait>,
    contracts: Vec<Contract>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Trait {
    id: String,
    source: String,
    version: u8,
    epoch: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contract {
    name: String,
    source: String,
    issuer: Option<String>,
    #[serde(default = "clarity_7")]
    version: u8,
    #[serde(default = "epoch_4_1")]
    epoch: String,
    #[serde(default = "linted")]
    lint: bool,
}
fn clarity_7() -> u8 {
    7
}
fn epoch_4_1() -> String {
    "4.1".into()
}
fn linted() -> bool {
    true
}

// What Clarinet found in one contract: deployed or refused, and why.
type Found = Result<Vec<LintDiagnostic>, Vec<LintDiagnostic>>;

#[wasm_bindgen]
pub fn check(input: &str) -> String {
    let checked = serde_json::from_str(input)
        .map_err(|e| format!("the input of the check: {e}"))
        .and_then(run);
    match checked {
        Ok(output) => output.to_string(),
        Err(error) => json!({ "error": error }).to_string(),
    }
}

// The sessions that a check starts from, kept for the next check with the same lints and traits:
// the session once the traits are deployed, and copies of it moved to each epoch where a check
// deployed its first contract. A check works on a copy, as Clarinet's sessions are made to be
// kept and copied; moving a session to epoch 4.1, which deploys the boot contracts of every epoch
// on the way, is most of the time of a check.
struct Start {
    key: String,
    traits: Session,
    epochs: BTreeMap<u32, Session>,
}
thread_local! {
    static START: RefCell<Option<Start>> = const { RefCell::new(None) };
}

fn run(input: Input) -> Result<Value, String> {
    let key = serde_json::to_string(&(&input.lints, &input.traits)).map_err(|e| e.to_string())?;
    let first = input.contracts.first().and_then(|c| c.epoch.parse().ok());
    let mut session = START.with(|start| -> Result<Session, String> {
        let mut start = start.borrow_mut();
        if start.as_ref().is_none_or(|s| s.key != key) {
            let traits = with_traits(input.lints, input.traits)?;
            *start = Some(Start {
                key,
                traits,
                epochs: BTreeMap::new(),
            });
        }
        let Some(Start { traits, epochs, .. }) = start.as_mut() else {
            unreachable!("set above");
        };
        let current = traits.interpreter.datastore.get_current_epoch();
        let at: StacksEpochId = first.filter(|e| *e > current).unwrap_or(current);
        let moved = epochs.entry(at as u32).or_insert_with(|| {
            let mut moved = traits.clone();
            moved.update_epoch(at);
            moved
        });
        Ok(moved.clone())
    })?;
    // The deployer and each issuer, funded once, before any contract is deployed.
    let mut funded = vec![DEPLOYER];
    for address in input.contracts.iter().filter_map(|c| c.issuer.as_deref()) {
        if !funded.contains(&address) {
            funded.push(address);
        }
    }
    for address in funded {
        fund(&mut session, address)?;
    }
    let mut contracts = Map::new();
    for c in &input.contracts {
        let (deployed, diagnostics) = match deploy(&mut session, c)? {
            Ok(diagnostics) => (true, diagnostics),
            Err(diagnostics) => (false, diagnostics),
        };
        let key = match &c.issuer {
            Some(issuer) => format!("{issuer}.{}", c.name),
            None => c.name.clone(),
        };
        let found = json!({ "deployed": deployed, "diagnostics": diagnostics });
        contracts.insert(key, found);
    }
    Ok(json!({ "contracts": contracts }))
}

// The balance of Clarinet's deployer minted to `address`.
fn fund(session: &mut Session, address: &str) -> Result<(), String> {
    let principal = PrincipalData::parse(address).map_err(|e| format!("`{address}`: {e}"))?;
    session.interpreter.mint_stx_balance(principal, BALANCE)?;
    Ok(())
}
// A session under the lints given, the traits deployed in it.
fn with_traits(lints: Value, traits: Vec<Trait>) -> Result<Session, String> {
    let file: SettingsFile =
        serde_json::from_value(json!({ "lints": lints })).map_err(|e| format!("lints: {e}"))?;
    let mut settings = SessionSettings::default();
    let analysis = Settings::try_from(file).map_err(|e| format!("lints: {e}"))?;
    settings.repl_settings.analysis = analysis;
    let mut session = Session::new(settings);
    for t in traits {
        let Some((issuer, name)) = t.id.split_once('.') else {
            return Err(format!("the trait `{}` is not ISSUER.name", t.id));
        };
        let contract = Contract {
            name: name.to_owned(),
            source: t.source,
            issuer: Some(issuer.to_owned()),
            version: t.version,
            epoch: t.epoch,
            lint: false,
        };
        if let Err(refused) = deploy(&mut session, &contract)? {
            let messages: Vec<String> = refused
                .iter()
                .map(|d| d.diagnostic.message.to_string())
                .collect();
            return Err(format!("the trait `{}`: {}", t.id, messages.join("; ")));
        }
    }
    Ok(session)
}

// A contract deployed in the session, at its epoch, or at the session's when that is later: what
// Clarinet found in it. An error for an input that cannot be deployed at all.
fn deploy(session: &mut Session, c: &Contract) -> Result<Found, String> {
    let name = &c.name;
    let clarity_version = match c.version {
        1 => ClarityVersion::Clarity1,
        2 => ClarityVersion::Clarity2,
        3 => ClarityVersion::Clarity3,
        4 => ClarityVersion::Clarity4,
        5 => ClarityVersion::Clarity5,
        6 => ClarityVersion::Clarity6,
        7 => ClarityVersion::Clarity7,
        v => return Err(format!("`{name}`: Clarity {v}; a version is 1 to 7")),
    };
    let wanted: StacksEpochId = c.epoch.parse().map_err(|_| {
        let epoch = &c.epoch;
        format!("`{name}`: `{epoch}` is not an epoch, such as 2.05 or 4.1")
    })?;
    if wanted > session.interpreter.datastore.get_current_epoch() {
        session.update_epoch(wanted);
    }
    let contract = ClarityContract {
        code_source: ClarityCodeSource::ContractInMemory(c.source.clone()),
        name: name
            .parse()
            .map_err(|e| format!("`{name}`: not a contract name ({e:?})"))?,
        deployer: ContractDeployer::Address(c.issuer.as_deref().unwrap_or(DEPLOYER).to_owned()),
        clarity_version,
        epoch: Epoch::Specific(session.interpreter.datastore.get_current_epoch()),
        skip_analysis: !c.lint,
    };
    let deployed = session.deploy_contract(&contract, false, None, PostConditionCheck::Unchecked);
    let accepted = deployed.is_ok();
    // As `clarinet check` writes them: those of the deployment, then the lints.
    let (diagnostics, lints): (Vec<_>, Vec<_>) = match deployed {
        Ok(result) => {
            let found = result.execution_result.diagnostics.into_iter();
            (
                found.map(LintDiagnostic::from).collect(),
                result.lint_diagnostics,
            )
        }
        Err(refused) => refused.into_iter().partition(|d| d.lint_name.is_none()),
    };
    let found = diagnostics.into_iter().chain(lints).collect();
    Ok(if accepted { Ok(found) } else { Err(found) })
}
