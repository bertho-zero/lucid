// Warnings: what compiles, and what Clarity accepts, but usually hides a defect. A warning
// has a stable name, shown between brackets and given to `@allow(name)` to silence it in
// a statement, a function or the whole contract. It never changes the Clarity produced.
//
// The pass runs on a contract that was lowered and typed without error: every name is
// known to resolve, with the rules of lower.rs.
use crate::ast::*;
use crate::docs::{self, Documented, Scope, Subject};
use crate::exits::ErrorSet;
use crate::lower::{block_family, Deep, Family};
use crate::names;
use crate::typer::{Diagnostic, FoldOrder, Severity, Typed};
use crate::types::{join, Ty};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub const UNWRAP_PANIC: &str = "unwrap-panic";
pub const SENDER_IN_AS_CONTRACT: &str = "sender-in-as-contract";
pub const ALL_ASSETS_UNSAFE: &str = "all-assets-unsafe";
pub const UNUSED_BINDING: &str = "unused-binding";
pub const UNUSED_PRIVATE: &str = "unused-private";
pub const ALLOCATION_ID_TYPE: &str = "allocation-id-type";
pub const UNCHECKED_RESPONSES: &str = "unchecked-responses";
pub const UNCHECKED_INSERT: &str = "unchecked-insert";
pub const FOLD_ORDER: &str = "fold-order";
pub const XOR_POWER: &str = "xor-power";
pub const UNUSED_ALLOW: &str = "unused-allow";
pub const UNREADABLE_HEIGHT: &str = "unreadable-height";
pub const HEIGHT_DOMAIN: &str = "height-domain";
pub const DEEP_NESTING: &str = "deep-nesting";
pub const UNUSED_IMPORT: &str = "unused-import";
pub const UNCHECKED_SENDER: &str = "unchecked-sender";
pub const UNUSED_DOC: &str = docs::UNUSED_DOC;
pub const DOC_TAG: &str = docs::DOC_TAG;
pub const DOC_REFERENCE: &str = docs::DOC_REFERENCE;
pub const DOC_ERRORS: &str = docs::DOC_ERRORS;
// Warnings that no longer exist: `@allow` and the `allow` of the manifest refuse their name,
// with why.
pub const RETIRED: &[(&str, &str)] = &[(
    "non-camel-case",
    "removed in 0.11: names are written in snake_case",
)];
// The lints of Clarinet 4.3.0 that Lucid relays (step 12e), as warnings named
// `clarinet:<lint>`: those that the Clarinet.toml of a build enables (validate.rs). Clarinet
// finds them in the Clarity produced; Lucid reports them on the Lucid declaration, with the
// place in the generated contract.
pub const RELAYED: &[&str] = &[
    "clarinet:at_block",
    "clarinet:error_const",
    "clarinet:noop",
    "clarinet:renamed_builtin",
    "clarinet:unnecessary_as_max_len",
    "clarinet:unnecessary_tuple",
    "clarinet:unused_const",
    "clarinet:unused_data_var",
    "clarinet:unused_map",
    "clarinet:unused_token",
    "clarinet:unused_trait",
];
// The lints of Clarinet that the Clarinet.toml of a build disables, and why. `call_checker`, an
// error, cannot be disabled: Lucid reports it as an error of the generated contract.
pub const NOT_RELAYED: &[(&str, &str)] = &[
    ("panic", "Lucid reports `x!` as `unwrap-panic`"),
    ("unused_binding", "Lucid reports it as `unused-binding`"),
    ("unused_private_fn", "Lucid reports it as `unused-private`"),
    (
        "flatten_variadic",
        "it flags the Clarity that Lucid writes for `a + b + c` or `a && b && c`, which the source \
         cannot write otherwise",
    ),
    (
        "unnecessary_public",
        "it flags a public function that only prints events, or that a trait requires public",
    ),
    ("case_binding", "Lucid sets the Clarity names (naming rule, `@name`)"),
    ("case_const", "Lucid sets the Clarity names (naming rule, `@name`)"),
    ("case_data_var", "Lucid sets the Clarity names (naming rule, `@name`)"),
    ("case_fn", "Lucid sets the Clarity names (naming rule, `@name`)"),
    ("case_map", "Lucid sets the Clarity names (naming rule, `@name`)"),
    ("case_token", "Lucid sets the Clarity names (naming rule, `@name`)"),
    ("case_trait", "Lucid sets the Clarity names (naming rule, `@name`)"),
];
// The lints of Clarinet as a build sets them for the contracts written in Lucid: each one that
// Lucid does not relay, off; the others as Clarinet sets them. The `[linter.lints]` of the
// Clarinet.toml of a build (validate.rs), and the `lints` that the playground gives Clarinet's
// check (playground.rs, `linter`).
pub fn clarinet_lints() -> impl Iterator<Item = (&'static str, bool)> {
    NOT_RELAYED.iter().map(|(lint, _)| (*lint, false))
}
// A name that `@allow` or the `allow` of the manifest (`place`) accepts: a warning of Lucid or a
// relayed lint of Clarinet.
pub fn known(name: &str, place: &str, near: bool) -> std::result::Result<(), String> {
    if WARNINGS.iter().any(|(known, _)| *known == name) || RELAYED.contains(&name) {
        return Ok(());
    }
    let Some(lint) = name.strip_prefix("clarinet:") else {
        return Err(unknown(name, place, near));
    };
    if let Some((_, why)) = NOT_RELAYED.iter().find(|(n, _)| *n == lint) {
        return Err(format!(
            "the Clarinet lint `{lint}` in {place} is not relayed by Lucid: {why}"
        ));
    }
    let relayed: Vec<String> = RELAYED.iter().map(|r| (*r).to_owned()).collect();
    let close = match names::nearest(name, &relayed).as_slice() {
        _ if !near => String::new(),
        [] => String::new(),
        close => format!("; close name: {}", close.join(", ")),
    };
    Err(format!(
        "unknown Clarinet lint `{lint}` in {place}{close}; relayed lints: {}",
        RELAYED.join(", ")
    ))
}
// The diagnostic of an unknown warning named by `@allow` or by `allow` (`place`): the reason
// of a retired one, the close names when `near`, and the list of warnings.
pub fn unknown(name: &str, place: &str, near: bool) -> String {
    let known: Vec<String> = WARNINGS.iter().map(|w| w.0.to_owned()).collect();
    let why = match RETIRED.iter().find(|(retired, _)| *retired == name) {
        Some((_, why)) => format!(" ({why})"),
        None => String::new(),
    };
    let close = match names::nearest(name, &known).as_slice() {
        _ if !near || !why.is_empty() => String::new(),
        [] => String::new(),
        close => format!("; close name: {}", close.join(", ")),
    };
    format!(
        "unknown warning `{name}` in {place}{why}{close}; warnings: {}",
        known.join(", ")
    )
}
// Every warning: its name and what it reports.
pub const WARNINGS: &[(&str, &str)] = &[
    (
        UNWRAP_PANIC,
        "`x!` aborts the transaction without an error code",
    ),
    (
        SENDER_IN_AS_CONTRACT,
        "tx.sender or contract.caller read in `as contract`, where it is the contract",
    ),
    (
        ALL_ASSETS_UNSAFE,
        "all_assets_unsafe allocation: no limit on asset outflows",
    ),
    (UNUSED_BINDING, "let or match / if let binder never read"),
    (UNUSED_PRIVATE, "private function never called"),
    (
        ALLOCATION_ID_TYPE,
        "identifiers of an nft(…) allocation of another type than those of the token",
    ),
    (
        UNCHECKED_RESPONSES,
        "list of responses left unhandled in the middle of a block",
    ),
    (
        UNCHECKED_INSERT,
        "m.insert(k, v) as a statement: nothing is written if the key exists, and nothing says so",
    ),
    (
        FOLD_ORDER,
        "fold with a function whose parameter order looks like that of a reduce",
    ),
    (
        UNREADABLE_HEIGHT,
        "block.info or block.tenure_info at the current height or later, block.burn_info after \
         the current Bitcoin block: always none",
    ),
    (
        HEIGHT_DOMAIN,
        "a height of another kind given to block.info, block.tenure_info or block.burn_info",
    ),
    (
        DEEP_NESTING,
        "function whose Clarity nests too deep for the simnet of Clarinet to deploy it",
    ),
    (UNUSED_IMPORT, "imported name never used"),
    (
        UNCHECKED_SENDER,
        "a token transfer or burn from a parameter of a public function that nothing compares \
         with the caller",
    ),
    (UNUSED_DOC, "/// doc comment that documents no declaration"),
    (
        DOC_TAG,
        "doc comment whose tag or text Lucid does not read as written: an unknown tag, prose \
         after the tags, /** */, //!",
    ),
    (
        DOC_REFERENCE,
        "doc comment whose @param, @error or [link] names nothing",
    ),
    (
        DOC_ERRORS,
        "@error list of a function that differs from the error constants it returns",
    ),
    (
        XOR_POWER,
        "`2 ^ n`, `10 ^ 6`: an exclusive or where a power (`**`) was probably meant",
    ),
    (UNUSED_ALLOW, "@allow(name) that silences no warning"),
];
// The names a parameter of an accumulator, or of an item, usually has: a function given to
// `fold` that puts them in the other order was probably written for a `reduce`.
const ACCUMULATORS: &[&str] = &[
    "acc",
    "accum",
    "accumulator",
    "total",
    "sum",
    "carry",
    "memo",
    "prev",
    "previous",
    "prior",
    "running",
    "agg",
];
const ITEMS: &[&str] = &[
    "x", "item", "element", "elem", "el", "entry", "current", "cur",
];
// The height an expression states: `block.height`, `block.tenure_height` or
// `block.burn_height`, alone or plus or minus an integer literal. Anything else says nothing:
// the warnings stay silent rather than guess.
fn height(e: &Expr) -> Option<Height> {
    let member = |x: &Expr| match &x.kind {
        ExprKind::Member(base, n) if !n.exact => match &base.kind {
            ExprKind::Namespace(root) if root == "block" => Domain::of(&n.text),
            _ => None,
        },
        _ => None,
    };
    let literal = |x: &Expr| match &x.kind {
        ExprKind::Literal(text) => text.trim_start_matches('u').parse::<i128>().ok(),
        _ => None,
    };
    if let Some(domain) = member(e) {
        return Some(Height { domain, offset: 0 });
    }
    let ExprKind::Binary(op, x, y) = &e.kind else {
        return None;
    };
    let (domain, offset) = match (op.as_str(), member(x), member(y)) {
        ("+", Some(domain), None) => (domain, literal(y)?),
        ("+", None, Some(domain)) => (domain, literal(x)?),
        ("-", Some(domain), None) => (domain, -literal(y)?),
        _ => return None,
    };
    Some(Height { domain, offset })
}
fn among(name: &str, names: &[&str]) -> bool {
    let bare = name.trim_start_matches('_').to_ascii_lowercase();
    names.contains(&bare.as_str())
}

// The kind of a height: `block.height` counts Stacks blocks, `block.tenure_height` tenures,
// `block.burn_height` Bitcoin blocks. On mainnet, the three differ.
#[derive(Clone, Copy, PartialEq)]
enum Domain {
    Stacks,
    Tenure,
    Burn,
}
impl Domain {
    fn of(member: &str) -> Option<Domain> {
        match member {
            "height" => Some(Domain::Stacks),
            "tenure_height" => Some(Domain::Tenure),
            "burn_height" => Some(Domain::Burn),
            _ => None,
        }
    }
    fn what(self) -> &'static str {
        match self {
            Domain::Stacks => "a Stacks block height",
            Domain::Tenure => "a tenure count",
            Domain::Burn => "a Bitcoin block height",
        }
    }
}
// A height whose kind the source states: a member of `block`, alone or plus or minus an integer
// literal (`block.height - 1`). `offset` is what the literal adds.
#[derive(Clone, Copy)]
struct Height {
    domain: Domain,
    offset: i128,
}
// A definition of the contract, under its published Clarity name.
struct Global {
    used: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Parameter,
    Let,
    Arm,
}
struct Binding<'a> {
    name: &'a Name,
    kind: Bound,
    used: bool,
    // The `@allow` in force where the binding is declared: they silence `unused-binding`,
    // reported once the function is walked.
    allowed: Vec<usize>,
    // `let h = block.height;`: the height it holds, and the expression it is bound to.
    height: Option<(Height, &'a Expr)>,
}
// An `@allow(name)`, and whether it silenced a warning. `outer`: the `@allow` in force where it
// stands, itself included; an `unused-allow` among them silences its own `unused-allow`.
struct Silence<'a> {
    allow: &'a Allow,
    used: bool,
    outer: Vec<usize>,
}
// Bindings in scope, by Clarity name: their index in `Lint::bindings`.
type Locals = BTreeMap<String, usize>;

struct Lint<'a> {
    typed: &'a Typed,
    globals: BTreeMap<String, Global>,
    // The key of the Lucid spelling of a definition that `@name` publishes under another
    // name: its published name (lower.rs, `define`).
    renamed: BTreeMap<String, String>,
    bindings: Vec<Binding<'a>>,
    // Every `@allow` of the contract, and those in force where the walk stands (the contract's,
    // the function's, the statements'), innermost last: indices in `silences`.
    silences: Vec<Silence<'a>>,
    allowed: Vec<usize>,
    // Depth of `as contract` bodies around the current expression.
    as_contract: usize,
    // The maps of the contract, by published name.
    maps: BTreeSet<String>,
    // The structs a type of the contract names.
    types: BTreeSet<String>,
    // The text of the contract: a warning quotes the source as written.
    source: &'a str,
    // The comments of the file that document nothing (docs.rs), and whether each one is
    // reported: by the innermost statement, function or contract that holds it.
    strays: Vec<(&'a Stray, bool)>,
    // The names that the doc comments of the file can name, and the error constants that each
    // function returns (exits.rs).
    scope: Scope,
    errors: &'a BTreeMap<String, ErrorSet>,
    // What the walk is in, a function or `init`, for the message of `unused-doc`.
    body: Option<&'static str>,
    // Whether the contract was lowered, and `deep-nesting` computed.
    lowered: bool,
    out: Vec<Diagnostic>,
}

// `deep`: the function bodies that the simnet of Clarinet cannot deploy (lower.rs); `None` when
// the contract was not lowered (v0.14: a lowering refused, its warnings computed all the same):
// `deep-nesting` is then not computed, and an `@allow(deep-nesting)` not reported as unused.
// `errors`: the error sets of its functions (exits.rs, computed by the analysis).
pub fn lint<'a>(
    module: &'a Module,
    typed: &'a Typed,
    deep: Option<&[Deep]>,
    errors: &'a BTreeMap<String, ErrorSet>,
) -> Vec<Diagnostic> {
    let lowered = deep.is_some();
    let deep = deep.unwrap_or_default();
    let mut l = Lint {
        typed,
        globals: BTreeMap::new(),
        renamed: BTreeMap::new(),
        bindings: vec![],
        silences: vec![],
        allowed: vec![],
        as_contract: 0,
        maps: BTreeSet::new(),
        types: BTreeSet::new(),
        source: &module.source,
        strays: module.strays.iter().map(|s| (s, false)).collect(),
        scope: Scope::of(module),
        errors,
        body: None,
        lowered,
        out: vec![],
    };
    for d in &module.decls {
        l.collect(d);
    }
    l.open(&module.allow);
    if let Some(doc) = &module.doc {
        l.doc(doc, &Subject::of(Documented::Contract));
    }
    let mut functions = vec![];
    for d in &module.decls {
        let mark = l.open(&d.allow);
        functions.push(l.allowed[mark..].to_vec());
        // What the imports bring is checked in its own file.
        if matches!(d.origin, Origin::Source | Origin::Header(_)) {
            l.body = match d.kind {
                DeclKind::Fn(..) => Some("a function"),
                DeclKind::Init(_) => Some("`init`"),
                _ => None,
            };
            l.declaration(d);
            l.docs(d);
            l.strays_within(d.at, d.end);
            l.body = None;
        } else if let DeclKind::Fn(..) = d.kind {
            // The copy of a function of a library (v0.23), checked in the contract as if
            // written there; its doc comments are its file's. In the library checked alone
            // (step 23i, modules.rs `alone`), its `@error` list against the errors it returns.
            l.body = Some("a function");
            l.declaration(d);
            if module.library && matches!(d.origin, Origin::Imported { .. }) {
                l.error_list(d);
            }
            l.body = None;
        }
        for nested in deep {
            l.deep(d, nested);
        }
        l.close(mark);
    }
    for (d, allowed) in module.decls.iter().zip(functions) {
        let DeclKind::Fn(visibility, n, ..) = &d.kind else {
            continue;
        };
        // An imported function never called is `unused-import`; a copied one is called.
        let copied = d.origin != Origin::Source;
        if visibility == "private"
            && !copied
            && l.globals.get(&n.clarity()).is_some_and(|g| !g.used)
        {
            let mark = l.allowed.len();
            l.allowed.extend(allowed);
            l.warn(
                UNUSED_PRIVATE,
                n.at,
                n.end(),
                format!(
                    "private function `{n}` is called nowhere in the contract; remove \
                     it, or keep it with `@allow({UNUSED_PRIVATE})`"
                ),
            );
            l.close(mark);
        }
    }
    l.strays_within(0, module.source.len());
    l.unchecked_senders(module);
    // A library checked alone (v0.23, modules.rs `alone`): its imports are its file's.
    if !module.library {
        l.unused_imports(module);
    }
    l.unused_allows();
    l.out.sort_by_key(|d| (d.at, d.end));
    l.out
}

