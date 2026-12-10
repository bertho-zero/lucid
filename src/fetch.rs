// What `lucidc deps add` decides (v0.15, step 15c-1), without the network nor the disk: the node
// that serves a contract, its answers read and its source checked against its interface, the
// contracts that the source names and that remain to fetch, and what is written of each one, its
// files and its entry in the manifest. Out of deps.rs and of the feature `cli` since v0.16 (step
// 16b-3), so that the playground fetches a dependency as the command does: the network is the
// caller's (curl in deps.rs, `fetch` in the page), and both ask this module what to fetch next
// and what to write.
use crate::{ast::Sexp, lexer::Lexer, manifest, names};
use serde_json::{Map, Value};
use std::collections::{BTreeSet, VecDeque};
use std::path::Path;

// The node that serves `id`: the one given, or the API of Hiro on the network of its address.
pub fn node(id: &str, api: Option<&str>) -> String {
    match api {
        Some(api) => api.trim_end_matches('/').to_owned(),
        None if id.starts_with("ST") || id.starts_with("SN") => {
            "https://api.testnet.hiro.so".into()
        }
        None => "https://api.hiro.so".into(),
    }
}

// Where the node `base` serves the interface and the source of `id`.
pub fn urls(base: &str, id: &str) -> (String, String) {
    let (address, name) = id.split_once('.').expect("a contract id");
    (
        format!("{base}/v2/contracts/interface/{address}/{name}"),
        format!("{base}/v2/contracts/source/{address}/{name}?proof=0"),
    )
}

// A deployed contract, as the node serves it.
pub struct Fetched {
    pub id: String,
    pub source: String,
    pub publish_height: u64,
    // The interface, as served, and read.
    pub served: Vec<u8>,
    pub interface: Value,
}

// The answers of the node `base` for `id`: its interface and the body of its source, `None` for
// one that it does not have (a 404). Read, the source checked against the interface: the same
// public and read-only functions, with parameters of the same types.
pub fn read(
    id: &str,
    base: &str,
    served: Option<Vec<u8>>,
    body: Option<&[u8]>,
) -> Result<Fetched, String> {
    let missing = || format!("`{id}` is not deployed: {base} does not have it");
    let served = served.ok_or_else(missing)?;
    let body = body.ok_or_else(missing)?;
    // Read as text, then as JSON: `serde_json::from_slice` would add its own reader to the module
    // (7 KB); only the message of a body that is not UTF-8 differs.
    let json = |bytes: &[u8]| -> Result<Value, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        serde_json::from_str(text).map_err(|e| e.to_string())
    };
    let interface =
        json(&served).map_err(|e| format!("the interface of `{id}` from {base}: {e}"))?;
    let body = json(body).map_err(|e| format!("the source of `{id}` from {base}: {e}"))?;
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
pub fn metadata(interface: &Value) -> String {
    let metadata = serde_json::json!({
        "epoch": interface["epoch"],
        "clarity_version": interface["clarity_version"],
    });
    format!("{metadata}\n")
}

