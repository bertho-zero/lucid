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
            if names::contract_id(&id) {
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

// The contracts that the source of `contract` names and that remain to fetch: those that the
// compiler does not know and that `seen` does not hold, which takes them.
pub fn remaining(contract: &Fetched, seen: &mut BTreeSet<String>) -> Vec<String> {
    let deployer = contract
        .id
        .split_once('.')
        .map_or("", |(address, _)| address);
    references(&contract.source, deployer)
        .into_iter()
        .filter(|called| names::provided(called).is_none() && seen.insert(called.clone()))
        .collect()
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
// that the manifest already has, each with the contract that names it.
pub struct Add {
    // The dependency that the manifest already names and whose files the project lacks, fetched
    // into them (the playground's *Fetch*): its index in `dependencies`, its source, and whether
    // the entry has a `publish_height`.
    named: Option<(usize, String, bool)>,
    seen: BTreeSet<String>,
    queue: VecDeque<(String, Option<String>)>,
    fetched: Vec<(Fetched, Option<String>)>,
}

// What an addition writes, once every contract is fetched and checked: the files, by their path
// from the folder of the manifest, the entries to add to its `dependencies`, the height to set on
// the entry that it already has, and a line for each contract.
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
    fn start(text: &str, id: &str, named: bool) -> Result<Self, Refused> {
        if let Some(refusal) = refused(id) {
            return Err(Refused::Id(refusal));
        }
        let dependencies = dependencies(text).map_err(Refused::Manifest)?;
        let mut seen: BTreeSet<String> = dependencies
            .iter()
            .filter_map(|d| d["name"].as_str().map(str::to_owned))
            .collect();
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
        })
    }
    // The contract to fetch next, and the contract that names it; none once all are fetched.
    pub fn next(&self) -> Option<&(String, Option<String>)> {
        self.queue.front()
    }
    // The contracts fetched, and those known to fetch, these included.
    pub fn count(&self) -> (usize, usize) {
        let done = self.fetched.len();
        (done, done + self.queue.len())
    }
    // The answers of the node `base` for the contract to fetch next (`read`): each contract that
    // its source names and that remains to fetch, queued.
    pub fn take(
        &mut self,
        base: &str,
        served: Option<Vec<u8>>,
        body: Option<&[u8]>,
    ) -> Result<(), String> {
        let (next, caller) = self.queue.pop_front().expect("a contract to fetch");
        let contract = read(&next, base, served, body)?;
        for called in remaining(&contract, &mut self.seen) {
            self.queue.push_back((called, Some(next.clone())));
        }
        self.fetched.push((contract, caller));
        Ok(())
    }
    // What is written, in the order where the contracts were fetched: the source of each, the
    // interface as served beside the one asked for and the epoch and the version beside the
    // others, and the entry of each in `dependencies` with the height that published it.
    pub fn written(&self) -> Written {
        let mut written = Written {
            files: vec![],
            entries: vec![],
            height: None,
            lines: vec![],
        };
        for (contract, caller) in &self.fetched {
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
                None => contract.served.clone(),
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
            let called = caller
                .as_ref()
                .map_or(String::new(), |c| format!(", called by {c}"));
            written.lines.push(format!(
                "{source}: {}, published at height {}{called}",
                contract.id, contract.publish_height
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

    // What remains to fetch of what a source names: not what the compiler knows (the SIP-010
    // trait), not what is already there, each once.
    #[test]
    fn a_source_names_what_remains_to_fetch() {
        let id = format!("{DEPLOYER}.price-oracle");
        let (served, body) = answers(ORACLE, get_price(), 42);
        let oracle = read(&id, "https://api.hiro.so", Some(served), Some(&body)).unwrap();
        let mut seen = BTreeSet::from([id.clone()]);
        let feed = format!("{DEPLOYER}.price-feed");
        assert_eq!(remaining(&oracle, &mut seen), std::slice::from_ref(&feed));
        assert!(seen.contains(&feed));
        assert!(remaining(&oracle, &mut seen).is_empty());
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
}