impl<'a> Lint<'a> {
    // `deep-nesting`, for a function of the declaration `d`: Lucid, or of a `clarity` block.
    fn deep(&mut self, d: &Decl, nested: &Deep) {
        let defines = |f: &Sexp| {
            matches!(
                f.head(),
                "define-public" | "define-private" | "define-read-only"
            ) && f
                .items
                .get(1)
                .and_then(|s| s.items.first())
                .map(|n| n.text.as_str())
                == Some(nested.function.as_str())
        };
        let shown = match &d.kind {
            DeclKind::Fn(_, n, ..) if n.clarity() == nested.function => n.to_string(),
            DeclKind::Native(forms) if forms.iter().any(defines) => nested.function.clone(),
            _ => return,
        };
        let (around, limit) = match nested.weight {
            0 => ("", crate::clarity::SIMNET_DEPTH),
            1 => (
                " around a buffer or a standard principal",
                crate::clarity::SIMNET_DEPTH - 1,
            ),
            _ => (
                " around a string or a contract principal",
                crate::clarity::SIMNET_DEPTH - 2,
            ),
        };
        // The word, or the sign, the source writes there.
        let rest = self.source.get(nested.at..).unwrap_or("");
        let word = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let end = nested.at + word.max(rest.chars().next().map_or(0, char::len_utf8));
        self.warn(
            DEEP_NESTING,
            nested.at,
            end,
            format!(
                "the Clarity of `{shown}` nests {} lists deep here{around}, beyond the {limit} \
                 that the simnet of Clarinet 4.3.0 deploys in a function body (`Failed to \
                 deserialize vm.Value`); `clarinet check` and a Stacks node accept {}. To test \
                 the contract in the simnet, move part of the body into a private function",
                nested.depth,
                crate::clarity::PUBLISHED_DEPTH
            ),
        );
    }
    // `doc-tag`: the doc comment of a declaration, and those of its fields or methods.
    fn docs(&mut self, d: &Decl) {
        if let (DeclKind::Fn(_, n, params, ..), Some(doc)) = (&d.kind, &d.doc) {
            let errors = self.errors;
            let mut subject = Subject::function(Documented::Function, n, params);
            subject.errors = errors.get(&n.text);
            self.doc(doc, &subject);
            return;
        }
        let kind = match &d.kind {
            DeclKind::Const(_, _, value) => Documented::Constant {
                error: docs::is_err(value),
            },
            DeclKind::State(..) => Documented::State,
            DeclKind::Map(..) => Documented::Map,
            DeclKind::Ft(..) | DeclKind::Nft(..) => Documented::Token,
            DeclKind::Struct(..) => Documented::Struct,
            DeclKind::Alias(..) => Documented::Alias,
            DeclKind::Trait(..) => Documented::Trait,
            _ => return,
        };
        if let Some(doc) = &d.doc {
            self.doc(doc, &Subject::of(kind));
        }
        if let DeclKind::Trait(_, methods) = &d.kind {
            for ((n, params, _), doc) in methods.iter().zip(&d.members) {
                if let Some(doc) = doc {
                    self.doc(doc, &Subject::function(Documented::Method, n, params));
                }
            }
        }
        for doc in d
            .members
            .iter()
            .flatten()
            .filter(|_| kind == Documented::Struct)
        {
            self.doc(doc, &Subject::of(Documented::Field));
        }
    }
    // `doc-errors` for a function of a library checked alone.
    fn error_list(&mut self, d: &Decl) {
        let (DeclKind::Fn(_, n, params, ..), Some(doc)) = (&d.kind, &d.doc) else {
            return;
        };
        let mut subject = Subject::function(Documented::Function, n, params);
        subject.errors = self.errors.get(&n.text);
        subject.module = true;
        for f in docs::error_list_of(doc, &subject, &self.scope, self.source) {
            self.warn(f.name, f.at, f.end, f.message);
        }
    }
    fn doc(&mut self, doc: &Doc, subject: &Subject) {
        for f in docs::check(doc, subject, &self.scope, self.source) {
            self.warn(f.name, f.at, f.end, f.message);
        }
    }
    // `unused-doc` and `doc-tag` for the comments of `at..end` that document nothing, under the
    // `@allow` in force; those of a statement inside it were reported with the statement.
    fn strays_within(&mut self, at: At, end: At) {
        if self.strays.iter().all(|(_, reported)| *reported) {
            return;
        }
        for i in 0..self.strays.len() {
            let (stray, reported) = self.strays[i];
            if reported || stray.scope < at || stray.scope > end {
                continue;
            }
            self.strays[i].1 = true;
            let f = docs::stray(stray, self.body, true);
            self.warn(f.name, f.at, f.end, f.message);
        }
    }
    // `2 ^ n`, `10 ^ 6` (v0.14): `^` is an exclusive or, as in Rust, Solidity and JavaScript,
    // where a power is almost always meant (Slither's `incorrect-exp`). Reported when the left
    // operand is the literal 2 or 10, or when both operands are literals.
    fn xor_power(&mut self, e: &Expr, x: &Expr, y: &Expr) {
        let literal = |e: &Expr| match &e.kind {
            ExprKind::Literal(text) => text
                .trim_start_matches('u')
                .parse::<i128>()
                .ok()
                .filter(|_| !text.starts_with('"') && !text.starts_with("0x")),
            _ => None,
        };
        let (left, right) = (literal(x), literal(y));
        if !(matches!(left, Some(2 | 10)) || (left.is_some() && right.is_some())) {
            return;
        }
        let text = |e: &Expr| {
            let written = self.source.get(e.at..e.end).unwrap_or("…");
            written.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let (a, b) = (text(x), text(y));
        let value = match (left, right) {
            (Some(l), Some(r)) => format!(" ({})", l ^ r),
            _ => String::new(),
        };
        self.warn(
            XOR_POWER,
            e.at,
            e.end,
            format!(
                "`{a} ^ {b}` is an exclusive or{value}, not a power: for {a} to the power {b}, \
                 write `{a} ** {b}`; if the exclusive or is meant, say so with \
                 `@allow({XOR_POWER})`"
            ),
        );
    }
    fn warn(&mut self, name: &'static str, at: At, end: At, message: String) {
        let allowed = std::mem::take(&mut self.allowed);
        self.warn_under(&allowed, name, at, end, message);
        self.allowed = allowed;
    }
    // A warning where the `@allow` in force are `allowed`: the innermost one that names it
    // silences it, and is used.
    fn warn_under(
        &mut self,
        allowed: &[usize],
        name: &'static str,
        at: At,
        end: At,
        message: String,
    ) {
        let silence = allowed
            .iter()
            .rev()
            .find(|&&i| self.silences[i].allow.name == name);
        if let Some(&i) = silence {
            self.silences[i].used = true;
            return;
        }
        self.out.push(Diagnostic {
            at,
            end: end.max(at),
            message,
            severity: Severity::Warning(name),
            code: None,
        });
    }
    // Puts the `@allow` written before a contract, a function or a statement in force; `close`
    // with the mark it returns ends them.
    fn open(&mut self, allow: &'a [Allow]) -> usize {
        let mark = self.allowed.len();
        for a in allow {
            self.allowed.push(self.silences.len());
            self.silences.push(Silence {
                allow: a,
                used: false,
                outer: vec![],
            });
        }
        for &i in &self.allowed[mark..] {
            self.silences[i].outer = self.allowed.clone();
        }
        mark
    }
    fn close(&mut self, mark: usize) {
        self.allowed.truncate(mark);
    }
    // `unused-import`: a name imported that the contract never uses. A contract imported by
    // name is used when the source reads it (parser.rs); a trait when a type or `implements`
    // names it; a struct when a type names it; a constant when the contract reads it.
    fn unused_imports(&mut self, module: &'a Module) {
        for import in &module.imports {
            let mark = self.open(&import.allow);
            let mut unused: Vec<&Name> = vec![];
            if let Some(binding) = import.binding.as_ref().filter(|_| !import.used) {
                unused.push(binding);
            }
            for item in &import.items {
                let local = item.local();
                let used = match &import.from {
                    Source::Contract(_) => self.globals.get(&local.text).is_some_and(|g| g.used),
                    // A struct or a constant: `LIMITS` has the form of both.
                    Source::File(..) => {
                        let key = local.key();
                        let published = self.renamed.get(&key).cloned().unwrap_or(key);
                        self.types.contains(&local.text)
                            || self.globals.get(&published).is_some_and(|g| g.used)
                    }
                };
                if !used {
                    unused.push(local);
                }
            }
            for n in unused {
                self.warn(
                    UNUSED_IMPORT,
                    n.at,
                    n.end(),
                    format!("`{n}` is imported and never used; remove it from the import"),
                );
            }
            self.close(mark);
        }
    }
    // `unused-allow`: an `@allow(name)` written in the source that silenced nothing, as an
    // `#[expect]` of Rust. The `allow` of the manifest is not reported (docs/warnings.md).
    fn unused_allows(&mut self) {
        // A relayed lint of Clarinet is known after the validation: `relay` reports its `@allow`.
        let idle: Vec<usize> = (0..self.silences.len())
            .filter(|&i| {
                let silence = &self.silences[i];
                !silence.used
                    && silence.allow.at.is_some()
                    && !silence.allow.name.starts_with("clarinet:")
                    // Without the lowered Clarity, `deep-nesting` is not computed.
                    && (self.lowered || silence.allow.name != DEEP_NESTING)
            })
            .collect();
        // An `@allow(unused-allow)` may silence the others: it is looked at last.
        let (others, own): (Vec<usize>, Vec<usize>) = idle
            .into_iter()
            .partition(|&i| self.silences[i].allow.name != UNUSED_ALLOW);
        for i in others.into_iter().chain(own) {
            if self.silences[i].used {
                continue;
            }
            let (name, (at, end)) = {
                let a = self.silences[i].allow;
                (a.name.clone(), a.at.unwrap())
            };
            let outer = std::mem::take(&mut self.silences[i].outer);
            let outer: Vec<usize> = outer.into_iter().filter(|&j| j != i).collect();
            self.warn_under(
                &outer,
                UNUSED_ALLOW,
                at,
                end,
                format!(
                    "`@allow({name})` silences no warning where it is written: remove \
                     it. An @allow without purpose would later silence, unreviewed, a \
                     new warning"
                ),
            );
        }
    }
    // Same keys as lower.rs: published names, a `use` alias as written.
    fn collect(&mut self, d: &Decl) {
        use DeclKind::*;
        let mut define = |n: &Name| {
            if n.key() != n.clarity() {
                self.renamed.insert(n.key(), n.clarity());
            }
            self.globals
                .entry(n.clarity())
                .or_insert(Global { used: false });
        };
        match &d.kind {
            Map(n, ..) => {
                define(n);
                self.maps.insert(n.clarity());
            }
            Const(n, ..) | State(n, ..) | Ft(n, _) | Nft(n, _) | Fn(_, n, ..) | Trait(n, _) => {
                define(n)
            }
            Use(n, _) => {
                self.globals
                    .entry(n.text.clone())
                    .or_insert(Global { used: false });
            }
            Struct(..) | Alias(..) | Implements(_) | Contract(..) | Init(_) => {}
            // A property or an invariant (v0.20): nothing calls it.
            Property(..) | Invariant(..) => {}
            Native(forms) => {
                for f in forms {
                    let Some(arg) = f.items.get(1) else { continue };
                    let name = match f.head() {
                        "define-public" | "define-private" | "define-read-only" => {
                            match arg.items.first() {
                                Some(n) => &n.text,
                                None => continue,
                            }
                        }
                        head if head.starts_with("define-") || head == "use-trait" => &arg.text,
                        _ => continue,
                    };
                    if f.head() == "define-map" {
                        self.maps.insert(name.clone());
                    }
                    self.globals
                        .entry(name.clone())
                        .or_insert(Global { used: false });
                }
            }
        }
    }
    fn declaration(&mut self, d: &'a Decl) {
        use DeclKind::*;
        let empty = Locals::new();
        match &d.kind {
            Const(_, annotation, init) => {
                if let Some(t) = annotation {
                    self.ty(t);
                }
                self.expr(init, &empty);
            }
            State(_, t, init) => {
                self.ty(t);
                self.expr(init, &empty);
            }
            Map(_, key, value) => {
                self.ty(key);
                self.ty(value);
            }
            Ft(_, supply) => {
                if let Some(init) = supply {
                    self.expr(init, &empty);
                }
            }
            Nft(_, t) => self.ty(t),
            Struct(_, fields) => self.fields(fields),
            Alias(_, t) => self.ty(t),
            Fn(_, _, params, result, body) => {
                let first = self.bindings.len();
                let mut locals = Locals::new();
                for (n, t) in params {
                    self.ty(t);
                    self.bind(&mut locals, n, Bound::Parameter);
                }
                self.ty(result);
                self.block(body, &locals);
                self.unused(first);
            }
            // The code run at deployment (v0.18): a function called there is used.
            Init(body) | Invariant(_, body) => {
                let first = self.bindings.len();
                self.block(body, &Locals::new());
                self.unused(first);
            }
            // A property (v0.20): its parameters are generated, read or not.
            Property(_, params, body) => {
                let first = self.bindings.len();
                let mut locals = Locals::new();
                for (n, t) in params {
                    self.ty(t);
                    self.bind(&mut locals, n, Bound::Parameter);
                }
                self.block(body, &locals);
                self.unused(first);
            }
            Trait(_, methods) => {
                for (_, params, result) in methods {
                    for (_, t) in params {
                        self.ty(t);
                    }
                    self.ty(result);
                }
            }
            Implements(_) => {
                // `contract X implements Alias`: the imported trait is used.
                if let Origin::Header(Some(alias)) = &d.origin {
                    if let Some(global) = self.globals.get_mut(alias) {
                        global.used = true;
                    }
                }
            }
            Use(..) | Contract(..) => {}
            Native(forms) => {
                for f in forms {
                    self.native(f, &empty);
                }
            }
        }
    }
    // The fields of a structure or of a tuple type, declared in Lucid.
    fn fields(&mut self, fields: &Fields) {
        for (_, t) in fields.iter() {
            self.ty(t);
        }
    }
    // The bindings of a function that nothing reads.
    fn unused(&mut self, first: usize) {
        let idle: Vec<(&'a Name, Vec<usize>)> = self.bindings[first..]
            .iter()
            .filter(|b| !b.used && b.kind != Bound::Parameter && !b.name.text.starts_with('_'))
            .map(|b| (b.name, b.allowed.clone()))
            .collect();
        for (n, allowed) in idle {
            self.warn_under(
                &allowed,
                UNUSED_BINDING,
                n.at,
                n.end(),
                format!(
                    "`{n}` is never read; to ignore the value on purpose, write \
                     `_{n}` or `_`",
                    n = n.text
                ),
            );
        }
        self.bindings.truncate(first);
    }
    fn bind(&mut self, locals: &mut Locals, n: &'a Name, kind: Bound) {
        if n.placeholder() {
            return;
        }
        locals.insert(n.key(), self.bindings.len());
        self.bindings.push(Binding {
            name: n,
            kind,
            used: false,
            allowed: self.allowed.clone(),
            height: None,
        });
    }
    // A name of the source used as a value, a callee, a receiver or a storage: the rules
    // of `Lower::resolve`, which refuses a spelling that is not the declared one. What it
    // names is used.
    fn reference(&mut self, n: &Name, locals: &Locals) {
        let key = n.key();
        if let Some(&index) = locals.get(&key).filter(|_| !n.exact) {
            self.bindings[index].used = true;
            return;
        }
        let published = self.renamed.get(&key).cloned().unwrap_or(key);
        if let Some(global) = self.globals.get_mut(&published) {
            global.used = true;
        }
    }
    // `Trait<alias>` refers to a trait of the contract.
    fn ty(&mut self, t: &Type) {
        match t {
            // The alias of a `use` is a type name, found as written.
            Type::Trait(n) => match self.globals.get_mut(&n.text) {
                Some(global) if !n.exact => global.used = true,
                _ => self.reference(n, &Locals::new()),
            },
            Type::Form(_, args) => args.iter().for_each(|t| self.ty(t)),
            Type::Tuple(fields) => self.fields(fields),
            Type::Named(n) | Type::Alias(n) => {
                self.types.insert(n.clone());
            }
            Type::Bound(_) => {}
        }
    }
    // A Clarity fragment reads the bindings and calls the functions it names.
    // A form of a `clarity` block, its tuples split as `lucidc import` reads a source (step
    // 17i): `{a: x, b: y}` reads `x` and `y`, which the reader of blocks keeps as `x,` and `y`.
    fn native(&mut self, form: &Sexp, locals: &Locals) {
        self.native_split(&crate::lexer::split(form.clone()), locals);
    }
    fn native_split(&mut self, form: &Sexp, locals: &Locals) {
        if form.items.is_empty() {
            // `<Alias>`: a trait reference.
            let text = form
                .text
                .strip_prefix('<')
                .and_then(|t| t.strip_suffix('>'))
                .unwrap_or(&form.text);
            if let Some(&index) = locals.get(text) {
                self.bindings[index].used = true;
            } else if let Some(global) = self.globals.get_mut(text) {
                global.used = true;
            }
        }
        for item in &form.items {
            self.native_split(item, locals);
        }
    }
    fn block(&mut self, b: &'a Block, parent: &Locals) {
        let mut locals = parent.clone();
        for (i, s) in b.stmts.iter().enumerate() {
            // `@allow(…)` before a statement: in force in the statement and its blocks.
            let mark = self.open(b.allowed(i));
            match s {
                Stmt::Let(_, n, annotation, e) => {
                    if let Some(t) = annotation {
                        self.ty(t);
                    }
                    self.expr(e, &locals);
                    let first = self.bindings.len();
                    self.bind(&mut locals, n, Bound::Let);
                    if let Some(binding) = self.bindings.get_mut(first) {
                        binding.height = height(e).map(|h| (h, e));
                    }
                }
                Stmt::Store(_, place, _, e) => {
                    self.expr(place, &locals);
                    self.expr(e, &locals);
                }
                Stmt::Require(_, test, exit) => {
                    self.expr(test, &locals);
                    self.expr(exit, &locals);
                }
                Stmt::If(cond) => self.conditional(cond, &locals),
                Stmt::Eval(e) => {
                    self.expr(e, &locals);
                    self.unchecked(e);
                    self.unchecked_insert(e, &locals);
                }
                Stmt::Check(_, _, test) => self.expr(test, &locals),
            }
            if self.strays.iter().any(|(_, reported)| !reported) {
                let (at, end) = statement_span(s);
                self.strays_within(at, end);
            }
            self.close(mark);
        }
        let mark = self.open(b.allowed(b.stmts.len()));
        self.expr(&b.tail, &locals);
        self.strays_within(b.tail.at, b.tail.end);
        self.close(mark);
    }
    // `xs.map(pay);` where `pay` gives a response: Clarity refuses a response left in a
    // block, not a list of them. The failures of the function would go unnoticed.
    fn unchecked(&mut self, e: &Expr) {
        let ty = self.typed.of(e);
        let Ty::List(item, _) = ty.shape().0 else {
            return;
        };
        if !item.is_response() {
            return;
        }
        let message = format!(
            "this statement returns a list of responses, of type {ty}, that nothing handles: an \
             err(…) returned for an element would go unnoticed, without aborting the transaction. \
             Reduce the list with `.fold(f, ok(true))`, where f keeps the first error, then \
             handle the result with `?`; to ignore it on purpose, `let _ = … ;`"
        );
        self.warn(UNCHECKED_RESPONSES, e.at, e.end, message);
    }
    // `m.insert(k, v);`: `map-insert` writes nothing when the key is present, and its result,
    // `false` then, is the only sign of it. Left in a block, the write may be lost unnoticed.
    fn unchecked_insert(&mut self, e: &Expr, locals: &Locals) {
        let ExprKind::Call(target, args) = &e.kind else {
            return;
        };
        let ExprKind::Member(map, method) = &target.kind else {
            return;
        };
        let ExprKind::Name(m) = &map.kind else { return };
        // The rules of `Lower::resolve`: a binding first, then a definition.
        let published = if m.exact {
            m.text.clone()
        } else {
            let key = m.key();
            if locals.contains_key(&key) {
                return;
            }
            self.renamed.get(&key).cloned().unwrap_or(key)
        };
        if method.exact || method.text != "insert" || !self.maps.contains(&published) {
            return;
        }
        let written = |x: &Expr| {
            let text = self.source.get(x.at..x.end).unwrap_or("…");
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let (k, v) = match args.as_slice() {
            [k, v] => (written(k), written(v)),
            _ => return,
        };
        let call = written(e);
        let message = format!(
            "`{call}` writes nothing if the key already exists, and its result (false in that case) \
             is ignored. To write in every case: `{m}[{k}] = {v};`; to require a new \
             key: `require({call}, ERR)`; to ignore it on purpose: `let _ = {call};`"
        );
        self.warn(UNCHECKED_INSERT, e.at, e.end, message);
    }
    fn arm(&mut self, arm: &'a BoundArm, locals: &Locals) {
        let mut inside = locals.clone();
        self.bind(&mut inside, &arm.name, Bound::Arm);
        self.block(&arm.body, &inside);
    }
    fn conditional(&mut self, cond: &'a Cond, locals: &Locals) {
        let mut inside = locals.clone();
        let mut other = locals.clone();
        match &cond.test {
            Test::Bool(test) => self.expr(test, locals),
            Test::Let {
                binding,
                subject,
                other: binder,
                ..
            } => {
                self.expr(subject, locals);
                self.bind(&mut inside, binding, Bound::Arm);
                if let Some(binder) = binder {
                    self.bind(&mut other, binder, Bound::Arm);
                }
            }
        }
        self.block(&cond.then, &inside);
        match &cond.otherwise {
            None => {}
            Some(Else::Block(b)) => self.block(b, &other),
            Some(Else::If(next)) => self.conditional(next, &other),
        }
    }
    fn expr(&mut self, e: &'a Expr, locals: &Locals) {
        use ExprKind::*;
        match &e.kind {
            Namespace(_) | Literal(_) | Path(_) | Intrinsic(_) => {}
            Name(n) => self.reference(n, locals),
            Native(t, form) => {
                self.ty(t);
                self.native(form, locals);
            }
            Decode(t, buffer) => {
                self.ty(t);
                self.expr(buffer, locals);
            }
            Member(x, n) => match &x.kind {
                Namespace(root) => self.context(e, root, n),
                Call(target, args) => {
                    self.expr(x, locals);
                    if let (Some((_, row)), [at]) = (block_family(target), args.as_slice()) {
                        self.block_height(e, row, at, locals);
                    }
                }
                _ => self.expr(x, locals),
            },
            Index(x, k) => {
                self.expr(x, locals);
                self.expr(k, locals);
            }
            Call(target, args) => {
                match &target.kind {
                    // The method is not a field; the receiver is read.
                    Member(x, _) if !matches!(x.kind, Namespace(_)) => self.expr(x, locals),
                    Member(..) => {}
                    _ => self.expr(target, locals),
                }
                for a in args {
                    self.expr(a, locals);
                }
                if let Some(f) = args.first() {
                    self.fold_order(e, f);
                }
            }
            Unary(_, x) | Try(x) => self.expr(x, locals),
            Force(x) => {
                self.expr(x, locals);
                // A response whose error type is `none` comes from a function that returns no
                // `err` (Clarity infers the type of the results from the body): `x!` cannot abort
                // on its error side (v0.15). `r.err()!` aborts on the other side, `ok(…)`.
                let side = crate::lower::side_call(x);
                if side.is_none() {
                    if let Ty::Response(_, err) = self.typed.of(x).shape().0 {
                        if matches!(**err, Ty::No) {
                            return;
                        }
                    }
                }
                // `r.err()!` (v0.14) aborts on the other side.
                let (written, absent, instead) = match side {
                    Some((_, true)) => ("`.err()!`", "ok(…)", "`.err() ?? return e` or `match`"),
                    _ => (
                        "`!`",
                        "none or err(…)",
                        "`?? return err(…)`, `?` or `match`",
                    ),
                };
                self.warn(
                    UNWRAP_PANIC,
                    e.at,
                    e.end,
                    format!(
                        "{written} aborts the transaction without an error code if the value is \
                         {absent}: the caller will not know why. Prefer {instead}; if the \
                         failure is impossible, say so with `@allow({UNWRAP_PANIC})`"
                    ),
                );
            }
            List(items) => items.iter().for_each(|x| self.expr(x, locals)),
            Binary(op, x, y) => {
                self.expr(x, locals);
                self.expr(y, locals);
                if op == "^" {
                    self.xor_power(e, x, y);
                }
            }
            Unwrap(x, y) => {
                self.expr(x, locals);
                self.expr(y, locals);
            }
            Branch(test, then, other) => {
                self.expr(test, locals);
                self.block(then, locals);
                self.block(other, locals);
            }
            Match(subject, arms, _) => {
                self.expr(subject, locals);
                match arms.as_ref() {
                    MatchArms::Optional { some, none } => {
                        self.arm(some, locals);
                        self.block(none, locals);
                    }
                    MatchArms::Response { ok, err } => {
                        self.arm(ok, locals);
                        self.arm(err, locals);
                    }
                }
            }
            Tuple(fields) => fields.iter().for_each(|(_, x)| self.expr(x, locals)),
            Spread(base, fields, last) => {
                for x in spread_parts(base, fields, *last) {
                    self.expr(x, locals);
                }
            }
            Assets(scope) => self.assets(scope, locals),
        }
    }
    // `block.info(h).time` where the source states the kind of `h`, directly or through a `let`:
    // the current block or a later one is never readable (`unreadable-height`), and each
    // family takes one kind of height (`height-domain`).
    fn block_height(&mut self, read: &Expr, family: &Family, arg: &'a Expr, locals: &Locals) {
        let (direct, alias) = match &arg.kind {
            ExprKind::Name(n) if !n.exact => match locals.get(&n.key()) {
                Some(&i) => match self.bindings[i].height {
                    Some((h, init)) => (h, Some(init)),
                    None => return,
                },
                None => return,
            },
            _ => match height(arg) {
                Some(h) => (h, None),
                None => return,
            },
        };
        let text = |x: &Expr| {
            let text = self.source.get(x.at..x.end).unwrap_or("…");
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let (name, _, parameter) = *family;
        let expected = if name == "burn_info" {
            Domain::Burn
        } else {
            Domain::Stacks
        };
        let subject = match alias {
            Some(init) => format!(
                "`{}`, where `{}` is bound to `{}`,",
                text(read),
                text(arg),
                text(init)
            ),
            None => format!("`{}`", text(read)),
        };
        if direct.domain == expected {
            let message = match expected {
                Domain::Burn if direct.offset > 0 => format!(
                    "{subject} is always none: Clarity reads only the Bitcoin blocks up to the \
                     current one, `block.burn_height`"
                ),
                Domain::Stacks if direct.offset >= 0 => format!(
                    "{subject} is always none: Clarity reads only the blocks before the current \
                     one, whose heights are below `block.height`{}; the last readable block is \
                     `block.height - 1`",
                    if name == "info" {
                        ". The time of the current block is `block.time`"
                    } else {
                        ""
                    }
                ),
                _ => return,
            };
            self.warn(UNREADABLE_HEIGHT, arg.at, arg.end, message);
            return;
        }
        let shown = match alias {
            Some(init) => format!("`{}`, bound to `{}`,", text(arg), text(init)),
            None => format!("`{}`", text(arg)),
        };
        let advice = match (expected, direct.domain) {
            (Domain::Stacks, Domain::Tenure) => {
                ". The two differ on mainnet, where a tenure holds several blocks"
            }
            (Domain::Stacks, _) => ". For a Bitcoin block, read `block.burn_info(burn_height)`",
            (_, Domain::Stacks) => {
                ". For the Bitcoin block of a Stacks block, read \
                 `block.tenure_info(height).burnchain_header_hash`"
            }
            _ => "",
        };
        let example = match expected {
            Domain::Burn => "`block.burn_height`",
            _ => "`block.height - 1`",
        };
        self.warn(
            HEIGHT_DOMAIN,
            arg.at,
            arg.end,
            format!(
                "{shown} is {}, but `block.{name}({parameter})` takes {}, such as {example}{advice}",
                direct.domain.what(),
                expected.what()
            ),
        );
    }
    // `tx.sender` and `contract.caller` inside `as contract`: both are the contract there.
    fn context(&mut self, e: &Expr, root: &str, n: &Name) {
        if self.as_contract == 0 {
            return;
        }
        let written = match (root, n.text.as_str()) {
            ("tx", "sender") => "tx.sender",
            ("contract", "caller") => "contract.caller",
            _ => return,
        };
        self.warn(
            SENDER_IN_AS_CONTRACT,
            e.at,
            e.end,
            format!(
                "in the body of `as contract`, {written} is the contract itself, not \
                 the caller. For the caller, bind it before the block (`let caller = \
                 {written};`); for the contract, write contract.self"
            ),
        );
    }
    // `nft(token, [1, 2])` on a `NonFungible<uint>`: Clarity accepts identifiers of any type,
    // and an allowance whose identifiers have another type than the token covers nothing.
    fn allocation_ids(&mut self, ids: &Expr) {
        let Some((token, wanted)) = self.typed.token_ids(ids) else {
            return;
        };
        let Ty::List(item, _) = self.typed.of(ids).shape().0 else {
            return;
        };
        if join(wanted, item).is_some() {
            return;
        }
        let literals = matches!(&ids.kind, ExprKind::List(items) if !items.is_empty()
            && items.iter().all(|x| matches!(&x.kind, ExprKind::Literal(text)
                if text.bytes().all(|c| c.is_ascii_digit()))));
        let advice = match (wanted, &ids.kind) {
            (Ty::Uint, ExprKind::List(items)) if literals => {
                let suffixed: Vec<String> = items
                    .iter()
                    .map(|x| match &x.kind {
                        ExprKind::Literal(text) => format!("{text}u"),
                        _ => unreachable!(),
                    })
                    .collect();
                format!(
                    ". A literal without suffix is an int here, as Clarity accepts \
                     identifiers of any type: write `[{}]`",
                    suffixed.join(", ")
                )
            }
            _ => String::new(),
        };
        let message = format!(
            "the identifiers of this allocation are of type {item}, but the token `{token}` \
             is a NonFungible<{wanted}>: no identifier can match, the allocation \
             lets no token out{advice}"
        );
        self.warn(ALLOCATION_ID_TYPE, ids.at, ids.end, message);
    }
    // `xs.fold(f, initial)`: Clarity calls `f(item, accumulator)`, the reverse of a `reduce`.
    // Reported when the reverse order would compile too, and the names of the parameters, or
    // the native function, say that it was meant (repro 36).
    fn fold_order(&mut self, call: &Expr, f: &Expr) {
        let Some(order) = self.typed.fold_order(f) else {
            return;
        };
        let written = |x: &Expr| {
            let text = self.source.get(x.at..x.end).unwrap_or("…");
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let message = match order {
            FoldOrder::Reversible {
                function,
                first: (n0, t0),
                second: (n1, t1),
            } => {
                let why = if among(n0, ACCUMULATORS) {
                    format!("its first parameter is named `{n0}`")
                } else if among(n1, ITEMS) {
                    format!("its second parameter is named `{n1}`")
                } else {
                    return;
                };
                let types = if t0 == t1 {
                    format!("Both have the type {t0}")
                } else {
                    "The reverse order type-checks too".to_owned()
                };
                format!(
                    "`{function}` is called as {function}(element, accumulator), but {why}: \
                     Clarity passes the element first, the reverse of reduce. {types}: \
                     the swap compiles. Declare `fn {function}({n1}: {t1}, {n0}: {t0})`, or \
                     @allow({FOLD_ORDER})"
                )
            }
            FoldOrder::Native(name, item) => {
                let ExprKind::Call(_, args) = &call.kind else {
                    return;
                };
                let initial = written(&args[1]);
                let (computed, function, body) = match name.as_str() {
                    "-" => (format!("xₙ - (… - (x₁ - {initial}))"), "minus", "acc - n"),
                    "/" => (format!("xₙ / (… / (x₁ / {initial}))"), "divided", "acc / n"),
                    "mod" => (
                        format!("xₙ % (… % (x₁ % {initial}))"),
                        "remainder",
                        "acc % n",
                    ),
                    "pow" => (
                        format!("xₙ ** (… ** (x₁ ** {initial}))"),
                        "power",
                        "acc ** n",
                    ),
                    "bit-shift-left" => (
                        format!("xₙ << (… << (x₁ << {initial}))"),
                        "shifted",
                        "acc << n",
                    ),
                    _ => (
                        format!("xₙ >> (… >> (x₁ >> {initial}))"),
                        "shifted",
                        "acc >> n",
                    ),
                };
                format!(
                    "`{}` computes {computed}: Clarity passes the element first, the reverse of \
                     reduce. For the other order, write a function `fn {function}(n: {item}, \
                     acc: {item}): {item} {{ return {body}; }}`; otherwise @allow({FOLD_ORDER})",
                    written(call)
                )
            }
        };
        self.warn(FOLD_ORDER, f.at, f.end, message);
    }
    fn assets(&mut self, scope: &'a AssetScope, locals: &Locals) {
        if let Some(owner) = &scope.owner {
            self.expr(owner, locals);
        }
        for a in &scope.allowances {
            if a.name.text == "all_assets_unsafe" {
                self.warn(
                    ALL_ASSETS_UNSAFE,
                    a.name.at,
                    a.name.end(),
                    format!(
                        "`all_assets_unsafe` lets the block move out all the assets of the \
                         contract, without limit: the protection of `as contract` is gone. \
                         List the allocations (stx(…), ft(…), nft(…)); if this is intended, \
                         say so with `@allow({ALL_ASSETS_UNSAFE})`"
                    ),
                );
            }
            for arg in a.args.iter().flatten() {
                self.expr(arg, locals);
            }
            if let Some(ids) = a.args.as_ref().and_then(|args| args.last()) {
                self.allocation_ids(ids);
            }
        }
        // Only `as contract` changes the sender; `restrict assets` keeps it.
        let switched = usize::from(scope.owner.is_none());
        self.as_contract += switched;
        self.block(&scope.body, locals);
        self.as_contract -= switched;
    }
}

// `unchecked-sender`: `t.transfer(amount, sender, recipient)` and `t.burn(amount, owner)` on a
// token of the contract take the tokens of whatever principal they are given: `ft-transfer?`,
// `nft-transfer?`, `ft-burn?` and `nft-burn?` do not require it to be `tx-sender`, unlike
// `stx-transfer?` (verified in simnet: another account moves and burns the tokens of a holder).
// A public function whose sender is one of its parameters, or a binding of it, lets anyone move
// anyone's tokens, unless a guard checks the caller first. Clarity leaves the authorisation to
// the contract (the holder itself, an allowance, a controller, an admin): the warning looks for
// the hole only, an operation that no check of the caller guards.
//
// A guard is a condition evaluated before the operation, on its path: `require(c, e)`, the
// test of a statement `if` one of whose branches returns, the test of an `if`, `if let` or
// `match` around the operation, the operand of `?`, `?? return` or `!` in an earlier
// statement. Each operand of `&&` is a guard of its own. A guard checks the caller when it
// names `tx.sender`, `contract.caller`, a binding of one of them or of a value computed from
// them and no parameter (`let admin = admins[contract.caller] ?? false;`), or calls a function
// of the contract whose body reads one of them, all outside `as contract`. Such a guard covers
// the parameters it names (or a binding of them): a check of the sender, whatever its form
// (`sender == tx.sender`, `tx.sender == sender || contract.caller == sender`, an allowance read
// at `{ owner: sender, spender: tx.sender }`). If it names no parameter, it is a role check
// (`contract.caller == CONTROLLER`, a data variable, `admins[contract.caller]`, `is_admin()`),
// which covers them all; but in the operand of an exit, a call of another contract restricts
// nobody (`vault.deposit(tx.sender)?`), so the caller it is given makes no role check. A field
// of a parameter (`args.owner`) names the parameter; a binding of a value computed from
// parameters (`let o = owners[id] ?? return …;`), even with the caller, names one and covers
// none, so that a guard comparing the caller with it is neither a check of the sender nor a
// role check. A transfer, a burn or a mint is not a check, even if it names both.
//
// A private function is summarised: the parameters that reach the sender of a token operation
// without such a guard in its body. A public function that gives it a parameter of its own,
// unchecked, is reported at the argument; so is a list parameter given to `map`, `filter` or
// `fold` with such a function. Not followed: a field of a parameter (`args.sender`) or a value
// computed from it as a sender, a `clarity` block, a check written after the operation.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    // A parameter of the function walked, by its index.
    Param(usize),
    // A value computed from a parameter: not a sender, but not a role either.
    Derived,
    // `tx.sender` or `contract.caller`, outside `as contract`, or a value computed from it and
    // from no parameter (`admins[contract.caller] ?? false`).
    Caller,
    Other,
}
type Holds = BTreeMap<String, Held>;
// A parameter of a private function that reaches the sender of a token operation unchecked.
struct Sink {
    param: usize,
    // The operation as written, its line, what it does to its sender.
    call: String,
    line: usize,
    verb: &'static str,
    // The private functions the parameter goes through first, after the one summarised: their
    // name and line.
    through: Vec<(String, usize)>,
}
// What one function gives: in a public function, the operations it reaches unchecked; in a
// private one, its sinks.
struct Found<'a> {
    param: usize,
    // The sender as written, its position.
    at: At,
    end: At,
    written: String,
    // Through a private function: its name and line, then the sink.
    via: Option<(String, usize, Rc<Sink>)>,
    call: String,
    line: usize,
    verb: &'static str,
    // The `@allow` in force at the operation or the call, in the function: innermost last.
    allows: Vec<&'a Allow>,
}
struct Senders<'a, 'l> {
    lint: &'l Lint<'a>,
    module: &'a Module,
    tokens: BTreeSet<String>,
    functions: BTreeMap<String, &'a Decl>,
    mentions: BTreeMap<String, bool>,
    sinks: BTreeMap<String, Rc<Vec<Rc<Sink>>>>,
    visiting: BTreeSet<String>,
    // The `@allow(unchecked-sender)` that silenced a sink of a private function.
    silencers: Vec<&'a Allow>,
}
// What a condition or a bound value names (`Senders::names`).
#[derive(Default)]
struct Named {
    params: BTreeSet<usize>,
    // A value computed from a parameter.
    derived: bool,
    caller: bool,
    // The caller named outside the calls of other contracts.
    restricts: bool,
}
// The walk of one function.
struct Walk<'a> {
    // The number of its parameters, which a role check covers.
    params: usize,
    allows: Vec<&'a Allow>,
    as_contract: usize,
    found: Vec<Found<'a>>,
}
impl<'a> Senders<'a, '_> {
    fn line(&self, at: At) -> usize {
        line_at(&self.module.source, &self.module.files(), at)
    }
    fn written(&self, x: &Expr) -> String {
        let text = self.module.source.get(x.at..x.end).unwrap_or("…");
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    fn published(&self, n: &Name) -> String {
        if n.exact {
            return n.text.clone();
        }
        let key = n.key();
        self.lint.renamed.get(&key).cloned().unwrap_or(key)
    }
    // The function of the contract that a call names, if no binding takes the name.
    fn function(&self, target: &Expr, scope: &Holds) -> Option<&'a Decl> {
        let ExprKind::Name(n) = &target.kind else {
            return None;
        };
        if !n.exact && scope.contains_key(&n.key()) {
            return None;
        }
        self.functions.get(&self.published(n)).copied()
    }
    // Whether the body of a function of the contract reads the caller, itself or through the
    // functions it calls, outside `as contract`.
    fn mentions(&mut self, name: &str) -> bool {
        if let Some(&known) = self.mentions.get(name) {
            return known;
        }
        let Some(d) = self.functions.get(name).copied() else {
            return false;
        };
        if !self.visiting.insert(format!("mentions {name}")) {
            return false;
        }
        let DeclKind::Fn(_, _, _, _, body) = &d.kind else {
            return false;
        };
        let mut calls = vec![];
        let mut caller = false;
        let mut switched = vec![];
        visit_block(body, &mut |e| {
            if switches(e, &mut switched) {
                return;
            }
            match &e.kind {
                ExprKind::Member(base, n) => {
                    if let ExprKind::Namespace(root) = &base.kind {
                        caller |= is_caller(root, n);
                    }
                }
                ExprKind::Call(target, _) => {
                    if let ExprKind::Name(n) = &target.kind {
                        calls.push(n.clone());
                    }
                }
                _ => {}
            }
        });
        let known = caller
            || calls.iter().any(|n| {
                let callee = self.published(n);
                self.functions.contains_key(&callee) && self.mentions(&callee)
            });
        self.visiting.remove(&format!("mentions {name}"));
        self.mentions.insert(name.to_owned(), known);
        known
    }
    // What an expression names: the parameters, a value computed from one, the caller, and
    // whether it names the caller outside the calls of other contracts. In `as contract`,
    // `tx.sender`, `contract.caller` and the functions that read them give the contract; a
    // binding keeps the value it was given.
    fn names(&mut self, e: &Expr, scope: &Holds, walk: &Walk) -> Named {
        let mut named = Named::default();
        let mut calls = vec![];
        let mut switched = vec![];
        let mut foreign: Vec<(At, At)> = vec![];
        visit(e, &mut |x| {
            let contract = walk.as_contract > 0 || switches(x, &mut switched);
            let outside = !foreign.iter().any(|&(at, end)| at <= x.at && x.at < end);
            if self.external(x) {
                foreign.push((x.at, x.end));
            }
            match &x.kind {
                ExprKind::Name(n) if !n.exact => match scope.get(&n.key()) {
                    Some(Held::Param(i)) => {
                        named.params.insert(*i);
                    }
                    Some(Held::Derived) => named.derived = true,
                    Some(Held::Caller) => {
                        named.caller = true;
                        named.restricts |= outside;
                    }
                    _ => {}
                },
                ExprKind::Member(base, n) if !contract => {
                    if let ExprKind::Namespace(root) = &base.kind {
                        if is_caller(root, n) {
                            named.caller = true;
                            named.restricts |= outside;
                        }
                    }
                }
                ExprKind::Call(target, _) if !contract => calls.push((&**target, outside)),
                _ => {}
            }
        });
        for (target, outside) in calls {
            if named.restricts {
                break;
            }
            if let Some(d) = self.function(target, scope) {
                let DeclKind::Fn(_, n, ..) = &d.kind else {
                    continue;
                };
                if self.mentions(&n.clarity()) {
                    named.caller = true;
                    named.restricts |= outside;
                }
            }
        }
        named
    }
    // Whether `x` calls a function of another contract: on a contract imported by name, a
    // contract literal or a trait.
    fn external(&self, x: &Expr) -> bool {
        let ExprKind::Call(target, _) = &x.kind else {
            return false;
        };
        let ExprKind::Member(receiver, _) = &target.kind else {
            return false;
        };
        matches!(receiver.kind, ExprKind::Path(_))
            || matches!(
                self.lint.typed.of(receiver).shape().0,
                Ty::Contract(_) | Ty::Trait(_)
            )
    }
    // The parameters that a condition checks, if it names the caller: those it names, or all of
    // them if it names none (a role check). A value computed from a parameter is named but
    // covers nothing. Each operand of `&&` is a condition of its own. In the operand of an exit
    // (`exit`), a call of another contract restricts nobody: the caller it is given makes no
    // role check.
    fn relates(&mut self, e: &Expr, scope: &Holds, walk: &Walk, exit: bool) -> BTreeSet<usize> {
        if let ExprKind::Binary(op, x, y) = &e.kind {
            if op == "&&" {
                let mut out = self.relates(x, scope, walk, exit);
                out.extend(self.relates(y, scope, walk, exit));
                return out;
            }
        }
        let named = self.names(e, scope, walk);
        let role = if exit { named.restricts } else { named.caller };
        if !named.caller {
            BTreeSet::new()
        } else if !named.params.is_empty() || named.derived {
            named.params
        } else if role {
            (0..walk.params).collect()
        } else {
            BTreeSet::new()
        }
    }
    // The guards that the exits of an expression make: the operands of `?`, `?? return` and `!`,
    // which leave the function when they fail. An asset operation is not a check.
    fn exits(&mut self, e: &Expr, scope: &Holds, walk: &Walk) -> BTreeSet<usize> {
        let mut operands = vec![];
        visit(e, &mut |x| match &x.kind {
            ExprKind::Try(y) | ExprKind::Force(y) | ExprKind::Unwrap(y, _) => operands.push(&**y),
            _ => {}
        });
        let mut out = BTreeSet::new();
        for y in operands {
            let operation = matches!(&y.kind, ExprKind::Call(target, _)
                if matches!(&target.kind, ExprKind::Member(_, m)
                    if !m.exact && matches!(m.text.as_str(), "transfer" | "transfer_memo" | "burn" | "mint")))
                || matches!(y.kind, ExprKind::Assets(_));
            if !operation {
                out.extend(self.relates(y, scope, walk, true));
            }
        }
        out
    }
    // The sinks of a private function, computed once.
    fn summary(&mut self, name: &str) -> Rc<Vec<Rc<Sink>>> {
        if let Some(known) = self.sinks.get(name) {
            return known.clone();
        }
        let Some(d) = self.functions.get(name).copied() else {
            return Rc::default();
        };
        let DeclKind::Fn(visibility, ..) = &d.kind else {
            return Rc::default();
        };
        if visibility != "private" || !self.visiting.insert(name.to_owned()) {
            return Rc::default();
        }
        let walk = self.walk(d);
        self.visiting.remove(name);
        let mut sinks = vec![];
        for f in walk.found {
            // Silenced in the function, the callers are trusted: no sink.
            let silencer = self
                .module
                .allow
                .iter()
                .chain(f.allows.iter().copied())
                .rev()
                .find(|a| a.name == UNCHECKED_SENDER);
            if let Some(allow) = silencer {
                self.silencers.push(allow);
                continue;
            }
            let mut through = vec![];
            let (call, line, verb) = match &f.via {
                Some((callee, at_line, sink)) => {
                    through.push((callee.clone(), *at_line));
                    through.extend(sink.through.iter().cloned());
                    (sink.call.clone(), sink.line, sink.verb)
                }
                None => (f.call.clone(), f.line, f.verb),
            };
            sinks.push(Rc::new(Sink {
                param: f.param,
                call,
                line,
                verb,
                through,
            }));
        }
        let sinks = Rc::new(sinks);
        self.sinks.insert(name.to_owned(), sinks.clone());
        sinks
    }
    // Walks a public or private function, its parameters held as themselves.
    fn walk(&mut self, d: &'a Decl) -> Walk<'a> {
        let DeclKind::Fn(_, _, params, _, body) = &d.kind else {
            unreachable!()
        };
        let mut scope = Holds::new();
        for (i, (n, _)) in params.iter().enumerate() {
            if !n.placeholder() {
                scope.insert(n.key(), Held::Param(i));
            }
        }
        let mut walk = Walk {
            params: params.len(),
            allows: d.allow.iter().collect(),
            as_contract: 0,
            found: vec![],
        };
        self.block(body, &scope, &BTreeSet::new(), &mut walk);
        walk
    }
    // What a binding to `e` holds: a parameter or the caller itself, a value computed from a
    // parameter, or a value computed from the caller and no parameter, which stands for it.
    fn held(&mut self, e: &Expr, scope: &Holds, walk: &Walk) -> Held {
        let held = match &e.kind {
            ExprKind::Name(n) if !n.exact => scope.get(&n.key()).copied().unwrap_or(Held::Other),
            ExprKind::Member(base, n) => match &base.kind {
                ExprKind::Namespace(root) if walk.as_contract == 0 && is_caller(root, n) => {
                    Held::Caller
                }
                _ => Held::Other,
            },
            _ => Held::Other,
        };
        if held != Held::Other {
            return held;
        }
        let named = self.names(e, scope, walk);
        if !named.params.is_empty() || named.derived {
            Held::Derived
        } else if named.caller {
            Held::Caller
        } else {
            Held::Other
        }
    }
    fn bind(scope: &mut Holds, n: &Name, held: Held) {
        if !n.placeholder() {
            scope.insert(n.key(), held);
        }
    }
    fn block(
        &mut self,
        b: &'a Block,
        outer: &Holds,
        checked: &BTreeSet<usize>,
        walk: &mut Walk<'a>,
    ) {
        let mut scope = outer.clone();
        let mut checked = checked.clone();
        for (i, statement) in b.stmts.iter().enumerate() {
            let mark = walk.allows.len();
            walk.allows.extend(b.allowed(i));
            match statement {
                Stmt::Let(_, n, _, e) => {
                    self.expr(e, &scope, &checked, walk);
                    checked.extend(self.exits(e, &scope, walk));
                    let held = self.held(e, &scope, walk);
                    Self::bind(&mut scope, n, held);
                }
                Stmt::Store(_, place, _, e) => {
                    self.expr(place, &scope, &checked, walk);
                    self.expr(e, &scope, &checked, walk);
                    checked.extend(self.exits(e, &scope, walk));
                }
                Stmt::Require(_, test, exit) => {
                    self.expr(test, &scope, &checked, walk);
                    self.expr(exit, &scope, &checked, walk);
                    checked.extend(self.relates(test, &scope, walk, false));
                    checked.extend(self.exits(test, &scope, walk));
                }
                Stmt::If(cond) => {
                    let guards = self.conditional(cond, &scope, &checked, walk);
                    checked.extend(guards);
                }
                Stmt::Eval(e) | Stmt::Check(_, _, e) => {
                    self.expr(e, &scope, &checked, walk);
                    checked.extend(self.exits(e, &scope, walk));
                }
            }
            walk.allows.truncate(mark);
        }
        let mark = walk.allows.len();
        walk.allows.extend(b.allowed(b.stmts.len()));
        self.expr(&b.tail, &scope, &checked, walk);
        walk.allows.truncate(mark);
    }
    // An `if` chain used as a statement. The parameters its tests check hold in its blocks, and
    // after it when one of its blocks returns (a guard).
    fn conditional(
        &mut self,
        cond: &'a Cond,
        scope: &Holds,
        checked: &BTreeSet<usize>,
        walk: &mut Walk<'a>,
    ) -> BTreeSet<usize> {
        let mut inside = scope.clone();
        let mut other = scope.clone();
        let tested = match &cond.test {
            Test::Bool(test) => {
                self.expr(test, scope, checked, walk);
                test
            }
            Test::Let {
                binding,
                subject,
                other: binder,
                ..
            } => {
                self.expr(subject, scope, checked, walk);
                let held = self.held(subject, scope, walk);
                Self::bind(&mut inside, binding, held);
                if let Some(binder) = binder {
                    Self::bind(&mut other, binder, held);
                }
                subject
            }
        };
        let mut guards = self.relates(tested, scope, walk, false);
        guards.extend(self.exits(tested, scope, walk));
        let within: BTreeSet<usize> = checked.union(&guards).copied().collect();
        self.block(&cond.then, &inside, &within, walk);
        let mut returns = cond.then.end == End::Return;
        match &cond.otherwise {
            None => {}
            Some(Else::Block(b)) => {
                returns |= b.end == End::Return;
                self.block(b, &other, &within, walk);
            }
            Some(Else::If(next)) => {
                let later = self.conditional(next, &other, &within, walk);
                if !later.is_empty() {
                    returns = true;
                    guards.extend(later);
                }
            }
        }
        if returns {
            guards
        } else {
            BTreeSet::new()
        }
    }
    fn arm(
        &mut self,
        arm: &'a BoundArm,
        scope: &Holds,
        held: Held,
        checked: &BTreeSet<usize>,
        walk: &mut Walk<'a>,
    ) {
        let mut inside = scope.clone();
        Self::bind(&mut inside, &arm.name, held);
        self.block(&arm.body, &inside, checked, walk);
    }
    fn expr(&mut self, e: &'a Expr, scope: &Holds, checked: &BTreeSet<usize>, walk: &mut Walk<'a>) {
        use ExprKind::*;
        match &e.kind {
            Namespace(_) | Literal(_) | Path(_) | Intrinsic(_) | Name(_) | Native(..) => {}
            Decode(_, x) | Unary(_, x) | Try(x) | Force(x) | Member(x, _) => {
                self.expr(x, scope, checked, walk)
            }
            Index(x, y) | Binary(_, x, y) | Unwrap(x, y) => {
                self.expr(x, scope, checked, walk);
                self.expr(y, scope, checked, walk);
            }
            List(items) => items
                .iter()
                .for_each(|x| self.expr(x, scope, checked, walk)),
            Tuple(fields) => fields
                .iter()
                .for_each(|(_, x)| self.expr(x, scope, checked, walk)),
            Spread(base, fields, last) => {
                for x in spread_parts(base, fields, *last) {
                    self.expr(x, scope, checked, walk);
                }
            }
            Branch(test, then, other) => {
                self.expr(test, scope, checked, walk);
                let mut within = checked.clone();
                within.extend(self.relates(test, scope, walk, false));
                self.block(then, scope, &within, walk);
                self.block(other, scope, &within, walk);
            }
            Match(subject, arms, _) => {
                self.expr(subject, scope, checked, walk);
                let mut within = checked.clone();
                within.extend(self.relates(subject, scope, walk, false));
                let held = self.held(subject, scope, walk);
                match arms.as_ref() {
                    MatchArms::Optional { some, none } => {
                        self.arm(some, scope, held, &within, walk);
                        self.block(none, scope, &within, walk);
                    }
                    MatchArms::Response { ok, err } => {
                        self.arm(ok, scope, held, &within, walk);
                        self.arm(err, scope, held, &within, walk);
                    }
                }
            }
            Assets(asset) => {
                if let Some(owner) = &asset.owner {
                    self.expr(owner, scope, checked, walk);
                }
                for a in &asset.allowances {
                    for x in a.args.iter().flatten() {
                        self.expr(x, scope, checked, walk);
                    }
                }
                let switched = usize::from(asset.owner.is_none());
                walk.as_contract += switched;
                self.block(&asset.body, scope, checked, walk);
                walk.as_contract -= switched;
            }
            Call(target, args) => {
                match &target.kind {
                    Member(x, _) if !matches!(x.kind, Namespace(_)) => {
                        self.expr(x, scope, checked, walk)
                    }
                    _ => {}
                }
                for a in args {
                    self.expr(a, scope, checked, walk);
                }
                self.call(e, target, args, scope, checked, walk);
            }
        }
    }
    // A token operation, a call of a private function, or one given to `map`, `filter` or
    // `fold`: what reaches a sender unchecked.
    fn call(
        &mut self,
        e: &'a Expr,
        target: &'a Expr,
        args: &'a [Expr],
        scope: &Holds,
        checked: &BTreeSet<usize>,
        walk: &mut Walk<'a>,
    ) {
        let unchecked = |x: &Expr| match &x.kind {
            ExprKind::Name(n) if !n.exact => match scope.get(&n.key()) {
                Some(Held::Param(i)) if !checked.contains(i) => Some(*i),
                _ => None,
            },
            _ => None,
        };
        if let ExprKind::Member(token, method) = &target.kind {
            if let ExprKind::Name(t) = &token.kind {
                let local = !t.exact && scope.contains_key(&t.key());
                let operation = match method.text.as_str() {
                    "transfer" => Some("moves tokens out of it"),
                    "burn" => Some("burns tokens it holds"),
                    _ => None,
                };
                if let (false, false, Some(verb)) = (local, method.exact, operation) {
                    if self.tokens.contains(&self.published(t)) {
                        if let Some(sender) = args.get(1) {
                            if let Some(param) = unchecked(sender) {
                                walk.found.push(Found {
                                    param,
                                    at: sender.at,
                                    end: sender.end,
                                    written: self.written(sender),
                                    via: None,
                                    call: self.written(e),
                                    line: self.line(e.at),
                                    verb,
                                    allows: walk.allows.clone(),
                                });
                            }
                        }
                        return;
                    }
                }
            }
            // `xs.map(f)`, `xs.filter(f)`, `xs.fold(f, initial)`: the items of `xs` are given to
            // the first parameters of `f`, the initial value of a fold to its second one.
            if !method.exact && matches!(method.text.as_str(), "map" | "filter" | "fold") {
                let (ExprKind::Member(receiver, _), Some(f)) = (&target.kind, args.first()) else {
                    return;
                };
                let given: Vec<&Expr> = std::iter::once(&**receiver)
                    .chain(args[1..].iter())
                    .collect();
                self.through(f, &given, scope, &unchecked, walk);
            }
            return;
        }
        let given: Vec<&Expr> = args.iter().collect();
        self.through(target, &given, scope, &unchecked, walk);
    }
    // A private function `f` called with `given`: each unchecked parameter given where `f` has
    // a sink.
    fn through(
        &mut self,
        f: &Expr,
        given: &[&Expr],
        scope: &Holds,
        unchecked: &dyn Fn(&Expr) -> Option<usize>,
        walk: &mut Walk<'a>,
    ) {
        let Some(d) = self.function(f, scope) else {
            return;
        };
        let DeclKind::Fn(_, name, ..) = &d.kind else {
            return;
        };
        let sinks = self.summary(&name.clarity());
        for sink in sinks.iter() {
            let Some(x) = given.get(sink.param) else {
                continue;
            };
            if let Some(param) = unchecked(x) {
                walk.found.push(Found {
                    param,
                    at: x.at,
                    end: x.end,
                    written: self.written(x),
                    via: Some((name.to_string(), self.line(d.at), sink.clone())),
                    call: sink.call.clone(),
                    line: sink.line,
                    verb: sink.verb,
                    allows: walk.allows.clone(),
                });
            }
        }
    }
}
fn is_caller(root: &str, n: &Name) -> bool {
    !n.exact
        && matches!(
            (root, n.text.as_str()),
            ("tx", "sender") | ("contract", "caller")
        )
}
// Whether `x` stands in an `as contract` block, where the sender is the contract, among those
// that a walk in order (`visit`) has met in `switched`; an `as contract` block is added there.
fn switches(x: &Expr, switched: &mut Vec<(At, At)>) -> bool {
    let inside = switched.iter().any(|&(at, end)| at <= x.at && x.at < end);
    if let ExprKind::Assets(asset) = &x.kind {
        if asset.owner.is_none() {
            switched.push((x.at, x.end));
        }
    }
    inside
}
// Every expression of `e`, `e` included, the blocks it holds too.
pub(crate) fn visit<'e>(e: &'e Expr, f: &mut dyn FnMut(&'e Expr)) {
    use ExprKind::*;
    f(e);
    match &e.kind {
        Namespace(_) | Literal(_) | Path(_) | Intrinsic(_) | Name(_) | Native(..) => {}
        Decode(_, x) | Unary(_, x) | Try(x) | Force(x) | Member(x, _) => visit(x, f),
        Index(x, y) | Binary(_, x, y) | Unwrap(x, y) => {
            visit(x, f);
            visit(y, f);
        }
        Call(target, args) => {
            visit(target, f);
            args.iter().for_each(|x| visit(x, f));
        }
        List(items) => items.iter().for_each(|x| visit(x, f)),
        Tuple(fields) => fields.iter().for_each(|(_, x)| visit(x, f)),
        Spread(base, fields, last) => {
            for x in spread_parts(base, fields, *last) {
                visit(x, f);
            }
        }
        Branch(test, then, other) => {
            visit(test, f);
            visit_block(then, f);
            visit_block(other, f);
        }
        Match(subject, arms, _) => {
            visit(subject, f);
            match arms.as_ref() {
                MatchArms::Optional { some, none } => {
                    visit_block(&some.body, f);
                    visit_block(none, f);
                }
                MatchArms::Response { ok, err } => {
                    visit_block(&ok.body, f);
                    visit_block(&err.body, f);
                }
            }
        }
        Assets(asset) => {
            if let Some(owner) = &asset.owner {
                visit(owner, f);
            }
            for a in &asset.allowances {
                a.args.iter().flatten().for_each(|x| visit(x, f));
            }
            visit_block(&asset.body, f);
        }
    }
}
pub(crate) fn visit_block<'e>(b: &'e Block, f: &mut dyn FnMut(&'e Expr)) {
    fn conditional<'e>(cond: &'e Cond, f: &mut dyn FnMut(&'e Expr)) {
        match &cond.test {
            Test::Bool(test) => visit(test, f),
            Test::Let { subject, .. } => visit(subject, f),
        }
        visit_block(&cond.then, f);
        match &cond.otherwise {
            None => {}
            Some(Else::Block(b)) => visit_block(b, f),
            Some(Else::If(next)) => conditional(next, f),
        }
    }
    for statement in &b.stmts {
        match statement {
            Stmt::Let(_, _, _, e) | Stmt::Eval(e) | Stmt::Check(_, _, e) => visit(e, f),
            Stmt::Store(_, place, _, e) | Stmt::Require(_, place, e) => {
                visit(place, f);
                visit(e, f);
            }
            Stmt::If(cond) => conditional(cond, f),
        }
    }
    visit(&b.tail, f);
}

impl<'a> Lint<'a> {
    fn unchecked_senders(&mut self, module: &'a Module) {
        let mut tokens = BTreeSet::new();
        let mut functions = BTreeMap::new();
        for d in &module.decls {
            match &d.kind {
                DeclKind::Ft(n, _) | DeclKind::Nft(n, _) => {
                    tokens.insert(n.clarity());
                }
                DeclKind::Native(forms) => {
                    for f in forms {
                        if matches!(
                            f.head(),
                            "define-fungible-token" | "define-non-fungible-token"
                        ) {
                            if let Some(n) = f.items.get(1) {
                                tokens.insert(n.text.clone());
                            }
                        }
                    }
                }
                DeclKind::Fn(_, n, ..) if d.origin == Origin::Source => {
                    functions.insert(n.clarity(), d);
                }
                _ => {}
            }
        }
        if tokens.is_empty() {
            return;
        }
        let mut senders = Senders {
            lint: self,
            module,
            tokens,
            functions,
            mentions: BTreeMap::new(),
            sinks: BTreeMap::new(),
            visiting: BTreeSet::new(),
            silencers: vec![],
        };
        let mut found = vec![];
        let decls: Vec<&'a Decl> = senders.functions.values().copied().collect();
        for d in decls {
            let DeclKind::Fn(visibility, name, params, ..) = &d.kind else {
                continue;
            };
            match visibility.as_str() {
                // Summarised once, even if nothing calls it: its `@allow` is then used.
                "private" => {
                    senders.summary(&name.clarity());
                }
                "public" => {
                    let walk = senders.walk(d);
                    for f in walk.found {
                        found.push((name.to_string(), params[f.param].0.text.clone(), f));
                    }
                }
                _ => {}
            }
        }
        let silencers = std::mem::take(&mut senders.silencers);
        for allow in silencers {
            if let Some(s) = self
                .silences
                .iter_mut()
                .find(|s| std::ptr::eq(s.allow, allow))
            {
                s.used = true;
            }
        }
        for (function, param, f) in found {
            let subject = if f.written == param {
                format!("`{param}` is a parameter of `{function}`")
            } else {
                format!(
                    "`{}` holds the parameter `{param}` of `{function}`",
                    f.written
                )
            };
            let what = match &f.via {
                None => format!(
                    "`{}` {} without checking that it is the caller",
                    f.call, f.verb
                ),
                Some((callee, line, sink)) => {
                    let mut chain = format!("given to `{callee}` (line {line})");
                    for (next, next_line) in &sink.through {
                        chain.push_str(&format!(", then to `{next}` (line {next_line})"));
                    }
                    format!(
                        "{chain}, which {} with `{}` (line {}) without checking that it is the \
                         caller",
                        f.verb, f.call, f.line
                    )
                }
            };
            let message = format!(
                "{subject}; {what}. Unlike `stx.transfer`, a token transfer or burn does not \
                 require its sender to be `tx.sender`: anyone can call `{function}` with the \
                 principal of another holder. Check it first, `require(tx.sender == {}, \
                 ERR_NOT_OWNER);`, or restrict the caller to a role, `require(contract.caller \
                 == ADMIN, ERR_NOT_ADMIN);`; if another check authorises the call, say so with \
                 `@allow({UNCHECKED_SENDER})`",
                f.written
            );
            let mut allowed = self.allowed.clone();
            for allow in &f.allows {
                if let Some(i) = self
                    .silences
                    .iter()
                    .position(|s| std::ptr::eq(s.allow, *allow))
                {
                    allowed.push(i);
                }
            }
            self.warn_under(&allowed, UNCHECKED_SENDER, f.at, f.end, message);
        }
    }
}

// A lint that Clarinet reports on the Clarity produced (validate.rs): its name, its message, its
// suggestion, and its place in the generated contract, lines and columns from 1 (the end column
// is the last one of the range).
pub struct Relayed {
    pub lint: String,
    pub message: String,
    pub suggestion: Option<String>,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}
// The lints that Clarinet reports on a declaration that their message names: they stand at its
// name, and their `@allow` before `contract` (or the function, for a function).
pub const ON_DECLARATIONS: &[&str] = &[
    "unused_const",
    "unused_data_var",
    "unused_map",
    "unused_token",
    "unused_trait",
    "error_const",
];
// The lints of Clarinet on the contract `contract`, as warnings of its Lucid source (step 13b).
// A lint on a declaration that its message names (`constant `X` never used`) is reported at the
// name of that declaration; any other one at the Lucid source of the flagged Clarity, through the
// source map of the program (clarity.rs): an expression (`x + 0`), a tuple type (its braces), the
// text of a `clarity` block. Its message is said in Lucid terms; a message that Lucid does not
// know is relayed as Clarinet writes it, with the place in the generated contract, and so is a
// lint whose Clarity has no Lucid range. The closest `@allow(clarinet:<lint>)` silences it:
// before the statements that hold it, the declaration (a function, a constant…), `contract`;
// one that silences nothing is `unused-allow`, as for the warnings of Lucid. Not relayed:
// `unused_const` for an imported constant, which `unused-import` reports, `unused_trait` for a
// trait brought hidden for a copied function of a module, and the claim of `noop` that `(- x)`
// has no effect (it is the opposite of `x`, which `-x` writes).
pub fn relay(
    module: &Module,
    program: &crate::clarity::Document,
    contract: &str,
    lints: &[Relayed],
) -> Vec<Diagnostic> {
    let source: &str = &module.source;
    let mut used: BTreeSet<*const Allow> = BTreeSet::new();
    let mut out: Vec<Diagnostic> = vec![];
    for lint in lints {
        if lint.lint == "noop" && lint.message.starts_with("`-` with fewer than 2 operands") {
            continue;
        }
        let full = format!("clarinet:{}", lint.lint);
        let name: &'static str = match RELAYED.iter().find(|r| **r == full) {
            Some(name) => name,
            None => Box::leak(full.into_boxed_str()),
        };
        // The flagged Clarity: from its first character to after its last one.
        let offset = program.offset(lint.line, lint.column);
        let stop = program
            .offset(lint.end_line, lint.end_column + 1)
            .max(offset);
        let excerpt: String = program
            .text
            .get(offset..stop)
            .unwrap_or("")
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(80)
            .collect();
        let place = match excerpt.trim() {
            "" => format!("generated contract `{contract}`, line {}", lint.line),
            text => format!(
                "generated contract `{contract}`, line {}, column {}: `{text}`",
                lint.line, lint.column
            ),
        };
        // The declaration the message names, by its Clarity name.
        let named = lint
            .message
            .split('`')
            .nth(1)
            .filter(|_| ON_DECLARATIONS.contains(&lint.lint.as_str()));
        let declared = named.and_then(|named| declaration(module, named));
        if let Some((d, ..)) = declared {
            // `unused-import` reports an imported constant that the contract never uses.
            if lint.lint == "unused_const" && matches!(d.origin, Origin::Imported { .. }) {
                continue;
            }
            // A trait that a copied function of a module brings, not imported by the contract
            // (v0.23, step 23k): the contract has no import to change.
            if lint.lint == "unused_trait" && matches!(d.origin, Origin::Hidden { .. }) {
                continue;
            }
        }
        let (at, end, message) = if let Some((_, lucid, (at, end))) = &declared {
            let (at, end) = (*at, *end);
            let message =
                declaration_message(lint, lucid, module).unwrap_or_else(|| lint.message.clone());
            (at, end, message)
        } else if let Some((at, end)) = program.lucid_range(offset, stop) {
            // The Lucid source of the flagged Clarity, or the token where it starts.
            let end = if end > at {
                end
            } else {
                crate::lexer::Lexer::token_end(source, at)
            };
            let copied = enclosing(module, at).is_some_and(|d| d.origin != Origin::Source);
            let written = &source[at..end.min(source.len())];
            let parts = program.parts(offset, stop);
            let parts: Vec<&str> = parts
                .iter()
                .map(|(_, (a, e))| source.get(*a..*e).unwrap_or(""))
                .collect();
            let replaced = lint
                .suggestion
                .as_deref()
                .and_then(|s| s.strip_prefix("Replace with `"))
                .and_then(|s| s.strip_suffix('`'))
                .and_then(|r| {
                    program
                        .parts(offset, stop)
                        .into_iter()
                        .find(|(clarity, _)| *clarity == r)
                        .and_then(|(_, (a, e))| source.get(a..e))
                        .filter(|text| !text.is_empty())
                });
            match expression_message(lint, written, &parts, replaced).filter(|_| !copied) {
                Some(message) => (at, end, message),
                None => (at, end, format!("{} ({place})", lint.message)),
            }
        } else {
            // No form holds it: at the declaration that produced the top-level form, with the
            // place in the generated contract.
            let start = program.text[..offset.min(program.text.len())]
                .rfind("\n\n(")
                .map_or(0, |i| i + 2);
            let origin = program.source_at(start);
            let (at, end) = match enclosing(module, origin).map(|d| &d.kind) {
                Some(DeclKind::Fn(_, n, ..))
                | Some(DeclKind::Const(n, ..))
                | Some(DeclKind::State(n, ..))
                | Some(DeclKind::Map(n, ..))
                | Some(DeclKind::Ft(n, _))
                | Some(DeclKind::Nft(n, _))
                | Some(DeclKind::Trait(n, _)) => (n.at, n.end()),
                _ => (origin, crate::lexer::Lexer::token_end(source, origin)),
            };
            (at, end, format!("{} ({place})", lint.message))
        };
        // The closest `@allow` that names the lint: the statements' (innermost first), the
        // function's, the contract's.
        let mut scope: Vec<&Allow> = vec![];
        if let Some(d) = enclosing(module, at) {
            if let DeclKind::Fn(.., body) | DeclKind::Init(body) = &d.kind {
                if declared.is_none() {
                    statement_allows(body, (at, end), &mut scope);
                }
                scope.reverse();
            }
            scope.extend(&d.allow);
        }
        scope.extend(&module.allow);
        if let Some(allow) = scope.into_iter().find(|a| a.name == name) {
            used.insert(allow as *const Allow);
            continue;
        }
        let diagnostic = Diagnostic {
            at,
            end: end.max(at + 1),
            message,
            severity: Severity::Warning(name),
            code: None,
        };
        // A form flagged twice (a struct of one field, at each type that names it) is one warning.
        let repeated = out.iter().any(|o| {
            (o.at, o.end, &o.message, o.severity)
                == (
                    diagnostic.at,
                    diagnostic.end,
                    &diagnostic.message,
                    diagnostic.severity,
                )
        });
        if !repeated {
            out.push(diagnostic);
        }
    }
    // An `@allow(clarinet:…)` that silences nothing, unless `@allow(unused-allow)` keeps it.
    let mut idle = vec![];
    let mut scopes: Vec<(Vec<&Allow>, Vec<&Allow>)> = vec![(module.allow.iter().collect(), vec![])];
    for d in &module.decls {
        scopes.push((d.allow.iter().collect(), module.allow.iter().collect()));
        if let DeclKind::Fn(.., body) | DeclKind::Init(body) = &d.kind {
            let around: Vec<&Allow> = d.allow.iter().chain(&module.allow).collect();
            every_statement_allow(body, &around, &mut scopes);
        }
    }
    for (allows, outer) in &scopes {
        for a in allows {
            let Some((at, end)) = a.at else { continue };
            if !a.name.starts_with("clarinet:") || used.contains(&(*a as *const Allow)) {
                continue;
            }
            let kept = allows.iter().chain(outer).any(|o| o.name == UNUSED_ALLOW);
            if !kept {
                idle.push(Diagnostic {
                    at,
                    end,
                    message: format!(
                        "`@allow({})` silences no warning where it is written: remove it. An \
                         @allow without purpose would later silence, unreviewed, a new warning",
                        a.name
                    ),
                    severity: Severity::Warning(UNUSED_ALLOW),
                    code: None,
                });
            }
        }
    }
    out.extend(idle);
    out.sort_by_key(|d| (d.at, d.end));
    out
}
// The declaration whose Clarity name is `named`: the declaration, its Lucid spelling, and the
// range of its name.
fn declaration<'m>(module: &'m Module, named: &str) -> Option<(&'m Decl, String, (At, At))> {
    module.decls.iter().find_map(|d| {
        let (lucid, range) = match &d.kind {
            DeclKind::Const(n, ..)
            | DeclKind::State(n, ..)
            | DeclKind::Map(n, ..)
            | DeclKind::Ft(n, _)
            | DeclKind::Nft(n, _)
            | DeclKind::Fn(_, n, ..)
            | DeclKind::Trait(n, _) => {
                (n.clarity() == named).then(|| (n.text.clone(), (n.at, n.end())))?
            }
            DeclKind::Use(n, _) => (n.text == named).then(|| (n.text.clone(), (n.at, n.end())))?,
            DeclKind::Native(forms) => forms.iter().find_map(|f| {
                let n = f.items.get(1)?;
                (f.head().starts_with("define-") || f.head() == "use-trait").then_some(())?;
                (n.text == named).then(|| (n.text.clone(), (n.at, n.at + n.text.len())))
            })?,
            _ => return None,
        };
        Some((d, lucid, range))
    })
}
// The declaration of the module that holds the position `at`: the last one that starts before it.
fn enclosing(module: &Module, at: At) -> Option<&Decl> {
    module
        .decls
        .iter()
        .filter(|d| d.at <= at)
        .max_by_key(|d| d.at)
}
// The message of a lint on a declaration, in Lucid terms: its Lucid name, the Lucid words for
// what it declares. `None` for a message Lucid does not know.
fn declaration_message(lint: &Relayed, lucid: &str, module: &Module) -> Option<String> {
    let m = lint.message.as_str();
    let tail = m.splitn(3, '`').nth(2)?;
    Some(match (lint.lint.as_str(), tail) {
        ("unused_const", " never used") => format!("constant `{lucid}` is never used"),
        ("unused_data_var", " never modified") => {
            format!("state variable `{lucid}` is never assigned: a `const` would do")
        }
        ("unused_data_var", " never read") => {
            format!("state variable `{lucid}` is assigned but never read")
        }
        ("unused_data_var", " never used") => format!("state variable `{lucid}` is never used"),
        ("unused_map", " is read from but never written to") => {
            format!("map `{lucid}` is read but never written")
        }
        ("unused_map", " never read from") => format!("map `{lucid}` is written but never read"),
        ("unused_map", " never used") => format!("map `{lucid}` is never used"),
        ("unused_token", " never used") if m.starts_with("fungible token") => {
            format!("fungible token `{lucid}` is never minted")
        }
        ("unused_token", " never used") if m.starts_with("non-fungible token") => {
            format!("non-fungible token `{lucid}` is never minted")
        }
        ("unused_trait", " is never used") => format!("imported trait `{lucid}` is never used"),
        ("unused_trait", " only appears in private functions, so cannot be used") => format!(
            "imported trait `{lucid}` only appears in private functions, so it cannot be used"
        ),
        ("error_const", _) if tail.starts_with(" has the same error value as `") => {
            let other = tail.split('`').nth(1)?;
            let other = declaration(module, other).map_or(other.to_owned(), |(_, l, _)| l);
            format!(
                "error constant `{lucid}` has the same value as `{other}`: give each error its \
                 own code"
            )
        }
        ("error_const", _)
            if tail.starts_with(" has the ")
                && m.ends_with("prefix but its value is not an error type") =>
        {
            format!(
                "constant `{lucid}` is named like an error, `ERR_…`, but its value is not \
                 `err(…)`: declare it `err(…)`, or rename it"
            )
        }
        _ => return None,
    })
}
// The messages of the lint `noop` of Clarinet 4.3.0 (`lints/noop.rs`), the only ones Lucid says
// again in its own terms.
const NOOP: &[fn(&str) -> bool] = &[
    |m| m == "`is-eq` with a single operand always returns `true`",
    |m| m.ends_with("` with fewer than 2 operands has no effect"),
    |m| m.starts_with("comparing two boolean literals always returns `"),
    |m| m == "comparing with `true` is unnecessary",
    |m| m == "comparing with `false` is unnecessary, use `not` instead",
    |m| m == "double negation is unnecessary",
    |m| m.contains("` operand always evaluates to `"),
    |m| m.contains("` is the identity element for `") && m.ends_with("` and has no effect"),
    |m| m == "adding zero has no effect",
    |m| m == "subtracting zero has no effect",
    |m| m.starts_with("multiplying by zero always evaluates to `"),
    |m| m == "multiplying by one has no effect",
    |m| m.starts_with("dividing zero always evaluates to `"),
    |m| m == "division by zero will cause a runtime error",
    |m| m == "dividing by one has no effect",
];
// The message of a lint on an expression or a type, in Lucid terms: `written`, its Lucid
// source; `parts`, the Lucid source of the forms it holds; `replaced`, the Lucid source of the
// operand that Clarinet suggests to keep. `None` for a message Lucid does not know.
fn expression_message(
    lint: &Relayed,
    written: &str,
    parts: &[&str],
    replaced: Option<&str>,
) -> Option<String> {
    let first = written.lines().next().unwrap_or("");
    let shown: String = if first.chars().count() > 60 || first.len() < written.len() {
        format!("{}…", first.chars().take(60).collect::<String>().trim_end())
    } else {
        first.to_owned()
    };
    let m = lint.message.as_str();
    Some(match lint.lint.as_str() {
        "noop" if NOOP.iter().any(|known| known(m)) => {
            // Clarinet's operators and values, in Lucid: `and` is `&&`, `u0` is `0u`.
            let said = m
                .split('`')
                .enumerate()
                .map(|(i, piece)| match (i % 2, piece) {
                    (1, "and") => "&&".to_owned(),
                    (1, "or") => "||".to_owned(),
                    (1, "not") => "!".to_owned(),
                    (1, "is-eq") => "==".to_owned(),
                    (1, value) if value.starts_with('u') && value[1..].parse::<u128>().is_ok() => {
                        format!("{}u", &value[1..])
                    }
                    (_, piece) => piece.to_owned(),
                })
                .collect::<Vec<_>>()
                .join("`")
                .replace("use `!` instead", "write `!` instead");
            match replaced {
                Some(kept) => format!("`{shown}`: {said}; write `{kept}`"),
                None => format!("`{shown}`: {said}"),
            }
        }
        "unnecessary_as_max_len" => {
            let numbers: Vec<&str> = m
                .split(|c: char| !c.is_ascii_digit())
                .filter(|n| !n.is_empty())
                .collect();
            let [length, bound] = numbers.as_slice() else {
                return None;
            };
            let sequence = parts.get(1).filter(|s| !s.is_empty());
            let instead = sequence.map_or("the sequence".to_owned(), |s| format!("`{s}`"));
            format!(
                "`{shown}` is unnecessary: {instead} already has a maximum length of {length}, \
                 within {bound}; use it directly"
            )
        }
        "unnecessary_tuple" if m == "single-field tuple is unnecessary" => {
            format!("`{shown}` is a tuple of a single field: use its value directly")
        }
        "unnecessary_tuple" if m == "single-field tuple type is unnecessary" => format!(
            "`{shown}` is a tuple type of a single field: use the type of its field directly"
        ),
        _ => return None,
    })
}
// The `@allow` written before the statements of `b` that hold the range `at..end`, outermost
// first, through the blocks nested in them.
fn statement_allows<'a>(b: &'a Block, (at, end): (At, At), out: &mut Vec<&'a Allow>) {
    for (i, statement) in b.stmts.iter().enumerate() {
        let (start, stop) = statement_span(statement);
        if start <= at && end <= stop {
            out.extend(b.allowed(i));
            for nested in statement_blocks(statement) {
                if block_span(nested).is_some_and(|(s, e)| s <= at && end <= e) {
                    statement_allows(nested, (at, end), out);
                }
            }
            return;
        }
    }
    if b.tail.at <= at && end <= b.tail.end {
        out.extend(b.allowed(b.stmts.len()));
        let mut nested = vec![];
        expression_blocks(&b.tail, &mut nested);
        for nested in nested {
            if block_span(nested).is_some_and(|(s, e)| s <= at && end <= e) {
                statement_allows(nested, (at, end), out);
            }
        }
    }
}
// Every `@allow` written before a statement of `b`, with those in force around it.
fn every_statement_allow<'a>(
    b: &'a Block,
    around: &[&'a Allow],
    scopes: &mut Vec<(Vec<&'a Allow>, Vec<&'a Allow>)>,
) {
    for i in 0..=b.stmts.len() {
        let own: Vec<&Allow> = b.allowed(i).iter().collect();
        let mut nested = vec![];
        match b.stmts.get(i) {
            Some(statement) => nested.extend(statement_blocks(statement)),
            None => expression_blocks(&b.tail, &mut nested),
        }
        let inner: Vec<&Allow> = own.iter().copied().chain(around.iter().copied()).collect();
        if !own.is_empty() {
            scopes.push((own, around.to_vec()));
        }
        for nested in nested {
            every_statement_allow(nested, &inner, scopes);
        }
    }
}
// Where a statement stands: from its first token to the end of its last expression or block.
fn statement_span(s: &Stmt) -> (At, At) {
    match s {
        Stmt::Let(at, _, _, e)
        | Stmt::Store(at, _, _, e)
        | Stmt::Require(at, _, e)
        | Stmt::Check(at, _, e) => (*at, e.end),
        Stmt::Eval(e) => (e.at, e.end),
        Stmt::If(cond) => (cond.at, condition_end(cond)),
    }
}
fn condition_end(cond: &Cond) -> At {
    match &cond.otherwise {
        None => block_span(&cond.then).map_or(cond.at, |(_, end)| end),
        Some(Else::Block(b)) => block_span(b).map_or(cond.at, |(_, end)| end),
        Some(Else::If(next)) => condition_end(next),
    }
}
// Where a block stands: from its first statement to its end (the closing brace of a block of
// instructions, where the parser puts its `true`).
// Each statement is measured once: a nested `if` measures its blocks, so that measuring a
// statement twice would cost twice at each level of nesting.
fn block_span(b: &Block) -> Option<(At, At)> {
    let spans: Vec<(At, At)> = b.stmts.iter().map(statement_span).collect();
    let start = spans.first().map_or(b.tail.at, |s| s.0).min(b.tail.at);
    let end = spans.iter().map(|s| s.1).chain([b.tail.end]).max()?;
    Some((start, end))
}
// The blocks that a statement holds, not those nested deeper in them.
fn statement_blocks(s: &Stmt) -> Vec<&Block> {
    let mut out = vec![];
    match s {
        Stmt::Let(_, _, _, e) | Stmt::Eval(e) | Stmt::Check(_, _, e) => {
            expression_blocks(e, &mut out)
        }
        Stmt::Store(_, place, _, e) | Stmt::Require(_, place, e) => {
            expression_blocks(place, &mut out);
            expression_blocks(e, &mut out);
        }
        Stmt::If(cond) => {
            let mut next = Some(cond.as_ref());
            while let Some(c) = next {
                match &c.test {
                    Test::Bool(test) => expression_blocks(test, &mut out),
                    Test::Let { subject, .. } => expression_blocks(subject, &mut out),
                }
                out.push(&c.then);
                next = match &c.otherwise {
                    None => None,
                    Some(Else::Block(b)) => {
                        out.push(b);
                        None
                    }
                    Some(Else::If(n)) => Some(n),
                };
            }
        }
    }
    out
}
// The blocks of an expression, not those nested deeper in them.
fn expression_blocks<'e>(e: &'e Expr, out: &mut Vec<&'e Block>) {
    use ExprKind::*;
    match &e.kind {
        Namespace(_) | Literal(_) | Path(_) | Intrinsic(_) | Name(_) | Native(..) => {}
        Decode(_, x) | Unary(_, x) | Try(x) | Force(x) | Member(x, _) => expression_blocks(x, out),
        Index(x, y) | Binary(_, x, y) | Unwrap(x, y) => {
            expression_blocks(x, out);
            expression_blocks(y, out);
        }
        Call(target, args) => {
            expression_blocks(target, out);
            args.iter().for_each(|x| expression_blocks(x, out));
        }
        List(items) => items.iter().for_each(|x| expression_blocks(x, out)),
        Tuple(fields) => fields.iter().for_each(|(_, x)| expression_blocks(x, out)),
        Spread(base, fields, last) => {
            for x in spread_parts(base, fields, *last) {
                expression_blocks(x, out);
            }
        }
        Branch(test, then, other) => {
            expression_blocks(test, out);
            out.push(then);
            out.push(other);
        }
        Match(subject, arms, _) => {
            expression_blocks(subject, out);
            match arms.as_ref() {
                MatchArms::Optional { some, none } => {
                    out.push(&some.body);
                    out.push(none);
                }
                MatchArms::Response { ok, err } => {
                    out.push(&ok.body);
                    out.push(&err.body);
                }
            }
        }
        Assets(asset) => {
            if let Some(owner) = &asset.owner {
                expression_blocks(owner, out);
            }
            for a in &asset.allowances {
                a.args
                    .iter()
                    .flatten()
                    .for_each(|x| expression_blocks(x, out));
            }
            out.push(&asset.body);
        }
    }
}

