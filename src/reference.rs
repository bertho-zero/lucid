// The reference of a contract (v0.21, step 21b): what it publishes, each item with its doc comment
// read, each function with the errors it returns, and the catalogue of its errors by value; built
// from the analysis of the contract (analysis.rs) and its published Clarity. `lucidc doc` writes it
// in Markdown, or as JSON; the hover of the language server shows its entry for a name (lsp.rs);
// the run panel of the playground reads its functions, and its catalogue to name the error that a
// call returns (playground.rs).
//
// What it holds, from the interface that the type checker infers, so that a function of a
// `clarity` block is listed too: the public and read-only functions, the constants, the
// variables, the maps and the tokens, in the order of the source; the error constants (a constant
// whose value is `err(…)`, or that names one, read in the Clarity) and the error codes (exits.rs),
// sorted by value; the traits the contract defines; the structs and type aliases that its
// signatures name, which Clarity does not publish. Private functions, test files and the Clarity
// dependencies are left out. Nothing here changes the Clarity.
use crate::analysis::Analysed;
use crate::ast::{Decl, DeclKind, Module, Origin, Type};
use crate::docs::{Doc, DocLine, Line};
use crate::exits::ErrorSet;
use crate::types::{self, Ty};
use crate::value::{self, Value};
use crate::{names, typer};
use serde::Serialize;
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

// The reference of a contract, in the order of its JSON.
#[derive(Debug, Serialize)]
pub struct Reference {
    // Its deployment name, its name in Lucid, and its source.
    pub name: String,
    pub contract: String,
    pub file: String,
    // The deployed contract it was converted from, which its first line names (`lucidc import`).
    pub converted_from: Option<String>,
    pub doc: Option<Text>,
    // The traits it implements, as its Clarity names them, and whether it runs code at
    // deployment (`init`).
    pub implements: Vec<String>,
    pub init: bool,
    pub functions: Vec<Function>,
    pub errors: Vec<ErrorEntry>,
    pub constants: Vec<Constant>,
    pub variables: Vec<Variable>,
    pub maps: Vec<MapEntry>,
    pub tokens: Vec<Token>,
    pub traits: Vec<TraitEntry>,
    pub types: Vec<TypeEntry>,
    // What the hover shows below the declaration of each function and constant, by Lucid name.
    #[serde(skip)]
    hovers: BTreeMap<String, String>,
}

// A doc comment read: its summary, the first paragraph; its details, the lines after it but the
// tags; the text of each `@param` and of each `@error`, by the name it gives. Markdown, each link
// `[name]` as written.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Text {
    pub summary: String,
    pub details: Option<String>,
    pub params: BTreeMap<String, String>,
    pub errors: BTreeMap<String, String>,
}

// A public or read-only function.
#[derive(Debug, Serialize)]
pub struct Function {
    pub name: String,
    pub clarity: String,
    // `public` or `read_only`, as the interface writes it.
    pub access: String,
    // As Lucid declares it, `public fn deposit(amount: uint): Result<bool, uint>`; `None` for a
    // function of a `clarity` block.
    pub signature: Option<String>,
    pub args: Vec<Arg>,
    pub result: TypeText,
    // The type it publishes when it is not the one it declares (index.rs, the hover).
    pub published: Option<PublishedType>,
    pub doc: Option<Text>,
    // The error constants and codes it returns, in the order of the catalogue, and whether they
    // are all its errors; `None` for a function of a `clarity` block, whose errors are not read.
    pub errors: Option<Errors>,
    pub clarity_block: bool,
    #[serde(skip)]
    at: usize,
}
#[derive(Debug, Serialize)]
pub struct Arg {
    pub name: String,
    pub clarity: String,
    #[serde(rename = "type")]
    pub ty: TypeText,
}
// A type of the interface, and how each language writes it.
#[derive(Clone, Debug, Serialize)]
pub struct TypeText {
    pub abi: Json,
    pub lucid: String,
    pub clarity: String,
}
#[derive(Debug, Serialize)]
pub struct PublishedType {
    #[serde(rename = "type")]
    pub ty: String,
    pub why: String,
}
#[derive(Debug, Serialize)]
pub struct Errors {
    pub constants: Vec<String>,
    pub complete: bool,
}

// An entry of the error catalogue: an error constant, or an error code, a constant that holds an
// integer and that a function returns as `err(C)`.
#[derive(Debug, Serialize)]
pub struct ErrorEntry {
    pub name: String,
    pub clarity: String,
    pub value: ErrorValue,
    pub code: bool,
    pub doc: Option<Text>,
    // The file it is imported from, as the import writes it; the imported constant that uses it,
    // for a constant copied without being imported.
    pub from: Option<String>,
    pub copied_with: Option<String>,
    // The public and read-only functions that return it.
    pub returned_by: Vec<String>,
}
// The error, in Lucid (when the Clarity reads as a value) and in Clarity.
#[derive(Debug, Serialize)]
pub struct ErrorValue {
    pub lucid: Option<String>,
    pub clarity: String,
}
impl ErrorEntry {
    // The summary of its doc, each link as code, as the hover writes it; `None` without one. The
    // run panel of the playground shows it beside an error that a call returns (step 21e).
    pub fn summary(&self) -> Option<String> {
        let summary = &self.doc.as_ref()?.summary;
        (!summary.trim().is_empty()).then(|| linked(summary, &as_code))
    }
}

