// The hover and the completion of a source (v0.21, step 21c), shared by the language server
// (lsp.rs) and the playground (playground.rs), so that both give the same answers. Each reads a
// workspace: the texts of its files, the index of the last analysis of each (index.rs), and where
// the contracts that a source names are. Offsets are bytes of the text; each caller converts them
// to its positions.
use crate::analysis::Analysed;
use crate::complete::{self, Context, Receiver as Before};
use crate::index::{self, Deployed, Index, Target};
use crate::names::Interface;
use crate::parser::Parser;
use crate::reference::Reference;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

// The guide of the standard library, which the hover of a primitive links to.
const STDLIB: &str = "https://github.com/bertho-zero/lucid/blob/main/docs/stdlib.md";

// The section of the guide on `init { … }` (v0.18), which its hover links to (a Rust test checks
// the heading).
const DEPLOYMENT: &str =
    "https://github.com/bertho-zero/lucid/blob/main/docs/contracts.md#code-run-at-deployment";
// The page of the test files (v0.20).
const PROPERTIES: &str = "https://github.com/bertho-zero/lucid/blob/main/docs/properties.md";

// What the hover and the completion read.
pub trait Workspace {
    // The text of a file: the document of the editor, or the file.
    fn text(&self, path: &Path) -> Option<String>;
    // The text that the last analysis of a file read, and the index of its names.
    fn analysed(&self, path: &Path) -> Option<(String, Rc<Index>)>;
    // The file of a contract that a source `from` names: a contract of its project, or one of its
    // dependencies.
    fn place(&self, from: &Path, contract: &Deployed) -> Option<PathBuf>;
}

// The index of each contract analysed, with the text it read, by its path: its names, typed, the
// hover of its functions and constants from its reference; and the index of each test file
// (v0.20), from that of its contract merged with it.
pub fn indexes(analysed: &[Analysed]) -> Vec<(PathBuf, String, Index)> {
    indexed(analysed, &references(analysed))
}
// The reference of each contract analysed, in their order.
pub fn references(analysed: &[Analysed]) -> Vec<Reference> {
    (analysed.iter())
        .map(|a| Reference::of(a, Path::new("")))
        .collect()
}
// The index of each library with functions checked alone (v0.23, step 23i, modules.rs `alone`),
// with its text: its functions and its constants typed.
pub fn libraries(checked: &[Analysed]) -> Vec<(PathBuf, String, Index)> {
    (checked.iter())
        .map(|a| {
            let index = index::index(&a.module, Some(&a.typed));
            (a.path.clone(), a.source.clone(), index)
        })
        .collect()
}
// The same indexes, from the references of the contracts, which the playground keeps too.
pub fn indexed(analysed: &[Analysed], references: &[Reference]) -> Vec<(PathBuf, String, Index)> {
    let mut indexes: Vec<(PathBuf, String, Index)> = analysed
        .iter()
        .zip(references)
        .map(|(a, reference)| {
            let mut index = index::index(&a.module, Some(&a.typed));
            index.refer(reference);
            (a.path.clone(), a.source.clone(), index)
        })
        .collect();
    for (a, reference) in analysed.iter().zip(references) {
        let Some((module, typed)) = &a.tested else {
            continue;
        };
        let mut merged = index::index(module, Some(typed));
        merged.refer(reference);
        for file in module.tests.iter().flat_map(|t| &t.files) {
            let index = merged.excerpt(file, &a.name);
            indexes.push((file.path.clone(), file.source.to_string(), index));
        }
    }
    indexes
}

// The index of a file and the text it reads: that of its last analysis while the text is the
// same; otherwise that of the file alone, without the types, as far as it parses (v0.14, step
// 14b-7).
pub fn view(ws: &dyn Workspace, path: &Path) -> Option<(String, Rc<Index>)> {
    let text = ws.text(path)?;
    if let Some((analysed, index)) = ws.analysed(path) {
        if analysed == text {
            return Some((text, index));
        }
    }
    let (module, _) = Parser::parse_partial(&text);
    let index = index::index(&module?, None);
    Some((text, Rc::new(index)))
}

