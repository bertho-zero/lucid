// `lucidc own ID…` (v0.22, step 22e): contracts that a project holds in Lucid at the id of a
// deployed contract (`lucidc import ID --into`, the page's *Convert in this project*) made the
// project's own, to deploy from its deployer's address. Outside the feature `cli`, as
// import/project.rs is, so that the playground runs the same; the command (import/cli.rs) reads
// and writes the disk.
//
// For each contract `A.n` of the set: its entry in the manifest renamed `n`, or, when an entry
// `n` has the same source, dropped (the two merge); its source moved from `deps/`, where the
// conversion writes what the project calls without owning, to `src/`, as `lucidc import A.n`
// names it in a new project; each `'A.n` of the Lucid sources of the project written `.n`, in
// Lucid and in `clarity` blocks, the token of the address deleted and nothing else, comments and
// strings untouched; and `out_dir/A.n.clar`, the Clarity published for the id, removed. Its
// interface stays in `deps/A.n.json`, which no entry lists, to compare with.
//
// Exact when every contract that names a member of the set names the copy afterwards: a Lucid
// contract of the project under its own name, rewritten, or a member. Refused otherwise: a
// contract at an id that names a member (the message gives the whole set to give), or a Clarity
// dependency that names one, which would still name the original. The project compiles before
// and after, each contract made yours with the interface that it had at its id; otherwise
// nothing is written. What still names the original's deployer in a contract made yours is
// noted, not refused: its address, and its contracts that stay at their ids.
use super::project::{at_lines, compiled, plain, Target};
use super::ADDRESS_NOTE;
use crate::analysis::key;
use crate::ast::Sexp;
use crate::diagnostics::Stage;
use crate::lexer::{Kind as Token, Lexer};
use crate::{fetch, manifest, names, Failure};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

// The reason of a standard principal of the original's deployer kept in a contract made yours is
// that of `lucidc import` (import.rs, `ADDRESS_NOTE`); this one, of a contract of that deployer
// that stays at its id.
pub const CONTRACT_NOTE: &str = "a contract of the original's deployer: a copy deployed from \
                                 another address still names the one deployed there";

// A contract made yours: its id, its name, its source, the source that it leaves when moved, and
// whether its entry merged with the entry of its name.
pub struct Made {
    pub id: String,
    pub name: String,
    pub source: String,
    pub moved: Option<String>,
    pub merged: bool,
}
// The ids of a set written `.n` in a file, each with its lines.
pub struct Rewritten {
    pub file: String,
    pub id: String,
    pub lines: Vec<usize>,
}
// What still names the original's deployer in a contract made yours: its address (`principal`
// an address) or one of its contracts (`principal` an id), at a line.
pub struct Note {
    pub file: String,
    pub line: usize,
    pub principal: String,
    pub reason: &'static str,
}
// The project made yours, decided before anything is written: the files to write, the manifest
// first, by their path from the folder of the manifest; the files to remove.
pub struct Owned {
    pub made: Vec<Made>,
    pub files: Vec<(String, Vec<u8>)>,
    pub removed: Vec<String>,
    pub rewritten: Vec<Rewritten>,
    pub notes: Vec<Note>,
}

