// Recursion, refused by Lucid before Clarinet (v0.16, step 16e). Clarity has no recursion: a
// contract whose definitions depend on each other in a cycle is refused at its deployment, and
// `clarinet check` says so without a position ("detected interdependent functions (a, b)"). The
// rule is that of the definition sorter of Clarity, which orders the definitions of a contract
// before its type checker reads them (stacks-core, `clarity/src/vm/ast/definition_sorter`, at
// the revision that Clarinet 4.3.0 pins), and this module applies it to the Clarity that the
// lowering writes, the text that Clarinet checks, `clarity` blocks included:
//
// - A definition depends on every definition whose name its form mentions, wherever the name
//   stands, but in a few places that the sorter skips: the name that the form defines, the keys
//   of a tuple (`{ k: v }`, `(tuple (k v))`) and of `get`, the function that `contract-call?`
//   names, and the definitions that do not read (`define-non-fungible-token`, `use-trait`,
//   `impl-trait`). The name of a `let` binding or of a parameter is no dependency, that of a
//   binding of `match` is one, and the types of a definition are read like its values.
// - A name that Clarity reserves (a native function or keyword of Clarity 7) is never a
//   dependency where a value stands, nor a native function where one is applied; any other
//   name applied, or given to `map`, `filter` or `fold`, is one.
// - The contract is refused when the dependencies hold a cycle, a definition that depends on
//   itself included. Before that, the sorter refuses a `let` binding or a parameter named like
//   a definition, with a position of its own: no cycle is reported then.
//
// So the sorter sees some cycles that are no recursion for a reader: the property `time` of
// `block.info(h).time`, `(get-stacks-block-info? time h)`, depends on a function named `time`,
// and the type `uint?`, `(optional uint)`, on a function named `optional`. Each cycle is
// reported at the call or the reference that closes it, in Lucid terms; a cycle that only such a
// reading makes is reported at that reading, which the message explains.
use crate::ast::{At, DeclKind, Module, Origin};
use crate::clarity::Document;
use crate::lexer::Lexer;
use crate::typer::{Diagnostic, Severity};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::OnceLock;

// The cycles of the contract `module`, lowered to `program`, each at the call or the reference
// that closes it; none when the sorter of Clarity accepts the contract, or refuses it for a
// binding named like a definition, which Clarinet reports at its place.
pub fn check(module: &Module, program: &Document) -> Vec<Diagnostic> {
    let Some(forms) = read(&program.text) else {
        return vec![];
    };
    let mut graph = Graph::new(&forms);
    for (i, form) in forms.iter().enumerate() {
        graph.form(i, form, Place::Value);
    }
    if graph.conflict || cycles(&graph.links, |_| true).is_empty() {
        return vec![];
    }
    Report {
        module,
        program,
        graph: &graph,
        declared: declared(module),
    }
    .diagnostics()
}

// ---- The Clarity text, read as the sorter reads it ----

