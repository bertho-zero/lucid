// Completion (v0.14, step 14b-8): what the language server proposes at a position of a source.
// The text before the cursor says what is asked, read as it is typed, whether it parses or not:
// a member after `receiver.`, or a name, at the top of a file, among the declarations of a
// contract, or in a function. The members come from the compiler's own tables: the roots and
// their members (lower.rs), the methods of a value by its type, the fields of a tuple, the
// methods of a map or a token, the functions of a contract; the names from the index of the last
// analysis (index.rs); the keywords from the words of the language (names.rs).
use crate::ast::ROOTS;
use crate::index::Deployed;
use crate::lower;
use crate::types::Ty;

// What the text before the cursor asks for.
#[derive(Debug, PartialEq)]
pub enum Context {
    // A member of what stands before the `.`.
    Member(Receiver),
    // A name, at that place.
    Name(Place),
    // A name between the braces of `import { … } from "./x.luc"` (v0.23, step 23i): what the
    // module of that path, as written, declares.
    Import(String),
    // Nothing: the cursor is in a comment or a string.
    Nothing,
}
#[derive(Debug, PartialEq)]
pub enum Receiver {
    // `tx.`, `stx.`, `block.`…
    Root(String),
    // `block.info(height).`: the properties of the family.
    Family(String),
    // `.coin.`, `'SP….coin.`.
    Contract(Deployed),
    // `name.` or `name.field.field.`: a binding, a definition, an imported contract; or
    // `function(…).field.`: the result of a function of the contract.
    Chain(Vec<(String, bool)>),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    // Outside any brace: the imports, `contract`, the declarations of a module.
    File,
    // In the braces of `contract`: its declarations.
    Contract,
    // Deeper: a function, an initial value, a tuple.
    Body,
}

