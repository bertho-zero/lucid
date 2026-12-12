// `lucidc own ID…` (v0.22, step 22e): a copy, made the project's own and deployed from its
// deployer's address, of contracts that the project holds in Lucid at the id of a deployed
// contract (`lucidc import ID --into`, the page's *Convert in this project*). Outside the feature
// `cli`, as import/project.rs is, so that the playground runs the same; the command
// (import/cli.rs) reads and writes the disk.
//
// For each contract `A.n` given: a contract `n` of the project, its source `src/Name.luc`, as
// `lucidc import A.n` names it in a new project, a copy of the Lucid at the id in which each
// `'A.x` of a contract that is yours is written `.x`: one given, or one at an id whose name a
// contract of the project has, with its interface. When a contract of the project has the name
// `n` and the interface of `A.n`, it is the copy already, and no file is added. In the project's
// own contracts, those that no entry at an id lists, each `'A.n` is written `.n`, in Lucid and in
// `clarity` blocks, the token of the address deleted and nothing else, comments and strings
// untouched: they call the copy. The contracts at an id are untouched: they call the originals,
// as on chain. The entry of `A.n` stays while a contract left at its id, Lucid or Clarity, names
// it; otherwise it goes, with its source in `deps/` and `out_dir/A.n.clar`, the Clarity
// published for the id: the copy then takes its entry, its source moved. Its interface stays in
// `deps/A.n.json`, which no entry lists, to compare with. So does every other original whose copy
// is in the project already, as a fixpoint: one that goes keeps none of those that it names.
//
// The project compiles before and after, each copy with the interface of its id; otherwise
// nothing is written. What still names the original's deployer in a copy is noted, not refused:
// its address, and its contracts that are not yours.
use super::project::{at_lines, compiled, plain, Target};
use super::ADDRESS_NOTE;
use crate::analysis::key;
use crate::ast::Sexp;
use crate::diagnostics::Stage;
use crate::lexer::{Kind as Token, Lexer};
use crate::{fetch, manifest, names, Failure};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

// The reason of a standard principal of the original's deployer kept in a copy is that of
// `lucidc import` (import.rs, `ADDRESS_NOTE`); this one, of a contract of that deployer that is
// not yours.
pub const CONTRACT_NOTE: &str = "a contract of the original's deployer: a copy deployed from \
                                 another address still names the one deployed there";

// A contract made yours: its id, its name, the source of its copy, the source at the id that it
// copies (none when it is the copy already, or its source is the one at the id), whether a
// contract of the project was the copy already, and the contracts left at their ids that name
// the original, which stays for them.
pub struct Made {
    pub id: String,
    pub name: String,
    pub source: String,
    pub copied_from: Option<String>,
    pub already: bool,
    pub kept_for: Vec<String>,
}
// The ids written `.n` in a file, each with its lines.
pub struct Rewritten {
    pub file: String,
    pub id: String,
    pub lines: Vec<usize>,
}
// What still names the original's deployer in a copy: its address (`principal` an address) or
// one of its contracts (`principal` an id), at a line.
pub struct Note {
    pub file: String,
    pub line: usize,
    pub principal: String,
    pub reason: &'static str,
}
// The project made yours, decided before anything is written: the originals that go, their
// entries removed, those given first, then those whose copy was in the project already and that
// no contract left at an id names any more; the files to write, the manifest first, by their path
// from the folder of the manifest; the files to remove.
pub struct Owned {
    pub made: Vec<Made>,
    pub originals: Vec<String>,
    pub files: Vec<(String, Vec<u8>)>,
    pub removed: Vec<String>,
    pub rewritten: Vec<Rewritten>,
    pub notes: Vec<Note>,
}