// A form of the Clarity text, at its bytes.
struct Node<'a> {
    start: usize,
    end: usize,
    form: Form<'a>,
}
enum Form<'a> {
    // A word: a name, or a literal (`u1`, `0x01`, `'SP…`, `.token`), which `word` tells apart.
    Word(&'a str),
    List(Vec<Node<'a>>),
    // `{ k: v, … }`: its keys and its values, in turn.
    Tuple(Vec<Node<'a>>),
    // A string.
    Text,
}
// The top-level forms of a Clarity text; `None` if it does not read (Clarinet then says why).
fn read(text: &str) -> Option<Vec<Node<'_>>> {
    let mut pos = 0;
    let forms = read_items(text, &mut pos, None)?;
    (pos >= text.len()).then_some(forms)
}
// The forms up to `close`, or to the end of the text without one.
fn read_items<'a>(text: &'a str, pos: &mut usize, close: Option<u8>) -> Option<Vec<Node<'a>>> {
    let bytes = text.as_bytes();
    let mut items = vec![];
    loop {
        // Spaces, the separators of a tuple, comments.
        while *pos < bytes.len() {
            match bytes[*pos] {
                b' ' | b'\t' | b'\n' | b'\r' | b',' | b':' => *pos += 1,
                b';' if bytes.get(*pos + 1) == Some(&b';') => {
                    while *pos < bytes.len() && bytes[*pos] != b'\n' {
                        *pos += 1;
                    }
                }
                _ => break,
            }
        }
        let start = *pos;
        let Some(&c) = bytes.get(start) else {
            return close.is_none().then_some(items);
        };
        if Some(c) == close {
            *pos += 1;
            return Some(items);
        }
        let form = match c {
            b'(' | b'{' => {
                *pos += 1;
                let inner = read_items(text, pos, Some(if c == b'(' { b')' } else { b'}' }))?;
                if c == b'(' {
                    Form::List(inner)
                } else {
                    Form::Tuple(inner)
                }
            }
            b')' | b'}' => return None,
            b'"' | b'u' if c == b'"' || bytes.get(start + 1) == Some(&b'"') => {
                *pos += if c == b'"' { 1 } else { 2 };
                while *pos < bytes.len() && bytes[*pos] != b'"' {
                    *pos += if bytes[*pos] == b'\\' { 2 } else { 1 };
                }
                *pos += 1;
                if *pos > bytes.len() {
                    return None;
                }
                Form::Text
            }
            _ => {
                while *pos < bytes.len()
                    && !b" \t\n\r,:(){}\"".contains(&bytes[*pos])
                    && !bytes[*pos..].starts_with(b";;")
                {
                    *pos += 1;
                }
                Form::Word(&text[start..*pos])
            }
        };
        items.push(Node {
            start,
            end: *pos,
            form,
        });
    }
}
// What a word is for the sorter: a name, a trait reference `<name>`, or a literal (`None`).
enum Word<'a> {
    Name(&'a str),
    Trait(&'a str),
}
fn word(text: &str) -> Option<Word<'_>> {
    let b = text.as_bytes();
    let digits = |s: &[u8]| !s.is_empty() && s.iter().all(u8::is_ascii_digit);
    match b {
        [] | [b'\'' | b'.' | b'0'..=b'9', ..] => None,
        [b'-', d, ..] if d.is_ascii_digit() => None,
        [b'u', rest @ ..] if digits(rest) => None,
        [b'<', c, .., b'>'] if c.is_ascii_alphabetic() => {
            Some(Word::Trait(&text[1..text.len() - 1]))
        }
        _ => Some(Word::Name(text)),
    }
}
// The name of a node that is a name.
fn name<'a>(n: &Node<'a>) -> Option<&'a str> {
    match n.form {
        Form::Word(text) => match word(text) {
            Some(Word::Name(name)) => Some(name),
            _ => None,
        },
        _ => None,
    }
}
// The names that Clarity 7 reserves (src/primitives.json): its native functions, and its
// keywords. Epoch 4.1 and Clarity 7 are the only target.
fn reserved() -> &'static (BTreeSet<String>, BTreeSet<String>) {
    static WORDS: OnceLock<(BTreeSet<String>, BTreeSet<String>)> = OnceLock::new();
    WORDS.get_or_init(|| {
        let registry: Value =
            serde_json::from_str(include_str!("primitives.json")).expect("bundled registry");
        let (mut functions, mut keywords) = (BTreeSet::new(), BTreeSet::new());
        for row in registry["entries"].as_array().expect("entries") {
            let since = row["introduced_in"].as_u64().unwrap_or(u64::MAX);
            let until = row["removed_in"].as_u64().unwrap_or(u64::MAX);
            if !(since..until).contains(&7) {
                continue;
            }
            let name = row["clarity_name"].as_str().expect("a name").to_owned();
            match row["kind"].as_str() {
                Some("function") => functions.insert(name),
                Some("keyword") => keywords.insert(name),
                _ => false,
            };
        }
        (functions, keywords)
    })
}
fn native_function(name: &str) -> bool {
    reserved().0.contains(name)
}
fn reserved_name(name: &str) -> bool {
    native_function(name) || reserved().1.contains(name)
}

// ---- The dependencies ----