// The contracts that a Clarity source names, `'ADDRESS.name` and `.name` (of its deployer), with
// a trait after them or not; not in a comment nor in a string. The source is read as `lucidc
// import` reads it (lexer.rs, `clarity_source`, v0.17): inside the braces of a tuple, `:` and `,`
// separate, so that `{ pool: 'SP….pool, … }` names `'SP….pool`, which the reader of `clarity`
// blocks keeps as `'SP….pool,`. Each with whether the source calls it (v0.17): `contract-call?` on
// its literal or on a constant that holds it, one of its traits (`use-trait`, `impl-trait`), or
// the literal given to a call, `contract-call?` or a function of the contract, anywhere in its
// arguments (in a tuple, a list…), the literal or a constant that holds it, which Clarity checks
// at deployment against a parameter that is a trait (step 17h). A contract named only as a value
// otherwise, a principal compared or stored, may never have been deployed. What is called says
// what a file must be given (`lucidc import FILE.clar`), which no chain has deployed; a deployed
// source needs none of what the node lacks (`Add`, step 17i). Without a deployer (`lucidc import
// FILE.clar`, step 17e), `.token` is given by its name, `token`.
pub fn references(source: &str, deployer: Option<&str>) -> Vec<(String, bool)> {
    let (named, called, _) = read_references(source, deployer);
    named
        .into_iter()
        .map(|id| {
            let calls = called.contains(&id);
            (id, calls)
        })
        .collect()
}
// The contracts that a source needs deployed before it, as Clarinet orders a deployment (v0.17,
// step 17j): those it calls by `contract-call?`, on a literal or on a constant that holds it, and
// those whose trait it names (`use-trait`, `impl-trait`). Not a literal given to a call, which
// Clarinet orders only when the parameter is a trait.
pub fn needed(source: &str, deployer: Option<&str>) -> BTreeSet<String> {
    read_references(source, deployer).2
}
// The contracts that a source names, those that it calls (`references`), and those that it
// needs deployed before it (`needed`).
fn read_references(
    source: &str,
    deployer: Option<&str>,
) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
    // The contract that an atom names, and whether it names one of its traits.
    let contract = |text: &str| -> Option<(String, bool)> {
        // `'SP….token`, `'SP….token.trait`; `.token`, `.token.trait` of the deployer.
        let qualified = match (text.strip_prefix('\''), deployer) {
            (Some(qualified), _) => qualified.to_owned(),
            (None, Some(deployer)) => format!("{deployer}.{}", text.strip_prefix('.')?),
            (None, None) => {
                let parts: Vec<&str> = text.strip_prefix('.')?.split('.').collect();
                let name = parts[0].to_owned();
                return names::valid_name(&name).then_some((name, parts.len() > 1));
            }
        };
        let parts: Vec<&str> = qualified.split('.').collect();
        let id = parts.iter().take(2).copied().collect::<Vec<_>>().join(".");
        names::contract_id(&id).then_some((id, parts.len() > 2))
    };
    // The contracts named, those called, and those needed before.
    type Found = (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>);
    struct Read<'r> {
        contract: &'r dyn Fn(&str) -> Option<(String, bool)>,
        // `(define-constant TOKEN 'SP….token)`: the constants that hold a contract.
        constants: Vec<(&'r str, String)>,
        // The functions that the source defines.
        functions: BTreeSet<&'r str>,
    }
    // `argument`: the form stands in the arguments of a call.
    fn walk(form: &Sexp, read: &Read, argument: bool, found: &mut Found) {
        if form.items.is_empty() {
            if let Some((id, trait_of)) = (read.contract)(&form.text) {
                if trait_of || argument {
                    found.1.insert(id.clone());
                }
                if trait_of {
                    found.2.insert(id.clone());
                }
                found.0.insert(id);
            } else if argument {
                if let Some((_, id)) = read.constants.iter().find(|(n, _)| *n == form.text) {
                    found.1.insert(id.clone());
                }
            }
            return;
        }
        let head = form.head();
        if head == "contract-call?" {
            let callee = form.items.get(1).map_or("", |c| c.text.as_str());
            let constant = read.constants.iter().find(|(name, _)| *name == callee);
            let id = (read.contract)(callee)
                .map(|(id, _)| id)
                .or_else(|| constant.map(|(_, id)| id.clone()));
            if let Some(id) = id {
                found.0.insert(id.clone());
                found.1.insert(id.clone());
                found.2.insert(id);
            }
            for (k, item) in form.items.iter().enumerate() {
                walk(item, read, argument || k > 2, found);
            }
            return;
        }
        // A call of a function of the contract: its arguments; not the definition itself.
        let call = !form.text.starts_with('{') && read.functions.contains(head);
        for (k, item) in form.items.iter().enumerate() {
            walk(item, read, argument || (call && k > 0), found);
        }
    }
    let forms = Lexer::clarity_source(source)
        .map(|read| read.forms)
        .unwrap_or_default();
    let constants: Vec<(&str, String)> = forms
        .iter()
        .filter(|f| f.head() == "define-constant" && f.items.len() == 3)
        .filter_map(|f| Some((f.items[1].text.as_str(), contract(&f.items[2].text)?.0)))
        .collect();
    let functions: BTreeSet<&str> = forms
        .iter()
        .filter(|f| {
            matches!(
                f.head(),
                "define-public" | "define-read-only" | "define-private"
            )
        })
        .filter_map(|f| Some(f.items.get(1)?.items.first()?.text.as_str()))
        .collect();
    let read = Read {
        contract: &contract,
        constants,
        functions,
    };
    let mut found = Found::default();
    for form in &forms {
        // The signature of a definition is no call: `(define-private (f (x uint)) …)`.
        match form.head() {
            "define-public" | "define-read-only" | "define-private" => {
                for item in form.items.iter().skip(2) {
                    walk(item, &read, false, &mut found);
                }
            }
            _ => walk(form, &read, false, &mut found),
        }
    }
    found
}

// The contracts that the source of `contract` names, but those that the compiler knows, each with
// whether it calls it.
fn named(contract: &Fetched) -> Vec<(String, bool)> {
    let deployer = contract
        .id
        .split_once('.')
        .map_or("", |(address, _)| address);
    let mut found = references(&contract.source, Some(deployer));
    found.retain(|(id, _)| names::provided(id).is_none());
    found
}

// Why `id` is not fetched, before the manifest is read: it is not the id of a deployed contract,
// or the compiler knows it.
pub fn refused(id: &str) -> Option<String> {
    if !names::contract_id(id) {
        return Some(format!(
            "`{id}` is not the id of a deployed contract, ADDRESS.name"
        ));
    }
    names::provided(id).map(|reason| {
        format!(
            "`{id}` is known to the compiler, and {reason}: a source imports it with no dependency"
        )
    })
}

// The dependencies of the manifest whose text is `text`, each as written. Its errors stand at
// their place in it (v0.16).
pub fn dependencies(text: &str) -> Result<Vec<Value>, manifest::Refusal> {
    let value: Value = serde_json::from_str(text).map_err(|e| manifest::Refusal::json(text, &e))?;
    match value.get("dependencies") {
        None => Ok(vec![]),
        Some(Value::Array(list)) => Ok(list.clone()),
        Some(_) => Err(manifest::value_refusal(
            text,
            &[manifest::key("dependencies")],
            "`dependencies` is not a list".into(),
        )),
    }
}
// The contracts of the manifest whose text is `text`, each as written; none when it has no list of
// them, which the build refuses.
pub fn contracts(text: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.get("contracts")?.as_array().cloned())
        .unwrap_or_default()
}
// The path of the field `field` of the dependency `index` in the manifest.
pub fn field(index: usize, field: &str) -> [manifest::Step; 3] {
    [
        manifest::key("dependencies"),
        manifest::Step::Index(index),
        manifest::key(field),
    ]
}

// Why a contract is not added: about its id, or about the manifest, at a place in its text.
pub enum Refused {
    Id(String),
    Manifest(manifest::Refusal),
}