#[derive(Debug, Serialize)]
pub struct Constant {
    pub name: String,
    pub clarity: String,
    #[serde(rename = "type")]
    pub ty: TypeText,
    // Its value in the published Clarity.
    pub value: Option<String>,
    pub doc: Option<Text>,
    pub from: Option<String>,
    pub copied_with: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Variable {
    pub name: String,
    pub clarity: String,
    #[serde(rename = "type")]
    pub ty: TypeText,
    pub doc: Option<Text>,
}
#[derive(Debug, Serialize)]
pub struct MapEntry {
    pub name: String,
    pub clarity: String,
    pub key: TypeText,
    pub value: TypeText,
    pub doc: Option<Text>,
}
#[derive(Debug, Serialize)]
pub struct Token {
    pub name: String,
    pub clarity: String,
    // `fungible`, with its supply cap in the Clarity, or `nonfungible`, with the type that
    // identifies its assets.
    pub kind: &'static str,
    pub supply: Option<String>,
    pub asset: Option<TypeText>,
    pub doc: Option<Text>,
}
#[derive(Debug, Serialize)]
pub struct TraitEntry {
    pub name: String,
    pub clarity: String,
    pub doc: Option<Text>,
    pub methods: Vec<Method>,
}
#[derive(Debug, Serialize)]
pub struct Method {
    pub name: String,
    pub signature: String,
    pub doc: Option<Text>,
}
// A struct, with its fields, or a type alias, with the type it stands for.
#[derive(Debug, Serialize)]
pub struct TypeEntry {
    pub name: String,
    pub kind: &'static str,
    pub written: Option<String>,
    pub fields: Vec<Field>,
    pub doc: Option<Text>,
    pub from: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub doc: Option<Text>,
}

// The reference of a file without `contract` (v0.23, step 23i): its functions, each with its
// signature as declared and its doc comment, and its constants. A contract that imports a
// function holds a private copy of it, which its own reference leaves out, as its other private
// functions.
#[derive(Debug, Serialize)]
pub struct ModuleReference {
    pub file: String,
    pub functions: Vec<ModuleFunction>,
    pub constants: Vec<ModuleConstant>,
}
#[derive(Debug, Serialize)]
pub struct ModuleFunction {
    pub name: String,
    // `fn mul_div(a: uint, b: uint, c: uint): uint`.
    pub signature: String,
    pub doc: Option<Text>,
}
#[derive(Debug, Serialize)]
pub struct ModuleConstant {
    pub name: String,
    // As Lucid writes it, when it is written or known.
    #[serde(rename = "type")]
    pub ty: Option<String>,
    // As the file writes it.
    pub value: String,
    pub doc: Option<Text>,
}
impl ModuleReference {
    // The reference of `module`, the file at `file` as written; `checked`, its analysis alone
    // when it has functions (modules.rs, `alone`), which types its constants.
    pub fn of(module: &Module, file: &Path, checked: Option<&Analysed>) -> ModuleReference {
        let src: &str = &module.source;
        let mut out = ModuleReference {
            file: file.display().to_string(),
            functions: vec![],
            constants: vec![],
        };
        for d in module.decls.iter().filter(|d| d.origin == Origin::Source) {
            match &d.kind {
                DeclKind::Fn(_, n, params, result, _) => {
                    let params: Vec<String> = (params.iter())
                        .map(|(p, t)| format!("{p}: {}", spelled(t)))
                        .collect();
                    out.functions.push(ModuleFunction {
                        name: n.to_string(),
                        signature: format!("fn {n}({}): {}", params.join(", "), spelled(result)),
                        doc: d.doc.as_ref().map(Text::read),
                    });
                }
                DeclKind::Const(n, annotation, value) => {
                    let typed = checked.and_then(|a| a.typed.values.get(&n.clarity()));
                    let ty = match annotation {
                        Some(t) => Some(spelled(t)),
                        None => typed.filter(|t| !t.is_unknown()).map(written),
                    };
                    let value = src.get(value.at..value.end).unwrap_or("…");
                    out.constants.push(ModuleConstant {
                        name: n.to_string(),
                        ty,
                        value: value.split_whitespace().collect::<Vec<_>>().join(" "),
                        doc: d.doc.as_ref().map(Text::read),
                    });
                }
                _ => {}
            }
        }
        out
    }
}

// ---- The doc comments ----

impl Text {
    pub fn read(doc: &Doc) -> Text {
        let reading = doc.read();
        let kinds = &reading.lines;
        let line = |i: usize| doc.lines[i].text.as_str();
        let prose = |i: usize| matches!(kinds[i], Line::Prose | Line::Code);
        let mut i = kinds
            .iter()
            .position(|k| *k != Line::Blank)
            .unwrap_or(kinds.len());
        let mut summary = vec![];
        while i < kinds.len() && prose(i) {
            summary.push(line(i));
            i += 1;
        }
        // The other lines but the tags, a run of blank lines kept as one.
        let mut details: Vec<&str> = vec![];
        for (j, kind) in kinds.iter().enumerate().skip(i) {
            if prose(j) {
                details.push(line(j));
            } else if *kind == Line::Blank && details.last().is_some_and(|l| !l.is_empty()) {
                details.push("");
            }
        }
        while details.last() == Some(&"") {
            details.pop();
        }
        let mut text = Text {
            summary: summary.join("\n"),
            details: (!details.is_empty()).then(|| details.join("\n")),
            ..Text::default()
        };
        for tag in &reading.tags {
            let Some((_, name)) = &tag.name else { continue };
            let listed = match tag.word.as_str() {
                "param" => &mut text.params,
                "error" => &mut text.errors,
                _ => continue,
            };
            listed
                .entry(name.clone())
                .or_insert_with(|| tag.text.clone());
        }
        text
    }
}
// A text of a doc comment with each link `[name]` written by `link`, given the name: as
// docs.rs reads the links, none in a fenced block of code or in a code span.
fn linked(text: &str, link: &dyn Fn(&str) -> String) -> String {
    let mut lines = vec![];
    let mut at = 0;
    for line in text.split('\n') {
        lines.push(DocLine {
            at,
            text_at: at,
            text: line.to_owned(),
        });
        at += line.len() + 1;
    }
    let mut out = text.to_owned();
    let doc = Doc { lines };
    for l in doc.read().links.iter().rev() {
        out.replace_range(l.at..l.end, &link(&l.name));
    }
    out
}
// A link as the hover writes it: the name, as code.
fn as_code(name: &str) -> String {
    names::code(name)
}
// The summary and the details of a doc, then the parameters that `@param` documents, in the
// order of `params` (those of the declaration), as paragraphs.
fn described(text: &Text, params: &[String], link: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut out = vec![];
    if !text.summary.is_empty() {
        out.push(linked(&text.summary, link));
    }
    if let Some(details) = &text.details {
        out.push(linked(details, link));
    }
    let documented: Vec<String> = params
        .iter()
        .filter_map(|p| {
            let said = text.params.get(p)?;
            Some(item(&names::code(p), said, link))
        })
        .collect();
    if !documented.is_empty() {
        out.push("Parameters:".to_owned());
        out.push(documented.join("\n"));
    }
    out
}
// An item of a list: its head, then its text, each line after the first indented in the item.
fn item(head: &str, text: &str, link: &dyn Fn(&str) -> String) -> String {
    match text.trim() {
        "" => format!("- {head}"),
        text => format!("- {head}: {}", linked(text, link).replace('\n', "\n  ")),
    }
}
// The doc comment of a declaration as the hover shows it: its summary, its details and its
// parameters, each link as code.
pub fn hover_doc(doc: &Doc) -> String {
    let text = Text::read(doc);
    let params: Vec<String> = text.params.keys().cloned().collect();
    described(&text, &params, &as_code).join("\n\n")
}

// ---- The contract ----

// A definition of the contract, by its Clarity name: its Lucid name, its position, and its
// declaration (`None` for a definition of a `clarity` block).
struct Defined<'a> {
    name: String,
    at: usize,
    decl: Option<&'a Decl>,
}
fn defined(module: &Module) -> BTreeMap<String, Defined<'_>> {
    let mut out = BTreeMap::new();
    for d in &module.decls {
        use DeclKind::*;
        match &d.kind {
            Const(n, ..)
            | State(n, ..)
            | Map(n, ..)
            | Ft(n, _)
            | Nft(n, _)
            | Fn(_, n, ..)
            | Trait(n, _) => {
                out.entry(n.clarity()).or_insert(Defined {
                    name: n.to_string(),
                    at: d.at,
                    decl: Some(d),
                });
            }
            Native(forms) => {
                for f in forms {
                    let Some(arg) = f.items.get(1) else { continue };
                    let name = match f.head() {
                        "define-public" | "define-private" | "define-read-only" => {
                            match arg.items.first() {
                                Some(n) => n.text.clone(),
                                None => continue,
                            }
                        }
                        head if head.starts_with("define-") => arg.text.clone(),
                        _ => continue,
                    };
                    out.entry(name.clone()).or_insert(Defined {
                        name: names::writing(&name),
                        at: f.at,
                        decl: None,
                    });
                }
            }
            _ => {}
        }
    }
    out
}
// Where a declaration comes from: the file it is imported from, and, for a constant copied
// without being imported, the imported constant that uses it.
fn provenance(d: Option<&Decl>) -> (Option<String>, Option<String>) {
    match d.map(|d| &d.origin) {
        Some(Origin::Imported { from, .. }) => (Some(from.trim_matches('"').to_owned()), None),
        Some(Origin::Hidden { by, .. }) => (None, Some(by.clone())),
        _ => (None, None),
    }
}
fn doc_of(d: Option<&Decl>) -> Option<Text> {
    d.and_then(|d| d.doc.as_ref()).map(Text::read)
}

// What the published Clarity says that the interface does not: the value of each constant, the
// supply cap of each fungible token, the traits implemented.
#[derive(Default)]
struct Program {
    constants: BTreeMap<String, String>,
    supplies: BTreeMap<String, String>,
    implements: Vec<String>,
}
impl Program {
    fn read(text: &str) -> Program {
        let mut out = Program::default();
        let closed = format!("{text}\n}}");
        let forms = crate::lexer::Lexer::new(&closed)
            .native_forms(0)
            .unwrap_or_default();
        for f in &forms {
            let (Some(name), value) = (f.items.get(1), f.items.get(2)) else {
                continue;
            };
            match (f.head(), value) {
                ("define-constant", Some(value)) => {
                    out.constants.insert(name.text.clone(), value.text.clone());
                }
                ("define-fungible-token", Some(cap)) => {
                    out.supplies.insert(name.text.clone(), one_line(&cap.text));
                }
                ("impl-trait", _) => out.implements.push(name.text.clone()),
                _ => {}
            }
        }
        out
    }
    // The value of a constant, each constant that it names replaced by its own value, on one
    // line: `(err u400)` for `(err BASE)`.
    fn value(&self, name: &str) -> Option<String> {
        Some(one_line(&self.expanded(self.constants.get(name)?, 0)))
    }
    fn expanded(&self, text: &str, depth: usize) -> String {
        if depth > self.constants.len() {
            return text.to_owned();
        }
        let mut out = String::new();
        let mut word = String::new();
        let mut quoted = false;
        let mut escaped = false;
        let flush = |word: &mut String, out: &mut String| {
            match self.constants.get(word.as_str()) {
                Some(value) => out.push_str(&self.expanded(value, depth + 1)),
                None => out.push_str(word),
            }
            word.clear();
        };
        for c in text.chars() {
            if quoted {
                out.push(c);
                (quoted, escaped) = match (escaped, c) {
                    (true, _) => (true, false),
                    (false, '\\') => (true, true),
                    (false, '"') => (false, false),
                    _ => (true, false),
                };
            } else if c.is_whitespace() || "(){}\",".contains(c) {
                flush(&mut word, &mut out);
                quoted = c == '"';
                out.push(c);
            } else {
                word.push(c);
            }
        }
        flush(&mut word, &mut out);
        out
    }
}
// A Clarity text on one line: as the compiler writes the value, or its lines joined.
fn one_line(text: &str) -> String {
    match value::read(text, None) {
        Ok(v) => value::clarity(&v),
        Err(_) => text
            .split('\n')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" "),
    }
}

// A type of the interface, and how each language writes it; `lucid`, as the source writes it
// when the interface cannot say (a trait reference).
pub fn typed(abi: &Json, lucid: Option<String>) -> TypeText {
    let ty = types::from_written(abi);
    TypeText {
        abi: abi.clone(),
        lucid: lucid.unwrap_or_else(|| ty.to_string()),
        clarity: value::clarity_type(&ty),
    }
}
// A type as the source writes it.
fn spelled(t: &Type) -> String {
    typer::spelled(t, &|_| false, &mut false)
}