// The warnings of a contract, with the error sets that the analysis gives it: for the tests.
#[cfg(test)]
pub fn linted(module: &Module, typed: &Typed, deep: Option<&[Deep]>) -> Vec<Diagnostic> {
    let errors = crate::exits::sets(module, typed, &Scope::of(module));
    lint(module, typed, deep, &errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;
    use crate::typer;

    // The warnings of a contract body: name and underlined text, in the order of the source.
    fn warnings_of(src: &str) -> Vec<(&'static str, String)> {
        let module = Parser::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let typed = typer::check(&module, None);
        assert!(
            typed.errors.is_empty(),
            "{src}: {}",
            typed.errors[0].message
        );
        crate::lower::lower(src, 7, &module, None, &typed).unwrap_or_else(|e| panic!("{src}: {e}"));
        linted(&module, &typed, Some(&[]))
            .into_iter()
            .map(|d| match d.severity {
                Severity::Warning(name) => (name, src[d.at..d.end].to_owned()),
                Severity::Error => panic!("{src}: {}", d.message),
            })
            .collect()
    }
    fn warnings(body: &str) -> Vec<(&'static str, String)> {
        warnings_of(&format!("contract Example {{ {body} }}"))
    }
    fn silent(bodies: &[&str]) {
        for body in bodies {
            assert_eq!(warnings(body), [], "{body}");
        }
    }
    fn warned(name: &'static str, cases: &[(&str, &[&str])]) {
        for (body, places) in cases {
            let expected: Vec<(&str, String)> =
                places.iter().map(|p| (name, (*p).to_owned())).collect();
            assert_eq!(warnings(body), expected, "{body}");
        }
    }

    #[test]
    fn forcing_a_value_is_reported() {
        warned(
            UNWRAP_PANIC,
            &[
                ("readonly fn f(o: uint?): uint { return o!; }", &["o!"]),
                ("map m: Map<uint, uint>; readonly fn f(): uint { return m[1]! + m[2]!; }", &["m[1]!", "m[2]!"]),
                ("token coin: Fungible; public fn f(): Result<bool, uint> { return ok(coin.mint(1, tx.sender)!); }", &["coin.mint(1, tx.sender)!"]),
                // `r.err()!` (v0.14) aborts on `ok(…)`.
                ("readonly fn f(r: Result<uint, uint>): uint { return r.err()!; }", &["r.err()!"]),
            ],
        );
        let src =
            "contract Example { readonly fn f(r: Result<uint, uint>): uint { return r.err()!; } }";
        let module = Parser::parse(src).unwrap();
        let typed = typer::check(&module, None);
        let message = &linted(&module, &typed, Some(&[]))[0].message;
        assert!(
            message.starts_with(
                "`.err()!` aborts the transaction without an error code if the value is ok(…)"
            ),
            "{message}"
        );
        silent(&[
            "readonly fn f(o: uint?): uint { return o ?? 0; }",
            "readonly fn f(r: Result<uint, uint>): uint { return r.err() ?? 0; }",
            "readonly fn f(o: uint?): uint? { return some(o? + 1); }",
            "readonly fn f(o: uint?): Result<uint, uint> { return ok(o ?? return err(1)); }",
            "readonly fn f(o: uint?): bool { return !o.is_some(); }",
            "@allow(unwrap-panic) readonly fn f(o: uint?): uint { return o!; }",
        ]);
    }
    // `x!` on a response whose error type is `none` (v0.15): the function returns no `err`, so the
    // abort cannot happen on that side, and nothing is reported; any other error type warns.
    #[test]
    fn forcing_a_response_that_never_fails_is_not_reported() {
        // A function of a contract known to the compiler, typed by the table.
        let known = crate::names::Externals::default();
        for (src, expected) in [
            ("import pox_5 from 'SP000000000000000000002Q6VF78.pox-5; contract Example { readonly fn f(): uint { return pox_5.get_pox_info()!.prepare_cycle_length; } }", vec![]),
            ("import sbtc from 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token; contract Example { readonly fn f(): uint { return sbtc.get_balance(contract.self)!; } }", vec![]),
            // `transfer` can return `err(…)`.
            ("import sbtc from 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token; contract Example { public fn f(to: principal): Result<bool, uint> { return ok(sbtc.transfer(1, tx.sender, to, none)!); } }", vec!["sbtc.transfer(1, tx.sender, to, none)!"]),
        ] {
            let module = Parser::parse(src).unwrap();
            let typed = typer::check(&module, Some(&known));
            assert!(typed.errors.is_empty(), "{src}: {:?}", typed.errors.first().map(|e| &e.message));
            let found: Vec<String> = linted(&module, &typed, Some(&[]))
                .into_iter()
                .map(|d| src[d.at..d.end].to_owned())
                .collect();
            assert_eq!(found, expected, "{src}");
        }
        // A function of the contract whose body returns no `err`, and a response built with `ok`.
        silent(&[
            "private fn g(): Result<uint, uint> { return ok(1u); } readonly fn f(): uint { return g()!; }",
            "readonly fn f(): uint { return ok(1u)!; }",
        ]);
        // A body that returns an `err`, a declared error type, an unknown one: reported; and
        // `r.err()!`, which aborts on `ok(…)` (`forcing_a_value_is_reported`).
        warned(
            UNWRAP_PANIC,
            &[
                ("private fn g(c: bool): Result<uint, uint> { if c { return err(1u); } return ok(1u); } readonly fn f(): uint { return g(true)!; }", &["g(true)!"]),
                ("readonly fn f(r: Result<uint, uint>): uint { return r!; }", &["r!"]),
                ("public fn f(): Result<uint, uint> { return ok(.elsewhere.read()!); }", &[".elsewhere.read()!"]),
            ],
        );
    }
    #[test]
    fn an_exclusive_or_that_looks_like_a_power_is_reported() {
        warned(
            XOR_POWER,
            &[
                ("readonly fn f(n: uint): uint { return 2 ^ n; }", &["2 ^ n"]),
                (
                    "readonly fn f(): uint { return 10u ^ 18u; }",
                    &["10u ^ 18u"],
                ),
                (
                    "readonly fn f(): int { return 3 ^ 1 + (5 ^ 4); }",
                    &["5 ^ 4"],
                ),
            ],
        );
        silent(&[
            "readonly fn f(x: uint): uint { return x ^ 255; }",
            "readonly fn f(x: uint): uint { return 7 ^ x; }",
            "readonly fn f(n: uint): uint { return 2 ** n + (10 ** 6); }",
            "@allow(xor-power) readonly fn f(n: uint): uint { return 2 ^ n; }",
        ]);
    }
    #[test]
    fn the_sender_read_inside_as_contract_is_reported() {
        warned(
            SENDER_IN_AS_CONTRACT,
            &[
                ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { stx.transfer(a, contract.self, tx.sender)? }; }", &["tx.sender"]),
                ("public fn f(): Result<bool, uint> { return as contract { contract.caller == tx.sender }; }", &["contract.caller", "tx.sender"]),
                ("public fn f(): Result<bool, uint> { return as contract { if true { let who = tx.sender; who == contract.self } else { false } }; }", &["tx.sender"]),
                ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { (restrict assets of contract.self with stx(a) { tx.sender == contract.self })? }; }", &["tx.sender"]),
                // A body that ends with a response, which the block gives (v0.18).
                ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { stx.transfer(a, contract.self, tx.sender) }?; }", &["tx.sender"]),
                ("public fn f(a: uint): Result<Result<bool, uint>, uint> { return as contract { restrict assets of contract.caller { ok(true) }? }; }", &["contract.caller"]),
            ],
        );
        silent(&[
            "public fn f(a: uint): Result<bool, uint> { let caller = tx.sender; return as contract with stx(a) { stx.transfer(a, contract.self, caller)? }; }",
            "public fn f(a: uint): Result<bool, uint> { return restrict assets of tx.sender with stx(a) { stx.transfer(a, tx.sender, contract.caller)? }; }",
            // The allowances are read before the sender changes.
            "public fn f(): Result<bool, uint> { return as contract with stx(stx.balance_of(tx.sender)) { true }; }",
            "public fn f(): Result<bool, uint> { return as contract { contract.self == contract.self && tx.sponsor.is_none() }; }",
            "@allow(sender-in-as-contract) public fn f(): Result<bool, uint> { return as contract { tx.sender == contract.self }; }",
        ]);
    }
    #[test]
    fn the_unbounded_allowance_is_reported() {
        let script = "trait script { fn run(): Result<bool, uint>; }";
        assert_eq!(
            warnings(&format!("{script} public fn f(s: Trait<script>): Result<bool, uint> {{ return as contract with all_assets_unsafe {{ s.run()? }}; }}")),
            [(ALL_ASSETS_UNSAFE, "all_assets_unsafe".to_owned())]
        );
        // A body that ends with a response, which the block gives (v0.18).
        assert_eq!(
            warnings(&format!("{script} public fn f(s: Trait<script>): Result<bool, uint> {{ return as contract with all_assets_unsafe {{ s.run() }}?; }}")),
            [(ALL_ASSETS_UNSAFE, "all_assets_unsafe".to_owned())]
        );
        silent(&[
            &format!("{script} public fn f(s: Trait<script>): Result<bool, uint> {{ return as contract with stx(1), pox {{ s.run()? }}; }}"),
            &format!("{script} public fn f(s: Trait<script>): Result<bool, uint> {{ return as contract {{ s.run()? }}; }}"),
            &format!("{script} @allow(all-assets-unsafe) public fn f(s: Trait<script>): Result<bool, uint> {{ return as contract with all_assets_unsafe {{ s.run()? }}; }}"),
        ]);
    }
    #[test]
    fn a_binding_never_read_is_reported() {
        warned(
            UNUSED_BINDING,
            &[
                ("readonly fn f(a: uint): uint { let fee = a / 100u; return a; }", &["fee"]),
                ("readonly fn f(r: Result<uint, uint>): bool { return match r { ok(v) => true, err(e) => false }; }", &["v", "e"]),
                ("readonly fn f(o: uint?): bool { return match o { some(v) => true, none => false }; }", &["v"]),
                ("public fn f(o: uint?): Result<bool, uint> { if let some(v) = o { print(1u); } return ok(true); }", &["v"]),
                // A name bound again in another branch is another binding.
                ("readonly fn f(c: bool): uint { return if c { let x = 1u; x } else { let x = 2u; 3u }; }", &["x"]),
            ],
        );
        silent(&[
            "readonly fn f(a: uint, unused_parameter: uint): uint { let fee = a / 100u; return fee; }",
            "readonly fn f(a: uint): uint { let fee = a; return clarity<uint> { (+ fee u1) }; }",
            // A tuple of a block is read split, `fee,` and `a:b` as Clarity reads them (step 17i).
            "readonly fn f(a: uint): { x: uint, y: uint } { let fee = a; let b = a; return clarity<{ x: uint, y: uint }> { {x: fee, y:b} }; }",
            "readonly fn f(a: uint): uint { let fee = a; return if a > 0u { let twice = fee * 2u; twice } else { 0u }; }",
            "readonly fn f(a: uint): uint { let _fee = a / 100u; let _ = a; return a; }",
            "readonly fn f(r: Result<uint, uint>): bool { return match r { ok(_v) => true, err(_) => false }; }",
            "public fn f(o: uint?): Result<bool, uint> { if let some(_) = o { print(1u); } return ok(true); }",
            "private fn f(_memo: Buff<4>, a: uint): uint { return a; } readonly fn g(): uint { return f(0x, 1u); }",
            "@allow(unused-binding) readonly fn f(a: uint): uint { let fee = a; return a; }",
        ]);
    }
    #[test]
    fn a_private_function_never_called_is_reported() {
        warned(
            UNUSED_PRIVATE,
            &[
                ("private fn idle(): uint { return 1u; }", &["idle"]),
                ("private fn a(): uint { return b(); } private fn b(): uint { return 1u; }", &["a"]),
                ("@allow(unused-private) private fn kept(): uint { return 1u; } private fn idle(): uint { return 1u; }", &["idle"]),
            ],
        );
        silent(&[
            "private fn a(): uint { return 1u; } readonly fn f(): uint { return a(); }",
            "private fn a(): uint { return 1u; } const START = a();",
            "private fn a(): uint { return 1u; } state s: uint = a();",
            "private fn double(a: uint): uint { return a * 2u; } readonly fn f(xs: List<uint, 2>): List<uint, 2> { return clarity<List<uint, 2>> { (map double xs) }; }",
            "private fn double(a: uint): uint { return a * 2u; } clarity { (define-read-only (twice (a uint)) (double a)) }",
            "public fn f(): Result<bool, uint> { return ok(true); } readonly fn g(): uint { return 1u; }",
            "@allow(unused-private) private fn kept(): uint { return 1u; }",
        ]);
    }
    // `init` (v0.18) is walked as a function body: what it calls is used, and the warnings of a
    // body apply in it but `unchecked-sender` and `doc-errors`.
    #[test]
    fn the_code_run_at_deployment_is_walked_as_a_function_body() {
        silent(&[
            "private fn setup(n: uint): Result<bool, uint> { require(n > 0u, err(1u)); return ok(true); } init { setup(1u)?; }",
            "private fn double(a: uint): uint { return a * 2u; } init { print([1u].map(double)); }",
            "map m: Map<uint, uint>; @allow(unwrap-panic) init { m[1u] = m[2u]!; }",
            "init { let _ = 1u; let _seed = 2u; }",
        ]);
        let mut found = warnings(
            "map m: Map<uint, uint>;\n/// a\ninit {\n/// b\nlet a = 1u; m[2u] = m[3u]!; m.insert(4u, 5u);\n\
             as contract { print(tx.sender); }?; }",
        );
        found.sort();
        assert_eq!(
            found,
            [
                (SENDER_IN_AS_CONTRACT, "tx.sender".to_owned()),
                (UNCHECKED_INSERT, "m.insert(4u, 5u)".to_owned()),
                (UNUSED_BINDING, "a".to_owned()),
                (UNUSED_DOC, "/// a".to_owned()),
                (UNUSED_DOC, "/// b".to_owned()),
                (UNWRAP_PANIC, "m[3u]!".to_owned()),
            ]
        );
        assert_eq!(
            warnings("@allow(unwrap-panic) init { print(1u); }"),
            [(UNUSED_ALLOW, "unwrap-panic".to_owned())]
        );
        // The doc comments: before `init`, which defines nothing, and inside it.
        let src = "contract C {\n/// a\ninit {\n/// b\nprint(1u); }\n}";
        let module = Parser::parse(src).unwrap();
        let typed = typer::check(&module, None);
        let messages: Vec<String> = linted(&module, &typed, Some(&[]))
            .into_iter()
            .map(|d| d.message)
            .collect();
        assert_eq!(
            messages,
            [
                "`init` takes no doc comment: Clarity defines nothing there to document; write `//`",
                "this doc comment documents nothing: a `///` comment documents a declaration; \
                 inside `init`, write `//`",
            ]
        );
    }
    #[test]
    fn allowance_identifiers_of_another_type_than_the_token_are_reported() {
        let d = "token art: NonFungible<uint>; token deed: NonFungible<{ serial: uint }>; \
                 clarity { (define-non-fungible-token raw (buff 4)) }";
        for (body, places) in [
            ("public fn f(): Result<bool, uint> { return as contract with nft(art, [1, 2]) { true }; }", vec!["[1, 2]"]),
            ("public fn f(id: int): Result<bool, uint> { return as contract with nft(art, [id]) { true }; }", vec!["[id]"]),
            ("public fn f(ids: List<int, 3>): Result<bool, uint> { return restrict assets of tx.sender with nft(art, ids) { true }; }", vec!["ids"]),
            ("public fn f(): Result<bool, uint> { return as contract with nft(contract.self, \"art\", [true]) { true }; }", vec!["[true]"]),
            ("public fn f(): Result<bool, uint> { return as contract with nft(deed, [{ serial: 1 }]), nft(raw, [1u]) { true }; }", vec!["[{ serial: 1 }]", "[1u]"]),
        ] {
            let expected: Vec<(&str, String)> = places
                .iter()
                .map(|p| (ALLOCATION_ID_TYPE, (*p).to_owned()))
                .collect();
            assert_eq!(warnings(&format!("{d} {body}")), expected, "{body}");
        }
        for body in [
            "public fn f(id: uint): Result<bool, uint> { return as contract with nft(art, [1u, id]) { true }; }",
            "public fn f(ids: List<uint, 3>): Result<bool, uint> { return as contract with nft(art, ids), nft(contract.self, \"art\", [2u]) { true }; }",
            "public fn f(): Result<bool, uint> { return as contract with nft(deed, [{ serial: 1u }]), nft(raw, [0x01]) { true }; }",
            // An empty list covers nothing, by its content and not by its type.
            "public fn f(): Result<bool, uint> { return as contract with nft(art, []) { true }; }",
            // Every token of the contract, or the token of another contract: no type to compare.
            "public fn f(): Result<bool, uint> { return as contract with nft(contract.self, \"*\", [1]) { true }; }",
            "public fn f(): Result<bool, uint> { return as contract with nft(.other, \"art\", [1]) { true }; }",
            "@allow(allocation-id-type) public fn f(): Result<bool, uint> { return as contract with nft(art, [1]) { true }; }",
        ] {
            assert_eq!(warnings(&format!("{d} {body}")), [], "{body}");
        }
    }
    #[test]
    fn a_list_of_responses_left_in_a_block_is_reported() {
        // Each case calls some of the private functions: the others are allowed unused, once
        // for the contract (an `@allow` on each would silence nothing in some cases).
        let d = "state total: uint = 0u; \
                 private fn pay(n: uint): Result<bool, uint> { return stx.transfer(n, tx.sender, contract.self); } \
                 private fn note(n: uint): bool { total = total + n; return true; } \
                 private fn first(r: Result<bool, uint>, prior: Result<bool, uint>): Result<bool, uint> { return match prior { ok(_v) => r, err(e) => err(e) }; }";
        let of = |body: &str| {
            warnings_of(&format!(
                "@allow(unused-private) contract Example {{ {d} {body} }}"
            ))
        };
        for (body, places) in [
            ("public fn f(xs: List<uint, 3>): Result<bool, uint> { xs.map(pay); return ok(true); }", vec!["xs.map(pay)"]),
            ("public fn f(xs: List<uint, 3>, c: bool): Result<bool, uint> { if c { xs.map(pay); } [pay(1u), pay(2u)]; return ok(true); }", vec!["xs.map(pay)", "[pay(1u), pay(2u)]"]),
        ] {
            let expected: Vec<(&str, String)> = places
                .iter()
                .map(|p| (UNCHECKED_RESPONSES, (*p).to_owned()))
                .collect();
            assert_eq!(of(body), expected, "{body}");
        }
        for body in [
            "public fn f(xs: List<uint, 3>): Result<bool, uint> { xs.map(note); return ok(true); }",
            "public fn f(xs: List<uint, 3>): Result<bool, uint> { xs.map(pay).fold(first, ok(true))?; return ok(true); }",
            "public fn f(xs: List<uint, 3>): Result<bool, uint> { return xs.map(pay).fold(first, ok(true)); }",
            "public fn f(xs: List<uint, 3>): Result<bool, uint> { let _ = xs.map(pay); return ok(true); }",
            "public fn f(xs: List<uint, 3>): Result<uint, uint> { let results = xs.map(pay); return ok(results.len()); }",
            "@allow(unchecked-responses) public fn f(xs: List<uint, 3>): Result<bool, uint> { xs.map(pay); return ok(true); }",
        ] {
            assert_eq!(of(body), [], "{body}");
        }
    }
    #[test]
    fn an_insert_whose_result_is_ignored_is_reported() {
        let d = "const ERR = err(1); map m: Map<uint, uint>; clarity { (define-map raw-map uint uint) }";
        warned(
            UNCHECKED_INSERT,
            &[
                (&format!("{d} public fn f(k: uint): Result<bool, uint> {{ m.insert(k, 1); return ok(true); }}"), &["m.insert(k, 1)"]),
                (&format!("{d} public fn f(k: uint, c: bool): Result<bool, uint> {{ if c {{ m.insert(k, 1); }} raw_map.insert(k, 2); return ok(true); }}"), &["m.insert(k, 1)", "raw_map.insert(k, 2)"]),
                (&format!("{d} public fn f(o: uint?): Result<bool, uint> {{ if let some(k) = o {{ m.insert(k, k); }} return ok(true); }}"), &["m.insert(k, k)"]),
            ],
        );
        let message = warnings_of(&format!(
            "contract Example {{ {d} public fn f(k: uint): Result<bool, uint> {{ m.insert(k + 1, 2); return ok(true); }} }}"
        ));
        assert_eq!(message.len(), 1);
        let module = Parser::parse(&format!(
            "contract Example {{ {d} public fn f(k: uint): Result<bool, uint> {{ m.insert(k + 1, 2); return ok(true); }} }}"
        ))
        .unwrap();
        let typed = typer::check(&module, None);
        assert_eq!(
            linted(&module, &typed, Some(&[]))[0].message,
            "`m.insert(k + 1, 2)` writes nothing if the key already exists, and its result (false \
             in that case) is ignored. To write in every case: `m[k + 1] = 2;`; to require a \
             new key: `require(m.insert(k + 1, 2), ERR)`; to ignore it on purpose: \
             `let _ = m.insert(k + 1, 2);`"
        );
        silent(&[
            &format!("{d} public fn f(k: uint): Result<bool, uint> {{ require(m.insert(k, 1), ERR); return ok(true); }}"),
            &format!("{d} public fn f(k: uint): Result<bool, uint> {{ let _ = m.insert(k, 1); return ok(m.insert(k, 2)); }}"),
            &format!("{d} public fn f(k: uint): Result<bool, uint> {{ m[k] = 1; m.set(k, 2); m.delete(k); return ok(true); }}"),
            &format!("{d} @allow(unchecked-insert) public fn f(k: uint): Result<bool, uint> {{ m.insert(k, 1); return ok(true); }}"),
        ]);
    }
    #[test]
    fn allow_silences_a_function_or_the_whole_contract() {
        let body = "private fn idle(): uint { return 1u; } readonly fn f(o: uint?): uint { let x = 1u; return o!; }";
        let names = |found: Vec<(&'static str, String)>| -> Vec<&'static str> {
            found.into_iter().map(|w| w.0).collect()
        };
        assert_eq!(
            names(warnings(body)),
            [UNUSED_PRIVATE, UNUSED_BINDING, UNWRAP_PANIC]
        );
        assert_eq!(
            names(warnings_of(&format!(
                "@allow(unwrap-panic)\n@allow(unused-private) contract Sample {{ {body} }}"
            ))),
            [UNUSED_BINDING]
        );
        assert_eq!(
            names(warnings_of(&format!(
                "@allow(unwrap-panic, unused-private, unused-binding) contract Sample {{ {body} }}"
            ))),
            [] as [&str; 0]
        );
        // On a function, the other functions keep their warnings.
        assert_eq!(
            names(warnings(&format!("{body} @allow(unwrap-panic) readonly fn g(o: uint?): uint {{ let y = 1u; return o!; }}"))),
            [UNUSED_PRIVATE, UNUSED_BINDING, UNWRAP_PANIC, UNUSED_BINDING]
        );
        for (src, message) in [
            (
                "@allow(unwrap_panic) contract Sample { }",
                "unknown warning `unwrap_panic`",
            ),
            (
                "contract Sample { @allow(unused) private fn f(): uint { return 1u; } }",
                "unknown warning `unused`",
            ),
            (
                "contract Sample { @allow(unwrap-panic) struct Pair { a: uint, b: uint } }",
                "`@allow(…)` is written before a function, a constant, a state variable, a map or \
                 a token",
            ),
            (
                "contract Sample { @allow(unwrap - panic) private fn f(): uint { return 1u; } }",
                "unknown warning `unwrap`",
            ),
            (
                "contract Sample { @warn(unwrap-panic) private fn f(): uint { return 1u; } }",
                "unknown attribute `@warn`",
            ),
        ] {
            let error = Parser::parse(src).err().unwrap_or_else(|| panic!("{src}"));
            assert!(error.message.contains(message), "{src}: {}", error.message);
        }
        // On a constant, a state variable, a map or a token: the warnings of its declaration,
        // its value included, and no other.
        let some = "const SOME: uint? = some(1u);";
        assert_eq!(
            warnings(&format!(
                "{some} @allow(unwrap-panic) const X = SOME!; const Y = SOME!; \
                 @allow(unwrap-panic) state s: uint = SOME!; \
                 readonly fn f(): uint {{ return X + Y + s; }}"
            )),
            [(UNWRAP_PANIC, "SOME!".to_owned())]
        );
        assert_eq!(
            names(warnings(&format!(
                "{some} @allow(unwrap-panic) @name(\"x-value\") const X = SOME!; \
                 @allow(unwrap-panic) map m: Map<uint, uint>; \
                 readonly fn f(): uint {{ return X + (m[1u] ?? 0u); }}"
            ))),
            [UNUSED_ALLOW]
        );
        // The obsolete `@abi(kebab)` is still read, alone or with `@allow`.
        assert!(Parser::parse("@abi(kebab) @allow(unwrap-panic) contract Sample { }").is_ok());
    }
    #[test]
    fn a_fold_whose_function_reads_like_a_reduce_is_reported() {
        warned(
            FOLD_ORDER,
            &[
                ("private fn sub(acc: uint, n: uint): uint { return acc - n; } readonly fn f(xs: List<uint, 3>): uint { return xs.fold(sub, 100); }", &["sub"]),
                ("private fn keep(best: uint, item: uint): uint { return item; } readonly fn f(xs: List<uint, 3>): uint { return xs.fold(keep, 0); }", &["keep"]),
                ("private fn last(_total: int, x: int): int { return x; } readonly fn f(xs: List<int, 3>): int { return xs.fold(last, 0); }", &["last"]),
                ("readonly fn f(xs: List<uint, 3>): uint { return xs.fold(clarity::`-`, 100) + xs.fold(clarity::mod, 7); }", &["clarity::`-`", "clarity::mod"]),
            ],
        );
        silent(&[
            // The order of Clarity, neutral names, an item named first, types that refuse the
            // reverse, a commutative native function.
            "private fn add(n: uint, acc: uint): uint { return n + acc; } readonly fn f(xs: List<uint, 3>): uint { return xs.fold(add, 0); }",
            "private fn add(a: uint, b: uint): uint { return a + b; } readonly fn f(xs: List<uint, 3>): uint { return xs.fold(add, 0); }",
            "private fn add(_n: uint, _acc: uint): uint { return 0; } readonly fn f(xs: List<uint, 3>): uint { return xs.fold(add, 0); }",
            "private fn check(result: Result<bool, uint>, prior: Result<bool, uint>): Result<bool, uint> { return match prior { ok(_d) => result, err(e) => err(e) }; } readonly fn f(xs: List<Result<bool, uint>, 3>): Result<bool, uint> { return xs.fold(check, ok(true)); }",
            "private fn weigh(acc: Buff<1>, total: uint): uint { return total + clarity::buff_to_uint_be(acc); } readonly fn f(b: Buff<4>): uint { return b.fold(weigh, 0); }",
            "readonly fn f(xs: List<uint, 3>): uint { return xs.fold(clarity::`+`, 0) * xs.fold(clarity::`*`, 1); }",
            "private fn sub(acc: uint, n: uint): uint { return acc - n; } readonly fn f(xs: List<uint, 3>): uint { @allow(fold-order) let v = xs.fold(sub, 100); return v; }",
        ]);
    }
    #[test]
    fn allow_silences_a_statement_and_its_blocks() {
        let names = |found: Vec<(&'static str, String)>| -> Vec<&'static str> {
            found.into_iter().map(|w| w.0).collect()
        };
        // Before a statement, in its blocks, before `return`; the warnings around it remain.
        assert_eq!(
            warnings(
                "readonly fn f(o: uint?, c: bool): uint { @allow(unwrap-panic) let a = o!; \
                 @allow(unwrap-panic) if c { let b = o!; print(b); } let d = o!; \
                 @allow(unwrap-panic) return a + d + o!; }"
            ),
            [(UNWRAP_PANIC, "o!".to_owned())]
        );
        // `unused-binding` is reported once the function is walked, under the `@allow` in force
        // where the binding is declared.
        assert_eq!(
            names(warnings(
                "readonly fn f(a: uint): uint { @allow(unused-binding) let x = a; let y = a; return a; }"
            )),
            [UNUSED_BINDING]
        );
    }
    #[test]
    fn an_allow_that_silences_nothing_is_reported() {
        let at = |found: Vec<(&'static str, String)>| -> Vec<(&'static str, String)> { found };
        assert_eq!(
            at(warnings(
                "@allow(unwrap-panic) readonly fn f(o: uint?): uint { return o ?? 0; }"
            )),
            [(UNUSED_ALLOW, "unwrap-panic".to_owned())]
        );
        assert_eq!(
            at(warnings(
                "readonly fn f(o: uint?): uint { @allow(unwrap-panic, unused-binding) let v = o!; return v; }"
            )),
            [(UNUSED_ALLOW, "unused-binding".to_owned())]
        );
        // The innermost @allow silences: the outer one is left without object.
        assert_eq!(
            at(warnings(
                "@allow(unwrap-panic) readonly fn f(o: uint?): uint { @allow(unwrap-panic) let v = o!; return v; }"
            )),
            [(UNUSED_ALLOW, "unwrap-panic".to_owned())]
        );
        assert_eq!(
            at(warnings_of(
                "@allow(unused-private) contract Example { readonly fn f(): uint { return 1; } }"
            )),
            [(UNUSED_ALLOW, "unused-private".to_owned())]
        );
        // An @allow(unused-allow) silences them, and is then used.
        silent(&[
            "@allow(unused-allow) readonly fn f(o: uint?): uint { @allow(unwrap-panic) let v = o ?? 0; return v; }",
            "readonly fn f(o: uint?): uint { @allow(unused-allow, unwrap-panic) let v = o ?? 0; return v; }",
        ]);
        // The `allow` of the manifest (no position) is never reported.
        let src = "contract Example { readonly fn f(): uint { return 1; } }";
        let mut module = Parser::parse(src).unwrap();
        module.allow.push(Allow::implied(UNWRAP_PANIC));
        let typed = typer::check(&module, None);
        assert!(linted(&module, &typed, Some(&[])).is_empty());
    }
    #[test]
    fn heights_never_readable_are_reported() {
        warned(
            UNREADABLE_HEIGHT,
            &[
                ("readonly fn f(): uint? { return block.info(block.height).time; }", &["block.height"]),
                ("readonly fn f(): Buff<32>? { return block.tenure_info(block.height + 2).vrf_seed; }", &["block.height + 2"]),
                ("readonly fn f(): Buff<32>? { return block.info(1 + block.height).header_hash; }", &["1 + block.height"]),
                ("readonly fn f(): Buff<32>? { return block.info(block.height - 0).header_hash; }", &["block.height - 0"]),
                ("readonly fn f(): Buff<32>? { return block.burn_info(block.burn_height + 1u).header_hash; }", &["block.burn_height + 1u"]),
                ("readonly fn f(): uint? { let now = block.height; return block.info(now).time; }", &["now"]),
                // Each read is reported, the field of pox_addrs included.
                ("readonly fn f(): uint? { let _a = block.info(block.height).time; return block.burn_info(block.burn_height + 3).pox_addrs.payout; }",
                 &["block.height", "block.burn_height + 3"]),
            ],
        );
        silent(&[
            "readonly fn f(): uint? { return block.info(block.height - 1).time; }",
            "readonly fn f(): Buff<32>? { return block.burn_info(block.burn_height).header_hash; }",
            "readonly fn f(): Buff<32>? { return block.burn_info(block.burn_height - 1).header_hash; }",
            "readonly fn f(h: uint): uint? { return block.info(h).time; }",
            "readonly fn f(n: uint): uint? { return block.info(block.height - n).time; }",
            "readonly fn f(): uint? { let h = block.height - 1; return block.info(h).time; }",
            // A binding that is not a height of the source, a constant fixed at deployment.
            "const START = block.height; readonly fn f(): uint? { return block.info(START).time; }",
            "@allow(unreadable-height) readonly fn f(): uint? { return block.info(block.height).time; }",
        ]);
    }
    #[test]
    fn heights_of_another_kind_are_reported() {
        warned(
            HEIGHT_DOMAIN,
            &[
                ("readonly fn f(): uint? { return block.tenure_info(block.tenure_height).time; }", &["block.tenure_height"]),
                ("readonly fn f(): uint? { return block.info(block.burn_height).time; }", &["block.burn_height"]),
                ("readonly fn f(): Buff<32>? { return block.burn_info(block.height - 1).header_hash; }", &["block.height - 1"]),
                ("readonly fn f(): Buff<32>? { return block.burn_info(block.tenure_height).header_hash; }", &["block.tenure_height"]),
                ("readonly fn f(): uint? { let t = block.tenure_height; return block.info(t).time; }", &["t"]),
            ],
        );
        silent(&[
            "readonly fn f(): uint? { return block.tenure_info(block.height - 1).time; }",
            "readonly fn f(n: uint): uint? { return block.info(block.burn_height - n).time; }",
            "readonly fn f(n: uint): uint? { return block.info(block.burn_height - 100 + n).time; }",
            "@allow(height-domain) readonly fn f(): uint? { return block.info(block.tenure_height).time; }",
        ]);
    }
    #[test]
    fn a_token_moved_from_an_unchecked_parameter_is_reported() {
        let d = "const OWNER = tx.sender; const E = err(1); token coin: Fungible; \
                 token art: NonFungible<uint>; map allowed: Map<{ owner: principal, spender: principal }, uint>; \
                 state controller: principal = tx.sender; map admins: Map<principal, bool>; \
                 map owners: Map<uint, principal>; clarity { (define-fungible-token raw) }";
        let f = |body: &str| format!("{d} {body}");
        warned(
            UNCHECKED_SENDER,
            &[
                (&f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { return coin.transfer(a, s, r); }"), &["s"]),
                (&f("public fn t(id: uint, o: principal): Result<bool, uint> { return art.burn(id, o); }"), &["o"]),
                (&f("public fn t(a: uint, s: principal): Result<bool, uint> { return raw.burn(a, s); }"), &["s"]),
                (&f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { let x = s; let y = x; return coin.transfer(a, y, r); }"), &["y"]),
                (&f("public fn t(a: uint, s: principal?, r: principal): Result<bool, uint> { return match s { some(v) => coin.transfer(a, v, r), none => ok(false) }; }"), &["v"]),
                // The caller checked against another parameter only, after the transfer.
                (&f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { require(tx.sender == r, E); return coin.transfer(a, s, r); }"), &["s"]),
                (&f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { coin.transfer(a, s, r)?; require(tx.sender == s, E); return ok(true); }"), &["s"]),
                // A condition that names a parameter checks that one only; a field of a
                // parameter or a value computed from one is not a role, even with the caller.
                (&f("public fn t(a: uint, s: principal): Result<bool, uint> { require(contract.caller == OWNER || a > 0, E); return coin.burn(a, s); }"), &["s"]),
                (&f("public fn t(a: uint, q: { seller: principal }, s: principal): Result<bool, uint> { require(tx.sender == q.seller, E); return coin.transfer(a, s, OWNER); }"), &["s"]),
                (&f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { let n = allowed[{ owner: r, spender: tx.sender }] ?? 0; require(n >= a, E); return coin.transfer(a, s, r); }"), &["s"]),
                (&f("public fn t(id: uint, s: principal): Result<bool, uint> { let o = owners[id] ?? return E; require(tx.sender == o, E); return coin.transfer(1, s, o); }"), &["s"]),
                (&f("public fn t(id: uint, s: principal): Result<bool, uint> { if let some(o) = owners[id] { require(contract.caller == o, E); return coin.burn(1, s); } return E; }"), &["s"]),
                // In `as contract`, the sender and the functions that read it give the contract.
                (&f("private fn is_admin(): bool { return tx.sender == OWNER; } \
                     public fn t(a: uint, s: principal): Result<bool, uint> { return as contract with ft(coin, a) { require(is_admin(), E); coin.burn(a, s)? }; }"), &["s"]),
                (&f("@allow(sender-in-as-contract) public fn t(a: uint, s: principal): Result<bool, uint> { return as contract with ft(coin, a) { require(contract.caller == OWNER, E); coin.burn(a, s)? }; }"), &["s"]),
                (&f("@allow(sender-in-as-contract) private fn refund(): Result<bool, uint> { return as contract with stx(1) { stx.transfer(1, contract.self, tx.sender)? }; } \
                     public fn t(a: uint, s: principal): Result<bool, uint> { refund()?; return coin.burn(a, s); }"), &["s"]),
                // A payment that names the caller and the parameter is not a check.
                (&f("public fn t(id: uint, s: principal): Result<bool, uint> { stx.transfer(1, tx.sender, s)?; return art.transfer(id, s, tx.sender); }"), &["s"]),
                // Through private functions and callbacks, reported at the argument.
                (&f("private fn mv(id: uint, s: principal): Result<bool, uint> { return art.transfer(id, s, OWNER); } \
                     private fn via(s: principal, id: uint): Result<bool, uint> { return mv(id, s); } \
                     public fn t(id: uint, s: principal): Result<bool, uint> { mv(id, s)?; return via(s, id); }"), &["s", "s"]),
                (&f("private fn one(o: principal): Result<bool, uint> { return coin.burn(1, o); } \
                     public fn t(os: List<principal, 4>): Result<bool, uint> { let _ = os.map(one); return ok(true); }"), &["os"]),
            ],
        );
        silent(&[
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { require(tx.sender == s, E); return coin.transfer(a, s, r); }"),
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { require(tx.sender == s || contract.caller == s, E); return coin.transfer(a, s, r); }"),
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { if s != tx.sender { return E; } return coin.transfer(a, s, r); }"),
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { return if s == contract.caller { coin.transfer(a, s, r) } else { E }; }"),
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { let c = tx.sender; require(c == s, E); return coin.transfer(a, s, r); }"),
            &f("private fn mine(w: principal): bool { return w == tx.sender; } public fn t(a: uint, s: principal): Result<bool, uint> { require(mine(s), E); return coin.burn(a, s); }"),
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { let n = allowed[{ owner: s, spender: tx.sender }] ?? return E; require(n >= a, E); return coin.transfer(a, s, r); }"),
            &f("private fn mv(id: uint, s: principal): Result<bool, uint> { require(contract.caller == s, E); return art.transfer(id, s, OWNER); } public fn t(id: uint, s: principal): Result<bool, uint> { return mv(id, s); }"),
            &f("private fn mv(id: uint, s: principal): Result<bool, uint> { return art.transfer(id, s, OWNER); } public fn t(id: uint, s: principal): Result<bool, uint> { require(tx.sender == s, E); return mv(id, s); }"),
            // A role check, a guard of the caller that names no parameter, covers them all: a
            // constant, a data variable, a map keyed by the caller, a function that reads it,
            // `!=`, `?`, a `match`, in the private function, before `map`.
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { require(tx.sender == OWNER, E); return coin.transfer(a, s, r); }"),
            &f("public fn t(a: uint, s: principal): Result<bool, uint> { require(contract.caller == controller, E); return coin.burn(a, s); }"),
            &f("public fn t(a: uint, s: principal): Result<bool, uint> { require(admins[contract.caller] ?? false, E); return coin.burn(a, s); }"),
            &f("private fn is_admin(): bool { return tx.sender == OWNER; } public fn t(a: uint, s: principal): Result<bool, uint> { require(is_admin(), E); return coin.burn(a, s); }"),
            &f("public fn t(id: uint, s: principal): Result<bool, uint> { if contract.caller != OWNER { return E; } return art.burn(id, s); }"),
            &f("private fn authorise(): Result<bool, uint> { require(contract.caller == OWNER, E); return ok(true); } public fn t(a: uint, s: principal): Result<bool, uint> { authorise()?; return coin.burn(a, s); }"),
            &f("public fn t(a: uint, s: principal): Result<bool, uint> { return match admins[contract.caller] { some(_on) => coin.burn(a, s), none => E }; }"),
            &f("private fn mv(id: uint, s: principal): Result<bool, uint> { require(contract.caller == OWNER, E); return art.transfer(id, s, OWNER); } public fn t(id: uint, s: principal): Result<bool, uint> { return mv(id, s); }"),
            &f("private fn one(o: principal): Result<bool, uint> { return coin.burn(1, o); } \
                public fn t(os: List<principal, 4>): Result<bool, uint> { require(contract.caller == OWNER, E); let _ = os.map(one); return ok(true); }"),
            &f("public fn t(a: uint, s: principal): Result<bool, uint> { require(contract.caller == OWNER || tx.sender == s, E); return coin.burn(a, s); }"),
            // Each operand of `&&` is a guard: a role beside a parameter.
            &f("public fn t(a: uint, s: principal): Result<bool, uint> { require(contract.caller == OWNER && a > 0, E); return coin.burn(a, s); }"),
            &f("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { require(a > 0 && (r != s && tx.sender == OWNER), E); return coin.transfer(a, s, r); }"),
            // A value computed from the caller and no parameter stands for it.
            &f("public fn t(a: uint, s: principal): Result<bool, uint> { let admin = admins[contract.caller] ?? false; require(admin, E); return coin.burn(a, s); }"),
            &f("public fn t(a: uint, s: principal): Result<bool, uint> { let entry = admins[tx.sender]; let on = entry ?? false; if !on { return E; } return coin.burn(a, s); }"),
            &f("private fn is_admin(): bool { return tx.sender == OWNER; } public fn t(a: uint, s: principal): Result<bool, uint> { let allowed_here = is_admin(); require(allowed_here, E); return coin.burn(a, s); }"),
            // Not a parameter: the caller, the contract, a constant, storage; a mint.
            &f("public fn t(a: uint, r: principal): Result<bool, uint> { coin.transfer(a, tx.sender, r)?; coin.mint(a, r)?; return coin.transfer(a, OWNER, r); }"),
            &f("public fn t(a: uint, r: principal): Result<bool, uint> { return as contract with ft(coin, a) { coin.transfer(a, contract.self, r)? }; }"),
            // A private function is reported where a public one gives it a parameter.
            &f("@allow(unused-private) private fn mv(id: uint, s: principal): Result<bool, uint> { return art.transfer(id, s, OWNER); }"),
            // Silenced in the public function, or in the private one, which trusts its callers.
            &f("@allow(unchecked-sender) public fn t(a: uint, s: principal): Result<bool, uint> { return coin.burn(a, s); }"),
            &f("private fn mv(id: uint, s: principal): Result<bool, uint> { @allow(unchecked-sender) return art.transfer(id, s, OWNER); } public fn t(id: uint, s: principal): Result<bool, uint> { return mv(id, s); }"),
        ]);
        let module = Parser::parse(&format!(
            "contract Example {{ {} }}",
            f("public fn give(a: uint, sender: principal, r: principal): Result<bool, uint> { return coin.transfer(a, sender, r); }")
        ))
        .unwrap();
        let typed = typer::check(&module, None);
        assert_eq!(
            linted(&module, &typed, Some(&[]))[0].message,
            "`sender` is a parameter of `give`; `coin.transfer(a, sender, r)` moves tokens out of \
             it without checking that it is the caller. Unlike `stx.transfer`, a token transfer \
             or burn does not require its sender to be `tx.sender`: anyone can call `give` with \
             the principal of another holder. Check it first, `require(tx.sender == sender, \
             ERR_NOT_OWNER);`, or restrict the caller to a role, `require(contract.caller == \
             ADMIN, ERR_NOT_ADMIN);`; if another check authorises the call, say so with \
             `@allow(unchecked-sender)`"
        );
        // A call of another contract in the operand of an exit restricts nobody, even given the
        // caller; it checks a parameter that it names with the caller. In a condition, a read
        // of another contract that names the caller is a role check.
        let g = |body: &str| format!("import vault from .vault; contract Example {{ {d} {body} }}");
        let cases: &[(&str, &[&str])] = &[
            ("public fn t(a: uint, s: principal): Result<bool, uint> { vault.deposit(tx.sender)?; return coin.burn(a, s); }", &["s"]),
            ("public fn t(a: uint, s: principal): Result<bool, uint> { let me = contract.caller; let _ = vault.deposit(me) ?? return E; return coin.burn(a, s); }", &["s"]),
            ("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { vault.credit(tx.sender, r)?; return coin.transfer(a, s, r); }", &["s"]),
            ("public fn t(a: uint, s: principal, r: principal): Result<bool, uint> { vault.credit(tx.sender, s)?; return coin.transfer(a, s, r); }", &[]),
            ("public fn t(a: uint, s: principal): Result<bool, uint> { require(vault.is_member(contract.caller), E); return coin.burn(a, s); }", &[]),
            ("private fn authorise(): Result<bool, uint> { return vault.deposit(tx.sender); } public fn t(a: uint, s: principal): Result<bool, uint> { authorise()?; return coin.burn(a, s); }", &[]),
        ];
        for (body, places) in cases {
            let src = g(body);
            let expected: Vec<(&str, String)> = places
                .iter()
                .map(|p| (UNCHECKED_SENDER, (*p).to_owned()))
                .collect();
            assert_eq!(warnings_of(&src), expected, "{src}");
        }
    }
    #[test]
    fn clarinet_lints_are_relayed_at_the_lucid_source() {
        let src = "@allow(clarinet:unused_map) contract Example {\n    const UNUSED = 1u;\n    map idle: Map<uint, uint>;\n    readonly fn f(x: int): int { return -x + 0; }\n    @allow(clarinet:unused_trait) readonly fn g(): uint { return { a: 1u }.a; }\n    readonly fn h(x: int): int {\n        @allow(clarinet:noop)\n        let y = x * 1;\n        @allow(clarinet:unnecessary_tuple)\n        let z = y / 1;\n        return z;\n    }\n}\n";
        let module = Parser::parse(src).unwrap();
        let typed = typer::check(&module, None);
        let built = crate::lower::lower(src, 7, &module, None, &typed).unwrap();
        let line = |needle: &str| {
            let at = built.program.text.find(needle).unwrap();
            let line = built.program.text[..at].matches('\n').count() + 1;
            let column = at - built.program.text[..at].rfind('\n').map_or(0, |i| i + 1) + 1;
            (line, column)
        };
        let lint = |name: &str,
                    message: &str,
                    suggestion: Option<&str>,
                    (line, column): (usize, usize),
                    width: usize| Relayed {
            lint: name.into(),
            message: message.into(),
            suggestion: suggestion.map(str::to_owned),
            line,
            column,
            end_line: line,
            end_column: column + width - 1,
        };
        let found = relay(
            &module,
            &built.program,
            "example",
            &[
                lint(
                    "unused_const",
                    "constant `UNUSED` never used",
                    None,
                    line("(define-constant"),
                    10,
                ),
                lint(
                    "unused_map",
                    "map `idle` never used",
                    None,
                    line("(define-map"),
                    10,
                ),
                lint(
                    "noop",
                    "`-` with fewer than 2 operands has no effect",
                    None,
                    line("(- x)"),
                    5,
                ),
                lint(
                    "noop",
                    "adding zero has no effect",
                    Some("Replace with `(- x)`"),
                    line("(+ (- x) 0)"),
                    11,
                ),
                lint(
                    "unnecessary_tuple",
                    "single-field tuple is unnecessary",
                    None,
                    line("{ a: u1 }"),
                    9,
                ),
                // Silenced by the `@allow` of its statement.
                lint(
                    "noop",
                    "multiplying by one has no effect",
                    Some("Replace with `x`"),
                    line("(* x 1)"),
                    7,
                ),
                // A message that Lucid does not know: as Clarinet writes it, with the place.
                lint("noop", "a new kind of no-op", None, line("(/ y 1)"), 7),
            ],
        );
        let shown: Vec<(&str, &str, &str)> = found
            .iter()
            .map(|d| match d.severity {
                Severity::Warning(name) => (name, &src[d.at..d.end], d.message.as_str()),
                Severity::Error => unreachable!(),
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("clarinet:unused_const", "UNUSED", "constant `UNUSED` is never used"),
                ("clarinet:noop", "-x + 0", "`-x + 0`: adding zero has no effect; write `-x`"),
                ("unused-allow", "clarinet:unused_trait", "`@allow(clarinet:unused_trait)` silences no warning where it is written: remove it. An @allow without purpose would later silence, unreviewed, a new warning"),
                ("clarinet:unnecessary_tuple", "{ a: 1u }", "`{ a: 1u }` is a tuple of a single field: use its value directly"),
                ("unused-allow", "clarinet:unnecessary_tuple", "`@allow(clarinet:unnecessary_tuple)` silences no warning where it is written: remove it. An @allow without purpose would later silence, unreviewed, a new warning"),
                ("clarinet:noop", "y / 1", "a new kind of no-op (generated contract `example`, line 13, column 12: `(/ y 1)`)"),
            ]
        );
        assert_eq!(known("clarinet:unused_map", "`allow`", true), Ok(()));
        assert_eq!(
            known("clarinet:unused_binding", "`allow`", true),
            Err("the Clarinet lint `unused_binding` in `allow` is not relayed by Lucid: Lucid reports it as `unused-binding`".into())
        );
        assert!(known("clarinet:unused_maps", "`allow`", true)
            .unwrap_err()
            .starts_with(
                "unknown Clarinet lint `unused_maps` in `allow`; close name: clarinet:unused_map"
            ));
    }
    #[test]
    fn a_doc_comment_that_documents_nothing_is_reported() {
        crate::tests::on_the_stack_of_lucidc(a_doc_comment_that_documents_nothing_is_reported_deep);
    }
    fn a_doc_comment_that_documents_nothing_is_reported_deep() {
        warned(
            UNUSED_DOC,
            &[
                // In a body, at its end, after code, before a parameter or a field of a tuple
                // type, before a `clarity` block, at the end of the contract.
                (
                    "readonly fn f(a: uint): uint {\n/// a\nlet b = a; /// c\nreturn b;\n/// d\n}",
                    &["/// a", "/// c", "/// d"],
                ),
                (
                    "readonly fn f(\n/// a\na: uint): { b: uint } { return {\n/// b\nb: a }; }",
                    &["/// a", "/// b"],
                ),
                (
                    "map m: Map<{\n/// a\na: uint }, uint>;\n/// b\nclarity { }",
                    &["/// a", "/// b"],
                ),
                ("const A = 1u;\n/// a\n", &["/// a"]),
            ],
        );
        // The doc comments of declarations, of fields and of methods document them.
        silent(&[
            "\n/// a\nconst A = 1u;\n/// b\nstruct S {\n/// c\na: uint }\n/// d\ntype T = uint;\n\
             /// e\ntrait i {\n/// f\nfn m(): Result<bool, uint>; }\n\
             /// g\n@allow(unwrap-panic)\n/// h\nreadonly fn f(o: uint?): uint { return o!; }",
        ]);
        // Silenced by the `@allow` in force where it stands: a statement, a function, the
        // contract.
        silent(&[
            "readonly fn f(a: uint): uint { @allow(unused-doc) if a > 1 {\n/// a\nprint(a); } return a; }",
            "@allow(unused-doc) readonly fn f(\n/// a\na: uint): uint {\n/// b\nreturn a; }",
        ]);
        assert_eq!(
            warnings_of(
                "/// a\nimport { x as X } from 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.t;\n\
                         @allow(unused-doc, unused-import) contract C {\n/// b\n}"
            ),
            []
        );
        // At the depth of 64 nested `if`s, each statement is measured once (the walk would take
        // 2^64 steps otherwise).
        let deep = format!(
            "public fn f(n: uint): Result<bool, uint> {{ {}\n/// a\nprint(n); {} return ok(true); }}",
            "if n > 1 { ".repeat(64),
            "} ".repeat(64)
        );
        assert_eq!(warnings(&deep), [(UNUSED_DOC, "/// a".to_owned())]);
        assert_eq!(
            warnings(
                "readonly fn f(a: uint): uint { @allow(unused-doc) let b = a;\n/// a\nreturn b; }"
            ),
            [
                (UNUSED_ALLOW, "unused-doc".to_owned()),
                (UNUSED_DOC, "/// a".to_owned())
            ]
        );
    }
    #[test]
    fn the_tags_and_the_form_of_a_doc_comment_are_checked() {
        let messages = |src: &str| -> Vec<(&'static str, String, String)> {
            let module = Parser::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            let typed = typer::check(&module, None);
            linted(&module, &typed, Some(&[]))
                .into_iter()
                .map(|d| match d.severity {
                    Severity::Warning(name) => (name, src[d.at..d.end].to_owned(), d.message),
                    Severity::Error => panic!("{src}: {}", d.message),
                })
                .collect()
        };
        let found = messages(
            "/// The contract.\n/// @author me\ncontract C {\n\
             /// The reason.\n/// @error ERR_X\nconst ERR_X = err(1);\n\
             /// @param a nothing\nstate s: uint = 0;\n\
             /// Gets.\n/// @notice old\n/// @dev more\n/// @parm a The a.\n/// @param b: The b.\n\
             /// @return the b\n/// @throws ERR_X\n///\n/// Prose after.\n\
             readonly fn f(a: uint, b: uint): uint { return a + b; }\n\
             /// Errors are listed.\n///\n/// # Errors\n/// ## Parameters\n\
             readonly fn g(): uint { return 1; }\n\
             /** Old. */\nconst B = 1u;\n\
             trait i {\n/// @error ERR_X x\n/// @name(\"x\")\nfn m(): Result<bool, uint>; } }",
        );
        let shown: Vec<(&str, &str)> = found.iter().map(|(n, at, _)| (*n, at.as_str())).collect();
        assert_eq!(
            shown,
            [
                (DOC_TAG, "@author"),
                (DOC_TAG, "@error"),
                (DOC_TAG, "@param"),
                (DOC_TAG, "@notice"),
                (DOC_TAG, "@dev"),
                (DOC_TAG, "@parm"),
                (DOC_TAG, ":"),
                (DOC_TAG, "@return"),
                (DOC_TAG, "@throws"),
                (DOC_TAG, "Prose after."),
                (DOC_TAG, "# Errors"),
                (DOC_TAG, "## Parameters"),
                (DOC_TAG, "/**"),
                (DOC_TAG, "@error"),
                (DOC_TAG, "@name"),
            ]
        );
        let message = |at: &str| -> &str { &found.iter().find(|(_, a, _)| a == at).unwrap().2 };
        assert_eq!(
            message("@parm"),
            "`@parm` is not a Lucid doc tag: Lucid has two, `@param name text` and `@error \
             ERR_NAME text`; did you mean `@param`?"
        );
        assert_eq!(
            message(":"),
            "`@param b:`: write `@param b text`, the name then the text, without `:`"
        );
        assert_eq!(
            message("@notice"),
            "`@notice` is not a Lucid doc tag: the first paragraph of a doc comment is its \
             summary; remove `@notice`"
        );
        // Silenced before the function, or before `contract`.
        let quiet = messages(
            "@allow(doc-tag) contract C {\n/// @notice x\nconst A = 1u;\n\
             @allow(doc-tag)\n/// @dev\nreadonly fn f(): uint { return A; } }",
        );
        assert_eq!(
            quiet
                .iter()
                .map(|(n, at, _)| (*n, at.as_str()))
                .collect::<Vec<_>>(),
            []
        );
    }
    #[test]
    fn the_names_of_a_doc_comment_are_resolved() {
        let found = |src: &str| -> Vec<(&'static str, String, String)> {
            let module = Parser::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            let typed = typer::check(&module, None);
            linted(&module, &typed, Some(&[]))
                .into_iter()
                .filter(|d| d.severity != Severity::Warning(UNUSED_PRIVATE))
                .map(|d| match d.severity {
                    Severity::Warning(name) => (name, src[d.at..d.end].to_owned(), d.message),
                    Severity::Error => panic!("{src}: {}", d.message),
                })
                .collect()
        };
        // Everything resolves: the declarations, the contract, a parameter, a field, a method, a
        // definition of a `clarity` block, an error constant through another constant.
        let quiet = found(
            "/// [Coin], [ERR_A], [ERR_B], [mint], [S.a], [feed.price], [`raw-one`], [count].\n\
             contract Coin {\n\
             const ERR_A = err(1);\n/// Another name.\nconst ERR_B = ERR_A;\n\
             state count: uint = 0;\nstruct S { a: uint }\n\
             trait feed {\n/// [asset]\n/// @param asset The asset.\n\
             fn price(asset: principal): Result<uint, uint>; }\n\
             clarity { (define-read-only (raw-one) u1) }\n\
             /// Mints [amount] of [S]; see [ERR_A].\n///\n/// @param amount The amount.\n\
             /// @error ERR_A When.\n/// @error ERR_B\n\
             public fn mint(amount: uint): Result<bool, uint> {\n\
             require(amount > count, ERR_A);\nrequire(amount > 1, ERR_B);\nreturn ok(true); } }",
        );
        assert_eq!(quiet, []);
        let warned = found(
            "contract Coin {\nconst ERR_A = err(1);\nconst LIMIT = 5u;\nstruct S { a: uint }\n\
             /// [mnt], [S.b], [tx.sender], [get-balance], [token-id].\n///\n\
             /// @param amout x\n/// @param token-id x\n/// @param amount x\n\
             /// @param amount x\n/// @param token_id\n/// @param\n\
             /// @error LIMIT\n/// @error ERR_UNKNOWN\n/// @error ERR_A\n/// @error ERR_A\n\
             public fn mint(amount: uint, token_id: uint): Result<bool, uint> {\n\
             require(amount > LIMIT + token_id, ERR_A);\nreturn ok(true); }\n\
             /// @param x Nothing.\nreadonly fn get_balance(): uint { return 1; } }",
        );
        let shown: Vec<(&str, &str)> = warned.iter().map(|(n, at, _)| (*n, at.as_str())).collect();
        assert_eq!(
            shown,
            [
                (DOC_REFERENCE, "[mnt]"),
                (DOC_REFERENCE, "[S.b]"),
                (DOC_REFERENCE, "[tx.sender]"),
                (DOC_REFERENCE, "[get-balance]"),
                (DOC_REFERENCE, "[token-id]"),
                (DOC_REFERENCE, "amout"),
                (DOC_REFERENCE, "token-id"),
                (DOC_REFERENCE, "amount"),
                (DOC_REFERENCE, "token_id"),
                (DOC_REFERENCE, "@param"),
                (DOC_REFERENCE, "LIMIT"),
                (DOC_REFERENCE, "ERR_UNKNOWN"),
                (DOC_REFERENCE, "ERR_A"),
                (DOC_REFERENCE, "x"),
            ]
        );
        let messages: Vec<&str> = warned.iter().map(|w| w.2.as_str()).collect();
        assert_eq!(
            messages[0],
            "`[mnt]` links to nothing: no declaration, import or parameter is named `mnt`; did \
             you mean `mint`? Brackets without a link are written `\\[mnt\\]`, and code \
             `` `mnt` ``"
        );
        assert_eq!(
            messages[1],
            "`[S.b]` links to nothing: `S` has no field `b`; its fields are `a`; did you mean \
             `a`?"
        );
        assert_eq!(
            messages[4],
            "`[token-id]`: write the Lucid name, `token_id`; `token-id` is its Clarity name"
        );
        assert_eq!(
            messages[5],
            "`@param amout` names no parameter of `mint`: its parameters are `amount` and \
             `token_id`; did you mean `amount`?"
        );
        assert_eq!(
            messages[10],
            "`@error LIMIT` names a constant that is not an error: an `@error` names a constant \
             whose value is `err(…)`"
        );
        assert_eq!(
            messages[11],
            "`@error ERR_UNKNOWN` names no constant of the contract; its error constants are \
             `ERR_A`"
        );
        assert_eq!(
            messages[13],
            "`@param x` names no parameter: `get_balance` has none"
        );
        // Silenced before the function.
        assert_eq!(
            found(
                "contract C {\n@allow(doc-reference)\n/// [nothing]\n\
                 readonly fn f(): uint { return 1; } }"
            ),
            []
        );
    }
    #[test]
    fn an_error_list_is_checked_against_the_errors_returned() {
        let found = |src: &str| -> Vec<(&'static str, String, String)> {
            let module = Parser::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            let typed = typer::check(&module, None);
            assert!(
                typed.errors.is_empty(),
                "{src}: {}",
                typed.errors[0].message
            );
            linted(&module, &typed, Some(&[]))
                .into_iter()
                .map(|d| match d.severity {
                    Severity::Warning(name) => (name, src[d.at..d.end].to_owned(), d.message),
                    Severity::Error => panic!("{src}: {}", d.message),
                })
                .collect()
        };
        let src = "contract C {\n\
            const ERR_A = err(1);\nconst ERR_B = err(2);\nconst ERR_C = err(3);\n\
            /// @error ERR_A\n\
            private fn check(c: bool): Result<bool, uint> {\nrequire(c, ERR_A);\nreturn ok(true); }\n\
            /// Lists one error of three, and one it never returns.\n///\n\
            /// @error ERR_B\n/// @error ERR_C\n\
            public fn f(c: bool, n: uint): Result<bool, uint> {\nrequire(n > 0, ERR_B);\n\
            check(c)?;\nreturn ok(true); }\n\
            /// Open: a response rebuilt; nothing is said of what it does not find.\n///\n\
            /// @error ERR_C\n\
            public fn g(r: Result<bool, uint>): Result<bool, uint> {\n\
            return match r { ok(v) => ok(v), err(e) => err(e) }; }\n\
            /// No `@error`: not checked.\n\
            public fn h(): Result<bool, uint> { return ERR_C; }\n\
            /// @error ERR_A\n@allow(doc-errors)\n\
            public fn k(): Result<bool, uint> { return ERR_C; } }";
        let warned = found(src);
        let shown: Vec<(&str, &str)> = warned.iter().map(|(n, at, _)| (*n, at.as_str())).collect();
        assert_eq!(shown, [(DOC_ERRORS, "@error"), (DOC_ERRORS, "ERR_C"),]);
        assert_eq!(
            warned[0].2,
            "the doc of `f` lists its errors but not `ERR_A`, which `f` returns through `check` \
             at line 15 (`check(c)?;`): add `@error ERR_A`"
        );
        assert_eq!(
            warned[1].2,
            "`@error ERR_C`: `f` never returns it, neither directly nor through the functions \
             of the contract it calls; remove the line"
        );
        // A constant that the doc misses, returned directly.
        let missing = found(
            "contract C {\nconst ERR_A = err(1);\nconst ERR_B = err(2);\n\
             /// @error ERR_A\npublic fn f(n: uint): Result<bool, uint> {\n\
             require(n > 0, ERR_A);\nlet m = n - 1;\nrequire(m > 0, ERR_B);\nreturn ok(true); } }",
        );
        assert_eq!(
            missing.iter().map(|w| w.2.as_str()).collect::<Vec<_>>(),
            [
                "the doc of `f` lists its errors but not `ERR_B`, which `f` returns at line 8 \
              (`require(m > 0, ERR_B);`): add `@error ERR_B`"
            ]
        );
        // An error code, `err(CODE)` (v0.21): an error that no constant names, the list open.
        let coded = found(
            "contract C {\nconst ERR_A = err(1);\nconst ERR_B = err(2);\nconst CODE = 3;\n\
             /// @error ERR_A\n/// @error ERR_B\npublic fn f(n: uint): Result<bool, uint> {\n\
             require(n > 0, err(CODE));\nreturn ERR_A; } }",
        );
        assert_eq!(coded, []);
    }
    #[test]
    fn every_warning_is_documented_once() {
        let names: BTreeSet<&str> = WARNINGS.iter().map(|w| w.0).collect();
        assert_eq!(names.len(), WARNINGS.len());
        assert_eq!(names.len(), 20);
        // A retired warning is no longer one, and its name is refused with the reason.
        for (retired, why) in RETIRED {
            assert!(!names.contains(retired), "{retired}");
            let message = Parser::parse(&format!(
                "@allow({retired}) contract Example {{ readonly fn f(): uint {{ return 1; }} }}"
            ))
            .err()
            .unwrap()
            .message;
            assert!(
                message.starts_with(&format!(
                    "unknown warning `{retired}` in `@allow(…)` ({why}); \
                     warnings: unwrap-panic, "
                )),
                "{message}"
            );
        }
    }
}