// A dependency being added, fetched one contract at a time by the caller: the contract asked
// for, then each one that a fetched source names, but those that the compiler knows and those
// that the manifest already has, each with the contract that names it. A contract that a fetched
// source names and that the node does not have is recorded as not deployed, and the addition goes
// on (v0.17): 11.7% of the contracts of mainnet name one, a token its future DEX. Wherever the
// source names it (step 17i): the chain deployed that source without it, which proves it was not
// needed there, as a value or as an argument; only the contract asked for must be deployed. 17h
// made one given to a call an error, for a contract that a copy of the node lacked, not the chain.
pub struct Add {
    // The dependency that the manifest already names and whose files the project lacks, fetched
    // into them (the playground's *Fetch*): its index in `dependencies`, its source, and whether
    // the entry has a `publish_height`.
    named: Option<(usize, String, bool)>,
    seen: BTreeSet<String>,
    queue: VecDeque<(String, Option<String>)>,
    fetched: Vec<(Fetched, Option<String>)>,
    // Each contract that a fetched source calls, with that source: its line says `called by`.
    calls: Vec<(String, String)>,
    // The contracts not deployed, each with the contract that names it.
    absent: Vec<(String, String)>,
    // `lucidc import ID` (step 17e): the contract asked for is the one imported, no dependency.
    imported: bool,
}

// What an addition writes, once every contract is fetched and checked: the files, by their path
// from the folder of the manifest, the entries to add to its `dependencies` (a contract not
// deployed among them, `{ "name": "SP….dex", "deployed": false }`), the height to set on the entry
// that it already has, and a line for each contract.
pub struct Written {
    pub files: Vec<(String, Vec<u8>)>,
    pub entries: Vec<Map<String, Value>>,
    pub height: Option<(usize, u64)>,
    pub lines: Vec<String>,
}

