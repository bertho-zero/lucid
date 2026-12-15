// Local type checker. It runs before Clarinet and reports, in Lucid terms and at the
// faulty expression, the type errors Clarity would refuse. It never refuses what Clarity
// accepts: a construct it does not cover gets `Ty::Unknown`, and Clarinet decides.
//
// The types are the ones Clarity infers, not the declared ones: `ok(true)` is a
// `Result<bool, _>`, a function that only returns `none` is a `_?` for its callers, and
// the declared type of a function only has to admit the inferred one.
use crate::ast::*;
use crate::lower::{
    block_family, literal_bound, properties, AS_MAX_LEN, CONTEXT, CONTEXT_CALLS,
    SEQUENCE_FUNCTIONS, VALUE_METHODS,
};
use crate::names::{self, Externals, Interface};
use crate::types::{self, admits, join, optional, response, Field, Ty};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

// An error or a warning (diagnostics.rs).
pub use crate::diagnostics::Severity;
use crate::diagnostics::{
    ARITY, DEFAULT_FIELDS, EMPTY_ELEMENT, FOLD_INITIAL, PROPAGATION_ALWAYS_OK, TUPLE_FIELDS,
};
pub struct Diagnostic {
    pub at: At,
    pub end: At,
    pub message: String,
    pub severity: Severity,
    // The code of an error that has one (diagnostics.rs, `ARITY`…).
    pub code: Option<&'static str>,
}
// Parameters under their Clarity names, and the result as callers see it.
#[derive(Clone, Debug)]
pub struct Signature {
    pub params: Vec<(String, Ty)>,
    pub result: Ty,
}
pub type Methods = BTreeMap<String, Signature>;
// What a contract offers to its callers, typed, under its real Clarity names.
#[derive(Clone, Debug, Default)]
pub struct Signatures {
    pub functions: Methods,
    pub traits: BTreeMap<String, Methods>,
}

// The outcome for one contract. Types are found by the address of the expression or of
// the binding name: the module must not be changed between checking and lowering.
#[derive(Default)]
pub struct Typed {
    types: HashMap<usize, Ty>,
    bindings: HashMap<usize, Ty>,
    contracts: BTreeMap<String, ContractRef>,
    // The integer literals written without a suffix that their context reads as `uint`.
    uints: HashSet<usize>,
    // The identifiers of an allowance `nft(token, ids)` on a token of this contract, by the
    // address of `ids`: the token as written and the type of its identifiers.
    token_ids: HashMap<usize, (String, Ty)>,
    // The functions given to `fold` whose order of parameters may be the reverse of the one
    // Clarity uses, by the address of the function argument (lint.rs, `fold-order`).
    folds: HashMap<usize, FoldOrder>,
    pub errors: Vec<Diagnostic>,
    pub signatures: Signatures,
    // The interface as Clarinet writes it (`contract interface`), from the inferred types.
    pub interface: Value,
    // Contracts of the project whose signatures were wanted before they were checked.
    pub missing: Vec<String>,
    // The type of each definition of the contract, by its Clarity name, as Lucid writes it, for
    // the hover of the language server (v0.14, step 14b-7): `uint`, `Map<principal, uint>`,
    // `NonFungible<uint>`, `(amount: uint): Result<bool, uint>` for a function.
    pub declared: BTreeMap<String, String>,
    // The type of each constant and state variable, and the result of each function, by its
    // Clarity name: the members that the completion of the language server proposes after it
    // (v0.14, step 14b-8).
    pub values: BTreeMap<String, Ty>,
    // The declared result of each function of the contract, by its Clarity name, and its
    // signature as the source declares it, `(amount: uint): Result<bool, uint>`, beside the one
    // inferred in `declared`: the editor shows the type that a function publishes when it is
    // another one (v0.17, step 17c).
    pub returns: BTreeMap<String, Ty>,
    pub written: BTreeMap<String, String>,
}
// A function given to `fold` that Clarity calls `f(item, accumulator)`, the reverse of a
// `reduce`, and whose parameters would also accept the reverse order.
#[derive(Clone, Debug)]
pub enum FoldOrder {
    // A function of the contract, as the source writes it, and its two parameters.
    Reversible {
        function: String,
        first: (String, Ty),
        second: (String, Ty),
    },
    // A native function that is not commutative (`-`, `/`, `mod`, `pow`, the shifts), and the
    // type of the items.
    Native(String, Ty),
}
// The native functions whose result changes when their two arguments are swapped.
pub const NON_COMMUTATIVE: &[&str] = &["-", "/", "mod", "pow", "bit-shift-left", "bit-shift-right"];
const UNKNOWN: Ty = Ty::Unknown;
impl Typed {
    pub fn of(&self, e: &Expr) -> &Ty {
        self.types
            .get(&(e as *const Expr as usize))
            .unwrap_or(&UNKNOWN)
    }
    pub fn binding(&self, n: &Name) -> &Ty {
        self.bindings
            .get(&(n as *const Name as usize))
            .unwrap_or(&UNKNOWN)
    }
    // Whether this literal, written without the suffix `u`, is a `uint` by inference.
    pub fn uint(&self, e: &Expr) -> bool {
        self.uints.contains(&(e as *const Expr as usize))
    }
    // The token an allowance `nft(token, ids)` names when this contract declares it, and
    // the type of its identifiers.
    pub fn token_ids(&self, ids: &Expr) -> Option<&(String, Ty)> {
        self.token_ids.get(&(ids as *const Expr as usize))
    }
    // What may be reversed in `xs.fold(f, initial)`, by the argument `f`.
    pub fn fold_order(&self, f: &Expr) -> Option<&FoldOrder> {
        self.folds.get(&(f as *const Expr as usize))
    }
    // The contract literal a constant holds, under the Clarity name of the constant.
    pub fn contract(&self, constant: &str) -> Option<&ContractRef> {
        self.contracts.get(constant)
    }
    // Whether the body of an asset block ends with a response, which the block gives inside its
    // own, `Result<Result<T, E>, uint>` (v0.18, step 18c): Clarity 7 refuses a response there,
    // and the lowering carries it out as `(some r)`.
    pub fn carried(&self, scope: &AssetScope) -> bool {
        scope.body.end == End::Value && self.of(&scope.body.tail).is_response()
    }
    // The asset block whose body ends with a response, when `e` is one, or `?`, `!` or
    // `?? return e` on one.
    pub fn carrier<'e>(&self, e: &'e Expr) -> Option<&'e AssetScope> {
        let x = match &e.kind {
            ExprKind::Try(x) | ExprKind::Force(x) | ExprKind::Unwrap(x, _) => x,
            _ => e,
        };
        match &x.kind {
            ExprKind::Assets(scope) if self.carried(scope) => Some(scope),
            _ => None,
        }
    }
}

// Why a `Result` that is not handled, or not of the type wanted, comes from an asset block whose
// body ends with a response (v0.18, step 18c): the block gives that response as its value, where
// the body may have been meant to propagate its error. `written` quotes an expression as the
// source writes it; `capital` starts the sentence.
pub(crate) fn carried_hint(
    scope: &AssetScope,
    written: &dyn Fn(&Expr) -> String,
    capital: bool,
) -> String {
    let block = match scope.owner {
        Some(_) => "restrict assets",
        None => "as contract",
    };
    let the = if capital { "The" } else { "the" };
    let tail = &scope.body.tail;
    let short = |x: &Expr| Some(written(x)).filter(|text| text.len() <= 40);
    if let ExprKind::Call(target, args) = &tail.kind {
        if let (ExprKind::Name(n), [value]) = (&target.kind, args.as_slice()) {
            if !n.exact && n.text == "ok" {
                let alone = short(value).map_or(String::new(), |v| format!(", `{v}`"));
                return format!(
                    "{the} body of `{block}` ends with `ok(…)`, which the block gives as its \
                     value: end the body with the value alone{alone}"
                );
            }
        }
    }
    let end = match &tail.kind {
        ExprKind::Call(target, _) => format!("end the body with `{}(…)?`", written(target)),
        ExprKind::Name(_) | ExprKind::Member(..) | ExprKind::Index(..) | ExprKind::Path(_) => {
            match short(tail) {
                Some(text) => format!("end the body with `{text}?`"),
                None => "follow the response that ends the body with `?`".to_owned(),
            }
        }
        _ => "follow the response that ends the body with `?`".to_owned(),
    };
    format!(
        "{the} body of `{block}` ends with a response, which the block gives as its value: to \
         propagate its error, {end}"
    )
}

// ---- Clarity declarations: dependencies and `clarity { … }` blocks ----