// A hover: its Markdown, and the range of the name, in bytes of the text.
#[derive(Debug, PartialEq)]
pub struct Hover {
    pub markdown: String,
    pub at: usize,
    pub end: usize,
}

// The hover of a name: its declaration and its type, then its doc comment; or the entry of the
// standard library that it names, with a link to the guide. The keyword of `init { … }` (v0.18),
// which names nothing: what it does, with a link to its section of the guide.
pub fn hover(ws: &dyn Workspace, path: &Path, here: usize) -> Option<Hover> {
    let (_, index) = view(ws, path)?;
    let keyword = index.init.map(|from| (from, from + "init".len()));
    if let Some((from, to)) = keyword.filter(|(from, to)| (*from..=*to).contains(&here)) {
        let markdown = format!(
            "```lucid\ninit {{ … }}\n```\n\nRuns once, when the contract is deployed, after \
             every declaration; its exits stop the deployment.\n\n[Code run at \
             deployment]({DEPLOYMENT})"
        );
        return Some(Hover {
            markdown,
            at: from,
            end: to,
        });
    }
    let found = index.at(here)?.clone();
    let markdown = match &found.target {
        // A function imported from a module (v0.23): its declaration there, as for a function
        // of another contract.
        Target::Declared(key) => {
            let d = index.declaration(*key)?;
            match &d.goes {
                Some(Target::Shared(file, name)) if matches!(d.kind, "fn" | "import") => {
                    shared(ws, path, file, name).unwrap_or_else(|| described(d))
                }
                _ => described(d),
            }
        }
        // The words of a test file (v0.20).
        Target::Std(key) if matches!(key.as_str(), "assume" | "assert" | "called") => {
            let (shown, said) = match key.as_str() {
                "assume" => (
                    "assume(c);",
                    "Discards the case of the property when `c` is false.",
                ),
                "assert" => (
                    "assert(c);",
                    "Fails the property when `c` is false, at this line.",
                ),
                _ => (
                    "called(f): uint",
                    "In an invariant: the number of successful calls of the public function \
                     `f` in the run.",
                ),
            };
            format!("```lucid\n{shown}\n```\n\n{said}\n\n[Properties and invariants]({PROPERTIES})")
        }
        Target::Std(key) => {
            let entries = index::stdlib(key);
            if entries.is_empty() {
                return None;
            }
            let shown: Vec<String> = entries
                .iter()
                .map(|e| {
                    let mut out = format!(
                        "```lucid\n{}\n```\n",
                        e["lucid_name"].as_str().unwrap_or("")
                    );
                    if let Some(typing) = e["typing"].as_str() {
                        out.push_str(&format!("`{typing}`  \n"));
                    }
                    out.push_str(&format!(
                        "Clarity: `{}`, since Clarity {}",
                        e["clarity_name"].as_str().unwrap_or(""),
                        e["introduced_in"]
                    ));
                    out
                })
                .collect();
            format!("{}\n\n[Standard library]({STDLIB})", shown.join("\n\n"))
        }
        Target::Contract(contract) => format!("```lucid\ncontract {}\n```", written(contract)),
        // A definition of another contract: its declaration in the index of that contract, or
        // its `define-…` line in a Clarity dependency.
        Target::Member(contract, name) => {
            // A contract known by its interface (v0.15): the declaration of the function in
            // Lucid, to copy into a type alias; no documentation, which an interface has not.
            let typed = external(ws, path, contract).filter(|(_, typed)| *typed);
            if let Some(line) = typed.and_then(|(i, _)| declaration(&i, name)) {
                return Some(Hover {
                    markdown: format!("```lucid\n{line}\n```\n\nFrom `{}`.", written(contract)),
                    at: found.at,
                    end: found.end,
                });
            }
            let file = ws.place(path, contract);
            let declared = file.as_ref().and_then(|file| {
                let (_, other) = ws.analysed(file)?;
                other.published(name).map(described)
            });
            let defined = || {
                let file = file.as_ref()?;
                let text = ws.text(file)?;
                let (at, _) = clarity_definition(&text, name)?;
                let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
                let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
                Some(format!("```clarity\n{}\n```", text[line..end].trim()))
            };
            declared
                .or_else(defined)
                .unwrap_or_else(|| format!("```lucid\n{}.{name}\n```", written(contract)))
        }
        Target::File(path) => format!("```lucid\n\"{path}\"\n```"),
        // A name of a module: its declaration there; a constant, a struct or a type alias that
        // the contract copies, as the contract knows it.
        Target::Shared(file, name) => {
            let copied = (index.declaration(found.at))
                .filter(|d| matches!(d.kind, "const" | "struct" | "type"))
                .map(|d| format!("{}\n\nFrom `{file}`.", described(d)));
            copied
                .or_else(|| shared(ws, path, file, name))
                .unwrap_or_else(|| format!("```lucid\n{name}\n```\nfrom `{file}`"))
        }
    };
    Some(Hover {
        markdown,
        at: found.at,
        end: found.end,
    })
}