impl Add {
    // `lucidc deps add ID`: refused for a contract that the manifest `text` already has.
    pub fn new(text: &str, id: &str) -> Result<Self, Refused> {
        Self::start(text, id, false)
    }
    // A dependency that the manifest `text` names, whose files are missing: fetched into its
    // `source` and the `.json` beside it, its entry kept.
    pub fn missing(text: &str, id: &str) -> Result<Self, Refused> {
        Self::start(text, id, true)
    }
    // `lucidc import ID` (step 17e): the contract to import, then those that it names, fetched as
    // `deps add` fetches them. The contract imported becomes the Lucid source of a new project, not
    // a dependency, and may be one that the compiler knows; the contracts that its source names
    // are written with their interfaces, which type its calls in Lucid (D5).
    pub fn import(id: &str) -> Result<Self, String> {
        if !names::contract_id(id) {
            return Err(format!(
                "`{id}` is not the id of a deployed contract, ADDRESS.name"
            ));
        }
        Ok(Self {
            named: None,
            seen: BTreeSet::from([id.to_owned()]),
            queue: VecDeque::from([(id.to_owned(), None)]),
            fetched: vec![],
            calls: vec![],
            absent: vec![],
            imported: true,
        })
    }
    // The contract imported, once fetched, and the contracts that its source names, fetched.
    pub fn imported(&self) -> Option<(&Fetched, Vec<&Fetched>)> {
        let (root, _) = self.fetched.iter().find(|(_, caller)| caller.is_none())?;
        let named = self
            .fetched
            .iter()
            .filter(|(_, caller)| caller.as_ref() == Some(&root.id));
        Some((root, named.map(|(contract, _)| contract).collect()))
    }
    fn start(text: &str, id: &str, named: bool) -> Result<Self, Refused> {
        if let Some(refusal) = refused(id) {
            return Err(Refused::Id(refusal));
        }
        let dependencies = dependencies(text).map_err(Refused::Manifest)?;
        let mut seen: BTreeSet<String> = dependencies
            .iter()
            .filter_map(|d| d["name"].as_str().map(str::to_owned))
            .collect();
        // A contract of the project deployed at an id (v0.17, step 17j): written in Lucid, never
        // fetched as a dependency.
        let contracts = contracts(text);
        if let Some(index) = contracts.iter().position(|c| c["name"] == id) {
            let message = format!(
                "`{id}` is a contract of the project, written in Lucid and deployed at its id: \
                 `lucidc deps add` fetches a contract written in Clarity"
            );
            let at = [
                manifest::key("contracts"),
                manifest::Step::Index(index),
                manifest::key("name"),
            ];
            return Err(Refused::Manifest(manifest::value_refusal(
                text, &at, message,
            )));
        }
        seen.extend(
            contracts
                .iter()
                .filter_map(|c| c["name"].as_str().map(str::to_owned)),
        );
        let index = dependencies.iter().position(|d| d["name"] == id);
        let named = match (named, index) {
            (false, None) => {
                seen.insert(id.to_owned());
                None
            }
            (false, Some(index)) => {
                let message = format!(
                    "`{id}` is already a dependency; `lucidc deps check` compares it with the \
                     deployed contract"
                );
                let at = field(index, "name");
                return Err(Refused::Manifest(manifest::value_refusal(
                    text, &at, message,
                )));
            }
            (true, None) => {
                return Err(Refused::Id(format!(
                    "`{id}` is not a dependency of the manifest"
                )))
            }
            (true, Some(index)) => {
                let entry = &dependencies[index];
                let Some(source) = entry["source"].as_str() else {
                    let message = format!("the dependency `{id}` has no `source`");
                    let at = [manifest::key("dependencies"), manifest::Step::Index(index)];
                    return Err(Refused::Manifest(manifest::value_refusal(
                        text, &at, message,
                    )));
                };
                let height = entry.get("publish_height").is_some();
                Some((index, source.to_owned(), height))
            }
        };
        Ok(Self {
            named,
            seen,
            queue: VecDeque::from([(id.to_owned(), None)]),
            fetched: vec![],
            calls: vec![],
            absent: vec![],
            imported: false,
        })
    }
    // The contract to fetch next, and the contract that names it; none once all are fetched.
    pub fn next(&self) -> Option<&(String, Option<String>)> {
        self.queue.front()
    }
    // The contracts fetched or found not deployed, and those known to fetch, these included.
    pub fn count(&self) -> (usize, usize) {
        let done = self.fetched.len() + self.absent.len();
        (done, done + self.queue.len())
    }
    // The answers of the node `base` for the contract to fetch next (`read`): each contract that
    // its source names and that remains to fetch, queued. A contract that the node does not have,
    // named by a fetched source, is recorded as not deployed (step 17i); the one asked for is an
    // error.
    pub fn take(
        &mut self,
        base: &str,
        served: Option<Vec<u8>>,
        body: Option<&[u8]>,
    ) -> Result<(), String> {
        let (next, caller) = self.queue.pop_front().expect("a contract to fetch");
        if served.is_none() || body.is_none() {
            if let Some(caller) = caller {
                self.absent.push((next, caller));
                return Ok(());
            }
        }
        let contract = read(&next, base, served, body)?;
        for (id, calls) in named(&contract) {
            if calls {
                self.calls.push((next.clone(), id.clone()));
            }
            if self.seen.insert(id.clone()) {
                self.queue.push_back((id, Some(next.clone())));
            }
        }
        self.fetched.push((contract, caller));
        Ok(())
    }
    // What is written, in the order where the contracts were fetched: the source of each, the
    // interface as served beside the one asked for and the epoch and the version beside the
    // others, and the entry of each in `dependencies` with the height that published it; then
    // the entry of each contract not deployed. For an import, the contract imported is left out
    // unless a contract that it names calls it back, and the interface as served is written
    // beside each contract that it names.
    pub fn written(&self) -> Written {
        let mut written = Written {
            files: vec![],
            entries: vec![],
            height: None,
            lines: vec![],
        };
        let imported = self
            .imported()
            .filter(|_| self.imported)
            .map(|(r, _)| &r.id);
        // The contract imported, called back by a contract that it names: a dependency too, as on
        // chain, where that contract calls the original, not the Lucid deployed from another
        // address (step 19a).
        let back = imported.and_then(|root| {
            (self.calls.iter())
                .find(|(by, id)| id == root && by != root)
                .map(|(by, _)| by)
        });
        for (contract, caller) in &self.fetched {
            let root = imported.is_some() && caller.is_none();
            if root && back.is_none() {
                continue;
            }
            let named = self.named.as_ref().filter(|_| caller.is_none());
            let source = match named {
                Some((_, source, _)) => source.clone(),
                None => format!("deps/{}.clar", contract.id),
            };
            let beside = Path::new(&source).with_extension("json");
            written
                .files
                .push((source.clone(), contract.source.clone().into_bytes()));
            let interface = match caller {
                None if root => metadata(&contract.interface).into_bytes(),
                None => contract.served.clone(),
                Some(c) if imported == Some(c) => contract.served.clone(),
                Some(_) => metadata(&contract.interface).into_bytes(),
            };
            written
                .files
                .push((beside.to_string_lossy().into_owned(), interface));
            match named {
                Some(&(index, _, false)) => {
                    written.height = Some((index, contract.publish_height));
                }
                Some(_) => {}
                None => written.entries.push(entry(contract, &source)),
            }
            let called = match (caller, back) {
                (None, Some(by)) if root => format!(", called by {by}"),
                _ => caller.as_ref().map_or(String::new(), |c| {
                    let calls = (self.calls.iter()).any(|(by, id)| by == c && *id == contract.id);
                    format!(", {} by {c}", if calls { "called" } else { "named" })
                }),
            };
            written.lines.push(format!(
                "{source}: {}, published at height {}{called}",
                contract.id, contract.publish_height
            ));
        }
        for (id, caller) in &self.absent {
            let mut entry = Map::new();
            entry.insert("name".into(), id.as_str().into());
            entry.insert("deployed".into(), false.into());
            written.entries.push(entry);
            let calls = (self.calls.iter()).any(|(by, called)| by == caller && called == id);
            written.lines.push(format!(
                "{id}: not deployed, {} by {caller}: recorded in `dependencies`, not fetched",
                if calls { "called" } else { "named" }
            ));
        }
        written
    }
}

// The entry of a fetched contract in the `dependencies` of the manifest: its id, its source and
// the height that published it.
fn entry(contract: &Fetched, source: &str) -> Map<String, Value> {
    let mut entry = Map::new();
    entry.insert("name".into(), contract.id.as_str().into());
    entry.insert("source".into(), source.into());
    entry.insert("publish_height".into(), contract.publish_height.into());
    entry
}

#[cfg(test)]
mod tests {
    use super::*;