// A Clarity type signature. Anything unexpected is left unknown.
pub fn clarity_type(form: &Sexp) -> Ty {
    fn bound(form: Option<&Sexp>) -> Option<u32> {
        form?
            .text
            .strip_prefix('u')
            .unwrap_or(&form?.text)
            .parse()
            .ok()
    }
    let text = form.text.as_str();
    if form.items.is_empty() && !text.starts_with(['(', '{']) {
        return match text {
            "int" => Ty::Int,
            "uint" => Ty::Uint,
            "bool" => Ty::Bool,
            "principal" => Ty::Principal,
            _ => match text.strip_prefix('<').and_then(|t| t.strip_suffix('>')) {
                Some(alias) if !alias.is_empty() => Ty::Trait(alias.into()),
                _ => Ty::Unknown,
            },
        };
    }
    if text.starts_with('{') {
        return curly_tuple(form).unwrap_or(Ty::Unknown);
    }
    let args = form.items.get(1..).unwrap_or(&[]);
    let built = match (form.head(), args) {
        ("buff", [n]) => bound(Some(n)).map(Ty::Buff),
        ("string-ascii", [n]) => bound(Some(n)).map(Ty::Ascii),
        ("string-utf8", [n]) => bound(Some(n)).map(Ty::Utf8),
        ("list", [n, item]) => bound(Some(n)).map(|n| types::list(clarity_type(item), n)),
        ("optional", [inner]) => Some(optional(clarity_type(inner))),
        ("response", [ok, err]) => Some(response(clarity_type(ok), clarity_type(err))),
        ("tuple", fields) => fields
            .iter()
            .map(|f| match f.items.as_slice() {
                [name, ty] if name.items.is_empty() => {
                    Some(types::clarity_field(&name.text, clarity_type(ty)))
                }
                _ => None,
            })
            .collect::<Option<Vec<Field>>>()
            .map(types::tuple),
        _ => None,
    };
    built.unwrap_or(Ty::Unknown)
}
// `{a: uint, b: (buff 2)}` : the Clarity reader leaves `a:` and `uint,` as words.
fn curly_tuple(form: &Sexp) -> Option<Ty> {
    enum Piece<'a> {
        Word(&'a str),
        Colon,
        Comma,
        Form(&'a Sexp),
    }
    let mut pieces = vec![];
    for item in &form.items {
        if !item.items.is_empty() || item.text.starts_with(['(', '{']) {
            pieces.push(Piece::Form(item));
            continue;
        }
        let mut rest = item.text.as_str();
        while !rest.is_empty() {
            let cut = rest.find([':', ',']).unwrap_or(rest.len());
            if cut > 0 {
                pieces.push(Piece::Word(&rest[..cut]));
                rest = &rest[cut..];
            } else {
                pieces.push(if rest.starts_with(':') {
                    Piece::Colon
                } else {
                    Piece::Comma
                });
                rest = &rest[1..];
            }
        }
    }
    let mut fields = vec![];
    let mut pieces = pieces.into_iter().peekable();
    while pieces.peek().is_some() {
        let Some(Piece::Word(name)) = pieces.next() else {
            return None;
        };
        let Some(Piece::Colon) = pieces.next() else {
            return None;
        };
        let ty = match pieces.next()? {
            Piece::Form(inner) => clarity_type(inner),
            Piece::Word(word) => clarity_type(&Sexp {
                text: word.to_owned(),
                items: vec![],
                at: form.at,
            }),
            _ => return None,
        };
        fields.push(types::clarity_field(name, ty));
        if matches!(pieces.peek(), Some(Piece::Comma)) {
            pieces.next();
        }
    }
    Some(types::tuple(fields))
}
// `(define-public (name (a uint)) body)`: the name, the parameters, and what is known of
// the result without reading the body (a public function returns a response).
pub fn clarity_function(form: &Sexp) -> Option<(String, Signature)> {
    let head = form.items.get(1)?;
    let name = head.items.first()?.text.clone();
    let mut params = vec![];
    for p in &head.items[1..] {
        let [n, ty] = p.items.as_slice() else {
            return None;
        };
        params.push((names::writing(&n.text), clarity_type(ty)));
    }
    let result = if form.head() == "define-public" {
        Ty::sub(response(Ty::Unknown, Ty::Unknown))
    } else {
        Ty::Unknown
    };
    Some((name, Signature { params, result }))
}
// `(define-trait name ((method (uint principal) (response bool uint)) …))`
pub fn clarity_trait(form: &Sexp) -> Option<(String, Methods)> {
    let [_, name, methods, ..] = form.items.as_slice() else {
        return None;
    };
    let mut out = Methods::new();
    for m in &methods.items {
        let [method, args, result] = m.items.as_slice() else {
            return None;
        };
        let params = args
            .items
            .iter()
            .enumerate()
            .map(|(i, ty)| (format!("arg{}", i + 1), clarity_type(ty)))
            .collect();
        let result = clarity_type(result);
        out.insert(method.text.clone(), Signature { params, result });
    }
    Some((name.text.clone(), out))
}

// ---- Registry ----

// The fixed signatures of the registry (`typing`), by Clarity name: the types each
// parameter accepts and the result; no parameters for a keyword.
type Typing = (Option<Vec<Vec<Ty>>>, Ty);
fn registry() -> HashMap<String, Typing> {
    let registry: Value =
        serde_json::from_str(include_str!("primitives.json")).expect("bundled registry");
    let mut out = HashMap::new();
    for row in registry["entries"].as_array().unwrap() {
        let Some(typing) = row["typing"].as_str() else {
            continue;
        };
        let (params, result) = crate::parser::Parser::typing(typing).expect("registry typing");
        let plain = |t: &Type| lift(t, &|_| None, &|_| None, 0);
        let params = params.map(|params| {
            params
                .iter()
                .map(|p| p.iter().map(plain).collect())
                .collect()
        });
        out.insert(
            row["clarity_name"].as_str().unwrap().to_owned(),
            (params, plain(&result)),
        );
    }
    out
}
fn shown(n: &Name) -> String {
    n.to_string()
}
// A type as the source writes it. `alias` tells the names of type aliases; `named` is set when
// one is met. A struct keeps its name, which the exact type then expands.
pub fn spelled(t: &Type, alias: &dyn Fn(&str) -> bool, named: &mut bool) -> String {
    let mut each = |t: &Type| spelled(t, alias, named);
    match t {
        Type::Bound(n) => n.clone(),
        Type::Named(n) if alias(n) => {
            *named = true;
            n.clone()
        }
        Type::Named(n) => n.clone(),
        Type::Alias(n) => format!("`{n}`"),
        Type::Trait(n) => format!("Trait<{n}>"),
        Type::Tuple(fields) => {
            let fields: Vec<String> = fields
                .iter()
                .map(|(n, t)| format!("{n}: {}", spelled(t, alias, named)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        Type::Form(n, args) => match (n.as_str(), args.as_slice()) {
            ("optional", [inner]) => format!("{}?", each(inner)),
            (_, args) => {
                let args: Vec<String> = args.iter().map(each).collect();
                format!("{n}<{}>", args.join(", "))
            }
        },
    }
}
// A written type as a checked one. `alias` gives the type a type name stands for (the tuple of
// a struct, the type of an alias), `tr` the Clarity name of a trait alias.
fn lift(
    t: &Type,
    alias: &dyn Fn(&str) -> Option<Type>,
    tr: &dyn Fn(&Name) -> Option<Rc<str>>,
    depth: usize,
) -> Ty {
    if depth > 64 {
        return Ty::Unknown;
    }
    let bound = |t: Option<&Type>| match t {
        Some(Type::Bound(n)) => n.parse::<u32>().ok(),
        _ => None,
    };
    let tuple = |fields: &Fields| {
        types::tuple(
            fields
                .iter()
                .map(|(n, t)| Field {
                    name: n.clarity(),
                    shown: shown(n),
                    ty: lift(t, alias, tr, depth + 1),
                })
                .collect(),
        )
    };
    match t {
        Type::Bound(_) => Ty::Unknown,
        Type::Named(n) if n == "int" => Ty::Int,
        Type::Named(n) if n == "uint" => Ty::Uint,
        Type::Named(n) if n == "bool" => Ty::Bool,
        Type::Named(n) if n == "principal" => Ty::Principal,
        Type::Named(n) | Type::Alias(n) => match alias(n) {
            Some(Type::Tuple(fields)) => tuple(&fields),
            Some(named) => lift(&named, alias, tr, depth + 1),
            None => Ty::Unknown,
        },
        Type::Trait(n) => tr(n).map_or(Ty::Unknown, Ty::Trait),
        Type::Tuple(fields) => tuple(fields),
        Type::Form(n, args) => {
            let arg = |i: usize| {
                args.get(i)
                    .map_or(Ty::Unknown, |t| lift(t, alias, tr, depth + 1))
            };
            let built = match n.as_str() {
                "Result" => Some(response(arg(0), arg(1))),
                "optional" => Some(optional(arg(0))),
                "List" => bound(args.get(1)).map(|n| types::list(arg(0), n)),
                "Buff" => bound(args.first()).map(Ty::Buff),
                "Ascii" => bound(args.first()).map(Ty::Ascii),
                "Utf8" => bound(args.first()).map(Ty::Utf8),
                _ => None,
            };
            built.unwrap_or(Ty::Unknown)
        }
    }
}

// ---- Checker ----

#[derive(Clone)]
enum Global<'a> {
    Const(&'a Expr, Option<&'a Type>),
    State(&'a Type),
    Map(&'a Type, &'a Type),
    Ft,
    Nft(&'a Type),
    Fn(&'a str, &'a Name, &'a Params, &'a Type, &'a Block),
    Trait(&'a [(Name, Params, Type)]),
    Use(&'a TraitPath),
    // Definitions of a `clarity { … }` block, as far as their declaration tells.
    NativeValue,
    NativeState(Ty),
    NativeMap(Ty, Ty),
    NativeNft(Ty),
    NativeFn(Signature, &'static str),
    NativeTrait(Option<Rc<Methods>>),
}
enum Slot {
    Pending,
    Done(Ty),
}
enum Target {
    Local(String),
    Global(String),
}
// The function being checked: every value that leaves it early is joined in `exits`.
struct Frame {
    name: String,
    declared: Ty,
    // The declared type as a diagnostic shows it: with the type aliases it names (`shown`).
    shown: String,
    exits: Option<Ty>,
    // A `readonly` function: Clarity refuses any write in its body.
    readonly: bool,
    // What its body does that Clarity counts as a write, in source order.
    effects: Vec<Site>,
    // The block of `init` (v0.18), which has no result: its exits stop the deployment, whatever
    // their value.
    init: bool,
    // A property of a test file (v0.20), which has no result either: its `?` fails the case,
    // whatever its error. An invariant, a read-only `bool` where `called(f)` counts the calls.
    property: bool,
    invariant: bool,
}
// Effects, as the read-only checker of Clarity counts them (stacks-core 4.1.0,
// `clarity/src/vm/analysis/read_only_checker/mod.rs`). An expression writes if it applies one
// of the thirteen writing primitives (`var-set`, `map-set`, `map-insert`, `map-delete`, the
// mints, burns and transfers of tokens and of STX), calls a function of the contract whose
// body writes, gives such a function to `map`, `filter` or `fold`, or calls another contract
// other than a read-only function named by a contract literal: a `contract-call?` through a
// trait or a constant is dynamic, and counts as a write. Branches do not matter: a write in a
// branch never taken is still a write. Constants, initial values and supply caps need not
// be read-only.
#[derive(Clone)]
enum Effect {
    // An operation that writes, described ("writes to map `seen`"), and why Clarity counts it.
    Writes(String, Reason),
    // A call of a function of the contract, by its key: it writes if its body does.
    Calls(String),
}
#[derive(Clone, PartialEq)]
enum Reason {
    Write,
    // A call through a trait.
    Trait,
    // A call through a constant that holds a contract literal; the import of the contract and
    // the call through it, which is static.
    Constant(String, String),
    // A call of a public function of another contract.
    Public,
    // A `contract-call?` through a name in a `clarity` block: a trait or a constant.
    Name,
}
// Where an effect is written, and the expression as the source writes it.
#[derive(Clone)]
struct Site {
    at: At,
    end: At,
    written: String,
    effect: Effect,
}
// The thirteen primitives that write (`StxTransfer`… `BurnToken` in the read-only checker),
// described for a message: `target` is the map, the variable or the token they name.
fn writing(primitive: &str, target: &str) -> Option<String> {
    Some(match primitive {
        "map-set" => format!("writes to map `{target}`"),
        "map-insert" => format!("inserts into map `{target}`"),
        "map-delete" => format!("deletes from map `{target}`"),
        "var-set" => format!("writes state variable `{target}`"),
        "ft-mint?" | "nft-mint?" => format!("mints token `{target}`"),
        "ft-burn?" | "nft-burn?" => format!("burns token `{target}`"),
        "ft-transfer?" | "nft-transfer?" => format!("transfers token `{target}`"),
        "stx-transfer?" | "stx-transfer-memo?" => "transfers STX".to_owned(),
        "stx-burn?" => "burns STX".to_owned(),
        _ => return None,
    })
}
#[derive(Clone, Copy, PartialEq)]
enum Leave {
    Value,
    Absent,
    Failed,
}
type Scope = BTreeMap<String, Ty>;

struct Checker<'a> {
    env: Option<&'a Externals>,
    registry: Rc<HashMap<String, Typing>>,
    // Literal inference. A literal without a suffix is an `int` unless its context wants a
    // `uint`: the checker then asks for it (`demands`) and the contract is checked again
    // with the literals asked for read as `uint` (`Typed::uints`).
    demands: HashSet<usize>,
    // The value a `let` without annotation binds, by Clarity name while the binding is the
    // last one of that name, then for each of its uses, by the address of the use.
    inits: HashMap<String, &'a Expr>,
    // The result of the function of each `fold`, by the call (`??` reads it), and the last one,
    // until its call records it.
    folded: HashMap<usize, Ty>,
    fold_result: Option<Ty>,
    origins: HashMap<usize, &'a Expr>,
    // The type each type name stands for: the tuple of a struct, the type of an alias.
    aliases: BTreeMap<&'a str, Type>,
    globals: BTreeMap<String, Global<'a>>,
    // The key of the Lucid spelling of a definition that `@name` publishes under another
    // name: its published name (lower.rs, `define`).
    renamed: BTreeMap<String, String>,
    constants: HashMap<String, Slot>,
    functions: HashMap<String, Slot>,
    traits: HashMap<String, Option<Rc<Methods>>>,
    literals: BTreeMap<Rc<str>, ContractRef>,
    frame: Option<Frame>,
    // The effects of each function checked, by key, and of each function of a `clarity`
    // block, read from its body (`bodies`) when it is first called.
    effects: HashMap<String, Rc<Vec<Site>>>,
    bodies: HashMap<String, &'a Sexp>,
    // Whether a function writes, once known: how (a phrase that follows its name) and why.
    writing: HashMap<String, Option<(String, Reason)>>,
    // While a native function is tried on the items of a sequence, its diagnostics are
    // counted instead of being reported: one message about the whole application replaces them.
    muted: Option<usize>,
    // `r.err()` written under `!` or `?? return` (v0.14): it lowers to `unwrap-err-panic` or
    // `unwrap-err!`, which need only the error type of `r`, where a `match` needs both.
    relaxed: Option<usize>,
    out: Typed,
    missing: BTreeSet<String>,
    // The text of the contract: a diagnostic quotes an expression as the source writes it. Its
    // test files (v0.20), where a line that a message names is counted.
    source: &'a str,
    tests: Option<&'a Tests>,
    // The files whose text follows the contract's in `source` (ast.rs, `Module::files`), and
    // among them the libraries whose functions the contract copies.
    files: Vec<TestFile>,
    segments: Vec<TestFile>,
}
// The function `map`, `filter` or `fold` applies: one of the contract, or a native one.
enum Callee {
    Defined {
        name: String,
        params: Vec<(String, Ty)>,
        result: Ty,
    },
    Native(String),
}
// What the function receives at one position, and the expression it comes from.
#[derive(Clone, Copy, PartialEq)]
enum Fed {
    // The items of a sequence.
    Items,
    // The initial value of `fold`.
    Initial,
    // The result of the previous call of `fold`.
    Accumulated,
}
struct Input<'e> {
    fed: Fed,
    // The expression the value comes from: a sequence, or the initial value.
    at: &'e Expr,
    ty: Ty,
    // The type the expression should have for its unsuffixed literals to be read as `uint`.
    literal: Option<Ty>,
}

// The first field whose type a declared type refuses, through responses, optionals, lists and
// tuples that have the same fields on both sides (v0.15): its path (`btc_lockup.type`), its
// declared and found types, and the found type with the other fields elided. `None` when the
// types differ elsewhere.
struct FieldDifference {
    path: String,
    wanted: Ty,
    found: Ty,
    elided: String,
}
fn field_difference(want: &Ty, have: &Ty) -> Option<FieldDifference> {
    use Ty::*;
    match (want.shape().0, have.shape().0) {
        (Response(ok, err), Response(o, e)) => {
            if !admits(ok, o) {
                let mut d = field_difference(ok, o)?;
                d.elided = format!("Result<{}, {e}>", d.elided);
                Some(d)
            } else if !admits(err, e) {
                let mut d = field_difference(err, e)?;
                d.elided = format!("Result<{o}, {}>", d.elided);
                Some(d)
            } else {
                None
            }
        }
        (Optional(a), Optional(b)) => {
            let mut d = field_difference(a, b)?;
            d.elided = format!("{}?", d.elided);
            Some(d)
        }
        (List(a, n), List(b, m)) if n >= m => {
            let mut d = field_difference(a, b)?;
            d.elided = format!("List<{}, {m}>", d.elided);
            Some(d)
        }
        (Tuple(fs), Tuple(gs))
            if fs.len() == gs.len() && fs.iter().zip(gs.iter()).all(|(f, g)| f.name == g.name) =>
        {
            let (i, (f, g)) = fs
                .iter()
                .zip(gs.iter())
                .enumerate()
                .find(|(_, (f, g))| !admits(&f.ty, &g.ty))?;
            let mut d = field_difference(&f.ty, &g.ty).unwrap_or_else(|| FieldDifference {
                path: String::new(),
                wanted: f.ty.clone(),
                found: g.ty.clone(),
                elided: g.ty.to_string(),
            });
            d.path = if d.path.is_empty() {
                f.shown.clone()
            } else {
                format!("{}.{}", f.shown, d.path)
            };
            let before = if i > 0 { "…, " } else { "" };
            let after = if i + 1 < gs.len() { ", …" } else { "" };
            d.elided = format!("{{ {before}{}: {}{after} }}", g.shown, d.elided);
            Some(d)
        }
        _ => None,
    }
}

// Whether a trait reference stands where a principal is declared (v0.17), directly or inside an
// optional, a response, a list or a tuple: Clarity refuses it, `contract.of(t)` repairs it.
fn trait_for_principal(want: &Ty, have: &Ty) -> bool {
    use Ty::*;
    match (want.shape().0, have.shape().0) {
        (Principal, Trait(_)) => true,
        (Optional(a), Optional(b)) | (List(a, _), List(b, _)) => trait_for_principal(a, b),
        (Response(a, b), Response(c, d)) => trait_for_principal(a, c) || trait_for_principal(b, d),
        (Tuple(fs), Tuple(gs)) => fs.iter().any(|f| {
            gs.iter()
                .any(|g| f.name == g.name && trait_for_principal(&f.ty, &g.ty))
        }),
        _ => false,
    }
}

fn plural(count: usize) -> String {
    format!("{count} argument{}", if count == 1 { "" } else { "s" })
}
// A sequence: its kind, the type of an item, its maximal length.
#[derive(Clone, Copy, PartialEq)]
enum Seq {
    List,
    Buff,
    Ascii,
    Utf8,
}
fn sequence(t: &Ty) -> Option<(Seq, Ty, u32)> {
    match t.shape().0 {
        Ty::List(item, n) => Some((Seq::List, (**item).clone(), *n)),
        Ty::Buff(n) => Some((Seq::Buff, Ty::Buff(1), *n)),
        Ty::Ascii(n) => Some((Seq::Ascii, Ty::Ascii(1), *n)),
        Ty::Utf8(n) => Some((Seq::Utf8, Ty::Utf8(1), *n)),
        _ => None,
    }
}
fn rebuild(kind: Seq, item: Ty, len: u32) -> Ty {
    match kind {
        Seq::List => types::list(item, len),
        Seq::Buff => Ty::Buff(len),
        Seq::Ascii => Ty::Ascii(len),
        Seq::Utf8 => Ty::Utf8(len),
    }
}
// Whether the type is known enough to be refused: neither unknown nor undetermined.
fn definite(t: &Ty) -> bool {
    !matches!(t.shape().0, Ty::Unknown | Ty::No)
}
// Somewhere `expected` wants a `uint` where `found` holds an `int`: what reading a
// literal as `uint` may repair.
fn opposed(expected: &Ty, found: &Ty) -> bool {
    use Ty::*;
    match (expected.shape().0, found.shape().0) {
        (Uint, Int) => true,
        (Optional(a), Optional(b)) => opposed(a, b),
        (Response(a, b), Response(c, d)) => opposed(a, c) || opposed(b, d),
        (List(a, _), List(b, _)) => opposed(a, b),
        (Tuple(a), Tuple(b)) => a
            .iter()
            .any(|f| b.iter().any(|g| f.name == g.name && opposed(&f.ty, &g.ty))),
        _ => false,
    }
}
// The type of a literal, from its Clarity spelling.
fn literal(text: &str) -> Ty {
    // Length of a string once its escapes are read; `None` for an escape Clarity may refuse.
    fn length(body: &str, unicode: bool) -> Option<u32> {
        let mut count = 0;
        let mut chars = body.chars();
        while let Some(c) = chars.next() {
            if !c.is_ascii() {
                return None;
            }
            if c == '\\' {
                match chars.next()? {
                    'u' if unicode => {
                        if chars.next()? != '{' {
                            return None;
                        }
                        loop {
                            match chars.next()? {
                                '}' => break,
                                h if h.is_ascii_hexdigit() => {}
                                _ => return None,
                            }
                        }
                    }
                    '\\' | '"' | 'n' | 't' | 'r' | '0' => {}
                    _ => return None,
                }
            }
            count += 1;
        }
        Some(count)
    }
    let quoted = |t: &str| {
        t.strip_prefix('"')
            .and_then(|t| t.strip_suffix('"'))
            .map(str::to_owned)
    };
    if text == "true" || text == "false" {
        Ty::Bool
    } else if text == "none" {
        optional(Ty::No)
    } else if let Some(body) = text.strip_prefix('u').and_then(quoted) {
        length(&body, true).map_or(Ty::Unknown, Ty::Utf8)
    } else if let Some(body) = quoted(text) {
        length(&body, false).map_or(Ty::Unknown, Ty::Ascii)
    } else if let Some(hex) = text.strip_prefix("0x") {
        Ty::Buff((hex.len() / 2) as u32)
    } else if text.starts_with('\'') {
        Ty::Principal
    } else if text.starts_with('u') {
        Ty::Uint
    } else {
        Ty::Int
    }
}

// Checks a contract. Every pass reads as `uint` the literals the previous ones asked for;
// the last one asks for nothing more, and its diagnostics are the ones reported. A literal
// is only asked for where Clarity would refuse it as an `int`: a contract that was valid
// with every unsuffixed literal an `int` is checked in one pass and keeps them all.
pub fn check(module: &Module, env: Option<&Externals>) -> Typed {
    let registry = Rc::new(registry());
    let mut uints = HashSet::new();
    loop {
        let mut c = Checker::with(env, registry.clone(), uints);
        c.run(module);
        if c.demands.is_empty() {
            return c.finish(module);
        }
        uints = std::mem::take(&mut c.out.uints);
        uints.extend(c.demands);
    }
}

impl<'a> Checker<'a> {
    #[cfg(test)]
    fn new(env: Option<&'a Externals>) -> Self {
        Self::with(env, Rc::new(registry()), HashSet::new())
    }
    fn with(
        env: Option<&'a Externals>,
        registry: Rc<HashMap<String, Typing>>,
        uints: HashSet<usize>,
    ) -> Self {
        Checker {
            env,
            registry,
            demands: HashSet::new(),
            inits: HashMap::new(),
            folded: HashMap::new(),
            fold_result: None,
            origins: HashMap::new(),
            aliases: BTreeMap::new(),
            globals: BTreeMap::new(),
            renamed: BTreeMap::new(),
            constants: HashMap::new(),
            functions: HashMap::new(),
            traits: HashMap::new(),
            literals: BTreeMap::new(),
            frame: None,
            effects: HashMap::new(),
            bodies: HashMap::new(),
            writing: HashMap::new(),
            muted: None,
            relaxed: None,
            out: Typed {
                uints,
                ..Typed::default()
            },
            missing: BTreeSet::new(),
            source: "",
            tests: None,
            files: vec![],
            segments: vec![],
        }
    }
    fn run(&mut self, module: &'a Module) {
        self.source = &module.source;
        self.tests = module.tests.as_ref();
        self.files = module.files();
        self.segments = module.segments.clone();
        for d in &module.decls {
            self.collect(d);
        }
        for d in &module.decls {
            self.declaration(d);
        }
    }
    // An expression as the source writes it, on one line, or what stands for it when the text
    // is not known.
    fn written(&self, e: &Expr) -> String {
        self.source
            .get(e.at..e.end)
            .filter(|text| !text.is_empty())
            .map_or("…".to_owned(), |text| {
                text.split_whitespace().collect::<Vec<_>>().join(" ")
            })
    }
    fn error(&mut self, e: &Expr, message: String) {
        self.error_at(e.at, e.end, message)
    }
    // An error that has a code (diagnostics.rs, `ARITY`…).
    fn coded(&mut self, e: &Expr, code: &'static str, message: String) {
        self.report(e.at, e.end, Some(code), message)
    }
    // Two values without a common type: coded when only the fields of tuples keep them apart,
    // which Clarity 2 joined (`types::fields_apart`).
    fn unjoined(&mut self, e: &Expr, a: &Ty, b: &Ty, message: String) {
        if types::fields_apart(a, b) {
            self.coded(e, TUPLE_FIELDS, message);
        } else {
            self.error(e, message);
        }
    }
    fn error_at(&mut self, at: At, end: At, message: String) {
        self.report(at, end, None, message)
    }
    fn report(&mut self, at: At, end: At, code: Option<&'static str>, message: String) {
        if let Some(count) = &mut self.muted {
            *count += 1;
            return;
        }
        // One diagnostic per place: a second one there would only repeat the first.
        if self.out.errors.iter().any(|d| d.at == at && d.end == end) {
            return;
        }
        self.out.errors.push(Diagnostic {
            at,
            end: end.max(at),
            message,
            severity: Severity::Error,
            code,
        });
    }
    fn define(&mut self, key: String, global: Global<'a>) {
        self.globals.entry(key).or_insert(global);
    }
    // A definition written in Lucid: under its published name, found by the key of its
    // spelling when `@name` publishes another name.
    fn declare(&mut self, n: &Name, global: Global<'a>) {
        if n.key() != n.clarity() {
            self.renamed.entry(n.key()).or_insert(n.clarity());
        }
        self.define(n.clarity(), global);
    }
    // Same keys as the lowering: published names, a `use` alias as written.
    fn collect(&mut self, d: &'a Decl) {
        use DeclKind::*;
        match &d.kind {
            Const(n, t, init) => self.declare(n, Global::Const(init, t.as_ref())),
            State(n, t, _) => self.declare(n, Global::State(t)),
            Map(n, k, v) => self.declare(n, Global::Map(k, v)),
            Ft(n, _) => self.declare(n, Global::Ft),
            Nft(n, t) => self.declare(n, Global::Nft(t)),
            Fn(vis, n, p, ret, body) => self.declare(n, Global::Fn(vis, n, p, ret, body)),
            Struct(n, fields) => {
                self.aliases
                    .entry(n.as_str())
                    .or_insert_with(|| Type::Tuple(fields.clone()));
            }
            Alias(n, t) => {
                self.aliases
                    .entry(n.text.as_str())
                    .or_insert_with(|| t.clone());
            }
            Trait(n, methods) => self.declare(n, Global::Trait(methods)),
            Use(n, path) => self.define(n.text.clone(), Global::Use(path)),
            // A property or an invariant (v0.20) is no name of the scope.
            Implements(_) | Contract(..) | Init(_) | Property(..) | Invariant(..) => {}
            Native(forms) => {
                for f in forms {
                    let Some(arg) = f.items.get(1) else { continue };
                    let ty = |i: usize| f.items.get(i).map_or(Ty::Unknown, clarity_type);
                    let (name, global) = match f.head() {
                        "define-constant" => (arg.text.clone(), Global::NativeValue),
                        "define-data-var" => (arg.text.clone(), Global::NativeState(ty(2))),
                        "define-map" => (arg.text.clone(), Global::NativeMap(ty(2), ty(3))),
                        "define-fungible-token" => (arg.text.clone(), Global::Ft),
                        "define-non-fungible-token" => (arg.text.clone(), Global::NativeNft(ty(2))),
                        "define-trait" => (
                            arg.text.clone(),
                            Global::NativeTrait(clarity_trait(f).map(|(_, m)| Rc::new(m))),
                        ),
                        "use-trait" => (arg.text.clone(), Global::NativeTrait(None)),
                        head @ ("define-public" | "define-private" | "define-read-only") => {
                            let Some((name, signature)) = clarity_function(f) else {
                                continue;
                            };
                            let access = match head {
                                "define-public" => "public",
                                "define-read-only" => "read_only",
                                _ => "private",
                            };
                            self.bodies.entry(name.clone()).or_insert(f);
                            (name, Global::NativeFn(signature, access))
                        }
                        _ => continue,
                    };
                    self.define(name, global);
                }
            }
        }
    }
    // A binding in scope under the key of its spelling, then a definition (lower.rs,
    // `resolve`, which refuses a spelling that is not the declared one).
    fn resolve(&self, n: &Name, scope: &Scope) -> Option<Target> {
        let key = n.key();
        if !n.exact && scope.contains_key(&key) {
            return Some(Target::Local(key));
        }
        let published = self.renamed.get(&key).cloned().unwrap_or(key);
        self.globals
            .contains_key(&published)
            .then_some(Target::Global(published))
    }
    fn global(&self, n: &Name, scope: &Scope) -> Option<(String, &Global<'a>)> {
        match self.resolve(n, scope)? {
            Target::Global(key) => {
                let global = self.globals.get(&key)?;
                Some((key, global))
            }
            Target::Local(_) => None,
        }
    }
    fn ty(&self, t: &Type) -> Ty {
        let alias = |n: &str| self.aliases.get(n).cloned();
        let tr = |n: &Name| {
            // The alias of a `use` is a type name, found as written (lower.rs, `trait_named`).
            if let Some(Global::Use(_)) = self.globals.get(&n.text).filter(|_| !n.exact) {
                return Some(Rc::from(n.text.as_str()));
            }
            match self.global(n, &Scope::new())? {
                (key, Global::Trait(_) | Global::Use(_) | Global::NativeTrait(_)) => {
                    Some(Rc::from(key.as_str()))
                }
                _ => None,
            }
        };
        lift(t, &alias, &tr, 0)
    }
    // A declared type as a diagnostic shows it. A type that names a type alias is written as
    // the source writes it, then exactly, between parentheses: `Memo (Buff<34>?)`.
    fn shown(&self, t: &Type) -> String {
        let exact = self.ty(t).to_string();
        let mut named = false;
        let written = spelled(
            t,
            &|n| self.aliases.contains_key(n) && !self.structs(n),
            &mut named,
        );
        if named && written != exact {
            format!("{written} ({exact})")
        } else {
            exact
        }
    }
    fn structs(&self, n: &str) -> bool {
        matches!(self.aliases.get(n), Some(Type::Tuple(_)))
    }
    fn bind(&mut self, scope: &mut Scope, n: &Name, ty: Ty) {
        self.out
            .bindings
            .insert(n as *const Name as usize, ty.clone());
        // `_` binds nothing.
        if n.placeholder() {
            return;
        }
        self.inits.remove(&n.key());
        scope.insert(n.key(), ty);
    }

    // ---- Declarations ----

    fn declaration(&mut self, d: &'a Decl) {
        use DeclKind::*;
        let scope = Scope::new();
        match &d.kind {
            Const(n, ..) => {
                self.constant(&n.clarity());
            }
            State(n, t, init) => {
                let declared = self.ty(t);
                let found = self.expr(init, &scope);
                if !self.admitted(init, &declared, &found) {
                    let hint = self.hint(&declared, &found, Some(init));
                    let declared = self.shown(t);
                    self.error(
                        init,
                        format!(
                            "initial value of `{n}`: the state variable is declared {declared}, \
                             but this value is of type {found}{hint}"
                        ),
                    );
                }
            }
            Ft(n, Some(cap)) => {
                // `Fungible<MAX_SUPPLY>`: a constant, of the contract or of a `clarity` block; the
                // parser reads nothing else than a number or a name there.
                if let ExprKind::Name(c) = &cap.kind {
                    let global = self.global(c, &scope).map(|(_, g)| g);
                    if global.is_some_and(|g| !matches!(g, Global::Const(..) | Global::NativeValue))
                    {
                        self.error(
                            cap,
                            format!(
                                "supply cap of token `{n}`: `{c}` is not a constant; the cap is a \
                                 decimal number or a constant, fixed at deployment"
                            ),
                        );
                        return;
                    }
                }
                let found = self.expr(cap, &scope);
                if !self.admitted(cap, &Ty::Uint, &found) {
                    let hint = self.hint(&Ty::Uint, &found, Some(cap));
                    self.error(
                        cap,
                        format!("supply cap of token `{n}`: expected uint, found {found}{hint}"),
                    );
                }
            }
            Fn(_, n, ..) => {
                self.function(&n.clarity());
            }
            Init(body) => self.init(body),
            Property(n, params, body) => self.property(n, params, body),
            Invariant(n, body) => self.invariant(n, body),
            _ => {}
        }
    }
    // A property of a test file (v0.20): its statements, with its parameters, as a function that
    // writes and has no result. Its `?` fails the case whatever its error (lower.rs).
    fn property(&mut self, n: &Name, params: &'a Params, body: &'a Block) {
        let mut scope = Scope::new();
        for (p, t) in params {
            let ty = self.ty(t);
            self.bind(&mut scope, p, ty);
        }
        let outer = self.frame.replace(Frame {
            name: n.to_string(),
            declared: Ty::Unknown,
            shown: String::new(),
            exits: None,
            readonly: false,
            effects: vec![],
            init: false,
            property: true,
            invariant: false,
        });
        let inits = std::mem::take(&mut self.inits);
        self.block(body, &scope);
        self.inits = inits;
        self.frame = outer;
    }
    // An invariant (v0.20): a read-only block of type `bool`.
    fn invariant(&mut self, n: &Name, body: &'a Block) {
        let outer = self.frame.replace(Frame {
            name: n.to_string(),
            declared: Ty::Bool,
            shown: "bool".to_owned(),
            exits: None,
            readonly: true,
            effects: vec![],
            init: false,
            property: false,
            invariant: true,
        });
        let inits = std::mem::take(&mut self.inits);
        let found = self.block(body, &Scope::new());
        if body.end == End::Value && !self.admitted(&body.tail, &Ty::Bool, &found) {
            self.error(
                &body.tail,
                format!("invariant `{n}` is a bool, but its value is of type {found}"),
            );
        }
        self.inits = inits;
        self.frame = outer;
    }
    // `assume(c)` or `assert(c)` (v0.20): a `bool`. Out of `statement`, whose frame a deep
    // recursion repeats.
    #[inline(never)]
    fn check(&mut self, check: Check, test: &'a Expr, scope: &Scope) {
        let found = self.expr(test, scope);
        let what = format!("the condition of `{}`", check.word());
        self.boolean(test, &found, &what);
    }
    // `called(f)` in an invariant (v0.20): the number of successful calls of the public function
    // `f` of the contract in the run, a `uint`.
    #[inline(never)]
    fn called(&mut self, e: &'a Expr, args: &'a [Expr], scope: &Scope) -> Ty {
        let public = match args {
            [arg] => match &arg.kind {
                ExprKind::Name(f) => matches!(
                    self.global(f, scope),
                    Some((_, Global::Fn(visibility, ..))) if *visibility == "public"
                ),
                _ => false,
            },
            _ => false,
        };
        if !public {
            self.error(
                e,
                "`called(f)` counts the successful calls of a public function of the contract: \
                 `f` names one, `called(transfer)`"
                    .to_owned(),
            );
        }
        Ty::Uint
    }
    // `init { … }` (v0.18): its statements as those of a function that writes. It has no result:
    // its exits stop the deployment, with any value. A final value is refused by the lowering.
    fn init(&mut self, body: &'a Block) {
        let outer = self.frame.replace(Frame {
            name: "init".to_owned(),
            declared: Ty::Unknown,
            shown: String::new(),
            exits: None,
            readonly: false,
            effects: vec![],
            init: true,
            property: false,
            invariant: false,
        });
        let inits = std::mem::take(&mut self.inits);
        self.block(body, &Scope::new());
        self.inits = inits;
        self.frame = outer;
    }
    // The type of a constant is the one of its value; an annotation only has to admit it.
    fn constant(&mut self, key: &str) -> Ty {
        match self.constants.get(key) {
            Some(Slot::Done(ty)) => return ty.clone(),
            Some(Slot::Pending) => return Ty::Unknown,
            None => {}
        }
        let Some(Global::Const(init, annotation)) = self.globals.get(key) else {
            return Ty::Unknown;
        };
        let (init, annotation) = (*init, *annotation);
        self.constants.insert(key.to_owned(), Slot::Pending);
        let frame = self.frame.take();
        let inits = std::mem::take(&mut self.inits);
        let mut found = self.expr(init, &Scope::new());
        self.frame = frame;
        self.inits = inits;
        if let Some(annotation) = annotation {
            let declared = self.ty(annotation);
            if !self.admitted(init, &declared, &found) {
                let hint = self.hint(&declared, &found, Some(init));
                let declared = self.shown(annotation);
                self.error(
                    init,
                    format!(
                        "constant `{key}` is annotated {declared}, but its value is of \
                         type {found}{hint}"
                    ),
                );
                found = Ty::Unknown;
            }
        }
        self.constants
            .insert(key.to_owned(), Slot::Done(found.clone()));
        found
    }
    // The type a function has for its callers: the one Clarity infers from its body and
    // from every early exit, or what its declaration bounds when the body is not known.
    fn function(&mut self, key: &str) -> Ty {
        match self.functions.get(key) {
            Some(Slot::Done(ty)) => return ty.clone(),
            Some(Slot::Pending) => return Ty::Unknown,
            None => {}
        }
        let (visibility, name, params, ret, body) = match self.globals.get(key) {
            Some(Global::Fn(visibility, name, params, ret, body)) => {
                (*visibility, *name, *params, *ret, *body)
            }
            Some(Global::NativeFn(signature, _)) => return signature.result.clone(),
            _ => return Ty::Unknown,
        };
        self.functions.insert(key.to_owned(), Slot::Pending);
        let declared = self.ty(ret);
        let mut scope = Scope::new();
        for (n, t) in params {
            let ty = self.ty(t);
            self.bind(&mut scope, n, ty);
        }
        let outer = self.frame.replace(Frame {
            name: name.to_string(),
            declared: declared.clone(),
            shown: self.shown(ret),
            exits: None,
            readonly: visibility == "readonly",
            effects: vec![],
            init: false,
            property: false,
            invariant: false,
        });
        let reported = self.out.errors.len();
        let inits = std::mem::take(&mut self.inits);
        let found = self.block(body, &scope);
        let mut frame = std::mem::replace(&mut self.frame, outer).unwrap();
        let effects = std::mem::take(&mut frame.effects);
        self.effects.insert(key.to_owned(), Rc::new(effects));
        if !self.admitted(&body.tail, &declared, &found) {
            self.blame(&body.tail, &declared, &frame.name, &frame.shown);
        }
        self.inits = inits;
        let inferred = match &frame.exits {
            Some(exits) => join(&found, exits).unwrap_or(Ty::Unknown),
            None => found,
        };
        // A function with an error is not trusted beyond its declaration: its callers
        // would only repeat the error.
        let visible = if inferred.is_unknown() || self.out.errors.len() > reported {
            Ty::sub(declared)
        } else {
            inferred
        };
        self.functions
            .insert(key.to_owned(), Slot::Done(visible.clone()));
        visible
    }
    // Reports the values a function returns that its declared type refuses: each
    // offending branch of an `if` or of a `match`, rather than the whole expression.
    fn blame(&mut self, e: &Expr, declared: &Ty, function: &str, shown: &str) {
        let arms: Vec<&Block> = match &e.kind {
            ExprKind::Branch(_, then, other) => vec![then, other],
            ExprKind::Match(_, arms, _) => match arms.as_ref() {
                MatchArms::Optional { some, none } => vec![&some.body, none],
                MatchArms::Response { ok, err } => vec![&ok.body, &err.body],
            },
            _ => vec![],
        };
        let faulty: Vec<&Block> = arms
            .into_iter()
            .filter(|b| !admits(declared, self.out.of(&b.tail)))
            .collect();
        if !faulty.is_empty() {
            for b in faulty {
                self.blame(&b.tail, declared, function, shown);
            }
            return;
        }
        let found = self.out.of(e).clone();
        let differs = self.differs(declared, &found, Some(e));
        let message =
            format!("return type: `{function}` is declared to return {shown}, but {differs}");
        if types::fields_apart_admits(declared, &found) {
            self.coded(e, TUPLE_FIELDS, message);
        } else {
            self.error(e, message);
        }
    }
    // How a value differs from the type declared for it: the field that differs when both are
    // tuples with the same fields (v0.15), its type and the rest elided, else the whole type and
    // what usually repairs it.
    fn differs(&self, declared: &Ty, found: &Ty, e: Option<&Expr>) -> String {
        match field_difference(declared, found) {
            Some(d) => format!(
                "this value is of type {}: its field `{}` is of type {}, where {} is declared{}",
                d.elided,
                d.path,
                d.found,
                d.wanted,
                self.trait_note(&d.wanted, &d.found, None)
            ),
            None => format!(
                "this value is of type {found}{}",
                self.hint(declared, found, e)
            ),
        }
    }
    // Why a trait reference is refused where a principal is declared, and what gives its
    // principal (v0.17): `contract.of(t)`, which reads a `Trait<I>` parameter. Empty when the
    // refusal has another cause.
    fn trait_note(&self, expected: &Ty, found: &Ty, e: Option<&Expr>) -> String {
        if !trait_for_principal(expected, found) {
            return String::new();
        }
        // The name of the trait reference, when the value is one, or a tuple that holds one.
        let trait_name = |x: &Expr| match &x.kind {
            ExprKind::Name(n) if matches!(self.out.of(x).shape().0, Ty::Trait(_)) => {
                Some(n.to_string())
            }
            _ => None,
        };
        let named = e.and_then(|e| match (&e.kind, expected.shape().0) {
            (ExprKind::Tuple(fields), Ty::Tuple(declared)) => fields.iter().find_map(|(n, x)| {
                let principal = declared
                    .iter()
                    .any(|f| f.name == n.clarity() && matches!(f.ty, Ty::Principal));
                principal.then(|| trait_name(x)).flatten()
            }),
            _ => trait_name(e),
        });
        let fix = match named {
            Some(n) => {
                format!("write `contract.of({n})`, the principal of the contract it designates")
            }
            None => "`contract.of(t)` gives the principal of the contract that a Trait<I> \
                     parameter `t` designates"
                .to_owned(),
        };
        format!(
            "; a trait reference is not a principal, and Clarity refuses it where one is \
             declared: {fix}"
        )
    }
    // What usually repairs a value of type `found` where `expected` is wanted.
    fn hint(&self, expected: &Ty, found: &Ty, e: Option<&Expr>) -> String {
        let hint = self.repair(expected, found, e);
        hint + &self.trait_note(expected, found, e) + &self.carried_note(expected, found, e)
    }
    // A value of an asset block whose body ends with a response (v0.18, step 18c), refused where
    // the value that the block would give if the body propagated its error is admitted: the hint
    // names the end of the body.
    fn carried_note(&self, expected: &Ty, found: &Ty, e: Option<&Expr>) -> String {
        let Some((e, scope)) = e.and_then(|e| Some(e).zip(self.out.carrier(e))) else {
            return String::new();
        };
        let ok = |t: &Ty| match t.shape().0 {
            Ty::Response(ok, _) => Some((**ok).clone()),
            _ => None,
        };
        // The block itself: `Result<Result<T, E>, uint>` for `Result<T, uint>`; under `?`, `!` or
        // `?? return e`, `Result<T, E>` for `T`.
        let propagated = match (&e.kind, found.shape().0) {
            (ExprKind::Assets(_), Ty::Response(inner, index)) => {
                ok(inner).map(|t| response(t, (**index).clone()))
            }
            (ExprKind::Assets(_), _) => None,
            _ => ok(found),
        };
        match propagated {
            Some(t) if admits(expected, &t) => {
                format!("; {}", carried_hint(scope, &|x| self.written(x), false))
            }
            _ => String::new(),
        }
    }
    fn repair(&self, expected: &Ty, found: &Ty, e: Option<&Expr>) -> String {
        use Ty::*;
        let text = e.and_then(|e| match &e.kind {
            ExprKind::Literal(text) => Some(text.as_str()),
            _ => None,
        });
        let (want, have) = (expected.shape().0, found.shape().0);
        // `from_consensus_buff<uint?>(b)` is a `uint??`.
        if let (Some(ExprKind::Decode(..)), Optional(inner)) = (e.map(|e| &e.kind), have) {
            if let Optional(decoded) = inner.shape().0 {
                if admits(want, inner) {
                    return format!(
                        "; `from_consensus_buff<T>` already returns a T?: write \
                         `from_consensus_buff<{decoded}>(…)`"
                    );
                }
            }
        }
        match (want, have) {
            (Uint, Int) => match text {
                Some(text) if text.starts_with('-') => {
                    "; a negative literal cannot be a uint".to_owned()
                }
                Some(text) => {
                    format!("; a literal without suffix is an int here: write `{text}u`")
                }
                None => match e {
                    Some(e) => format!("; convert with `{}`", self.taken(e, "to_uint", "")),
                    None => "; convert with `.to_uint()`".to_owned(),
                },
            },
            (Int, Uint) => match text {
                Some(text) if text.starts_with('u') => format!(
                    "; the suffix `u` makes a uint: write `{}`",
                    text.trim_start_matches('u')
                ),
                _ if e.is_some_and(|e| self.inferred(e, 0)) => {
                    "; this value comes from a literal without suffix, read as a uint because \
                     another of its uses requires it: the same literal cannot be an int here \
                     and a uint elsewhere. Annotate the declaration (`: int`) or separate the \
                     two uses"
                        .to_owned()
                }
                _ => match e {
                    Some(e) => format!("; convert with `{}`", self.taken(e, "to_int", "")),
                    None => "; convert with `.to_int()`".to_owned(),
                },
            },
            (Response(..), have) if !matches!(have, Response(..)) => {
                "; a response is written `ok(…)` or `err(…)`".to_owned()
            }
            (want, Response(ok, _)) if !matches!(want, Response(..)) && admits(want, ok) => {
                "; handle the response with `?`, `?? return e`, `!` or `match`".to_owned()
            }
            (Optional(inner), have) if !matches!(have, Optional(_)) && admits(inner, have) => {
                "; a present value is written `some(…)`".to_owned()
            }
            (want, Optional(inner)) if !matches!(want, Optional(_)) && admits(want, inner) => {
                "; the value is optional: handle it with `?? default`, \
                 `?? return e`, `!` or `match`"
                    .to_owned()
            }
            (Response(ok, err), Response(o, e)) => {
                if !admits(err, e) {
                    format!("; the error must be of type {err}, this one is of type {e}")
                } else if !admits(ok, o) {
                    format!("; the ok value must be of type {ok}, this one is of type {o}")
                } else {
                    String::new()
                }
            }
            (List(_, n), List(_, m))
            | (Buff(n), Buff(m))
            | (Ascii(n), Ascii(m))
            | (Utf8(n), Utf8(m))
                if m > n =>
            {
                let appended = e.is_some_and(|e| match &e.kind {
                    ExprKind::Call(target, _) => match &target.kind {
                        ExprKind::Member(_, method) => method.text == "append",
                        ExprKind::Intrinsic(name) => name == "append",
                        _ => false,
                    },
                    _ => false,
                });
                let advice = if appended {
                    format!(
                        ". `append` returns a list whose bound is the bound of the list plus \
                         one. To return to the declared bound: `xs.append(x).as_max_len({n})`, \
                         which returns an optional value (none if the list is already full), to \
                         handle with `?? return e`, `?? default` or `!`"
                    )
                } else {
                    format!(
                        ". To return to the declared bound: `.as_max_len({n})`, which returns \
                         an optional value (none if the actual length exceeds {n})"
                    )
                };
                format!(
                    "; the maximum length of the value ({m}) exceeds the declared bound \
                     ({n}){advice}"
                )
            }
            _ => String::new(),
        }
    }

    // ---- Literal inference ----

    // The value a name stands for when it is bound to it without annotation: the value
    // of a `let` for this use of the name, or the value of a constant.
    fn origin(&self, e: &Expr, n: &Name) -> Option<&'a Expr> {
        if let Some(init) = self.origins.get(&(e as *const Expr as usize)) {
            return Some(init);
        }
        let Some(Target::Global(key)) = self.resolve(n, &Scope::new()) else {
            return None;
        };
        match self.globals.get(&key) {
            Some(Global::Const(init, None)) => Some(init),
            _ => None,
        }
    }
    // Whether `e` would be admitted by `expected` once some integer literals written
    // without a suffix are read as `uint`; these literals are added to `sites`. The type
    // wanted goes down through what only carries a value: `ok`, `err`, `some`, lists and
    // their items read by `xs[i]`, tuples, the branches of `if` and `match`, arithmetic,
    // `??`, and the names a `let` or a `const` without annotation binds to such a value.
    fn flexible(&self, e: &Expr, expected: &Ty, sites: &mut Vec<usize>, depth: usize) -> bool {
        use ExprKind::*;
        if !opposed(expected, self.out.of(e)) {
            return true;
        }
        if depth > 128 {
            return false;
        }
        let wanted = expected.shape().0;
        let next = depth + 1;
        match &e.kind {
            Literal(text) => {
                let natural = matches!(wanted, Ty::Uint)
                    && text.bytes().all(|c| c.is_ascii_digit())
                    && text.parse::<u128>().is_ok();
                if natural {
                    sites.push(e as *const Expr as usize);
                }
                natural
            }
            Name(n) => match self.origin(e, n) {
                Some(init) => self.flexible(init, expected, sites, next),
                None => false,
            },
            Call(target, args) => {
                let inner = match (&target.kind, args.as_slice(), wanted) {
                    (Name(n), [x], Ty::Response(ok, _)) if !n.exact && n.text == "ok" => (x, ok),
                    (Name(n), [x], Ty::Response(_, err)) if !n.exact && n.text == "err" => (x, err),
                    (Name(n), [x], Ty::Optional(inner)) if !n.exact && n.text == "some" => {
                        (x, inner)
                    }
                    _ => return false,
                };
                self.flexible(inner.0, inner.1, sites, next)
            }
            List(items) => match wanted {
                Ty::List(item, _) => items.iter().all(|x| self.flexible(x, item, sites, next)),
                _ => false,
            },
            Tuple(fields) => fields
                .iter()
                .all(|(n, x)| match wanted.field(&n.clarity()) {
                    Some(f) => self.flexible(x, &f.ty, sites, next),
                    None => false,
                }),
            // The fields written that the base does not replace, and the base for the others.
            Spread(base, fields, true) => {
                let (Ty::Tuple(all), Ty::Tuple(own)) = (wanted, self.out.of(base).shape().0) else {
                    return false;
                };
                let written: Vec<&(crate::ast::Name, Expr)> = fields
                    .iter()
                    .filter(|(n, _)| own.iter().all(|f| f.name != n.clarity()))
                    .collect();
                let kept = all
                    .iter()
                    .filter(|f| written.iter().all(|(n, _)| n.clarity() != f.name))
                    .cloned()
                    .collect();
                written
                    .iter()
                    .all(|(n, x)| match wanted.field(&n.clarity()) {
                        Some(f) => self.flexible(x, &f.ty, sites, next),
                        None => false,
                    })
                    && self.flexible(base, &types::tuple(kept), sites, next)
            }
            // The fields written, and the base for the fields it keeps.
            Spread(base, fields, false) => {
                let Ty::Tuple(all) = wanted else {
                    return false;
                };
                let written: Vec<String> = fields.iter().map(|(n, _)| n.clarity()).collect();
                let kept = all
                    .iter()
                    .filter(|f| !written.contains(&f.name))
                    .cloned()
                    .collect();
                fields
                    .iter()
                    .all(|(n, x)| match wanted.field(&n.clarity()) {
                        Some(f) => self.flexible(x, &f.ty, sites, next),
                        None => false,
                    })
                    && self.flexible(base, &types::tuple(kept), sites, next)
            }
            Binary(op, x, y)
                if matches!(
                    op.as_str(),
                    "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "**"
                ) =>
            {
                self.flexible(x, expected, sites, next) && self.flexible(y, expected, sites, next)
            }
            // A shift has the type of the value shifted; its amount is always a uint.
            Binary(op, x, _) if matches!(op.as_str(), "<<" | ">>") => {
                self.flexible(x, expected, sites, next)
            }
            Unary(op, x) if op == "~" => self.flexible(x, expected, sites, next),
            Binary(op, x, y) if op == "??" => {
                self.flexible(x, &optional(expected.clone()), sites, next)
                    && self.flexible(y, expected, sites, next)
            }
            // An item of a list: the list has to hold what is wanted.
            Index(x, _) => match wanted {
                Ty::Optional(inner) if matches!(self.out.of(x).shape().0, Ty::List(..)) => {
                    self.flexible(x, &types::list((**inner).clone(), 0), sites, next)
                }
                _ => false,
            },
            Branch(_, then, other) => {
                self.flexible(&then.tail, expected, sites, next)
                    && self.flexible(&other.tail, expected, sites, next)
            }
            Match(_, arms, _) => {
                let (a, b) = match arms.as_ref() {
                    MatchArms::Optional { some, none } => (&some.body, none),
                    MatchArms::Response { ok, err } => (&ok.body, &err.body),
                };
                self.flexible(&a.tail, expected, sites, next)
                    && self.flexible(&b.tail, expected, sites, next)
            }
            _ => false,
        }
    }
    // Asks for the literals that make every expression admitted by the type wanted for
    // it. `false`, and nothing asked, when literals alone do not repair them all.
    fn demand_all(&mut self, wanted: &[(&Expr, &Ty)]) -> bool {
        let mut sites = vec![];
        if !wanted
            .iter()
            .all(|(e, ty)| self.flexible(e, ty, &mut sites, 0))
            || sites.is_empty()
        {
            return false;
        }
        self.demands.extend(sites);
        true
    }
    fn demand(&mut self, e: &Expr, expected: &Ty) -> bool {
        self.demand_all(&[(e, expected)])
    }
    // Whether a value of type `found` is accepted where `expected` is wanted, as it is or
    // once its unsuffixed literals are read as `uint` (the contract is then checked again).
    fn admitted(&mut self, e: &Expr, expected: &Ty, found: &Ty) -> bool {
        admits(expected, found) || self.demand(e, expected)
    }
    // Two values that must have a common type and have none: the unsuffixed literals of
    // one may take the type of the other.
    fn reconcile(&mut self, x: &Expr, left: &Ty, y: &Expr, right: &Ty) -> bool {
        self.demand(y, left) || self.demand(x, right)
    }
    // Whether the value comes from a literal that another use made a `uint`.
    fn inferred(&self, e: &Expr, depth: usize) -> bool {
        use ExprKind::*;
        if depth > 128 {
            return false;
        }
        match &e.kind {
            Literal(_) => self.out.uint(e),
            Name(n) => self
                .origin(e, n)
                .is_some_and(|init| self.inferred(init, depth + 1)),
            Call(target, args) => {
                matches!(&target.kind, Name(n) if !n.exact && matches!(n.text.as_str(), "ok" | "err" | "some"))
                    && args.iter().any(|x| self.inferred(x, depth + 1))
            }
            List(args) => args.iter().any(|x| self.inferred(x, depth + 1)),
            Index(x, _) => self.inferred(x, depth + 1),
            Tuple(fields) => fields.iter().any(|(_, x)| self.inferred(x, depth + 1)),
            Spread(base, fields, _) => {
                self.inferred(base, depth + 1)
                    || fields.iter().any(|(_, x)| self.inferred(x, depth + 1))
            }
            Binary(op, x, y)
                if matches!(
                    op.as_str(),
                    "+" | "-" | "*" | "/" | "%" | "??" | "&" | "|" | "^" | "**"
                ) =>
            {
                self.inferred(x, depth + 1) || self.inferred(y, depth + 1)
            }
            Binary(op, x, _) if matches!(op.as_str(), "<<" | ">>") => self.inferred(x, depth + 1),
            Unary(op, x) if op == "~" => self.inferred(x, depth + 1),
            _ => false,
        }
    }
    fn literal(&mut self, e: &Expr, text: &str) -> Ty {
        let ty = literal(text);
        if matches!(ty, Ty::Int) {
            if self.out.uint(e) {
                return Ty::Uint;
            }
            if text.parse::<i128>().is_err() {
                self.error(
                    e,
                    "this literal exceeds the bound of an int (2^127 - 1) and nothing in its \
                     context makes it a uint; for a uint, write the suffix `u`"
                        .to_owned(),
                );
            }
        }
        ty
    }

    // ---- Effects ----

    fn line(&self, at: At) -> usize {
        line_at(self.source, &self.files, at)
    }
    fn effect(&mut self, e: &Expr, effect: Effect) {
        let written = self.written(e);
        self.effect_at(e.at, e.end, written, effect, false);
    }
    // An effect of the function being checked. It is kept for the functions that call this
    // one; in a `readonly` function, Clarity refuses it, and so does the checker, at the
    // operation (`reported`: the caller already did). Outside a function (a constant, an
    // initial value), nothing has to be read-only.
    fn effect_at(&mut self, at: At, end: At, written: String, effect: Effect, reported: bool) {
        if self.muted.is_some() {
            return;
        }
        let Some(frame) = &self.frame else { return };
        if frame.readonly && !reported {
            let function = frame.name.clone();
            let invariant = frame.invariant;
            let found = match &effect {
                Effect::Writes(what, reason) => {
                    Some((format!("{} {what}", names::code(&written)), reason.clone()))
                }
                Effect::Calls(key) => self.writes(key).map(|(how, reason)| {
                    let said = format!(
                        "{} writes: {} {how}",
                        names::code(&written),
                        self.named(key)
                    );
                    (said, reason)
                }),
            };
            if let Some((said, reason)) = found {
                let advice = match reason {
                    Reason::Write => ". Declare it `public` or `private`".to_owned(),
                    Reason::Trait => ", and Clarity counts a call through a trait as a write: the \
                                      contract called is only known when the function runs. \
                                      Declare it `public` or `private`"
                        .to_owned(),
                    Reason::Constant(import, direct) => format!(
                        ", and Clarity counts a call through a constant as a write, like a call \
                         through a trait: import the contract, {}, and call {}, or declare \
                         `{function}` `public` or `private`",
                        names::code(&import),
                        names::code(&direct)
                    ),
                    Reason::Name => ", and Clarity counts a `contract-call?` through a name, \
                                     a trait or a constant, as a write: only a call through a \
                                     contract literal can be read-only. Declare it `public` or \
                                     `private`"
                        .to_owned(),
                    Reason::Public => format!(
                        ", and Clarity counts a call of a public function of another contract \
                         as a write, whatever it does: call a read-only function, or declare \
                         `{function}` `public` or `private`"
                    ),
                };
                let message = if invariant {
                    format!("{said}, but an invariant reads the state and writes nothing")
                } else {
                    format!(
                        "{said}, but `{function}` is declared readonly: a readonly function \
                         writes nothing{advice}"
                    )
                };
                self.error_at(at, end, message);
            }
        }
        if let Some(frame) = &mut self.frame {
            frame.effects.push(Site {
                at,
                end,
                written,
                effect,
            });
        }
    }
    // A function of the contract as the source names it, with the line of its declaration.
    fn named(&self, key: &str) -> String {
        match (self.globals.get(key), self.bodies.get(key)) {
            (Some(Global::Fn(_, name, ..)), _) => format!("`{name}` (line {})", self.line(name.at)),
            (_, Some(form)) => format!("`{key}` (line {})", self.line(form.at)),
            _ => format!("`{key}`"),
        }
    }
    // Whether a function of the contract writes, followed through the functions it calls:
    // what it does first that writes ("writes to map `seen` at line 14", "calls `save` (line
    // 18), which …"), and why Clarity counts it. Clarity has no recursion: a cycle, which
    // recursion.rs refuses, writes nothing here.
    fn writes(&mut self, key: &str) -> Option<(String, Reason)> {
        if let Some(known) = self.writing.get(key) {
            return known.clone();
        }
        // A function whose body is being checked: a recursion, refused by recursion.rs.
        if !self.effects.contains_key(key) && !self.bodies.contains_key(key) {
            return None;
        }
        self.writing.insert(key.to_owned(), None);
        let mut found = None;
        for site in self.sites(key).iter() {
            found = match &site.effect {
                Effect::Writes(what, reason) => Some((
                    format!(
                        "{what} at {}",
                        line_in(self.source, &self.segments, site.at)
                    ),
                    reason.clone(),
                )),
                Effect::Calls(callee) => self.writes(callee).map(|(how, reason)| {
                    (format!("calls {}, which {how}", self.named(callee)), reason)
                }),
            };
            if found.is_some() {
                break;
            }
        }
        self.writing.insert(key.to_owned(), found.clone());
        found
    }
    // The effects of a function: recorded while its body was checked, or read from the body
    // of a function of a `clarity` block.
    fn sites(&mut self, key: &str) -> Rc<Vec<Site>> {
        if let Some(known) = self.effects.get(key) {
            return known.clone();
        }
        let Some(form) = self.bodies.get(key).copied() else {
            return Rc::default();
        };
        let mut out = vec![];
        for body in form.items.iter().skip(2) {
            self.clarity_sites(body, &mut out);
        }
        let out = Rc::new(out);
        self.effects.insert(key.to_owned(), out.clone());
        out
    }
    // A function of the contract, in Lucid or in a `clarity` block, by its Clarity name.
    fn defined(&self, name: &str) -> bool {
        matches!(
            self.globals.get(name),
            Some(Global::Fn(..) | Global::NativeFn(..))
        )
    }
    // The effects of Clarity code, read as the read-only checker reads it. A list is an
    // application: of a writing primitive, of a function of the contract, of `map`, `filter`
    // or `fold` to one, or a `contract-call?` through a name (a trait or a constant), which
    // is dynamic. A call through a contract literal is left to Clarinet.
    fn clarity_sites(&self, s: &Sexp, out: &mut Vec<Site>) {
        if !s.text.starts_with('(') {
            // An atom, or a tuple `{ a: x }` whose values are read.
            if s.text.starts_with('{') {
                s.items.iter().for_each(|x| self.clarity_sites(x, out));
            }
            return;
        }
        let Some((head, args)) = s.items.split_first() else {
            return;
        };
        let mut site = |effect| {
            out.push(Site {
                at: s.at,
                end: s.at + s.text.len(),
                written: s.text.split_whitespace().collect::<Vec<_>>().join(" "),
                effect,
            })
        };
        let first = args.first().map_or("", |a| a.text.as_str());
        let rest: &[Sexp] = match head.text.as_str() {
            _ if !head.items.is_empty() || head.text.starts_with('(') => &s.items,
            // `(let ((a x) (b y)) body…)`, `(tuple (a x) (b y))`: the values of the pairs.
            "let" | "tuple" => {
                let pairs = if head.text == "let" {
                    args.first().map_or(&[][..], |b| b.items.as_slice())
                } else {
                    args
                };
                for pair in pairs {
                    pair.items
                        .iter()
                        .skip(1)
                        .for_each(|x| self.clarity_sites(x, out));
                }
                if head.text == "let" {
                    args.get(1..).unwrap_or_default()
                } else {
                    &[]
                }
            }
            // The type to decode is not evaluated.
            "from-consensus-buff?" => args.get(1..).unwrap_or_default(),
            "contract-call?" => {
                let literal = first.starts_with('.') || first.starts_with('\'');
                if !first.is_empty() && !literal && !first.starts_with('(') {
                    site(Effect::Writes(
                        format!("calls a contract through `{first}`"),
                        Reason::Name,
                    ));
                }
                args.get(2..).unwrap_or_default()
            }
            "map" | "filter" | "fold" => {
                if self.defined(first) {
                    site(Effect::Calls(first.to_owned()));
                }
                args.get(1..).unwrap_or_default()
            }
            name => {
                if let Some(what) = writing(name, first) {
                    site(Effect::Writes(what, Reason::Write));
                } else if self.defined(name) {
                    site(Effect::Calls(name.to_owned()));
                }
                args
            }
        };
        rest.iter().for_each(|x| self.clarity_sites(x, out));
    }

    // ---- Blocks and statements ----

    fn block(&mut self, b: &'a Block, parent: &Scope) -> Ty {
        let mut scope = parent.clone();
        for s in &b.stmts {
            self.statement(s, &mut scope);
        }
        let value = self.expr(&b.tail, &scope);
        // A last statement whose branches all return: the block never ends, and its value is
        // not the `true` the parser added. Clarity types the statement as its value in a
        // terminal block (lower.rs), whose returns were joined to the exits of the function.
        if b.end == End::Return && b.returns.is_none() {
            return Ty::No;
        }
        value
    }
    // A block whose value is ignored: a statement block (R1 of v0.11). A `return e`
    // that ends it leaves the function, as a guard does.
    fn instructions(&mut self, b: &'a Block, scope: &Scope) {
        let value = self.block(b, scope);
        if b.returns.is_some() {
            self.leave(&b.tail, value, Leave::Value, scope);
        }
    }
    fn boolean(&mut self, e: &Expr, found: &Ty, what: &str) {
        if admits(&Ty::Bool, found) {
            return;
        }
        let hint = match found.shape().0 {
            Ty::Optional(_) => "; to test for presence: `x.is_some()`",
            Ty::Response(..) => "; to test for success: `x.is_ok()`",
            Ty::Uint | Ty::Int if what == "`!`" => {
                "; compare explicitly, for example `x > 0u`; for the bitwise not of an integer, \
                 `~x`"
            }
            Ty::Uint | Ty::Int => "; compare explicitly, for example `x > 0u`",
            _ => "",
        };
        self.error(e, format!("{what} expects a bool, found {found}{hint}"));
    }
    fn statement(&mut self, s: &'a Stmt, scope: &mut Scope) {
        match s {
            Stmt::Let(_, n, annotation, e) => {
                let found = self.expr(e, scope);
                if let Some(annotation) = annotation {
                    let declared = self.ty(annotation);
                    if !self.admitted(e, &declared, &found) {
                        let hint = self.hint(&declared, &found, Some(e));
                        let declared = self.shown(annotation);
                        self.error(
                            e,
                            format!(
                                "`{n}` is annotated {declared}, but this value is of type \
                                 {found}{hint}"
                            ),
                        );
                        // Which of the two is meant is not known: no second error on `n`.
                        self.bind(scope, n, Ty::Unknown);
                        return;
                    }
                }
                self.bind(scope, n, found);
                if annotation.is_none() && !n.placeholder() {
                    self.inits.insert(n.key(), e);
                }
            }
            Stmt::Store(at, place, op, e) => self.store(*at, place, op.as_deref(), e, scope),
            Stmt::Require(_, test, exit) => {
                let found = self.expr(test, scope);
                self.boolean(test, &found, "the condition of `require`");
                let thrown = self.expr(exit, scope);
                self.leave(exit, thrown, Leave::Value, scope);
            }
            Stmt::If(cond) => self.conditional(cond, scope),
            Stmt::Check(_, check, test) => self.check(*check, test, scope),
            Stmt::Eval(e) => {
                let found = self.expr(e, scope);
                if found.is_response() && !matches!(e.kind, ExprKind::Assets(_)) {
                    // `as contract { … r }?;`: the response `r` that ends the body (v0.18).
                    let carried = self.out.carrier(e).map_or(String::new(), |scope| {
                        format!(". {}", carried_hint(scope, &|x| self.written(x), true))
                    });
                    self.error(
                        e,
                        format!(
                            "ignored response: this statement returns a {found} that nothing \
                             handles. Clarity refuses a response left in the middle of a block: \
                             handle it with `?`, `?? return e`, `!`, `match` or \
                             `let _ = …;`{carried}"
                        ),
                    );
                }
            }
        }
    }
    // `place = e;` and `place op= e;`. The lowering refuses a place that is neither a `state`
    // variable nor an entry `m[k]` of a map (lower.rs, `store`): it is only typed here.
    fn store(&mut self, at: At, place: &'a Expr, op: Option<&str>, e: &'a Expr, scope: &Scope) {
        if self.frame.as_ref().is_some_and(|f| f.readonly) {
            let function = self
                .frame
                .as_ref()
                .map_or(String::new(), |f| f.name.clone());
            let written = match &place.kind {
                ExprKind::Index(..) => "writes to a map",
                _ => "writes a state variable",
            };
            let shown = format!("`{} {}= …`", self.written(place), op.unwrap_or(""));
            let message = if self.frame.as_ref().is_some_and(|f| f.invariant) {
                format!("{shown} {written}, but an invariant reads the state and writes nothing")
            } else {
                format!(
                    "{shown} {written}, but `{function}` is declared readonly: a readonly \
                     function writes nothing. Declare it `public` or `private`"
                )
            };
            self.error_at(at, e.end, message);
        }
        let what = match &place.kind {
            ExprKind::Index(x, _) => match &x.kind {
                ExprKind::Name(m) => format!("writes to map `{m}`"),
                _ => "writes to a map".to_owned(),
            },
            ExprKind::Name(n) => format!("writes state variable `{n}`"),
            _ => "writes".to_owned(),
        };
        // Said above in a `readonly` function; kept for the functions that call this one.
        let written = format!("{} {}= …", self.written(place), op.unwrap_or(""));
        self.effect_at(
            at,
            e.end,
            written,
            Effect::Writes(what, Reason::Write),
            true,
        );
        let ExprKind::Name(n) = &place.kind else {
            // `m[k]` is typed as a read: the key against the declared one, `V?` for the entry.
            self.expr(place, scope);
            let found = self.expr(e, scope);
            let ExprKind::Index(x, _) = &place.kind else {
                return;
            };
            let ExprKind::Name(m) = &x.kind else { return };
            let value = match self.global(m, scope) {
                Some((_, Global::Map(_, v))) => self.ty(v),
                Some((_, Global::NativeMap(_, v))) => v.clone(),
                _ => return,
            };
            let owner = format!("of the values of map `{m}`");
            if op.is_none()
                && !self.admitted(e, &value, &found)
                && !self.stray_field(e, &value, &owner)
            {
                let hint = self.hint(&value, &found, Some(e));
                self.error(
                    e,
                    format!(
                        "assignment of `{}`: map `{m}` stores values of type \
                         {value}, but this value is of type {found}{hint}",
                        self.written(place)
                    ),
                );
            }
            return;
        };
        let found = self.expr(e, scope);
        let declared = match self.global(n, scope) {
            Some((_, Global::State(t))) => self.ty(t),
            Some((_, Global::NativeState(t))) => t.clone(),
            _ => return,
        };
        let Some(op) = op else {
            let owner = format!("of state variable `{n}`");
            if !self.admitted(e, &declared, &found) && !self.stray_field(e, &declared, &owner) {
                let hint = self.hint(&declared, &found, Some(e));
                self.error(
                    e,
                    format!(
                        "assignment of `{n}`: the state variable is declared {declared}, but \
                         this value is of type {found}{hint}"
                    ),
                );
            }
            return;
        };
        // `x op= e` is `x = x op e`: an integer variable, and a value of its type.
        if definite(&declared) && !matches!(declared.shape().0, Ty::Int | Ty::Uint) {
            self.error(
                place,
                format!(
                    "`{n} {op}= …`: `{op}=` applies to a numeric state variable (int or uint), \
                     but `{n}` is declared {declared}"
                ),
            );
            return;
        }
        // `x <<= n`, `x >>= n` (v0.14): the amount is a uint whatever the type of `x`.
        if matches!(op, "<<" | ">>") {
            self.amount(&format!("`{n} {op}= …`"), e, &found);
            return;
        }
        if !self.admitted(e, &declared, &found) {
            let hint = self.hint(&declared, &found, Some(e));
            self.error(
                e,
                format!(
                    "`{n} {op}= …`: the state variable is declared {declared}, but this value \
                     is of type {found}{hint}"
                ),
            );
        }
    }
    // A spread `{ ...base, f: x }` stored where a tuple type is declared, whose field `f` the
    // declared type does not have: a misspelled field, which the spread added instead of
    // replacing. Reported on the field, with the declared field it is close to. `owner` says
    // whose type it is: "of the values of map `m`", "of state variable `s`".
    fn stray_field(&mut self, e: &Expr, declared: &Ty, owner: &str) -> bool {
        let ExprKind::Spread(_, fields, _) = &e.kind else {
            return false;
        };
        let wanted = declared.shape().0;
        let Ty::Tuple(all) = wanted else {
            return false;
        };
        let Some((n, _)) = fields
            .iter()
            .find(|(n, _)| wanted.field(&n.clarity()).is_none())
        else {
            return false;
        };
        let real: Vec<String> = all.iter().map(|f| f.name.clone()).collect();
        let shown = |name: &String| {
            all.iter()
                .find(|f| &f.name == name)
                .map_or(name.clone(), |f| f.shown.clone())
        };
        let advice = match names::nearest(&n.clarity(), &real).first() {
            Some(close) => format!(" (did you mean `{}`?)", shown(close)),
            None => format!(
                " (fields: {})",
                real.iter().map(shown).collect::<Vec<_>>().join(", ")
            ),
        };
        self.error_at(
            n.at,
            n.end(),
            format!(
                "`{n}` is not a field {owner}{advice}; a spread keeps the fields of its \
                 base and adds the ones it names"
            ),
        );
        true
    }
    // An `if`, `if let` or `match` used as a statement: its blocks are instructions, typed apart
    // (they are not joined), and a `return` that ends one leaves the function.
    fn conditional(&mut self, cond: &'a Cond, scope: &Scope) {
        let mut inside = scope.clone();
        let mut other = scope.clone();
        match &cond.test {
            Test::Bool(test) => {
                let found = self.expr(test, scope);
                self.boolean(test, &found, "the condition of `if`");
            }
            Test::Let {
                pattern,
                binding,
                subject,
                other: binder,
                matched,
            } => {
                let found = self.expr(subject, scope);
                let written = (!matched).then_some(*pattern);
                let (first, second) =
                    self.sides(subject, &found, *pattern == Pattern::Some, written);
                // `if let err(e) = r`: the first block receives the error.
                let (first, second) = match pattern {
                    Pattern::Err => (second, first),
                    _ => (first, second),
                };
                self.bind(&mut inside, binding, first);
                if let Some(binder) = binder {
                    self.bind(&mut other, binder, second);
                }
            }
        }
        self.instructions(&cond.then, &inside);
        match &cond.otherwise {
            None => {}
            Some(Else::Block(b)) => self.instructions(b, &other),
            Some(Else::If(next)) => self.conditional(next, &other),
        }
    }
    // A value leaves the function early (`require`, `?`, `?? return`, a guard): the
    // declared result has to admit it, and Clarity joins it with the type of the body.
    fn leave(&mut self, e: &Expr, thrown: Ty, how: Leave, scope: &Scope) {
        let Some(frame) = &self.frame else { return };
        // An exit of `init` stops the deployment (v0.18), and one of a property fails its case
        // (v0.20): no result to admit it.
        if frame.init || frame.property {
            return;
        }
        let declared = frame.declared.clone();
        let shown = frame.shown.clone();
        let function = frame.name.clone();
        let refused = match how {
            Leave::Value => !self.admitted(e, &declared, &thrown),
            _ => !admits(&declared, &thrown),
        };
        if refused {
            let result = matches!(declared.shape().0, Ty::Response(..));
            let message = match how {
                Leave::Absent => format!(
                    "`?` on an optional value makes the function return none, but \
                     `{function}` is declared to return {shown}. Choose the exit value with \
                     `?? return {}`, give a default with `?? default`, or force with `!`",
                    if result { "err(…)" } else { "e" }
                ),
                Leave::Failed => match (declared.shape().0, thrown.shape().0) {
                    (Ty::Response(_, wanted), Ty::Response(_, err)) => format!(
                        "`?` propagates an error of type {err}, but `{function}` is declared \
                         to return {shown}, whose error is of type {wanted}. Convert the \
                         error: `match r {{ ok(v) => …, err(e) => … }}` or `?? return \
                         err(…)`"
                    ),
                    _ => format!(
                        "`?` on a Result makes the function return its error, but \
                         `{function}` is declared to return {shown}. Handle the error with \
                         `match` or force the value with `!`"
                    ),
                },
                Leave::Value if result && !thrown.is_response() => {
                    let subject = match &e.kind {
                        ExprKind::Literal(_) => "this literal".to_owned(),
                        ExprKind::Name(n) => match self.global(n, scope) {
                            Some((key, Global::Const(..))) => format!("constant `{key}`"),
                            _ => "this value".to_owned(),
                        },
                        _ => "this value".to_owned(),
                    };
                    format!(
                        "the function returns a Result: the exit value must be a response, \
                         but {subject} is a plain value, of type {thrown}. Write `err(…)` or \
                         declare the constant as an error value, for example \
                         `const E = err(100u);`"
                    )
                }
                Leave::Value => {
                    let differs = self.differs(&declared, &thrown, Some(e));
                    format!("exit value: `{function}` is declared to return {shown}, but {differs}")
                }
            };
            if matches!(how, Leave::Value) && types::fields_apart_admits(&declared, &thrown) {
                self.coded(e, TUPLE_FIELDS, message);
            } else {
                self.error(e, message);
            }
        }
        let frame = self.frame.as_mut().unwrap();
        frame.exits = Some(match frame.exits.take() {
            None => thrown,
            Some(previous) => join(&previous, &thrown).unwrap_or(Ty::Unknown),
        });
    }

    // ---- Expressions ----

    fn expr(&mut self, e: &'a Expr, scope: &Scope) -> Ty {
        let ty = self.infer(e, scope);
        self.out.types.insert(e as *const Expr as usize, ty.clone());
        ty
    }
    fn exprs(&mut self, items: &'a [Expr], scope: &Scope) -> Vec<Ty> {
        items.iter().map(|e| self.expr(e, scope)).collect()
    }
    fn infer(&mut self, e: &'a Expr, scope: &Scope) -> Ty {
        use ExprKind::*;
        match &e.kind {
            Literal(text) => self.literal(e, text),
            Path(c) => self.contract_literal(c),
            Native(t, form) => {
                let mut sites = vec![];
                self.clarity_sites(form, &mut sites);
                for site in sites {
                    self.effect_at(site.at, site.end, site.written, site.effect, false);
                }
                Ty::sub(self.ty(t))
            }
            // `from_consensus_buff<T>(b)`: Clarity types it `(optional T)`, whatever the buffer.
            Decode(t, b) => {
                let wanted = self.ty(t);
                let found = self.expr(b, scope);
                if !self.admitted(b, &Ty::Buff(1_048_576), &found) {
                    self.error(
                        b,
                        format!(
                            "`from_consensus_buff` decodes a buffer (Buff<N>, at most 1048576 \
                             bytes), found {found}"
                        ),
                    );
                }
                optional(wanted)
            }
            Intrinsic(n) => self.keyword(n),
            Name(n) => match self.resolve(n, scope) {
                Some(Target::Local(key)) => {
                    if let Some(init) = self.inits.get(&key) {
                        self.origins.insert(e as *const Expr as usize, init);
                    }
                    scope[&key].clone()
                }
                Some(Target::Global(key)) => match self.globals.get(&key) {
                    Some(Global::Const(..)) => self.constant(&key),
                    Some(Global::State(t)) => self.ty(t),
                    Some(Global::NativeState(t)) => t.clone(),
                    _ => Ty::Unknown,
                },
                None => Ty::Unknown,
            },
            Namespace(_) => Ty::Unknown,
            Member(x, n) => match &x.kind {
                Namespace(root) => CONTEXT
                    .iter()
                    .find(|row| row.0 == root && row.1 == n.text)
                    .map_or(Ty::Unknown, |row| self.keyword(row.2)),
                // `block.info(height).time`: a uint height, and the property as an optional.
                Call(target, args) if block_family(target).is_some() => {
                    let (name, function, parameter) = *block_family(target).unwrap().1;
                    let found = self.exprs(args, scope);
                    let label = format!("`block.{name}({parameter})`");
                    self.fixed(e, &label, &[(parameter, Ty::Uint)], args, &found);
                    match properties(function)
                        .iter()
                        .find(|p| !n.exact && p.lucid == n.text)
                    {
                        Some(p) => {
                            let (_, t) =
                                crate::parser::Parser::typing(&p.typing).expect("property type");
                            optional(lift(&t, &|_| None, &|_| None, 0))
                        }
                        None => Ty::Unknown,
                    }
                }
                _ => {
                    let found = self.expr(x, scope);
                    // `m[k]?.field` is not an optional chaining: the field is read through
                    // the optional without `?`.
                    if matches!(x.kind, Try(_)) {
                        let refused = self.out.errors.iter_mut().find(|d| {
                            (d.at, d.end) == (x.at, x.end)
                                && d.message.starts_with("`?` on an optional value")
                        });
                        if let Some(d) = refused {
                            d.message.push_str(&format!(
                                ". `?.` is not optional chaining: without `?`, \
                                 `x.{n}` reads the field through the optional value and \
                                 returns an optional value"
                            ));
                        }
                    }
                    self.get(e, n, &found)
                }
            },
            Index(x, k) => {
                let key = self.expr(k, scope);
                // A map is a name, not a value: `m[key]` reads it. Any value is a sequence.
                let storage = match &x.kind {
                    Name(n) => match self.global(n, scope) {
                        Some((_, Global::Map(wanted, value))) => {
                            Some((n, self.ty(wanted), self.ty(value)))
                        }
                        Some((_, Global::NativeMap(wanted, value))) => {
                            Some((n, wanted.clone(), value.clone()))
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let Some((n, wanted, value)) = storage else {
                    let found = self.expr(x, scope);
                    return self.item(x, k, &found, &key);
                };
                if !self.admitted(k, &wanted, &key) {
                    let hint = self.hint(&wanted, &key, Some(k));
                    self.error(
                        k,
                        format!("key of map `{n}`: expected {wanted}, found {key}{hint}"),
                    );
                }
                optional(value)
            }
            Call(target, args) => self.call(e, target, args, scope),
            Try(x) => {
                let found = self.expr(x, scope);
                let (value, thrown, how) = self.opened(e, x, &found, "?", true);
                if let Some(thrown) = thrown {
                    self.leave(e, thrown, how, scope);
                }
                value
            }
            Force(x) => {
                self.relax(x);
                let found = self.expr(x, scope);
                self.opened(e, x, &found, "!", false).0
            }
            Unwrap(x, exit) => {
                self.relax(x);
                let found = self.expr(x, scope);
                let value = self.opened(e, x, &found, "?? return", false).0;
                let thrown = self.expr(exit, scope);
                self.leave(exit, thrown, Leave::Value, scope);
                value
            }
            List(items) => {
                let found = self.exprs(items, scope);
                let places: Vec<&Expr> = items.iter().collect();
                self.list(&places, &found)
            }
            Unary(op, x) => {
                let found = self.expr(x, scope);
                if op == "!" {
                    self.boolean(x, &found, "`!`");
                    Ty::Bool
                } else if op == "~" {
                    // `~x` (v0.14): `bit-not`, an int or a uint of the same type.
                    let hint = if matches!(found.shape().0, Ty::Bool) {
                        "; for the negation of a bool, `!`"
                    } else {
                        ""
                    };
                    if definite(&found) && !matches!(found.shape().0, Ty::Int | Ty::Uint) {
                        self.error(
                            x,
                            format!("`~` expects an integer (int or uint), found {found}{hint}"),
                        );
                        return Ty::Unknown;
                    }
                    found
                } else {
                    if !admits(&Ty::Int, &found) {
                        let hint = match found.shape().0 {
                            Ty::Uint => format!(
                                "; a uint cannot be negated: convert with `-{}`, or subtract \
                                 `0u - x`",
                                self.taken(x, "to_int", "")
                            ),
                            _ => String::new(),
                        };
                        self.error(x, format!("unary `-` expects an int, found {found}{hint}"));
                        return Ty::Unknown;
                    }
                    Ty::Int
                }
            }
            Binary(op, x, y) => {
                let left = self.expr(x, scope);
                let right = self.expr(y, scope);
                self.binary(e, op, [x, y], [left, right])
            }
            Branch(test, then, other) => {
                let found = self.expr(test, scope);
                self.boolean(test, &found, "the condition of `if`");
                let a = self.block(then, scope);
                let b = self.block(other, scope);
                self.arms(e, "if", [then, other], &a, &b)
            }
            Match(subject, arms, written) => {
                let found = self.expr(subject, scope);
                self.matched(e, subject, &found, arms, *written, scope)
            }
            Tuple(fields) => {
                let mut out = vec![];
                for (n, x) in fields {
                    let ty = self.expr(x, scope);
                    out.push(Field {
                        name: n.clarity(),
                        shown: shown(n),
                        ty,
                    });
                }
                types::tuple(out)
            }
            Spread(base, fields, last) => self.spread(base, fields, *last, scope),
            Assets(scoped) => self.assets(scoped, scope),
        }
    }
    // `{ ...base, f: x }` is `(merge base { f: x })`: the fields of the base, with those written
    // replaced or added. An unsuffixed literal takes the type of the field of the base it
    // replaces: `{ ...entry, amount: 0 }` keeps `amount` a `uint`. `{ f: x, ...base }` (`last`,
    // v0.14) is `(merge { f: x } base)`: the fields written, those of the base replacing them,
    // as `merge` types it; the fields are evaluated, and typed, first.
    fn spread(
        &mut self,
        base: &'a Expr,
        fields: &'a [(Name, Expr)],
        last: bool,
        scope: &Scope,
    ) -> Ty {
        let mut before = vec![];
        if last {
            for (n, x) in fields {
                before.push(Field {
                    name: n.clarity(),
                    shown: shown(n),
                    ty: self.expr(x, scope),
                });
            }
        }
        let found = self.expr(base, scope);
        let written = self.written(base);
        let form = if last {
            format!("{{ …, ...{written} }}")
        } else {
            format!("{{ ...{written}, … }}")
        };
        let (mut known, loose): (Option<Vec<Field>>, bool) = match found.shape() {
            (Ty::Tuple(fields), loose) => (Some(fields.to_vec()), loose),
            (Ty::Optional(inner), _) if definite(&found) => {
                let what = match inner.shape().0 {
                    Ty::Tuple(_) | Ty::Unknown => "",
                    _ => "; a spread completes a tuple",
                };
                let then = if last {
                    "{ …, ...entry }"
                } else {
                    "{ ...entry, … }"
                };
                self.error(
                    base,
                    format!(
                        "the base of a spread is optional: `{written}` is of type {found}. \
                         Handle the absence first: `let entry = {written} ?? return ERR;` then \
                         `{then}`{what}"
                    ),
                );
                (None, false)
            }
            (other, _) if definite(other) => {
                self.error(
                    base,
                    format!("`{form}` completes a tuple, but this value is of type {found}"),
                );
                (None, false)
            }
            _ => (None, false),
        };
        if last {
            // The fields of the base win: a field written that the base has is replaced.
            return match known {
                Some(kept) => {
                    before.retain(|f| kept.iter().all(|k| k.name != f.name));
                    before.extend(kept);
                    if loose {
                        Ty::sub(types::tuple(before))
                    } else {
                        types::tuple(before)
                    }
                }
                None => Ty::Unknown,
            };
        }
        for (n, x) in fields {
            let mut ty = self.expr(x, scope);
            let name = n.clarity();
            if let Some(known) = &mut known {
                if let Some(replaced) = known.iter().find(|f| f.name == name) {
                    if !admits(&replaced.ty, &ty) && self.demand(x, &replaced.ty) {
                        ty = replaced.ty.clone();
                    }
                }
                known.retain(|f| f.name != name);
                known.push(Field {
                    name,
                    shown: shown(n),
                    ty,
                });
            }
        }
        match known {
            Some(fields) if loose => Ty::sub(types::tuple(fields)),
            Some(fields) => types::tuple(fields),
            None => Ty::Unknown,
        }
    }
    // `xs[i]`: the item of a sequence at an index, `none` beyond its length.
    fn item(&mut self, x: &Expr, k: &Expr, found: &Ty, key: &Ty) -> Ty {
        self.expects(k, "index of `xs[i]`", &Ty::Uint, key);
        match sequence(found) {
            Some((_, item, _)) => optional(found.part(item)),
            None => {
                if definite(found) {
                    // `history[who][0]`: the absence is handled first, by a default of the
                    // same kind of sequence.
                    let hint = match found.shape().0 {
                        Ty::Optional(inner) => match sequence(inner) {
                            Some((kind, ..)) => {
                                let empty = match kind {
                                    Seq::List => "[]",
                                    Seq::Buff => "0x",
                                    Seq::Ascii => "\"\"",
                                    Seq::Utf8 => "u\"\"",
                                };
                                format!(
                                    "; the value is optional: handle the absence first, for \
                                     example `({} ?? {empty})[{}]`, or with `?? return e`, \
                                     `!` or `match`",
                                    self.written(x),
                                    self.written(k)
                                )
                            }
                            None => String::new(),
                        },
                        Ty::Tuple(_) => "; a tuple field is read `t.field`".to_owned(),
                        _ => String::new(),
                    };
                    self.error(
                        x,
                        format!(
                            "brackets read a map (`m[key]`) or an element of a list, \
                             a buffer or a string (`xs[i]`), but this value is of \
                             type {found}{hint}"
                        ),
                    );
                }
                Ty::Unknown
            }
        }
    }
    fn contract_literal(&mut self, c: &ContractRef) -> Ty {
        let text: Rc<str> = format!("{}.{}", c.address.as_deref().unwrap_or(""), c.name).into();
        self.literals
            .entry(text.clone())
            .or_insert_with(|| c.clone());
        Ty::Contract(Some(text))
    }
    // A keyword of the registry, or a context value.
    fn keyword(&self, clarity: &str) -> Ty {
        if clarity == "none" {
            return optional(Ty::No);
        }
        match self.registry.get(clarity) {
            Some((None, ty)) => ty.clone(),
            _ => Ty::Unknown,
        }
    }
    // `x.field`: Clarity reads a field through an optional tuple too.
    fn get(&mut self, e: &Expr, n: &Name, found: &Ty) -> Ty {
        let key = n.clarity();
        let (tuple, through) = match found.shape().0 {
            Ty::Optional(inner) => (inner.shape().0, true),
            other => (other, false),
        };
        match tuple {
            Ty::Tuple(fields) => match tuple.field(&key) {
                Some(f) => {
                    let ty = found.part(f.ty.clone());
                    if through {
                        optional(ty)
                    } else {
                        ty
                    }
                }
                None => {
                    let known: Vec<&str> = fields.iter().map(|f| f.shown.as_str()).collect();
                    let real: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
                    let close = names::hint(&n.text, &real, "field");
                    self.error_at(
                        n.at,
                        e.end,
                        format!(
                            "unknown field `{n}`: the value is of type {found}, whose \
                             fields are {}{}",
                            known.join(", "),
                            if close.starts_with("close names") {
                                format!("; {close}")
                            } else {
                                String::new()
                            }
                        ),
                    );
                    Ty::Unknown
                }
            },
            other if definite(other) => {
                let hint = match found.shape().0 {
                    Ty::Response(..) => {
                        "; extract the value of the Result first with `?`, `!` or `match`"
                    }
                    _ => "",
                };
                self.error_at(
                    n.at,
                    e.end,
                    format!(
                        "`.{n}` reads the field of a tuple, but the value is of type {found}{hint}"
                    ),
                );
                Ty::Unknown
            }
            _ => Ty::Unknown,
        }
    }
    // The content of an optional or of a response for `?`, `!` and `?? return`, with what
    // `?` makes the function return.
    fn opened(
        &mut self,
        e: &Expr,
        x: &Expr,
        found: &Ty,
        op: &str,
        propagates: bool,
    ) -> (Ty, Option<Ty>, Leave) {
        match found.shape() {
            (Ty::Optional(inner), loose) => {
                if matches!(**inner, Ty::No) && !loose {
                    self.error(
                        e,
                        format!(
                            "`{op}` on a value that is always none: the type of its content \
                             is undetermined"
                        ),
                    );
                    return (Ty::Unknown, Some(optional(Ty::No)), Leave::Absent);
                }
                (
                    found.part((**inner).clone()),
                    Some(optional(Ty::No)),
                    Leave::Absent,
                )
            }
            (Ty::Response(ok, err), loose) => {
                let thrown = response(Ty::No, found.part((**err).clone()));
                if matches!(**ok, Ty::No) && !loose {
                    self.error(
                        e,
                        format!(
                            "`{op}` on a response that is always `err(…)`, of type {found}: the \
                             type of its ok value is undetermined, there is nothing to extract"
                        ),
                    );
                    return (Ty::Unknown, Some(thrown), Leave::Failed);
                }
                if matches!(**err, Ty::No) && !loose && propagates {
                    let origin = match &x.kind {
                        ExprKind::Call(target, _) => match &target.kind {
                            ExprKind::Name(n) if !matches!(n.text.as_str(), "ok" | "err") => {
                                format!(" (`{n}` never returns `err(…)`)")
                            }
                            _ => String::new(),
                        },
                        _ => String::new(),
                    };
                    self.coded(
                        e,
                        PROPAGATION_ALWAYS_OK,
                        format!(
                            "`?` on a response that is always `ok(…)`, of type {found}{origin}: \
                             the type of its error is undetermined, there is nothing to \
                             propagate. Extract the value with `!`"
                        ),
                    );
                    return (found.part((**ok).clone()), None, Leave::Failed);
                }
                (found.part((**ok).clone()), Some(thrown), Leave::Failed)
            }
            (other, _) if definite(other) => {
                self.error(
                    e,
                    format!("`{op}` expects an optional value (T?) or a Result, found {found}"),
                );
                (Ty::Unknown, None, Leave::Value)
            }
            _ => (Ty::Unknown, Some(Ty::Unknown), Leave::Value),
        }
    }
    fn list(&mut self, items: &[&Expr], found: &[Ty]) -> Ty {
        let mut item = Ty::No;
        for (i, (e, ty)) in items.iter().zip(found).enumerate() {
            match join(&item, ty) {
                Some(joined) => item = joined,
                None => {
                    // The unsuffixed literals take the type of the other items.
                    let before: Vec<(&Expr, &Ty)> = items[..i].iter().map(|x| (*x, ty)).collect();
                    if self.demand(e, &item) || self.demand_all(&before) {
                        return Ty::Unknown;
                    }
                    let hint = self.hint(&item, ty, Some(e));
                    let message =
                        format!("list elements of different types: {item} before, {ty} here{hint}");
                    self.unjoined(e, &item, ty, message);
                    return Ty::Unknown;
                }
            }
        }
        types::list(item, items.len() as u32)
    }
    // The common type of two branches.
    fn arms(&mut self, e: &Expr, what: &str, [x, y]: [&Block; 2], a: &Ty, b: &Ty) -> Ty {
        match join(a, b) {
            Some(ty) => ty,
            None if self.reconcile(&x.tail, a, &y.tail, b) => Ty::Unknown,
            None => {
                let message = format!(
                    "the branches of `{what}` return different types: {a} and {b}; Clarity \
                     requires the same type for both"
                );
                self.unjoined(e, a, b, message);
                Ty::Unknown
            }
        }
    }
    fn matched(
        &mut self,
        e: &Expr,
        subject: &Expr,
        found: &Ty,
        arms: &'a MatchArms,
        written: Option<Pattern>,
        scope: &Scope,
    ) -> Ty {
        let what = if written.is_some() { "if let" } else { "match" };
        match arms {
            MatchArms::Optional { some, none } => {
                let (inner, _) = self.sides(subject, found, true, written);
                let mut inside = scope.clone();
                self.bind(&mut inside, &some.name, inner);
                let a = self.block(&some.body, &inside);
                let b = self.block(none, scope);
                self.arms(e, what, [&some.body, none], &a, &b)
            }
            MatchArms::Response { ok, err } => {
                let (value, error) = self.sides(subject, found, false, written);
                let mut inside = scope.clone();
                self.bind(&mut inside, &ok.name, value);
                let a = self.block(&ok.body, &inside);
                let mut inside = scope.clone();
                self.bind(&mut inside, &err.name, error);
                let b = self.block(&err.body, &inside);
                self.arms(e, what, [&ok.body, &err.body], &a, &b)
            }
        }
    }
    // What a `match` or an `if let` opens: the content of an optional (`optional`), or the value
    // and the error of a response; `Unknown` where the subject does not have the type wanted.
    // `written`: the pattern of an `if let`, which the diagnostics name.
    fn sides(
        &mut self,
        subject: &Expr,
        found: &Ty,
        optional: bool,
        written: Option<Pattern>,
    ) -> (Ty, Ty) {
        let opener = match written {
            Some(p) => format!("`if let {}(…)`", p.word()),
            None => "`match`".to_owned(),
        };
        let undetermined = |c: &mut Self, always: &str, side: &str, branch: &str, advice: &str| {
            c.error(
                subject,
                format!(
                    "{opener} on a value of type {found}: it is always {always}, the type \
                     of {side} is undetermined and Clarity cannot type the `{branch}` \
                     branch{advice}"
                ),
            )
        };
        let (shape, loose) = found.shape();
        let unknown = (Ty::Unknown, Ty::Unknown);
        if optional {
            return match shape {
                Ty::Optional(inner) => {
                    if matches!(**inner, Ty::No) && !loose {
                        if written.is_some() {
                            self.error(
                                subject,
                                "`if let some(…)` on a value that is always none: the type of its \
                                 content is undetermined"
                                    .to_owned(),
                            );
                        } else {
                            undetermined(self, "none", "its content", "some(…)", "");
                        }
                        unknown
                    } else {
                        (found.part((**inner).clone()), Ty::Unknown)
                    }
                }
                other if definite(other) => {
                    let hint = match (other, written) {
                        (Ty::Response(..), Some(_)) => "; for a Result: `if let ok(v) = r`",
                        (Ty::Response(..), None) => {
                            "; a Result is handled by the branches `ok(v)` and `err(e)`"
                        }
                        _ => "",
                    };
                    let expected = match written {
                        Some(_) => "`if let some(…)`",
                        None => "`match` some / none",
                    };
                    self.error(
                        subject,
                        format!("{expected} expects an optional value (T?), found {found}{hint}"),
                    );
                    unknown
                }
                _ => unknown,
            };
        }
        match shape {
            Ty::Response(value, error) => {
                if !loose && matches!(**value, Ty::No) {
                    let advice = format!(
                        "; extract the error with `{}`",
                        self.taken(subject, "err", "!")
                    );
                    undetermined(self, "`err(…)`", "its ok value", "ok(…)", &advice);
                    unknown
                } else if !loose && matches!(**error, Ty::No) {
                    let advice = "; extract the value with `!`";
                    undetermined(self, "`ok(…)`", "its error", "err(…)", advice);
                    unknown
                } else {
                    (found.part((**value).clone()), found.part((**error).clone()))
                }
            }
            other if definite(other) => {
                let hint = match (other, written) {
                    (Ty::Optional(_), Some(_)) => "; for an optional value: `if let some(v) = x`",
                    (Ty::Optional(_), None) => {
                        "; an optional value is handled by the branches `some(v)` and `none`"
                    }
                    _ => "",
                };
                let expected = match written {
                    Some(p) => format!("`if let {}(…)`", p.word()),
                    None => "`match` ok / err".to_owned(),
                };
                self.error(
                    subject,
                    format!("{expected} expects a Result, found {found}{hint}"),
                );
                unknown
            }
            _ => unknown,
        }
    }
    fn binary(&mut self, e: &Expr, op: &str, [x, y]: [&Expr; 2], [left, right]: [Ty; 2]) -> Ty {
        let label = format!("`{op}`");
        match op {
            "??" => {
                let inner = match left.shape() {
                    (Ty::Optional(inner), loose) => {
                        if matches!(**inner, Ty::No) && !loose {
                            self.error(
                                x,
                                "`??` on a value that is always none: the type of its content \
                                 is undetermined"
                                    .to_owned(),
                            );
                            return Ty::Unknown;
                        }
                        left.part((**inner).clone())
                    }
                    (other, loose) if definite(other) => {
                        let hint = match other {
                            // Always `ok(…)`: `?` and `match` are refused, `?? return e` would
                            // never leave.
                            Ty::Response(_, error) if matches!(**error, Ty::No) && !loose => {
                                ": it is always `ok(…)`, there is no absence to replace; extract \
                                 the value with `!`"
                            }
                            Ty::Response(..) => "; for a Result: `?? return e`, `?` or `match`",
                            _ => "; remove `??`: there is no absence to replace",
                        };
                        self.error(
                            x,
                            format!(
                                "`??` expects an optional value (T?) on the left, found \
                                 {left}{hint}"
                            ),
                        );
                        return Ty::Unknown;
                    }
                    _ => return Ty::Unknown,
                };
                match join(&inner, &right) {
                    Some(ty) => ty,
                    None if self.reconcile(x, &inner, y, &optional(right.clone())) => Ty::Unknown,
                    None => {
                        let hint = self.hint(&inner, &right, Some(y));
                        let message = format!(
                            "default value of `??`: expected {inner}, the type of the optional \
                             value, found {right}{hint}"
                        );
                        // Tuples, or optionals of tuples, of other fields.
                        let tuple = |mut t: &Ty| {
                            while let Ty::Optional(inner) | Ty::Sub(inner) = t {
                                t = inner;
                            }
                            matches!(t, Ty::Tuple(_))
                        };
                        // `fold`, whose function's result alone takes the default: Clarity 2
                        // typed `fold` by it, Clarity 7 by the initial value too.
                        let folded = (self.folded.get(&(x as *const Expr as usize)))
                            .and_then(|r| match r.shape().0 {
                                Ty::Optional(inner) => Some(inner.clone()),
                                _ => None,
                            })
                            .is_some_and(|alone| join(&alone, &right).is_some());
                        if tuple(&inner) && tuple(&right) {
                            self.coded(y, DEFAULT_FIELDS, message);
                        } else if folded {
                            self.coded(y, FOLD_INITIAL, message);
                        } else {
                            self.error(y, message);
                        }
                        Ty::Unknown
                    }
                }
            }
            "==" | "!=" => {
                if join(&left, &right).is_none() && !self.reconcile(x, &left, y, &right) {
                    let hint = self.literal_hint(&left, &right, [x, y]);
                    let message = format!(
                        "{label} compares values of different types: {left} and {right}{hint}"
                    );
                    self.unjoined(e, &left, &right, message);
                }
                Ty::Bool
            }
            "&&" | "||" => {
                self.boolean(x, &left, &label);
                self.boolean(y, &right, &label);
                Ty::Bool
            }
            "<" | ">" | "<=" | ">=" => self.comparison(&label, [x, y], [&left, &right]),
            "+" | "-" | "*" | "/" | "%" => self.integers(&label, &[x, y], &[left, right]),
            // The bitwise operators (v0.14) on integers; on bools, the logical ones.
            "&" | "|" | "^" => {
                for (at, ty) in [(x, &left), (y, &right)] {
                    if matches!(ty.shape().0, Ty::Bool) {
                        let logical = match op {
                            "&" => "`&&`",
                            "|" => "`||`",
                            _ => "`!=`, their exclusive or",
                        };
                        self.error(
                            at,
                            format!(
                                "{label} expects integers (int or uint), found bool; for \
                                 booleans, {logical}"
                            ),
                        );
                        return Ty::Unknown;
                    }
                }
                self.integers(&label, &[x, y], &[left, right])
            }
            "<<" | ">>" => {
                self.amount(&label, y, &right);
                self.integers(&label, &[x], &[left])
            }
            // `a ** b` (v0.14): `pow`, two operands of the same type. A negative literal exponent
            // and a power of two literals that overflows are refused by the lowering.
            "**" => self.integers(&label, &[x, y], &[left, right]),
            _ => Ty::Unknown,
        }
    }
    // The amount of a shift (v0.14): a uint whatever the value shifted. A literal of 128 or
    // more, which Clarity takes modulo 128, is refused by the lowering, a rule of Lucid.
    fn amount(&mut self, label: &str, y: &Expr, found: &Ty) {
        self.expects(y, &format!("shift amount of {label}"), &Ty::Uint, found);
    }
    fn literal_hint(&self, left: &Ty, right: &Ty, [x, y]: [&Expr; 2]) -> String {
        match (left.shape().0, right.shape().0) {
            (Ty::Uint, Ty::Int) => self.hint(left, right, Some(y)),
            (Ty::Int, Ty::Uint) if matches!(x.kind, ExprKind::Literal(_)) => {
                self.hint(right, left, Some(x))
            }
            (Ty::Int, Ty::Uint) => self.hint(left, right, Some(y)),
            _ => String::new(),
        }
    }
    // Arithmetic: every operand has the type of the first, `int` or `uint`.
    fn integers(&mut self, label: &str, args: &[&Expr], found: &[Ty]) -> Ty {
        let integer = |t: &Ty| matches!(t.shape().0, Ty::Int | Ty::Uint);
        let mut refused = false;
        for (e, ty) in args.iter().zip(found) {
            if definite(ty) && !integer(ty) {
                self.error(
                    e,
                    format!("{label} expects integers (int or uint), found {ty}"),
                );
                refused = true;
            }
        }
        // Next to a uint, the unsuffixed literals of the other operands are uint.
        let signed = |t: &Ty| matches!(t.shape().0, Ty::Int);
        if !refused && found.iter().any(|t| matches!(t.shape().0, Ty::Uint)) {
            let literals: Vec<(&Expr, &Ty)> = args
                .iter()
                .zip(found)
                .filter(|(_, ty)| signed(ty))
                .map(|(e, _)| (*e, &Ty::Uint))
                .collect();
            if !literals.is_empty() && self.demand_all(&literals) {
                return Ty::Uint;
            }
        }
        if let Some(i) = found.iter().position(integer) {
            let first = &found[i];
            for (j, ty) in found.iter().enumerate() {
                if integer(ty) && ty != first {
                    let hint = self.literal_hint(first, ty, [args[i], args[j]]);
                    self.error(
                        args[j],
                        format!(
                            "{label} expects operands of the same type: {first} on one side, \
                             {ty} here{hint}"
                        ),
                    );
                    refused = true;
                }
            }
        }
        // The result has the type of the first operand.
        if refused || !integer(&found[0]) {
            Ty::Unknown
        } else {
            found[0].clone()
        }
    }
    fn comparison(&mut self, label: &str, [x, y]: [&Expr; 2], [left, right]: [&Ty; 2]) -> Ty {
        let kind = |t: &Ty| match t.shape().0 {
            Ty::Int => Some(0),
            Ty::Uint => Some(1),
            Ty::Ascii(_) => Some(2),
            Ty::Utf8(_) => Some(3),
            Ty::Buff(_) => Some(4),
            _ => None,
        };
        for (e, ty) in [(x, left), (y, right)] {
            if definite(ty) && kind(ty).is_none() {
                self.error(
                    e,
                    format!(
                        "{label} compares ints, uints, strings or buffers, found \
                         {ty}"
                    ),
                );
                return Ty::Bool;
            }
        }
        if let (Some(a), Some(b)) = (kind(left), kind(right)) {
            if a != b && !self.reconcile(x, left, y, right) {
                let hint = self.literal_hint(left, right, [x, y]);
                self.error(
                    y,
                    format!(
                        "{label} expects operands of the same type: {left} on one side, {right} \
                         here{hint}"
                    ),
                );
            }
        }
        Ty::Bool
    }
    fn expects(&mut self, e: &Expr, what: &str, expected: &Ty, found: &Ty) -> bool {
        if self.admitted(e, expected, found) {
            return true;
        }
        let hint = self.hint(expected, found, Some(e));
        self.error(
            e,
            format!("{what}: expected {expected}, found {found}{hint}"),
        );
        false
    }
    // Arguments against declared parameters.
    fn apply(
        &mut self,
        call: &Expr,
        label: &str,
        params: &[(String, Ty)],
        args: &[Expr],
        found: &[Ty],
    ) {
        if params.len() != args.len() {
            let wanted: Vec<String> = params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
            self.coded(
                call,
                ARITY,
                format!(
                    "{label} expects {}{}, found {}",
                    plural(params.len()),
                    if wanted.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", wanted.join(", "))
                    },
                    args.len()
                ),
            );
            return;
        }
        for ((name, wanted), (arg, ty)) in params.iter().zip(args.iter().zip(found)) {
            self.expects(arg, &format!("argument `{name}` of {label}"), wanted, ty);
        }
    }
    fn fixed(
        &mut self,
        call: &Expr,
        label: &str,
        params: &[(&str, Ty)],
        args: &[Expr],
        found: &[Ty],
    ) {
        let params: Vec<(String, Ty)> = params
            .iter()
            .map(|(n, t)| ((*n).to_owned(), t.clone()))
            .collect();
        self.apply(call, label, &params, args, found)
    }

    // ---- Calls ----

    fn call(&mut self, e: &'a Expr, target: &'a Expr, args: &'a [Expr], scope: &Scope) -> Ty {
        use ExprKind::*;
        let invariant = self.frame.as_ref().is_some_and(|f| f.invariant);
        if matches!(&target.kind, Name(n) if !n.exact && n.text == "called") && invariant {
            return self.called(e, args, scope);
        }
        let found = self.exprs(args, scope);
        match &target.kind {
            Name(n) if !n.exact && matches!(n.text.as_str(), "ok" | "err" | "some" | "print") => {
                self.native(e, &format!("`{}`", n.text), &n.text, args, &found, scope)
            }
            Name(n) if !n.exact && n.text == "to_consensus_buff" => self.native(
                e,
                "`to_consensus_buff`",
                "to-consensus-buff?",
                args,
                &found,
                scope,
            ),
            Name(n) => {
                let Some((key, global)) = self.global(n, scope) else {
                    return Ty::Unknown;
                };
                let params: Vec<(String, Ty)> = match global {
                    Global::Fn(_, _, params, ..) => {
                        params.iter().map(|(n, t)| (shown(n), self.ty(t))).collect()
                    }
                    Global::NativeFn(signature, _) => signature.params.clone(),
                    _ => return Ty::Unknown,
                };
                self.apply(e, &format!("`{n}`"), &params, args, &found);
                let result = self.function(&key);
                self.effect(e, Effect::Calls(key));
                result
            }
            Intrinsic(n) => self.native(e, &format!("`clarity::{n}`"), n, args, &found, scope),
            Member(base, method) => self.method(e, base, method, args, &found, scope),
            _ => Ty::Unknown,
        }
    }
    // `r.ok()` or `r.err()` under `!` or `?? return`: only the error type of `r` is needed.
    fn relax(&mut self, x: &Expr) {
        if let Some((_, true)) = crate::lower::side_call(x) {
            self.relaxed = Some(x as *const Expr as usize);
        }
    }
    // `r.ok()` and `r.err()` (v0.14): the value or the error of a Result, as an optional. Their
    // `match` needs both types of `r`, except under `!` and `?? return` (`relaxed`).
    fn side(&mut self, e: &Expr, base: &Expr, err: bool, found: &Ty, args: &[Expr]) -> Ty {
        let method = if err { "err" } else { "ok" };
        let label = format!("`.{method}()`");
        let relaxed = self.relaxed == Some(e as *const Expr as usize);
        if !args.is_empty() {
            return Ty::Unknown;
        }
        match found.shape() {
            (Ty::Response(value, error), loose) => {
                let (read, other) = if err { (error, value) } else { (value, error) };
                let (always, never, absent) = if err {
                    ("`ok(…)`", "`err(…)`", "error")
                } else {
                    ("`err(…)`", "`ok(…)`", "value")
                };
                if !loose && matches!(**read, Ty::No) {
                    self.error(
                        base,
                        format!(
                            "{label} on a value of type {found}: it is always {always}, there \
                             is no {absent} to read"
                        ),
                    );
                    return Ty::Unknown;
                }
                if !loose && !relaxed && matches!(**other, Ty::No) {
                    let (side, advice) = if err {
                        (
                            "value",
                            format!("extract the error with `{}`", self.taken(base, "err", "!")),
                        )
                    } else {
                        ("error", "extract the value with `!`".to_owned())
                    };
                    self.error(
                        base,
                        format!(
                            "{label} on a value of type {found}: it is always {never}, the type \
                             of its {side} is undetermined and Clarity cannot type the `match` \
                             that {label} is written with; {advice}"
                        ),
                    );
                    return Ty::Unknown;
                }
                optional(found.part((**read).clone()))
            }
            (other, _) if definite(other) => {
                let hint = match other {
                    Ty::Optional(_) => "; an optional value is read with `??`, `?`, `!` or `match`",
                    _ => "",
                };
                self.error(
                    base,
                    format!("{label} applies to a Result, found {found}{hint}"),
                );
                Ty::Unknown
            }
            _ => Ty::Unknown,
        }
    }
    // `x.method()` written on the expression `e`, then `rest`: in parentheses when its last
    // operation is not a postfix one; without the expression when it is long.
    fn taken(&self, e: &Expr, method: &str, rest: &str) -> String {
        use ExprKind::*;
        let text = self.written(e);
        if text.len() > 40 {
            return format!(".{method}(){rest}");
        }
        let postfix = matches!(
            e.kind,
            Name(_)
                | Path(_)
                | Intrinsic(_)
                | Member(..)
                | Index(..)
                | Call(..)
                | Try(_)
                | Force(_)
                | List(_)
                | Tuple(_)
        ) || matches!(&e.kind, Literal(l) if !l.starts_with('-'));
        if postfix {
            format!("{text}.{method}(){rest}")
        } else {
            format!("({text}).{method}(){rest}")
        }
    }
    // The receiver of a value method of v0.14 that hashes, converts or reads it, refused in the
    // terms of the method (`… applies to …`) rather than as an argument of the primitive.
    fn receiver(&mut self, base: &Expr, label: &str, method: &str, name: &str, found: &Ty) -> bool {
        use Ty::*;
        let (accepted, what): (Vec<Ty>, &str) = match name {
            "sha256" | "hash160" | "keccak256" | "sha512" | "sha512/256" => (
                vec![Buff(1_048_576), Uint, Int],
                "a buffer, an int or a uint",
            ),
            "buff-to-uint-le" | "buff-to-uint-be" | "buff-to-int-le" | "buff-to-int-be" => {
                (vec![Buff(16)], "a buffer of at most 16 bytes")
            }
            "to-int" => (vec![Uint], "a uint"),
            "to-uint" => (vec![Int], "an int"),
            "int-to-utf8" | "sqrti" | "log2" => (vec![Int, Uint], "an int or a uint"),
            "string-to-int?" | "string-to-uint?" => (
                vec![Ascii(1_048_576), Utf8(262_144)],
                "a string (Ascii or Utf8)",
            ),
            "is-standard" | "principal-destruct?" => (vec![Principal], "a principal"),
            "to-ascii?" => {
                let fits = matches!(
                    found.shape().0,
                    Bool | Principal | Contract(_) | Buff(_) | Utf8(_)
                );
                (
                    if fits { vec![found.clone()] } else { vec![] },
                    "an int, a uint, a bool, a principal, a buffer or a Utf8 string",
                )
            }
            _ => return true,
        };
        if !definite(found)
            || accepted.iter().any(|wanted| admits(wanted, found))
            || accepted.iter().any(|wanted| self.demand(base, wanted))
        {
            return true;
        }
        let shape = found.shape().0;
        let hint = match (method, shape) {
            ("to_int", Int) | ("parse_int", Int) => ": it is already an int".to_owned(),
            ("to_uint", Uint) | ("parse_uint", Uint) => ": it is already a uint".to_owned(),
            ("to_int", Ascii(_) | Utf8(_)) => {
                format!(
                    "; to read a number from a string: `{}`",
                    self.taken(base, "parse_int", "")
                )
            }
            ("to_uint", Ascii(_) | Utf8(_)) => {
                format!(
                    "; to read a number from a string: `{}`",
                    self.taken(base, "parse_uint", "")
                )
            }
            ("parse_int", Uint) => {
                format!("; to convert a uint: `{}`", self.taken(base, "to_int", ""))
            }
            ("parse_uint", Int) => {
                format!("; to convert an int: `{}`", self.taken(base, "to_uint", ""))
            }
            ("to_ascii", Ascii(_)) => ": it is already an Ascii string".to_owned(),
            ("to_utf8", Utf8(_)) => ": it is already a Utf8 string".to_owned(),
            ("to_uint_le" | "to_uint_be" | "to_int_le" | "to_int_be", Buff(_)) => {
                self.hint(&Buff(16), found, Some(base))
            }
            (_, Principal | Contract(_)) if what.starts_with("a buffer, an int") => format!(
                "; a principal is hashed through its encoding: `to_consensus_buff({})!.{method}()`",
                self.written(base)
            ),
            _ => String::new(),
        };
        self.error(
            base,
            format!("{label} applies to {what}, found {found}{hint}"),
        );
        false
    }
    fn method(
        &mut self,
        e: &Expr,
        base: &'a Expr,
        method: &Name,
        args: &'a [Expr],
        found: &[Ty],
        scope: &Scope,
    ) -> Ty {
        use ExprKind::*;
        let wanted = method.text.as_str();
        if let Namespace(root) = &base.kind {
            let Some(row) = CONTEXT_CALLS
                .iter()
                .find(|row| row.0 == root && row.1 == wanted)
            else {
                return Ty::Unknown;
            };
            let label = format!("`{root}.{}`", row.1);
            if row.2 == "contract-of" {
                if let [arg] = found {
                    if definite(arg) && !matches!(arg.shape().0, Ty::Trait(_)) {
                        self.error(
                            &args[0],
                            format!(
                                "`contract.of` expects a parameter of type Trait<I>, found \
                                 {arg}"
                            ),
                        );
                    }
                }
                return Ty::Principal;
            }
            return self.native(e, &label, row.2, args, found, scope);
        }
        let receiver = match &base.kind {
            Name(n) => self.resolve(n, scope),
            _ => None,
        };
        let key = match &receiver {
            Some(Target::Global(key)) => Some(key.clone()),
            _ => None,
        };
        let storage = key.as_ref().and_then(|key| {
            let asset = Ty::Unknown;
            Some(match self.globals.get(key)? {
                Global::Ft => (0, asset.clone(), asset),
                Global::Nft(t) => (1, self.ty(t), asset),
                Global::NativeNft(t) => (1, t.clone(), asset),
                Global::Map(k, v) => (2, self.ty(k), self.ty(v)),
                Global::NativeMap(k, v) => (2, k.clone(), v.clone()),
                _ => return None,
            })
        });
        if let Some((kind, first, second)) = storage {
            let label = format!("`{}.{method}`", self.shown_base(base));
            let moved = response(Ty::Bool, Ty::Uint);
            let (params, result): (Vec<(&str, Ty)>, Ty) = match (kind, wanted) {
                (0, "mint") => (
                    vec![("amount", Ty::Uint), ("recipient", Ty::Principal)],
                    moved,
                ),
                (0, "burn") => (vec![("amount", Ty::Uint), ("owner", Ty::Principal)], moved),
                (0, "transfer") => (
                    vec![
                        ("amount", Ty::Uint),
                        ("sender", Ty::Principal),
                        ("recipient", Ty::Principal),
                    ],
                    moved,
                ),
                (0, "balance_of") => (vec![("who", Ty::Principal)], Ty::Uint),
                (0, "total_supply") => (vec![], Ty::Uint),
                (1, "mint") => (vec![("id", first), ("recipient", Ty::Principal)], moved),
                (1, "burn") => (vec![("id", first), ("owner", Ty::Principal)], moved),
                (1, "transfer") => (
                    vec![
                        ("id", first),
                        ("sender", Ty::Principal),
                        ("recipient", Ty::Principal),
                    ],
                    moved,
                ),
                (1, "owner_of") => (vec![("id", first)], optional(Ty::Principal)),
                (2, "set" | "insert") => (vec![("key", first), ("value", second)], Ty::Bool),
                (2, "delete") => (vec![("key", first)], Ty::Bool),
                _ => return Ty::Unknown,
            };
            self.fixed(e, &label, &params, args, found);
            let primitive = match (kind, wanted) {
                (2, operation) => format!("map-{operation}"),
                (0, operation) => format!("ft-{operation}?"),
                (_, operation) => format!("nft-{operation}?"),
            };
            if let Some(what) = writing(&primitive, &self.shown_base(base)) {
                self.effect(e, Effect::Writes(what, Reason::Write));
            }
            return result;
        }
        // The receiver is a value: its type tells a contract call from a value method.
        let receiver = self.expr(base, scope);
        // `r.ok()`, `r.err()` (v0.14): never a contract call, Clarity reserving the names.
        if !method.exact && matches!(wanted, "ok" | "err") {
            return self.side(e, base, wanted == "err", &receiver, args);
        }
        match receiver.shape().0 {
            Ty::Contract(Some(text)) => {
                let Some(contract) = self.literals.get(text).cloned() else {
                    return Ty::Unknown;
                };
                let literal = format!(
                    "{}.{}",
                    contract.address.as_deref().unwrap_or(""),
                    contract.name
                );
                // `LEDGER.f(…)` gives `(contract-call? LEDGER f …)`: the read-only checker
                // takes a name there for a trait, whatever the function called.
                let constant = match &base.kind {
                    Name(n) => matches!(self.global(n, scope), Some((_, Global::Const(..)))),
                    _ => false,
                };
                if constant {
                    let what = format!(
                        "calls `{literal}` through constant `{}`",
                        self.written(base)
                    );
                    let binding = names::suggest(&crate::lower::unresolved(&contract.name));
                    let import = format!("import {binding} from {literal};");
                    let direct = format!("{binding}.{method}(…)");
                    self.effect(e, Effect::Writes(what, Reason::Constant(import, direct)));
                }
                let Some((id, interface)) = self.contract(&contract) else {
                    return Ty::Unknown;
                };
                if !interface.ready {
                    self.missing.insert(id);
                    return Ty::Unknown;
                }
                let Some(signature) =
                    Self::member(method, &interface.signatures.functions).cloned()
                else {
                    return Ty::Unknown;
                };
                let label = format!("`{}.{method}`", self.shown_base(base));
                self.apply(e, &label, &signature.params, args, found);
                // Only a read-only function of another contract can be called from a
                // read-only one (`get_read_only_function_type`).
                let real = if method.exact {
                    Some(method.text.clone())
                } else {
                    names::find(&method.text, interface.signatures.functions.keys())
                };
                if !constant && real.is_some_and(|real| !interface.read_only.contains(&real)) {
                    let what = format!("calls public function `{method}` of `{literal}`");
                    self.effect(e, Effect::Writes(what, Reason::Public));
                }
                signature.result
            }
            Ty::Trait(alias) => {
                // `t.f(…)` gives `(contract-call? t f …)`: a call through a trait is dynamic.
                let local = match &base.kind {
                    Name(n) => matches!(self.resolve(n, scope), Some(Target::Local(_))),
                    _ => false,
                };
                if local {
                    let what = "calls a contract through a trait".to_owned();
                    self.effect(e, Effect::Writes(what, Reason::Trait));
                }
                let alias = alias.to_string();
                let Some(methods) = self.methods(&alias) else {
                    return Ty::Unknown;
                };
                let Some(signature) = Self::member(method, &methods).cloned() else {
                    return Ty::Unknown;
                };
                let label = format!("`{}.{method}`", self.shown_base(base));
                self.apply(e, &label, &signature.params, args, found);
                signature.result
            }
            _ => {
                if let Some(row) = SEQUENCE_FUNCTIONS.iter().find(|row| row.0 == wanted) {
                    let label = format!("`.{}({})`", row.0, row.2);
                    let sequences = (base, &receiver);
                    let result =
                        self.sequence_function(row.1, &label, sequences, args, found, scope);
                    if let Some(folded) = self.fold_result.take() {
                        self.folded.insert(e as *const Expr as usize, folded);
                    }
                    // `(map f xs)` is read as the application of `f`: it writes if `f` does.
                    if let Some(Name(f)) = args.first().map(|f| &f.kind) {
                        if let Some((key, Global::Fn(..) | Global::NativeFn(..))) =
                            self.global(f, scope)
                        {
                            self.function(&key);
                            self.effect(e, Effect::Calls(key));
                        }
                    }
                    return result;
                }
                if AS_MAX_LEN.0 == wanted {
                    return self.as_max_len(base, &receiver, args);
                }
                let Some(row) = VALUE_METHODS.iter().find(|row| row.0 == wanted) else {
                    return Ty::Unknown;
                };
                // The receiver is the first argument of the Clarity function.
                let mut all = vec![receiver.clone()];
                all.extend(found.iter().cloned());
                let label = format!("`.{}({})`", row.0, row.2);
                // `x.to_ascii()`: `int-to-ascii` on a number, `to-ascii?` otherwise.
                let name = if row.0 == "to_ascii" {
                    match crate::lower::ascii(&receiver) {
                        Some(name) => name,
                        None => return Ty::Unknown,
                    }
                } else {
                    row.1
                };
                if !self.receiver(base, &label, row.0, name, &receiver) {
                    return Ty::Unknown;
                }
                self.native_on(e, &label, name, Some(base), args, &all, scope)
            }
        }
    }
    // `xs.as_max_len(20)`: the same sequence under another maximal length, `none` when its
    // real length exceeds it. The lowering refuses a bound that is not a literal.
    fn as_max_len(&mut self, base: &Expr, receiver: &Ty, args: &[Expr]) -> Ty {
        let [bound] = args else {
            return Ty::Unknown;
        };
        let Some(bound) = literal_bound(bound) else {
            return Ty::Unknown;
        };
        match sequence(receiver) {
            Some((kind, item, _)) => optional(receiver.part(rebuild(kind, item, bound))),
            None => {
                if definite(receiver) {
                    self.error(
                        base,
                        format!(
                            "`.{}({})` applies to a list, a buffer or a string, found \
                             {receiver}",
                            AS_MAX_LEN.0, AS_MAX_LEN.2
                        ),
                    );
                }
                Ty::Unknown
            }
        }
    }
    // The function a name designates for `map`, `filter` and `fold`. `None` when it is not
    // one: the lowering reports it.
    fn callee(&mut self, f: &Expr, scope: &Scope) -> Option<Callee> {
        match &f.kind {
            ExprKind::Name(n) => {
                let (key, global) = self.global(n, scope)?;
                let params: Vec<(String, Ty)> = match global {
                    Global::Fn(_, _, params, ..) => {
                        params.iter().map(|(n, t)| (shown(n), self.ty(t))).collect()
                    }
                    Global::NativeFn(signature, _) => signature.params.clone(),
                    _ => return None,
                };
                let result = self.function(&key);
                Some(Callee::Defined {
                    name: n.to_string(),
                    params,
                    result,
                })
            }
            ExprKind::Intrinsic(name) => Some(Callee::Native(name.clone())),
            _ => None,
        }
    }
    // The result of the function on arguments of these types, as Clarity checks them
    // (`check_args`): each parameter has to admit what it is fed. `None` once refused.
    fn applied(
        &mut self,
        label: &str,
        f: &Expr,
        callee: &Callee,
        inputs: &[Input],
        scope: &Scope,
    ) -> Option<Ty> {
        let fold = inputs.iter().any(|i| i.fed != Fed::Items);
        match callee {
            Callee::Defined {
                name,
                params,
                result,
            } => {
                if params.len() != inputs.len() {
                    let declared: Vec<String> =
                        params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
                    let wanted = if fold {
                        "with the element then the accumulator: it must have 2 parameters \
                         (element, accumulator)"
                            .to_owned()
                    } else if inputs.len() == 1 {
                        "with an element of the sequence: it must have 1 parameter".to_owned()
                    } else {
                        format!(
                            "with an element of each of the {n} sequences: it must have {n} \
                             parameters",
                            n = inputs.len()
                        )
                    };
                    self.error(
                        f,
                        format!(
                            "{label} calls `{name}` {wanted}, but it declares {}{}",
                            params.len(),
                            if declared.is_empty() {
                                String::new()
                            } else {
                                format!(" ({})", declared.join(", "))
                            }
                        ),
                    );
                    return None;
                }
                let mut accepted = true;
                for ((parameter, wanted), input) in params.iter().zip(inputs) {
                    if admits(wanted, &input.ty) {
                        continue;
                    }
                    if input
                        .literal
                        .as_ref()
                        .is_some_and(|target| self.demand(input.at, target))
                    {
                        continue;
                    }
                    let found = &input.ty;
                    let message = match input.fed {
                        Fed::Items => format!(
                            "{label}: `{name}` expects a parameter `{parameter}` of type \
                             {wanted}, but the elements of this sequence are of type {found}"
                        ),
                        Fed::Initial => {
                            let hint = self.hint(wanted, found, Some(input.at));
                            format!(
                                "{label}: `{name}` receives the accumulator in its parameter \
                                 `{parameter}`, of type {wanted}, but the initial value is of \
                                 type {found}{hint}"
                            )
                        }
                        Fed::Accumulated => {
                            let hint = self.hint(wanted, found, None);
                            format!(
                                "{label}: the result of each call is the accumulator of the \
                                 next one, but `{name}` returns {found}, which its parameter \
                                 `{parameter}`, of type {wanted}, does not accept{hint}"
                            )
                        }
                    };
                    self.error(input.at, message);
                    accepted = false;
                }
                accepted.then(|| result.clone())
            }
            Callee::Native(name) => {
                // A native function has no parameter to name: its diagnostics are about
                // `f`. Only the initial value stands at its own place, for its literals.
                let places: Vec<&Expr> = inputs
                    .iter()
                    .map(|i| if i.fed == Fed::Initial { i.at } else { f })
                    .collect();
                let found: Vec<Ty> = inputs.iter().map(|i| i.ty.clone()).collect();
                let native = format!("`clarity::{name}`");
                let attempt = |c: &mut Self, found: &[Ty]| {
                    let outer = c.muted.replace(0);
                    let result = c.native_at(f, &native, name, &places, false, found, scope);
                    let refused = std::mem::replace(&mut c.muted, outer).unwrap_or(0);
                    (refused == 0).then_some(result)
                };
                if let Some(result) = attempt(self, &found) {
                    return Some(result);
                }
                // The items of a list literal written without a suffix may be `uint`.
                let literal = |i: &Input| i.literal.is_some() && matches!(i.ty, Ty::Int);
                if inputs.iter().any(literal) {
                    let read: Vec<Ty> = inputs
                        .iter()
                        .map(|i| if literal(i) { Ty::Uint } else { i.ty.clone() })
                        .collect();
                    if let Some(result) = attempt(self, &read) {
                        let wanted: Vec<(&Expr, &Ty)> = inputs
                            .iter()
                            .filter(|i| literal(i))
                            .filter_map(|i| Some((i.at, i.literal.as_ref()?)))
                            .collect();
                        if self.demand_all(&wanted) {
                            return Some(result);
                        }
                    }
                }
                let given: Vec<String> = found.iter().map(Ty::to_string).collect();
                self.error(
                    f,
                    format!(
                        "{label}: the native function `{name}` does not accept {} ({})",
                        if fold {
                            "the element then the accumulator, of types"
                        } else {
                            "elements of types"
                        },
                        given.join(", ")
                    ),
                );
                None
            }
        }
    }
    // `xs.map(f, ys)`, `xs.filter(f)` and `xs.fold(f, initial)`, with the rules of Clarity
    // (`check_special_map`, `check_special_filter`, `check_special_fold`): the function is
    // applied to one item of each sequence, and for `fold` to the accumulator after it.
    fn sequence_function(
        &mut self,
        clarity: &str,
        label: &str,
        (base, receiver): (&'a Expr, &Ty),
        args: &'a [Expr],
        found: &[Ty],
        scope: &Scope,
    ) -> Ty {
        // The lowering reports a wrong number of arguments.
        let counted = match clarity {
            "map" => !args.is_empty(),
            "filter" => args.len() == 1,
            _ => args.len() == 2,
        };
        if !counted {
            return Ty::Unknown;
        }
        let f = &args[0];
        let mut sequences: Vec<(&Expr, &Ty)> = vec![(base, receiver)];
        if clarity == "map" {
            sequences.extend(args[1..].iter().zip(&found[1..]));
        }
        let mut inputs = vec![];
        let mut loose = false;
        let mut shortest = u32::MAX;
        let mut known = true;
        for (at, ty) in sequences {
            let Some((kind, item, len)) = sequence(ty) else {
                if definite(ty) {
                    self.error(
                        at,
                        format!("{label} applies to a list, a buffer or a string, found {ty}"),
                    );
                }
                known = false;
                continue;
            };
            // No parameter admits the undetermined type of the items of `[]`.
            if matches!(item, Ty::No) && !ty.shape().1 {
                self.error(
                    at,
                    format!(
                        "{label} on a list that is always empty: the type of its elements is \
                         undetermined"
                    ),
                );
                known = false;
                continue;
            }
            loose |= ty.shape().1;
            shortest = shortest.min(len);
            inputs.push((kind, len, ty.part(item), at));
        }
        if !known {
            return Ty::Unknown;
        }
        let Some(callee) = self.callee(f, scope) else {
            return Ty::Unknown;
        };
        let mut fed: Vec<Input> = inputs
            .iter()
            .enumerate()
            .map(|(i, (kind, len, item, at))| Input {
                fed: Fed::Items,
                at,
                ty: item.clone(),
                // The unsuffixed literals of a list literal take the type of the parameter,
                // or `uint` for a native function that refuses them as `int`.
                literal: match (&callee, kind) {
                    (Callee::Defined { params, .. }, Seq::List) => params
                        .get(i)
                        .map(|(_, wanted)| types::list(wanted.clone(), *len)),
                    (Callee::Native(_), Seq::List) => Some(types::list(Ty::Uint, *len)),
                    _ => None,
                },
            })
            .collect();
        match clarity {
            "map" => {
                let Some(result) = self.applied(label, f, &callee, &fed, scope) else {
                    return Ty::Unknown;
                };
                let mapped = types::list(result, shortest);
                if loose {
                    Ty::sub(mapped)
                } else {
                    mapped
                }
            }
            "filter" => {
                let Some(result) = self.applied(label, f, &callee, &fed, scope) else {
                    return Ty::Unknown;
                };
                if !admits(&Ty::Bool, &result) {
                    let subject = match &callee {
                        Callee::Defined { name, .. } => format!("`{name}`"),
                        Callee::Native(name) => format!("the native function `{name}`"),
                    };
                    self.error(
                        f,
                        format!(
                            "{label} keeps the elements for which the function returns true: \
                             {subject} must return a bool, but it returns {result}"
                        ),
                    );
                    return Ty::Unknown;
                }
                receiver.clone()
            }
            _ => {
                let initial = &args[1];
                let seed = found[1].clone();
                let wanted = match &callee {
                    Callee::Defined { params, .. } => params.get(1).map(|(_, ty)| ty.clone()),
                    Callee::Native(_) => None,
                };
                // The parameters written in the order of a `reduce`, (accumulator, item): one
                // diagnostic says so, instead of one for each of them.
                let reversed = self.reversed(&callee, &fed, (initial, &seed));
                if let (Some(false), Callee::Defined { name, params, .. }) = (reversed, &callee) {
                    let [(n0, t0), (n1, t1)] = [&params[0], &params[1]];
                    self.error(
                        f,
                        format!(
                            "{label} calls `{name}` with the element then the accumulator, but \
                             its parameters are in the reverse order: the element, of type {}, \
                             would go into `{n0}`, of type {t0}, and the accumulator into `{n1}`. \
                             Clarity passes the element first, unlike reduce: declare \
                             `fn {name}({n1}: {t1}, {n0}: {t0})`",
                            fed[0].ty
                        ),
                    );
                    return Ty::Unknown;
                }
                fed.push(Input {
                    fed: Fed::Initial,
                    at: initial,
                    ty: seed.clone(),
                    literal: wanted,
                });
                let Some(first) = self.applied(label, f, &callee, &fed, scope) else {
                    return Ty::Unknown;
                };
                // The function also has to accept its own result as the accumulator.
                fed[1] = Input {
                    fed: Fed::Accumulated,
                    at: f,
                    ty: first,
                    literal: None,
                };
                let Some(result) = self.applied(label, f, &callee, &fed, scope) else {
                    return Ty::Unknown;
                };
                // The call is typed; the reverse order would be too (lint.rs, `fold-order`).
                let order = match &callee {
                    Callee::Defined { name, params, .. } if reversed == Some(true) => {
                        Some(FoldOrder::Reversible {
                            function: name.clone(),
                            first: params[0].clone(),
                            second: params[1].clone(),
                        })
                    }
                    Callee::Native(name) if NON_COMMUTATIVE.contains(&name.as_str()) => {
                        Some(FoldOrder::Native(name.clone(), fed[0].ty.clone()))
                    }
                    _ => None,
                };
                if let Some(order) = order {
                    self.out.folds.insert(f as *const Expr as usize, order);
                }
                // An empty sequence gives the initial value: the result admits both, which
                // Clarity 7 asks; Clarity 2 typed it by the function's result alone.
                self.fold_result = Some(result.clone());
                match join(&seed, &result) {
                    Some(ty) => ty,
                    None => {
                        self.coded(
                            initial,
                            FOLD_INITIAL,
                            format!(
                                "{label}: no type holds both the initial value, of type {seed}, \
                                 and the result of the function, of type {result}; an empty \
                                 sequence gives the initial value"
                            ),
                        );
                        Ty::Unknown
                    }
                }
            }
        }
    }
    // For `fold` with a function of the contract of two parameters: whether its parameters
    // also accept the reverse order (item in the second, accumulator in the first). `Some(true)`
    // when both orders are typed, `Some(false)` when only the reverse one is, `None` otherwise.
    fn reversed(
        &self,
        callee: &Callee,
        fed: &[Input],
        (initial, seed): (&Expr, &Ty),
    ) -> Option<bool> {
        let Callee::Defined { params, result, .. } = callee else {
            return None;
        };
        let ([(_, first), (_, second)], [items]) = (params.as_slice(), fed) else {
            return None;
        };
        // A value of type `ty` from `at` where `wanted` is declared, its unsuffixed literals
        // read as `uint` if need be.
        let fits = |at: &Expr, ty: &Ty, wanted: &Ty, literal: Option<Ty>| {
            admits(wanted, ty) || literal.is_some_and(|l| self.flexible(at, &l, &mut vec![], 0))
        };
        // The items of a list literal take the type of the parameter (`sequence_function`).
        let listed = |wanted: &Ty| {
            items.literal.as_ref()?;
            match self.out.of(items.at).shape().0 {
                Ty::List(_, len) => Some(types::list(wanted.clone(), *len)),
                _ => None,
            }
        };
        let order = |item: &Ty, accumulator: &Ty| {
            fits(items.at, &items.ty, item, listed(item))
                && fits(initial, seed, accumulator, Some(accumulator.clone()))
                && admits(accumulator, result)
        };
        match (order(first, second), order(second, first)) {
            (true, true) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }
    fn shown_base(&self, base: &Expr) -> String {
        match &base.kind {
            ExprKind::Name(n) => n.to_string(),
            ExprKind::Path(c) => format!("{}.{}", c.address.as_deref().unwrap_or(""), c.name),
            _ => "…".to_owned(),
        }
    }
    // The function or method a Lucid spelling names among real Clarity names.
    fn member<'m>(n: &Name, real: &'m Methods) -> Option<&'m Signature> {
        if n.exact {
            return real.get(&n.text);
        }
        names::find(&n.text, real.keys()).and_then(|name| real.get(&name))
    }
    // The contract a literal names, when it is known: its key among the known contracts
    // and what it offers.
    fn contract(&self, c: &ContractRef) -> Option<(String, &'a Interface)> {
        let env = self.env?;
        let address = c.address.as_deref().map(|a| a.trim_start_matches('\''));
        let name = if c.name.exact {
            c.name.text.clone()
        } else {
            names::find(&c.name.text, &env.names(address))?
        };
        let interface = env.interface(address, &name)?;
        let id = match address {
            Some(a) => format!("{a}.{name}"),
            None => name,
        };
        Some((id, interface))
    }
    // The typed methods of a trait alias of this contract.
    fn methods(&mut self, alias: &str) -> Option<Rc<Methods>> {
        if let Some(known) = self.traits.get(alias) {
            return known.clone();
        }
        let methods = match self.globals.get(alias)? {
            Global::Trait(methods) => {
                let mut out = Methods::new();
                for (n, params, result) in methods.iter() {
                    let params = params.iter().map(|(n, t)| (shown(n), self.ty(t))).collect();
                    let result = self.ty(result);
                    out.insert(n.clarity(), Signature { params, result });
                }
                Some(Rc::new(out))
            }
            Global::Use(path) => match self.contract(&path.contract) {
                Some((id, interface)) if !interface.ready => {
                    self.missing.insert(id);
                    None
                }
                Some((_, interface)) => {
                    let traits = &interface.signatures.traits;
                    let name = if path.name.exact {
                        Some(path.name.text.clone())
                    } else {
                        names::find(&path.name.text, traits.keys())
                    };
                    name.and_then(|name| traits.get(&name))
                        .map(|m| Rc::new(m.clone()))
                }
                None => None,
            },
            Global::NativeTrait(methods) => methods.clone(),
            _ => None,
        };
        self.traits.insert(alias.to_owned(), methods.clone());
        methods
    }

    // ---- Primitives ----

    fn native(
        &mut self,
        e: &Expr,
        label: &str,
        name: &str,
        args: &[Expr],
        found: &[Ty],
        scope: &Scope,
    ) -> Ty {
        self.native_on(e, label, name, None, args, found, scope)
    }
    // A Clarity function on evaluated arguments. With a `receiver`, it is the first
    // argument and `args` holds the following ones.
    #[allow(clippy::too_many_arguments)]
    fn native_on(
        &mut self,
        e: &Expr,
        label: &str,
        name: &str,
        receiver: Option<&Expr>,
        args: &[Expr],
        found: &[Ty],
        scope: &Scope,
    ) -> Ty {
        let places: Vec<&Expr> = receiver.into_iter().chain(args.iter()).collect();
        // `stx.transfer(…)`, `stx.burn(…)`, `clarity::`stx-transfer?`(…)`: the primitives that
        // write and take only evaluated arguments.
        let target = places.first().map_or(String::new(), |p| self.written(p));
        if let Some(what) = writing(name, &target) {
            self.effect(e, Effect::Writes(what, Reason::Write));
        }
        self.native_at(e, label, name, &places, receiver.is_some(), found, scope)
    }
    // The same on the expressions the arguments come from, the receiver first when the
    // function is written as a method.
    #[allow(clippy::too_many_arguments)]
    fn native_at(
        &mut self,
        e: &Expr,
        label: &str,
        name: &str,
        places: &[&Expr],
        method: bool,
        found: &[Ty],
        scope: &Scope,
    ) -> Ty {
        let count = places.len();
        let arity = |c: &mut Self, min: usize, max: usize| {
            if (min..=max).contains(&count) {
                return true;
            }
            let wanted = if min == max {
                plural(min)
            } else if max == usize::MAX {
                format!("at least {}", plural(min))
            } else {
                format!("{min} or {}", plural(max))
            };
            c.coded(e, ARITY, format!("{label} expects {wanted}, found {count}"));
            false
        };
        let not_sequence = |c: &mut Self, at: &Expr, ty: &Ty| {
            c.error(
                at,
                format!("{label} applies to a list, a buffer or a string, found {ty}"),
            )
        };
        match name {
            "+" | "-" | "*" | "/" | "bit-and" | "bit-or" | "bit-xor" => {
                if !arity(self, 1, usize::MAX) {
                    return Ty::Unknown;
                }
                self.integers(label, places, found)
            }
            "mod" | "pow" | "xor" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                self.integers(label, places, found)
            }
            "bit-not" | "log2" | "sqrti" => {
                if !arity(self, 1, 1) {
                    return Ty::Unknown;
                }
                self.integers(label, places, found)
            }
            "bit-shift-left" | "bit-shift-right" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                self.expects(
                    places[1],
                    &format!("shift amount of {label}"),
                    &Ty::Uint,
                    &found[1],
                );
                self.integers(label, &places[..1], &found[..1])
            }
            "<" | ">" | "<=" | ">=" => {
                if !arity(self, 2, 2) {
                    return Ty::Bool;
                }
                self.comparison(label, [places[0], places[1]], [&found[0], &found[1]])
            }
            "is-eq" => {
                if !arity(self, 1, usize::MAX) {
                    return Ty::Bool;
                }
                let mut all = found[0].clone();
                for (at, ty) in places.iter().zip(found).skip(1) {
                    match join(&all, ty) {
                        Some(joined) => all = joined,
                        None if self.demand(at, &all) => break,
                        None => {
                            self.error(
                                at,
                                format!(
                                    "{label} compares values of different types: {all} \
                                     and {ty}"
                                ),
                            );
                            break;
                        }
                    }
                }
                Ty::Bool
            }
            "and" | "or" => {
                arity(self, 1, usize::MAX);
                for (at, ty) in places.iter().zip(found) {
                    self.boolean(at, ty, label);
                }
                Ty::Bool
            }
            "ok" | "err" | "some" | "print" => {
                if !arity(self, 1, 1) {
                    return Ty::Unknown;
                }
                let value = found[0].clone();
                match name {
                    "ok" => response(value, Ty::No),
                    "err" => response(Ty::No, value),
                    "some" => optional(value),
                    _ => value,
                }
            }
            "list" if !method => self.list(places, found),
            "begin" => found.last().cloned().unwrap_or(Ty::Unknown),
            "default-to" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                let inner = match found[1].shape().0 {
                    Ty::Optional(inner) => found[1].part((**inner).clone()),
                    other if definite(other) => {
                        self.error(
                            places[1],
                            format!(
                                "{label} expects an optional value (T?) as second argument, \
                                 found {}",
                                found[1]
                            ),
                        );
                        return Ty::Unknown;
                    }
                    _ => return Ty::Unknown,
                };
                match join(&found[0], &inner) {
                    Some(ty) => ty,
                    None if self.demand(places[0], &inner) => Ty::Unknown,
                    None => {
                        self.error(
                            places[0],
                            format!(
                                "{label}: the default value is of type {}, the optional \
                                 value of type {inner}",
                                found[0]
                            ),
                        );
                        Ty::Unknown
                    }
                }
            }
            "is-some" | "is-none" => {
                if arity(self, 1, 1)
                    && definite(&found[0])
                    && !matches!(found[0].shape().0, Ty::Optional(_))
                {
                    let hint = match found[0].shape().0 {
                        Ty::Response(..) => "; for a Result: `.is_ok()` or `.is_err()`",
                        _ => "",
                    };
                    self.error(
                        places[0],
                        format!(
                            "{label} applies to an optional value (T?), found {}{hint}",
                            found[0]
                        ),
                    );
                }
                Ty::Bool
            }
            "is-ok" | "is-err" => {
                if arity(self, 1, 1)
                    && definite(&found[0])
                    && !matches!(found[0].shape().0, Ty::Response(..))
                {
                    let hint = match found[0].shape().0 {
                        Ty::Optional(_) => "; for an optional value: `.is_some()` or `.is_none()`",
                        _ => "",
                    };
                    self.error(
                        places[0],
                        format!("{label} applies to a Result, found {}{hint}", found[0]),
                    );
                }
                Ty::Bool
            }
            "len" => {
                if arity(self, 1, 1) && definite(&found[0]) && sequence(&found[0]).is_none() {
                    not_sequence(self, places[0], &found[0]);
                }
                Ty::Uint
            }
            "concat" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                let (Some(a), Some(b)) = (sequence(&found[0]), sequence(&found[1])) else {
                    for i in 0..2 {
                        if definite(&found[i]) && sequence(&found[i]).is_none() {
                            not_sequence(self, places[i], &found[i]);
                        }
                    }
                    return Ty::Unknown;
                };
                let item = if a.0 == b.0 { join(&a.1, &b.1) } else { None };
                let Some(item) = item else {
                    let message = format!(
                        "{label} joins two sequences of the same type: {} on one side, {} here",
                        found[0], found[1]
                    );
                    self.unjoined(places[1], &found[0], &found[1], message);
                    return Ty::Unknown;
                };
                let built = rebuild(a.0, item, a.2.saturating_add(b.2));
                if found[0].shape().1 || found[1].shape().1 {
                    Ty::sub(built)
                } else {
                    built
                }
            }
            "append" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                let (item, len) = match found[0].shape().0 {
                    Ty::List(item, len) => ((**item).clone(), *len),
                    other if definite(other) => {
                        let hint = match other {
                            Ty::Buff(_) | Ty::Ascii(_) | Ty::Utf8(_) => {
                                "; for a buffer or a string: `.concat(…)`"
                            }
                            _ => "",
                        };
                        self.error(
                            places[0],
                            format!("{label} applies to a list, found {}{hint}", found[0]),
                        );
                        return Ty::Unknown;
                    }
                    _ => return Ty::Unknown,
                };
                let Some(item) = join(&item, &found[1]) else {
                    if self.demand(places[1], &item) {
                        return Ty::Unknown;
                    }
                    let hint = self.hint(&item, &found[1], Some(places[1]));
                    let message = format!(
                        "{label}: the list holds elements of type {item}, the appended element \
                         is of type {}{hint}",
                        found[1]
                    );
                    self.unjoined(places[1], &item, &found[1], message);
                    return Ty::Unknown;
                };
                found[0].part(types::list(item, len.saturating_add(1)))
            }
            "element-at" | "element-at?" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                self.expects(
                    places[1],
                    &format!("index of {label}"),
                    &Ty::Uint,
                    &found[1],
                );
                match sequence(&found[0]) {
                    Some((_, item, _)) => optional(found[0].part(item)),
                    None => {
                        if definite(&found[0]) {
                            not_sequence(self, places[0], &found[0]);
                        }
                        Ty::Unknown
                    }
                }
            }
            "index-of" | "index-of?" => {
                if !arity(self, 2, 2) {
                    return optional(Ty::Uint);
                }
                match sequence(&found[0]) {
                    Some((Seq::List, Ty::No, _)) if !found[0].shape().1 => self.error(
                        places[0],
                        format!(
                            "{label} on a list that is always empty: the type of its elements is \
                             undetermined"
                        ),
                    ),
                    Some((kind, item, _)) => {
                        // A string or a buffer is searched for one of its items, of length 1.
                        let refused = match kind {
                            Seq::List => join(&item, &found[1]).is_none(),
                            _ => !admits(&item, &found[1]),
                        };
                        if refused && !self.demand(places[1], &item) {
                            self.error(
                                places[1],
                                format!(
                                    "{label} searches for an element of type {item}, found {}",
                                    found[1]
                                ),
                            );
                        }
                    }
                    None if definite(&found[0]) => not_sequence(self, places[0], &found[0]),
                    None => {}
                }
                optional(Ty::Uint)
            }
            "slice?" => {
                if !arity(self, 3, 3) {
                    return Ty::Unknown;
                }
                self.expects(
                    places[1],
                    &format!("bound of {label}"),
                    &Ty::Uint,
                    &found[1],
                );
                self.expects(
                    places[2],
                    &format!("bound of {label}"),
                    &Ty::Uint,
                    &found[2],
                );
                match sequence(&found[0]) {
                    Some(_) => optional(found[0].clone()),
                    None => {
                        if definite(&found[0]) {
                            not_sequence(self, places[0], &found[0]);
                        }
                        Ty::Unknown
                    }
                }
            }
            "replace-at?" => {
                if !arity(self, 3, 3) {
                    return Ty::Unknown;
                }
                self.expects(
                    places[1],
                    &format!("index of {label}"),
                    &Ty::Uint,
                    &found[1],
                );
                match sequence(&found[0]) {
                    Some((kind, item, _)) => {
                        // An element of a buffer or a string is one byte or one character:
                        // Clarity 7 refuses one of length 0, which its type admits (stacks-core
                        // 4.1, `check_special_replace_at`). An empty list is an element.
                        let empty =
                            matches!(found[2].shape().0, Ty::Buff(0) | Ty::Ascii(0) | Ty::Utf8(0));
                        if kind != Seq::List && empty {
                            self.coded(
                                places[2],
                                EMPTY_ELEMENT,
                                format!(
                                    "{label} replaces one element with another of length 1, \
                                     found {}, which is empty: Clarity refuses an empty element",
                                    found[2]
                                ),
                            );
                        } else if !self.admitted(places[2], &item, &found[2]) {
                            self.error(
                                places[2],
                                format!(
                                    "{label} replaces an element of type {item}, found {}",
                                    found[2]
                                ),
                            );
                        }
                        optional(found[0].clone())
                    }
                    None => {
                        if definite(&found[0]) {
                            not_sequence(self, places[0], &found[0]);
                        }
                        Ty::Unknown
                    }
                }
            }
            "merge" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                let mut fields: Vec<Field> = vec![];
                let mut loose = false;
                for (at, ty) in places.iter().zip(found) {
                    match ty.shape() {
                        (Ty::Tuple(more), bounded) => {
                            loose |= bounded;
                            for f in more.iter() {
                                fields.retain(|known| known.name != f.name);
                                fields.push(f.clone());
                            }
                        }
                        (other, _) if definite(other) => {
                            self.error(at, format!("{label} merges two tuples, found {ty}"));
                            return Ty::Unknown;
                        }
                        _ => return Ty::Unknown,
                    }
                }
                let merged = types::tuple(fields);
                if loose {
                    Ty::sub(merged)
                } else {
                    merged
                }
            }
            // `(optional (buff N))`, N the largest encoding of a value of the argument's type.
            "to-consensus-buff?" => {
                let loose_bound = Ty::sub(optional(Ty::Buff(types::MAX_ENCODING as u32)));
                if !arity(self, 1, 1) {
                    return loose_bound;
                }
                let mut loose = false;
                match types::max_serialized_size(&found[0], &mut loose) {
                    Ok(n) if n <= types::MAX_ENCODING => {
                        let encoded = optional(Ty::Buff(n as u32));
                        if loose {
                            Ty::sub(encoded)
                        } else {
                            encoded
                        }
                    }
                    // A smaller real type may fit; otherwise Clarinet refuses the program
                    // ("created a type which was greater than maximum allowed value size").
                    Ok(_) if loose => loose_bound,
                    Ok(_) => Ty::Unknown,
                    Err(types::Unsized::Undetermined) if !loose => {
                        self.error(
                            places[0],
                            format!(
                                "{label} on a value of type {}: Clarity cannot size the \
                                 encoding of an empty list `[]` whose element type is \
                                 undetermined (`_`)",
                                found[0]
                            ),
                        );
                        Ty::Unknown
                    }
                    Err(_) => loose_bound,
                }
            }
            "to-ascii?" => {
                if !arity(self, 1, 1) {
                    return Ty::Unknown;
                }
                let (shape, loose) = found[0].shape();
                let len = match shape {
                    Ty::Int | Ty::Uint => 40,
                    Ty::Bool => 5,
                    Ty::Principal | Ty::Contract(_) => 170,
                    Ty::Buff(n) => n.saturating_mul(2).saturating_add(2),
                    Ty::Utf8(n) => *n,
                    other if definite(other) && !matches!(other, Ty::Trait(_)) => {
                        self.error(
                            places[0],
                            format!(
                                "{label} converts an int, a uint, a bool, a principal, a \
                                 buffer or a Utf8 string, found {}",
                                found[0]
                            ),
                        );
                        return Ty::Unknown;
                    }
                    _ => return Ty::sub(response(Ty::Ascii(1_048_576), Ty::Uint)),
                };
                let built = response(Ty::Ascii(len), Ty::Uint);
                if loose {
                    Ty::sub(built)
                } else {
                    built
                }
            }
            "unwrap-panic" => {
                if !arity(self, 1, 1) {
                    return Ty::Unknown;
                }
                self.opened(e, places[0], &found[0], "unwrap-panic", false)
                    .0
            }
            "try!" => {
                if !arity(self, 1, 1) {
                    return Ty::Unknown;
                }
                let (value, thrown, how) = self.opened(e, places[0], &found[0], "?", true);
                if let Some(thrown) = thrown {
                    self.leave(e, thrown, how, scope);
                }
                value
            }
            "unwrap!" => {
                if !arity(self, 2, 2) {
                    return Ty::Unknown;
                }
                let value = self.opened(e, places[0], &found[0], "unwrap!", false).0;
                self.leave(places[1], found[1].clone(), Leave::Value, scope);
                value
            }
            "unwrap-err!" | "unwrap-err-panic" => {
                if name == "unwrap-err!" {
                    if !arity(self, 2, 2) {
                        return Ty::Unknown;
                    }
                    self.leave(places[1], found[1].clone(), Leave::Value, scope);
                } else if !arity(self, 1, 1) {
                    return Ty::Unknown;
                }
                match found[0].shape() {
                    (Ty::Response(_, err), loose) => {
                        if matches!(**err, Ty::No) && !loose {
                            self.error(
                                places[0],
                                format!(
                                    "{label} on a response that is always `ok(…)`, of type {}: \
                                     the type of its error is undetermined",
                                    found[0]
                                ),
                            );
                            return Ty::Unknown;
                        }
                        found[0].part((**err).clone())
                    }
                    (other, _) if definite(other) => {
                        self.error(
                            places[0],
                            format!("{label} expects a Result, found {}", found[0]),
                        );
                        Ty::Unknown
                    }
                    _ => Ty::Unknown,
                }
            }
            "principal-construct?" => {
                if arity(self, 2, 3) {
                    let wanted = [Ty::Buff(1), Ty::Buff(20), Ty::Ascii(40)];
                    for ((at, ty), wanted) in places.iter().zip(found).zip(&wanted) {
                        self.expects(at, &format!("argument of {label}"), wanted, ty);
                    }
                }
                let failure = types::tuple(vec![
                    // Clarity names this field `error_code`, which Lucid writes between
                    // backticks (`error_code` would publish `error-code`).
                    Field {
                        name: "error_code".to_owned(),
                        shown: "`error_code`".to_owned(),
                        ty: Ty::Uint,
                    },
                    types::field("value", optional(Ty::Principal)),
                ]);
                response(Ty::Principal, failure)
            }
            _ => {
                let Some((Some(params), result)) = self.registry.get(name).cloned() else {
                    return Ty::Unknown;
                };
                if !arity(self, params.len(), params.len()) {
                    return result;
                }
                for ((at, ty), accepted) in places.iter().zip(found).zip(&params) {
                    if accepted.iter().any(|wanted| admits(wanted, ty))
                        || accepted.iter().any(|wanted| self.demand(at, wanted))
                    {
                        continue;
                    }
                    let wanted: Vec<String> = accepted.iter().map(Ty::to_string).collect();
                    let hint = match accepted.as_slice() {
                        [one] => self.hint(one, ty, Some(at)),
                        _ => String::new(),
                    };
                    self.error(
                        at,
                        format!(
                            "argument of {label}: expected {}, found {ty}{hint}",
                            wanted.join(" or ")
                        ),
                    );
                }
                result
            }
        }
    }

    // ---- Asset scopes ----

    // `as contract with … { … }` and `restrict assets of owner with … { … }` give a
    // `Result<T, uint>`, `T` being the value of the body, a response included.
    fn assets(&mut self, scoped: &'a AssetScope, scope: &Scope) -> Ty {
        if let Some(owner) = &scoped.owner {
            let found = self.expr(owner, scope);
            self.expects(
                owner,
                "owner of `restrict assets of`",
                &Ty::Principal,
                &found,
            );
        }
        for a in &scoped.allowances {
            let given = a.args.as_deref().unwrap_or(&[]);
            let found = self.exprs(given, scope);
            // The lowering refuses any other spelling, and says how to write it.
            let key = a.name.text.as_str();
            // `ft(token, amount)` and `nft(token, ids)` name a token of this contract.
            let own = matches!(
                given.first().map(|g| &g.kind),
                Some(ExprKind::Name(n)) if matches!(
                    self.global(n, scope),
                    Some((_, Global::Ft | Global::Nft(_) | Global::NativeNft(_)))
                )
            );
            let wanted: &[(&str, Ty)] = match (key, given.len(), own) {
                ("stx" | "stacking" | "staking", 1, _) => &[("amount", Ty::Uint)],
                ("ft", 2, true) => &[("token", Ty::Unknown), ("amount", Ty::Uint)],
                ("ft", 3, false) => &[
                    ("contract", Ty::Principal),
                    ("name", Ty::Ascii(128)),
                    ("amount", Ty::Uint),
                ],
                ("nft", 3, false) => &[
                    ("contract", Ty::Principal),
                    ("name", Ty::Ascii(128)),
                    ("ids", Ty::Unknown),
                ],
                ("nft", 2, true) => &[("token", Ty::Unknown), ("ids", Ty::Unknown)],
                _ => continue,
            };
            for ((name, wanted), (arg, ty)) in wanted.iter().zip(given.iter().zip(&found)) {
                self.expects(
                    arg,
                    &format!("argument `{name}` of allocation `{}`", a.name),
                    wanted,
                    ty,
                );
            }
            let ids = match (key, found.last()) {
                ("nft", Some(ids)) => ids,
                _ => continue,
            };
            // A token of this contract, named once or by `contract.self` and its name: the
            // type of its identifiers is known (lint.rs, `allocation-id-type`).
            let token = match (given, own) {
                ([token, _], true) => match &token.kind {
                    ExprKind::Name(n) => self.global(n, scope).map(|(key, _)| (key, shown(n))),
                    _ => None,
                },
                ([contract, name, _], false) => match (&contract.kind, &name.kind) {
                    (ExprKind::Member(root, member), ExprKind::Literal(text))
                        if matches!(&root.kind, ExprKind::Namespace(r) if r == "contract")
                            && member.text == "self" =>
                    {
                        text.strip_prefix('"')
                            .and_then(|t| t.strip_suffix('"'))
                            .map(|name| (name.to_owned(), name.to_owned()))
                    }
                    _ => None,
                },
                _ => None,
            };
            let declared = token.and_then(|(key, written)| match self.globals.get(&key) {
                Some(Global::Nft(t)) => Some((written, self.ty(t))),
                Some(Global::NativeNft(t)) => Some((written, t.clone())),
                _ => None,
            });
            if let (Some(declared), Some(last)) = (declared, given.last()) {
                self.out
                    .token_ids
                    .insert(last as *const Expr as usize, declared);
            }
            if definite(ids) && !matches!(ids.shape().0, Ty::List(..)) {
                self.error(
                    given.last().unwrap(),
                    format!(
                        "argument `ids` of allocation `{}`: expected a list of \
                         identifiers, found {ids}; for a single token: `[id]`",
                        a.name
                    ),
                );
            }
        }
        // A body that ends with a response gives it inside the result of the block, `ok(r)`
        // when the allowances held (v0.18, step 18c): `Result<Result<T, E>, uint>`. A `return`
        // at its end is refused by the lowering.
        let value = self.block(&scoped.body, scope);
        response(value, Ty::Uint)
    }

    // ---- Outcome ----

    fn finish(mut self, module: &Module) -> Typed {
        let mut functions = vec![];
        let mut variables = vec![];
        let mut maps = vec![];
        let mut fungible = vec![];
        let mut non_fungible = vec![];
        let mut signatures = Signatures::default();
        let mut declared = BTreeMap::new();
        let mut values = BTreeMap::new();
        let mut returns = BTreeMap::new();
        let mut written = BTreeMap::new();
        let keys: Vec<String> = self.globals.keys().cloned().collect();
        for key in keys {
            let args = |params: &[(String, Ty)]| -> Vec<Value> {
                params
                    .iter()
                    .map(|(n, t)| json!({ "name": n, "type": types::interface(t) }))
                    .collect()
            };
            let global = self.globals[&key].clone();
            let shown = |params: &[(String, Ty)], result: &dyn std::fmt::Display| {
                let params: Vec<String> = params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
                format!("({}): {result}", params.join(", "))
            };
            let value = match &global {
                Global::Const(..) => Some(self.constant(&key)),
                Global::State(t) => Some(self.ty(t)),
                Global::NativeState(t) => Some(t.clone()),
                Global::Fn(..) => Some(self.function(&key)),
                Global::NativeFn(signature, _) => Some(signature.result.clone()),
                _ => None,
            };
            if let Some(value) = value {
                values.insert(key.clone(), value);
            }
            let ty = match &global {
                Global::Const(..) => Some(self.constant(&key).to_string()),
                Global::State(t) => Some(self.ty(t).to_string()),
                Global::NativeState(t) => Some(t.to_string()),
                Global::Map(k, v) => Some(format!("Map<{}, {}>", self.ty(k), self.ty(v))),
                Global::NativeMap(k, v) => Some(format!("Map<{k}, {v}>")),
                Global::Ft => Some("Fungible".to_owned()),
                Global::Nft(t) => Some(format!("NonFungible<{}>", self.ty(t))),
                Global::NativeNft(t) => Some(format!("NonFungible<{t}>")),
                Global::Fn(_, _, params, ret, _) => {
                    let params: Vec<(String, Ty)> = params
                        .iter()
                        .map(|(n, t)| (n.text.clone(), self.ty(t)))
                        .collect();
                    returns.insert(key.clone(), self.ty(ret));
                    written.insert(key.clone(), shown(&params, &self.shown(ret)));
                    Some(shown(&params, &self.function(&key)))
                }
                Global::NativeFn(signature, _) => Some(shown(&signature.params, &signature.result)),
                _ => None,
            };
            if let Some(ty) = ty {
                declared.insert(key.clone(), ty);
            }
            match &global {
                Global::Const(..) => {
                    let ty = self.constant(&key);
                    if let Ty::Contract(Some(text)) = &ty {
                        if let Some(contract) = self.literals.get(text) {
                            self.out.contracts.insert(key.clone(), contract.clone());
                        }
                    }
                    variables.push(
                        json!({ "name": key, "access": "constant", "type": types::interface(&ty) }),
                    );
                }
                Global::State(t) => variables.push(json!({
                    "name": key, "access": "variable", "type": types::interface(&self.ty(t))
                })),
                Global::NativeState(t) => variables.push(
                    json!({ "name": key, "access": "variable", "type": types::interface(t) }),
                ),
                Global::NativeValue => variables.push(json!({
                    "name": key, "access": "constant", "type": types::interface(&Ty::Unknown)
                })),
                Global::Map(k, v) => maps.push(json!({
                    "name": key,
                    "key": types::interface(&self.ty(k)),
                    "value": types::interface(&self.ty(v))
                })),
                Global::NativeMap(k, v) => maps.push(json!({
                    "name": key, "key": types::interface(k), "value": types::interface(v)
                })),
                Global::Ft => fungible.push(json!({ "name": key })),
                Global::Nft(t) => {
                    non_fungible.push(json!({ "name": key, "type": types::interface(&self.ty(t)) }))
                }
                Global::NativeNft(t) => {
                    non_fungible.push(json!({ "name": key, "type": types::interface(t) }))
                }
                Global::Fn(vis, _, params, ..) => {
                    let access = match *vis {
                        "public" => "public",
                        "readonly" => "read_only",
                        _ => "private",
                    };
                    let params: Vec<(String, Ty)> = params
                        .iter()
                        .map(|(n, t)| (n.clarity(), self.ty(t)))
                        .collect();
                    let result = self.function(&key);
                    functions.push(json!({
                        "name": key, "access": access, "args": args(&params),
                        "outputs": { "type": types::interface(&result) }
                    }));
                    if access != "private" {
                        signatures
                            .functions
                            .insert(key.clone(), Signature { params, result });
                    }
                }
                Global::NativeFn(signature, access) => {
                    // The parameters as the Clarity of the block names them (v0.17, step 17e):
                    // the signature holds their Lucid writing (`clarity_function`).
                    let published: Vec<(String, Ty)> = (signature.params.iter())
                        .map(|(n, t)| {
                            let raw = n.strip_prefix('`').and_then(|n| n.strip_suffix('`'));
                            (
                                raw.map_or_else(|| names::publish(n), str::to_owned),
                                t.clone(),
                            )
                        })
                        .collect();
                    functions.push(json!({
                        "name": key, "access": access, "args": args(&published),
                        "outputs": { "type": types::interface(&signature.result) }
                    }));
                    if *access != "private" {
                        signatures.functions.insert(key.clone(), signature.clone());
                    }
                }
                Global::Trait(_) | Global::NativeTrait(_) => {
                    if let Some(methods) = self.methods(&key) {
                        signatures.traits.insert(key.clone(), (*methods).clone());
                    }
                }
                Global::Use(_) => {}
            }
        }
        // The properties and the invariants of a test file (v0.20), as their Clarity names: the
        // error type of a property, which its failures give, is known after the lowering
        // (analysis.rs, `tested`).
        for d in &module.decls {
            match &d.kind {
                DeclKind::Property(n, params, _) => {
                    let args: Vec<Value> = (params.iter())
                        .map(|(p, t)| json!({ "name": p.clarity(), "type": types::interface(&self.ty(t)) }))
                        .collect();
                    functions.push(json!({
                        "name": format!("test-{}", n.clarity()), "access": "private",
                        "args": args, "outputs": { "type": Value::Null }
                    }));
                }
                DeclKind::Invariant(n, _) => functions.push(json!({
                    "name": format!("invariant-{}", n.clarity()), "access": "read_only",
                    "args": [], "outputs": { "type": "bool" }
                })),
                _ => {}
            }
        }
        let mut out = self.out;
        out.errors.sort_by_key(|d| (d.at, d.end));
        out.signatures = signatures;
        out.declared = declared;
        out.values = values;
        out.returns = returns;
        out.written = written;
        out.missing = self.missing.into_iter().collect();
        out.interface = json!({
            "contract": names::label(&module.name.text),
            "functions": functions,
            "variables": variables,
            "maps": maps,
            "fungible_tokens": fungible,
            "non_fungible_tokens": non_fungible,
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;

    fn module(body: &str) -> (String, Module) {
        let src = crate::ast::example(body);
        let module = Parser::parse(&src).unwrap_or_else(|e| panic!("{body} : {e}"));
        (src, module)
    }
    // The types of functions and constants, by Clarity name, as Lucid writes them.
    fn inferred_with(body: &str, env: Option<&Externals>, names: &[&str]) -> Vec<String> {
        let (_, module) = module(body);
        let mut c = Checker::new(env);
        c.run(&module);
        assert!(
            c.out.errors.is_empty(),
            "{body} : {}",
            c.out.errors[0].message
        );
        names
            .iter()
            .map(|n| match c.globals.get(*n) {
                Some(Global::Const(..)) => c.constant(n).to_string(),
                Some(_) => c.function(n).to_string(),
                None => panic!("{n} is not declared"),
            })
            .collect()
    }
    fn inferred(body: &str, names: &[&str]) -> Vec<String> {
        inferred_with(body, None, names)
    }
    // The type of one expression, written as the body of a function without parameters.
    fn ty(expr: &str) -> String {
        ty_in("", expr)
    }
    fn ty_in(declarations: &str, expr: &str) -> String {
        let body = format!("{declarations} private fn probe(): Buff<1> {{ return {expr}; }}");
        let (_, module) = module(&body);
        let mut c = Checker::new(None);
        c.run(&module);
        // The declared result is wrong on purpose: the only error allowed is about it.
        let other: Vec<&str> = c
            .out
            .errors
            .iter()
            .filter(|d| !d.message.starts_with("return type: `probe`"))
            .map(|d| d.message.as_str())
            .collect();
        assert!(other.is_empty(), "{expr} : {other:?}");
        let Some(Global::Fn(.., block)) = c.globals.get("probe") else {
            unreachable!()
        };
        c.out.of(&block.tail).to_string()
    }
    // Every diagnostic: the underlined text and the message.
    fn diagnostics_with(body: &str, env: Option<&Externals>) -> Vec<(String, String)> {
        let (src, module) = module(body);
        check(&module, env)
            .errors
            .into_iter()
            .map(|d| (src[d.at..d.end].to_owned(), d.message))
            .collect()
    }
    fn diagnostics(body: &str) -> Vec<(String, String)> {
        diagnostics_with(body, None)
    }
    // Exactly one diagnostic, on `underlined`, whose message contains `message`.
    fn refused(cases: &[(&str, &str, &str)]) {
        for (body, underlined, message) in cases {
            let found = diagnostics(body);
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, *underlined, "{body} : {}", found[0].1);
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
    }
    fn accepted(bodies: &[&str]) {
        for body in bodies {
            let found = diagnostics(body);
            assert!(found.is_empty(), "{body} : {found:?}");
        }
    }

    #[test]
    fn literals_have_the_type_clarity_gives_them() {
        for (expr, expected) in [
            ("1", "int"),
            ("-1", "int"),
            ("1u", "uint"),
            ("1_000u", "uint"),
            ("true", "bool"),
            ("none", "_?"),
            ("\"abc\"", "Ascii<3>"),
            ("\"\"", "Ascii<0>"),
            ("\"a\\\"b\\\\c\\n\"", "Ascii<6>"),
            ("u\"abc\"", "Utf8<3>"),
            ("u\"a\\u{1F600}\"", "Utf8<2>"),
            ("0x", "Buff<0>"),
            ("0x00ff", "Buff<2>"),
            ("'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE", "principal"),
            (".token", "principal"),
            (
                "'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.token",
                "principal",
            ),
            ("[]", "List<_, 0>"),
            ("[1u, 2u]", "List<uint, 2>"),
            ("[none, some(1u)]", "List<uint?, 2>"),
            ("[0x01, 0x010203]", "List<Buff<3>, 2>"),
            ("[[1u], [], [1u, 2u]]", "List<List<uint, 2>, 3>"),
            ("[ok(1u), err(false)]", "List<Result<uint, bool>, 2>"),
            ("[.a, .b]", "List<principal, 2>"),
            ("[.a, tx.sender]", "List<principal, 2>"),
            ("{ a: 1u, b: none }", "{ a: uint, b: _? }"),
            (
                "{ last_seen: 1u, `Raw_Name`: 2 }",
                "{ `Raw_Name`: int, last_seen: uint }",
            ),
            ("some(1u)", "uint?"),
            ("some(none)", "_??"),
            ("ok(true)", "Result<bool, _>"),
            ("err(1u)", "Result<_, uint>"),
            ("print(ok(1u))", "Result<uint, _>"),
        ] {
            assert_eq!(ty(expr), expected, "{expr}");
        }
        // A string Clarity may refuse is left to it.
        assert_eq!(ty("\"caf\\x41\""), "…");
    }
    // The literals inferred `uint`, as the source writes them, in the order of the source.
    fn inferred_uints(body: &str) -> Vec<String> {
        let (src, module) = module(body);
        let typed = check(&module, None);
        assert!(
            typed.errors.is_empty(),
            "{body} : {}",
            typed.errors[0].message
        );
        fn walk<'m>(e: &'m Expr, out: &mut Vec<&'m Expr>) {
            use ExprKind::*;
            match &e.kind {
                Literal(_) => out.push(e),
                Member(x, _) | Unary(_, x) | Try(x) | Force(x) => walk(x, out),
                Index(x, y) | Binary(_, x, y) | Unwrap(x, y) => {
                    walk(x, out);
                    walk(y, out);
                }
                Call(target, args) => {
                    walk(target, out);
                    args.iter().for_each(|x| walk(x, out));
                }
                List(items) => items.iter().for_each(|x| walk(x, out)),
                Tuple(fields) => fields.iter().for_each(|(_, x)| walk(x, out)),
                Spread(base, fields, last) => {
                    for x in spread_parts(base, fields, *last) {
                        walk(x, out);
                    }
                }
                Branch(test, then, other) => {
                    walk(test, out);
                    block(then, out);
                    block(other, out);
                }
                Match(subject, arms, _) => {
                    walk(subject, out);
                    match arms.as_ref() {
                        MatchArms::Optional { some, none } => {
                            block(&some.body, out);
                            block(none, out);
                        }
                        MatchArms::Response { ok, err } => {
                            block(&ok.body, out);
                            block(&err.body, out);
                        }
                    }
                }
                Assets(scope) => {
                    for a in &scope.allowances {
                        a.args.iter().flatten().for_each(|x| walk(x, out));
                    }
                    block(&scope.body, out);
                }
                _ => {}
            }
        }
        fn conditional<'m>(cond: &'m Cond, out: &mut Vec<&'m Expr>) {
            match &cond.test {
                Test::Bool(e) | Test::Let { subject: e, .. } => walk(e, out),
            }
            block(&cond.then, out);
            match &cond.otherwise {
                None => {}
                Some(Else::Block(b)) => block(b, out),
                Some(Else::If(next)) => conditional(next, out),
            }
        }
        fn block<'m>(b: &'m Block, out: &mut Vec<&'m Expr>) {
            for s in &b.stmts {
                match s {
                    Stmt::Let(_, _, _, e) | Stmt::Eval(e) | Stmt::Check(_, _, e) => walk(e, out),
                    Stmt::Store(_, place, _, e) => {
                        walk(place, out);
                        walk(e, out);
                    }
                    Stmt::Require(_, a, b) => {
                        walk(a, out);
                        walk(b, out);
                    }
                    Stmt::If(cond) => conditional(cond, out),
                }
            }
            walk(&b.tail, out);
        }
        let mut literals = vec![];
        for d in &module.decls {
            match &d.kind {
                DeclKind::Const(_, _, e) | DeclKind::State(_, _, e) | DeclKind::Ft(_, Some(e)) => {
                    walk(e, &mut literals)
                }
                DeclKind::Fn(.., body) => block(body, &mut literals),
                _ => {}
            }
        }
        literals
            .into_iter()
            .filter(|e| typed.uint(e))
            .map(|e| src[e.at..e.end].to_owned())
            .collect()
    }
    #[test]
    fn parameters_of_fold_written_in_the_order_of_a_reduce_are_one_error() {
        refused(&[(
            "private fn tally(acc: uint, flag: bool): uint { return if flag { acc + 1 } else { acc }; } \
             readonly fn f(flags: List<bool, 3>): uint { return flags.fold(tally, 0); }",
            "tally",
            "`.fold(f, initial)` calls `tally` with the element then the accumulator, but its \
             parameters are in the reverse order: the element, of type bool, would go into `acc`, of \
             type uint, and the accumulator into `flag`. Clarity passes the element first, unlike \
             reduce: declare `fn tally(flag: bool, acc: uint)`",
        )]);
        // The checker records the calls whose reverse order would be typed too (lint.rs).
        let (src, module) = module(
            "private fn sub(acc: uint, n: uint): uint { return acc - n; } \
             private fn weigh(acc: Buff<1>, total: uint): uint { return total; } \
             readonly fn f(xs: List<uint, 3>, b: Buff<2>): uint { return xs.fold(sub, 100) + b.fold(weigh, 0) + xs.fold(clarity::`-`, 1); }",
        );
        let typed = check(&module, None);
        assert!(typed.errors.is_empty(), "{}", typed.errors[0].message);
        let mut found = vec![];
        fn walk<'m>(e: &'m Expr, out: &mut Vec<&'m Expr>) {
            if let ExprKind::Call(target, args) = &e.kind {
                out.extend(args.first());
                walk(target, out);
                args.iter().for_each(|x| walk(x, out));
            }
            if let ExprKind::Binary(_, x, y) | ExprKind::Index(x, y) = &e.kind {
                walk(x, out);
                walk(y, out);
            }
            if let ExprKind::Member(x, _) = &e.kind {
                walk(x, out);
            }
        }
        if let DeclKind::Fn(.., body) = &module.decls[2].kind {
            walk(&body.tail, &mut found);
        }
        let orders: Vec<String> = found
            .iter()
            .filter_map(|f| typed.fold_order(f).map(|o| (f, o)))
            .map(|(f, o)| match o {
                FoldOrder::Reversible { function, .. } => {
                    format!("{function} {}", &src[f.at..f.end])
                }
                FoldOrder::Native(name, item) => format!("native {name} {item}"),
            })
            .collect();
        assert_eq!(orders, ["sub sub", "native - uint"]);
    }
    #[test]
    fn a_spread_has_the_type_merge_gives_it() {
        let d = "const E = { amount: 1u, memo: \"ab\" };";
        for (expr, expected) in [
            ("{ ...E, amount: 0 }", "{ amount: uint, memo: Ascii<2> }"),
            ("{ ...E, amount: -1 }", "{ amount: int, memo: Ascii<2> }"),
            (
                "{ ...E, memo: \"abcd\" }",
                "{ amount: uint, memo: Ascii<4> }",
            ),
            (
                "{ ...E, extra: true, amount: 2u }",
                "{ amount: uint, extra: bool, memo: Ascii<2> }",
            ),
            (
                "{ ...{ ...E, extra: 1 }, extra: 2 }",
                "{ amount: uint, extra: int, memo: Ascii<2> }",
            ),
            (
                "{ ...clarity<{ amount: uint }> { { amount: u1 } }, memo: 0x01 }",
                "…{ amount: uint, memo: Buff<1> }",
            ),
            // The spread written last (v0.14): the fields of the base replace those written.
            ("{ amount: -1, ...E }", "{ amount: uint, memo: Ascii<2> }"),
            (
                "{ extra: true, memo: 0x01, ...E }",
                "{ amount: uint, extra: bool, memo: Ascii<2> }",
            ),
            (
                "{ amount: true, ...{ ...E, extra: 1 } }",
                "{ amount: uint, extra: int, memo: Ascii<2> }",
            ),
            (
                "{ memo: 0x01, ...clarity<{ amount: uint }> { { amount: u1 } } }",
                "…{ amount: uint, memo: Buff<1> }",
            ),
        ] {
            let found = ty_in(d, expr);
            match expected.strip_prefix('…') {
                // A base known by its bound only: the result is bounded too.
                Some(bound) => assert!(found.contains(bound), "{expr} : {found}"),
                None => assert_eq!(found, expected, "{expr}"),
            }
        }
        // A literal takes the type of the field it replaces; where the stored type wants it.
        assert_eq!(
            inferred_uints(
                "state s: { a: uint, b: uint } = { a: 0, b: 1 };
                 map m: Map<uint, { a: uint, c: uint }>;
                 public fn f(e: { a: uint, c: uint }): Result<bool, uint> {
                     s = { ...s, a: 5 };
                     m[2] = { ...e, c: 3 + 4 };
                     print({ ...e, a: 6, d: 7 });
                     s = { b: 8, ...{ a: 9 } };
                     print({ a: 10, ...e });
                     return ok(true);
                 }"
            ),
            ["0", "1", "5", "2", "3", "4", "6", "8", "9"]
        );
    }
    #[test]
    fn assignments_are_typed_against_what_they_store() {
        accepted(&[
            "map m: Map<uint, uint?>; public fn f(): Result<bool, uint> { m[1] = none; m[2] = some(3); return ok(true); }",
            "state n: int = 0; state u: uint = 0; public fn f(a: uint): Result<int, uint> { n -= 2; n *= -1; u += a; u %= 7; return ok(n); }",
            "clarity { (define-data-var raw uint u0) (define-map raw-map uint (tuple (a uint))) } \
             public fn f(): Result<bool, uint> { raw += 1; raw_map[1] = { a: 2 }; return ok(true); }",
            "state s: { a: uint } = { a: 0 }; private fn g(): bool { s = { ...s, a: 1 }; return true; } readonly fn r(): uint { return s.a; }",
        ]);
        refused(&[
            ("state flag: bool = false; public fn f(): Result<bool, uint> { flag += true; return ok(true); }", "flag", "`flag += …`: `+=` applies to a numeric state variable (int or uint), but `flag` is declared bool"),
            ("state n: int = 0; public fn f(a: uint): Result<bool, uint> { n += a; return ok(true); }", "a", "`n += …`: the state variable is declared int, but this value is of type uint"),
            ("map m: Map<uint, uint?>; public fn f(): Result<bool, uint> { m[1] = 2; return ok(true); }", "2", "assignment of `m[1]`: map `m` stores values of type uint?, but this value is of type int"),
            ("state s: { amount: uint } = { amount: 0 }; public fn f(): Result<bool, uint> { s = { ...s, total: 1 }; return ok(true); }", "total", "`total` is not a field of state variable `s` (fields: amount); a spread keeps the fields of its base"),
            ("map m: Map<uint, uint>; readonly fn r(): bool { if true { m[1] = 2; } return true; }", "m[1] = 2", "`m[1] = …` writes to a map, but `r` is declared readonly"),
            ("readonly fn r(o: { a: uint }?): { a: uint } { return { ...o, a: 1 }; }", "o", "the base of a spread is optional: `o` is of type { a: uint }?"),
            ("readonly fn r(o: { a: uint }?): { a: uint, b: uint } { return { b: 1, ...o }; }", "o", "the base of a spread is optional: `o` is of type { a: uint }?. Handle the absence first: `let entry = o ?? return ERR;` then `{ …, ...entry }`"),
            ("state s: { amount: uint } = { amount: 0 }; public fn f(): Result<bool, uint> { s = { total: 1, ...s }; return ok(true); }", "total", "`total` is not a field of state variable `s` (fields: amount); a spread keeps the fields of its base"),
            ("readonly fn r(n: uint): { a: uint } { return { a: 1, ...n }; }", "n", "`{ …, ...n }` completes a tuple, but this value is of type uint"),
        ]);
    }
    #[test]
    fn an_unsuffixed_literal_is_a_uint_where_its_context_requires_one() {
        // Each case: the declarations, and the literals read as uint. Every other
        // unsuffixed literal stays an int.
        let d = "state n: uint = 10; state i: int = 20; map m: Map<uint, uint>; \
                 token coin: Fungible<30>; private fn g(a: uint, b: int): uint { return a; }";
        assert_eq!(inferred_uints(d), ["10", "30"]);
        for (body, uints) in [
            // The other operand, the other side of a comparison, of `==`, of `??`.
            ("readonly fn f(a: uint, b: int): bool { return a + 1 > 2 && b + 3 > 4 && a == 5 && b != 6; }", vec!["1", "2", "5"]),
            ("readonly fn f(a: uint): uint { return 1 + a * 2 - 3 % a; }", vec!["1", "2", "3"]),
            ("readonly fn f(k: uint): uint { return m[k] ?? 0; }", vec!["0"]),
            // Without a uint beside it, a literal is an int.
            ("readonly fn f(): bool { return 1 + 2 > 3; }", vec![]),
            ("readonly fn f(): int { let x = 1; return x + 2; }", vec![]),
            ("readonly fn f(): int? { return [some(1), none].element_at(0) ?? none; }", vec!["0"]),
            // Declared types: result, annotation, state, key and value of a map, arguments.
            ("readonly fn f(): uint { return 1; }", vec!["1"]),
            ("readonly fn f(): Result<uint?, uint> { if n > 2 { return err(3); } return ok(some(4)); }", vec!["2", "3", "4"]),
            ("readonly fn f(): { a: uint, b: int, c: List<uint, 2> } { return { a: 1, b: 2, c: [3, 4] }; }", vec!["1", "3", "4"]),
            ("readonly fn f(c: bool): uint { let x: uint = 1; return if c { x } else { 2 }; }", vec!["1", "2"]),
            ("public fn f(): Result<bool, uint> { n = 1; i = 2; m.set(3, 4); return ok(m.delete(5)); }", vec!["1", "3", "4", "5"]),
            ("readonly fn f(): uint { return g(1, 2) + g(n, 3); }", vec!["1"]),
            ("public fn f(to: principal): Result<bool, uint> { coin.mint(1, to)?; return stx.transfer(2, tx.sender, to); }", vec!["1", "2"]),
            ("public fn f(): Result<bool, uint> { return as contract with stx(1), ft(coin, 2) { true }; }", vec!["1", "2"]),
            ("readonly fn f(xs: List<uint, 4>): uint { return (xs.element_at(0) ?? 1) + xs.append(2).len() + clarity::pow(2, n); }", vec!["0", "1", "2", "2"]),
            // The first items of a list take the type of a later one.
            ("readonly fn f(a: uint): List<uint, 3> { return [1, 2, a]; }", vec!["1", "2"]),
            // Through a `let` or a `const` without annotation: every use of the name counts.
            ("readonly fn f(a: uint): uint { let fee = 3; let twice = fee * 2; return a + twice; }", vec!["3", "2"]),
            ("const E = err(100); public fn f(c: bool): Result<bool, uint> { require(c, E); return ok(true); }", vec!["100"]),
            ("const STEP = 5; const NEXT = STEP + 1; readonly fn f(a: uint): uint { return a + NEXT; }", vec!["5", "1"]),
            ("const STEP = 5; readonly fn f(): int { return STEP + 1; }", vec![]),
            ("readonly fn f(o: uint?, r: Result<bool, bool>): uint { let x = match r { ok(a) => 1, err(b) => 2 }; return (o ?? 3) + x; }", vec!["1", "2", "3"]),
            // Beyond the bound of an int, a literal is still read as a uint where one is wanted.
            ("const MAX = 340282366920938463463374607431768211455; readonly fn f(a: uint): bool { return a < MAX; }", vec!["340282366920938463463374607431768211455"]),
            // A suffix is still accepted, and a suffixed literal is not an inferred one.
            ("readonly fn f(a: uint): uint { return a + 1u + 2; }", vec!["2"]),
        ] {
            let found = inferred_uints(&format!("{d} {body}"));
            assert_eq!(found[2..], uints[..], "{body}");
        }
    }
    #[test]
    fn literals_that_cannot_be_uint_are_refused_where_one_is_required() {
        refused(&[
            ("readonly fn f(): uint { return -1; }", "-1", "a negative literal cannot be a uint"),
            ("const E = err(-1); public fn f(c: bool): Result<bool, uint> { require(c, E); return ok(true); }", "E", "the error must be of type uint, this one is of type int"),
            // A value that is not only made of literals is not converted.
            ("readonly fn f(a: uint, b: int): uint { return a + (b + 1); }", "b + 1", "uint on one side, int here; convert with `(b + 1).to_uint()`"),
            ("readonly fn f(a: uint): uint { let x: int = 1; return a + x; }", "x", "uint on one side, int here"),
            ("private fn one(): int { return 1; } readonly fn f(a: uint): uint { return a + one(); }", "one()", "uint on one side, int here"),
            // One literal, one type: an int use and a uint use of the same binding conflict.
            ("private fn s(a: int): int { return a; } readonly fn f(a: uint): uint { let x = 1; let y = s(x); return a + x; }", "x", "expected int, found uint; this value comes from a literal without suffix, read as a uint because another of its uses requires it"),
            ("const K = 5; state n: uint = 0; state i: int = 0; public fn f(): Result<bool, uint> { n = n + K; i = i + K; return ok(true); }", "K", "int on one side, uint here; this value comes from a literal without suffix"),
            // Beyond the bound of an int, without a uint context.
            ("readonly fn f(): bool { return 170141183460469231731687303715884105728 > 0; }", "170141183460469231731687303715884105728", "this literal exceeds the bound of an int (2^127 - 1) and nothing in its context makes it a uint"),
        ]);
        // Beyond the bound of a uint, the literal is refused when it is read.
        let error =
            Parser::parse("contract Sample { const X = 340282366920938463463374607431768211456; }")
                .err()
                .unwrap();
        assert_eq!(error.message, "integer out of range");
    }
    #[test]
    fn operators_follow_the_clarity_rules() {
        let d = "state n: uint = 0u; state i: int = 0; map m: Map<uint, uint>;";
        for (expr, expected) in [
            ("n + 1u", "uint"),
            ("i * 2 - 1", "int"),
            ("n / 2u % 3u", "uint"),
            ("-i", "int"),
            ("n > 1u", "bool"),
            ("\"a\" < \"bcd\"", "bool"),
            ("0x00 >= 0x0011", "bool"),
            ("n == 1u", "bool"),
            ("m[1u] != none", "bool"),
            ("\"ab\" == \"abc\"", "bool"),
            ("ok(1u) == err(2u)", "bool"),
            ("[] == [1u]", "bool"),
            ("tx.sender == .token", "bool"),
            ("!(n > 1u) && true || false", "bool"),
            ("m[1u] ?? 0u", "uint"),
            ("m[1u] ?? m[2u] ?? 3u", "uint"),
            (
                "(if n > 0u { none } else { some(0x01) }) ?? 0x0203",
                "Buff<2>",
            ),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        refused(&[
            ("readonly fn f(a: uint): uint { return a + -1; }", "-1", "`+` expects operands of the same type: uint on one side, int here; a negative literal cannot be a uint"),
            ("readonly fn f(a: uint): uint { return -1 + a; }", "a", "int on one side, uint here; a negative literal cannot be a uint"),
            ("readonly fn f(a: int): int { return a - 2u; }", "2u", "the suffix `u` makes a uint: write `2`"),
            ("readonly fn f(a: uint, b: int): uint { return a * b; }", "b", "uint on one side, int here; convert with `b.to_uint()`"),
            ("readonly fn f(a: bool): uint { return a + 1u; }", "a", "`+` expects integers (int or uint), found bool"),
            ("readonly fn f(a: uint?): uint { return 1u + a; }", "a", "`+` expects integers (int or uint), found uint?"),
            ("readonly fn f(a: uint): int { return -a; }", "a", "unary `-` expects an int, found uint"),
            ("readonly fn f(a: uint): bool { return !a; }", "a", "`!` expects a bool, found uint"),
            ("readonly fn f(a: uint, b: bool): bool { return b || a; }", "a", "`||` expects a bool, found uint"),
            ("readonly fn f(a: uint, b: int): bool { return a <= b; }", "b", "`<=` expects operands of the same type: uint on one side, int here"),
            ("readonly fn f(a: bool): bool { return a < true; }", "a", "`<` compares ints, uints, strings or buffers, found bool"),
            ("readonly fn f(a: Ascii<3>, b: Utf8<3>): bool { return a > b; }", "b", "Ascii<3> on one side, Utf8<3> here"),
            ("readonly fn f(a: uint?, b: uint): bool { return a == b; }", "a == b", "`==` compares values of different types: uint? and uint"),
            ("readonly fn f(a: uint): bool { return a != -1; }", "a != -1", "uint and int; a negative literal cannot be a uint"),
            ("readonly fn f(a: { x: uint }, b: { x: uint, y: uint }): bool { return a == b; }", "a == b", "{ x: uint } and { x: uint, y: uint }"),
            ("readonly fn f(a: uint): uint { return a ?? 0u; }", "a", "`??` expects an optional value (T?) on the left, found uint"),
            ("readonly fn f(a: Result<uint, uint>): uint { return a ?? 0u; }", "a", "for a Result: `?? return e`, `?` or `match`"),
            ("private fn g(): Result<uint, uint> { return ok(1u); } readonly fn f(): uint { return g() ?? 0u; }", "g()", "`??` expects an optional value (T?) on the left, found Result<uint, _>: it is always `ok(…)`, there is no absence to replace; extract the value with `!`"),
            ("readonly fn f(a: uint?): uint { return a ?? -1; }", "-1", "default value of `??`: expected uint, the type of the optional value, found int; a negative literal cannot be a uint"),
            ("readonly fn f(): uint { return none ?? 0u; }", "none", "`??` on a value that is always none"),
        ]);
    }
    #[test]
    fn a_function_has_the_type_of_its_body_and_of_its_exits() {
        let types = inferred(
            "const E = err(7u);
             private fn absent(): uint? { return none; }
             private fn fine(): Result<uint, uint> { return ok(1u); }
             private fn name(): Ascii<32> { return \"lucid\"; }
             private fn either(c: bool): Result<uint, uint> { return if c { ok(1u) } else { err(2u) }; }
             private fn required(c: bool): Result<bool, uint> { require(c, E); return ok(true); }
             private fn guarded(c: bool): uint? { if c { return some(1u); } return none; }
             private fn tried(c: bool): Result<bool, uint> { let v = either(c)?; return ok(v > 0u); }
             private fn exited(o: uint?): Result<uint, bool> { let v = o ?? return err(false); return ok(v); }
             private fn through(o: uint?): uint? { let v = o?; return some(v + 1u); }
             private fn later(): uint { return defined_after() + 1u; }
             private fn defined_after(): uint { return 2u; }
             private fn loops(n: uint): uint { return loops(n); }
             private fn native(): Buff<8> { return clarity<Buff<8>> { 0x01 }; }",
            &[
                "E", "absent", "fine", "name", "either", "required", "guarded", "tried", "exited",
                "through", "later", "loops", "native",
            ],
        );
        assert_eq!(
            types,
            [
                "Result<_, uint>",
                "_?",
                "Result<uint, _>",
                "Ascii<5>",
                "Result<uint, uint>",
                "Result<bool, uint>",
                "uint?",
                "Result<bool, uint>",
                "Result<uint, bool>",
                "uint?",
                "uint",
                // A recursive function is refused by Clarity: its type is its declaration.
                "uint",
                // The body of a native block is not read: some type that Buff<8> admits.
                "Buff<8>",
            ]
        );
    }
    #[test]
    fn the_declared_result_must_admit_what_the_function_returns() {
        accepted(&[
            "readonly fn f(): Ascii<8> { return \"abc\"; }",
            "readonly fn f(): uint? { return none; }",
            "readonly fn f(): List<uint?, 3> { return [none]; }",
            "public fn f(): Result<bool, uint> { return ok(true); }",
            "public fn f(): Result<bool, uint> { return err(1u); }",
            "readonly fn f(c: bool): { a: uint?, b: List<uint, 2> } { return { a: none, b: [] }; }",
            "readonly fn f(c: bool): Buff<3> { return if c { 0x01 } else { 0x010203 }; }",
        ]);
        refused(&[
            ("readonly fn f(a: uint): Result<uint, uint> { return some(a); }", "some(a)", "return type: `f` is declared to return Result<uint, uint>, but this value is of type uint?; a response is written `ok(…)` or `err(…)`"),
            ("readonly fn f(): uint { return true; }", "true", "`f` is declared to return uint, but this value is of type bool"),
            ("readonly fn f(): uint { return -1; }", "-1", "a negative literal cannot be a uint"),
            ("readonly fn f(): Ascii<2> { return \"abc\"; }", "\"abc\"", "the maximum length of the value (3) exceeds the declared bound (2)"),
            ("readonly fn f(o: uint?): uint { return o; }", "o", "the value is optional: handle it with `?? default`, `?? return e`, `!` or `match`"),
            ("readonly fn f(o: uint): uint? { return o; }", "o", "a present value is written `some(…)`"),
            ("public fn f(): Result<bool, uint> { return err(true); }", "err(true)", "the error must be of type uint, this one is of type bool"),
            ("public fn f(): Result<bool, uint> { return ok(1u); }", "ok(1u)", "the ok value must be of type bool, this one is of type uint"),
            // The faulty branch, not the whole expression.
            ("readonly fn f(c: bool): Buff<2> { return if c { 0x01 } else { 0x010203 }; }", "0x010203", "Buff<3>"),
            ("public fn f(o: uint?): Result<uint, uint> { return match o { some(v) => ok(v), none => err(false) }; }", "err(false)", "Result<_, bool>"),
            ("readonly fn f(c: bool, d: bool): uint { return if c { 1u } else if d { 2u } else { 0x03 }; }", "if d { 2u } else { 0x03 }", "the branches of `if` return different types: uint and Buff<1>"),
        ]);
    }
    #[test]
    fn annotations_and_storage_admit_their_values() {
        accepted(&[
            "const A: uint = 1u; const B: Ascii<10> = \"abc\"; const C: uint? = none;",
            "state s: uint? = none; state l: List<uint, 4> = []; state t: { a: Buff<4> } = { a: 0x01 };",
            "readonly fn f(): uint { let x: uint? = none; let y: Buff<4> = 0x01; return 1u; }",
            "state s: List<uint, 4> = []; public fn f(): Result<bool, uint> { s = [1u]; s = []; return ok(true); }",
            "token coin: Fungible<100>; token art: NonFungible<uint>;",
            "const CAP = 100; token coin: Fungible<CAP>; clarity { (define-constant RAW u5) } token raw: Fungible<RAW>;",
        ]);
        refused(&[
            ("const A: uint = true;", "true", "constant `A` is annotated uint, but its value is of type bool"),
            ("state s: uint = -1;", "-1", "initial value of `s`: the state variable is declared uint, but this value is of type int; a negative literal cannot be a uint"),
            ("state s: uint? = 1u;", "1u", "a present value is written `some(…)`"),
            ("readonly fn f(): uint { let x: bool = 1u; return 2u; }", "1u", "`x` is annotated bool, but this value is of type uint"),
            ("state s: uint = 0u; public fn f(): Result<bool, uint> { s = true; return ok(true); }", "true", "assignment of `s`: the state variable is declared uint, but this value is of type bool"),
            ("state s: List<principal, 2> = []; public fn f(): Result<bool, uint> { s = s.append(tx.sender); return ok(true); }", "s.append(tx.sender)", "the maximum length of the value (3) exceeds the declared bound (2)"),
            ("const CAP = -100; token coin: Fungible<CAP>;", "CAP", "supply cap of token `coin`: expected uint, found int"),
            ("state cap: uint = 1u; token coin: Fungible<cap>;", "cap", "supply cap of token `coin`: `cap` is not a constant"),
        ]);
        // A wrong annotation is reported once: the binding is not typed any further.
        assert_eq!(
            diagnostics("readonly fn f(): uint { let x: uint = true; return x + 1u; }").len(),
            1
        );
    }
    #[test]
    fn control_flow_is_typed() {
        let d = "map m: Map<uint, { amount: uint }>; state o: uint? = none;
                 private fn r(c: bool): Result<uint, bool> { return if c { ok(1u) } else { err(false) }; }";
        for (expr, expected) in [
            ("if true { 1u } else { 2u }", "uint"),
            ("if true { none } else { some(1u) }", "uint?"),
            (
                "if true { ok(1u) } else { err(\"no\") }",
                "Result<uint, Ascii<2>>",
            ),
            ("if true { [] } else { [1u, 2u] }", "List<uint, 2>"),
            ("match o { some(v) => v + 1u, none => 0u }", "uint"),
            ("match o { some(v) => [v], none => [] }", "List<uint, 1>"),
            (
                "match r(true) { ok(v) => v, err(e) => if e { 1u } else { 0u } }",
                "uint",
            ),
            ("match m[1u] { some(e) => e.amount, none => 0u }", "uint"),
            ("m[1u].amount", "uint?"),
            ("(m[1u]!).amount", "uint"),
            ("o!", "uint"),
            ("r(true)!", "uint"),
            ("ok(1u)!", "uint"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        refused(&[
            ("readonly fn f(n: uint): uint { return if n { 1u } else { 2u }; }", "n", "the condition of `if` expects a bool, found uint"),
            ("readonly fn f(n: uint?): uint { if n { print(1u); } return 2u; }", "n", "to test for presence: `x.is_some()`"),
            ("readonly fn f(c: bool): uint { let x = if c { 1u } else { -2 }; return 3u; }", "if c { 1u } else { -2 }", "the branches of `if` return different types: uint and int"),
            ("readonly fn f(o: uint?): uint { let x = match o { some(v) => v, none => false }; return 3u; }", "match o { some(v) => v, none => false }", "the branches of `match` return different types: uint and bool"),
            ("readonly fn f(o: uint?): uint { return match o { ok(v) => v, err(e) => e }; }", "o", "`match` ok / err expects a Result, found uint?"),
            ("readonly fn f(o: Result<uint, uint>): uint { return match o { some(v) => v, none => 0u }; }", "o", "`match` some / none expects an optional value (T?), found Result<uint, uint>"),
            ("readonly fn f(): uint { return match ok(1u) { ok(v) => v, err(e) => e }; }", "ok(1u)", "it is always `ok(…)`, the type of its error is undetermined"),
            ("readonly fn f(): uint { return match err(1u) { ok(v) => v, err(e) => e }; }", "err(1u)", "it is always `err(…)`, the type of its ok value is undetermined"),
            ("readonly fn f(): uint { return match none { some(v) => v, none => 0u }; }", "none", "it is always none, the type of its content is undetermined"),
            ("readonly fn f(n: uint): uint { if let some(v) = n { print(v); } return n; }", "n", "`if let some(…)` expects an optional value (T?), found uint"),
            ("readonly fn f(n: uint): uint { return n!; }", "n!", "`!` expects an optional value (T?) or a Result, found uint"),
            ("readonly fn f(): uint { return none!; }", "none!", "`!` on a value that is always none"),
            ("readonly fn f(): uint { return err(1u)!; }", "err(1u)!", "`!` on a response that is always `err(…)`, of type Result<_, uint>"),
        ]);
    }
    #[test]
    fn early_exits_are_checked_against_the_declared_result() {
        accepted(&[
            "public fn f(c: bool): Result<bool, uint> { require(c, err(1u)); return ok(true); }",
            "const E = err(1u); public fn f(c: bool): Result<bool, uint> { require(c, E); return ok(true); }",
            "public fn f(c: bool): Result<bool, uint> { require(c, ok(false)); return ok(true); }",
            "readonly fn f(c: bool): uint { require(c, 0u); return 1u; }",
            "readonly fn f(o: uint?): uint? { let v = o?; return some(v); }",
            "public fn f(o: Result<uint, uint>): Result<bool, uint> { let v = o?; return ok(v > 0u); }",
            "public fn f(o: uint?): Result<uint, uint> { let v = o ?? return err(1u); return ok(v); }",
            "readonly fn f(n: uint): uint { if n > 3u { return 0u; } if n > 2u { print(n); return 1u; } return n; }",
            // Outside a function there is no result to check: the lowering refuses the exit.
            "map m: Map<uint, uint>; const C = m[1u]!;",
        ]);
        refused(&[
            ("public fn f(c: bool): Result<bool, uint> { require(c, 5u); return ok(true); }", "5u", "the function returns a Result: the exit value must be a response, but this literal is a plain value, of type uint. Write `err(…)`"),
            ("const CODE = 5u; public fn f(c: bool): Result<bool, uint> { require(c, CODE); return ok(true); }", "CODE", "but constant `CODE` is a plain value, of type uint"),
            ("public fn f(c: bool, code: uint): Result<bool, uint> { require(c, code); return ok(true); }", "code", "but this value is a plain value, of type uint"),
            ("const E = err(true); public fn f(c: bool): Result<bool, uint> { require(c, E); return ok(true); }", "E", "exit value: `f` is declared to return Result<bool, uint>, but this value is of type Result<_, bool>; the error must be of type uint, this one is of type bool"),
            ("readonly fn f(c: bool): uint { require(c, ok(1u)); return 1u; }", "ok(1u)", "exit value: `f` is declared to return uint, but this value is of type Result<uint, _>"),
            ("public fn f(c: uint): Result<bool, uint> { require(c, err(1u)); return ok(true); }", "c", "the condition of `require` expects a bool, found uint"),
            ("public fn f(o: uint?): Result<uint, uint> { let v = o ?? return 5u; return ok(v); }", "5u", "the exit value must be a response, but this literal is a plain value"),
            ("readonly fn f(n: uint): uint { return n ?? return 0u; }", "n ?? return 0u", "`?? return` expects an optional value (T?) or a Result, found uint"),
            ("readonly fn f(n: uint): uint { if n > 3u { return false; } return n; }", "false", "exit value: `f` is declared to return uint, but this value is of type bool"),
            ("map m: Map<uint, uint>; public fn f(k: uint): Result<uint, uint> { let v = m[k]?; return ok(v); }", "m[k]?", "`?` on an optional value makes the function return none, but `f` is declared to return Result<uint, uint>. Choose the exit value with `?? return err(…)`"),
            ("map m: Map<uint, uint>; readonly fn f(k: uint): uint { return m[k]?; }", "m[k]?", "Choose the exit value with `?? return e`"),
            ("public fn f(x: Result<uint, bool>): Result<uint, uint> { let y = x?; return ok(y); }", "x?", "`?` propagates an error of type bool, but `f` is declared to return Result<uint, uint>, whose error is of type uint"),
            ("readonly fn f(x: Result<uint, uint>): uint { return x?; }", "x?", "`?` on a Result makes the function return its error, but `f` is declared to return uint"),
            ("readonly fn f(x: uint): uint? { return some(x?); }", "x?", "`?` expects an optional value (T?) or a Result, found uint"),
            ("private fn g(): Result<uint, uint> { return ok(1u); } public fn f(): Result<uint, uint> { let v = g()?; return ok(v); }", "g()?", "`?` on a response that is always `ok(…)`, of type Result<uint, _> (`g` never returns `err(…)`)"),
            ("map m: Map<uint, { amount: uint }>; readonly fn f(a: uint): uint? { return some(m[a]?.amount ?? 0u); }", "m[a]?.amount", "`??` expects an optional value (T?) on the left, found uint"),
        ]);
    }
    #[test]
    fn an_unchecked_response_is_refused_where_it_is_left() {
        accepted(&[
            "token coin: Fungible; public fn f(to: principal): Result<bool, uint> { coin.mint(1u, to)?; let r = coin.mint(2u, to); print(1u); return r; }",
        ]);
        refused(&[
            ("token coin: Fungible; public fn f(to: principal): Result<bool, uint> { coin.mint(1u, to); return ok(true); }", "coin.mint(1u, to)", "ignored response: this statement returns a Result<bool, uint> that nothing handles"),
            ("public fn f(c: bool): Result<bool, uint> { if c { err(1u); } return ok(true); }", "err(1u)", "ignored response: this statement returns a Result<_, uint>"),
            ("public fn f(o: uint?): Result<bool, uint> { if let some(v) = o { print(ok(v)); } return ok(true); }", "print(ok(v))", "ignored response"),
            ("public fn f(a: uint): Result<bool, uint> { return as contract { stx.transfer(a, tx.sender, tx.sender); true }; }", "stx.transfer(a, tx.sender, tx.sender)", "ignored response"),
        ]);
    }
    #[test]
    fn calls_check_the_number_and_the_types_of_their_arguments() {
        let d = "private fn g(a: uint, name: Ascii<4>): uint { return a; }
                 private fn opt(a: uint?, items: List<Buff<2>, 2>): bool { return true; }";
        for (expr, expected) in [
            ("g(1u, \"abcd\")", "uint"),
            ("g(g(1u, \"\"), \"a\")", "uint"),
            ("opt(none, [])", "bool"),
            ("opt(some(1u), [0x01, 0x0203])", "bool"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        let with = |body: &str| format!("{d} {body}");
        for (body, underlined, message) in [
            ("readonly fn f(): uint { return g(1u); }", "g(1u)", "`g` expects 2 arguments (a: uint, name: Ascii<4>), found 1"),
            ("readonly fn f(): uint { return g(-1, \"a\"); }", "-1", "argument `a` of `g`: expected uint, found int; a negative literal cannot be a uint"),
            ("readonly fn f(): uint { return g(1u, \"abcde\"); }", "\"abcde\"", "argument `name` of `g`: expected Ascii<4>, found Ascii<5>; the maximum length of the value (5) exceeds the declared bound (4)"),
            ("readonly fn f(): bool { return opt(1u, []); }", "1u", "argument `a` of `opt`: expected uint?, found uint; a present value is written `some(…)`"),
            ("readonly fn f(): bool { return opt(none, [0x010203]); }", "[0x010203]", "expected List<Buff<2>, 2>, found List<Buff<3>, 1>"),
            ("readonly fn f(): Result<uint, uint> { return ok(1u, 2u); }", "ok(1u, 2u)", "`ok` expects 1 argument, found 2"),
            ("readonly fn f(): uint? { return some(); }", "some()", "`some` expects 1 argument, found 0"),
        ] {
            let found = diagnostics(&with(body));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
    }
    #[test]
    fn storage_and_tokens_are_typed_by_their_declaration() {
        let d = "struct Entry { owner: principal, amount: uint }
                 map entries: Map<uint, Entry>; map flags: Map<{ who: principal, id: uint }, bool>;
                 token coin: Fungible; token art: NonFungible<Buff<4>>; state total: uint = 0u;
                 clarity { (define-map raw { id: uint } (optional uint)) (define-data-var raw-total int 0)
                           (define-non-fungible-token raw-art (string-ascii 8)) }";
        for (expr, expected) in [
            ("entries[1u]", "{ amount: uint, owner: principal }?"),
            ("entries[1u].owner", "principal?"),
            ("flags[{ who: tx.sender, id: 1u }]", "bool?"),
            ("entries.set(1u, { owner: tx.sender, amount: 2u })", "bool"),
            (
                "entries.insert(1u, { amount: 2u, owner: tx.sender })",
                "bool",
            ),
            ("entries.delete(1u)", "bool"),
            ("coin.mint(1u, tx.sender)", "Result<bool, uint>"),
            (
                "coin.transfer(1u, tx.sender, tx.sender)",
                "Result<bool, uint>",
            ),
            ("coin.burn(1u, tx.sender)", "Result<bool, uint>"),
            ("coin.balance_of(tx.sender)", "uint"),
            ("coin.balance_of(.vault)", "uint"),
            ("coin.total_supply()", "uint"),
            ("art.mint(0x01, tx.sender)", "Result<bool, uint>"),
            (
                "art.transfer(0x01, tx.sender, tx.sender)",
                "Result<bool, uint>",
            ),
            ("art.burn(0x01020304, tx.sender)", "Result<bool, uint>"),
            ("art.owner_of(0x01)", "principal?"),
            ("total", "uint"),
            ("raw[{ id: 1u }]", "uint??"),
            ("raw_total", "int"),
            ("raw_art.owner_of(\"a\")", "principal?"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        let with = |body: &str| format!("{d} {body}");
        for (body, underlined, message) in [
            ("readonly fn f(): Entry? { return entries[-1]; }", "-1", "key of map `entries`: expected uint, found int"),
            ("readonly fn f(): bool? { return flags[{ who: tx.sender }]; }", "{ who: tx.sender }", "key of map `flags`: expected { id: uint, who: principal }, found { who: principal }"),
            ("public fn f(): Result<bool, uint> { return ok(entries.set(1u, { owner: tx.sender, amount: true })); }", "{ owner: tx.sender, amount: true }", "argument `value` of `entries.set`: expected { amount: uint, owner: principal }, found { amount: bool, owner: principal }"),
            ("public fn f(): Result<bool, uint> { return ok(entries.delete(1u, 2u)); }", "entries.delete(1u, 2u)", "`entries.delete` expects 1 argument (key: uint), found 2"),
            ("public fn f(): Result<bool, uint> { return coin.mint(true, tx.sender); }", "true", "argument `amount` of `coin.mint`: expected uint, found bool"),
            ("public fn f(): Result<bool, uint> { return art.mint(0x0102030405, tx.sender); }", "0x0102030405", "argument `id` of `art.mint`: expected Buff<4>, found Buff<5>"),
            ("public fn f(): Result<bool, uint> { return art.burn(0x01); }", "art.burn(0x01)", "`art.burn` expects 2 arguments (id: Buff<4>, owner: principal), found 1"),
            ("readonly fn f(): uint? { return raw[1u] ?? none; }", "1u", "key of map `raw`: expected { id: uint }, found uint"),
        ] {
            let found = diagnostics(&with(body));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
    }
    #[test]
    fn fields_are_read_through_tuples_and_optional_tuples() {
        assert_eq!(ty("{ a: 1u, b: { c: 0x01 } }.b.c"), "Buff<1>");
        assert_eq!(ty("some({ a: 1u }).a"), "uint?");
        assert_eq!(ty("{ last_seen: 1u }.last_seen"), "uint");
        assert_eq!(ty("stx.account(tx.sender).unlock_height"), "uint");
        refused(&[
            ("readonly fn f(e: { owner: principal, amount: uint }): uint { return e.amout; }", "amout", "unknown field `amout`: the value is of type { amount: uint, owner: principal }, whose fields are amount, owner; close names: amount"),
            ("readonly fn f(e: uint): uint { return e.amount; }", "amount", "`.amount` reads the field of a tuple, but the value is of type uint"),
            ("readonly fn f(e: Result<{ amount: uint }, uint>): uint { return e.amount; }", "amount", "extract the value of the Result first with `?`, `!` or `match`"),
        ]);
    }
    #[test]
    fn the_standard_library_is_typed() {
        let d = "state xs: List<uint, 3> = []; state s: Ascii<8> = \"\"; state b: Buff<4> = 0x; state o: uint? = none;
                 private fn r(c: bool): Result<uint, bool> { return if c { ok(1u) } else { err(false) }; }";
        for (expr, expected) in [
            ("tx.sender", "principal"),
            ("tx.sponsor", "principal?"),
            ("contract.caller", "principal"),
            ("contract.self", "principal"),
            (
                "block.height + block.time + block.burn_height + block.tenure_height + chain.id",
                "uint",
            ),
            ("chain.is_mainnet || chain.is_regtest", "bool"),
            ("stx.liquid_supply", "uint"),
            ("stx.transfer(1u, tx.sender, .vault)", "Result<bool, uint>"),
            (
                "stx.transfer_memo(1u, tx.sender, tx.sender, 0x01)",
                "Result<bool, uint>",
            ),
            ("stx.burn(1u, tx.sender)", "Result<bool, uint>"),
            ("stx.balance_of(tx.sender)", "uint"),
            (
                "stx.account(tx.sender)",
                "{ locked: uint, unlock_height: uint, unlocked: uint }",
            ),
            ("o.is_some() && o.is_none()", "bool"),
            ("r(true).is_ok() || r(false).is_err()", "bool"),
            ("xs.len() + s.len() + b.len() + [].len()", "uint"),
            ("xs.append(1u)", "List<uint, 4>"),
            ("[].append(0x01)", "List<Buff<1>, 1>"),
            ("[0x01].append(0x010203)", "List<Buff<3>, 2>"),
            ("xs.concat(xs)", "List<uint, 6>"),
            ("s.concat(\"ab\")", "Ascii<10>"),
            ("b.concat(0x0102)", "Buff<6>"),
            ("[].concat([1u])", "List<uint, 1>"),
            ("xs.element_at(0u)", "uint?"),
            ("s.element_at(0u)", "Ascii<1>?"),
            ("b.element_at(0u)", "Buff<1>?"),
            ("xs.index_of(1u)", "uint?"),
            ("s.index_of(\"a\")", "uint?"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        let with = |body: &str| format!("{d} {body}");
        for (body, underlined, message) in [
            ("readonly fn f(x: uint): uint { return x.len(); }", "x", "`.len()` applies to a list, a buffer or a string, found uint"),
            ("readonly fn f(x: uint): bool { return x.is_some(); }", "x", "`.is_some()` applies to an optional value (T?), found uint"),
            ("readonly fn f(): bool { return r(true).is_none(); }", "r(true)", "for a Result: `.is_ok()` or `.is_err()`"),
            ("readonly fn f(): bool { return o.is_err(); }", "o", "`.is_err()` applies to a Result, found uint?; for an optional value: `.is_some()` or `.is_none()`"),
            ("readonly fn f(): uint { return xs.append(-1).len(); }", "-1", "`.append(item)`: the list holds elements of type uint, the appended element is of type int"),
            ("readonly fn f(): uint { return s.append(\"a\").len(); }", "s", "`.append(item)` applies to a list, found Ascii<8>; for a buffer or a string: `.concat(…)`"),
            ("readonly fn f(): uint { return s.concat(b).len(); }", "b", "`.concat(other)` joins two sequences of the same type: Ascii<8> on one side, Buff<4> here"),
            ("readonly fn f(): uint { return xs.concat([true]).len(); }", "[true]", "List<uint, 3> on one side, List<bool, 1> here"),
            ("readonly fn f(): uint? { return xs.element_at(-1); }", "-1", "index of `.element_at(index)`: expected uint, found int"),
            ("readonly fn f(): uint? { return xs.index_of(true); }", "true", "`.index_of(item)` searches for an element of type uint, found bool"),
            ("readonly fn f(): uint? { return s.index_of(\"ab\"); }", "\"ab\"", "`.index_of(item)` searches for an element of type Ascii<1>, found Ascii<2>"),
            ("readonly fn f(): uint? { return [].index_of(1u); }", "[]", "`.index_of(item)` on a list that is always empty"),
            ("public fn f(): Result<bool, uint> { return stx.transfer(-1, tx.sender, tx.sender); }", "-1", "argument of `stx.transfer`: expected uint, found int"),
            ("public fn f(m: Buff<35>): Result<bool, uint> { return stx.transfer_memo(1u, tx.sender, tx.sender, m); }", "m", "expected Buff<34>, found Buff<35>"),
            ("readonly fn f(): uint { return stx.balance_of(1u); }", "1u", "argument of `stx.balance_of`: expected principal, found uint"),
            ("readonly fn f(): uint { return block.height + tx.sender; }", "tx.sender", "`+` expects integers (int or uint), found principal"),
        ] {
            let found = diagnostics(&with(body));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
    }
    #[test]
    fn sequence_functions_are_typed_as_clarity_types_them() {
        let d = "state xs: List<uint, 3> = []; state s: Ascii<8> = \"\"; state b: Buff<4> = 0x; state total: uint = 0u;
                 private fn double(n: uint): uint { return n * 2u; }
                 readonly fn is_big(n: uint): bool { return n > 10u; }
                 public fn checked(n: uint): Result<uint, uint> { return if n > 0u { ok(n) } else { err(1u) }; }
                 public fn sure(n: uint): Result<uint, uint> { return ok(n); }
                 private fn code(c: Ascii<1>): uint { return \"abc\".index_of(c) ?? 0u; }
                 private fn is_a(c: Ascii<1>): bool { return c == \"a\"; }
                 private fn is_zero(byte: Buff<1>): bool { return byte == 0x00; }
                 private fn wide(bytes: Buff<4>): uint { return bytes.len(); }
                 private fn pair(n: uint, byte: Buff<1>): { n: uint, byte: Buff<1> } { return { n: n, byte: byte }; }
                 private fn sum(n: uint, acc: uint): uint { return n + acc; }
                 private fn last(n: uint, acc: uint?): uint? { return some(n); }
                 private fn never(n: uint, acc: uint?): uint? { return none; }
                 private fn okay(n: uint, acc: Result<bool, uint>): Result<bool, uint> { return ok(true); }
                 private fn push(n: uint, acc: List<uint, 10>): List<uint, 10> { return acc.append(n).as_max_len(10)!; }
                 private fn narrow(n: uint, acc: Buff<8>): Buff<8> { return 0x01; }
                 private fn present(o: uint?): bool { return o.is_some(); }
                 private fn count(l: List<uint, 2>): uint { return l.len(); }
                 clarity { (define-private (native-double (n uint)) (* n u2)) (define-public (native-public (n uint)) (ok n)) }";
        for (expr, expected) in [
            // map: a list of the results, as long as the shortest sequence.
            ("xs.map(double)", "List<uint, 3>"),
            ("xs.map(is_big)", "List<bool, 3>"),
            ("xs.map(checked)", "List<Result<uint, uint>, 3>"),
            ("xs.map(sure)", "List<Result<uint, _>, 3>"),
            ("s.map(code)", "List<uint, 8>"),
            ("b.map(is_zero)", "List<bool, 4>"),
            ("b.map(wide)", "List<uint, 4>"),
            ("xs.map(pair, b)", "List<{ byte: Buff<1>, n: uint }, 3>"),
            (
                "xs.map(pair, 0x0102)",
                "List<{ byte: Buff<1>, n: uint }, 2>",
            ),
            ("[1u].map(pair, b)", "List<{ byte: Buff<1>, n: uint }, 1>"),
            ("xs.map(double).map(is_big)", "List<bool, 3>"),
            ("[none, some(1u)].map(present)", "List<bool, 2>"),
            ("[none, none].map(present)", "List<bool, 2>"),
            ("[[], [1u]].map(count)", "List<uint, 2>"),
            ("xs.map(clarity::`+`, [1u, 2u])", "List<uint, 2>"),
            ("xs.map(clarity::`+`)", "List<uint, 3>"),
            ("xs.map(clarity::`>`, xs)", "List<bool, 3>"),
            ("xs.map(clarity::to_int)", "List<int, 3>"),
            ("[true, false].map(clarity::not)", "List<bool, 2>"),
            ("[0x01, 0x0203].map(clarity::sha256)", "List<Buff<32>, 2>"),
            // What a Clarity block declares bounds the result.
            ("xs.map(native_double)", "List<…, 3>"),
            ("xs.map(native_public)", "List<Result<…, …>, 3>"),
            (
                "clarity<List<uint, 5>> { (list u1) }.map(double)",
                "List<uint, 5>",
            ),
            // filter: the type of the sequence.
            ("xs.filter(is_big)", "List<uint, 3>"),
            ("s.filter(is_a)", "Ascii<8>"),
            ("b.filter(is_zero)", "Buff<4>"),
            ("[true, false].filter(clarity::not)", "List<bool, 2>"),
            ("xs.filter(is_big).map(double)", "List<uint, 3>"),
            // fold: the least type that admits the initial value and the result.
            ("xs.fold(sum, 0u)", "uint"),
            ("xs.fold(sum, total)", "uint"),
            ("s.map(code).fold(sum, 0u)", "uint"),
            ("xs.fold(last, none)", "uint?"),
            ("xs.fold(never, some(9u))", "uint?"),
            ("xs.fold(never, none)", "_?"),
            ("xs.fold(okay, err(4u))", "Result<bool, uint>"),
            ("xs.fold(okay, ok(false))", "Result<bool, _>"),
            ("xs.fold(push, [])", "List<uint, 10>"),
            ("xs.fold(narrow, 0x0102030405)", "Buff<5>"),
            ("xs.fold(narrow, 0x)", "Buff<1>"),
            ("xs.fold(clarity::`+`, 0u)", "uint"),
            ("xs.fold(clarity::`-`, 100u)", "uint"),
            ("[1, 2].fold(clarity::`*`, 1)", "int"),
            ("[true].fold(clarity::and, true)", "bool"),
            ("[true].fold(clarity::or, false)", "bool"),
            // as_max_len: the same sequence under the bound given, optional.
            ("xs.as_max_len(2)", "List<uint, 2>?"),
            ("xs.as_max_len(20u)", "List<uint, 20>?"),
            ("xs.append(1u).as_max_len(3)", "List<uint, 3>?"),
            ("s.as_max_len(3)", "Ascii<3>?"),
            ("b.as_max_len(0)", "Buff<0>?"),
            ("u\"ab\".as_max_len(9)", "Utf8<9>?"),
            ("[].as_max_len(0)", "List<_, 0>?"),
            (
                "clarity<List<uint, 5>> { (list u1) }.as_max_len(2)",
                "List<uint, 2>?",
            ),
            // Brackets on a value: an item of the sequence, optional.
            ("xs[0u]", "uint?"),
            ("s[0u]", "Ascii<1>?"),
            ("b[total]", "Buff<1>?"),
            ("[][0u]", "_?"),
            ("[[1u], []][0u]", "List<uint, 1>?"),
            ("xs.map(double)[0u]", "uint?"),
            ("xs.slice(0u, 1u)", "List<uint, 3>?"),
            ("s.slice(0u, 1u)", "Ascii<8>?"),
            ("xs.replace_at(0u, 1u)", "List<uint, 3>?"),
            ("s.replace_at(0u, \"z\")", "Ascii<8>?"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        let with = |body: &str| format!("{d} {body}");
        // The unsuffixed literals of the initial value, of a list literal, of an index and
        // of a bound are read as the function, or the position, wants them.
        accepted(&[
            &with("readonly fn f(): uint { return xs.fold(sum, 0) + [1, 2].map(double).len() + [1, 2].fold(sum, 0) + xs.fold(clarity::`+`, 0); }"),
            &with("readonly fn f(): uint { let seed = 0; let items = [1, 2]; return items.fold(sum, seed); }"),
            &with("readonly fn f(): uint? { return xs[0]; }"),
            &with("readonly fn f(): List<uint, 3>? { return xs.slice(0, 2); }"),
            &with("readonly fn f(): List<uint, 3>? { return xs.replace_at(0, 7); }"),
            &with("readonly fn f(): List<int, 2> { return [1, 2].filter(positive); } private fn positive(n: int): bool { return n > 0; }"),
            // A list of responses is not a response: nothing to handle.
            &with("public fn f(): Result<bool, uint> { xs.map(checked); xs.map(double); return ok(true); }"),
            // A function that applies itself has no type yet: recursion.rs reports the cycle.
            &with("private fn again(n: uint): uint { return xs.map(again).len(); }"),
        ]);
        for (body, underlined, message) in [
            // The number of parameters.
            ("readonly fn f(): uint { return xs.map(sum).len(); }", "sum", "`.map(f, …sequences)` calls `sum` with an element of the sequence: it must have 1 parameter, but it declares 2 (n: uint, acc: uint)"),
            ("readonly fn f(): uint { return xs.map(double, xs).len(); }", "double", "calls `double` with an element of each of the 2 sequences: it must have 2 parameters, but it declares 1 (n: uint)"),
            ("readonly fn f(): uint { return xs.filter(sum).len(); }", "sum", "`.filter(f)` calls `sum` with an element of the sequence: it must have 1 parameter, but it declares 2"),
            ("readonly fn f(): uint { return xs.fold(double, 0u); }", "double", "`.fold(f, initial)` calls `double` with the element then the accumulator: it must have 2 parameters (element, accumulator), but it declares 1 (n: uint)"),
            ("private fn zero(): uint { return 0u; } readonly fn f(): uint { return xs.map(zero).len(); }", "zero", "it must have 1 parameter, but it declares 0"),
            // The type of the items.
            ("readonly fn f(ys: List<int, 3>): uint { return ys.map(double).len(); }", "ys", "`.map(f, …sequences)`: `double` expects a parameter `n` of type uint, but the elements of this sequence are of type int"),
            ("readonly fn f(): uint { return s.map(double).len(); }", "s", "`double` expects a parameter `n` of type uint, but the elements of this sequence are of type Ascii<1>"),
            ("readonly fn f(): uint { return xs.map(pair, xs).len(); }", "xs", "`pair` expects a parameter `byte` of type Buff<1>, but the elements of this sequence are of type uint"),
            ("readonly fn f(): uint { return [1u, 2u].map(double, [true]).len(); }", "double", "it must have 2 parameters, but it declares 1"),
            ("readonly fn f(): uint { return [-1, 2].map(double).len(); }", "[-1, 2]", "but the elements of this sequence are of type int"),
            ("readonly fn f(ys: List<Buff<2>, 3>): uint { return ys.filter(is_zero).len(); }", "ys", "`.filter(f)`: `is_zero` expects a parameter `byte` of type Buff<1>, but the elements of this sequence are of type Buff<2>"),
            ("readonly fn f(ys: List<bool, 3>): uint { return ys.fold(sum, 0u); }", "ys", "`.fold(f, initial)`: `sum` expects a parameter `n` of type uint, but the elements of this sequence are of type bool"),
            // What is not a sequence, and the list that is always empty.
            ("readonly fn f(): uint { return total.map(double).len(); }", "total", "`.map(f, …sequences)` applies to a list, a buffer or a string, found uint"),
            ("readonly fn f(): uint { return xs.map(pair, total).len(); }", "total", "`.map(f, …sequences)` applies to a list, a buffer or a string, found uint"),
            ("readonly fn f(o: List<uint, 3>?): uint { return o.filter(is_big).len(); }", "o", "`.filter(f)` applies to a list, a buffer or a string, found List<uint, 3>?"),
            ("readonly fn f(): uint { return total.fold(sum, 0u); }", "total", "`.fold(f, initial)` applies to a list, a buffer or a string, found uint"),
            ("readonly fn f(): uint { return [].map(double).len(); }", "[]", "`.map(f, …sequences)` on a list that is always empty: the type of its elements is undetermined"),
            ("readonly fn f(): uint { return [].filter(is_big).len(); }", "[]", "`.filter(f)` on a list that is always empty"),
            ("readonly fn f(): uint { return [].fold(sum, 0u); }", "[]", "`.fold(f, initial)` on a list that is always empty"),
            ("readonly fn f(): uint { let empty = []; return empty.fold(clarity::`+`, 0u); }", "empty", "on a list that is always empty"),
            // The result of the function of filter.
            ("readonly fn f(): uint { return xs.filter(double).len(); }", "double", "`.filter(f)` keeps the elements for which the function returns true: `double` must return a bool, but it returns uint"),
            ("readonly fn f(): uint { return xs.filter(checked).len(); }", "checked", "`checked` must return a bool, but it returns Result<uint, uint>"),
            ("readonly fn f(): uint { return xs.filter(native_public).len(); }", "native_public", "`native_public` must return a bool"),
            ("readonly fn f(): uint { return xs.filter(clarity::to_int).len(); }", "clarity::to_int", "the native function `to-int` must return a bool, but it returns int"),
            // The accumulator of fold: the initial value, then the result of each call.
            ("readonly fn f(): uint { return xs.fold(sum, true); }", "true", "`.fold(f, initial)`: `sum` receives the accumulator in its parameter `acc`, of type uint, but the initial value is of type bool"),
            ("readonly fn f(): uint { return xs.fold(sum, -1); }", "-1", "but the initial value is of type int; a negative literal cannot be a uint"),
            ("readonly fn f(i: int): uint { return xs.fold(sum, i); }", "i", "but the initial value is of type int; convert with `i.to_uint()`"),
            ("readonly fn f(): Buff<8> { return xs.fold(narrow, 0x010203040506070809); }", "0x010203040506070809", "of type Buff<8>, but the initial value is of type Buff<9>; the maximum length of the value (9) exceeds the declared bound (8)"),
            ("private fn grow(n: uint, acc: List<uint, 10>): List<uint, 11> { return acc.append(n); } readonly fn f(): uint { return xs.fold(grow, []).len(); }", "grow",
             "`.fold(f, initial)`: the result of each call is the accumulator of the next one, but `grow` returns List<uint, 11>, which its parameter `acc`, of type List<uint, 10>, does not accept; the maximum length of the value (11) exceeds the declared bound (10). To return to the declared bound: `.as_max_len(10)`"),
            ("private fn flip(n: uint, acc: uint): bool { return n > acc; } readonly fn f(): bool { return xs.fold(flip, 0u); }", "flip", "but `flip` returns bool, which its parameter `acc`, of type uint, does not accept"),
            // Native functions: the types of what they are applied to.
            ("readonly fn f(): uint { return xs.map(clarity::not).len(); }", "clarity::not", "`.map(f, …sequences)`: the native function `not` does not accept elements of types (uint)"),
            ("readonly fn f(ys: List<int, 3>): uint { return xs.map(clarity::`+`, ys).len(); }", "clarity::`+`", "the native function `+` does not accept elements of types (uint, int)"),
            ("readonly fn f(): uint { return xs.fold(clarity::`+`, true); }", "clarity::`+`", "`.fold(f, initial)`: the native function `+` does not accept the element then the accumulator, of types (uint, bool)"),
            ("readonly fn f(): bool { return xs.fold(clarity::`>`, 0u); }", "clarity::`>`", "the native function `>` does not accept the element then the accumulator, of types (uint, bool)"),
            ("readonly fn f(): uint { return xs.map(clarity::to_int, xs).len(); }", "clarity::to_int", "the native function `to-int` does not accept elements of types (uint, uint)"),
        ] {
            let found = diagnostics(&with(body));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body} : {}", found[0].1);
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
    }
    #[test]
    fn qualified_primitives_take_their_signature_from_the_registry() {
        let d = "state h: Buff<32> = 0x; state k: Buff<33> = 0x; state sig: Buff<65> = 0x; state t: { a: uint } = { a: 1u };";
        for (expr, expected) in [
            ("clarity::to_int(1u)", "int"),
            ("clarity::to_uint(1)", "uint"),
            ("clarity::buff_to_uint_be(0x01)", "uint"),
            ("clarity::buff_to_int_le(0x01)", "int"),
            ("clarity::hash160(h)", "Buff<20>"),
            ("clarity::sha256(1u)", "Buff<32>"),
            ("clarity::sha512(-1)", "Buff<64>"),
            ("clarity::`sha512/256`(h)", "Buff<32>"),
            ("clarity::keccak256(0x)", "Buff<32>"),
            ("clarity::int_to_ascii(1u)", "Ascii<40>"),
            ("clarity::int_to_utf8(1)", "Utf8<40>"),
            ("clarity::`string-to-uint?`(\"1\")", "uint?"),
            ("clarity::`string-to-int?`(u\"1\")", "int?"),
            ("clarity::is_standard(tx.sender)", "bool"),
            ("clarity::`principal-of?`(k)", "Result<principal, uint>"),
            ("clarity::`secp256k1-recover?`(h, sig)", "Result<Buff<33>, uint>"),
            ("clarity::secp256k1_verify(h, sig, k)", "bool"),
            ("clarity::`contract-hash?`(.token)", "Result<Buff<32>, uint>"),
            ("clarity::`principal-destruct?`(tx.sender)", "Result<{ hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }, { hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }>"),
            ("clarity::`principal-construct?`(0x1a, clarity::hash160(k))", "Result<principal, { `error_code`: uint, value: principal? }>"),
            ("clarity::stx_account(tx.sender).locked", "uint"),
            ("clarity::`tx-sponsor?`", "principal?"),
            ("clarity::stacks_block_height + clarity::chain_id", "uint"),
            ("clarity::none", "_?"),
            // Generic rules of stacks-core.
            ("clarity::pow(2u, 3u) + clarity::sqrti(4u) + clarity::log2(4u) + clarity::xor(1u, 2u)", "uint"),
            ("clarity::bit_shift_left(1, 2u)", "int"),
            ("clarity::bit_and(1u, 2u, 3u)", "uint"),
            ("clarity::bit_not(1)", "int"),
            ("clarity::merge(t, { a: true, b: 0x01 })", "{ a: bool, b: Buff<1> }"),
            ("clarity::default_to(1u, some(2u))", "uint"),
            ("clarity::default_to(none, some(some(1u)))", "uint?"),
            ("clarity::`slice?`(\"abc\", 0u, 1u)", "Ascii<3>?"),
            ("clarity::`replace-at?`([1u, 2u], 0u, 3u)", "List<uint, 2>?"),
            ("clarity::`to-ascii?`(true)", "Result<Ascii<5>, uint>"),
            ("clarity::`to-ascii?`(1u)", "Result<Ascii<40>, uint>"),
            ("clarity::`to-ascii?`(0x0011)", "Result<Ascii<6>, uint>"),
            ("clarity::`to-ascii?`(tx.sender)", "Result<Ascii<170>, uint>"),
            ("clarity::`to-consensus-buff?`(1u)", "Buff<17>?"),
            ("clarity::unwrap_err_panic(err(1u))", "uint"),
            ("clarity::is_eq(1u, 2u, 3u)", "bool"),
            ("clarity::list(1u, 2u)", "List<uint, 2>"),
            ("clarity::element_at([1u], 0u)", "uint?"),
            ("clarity::index_of(\"abc\", \"b\")", "uint?"),
            // A special form or an unknown primitive is left to the lowering and to Clarinet.
            ("clarity::`as-max-len?`([1u], 2u)", "…"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        refused(&[
            ("readonly fn f(): int { return clarity::to_int(-1); }", "-1", "argument of `clarity::to-int`: expected uint, found int"),
            ("readonly fn f(d: Buff<17>): uint { return clarity::buff_to_uint_be(d); }", "d", "expected Buff<16>, found Buff<17>"),
            ("readonly fn f(): Buff<20> { return clarity::hash160(\"abc\"); }", "\"abc\"", "argument of `clarity::hash160`: expected Buff<1048576> or uint or int, found Ascii<3>"),
            ("readonly fn f(): Buff<32> { return clarity::`sha512/256`(); }", "clarity::`sha512/256`()", "`clarity::sha512/256` expects 1 argument, found 0"),
            ("readonly fn f(a: { x: uint }): { x: uint } { return clarity::merge(a, 1u); }", "1u", "`clarity::merge` merges two tuples, found uint"),
            ("readonly fn f(): uint { return clarity::pow(2u, -3); }", "-3", "`clarity::pow` expects operands of the same type: uint on one side, int here"),
            ("readonly fn f(): uint { return clarity::bit_shift_left(2u, -3); }", "-3", "shift amount of `clarity::bit-shift-left`: expected uint, found int"),
            ("readonly fn f(): uint { return clarity::default_to(1u, 2u); }", "2u", "expects an optional value (T?) as second argument, found uint"),
            ("readonly fn f(): Ascii<3>? { return clarity::`replace-at?`(\"abc\", 0u, \"de\"); }", "\"de\"", "replaces an element of type Ascii<1>, found Ascii<2>"),
            ("readonly fn f(): Result<Ascii<8>, uint> { return clarity::`to-ascii?`(\"ab\"); }", "\"ab\"", "converts an int, a uint, a bool, a principal, a buffer or a Utf8 string, found Ascii<2>"),
            ("readonly fn f(): bool { return clarity::is_eq(1u, 2u, -3); }", "-3", "`clarity::is-eq` compares values of different types: uint and int"),
            ("readonly fn f(): uint { return clarity::unwrap_err_panic(ok(1u)); }", "ok(1u)", "on a response that is always `ok(…)`"),
            ("readonly fn f(): Buff<20> { return clarity::sha256(0x00); }", "clarity::sha256(0x00)", "return type: `f` is declared to return Buff<20>, but this value is of type Buff<32>"),
        ]);
    }
    #[test]
    fn value_methods_of_v014_take_the_type_of_their_primitive() {
        let d = "state h: Buff<32> = 0x; state k: Buff<33> = 0x; state s: Ascii<8> = \"\"; \
                 state u: Utf8<3> = u\"\"; state r: Result<uint, int> = ok(1u); \
                 state o: Result<{ a: uint }, Buff<2>>? = none;";
        for (expr, expected) in [
            ("h.sha256()", "Buff<32>"),
            ("1u.hash160()", "Buff<20>"),
            ("(-1).keccak256()", "Buff<32>"),
            ("k.sha512()", "Buff<64>"),
            ("h.sha512_256()", "Buff<32>"),
            ("0x01.to_uint_le() + 0x0102.to_uint_be()", "uint"),
            ("0x01.to_int_le() + 0x01.to_int_be()", "int"),
            ("1u.to_int()", "int"),
            ("7.to_int()", "int"),
            ("(-1).to_uint()", "uint"),
            ("1u.to_ascii()", "Ascii<40>"),
            ("(-1).to_ascii()", "Ascii<40>"),
            ("true.to_ascii()", "Result<Ascii<5>, uint>"),
            ("tx.sender.to_ascii()", "Result<Ascii<170>, uint>"),
            ("0x0011.to_ascii()", "Result<Ascii<6>, uint>"),
            ("u.to_ascii()", "Result<Ascii<3>, uint>"),
            ("1.to_utf8()", "Utf8<40>"),
            ("s.parse_int()", "int?"),
            ("u.parse_uint()", "uint?"),
            ("4u.sqrt() + 8u.log2()", "uint"),
            ("(-4).sqrt()", "int"),
            ("tx.sender.is_standard()", "bool"),
            ("contract.caller.destruct()", "Result<{ hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }, { hash_bytes: Buff<20>, name: Ascii<40>?, version: Buff<1> }>"),
            // `r.ok()` and `r.err()`: the side read, as an optional.
            ("r.ok()", "uint?"),
            ("r.err()", "int?"),
            ("r.err()!", "int"),
            ("r.ok() ?? 2u", "uint"),
            ("r.err() ?? 2", "int"),
            ("(o ?? err(0x)).ok()", "{ a: uint }?"),
            ("err(1u).err()!", "uint"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        refused(&[
            ("readonly fn f(p: principal): Buff<32> { return p.sha256(); }", "p", "`.sha256()` applies to a buffer, an int or a uint, found principal; a principal is hashed through its encoding: `to_consensus_buff(p)!.sha256()`"),
            ("readonly fn f(b: Buff<17>): uint { return b.to_uint_le(); }", "b", "`.to_uint_le()` applies to a buffer of at most 16 bytes, found Buff<17>; the maximum length of the value (17) exceeds the declared bound (16)"),
            ("readonly fn f(i: int): int { return i.to_int(); }", "i", "`.to_int()` applies to a uint, found int: it is already an int"),
            ("readonly fn f(s: Ascii<4>): int { return s.to_int(); }", "s", "`.to_int()` applies to a uint, found Ascii<4>; to read a number from a string: `s.parse_int()`"),
            ("readonly fn f(n: uint): uint { return n.to_uint(); }", "n", "`.to_uint()` applies to an int, found uint: it is already a uint"),
            ("readonly fn f(n: uint): int? { return n.parse_int(); }", "n", "`.parse_int()` applies to a string (Ascii or Utf8), found uint; to convert a uint: `n.to_int()`"),
            ("readonly fn f(n: int): uint? { return n.parse_uint(); }", "n", "`.parse_uint()` applies to a string (Ascii or Utf8), found int; to convert an int: `n.to_uint()`"),
            ("readonly fn f(s: Ascii<4>): Result<Ascii<4>, uint> { return s.to_ascii(); }", "s", "`.to_ascii()` applies to an int, a uint, a bool, a principal, a buffer or a Utf8 string, found Ascii<4>: it is already an Ascii string"),
            ("readonly fn f(s: Utf8<4>): Utf8<40> { return s.to_utf8(); }", "s", "`.to_utf8()` applies to an int or a uint, found Utf8<4>: it is already a Utf8 string"),
            ("readonly fn f(b: Buff<2>): uint { return b.sqrt(); }", "b", "`.sqrt()` applies to an int or a uint, found Buff<2>"),
            ("readonly fn f(b: Buff<2>): bool { return b.is_standard(); }", "b", "`.is_standard()` applies to a principal, found Buff<2>"),
            ("readonly fn f(n: uint): Buff<2> { return n.sha256(); }", "n.sha256()", "return type: `f` is declared to return Buff<2>, but this value is of type Buff<32>"),
            // `r.ok()`, `r.err()`: a Result, and the types the lowering needs.
            ("readonly fn f(o: uint?): uint? { return o.ok(); }", "o", "`.ok()` applies to a Result, found uint?; an optional value is read with `??`, `?`, `!` or `match`"),
            ("private fn g(): Result<uint, uint> { return ok(1u); } readonly fn f(): uint? { return g().ok(); }", "g()", "`.ok()` on a value of type Result<uint, _>: it is always `ok(…)`, the type of its error is undetermined and Clarity cannot type the `match` that `.ok()` is written with; extract the value with `!`"),
            ("private fn g(): Result<uint, uint> { return ok(1u); } readonly fn f(): uint { return g().err()!; }", "g()", "`.err()` on a value of type Result<uint, _>: it is always `ok(…)`, there is no error to read"),
            ("private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): uint? { return g().err(); }", "g()", "`.err()` on a value of type Result<_, uint>: it is always `err(…)`, the type of its value is undetermined and Clarity cannot type the `match` that `.err()` is written with; extract the error with `g().err()!`"),
            ("private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): uint { return g().err() ?? 0u; }", "g()", "Clarity cannot type the `match` that `.err()` is written with"),
            ("private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): uint { if let err(e) = g() { return e; } else { return 0u; } }", "g()", "extract the error with `g().err()!`"),
        ]);
        // Under `!` and `?? return`, only the error type is needed: `unwrap-err-panic` and
        // `unwrap-err!` type a response that is always `err(…)`.
        accepted(&[
            "private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): uint { return g().err()!; }",
            "private fn g(): Result<uint, uint> { return err(1u); } readonly fn f(): Result<uint, uint> { let e = g().err() ?? return err(7u); return ok(e); }",
        ]);
    }
    #[test]
    fn roots_of_v014_take_the_signature_of_their_primitive() {
        let d = "state h: Buff<32> = 0x; state k: Buff<33> = 0x; state sig: Buff<65> = 0x; \
                 state r: Buff<64> = 0x; state e: Buff<32> = 0x;";
        for (expr, expected) in [
            ("secp256k1.verify(h, sig, k)", "bool"),
            ("secp256k1.recover(h, sig)", "Result<Buff<33>, uint>"),
            ("secp256k1.decompress(k)", "Result<Buff<65>, uint>"),
            ("secp256r1.verify(h, r, k)", "bool"),
            ("ed25519.verify(0x01, r, e)", "bool"),
            (
                "bitcoin.tx_output(0x00, 0)",
                "Result<{ amount: uint, script: Buff<1024>, txid: Buff<32> }, uint>",
            ),
            ("bitcoin.verify_merkle_proof(h, h, 0, 1, [h])", "bool"),
            ("contract.hash(.token)", "Result<Buff<32>, uint>"),
            (
                "principal.construct(0x1a, 0x00)",
                "Result<principal, { `error_code`: uint, value: principal? }>",
            ),
            (
                "principal.construct(0x1a, 0x00, \"a\")",
                "Result<principal, { `error_code`: uint, value: principal? }>",
            ),
            ("principal.of(k)", "Result<principal, uint>"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        refused(&[
            ("readonly fn f(d: Buff<32>, s: Buff<66>, k: Buff<33>): bool { return secp256k1.verify(d, s, k); }", "s", "argument of `secp256k1.verify`: expected Buff<65>, found Buff<66>"),
            ("readonly fn f(d: Buff<32>, s: Buff<65>, k: Buff<33>): bool { return secp256r1.verify(d, s, k); }", "s", "argument of `secp256r1.verify`: expected Buff<64>, found Buff<65>"),
            ("readonly fn f(n: uint): bool { return contract.hash(n).is_ok(); }", "n", "argument of `contract.hash`: expected principal, found uint"),
            ("readonly fn f(raw: Buff<4>): bool { return bitcoin.tx_output(raw, -1).is_ok(); }", "-1", "argument of `bitcoin.tx_output`: expected uint, found int"),
            ("readonly fn f(n: Ascii<41>): bool { return principal.construct(0x1a, 0x00, n).is_ok(); }", "n", "expected Ascii<40>, found Ascii<41>"),
        ]);
    }
    #[test]
    fn bitwise_operators_and_powers_take_the_types_of_clarity() {
        let d = "state u: uint = 0; state i: int = 0; state n: uint = 0;";
        for (expr, expected) in [
            ("u & 1 | u ^ 2", "uint"),
            ("i & -1 | i ^ 2", "int"),
            ("~u", "uint"),
            ("~i", "int"),
            ("u << 2 >> n", "uint"),
            ("i << 127", "int"),
            ("u ** 2 ** n", "uint"),
            ("i ** 3", "int"),
            ("2 ** 126", "int"),
            ("2u ** 127", "uint"),
            ("u & 1 == 0", "bool"),
            ("(1 << 3) + u", "uint"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        accepted(&[
            // A literal next to a uint, or wanted as one by the context, is a uint.
            "readonly fn f(): uint { return 1 << 8; }",
            "const MAX: uint = 2 ** 127; readonly fn f(): uint { return MAX; }",
            "state s: int = 1; public fn f(n: uint): Result<bool, uint> { s <<= n; s |= 4; s ^= -1; s >>= 3; return ok(true); }",
        ]);
        refused(&[
            ("readonly fn f(p: bool, q: bool): bool { return p & q; }", "p", "`&` expects integers (int or uint), found bool; for booleans, `&&`"),
            ("readonly fn f(p: bool, q: bool): bool { return p | q; }", "p", "for booleans, `||`"),
            ("readonly fn f(p: bool, q: bool): bool { return p ^ q; }", "p", "for booleans, `!=`, their exclusive or"),
            ("readonly fn f(x: uint, y: int): uint { return x & y; }", "y", "`&` expects operands of the same type: uint on one side, int here; convert with `y.to_uint()`"),
            ("readonly fn f(p: bool): bool { return ~p; }", "p", "`~` expects an integer (int or uint), found bool; for the negation of a bool, `!`"),
            ("readonly fn f(x: uint): bool { return !x; }", "x", "`!` expects a bool, found uint; compare explicitly, for example `x > 0u`; for the bitwise not of an integer, `~x`"),
            ("readonly fn f(x: uint, n: int): uint { return x << n; }", "n", "shift amount of `<<`: expected uint, found int; convert with `n.to_uint()`"),
            ("readonly fn f(x: uint): uint { return x >> -1; }", "-1", "shift amount of `>>`: expected uint, found int; a negative literal cannot be a uint"),
            ("readonly fn f(x: int, n: uint): int { return x ** n; }", "n", "`**` expects operands of the same type: int on one side, uint here; convert with `n.to_int()`"),
            ("readonly fn f(b: Buff<2>): uint { return b | 1; }", "b", "`|` expects integers (int or uint), found Buff<2>"),
            ("state s: bool = true; public fn f(): Result<bool, uint> { s |= true; return ok(true); }", "s", "`s |= …`: `|=` applies to a numeric state variable (int or uint), but `s` is declared bool"),
            ("state s: uint = 1; public fn f(n: int): Result<bool, uint> { s <<= n; return ok(true); }", "n", "shift amount of `s <<= …`: expected uint, found int"),
            ("state s: uint = 1; public fn f(n: int): Result<bool, uint> { s &= n; return ok(true); }", "n", "`s &= …`: the state variable is declared uint, but this value is of type int"),
        ]);
    }
    #[test]
    fn every_evaluated_primitive_is_typed_by_the_registry_or_by_a_rule() {
        // Functions whose typing rule is generic in stacks-core: implemented in `native_on`.
        let rules = [
            "*",
            "+",
            "-",
            "/",
            "<",
            "<=",
            ">",
            ">=",
            "append",
            "begin",
            "bit-and",
            "bit-not",
            "bit-or",
            "bit-shift-left",
            "bit-shift-right",
            "bit-xor",
            "concat",
            "default-to",
            "element-at",
            "element-at?",
            "err",
            "index-of",
            "index-of?",
            "is-eq",
            "is-err",
            "is-none",
            "is-ok",
            "is-some",
            "len",
            "list",
            "log2",
            "merge",
            "mod",
            "ok",
            "pow",
            "principal-construct?",
            "print",
            "replace-at?",
            "slice?",
            "some",
            "sqrti",
            "to-ascii?",
            "to-consensus-buff?",
            "try!",
            "unwrap!",
            "unwrap-err!",
            "unwrap-err-panic",
            "unwrap-panic",
            "xor",
        ];
        let table = registry();
        let json: Value = serde_json::from_str(include_str!("primitives.json")).unwrap();
        for row in json["entries"].as_array().unwrap() {
            let name = row["clarity_name"].as_str().unwrap();
            let typed = table.contains_key(name);
            match (row["kind"].as_str().unwrap(), row["args"].as_str().unwrap()) {
                ("keyword", _) => {
                    assert!(typed || name == "none", "keyword without a type: {name}")
                }
                ("function", "evaluated") => assert!(
                    typed != rules.contains(&name),
                    "{name}: either a signature in the registry or a rule, not both, not neither"
                ),
                _ => assert!(!typed, "{name}: special form, typed by its Lucid construct"),
            }
        }
    }
    #[test]
    fn asset_scopes_give_a_result_the_response_of_their_body_included() {
        let d = "token coin: Fungible; token art: NonFungible<uint>;";
        for (expr, expected) in [
            ("as contract { true }", "Result<bool, uint>"),
            ("as contract with stx(1u) { stx.transfer(1u, contract.self, tx.sender)!; 2u }", "Result<uint, uint>"),
            ("as contract with ft(coin, 1u), nft(art, [1u]), staking(1u), pox { print(1u); }", "Result<bool, uint>"),
            ("restrict assets of tx.sender with ft(.token, \"coin\", 1u), nft(.art, \"*\", [0x01]) { none }", "Result<_?, uint>"),
            ("as contract with all_assets_unsafe { as contract { 1u }! }", "Result<uint, uint>"),
            // A body that ends with a response (v0.18, step 18c): the block gives it in `ok`.
            ("as contract { ok(true) }", "Result<Result<bool, _>, uint>"),
            ("restrict assets of tx.sender { coin.mint(1u, tx.sender) }", "Result<Result<bool, uint>, uint>"),
            ("as contract { stx.transfer(1u, contract.self, tx.sender) }!", "Result<bool, uint>"),
            ("as contract { as contract { 1u } }", "Result<Result<uint, uint>, uint>"),
        ] {
            assert_eq!(ty_in(d, expr), expected, "{expr}");
        }
        let with = |body: &str| format!("{d} {body}");
        // Where the body was meant to propagate its error, the hint names its end: a value of the
        // block refused where the one that the body would give then is admitted, and a statement
        // that leaves the response of the body.
        let hint = "the body of `as contract` ends with a response, which the block gives as its \
                    value: to propagate its error, ";
        for (body, underlined, message) in [
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { ok(true) }; }", "as contract with stx(a) { ok(true) }",
             "return type: `f` is declared to return Result<bool, uint>, but this value is of type Result<Result<bool, _>, uint>; the ok value must be of type bool, this one is of type Result<bool, _>; the body of `as contract` ends with `ok(…)`, which the block gives as its value: end the body with the value alone, `true`".to_owned()),
            ("public fn f(a: uint): Result<bool, uint> { return restrict assets of tx.sender { coin.mint(a, tx.sender) }; }", "restrict assets of tx.sender { coin.mint(a, tx.sender) }",
             "; the body of `restrict assets` ends with a response, which the block gives as its value: to propagate its error, end the body with `coin.mint(…)?`".to_owned()),
            ("public fn f(a: uint, c: bool): Result<bool, uint> { return as contract { if c { ok(true) } else { err(a) } }; }", "as contract { if c { ok(true) } else { err(a) } }",
             format!("{hint}follow the response that ends the body with `?`")),
            ("public fn f(a: uint): Result<bool, uint> { as contract with stx(a) { stx.transfer(a, contract.self, tx.sender) }?; return ok(true); }", "as contract with stx(a) { stx.transfer(a, contract.self, tx.sender) }?",
             format!("ignored response: this statement returns a Result<bool, uint> that nothing handles. Clarity refuses a response left in the middle of a block: handle it with `?`, `?? return e`, `!`, `match` or `let _ = …;`. The {}end the body with `stx.transfer(…)?`", &hint[4..])),
            ("public fn f(r: Result<bool, uint>): Result<bool, uint> { as contract { r } ?? return err(1u); return ok(true); }", "as contract { r } ?? return err(1u)",
             format!("`let _ = …;`. The {}end the body with `r?`", &hint[4..])),
            ("public fn f(a: uint): Result<bool, uint> { let x: bool = as contract { coin.mint(a, tx.sender) }!; return ok(x); }", "as contract { coin.mint(a, tx.sender) }!",
             format!("`x` is annotated bool, but this value is of type Result<bool, uint>; handle the response with `?`, `?? return e`, `!` or `match`; {hint}end the body with `coin.mint(…)?`")),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(true) { true }; }", "true", "argument `amount` of allocation `stx`: expected uint, found bool".to_owned()),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with ft(coin, -1) { true }; }", "-1", "argument `amount` of allocation `ft`: expected uint, found int".to_owned()),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with ft(a, \"coin\", 1u) { true }; }", "a", "argument `contract` of allocation `ft`: expected principal, found uint".to_owned()),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with nft(art, a) { true }; }", "a", "argument `ids` of allocation `nft`: expected a list of identifiers, found uint; for a single token: `[id]`".to_owned()),
            ("public fn f(a: uint): Result<bool, uint> { return restrict assets of a { true }; }", "a", "owner of `restrict assets of`: expected principal, found uint".to_owned()),
            ("public fn f(a: uint): Result<bool, uint> { return as contract with stx(a) { a }; }", "as contract with stx(a) { a }", "return type: `f` is declared to return Result<bool, uint>, but this value is of type Result<uint, uint>".to_owned()),
            ("public fn f(a: uint): Result<bool, bool> { as contract { true }?; return ok(true); }", "as contract { true }?", "`?` propagates an error of type uint".to_owned()),
        ] {
            let found = diagnostics(&with(body));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(&message), "{body} : {}", found[0].1);
        }
        // No hint where the response of the body is not what is refused: the error of the block,
        // or a value that the body would not give either.
        for body in [
            "public fn f(a: uint): Result<bool, bool> { return as contract { coin.mint(a, tx.sender) }; }",
            "public fn f(a: uint): Result<uint, uint> { return as contract { coin.mint(a, tx.sender) }; }",
            "public fn f(a: uint): Result<bool, bool> { return as contract { coin.mint(a, tx.sender) }?; }",
        ] {
            let found = diagnostics(&with(body));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert!(!found[0].1.contains("the body of"), "{body} : {}", found[0].1);
        }
    }
    #[test]
    fn trait_methods_are_typed_by_their_declaration() {
        let d = "trait feed { fn get_price(asset: uint): Result<uint, uint>; fn describe(): Result<{ name: Ascii<8> }, bool>; }
                 clarity { (define-trait raw-feed ((get-raw (uint (optional principal)) (response {price: uint, at: uint} uint)))) }";
        let types = inferred(
            &[
                d,
                "public fn price(f: Trait<feed>): Result<uint, uint> { return f.get_price(1u); }
                 public fn bound(f: Trait<feed>): Result<uint, uint> { let same = f; let p = same.get_price(1u)?; return ok(p + 1u); }
                 public fn named(f: Trait<feed>): Result<Ascii<8>, bool> { return ok(f.describe()?.name); }
                 public fn raw(f: Trait<raw_feed>): Result<uint, uint> { return ok(f.get_raw(1u, none)?.price); }
                 public fn maybe(f: Trait<feed>?): Result<uint, uint> { return match f { some(known) => known.get_price(1u), none => err(0u) }; }
                 readonly fn address(f: Trait<feed>): principal { return contract.of(f); }",
            ]
            .concat(),
            &["price", "bound", "named", "raw", "maybe", "address"],
        );
        assert_eq!(
            types,
            [
                "Result<uint, uint>",
                "Result<uint, uint>",
                "Result<Ascii<8>, bool>",
                "Result<uint, uint>",
                "Result<uint, uint>",
                "principal"
            ]
        );
        let with = |body: &str| format!("{d} {body}");
        for (body, underlined, message) in [
            ("public fn f(t: Trait<feed>): Result<uint, uint> { return t.get_price(true); }", "true", "argument `asset` of `t.get_price`: expected uint, found bool"),
            ("public fn f(t: Trait<feed>): Result<uint, uint> { return t.get_price(); }", "t.get_price()", "`t.get_price` expects 1 argument (asset: uint), found 0"),
            ("public fn f(t: Trait<feed>): Result<uint, uint> { return t.describe(); }", "t.describe()", "but this value is of type Result<{ name: Ascii<8> }, bool>"),
            ("public fn f(t: Trait<raw_feed>): Result<uint, uint> { return ok(t.get_raw(1u, tx.sender)?.price); }", "tx.sender", "argument `arg2` of `t.get_raw`: expected principal?, found principal; a present value is written `some(…)`"),
            ("private fn g(t: Trait<feed>): principal { return contract.of(t); } readonly fn f(who: principal): principal { return g(who); }", "who", "argument `t` of `g`: expected Trait<feed>, found principal"),
        ] {
            let found = diagnostics(&with(body));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
        // A contract literal may stand for a trait: Clarinet checks that it implements it.
        accepted(&[&with(
            "private fn g(t: Trait<feed>): principal { return contract.of(t); } readonly fn f(): principal { return g(.oracle); }",
        )]);
    }
    fn known() -> Externals {
        let mut known = Externals::default();
        let token = "(define-trait sip-010 ((transfer (uint principal principal (optional (buff 34))) (response bool uint)) (get-name () (response (string-ascii 32) uint))))
                     (define-public (mint (amount uint) (to principal)) (ok true))
                     (define-read-only (get-info (id uint)) {id: id, tags: (list \"a\")})";
        known
            .contracts
            .insert("token".to_owned(), Interface::from_clarity(token));
        // A Lucid contract of the project, checked before the ones that call it.
        let (_, vault) = module(
            "const LOCKED = err(9u);
             public fn deposit(amount: uint): Result<uint, uint> { require(amount > 0u, LOCKED); return ok(amount); }
             readonly fn label(): Ascii<16> { return \"vault\"; }
             readonly fn owner(): principal? { return none; }
             private fn hidden(): uint { return 1u; }",
        );
        let mut interface = Interface::from_module(&vault);
        interface.signatures = check(&vault, None).signatures;
        interface.ready = true;
        known
            .contracts
            .insert("example".to_owned(), Some(interface));
        known
    }
    #[test]
    fn calls_to_other_contracts_use_their_typed_interface() {
        let known = known();
        let types = inferred_with(
            "import { sip_010 as Sip } from .token;
             const VAULT = .example;
             const SAME = VAULT;
             public fn a(): Result<uint, uint> { return .example.deposit(1u); }
             private fn b(): Ascii<16> { return VAULT.label(); }
             private fn c(): principal? { return SAME.owner(); }
             public fn d(t: Trait<Sip>, to: principal): Result<bool, uint> { return t.transfer(1u, tx.sender, to, none); }
             public fn e(t: Trait<Sip>): Result<Ascii<32>, uint> { return t.get_name(); }
             public fn f(to: principal): Result<bool, uint> { .token.mint(1u, to)?; return ok(true); }
             readonly fn g(): uint { return clarity<uint> { (get id (contract-call? .token get-info u1)) }; }",
            Some(&known),
            &["VAULT", "a", "b", "c", "d", "e", "f"],
        );
        assert_eq!(
            types,
            [
                "principal",
                "Result<uint, uint>",
                // The type inferred from the body of `label`, not its declaration.
                "Ascii<5>",
                "_?",
                "Result<bool, uint>",
                "Result<Ascii<32>, uint>",
                // The error of a Clarity dependency is not read from its body.
                "Result<bool, …>",
            ]
        );
        for (body, underlined, message) in [
            ("public fn f(): Result<uint, uint> { return .example.deposit(true); }", "true", "argument `amount` of `.example.deposit`: expected uint, found bool"),
            ("public fn f(): Result<uint, uint> { return .example.deposit(); }", ".example.deposit()", "`.example.deposit` expects 1 argument (amount: uint), found 0"),
            ("const VAULT = .example; private fn f(): uint { return VAULT.label(); }", "VAULT.label()", "return type: `f` is declared to return uint, but this value is of type Ascii<5>"),
            ("public fn f(to: principal): Result<bool, uint> { return .token.mint(true, to); }", "true", "argument `amount` of `.token.mint`: expected uint, found bool"),
            ("public fn f(to: principal): Result<bool, uint> { .token.mint(1u, to); return ok(true); }", ".token.mint(1u, to)", "ignored response"),
            ("import { sip_010 as Sip } from .token; public fn f(t: Trait<Sip>, to: principal): Result<bool, uint> { return t.transfer(1u, tx.sender, to); }", "t.transfer(1u, tx.sender, to)", "`t.transfer` expects 4 arguments (arg1: uint, arg2: principal, arg3: principal, arg4: Buff<34>?), found 3"),
        ] {
            let found = diagnostics_with(body, Some(&known));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
        // The result of a read-only function of a Clarity dependency is left to Clarinet,
        // and so is every call to a contract that is not known.
        for body in [
            "readonly fn f(): uint { return .token.get_info(1u); }",
            "readonly fn f(): bool { return .token.get_info(1u).id; }",
            "public fn f(): Result<bool, uint> { return .elsewhere.anything(1u, true); }",
            "readonly fn f(): uint { return as contract { .elsewhere.read() }!; }",
        ] {
            let found = diagnostics_with(body, Some(&known));
            assert!(found.is_empty(), "{body} : {found:?}");
        }
    }
    // A Clarity dependency typed by its interface (v0.15): its results are known, its types are
    // shown in Lucid spelling, and a return-type error names the field that differs.
    #[test]
    fn an_interface_types_a_clarity_dependency_in_lucid_terms() {
        let source = "(define-public (reg (bond-index uint)) (ok {amount-ustx: u1, lockup: {kind: \"aa\", count: u1}, sats-total: u3}))
                      (define-read-only (get-x) u5)";
        let json: Value = serde_json::from_str(r#"{"functions":[
            {"name":"reg","access":"public","args":[{"name":"bond-index","type":"uint128"}],"outputs":{"type":{"response":{"ok":{"tuple":[
                {"name":"amount-ustx","type":"uint128"},
                {"name":"lockup","type":{"tuple":[{"name":"count","type":"uint128"},{"name":"kind","type":{"string-ascii":{"length":2}}}]}},
                {"name":"sats-total","type":"uint128"}]},"error":"uint128"}}}},
            {"name":"get-x","access":"read_only","args":[],"outputs":{"type":"uint128"}}]}"#).unwrap();
        let mut known = Externals::default();
        let typed = Interface::from_clarity(source)
            .unwrap()
            .typed_by(Interface::from_contract_interface(&json).unwrap())
            .unwrap();
        known.contracts.insert("dep".to_owned(), Some(typed));
        let types = inferred_with(
            "readonly fn a(): uint { return .dep.get_x(); }
             public fn b(): Result<uint, uint> { let r = .dep.reg(1u)?; return ok(r.sats_total); }",
            Some(&known),
            &["a", "b"],
        );
        assert_eq!(types, ["uint", "Result<uint, uint>"]);
        let record =
            "{ amount_ustx: uint, lockup: { count: uint, kind: Ascii<2> }, sats_total: uint }";
        for (body, underlined, message) in [
            // The parameters and the fields of an external type in Lucid spelling.
            ("readonly fn f(): bool { return .dep.get_x(); }", ".dep.get_x()", "return type: `f` is declared to return bool, but this value is of type uint".to_owned()),
            ("public fn f(): Result<bool, uint> { return .dep.reg(); }", ".dep.reg()", "`.dep.reg` expects 1 argument (bond_index: uint), found 0".to_owned()),
            ("public fn f(): Result<uint, uint> { let r = .dep.reg(true)?; return ok(r.sats_total); }", "true", "argument `bond_index` of `.dep.reg`: expected uint, found bool".to_owned()),
            ("public fn f(): Result<uint, uint> { return .dep.reg(1u); }", ".dep.reg(1u)", format!("return type: `f` is declared to return Result<uint, uint>, but this value is of type Result<{record}, uint>; the ok value must be of type uint, this one is of type {record}")),
            // The first field that differs, the other fields elided.
            (
                "type R = { amount_ustx: uint, lockup: { count: uint, kind: Ascii<2> }, sats_total: int };
                 public fn f(): Result<R, uint> { return .dep.reg(1u); }",
                ".dep.reg(1u)",
                "return type: `f` is declared to return Result<{ amount_ustx: uint, lockup: { count: uint, kind: Ascii<2> }, sats_total: int }, uint>, but this value is of type Result<{ …, sats_total: uint }, uint>: its field `sats_total` is of type uint, where int is declared".to_owned(),
            ),
            (
                "public fn f(): Result<{ amount_ustx: uint, lockup: { count: uint, kind: Ascii<1> }, sats_total: uint }, uint> { return .dep.reg(1u); }",
                ".dep.reg(1u)",
                "but this value is of type Result<{ …, lockup: { …, kind: Ascii<2> }, … }, uint>: its field `lockup.kind` is of type Ascii<2>, where Ascii<1> is declared".to_owned(),
            ),
            (
                "public fn f(): Result<{ amount_ustx: bool, lockup: { count: uint, kind: Ascii<2> }, sats_total: uint }?, uint> { let r = .dep.reg(1u)?; return ok(some(r)); }",
                "ok(some(r))",
                "but this value is of type Result<{ amount_ustx: uint, … }?, _>: its field `amount_ustx` is of type uint, where bool is declared".to_owned(),
            ),
            // Tuples whose fields differ by their names are both written whole, as before.
            (
                "readonly fn f(): { amount_ustx: uint }? { return some({ total: 1u }); }",
                "some({ total: 1u })",
                "return type: `f` is declared to return { amount_ustx: uint }?, but this value is of type { total: uint }?".to_owned(),
            ),
        ] {
            let found = diagnostics_with(body, Some(&known));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(&message), "{body} : {}", found[0].1);
        }
        // An exit value is told the same way.
        let found = diagnostics_with(
            "const E = err({ a: true, b: 1u }); public fn f(c: bool): Result<bool, { a: bool, b: int }> { require(c, E); return ok(true); }",
            None,
        );
        assert!(
            found[0].1.ends_with("but this value is of type Result<_, { …, b: uint }>: its field `b` is of type uint, where int is declared"),
            "{found:?}"
        );
    }
    #[test]
    fn a_contract_checked_too_early_reports_what_it_misses() {
        let mut known = Externals::default();
        let (_, other) = module("readonly fn read(): uint { return 1u; }");
        known
            .contracts
            .insert("other".to_owned(), Some(Interface::from_module(&other)));
        let (_, caller) = module("readonly fn f(): uint { return .other.read() + 1u; }");
        let typed = check(&caller, Some(&known));
        assert_eq!(typed.missing, ["other"]);
        assert!(typed.errors.is_empty());
    }
    #[test]
    fn a_readonly_function_does_nothing_clarity_counts_as_a_write() {
        let storage = "map seen: Map<principal, uint>; state total: uint = 0; \
                       token coin: Fungible; token art: NonFungible<uint>; \
                       trait feed { fn price(a: uint): Result<uint, uint>; }";
        let cases: Vec<(String, &str, &str)> = [
            ("readonly fn f(w: principal): bool { return seen.set(w, 1u); }", "seen.set(w, 1u)", "writes to map `seen`, but `f` is declared readonly"),
            ("readonly fn f(w: principal): bool { return seen.delete(w); }", "seen.delete(w)", "deletes from map `seen`"),
            ("readonly fn f(w: principal): Result<bool, uint> { return coin.burn(1u, w); }", "coin.burn(1u, w)", "burns token `coin`"),
            ("readonly fn f(w: principal): Result<bool, uint> { return art.transfer(1u, tx.sender, w); }", "art.transfer(1u, tx.sender, w)", "transfers token `art`"),
            ("readonly fn f(): Result<bool, uint> { return stx.burn(1u, tx.sender); }", "stx.burn(1u, tx.sender)", "burns STX"),
            ("readonly fn f(w: principal): Result<bool, uint> { return clarity::`stx-transfer?`(1u, tx.sender, w); }", "clarity::`stx-transfer?`(1u, tx.sender, w)", "`` clarity::`stx-transfer?`(1u, tx.sender, w) `` transfers STX"),
            // A branch never taken writes all the same: the check reads the code, not a run.
            ("readonly fn f(): bool { if false { total = 1u; } return true; }", "total = 1u", "`total = …` writes a state variable"),
            ("private fn g(): bool { total = 2u; return true; } readonly fn f(): bool { return g(); }", "g()", "`g()` writes: `g` (line 1) writes state variable `total` at line 1"),
            ("private fn h(): bool { return seen.insert(tx.sender, 1u); } private fn g(): bool { return h(); } readonly fn f(): bool { return g(); }", "g()", "`g` (line 1) calls `h` (line 1), which inserts into map `seen` at line 1"),
            ("public fn g(n: uint): Result<uint, uint> { total = n; return ok(n); } readonly fn f(): Result<uint, uint> { return g(1u); }", "g(1u)", "`g` (line 1) writes state variable `total`"),
            ("private fn g(n: uint): bool { total = n; return true; } readonly fn f(xs: List<uint, 2>): List<bool, 2> { return xs.map(g); }", "xs.map(g)", "`xs.map(g)` writes: `g` (line 1)"),
            ("private fn g(n: uint): bool { total = n; return true; } readonly fn f(xs: List<uint, 2>): List<uint, 2> { return xs.filter(g); }", "xs.filter(g)", "`xs.filter(g)` writes"),
            ("readonly fn f(p: Trait<feed>): Result<uint, uint> { return p.price(1u); }", "p.price(1u)", "calls a contract through a trait, but `f` is declared readonly"),
            ("private fn g(p: Trait<feed>): Result<uint, uint> { let q = p; return q.price(1u); } readonly fn f(p: Trait<feed>): Result<uint, uint> { return g(p); }", "g(p)", "`g` (line 1) calls a contract through a trait at line 1"),
            ("readonly fn f(): uint { return clarity<uint> { (begin (map-delete seen tx-sender) u1) }; }", "(map-delete seen tx-sender)", "deletes from map `seen`"),
            ("readonly fn f(p: Trait<feed>): Result<uint, uint> { return clarity<Result<uint, uint>> { (contract-call? p price u1) }; }", "(contract-call? p price u1)", "calls a contract through `p`"),
            ("clarity { (define-private (bump) (ok (var-set total u1))) } readonly fn f(): Result<bool, uint> { return bump(); }", "bump()", "`bump` (line 1) writes state variable `total` at line 1"),
        ]
        .iter()
        .map(|(body, at, message)| (format!("{storage} {body}"), *at, *message))
        .collect();
        for (body, underlined, message) in &cases {
            let found = diagnostics(body);
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, *underlined, "{body} : {}", found[0].1);
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
        // Each write of a readonly function is reported, where it is written.
        let body = format!("{storage} readonly fn f(w: principal): bool {{ total = 1u; seen.set(w, 2u); return seen.delete(w); }}");
        let found: Vec<String> = diagnostics(&body).into_iter().map(|d| d.0).collect();
        assert_eq!(found, ["total = 1u", "seen.set(w, 2u)", "seen.delete(w)"]);
        // What Clarity reads as read-only: reads, `print`, a function of the contract whose
        // body writes nothing (public included), a read-only callback, an asset block whose body
        // writes nothing, a function that writes but is not called from a readonly one, and
        // constants and initial values, which need not be read-only.
        let accepted: Vec<String> = [
            "readonly fn f(w: principal): uint { print(w); return (seen[w] ?? 0u) + total + coin.balance_of(w) + stx.balance_of(w); }",
            "public fn g(): Result<uint, uint> { return ok(total); } readonly fn f(): Result<uint, uint> { return g(); }",
            "readonly fn g(n: uint): uint { return n + total; } readonly fn f(xs: List<uint, 2>): List<uint, 2> { return xs.map(g); }",
            "readonly fn f(): Result<uint, uint> { return as contract with stx(1u) { total }; }",
            "readonly fn f(w: principal): Result<uint, uint> { return restrict assets of w with stx(1u) { total }; }",
            "private fn g(): bool { total = 1u; return true; } public fn f(): Result<bool, uint> { return ok(g()); } readonly fn h(): uint { return total; }",
            "private fn g(): bool { total = 1u; return true; } state ready: bool = g(); const DONE = seen.set(tx.sender, 1u); readonly fn f(): bool { return ready && DONE; }",
            "readonly fn f(): uint { return clarity<uint> { (begin (print u1) (var-get total)) }; }",
        ]
        .iter()
        .map(|body| format!("{storage} {body}"))
        .collect();
        accepted
            .iter()
            .for_each(|body| assert!(diagnostics(body).is_empty(), "{body}"));
        // Calls of other contracts: only a read-only function, named by a contract literal.
        let known = known();
        for (body, underlined, message) in [
            ("readonly fn f(): Result<uint, uint> { return .example.deposit(1u); }", ".example.deposit(1u)", "calls public function `deposit` of `.example`"),
            ("const VAULT = .example; readonly fn f(): Ascii<16> { return VAULT.label(); }", "VAULT.label()", "import the contract, `import example from .example;`, and call `example.label(…)`"),
            ("import { sip_010 as Sip } from .token; readonly fn f(t: Trait<Sip>): Result<Ascii<32>, uint> { return t.get_name(); }", "t.get_name()", "through a trait"),
        ] {
            let found = diagnostics_with(body, Some(&known));
            assert_eq!(found.len(), 1, "{body} : {found:?}");
            assert_eq!(found[0].0, underlined, "{body}");
            assert!(found[0].1.contains(message), "{body} : {}", found[0].1);
        }
        for body in [
            "readonly fn f(): Ascii<16> { return .example.label(); }",
            "readonly fn f(): bool { return .token.get_info(1u).id == 1u; }",
            "readonly fn f(): uint { return clarity<uint> { (get id (contract-call? .token get-info u1)) }; }",
        ] {
            let found = diagnostics_with(body, Some(&known));
            assert!(found.is_empty(), "{body} : {found:?}");
        }
    }
    #[test]
    fn what_the_checker_does_not_know_is_left_to_clarinet() {
        accepted(&[
            // Unknown names are reported by the lowering.
            "readonly fn f(): uint { return missing + 1u; }",
            "readonly fn f(): uint { return missing(1u) + nothing.len(); }",
            "readonly fn f(a: Missing): uint { return a.field + 1u; }",
            // Native blocks: the annotation bounds the type.
            "readonly fn f(): uint { return clarity<uint> { (+ u1 u2) } + 1u; }",
            "readonly fn f(xs: List<uint, 4>): List<uint, 2> { return clarity<List<uint, 4>> { (filter odd xs) }; }",
            "readonly fn f(): Buff<2> { return clarity<Buff<8>?> { (some 0x01) } ?? 0x0102; }",
            "readonly fn f(): Result<uint, uint> { let r = clarity<Result<uint, uint>> { (ok u1) }; return ok(r? + 1u); }",
            "readonly fn f(t: { a: uint }): uint { return clarity<{ a: uint, b: Buff<4>? }> { (merge t {b: none}) }.a; }",
            "clarity { (define-private (helper (a uint)) (+ a u1)) (define-constant RAW (list u1)) }
             readonly fn f(): uint { return helper(1u) + RAW.len(); }",
            "clarity { (define-public (raw-call) (ok u1)) } public fn f(): Result<uint, bool> { let v = raw_call() ?? return err(false); return ok(v); }",
            // Special forms keep their Clarity position.
            "readonly fn f(xs: List<uint, 4>): List<uint, 4> { return clarity<List<uint, 4>> { (map inc xs) }; }",
            // A trait compared with a principal, two different traits: Clarinet decides.
            "trait a { fn m(): Result<bool, uint>; } trait b { fn m(): Result<bool, uint>; }
             private fn g(t: Trait<a>): bool { return true; } readonly fn f(t: Trait<b>): bool { return g(t); }",
        ]);
        // The value of a native block is refused only where its annotation is.
        refused(&[
            (
                "readonly fn f(): bool { return clarity<uint> { u1 }; }",
                "clarity<uint> { u1 }",
                "`f` is declared to return bool, but this value is of type uint",
            ),
            (
                "readonly fn f(): uint { return clarity<uint?> { none }; }",
                "clarity<uint?> { none }",
                "the value is optional",
            ),
            (
                "readonly fn f(): uint { return clarity<{ a: uint }> { {a: u1} }.b; }",
                "b",
                "unknown field `b`",
            ),
        ]);
        // What is written `clarity<T>` only bounds the type: lengths and undetermined sides
        // are not compared.
        assert_eq!(
            ty("clarity<List<Buff<8>, 4>> { (list 0x01) }"),
            "List<Buff<8>, 4>"
        );
        accepted(&[
            "private fn g(xs: List<Buff<2>, 1>): uint { return 1u; } readonly fn f(): uint { return g(clarity<List<Buff<8>, 4>> { (list 0x01) }); }",
            "private fn g(o: int?): uint { return 1u; } readonly fn f(): uint { return g(clarity<uint?> { none }); }",
        ]);
    }
    #[test]
    fn clarity_type_signatures_are_read() {
        let read = |text: &str| {
            let closed = format!("{text}\n}}");
            let forms = crate::lexer::Lexer::new(&closed).native_forms(0).unwrap();
            clarity_type(&forms[0]).to_string()
        };
        for (clarity, lucid) in [
            ("uint", "uint"),
            ("(buff 20)", "Buff<20>"),
            ("(string-ascii 8)", "Ascii<8>"),
            ("(string-utf8 8)", "Utf8<8>"),
            ("(list 10 (optional principal))", "List<principal?, 10>"),
            ("(response bool uint)", "Result<bool, uint>"),
            ("(tuple (b int) (a uint))", "{ a: uint, b: int }"),
            ("{a: uint, b: (buff 2)}", "{ a: uint, b: Buff<2> }"),
            (
                "{ a:uint,b : (optional {c: bool}) }",
                "{ a: uint, b: { c: bool }? }",
            ),
            ("<sip-010>", "Trait<sip-010>"),
            (
                "(response (list 2 {id: uint}) (string-ascii 4))",
                "Result<List<{ id: uint }, 2>, Ascii<4>>",
            ),
            // Anything else is left unknown.
            ("(buff)", "…"),
            ("(future-type 3)", "…"),
            ("{a uint}", "…"),
        ] {
            assert_eq!(read(clarity), lucid, "{clarity}");
        }
    }
    #[test]
    fn diagnostics_are_sorted_and_reported_once_per_place() {
        let found = diagnostics(
            "readonly fn g(a: uint): uint { return a + -1; }
             readonly fn f(a: uint, b: bool): uint { let x = a + b; return x ?? true; }",
        );
        let places: Vec<&str> = found.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(places, ["-1", "b"]);
    }
    #[test]
    fn the_interface_lists_what_clarinet_lists() {
        let (_, module) = module(
            "const LIMIT = 10u; state total: uint = 0u; map m: Map<principal, { a: uint }>;
             token coin: Fungible; token art: NonFungible<Buff<4>>;
             public fn pay(amount_paid: uint): Result<bool, uint> { return ok(amount_paid > LIMIT); }
             readonly fn read(): Ascii<8> { return \"abc\"; }
             private fn helper(): uint? { return none; }",
        );
        let interface = check(&module, None).interface;
        assert_eq!(
            interface.to_string(),
            r#"{"contract":"example","functions":[{"access":"private","args":[],"name":"helper","outputs":{"type":{"optional":"none"}}},{"access":"public","args":[{"name":"amount-paid","type":"uint128"}],"name":"pay","outputs":{"type":{"response":{"error":"none","ok":"bool"}}}},{"access":"read_only","args":[],"name":"read","outputs":{"type":{"string-ascii":{"length":3}}}}],"fungible_tokens":[{"name":"coin"}],"maps":[{"key":"principal","name":"m","value":{"tuple":[{"name":"a","type":"uint128"}]}}],"non_fungible_tokens":[{"name":"art","type":{"buffer":{"length":4}}}],"variables":[{"access":"constant","name":"LIMIT","type":"uint128"},{"access":"variable","name":"total","type":"uint128"}]}"#
        );
        // A function of a `clarity` block: its parameters as its Clarity names them (v0.17, step
        // 17e, found on the sBTC token of mainnet), a name without a Lucid spelling included.
        let (_, block) = self::module(
            "clarity {
                 (define-private (each (individual-transfer uint) (getRaw uint) (to uint)) to)
             }",
        );
        let interface = check(&block, None).interface;
        let names: Vec<&str> = interface["functions"][0]["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["individual-transfer", "getRaw", "to"]);
    }
}