// The contracts `ids` of the project `target` made yours. Refused, nothing written: an id that is
// not a contract of the project in Lucid at an id; a name taken by a dependency, or by a contract
// of another interface; a project that does not compile, before or after.
pub fn own(target: &Target, ids: &[String]) -> Result<Owned, Failure> {
    let shown = &target.shown;
    let fail = |message: String| Stage::Project.fail(message);
    let mut set: Vec<String> = vec![];
    for id in ids {
        if !set.contains(id) {
            set.push(id.clone());
        }
    }
    if set.is_empty() {
        return Err(fail(
            "`lucidc own` takes the id of each contract to make yours, ADDRESS.name".into(),
        ));
    }
    let contracts = fetch::contracts(&target.text);
    let deps =
        fetch::dependencies(&target.text).map_err(|r| r.at(&target.manifest, &target.text))?;
    let text_of = |v: &Value, key: &str| v[key].as_str().map(str::to_owned);
    let source_of = |v: &Value| text_of(v, "source").map(|s| plain(&s)).unwrap_or_default();
    let split = |id: &str| -> (String, String) {
        let (a, n) = id.split_once('.').expect("an id");
        (a.to_owned(), n.to_owned())
    };
    // Each id, a contract of the project in Lucid: its entry and its name.
    let mut entries: Vec<(usize, String)> = vec![];
    for id in &set {
        if !names::contract_id(id) {
            return Err(fail(format!(
                "`{id}` is not the id of a deployed contract, ADDRESS.name: `lucidc own` takes the \
                 id under which {shown} holds a contract in Lucid"
            )));
        }
        if let Some(reason) = names::provided(id) {
            return Err(fail(format!(
                "`{id}` is known to the compiler, and {reason}: a source names it with no entry, \
                 and {shown} holds no copy of it to make yours"
            )));
        }
        let Some(index) = contracts.iter().position(|c| c["name"] == id.as_str()) else {
            let message = match deps.iter().find(|d| d["name"] == id.as_str()) {
                Some(d) if d["source"].is_string() => format!(
                    "`{id}` is a Clarity dependency of {shown}: convert it into the project first, \
                     `lucidc import {id} --into {shown}`, then make it yours"
                ),
                Some(_) => format!(
                    "`{id}` is recorded in {shown} as not deployed: it has no source to make yours"
                ),
                None => format!(
                    "`{id}` is not a contract of {shown}: `lucidc own` makes yours a contract that \
                     the project holds in Lucid at its id; `lucidc import {id} --into {shown}` \
                     converts a dependency there"
                ),
            };
            return Err(fail(message));
        };
        let name = split(id).1;
        if let Some((other, _)) = (set.iter().zip(&entries)).find(|(_, (_, n))| *n == name) {
            return Err(fail(format!(
                "`{other}` and `{id}` would both deploy as `{name}`: make one of them yours"
            )));
        }
        if let Some(d) = deps.iter().find(|d| d["name"] == name.as_str()) {
            let what = text_of(d, "source").unwrap_or_else(|| "not deployed".into());
            return Err(fail(format!(
                "`{name}` is a dependency of {shown} already, {what}: your copy of `{id}` deploys \
                 as `{name}`; remove that dependency first"
            )));
        }
        entries.push((index, name));
    }
    // The project as it is, compiled: the Clarity of each contract, and the Lucid files read.
    let note = format!(
        "{shown}: the project does not compile, and nothing is made yours: `lucidc own` takes a \
         project that compiles"
    );
    let before = compiled(
        &target.manifest,
        &target.text,
        target.sources.clone(),
        &note,
    )?;
    let built = |name: &str| before.iter().find(|c| c.name == name);
    let same_interface = |a: &str, b: &str| {
        built(a)
            .zip(built(b))
            .is_some_and(|(a, b)| a.interface == b.interface)
    };
    // A name taken by a contract of the project: the copy already, with the interface of the id;
    // refused otherwise.
    let mut already: Vec<Option<usize>> = vec![];
    for (id, (_, name)) in set.iter().zip(&entries) {
        let at = contracts.iter().position(|c| c["name"] == name.as_str());
        if let Some(at) = at {
            if !same_interface(name, id) {
                return Err(fail(format!(
                    "`{name}`, {}, has another interface than `{id}`, whose copy deploys as \
                     `{name}`: rename that contract first",
                    source_of(&contracts[at])
                )));
            }
        }
        already.push(at);
    }
    // The contracts at an id that are yours: those given, and those whose name a contract of the
    // project has, with their interface.
    fn at_id(c: &Value) -> Option<&str> {
        c["name"].as_str().filter(|n| names::contract_id(n))
    }
    let mut yours: BTreeSet<(String, String)> = set.iter().map(|id| split(id)).collect();
    for id in contracts.iter().filter_map(at_id) {
        let name = split(id).1;
        if contracts.iter().any(|c| c["name"] == name.as_str()) && same_interface(&name, id) {
            yours.insert(split(id));
        }
    }
    // What each contract left at its id names: a contract in Lucid, by its Clarity; a Clarity
    // dependency, by its source.
    let mut naming: Vec<(String, BTreeSet<String>)> = vec![];
    for name in contracts.iter().filter_map(at_id) {
        if let Some(contract) = built(name) {
            let address = name.split_once('.').map(|(a, _)| a);
            let named = fetch::references(&contract.built.program.text, address);
            naming.push((name.to_owned(), named.into_iter().map(|(r, _)| r).collect()));
        }
    }
    // A contract of the project's own names an original that is not given, which stays for it:
    // the ids given, it calls by their names.
    for c in &contracts {
        let Some(contract) = (at_id(c).is_none())
            .then(|| text_of(c, "name"))
            .flatten()
            .and_then(|name| built(&name))
        else {
            continue;
        };
        let named = fetch::references(&contract.built.program.text, None);
        let named = (named.into_iter().map(|(r, _)| r)).filter(|r| !set.contains(r));
        naming.push((contract.name.clone(), named.collect()));
    }
    for d in &deps {
        let (Some(name), Some(source)) = (text_of(d, "name"), text_of(d, "source")) else {
            continue;
        };
        let Some(text) = target.read(&plain(&source)) else {
            continue;
        };
        let address = name.split_once('.').map(|(a, _)| a);
        let named = fetch::references(&text, address);
        naming.push((name, named.into_iter().map(|(r, _)| r).collect()));
    }
    // The originals that have a copy among the project's contracts: those given, and those whose
    // copy is in the project already. Each stays for the contracts left at their ids that name it,
    // one of them counting while its own original stays; the others go.
    let copied: Vec<String> = (contracts.iter().filter_map(at_id))
        .filter(|id| yours.contains(&split(id)))
        .map(str::to_owned)
        .collect();
    let mut kept: BTreeMap<String, Vec<String>> = BTreeMap::new();
    loop {
        let mut more = false;
        for id in &copied {
            let by: Vec<String> = (naming.iter())
                .filter(|(n, named)| n != id && named.contains(id))
                .filter(|(n, _)| !copied.contains(n) || kept.contains_key(n))
                .map(|(n, _)| n.clone())
                .collect();
            if !by.is_empty() && kept.get(id) != Some(&by) {
                kept.insert(id.clone(), by);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    // The originals not given that go, their copy in the project already: each by its entry.
    let freed: Vec<usize> = (contracts.iter().enumerate())
        .filter(|(_, c)| {
            at_id(c).is_some_and(|id| {
                copied.iter().any(|k| k == id)
                    && !set.iter().any(|k| k == id)
                    && !kept.contains_key(id)
            })
        })
        .map(|(index, _)| index)
        .collect();
    // The Lucid files of the project, by their path from the folder of the manifest: those that
    // the build read.
    let base = key(&target.manifest)
        .parent()
        .map(Path::to_owned)
        .unwrap_or_default();
    let given: BTreeSet<(String, String)> = set.iter().map(|id| split(id)).collect();
    let names_one = |m: &Mention, ids: &BTreeSet<(String, String)>| {
        (m.name.as_ref()).is_some_and(|n| ids.contains(&(m.address.clone(), n.clone())))
    };
    let mut lucid: BTreeMap<String, String> = BTreeMap::new();
    for path in target.sources.asked() {
        if path.extension().is_none_or(|e| e != "luc") {
            continue;
        }
        let Ok(text) = target.sources.read(&path) else {
            continue;
        };
        let within = path
            .strip_prefix(&base)
            .ok()
            .filter(|p| !p.components().any(|c| matches!(c, Component::ParentDir)));
        let Some(within) = within else {
            let named = mentions(&text)
                .unwrap_or_default()
                .into_iter()
                .find(|m| names_one(m, &given));
            if let Some(m) = named {
                return Err(fail(format!(
                    "{}, outside the folder of {shown}, names `{}.{}`: `lucidc own` writes only \
                     the files of the project's folder; move it there first",
                    path.display(),
                    m.address,
                    m.name.unwrap_or_default()
                )));
            }
            continue;
        };
        let parts: Vec<String> = (within.components())
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        lucid.insert(parts.join("/"), text);
    }
    // Each contract: the copy already, its source left where it is when its original goes and no
    // other entry lists it outside `deps/`, or a copy in `src/`.
    let mut made = vec![];
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut copies: BTreeMap<String, String> = BTreeMap::new();
    for ((id, (index, name)), at) in set.iter().zip(&entries).zip(&already) {
        let source = source_of(&contracts[*index]);
        let kept_for = kept.get(id).cloned().unwrap_or_default();
        if let Some(at) = at {
            made.push(Made {
                id: id.clone(),
                name: name.clone(),
                source: source_of(&contracts[*at]),
                copied_from: None,
                already: true,
                kept_for,
            });
            continue;
        }
        let alone = !contracts
            .iter()
            .enumerate()
            .any(|(i, c)| i != *index && source_of(c) == source);
        let to = if kept_for.is_empty() && alone && !source.starts_with("deps/") {
            None
        } else if let Some(to) = copies.get(&source) {
            Some(to.clone())
        } else {
            let label = built(id).map_or(name.clone(), |c| c.module.name.text.clone());
            let to = (1..)
                .map(|n| match n {
                    1 => format!("src/{label}.luc"),
                    _ => format!("src/{label}{n}.luc"),
                })
                .find(|p| target.read(p).is_none() && !taken.contains(p))
                .expect("a free path");
            taken.insert(to.clone());
            copies.insert(source.clone(), to.clone());
            Some(to)
        };
        made.push(Made {
            id: id.clone(),
            name: name.clone(),
            source: to.clone().unwrap_or_else(|| source.clone()),
            copied_from: to.map(|_| source),
            already: false,
            kept_for,
        });
    }
    // The manifest: the entry of each original that goes renamed and its source set, or removed
    // when a contract of the project is its copy already, the last first; an entry added for
    // each copy whose original stays.
    let edit = |e: String| {
        fail(format!(
            "{shown} could not be edited ({e}): nothing is written"
        ))
    };
    let mut text = target.text.clone();
    let at = |index: usize, field: &str| {
        [
            manifest::key("contracts"),
            manifest::Step::Index(index),
            manifest::key(field),
        ]
    };
    for (m, (index, _)) in made.iter().zip(&entries) {
        if m.already || !m.kept_for.is_empty() {
            continue;
        }
        text = manifest::with_value(&text, &at(*index, "name"), &json!(m.name)).map_err(edit)?;
        if m.copied_from.is_some() {
            text = manifest::with_value(&text, &at(*index, "source"), &json!(m.source))
                .map_err(edit)?;
        }
    }
    let gone: BTreeSet<usize> = (made.iter().zip(&entries))
        .filter(|(m, _)| m.already && m.kept_for.is_empty())
        .map(|(_, (index, _))| *index)
        .chain(freed.iter().copied())
        .collect();
    for index in gone.iter().rev() {
        let path = [manifest::key("contracts"), manifest::Step::Index(*index)];
        text = manifest::without(&text, &path).map_err(edit)?;
    }
    let added: Vec<String> = (made.iter())
        .filter(|m| !m.already && !m.kept_for.is_empty())
        .map(|m| {
            let mut entry = Map::new();
            entry.insert("name".into(), json!(m.name));
            entry.insert("source".into(), json!(m.source));
            manifest::entry_text(&entry)
        })
        .collect();
    if !added.is_empty() {
        text = manifest::with_entries(&text, "contracts", &added).map_err(edit)?;
    }
    // The entries after: the sources that they list, and those of the contracts at an id, which
    // stay untouched.
    let after_contracts = fetch::contracts(&text);
    let in_use: BTreeSet<String> = after_contracts.iter().map(source_of).collect();
    let untouched: BTreeSet<String> = (after_contracts.iter())
        .filter(|c| at_id(c).is_some())
        .map(source_of)
        .collect();
    // The sources at the ids that no entry lists any more, in `deps/`, removed.
    let mut removed: Vec<String> = vec![];
    for index in entries.iter().map(|(index, _)| index).chain(&freed) {
        let source = source_of(&contracts[*index]);
        if source.starts_with("deps/") && !in_use.contains(&source) && !removed.contains(&source) {
            removed.push(source);
        }
    }
    // The files written: each copy, then the project's own Lucid, each `'A.n` given written `.n`.
    let shown_manifest = target
        .manifest
        .file_name()
        .map_or("lucid.json".into(), |f| f.to_string_lossy().into_owned());
    let mut files: Vec<(String, Vec<u8>)> = vec![(shown_manifest, text.clone().into_bytes())];
    let mut rewritten = vec![];
    let mut notes = vec![];
    let mut written: Vec<(String, String, bool)> = vec![];
    for m in &made {
        if let Some(from) = &m.copied_from {
            if !written.iter().any(|(p, _, _)| *p == m.source) {
                let text = lucid.get(from).cloned().or_else(|| target.read(from));
                written.push((m.source.clone(), text.unwrap_or_default(), true));
            }
        }
    }
    for (path, source) in &lucid {
        if removed.contains(path) || untouched.contains(path) {
            continue;
        }
        // A source at an id that the copy takes in place is the copy.
        let copy = made.iter().any(|m| !m.already && m.source == *path);
        written.push((path.clone(), source.clone(), copy));
    }
    for (path, source, copy) in &written {
        let ids = if *copy { &yours } else { &given };
        let found = mentions(source).unwrap_or_default();
        let out = rewrite(source, ids).unwrap_or_else(|| source.clone());
        let mut by_id: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for m in found.iter().filter(|m| names_one(m, ids)) {
            by_id.entry(m.id()).or_default().insert(m.line);
        }
        let mut order: Vec<(String, BTreeSet<usize>)> = by_id.into_iter().collect();
        order.sort_by_key(|(_, lines)| lines.first().copied());
        for (id, lines) in order {
            rewritten.push(Rewritten {
                file: path.clone(),
                id,
                lines: lines.into_iter().collect(),
            });
        }
        // In a copy, what still names its original's deployer.
        let deployers: BTreeSet<&str> = (made.iter())
            .filter(|m| m.source == *path)
            .map(|m| m.id.split_once('.').expect("an id").0)
            .collect();
        for m in found
            .iter()
            .filter(|m| deployers.contains(m.address.as_str()))
        {
            match &m.name {
                None => notes.push(Note {
                    file: path.clone(),
                    line: m.line,
                    principal: m.address.clone(),
                    reason: ADDRESS_NOTE,
                }),
                Some(_) if !m.of_trait && !names_one(m, ids) => notes.push(Note {
                    file: path.clone(),
                    line: m.line,
                    principal: m.id(),
                    reason: CONTRACT_NOTE,
                }),
                Some(_) => {}
            }
        }
        if out != *source || lucid.get(path) != Some(source) {
            files.push((path.clone(), out.into_bytes()));
        }
    }
    // The originals that go, those given first, and the Clarity published for each.
    let originals: Vec<String> = (made.iter())
        .filter(|m| m.kept_for.is_empty())
        .map(|m| m.id.clone())
        .chain(
            freed
                .iter()
                .filter_map(|i| at_id(&contracts[*i]).map(str::to_owned)),
        )
        .collect();
    let out_dir = serde_json::from_str::<Value>(&target.text)
        .ok()
        .and_then(|v| v["out_dir"].as_str().map(str::to_owned));
    if let Some(dir) = out_dir {
        for id in &originals {
            let path = plain(&format!("{dir}/{id}.clar"));
            if target.read(&path).is_some() {
                removed.push(path);
            }
        }
    }
    // The project made yours, compiled from these files: each copy with the interface of its id.
    let mut sources = target.sources.clone();
    let root = target.manifest.parent().unwrap_or(Path::new(""));
    for (path, bytes) in &files {
        sources.open(&root.join(path), String::from_utf8_lossy(bytes));
    }
    let listed: Vec<&str> = made.iter().map(|m| m.id.as_str()).collect();
    let note = format!(
        "the project does not compile with {} made yours, and nothing is written",
        words(&listed)
    );
    let after = compiled(&target.manifest, &text, sources, &note)?;
    for m in &made {
        let theirs = built(&m.id).map(|c| &c.interface);
        let ours = after
            .iter()
            .find(|c| c.name == m.name)
            .map(|c| &c.interface);
        if theirs != ours {
            return Err(fail(format!(
                "the interface of {} made yours is not the one of `{}`: a fault of lucidc own, \
                 and nothing is written",
                m.source, m.id
            )));
        }
    }
    Ok(Owned {
        made,
        originals,
        files,
        removed,
        rewritten,
        notes,
    })
}

// A principal written in a Lucid source: `'ADDRESS`, or the id `'ADDRESS.name` of a contract,
// in Lucid or in a `clarity` block, not in a comment nor in a string. `at..dot` is the address
// with its apostrophe, what writing `.name` deletes; `of_trait`, a reference to a trait of the
// contract, which names its interface: a trait path (`'A.c::t`, `'A.c.t` in Clarity), an import
// of a trait (`import { t } from 'A.c;`), `use-trait` or `impl-trait`.
struct Mention {
    at: usize,
    dot: usize,
    address: String,
    name: Option<String>,
    line: usize,
    of_trait: bool,
}
impl Mention {
    fn id(&self) -> String {
        format!(
            "{}.{}",
            self.address,
            self.name.as_deref().unwrap_or_default()
        )
    }
}

// `src` with each `'A.n` of `ids`, `(A, n)`, written `.n`: the address and its apostrophe
// deleted, in Lucid and in `clarity` blocks, nothing else changed; `None` for a source that the
// lexer refuses.
fn rewrite(src: &str, ids: &BTreeSet<(String, String)>) -> Option<String> {
    let mut out = src.to_owned();
    for m in mentions(src)?.iter().rev() {
        if (m.name.as_ref()).is_some_and(|n| ids.contains(&(m.address.clone(), n.clone()))) {
            out.replace_range(m.at..m.dot, "");
        }
    }
    Some(out)
}

// The principals of a Lucid source, in its order; `None` for a source that the lexer refuses.
fn mentions(src: &str) -> Option<Vec<Mention>> {
    let line = |at: usize| src[..at].bytes().filter(|&b| b == b'\n').count() + 1;
    let mut out = vec![];
    let mut lex = Lexer::new(src);
    // The two tokens before: `} from` before the contract of an import of traits.
    let mut before: [String; 2] = Default::default();
    loop {
        let t = lex.next().ok()?;
        match t.kind {
            Token::End => break,
            Token::Word if t.text == "clarity" => {
                let mut ahead = lex.clone();
                let open = ahead.next().ok()?;
                if open.kind == Token::Symbol && open.text == "{" {
                    lex = ahead;
                    for form in lex.native_forms(open.at).ok()? {
                        in_clarity(&form, false, &mut |m| out.push(m));
                    }
                    before = Default::default();
                    continue;
                }
            }
            Token::Principal => {
                let address = t.text[1..].to_owned();
                let mut ahead = lex.clone();
                let dot = ahead.next().ok()?;
                let name = if dot.kind == Token::Symbol && dot.text == "." {
                    let n = ahead.next().ok()?;
                    match n.kind {
                        Token::Quoted => Some(n.text),
                        Token::Word => Some(ahead.segment(n.at).to_owned()),
                        _ => None,
                    }
                } else {
                    None
                };
                let after = ahead.clone().next().ok()?;
                let imported = before[0] == "}" && before[1] == "from";
                let dot_at = if name.is_some() {
                    lex = ahead;
                    dot.at
                } else {
                    t.at + t.text.len()
                };
                out.push(Mention {
                    at: t.at,
                    dot: dot_at,
                    address,
                    of_trait: name.is_some() && (after.text == "::" || imported),
                    name,
                    line: 0,
                });
                before = [before[1].clone(), t.text];
                continue;
            }
            _ => {}
        }
        before = [before[1].clone(), t.text];
    }
    // Each line, once every principal is found, those of the blocks included.
    for m in &mut out {
        m.line = line(m.at);
    }
    Some(out)
}

// The principals of a form of a `clarity` block, each atom read whole (`{a: 'SP….c}` holds the
// atom `'SP….c}` or `a:'SP….c`, as the reader keeps them); `of_trait` within `use-trait` and
// `impl-trait`.
fn in_clarity(form: &Sexp, of_trait: bool, out: &mut dyn FnMut(Mention)) {
    if form.text.starts_with(['(', '{']) {
        let head = form.items.first().map(|h| h.text.as_str());
        let of_trait = of_trait || matches!(head, Some("use-trait" | "impl-trait"));
        for item in &form.items {
            in_clarity(item, of_trait, out);
        }
        return;
    }
    if form.text.starts_with('"') || form.text.starts_with("u\"") {
        return;
    }
    let bytes = form.text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\'' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
            j += 1;
        }
        if j == i + 1 {
            i = j;
            continue;
        }
        let address = form.text[i + 1..j].to_owned();
        let mut k = j;
        let mut name = None;
        if bytes.get(j) == Some(&b'.') {
            k = j + 1;
            while k < bytes.len() && (bytes[k].is_ascii_alphanumeric() || b"-_".contains(&bytes[k]))
            {
                k += 1;
            }
            name = Some(form.text[j + 1..k].to_owned()).filter(|n| !n.is_empty());
            if name.is_none() {
                k = j;
            }
        }
        out(Mention {
            at: form.at + i,
            dot: form.at + j,
            address,
            of_trait: name.is_some() && (of_trait || bytes.get(k) == Some(&b'.')),
            name,
            line: 0,
        });
        i = k.max(j);
    }
}

// The report as one JSON object, `{"schema":1,"type":"own",…}`: the command's, whose `files` are
// the paths written; the playground's, whose `files` are the paths and the texts.
pub fn json_report(owned: &Owned, manifest: &str, files: Value) -> Value {
    let made: Vec<Value> = (owned.made.iter())
        .map(|m| {
            json!({
                "id": m.id,
                "name": m.name,
                "source": m.source,
                "copied_from": m.copied_from,
                "already": m.already,
                "kept_for": m.kept_for,
            })
        })
        .collect();
    let rewritten: Vec<Value> = (owned.rewritten.iter())
        .map(|r| json!({"file": r.file, "id": r.id, "lines": r.lines}))
        .collect();
    let notes: Vec<Value> = (owned.notes.iter())
        .map(|n| {
            json!({
                "kind": if n.principal.contains('.') { "contract" } else { "address" },
                "file": n.file,
                "line": n.line,
                "principal": n.principal,
                "reason": n.reason,
            })
        })
        .collect();
    json!({
        "schema": 1,
        "type": "own",
        "compiler": manifest::VERSION,
        "manifest": manifest,
        "contracts": made,
        "originals_removed": owned.originals,
        "files": files,
        "removed": owned.removed,
        "rewritten": rewritten,
        "notes": notes,
    })
}

// What `lucidc own` did, in lines: the contracts, the files, what still names the original's
// deployer, and what the build then does.
pub fn human_report(owned: &Owned, manifest: &str) -> String {
    let ids: Vec<&str> = owned.made.iter().map(|m| m.id.as_str()).collect();
    let mut text = format!("{manifest}: {} made yours\n", words(&ids));
    for m in &owned.made {
        let (id, name, source) = (&m.id, &m.name, &m.source);
        match (&m.copied_from, m.kept_for.is_empty()) {
            _ if m.already => text.push_str(&format!(
                "  {manifest}: `{name}`, {source}, has the interface of `{id}`: it is its copy \
                 already\n"
            )),
            (_, true) => text.push_str(&format!(
                "  {manifest}: `{id}` renamed `{name}`, its source {source}\n"
            )),
            (_, false) => text.push_str(&format!(
                "  {manifest}: `{name}` added, a copy of `{id}`, its source {source}\n"
            )),
        }
        if let Some(from) = &m.copied_from {
            let how = if owned.removed.contains(from) {
                "moved"
            } else {
                "copied"
            };
            text.push_str(&format!("  {source}: {how} from {from}\n"));
        }
        if m.already && m.kept_for.is_empty() {
            text.push_str(&format!("  {manifest}: the entry of `{id}` removed\n"));
        }
        if !m.kept_for.is_empty() {
            let by: Vec<String> = m.kept_for.iter().map(|k| format!("`{k}`")).collect();
            let by: Vec<&str> = by.iter().map(String::as_str).collect();
            let name = if by.len() == 1 { "names" } else { "name" };
            text.push_str(&format!(
                "  {manifest}: `{id}` stays at its id: {} {name} it\n",
                words(&by)
            ));
        }
    }
    for id in (owned.originals.iter()).filter(|id| !owned.made.iter().any(|m| m.id == **id)) {
        let name = id.split_once('.').expect("an id").1;
        text.push_str(&format!(
            "  {manifest}: the entry of `{id}` removed: `{name}` is its copy, and no contract left \
             at an id names it\n"
        ));
    }
    // Each file once, its ids in the order of their first line.
    let mut by_file: BTreeMap<&str, Vec<(usize, String)>> = BTreeMap::new();
    for r in &owned.rewritten {
        let name = r.id.split_once('.').expect("an id").1;
        by_file.entry(&r.file).or_default().push((
            r.lines[0],
            format!("`'{}` written `.{name}` at {}", r.id, at_lines(&r.lines)),
        ));
    }
    for (file, mut what) in by_file {
        what.sort();
        let what: Vec<String> = what.into_iter().map(|(_, w)| w).collect();
        text.push_str(&format!("  {file}: {}\n", what.join("; ")));
    }
    if !owned.removed.is_empty() {
        text.push_str(&format!("  removed: {}\n", owned.removed.join(", ")));
    }
    let mut noted: BTreeMap<(&str, bool, &str), Vec<usize>> = BTreeMap::new();
    for n in &owned.notes {
        let contract = n.principal.contains('.');
        let lines = noted.entry((&n.file, contract, &n.principal)).or_default();
        if !lines.contains(&n.line) {
            lines.push(n.line);
        }
    }
    for ((file, contract, principal), lines) in noted {
        let at = at_lines(&lines);
        if contract {
            text.push_str(&format!(
                "  {file}: `{principal}`, at {at}: {CONTRACT_NOTE}\n"
            ));
        } else {
            text.push_str(&format!(
                "  {file}: the address of the original's deployer, at {at}: a copy deployed \
                 from another address still names it\n"
            ));
        }
    }
    let names: Vec<String> = owned.made.iter().map(|m| format!("`{}`", m.name)).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (it, originals) = match names.len() {
        1 => ("it", "the original stays"),
        _ => ("them", "the originals stay"),
    };
    text.push_str(&format!(
        "`lucidc build` deploys {} from the address of the project's deployer, and the \
         project's own contracts call {it}; on chain, {originals} as deployed.\n",
        words(&names)
    ));
    text
}
// `a`, `a and b`, `a, b and c`.
fn words(items: &[&str]) -> String {
    match items.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_owned(),
        Some((last, others)) => format!("{} and {last}", others.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Sources;
    use std::path::PathBuf;

    const A: &str = "SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF";

    // A project, its files given in place of the disk, `A` written for the address.
    fn target(files: &[(&str, &str)]) -> Target {
        let mut sources = Sources::closed();
        for (path, text) in files {
            let path = path.replace("A.", &format!("{A}."));
            sources.open(Path::new(&path), text.replace("'A", &format!("'{A}")));
        }
        let text = files.iter().find(|(p, _)| *p == "lucid.json").unwrap().1;
        Target {
            manifest: PathBuf::from("lucid.json"),
            shown: "lucid.json".into(),
            text: text.replace("A.", &format!("{A}.")),
            sources,
        }
    }
    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter()
            .map(|id| id.replace("A.", &format!("{A}.")))
            .collect()
    }
    fn refused(target: &Target, given: &[&str]) -> String {
        match own(target, &ids(given)) {
            Ok(_) => panic!("{given:?} made yours"),
            Err(Failure(found)) => found.last().unwrap().message.replace(A, "A"),
        }
    }
    impl Target {
        // The project with a file given another text, `'A` written for the address.
        fn with_file(mut self, path: &str, text: &str) -> Target {
            self.sources
                .open(Path::new(path), text.replace("'A", &format!("'{A}")));
            self
        }
    }
    fn file(owned: &Owned, path: &str) -> String {
        let (_, bytes) = owned.files.iter().find(|(p, _)| p == path).unwrap();
        String::from_utf8_lossy(bytes).replace(A, "A")
    }

    const MANIFEST: &str = "{\n  \"out_dir\": \"contracts\",\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"A.vault\", \"source\": \"deps/Vault.luc\" },\n    { \"name\": \"A.feed\", \"source\": \"deps/Feed.luc\" },\n    { \"name\": \"A.gate\", \"source\": \"deps/Gate.luc\" }\n  ]\n}\n";
    const MAIN: &str = "import vault from 'A.vault;\n\ncontract Main {\n    readonly fn price(): Result<uint, uint> {\n        return vault.price();\n    }\n}\n";
    const VAULT: &str = "// Imported from A.vault.\n\ncontract Vault {\n    const OWNER = 'A;\n\n    readonly fn price(): Result<uint, uint> {\n        return 'A.feed.get_price();\n    }\n\n    readonly fn is_self(who: principal): bool {\n        return who == 'A.vault;\n    }\n\n    readonly fn owner(): principal {\n        return OWNER;\n    }\n}\n";
    const FEED: &str = "contract Feed {\n    readonly fn get_price(): Result<uint, uint> {\n        return ok(100);\n    }\n}\n";
    const GATE: &str = "contract Gate {\n    readonly fn vault(): principal {\n        return 'A.vault;\n    }\n}\n";
    fn project() -> Vec<(&'static str, &'static str)> {
        vec![
            ("lucid.json", MANIFEST),
            ("src/Main.luc", MAIN),
            ("deps/Vault.luc", VAULT),
            ("deps/Feed.luc", FEED),
            ("deps/Gate.luc", GATE),
            ("deps/A.vault.json", "{}\n"),
            (
                "contracts/A.vault.clar",
                "(define-read-only (price) (ok u1))\n",
            ),
        ]
    }

    // Only the token of the address goes, in Lucid and in a `clarity` block, in an import, a call,
    // a value, a trait path and a tuple; not in a comment nor in a string, nor another contract or
    // another address.
    #[test]
    fn each_id_is_written_by_its_name_outside_comments_and_strings() {
        let b = "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9";
        let src = format!(
            "import vault from '{A}.vault;\nimport {{ reader as Reader }} from '{A}.vault;\n\n\
             contract Main implements '{A}.vault::reader {{\n    \
             // '{A}.vault in a comment /* '{A}.vault */\n    \
             const NAME = \"'{A}.vault\";\n    \
             const OTHERS = ['{A}.vaults, '{A}.vault-v2, '{b}.vault, '{A}];\n    \
             /* '{A}.vault */\n    \
             readonly fn f(): principal {{ return '{A}.vault; }}\n    \
             readonly fn g(): Result<uint, uint> {{ return '{A} . vault.price(); }}\n    \
             clarity {{\n        \
             ;; '{A}.vault in a comment\n        \
             (define-read-only (h) (list '{A}.vault {{a: '{A}.vault, b:'{A}.vault}} \"'{A}.vault\"))\n        \
             (use-trait t '{A}.vault.reader)\n    }}\n}}\n"
        );
        let ids = BTreeSet::from([(A.to_owned(), "vault".to_owned())]);
        let out = rewrite(&src, &ids).unwrap().replace(A, "A").replace(b, "B");
        assert_eq!(
            out,
            "import vault from .vault;\nimport { reader as Reader } from .vault;\n\n\
             contract Main implements .vault::reader {\n    \
             // 'A.vault in a comment /* 'A.vault */\n    \
             const NAME = \"'A.vault\";\n    \
             const OTHERS = ['A.vaults, 'A.vault-v2, 'B.vault, 'A];\n    \
             /* 'A.vault */\n    \
             readonly fn f(): principal { return .vault; }\n    \
             readonly fn g(): Result<uint, uint> { return . vault.price(); }\n    \
             clarity {\n        \
             ;; 'A.vault in a comment\n        \
             (define-read-only (h) (list .vault {a: .vault, b:.vault} \"'A.vault\"))\n        \
             (use-trait t .vault.reader)\n    }\n}\n"
        );
        // A trait names an interface: not noted; the address alone and a contract are.
        let found = mentions(&src).unwrap();
        let kinds: Vec<(usize, String, bool)> = (found.iter())
            .map(|m| (m.line, m.id().replace(A, "A").replace(b, "B"), m.of_trait))
            .collect();
        assert_eq!(
            kinds,
            [
                (1, "A.vault".into(), false),
                (2, "A.vault".into(), true),
                (4, "A.vault".into(), true),
                (7, "A.vaults".into(), false),
                (7, "A.vault-v2".into(), false),
                (7, "B.vault".into(), false),
                (7, "A.".into(), false),
                (9, "A.vault".into(), false),
                (10, "A.vault".into(), false),
                (13, "A.vault".into(), false),
                (13, "A.vault".into(), false),
                (13, "A.vault".into(), false),
                (14, "A.vault".into(), true),
            ]
        );
    }

    // What each contract made yours is: its name, its source, the source it copies, whether it
    // is the copy already, and what keeps its original, `A` written for the address.
    type Summary = (String, String, Option<String>, bool, Vec<String>);
    fn made(owned: &Owned) -> Vec<Summary> {
        (owned.made.iter())
            .map(|m| {
                (
                    m.name.clone(),
                    m.source.clone(),
                    m.copied_from.clone(),
                    m.already,
                    m.kept_for.iter().map(|k| k.replace(A, "A")).collect(),
                )
            })
            .collect()
    }
    fn summary(
        name: &str,
        source: &str,
        from: Option<&str>,
        already: bool,
        kept_for: &[&str],
    ) -> Summary {
        (
            name.into(),
            source.into(),
            from.map(str::to_owned),
            already,
            kept_for.iter().map(|k| (*k).to_owned()).collect(),
        )
    }
    // The project of `files` once `owned` is written: its files, those removed left out.
    fn written(files: &[(&str, &str)], owned: &Owned) -> Target {
        let all: Vec<(String, String)> = (files.iter())
            .map(|(p, t)| {
                (
                    p.replace("A.", &format!("{A}.")),
                    t.replace("'A", &format!("'{A}")),
                )
            })
            .collect();
        project_of(applied(all, owned), owned)
    }
    // `files`, their addresses written whole, once `owned` is written.
    fn applied(files: Vec<(String, String)>, owned: &Owned) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = (files.into_iter())
            .filter(|(p, _)| !owned.removed.contains(p))
            .collect();
        for (path, bytes) in &owned.files {
            let text = String::from_utf8_lossy(bytes).into_owned();
            match all.iter_mut().find(|(p, _)| p == path) {
                Some(file) => file.1 = text,
                None => all.push((path.clone(), text)),
            }
        }
        all
    }
    fn project_of(all: Vec<(String, String)>, owned: &Owned) -> Target {
        let mut sources = Sources::closed();
        for (path, text) in &all {
            sources.open(Path::new(path), text.clone());
        }
        Target {
            manifest: PathBuf::from("lucid.json"),
            shown: "lucid.json".into(),
            text: String::from_utf8_lossy(&owned.files[0].1).into_owned(),
            sources,
        }
    }
    fn paths(owned: &Owned) -> Vec<&str> {
        owned.files.iter().map(|(p, _)| p.as_str()).collect()
    }

    // Two contracts at their ids made yours together, which no contract left at its id names: each
    // entry takes the name of its contract, its source moved from deps/ to src/, as `lucidc import`
    // writes it in a new project; each id written by its name in the copies and in the project's
    // own contracts, the Clarity published for the id removed, its interface kept; what still
    // names the original's deployer noted at its line. The feed, which stays at its id, unchanged.
    #[test]
    fn contracts_at_their_ids_are_made_yours() {
        let project = target(&project());
        let owned = own(&project, &ids(&["A.vault", "A.gate"])).unwrap();
        assert_eq!(
            paths(&owned),
            [
                "lucid.json",
                "src/Vault.luc",
                "src/Gate.luc",
                "src/Main.luc"
            ]
        );
        assert_eq!(
            owned.removed,
            [
                "deps/Vault.luc".to_owned(),
                "deps/Gate.luc".into(),
                format!("contracts/{A}.vault.clar")
            ]
        );
        assert_eq!(
            file(&owned, "lucid.json"),
            "{\n  \"out_dir\": \"contracts\",\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" },\n    { \"name\": \"A.feed\", \"source\": \"deps/Feed.luc\" },\n    { \"name\": \"gate\", \"source\": \"src/Gate.luc\" }\n  ]\n}\n"
        );
        assert_eq!(
            file(&owned, "src/Main.luc"),
            MAIN.replace("'A.vault", ".vault")
        );
        assert_eq!(
            file(&owned, "src/Vault.luc"),
            VAULT.replace("who == 'A.vault", "who == .vault")
        );
        assert_eq!(
            file(&owned, "src/Gate.luc"),
            GATE.replace("'A.vault", ".vault")
        );
        assert_eq!(
            made(&owned),
            [
                summary("vault", "src/Vault.luc", Some("deps/Vault.luc"), false, &[]),
                summary("gate", "src/Gate.luc", Some("deps/Gate.luc"), false, &[])
            ]
        );
        let rewritten: Vec<(&str, String, &[usize])> = (owned.rewritten.iter())
            .map(|r| (r.file.as_str(), r.id.replace(A, "A"), &r.lines[..]))
            .collect();
        assert_eq!(
            rewritten,
            [
                ("src/Vault.luc", "A.vault".into(), &[11][..]),
                ("src/Gate.luc", "A.vault".into(), &[3][..]),
                ("src/Main.luc", "A.vault".into(), &[1][..])
            ]
        );
        let notes: Vec<(&str, usize, String, &str)> = (owned.notes.iter())
            .map(|n| {
                (
                    n.file.as_str(),
                    n.line,
                    n.principal.replace(A, "A"),
                    n.reason,
                )
            })
            .collect();
        assert_eq!(
            notes,
            [
                ("src/Vault.luc", 4, "A".into(), ADDRESS_NOTE),
                ("src/Vault.luc", 7, "A.feed".into(), CONTRACT_NOTE)
            ]
        );
        assert!(human_report(&owned, "lucid.json").replace(A, "A").starts_with(
            "lucid.json: A.vault and A.gate made yours\n  lucid.json: `A.vault` renamed `vault`, its source src/Vault.luc\n  src/Vault.luc: moved from deps/Vault.luc\n"
        ));
        // All three: the feed written by its name in the vault, nothing left to note but the
        // address.
        let all = own(&project, &ids(&["A.feed", "A.vault", "A.gate"])).unwrap();
        assert_eq!(
            file(&all, "src/Vault.luc"),
            VAULT
                .replace("'A.feed", ".feed")
                .replace("who == 'A.vault", "who == .vault")
        );
        assert_eq!(file(&all, "src/Feed.luc"), FEED);
        let noted: Vec<usize> = all.notes.iter().map(|n| n.line).collect();
        assert_eq!(noted, [4]);
    }

    // A contract that a contract left at its id names: a copy added under its name, which the
    // project's own contracts call; the original stays at its id, untouched, for that contract.
    // Then the feed, which the vault at its id names, and the vault: the copy of the vault calls
    // the copy of the feed, which is yours.
    #[test]
    fn an_original_that_a_contract_at_its_id_names_stays() {
        let files = project();
        let project = target(&files);
        let owned = own(&project, &ids(&["A.vault"])).unwrap();
        assert_eq!(
            made(&owned),
            [summary(
                "vault",
                "src/Vault.luc",
                Some("deps/Vault.luc"),
                false,
                &["A.gate"]
            )]
        );
        assert_eq!(
            paths(&owned),
            ["lucid.json", "src/Vault.luc", "src/Main.luc"]
        );
        assert!(owned.removed.is_empty());
        assert_eq!(
            file(&owned, "lucid.json"),
            MANIFEST.replace(
                "\"deps/Gate.luc\" }\n",
                "\"deps/Gate.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" }\n"
            )
        );
        assert_eq!(
            file(&owned, "src/Vault.luc"),
            VAULT.replace("who == 'A.vault", "who == .vault")
        );
        assert_eq!(
            file(&owned, "src/Main.luc"),
            MAIN.replace("'A.vault", ".vault")
        );
        assert!(human_report(&owned, "lucid.json").replace(A, "A").contains(
            "  lucid.json: `vault` added, a copy of `A.vault`, its source src/Vault.luc\n  src/Vault.luc: copied from deps/Vault.luc\n  lucid.json: `A.vault` stays at its id: `A.gate` names it\n"
        ));
        // The feed, which the vault at its id names, then the vault.
        let feed = own(&project, &ids(&["A.feed"])).unwrap();
        assert_eq!(
            made(&feed),
            [summary(
                "feed",
                "src/Feed.luc",
                Some("deps/Feed.luc"),
                false,
                &["A.vault"]
            )]
        );
        assert_eq!(paths(&feed), ["lucid.json", "src/Feed.luc"]);
        let vault = own(&written(&files, &feed), &ids(&["A.vault"])).unwrap();
        assert_eq!(
            file(&vault, "src/Vault.luc"),
            VAULT
                .replace("'A.feed", ".feed")
                .replace("who == 'A.vault", "who == .vault")
        );
        let noted: Vec<usize> = vault.notes.iter().map(|n| n.line).collect();
        assert_eq!(noted, [4]);
        // The vault stays for the gate at its id, and the feed for the vault: none goes.
        assert_eq!(
            made(&vault),
            [summary(
                "vault",
                "src/Vault.luc",
                Some("deps/Vault.luc"),
                false,
                &["A.gate"]
            )]
        );
        assert!(vault.originals.is_empty() && vault.removed.is_empty());
        // Then the gate, which frees the vault, which frees the feed: the three originals go, with
        // their sources and the Clarity published for the vault.
        let all: Vec<(String, String)> = (files.iter())
            .map(|(p, t)| {
                (
                    p.replace("A.", &format!("{A}.")),
                    t.replace("'A", &format!("'{A}")),
                )
            })
            .collect();
        let feed_vault = applied(applied(all, &feed), &vault);
        let gate = own(&project_of(feed_vault, &vault), &ids(&["A.gate"])).unwrap();
        let gone: Vec<String> = gate.originals.iter().map(|o| o.replace(A, "A")).collect();
        assert_eq!(gone, ["A.gate", "A.vault", "A.feed"]);
        assert_eq!(
            gate.removed,
            [
                "deps/Gate.luc".to_owned(),
                "deps/Vault.luc".into(),
                "deps/Feed.luc".into(),
                format!("contracts/{A}.vault.clar")
            ]
        );
        assert_eq!(
            file(&gate, "lucid.json"),
            "{\n  \"out_dir\": \"contracts\",\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"gate\", \"source\": \"src/Gate.luc\" },\n    { \"name\": \"feed\", \"source\": \"src/Feed.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" }\n  ]\n}\n"
        );
        assert_eq!(
            file(&gate, "src/Gate.luc"),
            GATE.replace("'A.vault", ".vault")
        );
        assert!(human_report(&gate, "lucid.json").replace(A, "A").contains(
            "  lucid.json: the entry of `A.vault` removed: `vault` is its copy, and no contract left at an id names it\n  lucid.json: the entry of `A.feed` removed: `feed` is its copy, and no contract left at an id names it\n"
        ));
        assert_eq!(
            json_report(&gate, "lucid.json", json!([]))["originals_removed"],
            json!([
                format!("{A}.gate"),
                format!("{A}.vault"),
                format!("{A}.feed")
            ])
        );
    }

    // The feed, which the vault at its id names, then the vault, which no contract left at its id
    // names: the vault goes, and the feed with it, which nothing at an id names then.
    #[test]
    fn an_original_that_nothing_names_goes_whichever_run() {
        let mut files = project();
        let manifest = MANIFEST.replace(
            ",\n    { \"name\": \"A.gate\", \"source\": \"deps/Gate.luc\" }",
            "",
        );
        files[0].1 = &manifest;
        files.retain(|(p, _)| *p != "deps/Gate.luc");
        let feed = own(&target(&files), &ids(&["A.feed"])).unwrap();
        assert_eq!(made(&feed)[0].4, ["A.vault"]);
        assert!(feed.originals.is_empty());
        let vault = own(&written(&files, &feed), &ids(&["A.vault"])).unwrap();
        assert_eq!(
            made(&vault),
            [summary(
                "vault",
                "src/Vault.luc",
                Some("deps/Vault.luc"),
                false,
                &[]
            )]
        );
        let gone: Vec<String> = vault.originals.iter().map(|o| o.replace(A, "A")).collect();
        assert_eq!(gone, ["A.vault", "A.feed"]);
        assert_eq!(
            vault.removed,
            [
                "deps/Vault.luc".to_owned(),
                "deps/Feed.luc".into(),
                format!("contracts/{A}.vault.clar")
            ]
        );
        assert_eq!(
            file(&vault, "lucid.json"),
            "{\n  \"out_dir\": \"contracts\",\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" },\n    { \"name\": \"feed\", \"source\": \"src/Feed.luc\" }\n  ]\n}\n"
        );
        assert_eq!(
            file(&vault, "src/Vault.luc"),
            VAULT
                .replace("'A.feed", ".feed")
                .replace("who == 'A.vault", "who == .vault")
        );
        // A contract of the project's own that names the feed by its id calls the original, which
        // stays for it.
        let main = MAIN.replace("vault.price()", "'A.feed.get_price()");
        let named = written(&files, &feed).with_file("src/Main.luc", &main);
        let vault = own(&named, &ids(&["A.vault"])).unwrap();
        let gone: Vec<String> = vault.originals.iter().map(|o| o.replace(A, "A")).collect();
        assert_eq!(gone, ["A.vault"]);
        assert_eq!(
            file(&vault, "src/Main.luc"),
            main.replace("'A.vault", ".vault")
        );
        assert!(file(&vault, "lucid.json").contains("\"A.feed\""));
    }

    // A Clarity dependency that names a contract keeps its original, as on chain.
    #[test]
    fn a_clarity_dependency_keeps_the_original() {
        let manifest = MANIFEST.replace(
            "\n  ]\n}\n",
            "\n  ],\n  \"dependencies\": [\n    { \"name\": \"B.reader\", \"source\": \"deps/B.reader.clar\" }\n  ]\n}\n",
        );
        let b = "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9";
        let mut files: Vec<(&str, &str)> = project();
        files[0].1 = &manifest;
        let reader = format!("deps/{b}.reader.clar");
        let face = format!("deps/{b}.reader.json");
        files.push((&reader, "(define-read-only (vault) 'A.vault)\n"));
        files.push((
            &face,
            "{\"epoch\":\"Epoch41\",\"clarity_version\":\"Clarity7\"}\n",
        ));
        let mut project = target(&files);
        project.text = project.text.replace("B.", &format!("{b}."));
        let owned = own(&project, &ids(&["A.vault", "A.gate"])).unwrap();
        let kept: Vec<Vec<String>> = owned.made.iter().map(|m| m.kept_for.clone()).collect();
        assert_eq!(kept, [vec![format!("{b}.reader")], vec![]]);
    }

    // A contract of the project under the name, with the interface of the id: the copy already.
    // Of the same source, the source stays; of another, the source at the id goes with its entry,
    // or stays with it while a contract left at its id names it.
    #[test]
    fn a_contract_of_the_name_and_the_interface_is_the_copy_already() {
        let vault = FEED.replace("Feed", "Vault").replace("get_price", "price");
        let manifest = "{\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" },\n    { \"name\": \"A.vault\", \"source\": \"./src/Vault.luc\" }\n  ]\n}\n";
        let project = target(&[
            ("lucid.json", manifest),
            ("src/Main.luc", MAIN),
            ("src/Vault.luc", &vault),
        ]);
        let owned = own(&project, &ids(&["A.vault"])).unwrap();
        assert_eq!(paths(&owned), ["lucid.json", "src/Main.luc"]);
        assert!(owned.removed.is_empty());
        assert_eq!(
            file(&owned, "lucid.json"),
            "{\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" }\n  ]\n}\n"
        );
        assert_eq!(
            file(&owned, "src/Main.luc"),
            MAIN.replace("'A.vault", ".vault")
        );
        assert_eq!(
            made(&owned),
            [summary("vault", "src/Vault.luc", None, true, &[])]
        );
        assert!(human_report(&owned, "lucid.json").replace(A, "A").contains(
            "  lucid.json: `vault`, src/Vault.luc, has the interface of `A.vault`: it is its copy already\n  lucid.json: the entry of `A.vault` removed\n"
        ));
        // Another source, which the import writes with other comments: its entry and its source
        // go, the Clarity of the id too.
        let elsewhere = "{\n  \"out_dir\": \"contracts\",\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" },\n    { \"name\": \"A.vault\", \"source\": \"deps/Vault.luc\" }\n  ]\n}\n";
        let at_id = format!("// Imported from A.vault.\n\n{vault}");
        let files = [
            ("lucid.json", elsewhere),
            ("src/Main.luc", MAIN),
            ("src/Vault.luc", &vault),
            ("deps/Vault.luc", &at_id),
            (
                "contracts/A.vault.clar",
                "(define-read-only (price) (ok u1))\n",
            ),
        ];
        let owned = own(&target(&files), &ids(&["A.vault"])).unwrap();
        assert_eq!(
            made(&owned),
            [summary("vault", "src/Vault.luc", None, true, &[])]
        );
        assert_eq!(
            owned.removed,
            [
                "deps/Vault.luc".to_owned(),
                format!("contracts/{A}.vault.clar")
            ]
        );
        assert_eq!(
            file(&owned, "lucid.json"),
            "{\n  \"out_dir\": \"contracts\",\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" }\n  ]\n}\n"
        );
        // Named by a contract left at its id: the entry and its source stay.
        let gate = elsewhere.replace(
            "\"deps/Vault.luc\" }\n",
            "\"deps/Vault.luc\" },\n    { \"name\": \"A.gate\", \"source\": \"deps/Gate.luc\" }\n",
        );
        let mut files = files.to_vec();
        files[0].1 = &gate;
        files.push(("deps/Gate.luc", GATE));
        let owned = own(&target(&files), &ids(&["A.vault"])).unwrap();
        assert_eq!(
            made(&owned),
            [summary("vault", "src/Vault.luc", None, true, &["A.gate"])]
        );
        assert!(owned.removed.is_empty());
        assert_eq!(paths(&owned), ["lucid.json", "src/Main.luc"]);
        assert_eq!(file(&owned, "lucid.json"), gate);
    }

    // A source that a contract left at its id shares: copied, and left to that contract.
    #[test]
    fn a_source_shared_with_a_contract_left_at_its_id_is_copied() {
        let b = "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9";
        let manifest = format!("{{\n  \"contracts\": [\n    {{ \"name\": \"A.vault\", \"source\": \"deps/Shared.luc\" }},\n    {{ \"name\": \"{b}.copy\", \"source\": \"deps/Shared.luc\" }}\n  ]\n}}\n");
        let shared =
            "contract Shared {\n    readonly fn f(): uint {\n        return 1;\n    }\n}\n";
        let project = target(&[("lucid.json", &manifest), ("deps/Shared.luc", shared)]);
        let owned = own(&project, &ids(&["A.vault"])).unwrap();
        assert_eq!(
            made(&owned),
            [summary(
                "vault",
                "src/Shared.luc",
                Some("deps/Shared.luc"),
                false,
                &[]
            )]
        );
        assert!(owned.removed.is_empty());
        assert_eq!(file(&owned, "src/Shared.luc"), shared);
        assert_eq!(
            file(&owned, "lucid.json"),
            manifest.replace(
                "\"A.vault\", \"source\": \"deps/Shared.luc\"",
                "\"vault\", \"source\": \"src/Shared.luc\""
            )
        );
    }

    // Each refusal says what to do, and nothing is decided: an id given with others that the
    // project holds is refused with them.
    #[test]
    fn what_cannot_be_made_yours_is_refused() {
        let b = "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9";
        let with = |manifest: &str, more: &[(&'static str, &'static str)]| {
            let mut files = project();
            files[0].1 = Box::leak(manifest.to_owned().into_boxed_str());
            files.extend_from_slice(more);
            let files: Vec<(String, String)> = (files.iter())
                .map(|(p, t)| {
                    (
                        p.replace("B.", &format!("{b}.")),
                        t.replace("'B", &format!("'{b}")),
                    )
                })
                .collect();
            let files: Vec<(&str, &str)> = files
                .iter()
                .map(|(p, t)| (p.as_str(), t.as_str()))
                .collect();
            let mut project = target(&files);
            project.text = project.text.replace("B.", &format!("{b}."));
            project
        };
        let entry = |list: &str, entry: &str| {
            MANIFEST.replacen(
                &format!("\"{list}\": ["),
                &format!("\"{list}\": [\n    {entry},"),
                1,
            )
        };
        let reader = "{ \"name\": \"B.reader\", \"source\": \"deps/B.reader.clar\" }";
        let deps = |entry: &str| {
            MANIFEST.replace(
                "\n  ]\n}\n",
                &format!("\n  ],\n  \"dependencies\": [\n    {entry}\n  ]\n}}\n"),
            )
        };
        let (nft, reader_id, pool) = (
            format!("{b}.nft-trait"),
            format!("{b}.reader"),
            format!("{b}.pool"),
        );
        let b_vault = format!("{b}.vault");
        let cases: Vec<(Target, Vec<&str>, String)> = vec![
            (with(MANIFEST, &[]), vec!["vault"], "`vault` is not the id of a deployed contract, ADDRESS.name: `lucidc own` takes the id under which lucid.json holds a contract in Lucid".into()),
            (with(MANIFEST, &[]), vec![nft.as_str()], format!("`{b}.nft-trait` is known to the compiler, and the compiler gives Clarinet its source: a source names it with no entry, and lucid.json holds no copy of it to make yours")),
            (with(&deps(reader), &[("deps/B.reader.clar", "(define-read-only (n) u1)\n"), ("deps/B.reader.json", "{\"epoch\":\"Epoch41\",\"clarity_version\":\"Clarity7\"}\n")]), vec![reader_id.as_str()],
                format!("`{b}.reader` is a Clarity dependency of lucid.json: convert it into the project first, `lucidc import {b}.reader --into lucid.json`, then make it yours")),
            (with(&deps(&format!("{{ \"name\": \"{b}.pool\", \"deployed\": false }}")), &[]), vec![pool.as_str()], format!("`{b}.pool` is recorded in lucid.json as not deployed: it has no source to make yours")),
            (with(MANIFEST, &[]), vec!["A.vault", "A.gate", "A.nowhere"], "`A.nowhere` is not a contract of lucid.json: `lucidc own` makes yours a contract that the project holds in Lucid at its id; `lucidc import A.nowhere --into lucid.json` converts a dependency there".into()),
            (with(&entry("contracts", "{ \"name\": \"B.vault\", \"source\": \"src/Other.luc\" }"), &[("src/Other.luc", "contract Other {}\n")]), vec!["A.vault", b_vault.as_str()],
                format!("`A.vault` and `{b}.vault` would both deploy as `vault`: make one of them yours")),
            (with(&entry("contracts", "{ \"name\": \"gate\", \"source\": \"src/Other.luc\" }"), &[("src/Other.luc", "contract Other {}\n")]), vec!["A.vault", "A.gate"],
                "`gate`, src/Other.luc, has another interface than `A.gate`, whose copy deploys as `gate`: rename that contract first".into()),
            (with(&deps("{ \"name\": \"gate\", \"source\": \"deps/gate.clar\" }"), &[("deps/gate.clar", "(define-read-only (n) u1)\n")]), vec!["A.vault", "A.gate"],
                "`gate` is a dependency of lucid.json already, deps/gate.clar: your copy of `A.gate` deploys as `gate`; remove that dependency first".into()),
            (with(&MANIFEST.replace("src/Main.luc", "src/Broken.luc"), &[("src/Broken.luc", "contract Broken {\n    readonly fn f(): uint {\n        return true;\n    }\n}\n")]), vec!["A.vault", "A.gate"],
                "lucid.json: the project does not compile, and nothing is made yours: `lucidc own` takes a project that compiles".into()),
            // A source moved away from the file that it imports: the project made yours does not
            // compile.
            (with(MANIFEST, &[]).with_file("deps/Gate.luc", "import { NAME } from \"./Name.luc\";\n\ncontract Gate {\n    readonly fn vault(): principal {\n        return 'A.vault;\n    }\n}\n").with_file("deps/Name.luc", "const NAME = 1u;\n"), vec!["A.vault", "A.gate"],
                "the project does not compile with A.vault and A.gate made yours, and nothing is written".into()),
        ];
        for (project, given, message) in cases {
            assert_eq!(
                refused(&project, &given),
                message.replace(A, "A"),
                "{given:?}"
            );
        }
    }
}