// What is proposed, as the protocol shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Keyword,
    Module,
    Function,
    Method,
    Field,
    Property,
    Variable,
    Constant,
    Struct,
}
impl Kind {
    // Its name, as the playground gives it (playground.rs, `complete`).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Keyword => "keyword",
            Kind::Module => "module",
            Kind::Function => "function",
            Kind::Method => "method",
            Kind::Field => "field",
            Kind::Property => "property",
            Kind::Variable => "variable",
            Kind::Constant => "constant",
            Kind::Struct => "struct",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Item {
    pub label: String,
    pub kind: Kind,
    pub detail: Option<String>,
}
impl Item {
    fn new(label: impl Into<String>, kind: Kind, detail: Option<String>) -> Self {
        Self {
            label: label.into(),
            kind,
            detail,
        }
    }
}

// The words that start a statement or stand for a value in a function.
const BODY: &[&str] = &[
    "let", "return", "require", "if", "else", "match", "true", "false", "none", "some", "ok",
    "err", "clarity",
];
// The words that start a declaration of a contract.
const CONTRACT: &[&str] = &[
    "public", "readonly", "private", "fn", "const", "state", "map", "token", "struct", "type",
    "trait", "clarity",
];
// The words that start a file or a declaration of a module.
const FILE: &[&str] = &["import", "contract", "const", "struct", "type"];

fn identifier(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

// Where the word at `offset` starts, and what the text before it asks for. `library`: the file
// has no `contract`, its braces hold no function.
pub fn context(text: &str, offset: usize, library: bool) -> (usize, Context) {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let start = text[..offset]
        .char_indices()
        .rev()
        .take_while(|(_, c)| identifier(*c))
        .last()
        .map_or(offset, |(i, _)| i);
    let Some(depth) = depth(&text[..start]) else {
        return (start, Context::Nothing);
    };
    if let Some(written) = import(text, start) {
        return match written {
            Some(written) => (start, Context::Import(written)),
            None => (start, Context::Nothing),
        };
    }
    if text[..start].ends_with('.') {
        return match receiver(text, start - 1) {
            Some(r) => (start, Context::Member(r)),
            None => (start, Context::Nothing),
        };
    }
    let place = match (depth, library) {
        (0, _) => Place::File,
        (1, false) => Place::Contract,
        _ => Place::Body,
    };
    (start, Context::Name(place))
}

// Whether `at` stands between the braces of an import, and then the path of the file that it
// imports, `"./x.luc"` as written; `None` for an import of a contract, or one not written yet.
fn import(text: &str, at: usize) -> Option<Option<String>> {
    let before = &text[..at];
    let open = before.rfind('{')?;
    if before[open..].contains('}') {
        return None;
    }
    let head = before[..open].trim_end();
    let word = head.strip_suffix("import")?;
    if word.ends_with(identifier) {
        return None;
    }
    let after = &text[at..];
    let written = after
        .find(['}', '{', ';'])
        .filter(|&close| after[close..].starts_with('}'))
        .and_then(|close| after[close + 1..].trim_start().strip_prefix("from"))
        .and_then(|rest| rest.trim_start().strip_prefix('"'))
        .and_then(|quoted| Some(quoted[..quoted.find('"')?].to_owned()));
    Some(written)
}

// The depth of the braces at the end of `text`, outside its comments and strings; `None` when it
// ends in a comment or a string.
fn depth(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut i, mut depth) = (0, 0usize);
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => i += text[i..].find('\n')?,
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let mut nested = 0;
                loop {
                    if bytes[i..].starts_with(b"/*") {
                        nested += 1;
                        i += 2;
                    } else if bytes[i..].starts_with(b"*/") {
                        nested -= 1;
                        i += 2;
                        if nested == 0 {
                            break;
                        }
                    } else if i >= bytes.len() {
                        return None;
                    } else {
                        i += 1;
                    }
                }
                continue;
            }
            b'"' => {
                i += 1;
                loop {
                    match bytes.get(i) {
                        None => return None,
                        Some(b'\\') => i += 2,
                        Some(b'"') => break,
                        Some(_) => i += 1,
                    }
                }
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    Some(depth)
}

// The call whose arguments the text before `offset` is writing (v0.15, signature help): the
// offset of its `(`, the one closest to `offset` that a name precedes, and the number of commas
// between it and `offset` at its depth, the index of the argument being written. `None` in a
// comment or a string, or outside any call.
pub fn call(text: &str, offset: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let end = offset.min(bytes.len());
    // The brackets open at `offset`, each with its offset and the commas written at its depth.
    let mut open: Vec<(u8, usize, usize)> = vec![];
    let mut i = 0;
    while i < end {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => i += text[i..end].find('\n')?,
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let mut nested = 0;
                loop {
                    if i >= end {
                        return None;
                    } else if bytes[i..].starts_with(b"/*") {
                        nested += 1;
                        i += 2;
                    } else if bytes[i..].starts_with(b"*/") {
                        nested -= 1;
                        i += 2;
                        if nested == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
                continue;
            }
            b'"' => {
                i += 1;
                loop {
                    match bytes.get(i) {
                        _ if i >= end => return None,
                        Some(b'\\') => i += 2,
                        Some(b'"') => break,
                        _ => i += 1,
                    }
                }
            }
            c @ (b'(' | b'[' | b'{') => open.push((c, i, 0)),
            b')' | b']' | b'}' => {
                open.pop();
            }
            b',' => {
                if let Some(last) = open.last_mut() {
                    last.2 += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    open.iter().rev().find_map(|&(c, at, commas)| {
        let named = text[..at].ends_with(|c: char| identifier(c));
        (c == b'(' && named).then_some((at, commas))
    })
}

// What stands before the `.` at `dot`.
fn receiver(text: &str, dot: usize) -> Option<Receiver> {
    // Names separated by dots, back from the `.`, each perhaps called (`f(x).`); a contract name
    // may hold hyphens.
    let mut segments: Vec<(String, bool)> = vec![];
    let mut at = dot;
    loop {
        let called = text[..at].ends_with(')');
        if called {
            at = opening(&text[..at])?;
        }
        let start = text[..at]
            .char_indices()
            .rev()
            .take_while(|(_, c)| identifier(*c) || *c == '-')
            .last()
            .map_or(at, |(i, _)| i);
        if start == at {
            if called || segments.is_empty() {
                return None;
            }
            break;
        }
        segments.push((text[start..at].to_owned(), called));
        at = start;
        if !text[..at].ends_with('.') {
            break;
        }
        at -= 1;
        if !text[..at].ends_with(|c: char| identifier(c) || c == '-' || c == ')') {
            // `.coin.`: the `.` of a contract literal.
            return match segments.as_slice() {
                [(name, false)] => Some(Receiver::Contract(Deployed {
                    address: None,
                    name: name.clone(),
                })),
                _ => None,
            };
        }
    }
    segments.reverse();
    let names: Vec<&str> = segments.iter().map(|s| s.0.as_str()).collect();
    if text[..at].ends_with('\'') {
        return match segments.as_slice() {
            [(address, false), (name, false)] => Some(Receiver::Contract(Deployed {
                address: Some(address.clone()),
                name: name.clone(),
            })),
            _ => None,
        };
    }
    match (names.as_slice(), segments.as_slice()) {
        ([root], [(_, false)]) if ROOTS.contains(root) => Some(Receiver::Root(root.to_string())),
        // `block.info(height).`: a family of blocks.
        (["block", family], [(_, false), (_, true)]) => lower::BLOCK_FAMILIES
            .iter()
            .any(|row| row.0 == *family)
            .then(|| Receiver::Family(family.to_string())),
        // A method called in the chain: its result is not known here; but a function of a
        // contract, `pox_5.get_pox_info().` (v0.15), whose result the server reads.
        (_, [first, rest @ ..]) if rest.iter().skip(usize::from(!first.1)).any(|s| s.1) => None,
        _ => Some(Receiver::Chain(segments)),
    }
}
// The `(` that opens the call whose `)` ends `text`.
fn opening(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in text.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}
// The members of a root: its values, its functions with their parameters, the families of
// `block`.
pub fn root_members(root: &str) -> Vec<Item> {
    let mut out: Vec<Item> = lower::CONTEXT
        .iter()
        .filter(|row| row.0 == root)
        .map(|row| Item::new(row.1, Kind::Property, Some(format!("{root}.{}", row.1))))
        .collect();
    out.extend(
        lower::CONTEXT_CALLS
            .iter()
            .filter(|row| row.0 == root)
            .map(|row| {
                let detail = format!("{root}.{}({})", row.1, row.3);
                Item::new(row.1, Kind::Function, Some(detail))
            }),
    );
    if root == "block" {
        out.extend(lower::BLOCK_FAMILIES.iter().map(|row| {
            let detail = format!("block.{}({}).property", row.0, row.2);
            Item::new(row.0, Kind::Function, Some(detail))
        }));
    }
    out
}
// The properties that a family of blocks reads, with their types.
pub fn properties(family: &str) -> Vec<Item> {
    let Some(row) = lower::BLOCK_FAMILIES.iter().find(|row| row.0 == family) else {
        return vec![];
    };
    lower::properties(row.1)
        .iter()
        .map(|p| Item::new(&p.lucid, Kind::Property, Some(format!("{}?", p.typing))))
        .collect()
}
// The members of a value of type `ty`: the fields of a tuple, then its methods.
pub fn value_members(ty: &Ty) -> Vec<Item> {
    let shape = ty.shape().0;
    let mut out = vec![];
    if let Ty::Tuple(fields) = shape {
        out.extend(
            fields
                .iter()
                .map(|f| Item::new(&f.shown, Kind::Field, Some(f.ty.to_string()))),
        );
    }
    out.extend(lower::methods(ty).into_iter().map(|(name, parameters)| {
        Item::new(name, Kind::Method, Some(format!("{name}({parameters})")))
    }));
    out
}
// The type of the field `name` of a value of type `ty`.
pub fn field(ty: &Ty, name: &str) -> Option<Ty> {
    match ty.shape().0 {
        Ty::Tuple(fields) => fields
            .iter()
            .find(|f| f.shown == name)
            .map(|f| ty.part(f.ty.clone())),
        _ => None,
    }
}
// The methods of a map or a token of the contract.
pub fn storage_members(kind: &str) -> Vec<Item> {
    lower::storage_methods(kind)
        .into_iter()
        .map(|name| {
            let of = if kind == "map" { "map" } else { "token" };
            Item::new(name, Kind::Method, Some(format!("{of} method")))
        })
        .collect()
}
// The keywords of a place, and in a function the roots. `init`: the contract has no `init { … }`
// yet (v0.18), which is proposed among its declarations.
pub fn keywords(place: Place, init: bool) -> Vec<Item> {
    let words = match place {
        Place::File => FILE,
        Place::Contract => CONTRACT,
        Place::Body => BODY,
    };
    let mut out: Vec<Item> = words
        .iter()
        .map(|w| Item::new(*w, Kind::Keyword, None))
        .collect();
    if place == Place::Contract && init {
        let detail = Some("init { … }: the code run at deployment".to_owned());
        out.push(Item::new("init", Kind::Keyword, detail));
    }
    if place == Place::Body {
        out.extend(
            ROOTS
                .iter()
                .map(|r| Item::new(*r, Kind::Module, Some("root".to_owned()))),
        );
        out.extend(
            crate::ast::FUNCTIONS
                .iter()
                .map(|(name, form)| Item::new(*name, Kind::Function, Some((*form).to_owned()))),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // The context at the end of `text`.
    fn at_end(text: &str) -> Context {
        context(text, text.len(), false).1
    }
    fn chain(names: &[(&str, bool)]) -> Context {
        let names = names.iter().map(|(n, called)| (n.to_string(), *called));
        Context::Member(Receiver::Chain(names.collect()))
    }

    // The call that the end of the text is writing (v0.15): its `(`, as text before it, and the
    // index of the argument being written.
    #[test]
    fn the_call_at_the_cursor_and_its_argument() {
        fn call_at(text: &str) -> Option<(&str, usize)> {
            call(text, text.len()).map(|(at, n)| (&text[..at], n))
        }
        assert_eq!(call_at("f("), Some(("f", 0)));
        assert_eq!(call_at("x = f(a, g(b, c), "), Some(("x = f", 2)));
        assert_eq!(call_at("f(a, g(b, "), Some(("f(a, g", 1)));
        // The commas of a tuple, a list or a nested call are theirs.
        assert_eq!(call_at("f({ a: 1, b: 2 }, [1, 2], "), Some(("f", 2)));
        assert_eq!(call_at("f(a, [1, 2"), Some(("f", 1)));
        // A string, a comment, a closed call, a parenthesis that groups.
        assert_eq!(call_at("f(\"a, (b\", "), Some(("f", 1)));
        assert_eq!(call_at("f(a, // (b,\n"), Some(("f", 1)));
        assert_eq!(call_at("f(a, /* (b, */ "), Some(("f", 1)));
        assert_eq!(call_at("f(\"a, "), None);
        assert_eq!(call_at("f(a) + "), None);
        assert_eq!(call_at("return (a + "), None);
        assert_eq!(
            call_at("pox_5.get_pox_info("),
            Some(("pox_5.get_pox_info", 0))
        );
    }

    #[test]
    fn the_text_before_the_cursor_says_what_is_asked() {
        let body = "contract C {\n    public fn f(): bool {\n        ";
        assert_eq!(at_end("im"), Context::Name(Place::File));
        assert_eq!(
            at_end("contract C {\n    st"),
            Context::Name(Place::Contract)
        );
        assert_eq!(at_end(&format!("{body}to")), Context::Name(Place::Body));
        assert_eq!(
            context("const X = 1;\nst", 15, true).1,
            Context::Name(Place::File)
        );
        let member = |s: &str| at_end(&format!("{body}{s}"));
        assert_eq!(member("tx."), Context::Member(Receiver::Root("tx".into())));
        assert_eq!(
            member("stx.tra"),
            Context::Member(Receiver::Root("stx".into()))
        );
        assert_eq!(
            member("quote.amount."),
            chain(&[("quote", false), ("amount", false)])
        );
        assert_eq!(member("balances.in"), chain(&[("balances", false)]));
        assert_eq!(
            member("settle(get(m)).epoch."),
            chain(&[("settle", true), ("epoch", false)])
        );
        assert_eq!(
            member("block.info(h + 1).ti"),
            Context::Member(Receiver::Family("info".into()))
        );
        let coin = Deployed {
            address: None,
            name: "clarity-coin".into(),
        };
        assert_eq!(
            member(".clarity-coin."),
            Context::Member(Receiver::Contract(coin))
        );
        let pox = Deployed {
            address: Some("SP000000000000000000002Q6VF78".into()),
            name: "pox-5".into(),
        };
        assert_eq!(
            member("'SP000000000000000000002Q6VF78.pox-5.get"),
            Context::Member(Receiver::Contract(pox))
        );
        // The result of a function of a contract, `pox_5.get_pox_info().` (v0.15): the server
        // reads it, `x` being a contract; a method called after it, a call of nothing, a comment,
        // a string: nothing.
        assert_eq!(member("x.f()."), chain(&[("x", false), ("f", true)]));
        assert_eq!(member("x.f().g()."), Context::Nothing);
        assert_eq!(member("x().f()."), Context::Nothing);
        assert_eq!(member("(a + b)."), Context::Nothing);
        assert_eq!(member("// tx."), Context::Nothing);
        assert_eq!(member("\"tx."), Context::Nothing);
        assert_eq!(
            member("/* a { */ tx."),
            Context::Member(Receiver::Root("tx".into()))
        );
        // Between the braces of an import of a file (v0.23): what the file declares; of a
        // contract, or before its path is written, nothing.
        let import = |before: &str, after: &str| {
            let text = format!("{before}{after}");
            context(&text, before.len(), false).1
        };
        let math = Context::Import("./lib/Math.luc".into());
        assert_eq!(import("import { mu", " } from \"./lib/Math.luc\";"), math);
        assert_eq!(
            import(
                "import { fee, ",
                "\n} from \"./lib/Math.luc\";\ncontract C {}"
            ),
            math
        );
        assert_eq!(import("import { Trait", " } from .coin;"), Context::Nothing);
        assert_eq!(import("import { mu", "\ncontract C {}"), Context::Nothing);
        assert_eq!(
            import("reimport { mu", " } from \"./a.luc\";"),
            Context::Name(Place::Contract)
        );
        // The word that the cursor ends, and a position beyond the text or inside a character.
        let (start, _) = context("let x = abc", 11, false);
        assert_eq!(start, 8);
        assert_eq!(context("é", 1, false).0, 0);
        assert_eq!(context("ab", 99, false).0, 0);
    }

    #[test]
    fn the_members_come_from_the_tables_of_the_compiler() {
        let labels = |items: Vec<Item>| items.into_iter().map(|i| i.label).collect::<Vec<_>>();
        assert_eq!(labels(root_members("tx")), ["sender", "sponsor"]);
        assert!(labels(root_members("block")).contains(&"info".to_owned()));
        assert!(labels(properties("info")).contains(&"time".to_owned()));
        let optional = Ty::Optional(std::rc::Rc::new(Ty::Uint));
        let methods = labels(value_members(&optional));
        assert!(methods.contains(&"is_some".to_owned()) && !methods.contains(&"len".to_owned()));
        assert_eq!(labels(storage_members("map")), ["set", "insert", "delete"]);
        // Every keyword proposed is a word of the language or a word that a place reads.
        for w in BODY.iter().chain(CONTRACT).chain(FILE) {
            assert!(
                crate::names::RESERVED.contains(w)
                    || ["state", "type", "token", "import", "contract"].contains(w),
                "{w}"
            );
        }
    }
}