// The declaration of `name` in the module that the file `from` imports as `written` (v0.23): in
// its index, typed when a build checked it, or else read from its text; through the modules
// that it imports in turn. With the file that declares it.
pub fn declared_in(
    ws: &dyn Workspace,
    from: &Path,
    written: &str,
    name: &str,
) -> Option<(PathBuf, index::Declared)> {
    let mut file = crate::modules::joined(from.parent()?, written);
    let mut name = name.to_owned();
    for _ in 0..8 {
        let (text, index) = view(ws, &file)?;
        let own = |d: &&index::Declared| {
            d.name == name && matches!(d.kind, "fn" | "const" | "struct" | "type")
        };
        if let Some(d) = index.declared.values().find(own) {
            return Some((file, d.clone()));
        }
        // A name that the file imports in turn.
        let module = Parser::parse_partial(&text).0?;
        let (next, item) = module.imports.iter().find_map(|i| match &i.from {
            crate::ast::Source::File(_, path) => (i.items.iter())
                .find(|item| item.local().text == name)
                .map(|item| (path.clone(), item.name.text.clone())),
            _ => None,
        })?;
        file = crate::modules::joined(file.parent()?, &next);
        name = item;
    }
    None
}
// The hover of a name of a module (v0.23): its declaration, then its doc comment, then the
// module, as the file `from` reaches it.
fn shared(ws: &dyn Workspace, from: &Path, written: &str, name: &str) -> Option<String> {
    let (file, d) = declared_in(ws, from, written, name)?;
    let folder = from.parent().unwrap_or(Path::new(""));
    let shown = match file.strip_prefix(folder) {
        Ok(inside) => format!("./{}", inside.display()),
        Err(_) => written.to_owned(),
    };
    Some(format!("{}\n\nFrom `{shown}`.", described(&d)))
}