// What a definition defines.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Function,
    Constant,
    State,
    Map,
    Token,
    Trait,
}
impl Kind {
    fn of(head: &str) -> Option<Self> {
        Some(match head {
            "define-public" | "define-private" | "define-read-only" => Kind::Function,
            "define-constant" => Kind::Constant,
            "define-data-var" => Kind::State,
            "define-map" => Kind::Map,
            "define-fungible-token" | "define-non-fungible-token" => Kind::Token,
            "define-trait" | "use-trait" => Kind::Trait,
            _ => return None,
        })
    }
    fn label(self) -> &'static str {
        match self {
            Kind::Function => "function",
            Kind::Constant => "constant",
            Kind::State => "state variable",
            Kind::Map => "map",
            Kind::Token => "token",
            Kind::Trait => "trait",
        }
    }
}
const DEFINITIONS: &[&str] = &[
    "define-constant",
    "define-private",
    "define-public",
    "define-read-only",
    "define-map",
    "define-data-var",
    "define-fungible-token",
    "define-non-fungible-token",
    "define-trait",
    "use-trait",
    "impl-trait",
];
// The functions whose first argument is the name of a property of a block.
const PROPERTIES: &[&str] = &[
    "get-stacks-block-info?",
    "get-burn-block-info?",
    "get-tenure-info?",
    "get-block-info?",
];
// Where a name stands, for what the sorter makes of it.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Value,
    Type,
    Property,
}
// How a definition mentions another: a call, a function given to `map`, `filter` or `fold`, a
// reference to a constant, a variable, a map, a token or a trait, which a reader sees; or what
// only the sorter sees as one: the name of a property, a name in a type (`(optional uint)` for
// a function `optional`), a name that is not a reference (a binding of `match` in a `clarity`
// block, for a function of that name).
#[derive(Clone, Copy, PartialEq)]
enum Link {
    Call,
    Callback,
    Read,
    Property,
    Type,
    Name,
}
struct Edge {
    to: usize,
    // The bytes of the name, and those of what it is read in: the application for a call, the
    // type for a name in a type.
    name: (usize, usize),
    within: (usize, usize),
    link: Link,
}
struct Graph<'a> {
    // Each name defined: the definition, and the bytes of the name there.
    defined: BTreeMap<&'a str, (usize, usize)>,
    kinds: Vec<Option<Kind>>,
    links: Vec<Vec<Edge>>,
    // A binding named like a definition: the sorter stops there, with its own error.
    conflict: bool,
}
impl<'a> Graph<'a> {
    fn new(forms: &[Node<'a>]) -> Self {
        let mut defined = BTreeMap::new();
        let mut kinds = vec![];
        for (i, form) in forms.iter().enumerate() {
            let definition = match &form.form {
                Form::List(items) => items
                    .split_first()
                    .and_then(|(head, rest)| Some((name(head)?, rest)))
                    .filter(|(head, _)| DEFINITIONS.contains(head))
                    .and_then(|(head, rest)| {
                        let named = match &rest.first()?.form {
                            Form::List(signature) => signature.first()?,
                            _ => &rest[0],
                        };
                        Some((head, named))
                    }),
                _ => None,
            };
            kinds.push(definition.and_then(|(head, _)| Kind::of(head)));
            if let Some(named) = definition.and_then(|(_, named)| Some((name(named)?, named))) {
                defined.insert(named.0, (i, named.1.start));
            }
        }
        Self {
            defined,
            links: forms.iter().map(|_| vec![]).collect(),
            kinds,
            conflict: false,
        }
    }
    // A dependency of `from` on the definition that `n` names, unless `n` is the name it
    // defines.
    fn link(&mut self, from: usize, named: &str, n: &Node, within: (usize, usize), link: Link) {
        if let Some(&(to, at)) = self.defined.get(named) {
            if at != n.start {
                let function = self.kinds[to] == Some(Kind::Function);
                let link = match link {
                    Link::Call | Link::Callback if !function => Link::Name,
                    Link::Read if function => Link::Name,
                    other => other,
                };
                self.links[from].push(Edge {
                    to,
                    name: (n.start, n.end),
                    within,
                    link,
                });
            }
        }
    }
    fn form(&mut self, from: usize, n: &Node, place: Place) {
        match &n.form {
            Form::Word(text) => match word(text) {
                Some(Word::Trait(named)) => self.link(from, named, n, (n.start, n.end), Link::Read),
                Some(Word::Name(named)) if !reserved_name(named) => {
                    let link = match place {
                        Place::Value => Link::Read,
                        Place::Type => Link::Type,
                        Place::Property => Link::Property,
                    };
                    self.link(from, named, n, (n.start, n.end), link)
                }
                _ => {}
            },
            // The values, not the keys.
            Form::Tuple(items) => {
                for pair in items.chunks(2) {
                    if let [_, value] = pair {
                        self.form(from, value, place);
                    }
                }
            }
            Form::List(items) => self.list(from, n, items, place),
            Form::Text => {}
        }
    }
    fn list(&mut self, from: usize, n: &Node, items: &[Node], place: Place) {
        let Some((head, args)) = items.split_first() else {
            return;
        };
        if let Some(head) = name(head) {
            if DEFINITIONS.contains(&head) {
                return self.definition(from, head, args);
            }
            if native_function(head) {
                match head {
                    // The function named is one of the contract called.
                    "contract-call?" => {
                        for (i, arg) in args.iter().enumerate() {
                            if i != 1 {
                                self.form(from, arg, place);
                            }
                        }
                        return;
                    }
                    "let" => {
                        if let [bindings, body @ ..] = args {
                            if body.is_empty() {
                                return;
                            }
                            if let Form::List(bindings) = &bindings.form {
                                for binding in bindings {
                                    self.binding(from, binding, place);
                                }
                            }
                            for form in body {
                                self.form(from, form, place);
                            }
                        }
                        return;
                    }
                    "get" => {
                        if let [_, tuple] = args {
                            self.form(from, tuple, place);
                        }
                        return;
                    }
                    "tuple" => {
                        for pair in args {
                            if let Form::List(pair) = &pair.form {
                                if let [_, value] = pair.as_slice() {
                                    self.form(from, value, place);
                                }
                            }
                        }
                        return;
                    }
                    "map" | "filter" | "fold" => {
                        if let Some((function, rest)) = args.split_first() {
                            self.function(from, function, n, Link::Callback, place);
                            for arg in rest {
                                self.form(from, arg, place);
                            }
                        }
                        return;
                    }
                    _ => {}
                }
                // Any other native function: each item, its name included (reserved). The
                // first argument of a few is a property, or a type.
                for (i, item) in items.iter().enumerate() {
                    let place = match (i, head) {
                        (1, _) if PROPERTIES.contains(&head) => Place::Property,
                        (1, "from-consensus-buff?") => Place::Type,
                        _ => place,
                    };
                    self.form(from, item, place);
                }
                return;
            }
            // Any other name applied: a function of the contract, or a type (`optional`).
            self.function(from, &items[0], n, Link::Call, place);
            for arg in args {
                self.form(from, arg, place);
            }
            return;
        }
        for item in items {
            self.form(from, item, place);
        }
    }
    // A name where a function is expected: applied, or given to `map`, `filter` or `fold`.
    fn function(&mut self, from: usize, f: &Node, within: &Node, link: Link, place: Place) {
        let Some(named) = name(f) else {
            return self.form(from, f, place);
        };
        if native_function(named) {
            return;
        }
        let link = if place == Place::Type {
            Link::Type
        } else {
            link
        };
        let within = match link {
            Link::Callback => (f.start, f.end),
            _ => (within.start, within.end),
        };
        self.link(from, named, f, within, link);
    }
    // `(name value)` of a `let`, or `(name type)` of a parameter.
    fn binding(&mut self, from: usize, binding: &Node, place: Place) {
        if let Form::List(pair) = &binding.form {
            if let [named, value] = pair.as_slice() {
                if name(named).is_some_and(|named| self.defined.contains_key(named)) {
                    self.conflict = true;
                }
                self.form(from, value, place);
            }
        }
    }
    fn definition(&mut self, from: usize, head: &str, args: &[Node]) {
        match head {
            // The name skipped; the type of a variable, then its value.
            "define-constant" | "define-data-var" => {
                for (i, arg) in args.iter().enumerate().skip(1) {
                    let place = if i == 1 && head == "define-data-var" {
                        Place::Type
                    } else {
                        Place::Value
                    };
                    self.form(from, arg, place);
                }
            }
            "define-public" | "define-private" | "define-read-only" => {
                if let [signature, body] = args {
                    if let Form::List(signature) = &signature.form {
                        for parameter in signature.iter().skip(1) {
                            self.binding(from, parameter, Place::Type);
                        }
                    }
                    self.form(from, body, Place::Value);
                }
            }
            "define-map" => {
                if let [_, key, value] = args {
                    self.form(from, key, Place::Type);
                    self.form(from, value, Place::Type);
                }
            }
            "define-trait" => {
                if let [_, methods] = args {
                    if let Form::List(methods) = &methods.form {
                        for method in methods {
                            if let Form::List(parts) = &method.form {
                                if let [_, parameters, result] = parts.as_slice() {
                                    self.form(from, parameters, Place::Type);
                                    self.form(from, result, Place::Type);
                                }
                            }
                        }
                    }
                }
            }
            "define-fungible-token" => {
                if let [_, supply] = args {
                    self.form(from, supply, Place::Value);
                }
            }
            _ => {}
        }
    }
}

// The cycles that a walk of the links that `keep` admits finds, from each definition in the
// order of the contract and each link in its order: each link that comes back to a definition
// being walked closes one. Each is the definition, the index of the link, and the definitions of
// the cycle, from the one that the link reaches.
fn cycles(links: &[Vec<Edge>], keep: impl Fn(&Edge) -> bool) -> Vec<(usize, usize, Vec<usize>)> {
    // 0: not reached, 1: being walked, 2: done.
    let mut state = vec![0u8; links.len()];
    let mut out = vec![];
    for root in 0..links.len() {
        if state[root] != 0 {
            continue;
        }
        state[root] = 1;
        let mut stack = vec![(root, 0)];
        while let Some(&(node, next)) = stack.last() {
            let Some(edge) = links[node].get(next) else {
                state[node] = 2;
                stack.pop();
                continue;
            };
            if let Some(top) = stack.last_mut() {
                top.1 += 1;
            }
            if !keep(edge) {
                continue;
            }
            match state[edge.to] {
                0 => {
                    state[edge.to] = 1;
                    stack.push((edge.to, 0));
                }
                1 => {
                    let first = stack.iter().position(|(n, _)| *n == edge.to).unwrap_or(0);
                    let cycle = stack[first..].iter().map(|(n, _)| *n).collect();
                    out.push((node, next, cycle));
                }
                _ => {}
            }
        }
    }
    out
}
// The shortest path of links from `from` to `to`, both included; `None` without one.
fn path(links: &[Vec<Edge>], from: usize, to: usize) -> Option<Vec<usize>> {
    let mut before = vec![None; links.len()];
    let mut queue = VecDeque::from([from]);
    let mut seen = vec![false; links.len()];
    seen[from] = true;
    while let Some(node) = queue.pop_front() {
        if node == to {
            let mut out = vec![to];
            let mut at = to;
            while let Some(previous) = before[at] {
                out.push(previous);
                at = previous;
            }
            out.reverse();
            return Some(out);
        }
        for edge in &links[node] {
            if !seen[edge.to] {
                seen[edge.to] = true;
                before[edge.to] = Some(node);
                queue.push_back(edge.to);
            }
        }
    }
    None
}

// ---- The diagnostics ----

// A declaration of the source, by the Clarity name it publishes: its Lucid name, where that
// stands, and where the declaration starts.
struct Declared {
    name: String,
    at: At,
    end: At,
    decl: At,
}
fn declared(module: &Module) -> BTreeMap<String, Declared> {
    let mut out = BTreeMap::new();
    for d in &module.decls {
        if !matches!(d.origin, Origin::Source) {
            continue;
        }
        let n = match &d.kind {
            DeclKind::Const(n, ..)
            | DeclKind::State(n, ..)
            | DeclKind::Map(n, ..)
            | DeclKind::Ft(n, ..)
            | DeclKind::Nft(n, ..)
            | DeclKind::Fn(_, n, ..)
            | DeclKind::Trait(n, ..) => n,
            _ => continue,
        };
        out.insert(
            n.clarity(),
            Declared {
                name: n.text.clone(),
                at: n.at,
                end: n.end(),
                decl: d.at,
            },
        );
    }
    out
}
struct Report<'a> {
    module: &'a Module,
    program: &'a Document,
    graph: &'a Graph<'a>,
    declared: BTreeMap<String, Declared>,
}
impl Report<'_> {
    // A cycle that the links a reader sees close is reported at each link that closes it in a
    // walk of them. A cycle that only the sorter sees, through a property, a type or a name, is
    // reported at each such link, unless the definitions it joins hold the first kind.
    fn diagnostics(&self) -> Vec<Diagnostic> {
        let links = &self.graph.links;
        let seen = |e: &Edge| matches!(e.link, Link::Call | Link::Callback | Link::Read);
        let recursions = cycles(links, seen);
        let mut out: Vec<Diagnostic> = recursions
            .iter()
            .map(|(from, i, cycle)| self.recursion(&links[*from][*i], cycle))
            .collect();
        let joined =
            |a: usize, b: usize| path(links, a, b).is_some() && path(links, b, a).is_some();
        for (from, edges) in links.iter().enumerate() {
            for edge in edges.iter().filter(|e| !seen(e)) {
                let Some(back) = path(links, edge.to, from) else {
                    continue;
                };
                if recursions.iter().any(|(r, ..)| joined(*r, from)) {
                    continue;
                }
                out.push(self.reading(from, edge, &back));
            }
        }
        out.sort_by_key(|d| (d.at, d.end));
        out
    }
    // The Clarity name of a definition, and the bytes of that name.
    fn clarity(&self, i: usize) -> Option<(&str, usize)> {
        let (clarity, &(_, at)) = self.graph.defined.iter().find(|(_, (d, _))| *d == i)?;
        Some((clarity, at))
    }
    // The Lucid name of a definition, and the line where it is declared.
    fn named(&self, i: usize) -> (String, usize) {
        let Some((clarity, at)) = self.clarity(i) else {
            return (String::new(), 0);
        };
        match self.declared.get(clarity) {
            Some(d) => (d.name.clone(), self.line(d.at)),
            None => (
                crate::names::lucid(clarity).unwrap_or_else(|| clarity.to_string()),
                self.line(self.program.source_at(at)),
            ),
        }
    }
    fn line(&self, at: At) -> usize {
        let source = self.module.source.as_bytes();
        source[..at.min(source.len())]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
            + 1
    }
    // `a → b → a`, from the definitions of a cycle.
    fn written(&self, cycle: &[usize]) -> String {
        let mut names: Vec<String> = cycle.iter().map(|&i| self.named(i).0).collect();
        names.push(names[0].clone());
        names.join(" → ")
    }
    fn functions(&self, cycle: &[usize]) -> bool {
        cycle
            .iter()
            .all(|&i| self.graph.kinds[i] == Some(Kind::Function))
    }
    // The Lucid range of Clarity bytes: as the source map gives it, or the token where it starts.
    fn range(&self, (start, end): (usize, usize)) -> (At, At) {
        let at = self.program.source_at(start);
        match self.program.lucid_range(start, end) {
            Some((from, to)) if from == at && to > at => (at, to),
            _ => (at, Lexer::token_end(&self.module.source, at)),
        }
    }
    fn error(&self, (at, end): (At, At), message: String) -> Diagnostic {
        Diagnostic {
            at,
            end,
            message,
            severity: Severity::Error,
            code: None,
        }
    }
    // A cycle of calls, or of definitions that read each other, at the link that closes it.
    fn recursion(&self, edge: &Edge, cycle: &[usize]) -> Diagnostic {
        let written = self.written(cycle);
        let message = if self.functions(cycle) {
            format!(
                "recursive call `{written}`: Clarity has no recursion, and refuses a function \
                 that calls itself, directly or through other functions; a list is walked with \
                 `map`, `filter` or `fold`"
            )
        } else {
            format!(
                "circular definition `{written}`: Clarity defines each declaration after the \
                 ones it reads, so none can read itself, directly or through others"
            )
        };
        let range = match edge.link {
            Link::Call => self.range(edge.within),
            _ => self.range(edge.name),
        };
        self.error(range, message)
    }
    // A cycle that only the sorter sees, at the link that makes it: `back` leads from the
    // definition that it reaches back to `from`.
    fn reading(&self, from: usize, edge: &Edge, back: &[usize]) -> Diagnostic {
        let text = |(start, end): (usize, usize)| &self.program.text[start..end];
        let named = text(edge.name);
        let kind = self.graph.kinds[edge.to].unwrap_or(Kind::Function);
        let (target, line) = self.named(edge.to);
        let reads = match edge.link {
            Link::Property => format!("the property `{named}`"),
            Link::Type => format!("`{named}` in the type `{}`", text(edge.within)),
            _ => format!("`{named}`"),
        };
        let what = if self.functions(back) {
            "a recursion"
        } else {
            "a circular definition"
        };
        let example = match (edge.link, kind) {
            (Link::Property, Kind::Function) => format!(", `block_{target}` for example"),
            _ => String::new(),
        };
        let message = format!(
            "Clarity reads {reads} as the {} `{target}` (line {line}), and so sees {what}, \
             `{}`, which it refuses: rename the {}{example}",
            kind.label(),
            self.written(back),
            kind.label(),
        );
        // A type in the declaration of a definition, which the source map gives at its start:
        // at the name it declares.
        let range = self.range(edge.name);
        let declaration = self
            .clarity(from)
            .and_then(|(clarity, _)| self.declared.get(clarity))
            .filter(|d| d.decl == range.0);
        let range = match (edge.link, declaration) {
            (Link::Type, Some(d)) => (d.at, d.end),
            _ => range,
        };
        self.error(range, message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clarity::raw;
    use crate::parser::Parser;

    // Whether the sorter refuses a Clarity contract, as written in a `clarity` block.
    fn refused(text: &str) -> bool {
        let module = Parser::parse("contract C {}").expect("a contract");
        !check(&module, &Document::render(&[raw(0, text)])).is_empty()
    }
    // The verdict of `clarinet check` 4.3.0 on each contract, in epoch 4.1: refused as
    // "detected interdependent functions", or not (accepted, or refused for something else).
    #[test]
    fn a_cycle_is_what_the_sorter_of_clarity_refuses() {
        let cases = [
            // Calls, direct, mutual, through `map` and `fold`, and what depends on a cycle.
            ("(define-private (f (n uint)) (if (is-eq n u0) u0 (f (- n u1))))", true),
            ("(define-private (a (n uint)) (b n)) (define-private (b (n uint)) (a n))", true),
            ("(define-read-only (h) (a u1)) (define-private (a (n uint)) (b n)) (define-private (b (n uint)) (a n))", true),
            ("(define-private (f (x uint)) (fold g (list u1) x)) (define-private (g (a uint) (b uint)) (f a))", true),
            ("(define-private (f (x uint)) (map g (list x))) (define-private (g (a uint)) (len (f a)))", true),
            // Definitions that read each other.
            ("(define-constant A B) (define-constant B A)", true),
            ("(define-constant A (+ A u1))", true),
            ("(define-constant A (f)) (define-read-only (f) A)", true),
            ("(define-data-var v uint (f)) (define-read-only (f) (var-get v))", true),
            ("(define-fungible-token t (f)) (define-read-only (f) (ft-get-supply t))", true),
            // What only the sorter reads as a name: a property, a type, a binding of `match`.
            ("(define-read-only (time (h uint)) (get-stacks-block-info? time h))", true),
            ("(define-read-only (header-hash (h uint)) (get-burn-block-info? header-hash h))", true),
            ("(define-read-only (time) u1) (define-read-only (f (h uint)) (get-stacks-block-info? time h))", false),
            ("(define-data-var time uint (f u1)) (define-read-only (f (h uint)) (default-to u0 (get-stacks-block-info? time h)))", true),
            ("(define-read-only (optional (x (optional uint))) u1)", true),
            ("(define-read-only (optional) u1) (define-read-only (f (x (optional uint))) u1)", false),
            ("(define-map optional uint (optional uint))", true),
            ("(define-read-only (buff (b (buff 10))) (from-consensus-buff? uint b))", true),
            ("(define-read-only (optional (b (buff 10))) (from-consensus-buff? (optional uint) b))", true),
            ("(define-data-var v (buff 32) 0x00) (define-read-only (buff) (var-get v))", true),
            ("(define-trait tr ((m (uint) (response uint uint)))) (define-read-only (response (t <tr>)) u1)", true),
            ("(define-read-only (f (o (optional uint))) (match o f f u0))", true),
            ("(define-read-only (g) u2) (define-read-only (f (o (optional uint))) (match o g g u0))", false),
            // The keys of a tuple and of `get`, a function of another contract: no dependency.
            ("(define-read-only (f) {f: u1})", false),
            ("(define-read-only (f) (tuple (f u1)))", false),
            ("(define-read-only (f) (get f {f: u1}))", false),
            ("(define-public (f) (contract-call? 'SP000000000000000000002Q6VF78.pox-4 f))", false),
            // A binding named like a definition: refused for that, at its place, first.
            ("(define-read-only (f) (let ((f u1)) f))", false),
            ("(define-read-only (g) u2) (define-read-only (f (g uint)) (f g))", false),
            // A comment, a string and a contract are no names.
            ("(define-read-only (f) (begin ;; (f)\n \"(f)\" .f u1))", false),
        ];
        for (text, expected) in cases {
            assert_eq!(refused(text), expected, "{text}");
        }
    }
    // A Lucid contract, its cycles: the text underlined and the message of each.
    fn cycles_of(src: &str) -> Vec<(String, String)> {
        let module = Parser::parse(src).expect("a contract");
        let built = crate::lower::compile(src, 7).expect("lowered");
        check(&module, &built.program)
            .into_iter()
            .map(|d| (src[d.at..d.end].to_owned(), d.message))
            .collect()
    }
    #[test]
    fn a_cycle_is_reported_at_the_call_that_closes_it() {
        let found = cycles_of(
            "contract C {
                private fn a(n: uint): uint { return b(n) + b(n); }
                private fn b(n: uint): uint { return a(n) + c(n); }
                private fn c(n: uint): uint { return [n].fold(d, 0); }
                private fn d(x: uint, acc: uint): uint { return c(x) + acc; }
                const LIMIT: uint = limit();
                readonly fn limit(): uint { return LIMIT; }
                readonly fn time(h: uint): uint? { return block.info(h).time; }
                readonly fn optional(x: uint?): uint { return x ?? 0; }
            }",
        );
        let shown: Vec<(&str, &str)> = found
            .iter()
            .map(|(text, message)| (text.as_str(), message.split(':').next().unwrap_or("")))
            .collect();
        assert_eq!(
            shown,
            [
                ("a(n)", "recursive call `a → b → a`"),
                ("c(x)", "recursive call `c → d → c`"),
                ("LIMIT", "circular definition `LIMIT → limit → LIMIT`"),
                ("time", "Clarity reads the property `time` as the function `time` (line 8), and so sees a recursion, `time → time`, which it refuses"),
                ("optional", "Clarity reads `optional` in the type `(optional uint)` as the function `optional` (line 9), and so sees a recursion, `optional → optional`, which it refuses"),
            ]
        );
        // Each call that closes a cycle, the second one too.
        let twice = cycles_of("contract C { private fn f(n: uint): uint { return f(n) + f(n); } }");
        assert_eq!(twice.len(), 2);
        // A recursion through the names a reader sees hides the reading of a property that the
        // same definitions make: it is the cycle to break.
        let both = cycles_of(
            "contract C {
                readonly fn time(h: uint): uint { return f(h); }
                readonly fn f(h: uint): uint { return time(h) + (block.info(h).time ?? 0); }
            }",
        );
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].0, "time(h)");
        // Names that look like a recursion, and are none.
        assert!(cycles_of(
            "contract C {
                map balance: Map<principal, uint>;
                readonly fn balances(who: principal): { balance: uint } {
                    return { balance: balance[who] ?? 0 };
                }
                readonly fn time(): uint { return 0; }
                readonly fn block_time(h: uint): uint? { return block.info(h).time; }
                readonly fn twice(): uint { return time() + time(); }
            }",
        )
        .is_empty());
    }
}