    // The contracts named in code, qualified or of the deployer, a trait after them or not;
    // not those of a comment or a string, nor a standard principal. Called (v0.17): through
    // `contract-call?`, on a literal or on a constant, or for a trait, or given to a call, in a
    // tuple too (step 17h); or named as a value.
    #[test]
    fn a_source_names_the_contracts_it_calls() {
        let source = "(use-trait ft 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)\n\
            ;; 'SP000000000000000000002Q6VF78.in-a-comment\n\
            (define-constant NOTE \"'SP000000000000000000002Q6VF78.in-a-string\")\n\
            (define-constant VAULT .vault)\n\
            (define-constant DEX 'SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.token-dex)\n\
            (define-read-only (f) (contract-call? .registry get u1))\n\
            (define-read-only (g) (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token get-balance tx-sender))\n\
            (define-read-only (h) (is-eq tx-sender 'SP000000000000000000002Q6VF78))\n\
            (define-read-only (i) (contract-call? VAULT total))\n\
            (define-read-only (j) (or (is-eq contract-caller DEX) (is-eq contract-caller .router)))\n\
            (define-constant POOL 'SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.pool-e)\n\
            (define-private (helper (p principal) (q principal)) (ok p))\n\
            (define-public (k) (contract-call? .swap route (list {pool: 'SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.pool-a, x: .token-b,})))\n\
            (define-public (l) (helper .pool-c POOL))\n\
            (define-read-only (m) {owner: 'SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.owner-d, n: u1})";
        let found = references(source, Some("SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00"));
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            [
                (
                    "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token".to_owned(),
                    true
                ),
                (
                    "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard"
                        .to_owned(),
                    true
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.owner-d".to_owned(),
                    false
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.pool-a".to_owned(),
                    true
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.pool-c".to_owned(),
                    true
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.pool-e".to_owned(),
                    true
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.registry".to_owned(),
                    true
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.router".to_owned(),
                    false
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.swap".to_owned(),
                    true
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.token-b".to_owned(),
                    true
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.token-dex".to_owned(),
                    false
                ),
                (
                    "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.vault".to_owned(),
                    true
                ),
            ]
        );
        // Needed before it (step 17j), as Clarinet orders a deployment: a contract called, on a
        // literal or a constant, and one whose trait it names; not one given to a call.
        let needed = needed(source, Some("SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00"));
        assert_eq!(
            needed.into_iter().collect::<Vec<_>>(),
            [
                "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token",
                "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard",
                "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.registry",
                "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.swap",
                "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00.vault",
            ]
        );
    }

    const DEPLOYER: &str = "SPFCGF789WX1B737VQYAQ6BG3QYVMJGPDKRKYK00";
    // The answers of a node for a contract: its interface, typed by `functions`, and its source.
    fn answers(source: &str, functions: Value, height: u64) -> (Vec<u8>, Vec<u8>) {
        let interface = serde_json::json!({"functions": functions, "variables": [], "maps": [],
            "fungible_tokens": [], "non_fungible_tokens": [], "epoch": "Epoch30",
            "clarity_version": "Clarity3"});
        let body = serde_json::json!({"source": source, "publish_height": height, "proof": ""});
        (
            interface.to_string().into_bytes(),
            body.to_string().into_bytes(),
        )
    }
    fn get_price() -> Value {
        serde_json::json!([{"name": "get-price", "access": "read_only", "args": [],
            "outputs": {"type": {"response": {"ok": "uint128", "error": "uint128"}}}}])
    }
    const FEED: &str = "(define-read-only (get-price) (ok u100))\n";
    const ORACLE: &str = "(use-trait ft 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)\n\
        (define-read-only (get-price) (contract-call? .price-feed get-price))\n";

    // The node of an address: Hiro's on its network, or the one given; where it serves a contract.
    #[test]
    fn the_node_is_that_of_the_network_of_the_address() {
        assert_eq!(node("SP2.x", None), "https://api.hiro.so");
        assert_eq!(node("SM2.x", None), "https://api.hiro.so");
        assert_eq!(node("ST2.x", None), "https://api.testnet.hiro.so");
        assert_eq!(node("SN2.x", None), "https://api.testnet.hiro.so");
        assert_eq!(
            node("ST2.x", Some("https://node.example/")),
            "https://node.example"
        );
        assert_eq!(
            urls("https://api.hiro.so", "SP2.price-feed"),
            (
                "https://api.hiro.so/v2/contracts/interface/SP2/price-feed".into(),
                "https://api.hiro.so/v2/contracts/source/SP2/price-feed?proof=0".into()
            )
        );
    }

    // A source checked against its interface: refused when they differ, when the node does not
    // have the contract, when an answer is not the node's.
    #[test]
    fn a_fetched_source_agrees_with_its_interface() {
        let id = format!("{DEPLOYER}.price-feed");
        let base = "https://api.hiro.so";
        let (served, body) = answers(FEED, get_price(), 41);
        let fetched = read(&id, base, Some(served.clone()), Some(&body)).unwrap();
        assert_eq!(fetched.source, FEED);
        assert_eq!(fetched.publish_height, 41);
        assert_eq!(fetched.served, served);
        let (lying, _) = answers(FEED, serde_json::json!([]), 41);
        assert_eq!(
            read(&id, base, Some(lying), Some(&body)).err().unwrap(),
            format!("the source of `{id}` from {base} does not match its interface: the source has a function that the interface lacks, `get-price`")
        );
        assert_eq!(
            read(&id, base, None, Some(&body)).err().unwrap(),
            format!("`{id}` is not deployed: {base} does not have it")
        );
        assert_eq!(
            read(&id, base, Some(served.clone()), None).err().unwrap(),
            format!("`{id}` is not deployed: {base} does not have it")
        );
        let refused = read(&id, base, Some(served), Some(b"{\"source\": 1}")).err();
        assert!(refused
            .unwrap()
            .contains("has no `source` or no `publish_height`"));
    }

    // What a source names that the compiler does not know: not the SIP-010 trait.
    #[test]
    fn a_source_names_what_remains_to_fetch() {
        let id = format!("{DEPLOYER}.price-oracle");
        let (served, body) = answers(ORACLE, get_price(), 42);
        let oracle = read(&id, "https://api.hiro.so", Some(served), Some(&body)).unwrap();
        let feed = format!("{DEPLOYER}.price-feed");
        assert_eq!(named(&oracle), [(feed, true)]);
    }

    // An addition: refused for an id that is none, a contract that the compiler knows, a manifest
    // that is not one, a dependency already there; then a contract and the one it calls, fetched
    // in turn, and what is written: the files, the entries, a line each.
    #[test]
    fn a_dependency_is_added_with_what_it_calls() {
        let manifest = "{\n  \"contracts\": [\n    { \"name\": \"reader\", \"source\": \"Reader.luc\" }\n  ]\n}\n";
        let message = |refused: Result<Add, Refused>| match refused.err().unwrap() {
            Refused::Id(message) => message,
            Refused::Manifest(refusal) => refusal.message,
        };
        assert!(message(Add::new(manifest, "SP2")).contains("is not the id of a deployed contract"));
        assert_eq!(
            message(Add::new(manifest, "SP000000000000000000002Q6VF78.pox-4")),
            "`SP000000000000000000002Q6VF78.pox-4` is known to the compiler, and Clarinet \
             provides it: a source imports it with no dependency"
        );
        assert!(matches!(
            Add::new("{\"contracts\": [", "SP2.x"),
            Err(Refused::Manifest(_))
        ));
        let oracle = format!("{DEPLOYER}.price-oracle");
        let feed = format!("{DEPLOYER}.price-feed");
        let there = format!(
            "{{\"contracts\": [], \"dependencies\": [{{\"name\": \"{oracle}\", \"source\": \"o.clar\"}}]}}"
        );
        let Err(Refused::Manifest(refusal)) = Add::new(&there, &oracle) else {
            panic!("a dependency added twice");
        };
        assert!(refusal.message.ends_with(
            "is already a dependency; `lucidc deps check` compares it with the deployed contract"
        ));
        let (start, end) = refusal.range.unwrap();
        assert_eq!(&there[start..end], format!("\"{oracle}\""));

        let mut adding = Add::new(manifest, &oracle).ok().unwrap();
        assert_eq!(adding.next(), Some(&(oracle.clone(), None)));
        assert_eq!(adding.count(), (0, 1));
        let base = node(&oracle, None);
        let (served, body) = answers(ORACLE, get_price(), 42);
        adding
            .take(&base, Some(served.clone()), Some(&body))
            .unwrap();
        assert_eq!(adding.next(), Some(&(feed.clone(), Some(oracle.clone()))));
        assert_eq!(adding.count(), (1, 2));
        let (feed_served, feed_body) = answers(FEED, get_price(), 41);
        adding
            .take(&base, Some(feed_served), Some(&feed_body))
            .unwrap();
        assert_eq!(adding.next(), None);
        let written = adding.written();
        let paths: Vec<&str> = written.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [
                format!("deps/{oracle}.clar"),
                format!("deps/{oracle}.json"),
                format!("deps/{feed}.clar"),
                format!("deps/{feed}.json")
            ]
        );
        assert_eq!(written.files[1].1, served);
        assert_eq!(
            written.files[3].1,
            b"{\"clarity_version\":\"Clarity3\",\"epoch\":\"Epoch30\"}\n"
        );
        let entries: Vec<String> = written.entries.iter().map(manifest::entry_text).collect();
        assert_eq!(
            entries,
            [
                format!("{{ \"name\": \"{oracle}\", \"source\": \"deps/{oracle}.clar\", \"publish_height\": 42 }}"),
                format!("{{ \"name\": \"{feed}\", \"source\": \"deps/{feed}.clar\", \"publish_height\": 41 }}"),
            ]
        );
        assert_eq!(written.height, None);
        assert_eq!(
            written.lines,
            [
                format!("deps/{oracle}.clar: {oracle}, published at height 42"),
                format!("deps/{feed}.clar: {feed}, published at height 41, called by {oracle}"),
            ]
        );
        // A contract of the project deployed at its id (step 17j): refused at its name, and
        // never fetched as one that a source names.
        let converted =
            format!("{{\"contracts\": [{{\"name\": \"{feed}\", \"source\": \"src/Feed.luc\"}}]}}");
        let Err(Refused::Manifest(refusal)) = Add::new(&converted, &feed) else {
            panic!("a contract of the project fetched as a dependency");
        };
        assert!(refusal
            .message
            .ends_with("is a contract of the project, written in Lucid and deployed at its id: `lucidc deps add` fetches a contract written in Clarity"));
        let (start, end) = refusal.range.unwrap();
        assert_eq!(&converted[start..end], format!("\"{feed}\""));
        let mut adding = Add::new(&converted, &oracle).ok().unwrap();
        adding.take(&base, Some(served), Some(&body)).unwrap();
        assert_eq!(
            adding.next(),
            None,
            "the contract of the project is fetched"
        );
    }

    // `lucidc import ID` (step 17e): the contract imported is fetched first and is no dependency,
    // even one that the compiler knows; the contracts that it names are written with their
    // interfaces as served, those that they name with their epoch and version only. A file names
    // a contract of its deployer by its name.
    #[test]
    fn a_contract_imported_is_no_dependency_and_what_it_calls_keeps_its_interface() {
        assert!(Add::import("SP2")
            .err()
            .unwrap()
            .contains("is not the id of a deployed contract"));
        assert!(Add::import("SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token").is_ok());
        let oracle = format!("{DEPLOYER}.price-oracle");
        let feed = format!("{DEPLOYER}.price-feed");
        let source = format!("{DEPLOYER}.price-source");
        let mut adding = Add::import(&oracle).unwrap();
        assert!(adding.imported().is_none());
        let base = node(&oracle, None);
        let (served, body) = answers(ORACLE, get_price(), 42);
        adding.take(&base, Some(served), Some(&body)).unwrap();
        let feed_source = "(define-read-only (get-price) (contract-call? .price-source get-price))";
        let (feed_served, feed_body) = answers(feed_source, get_price(), 41);
        adding
            .take(&base, Some(feed_served.clone()), Some(&feed_body))
            .unwrap();
        let (source_served, source_body) = answers(FEED, get_price(), 40);
        adding
            .take(&base, Some(source_served), Some(&source_body))
            .unwrap();
        assert_eq!(adding.next(), None);
        let (root, named) = adding.imported().unwrap();
        assert_eq!(root.id, oracle);
        assert_eq!(
            named.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            [feed.as_str()]
        );
        let written = adding.written();
        let paths: Vec<&str> = written.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [
                format!("deps/{feed}.clar"),
                format!("deps/{feed}.json"),
                format!("deps/{source}.clar"),
                format!("deps/{source}.json")
            ]
        );
        assert_eq!(written.files[1].1, feed_served);
        assert_eq!(
            written.files[3].1,
            b"{\"clarity_version\":\"Clarity3\",\"epoch\":\"Epoch30\"}\n"
        );
        assert_eq!(written.entries.len(), 2);
        assert_eq!(
            written.lines,
            [
                format!("deps/{feed}.clar: {feed}, published at height 41, called by {oracle}"),
                format!("deps/{source}.clar: {source}, published at height 40, called by {feed}"),
            ]
        );
        // Without a deployer, `.name` is `name`; an id stays an id.
        assert_eq!(
            references(
                "(define-read-only (f) (contract-call? .price-feed get-price))\n\
                 (define-constant TOKEN 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token)\n\
                 (impl-trait .traits.reader)\n(define-constant POOL .pool)",
                None
            ),
            [
                (
                    "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token".to_owned(),
                    false
                ),
                ("pool".to_owned(), false),
                ("price-feed".to_owned(), true),
                ("traits".to_owned(), true),
            ]
        );
    }

    // The contract imported, which a contract that it names calls back (step 19a): a dependency
    // too, at the height that published it, its epoch and version beside it, as on chain, where
    // that contract calls the original; named only as a value, it stays out.
    #[test]
    fn a_contract_imported_that_a_dependency_calls_back_is_a_dependency_too() {
        let pool = format!("{DEPLOYER}.pool");
        let launcher = format!("{DEPLOYER}.launcher");
        let pool_source = "(define-constant LAUNCHER .launcher)\n\
                           (define-read-only (get-price) (ok u100))\n";
        let is_pool = serde_json::json!([{"name": "is-pool", "access": "read_only",
            "args": [{"name": "p", "type": "principal"}], "outputs": {"type": "bool"}}]);
        for (calls, functions, kept) in [
            (
                "(define-read-only (get-price) (contract-call? .pool get-price))\n",
                get_price(),
                true,
            ),
            (
                "(define-read-only (is-pool (p principal)) (is-eq p .pool))\n",
                is_pool,
                false,
            ),
        ] {
            let mut adding = Add::import(&pool).unwrap();
            let base = node(&pool, None);
            let (served, body) = answers(pool_source, get_price(), 50);
            adding.take(&base, Some(served), Some(&body)).unwrap();
            let (served, body) = answers(calls, functions, 51);
            adding.take(&base, Some(served), Some(&body)).unwrap();
            assert_eq!(adding.next(), None);
            let written = adding.written();
            let paths: Vec<&str> = written.files.iter().map(|(p, _)| p.as_str()).collect();
            let entries: Vec<String> = written.entries.iter().map(manifest::entry_text).collect();
            if !kept {
                assert_eq!(
                    paths,
                    [
                        format!("deps/{launcher}.clar"),
                        format!("deps/{launcher}.json")
                    ]
                );
                continue;
            }
            assert_eq!(
                paths,
                [
                    format!("deps/{pool}.clar"),
                    format!("deps/{pool}.json"),
                    format!("deps/{launcher}.clar"),
                    format!("deps/{launcher}.json")
                ]
            );
            assert_eq!(written.files[0].1, pool_source.as_bytes());
            assert_eq!(
                written.files[1].1,
                b"{\"clarity_version\":\"Clarity3\",\"epoch\":\"Epoch30\"}\n"
            );
            assert_eq!(
                entries[0],
                format!("{{ \"name\": \"{pool}\", \"source\": \"deps/{pool}.clar\", \"publish_height\": 50 }}")
            );
            assert_eq!(
                written.lines[0],
                format!("deps/{pool}.clar: {pool}, published at height 50, called by {launcher}")
            );
        }
    }

    // A dependency that the manifest names, its files missing: fetched into its source, its
    // entry kept, its height set when the entry has none; refused when the manifest does not
    // name it.
    #[test]
    fn a_missing_dependency_is_fetched_into_its_source() {
        let feed = format!("{DEPLOYER}.price-feed");
        let manifest = format!(
            "{{\"contracts\": [], \"dependencies\": [{{\"name\": \"{feed}\", \"source\": \"lib/feed.clar\"}}]}}"
        );
        assert!(matches!(
            Add::missing("{\"contracts\": []}", &feed),
            Err(Refused::Id(_))
        ));
        let mut adding = Add::missing(&manifest, &feed).ok().unwrap();
        let (served, body) = answers(FEED, get_price(), 41);
        adding
            .take(&node(&feed, None), Some(served.clone()), Some(&body))
            .unwrap();
        let written = adding.written();
        assert_eq!(
            written.files,
            [
                ("lib/feed.clar".to_owned(), FEED.as_bytes().to_vec()),
                ("lib/feed.json".to_owned(), served)
            ]
        );
        assert!(written.entries.is_empty());
        assert_eq!(written.height, Some((0, 41)));
        let dated = manifest.replace("feed.clar\"", "feed.clar\", \"publish_height\": 41");
        let mut adding = Add::missing(&dated, &feed).ok().unwrap();
        let (served, body) = answers(FEED, get_price(), 41);
        adding
            .take(&node(&feed, None), Some(served), Some(&body))
            .unwrap();
        assert_eq!(adding.written().height, None);
    }

    // A contract that a fetched source names as a value and that the node does not have, a DEX
    // that its token names before it is deployed: recorded as not deployed, and the addition goes
    // on (v0.17). One that a fetched source calls or gives to a call too, which the chain deployed
    // without it (step 17i); the contract asked for stays an error.
    #[test]
    fn a_contract_never_deployed_is_recorded() {
        let manifest = "{\"contracts\": [{\"name\": \"token-dex\", \"source\": \"Dex.luc\"}]}";
        let token = format!("{DEPLOYER}.token");
        let dex = format!("{DEPLOYER}.token-dex");
        let router = format!("{DEPLOYER}.router");
        let source = "(define-constant DEX .token-dex)\n\
            (define-read-only (is-dex (p principal)) (is-eq p DEX))\n";
        let is_dex = serde_json::json!([{"name": "is-dex", "access": "read_only",
            "args": [{"name": "p", "type": "principal"}], "outputs": {"type": "bool"}}]);
        let base = node(&token, None);
        let mut adding = Add::new(manifest, &token).ok().unwrap();
        let (served, body) = answers(source, is_dex.clone(), 50);
        adding.take(&base, Some(served), Some(&body)).unwrap();
        assert_eq!(adding.next(), Some(&(dex.clone(), Some(token.clone()))));
        adding.take(&base, None, None).unwrap();
        assert_eq!((adding.next(), adding.count()), (None, (2, 2)));
        let written = adding.written();
        let paths: Vec<&str> = written.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [format!("deps/{token}.clar"), format!("deps/{token}.json")]
        );
        let entries: Vec<String> = written.entries.iter().map(manifest::entry_text).collect();
        assert_eq!(
            entries,
            [
                format!("{{ \"name\": \"{token}\", \"source\": \"deps/{token}.clar\", \"publish_height\": 50 }}"),
                format!("{{ \"name\": \"{dex}\", \"deployed\": false }}"),
            ]
        );
        assert_eq!(
            written.lines[1],
            format!(
                "{dex}: not deployed, named by {token}: recorded in `dependencies`, not fetched"
            )
        );
        // A contract recorded in the manifest is not asked for again.
        let recorded = format!(
            "{{\"contracts\": [], \"dependencies\": [{}, {}]}}",
            entries[0], entries[1]
        );
        assert!(Add::new(&recorded, &dex).is_err());

        // Called by a fetched source, or given to a call in a tuple (step 17i): the source was
        // deployed without them, both recorded, each line saying how the source names it.
        let pool = format!("{DEPLOYER}.pool");
        let calling = format!(
            "{source}(define-public (route) (contract-call? .router swap {{pool: .pool, n: u1}}))\n"
        );
        let route = serde_json::json!([{"name": "is-dex", "access": "read_only",
            "args": [{"name": "p", "type": "principal"}], "outputs": {"type": "bool"}},
            {"name": "route", "access": "public", "args": [],
            "outputs": {"type": {"response": {"ok": "bool", "error": "uint128"}}}}]);
        let mut adding = Add::new(manifest, &token).ok().unwrap();
        let (served, body) = answers(&calling, route, 50);
        adding.take(&base, Some(served), Some(&body)).unwrap();
        let queued = [&pool, &router, &dex].map(|id| (id.to_string(), Some(token.clone())));
        for queued in queued {
            assert_eq!(adding.next(), Some(&queued));
            adding.take(&base, None, None).unwrap();
        }
        assert_eq!((adding.next(), adding.count()), (None, (4, 4)));
        let written = adding.written();
        let entries: Vec<String> = written.entries.iter().map(manifest::entry_text).collect();
        assert_eq!(
            entries[1..],
            [&pool, &router, &dex]
                .map(|id| format!("{{ \"name\": \"{id}\", \"deployed\": false }}"))
        );
        assert_eq!(
            written.lines[1..],
            [(&pool, "called"), (&router, "called"), (&dex, "named")].map(|(id, how)| format!(
                "{id}: not deployed, {how} by {token}: recorded in `dependencies`, not fetched"
            ))
        );
        // The contract asked for.
        let mut adding = Add::new(manifest, &dex).ok().unwrap();
        assert_eq!(
            adding.take(&base, None, None).err().unwrap(),
            format!("`{dex}` is not deployed: {base} does not have it")
        );
    }
}