// The public and read-only functions of a contract, from its interface (`interface`), in the
// order of its source: their Lucid names and those they publish, their types as the type checker
// infers them; a trait reference as the source writes it. A function of a `clarity` block has its
// Clarity name, written in Lucid, and no Lucid signature.
pub fn functions(module: &Module, interface: &Json) -> Vec<Function> {
    let defined = defined(module);
    let listed = interface["functions"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let mut out = vec![];
    for f in listed {
        let (Some(clarity), Some(access)) = (f["name"].as_str(), f["access"].as_str()) else {
            continue;
        };
        if access == "private" {
            continue;
        }
        let types = f["args"].as_array().map_or(&[][..], Vec::as_slice);
        let found = defined.get(clarity);
        let (name, at, args) = match found.and_then(|d| Some((d, d.decl?))) {
            Some((d, decl)) => {
                let DeclKind::Fn(_, _, params, ..) = &decl.kind else {
                    continue;
                };
                let args = params.iter().zip(types).map(|((n, t), a)| {
                    let written = match t {
                        Type::Trait(alias) => Some(format!("Trait<{alias}>")),
                        _ => None,
                    };
                    Arg {
                        name: n.to_string(),
                        clarity: n.clarity(),
                        ty: typed(&a["type"], written),
                    }
                });
                (d.name.clone(), d.at, args.collect())
            }
            None => {
                let args = types.iter().map(|a| {
                    let clarity = a["name"].as_str().unwrap_or_default();
                    Arg {
                        name: names::writing(clarity),
                        clarity: clarity.to_owned(),
                        ty: typed(&a["type"], None),
                    }
                });
                let at = found.map_or(usize::MAX, |d| d.at);
                (names::writing(clarity), at, args.collect())
            }
        };
        out.push(Function {
            name,
            clarity: clarity.to_owned(),
            access: access.to_owned(),
            signature: None,
            args,
            result: typed(&f["outputs"]["type"], None),
            published: None,
            doc: None,
            errors: None,
            clarity_block: found.is_none_or(|d| d.decl.is_none()),
            at,
        });
    }
    out.sort_by_key(|f| f.at);
    out
}

impl Reference {
    // The reference of a contract analysed; `root`, the folder that its file is written from
    // (that of the manifest).
    pub fn of(a: &Analysed, root: &Path) -> Reference {
        let module = &a.module;
        let interface = &a.typed.interface;
        let program = Program::read(a.built.as_ref().map_or("", |b| &b.program.text));
        let defined = defined(module);
        let file = a.path.strip_prefix(root).unwrap_or(&a.path);
        let mut out = Reference {
            name: a.name.clone(),
            contract: module.name.to_string(),
            file: file.display().to_string(),
            converted_from: crate::import::project::provenance_id(&a.source),
            doc: module.doc.as_ref().map(Text::read),
            implements: program.implements.clone(),
            init: (module.decls.iter())
                .any(|d| d.origin == Origin::Source && matches!(d.kind, DeclKind::Init(_))),
            functions: functions(module, interface),
            errors: vec![],
            constants: vec![],
            variables: vec![],
            maps: vec![],
            tokens: vec![],
            traits: vec![],
            types: vec![],
            hovers: BTreeMap::new(),
        };
        // The functions written in Lucid: their signatures, their docs, their errors.
        let sets = &a.exits;
        let returned = |f: &Function| -> Vec<String> {
            sets.get(&f.name).map_or(vec![], |set| {
                set.constants
                    .keys()
                    .chain(set.codes.keys())
                    .cloned()
                    .collect()
            })
        };
        for f in out.functions.iter_mut().filter(|f| !f.clarity_block) {
            let Some(Defined {
                decl: Some(decl), ..
            }) = defined.get(&f.clarity)
            else {
                continue;
            };
            let DeclKind::Fn(visibility, n, params, result, _) = &decl.kind else {
                continue;
            };
            let params: Vec<String> = (params.iter())
                .map(|(p, t)| format!("{p}: {}", spelled(t)))
                .collect();
            let kind = if visibility == "public" {
                "public fn"
            } else {
                "readonly fn"
            };
            f.signature = Some(format!(
                "{kind} {n}({}): {}",
                params.join(", "),
                spelled(result)
            ));
            let typed = &a.typed;
            let key = &f.clarity;
            if let (Some(declared), Some(found)) = (typed.returns.get(key), typed.values.get(key)) {
                f.published =
                    published_type(declared, found).map(|(ty, why)| PublishedType { ty, why });
            }
            f.doc = decl.doc.as_ref().map(Text::read);
        }
        // The error catalogue: the error constants of the Clarity, then the codes that a
        // function returns.
        let lucid_names: BTreeMap<&str, &str> = (defined.iter())
            .map(|(clarity, d)| (d.name.as_str(), clarity.as_str()))
            .collect();
        let by_name = |name: &str| lucid_names.get(name).copied();
        let mut catalogued: Vec<(Order, ErrorEntry)> = vec![];
        let mut entry = |clarity: &str, error: &str, code: bool| {
            let found = defined.get(clarity);
            let decl = found.and_then(|d| d.decl);
            let (from, copied_with) = provenance(decl);
            let ty = a.typed.values.get(clarity).cloned().unwrap_or(Ty::Unknown);
            let ty = match code {
                true => Ty::Response(Rc::new(Ty::Unknown), Rc::new(ty)),
                false => ty,
            };
            let read = value::read(error, None).ok();
            catalogued.push((
                order(read.as_ref(), error),
                ErrorEntry {
                    name: found.map_or_else(|| names::writing(clarity), |d| d.name.clone()),
                    clarity: clarity.to_owned(),
                    value: ErrorValue {
                        lucid: read.map(|v| value::lucid(&v, &ty, None)),
                        clarity: error.to_owned(),
                    },
                    code,
                    doc: doc_of(decl),
                    from,
                    copied_with,
                    returned_by: vec![],
                },
            ));
        };
        for clarity in program.constants.keys() {
            if let Some(error) = program.value(clarity).filter(|v| v.starts_with("(err ")) {
                entry(clarity, &error, false);
            }
        }
        let codes: BTreeSet<&str> = (out.functions.iter())
            .filter_map(|f| sets.get(&f.name).filter(|_| !f.clarity_block))
            .flat_map(|set| set.codes.keys())
            .filter_map(|name| by_name(name))
            .collect();
        for clarity in codes {
            if let Some(held) = program.value(clarity) {
                entry(clarity, &format!("(err {held})"), true);
            }
        }
        catalogued.sort_by(|a, b| (&a.0, &a.1.name).cmp(&(&b.0, &b.1.name)));
        out.errors = catalogued.into_iter().map(|(_, e)| e).collect();
        for e in &mut out.errors {
            e.returned_by = (out.functions.iter())
                .filter(|f| !f.clarity_block && returned(f).contains(&e.name))
                .map(|f| f.name.clone())
                .collect();
        }
        let rank: BTreeMap<&str, usize> = (out.errors.iter().enumerate())
            .map(|(i, e)| (e.name.as_str(), i))
            .collect();
        for f in out.functions.iter_mut().filter(|f| !f.clarity_block) {
            let Some(set) = sets.get(&f.name) else {
                continue;
            };
            let mut constants: Vec<String> = returned(f);
            constants.sort_by_key(|c| {
                (
                    rank.get(c.as_str()).copied().unwrap_or(usize::MAX),
                    c.clone(),
                )
            });
            f.errors = Some(Errors {
                constants,
                complete: set.complete,
            });
        }
        // Storage and assets, from the interface.
        let erroneous: BTreeSet<&str> = out.errors.iter().map(|e| e.clarity.as_str()).collect();
        let at = |clarity: &str| defined.get(clarity).map_or(usize::MAX, |d| d.at);
        let named = |clarity: &str| {
            defined
                .get(clarity)
                .map_or_else(|| names::writing(clarity), |d| d.name.clone())
        };
        let decl = |clarity: &str| defined.get(clarity).and_then(|d| d.decl);
        let list = |key: &str| interface[key].as_array().cloned().unwrap_or_default();
        let mut constants = vec![];
        let mut variables = vec![];
        // A type as the declaration writes it, a struct by its name, when it writes one.
        let declared = |clarity: &str, part: usize| -> Option<String> {
            let t = match (&decl(clarity)?.kind, part) {
                (DeclKind::Const(_, Some(t), _), _)
                | (DeclKind::State(_, t, _), _)
                | (DeclKind::Nft(_, t), _)
                | (DeclKind::Map(_, t, _), 0)
                | (DeclKind::Map(_, _, t), _) => t,
                _ => return None,
            };
            Some(spelled(t))
        };
        for v in list("variables") {
            let clarity = v["name"].as_str().unwrap_or_default();
            if v["access"] == "constant" && erroneous.contains(clarity) {
                continue;
            }
            let ty = typed(&v["type"], declared(clarity, 0));
            let doc = doc_of(decl(clarity));
            if v["access"] == "constant" {
                let (from, copied_with) = provenance(decl(clarity));
                constants.push((
                    at(clarity),
                    Constant {
                        name: named(clarity),
                        clarity: clarity.to_owned(),
                        ty,
                        value: program.value(clarity),
                        doc,
                        from,
                        copied_with,
                    },
                ));
            } else {
                variables.push((
                    at(clarity),
                    Variable {
                        name: named(clarity),
                        clarity: clarity.to_owned(),
                        ty,
                        doc,
                    },
                ));
            }
        }
        let mut maps = vec![];
        for m in list("maps") {
            let clarity = m["name"].as_str().unwrap_or_default();
            maps.push((
                at(clarity),
                MapEntry {
                    name: named(clarity),
                    clarity: clarity.to_owned(),
                    key: typed(&m["key"], declared(clarity, 0)),
                    value: typed(&m["value"], declared(clarity, 1)),
                    doc: doc_of(decl(clarity)),
                },
            ));
        }
        let mut tokens = vec![];
        for (key, kind) in [
            ("fungible_tokens", "fungible"),
            ("non_fungible_tokens", "nonfungible"),
        ] {
            for t in list(key) {
                let clarity = t["name"].as_str().unwrap_or_default();
                tokens.push((
                    at(clarity),
                    Token {
                        name: named(clarity),
                        clarity: clarity.to_owned(),
                        kind,
                        supply: program.supplies.get(clarity).cloned(),
                        asset: t.get("type").map(|ty| typed(ty, declared(clarity, 0))),
                        doc: doc_of(decl(clarity)),
                    },
                ));
            }
        }
        fn ordered<T>(mut items: Vec<(usize, T)>) -> Vec<T> {
            items.sort_by_key(|(at, _)| *at);
            items.into_iter().map(|(_, item)| item).collect()
        }
        out.constants = ordered(constants);
        out.variables = ordered(variables);
        out.maps = ordered(maps);
        out.tokens = ordered(tokens);
        // The traits it defines, and the types its signatures name.
        for d in module.decls.iter().filter(|d| d.origin == Origin::Source) {
            let DeclKind::Trait(n, methods) = &d.kind else {
                continue;
            };
            let methods = (methods.iter().enumerate())
                .map(|(i, (m, params, result))| {
                    let params: Vec<String> = (params.iter())
                        .map(|(p, t)| format!("{p}: {}", spelled(t)))
                        .collect();
                    Method {
                        name: m.to_string(),
                        signature: format!("fn {m}({}): {}", params.join(", "), spelled(result)),
                        doc: d.members.get(i).cloned().flatten().as_ref().map(Text::read),
                    }
                })
                .collect();
            out.traits.push(TraitEntry {
                name: n.to_string(),
                clarity: n.clarity(),
                doc: doc_of(Some(d)),
                methods,
            });
        }
        out.types = named_types(module, &out.functions);
        out.hovers = hovers(&out, a);
        out
    }

    // What the hover shows below the declaration of the function or the constant `name` of the
    // contract: its doc read, and the errors of a function, the value of an error constant and
    // the functions that return it; `None` for another name.
    pub fn hover(&self, name: &str) -> Option<&str> {
        self.hovers.get(name).map(String::as_str)
    }
}

// The order of the catalogue: the integer errors by value, the negative ones, then the others by
// their Clarity.
type Order = (u8, u128, String);
fn order(value: Option<&Value>, clarity: &str) -> Order {
    match value {
        Some(Value::Response(false, inner)) => match **inner {
            Value::Uint(n) => (0, n, String::new()),
            Value::Int(n) if n >= 0 => (0, n as u128, String::new()),
            Value::Int(n) => (1, n.unsigned_abs(), String::new()),
            _ => (2, 0, clarity.to_owned()),
        },
        _ => (2, 0, clarity.to_owned()),
    }
}

// The structs and the type aliases that the signatures of the published items name, and those
// that their fields and their types name in turn, in the order of the source.
fn named_types(module: &Module, functions: &[Function]) -> Vec<TypeEntry> {
    fn walk(t: &Type, out: &mut BTreeSet<String>) {
        match t {
            Type::Named(n) | Type::Alias(n) => {
                out.insert(n.clone());
            }
            Type::Form(_, args) => args.iter().for_each(|t| walk(t, out)),
            Type::Tuple(fields) => fields.iter().for_each(|(_, t)| walk(t, out)),
            Type::Trait(_) | Type::Bound(_) => {}
        }
    }
    let published: BTreeSet<&str> = functions.iter().map(|f| f.clarity.as_str()).collect();
    let mut wanted = BTreeSet::new();
    for d in &module.decls {
        match &d.kind {
            DeclKind::Fn(_, n, params, result, _) if published.contains(n.clarity().as_str()) => {
                params.iter().for_each(|(_, t)| walk(t, &mut wanted));
                walk(result, &mut wanted);
            }
            DeclKind::State(_, t, _) | DeclKind::Nft(_, t) => walk(t, &mut wanted),
            DeclKind::Const(_, Some(t), _) => walk(t, &mut wanted),
            DeclKind::Map(_, k, v) => {
                walk(k, &mut wanted);
                walk(v, &mut wanted);
            }
            DeclKind::Trait(_, methods) => {
                for (_, params, result) in methods {
                    params.iter().for_each(|(_, t)| walk(t, &mut wanted));
                    walk(result, &mut wanted);
                }
            }
            _ => {}
        }
    }
    // The types that the types wanted name.
    loop {
        let before = wanted.len();
        for d in &module.decls {
            match &d.kind {
                DeclKind::Struct(n, fields) if wanted.contains(n) => {
                    fields.iter().for_each(|(_, t)| walk(t, &mut wanted))
                }
                DeclKind::Alias(n, t) if wanted.contains(&n.text) => walk(t, &mut wanted),
                _ => {}
            }
        }
        if wanted.len() == before {
            break;
        }
    }
    let mut out = vec![];
    for d in &module.decls {
        if matches!(d.origin, Origin::Hidden { .. }) {
            continue;
        }
        let (from, _) = provenance(Some(d));
        match &d.kind {
            DeclKind::Struct(n, fields) if wanted.contains(n) => out.push(TypeEntry {
                name: n.clone(),
                kind: "struct",
                written: None,
                fields: (fields.iter().enumerate())
                    .map(|(i, (f, t))| Field {
                        name: f.to_string(),
                        ty: spelled(t),
                        doc: d.members.get(i).cloned().flatten().as_ref().map(Text::read),
                    })
                    .collect(),
                doc: doc_of(Some(d)),
                from,
            }),
            DeclKind::Alias(n, t) if wanted.contains(&n.text) => out.push(TypeEntry {
                name: n.to_string(),
                kind: "alias",
                written: Some(spelled(t)),
                fields: vec![],
                doc: doc_of(Some(d)),
                from,
            }),
            _ => {}
        }
    }
    out
}

// ---- The hover ----

// What the hover shows below the declaration of each function written in Lucid, private ones
// included, and of each constant: the doc read, each link as code; for a function, its errors,
// each with its value and its text, the `@error` text or else the summary of the constant; for an
// error constant, its value and the public and read-only functions that return it; for a token
// whose supply cap is a constant, that constant and its value.
fn hovers(r: &Reference, a: &Analysed) -> BTreeMap<String, String> {
    let entries: BTreeMap<&str, &ErrorEntry> =
        r.errors.iter().map(|e| (e.name.as_str(), e)).collect();
    let mut out = BTreeMap::new();
    for d in &a.module.decls {
        match &d.kind {
            DeclKind::Fn(_, n, params, ..) if d.origin == Origin::Source => {
                let text = d.doc.as_ref().map(Text::read).unwrap_or_default();
                let params: Vec<String> = params.iter().map(|(p, _)| p.text.clone()).collect();
                let mut shown = described(&text, &params, &as_code);
                let response = (a.typed.returns.get(&n.clarity())).is_some_and(Ty::is_response);
                if let (true, Some(set)) = (response, a.exits.get(&n.text)) {
                    shown.extend(errors(set, &text, &entries, r, &as_code));
                }
                out.insert(n.text.clone(), shown.join("\n\n"));
            }
            DeclKind::Const(n, ..) if !matches!(d.origin, Origin::Hidden { .. }) => {
                let text = d.doc.as_ref().map(Text::read).unwrap_or_default();
                let mut shown = described(&text, &[], &as_code);
                if let Some(e) = entries.get(n.text.as_str()) {
                    shown.push(returned(e, &as_code));
                }
                out.insert(n.text.clone(), shown.join("\n\n"));
            }
            DeclKind::Ft(n, Some(cap)) if d.origin == Origin::Source => {
                let crate::ast::ExprKind::Name(c) = &cap.kind else {
                    continue;
                };
                let text = d.doc.as_ref().map(Text::read).unwrap_or_default();
                let mut shown = described(&text, &[], &as_code);
                let constant = r.constants.iter().find(|k| k.name == c.text);
                if let Some(value) = constant.and_then(|k| k.value.as_ref()) {
                    let read = value::read(value, None).ok();
                    let value =
                        read.map_or_else(|| value.clone(), |v| value::lucid(&v, &Ty::Uint, None));
                    shown.push(format!(
                        "Supply cap: {}, {}.",
                        names::code(&c.text),
                        names::code(&value)
                    ));
                }
                out.insert(n.text.clone(), shown.join("\n\n"));
            }
            _ => {}
        }
    }
    out
}
// The errors of a function, as paragraphs: `Errors:` and the list, each error constant or code
// with its value and its text, and the errors that no constant names when the set is open.
fn errors(
    set: &ErrorSet,
    text: &Text,
    entries: &BTreeMap<&str, &ErrorEntry>,
    r: &Reference,
    link: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let rank: BTreeMap<&str, usize> = (r.errors.iter().enumerate())
        .map(|(i, e)| (e.name.as_str(), i))
        .collect();
    let mut names: Vec<&String> = set.constants.keys().chain(set.codes.keys()).collect();
    names.sort_by_key(|c| (rank.get(c.as_str()).copied().unwrap_or(usize::MAX), *c));
    listed_errors(&names, set.complete, text, entries, link)
}
fn listed_errors(
    names: &[&String],
    complete: bool,
    text: &Text,
    entries: &BTreeMap<&str, &ErrorEntry>,
    link: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let mut lines: Vec<String> = (names.iter())
        .map(|c| {
            let entry = entries.get(c.as_str());
            let head = match entry {
                Some(e) => format!("{}, {}", names::code(c), names::code(&e.value.clarity)),
                None => names::code(c),
            };
            let said = (text.errors.get(c.as_str()))
                .filter(|t| !t.trim().is_empty())
                .cloned()
                .or_else(|| {
                    entry
                        .and_then(|e| e.doc.as_ref())
                        .map(|d| d.summary.clone())
                })
                .unwrap_or_default();
            item(&head, &said, link)
        })
        .collect();
    if !complete {
        lines.push(match names.is_empty() {
            true => "- errors that no constant names".to_owned(),
            false => "- and errors that no constant names".to_owned(),
        });
    }
    if lines.is_empty() {
        return vec![];
    }
    vec!["Errors:".to_owned(), lines.join("\n")]
}
// What an error constant is, and the functions that return it: `(err u100)`, returned by
// `deposit`.
fn returned(e: &ErrorEntry, link: &dyn Fn(&str) -> String) -> String {
    let value = match e.code {
        true => format!(
            "{} is {}",
            names::code(&format!("err({})", e.name)),
            names::code(&e.value.clarity)
        ),
        false => names::code(&e.value.clarity),
    };
    let by: Vec<String> = e.returned_by.iter().map(|f| link(f)).collect();
    match by.as_slice() {
        [] => format!("{value}, returned by no public or read-only function."),
        _ => format!("{value}, returned by {}.", by.join(", ")),
    }
}

// ---- Markdown ----

// The reference of each contract, in Markdown, one after the other: a heading per contract,
// per kind of item, per function, trait and type. Each heading has the anchor that GitHub and
// Starlight derive from it; a link of a doc leads to the heading of the item it names, or to
// the section of a constant, an error, a variable, a map or a token; a name that the reference
// does not document is written as code.
pub fn markdown(references: &[Reference], modules: &[ModuleReference]) -> String {
    // Twice: the anchors that the first pass gives the headings are those the links need.
    let mut page = Page::default();
    for (i, r) in references.iter().enumerate() {
        page.contract(i, r);
    }
    let anchors = std::mem::take(&mut page.anchors);
    let mut page = Page {
        links: anchors,
        ..Page::default()
    };
    for (i, r) in references.iter().enumerate() {
        page.contract(i, r);
    }
    for m in modules {
        page.module(m);
    }
    format!("{}\n", page.out.trim_end())
}

#[derive(Default)]
struct Page {
    out: String,
    // The anchors given, and how many headings gave each slug.
    slugs: BTreeMap<String, usize>,
    // By contract, the anchor of each item and section: `fn:deposit`, `errors`, `type:Deposit`.
    anchors: Vec<BTreeMap<String, String>>,
    // Those of the first pass.
    links: Vec<BTreeMap<String, String>>,
    // The contract being written.
    current: usize,
}
// The anchor of a heading, as GitHub derives it (github-slugger): its text in lower case, the
// characters that are neither letters, digits, `-` nor `_` removed, spaces as `-`; a second
// heading of the same anchor gets `-1`, a third `-2`.
fn slug(text: &str, seen: &mut BTreeMap<String, usize>) -> String {
    let base: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect();
    let mut anchor = base.clone();
    while let Some(n) = seen.get(&anchor).copied() {
        seen.insert(anchor.clone(), n + 1);
        anchor = format!("{base}-{}", n + 1);
    }
    seen.insert(anchor.clone(), 0);
    anchor
}
// A cell of a table: one line, its `|` escaped.
fn cell(text: &str) -> String {
    text.split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}
// A name and the one it publishes, when it is another one.
fn published_as(name: &str, clarity: &str) -> String {
    match names::writing(clarity) == name || name == clarity {
        true => names::code(name),
        false => format!("{} ({})", names::code(name), names::code(clarity)),
    }
}
// A type in both languages, or once when they write it alike.
fn both(t: &TypeText) -> String {
    match t.lucid == t.clarity {
        true => names::code(&t.lucid),
        false => format!("{}, {}", names::code(&t.lucid), names::code(&t.clarity)),
    }
}
impl Page {
    fn paragraph(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push_str("\n\n");
    }
    // A heading, of the text `text` (without backticks: its anchor's), and the key it is known
    // by, if links lead to it.
    fn heading(&mut self, level: usize, text: &str, code: bool, key: Option<String>) {
        let anchor = slug(text, &mut self.slugs);
        if let Some(key) = key {
            self.anchors[self.current].insert(key, anchor);
        }
        let shown = if code {
            names::code(text)
        } else {
            text.to_owned()
        };
        self.out
            .push_str(&format!("{} {shown}\n\n", "#".repeat(level)));
    }
    // A link of a doc of the contract `r`: to the item that it names, when documented.
    fn link(&self, r: &Reference, name: &str) -> String {
        let base = name.split('.').next().unwrap_or(name);
        let key = if r.functions.iter().any(|f| f.name == name) {
            Some(format!("fn:{name}"))
        } else if r.errors.iter().any(|e| e.name == name) {
            Some("errors".to_owned())
        } else if r.constants.iter().any(|c| c.name == name) {
            Some("constants".to_owned())
        } else if r.variables.iter().any(|v| v.name == name) {
            Some("variables".to_owned())
        } else if r.maps.iter().any(|m| m.name == name) {
            Some("maps".to_owned())
        } else if r.tokens.iter().any(|t| t.name == name) {
            Some("tokens".to_owned())
        } else if r.traits.iter().any(|t| t.name == base) {
            Some(format!("trait:{base}"))
        } else if r.types.iter().any(|t| t.name == base) {
            Some(format!("type:{base}"))
        } else {
            None
        };
        let anchor = key.and_then(|key| self.links.get(self.current)?.get(&key));
        match anchor {
            Some(anchor) => format!("[{}](#{anchor})", names::code(name)),
            None => names::code(name),
        }
    }
    fn contract(&mut self, i: usize, r: &Reference) {
        self.current = i;
        self.anchors.push(BTreeMap::new());
        let mut head = vec![];
        if let Some(doc) = &r.doc {
            head.extend(described(doc, &[], &|n| self.link(r, n)));
        }
        let mut facts = vec![format!(
            "{} in {}.",
            names::code(&format!("contract {}", r.contract)),
            names::code(&r.file)
        )];
        if let Some(id) = &r.converted_from {
            facts.push(format!("Converted from {}.", names::code(id)));
        }
        if !r.implements.is_empty() {
            let traits: Vec<String> = r.implements.iter().map(|t| names::code(t)).collect();
            facts.push(format!("Implements {}.", traits.join(", ")));
        }
        if r.init {
            facts.push("Runs code at deployment, in `init`.".to_owned());
        }
        head.push(facts.join(" "));
        self.heading(1, &r.name, false, None);
        for p in head {
            self.paragraph(&p);
        }
        for (access, title) in [
            ("public", "Public functions"),
            ("read_only", "Read-only functions"),
        ] {
            let listed: Vec<&Function> =
                r.functions.iter().filter(|f| f.access == access).collect();
            if listed.is_empty() {
                continue;
            }
            self.heading(2, title, false, None);
            for f in listed {
                self.function(r, f);
            }
        }
        self.catalogue(r);
        self.storage(r);
        if !r.traits.is_empty() {
            self.heading(2, "Traits", false, None);
            for t in &r.traits {
                self.heading(3, &t.name, true, Some(format!("trait:{}", t.name)));
                let mut shown = vec![];
                if let Some(doc) = &t.doc {
                    shown.extend(described(doc, &[], &|n| self.link(r, n)));
                }
                if t.clarity != t.name {
                    shown.push(format!("Published as {}.", names::code(&t.clarity)));
                }
                let methods: Vec<String> = (t.methods.iter())
                    .map(|m| {
                        let said = m.doc.as_ref().map_or("", |d| d.summary.as_str());
                        item(&names::code(&m.signature), said, &|n| self.link(r, n))
                    })
                    .collect();
                if !methods.is_empty() {
                    shown.push(methods.join("\n"));
                }
                for p in shown {
                    self.paragraph(&p);
                }
            }
        }
        if !r.types.is_empty() {
            self.heading(2, "Types", false, None);
            for t in &r.types {
                self.heading(3, &t.name, true, Some(format!("type:{}", t.name)));
                let mut shown = vec![];
                if let Some(doc) = &t.doc {
                    shown.extend(described(doc, &[], &|n| self.link(r, n)));
                }
                if let Some(written) = &t.written {
                    shown.push(names::code(&format!("type {} = {written};", t.name)));
                }
                if let Some(from) = &t.from {
                    shown.push(format!("Imported from {}.", names::code(from)));
                }
                let fields: Vec<String> = (t.fields.iter())
                    .map(|f| {
                        let said = f.doc.as_ref().map_or("", |d| d.summary.as_str());
                        let head = names::code(&format!("{}: {}", f.name, f.ty));
                        item(&head, said, &|n| self.link(r, n))
                    })
                    .collect();
                if !fields.is_empty() {
                    shown.push(fields.join("\n"));
                }
                for p in shown {
                    self.paragraph(&p);
                }
            }
        }
    }
    fn function(&mut self, r: &Reference, f: &Function) {
        self.heading(3, &f.name, true, Some(format!("fn:{}", f.name)));
        let args: Vec<String> = (f.args.iter())
            .map(|a| format!("({} {})", a.clarity, a.ty.clarity))
            .collect();
        let mut shown = vec![];
        if let Some(signature) = &f.signature {
            shown.push(names::code(signature));
        }
        let called = std::iter::once(f.clarity.clone()).chain(args);
        let mut clarity = format!(
            "Clarity: {} → {}",
            names::code(&format!("({})", called.collect::<Vec<_>>().join(" "))),
            names::code(&f.result.clarity)
        );
        if f.clarity_block {
            clarity.push_str(", written in a `clarity` block");
        }
        shown.push(clarity);
        if let Some(p) = &f.published {
            shown.push(format!("Published: {}. {}", names::code(&p.ty), p.why));
        }
        let link = |name: &str| self.link(r, name);
        let text = f.doc.clone().unwrap_or_default();
        let params: Vec<String> = f.args.iter().map(|a| a.name.clone()).collect();
        shown.extend(described(&text, &params, &link));
        if let (Some(errors), true) = (&f.errors, types::from_written(&f.result.abi).is_response())
        {
            let entries: BTreeMap<&str, &ErrorEntry> =
                r.errors.iter().map(|e| (e.name.as_str(), e)).collect();
            let names: Vec<&String> = errors.constants.iter().collect();
            shown.extend(listed_errors(
                &names,
                errors.complete,
                &text,
                &entries,
                &link,
            ));
        }
        for p in shown {
            self.paragraph(&p);
        }
    }
    // A file without `contract` (v0.23): its functions, then its constants; a link of a doc
    // comment as code.
    fn module(&mut self, m: &ModuleReference) {
        let name = Path::new(&m.file)
            .file_name()
            .map_or(m.file.clone(), |n| n.to_string_lossy().into_owned());
        self.heading(1, &name, false, None);
        self.paragraph(&format!(
            "A module, {}: a contract that imports one of its functions holds a private copy of \
             it.",
            names::code(&m.file)
        ));
        if !m.functions.is_empty() {
            self.heading(2, "Functions", false, None);
        }
        for f in &m.functions {
            self.heading(3, &f.name, true, None);
            let mut shown = vec![names::code(&f.signature)];
            let text = f.doc.clone().unwrap_or_default();
            let params: Vec<String> = text.params.keys().cloned().collect();
            shown.extend(described(&text, &params, &as_code));
            for p in shown {
                self.paragraph(&p);
            }
        }
        if !m.constants.is_empty() {
            self.heading(2, "Constants", false, None);
            let mut rows = vec![
                "| Constant | Type | Value | Description |".to_owned(),
                "|---|---|---|---|".to_owned(),
            ];
            for c in &m.constants {
                let summary = c
                    .doc
                    .as_ref()
                    .map_or(String::new(), |d| linked(&d.summary, &as_code));
                rows.push(format!(
                    "| {} | {} | {} | {} |",
                    cell(&names::code(&c.name)),
                    cell(&c.ty.as_deref().map_or(String::new(), names::code)),
                    cell(&names::code(&c.value)),
                    cell(&summary)
                ));
            }
            self.paragraph(&rows.join("\n"));
        }
    }
    // The error catalogue: one row per error, by value.
    fn catalogue(&mut self, r: &Reference) {
        if r.errors.is_empty() {
            return;
        }
        self.heading(2, "Errors", false, Some("errors".to_owned()));
        let mut rows = vec![
            "| Error | Value | Meaning | Returned by |".to_owned(),
            "|---|---|---|---|".to_owned(),
        ];
        for e in &r.errors {
            let mut name = published_as(&e.name, &e.clarity);
            if e.code {
                name.push_str(&format!(
                    ", returned as {}",
                    names::code(&format!("err({})", e.name))
                ));
            }
            if let Some(from) = &e.from {
                name.push_str(&format!(", from {}", names::code(from)));
            }
            if let Some(by) = &e.copied_with {
                name.push_str(&format!(", copied with {}", names::code(by)));
            }
            let mut value = names::code(&e.value.clarity);
            if let Some(lucid) = &e.value.lucid {
                value.push_str(&format!(", {}", names::code(lucid)));
            }
            let meaning = e.doc.as_ref().map_or(String::new(), |d| {
                cell(&linked(&d.summary, &|n| self.link(r, n)))
            });
            let by: Vec<String> = e.returned_by.iter().map(|f| self.link(r, f)).collect();
            let by = if by.is_empty() {
                "none".to_owned()
            } else {
                by.join(", ")
            };
            rows.push(format!("| {} | {value} | {meaning} | {by} |", cell(&name)));
        }
        self.paragraph(&rows.join("\n"));
        // Two errors of the same value cannot be told apart by a caller.
        let mut same: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for e in &r.errors {
            same.entry(&e.value.clarity)
                .or_default()
                .push(names::code(&e.name));
        }
        for (value, named) in same.iter().filter(|(_, n)| n.len() > 1) {
            let last = named.len() - 1;
            self.paragraph(&format!(
                "{} and {} have the same value, {}.",
                named[..last].join(", "),
                named[last],
                names::code(value)
            ));
        }
        self.paragraph(
            "The errors of native operations, such as the codes of `stx.transfer`, and of other \
             contracts are not constants of this contract.",
        );
    }
    // The constants, the variables, the maps and the tokens, a table each.
    fn storage(&mut self, r: &Reference) {
        let summary = |page: &Page, doc: &Option<Text>| {
            doc.as_ref().map_or(String::new(), |d| {
                cell(&linked(&d.summary, &|n| page.link(r, n)))
            })
        };
        let origin = |from: &Option<String>, copied: &Option<String>| match (from, copied) {
            (Some(from), _) => format!(", from {}", names::code(from)),
            (_, Some(by)) => format!(", copied with {}", names::code(by)),
            _ => String::new(),
        };
        let mut tables: Vec<(&str, &str, Vec<String>)> = vec![];
        if !r.constants.is_empty() {
            let mut rows = vec![
                "| Constant | Type | Value | Description |".to_owned(),
                "|---|---|---|---|".to_owned(),
            ];
            for c in &r.constants {
                let name = published_as(&c.name, &c.clarity) + &origin(&c.from, &c.copied_with);
                let value = c.value.as_deref().map_or(String::new(), names::code);
                rows.push(format!(
                    "| {} | {} | {} | {} |",
                    cell(&name),
                    cell(&both(&c.ty)),
                    cell(&value),
                    summary(self, &c.doc)
                ));
            }
            tables.push(("Constants", "constants", rows));
        }
        if !r.variables.is_empty() {
            let mut rows = vec![
                "| Variable | Type | Description |".to_owned(),
                "|---|---|---|".to_owned(),
            ];
            for v in &r.variables {
                rows.push(format!(
                    "| {} | {} | {} |",
                    cell(&published_as(&v.name, &v.clarity)),
                    cell(&both(&v.ty)),
                    summary(self, &v.doc)
                ));
            }
            tables.push(("State variables", "variables", rows));
        }
        if !r.maps.is_empty() {
            let mut rows = vec![
                "| Map | Key | Value | Description |".to_owned(),
                "|---|---|---|---|".to_owned(),
            ];
            for m in &r.maps {
                rows.push(format!(
                    "| {} | {} | {} | {} |",
                    cell(&published_as(&m.name, &m.clarity)),
                    cell(&both(&m.key)),
                    cell(&both(&m.value)),
                    summary(self, &m.doc)
                ));
            }
            tables.push(("Maps", "maps", rows));
        }
        if !r.tokens.is_empty() {
            let mut rows = vec![
                "| Token | Kind | Description |".to_owned(),
                "|---|---|---|".to_owned(),
            ];
            for t in &r.tokens {
                let kind = match (&t.supply, &t.asset) {
                    (Some(cap), _) => format!("fungible, supply at most {}", names::code(cap)),
                    (None, Some(asset)) => format!("non-fungible, each asset {}", both(asset)),
                    (None, None) => "fungible".to_owned(),
                };
                rows.push(format!(
                    "| {} | {} | {} |",
                    cell(&published_as(&t.name, &t.clarity)),
                    cell(&kind),
                    summary(self, &t.doc)
                ));
            }
            tables.push(("Tokens", "tokens", rows));
        }
        for (title, key, rows) in tables {
            self.heading(2, title, false, Some(key.to_owned()));
            self.paragraph(&rows.join("\n"));
        }
    }
}

// ---- The type published ----

// How the type that a function publishes, `found`, differs from the one it declares (v0.17, step
// 17c; index.rs, the hover, and the reference): the type published, as Lucid writes it, and why, from the parts that differ; `None` when
// both publish the same type, or when what the checker leaves to Clarinet may make them so. The
// type published is the one of the interface that the checker infers (`Typed::interface`), which
// `tests/oracle.mjs` compares with Clarinet's.
pub fn published_type(declared: &Ty, found: &Ty) -> Option<(String, String)> {
    let mut why = vec![];
    if !differs(declared, found, &mut vec![], false, &mut why) {
        return None;
    }
    let why = format!("Clarity infers it from the body: {}.", why.join("; "));
    Some((written(found), why))
}
// Whether a part of the type published, `found`, is sure to differ from the one declared, each
// reason added to `why`. `part` is where it stands, from the outside in, each step the text around
// it: `ok(` and `)`; `bounded` is set inside a type that the checker only bounds, whose lengths are
// upper bounds and whose sides may be undetermined.
fn differs(
    declared: &Ty,
    found: &Ty,
    part: &mut Vec<(String, &'static str)>,
    bounded: bool,
    why: &mut Vec<String>,
) -> bool {
    use Ty::*;
    // The part as a value that holds it: `ok(some(…))`, `[err(…)]`, `{ a: … }`.
    let held = |part: &[(String, &str)]| {
        let mut out: String = part.iter().map(|(open, _)| open.as_str()).collect();
        out.push('…');
        out.extend(part.iter().rev().map(|(_, close)| *close));
        format!("`{out}`")
    };
    let within = |part: &[(String, &str)]| match part {
        [] => String::new(),
        _ => format!(" in {}", held(part)),
    };
    let at_most = if bounded { "at most " } else { "" };
    let mut nested = |open: String, close, d: &Ty, f: &Ty, why: &mut Vec<String>| {
        part.push((open, close));
        let differ = differs(d, f, part, bounded, why);
        part.pop();
        differ
    };
    match (declared, found) {
        (Unknown | No | Sub(_), _) | (_, Unknown) => false,
        (_, Sub(bound)) => differs(declared, bound, part, true, why),
        (_, No) if bounded => false,
        (_, No) => {
            why.push(match part.as_slice() {
                [] => "the result never constructed".to_owned(),
                _ => format!("{} never constructed", held(part)),
            });
            true
        }
        (Int, Int) | (Uint, Uint) | (Bool, Bool) => false,
        (Buff(m), Buff(n)) | (Ascii(m), Ascii(n)) | (Utf8(m), Utf8(n)) => {
            if n < m {
                why.push(format!(
                    "a bound narrower than declared{}, {at_most}{found} for {declared}",
                    within(part)
                ));
            }
            n < m || (n != m && !bounded)
        }
        (List(item, m), List(found_item, n)) => {
            if matches!(**found_item, No) && !bounded {
                why.push(format!("the list always empty{}", within(part)));
                return true;
            }
            let items = nested("[".to_owned(), "]", item, found_item, why);
            if n < m {
                why.push(format!(
                    "a bound narrower than declared{}, {at_most}{} for {declared}",
                    within(part),
                    written(found)
                ));
            }
            items || n < m || (n != m && !bounded)
        }
        (Optional(d), Optional(f)) => nested("some(".to_owned(), ")", d, f, why),
        (Response(dok, derr), Response(fok, ferr)) => {
            let ok = nested("ok(".to_owned(), ")", dok, fok, why);
            let err = nested("err(".to_owned(), ")", derr, ferr, why);
            ok || err
        }
        (Tuple(dfields), Tuple(ffields))
            if dfields.len() == ffields.len()
                && dfields
                    .iter()
                    .zip(ffields.iter())
                    .all(|(a, b)| a.name == b.name) =>
        {
            let mut differ = false;
            for (d, f) in dfields.iter().zip(ffields.iter()) {
                let open = format!("{{ {}: ", d.shown);
                differ |= nested(open, " }", &d.ty, &f.ty, why);
            }
            differ
        }
        // Another type: what the interface writes tells, a contract literal being a principal.
        _ if bounded => false,
        _ => {
            let differ = crate::types::interface(declared) != crate::types::interface(found);
            if differ {
                why.push(format!(
                    "{}{} where {declared} is declared",
                    written(found),
                    within(part)
                ));
            }
            differ
        }
    }
}
// A type as an editor shows it inside the text: as Lucid writes it (`_` undetermined, `…` left to
// Clarinet), a part that the checker only bounds written `≤` its bound.
pub fn written(ty: &Ty) -> String {
    match ty {
        Ty::Sub(bound) => format!("≤{bound}"),
        Ty::List(item, n) => format!("List<{}, {n}>", written(item)),
        Ty::Optional(inner) => format!("{}?", written(inner)),
        Ty::Response(ok, err) => format!("Result<{}, {}>", written(ok), written(err)),
        Ty::Tuple(fields) => {
            let fields: Vec<String> = fields
                .iter()
                .map(|f| format!("{}: {}", f.shown, written(&f.ty)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        other => other.to_string(),
    }
}

// ---- JSON ----

// The references as one JSON object, `{"schema":1,"type":"doc",…}`, on one line.
pub fn json(references: &[Reference], modules: &[ModuleReference]) -> String {
    #[derive(Serialize)]
    struct Document<'a> {
        schema: u32,
        #[serde(rename = "type")]
        kind: &'static str,
        compiler: &'static str,
        contracts: &'a [Reference],
        modules: &'a [ModuleReference],
    }
    let document = Document {
        schema: 1,
        kind: "doc",
        compiler: env!("CARGO_PKG_VERSION"),
        contracts: references,
        modules,
    };
    serde_json::to_string(&document).expect("a reference is serialisable")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Stage;
    use crate::modules::Modules;

    // The reference of the first file of `files`, a contract, the others files it imports, read
    // from the texts given; with its analysis, for the hover.
    fn reference(files: &[(&str, &str)]) -> Reference {
        let (analysed, root) = analysed(files);
        Reference::of(&analysed, &root)
    }
    fn analysed(files: &[(&str, &str)]) -> (Analysed, std::path::PathBuf) {
        let root = std::path::absolute("lucid-reference-test").unwrap();
        let mut modules = Modules::default();
        for (name, text) in files {
            modules.sources.open(&root.join(name), *text);
        }
        let path = root.join(files[0].0);
        let parsed = crate::Parsed::load(path, None, &mut modules, Stage::Cli).unwrap();
        let mut analysed =
            crate::analysis::analyse(vec![parsed], &[], &[], 7, None, &modules.sources)
                .unwrap_or_else(|e| panic!("{:?}", e.0));
        assert!(analysed[0].errors.is_empty(), "{:?}", analysed[0].errors);
        (analysed.remove(0), root)
    }

    // An imported error constant that names a constant copied with it (`ERR_X = ERR_BASE`, only
    // `ERR_X` imported) is an error constant: the chain goes through the copy. `@error ERR_X` is
    // no warning, and the function returns it.
    #[test]
    fn an_error_constant_named_through_a_copy() {
        let errors = "const ERR_BASE = err(1u);\nconst ERR_X = ERR_BASE;\n";
        let contract = "import { ERR_X } from \"./Errors.luc\";\ncontract E {\n    /// @error ERR_X\n    \
                        public fn f(n: uint): Result<bool, uint> {\n        require(n > 0, ERR_X);\n        \
                        return ok(true);\n    }\n}\n";
        let (a, root) = analysed(&[("E.luc", contract), ("Errors.luc", errors)]);
        let warnings: Vec<&str> = a.warnings.iter().map(|w| w.message.as_str()).collect();
        assert!(warnings.is_empty(), "{warnings:?}");
        let r = Reference::of(&a, &root);
        let f = r.functions[0].errors.as_ref().unwrap();
        assert_eq!(
            (f.constants.as_slice(), f.complete),
            (&["ERR_X".to_owned()][..], true)
        );
        let rows: Vec<(&str, Vec<&str>)> = (r.errors.iter())
            .map(|e| {
                (
                    e.name.as_str(),
                    e.returned_by.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(rows, [("ERR_BASE", vec![]), ("ERR_X", vec!["f"])]);
    }

    const ERRORS: &str = "const BASE = 400u;\n/// A shared error.\nconst ERR_SHARED = err(BASE);\n";
    const VAULT: &str = r#"// Imported from SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.vault.
import { ERR_SHARED } from "./Errors.luc";

/// A vault.
///
/// It holds STX.
contract Vault {
    /// The amount is zero.
    const ERR_ZERO = err(100u);
    const ERR_SAME = ERR_ZERO;
    /// Never returned.
    const ERR_UNUSED = err(300u);
    const ERR_LATE = err(5u);
    const CODE = 200;
    const LIMIT: uint = 10;

    /// A position.
    struct Position {
        /// The amount held.
        amount: uint,
    }

    state paused: bool = false;
    map positions: Map<principal, Position>;

    clarity {
        (define-read-only (raw-total) (ok u7))
    }

    private fn check(amount: uint): Result<bool, uint> {
        require(amount > 0, ERR_ZERO);
        return ok(true);
    }

    /// Deposits [amount] into a [Position]; see [check] and [positions].
    ///
    /// @param amount The amount,
    /// more than zero.
    /// @error ERR_ZERO Zero.
    /// @error ERR_SHARED
    /// @error CODE
    public fn deposit(amount: uint): Result<bool, uint> {
        check(amount)?;
        require(!paused, ERR_SHARED);
        require(amount < LIMIT, err(CODE));
        positions[tx.sender] = { amount: amount };
        return ok(true);
    }

    public fn rebuilt(r: Result<uint, uint>): Result<uint, uint> {
        require(!paused, ERR_SAME);
        return match r { ok(v) => ok(v), err(e) => err(e) };
    }

    readonly fn position(who: principal): Result<Position, uint> {
        let found = positions[who] ?? return ERR_LATE;
        return ok(found);
    }

    readonly fn name(): Result<Ascii<32>, uint> {
        return ok("vault");
    }
}
"#;
    fn vault() -> Reference {
        reference(&[("Vault.luc", VAULT), ("Errors.luc", ERRORS)])
    }

    // The functions, from the interface: those of Lucid with their signatures, their docs and
    // their errors, the published type and why; a function of a `clarity` block by its Clarity
    // name, without a signature nor errors.
    #[test]
    fn the_functions_are_those_of_the_interface() {
        let r = vault();
        assert_eq!(r.name, "vault");
        assert_eq!(r.contract, "Vault");
        assert_eq!(r.file, "Vault.luc");
        assert_eq!(
            r.converted_from.as_deref(),
            Some("SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.vault")
        );
        let doc = r.doc.as_ref().unwrap();
        assert_eq!(
            (doc.summary.as_str(), doc.details.as_deref()),
            ("A vault.", Some("It holds STX."))
        );
        let names: Vec<(&str, &str, bool)> = (r.functions.iter())
            .map(|f| (f.name.as_str(), f.access.as_str(), f.clarity_block))
            .collect();
        assert_eq!(
            names,
            [
                ("raw_total", "read_only", true),
                ("deposit", "public", false),
                ("rebuilt", "public", false),
                ("position", "read_only", false),
                ("name", "read_only", false),
            ]
        );
        let raw = &r.functions[0];
        assert_eq!(
            (
                raw.clarity.as_str(),
                raw.signature.as_ref(),
                raw.errors.is_none()
            ),
            ("raw-total", None, true)
        );
        let deposit = &r.functions[1];
        assert_eq!(
            deposit.signature.as_deref(),
            Some("public fn deposit(amount: uint): Result<bool, uint>")
        );
        let doc = deposit.doc.as_ref().unwrap();
        assert_eq!(doc.params["amount"], "The amount,\nmore than zero.");
        assert_eq!(
            (
                doc.errors["ERR_ZERO"].as_str(),
                doc.errors["ERR_SHARED"].as_str()
            ),
            ("Zero.", "")
        );
        // Its errors: through `check`, imported, and a code; in the order of the catalogue.
        let errors = deposit.errors.as_ref().unwrap();
        assert_eq!(errors.constants, ["ERR_ZERO", "CODE", "ERR_SHARED"]);
        assert!(errors.complete);
        let rebuilt = r.functions[2].errors.as_ref().unwrap();
        assert_eq!(
            (rebuilt.constants.as_slice(), rebuilt.complete),
            (&["ERR_SAME".to_owned()][..], false)
        );
        let name = &r.functions[4];
        let published = name.published.as_ref().unwrap();
        assert_eq!(published.ty, "Result<Ascii<5>, _>");
        assert!(published
            .why
            .starts_with("Clarity infers it from the body: "));
    }

    // The catalogue, by value: the error constants of the Clarity, a chained one, an imported
    // one whose value names a constant copied with it, the codes that a function returns; each
    // with the functions that return it.
    #[test]
    fn the_catalogue_lists_the_errors_by_value() {
        let r = vault();
        type Row<'a> = (&'a str, &'a str, Option<&'a str>, bool, Vec<&'a str>);
        let rows: Vec<Row> = (r.errors.iter())
            .map(|e| {
                let by = e.returned_by.iter().map(String::as_str).collect();
                (
                    e.name.as_str(),
                    e.value.clarity.as_str(),
                    e.value.lucid.as_deref(),
                    e.code,
                    by,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "ERR_LATE",
                    "(err u5)",
                    Some("err(5)"),
                    false,
                    vec!["position"]
                ),
                (
                    "ERR_SAME",
                    "(err u100)",
                    Some("err(100)"),
                    false,
                    vec!["rebuilt"]
                ),
                (
                    "ERR_ZERO",
                    "(err u100)",
                    Some("err(100)"),
                    false,
                    vec!["deposit"]
                ),
                (
                    "CODE",
                    "(err u200)",
                    Some("err(200)"),
                    true,
                    vec!["deposit"]
                ),
                ("ERR_UNUSED", "(err u300)", Some("err(300)"), false, vec![]),
                (
                    "ERR_SHARED",
                    "(err u400)",
                    Some("err(400)"),
                    false,
                    vec!["deposit"]
                ),
            ]
        );
        let shared = &r.errors[5];
        assert_eq!(shared.from.as_deref(), Some("./Errors.luc"));
        assert_eq!(shared.doc.as_ref().unwrap().summary, "A shared error.");
        // The constant copied with the imported one, and those that are no error.
        let constants: Vec<(&str, Option<&str>, Option<&str>)> = (r.constants.iter())
            .map(|c| {
                (
                    c.name.as_str(),
                    c.value.as_deref(),
                    c.copied_with.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            constants,
            [
                ("BASE", Some("u400"), Some("ERR_SHARED")),
                ("LIMIT", Some("u10"), None)
            ]
        );
        assert_eq!(r.maps[0].value.lucid, "Position");
        assert_eq!(r.maps[0].value.clarity, "{ amount: uint }");
        // The struct that a signature and a map name.
        let types: Vec<(&str, &str)> = (r.types.iter())
            .map(|t| (t.name.as_str(), t.kind))
            .collect();
        assert_eq!(types, [("Position", "struct")]);
        assert_eq!(
            r.types[0].fields[0].doc.as_ref().unwrap().summary,
            "The amount held."
        );
    }

    // The Markdown: a heading per function, trait and type, a table per catalogue; a link leads
    // to the heading of what it names, or to its section; a name that the reference does not
    // document is code.
    #[test]
    fn the_markdown_links_the_names_it_documents() {
        let page = markdown(&[vault()], &[]);
        let section = |from: &str, to: &str| {
            let start = page.find(from).unwrap_or_else(|| panic!("{from}\n{page}"));
            let end = page[start..].find(to).map_or(page.len(), |i| start + i);
            page[start..end].to_owned()
        };
        assert!(page.starts_with(
            "# vault\n\nA vault.\n\nIt holds STX.\n\n`contract Vault` in `Vault.luc`. Converted \
             from `SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.vault`.\n\n## Public functions\n\n"
        ));
        assert_eq!(
            section("### `deposit`", "### `rebuilt`"),
            "### `deposit`\n\n`public fn deposit(amount: uint): Result<bool, uint>`\n\n\
             Clarity: `(deposit (amount uint))` → `(response bool uint)`\n\n\
             Deposits `amount` into a [`Position`](#position-1); see `check` and \
             [`positions`](#maps).\n\nParameters:\n\n- `amount`: The amount,\n  more than zero.\n\n\
             Errors:\n\n- `ERR_ZERO`, `(err u100)`: Zero.\n- `CODE`, `(err u200)`\n\
             - `ERR_SHARED`, `(err u400)`: A shared error.\n\n"
        );
        assert!(section("### `rebuilt`", "\n## ").ends_with(
            "Errors:\n\n- `ERR_SAME`, `(err u100)`\n- and errors that no constant names\n"
        ));
        assert!(page.contains(
            "### `raw_total`\n\nClarity: `(raw-total)` → `…`, written in a `clarity` block\n\n"
        ));
        assert!(page.contains(
            "| `CODE`, returned as `err(CODE)` | `(err u200)`, `err(200)` |  | \
             [`deposit`](#deposit) |\n| `ERR_UNUSED` | `(err u300)`, `err(300)` | Never returned. \
             | none |\n| `ERR_SHARED`, from `./Errors.luc` |"
        ));
        assert!(page.contains("`ERR_SAME` and `ERR_ZERO` have the same value, `(err u100)`.\n\n"));
        assert!(page.contains("| `BASE`, copied with `ERR_SHARED` | `uint` | `u400` |  |\n"));
        assert!(page.ends_with(
            "## Types\n\n### `Position`\n\nA position.\n\n- `amount: uint`: The amount held.\n"
        ));
    }

    // The reference of a file without `contract` (v0.23, step 23i): each function with its
    // signature as declared and its doc, each constant with its type, written or checked.
    #[test]
    fn a_module_lists_its_functions_and_its_constants() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Math.luc");
        let text = "struct Pair { a: uint, b: uint }\n/// The basis points in one.\nconst BPS = \
                    10_000u;\nconst ZERO: uint = 0u;\n\n/// The first of `p`, scaled.\n/// @param p \
                    The pair.\nfn scaled(p: Pair): uint {\n    return p.a * BPS;\n}\n";
        std::fs::write(&path, text).unwrap();
        let mut modules = Modules::default();
        modules.library(&path).unwrap();
        let module = crate::parser::Parser::parse_all(text).unwrap();
        let m = ModuleReference::of(&module, Path::new("lib/Math.luc"), modules.libraries.last());
        assert_eq!(m.functions[0].signature, "fn scaled(p: Pair): uint");
        let doc = m.functions[0].doc.as_ref().unwrap();
        assert_eq!(
            (doc.summary.as_str(), &doc.params["p"][..]),
            ("The first of `p`, scaled.", "The pair.")
        );
        let constants: Vec<(&str, Option<&str>, &str)> = (m.constants.iter())
            .map(|c| (c.name.as_str(), c.ty.as_deref(), c.value.as_str()))
            .collect();
        assert_eq!(
            constants,
            [
                ("BPS", Some("uint"), "10_000u"),
                ("ZERO", Some("uint"), "0u")
            ]
        );
        let page = markdown(&[], std::slice::from_ref(&m));
        assert!(
            page.starts_with("# Math.luc\n\nA module, `lib/Math.luc`: ")
                && page.contains("### `scaled`\n\n`fn scaled(p: Pair): uint`\n\nThe first of `p`, scaled.\n\nParameters:\n\n- `p`: The pair.\n")
                && page.contains("| `BPS` | `uint` | `10_000u` | The basis points in one. |"),
            "{page}"
        );
        let json: Json = serde_json::from_str(&json(&[], &[m])).unwrap();
        assert_eq!(json["contracts"], serde_json::json!([]));
        assert_eq!(
            json["modules"][0]["constants"][1],
            serde_json::json!({"name": "ZERO", "type": "uint", "value": "0u", "doc": null})
        );
    }

    // The JSON: one object, the fields of each item in their order.
    #[test]
    fn the_json_is_one_object() {
        let json: Json = serde_json::from_str(&json(&[vault()], &[])).unwrap();
        assert_eq!(
            (&json["schema"], &json["type"], &json["compiler"]),
            (
                &Json::from(1),
                &Json::from("doc"),
                &Json::from(env!("CARGO_PKG_VERSION"))
            )
        );
        let contract = &json["contracts"][0];
        let keys: Vec<&String> = contract.as_object().unwrap().keys().collect();
        assert_eq!(keys.len(), 15);
        assert_eq!(
            contract["functions"][1]["args"][0],
            serde_json::json!({"name": "amount", "clarity": "amount",
                "type": {"abi": "uint128", "lucid": "uint", "clarity": "uint"}})
        );
        assert_eq!(
            contract["functions"][1]["errors"],
            serde_json::json!({"constants": ["ERR_ZERO", "CODE", "ERR_SHARED"], "complete": true})
        );
        assert_eq!(
            contract["errors"][3],
            serde_json::json!({"name": "CODE", "clarity": "CODE",
                "value": {"lucid": "err(200)", "clarity": "(err u200)"}, "code": true, "doc": null,
                "from": null, "copied_with": null, "returned_by": ["deposit"]})
        );
    }

    // The hover: a function, its doc read, its parameters and its errors with their values, a
    // private one included; an error constant, its value and the functions that return it.
    #[test]
    fn the_hover_shows_the_errors_and_the_values() {
        let r = vault();
        assert_eq!(
            r.hover("deposit"),
            Some(
                "Deposits `amount` into a `Position`; see `check` and `positions`.\n\n\
                 Parameters:\n\n- `amount`: The amount,\n  more than zero.\n\nErrors:\n\n\
                 - `ERR_ZERO`, `(err u100)`: Zero.\n- `CODE`, `(err u200)`\n\
                 - `ERR_SHARED`, `(err u400)`: A shared error."
            )
        );
        assert_eq!(
            r.hover("check"),
            Some("Errors:\n\n- `ERR_ZERO`, `(err u100)`: The amount is zero.")
        );
        assert_eq!(
            r.hover("ERR_ZERO"),
            Some("The amount is zero.\n\n`(err u100)`, returned by `deposit`.")
        );
        assert_eq!(
            r.hover("ERR_UNUSED"),
            Some("Never returned.\n\n`(err u300)`, returned by no public or read-only function.")
        );
        assert_eq!(
            r.hover("CODE"),
            Some("`err(CODE)` is `(err u200)`, returned by `deposit`.")
        );
        assert_eq!(r.hover("LIMIT"), Some(""));
        assert_eq!(r.hover("name"), Some(""));
        assert_eq!(r.hover("paused"), None);
    }
}