// What may be written at the byte `at` of `text`, the text of `path` (v0.14, step 14b-8): after
// `receiver.`, its members; otherwise the names in scope and the keywords of the place. With the
// start of the word being written.
pub fn completion(
    ws: &dyn Workspace,
    path: &Path,
    text: &str,
    at: usize,
) -> Option<(usize, Vec<complete::Item>)> {
    let library = !text
        .lines()
        .any(|line| line.trim_start().starts_with("contract "));
    let (start, context) = complete::context(text, at, library);
    let (index, here) = memory(ws, path, text, start);
    let items = match context {
        Context::Nothing => return None,
        Context::Import(written) => imported(ws, path, &written),
        Context::Member(Before::Root(root)) => complete::root_members(&root),
        Context::Member(Before::Family(family)) => complete::properties(&family),
        Context::Member(Before::Contract(contract)) => functions(ws, path, &contract),
        Context::Member(Before::Chain(names)) => members(ws, path, &index, here, &names),
        Context::Name(place) => {
            let mut items = vec![];
            if place != complete::Place::File {
                let mut seen = BTreeSet::new();
                for d in index.locals(here).chain(index.definitions()) {
                    if seen.insert(d.name.clone()) {
                        items.push(named(d));
                    }
                }
            }
            items.extend(complete::keywords(place, index.init.is_none()));
            items
        }
    };
    Some((start, items))
}
// The index to complete from, and the position in its text: that of this text; or, while it
// does not parse, that of the last analysis, the position carried back over the edit.
pub fn memory(ws: &dyn Workspace, path: &Path, text: &str, at: usize) -> (Rc<Index>, usize) {
    let analysed = ws.analysed(path);
    if let Some((_, index)) = analysed.as_ref().filter(|(t, _)| t == text) {
        return (index.clone(), at);
    }
    let (module, errors) = Parser::parse_partial(text);
    if let (Some((before, index)), false) = (analysed, errors.is_empty()) {
        return (index, carried(&before, text, at));
    }
    let index = module.map(|m| index::index(&m, None)).unwrap_or_default();
    (Rc::new(index), at)
}
// The members of `name.field.…`: the functions of an imported contract, the methods of a map or
// a token, or the fields and the methods of a value by its type.
fn members(
    ws: &dyn Workspace,
    path: &Path,
    index: &Index,
    here: usize,
    names: &[(String, bool)],
) -> Vec<complete::Item> {
    let (first, called) = &names[0];
    let declared = index
        .locals(here)
        .find(|d| d.name == *first)
        .or_else(|| index.definitions().find(|d| d.name == *first));
    let Some(d) = declared else {
        return vec![];
    };
    // A function is called, and only a function.
    if *called != function(d.kind) {
        return vec![];
    }
    if names.len() == 1 {
        if let Some(Target::Contract(contract)) = &d.goes {
            return functions(ws, path, contract);
        }
        if d.kind == "map" {
            return complete::storage_members("map");
        }
        // A token: fungible when its declaration says `Fungible`, which the index always gives.
        if d.kind == "token" {
            let fungible = d.ty.as_deref().is_some_and(|t| t.starts_with("Fungible"));
            return complete::storage_members(if fungible { "fungible" } else { "nonfungible" });
        }
    }
    // The result of a function of a contract, `pox_5.get_pox_info().` (v0.15).
    let (mut ty, rest) = match (&d.goes, names.get(1)) {
        (Some(Target::Contract(contract)), Some((function, true))) => {
            match result(ws, path, contract, function) {
                Some(ty) => (ty, &names[2..]),
                None => return vec![],
            }
        }
        _ => match &d.value {
            Some(ty) => (ty.clone(), &names[1..]),
            None => return vec![],
        },
    };
    for (name, _) in rest {
        match complete::field(&ty, name) {
            Some(field) => ty = field,
            None => return vec![],
        }
    }
    complete::value_members(&ty)
}
// What a module offers to `import { … } from "./x.luc"` (v0.23, step 23i): its functions, with
// their signatures, its constants, its structs and its type aliases.
fn imported(ws: &dyn Workspace, from: &Path, written: &str) -> Vec<complete::Item> {
    let Some(file) = from.parent().map(|f| crate::modules::joined(f, written)) else {
        return vec![];
    };
    let Some((_, index)) = view(ws, &file) else {
        return vec![];
    };
    (index.declared.values())
        .filter(|d| matches!(d.kind, "fn" | "const" | "struct" | "type"))
        .map(named)
        .collect()
}
// The functions that a contract of the project or a Clarity dependency offers to another
// contract, with their signatures.
fn functions(ws: &dyn Workspace, from: &Path, contract: &Deployed) -> Vec<complete::Item> {
    let function = |label: String, detail: String| complete::Item {
        label,
        kind: complete::Kind::Function,
        detail: Some(detail),
    };
    // A Clarity dependency, typed by the interface beside it, or a contract that the compiler
    // knows (v0.15).
    if let Some((interface, _)) = external(ws, from, contract) {
        return interface
            .signatures
            .functions
            .iter()
            .map(|(name, signature)| {
                let params: Vec<String> = signature
                    .params
                    .iter()
                    .map(|(n, t)| format!("{n}: {t}"))
                    .collect();
                let detail = format!("({}): {}", params.join(", "), signature.result);
                function(crate::names::designated_writing(name), detail)
            })
            .collect();
    }
    let Some(file) = ws.place(from, contract) else {
        return vec![];
    };
    let Some(text) = ws.text(&file) else {
        return vec![];
    };
    let index = match ws.analysed(&file) {
        Some((_, index)) => index,
        None => match Parser::parse_partial(&text).0 {
            Some(module) => Rc::new(index::index(&module, None)),
            None => return vec![],
        },
    };
    index
        .declared
        .values()
        .filter(|d| matches!(d.kind, "public fn" | "readonly fn"))
        .map(|d| {
            let detail = format!("{} {}{}", d.kind, d.name, d.ty.as_deref().unwrap_or(""));
            function(d.name.clone(), detail)
        })
        .collect()
}