// The contracts `ids` of the project `target` made yours. Refused, nothing written: an id that is
// not a contract of the project in Lucid at an id; a name taken by another contract or a
// dependency; a contract at an id or a Clarity dependency that names one of them; a project that
// does not compile, before or after.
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
                     the project holds in Lucid at its id, as `lucidc import {id} --into {shown}` \
                     converts a dependency"
                ),
            };
            return Err(fail(message));
        };
        let name = id.split_once('.').expect("an id").1.to_owned();
        if let Some((other, _)) = (set.iter().zip(&entries)).find(|(_, (_, n))| *n == name) {
            return Err(fail(format!(
                "`{other}` and `{id}` would both deploy as `{name}`: make one of them yours"
            )));
        }
        entries.push((index, name));
    }
    // A name taken: by a contract with another source, or by a dependency. With the same source,
    // the two entries merge.
    let mut merged: BTreeSet<usize> = BTreeSet::new();
    for (id, (index, name)) in set.iter().zip(&entries) {
        let source = text_of(&contracts[*index], "source").map(|s| plain(&s));
        if let Some(c) = contracts.iter().find(|c| c["name"] == name.as_str()) {
            let theirs = text_of(c, "source").map(|s| plain(&s));
            if theirs != source {
                let theirs = theirs.unwrap_or_default();
                return Err(fail(format!(
                    "`{name}` is a contract of {shown} already, {theirs}: to have the contracts \
                     that name `{id}` call it, point the entry of `{id}` to {theirs} first; the \
                     two entries then merge"
                )));
            }
            merged.insert(*index);
        }
        if let Some(d) = deps.iter().find(|d| d["name"] == name.as_str()) {
            let what = text_of(d, "source").unwrap_or_else(|| "not deployed".into());
            return Err(fail(format!(
                "`{name}` is a dependency of {shown} already, {what}: your copy of `{id}` deploys \
                 as `{name}`; remove that dependency first"
            )));
        }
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
    // The contracts at an id that name a member, added until none is left: the set to give.
    let given = set.len();
    let mut first: Option<(String, String)> = None;
    loop {
        let mut added = false;
        for c in &contracts {
            let Some(name) = c["name"].as_str().filter(|n| names::contract_id(n)) else {
                continue;
            };
            let (Some(contract), false) = (built(name), set.iter().any(|s| s == name)) else {
                continue;
            };
            let address = name.split_once('.').map(|(a, _)| a);
            let named = fetch::references(&contract.built.program.text, address);
            if let Some((member, _)) = named.iter().find(|(r, _)| set.contains(r)) {
                first.get_or_insert((name.to_owned(), member.clone()));
                set.push(name.to_owned());
                added = true;
            }
        }
        if !added {
            break;
        }
    }
    // A Clarity dependency that names a member names the original on chain.
    for d in &deps {
        let (Some(name), Some(source)) = (text_of(d, "name"), text_of(d, "source")) else {
            continue;
        };
        let Some(text) = target.read(&plain(&source)) else {
            continue;
        };
        let address = name.split_once('.').map(|(a, _)| a);
        let named = fetch::references(&text, address);
        if let Some((member, _)) = named.iter().find(|(r, _)| set.contains(r)) {
            let convert = if names::contract_id(&name) {
                format!("`lucidc import {name} --into {shown}`, and give it too")
            } else {
                format!("`lucidc import {source} --into {shown}`")
            };
            return Err(fail(format!(
                "`{name}`, a Clarity dependency of {shown}, names `{member}`: on chain, it names the \
                 original, not your copy; convert it first, {convert}, or remove it"
            )));
        }
    }
    if set.len() > given {
        let (caller, member) = first.expect("a contract that names a member");
        let all = if set.len() == 2 { "both" } else { "them all" };
        return Err(fail(format!(
            "`{caller}` names `{member}` and stays at its id: give {all}, `lucidc own {}`",
            set.join(" ")
        )));
    }
    // The Lucid files of the project, by their path from the folder of the manifest: those that
    // the build read.
    let base = key(&target.manifest)
        .parent()
        .map(Path::to_owned)
        .unwrap_or_default();
    let ids: BTreeSet<(String, String)> = (set.iter())
        .map(|id| id.split_once('.').expect("an id"))
        .map(|(a, n)| (a.to_owned(), n.to_owned()))
        .collect();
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
            let named = mentions(&text).unwrap_or_default().into_iter().find(|m| {
                (m.name.as_ref()).is_some_and(|n| ids.contains(&(m.address.clone(), n.clone())))
            });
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
    // Each contract: its entry renamed or merged, its source moved out of `deps/`.
    let mut made = vec![];
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut moves: BTreeMap<String, String> = BTreeMap::new();
    for (id, (index, name)) in set.iter().zip(&entries) {
        let source = plain(&text_of(&contracts[*index], "source").unwrap_or_default());
        let is_merged = merged.contains(index);
        // A source that a contract left at its id shares stays where it is.
        let shared = contracts.iter().any(|c| {
            let other = c["name"].as_str().unwrap_or_default();
            !set.iter().any(|s| s == other)
                && text_of(c, "source").is_some_and(|s| plain(&s) == source)
        });
        let moved = if is_merged || shared || !source.starts_with("deps/") {
            None
        } else if let Some(to) = moves.get(&source) {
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
            moves.insert(source.clone(), to.clone());
            Some(to)
        };
        made.push(Made {
            id: id.clone(),
            name: name.clone(),
            source: moved.clone().unwrap_or_else(|| source.clone()),
            moved: moved.map(|_| source),
            merged: is_merged,
        });
    }
    // The manifest: each entry renamed and its source set, then the merged ones removed, the last
    // first.
    let edit = |e: String| {
        fail(format!(
            "{shown} could not be edited ({e}): nothing is written"
        ))
    };
    let mut text = target.text.clone();
    for (m, (index, _)) in made.iter().zip(&entries) {
        if m.merged {
            continue;
        }
        let at = |field: &str| {
            [
                manifest::key("contracts"),
                manifest::Step::Index(*index),
                manifest::key(field),
            ]
        };
        text = manifest::with_value(&text, &at("name"), &json!(m.name)).map_err(edit)?;
        if m.moved.is_some() {
            text = manifest::with_value(&text, &at("source"), &json!(m.source)).map_err(edit)?;
        }
    }
    for index in merged.iter().rev() {
        let path = [manifest::key("contracts"), manifest::Step::Index(*index)];
        text = manifest::without(&text, &path).map_err(edit)?;
    }
    // The sources: each `'A.n` written `.n`; a source moved, written at its new path.
    let shown_manifest = target
        .manifest
        .file_name()
        .map_or("lucid.json".into(), |f| f.to_string_lossy().into_owned());
    let mut files: Vec<(String, Vec<u8>)> = vec![(shown_manifest, text.clone().into_bytes())];
    let mut removed: Vec<String> = vec![];
    let mut rewritten = vec![];
    let mut notes = vec![];
    for (path, source) in &lucid {
        let found = mentions(source).unwrap_or_default();
        let named = |m: &Mention| {
            (m.name.as_ref()).is_some_and(|n| ids.contains(&(m.address.clone(), n.clone())))
        };
        let out = rewrite(source, &ids).unwrap_or_else(|| source.clone());
        let written = moves.get(path).cloned().unwrap_or_else(|| path.clone());
        for id in &set {
            let lines: BTreeSet<usize> = (found.iter())
                .filter(|m| named(m) && m.id() == *id)
                .map(|m| m.line)
                .collect();
            if !lines.is_empty() {
                rewritten.push(Rewritten {
                    file: written.clone(),
                    id: id.clone(),
                    lines: lines.into_iter().collect(),
                });
            }
        }
        // In a contract made yours, what still names its original's deployer.
        let deployers: BTreeSet<&str> = (made.iter())
            .filter(|m| m.moved.as_deref().unwrap_or(&m.source) == path)
            .map(|m| m.id.split_once('.').expect("an id").0)
            .collect();
        for m in found
            .iter()
            .filter(|m| deployers.contains(m.address.as_str()))
        {
            match &m.name {
                None => notes.push(Note {
                    file: written.clone(),
                    line: m.line,
                    principal: m.address.clone(),
                    reason: ADDRESS_NOTE,
                }),
                Some(_) if !m.of_trait && !named(m) => notes.push(Note {
                    file: written.clone(),
                    line: m.line,
                    principal: m.id(),
                    reason: CONTRACT_NOTE,
                }),
                Some(_) => {}
            }
        }
        if out != *source || written != *path {
            files.push((written.clone(), out.into_bytes()));
        }
        if written != *path {
            removed.push(path.clone());
        }
    }
    // The Clarity published for each id.
    let out_dir = serde_json::from_str::<Value>(&target.text)
        .ok()
        .and_then(|v| v["out_dir"].as_str().map(str::to_owned));
    if let Some(dir) = out_dir {
        for id in &set {
            let path = plain(&format!("{dir}/{id}.clar"));
            if target.read(&path).is_some() {
                removed.push(path);
            }
        }
    }
    // The project made yours, compiled from these files: each contract with its interface.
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
                "the interface of {} made yours is not the one it had at `{}`: a fault of \
                 lucidc own, and nothing is written",
                m.source, m.id
            )));
        }
    }
    Ok(Owned {
        made,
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
                "moved_from": m.moved,
                "merged": m.merged,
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
        if m.merged {
            text.push_str(&format!(
                "  {manifest}: the entry of `{}` removed: `{}` has its source, {}\n",
                m.id, m.name, m.source
            ));
        } else {
            text.push_str(&format!(
                "  {manifest}: `{}` renamed `{}`, its source {}\n",
                m.id, m.name, m.source
            ));
        }
        if let Some(from) = &m.moved {
            text.push_str(&format!("  {}: moved from {from}\n", m.source));
        }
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
         contracts of the project call {it}; on chain, {originals} as deployed.\n",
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

    // Two contracts at their ids made yours together, as the third, which names one, asks: their
    // entries renamed, their sources moved from deps/ to src/, each id written by its name in the
    // project, the Clarity published for the id removed, its interface kept; what still names the
    // original's deployer noted at its line. The feed, which stays at its id, unchanged.
    #[test]
    fn contracts_at_their_ids_are_made_yours() {
        let project = target(&project());
        let owned = own(&project, &ids(&["A.vault", "A.gate"])).unwrap();
        let paths: Vec<&str> = owned.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [
                "lucid.json",
                "src/Gate.luc",
                "src/Vault.luc",
                "src/Main.luc"
            ]
        );
        assert_eq!(
            owned.removed,
            [
                "deps/Gate.luc".to_owned(),
                "deps/Vault.luc".into(),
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
        let made: Vec<(&str, &str, Option<&str>, bool)> = (owned.made.iter())
            .map(|m| {
                (
                    m.name.as_str(),
                    m.source.as_str(),
                    m.moved.as_deref(),
                    m.merged,
                )
            })
            .collect();
        assert_eq!(
            made,
            [
                ("vault", "src/Vault.luc", Some("deps/Vault.luc"), false),
                ("gate", "src/Gate.luc", Some("deps/Gate.luc"), false)
            ]
        );
        let rewritten: Vec<(&str, String, &[usize])> = (owned.rewritten.iter())
            .map(|r| (r.file.as_str(), r.id.replace(A, "A"), &r.lines[..]))
            .collect();
        assert_eq!(
            rewritten,
            [
                ("src/Gate.luc", "A.vault".into(), &[3][..]),
                ("src/Vault.luc", "A.vault".into(), &[11][..]),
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

    // An entry of the contract's name with the same source: the two merge, the source stays.
    #[test]
    fn an_entry_of_the_same_source_merges() {
        let manifest = "{\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" },\n    { \"name\": \"A.vault\", \"source\": \"./src/Vault.luc\" }\n  ]\n}\n";
        let project = target(&[
            ("lucid.json", manifest),
            ("src/Main.luc", MAIN),
            (
                "src/Vault.luc",
                &FEED.replace("Feed", "Vault").replace("get_price", "price"),
            ),
        ]);
        let owned = own(&project, &ids(&["A.vault"])).unwrap();
        let paths: Vec<&str> = owned.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["lucid.json", "src/Main.luc"]);
        assert!(owned.removed.is_empty());
        assert_eq!(
            file(&owned, "lucid.json"),
            "{\n  \"contracts\": [\n    { \"name\": \"main\", \"source\": \"src/Main.luc\" },\n    { \"name\": \"vault\", \"source\": \"src/Vault.luc\" }\n  ]\n}\n"
        );
        assert_eq!(
            file(&owned, "src/Main.luc"),
            MAIN.replace("'A.vault", ".vault")
        );
        assert!(owned.made[0].merged && owned.made[0].moved.is_none());
        assert!(human_report(&owned, "lucid.json").contains(
            "  lucid.json: the entry of `SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.vault` removed: `vault` has its source, src/Vault.luc\n"
        ));
    }

    // A source that a contract left at its id shares is not moved.
    #[test]
    fn a_source_shared_with_a_contract_left_at_its_id_stays() {
        let b = "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9";
        let manifest = format!("{{\n  \"contracts\": [\n    {{ \"name\": \"A.vault\", \"source\": \"deps/Shared.luc\" }},\n    {{ \"name\": \"{b}.copy\", \"source\": \"deps/Shared.luc\" }}\n  ]\n}}\n");
        let project = target(&[
            ("lucid.json", &manifest),
            (
                "deps/Shared.luc",
                "contract Shared {\n    readonly fn f(): uint {\n        return 1;\n    }\n}\n",
            ),
        ]);
        let owned = own(&project, &ids(&["A.vault"])).unwrap();
        assert_eq!(owned.made[0].source, "deps/Shared.luc");
        assert!(owned.made[0].moved.is_none() && owned.removed.is_empty());
        assert_eq!(
            file(&owned, "lucid.json"),
            manifest.replace("A.vault", "vault")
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
        let reading = with(
            &deps(reader),
            &[
                (
                    "deps/B.reader.clar",
                    "(define-read-only (vault) 'A.vault)\n",
                ),
                (
                    "deps/B.reader.json",
                    "{\"epoch\":\"Epoch41\",\"clarity_version\":\"Clarity7\"}\n",
                ),
            ],
        );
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
            (with(MANIFEST, &[]), vec!["A.vault", "A.gate", "A.nowhere"], "`A.nowhere` is not a contract of lucid.json: `lucidc own` makes yours a contract that the project holds in Lucid at its id, as `lucidc import A.nowhere --into lucid.json` converts a dependency".into()),
            (with(&entry("contracts", "{ \"name\": \"B.vault\", \"source\": \"src/Other.luc\" }"), &[("src/Other.luc", "contract Other {}\n")]), vec!["A.vault", b_vault.as_str()],
                format!("`A.vault` and `{b}.vault` would both deploy as `vault`: make one of them yours")),
            (with(&entry("contracts", "{ \"name\": \"gate\", \"source\": \"src/Other.luc\" }"), &[("src/Other.luc", "contract Other {}\n")]), vec!["A.vault", "A.gate"],
                "`gate` is a contract of lucid.json already, src/Other.luc: to have the contracts that name `A.gate` call it, point the entry of `A.gate` to src/Other.luc first; the two entries then merge".into()),
            (with(&deps("{ \"name\": \"gate\", \"source\": \"deps/gate.clar\" }"), &[("deps/gate.clar", "(define-read-only (n) u1)\n")]), vec!["A.vault", "A.gate"],
                "`gate` is a dependency of lucid.json already, deps/gate.clar: your copy of `A.gate` deploys as `gate`; remove that dependency first".into()),
            (with(MANIFEST, &[]), vec!["A.vault"], "`A.gate` names `A.vault` and stays at its id: give both, `lucidc own A.vault A.gate`".into()),
            (with(MANIFEST, &[]), vec!["A.feed"], "`A.vault` names `A.feed` and stays at its id: give them all, `lucidc own A.feed A.vault A.gate`".into()),
            (reading, vec!["A.vault", "A.gate"],
                format!("`{b}.reader`, a Clarity dependency of lucid.json, names `A.vault`: on chain, it names the original, not your copy; convert it first, `lucidc import {b}.reader --into lucid.json`, and give it too, or remove it")),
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