// The interface of a contract that a source names without its Lucid source (v0.15): a Clarity
// dependency, its results typed by the interface beside it when there is one; or a contract that
// the compiler knows (the table, the shipped SIP traits). The flag says whether its results are
// known.
pub fn external(ws: &dyn Workspace, from: &Path, contract: &Deployed) -> Option<(Interface, bool)> {
    match ws.place(from, contract) {
        Some(file) if file.extension().is_some_and(|e| e == "clar") => {
            let json = ws
                .text(&file.with_extension("json"))
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
            let source = Interface {
                clarity: json.as_ref().and_then(crate::names::clarity_version),
                ..Interface::from_clarity(&ws.text(&file)?)?
            };
            let typed = json
                .filter(|json| json.get("functions").is_some())
                .and_then(|json| Interface::from_contract_interface(&json).ok())
                .and_then(|typed| source.clone().typed_by(typed).ok());
            Some(match typed {
                Some(typed) => (typed, true),
                None => (source, false),
            })
        }
        Some(_) => None,
        None => {
            let known = crate::names::Externals::default();
            let address = contract.address.as_deref();
            let name = match known.interface(address, &contract.name) {
                Some(_) => contract.name.clone(),
                None => crate::names::find(&contract.name, &known.names(address))?,
            };
            Some((known.interface(address, &name)?.clone(), true))
        }
    }
}
// The type of the result of the function `name` (written in Lucid) of another contract.
pub fn result(
    ws: &dyn Workspace,
    from: &Path,
    contract: &Deployed,
    name: &str,
) -> Option<crate::types::Ty> {
    if let Some((interface, _)) = external(ws, from, contract) {
        return interface
            .signatures
            .functions
            .iter()
            .find(|(real, _)| *real == name || crate::names::designated_writing(real) == name)
            .map(|(_, s)| s.result.clone());
    }
    let file = ws.place(from, contract)?;
    let (_, index) = ws.analysed(&file)?;
    let found = index
        .declared
        .values()
        .find(|d| d.name == name && matches!(d.kind, "public fn" | "readonly fn"));
    found?.value.clone()
}

// A declaration as the hover shows it: what it is, its name and its type, then its doc comment.
// A function of a contract known by its interface, as Lucid declares it (v0.15):
// `readonly fn get_balance(who: principal): Result<uint, _>`.
pub fn declaration(interface: &Interface, name: &str) -> Option<String> {
    let s = interface.signatures.functions.get(name)?;
    let kind = if interface.read_only.contains(name) {
        "readonly fn"
    } else {
        "public fn"
    };
    let params: Vec<String> = s.params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
    Some(format!(
        "{kind} {}({}): {}",
        crate::names::designated_writing(name),
        params.join(", "),
        s.result
    ))
}
// The hover of a declaration of a Lucid file: what it is, its name and its type, then its doc
// comment read, and for a function or a constant, what its contract's reference says of it
// (index.rs, `refer`). A public or read-only function that publishes another type than the one it
// declares (v0.17, step 17c): its signature as declared, then the type published and why.
fn described(d: &index::Declared) -> String {
    let shown = match (&d.ty, d.kind, &d.publishes) {
        (_, kind, Some(p)) => format!("{kind} {}{}", d.name, p.declared),
        (Some(ty), kind, None) if function(kind) => format!("{kind} {}{ty}", d.name),
        (Some(ty), "parameter" | "binding", _) => format!("({}) {}: {ty}", d.kind, d.name),
        (None, "parameter" | "binding", _) => format!("({}) {}", d.kind, d.name),
        (Some(ty), kind, _) => format!("{kind} {}: {ty}", d.name),
        (None, kind, _) => format!("{kind} {}", d.name),
    };
    let mut out = format!("```lucid\n{shown}\n```");
    if let Some(p) = &d.publishes {
        out.push_str(&format!("\n\nPublished: `{}`  \n{}", p.ty, p.why));
    }
    if let Some(doc) = &d.doc {
        out.push_str(&format!("\n\n{doc}"));
    }
    out
}
// A name in scope, as the completion proposes it.
fn named(d: &index::Declared) -> complete::Item {
    use complete::Kind;
    let kind = match d.kind {
        "const" | "clarity" => Kind::Constant,
        "public fn" | "readonly fn" | "private fn" | "fn" => Kind::Function,
        "contract" | "import" => Kind::Module,
        "struct" | "type" => Kind::Struct,
        _ => Kind::Variable,
    };
    let detail = match (&d.ty, d.kind) {
        (Some(ty), kind) if function(kind) => format!("{kind} {}{ty}", d.name),
        (Some(ty), kind) => format!("{kind} {}: {ty}", d.name),
        (None, kind) => format!("{kind} {}", d.name),
    };
    complete::Item {
        label: d.name.clone(),
        kind,
        detail: Some(detail),
    }
}
// Whether a kind of the index is a function: of a contract, or of a module (`fn`, v0.23).
pub fn function(kind: &str) -> bool {
    kind == "fn" || kind.ends_with(" fn")
}
// Where the byte `at` of `after` was in `before`: the same before the edit that turned one into
// the other, shifted after it, and at its start inside it.
fn carried(before: &str, after: &str, at: usize) -> usize {
    let prefix = before
        .char_indices()
        .zip(after.chars())
        .find(|((_, a), b)| a != b)
        .map_or(before.len().min(after.len()), |((i, _), _)| i);
    let room = before.len().min(after.len()) - prefix;
    let suffix = before
        .bytes()
        .rev()
        .zip(after.bytes().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    if at <= prefix {
        at
    } else if at >= after.len() - suffix {
        (at + before.len()).saturating_sub(after.len())
    } else {
        prefix
    }
}
// A contract as the source writes it.
pub fn written(contract: &Deployed) -> String {
    match &contract.address {
        Some(address) => format!("'{address}.{}", contract.name),
        None => format!(".{}", contract.name),
    }
}
// The name of `(define-… name …)` or `(define-… (name …) …)` in a Clarity source, outside its
// comments.
pub fn clarity_definition(text: &str, name: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(i) = text[from..].find("(define-") {
        let at = from + i;
        from = at + 1;
        let line = text[..at].rfind('\n').map_or(0, |j| j + 1);
        if text[line..at].contains(';') {
            continue;
        }
        let rest = &text[at + 1..];
        let Some(kind) = rest.find(char::is_whitespace) else {
            continue;
        };
        let mut start = at + 1 + kind;
        start += text[start..].len() - text[start..].trim_start().len();
        if text[start..].starts_with('(') {
            start += 1;
            start += text[start..].len() - text[start..].trim_start().len();
        }
        let end = text[start..]
            .find(|c: char| c.is_whitespace() || c == ')')
            .map_or(text.len(), |j| start + j);
        if &text[start..end] == name {
            return Some((start, end));
        }
    }
    None
}
