use crate::diagnostics::ARITY;
use crate::docs::{self, Mode};
use crate::names::{self, Externals, Interface};
use crate::typer::Typed;
use crate::types::Ty;
use crate::{ast::*, clarity::*};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Value,
    State,
    Map,
    Ft,
    Nft,
    Function,
    Trait,
    // A contract imported by name: never emitted, each use is the contract literal.
    Contract,
}
// The roles of the definitions that an unknown value may have meant (v0.14, step 14b-3): any
// that a name reads as a value, a map or a token before `[…]` or a method, an imported contract.
const VALUES: &[Role] = &[
    Role::Value,
    Role::State,
    Role::Map,
    Role::Ft,
    Role::Nft,
    Role::Contract,
];
impl Role {
    fn label(self) -> &'static str {
        match self {
            Role::Value => "constant",
            Role::State => "state variable",
            Role::Map => "map",
            Role::Ft | Role::Nft => "token",
            Role::Function => "function",
            Role::Trait => "trait",
            Role::Contract => "contract",
        }
    }
    fn kind(self) -> &'static str {
        match self {
            Role::Value => "a constant",
            Role::State => "a state variable",
            Role::Map => "a map",
            Role::Ft | Role::Nft => "a token",
            Role::Function => "a function",
            Role::Trait => "a trait",
            Role::Contract => "a contract",
        }
    }
}
// A contract-level definition, under its published Clarity name in `Lower::globals`.
struct Symbol {
    role: Role,
    source: String,
    at: At,
    // The Lucid spelling a reference has to repeat; `None` for a definition of a `clarity`
    // block, which any spelling whose conversion is its name designates (names.rs, `find`).
    lucid: Option<String>,
    // Declared in the source, or brought by an import.
    origin: Origin,
}
impl Symbol {
    // How a diagnostic names it: "the state variable `total` (line 4)", "the imported
    // contract `coin` (line 1)", "the constant `BASE` of `limits.luc` (line 2), copied because
    // the imported constant `LIMIT` uses it".
    fn described(&self, line: usize) -> String {
        match &self.origin {
            Origin::Imported { .. } => format!(
                "the imported {} `{}` (line {line})",
                self.role.label(),
                self.source
            ),
            Origin::Hidden { from, by, kinds } => format!(
                "the {} {from}, copied because the imported {} `{by}` uses it",
                kinds.0, kinds.1
            ),
            _ => format!("the {} `{}` (line {line})", self.role.label(), self.source),
        }
    }
}
// A parameter or a binding, under the key of its Lucid spelling (`Name::key`). `interface`
// names the trait of a `Trait<I>` parameter, so that its methods are resolved against the
// real ones.
#[derive(Clone)]
struct Local {
    source: String,
    published: String,
    interface: Option<String>,
    at: At,
    parameter: bool,
}
impl Local {
    fn label(&self) -> &'static str {
        if self.parameter {
            "parameter"
        } else {
            "binding"
        }
    }
}
type Locals = BTreeMap<String, Local>;
enum Target {
    Local(Local),
    Global(String, Role),
}
enum Step {
    Value(Form),
    Bind(At, String, Form),
    // A statement whose continuing branch receives the rest of a terminal block: the existing
    // guard `if c { …; return x; }` (`(if c (begin … x) rest)`), and S1 of the v0.11. With no
    // continuing branch, the statement is the value of the block and the rest is dropped.
    Split(Box<dyn FnOnce(VecDeque<Form>) -> Form>),
}
// A branch of a statement lowered in a terminal block: done (it returns), or open to the rest
// of the block, which it continues with.
enum Part {
    Done(Form),
    Rest(Box<dyn FnOnce(VecDeque<Form>) -> Form>),
}
// The test of a statement lowered: the condition or the subject, the pattern and the Clarity
// names an `if let` or a `match` binds, and the scopes of the two blocks.
struct Opened {
    test: Form,
    names: Option<(Pattern, String, String)>,
    first: Locals,
    second: Locals,
}
// Where a block stands, which decides what `return` can mean at its end (R1 of the v0.11).
#[derive(Clone, Copy, PartialEq)]
enum Pos {
    // Its value is the result of the function: the body, a branch of a terminal `if` or
    // `match`, the exit value of a guard.
    Terminal,
    // Its value is ignored: a branch of an `if`, `if let` or `match` used as a statement.
    Instruction,
    // Its value is read: by a `let`, an argument, an operand, a condition, the body of an asset
    // scope… Clarity has no value "never": `return` cannot end it.
    Value,
}
// Folds the steps of a block around what follows them.
fn fold(steps: Vec<Step>, mut tail: VecDeque<Form>) -> VecDeque<Form> {
    for s in steps.into_iter().rev() {
        match s {
            Step::Value(v) => tail.push_front(v),
            Step::Split(join) => {
                let rest = std::mem::take(&mut tail);
                tail.push_back(join(rest))
            }
            Step::Bind(at, n, v) => {
                let binding = list(at, vec![atom(at, n), v]);
                // Rule L (v0.13): when the rest is a single `let`, the binding joins it, as
                // Clarity 7 binds in order: `(let ((a x)) (let ((b y)) body…))` is
                // `(let ((a x) (b y)) body…)`, with the same evaluations, exits and names. A
                // statement between the two leaves two forms, S1 an `if` or a `match`, and a
                // `let` in the value of a binding is not the rest: no binding moves past them.
                if let [only] = tail.make_contiguous() {
                    if let Some(bindings) = let_bindings(only) {
                        bindings.insert(0, binding);
                        // The merged `let` stands where the first binding is written.
                        only.at = at;
                        only.range = None;
                        if let Body::List(v) = &mut only.body {
                            v[0].at = at;
                            v[1].at = at;
                        }
                        continue;
                    }
                }
                let mut args = vec![list(at, vec![binding])];
                args.extend(tail.drain(..));
                tail.push_back(app(at, "let", args))
            }
        }
    }
    tail
}
// The bindings of a form `(let (…) body…)`.
fn let_bindings(f: &mut Form) -> Option<&mut Vec<Form>> {
    let Body::List(v) = &mut f.body else {
        return None;
    };
    match v.as_mut_slice() {
        [head, Form {
            body: Body::List(bindings),
            ..
        }, _, ..]
            if matches!(&head.body, Body::Atom(h) if h == "let") =>
        {
            Some(bindings)
        }
        _ => None,
    }
}
// Where a block that never ends leaves the function: its `return`, or the first one of the
// statement whose branches all return.
fn exit_at(b: &Block) -> At {
    match (b.returns, b.stmts.last()) {
        (Some(at), _) => at,
        (None, Some(Stmt::If(cond))) => exit_at(&cond.then),
        _ => b.tail.at,
    }
}
// Whether the statement binds a name over what follows it in its block.
fn binds(b: &Block) -> bool {
    b.stmts.iter().any(|s| matches!(s, Stmt::Let(..)))
}
// The binding a branch of a statement introduces when it is a name of the source: the rest of
// the block cannot move inside it, Clarity forbids shadowing (limit 5 of the v0.11).
fn named(n: Option<&Name>) -> bool {
    n.is_some_and(|n| !n.placeholder())
}
// The branches of a statement that continue (open blocks, a missing `else`), each with
// whether it binds a name of the source.
fn continuing(cond: &Cond, out: &mut Vec<bool>) {
    let (first, second) = match &cond.test {
        Test::Bool(_) => (None, None),
        Test::Let { binding, other, .. } => (Some(binding), other.as_ref()),
    };
    if cond.then.end == End::Open {
        out.push(named(first));
    }
    match &cond.otherwise {
        None => out.push(false),
        Some(Else::Block(b)) => {
            if b.end == End::Open {
                out.push(named(second));
            }
        }
        Some(Else::If(next)) => continuing(next, out),
    }
}
const UNREAD_RETURN: &str = "Clarity has no value `never`: exit before with a guard \
    `if c { return e; }` or write `x ?? return e`";
const RETURN_IN_ASSET_SCOPE: &str =
    "return is not accepted at the end of the body of `as contract` \
    or `restrict assets`: the value of the body is wrapped in ok(…) and does not leave the \
    function. Write the value of the body without return. To leave the function from the body: \
    a guard `if c { return e; }`, require(c, e), x? or x ?? return e";
const EXIT_OUTSIDE_FUNCTION: &str = "`?? return` exits a function: \
    it is not accepted in a declaration";
const LAZY_EXIT_UNKNOWN: &str = "`?? return`: the type of this value is not known to the \
    compiler (result of a function of a Clarity dependency or of a clarity block), which \
    therefore cannot reserve the exit value for the none or err(…) case. Yet it calls a \
    function, writes or can fail: it would be evaluated even for some(…) or ok(…). Give an \
    exit value without effect (constant, literal, err(…) of a constant), or handle the \
    value with a terminal `match`";
// What receives an assignment, for the diagnostics of a place that does not.
const ASSIGNABLE: &str = "Only a state variable (`x = v;`, `x += v;`) or a map entry \
    (`m[k] = v;`) receives an assignment";
// `{ ...base, a: { ...base.a, b: value } }`: the value of `base` with the field at `path`
// replaced, as a spread.
fn spread(base: &str, path: &[String], value: &str) -> String {
    match path {
        [] => value.to_owned(),
        [first, rest @ ..] => format!(
            "{{ ...{base}, {first}: {} }}",
            spread(&format!("{base}.{first}"), rest, value)
        ),
    }
}
// A name for a binding or a declaration that Clarity reserves: what to write instead.
const RENAMED_NATIVES: &[(&str, &str)] = &[
    ("len", "length"),
    ("list", "items"),
    ("get", "value"),
    ("fold", "total"),
    ("filter", "kept"),
    ("print", "message"),
    ("concat", "joined"),
    ("append", "appended"),
    ("merge", "merged"),
    ("hash160", "digest"),
    ("sha256", "digest"),
    ("sha512", "digest"),
    ("keccak256", "digest"),
    ("pow", "power"),
    ("sqrti", "root"),
    ("log2", "logarithm"),
    ("not", "negated"),
    ("and", "both"),
    ("or", "either"),
    ("xor", "flipped"),
    ("begin", "start"),
    ("tuple", "record"),
    ("is-eq", "equal"),
    ("to-int", "signed"),
    ("to-uint", "unsigned"),
    ("tx-sender", "sender"),
    ("contract-caller", "caller"),
    ("block-height", "height"),
    ("stx-liquid-supply", "liquid_supply"),
];
// How a contract or a trait of a path is written: as the contract publishes it, capitals
// included (names.rs, `path_writing`, step 17h).
fn path_writing(real: &str) -> String {
    names::path_writing(real)
}
// Context values `root.field`: Lucid spelling and Clarity keyword.
pub const CONTEXT: &[(&str, &str, &str)] = &[
    ("tx", "sender", "tx-sender"),
    ("tx", "sponsor", "tx-sponsor?"),
    ("contract", "caller", "contract-caller"),
    ("contract", "self", "current-contract"),
    ("block", "height", "stacks-block-height"),
    ("block", "time", "stacks-block-time"),
    ("block", "burn_height", "burn-block-height"),
    ("block", "tenure_height", "tenure-height"),
    ("chain", "id", "chain-id"),
    ("chain", "is_mainnet", "is-in-mainnet"),
    ("chain", "is_regtest", "is-in-regtest"),
    ("stx", "liquid_supply", "stx-liquid-supply"),
];
// Context functions `root.method(parameters)`: Lucid spelling, Clarity function, parameters.
pub const CONTEXT_CALLS: &[(&str, &str, &str, &str)] = &[
    (
        "stx",
        "transfer",
        "stx-transfer?",
        "amount, sender, recipient",
    ),
    (
        "stx",
        "transfer_memo",
        "stx-transfer-memo?",
        "amount, sender, recipient, memo",
    ),
    ("stx", "burn", "stx-burn?", "amount, sender"),
    ("stx", "balance_of", "stx-get-balance", "who"),
    ("stx", "account", "stx-account", "who"),
    ("contract", "of", "contract-of", "target"),
    // v0.14 (group B): the code hash of a contract, the signatures, Bitcoin, principals.
    ("contract", "hash", "contract-hash?", "principal"),
    (
        "secp256k1",
        "verify",
        "secp256k1-verify",
        "message_hash, signature, public_key",
    ),
    (
        "secp256k1",
        "recover",
        "secp256k1-recover?",
        "message_hash, signature",
    ),
    (
        "secp256k1",
        "decompress",
        "secp256k1-decompress?",
        "public_key",
    ),
    (
        "secp256r1",
        "verify",
        "secp256r1-verify",
        "message_hash, signature, public_key",
    ),
    (
        "ed25519",
        "verify",
        "ed25519-verify",
        "message, signature, public_key",
    ),
    (
        "bitcoin",
        "tx_output",
        "get-bitcoin-tx-output?",
        "tx_bytes, vout",
    ),
    (
        "bitcoin",
        "verify_merkle_proof",
        "verify-merkle-proof",
        "leaf_hash, root_hash, tx_index, tx_count, sibling_hashes",
    ),
    (
        "principal",
        "construct",
        "principal-construct?",
        "version, hash_bytes[, name]",
    ),
    ("principal", "of", "principal-of?", "public_key"),
];
// Blocks read at a height (v0.12): `block.info(height).time` is `(get-stacks-block-info? time
// height)`. Lucid spelling of the family, Clarity function, parameter. `block.info(height)`
// alone is no value: Clarity reads one property at a time, and charges each read.
pub type Family = (&'static str, &'static str, &'static str);
pub const BLOCK_FAMILIES: &[Family] = &[
    ("info", "get-stacks-block-info?", "height"),
    ("tenure_info", "get-tenure-info?", "height"),
    ("burn_info", "get-burn-block-info?", "burn_height"),
];
// A property that a family reads, from the registry (`properties`): its Lucid spelling, its
// Clarity name, and the Lucid type of its value, which the family returns as an optional.
pub struct Property {
    pub lucid: String,
    pub clarity: String,
    pub typing: String,
}
// The properties of a Clarity function of `BLOCK_FAMILIES`, in the order of their names.
pub fn properties(function: &str) -> &'static [Property] {
    static TABLE: OnceLock<BTreeMap<String, Vec<Property>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let registry: Value =
            serde_json::from_str(include_str!("primitives.json")).expect("bundled registry");
        let mut out = BTreeMap::new();
        for row in registry["entries"].as_array().unwrap() {
            let Some(listed) = row["properties"].as_object() else {
                continue;
            };
            let found = listed
                .iter()
                .map(|(clarity, typing)| Property {
                    lucid: clarity.replace('-', "_"),
                    clarity: clarity.clone(),
                    typing: typing.as_str().expect("property type").to_owned(),
                })
                .collect();
            out.insert(row["clarity_name"].as_str().unwrap().to_owned(), found);
        }
        out
    });
    table.get(function).map_or(&[], Vec::as_slice)
}
// The family that `block.<family>` names, as written in `block.info(h).time`, and its name.
pub fn block_family(target: &Expr) -> Option<(&Name, &'static Family)> {
    match &target.kind {
        ExprKind::Member(base, family)
            if !family.exact && matches!(&base.kind, ExprKind::Namespace(r) if r == "block") =>
        {
            let row = BLOCK_FAMILIES.iter().find(|row| row.0 == family.text)?;
            Some((family, row))
        }
        _ => None,
    }
}
// The properties of a family, for a message, and the one to suggest: `time` when it has one.
fn property_list(family: &Family) -> (String, &'static str) {
    let all = properties(family.1);
    let list = all
        .iter()
        .map(|p| p.lucid.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let suggested = all
        .iter()
        .find(|p| p.lucid == "time")
        .or(all.first())
        .map_or("", |p| p.lucid.as_str());
    (list, suggested)
}
// `from_consensus_buff<T>` on a type that holds a trait reference (verified in simnet, Clarinet
// 4.3.0: none for a contract that implements the trait, bare or in an optional, a tuple, a
// list or a Result; only the values without a contract, none, [] or err(…), decode).
fn undecodable(held: &str) -> String {
    format!(
        "`from_consensus_buff` cannot decode a Trait<I> (here `{held}`): Clarity accepts the \
         type, but returns none for every value that holds a contract. To decode a contract \
         principal, write `from_consensus_buff<principal>(…)`"
    )
}
// Methods of the tokens and maps of the contract: role, Lucid spelling, Clarity function.
const STORAGE_METHODS: &[(Role, &str, &str)] = &[
    (Role::Ft, "mint", "ft-mint?"),
    (Role::Ft, "balance_of", "ft-get-balance"),
    (Role::Ft, "transfer", "ft-transfer?"),
    (Role::Ft, "total_supply", "ft-get-supply"),
    (Role::Ft, "burn", "ft-burn?"),
    (Role::Nft, "burn", "nft-burn?"),
    (Role::Nft, "owner_of", "nft-get-owner?"),
    (Role::Nft, "transfer", "nft-transfer?"),
    (Role::Nft, "mint", "nft-mint?"),
    (Role::Map, "set", "map-set"),
    (Role::Map, "insert", "map-insert"),
    (Role::Map, "delete", "map-delete"),
];
// The row whose Lucid spelling `n` repeats, among `rows` (spelling, row). The standard library
// is written one way, in snake_case (v0.11): a spelling that differs only by case or separators
// (`balanceOf`) is refused with the one to write. `shown` puts a spelling in its context.
fn written<T>(
    n: &Name,
    rows: impl IntoIterator<Item = (&'static str, T)>,
    shown: &dyn Fn(&str) -> String,
) -> Result<Option<T>> {
    let mut close = None;
    for (lucid, row) in rows {
        if n.exact {
            continue;
        }
        if lucid == n.text {
            return Ok(Some(row));
        }
        if names::key(lucid) == names::key(&n.text) {
            close = Some(lucid);
        }
    }
    match close {
        Some(lucid) => fail_on(
            &n,
            format!(
                "`{}`: write `{}` (the standard library is written one way only, \
                 in snake_case)",
                shown(&n.text),
                shown(lucid)
            ),
        ),
        None => Ok(None),
    }
}
// Methods of a value `x.method(parameters)`: the receiver is the first Clarity argument.
pub const VALUE_METHODS: &[(&str, &str, &str)] = &[
    ("is_some", "is-some", ""),
    ("is_none", "is-none", ""),
    ("is_ok", "is-ok", ""),
    ("is_err", "is-err", ""),
    ("len", "len", ""),
    ("index_of", "index-of?", "item"),
    ("concat", "concat", "other"),
    ("append", "append", "item"),
    ("element_at", "element-at?", "index"),
    ("slice", "slice?", "from, to"),
    ("replace_at", "replace-at?", "index, item"),
    // v0.14 (group B): hashes, conversions, integers and principals.
    ("sha256", "sha256", ""),
    ("hash160", "hash160", ""),
    ("keccak256", "keccak256", ""),
    ("sha512", "sha512", ""),
    ("sha512_256", "sha512/256", ""),
    ("to_uint_le", "buff-to-uint-le", ""),
    ("to_uint_be", "buff-to-uint-be", ""),
    ("to_int_le", "buff-to-int-le", ""),
    ("to_int_be", "buff-to-int-be", ""),
    ("to_int", "to-int", ""),
    ("to_uint", "to-uint", ""),
    // On a number; on any other value, `to-ascii?` (`ascii`).
    ("to_ascii", "int-to-ascii", ""),
    ("to_utf8", "int-to-utf8", ""),
    ("parse_int", "string-to-int?", ""),
    ("parse_uint", "string-to-uint?", ""),
    ("sqrt", "sqrti", ""),
    ("log2", "log2", ""),
    ("is_standard", "is-standard", ""),
    ("destruct", "principal-destruct?", ""),
];
// `r.ok()` and `r.err()` (v0.14): the value or the error of a Result, as an optional. They
// lower according to their use: `(unwrap-err-panic r)` for `r.err()!`, `(unwrap-err! r e)` for
// `r.err() ?? return e`, a `match` otherwise.
pub const SIDE_METHODS: &[(&str, &str, &str)] = &[("ok", "match", ""), ("err", "match", "")];
// `x.to_ascii()`: `int-to-ascii` on an int or a uint (`5u` gives "5"), `to-ascii?` on any other
// value, whose text it builds (`u5` would give "u5"). One name, as the operation means the
// same: the text of the value.
pub fn ascii(receiver: &Ty) -> Option<&'static str> {
    match receiver.shape().0 {
        Ty::Int | Ty::Uint => Some("int-to-ascii"),
        Ty::Unknown => None,
        _ => Some("to-ascii?"),
    }
}
// The Clarity function of a binary operator of Lucid, `^` aside (`xor` or `bit-xor`).
fn operator(op: &str) -> &str {
    match op {
        "==" => "is-eq",
        "&&" => "and",
        "||" => "or",
        "%" => "mod",
        "&" => "bit-and",
        "|" => "bit-or",
        "^" => "xor",
        "<<" => "bit-shift-left",
        ">>" => "bit-shift-right",
        "**" => "pow",
        s => s,
    }
}
// `ok` or `err` after a value, without backticks: the methods `r.ok()` and `r.err()`, whatever
// the receiver (no function of a contract can be named so). `Some(true)` for `err`.
fn side_method(base: &Expr, method: &Name) -> Option<bool> {
    if method.exact || matches!(base.kind, ExprKind::Namespace(_)) {
        return None;
    }
    match method.text.as_str() {
        "ok" => Some(false),
        "err" => Some(true),
        _ => None,
    }
}
// `r.ok()` or `r.err()` as written: the Result, and whether its error is read.
pub fn side_call(e: &Expr) -> Option<(&Expr, bool)> {
    let ExprKind::Call(target, args) = &e.kind else {
        return None;
    };
    let ExprKind::Member(base, method) = &target.kind else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    side_method(base, method).map(|err| (base.as_ref(), err))
}
// `form` followed by `unwrap-panic` when it reads an asset block whose body ends with a response
// (`Lower::operand`): the content of `(some r)`, which is always there.
fn carry(at: At, carried: bool, form: Form) -> Form {
    if carried {
        app(at, "unwrap-panic", vec![form])
    } else {
        form
    }
}
// Whether a value method applies to a receiver of type `ty`, for the list that a diagnostic
// gives; `None` when the type is not known.
fn applies(method: &str, ty: &Ty) -> Option<bool> {
    use Ty::*;
    let shape = ty.shape().0;
    let sequence = matches!(shape, List(..) | Buff(_) | Ascii(_) | Utf8(_));
    let number = matches!(shape, Int | Uint);
    Some(match shape {
        Unknown | No => return None,
        _ => match method {
            "is_some" | "is_none" => matches!(shape, Optional(_)),
            "is_ok" | "is_err" | "ok" | "err" => matches!(shape, Response(..)),
            "append" => matches!(shape, List(..)),
            "sha256" | "hash160" | "keccak256" | "sha512" | "sha512_256" => {
                number || matches!(shape, Buff(_))
            }
            "to_uint_le" | "to_uint_be" | "to_int_le" | "to_int_be" => matches!(shape, Buff(_)),
            "to_int" => matches!(shape, Uint),
            "to_uint" => matches!(shape, Int),
            "to_ascii" => {
                number || matches!(shape, Bool | Principal | Contract(_) | Buff(_) | Utf8(_))
            }
            "to_utf8" | "sqrt" | "log2" => number,
            "parse_int" | "parse_uint" => matches!(shape, Ascii(_) | Utf8(_)),
            "is_standard" | "destruct" => matches!(shape, Principal | Contract(_)),
            _ => sequence,
        },
    })
}
// Methods of a sequence that apply a function of the contract, given by its name:
// `xs.map(f, ys)` is `(map f xs ys)`, `xs.filter(f)` is `(filter f xs)`, `xs.fold(f, init)`
// is `(fold f xs init)`. Lucid spelling, Clarity function, parameters.
pub const SEQUENCE_FUNCTIONS: &[(&str, &str, &str)] = &[
    ("map", "map", "f, …sequences"),
    ("filter", "filter", "f"),
    ("fold", "fold", "f, initial"),
];
// `xs.as_max_len(20)` is `(as-max-len? xs u20)`: the bound is a literal, read by Clarity
// when the contract is analysed.
pub const AS_MAX_LEN: (&str, &str, &str) = ("as_max_len", "as-max-len?", "bound");
// The bound of `as_max_len`: an integer literal, with or without the suffix `u`, that fits
// the length of a Clarity sequence type.
pub fn literal_bound(e: &Expr) -> Option<u32> {
    match &e.kind {
        ExprKind::Literal(text) => text.strip_prefix('u').unwrap_or(text).parse().ok(),
        _ => None,
    }
}
// The methods of a value, as the diagnostics list them: those that apply to its type when it
// is known, all of them otherwise.
fn value_methods(receiver: &Ty) -> String {
    methods(receiver)
        .iter()
        .map(|(name, parameters)| format!("{name}({parameters})"))
        .collect::<Vec<_>>()
        .join(", ")
}
// The methods of a value of type `receiver`, and their parameters: those that apply to its type
// when it is known, all of them otherwise (also the completion of the language server).
pub fn methods(receiver: &Ty) -> Vec<(&'static str, &'static str)> {
    VALUE_METHODS
        .iter()
        .chain(SIDE_METHODS)
        .chain(SEQUENCE_FUNCTIONS)
        .chain(std::iter::once(&AS_MAX_LEN))
        .filter(|row| applies(row.0, receiver) != Some(false))
        .map(|row| (row.0, row.2))
        .collect()
}
// The methods of a map or a token of the contract (`kind` as the index of the names says it:
// `map`, `fungible`, `nonfungible`), for the completion of the language server.
pub fn storage_methods(kind: &str) -> Vec<&'static str> {
    let role = match kind {
        "map" => Role::Map,
        "fungible" => Role::Ft,
        "nonfungible" => Role::Nft,
        _ => return vec![],
    };
    STORAGE_METHODS
        .iter()
        .filter(|row| row.0 == role)
        .map(|row| row.1)
        .collect()
}
// Allowances of `as contract with …` and `restrict assets of … with …`: Lucid spelling,
// Clarity form, parameters.
const ALLOWANCES: &[(&str, &str, &str)] = &[
    ("stx", "with-stx", "amount"),
    ("ft", "with-ft", "contract, name, amount"),
    ("nft", "with-nft", "contract, name, ids"),
    ("stacking", "with-stacking", "amount"),
    ("staking", "with-staking", "amount"),
    ("pox", "with-pox", ""),
    ("all_assets_unsafe", "with-all-assets-unsafe", ""),
];
// The engine refuses a longer list (`MAX_ALLOWANCES`).
const MAX_ALLOWANCES: usize = 128;
// A token name as `with-ft` and `with-nft` read it: a Clarity name of at most 128
// characters, or `*` for every token of the contract. Any other one aborts the transaction.
// Whether Clarity `version` reserves the primitive of `row` (src/primitives.json): `removed_in`
// is the first version without it.
fn reserved_in(row: &Value, version: u8) -> bool {
    let version = u64::from(version);
    row["introduced_in"].as_u64().unwrap_or(1) <= version
        && row["removed_in"]
            .as_u64()
            .is_none_or(|removed| version < removed)
}
fn token_name(text: &str) -> bool {
    text == "*"
        || (text.len() <= 128
            && text.starts_with(|c: char| c.is_ascii_alphabetic())
            && text
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_!?+<>=/*".contains(&c)))
}
fn arity(parameters: &str) -> usize {
    parameters.split(", ").filter(|p| !p.is_empty()).count()
}
// The number of arguments a function takes, from its parameters: at least those before `[`,
// at most all of them (`version, hash_bytes[, name]`).
fn arities(parameters: &str) -> (usize, usize) {
    match parameters.split_once('[') {
        Some((required, optional)) => {
            let required = arity(required);
            let optional = arity(optional.trim_start_matches(", ").trim_end_matches(']'));
            (required, required + optional)
        }
        None => (arity(parameters), arity(parameters)),
    }
}
fn plural(count: usize) -> String {
    format!("{count} argument{}", if count == 1 { "" } else { "s" })
}
fn sequence(mut forms: VecDeque<Form>) -> Form {
    if forms.len() == 1 {
        forms.pop_front().unwrap()
    } else {
        app(forms[0].at, "begin", forms.into())
    }
}
fn is_atom(f: &Form, text: &str) -> bool {
    matches!(&f.body, Body::Atom(t) if t == text)
}
// A1 (v0.19): a statement `if c { … }` whose other branch is `true`, missing or empty, is `(and
// c …)`, as hand-written Clarity writes an `and` for its effect. `(if c x true)` and `(and c x)`
// evaluate `c`, then `x` only when `c` is `true`, and abort in the same way; `x` is a `bool`,
// its block ending with `true`, an `asserts!`, a `var-set` or a `map-set` (F3), or `(try! x)`
// of a `bool` (E8). They differ only in their value when `c` is `false`, `true` against
// `false`, and the value of a statement is never read: a block goes on after it, at least with
// its value, and the `if` of an `else if` gives the value of its statement. Its mirror `(if c
// true x)`, for `if c { } else { … }`, is `(or c x)`, which has its value too. A condition `(and
// a b)` takes `x` as its last operand, `(or a b)` likewise (rule C). `and` and `or` cost 31
// `runtime` units, `if` 168, in the costs of epoch 4.1.
fn effect(form: Form) -> Form {
    let Body::List(v) = &form.body else {
        return form;
    };
    // A branch kept that is a literal, `(and c true)` or `(or c true)`, would be an operand
    // that Clarinet flags (`noop`): the `if` stays.
    if v.len() != 4 || !is_atom(&v[0], "if") {
        form
    } else if is_atom(&v[3], "true") && !literal(&v[2]) {
        joined(form, "and", 2)
    } else if is_atom(&v[2], "true") && !literal(&v[3]) {
        joined(form, "or", 3)
    } else {
        form
    }
}
fn literal(f: &Form) -> bool {
    is_atom(f, "true") || is_atom(f, "false")
}
// `(if c a b)` as `(op c x)`, `x` its item `kept`, `a` or `b`, the operands of a condition `(op
// …)` joined (rule C).
fn joined(form: Form, op: &str, kept: usize) -> Form {
    let at = form.at;
    let Body::List(mut v) = form.body else {
        unreachable!("an `if`")
    };
    let branch = v.swap_remove(kept);
    let test = v.swap_remove(1);
    Lower::join(at, op, test, branch)
}
// A name that is not known while compiling: one written with hyphens is already a
// Clarity name, any other gets its conversion.
pub fn unresolved(n: &Name) -> String {
    if n.exact || n.text.contains('-') {
        n.text.clone()
    } else {
        names::publish(&n.text)
    }
}
// The names that the doc comments of a contract can name, and what each publishes (v0.13): a
// name, and the members of a struct or a trait, under the name of their owner.
#[derive(Default)]
struct Published {
    names: BTreeMap<String, String>,
    members: BTreeMap<String, (String, BTreeMap<String, String>)>,
}
impl Published {
    fn resolve(&self, name: &str) -> Option<String> {
        match name.split_once('.') {
            Some((base, member)) => {
                let (owner, members) = self.members.get(base)?;
                Some(format!("{owner}.{}", members.get(member)?))
            }
            None => self.names.get(name).cloned(),
        }
    }
}
#[derive(Clone)]
pub struct Output {
    pub program: Document,
    pub probe: Document,
    // The simnet copy of a contract with tests (v0.20, analysis.rs), which Clarinet checks and
    // the build writes in its place in `build/`; `program` stays the Clarity to publish.
    pub simnet: Option<Simnet>,
    // The function bodies nested beyond what the simnet of Clarinet deploys.
    pub deep: Vec<Deep>,
    // The keyword of `init { … }`, when its forms are the only code that the contract runs at
    // deployment, no `clarity` block running any (v0.18): where an exit that stops the
    // deployment in Clarinet's check stands (clarinet.rs, `stopped`).
    pub init: Option<At>,
    // The libraries whose functions the contract copies (v0.23), after its text in the source
    // (ast.rs, `Module::segments`): where an error of Clarinet in a copy stands.
    pub segments: Vec<TestFile>,
    // Each name of the source that the lowering resolved, by its position, and the position of
    // the declaration it designates (v0.14, step 14b-7): what the tests check the index of the
    // names (index.rs) against.
    #[cfg(test)]
    pub resolved: Vec<(At, At)>,
}
// A function body that the simnet of Clarinet 4.3.0 cannot deploy (clarity.rs, SIMNET_DEPTH):
// the source of its first list too deep, the Clarity name of the function, the depth of that
// list and the weight of the value it holds (lint.rs, `deep-nesting`).
#[derive(Clone)]
pub struct Deep {
    pub at: At,
    pub function: String,
    pub depth: usize,
    pub weight: usize,
}
struct Lower<'a> {
    src: &'a str,
    version: u8,
    env: Option<&'a Externals>,
    natives: BTreeMap<String, Value>,
    globals: BTreeMap<String, Symbol>,
    // The key of the Lucid spelling of a definition that `@name` publishes under another
    // name: its published name.
    renamed: BTreeMap<String, String>,
    // Methods of each trait, imported or declared, by Clarity name. `None`: not known here.
    traits: BTreeMap<String, Option<BTreeSet<String>>>,
    // The traits that the contract implements, and the public and readonly functions that take
    // a name reserved by Clarity to implement a method of one of them (`unlocks`).
    implemented: Vec<&'a TraitPath>,
    shadowing: BTreeSet<String>,
    // Whether the declaration being checked is a public or readonly function.
    published_fn: bool,
    // Every Clarity name a word of the source may yield: fresh names avoid them.
    spellings: BTreeSet<String>,
    // The type each type name stands for: the tuple of a struct, the type of an alias.
    aliases: BTreeMap<String, Type>,
    // Where each struct and type alias is declared, the type aliases, and the type names that
    // are imported.
    types: BTreeMap<String, At>,
    type_aliases: BTreeSet<String>,
    imported_types: BTreeSet<String>,
    serial: usize,
    check: bool,
    helpers: Vec<Form>,
    // The types the checker inferred: they tell a contract call from a value method.
    typed: &'a Typed,
    // Whether the current expression belongs to a function.
    inside: bool,
    // What reads the value being lowered, for the diagnostic of a misplaced `return`.
    reading: Option<String>,
    // Lowering without S1, which places the rest of a terminal block in a branch: for the
    // functions (by position) whose Clarity would otherwise nest beyond what the simnet deploys.
    flat: bool,
    flattened: BTreeSet<At>,
    // Lowering a constant copied from another file: it may read the constants copied with it,
    // which the source cannot name.
    copying: bool,
    // Expanding a struct or a type alias imported from another file, whose fields carry the
    // positions of that file: its forms get no range of their own (the source map).
    foreign: std::cell::Cell<bool>,
    // The address that deploys the contract, when the manifest names it by an id (v0.17, step
    // 17j): `.name` would name a contract of that address, not one of the project.
    issuer: Option<&'a str>,
    // What fresh names add before their number: `t` in the forms of the test files (v0.20),
    // whose helpers stand beside those of the contract in the probe.
    space: &'static str,
    // The test files of the module (v0.20); the property being lowered, with the length of its
    // longest failure so far; whether an invariant is, where `called(f)` reads the context.
    tests: Option<&'a Tests>,
    // The files whose text follows the contract's in `src` (ast.rs, `Module::files`).
    files: Vec<TestFile>,
    property: Option<Option<usize>>,
    invariant: bool,
    // Each property lowered, by its Clarity name, with the length of its longest failure.
    failures: Vec<(String, Option<usize>)>,
    // The names resolved, and their declarations (`Output::resolved`).
    #[cfg(test)]
    resolved: std::cell::RefCell<BTreeSet<(At, At)>>,
}
// The trait alias of a value the checker typed `Trait<I>`, or a type that it admits.
fn trait_of(ty: &Ty) -> Option<String> {
    match ty.shape().0 {
        Ty::Trait(alias) => Some(alias.to_string()),
        _ => None,
    }
}
#[cfg(test)]
pub fn compile(src: &str, version: u8) -> Result<Output> {
    compile_with(src, version, None)
}
#[cfg(test)]
pub fn compile_with(src: &str, version: u8, env: Option<&Externals>) -> Result<Output> {
    let module = crate::parser::Parser::parse(src)?;
    let typed = crate::typer::check(&module, env);
    let output = lower(src, version, &module, env, &typed)?;
    // A unit test compiles what Clarinet would accept: a type error is a failure too.
    match typed.errors.into_iter().next() {
        Some(first) => fail(first.at, first.message),
        None => Ok(output),
    }
}
// `env` holds the contracts known while compiling. Without it (library use and unit
// tests), external names get the plain kebab-case conversion.
pub fn lower(
    src: &str,
    version: u8,
    module: &Module,
    env: Option<&Externals>,
    typed: &Typed,
) -> Result<Output> {
    let mut l = Lower::new(src, version, module, env, typed)?;
    for d in &module.decls {
        l.collect(d)?
    }
    let program = l.module(module)?;
    // Nesting (F1 of v0.12): Clarity refuses a form deeper than PUBLISHED_DEPTH, or than
    // PARSED_DEPTH when a tuple `{ … }` counts two levels; the simnet of Clarinet cannot deploy
    // a function body deeper than SIMNET_DEPTH, which a warning says.
    let mut deep = vec![];
    for form in crate::clarity::nesting(&program.text) {
        if let Some((offset, depth, limit)) = form.refused {
            let counted = if limit == crate::clarity::PARSED_DEPTH {
                ", a tuple `{ … }` counting as two lists"
            } else {
                ""
            };
            return fail(
                program.source_at(offset),
                format!(
                    "the Clarity produced nests {depth} lists deep here{counted}, and Clarity \
                     refuses an expression nested deeper than {limit} (`AST has too deep of an \
                     expression nesting`): move part of it into a private function"
                ),
            );
        }
        if let (Some(function), Some((offset, depth, weight))) = (form.function, form.beyond) {
            deep.push(Deep {
                at: program.source_at(offset),
                function,
                depth,
                weight,
            });
        }
    }
    l.check = true;
    l.serial = 0;
    let probe = l.module(module)?;
    let source = || module.decls.iter().filter(|d| d.origin == Origin::Source);
    let native = source().any(|d| match &d.kind {
        DeclKind::Native(forms) => forms.iter().any(|f| {
            let head = f.head();
            !(head.starts_with("define-") || matches!(head, "use-trait" | "impl-trait"))
        }),
        _ => false,
    });
    let init = source()
        .find(|d| matches!(d.kind, DeclKind::Init(_)))
        .map(|d| d.at)
        .filter(|_| !native);
    Ok(Output {
        program,
        probe,
        simnet: None,
        deep,
        init,
        segments: module.segments.clone(),
        #[cfg(test)]
        resolved: l.resolved.take().into_iter().collect(),
    })
}
// What the test files of a contract add to its simnet copy (v0.20): their forms, each under
// `;; #[env(simnet)]`, in the program and in the probe, to write after the contract's. `module`
// is the contract merged with its test files (modules.rs, `tested`): their declarations are
// lowered in the scope of both, the contract's own by `lower`.
pub struct TestForms {
    pub program: Document,
    pub probe: Document,
    // Each property by its Clarity name, with the length of its longest failure: the error type
    // of `test-p` is `(string-ascii N)`, or none when it has no failure.
    pub properties: Vec<(String, Option<usize>)>,
    pub invariants: Vec<String>,
}
// The simnet copy of a contract with tests (v0.20): its Clarity followed by the forms of its test
// files, in the program and in the probe, and those files, where the positions of their forms
// stand after the contract's text (modules.rs, `tested`).
#[derive(Clone)]
pub struct Simnet {
    pub program: Document,
    pub probe: Document,
    pub files: Vec<TestFile>,
    // The properties and the invariants, which `lucidc test` places its failures at.
    pub names: Vec<TestName>,
}
// A property or an invariant: its Clarity name, its Lucid name, the range of that name in the
// merged source, and the Lucid names of a property's parameters.
#[derive(Clone)]
pub struct TestName {
    pub clarity: String,
    pub lucid: String,
    pub property: bool,
    pub range: (At, At),
    pub params: Vec<String>,
}
impl Simnet {
    // The test file that holds the range `at..end` of the merged source, and the range in it.
    pub fn place(&self, (at, end): (At, At)) -> Option<(&TestFile, (At, At))> {
        let file = self.files.iter().find(|f| f.base <= at && at <= f.end)?;
        let shifted = |x: At| x.clamp(file.base, file.end) - file.base;
        Some((file, (shifted(at), shifted(end.max(at)))))
    }
}
// The version of Rendezvous whose conventions the lowering follows, which `lucidc test` runs
// (runner.rs) and whose seeds replay a run.
pub const RENDEZVOUS: &str = "1.2.0";
// The map and the function that Rendezvous needs in a contract with an invariant: it counts the
// successful calls of each public function there, which `called(f)` reads. 128: the longest name
// that Clarity allows.
const RENDEZVOUS_CONTEXT: &str = "context";
// The longest name that Clarity allows.
const MAX_NAME: usize = 128;
const UPDATE_CONTEXT: &str = "update-context";
pub fn tests(
    src: &str,
    version: u8,
    module: &Module,
    env: Option<&Externals>,
    typed: &Typed,
) -> Result<TestForms> {
    let first = module
        .tests
        .as_ref()
        .map_or(module.decls.len(), |t| t.first);
    let mut l = Lower::new(src, version, module, env, typed)?;
    l.space = "t";
    for d in &module.decls {
        l.collect(d)?
    }
    l.reserved(module)?;
    let decls = &module.decls[first..];
    let invariants: Vec<String> = (decls.iter())
        .filter_map(|d| match &d.kind {
            DeclKind::Invariant(n, _) => Some(format!("invariant-{}", n.clarity())),
            _ => None,
        })
        .collect();
    let context = decls
        .iter()
        .find(|d| matches!(d.kind, DeclKind::Invariant(..)))
        .map(|d| d.at);
    let lowered = |l: &mut Lower, check: bool| -> Result<Document> {
        l.check = check;
        l.serial = 0;
        let mut forms = vec![];
        for d in decls {
            forms.extend(l.decl(d)?);
        }
        forms.append(&mut l.helpers);
        if let Some(at) = context {
            forms.extend(context_forms(at));
        }
        let marked = Comments {
            lines: vec!["#[env(simnet)]".to_owned()],
            methods: vec![],
        };
        Ok(Document::documented(
            &forms,
            &vec![marked; forms.len()],
            &[],
        ))
    };
    let program = lowered(&mut l, false)?;
    for form in crate::clarity::nesting(&program.text) {
        if let Some((offset, depth, limit)) = form.refused {
            return fail(
                program.source_at(offset),
                format!(
                    "the Clarity produced nests {depth} lists deep here, and Clarity refuses an \
                     expression nested deeper than {limit}: move part of it into a private \
                     function"
                ),
            );
        }
    }
    let properties = std::mem::take(&mut l.failures);
    let probe = lowered(&mut l, true)?;
    Ok(TestForms {
        program,
        probe,
        properties,
        invariants,
    })
}
// `(define-map context (string-ascii 128) { called: uint })` and `update-context`, which sets an
// entry, at the first invariant.
fn context_forms(at: At) -> [Form; 2] {
    let key = || app(at, "string-ascii", vec![atom(at, "128")]);
    let called = |value: &str| {
        app(
            at,
            "tuple",
            vec![list(at, vec![atom(at, "called"), atom(at, value)])],
        )
    };
    let map = app(
        at,
        "define-map",
        vec![atom(at, RENDEZVOUS_CONTEXT), key(), called("uint")],
    );
    let params = vec![
        list(at, vec![atom(at, "function-name"), key()]),
        list(at, vec![atom(at, "called"), atom(at, "uint")]),
    ];
    let set = app(
        at,
        "map-set",
        vec![
            atom(at, RENDEZVOUS_CONTEXT),
            atom(at, "function-name"),
            called("called"),
        ],
    );
    let update = app(
        at,
        "define-private",
        vec![app(at, UPDATE_CONTEXT, params), app(at, "ok", vec![set])],
    );
    [map, update]
}
impl<'a> Lower<'a> {
    fn new(
        src: &'a str,
        version: u8,
        module: &'a Module,
        env: Option<&'a Externals>,
        typed: &'a Typed,
    ) -> Result<Self> {
        let file = module
            .imports
            .iter()
            .find(|i| matches!(i.from, Source::File(..)));
        if let (Some(import), false) = (file, module.resolved) {
            return fail(import.at, "unresolved import of a file");
        }
        let registry: Value =
            serde_json::from_str(include_str!("primitives.json")).expect("bundled registry");
        let natives = registry["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| (v["clarity_name"].as_str().unwrap().to_string(), v.clone()))
            .collect();
        let spellings = src
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|word| !word.is_empty())
            .flat_map(|word| [names::kebab(word), names::publish(word)])
            .collect();
        Ok(Lower {
            src,
            version,
            env,
            natives,
            globals: BTreeMap::new(),
            renamed: BTreeMap::new(),
            traits: BTreeMap::new(),
            implemented: (module.decls.iter())
                .filter_map(|d| match &d.kind {
                    DeclKind::Implements(path) => Some(path),
                    _ => None,
                })
                .collect(),
            shadowing: BTreeSet::new(),
            published_fn: false,
            spellings,
            aliases: BTreeMap::new(),
            types: BTreeMap::new(),
            type_aliases: BTreeSet::new(),
            imported_types: BTreeSet::new(),
            serial: 0,
            check: false,
            helpers: vec![],
            typed,
            inside: false,
            reading: None,
            flat: false,
            flattened: BTreeSet::new(),
            copying: false,
            foreign: std::cell::Cell::new(false),
            issuer: module.issuer.as_deref(),
            space: "",
            tests: module.tests.as_ref(),
            files: module.files(),
            property: None,
            invariant: false,
            failures: vec![],
            #[cfg(test)]
            resolved: Default::default(),
        })
    }
    fn fresh(&mut self, prefix: &str) -> String {
        loop {
            let name = format!("lucid-{prefix}-{}{}", self.space, self.serial);
            self.serial += 1;
            if !self.src.contains(&name)
                && !self.globals.contains_key(&name)
                && !self.spellings.contains(&name)
            {
                return name;
            }
        }
    }
    fn line(&self, at: At) -> usize {
        line_at(self.src, &self.files, at)
    }
    // Clarity name of a field: converted, never reserved (a field lives in its tuple). The
    // parser has checked its form, or that its backticks hold a name without Lucid spelling.
    fn field(&self, n: &Name) -> String {
        n.clarity()
    }
    // `x.field`: a field the source declared is read under its spelling (v0.11). A field of a
    // Clarity type is read under the spelling whose conversion is its name, as an external
    // name; one with a capital is written between backticks.
    fn member(&self, x: &Expr, n: &Name) -> Result<String> {
        let clarity = self.field(n);
        if n.exact {
            return Ok(clarity);
        }
        let ty = self.typed.of(x);
        let tuple = match ty.shape().0 {
            Ty::Optional(inner) => inner.shape().0,
            other => other,
        };
        // A field in capitals is written as published, as a constant is (step 17h): `x.MASK`.
        if names::capital(&n.text) {
            let real: Vec<String> = match tuple {
                Ty::Tuple(fields) => fields.iter().map(|f| f.name.clone()).collect(),
                _ => vec![],
            };
            let advice =
                (!real.is_empty()).then(|| names::advice(&n.text, &real, "field", names::writing));
            return fail_on(&n, Self::capital(n, advice));
        }
        Ok(clarity)
    }
    // A name that Clarity lets a contract define: neither a native function nor a keyword, which
    // the deployment refuses (or Clarinet reports as a runtime failure at best). The parser has
    // checked its form.
    fn legal(&self, n: &Name, clarity: &str, what: &str) -> Result<()> {
        self.lucid_name(n, what)?;
        // `u33d_er` publishes `u33d-er`, a uint literal to Clarity (step 17i). `@name` with such
        // a name is refused where it is written (parser.rs).
        if names::uint_literal(clarity) {
            let subject = if clarity == n.text {
                format!("`{n}` is")
            } else {
                format!("`{n}` becomes `{clarity}`, which is")
            };
            return fail_on(
                &n,
                format!(
                    "{subject} read by Clarity as a uint literal, `u` and a digit: the deployment \
                     would fail; rename the {what}, for example `{}`",
                    names::not_uint_literal(&n.text)
                ),
            );
        }
        let Some(row) = self.natives.get(clarity) else {
            return Ok(());
        };
        if what == "declaration" && self.shadowing.contains(clarity) {
            return Ok(());
        }
        self.native_name(n, clarity, what, row)
    }
    // Whether a public or readonly function may take `clarity`, a name that Clarity reserves in
    // the target and that an earlier version left free: to implement the method of that name of
    // a trait that the contract implements, defined in such a version (stacks-core 4.1,
    // `TraitChecker::run`, `is_shadowable_reserved`). The version of a trait's contract is the
    // one its `.json` gives; a contract of the build is of the target's.
    fn unlocks(&self, clarity: &str) -> bool {
        let Some(row) = self.natives.get(clarity) else {
            return false;
        };
        if !reserved_in(row, self.version) {
            return false;
        }
        self.implemented.iter().any(|path| {
            let Ok((_, Some(interface))) = self.contract(&path.contract, true) else {
                return false;
            };
            let Ok((_, Some(methods))) = self.trait_path(path) else {
                return false;
            };
            interface.clarity.is_some_and(|version| {
                version < self.version && !reserved_in(row, version) && methods.contains(clarity)
            })
        })
    }
    // A name that Lucid keeps for itself: a root, a function of the standard library. Where the
    // name is published (a parameter, a function, a variable, a map, a token), `@name` keeps it
    // in the ABI, as for a keyword (parser.rs, `declared`).
    fn lucid_name(&self, n: &Name, what: &str) -> Result<()> {
        let rename = |reserved: String| {
            if matches!(what, "parameter" | "declaration") {
                let key = n.key();
                format!(
                    "{reserved}, not a name. To publish `{key}`, write @name(\"{key}\") before \
                     the {what}, which takes a Lucid name: for example `@name(\"{key}\") \
                     {n}_value`"
                )
            } else {
                format!("{reserved}; rename the {what}")
            }
        };
        if !n.exact && ROOTS.contains(&n.text.as_str()) {
            return fail_on(
                &n,
                rename(format!(
                    "`{n}` is a reserved root of Lucid ({})",
                    Self::members(&n.text)
                )),
            );
        }
        if let Some((_, form)) = FUNCTIONS.iter().find(|f| !n.exact && f.0 == n.text) {
            return fail_on(
                &n,
                rename(format!("`{n}` is a reserved function of Lucid (`{form}`)")),
            );
        }
        Ok(())
    }
    // A name that Clarity reserves, a native function or a keyword (`row`).
    fn native_name(&self, n: &Name, clarity: &str, what: &str, row: &Value) -> Result<()> {
        let kind = match row["kind"].as_str() {
            Some("definition") => return Ok(()),
            Some("keyword") => "keyword",
            _ => "native function",
        };
        if let Some((at, published)) = &n.published {
            return fail(
                *at,
                format!(
                    "@name(\"{published}\"): `{published}` is a name reserved by Clarity \
                     ({kind}), which no definition can take: the deployment would fail, \
                     and @name cannot help. Choose another published name{}",
                    self.trait_hint(row)
                ),
            );
        }
        let subject = if clarity == n.text {
            format!("`{n}` is a")
        } else {
            format!("`{n}` becomes `{clarity}`, a")
        };
        let instead = RENAMED_NATIVES
            .iter()
            .find(|(native, _)| *native == clarity)
            .map_or(String::new(), |(_, name)| format!(", for example `{name}`"));
        fail_on(
            &n,
            format!(
                "{subject} name reserved by Clarity ({kind}): the deployment would fail; rename \
                 the {what}{instead}{}",
                self.trait_hint(row)
            ),
        )
    }
    // A function of the contract named by its Clarity name: one that implements a trait under the
    // name of a native function (`unlocks`) is not, as Clarity applies the native there; under
    // the name of a keyword, Clarity applies the function.
    fn callable(&self, n: &Name, name: &str) -> Result<()> {
        let native = self.natives.get(name).and_then(|row| row["kind"].as_str());
        if !self.shadowing.contains(name) || native != Some("function") {
            return Ok(());
        }
        fail_on(
            &n,
            format!(
                "`{n}` is published as `{name}`, the name of a native function of Clarity: in \
                 this contract, `({name} …)` applies the native, so the function is not called \
                 here; other contracts call it, through its trait or by its name"
            ),
        )
    }
    // For a public or readonly function named as a primitive that an earlier version of Clarity
    // left free: the one case where it may take the name (`unlocks`).
    fn trait_hint(&self, row: &Value) -> String {
        let since = row["introduced_in"].as_u64().unwrap_or(1);
        if !self.published_fn || since <= 1 || !reserved_in(row, self.version) {
            return String::new();
        }
        let earlier = if since == 2 {
            "Clarity 1".to_owned()
        } else {
            format!("Clarity 1 to {}", since - 1)
        };
        format!(
            "; a public or readonly function takes it only to implement the method of that name \
             of a trait defined in {earlier}, which the contract implements"
        )
    }
    // The definition that holds `name`, as its published name or as the key of its Lucid
    // spelling when `@name` publishes another one.
    fn holder(&self, name: &str) -> Option<&Symbol> {
        self.globals.get(name).or_else(|| {
            self.renamed
                .get(name)
                .and_then(|published| self.globals.get(published))
        })
    }
    // A definition of the contract. Clarity has one namespace per contract: its published name
    // has to be free. The key of its Lucid spelling too, when `@name` publishes another name:
    // a reference finds a definition by its spelling.
    fn define(
        &mut self,
        n: Option<&Name>,
        at: At,
        (source, lucid): (String, Option<String>),
        published: String,
        (role, origin): (Role, &Origin),
    ) -> Result<()> {
        let key = n.map(Name::key).filter(|key| *key != published);
        for (name, renamed) in [(Some(&published), false), (key.as_ref(), true)] {
            let Some(name) = name else { continue };
            let Some(first) = self.holder(name) else {
                continue;
            };
            let imported =
                |o: &Origin| matches!(o, Origin::Imported { .. } | Origin::Hidden { .. });
            if imported(&first.origin) || imported(origin) {
                let held = first.described(self.line(first.at));
                let subject = match origin {
                    Origin::Hidden { from, by, kinds } => format!(
                        "the {} {from}, copied because the imported {} `{by}` uses it,",
                        kinds.0, kinds.1
                    ),
                    Origin::Imported { .. } => format!("the imported `{source}`"),
                    _ => format!("`{source}`"),
                };
                let other = match &first.origin {
                    Origin::Imported { .. } if first.role == Role::Contract => {
                        "the contract under another name".to_owned()
                    }
                    Origin::Imported { .. } | Origin::Hidden { .. } => {
                        format!("`{}` under another name with `as`", first.source)
                    }
                    _ => "it under another name with `as`".to_owned(),
                };
                let advice = match origin {
                    Origin::Hidden { .. } => {
                        format!("import `{source}` under another name with `as`")
                    }
                    Origin::Imported { .. } => format!("import {other}"),
                    _ => format!("rename the declaration, or import {other}"),
                };
                // A contract imported by name is not in the Clarity: only its Lucid name.
                let taken = if first.role == Role::Contract {
                    format!("{subject} is already the name of {held}")
                } else {
                    format!("{subject} takes the Clarity name `{name}`, already held by {held}")
                };
                return fail(at, format!("{taken}; {advice}"));
            }
            let message = if first.source == source {
                format!(
                    "duplicate contract name `{source}`: {} already has it; rename the {}",
                    first.described(self.line(first.at)),
                    role.label()
                )
            } else if let (false, Some((at, _))) = (renamed, n.and_then(|n| n.published.as_ref())) {
                return fail(
                    *at,
                    format!(
                        "@name(\"{name}\"): `{name}` is already the name of the {} `{}` (line {})",
                        first.role.label(),
                        first.source,
                        self.line(first.at)
                    ),
                );
            } else {
                format!(
                    "`{}` (line {}) and `{source}` give the same Clarity name `{name}`; \
                     rename one of the two declarations",
                    first.source,
                    self.line(first.at)
                )
            };
            return fail(at, message);
        }
        if let Some(key) = key {
            self.renamed.insert(key, published.clone());
        }
        self.globals.insert(
            published,
            Symbol {
                role,
                source,
                at,
                lucid,
                origin: origin.clone(),
            },
        );
        Ok(())
    }
    // Contract-level name written in Lucid, published under `Name::clarity`. The alias of a
    // `use` is a type name: published as written (`verbatim`).
    fn declare(&mut self, n: &Name, role: Role, verbatim: bool, origin: &Origin) -> Result<()> {
        let clarity = if verbatim {
            n.text.clone()
        } else {
            n.clarity()
        };
        match role {
            // Never emitted: only the names of Lucid matter.
            Role::Contract => self.lucid_name(n, "imported contract")?,
            // A `trait` takes no `@name`.
            Role::Trait => self.legal(n, &clarity, "trait")?,
            _ => self.legal(n, &clarity, "declaration")?,
        }
        let spelling = (n.to_string(), Some(n.text.clone()));
        // A type name has no other key than its spelling.
        let renamed = (!verbatim).then_some(n);
        self.define(renamed, n.at, spelling, clarity, (role, origin))
    }
    // A struct or a type alias named `n`: a type name is declared once, and neither takes the
    // name of a trait imported under an alias, which a type names too (`Trait<Reader>`).
    fn type_name(&mut self, n: &str, at: At, what: &str, origin: &Origin) -> Result<()> {
        if let Some(first) = self.types.get(n) {
            let line = self.line(*first);
            let earlier = if self.type_aliases.contains(n) {
                "type alias"
            } else {
                "struct"
            };
            return fail(
                at,
                if self.imported_types.contains(n) {
                    format!(
                        "`{n}` is already the name of the imported {earlier} `{n}` (line \
                         {line}); rename the {what}, or import it under another name with `as`"
                    )
                } else {
                    format!(
                        "duplicate type name `{n}`: the {earlier} `{n}` (line {line}) already \
                         has it; rename the {what}"
                    )
                },
            );
        }
        if let Some(symbol) = self.globals.get(n) {
            if symbol.role == Role::Trait && symbol.lucid.as_deref() == Some(n) {
                let line = self.line(symbol.at);
                return fail(
                    at,
                    format!(
                        "`{n}` is already the name of the imported trait `{n}` (line {line}), \
                         which `Trait<{n}>` names; rename the {what}"
                    ),
                );
            }
        }
        if matches!(origin, Origin::Imported { .. }) {
            self.imported_types.insert(n.to_owned());
        }
        self.types.insert(n.to_owned(), at);
        Ok(())
    }
    fn collect(&mut self, d: &Decl) -> Result<()> {
        use DeclKind::*;
        let origin = &d.origin;
        match &d.kind {
            Const(n, ..) => self.declare(n, Role::Value, false, origin),
            State(n, ..) => self.declare(n, Role::State, false, origin),
            Map(n, ..) => self.declare(n, Role::Map, false, origin),
            Ft(n, ..) => self.declare(n, Role::Ft, false, origin),
            Nft(n, ..) => self.declare(n, Role::Nft, false, origin),
            Fn(visibility, n, ..) => {
                let published = visibility != "private";
                if published && self.unlocks(&n.clarity()) {
                    self.shadowing.insert(n.clarity());
                }
                self.published_fn = published;
                let declared = self.declare(n, Role::Function, false, origin);
                self.published_fn = false;
                declared
            }
            Contract(n, contract) => {
                // A contract of the same deployer must be known, as for a call.
                self.contract(contract, true)?;
                self.declare(n, Role::Contract, false, origin)
            }
            Struct(n, p) => {
                self.type_name(n, d.at, "struct", origin)?;
                self.aliases.insert(n.clone(), Type::Tuple(p.clone()));
                Ok(())
            }
            Alias(n, t) => {
                self.type_name(&n.text, n.at, "type alias", origin)?;
                self.type_aliases.insert(n.text.clone());
                self.aliases.insert(n.text.clone(), t.clone());
                Ok(())
            }
            Trait(n, methods) => {
                let mut seen: BTreeMap<String, &Name> = BTreeMap::new();
                for (m, ..) in methods {
                    let clarity = m.clarity();
                    self.legal(m, &clarity, "method")?;
                    if let Some(first) = seen.insert(clarity.clone(), m) {
                        return fail_on(
                            &m,
                            if first.text == m.text {
                                format!("duplicate method `{m}`")
                            } else {
                                format!(
                                    "duplicate method: `{first}` and `{m}` give the Clarity \
                                     name `{clarity}`"
                                )
                            },
                        );
                    }
                }
                self.traits
                    .insert(n.clarity(), Some(seen.into_keys().collect()));
                self.declare(n, Role::Trait, false, origin)
            }
            Use(n, path) => {
                let (_, methods) = self.trait_path(path)?;
                self.traits.insert(n.text.clone(), methods);
                self.declare(n, Role::Trait, true, origin)
            }
            // Their Clarity names are checked by `tests`.
            Implements(_) | Init(_) | Property(..) | Invariant(..) => Ok(()),
            Native(forms) => {
                let mut interface = names::Interface::default();
                for f in forms {
                    let Some(arg) = f.items.get(1) else { continue };
                    let (name, r) = match f.head() {
                        "define-constant" => (&arg.text, Role::Value),
                        "define-data-var" => (&arg.text, Role::State),
                        "define-map" => (&arg.text, Role::Map),
                        "define-fungible-token" => (&arg.text, Role::Ft),
                        "define-non-fungible-token" => (&arg.text, Role::Nft),
                        "define-trait" | "use-trait" => (&arg.text, Role::Trait),
                        "define-public" | "define-private" | "define-read-only" => {
                            let Some(n) = arg.items.first() else { continue };
                            (&n.text, Role::Function)
                        }
                        _ => continue,
                    };
                    if r == Role::Trait {
                        interface.native(f);
                        self.traits
                            .insert(name.clone(), interface.traits.remove(name));
                    }
                    self.define(None, f.at, (name.clone(), None), name.clone(), (r, origin))?;
                }
                Ok(())
            }
        }
    }
    // Clarity spelling of `.contract` or `'ADDRESS.contract`, and what the contract
    // offers when it is known. `required`: the contract is called or holds a trait, so
    // one of the same deployer has to be part of the project. A spelling designates the
    // contract its conversion names, and no other (v0.11); written with hyphens, the name
    // itself.
    fn contract(&self, c: &ContractRef, required: bool) -> Result<(String, Option<&'a Interface>)> {
        let n = &c.name;
        let address = c.address.as_deref().map(|a| a.trim_start_matches('\''));
        // A contract deployed at the id of a contract that the project replaces (v0.17, step
        // 17j): Clarity reads `.token` there as a contract of that address.
        if let (Some(issuer), None) = (self.issuer, address) {
            return Err(Self::names_error(
                n,
                format!(
                    "this contract is deployed at the address `{issuer}`, as lucid.json names \
                     it, where `.{n}` names a contract of that address, not one of the project: \
                     write its id, `'{issuer}.{n}`"
                ),
            ));
        }
        // A close name is written with the address of the reference, when it has one.
        let prefix = c.address.as_deref().unwrap_or("");
        let written = |real: &str| format!("{prefix}.{}", path_writing(real));
        let name = match self.env {
            Some(env) if !n.exact => {
                let known = env.names(address);
                match names::find(&n.text, &known) {
                    Some(real) => real,
                    None => {
                        let close = names::nearest(&n.text, &known);
                        let same = close
                            .iter()
                            .any(|real| names::key(real) == names::key(&n.text));
                        let converted = unresolved(n);
                        let shown = if converted == n.text {
                            format!("`{n}`")
                        } else {
                            format!("`{n}` (`{converted}`)")
                        };
                        let advice = names::advice(&n.text, &known, "contract", written);
                        if required && address.is_none() {
                            return Err(Self::names_error(
                                n,
                                format!(
                                    "unknown contract {shown}: neither a contract of the \
                                     project nor a dependency of this name; {advice}. A \
                                     dependency is declared with --dep NAME=file.clar or in \
                                     `dependencies` of the manifest"
                                ),
                            ));
                        }
                        if same {
                            return Err(Self::names_error(
                                n,
                                format!(
                                    "unknown contract {shown}: no known contract has this \
                                     name; {advice}"
                                ),
                            ));
                        }
                        converted
                    }
                }
            }
            _ => unresolved(n),
        };
        // A deployment name may start with `u` and a digit, which no source can then name: Clarity
        // reads `.u1-token` as `.` and a uint literal (step 17i).
        if names::uint_literal(&name) {
            return Err(Self::names_error(
                n,
                format!(
                    "the contract `{name}` cannot be named in Clarity: Clarity reads `.{name}` as \
                     `.` and a uint literal, `u` and a digit, and the deployment would fail"
                ),
            ));
        }
        let interface = self.env.and_then(|env| env.interface(address, &name));
        Ok((format!("{prefix}.{name}"), interface))
    }
    // Real name behind a spelling, among the names `real` of `owner` ("from the traits of
    // `.oracle`", "from the trait `Source`"): the name its conversion gives, and no other
    // (v0.11). Between backticks, the name itself.
    fn external(
        &self,
        n: &Name,
        real: Option<&BTreeSet<String>>,
        owner: &str,
        write: fn(&str) -> String,
    ) -> Result<String> {
        // Capitals included (step 17h): the name is written as that contract publishes it.
        let Some(real) = real else {
            return Ok(unresolved(n));
        };
        let found = if n.exact {
            real.get(&n.text).cloned()
        } else {
            names::find(&n.text, real)
        };
        if let Some(name) = found {
            return Ok(name);
        }
        let converted = unresolved(n);
        let shown = names::code(&n.to_string());
        let subject = if n.exact || converted == n.text {
            format!("{shown} is absent")
        } else {
            format!("{shown} becomes `{converted}`, absent")
        };
        fail_on(
            &n,
            format!(
                "{subject} {owner}; {}",
                names::advice(&n.text, real, "such", write)
            ),
        )
    }
    // A plain spelling with a capital, which no Lucid name has: the snake_case spelling of its
    // words, or what `advice` says of the real names close to it (`getRawValue` is written
    // between backticks).
    fn capital(n: &Name, advice: Option<String>) -> String {
        let advice = advice.unwrap_or_else(|| {
            let fixed = names::snake_case(&n.text);
            format!(
                "write `{fixed}` (→ {}), or the actual name between backticks if it has \
                 capitals",
                names::kebab(&fixed)
            )
        });
        format!("`{n}`: capital letter in a name, which is written in snake_case; {advice}")
    }
    fn trait_path(&self, path: &TraitPath) -> Result<(String, Option<BTreeSet<String>>)> {
        let (contract, interface) = self.contract(&path.contract, true)?;
        let traits: Option<BTreeSet<String>> =
            interface.map(|i| i.traits.keys().cloned().collect());
        let name = self.external(
            &path.name,
            traits.as_ref(),
            &format!("from the traits of `{contract}`"),
            path_writing,
        )?;
        let methods = interface.and_then(|i| i.traits.get(&name).cloned());
        Ok((format!("{contract}.{name}"), methods))
    }
    // What a name of the source designates: a binding in scope, then a definition of the
    // contract. A reference repeats the spelling of its declaration exactly (v0.11): `Total`
    // does not name `total`, and the diagnostic says what to write; a definition of a `clarity`
    // block, which has no spelling, is named by the spelling whose conversion is its name.
    // Between backticks, a name designates a definition without Lucid spelling only.
    // What `n` designates; in the tests, recorded with its declaration (`Output::resolved`).
    fn resolve(&self, n: &Name, locals: &Locals) -> Result<Option<Target>> {
        let target = self.designated(n, locals)?;
        #[cfg(test)]
        self.record(n, &target);
        Ok(target)
    }
    // A name resolved and its declaration, but in a constant copied from another file, whose
    // names stand at the import.
    #[cfg(test)]
    fn record(&self, n: &Name, target: &Option<Target>) {
        let declared = match target {
            Some(Target::Local(local)) => Some(local.at),
            Some(Target::Global(published, _)) => self.globals.get(published).map(|s| s.at),
            None => None,
        };
        if let (Some(at), false) = (declared, self.copying) {
            self.resolved.borrow_mut().insert((n.at, at));
        }
    }
    fn designated(&self, n: &Name, locals: &Locals) -> Result<Option<Target>> {
        if n.exact {
            if let Some(local) = locals.values().find(|l| l.published == n.text) {
                return Err(self.respell(n, local.label(), &local.source, local.at));
            }
            let Some(symbol) = self.globals.get(&n.text) else {
                return Ok(None);
            };
            if let Some(lucid) = &symbol.lucid {
                return Err(self.respell(n, symbol.role.label(), lucid, symbol.at));
            }
            return Ok(Some(Target::Global(n.text.clone(), symbol.role)));
        }
        // A spelling with a capital, not a constant, designates nothing (names.rs): the
        // declaration close to it is suggested.
        if names::capital(&n.text) {
            return match self.near(n, locals) {
                Some(error) => Err(error),
                None => Ok(None),
            };
        }
        let key = n.key();
        if let Some(local) = locals.get(&key) {
            if local.source != n.text {
                return Err(self.misspelled(n, local.label(), &local.source, local.at));
            }
            if n.ignored() {
                let message = format!(
                    "`{n}` is marked ignored: remove the `_` from its declaration (line {}) to \
                     read it",
                    self.line(local.at)
                );
                let e = Self::names_error(n, message);
                return Err(self.naming(e, local.label(), &local.source, local.at, false));
            }
            return Ok(Some(Target::Local(local.clone())));
        }
        let published = self.renamed.get(&key).unwrap_or(&key);
        if let Some(symbol) = self.globals.get(published) {
            if let Some(lucid) = symbol.lucid.as_ref().filter(|lucid| **lucid != n.text) {
                return Err(self.misspelled(n, symbol.role.label(), lucid, symbol.at));
            }
            if let (Origin::Hidden { from, by, kinds }, false) = (&symbol.origin, self.copying) {
                return Err(Self::names_error(
                    n,
                    format!(
                        "`{n}` is not imported: the imported {} `{by}` uses the {} {from}, \
                         copied under this name. To read it, add it to the import of `{by}`",
                        kinds.1, kinds.0
                    ),
                ));
            }
            return Ok(Some(Target::Global(published.clone(), symbol.role)));
        }
        if let Some(error) = self.near(n, locals) {
            return Err(error);
        }
        Ok(None)
    }
    // An error of names at `x` (v0.14, step 14b-3): a name that names nothing in scope, or that
    // is not written as its declaration; the stage `names` reports it.
    fn names_error(x: &impl Spanned, message: impl Into<String>) -> Error {
        let (at, end) = x.span();
        let mut e = Error {
            at,
            end: Some(end),
            message: message.into(),
            ..Error::default()
        };
        e.names_mut();
        e
    }
    // `e`, with the declaration that its message names, the `label` `spelled` declared at `decl`,
    // as a related place; and, when `write`, `spelled` as the text to write in place of the name.
    fn naming(&self, mut e: Error, label: &str, spelled: &str, decl: At, write: bool) -> Error {
        let end = crate::lexer::Lexer::token_end(self.src, decl);
        let what = format!("the {label} {} is declared here", names::code(spelled));
        let names = e.names_mut();
        names.related = Some((decl, end, what));
        if write {
            names.replacement = Some(spelled.to_owned());
        }
        e
    }
    // Whether the error suggests a name to write.
    fn suggests(e: &Error) -> bool {
        e.names().is_some_and(|n| n.replacement.is_some())
    }
    // The one declaration close to `n`, a name that names nothing (v0.14, step 14b-3): among the
    // bindings in scope, if `locals`, and the definitions of the contract whose role is in
    // `roles`; its label, its spelling and its position. None when no name is close enough, or
    // when two are as close (`names::closest`).
    fn close(
        &self,
        n: &Name,
        locals: Option<&Locals>,
        roles: &[Role],
    ) -> Option<(&'static str, String, At)> {
        let mut candidates: Vec<(&'static str, String, At)> = locals
            .into_iter()
            .flat_map(|l| l.values())
            .map(|l| (l.label(), l.source.clone(), l.at))
            .collect();
        candidates.extend(
            self.globals
                .iter()
                .filter(|(_, s)| {
                    roles.contains(&s.role) && !matches!(s.origin, Origin::Hidden { .. })
                })
                .map(|(published, s)| {
                    let spelled = s.lucid.clone().unwrap_or_else(|| names::writing(published));
                    (s.role.label(), spelled, s.at)
                }),
        );
        // A binding marked ignored is not read (`near` says so).
        candidates.retain(|(_, spelled, _)| !spelled.starts_with('_'));
        let chosen = names::closest(&n.text, candidates.iter().map(|c| c.1.as_str()))?.to_owned();
        candidates.into_iter().find(|c| c.1 == chosen)
    }
    // A name that names nothing, called (v0.15): the function of the contract close to it, or
    // the function of the standard library that it misspells (`prnt` for `print`), which no
    // declaration holds; none when two are as close. `ok`, `err` and `some` are left out: short,
    // they are two edits from many a short name (measured on unrelated names: `own`, `var`,
    // `time`).
    fn unknown_call(&self, n: &Name) -> Error {
        const FREE: &[&str] = &["print", "to_consensus_buff", "from_consensus_buff"];
        // The words of a test file (v0.20), where they mean something.
        let place = match n.text.as_str() {
            _ if n.exact => None,
            "assume" | "assert" => Some("a statement of a property, `assert(c);`"),
            "called" => Some("read in an invariant, `called(f)`"),
            _ => None,
        };
        if let Some(place) = place {
            let message = format!("unknown function `{n}`: `{n}` is {place}, in a test file");
            return Self::names_error(n, message);
        }
        let message = format!("unknown function `{n}`");
        let functions: Vec<String> = self
            .globals
            .iter()
            .filter(|(_, s)| s.role == Role::Function && !matches!(s.origin, Origin::Hidden { .. }))
            .map(|(published, s)| s.lucid.clone().unwrap_or_else(|| names::writing(published)))
            .filter(|spelled| !spelled.starts_with('_'))
            .collect();
        let candidates = functions
            .iter()
            .map(String::as_str)
            .chain(FREE.iter().copied());
        match names::closest(&n.text, candidates) {
            Some(free) if FREE.contains(&free) => {
                let message = format!("{message}; close name: `{free}` of the standard library");
                let mut error = Self::names_error(n, message);
                error.names_mut().replacement = Some(free.to_owned());
                error
            }
            Some(_) => self.unknown(n, message, None, &[Role::Function]),
            None => Self::names_error(n, message),
        }
    }
    // The error of `n`, a name that names nothing: `message`, then the declaration close to it
    // (`close`), suggested, and named as a related place.
    fn unknown(&self, n: &Name, message: String, locals: Option<&Locals>, roles: &[Role]) -> Error {
        match self.close(n, locals, roles) {
            Some((label, spelled, decl)) => {
                let message = format!(
                    "{message}; close name: {label} {} (line {})",
                    names::code(&spelled),
                    self.line(decl)
                );
                self.naming(Self::names_error(n, message), label, &spelled, decl, true)
            }
            None => Self::names_error(n, message),
        }
    }
    // A backtick reference to a name declared in Lucid.
    fn respell(&self, n: &Name, label: &str, lucid: &str, at: At) -> Error {
        let (shown, spelled) = (names::code(&n.to_string()), names::code(lucid));
        let message = format!(
            "{shown}: the {label} {spelled} (line {}) publishes this name, but a reference \
             repeats its Lucid name: write {spelled}",
            self.line(at)
        );
        Self::exact(self.naming(Self::names_error(n, message), label, lucid, at, true))
    }
    // An error whose replacement writes the declaration that the reference names by its Clarity
    // name (`Names::exact`).
    fn exact(mut e: Error) -> Error {
        e.names_mut().exact = true;
        e
    }
    // A reference whose spelling is not the declared one, though both give the same key.
    fn misspelled(&self, n: &Name, label: &str, lucid: &str, at: At) -> Error {
        let (shown, spelled) = (names::code(&n.to_string()), names::code(lucid));
        let message = format!(
            "{shown} is not declared; the {label} {spelled} (line {}) gives the same Clarity \
             name `{}`: write {spelled}",
            self.line(at),
            n.key()
        );
        Self::exact(self.naming(Self::names_error(n, message), label, lucid, at, true))
    }
    // A declaration close to an undeclared reference, by case and separators, or under its
    // published name: what to write instead.
    fn near(&self, n: &Name, locals: &Locals) -> Option<Error> {
        // A struct or a type alias names a type, which an expression cannot use.
        if let Some(&at) = self.types.get(&n.text).filter(|_| !n.exact) {
            let what = if self.type_aliases.contains(&n.text) {
                "a type alias"
            } else {
                "a struct"
            };
            return Some(Self::names_error(
                n,
                format!(
                    "`{n}` is {what} (line {}), a type, not a value: it is written where a type \
                     is expected (`x: {n}`)",
                    self.line(at)
                ),
            ));
        }
        let folded = names::key(&n.text);
        let key = n.key();
        // Label, Lucid spelling and position of each declaration close to `n`, and whether
        // it publishes the Clarity name of the reference.
        let mut close: Vec<(&str, String, At, bool)> = locals
            .values()
            .filter(|l| names::key(&l.source) == folded || l.published == key)
            .map(|l| (l.label(), l.source.clone(), l.at, l.published == key))
            .collect();
        close.extend(self.globals.iter().filter_map(|(published, s)| {
            let writing = s.lucid.clone().unwrap_or_else(|| names::writing(published));
            let near = names::key(&writing) == folded || names::key(published) == folded;
            (near && writing != n.text).then(|| (s.role.label(), writing, s.at, *published == key))
        }));
        // The declaration that the reference names by its Clarity name comes first, then the one
        // whose spelling is the snake_case of the reference.
        let snake = names::snake_case(&n.text);
        close.sort_by_key(|(_, lucid, _, same)| (!same, *lucid != snake));
        let (label, lucid, at, same) = close.into_iter().next()?;
        let line = self.line(at);
        let (shown, spelled) = (names::code(&n.to_string()), names::code(&lucid));
        if lucid.strip_prefix('_') == Some(n.text.as_str()) {
            let message = format!(
                "{shown} is not declared; the {label} {spelled} (line {line}) is marked ignored: \
                 to read it, remove the `_` from its declaration"
            );
            return Some(self.naming(Self::names_error(n, message), label, &lucid, at, false));
        }
        let message = format!(
            "{shown} is not declared; close name: {label} {spelled} (line {line}); write \
             {spelled}"
        );
        let e = self.naming(Self::names_error(n, message), label, &lucid, at, true);
        Some(if same { Self::exact(e) } else { e })
    }
    fn global(&self, n: &Name, locals: &Locals, role: Role) -> Result<Option<String>> {
        Ok(match self.resolve(n, locals)? {
            Some(Target::Global(clarity, r)) if r == role => Some(clarity),
            _ => None,
        })
    }
    // `Trait<I>`: the alias of a `use` is a type name, found as written; a trait declared with
    // `trait` or in a `clarity` block, like any definition.
    fn trait_named(&self, n: &Name) -> Result<Option<String>> {
        if let Some(symbol) = self.globals.get(&n.text) {
            // A trait that a copied function of a module names, brought without being imported
            // (v0.23, step 23k): named by the copy only, as a hidden constant is.
            if let (Origin::Hidden { from, by, kinds }, false) = (&symbol.origin, self.copying) {
                return Err(Self::names_error(
                    n,
                    format!(
                        "`{n}` is not imported: the imported {} `{by}` uses the {} {from}, \
                         copied under this name. To name it, import the trait from its \
                         contract, as that file does",
                        kinds.1, kinds.0
                    ),
                ));
            }
            if !n.exact && symbol.role == Role::Trait && symbol.lucid.as_ref() == Some(&n.text) {
                return Ok(Some(n.text.clone()));
            }
        }
        self.global(n, &Locals::new(), Role::Trait)
    }
    // The binding of a `let`, of a `match` arm or of an `if let`. `_` binds nothing:
    // Clarity wants a name there, it gets one that nothing else can use.
    fn binder(
        &mut self,
        locals: &mut Locals,
        n: &Name,
        interface: Option<String>,
    ) -> Result<String> {
        if n.placeholder() {
            return Ok(self.fresh("unused"));
        }
        self.bind(locals, n, interface, false)
    }
    // Introduces a parameter or a binding. Clarity has no shadowing: the name must be
    // new among the bindings in scope and among the definitions of the contract.
    fn bind(
        &self,
        locals: &mut Locals,
        n: &Name,
        interface: Option<String>,
        parameter: bool,
    ) -> Result<String> {
        let clarity = n.clarity();
        let what = if parameter { "parameter" } else { "binding" };
        self.legal(n, &clarity, what)?;
        let source = n.text.clone();
        let key = n.key();
        let twin = locals
            .get(&key)
            .or_else(|| locals.values().find(|l| l.published == clarity));
        if let Some(first) = twin {
            return fail_on(
                &n,
                if first.source == source {
                    format!("duplicate binding `{n}`")
                } else {
                    format!(
                        "duplicate binding: `{}` and `{n}` give the same Clarity name \
                         `{clarity}`; rename one of the two",
                        first.source
                    )
                },
            );
        }
        if let Some(symbol) = self.globals.get(&clarity) {
            if symbol.role == Role::Contract {
                return fail_on(
                    &n,
                    format!(
                        "the {what} `{n}` takes the name of the imported contract `{}` (line {}), \
                         which a reference could not tell from it: rename the {what}",
                        symbol.source,
                        self.line(symbol.at)
                    ),
                );
            }
            return fail_on(
                &n,
                format!(
                    "the {what} `{n}` takes the Clarity name `{clarity}`, already held by \
                     {}. Clarity forbids shadowing a definition of the contract: rename the \
                     {what}",
                    symbol.described(self.line(symbol.at))
                ),
            );
        }
        // In the copy of a function of a module (v0.23), a reference finds the binding by its
        // spelling first, and the copy publishes it under another name when it collides
        // (modules.rs, `Collisions`).
        let renamed = self.renamed.get(&key).filter(|_| !self.copying);
        if let Some(symbol) = renamed.and_then(|p| self.globals.get(p)) {
            return fail_on(
                &n,
                format!(
                    "the {what} `{n}` is spelled like the {} `{}` (line {}), published under \
                     another name by @name: a reference could not tell which one it designates; \
                     rename the {what}",
                    symbol.role.label(),
                    symbol.source,
                    self.line(symbol.at)
                ),
            );
        }
        locals.insert(
            key,
            Local {
                source,
                published: clarity.clone(),
                interface,
                at: n.at,
                parameter,
            },
        );
        Ok(clarity)
    }
    fn module(&mut self, m: &Module) -> Result<Document> {
        let mut forms = vec![];
        let mut uses = vec![];
        // The doc comments of the forms, when the published Clarity holds them (v0.13).
        let mut comments: Vec<Comments> = vec![];
        let names = (m.emission != Mode::None).then(|| self.published_names(m));
        // The code run at deployment (v0.18), lowered in its place and emitted last.
        let mut deployed = vec![];
        for d in &m.decls {
            if let DeclKind::Init(body) = &d.kind {
                deployed = self.init(body)?;
                continue;
            }
            let lowered = self.decl(d)?;
            if let DeclKind::Use(alias, _) = &d.kind {
                uses.push((forms.len(), alias.text.clone()));
            }
            // A declaration that Clarity does not define (a struct, a type alias) has no form.
            if let Some(names) = names.as_ref().filter(|_| !lowered.is_empty()) {
                comments.push(self.comments(d, m.emission, names)?);
                comments.extend((1..lowered.len()).map(|_| Comments::default()));
            }
            forms.extend(lowered)
        }
        // `init` runs after every declaration, wherever it is written (v0.18): its forms come
        // after every form of the contract and the helpers, those that it adds included. Nothing
        // is written above them in the modes `summary` and `full`.
        forms.append(&mut self.helpers);
        forms.extend(deployed);
        // An imported trait is declared by `use-trait` when the contract names it in a type,
        // `<Alias>`, in Lucid or in a `clarity` block; `implements` takes its path.
        let others: Vec<Form> = forms
            .iter()
            .enumerate()
            .filter(|(i, _)| !uses.iter().any(|(at, _)| at == i))
            .map(|(_, f)| f.clone())
            .collect();
        let text = Document::render(&others).text;
        for (index, alias) in uses.into_iter().rev() {
            if !text.contains(&format!("<{alias}>")) {
                forms.remove(index);
                if index < comments.len() {
                    comments.remove(index);
                }
            }
        }
        let Some(names) = names else {
            return Ok(Document::render(&forms));
        };
        let header = match &m.doc {
            Some(doc) => docs::published(doc, m.emission, &|n| names.resolve(n))
                .or_else(|(at, end, message)| fail_span(at, end, message))?,
            None => vec![],
        };
        Ok(Document::documented(&forms, &comments, &header))
    }
    // The names that a doc comment can link to, and the names they publish (v0.13): the
    // declarations of the contract under their Clarity names, the types as written, a contract
    // imported by name as its literal, the members of the structs and interfaces.
    fn published_names(&self, m: &Module) -> Published {
        let mut out = Published::default();
        if !m.library {
            out.names
                .insert(m.name.text.clone(), names::label(&m.name.text));
        }
        for d in &m.decls {
            match &d.kind {
                DeclKind::Const(n, ..)
                | DeclKind::State(n, ..)
                | DeclKind::Map(n, ..)
                | DeclKind::Ft(n, _)
                | DeclKind::Nft(n, _)
                | DeclKind::Fn(_, n, ..) => {
                    out.names.insert(n.text.clone(), n.clarity());
                }
                DeclKind::Alias(n, _) | DeclKind::Use(n, _) => {
                    out.names.insert(n.text.clone(), n.text.clone());
                }
                DeclKind::Contract(n, c) => {
                    let literal = self.contract(c, false).map_or(n.text.clone(), |(l, _)| l);
                    out.names.insert(n.text.clone(), literal);
                }
                DeclKind::Struct(n, fields) => {
                    out.names.insert(n.clone(), n.clone());
                    let fields = fields.iter().map(|(f, _)| (f.text.clone(), f.clarity()));
                    out.members.insert(n.clone(), (n.clone(), fields.collect()));
                }
                DeclKind::Trait(n, methods) => {
                    out.names.insert(n.text.clone(), n.clarity());
                    let methods = methods.iter().map(|(f, ..)| (f.text.clone(), f.clarity()));
                    out.members
                        .insert(n.text.clone(), (n.clarity(), methods.collect()));
                }
                DeclKind::Native(forms) => {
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
                        out.names.insert(name.clone(), name);
                    }
                }
                DeclKind::Implements(_)
                | DeclKind::Init(_)
                | DeclKind::Property(..)
                | DeclKind::Invariant(..) => {}
            }
        }
        out
    }
    // The doc comment of a declaration in the published Clarity, in the mode `mode`: that of a
    // declaration that Clarity defines (a function, private ones in the mode `full` only, a
    // constant, imported ones included, a variable, a map, a token, a trait and its methods);
    // nothing for a struct or a type alias, which Clarity does not define.
    fn comments(&self, d: &Decl, mode: Mode, names: &Published) -> Result<Comments> {
        let mut out = Comments::default();
        let params: &[(Name, Type)] = match &d.kind {
            DeclKind::Fn(visibility, _, params, ..)
                if mode == Mode::Full || visibility != "private" =>
            {
                params
            }
            DeclKind::Const(..)
            | DeclKind::State(..)
            | DeclKind::Map(..)
            | DeclKind::Ft(..)
            | DeclKind::Nft(..)
            | DeclKind::Trait(..) => &[],
            _ => return Ok(out),
        };
        let lines = |doc: &Option<Doc>, params: &[(Name, Type)]| -> Result<Vec<String>> {
            let Some(doc) = doc else {
                return Ok(vec![]);
            };
            let resolve = |n: &str| match params.iter().find(|(p, _)| p.text == n) {
                Some((p, _)) => Some(p.clarity()),
                None => names.resolve(n),
            };
            docs::published(doc, mode, &resolve).or_else(|(at, end, message)| {
                match &d.origin {
                    Origin::Source => fail_span(at, end, message),
                    // A constant of another file: its doc was checked in its file (modules.rs);
                    // a line still fails here when a link that this contract resolves makes it a
                    // directive.
                    _ => fail(
                        d.at,
                        format!("the doc comment of this imported constant: {message}"),
                    ),
                }
            })
        };
        out.lines = lines(&d.doc, params)?;
        if let DeclKind::Trait(_, methods) = &d.kind {
            for ((_, params, _), doc) in methods.iter().zip(&d.members) {
                out.methods.push(lines(doc, params)?);
            }
        }
        Ok(out)
    }
    // The type a type alias stands for, through any number of aliases; any other type as it
    // is written. An unknown name, or a recursive alias, stays: `ty` reports it.
    fn underlying(&self, t: &Type) -> Type {
        let mut t = t.clone();
        for _ in 0..=self.type_aliases.len() {
            match &t {
                Type::Named(n) if self.type_aliases.contains(n) => match self.aliases.get(n) {
                    Some(named) => t = named.clone(),
                    None => break,
                },
                _ => break,
            }
        }
        t
    }
    fn ty(&self, t: &Type, at: At) -> Result<Form> {
        self.expand(t, at, &mut BTreeSet::new())
    }
    fn expand(&self, t: &Type, at: At, open: &mut BTreeSet<String>) -> Result<Form> {
        match t {
            Type::Bound(n) => Ok(atom(at, n)),
            Type::Named(n) if matches!(n.as_str(), "int" | "uint" | "principal" | "bool") => {
                Ok(atom(at, n))
            }
            Type::Named(n) | Type::Alias(n) => {
                let Some(named) = self.aliases.get(n).cloned() else {
                    let mut e = Error {
                        at,
                        message: format!("unknown type `{n}`"),
                        ..Error::default()
                    };
                    e.names_mut();
                    return Err(e);
                };
                if !open.insert(n.clone()) {
                    return fail(
                        at,
                        if self.type_aliases.contains(n) {
                            format!(
                                "recursive type alias `{n}`: a type alias is replaced by its \
                                 type, which cannot contain the alias, directly or through \
                                 another type"
                            )
                        } else {
                            format!("recursive struct `{n}`")
                        },
                    );
                }
                // A type of another file is shown at its import, in the source map.
                let foreign = self.imported_types.contains(n) && !self.foreign.get();
                self.foreign.set(self.foreign.get() || foreign);
                let out = self.expand(&named, at, open);
                if foreign {
                    self.foreign.set(false);
                }
                open.remove(n);
                let mut out = out?;
                if let Some(&imported) = self.types.get(n).filter(|_| foreign) {
                    if self
                        .src
                        .get(imported..)
                        .is_some_and(|s| s.starts_with(n.as_str()))
                    {
                        out.range = Some((imported, imported + n.len()));
                    }
                }
                Ok(out)
            }
            Type::Trait(n) => {
                let Some(alias) = self.trait_named(n)? else {
                    return Err(Self::names_error(n, format!("unknown trait `{n}`")));
                };
                Ok(atom(at, format!("<{alias}>")))
            }
            Type::Tuple(p) => {
                let mut fields = vec![];
                for (n, t) in p.iter() {
                    fields.push(list(
                        at,
                        vec![atom(at, self.field(n)), self.expand(t, at, open)?],
                    ))
                }
                let mut tuple = app(at, "tuple", fields);
                if !self.foreign.get() {
                    tuple.range = self.braces(p);
                }
                Ok(tuple)
            }
            Type::Form(n, args) => {
                let (name, rev) = match n.as_str() {
                    "Result" => ("response", false),
                    "List" => ("list", true),
                    "Buff" => ("buff", false),
                    "Ascii" => ("string-ascii", false),
                    "Utf8" => ("string-utf8", false),
                    "optional" => ("optional", false),
                    _ => unreachable!(),
                };
                let mut a = args
                    .iter()
                    .map(|v| self.expand(v, at, open))
                    .collect::<Result<Vec<_>>>()?;
                if rev {
                    a.reverse()
                }
                Ok(app(at, name, a))
            }
        }
    }
    // The braces of a tuple type written in this file, `{ a: uint }`, found from its first field:
    // the `{` before it, and the `}` that closes it. `None` if the source does not read so.
    fn braces(&self, fields: &Params) -> Option<(At, At)> {
        let (first, _) = fields.first()?;
        let written = if first.exact {
            format!("`{}`", first.text)
        } else {
            first.text.clone()
        };
        if !self.src.get(first.at..)?.starts_with(&written) {
            return None;
        }
        let open = self.src[..first.at].trim_end();
        open.ends_with('{').then_some(())?;
        let start = open.len() - 1;
        let mut lexer = crate::lexer::Lexer::new(self.src);
        lexer.pos = start;
        let mut depth = 0usize;
        loop {
            let token = lexer.next().ok()?;
            match token.text.as_str() {
                _ if token.kind == crate::lexer::Kind::End => return None,
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((start, lexer.pos));
                    }
                }
                _ => {}
            }
        }
    }
    // The `Trait<I>` that a type to decode holds, through its structs.
    fn holds_trait(&self, t: &Type, open: &mut BTreeSet<String>) -> Option<String> {
        match t {
            Type::Trait(n) => Some(format!("Trait<{n}>")),
            Type::Form(_, args) => args.iter().find_map(|t| self.holds_trait(t, open)),
            Type::Tuple(fields) => fields.iter().find_map(|(_, t)| self.holds_trait(t, open)),
            Type::Named(n) | Type::Alias(n) => {
                let named = self.aliases.get(n)?.clone();
                if !open.insert(n.clone()) {
                    return None;
                }
                let held = self.holds_trait(&named, open);
                open.remove(n);
                held
            }
            Type::Bound(_) => None,
        }
    }
    fn params(&self, at: At, p: &Params) -> Result<Vec<Form>> {
        p.iter()
            .map(|(n, t)| Ok(list(at, vec![atom(at, n.clarity()), self.ty(t, at)?])))
            .collect()
    }
    // Whether Clarity's definition sorter reads a definition of the contract in the Clarity type
    // `ty` (v0.20): it takes a keyword of a type, `optional` in `(optional uint)` or `uint`, for a
    // mention of the definition of that name, and the field of a tuple for none (recursion.rs). A
    // witness of that type, called in a definition that the one named reaches, would close a cycle
    // that the contract does not hold (`detected interdependent functions`, found in 16e).
    fn names_definition(&self, ty: &Form) -> bool {
        match &ty.body {
            Body::Atom(a) => self
                .globals
                .get(a)
                .is_some_and(|s| s.role != Role::Contract),
            Body::List(v) if v.first().is_some_and(|head| is_atom(head, "tuple")) => {
                v[1..].iter().any(|field| match &field.body {
                    Body::List(pair) => pair.get(1).is_some_and(|t| self.names_definition(t)),
                    _ => false,
                })
            }
            Body::List(v) => v.iter().any(|f| self.names_definition(f)),
            Body::Raw(_) => false,
        }
    }
    // Witnesses run only through static analysis in a separate temporary contract.
    // The exported contract never calls a witness or pays for one.
    fn witness(&mut self, at: At, t: &Type) -> Result<String> {
        let name = self.fresh("check");
        let arg = self.fresh("arg");
        let ty = self.ty(t, at)?;
        let sig = app(at, &name, vec![list(at, vec![atom(at, arg), ty])]);
        self.helpers
            .push(app(at, "define-private", vec![sig, atom(at, "true")]));
        Ok(name)
    }
    // A value checked against its annotation, in the probe: given to a witness. A witness whose
    // type names a definition of the contract is left out: the value is written alone.
    fn annotated(&mut self, at: At, t: Option<&Type>, e: Form) -> Result<Form> {
        let Some(t) = t else { return Ok(e) };
        let ty = self.ty(t, at)?;
        if !self.check || self.names_definition(&ty) {
            return Ok(e);
        }
        let witness = self.witness(at, t)?;
        let n = self.fresh("value");
        let binds = list(at, vec![list(at, vec![atom(at, &n), e])]);
        Ok(app(
            at,
            "let",
            vec![binds, app(at, &witness, vec![atom(at, &n)]), atom(at, &n)],
        ))
    }
    fn decl(&mut self, d: &Decl) -> Result<Vec<Form>> {
        use DeclKind::*;
        let at = d.at;
        let empty = Locals::new();
        let f = match &d.kind {
            Native(forms) => return Ok(forms.iter().map(|f| raw(f.at, &f.text)).collect()),
            Struct(n, _) => {
                let t = Type::Alias(n.clone());
                self.ty(&t, at)?;
                if self.check {
                    self.witness(at, &t)?;
                }
                return Ok(vec![]);
            }
            // Nothing is emitted: each use is replaced by the type, checked here once.
            Alias(n, _) => {
                let t = Type::Alias(n.text.clone());
                self.ty(&t, n.at)?;
                if self.check {
                    self.witness(n.at, &t)?;
                }
                return Ok(vec![]);
            }
            // Lowered after every declaration (`module`); the forms of a test file, by `tests`.
            Contract(..) | Init(_) => return Ok(vec![]),
            Property(n, p, b) => self.property(at, n, p, b)?,
            Invariant(n, b) => {
                self.inside = true;
                self.invariant = true;
                let body = self.block(b, &empty, Pos::Terminal);
                self.invariant = false;
                self.inside = false;
                let sig = list(at, vec![atom(at, format!("invariant-{}", n.clarity()))]);
                app(at, "define-read-only", vec![sig, body?])
            }
            Const(n, t, e) => {
                self.copying = matches!(d.origin, Origin::Imported { .. } | Origin::Hidden { .. });
                // Its annotation was written in another file: no range from it (`braces`).
                self.foreign.set(self.copying);
                let expr = self.expr(e, &empty);
                self.copying = false;
                let annotated = expr.and_then(|expr| self.annotated(at, t.as_ref(), expr));
                self.foreign.set(false);
                app(
                    at,
                    "define-constant",
                    vec![atom(at, n.clarity()), annotated?],
                )
            }
            State(n, t, e) => app(
                at,
                "define-data-var",
                vec![
                    atom(at, n.clarity()),
                    self.ty(t, at)?,
                    self.expr(e, &empty)?,
                ],
            ),
            Map(n, k, v) => app(
                at,
                "define-map",
                vec![atom(at, n.clarity()), self.ty(k, at)?, self.ty(v, at)?],
            ),
            Ft(n, cap) => {
                let mut args = vec![atom(at, n.clarity())];
                if let Some(c) = cap {
                    args.push(self.expr(c, &empty)?)
                }
                app(at, "define-fungible-token", args)
            }
            Nft(n, t) => app(
                at,
                "define-non-fungible-token",
                vec![atom(at, n.clarity()), self.ty(t, at)?],
            ),
            Fn(vis, name, p, ret, b) => {
                // A function of a module copied into the contract (v0.23) reads the names copied
                // with it.
                self.copying = matches!(d.origin, Origin::Imported { .. } | Origin::Hidden { .. });
                let n = &name.clarity();
                if vis == "public"
                    && !matches!(self.underlying(ret), Type::Form(k, _) if k == "Result")
                {
                    return fail(at, "a public function must declare Result<T,E>");
                }
                let mut locals = Locals::new();
                for (n, t) in p {
                    let interface = match self.underlying(t) {
                        Type::Trait(alias) => self.trait_named(&alias)?,
                        _ => None,
                    };
                    self.bind(&mut locals, n, interface, true)?;
                }
                let params = self.params(at, p)?;
                let sig = app(at, n, params.clone());
                let op = match vis.as_str() {
                    "readonly" => "define-read-only",
                    "public" => "define-public",
                    _ => "define-private",
                };
                self.inside = true;
                self.flat = self.flattened.contains(&at);
                let serial = self.serial;
                let mut body = self.block(b, &locals, Pos::Terminal);
                // S1 nests the rest of a terminal block in a branch. Beyond what the simnet of
                // Clarinet deploys, the function is lowered without it, as its guards are
                // elsewhere (`(asserts! (not c) (begin A e))`, S2), if that nests less. The
                // probe repeats the choice made for the program.
                if let (Ok(form), false, false) = (&body, self.check, self.flat) {
                    let nested = |f: &Form| {
                        let defined = app(at, op, vec![sig.clone(), f.clone()]);
                        let text = Document::render(&[defined]).text;
                        crate::clarity::nesting(&text)
                            .first()
                            .map_or(0, |n| n.simnet)
                    };
                    let with_s1 = nested(form);
                    if with_s1 > crate::clarity::SIMNET_DEPTH {
                        let after = self.serial;
                        self.serial = serial;
                        self.flat = true;
                        let flat = self.block(b, &locals, Pos::Terminal);
                        match flat {
                            Ok(flat) if nested(&flat) < with_s1 => {
                                body = Ok(flat);
                                self.flattened.insert(at);
                                self.serial = self.serial.max(after);
                            }
                            _ => self.serial = after,
                        }
                    }
                }
                self.flat = false;
                self.inside = false;
                let body = body?;
                // A function named as a native function that it shadows (`unlocks`) is not
                // called by its name: its declared type stays the type checker's.
                let named = self.callable(name, n).is_ok();
                if self.check && named {
                    let w = self.witness(at, ret)?;
                    let checker = self.fresh("returns");
                    let args = p.iter().map(|(a, _)| atom(at, a.clarity())).collect();
                    self.helpers.push(app(
                        at,
                        "define-private",
                        vec![
                            app(at, &checker, params),
                            app(at, &w, vec![app(at, n, args)]),
                        ],
                    ));
                }
                self.copying = false;
                app(at, op, vec![sig, body])
            }
            Use(n, path) => app(
                at,
                "use-trait",
                vec![atom(at, &n.text), atom(at, self.trait_path(path)?.0)],
            ),
            Implements(path) => app(at, "impl-trait", vec![atom(at, self.trait_path(path)?.0)]),
            Trait(n, methods) => {
                let mut out = vec![];
                for (name, p, t) in methods {
                    let args = p
                        .iter()
                        .map(|(_, t)| self.ty(t, at))
                        .collect::<Result<_>>()?;
                    out.push(app(
                        at,
                        &name.clarity(),
                        vec![list(at, args), self.ty(t, at)?],
                    ))
                }
                app(
                    at,
                    "define-trait",
                    vec![atom(at, n.clarity()), list(at, out)],
                )
            }
        };
        Ok(vec![f])
    }
    fn block(&mut self, b: &Block, parent: &Locals, pos: Pos) -> Result<Form> {
        Ok(sequence(self.block_forms(b, parent, pos)?))
    }
    // The block of `init` (v0.18): an instruction block, each of its forms a top-level form, in
    // order, without the `true` that ends it. A `let` takes the rest of the block into its body,
    // as in a function. `let _ = e;` before any other `let` is `e` alone: Clarity leaves a
    // response unchecked at the top level, and refuses one in the body of a `let`, where it
    // stays bound. Its exits stop the deployment: `?`, `require` and `?? return` lower as in a
    // function, to forms that Clarity accepts at the top level.
    // The names that Rendezvous reads in a contract with tests (v0.20), refused at their
    // declaration in the contract and in its test files: `context` and `update-context`, a
    // private `test-…`, which it would run as a property, a read-only `invariant-…` or
    // `can-test-…`, which it would run as an invariant or a filter of cases. And the Clarity name
    // of each property and invariant, which no other definition may hold.
    fn reserved(&self, module: &Module) -> Result<()> {
        let refused = |name: &str, access: &str| {
            let why = match name {
                RENDEZVOUS_CONTEXT | UPDATE_CONTEXT => {
                    "it keeps there the calls that it counts for the invariants"
                }
                _ if name.starts_with("test-") => "it would run it as a property",
                _ if name.starts_with("invariant-") => "it would run it as an invariant",
                _ => "it would call it to discard the cases of a property",
            };
            let reserved = match name {
                RENDEZVOUS_CONTEXT | UPDATE_CONTEXT => true,
                _ if name.starts_with("test-") => access == "private",
                _ => {
                    (name.starts_with("invariant-") || name.starts_with("can-test-"))
                        && access == "readonly"
                }
            };
            reserved.then(|| {
                format!(
                    "the Clarity name `{name}` is one that Rendezvous reads in a contract with \
                     tests: {why}; rename it"
                )
            })
        };
        let mut generated: BTreeMap<String, At> = BTreeMap::new();
        for d in &module.decls {
            use DeclKind::*;
            let (n, access) = match &d.kind {
                Fn(visibility, n, ..) => (n, visibility.as_str()),
                Const(n, ..) | State(n, ..) | Map(n, ..) | Ft(n, _) | Nft(n, _) | Trait(n, _) => {
                    (n, "")
                }
                Property(n, ..) | Invariant(n, _) => {
                    let (prefix, what) = match d.kind {
                        Property(..) => ("test", "property"),
                        _ => ("invariant", "invariant"),
                    };
                    let name = format!("{prefix}-{}", n.clarity());
                    if name.len() > MAX_NAME {
                        return fail_on(
                            n,
                            format!(
                                "the {what} `{n}` is published as `{name}`, longer than the {} \
                                 characters of a Clarity name: shorten it",
                                MAX_NAME
                            ),
                        );
                    }
                    if let Some(first) = generated.insert(name.clone(), n.at) {
                        let line = self.line(first);
                        return fail_on(
                            n,
                            format!(
                                "the {what} of line {line} is already published as `{name}`: \
                                 rename this one"
                            ),
                        );
                    }
                    if let Some(held) = self.holder(&name) {
                        let held = held.described(self.line(held.at));
                        return fail_on(
                            n,
                            format!(
                                "the {what} `{n}` takes the Clarity name `{name}`, already held \
                                 by {held}; rename one of the two"
                            ),
                        );
                    }
                    continue;
                }
                Native(forms) => {
                    for f in forms {
                        let Some(arg) = f.items.get(1) else { continue };
                        let (name, access) = match f.head() {
                            "define-private" => (arg.items.first(), "private"),
                            "define-read-only" => (arg.items.first(), "readonly"),
                            "define-public" => (arg.items.first(), "public"),
                            head if head.starts_with("define-") => (Some(arg), ""),
                            _ => continue,
                        };
                        let Some(name) = name else { continue };
                        if let Some(message) = refused(&name.text, access) {
                            return fail_on(name, message);
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            if d.origin != Origin::Source {
                continue;
            }
            if let Some(message) = refused(&n.clarity(), access) {
                return fail_on(n, message);
            }
        }
        Ok(())
    }
    // `property p(params) { … }` (v0.20): `(define-private (test-p params…) (begin s… (ok
    // true)))`. Its statements are those of a block of instructions: `assume(c)` exits with
    // `(ok false)`, `assert(c)` and `?` with the error string of their failure (`failure`).
    fn property(&mut self, at: At, n: &Name, p: &Params, b: &Block) -> Result<Form> {
        let mut locals = Locals::new();
        for (n, t) in p {
            let interface = match self.underlying(t) {
                Type::Trait(alias) => self.trait_named(&alias)?,
                _ => None,
            };
            self.bind(&mut locals, n, interface, true)?;
        }
        let params = self.params(at, p)?;
        let name = format!("test-{}", n.clarity());
        let sig = app(at, &name, params);
        self.inside = true;
        self.property = Some(None);
        let body = (|| {
            let mut steps = vec![];
            for s in &b.stmts {
                self.step(s, &mut locals, false, &mut steps)?;
            }
            let end = b.tail.at;
            let passed = app(end, "ok", vec![atom(end, "true")]);
            Ok(sequence(fold(steps, VecDeque::from([passed]))))
        })();
        let longest = self.property.take().flatten();
        self.inside = false;
        if !self.check {
            self.failures.push((name, longest));
        }
        Ok(app(at, "define-private", vec![sig, body?]))
    }
    // Where a failure stands and what it says (v0.20): `F:L:C: text`, `F` the test file relative
    // to the manifest, `L:C` the line and the column of `at` in it, a character of `text` outside
    // printable ASCII written `\u{…}`, which a string of Clarity cannot hold.
    fn located(&self, at: At, text: &str) -> String {
        let (shown, line, column) = match self.tests.and_then(|t| t.file(at)) {
            Some(f) => {
                let p = crate::diagnostics::Position::of(&f.source, at - f.base);
                (f.shown.as_str(), p.line, p.column)
            }
            None => {
                let p = crate::diagnostics::Position::of(self.src, at);
                ("", p.line, p.column)
            }
        };
        let mut out = format!("{shown}:{line}:{column}: ");
        for c in text.chars() {
            if (' '..='~').contains(&c) {
                out.push(c);
            } else {
                out.push_str(&format!("\\u{{{:x}}}", c as u32));
            }
        }
        out
    }
    // A string of Clarity that holds `message`, a property's failure, whose longest length it
    // keeps for the error type of the property: `extra` characters added to it at run time.
    fn message(&mut self, at: At, message: &str, extra: usize) -> Form {
        let length = message.len() + extra;
        if let Some(longest) = &mut self.property {
            *longest = Some(longest.map_or(length, |l: usize| l.max(length)));
        }
        let escaped = message.replace('\\', "\\\\").replace('"', "\\\"");
        atom(at, format!("\"{escaped}\""))
    }
    // The failure of `assert(c)` at `at`: the string `F:L:C: assert(c)`.
    fn failure(&mut self, at: At, text: &str) -> Form {
        let message = self.located(at, text);
        self.message(at, &message, 0)
    }
    // `assume(c)` and `assert(c)` (v0.20): `(asserts! c (ok false))` and `(asserts! c (err
    // "F:L:C: assert(c)"))`. Out of `step`, whose frame a deep recursion repeats.
    #[inline(never)]
    fn check(&mut self, at: At, check: Check, c: &Expr, locals: &Locals) -> Result<Form> {
        let what = format!("the condition of `{}`", check.word());
        let test = self.reading(what, |l| l.expr(c, locals))?;
        let exit = match check {
            Check::Assume => app(at, "ok", vec![atom(at, "false")]),
            Check::Assert => {
                let text = format!("assert({})", self.written(c));
                let message = self.failure(at, &text);
                app(at, "err", vec![message])
            }
        };
        Ok(app(at, "asserts!", vec![test, exit]))
    }
    // `x?`, its subject lowered to `value`: `(try! x)`, or in a property, where it fails the case,
    // `failing`. Out of `expression`, whose frame a deep recursion repeats.
    #[inline(never)]
    fn propagated(&mut self, e: &Expr, x: &Expr, value: Form) -> Form {
        if self.property.is_some() {
            return self.failing(e, x, value);
        }
        app(e.at, "try!", vec![value])
    }
    // `x?` in a property (v0.20), whose subject is lowered to `value`: its content, or the case
    // fails at `x?` with what it gave. An integer error is written in the failure, which builds it
    // only then: `(let ((r x)) (asserts! (is-ok r) (err (concat "F:L:C: x? gave (err u" (concat
    // (int-to-ascii (unwrap-err-panic r)) ")")))) (unwrap-panic r))`, the digits at most 40
    // characters (`int-to-ascii`). Another error, or `none`, is said by a word: `(unwrap! x (err
    // "F:L:C: x? gave an error"))`, `gave none`.
    fn failing(&mut self, e: &Expr, x: &Expr, value: Form) -> Form {
        let at = e.at;
        let text = self.written(e);
        let shape = self.typed.of(x).shape().0.clone();
        let integer = match &shape {
            Ty::Response(_, error) => match error.shape().0 {
                Ty::Uint => Some("u"),
                Ty::Int => Some(""),
                _ => None,
            },
            _ => None,
        };
        let Some(u) = integer else {
            let gave = match shape {
                Ty::Optional(_) => "none",
                _ => "an error",
            };
            let failure = self.failure(at, &format!("{text} gave {gave}"));
            return app(at, "unwrap!", vec![value, app(at, "err", vec![failure])]);
        };
        let prefix = self.located(at, &format!("{text} gave (err {u}"));
        let prefix = self.message(at, &prefix, 41);
        let r = self.fresh("x");
        let digits = app(
            at,
            "int-to-ascii",
            vec![app(at, "unwrap-err-panic", vec![atom(at, &r)])],
        );
        let said = app(
            at,
            "concat",
            vec![prefix, app(at, "concat", vec![digits, atom(at, "\")\"")])],
        );
        app(
            at,
            "let",
            vec![
                list(at, vec![list(at, vec![atom(at, &r), value])]),
                app(
                    at,
                    "asserts!",
                    vec![
                        app(at, "is-ok", vec![atom(at, &r)]),
                        app(at, "err", vec![said]),
                    ],
                ),
                app(at, "unwrap-panic", vec![atom(at, r)]),
            ],
        )
    }
    // `called(f)` in an invariant (v0.20): `(default-to u0 (get called (map-get? context "f")))`,
    // `"f"` the Clarity name of the public function `f`, which the type checker checks.
    #[inline(never)]
    fn called(&mut self, at: At, args: &[Expr]) -> Result<Form> {
        let function = match args {
            [Expr {
                kind: ExprKind::Name(f),
                ..
            }] => match self.resolve(f, &Locals::new())? {
                Some(Target::Global(name, Role::Function)) => Some(name),
                _ => None,
            },
            _ => None,
        };
        let Some(name) = function else {
            return fail(
                at,
                "`called(f)` counts the successful calls of a public function of the contract: \
                 `f` names one, `called(transfer)`",
            );
        };
        let entry = app(
            at,
            "map-get?",
            vec![
                atom(at, RENDEZVOUS_CONTEXT),
                atom(at, format!("\"{name}\"")),
            ],
        );
        let count = app(at, "get", vec![atom(at, "called"), entry]);
        Ok(app(at, "default-to", vec![atom(at, "u0"), count]))
    }
    fn init(&mut self, b: &Block) -> Result<Vec<Form>> {
        self.inside = true;
        let forms = self.init_forms(b);
        self.inside = false;
        let mut forms = Vec::from(forms?);
        // The deployment has no result: a final value is refused, a response with what handles
        // it (Clarity would leave it unchecked at the top level).
        if b.end == End::Value {
            let written = self.written(&b.tail);
            return fail_on(
                &b.tail,
                if self.typed.of(&b.tail).is_response() {
                    format!(
                        "the block of `init` has no value: handle `{written}` with `?`, which \
                         stops the deployment on an error, or ignore it with `let _ = …;`"
                    )
                } else {
                    format!("the block of `init` has no value: end `{written}` with `;`")
                },
            );
        }
        let ends_true = |f: &Form| matches!(&f.body, Body::Atom(t) if t == "true");
        if forms.last().is_some_and(ends_true) {
            forms.pop();
        }
        // Nor in the body of a `let` that holds another form.
        if let Some(Form {
            body: Body::List(v),
            ..
        }) = forms.last_mut()
        {
            let head = matches!(v.first().map(|h| &h.body), Some(Body::Atom(h)) if h == "let");
            if head && v.len() > 3 && v.last().is_some_and(ends_true) {
                v.pop();
            }
        }
        Ok(forms)
    }
    fn init_forms(&mut self, b: &Block) -> Result<VecDeque<Form>> {
        let mut locals = Locals::new();
        let mut steps = Vec::new();
        for s in &b.stmts {
            match s {
                Stmt::Let(at, n, t, e)
                    if n.placeholder() && steps.iter().all(|s| !matches!(s, Step::Bind(..))) =>
                {
                    let expr =
                        self.reading(format!("the value of `{n}`"), |l| l.expr(e, &locals))?;
                    steps.push(Step::Value(self.annotated(*at, t.as_ref(), expr)?));
                }
                _ => self.step(s, &mut locals, false, &mut steps)?,
            }
        }
        let tail = self.expr_in(&b.tail, &locals, Pos::Instruction)?;
        Ok(fold(steps, VecDeque::from([tail])))
    }
    // `return` ends a block whose value is read: the diagnostic says what reads it.
    fn misplaced_return(&self) -> String {
        format!(
            "return ends a block whose value is read (here: {}): {UNREAD_RETURN}",
            self.reading.as_deref().unwrap_or("a read value")
        )
    }
    // Lowers with `what` as the reader of the values below, for the diagnostic of a `return`
    // that ends a block whose value is read.
    fn reading<T>(
        &mut self,
        what: impl Into<String>,
        lower: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let outer = self.reading.replace(what.into());
        let result = lower(self);
        self.reading = outer;
        result
    }
    // The expressions of a block, in order: a single one unless the block starts with
    // statements that bind nothing.
    fn block_forms(&mut self, b: &Block, parent: &Locals, pos: Pos) -> Result<VecDeque<Form>> {
        if pos == Pos::Value && b.end == End::Return {
            return fail(exit_at(b), self.misplaced_return());
        }
        let mut locals = parent.clone();
        // A match arm written as one instruction: `(asserts! c e)` alone, without `true`.
        if let ([s @ (Stmt::Require(..) | Stmt::Store(..))], true, Pos::Instruction) =
            (b.stmts.as_slice(), b.bare, pos)
        {
            let mut steps = vec![];
            self.step(s, &mut locals, false, &mut steps)?;
            if let [Step::Value(form)] = steps.as_slice() {
                return Ok(VecDeque::from([form.clone()]));
            }
        }
        let mut steps = Vec::new();
        for s in &b.stmts {
            self.step(s, &mut locals, pos == Pos::Terminal, &mut steps)?;
        }
        let tail = match (b.returns, pos) {
            // `return e;` leaves the function from an instruction block: `asserts!` is the only
            // form that exits after statements, whatever the position (limit 3).
            (Some(at), Pos::Instruction) => {
                let exit = self.expr_in(&b.tail, &locals, Pos::Terminal)?;
                app(at, "asserts!", vec![atom(at, "false"), exit])
            }
            (Some(_), _) => self.expr_in(&b.tail, &locals, Pos::Terminal)?,
            (None, _) => self.expr_in(&b.tail, &locals, pos)?,
        };
        let mut forms = fold(steps, VecDeque::from([tail]));
        // F3 (v0.13): a block whose only form is an `asserts!`, a `var-set` or a `map-set` (a
        // `require`, a guard, an assignment) before a `true` is that form: each of them is a
        // `bool` that is `true` whenever it returns, so the block has the same value and the
        // same type. The `true` is the one the parser adds to an instruction block, a written
        // `return true;` (a function body, a terminal branch), or, since v0.19, the value
        // `true` of a branch read: `(match o v (asserts! c e) true)`, as hand-written Clarity
        // does, for `(match o v (begin (asserts! c e) true) true)`, `(var-set x v)` for the body
        // `{ x = v; return true; }`, and `(and c (var-set x v))` for `if c { x = v; true } else
        // { false }` (A1).
        if let [only, end] = forms.make_contiguous() {
            let head = match &only.body {
                Body::List(v) => v.first().map(|h| &h.body),
                _ => None,
            };
            if matches!(head, Some(Body::Atom(h)) if matches!(h.as_str(), "asserts!" | "var-set" | "map-set"))
                && is_atom(end, "true")
            {
                forms.pop_back();
            }
        }
        Ok(forms)
    }
    // A statement of a block. `terminal`: the value of the block is the result of the
    // function, and a statement that leaves it may take the rest of the block as a branch.
    fn step(
        &mut self,
        s: &Stmt,
        locals: &mut Locals,
        terminal: bool,
        steps: &mut Vec<Step>,
    ) -> Result<()> {
        let step = match s {
            Stmt::Let(at, n, t, e) => {
                let expr = self.reading(format!("the value of `{n}`"), |l| l.expr(e, locals))?;
                // A binding whose value is a `Trait<I>` is one too: `let same = token;`.
                let interface = trait_of(self.typed.of(e));
                let name = self.binder(locals, n, interface)?;
                Step::Bind(*at, name, self.annotated(*at, t.as_ref(), expr)?)
            }
            Stmt::Store(at, place, op, e) => {
                let what = format!("the value assigned to `{}`", self.written(place));
                let form = self.reading(what, |l| l.store(*at, place, op.as_deref(), e, locals))?;
                Step::Value(form)
            }
            Stmt::Require(at, c, e) => {
                let test = self.reading("the condition of require", |l| l.expr(c, locals))?;
                let exit = self.reading("the exit value of require", |l| l.exit(e, locals))?;
                Step::Value(app(*at, "asserts!", vec![test, exit]))
            }
            Stmt::If(cond) => return self.conditional(cond, locals, terminal, steps),
            // `assume(c);` discards the case, `assert(c);` fails it (v0.20).
            Stmt::Check(at, check, c) => Step::Value(self.check(*at, *check, c, locals)?),
            Stmt::Eval(e) if matches!(e.kind, ExprKind::Assets(_)) => {
                // A body that ends with a response (v0.18): what propagates its error.
                let carried = self.typed.carrier(e).map_or(String::new(), |scope| {
                    let written = |x: &Expr| self.written(x);
                    format!(". {}", crate::typer::carried_hint(scope, &written, true))
                });
                return fail_on(
                    &e,
                    format!(
                        "ignored result: this block returns a Result<T, uint> that says whether \
                         the allocations were respected; handle it with `?`, `?? return e`, \
                         `match` or `let _ = … ;`{carried}"
                    ),
                );
            }
            Stmt::Eval(e) => {
                let what = "a statement whose branches end with values";
                Step::Value(self.reading(what, |l| l.expr(e, locals))?)
            }
        };
        steps.push(step);
        Ok(())
    }
    // An `if`, `if let` or `match` used as a statement (R4 to R6 of the v0.11). Its branches
    // are instruction blocks; one that ends with `return e` leaves the function.
    fn conditional(
        &mut self,
        cond: &Cond,
        locals: &Locals,
        terminal: bool,
        steps: &mut Vec<Step>,
    ) -> Result<()> {
        let mut open = vec![];
        continuing(cond, &mut open);
        // Every branch returns, in a terminal block: the statement is the value of the block,
        // `(if c x y)`, and nothing follows it (the parser refuses an unreachable statement).
        if terminal && open.is_empty() {
            let form = match self.split(cond, locals)? {
                Part::Done(form) => form,
                Part::Rest(_) => unreachable!("no branch continues"),
            };
            steps.push(Step::Split(Box::new(move |_| form)));
            return Ok(());
        }
        if let Test::Bool(test) = &cond.test {
            // The guard `if c { return e; }`: `(asserts! (not c) e)`, wherever it stands.
            if cond.then.stmts.is_empty() && cond.then.returns.is_some() {
                let pass = self.reading("the condition of if", |l| l.negated(test, locals))?;
                let value = self.expr_in(&cond.then.tail, locals, Pos::Terminal)?;
                steps.push(Step::Value(app(cond.at, "asserts!", vec![pass, value])));
                return self.otherwise(cond.otherwise.as_ref(), locals, terminal, steps);
            }
        }
        // S1: in a terminal block, the only branch that continues takes the rest of the block,
        // when it binds no name of the source (`(if c (begin A e) rest)`, `(match o v (begin A
        // e) rest)`).
        if terminal && open == [false] && !self.flat {
            let Part::Rest(join) = self.split(cond, locals)? else {
                unreachable!("one branch continues")
            };
            steps.push(Step::Split(join));
            return Ok(());
        }
        if let Test::Bool(test) = &cond.test {
            // `if c { A; return e; }` outside S1: `(asserts! (not c) (begin A e))`, then the
            // rest of the chain.
            if cond.then.end == End::Return {
                let pass = self.reading("the condition of if", |l| l.negated(test, locals))?;
                let exit = self.block(&cond.then, locals, Pos::Terminal)?;
                steps.push(Step::Value(app(cond.at, "asserts!", vec![pass, exit])));
                return self.otherwise(cond.otherwise.as_ref(), locals, terminal, steps);
            }
        }
        // The general form (S2): each branch an instruction block that ends with `true`, or
        // with `(asserts! false e)` when it returns.
        let form = self.instruction(cond, locals)?;
        steps.push(Step::Value(effect(self.lone_try(cond, form))));
        Ok(())
    }
    // E8 (v0.14): a statement `if` whose one branch is `x?;` alone and whose other branch is
    // missing or empty is `(if c (try! x) k)`, as hand-written Clarity writes it, where the
    // general form is `(if c (begin (try! x) true) true)`. Clarity requires the two branches of
    // an `if` to have one type, that of `(try! x)`: `k` is the constant of the type of `x?`,
    // `true`, `u0`, `0` or `none`, which has no effect. The value of the `if` is never read: a
    // statement is followed in its block by the value of the block at least (F3 drops a `true`
    // after an `asserts!`, a `var-set` or a `map-set` only), and the `if` of an `else if`, whose
    // value is that of a branch, is not concerned. The general form stays for another type of
    // `x?` (a response, which Clarity refuses before another form of a `begin`; a principal, a
    // sequence or a tuple, which have no such constant; a type the checker leaves to Clarinet),
    // a branch that does more than `x?;`, two branches that both hold statements, an `else if`
    // chain, an `if let` and a `match`.
    fn lone_try(&self, cond: &Cond, form: Form) -> Form {
        if !matches!(cond.test, Test::Bool(_)) {
            return form;
        }
        let empty = |b: &Block| b.stmts.is_empty() && b.end == End::Open;
        fn lone(b: &Block) -> Option<&Expr> {
            match (b.stmts.as_slice(), b.end) {
                ([Stmt::Eval(e)], End::Open) if matches!(e.kind, ExprKind::Try(_)) => Some(e),
                _ => None,
            }
        }
        // The branch of `x?;`, 2 for the first, 3 for the `else`, in `(if c a b)`.
        let (tried, branch) = match &cond.otherwise {
            None => (lone(&cond.then), 2),
            Some(Else::Block(b)) if empty(b) => (lone(&cond.then), 2),
            Some(Else::Block(b)) if empty(&cond.then) => (lone(b), 3),
            _ => return form,
        };
        let Some(tried) = tried else {
            return form;
        };
        let constant = match self.typed.of(tried) {
            Ty::Bool => "true",
            Ty::Uint => "u0",
            Ty::Int => "0",
            Ty::Optional(inner) if !matches!(**inner, Ty::No | Ty::Unknown) => "none",
            _ => return form,
        };
        let Body::List(v) = &form.body else {
            return form;
        };
        let head = |f: &Form| match &f.body {
            Body::List(v) => v.first().and_then(|h| match &h.body {
                Body::Atom(h) => Some(h.clone()),
                _ => None,
            }),
            _ => None,
        };
        let is_true = |f: &Form| matches!(&f.body, Body::Atom(t) if t == "true");
        // `(if c (begin (try! x) true) true)`, or its mirror.
        let shaped = v.len() == 4
            && head(&form).as_deref() == Some("if")
            && is_true(&v[5 - branch])
            && matches!(&v[branch].body, Body::List(b) if b.len() == 3
                && head(&v[branch]).as_deref() == Some("begin")
                && head(&b[1]).as_deref() == Some("try!")
                && is_true(&b[2]));
        if !shaped {
            return form;
        }
        let mut form = form;
        if let Body::List(v) = &mut form.body {
            let Body::List(b) = &mut v[branch].body else {
                unreachable!("checked above")
            };
            let tried = b.swap_remove(1);
            v[branch] = tried;
            v[5 - branch].body = Body::Atom(constant.to_owned());
        }
        form
    }
    // What remains of a chain once its first branch is lowered to `asserts!`.
    fn otherwise(
        &mut self,
        rest: Option<&Else>,
        locals: &Locals,
        terminal: bool,
        steps: &mut Vec<Step>,
    ) -> Result<()> {
        match rest {
            None => Ok(()),
            Some(Else::If(next)) => self.conditional(next, locals, terminal, steps),
            // A block that binds a name stays one form: its bindings would cover the rest.
            Some(Else::Block(b)) if binds(b) => {
                steps.push(Step::Value(self.block(b, locals, Pos::Instruction)?));
                Ok(())
            }
            Some(Else::Block(b)) => {
                let mut inside = locals.clone();
                for s in &b.stmts {
                    self.step(s, &mut inside, terminal, steps)?;
                }
                if let Some(at) = b.returns {
                    let exit = self.expr_in(&b.tail, &inside, Pos::Terminal)?;
                    steps.push(Step::Value(app(
                        at,
                        "asserts!",
                        vec![atom(at, "false"), exit],
                    )));
                }
                Ok(())
            }
        }
    }
    // The test of a statement: `if c`, or the subject of `if let` / `match` and the Clarity
    // names of its bindings, in the scopes of its two blocks.
    fn opened(&mut self, test: &Test, locals: &Locals) -> Result<Opened> {
        let mut first = locals.clone();
        let mut second = locals.clone();
        match test {
            Test::Bool(test) => {
                let test = self.reading("the condition of if", |l| l.expr(test, locals))?;
                Ok(Opened {
                    test,
                    names: None,
                    first,
                    second,
                })
            }
            Test::Let {
                pattern,
                binding,
                subject,
                other,
                ..
            } => {
                let test = self.reading("the subject of if let or match", |l| {
                    l.expr(subject, locals)
                })?;
                let name =
                    self.binder(&mut first, binding, trait_of(self.typed.binding(binding)))?;
                let other = match other {
                    // The other side of a response, which the source does not write.
                    Some(n) if n.text.is_empty() => self.fresh(match pattern {
                        Pattern::Err => "ok",
                        _ => "err",
                    }),
                    Some(n) => self.binder(&mut second, n, trait_of(self.typed.binding(n)))?,
                    None => String::new(),
                };
                Ok(Opened {
                    test,
                    names: Some((*pattern, name, other)),
                    first,
                    second,
                })
            }
        }
    }
    // `(if c a b)` or `(match x v a b)`, `(match x v a e b)` for a response.
    fn branching(
        at: At,
        test: Form,
        opened: Option<(Pattern, String, String)>,
        a: Form,
        b: Form,
    ) -> Form {
        match opened {
            None => app(at, "if", vec![test, a, b]),
            Some((Pattern::Some, v, _)) => app(at, "match", vec![test, atom(at, v), a, b]),
            Some((Pattern::Ok, v, e)) => {
                app(at, "match", vec![test, atom(at, v), a, atom(at, e), b])
            }
            Some((Pattern::Err, e, v)) => {
                app(at, "match", vec![test, atom(at, v), b, atom(at, e), a])
            }
        }
    }
    // A statement in the general form: its blocks are instructions.
    fn instruction(&mut self, cond: &Cond, locals: &Locals) -> Result<Form> {
        let Opened {
            test,
            names,
            first,
            second,
        } = self.opened(&cond.test, locals)?;
        let then = self.block(&cond.then, &first, Pos::Instruction)?;
        let other = match &cond.otherwise {
            None => atom(cond.at, "true"),
            Some(Else::Block(b)) => self.block(b, &second, Pos::Instruction)?,
            // The value of an `else if` is that of the statement, never read.
            Some(Else::If(next)) => effect(self.instruction(next, &second)?),
        };
        Ok(Self::branching(cond.at, test, names, then, other))
    }
    // A statement in a terminal block: the branches that return are terminal, and the branch
    // that continues, if any, receives the rest of the block.
    fn split(&mut self, cond: &Cond, locals: &Locals) -> Result<Part> {
        let Opened {
            test,
            names: opened,
            first,
            second,
        } = self.opened(&cond.test, locals)?;
        let then = self.part(&cond.then, &first)?;
        let other = match &cond.otherwise {
            None => Part::Rest(Box::new(sequence)),
            Some(Else::Block(b)) => self.part(b, &second)?,
            Some(Else::If(next)) => self.split(next, &second)?,
        };
        let at = cond.at;
        Ok(match (then, other) {
            (Part::Done(a), Part::Done(b)) => Part::Done(Self::branching(at, test, opened, a, b)),
            (Part::Rest(a), Part::Done(b)) => Part::Rest(Box::new(move |rest| {
                Self::branching(at, test, opened, a(rest), b)
            })),
            (Part::Done(a), Part::Rest(b)) => Part::Rest(Box::new(move |rest| {
                Self::branching(at, test, opened, a, b(rest))
            })),
            (Part::Rest(_), Part::Rest(_)) => unreachable!("one branch continues"),
        })
    }
    // A branch of a statement in a terminal block.
    fn part(&mut self, b: &Block, locals: &Locals) -> Result<Part> {
        if b.end != End::Open {
            return Ok(Part::Done(self.block(b, locals, Pos::Terminal)?));
        }
        // Its bindings would cover the rest: the branch stays one form, before the rest.
        if binds(b) {
            let form = self.block(b, locals, Pos::Instruction)?;
            return Ok(Part::Rest(Box::new(move |rest| {
                let mut forms = VecDeque::from([form]);
                forms.extend(rest);
                sequence(forms)
            })));
        }
        let mut inside = locals.clone();
        let mut steps = vec![];
        for s in &b.stmts {
            self.step(s, &mut inside, true, &mut steps)?;
        }
        Ok(Part::Rest(Box::new(move |rest| {
            sequence(fold(steps, rest))
        })))
    }
    // An expression as the source writes it, on one line, for a diagnostic.
    fn written(&self, e: &Expr) -> String {
        self.src[e.at..e.end.max(e.at)]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    // `place = e;` and `place op= e;`. A `state` variable is written by `var-set`, `x op= e`
    // being `x = x op e`; an entry of a map by `map-set`, the key evaluated before the value.
    // Anything else is refused with what to write instead, in the names of the source.
    fn store(
        &mut self,
        at: At,
        place: &Expr,
        op: Option<&str>,
        value: &Expr,
        locals: &Locals,
    ) -> Result<Form> {
        use ExprKind::*;
        let assign = op.map_or("=".to_owned(), |op| format!("{op}="));
        let statement = format!("`{} {assign} …`", self.written(place));
        match &place.kind {
            Name(n) if n.placeholder() => fail_on(
                &place,
                "`_` receives no assignment: to ignore a value, write `let _ = …;`",
            ),
            Name(n) => match self.resolve(n, locals)? {
                Some(Target::Global(name, Role::State)) => {
                    if let Some(op) = op {
                        self.operation(place, op, place, value)?;
                    }
                    let mut v = self.expr(value, locals)?;
                    if let Some(op) = op {
                        let current = app(at, "var-get", vec![atom(at, &name)]);
                        v = app(at, operator(op), vec![current, v]);
                    }
                    Ok(app(at, "var-set", vec![atom(at, name), v]))
                }
                // A name that names nothing (v0.14): the state variable close to it.
                None => Err(self.undeclared(&statement, n, Role::State)),
                target => fail_on(
                    &place,
                    self.unassignable(&statement, n, target.as_ref(), None),
                ),
            },
            Index(x, k) => {
                let named = match &x.kind {
                    Name(n) => match self.resolve(n, locals)? {
                        Some(target) => Some((n, target)),
                        // A name that names nothing (v0.14): the map close to it.
                        None => return Err(self.undeclared(&statement, n, Role::Map)),
                    },
                    _ => None,
                };
                match named {
                    Some((_, Target::Global(name, Role::Map))) => {
                        if op.is_some() {
                            return fail_on(&place, self.compound_entry(place, op, value));
                        }
                        let key = self.expr(k, locals)?;
                        let v = self.expr(value, locals)?;
                        Ok(app(at, "map-set", vec![atom(at, name), key, v]))
                    }
                    Some((n, Target::Global(_, Role::State))) => {
                        let noun = match self.typed.of(x).shape().0 {
                            Ty::Buff(_) => "a buffer is a value",
                            Ty::Ascii(_) | Ty::Utf8(_) => "a string is a value",
                            _ => "a list is a value",
                        };
                        fail_on(
                            &place,
                            format!(
                                "{statement}: {noun} and is not modified in place: write \
                                 `{n} = {n}.replace_at({}, {}) ?? return ERR;`, which returns \
                                 none if the index is out of bounds",
                                self.written(k),
                                self.written(value)
                            ),
                        )
                    }
                    Some((n, target)) => fail_on(
                        &place,
                        self.unassignable(&statement, n, Some(&target), Some(place)),
                    ),
                    None => fail_on(&place, Self::not_a_place(&statement)),
                }
            }
            Member(..) => {
                // The fields from the root of the place: `s.a.b` is `s` and `[a, b]`.
                let mut path = vec![];
                let mut root = place;
                while let Member(x, f) = &root.kind {
                    if matches!(x.kind, Namespace(_)) {
                        break;
                    }
                    path.push(f);
                    root = x;
                }
                path.reverse();
                if path.is_empty() {
                    return fail_on(&place, Self::not_a_place(&statement));
                }
                let target = match &root.kind {
                    Name(n) => self.resolve(n, locals)?.map(|t| (n, t)),
                    _ => None,
                };
                let entry = match &root.kind {
                    Index(m, _) => match &m.kind {
                        Name(n) => {
                            matches!(self.resolve(n, locals)?, Some(Target::Global(_, Role::Map)))
                        }
                        _ => false,
                    },
                    _ => false,
                };
                let rebuilt = |base: &str| -> String {
                    let fields: Vec<String> = path.iter().map(|f| f.to_string()).collect();
                    let update = match op {
                        Some(op) => {
                            format!("{base}.{} {op} {}", fields.join("."), self.written(value))
                        }
                        None => self.written(value),
                    };
                    spread(base, &fields, &update)
                };
                match target {
                    Some((n, Target::Global(_, Role::State))) => fail_on(
                        &place,
                        format!(
                            "{statement}: Clarity always rewrites the whole value of a state \
                             variable: write `{n} = {};`",
                            rebuilt(&n.to_string())
                        ),
                    ),
                    Some((n, target)) => fail_on(
                        &place,
                        self.unassignable(&statement, n, Some(&target), Some(place)),
                    ),
                    None if entry => fail_on(
                        &place,
                        format!(
                            "{statement}: the entry may be absent and Clarity rewrites it \
                             whole: write `let entry = {root} ?? return ERR; {root} = {};`",
                            rebuilt("entry"),
                            root = self.written(root)
                        ),
                    ),
                    None => fail_on(&place, Self::not_a_place(&statement)),
                }
            }
            Namespace(root) => fail_on(
                &place,
                format!(
                    "{statement}: `{root}` is a reserved root of Lucid ({}), not a state \
                     variable. {ASSIGNABLE}",
                    Self::members(root)
                ),
            ),
            _ => fail_on(&place, Self::not_a_place(&statement)),
        }
    }
    // `statement` assigns to `n`, a name that names nothing (v0.14, step 14b-3): the declaration
    // of `role` close to it, if any; otherwise what receives an assignment.
    fn undeclared(&self, statement: &str, n: &Name, role: Role) -> Error {
        let mut e = self.unknown(
            n,
            format!("{statement}: `{n}` is not declared"),
            None,
            &[role],
        );
        if !Self::suggests(&e) {
            e.message = format!("{}. {ASSIGNABLE}", e.message);
        }
        e
    }
    fn not_a_place(statement: &str) -> String {
        format!("{statement}: this expression receives no assignment. {ASSIGNABLE}")
    }
    // Why the definition or the binding `n` cannot be assigned: a binding is immutable, a
    // constant is fixed at deployment. `place` is the whole place when it is not `n` itself.
    fn unassignable(
        &self,
        statement: &str,
        n: &Name,
        target: Option<&Target>,
        place: Option<&Expr>,
    ) -> String {
        let part = match place {
            Some(_) => ": a part of a value is not modified in place, and",
            None => ":",
        };
        match target {
            Some(Target::Local(local)) => format!(
                "{statement}{part} `{n}` is {}, immutable: Clarity has no mutable local \
                 variable. Bind the new value under another name, `let other_name = …;`. \
                 {ASSIGNABLE}",
                if local.parameter {
                    "a parameter"
                } else {
                    "a binding"
                }
            ),
            Some(Target::Global(_, Role::Value)) => format!(
                "{statement}{part} `{n}` is a constant, fixed at deployment. For a \
                 value that changes, declare a state variable: `state name: T = …;`"
            ),
            Some(Target::Global(_, Role::Map)) => {
                format!("{statement}: `{n}` is a map; an entry is written `{n}[key] = value;`")
            }
            Some(Target::Global(_, role)) => {
                format!(
                    "{statement}: `{n}` is {}, not a state variable. {ASSIGNABLE}",
                    role.kind()
                )
            }
            None => format!("{statement}: `{n}` is not declared. {ASSIGNABLE}"),
        }
    }
    // `m[k] op= e`: the entry may be absent, and the type of `m[k]` is optional.
    fn compound_entry(&self, place: &Expr, op: Option<&str>, value: &Expr) -> String {
        let written = self.written(place);
        let op = op.unwrap_or("+");
        let ty = self.typed.of(place);
        let (shown, numeric) = match ty.shape().0 {
            Ty::Optional(inner) => (
                ty.to_string(),
                matches!(inner.shape().0, Ty::Int | Ty::Uint | Ty::Unknown),
            ),
            _ => ("an optional value".to_owned(), true),
        };
        let shown = if shown.starts_with("an ") {
            shown
        } else {
            format!("of type {shown}")
        };
        if numeric {
            format!(
                "`{written}` is {shown} (the key may be absent): write `{written} = \
                 ({written} ?? 0) {op} {};`",
                self.written(value)
            )
        } else {
            format!(
                "`{written}` is {shown} (the key may be absent), and `{op}=` applies to \
                 a numeric state variable (int or uint)"
            )
        }
    }
    // Condition under which a guard lets execution continue.
    fn negated(&mut self, test: &Expr, locals: &Locals) -> Result<Form> {
        match &test.kind {
            ExprKind::Unary(op, x) if op == "!" => self.expr(x, locals),
            ExprKind::Binary(op, x, y) if op == "!=" => {
                let args = vec![self.expr(x, locals)?, self.expr(y, locals)?];
                Ok(app(test.at, "is-eq", args))
            }
            _ => Ok(app(test.at, "not", vec![self.expr(test, locals)?])),
        }
    }
    // Value handed to `asserts!` or `unwrap!`: the function returns it as is. The checker
    // types it against the declared result (typer.rs, `leave`).
    fn exit(&mut self, e: &Expr, locals: &Locals) -> Result<Form> {
        if !self.inside {
            return fail_on(&e, EXIT_OUTSIDE_FUNCTION);
        }
        self.expr(e, locals)
    }
    // Whether evaluating `e` is unobservable: no write, event, call, exit (`?`, `?? return`)
    // nor runtime error (an arithmetic overflow, a division by zero, `x!`). Only such a value
    // may be evaluated in advance by `unwrap!`. In doubt, the answer is no.
    fn inert(&self, e: &Expr, locals: &Locals) -> bool {
        use ExprKind::*;
        match &e.kind {
            // Literals, `none` included, contract literals and keywords.
            Literal(_) | Path(_) | Intrinsic(_) => true,
            // A parameter, a binding, a constant, a `state` variable (`var-get`).
            Name(n) => matches!(
                self.resolve(n, locals),
                Ok(Some(
                    Target::Local(_) | Target::Global(_, Role::Value | Role::State)
                ))
            ),
            // `tx.sender`, `block.height`… are keywords; `x.field` is `get`.
            Member(x, _) => matches!(x.kind, Namespace(_)) || self.inert(x, locals),
            // `map-get?` on a map, `element-at?` on a sequence: `none` when absent.
            Index(x, k) => {
                let map = match &x.kind {
                    Name(n) => {
                        matches!(
                            self.resolve(n, locals),
                            Ok(Some(Target::Global(_, Role::Map)))
                        )
                    }
                    _ => false,
                };
                (map || self.inert(x, locals)) && self.inert(k, locals)
            }
            Call(target, args) => {
                matches!(&target.kind, Name(n) if !n.exact
                    && matches!(n.text.as_str(), "ok" | "err" | "some"))
                    && args.iter().all(|a| self.inert(a, locals))
            }
            List(items) => items.iter().all(|x| self.inert(x, locals)),
            Tuple(fields) => fields.iter().all(|(_, x)| self.inert(x, locals)),
            // `merge` of inert values cannot fail.
            Spread(base, fields, _) => {
                self.inert(base, locals) && fields.iter().all(|(_, x)| self.inert(x, locals))
            }
            // Arithmetic is left out: it may overflow or divide by zero; `**` too. The bitwise
            // operators (v0.14) cannot fail: a shift drops the bits that overflow.
            Unary(op, x) => matches!(op.as_str(), "!" | "~") && self.inert(x, locals),
            Binary(op, x, y) => {
                matches!(
                    op.as_str(),
                    "==" | "!="
                        | "<"
                        | "<="
                        | ">"
                        | ">="
                        | "&&"
                        | "||"
                        | "??"
                        | "&"
                        | "|"
                        | "^"
                        | "<<"
                        | ">>"
                ) && self.inert(x, locals)
                    && self.inert(y, locals)
            }
            _ => false,
        }
    }
    // `x ?? return e` when `e` is not inert: `(unwrap! x e)` would evaluate `e` even for
    // `some(…)` or `ok(…)`. The subject is bound once, and `asserts!`, a special form,
    // evaluates `e` only when it leaves. Clarity tracks `e` as a result of the function
    // exactly as with `unwrap!`.
    fn lazy_exit(&mut self, at: At, x: &Expr, subject: Form, value: Form) -> Result<Form> {
        let test = match self.typed.of(x).shape().0 {
            Ty::Optional(_) => "is-some",
            Ty::Response(..) => "is-ok",
            Ty::Unknown => return fail_on(&x, LAZY_EXIT_UNKNOWN),
            // Neither optional nor a response: the checker reports it in Lucid terms, and
            // Clarinet refuses `unwrap!` there too.
            _ => return Ok(app(at, "unwrap!", vec![subject, value])),
        };
        let v = self.fresh("x");
        Ok(app(
            at,
            "let",
            vec![
                list(at, vec![list(at, vec![atom(at, &v), subject])]),
                app(
                    at,
                    "asserts!",
                    vec![app(at, test, vec![atom(at, &v)]), value],
                ),
                app(at, "unwrap-panic", vec![atom(at, v)]),
            ],
        ))
    }
    // Fields and functions of a context root, for diagnostics.
    fn members(root: &str) -> String {
        let fields = CONTEXT
            .iter()
            .filter(|row| row.0 == root)
            .map(|row| format!("{root}.{}", row.1));
        let calls = CONTEXT_CALLS
            .iter()
            .filter(|row| row.0 == root)
            .map(|row| format!("{root}.{}({})", row.1, row.3));
        let families = BLOCK_FAMILIES
            .iter()
            .filter(|_| root == "block")
            .map(|row| format!("block.{}({}).property", row.0, row.2));
        fields
            .chain(calls)
            .chain(families)
            .collect::<Vec<_>>()
            .join(", ")
    }
    // The registry entry of a primitive, when the target version of Clarity has it.
    // `written` is the Lucid spelling when it differs from the Clarity name.
    fn available(&self, at: At, n: &str, written: Option<&str>) -> Result<&Value> {
        let Some(row) = self.natives.get(n) else {
            // Only close names help here: the registry is too long to be listed.
            let hint = names::hint(n, self.natives.keys(), "primitive");
            let close = Some(hint).filter(|h| h.starts_with("close names"));
            return fail(
                at,
                format!(
                    "unknown Clarity primitive `{n}`{}",
                    close.map_or(String::new(), |h| format!("; {h}"))
                ),
            );
        };
        let version = u64::from(self.version);
        if row["introduced_in"].as_u64().unwrap() > version
            || row["removed_in"].as_u64().is_some_and(|v| v <= version)
        {
            let subject = match written {
                Some(lucid) => format!("`{lucid}` (`{n}`)"),
                None => format!("`{n}`"),
            };
            return fail(at, format!("{subject} is unavailable in Clarity {version}"));
        }
        Ok(row)
    }
    // `clarity::name` or `clarity::name(…)`. A call is accepted when the registry states
    // that every argument is an ordinary evaluated expression.
    fn intrinsic(&self, at: At, n: &str, call: bool) -> Result<()> {
        let row = self.available(at, n, None)?;
        let kind = row["kind"].as_str().unwrap_or("");
        if call && row["args"] == "evaluated" || !call && kind == "keyword" {
            return Ok(());
        }
        let lucid = row["lucid_name"].as_str().unwrap_or("");
        let advice = match (kind, call) {
            ("keyword", _) => "keyword: write it without parentheses".to_owned(),
            ("definition", _) => format!(
                "declaration: write `{lucid}` or a clarity {{ ({n} …) }} block at the level \
                 of the contract"
            ),
            (_, false) => "function: call it with its arguments".to_owned(),
            _ if row["effects"] == "allowance" => format!(
                "allocation: write `{lucid}` after `with`, in `as contract with … \
                 {{ … }}` or `restrict assets of … with … {{ … }}`"
            ),
            _ if lucid.starts_with("clarity<T>") => format!(
                "special form with an argument that is not an evaluated expression: write \
                 a clarity<T> {{ ({n} …) }} block"
            ),
            _ => format!(
                "special form with an argument that is not an evaluated expression: \
                 use the Lucid form `{lucid}` or a clarity<T> {{ ({n} …) }} block"
            ),
        };
        fail(
            at,
            format!("`{n}` requires its Clarity syntactic position ({advice})"),
        )
    }
    // `root.field`
    fn context(&self, at: At, root: &str, n: &Name) -> Result<String> {
        let shown = |member: &str| format!("{root}.{member}");
        let fields = CONTEXT.iter().filter(|row| row.0 == root);
        if let Some(row) = written(n, fields.map(|row| (row.1, row)), &shown)? {
            self.available(at, row.2, Some(&format!("{root}.{}", row.1)))?;
            return Ok(row.2.to_owned());
        }
        let calls = CONTEXT_CALLS.iter().filter(|row| row.0 == root);
        if let Some(row) = written(n, calls.map(|row| (row.1, row)), &shown)? {
            return fail_on(
                &n,
                format!("`{root}.{}` is a function: call it with ({})", row.1, row.3),
            );
        }
        let families = BLOCK_FAMILIES.iter().filter(|_| root == "block");
        if let Some(row) = written(n, families.map(|row| (row.0, row)), &shown)? {
            let (list, suggested) = property_list(row);
            return fail_on(
                &n,
                format!(
                    "`block.{}` reads a block at a height, one property at a time: write \
                     `block.{}({}).{suggested}`; properties: {list}",
                    row.0, row.0, row.2
                ),
            );
        }
        fail_on(
            &n,
            format!(
                "`{root}.{n}` does not exist; available: {}",
                Self::members(root)
            ),
        )
    }
    // `block.info(height).property` and its two siblings: one Clarity call per property read,
    // the height evaluated each time, as in Clarity.
    fn block_info(
        &mut self,
        at: At,
        family: (&Name, &'static Family),
        property: &Name,
        args: &[Expr],
        locals: &Locals,
    ) -> Result<Form> {
        let (written_family, row) = family;
        let (name, function, parameter) = *row;
        let form = format!("block.{name}({parameter})");
        self.available(at, function, Some(&form))?;
        let shown = |p: &str| format!("{form}.{p}");
        let known = properties(function).iter().map(|p| (p.lucid.as_str(), p));
        let Some(found) = written(property, known, &shown)? else {
            return fail_on(&property, Self::unknown_property(row, property));
        };
        let [height] = args else {
            return fail_on_coded(
                ARITY,
                &written_family,
                format!(
                    "`{form}` expects 1 argument ({parameter}), found {}",
                    args.len()
                ),
            );
        };
        let height = self.reading(format!("an argument of `block.{name}`"), |l| {
            l.expr(height, locals)
        })?;
        Ok(app(
            at,
            function,
            vec![atom(property.at, &found.clarity), height],
        ))
    }
    // A property that the family does not read: the properties it reads, the families that read
    // this one, or a close name.
    fn unknown_property(row: &Family, property: &Name) -> String {
        let form = format!("block.{}({})", row.0, row.2);
        let (list, _) = property_list(row);
        let mut message = format!("`{property}` is not a property of `{form}`; properties: {list}");
        let elsewhere: Vec<String> = BLOCK_FAMILIES
            .iter()
            .filter(|other| {
                other.0 != row.0 && properties(other.1).iter().any(|p| p.lucid == property.text)
            })
            .map(|other| format!("`block.{}({}).{}`", other.0, other.2, property.text))
            .collect();
        if property.exact {
            return message;
        }
        if !elsewhere.is_empty() {
            message.push_str(&format!("; it is read on {}", elsewhere.join(" or ")));
            return message;
        }
        let known: Vec<String> = properties(row.1).iter().map(|p| p.lucid.clone()).collect();
        if let [close] = names::nearest(&property.text, &known).as_slice() {
            message.push_str(&format!("; close name: {close}; write `{form}.{close}`"));
        }
        message
    }
    // `root.method(args…)`
    fn context_call(
        &mut self,
        at: At,
        root: &str,
        method: &Name,
        args: &[Expr],
        locals: &Locals,
    ) -> Result<Form> {
        let shown = |member: &str| format!("{root}.{member}");
        let families = BLOCK_FAMILIES.iter().filter(|_| root == "block");
        if let Some(row) = written(method, families.map(|row| (row.0, row)), &shown)? {
            let (list, suggested) = property_list(row);
            return fail(
                at,
                format!(
                    "`block.{name}({parameter})` is not a value: Clarity reads one property at \
                     a time, and charges each read. Write `block.{name}({parameter}).{suggested}`; \
                     properties: {list}",
                    name = row.0,
                    parameter = row.2,
                ),
            );
        }
        let calls = CONTEXT_CALLS.iter().filter(|row| row.0 == root);
        let Some(row) = written(method, calls.map(|row| (row.1, row)), &shown)? else {
            let fields = CONTEXT.iter().filter(|row| row.0 == root);
            return fail_on(
                &method,
                match written(method, fields.map(|row| (row.1, row)), &shown)? {
                    Some(row) => format!(
                        "`{root}.{}` is a value: write it without parentheses",
                        row.1
                    ),
                    None => format!(
                        "`{root}.{method}` does not exist; available: {}",
                        Self::members(root)
                    ),
                },
            );
        };
        let written = format!("{root}.{}", row.1);
        self.available(at, row.2, Some(&written))?;
        let (least, most) = arities(row.3);
        if !(least..=most).contains(&args.len()) {
            let expected = if least == most {
                plural(least)
            } else {
                format!("{least} or {}", plural(most))
            };
            return fail_on_coded(
                ARITY,
                &method,
                format!(
                    "`{written}` expects {expected} ({}), found {}",
                    row.3,
                    args.len()
                ),
            );
        }
        let mut forms = vec![];
        for a in args {
            // `contract-of` reads a trait reference, not a value.
            if row.2 == "contract-of" {
                let target = match &a.kind {
                    ExprKind::Name(n) => match self.resolve(n, locals)? {
                        Some(Target::Local(local)) if local.interface.is_some() => {
                            Some(local.published)
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let Some(name) = target else {
                    return fail_on(
                        &a,
                        "`contract.of` expects the name of a parameter of type Trait<I>",
                    );
                };
                forms.push(atom(a.at, name));
            } else {
                forms.push(self.expr(a, locals)?);
            }
        }
        Ok(app(at, row.2, forms))
    }
    // `x.method(args…)` where `x` is an ordinary value.
    fn value_method(
        &mut self,
        at: At,
        base: &Expr,
        method: &Name,
        args: &[Expr],
        locals: &Locals,
    ) -> Result<Form> {
        // The receiver first: an unknown name is reported as such, whatever the method.
        let receiver = self.expr(base, locals)?;
        let shown = |m: &str| format!("x.{m}");
        let sequences = SEQUENCE_FUNCTIONS.iter().map(|row| (row.0, row));
        if let Some(row) = written(method, sequences, &shown)? {
            return self.sequence_function(at, receiver, row, method, args, locals);
        }
        let bounded = std::iter::once((AS_MAX_LEN.0, ()));
        if written(method, bounded, &shown)?.is_some() {
            let (lucid, clarity, parameters) = AS_MAX_LEN;
            self.available(at, clarity, Some(&format!("x.{lucid}({parameters})")))?;
            let [bound] = args else {
                return fail_on_coded(
                    ARITY,
                    &method,
                    format!(
                        "`{lucid}({parameters})` expects 1 argument, the wanted maximum \
                         length, found {}",
                        args.len()
                    ),
                );
            };
            let Some(length) = literal_bound(bound) else {
                return fail_on(
                    &bound,
                    format!(
                        "`{lucid}` expects a literal bound, from 0 to {}: Clarity reads it at \
                         compile time, like the bound of a List<T, N> type. Write for example \
                         `xs.{lucid}(20)`",
                        u32::MAX
                    ),
                );
            };
            return Ok(app(
                at,
                clarity,
                vec![receiver, atom(bound.at, format!("u{length}"))],
            ));
        }
        // `r.ok()`, `r.err()` alone (v0.14): the side read, as an optional. Their other uses
        // (`!`, `?? return`, `?? d`) are lowered where they are written.
        if let Some(err) = side_method(base, method) {
            if !args.is_empty() {
                return fail_on_coded(
                    ARITY,
                    &method,
                    format!("`{method}()` expects 0 arguments, found {}", args.len()),
                );
            }
            self.available(at, "match", Some(&format!("r.{method}()")))?;
            return Ok(self.side_value(at, err, receiver));
        }
        let Some(row) = written(method, VALUE_METHODS.iter().map(|row| (row.0, row)), &shown)?
        else {
            let hint = if names::key(&method.text) == "push" {
                "; a list is not modified: `xs.append(x)` returns a new list"
            } else {
                ""
            };
            let ty = self.typed.of(base).clone();
            let methods = value_methods(&ty);
            let listed = if ty.is_unknown() || matches!(ty, Ty::No) {
                format!("on a value{hint}; value methods: {methods}")
            } else if methods.is_empty() {
                format!("on a value of type {ty}{hint}; no value method applies to this type")
            } else {
                format!("on a value of type {ty}{hint}; its value methods: {methods}")
            };
            return fail_on(
                &method,
                format!(
                    "unknown method `{method}` {listed}. A contract call is written on a \
                     Trait<I> parameter, on a `.contract` literal or on a constant that holds one"
                ),
            );
        };
        // `x.to_ascii()`: the type of the receiver chooses between `int-to-ascii` and
        // `to-ascii?`; Clarity would refuse a guess.
        let clarity = if row.0 == "to_ascii" {
            let Some(clarity) = ascii(self.typed.of(base)) else {
                return fail_on(
                    &base,
                    "`.to_ascii()`: the type of this value is not known to the compiler (result \
                     of a function of a Clarity dependency or of a clarity block), which writes \
                     int-to-ascii for an int or a uint and to-ascii? for any other value. Write \
                     `clarity::int_to_ascii(…)` or clarity::`to-ascii?`(…)",
                );
            };
            clarity
        } else {
            row.1
        };
        self.available(at, clarity, Some(&format!("x.{}({})", row.0, row.2)))?;
        if args.len() != arity(row.2) {
            return fail_on_coded(
                ARITY,
                &method,
                format!(
                    "`{}({})` expects {}, found {}",
                    row.0,
                    row.2,
                    plural(arity(row.2)),
                    args.len()
                ),
            );
        }
        let mut forms = vec![receiver];
        for a in args {
            forms.push(self.expr(a, locals)?)
        }
        // CL2 (v0.13), rule C, and E11 (v0.14): `a.concat(b).concat(c)` is `(concat a b c)`,
        // whatever `c` is. Unlike arithmetic, `concat` cannot fail once Clarity has typed it
        // (the sum of the bounds is checked at deployment, and each value stays within its
        // bound), so evaluating `c` before the first concatenation instead of after cannot be
        // observed: both forms evaluate `a`, `b`, `c` in that order, with the same result.
        if let ("concat", [_]) = (row.1, args) {
            let b = forms.pop().unwrap();
            let a = forms.pop().unwrap();
            return Ok(Self::join(at, "concat", a, b));
        }
        Ok(app(at, clarity, forms))
    }
    // `a op b`, apart from `expr`, whose frame every level of a nested expression holds on the
    // stack.
    #[inline(never)]
    fn binary(
        &mut self,
        at: At,
        e: &Expr,
        op: &str,
        x: &Expr,
        y: &Expr,
        locals: &Locals,
    ) -> Result<Form> {
        use ExprKind::*;
        self.operation(e, op, x, y)?;
        let what = format!("an operand of `{op}`");
        let a = self.reading(what.clone(), |l| l.expr(x, locals))?;
        let b = self.reading(what, |l| l.expr(y, locals))?;
        Ok(match op {
            "??" => {
                // `default-to` is a function: it evaluates the default before the
                // value, and even for `some(…)`. Only a default whose evaluation cannot
                // be observed takes it (v0.13), as hand-written Clarity does; any other
                // is evaluated in the `none` branch of a `match`, for `none` only.
                if self.inert(y, locals) {
                    app(at, "default-to", vec![b, a])
                } else {
                    let v = self.fresh("opt");
                    app(at, "match", vec![a, atom(at, &v), atom(at, v), b])
                }
            }
            "!=" => app(at, "not", vec![app(at, "is-eq", vec![a, b])]),
            // `a ^ b` is `(xor a b)`, 4 bytes shorter than `bit-xor` at the same cost;
            // a chain `a ^ b ^ c` is one `(bit-xor a b c)` (v0.14).
            "^" => {
                if matches!(&x.kind, Binary(o, ..) if o == "^") {
                    if let Body::List(mut v) = a.body {
                        v[0] = atom(at, "bit-xor");
                        v.push(b);
                        return Ok(Form {
                            at,
                            range: None,
                            body: Body::List(v),
                        });
                    }
                    unreachable!("the Clarity of a `^` is a list")
                }
                app(at, "xor", vec![a, b])
            }
            _ => {
                let name = operator(op);
                // CL2 (v0.13), rule C: `(and (and a b) c)` is `(and a b c)`, `and` and
                // `or` evaluating from left to right and stopping at the same operand.
                // Arithmetic checks each step of its left fold: `(+ (+ a b) c)` checks
                // `a + b` before evaluating `c`, `(+ a b c)` after, which only an inert
                // `c` makes unobservable. The unary `(- x)` is never an operand that
                // joins: it is a negation, not a subtraction.
                // `bit-and` and `bit-or` (v0.14) cannot fail either: a chain is one call
                // whatever its operands, as for `concat` (E11).
                let joins = match name {
                    "and" | "or" | "bit-and" | "bit-or" => true,
                    "+" | "-" | "*" | "/" => self.inert(y, locals),
                    _ => false,
                };
                if joins {
                    Self::join(at, name, a, b)
                } else {
                    app(at, name, vec![a, b])
                }
            }
        })
    }
    // Rules of Lucid on the operators of v0.14, where Clarity would accept the program and do
    // what it does not seem to say: a literal shift amount of 128 or more, which Clarity takes
    // modulo 128; a negative literal exponent, which aborts unless the base is 0 or 1; a power of
    // two literals that overflows its type, which aborts (the deployment, in a constant).
    fn operation(&self, e: &Expr, op: &str, x: &Expr, y: &Expr) -> Result<()> {
        let literal = |e: &Expr| match &e.kind {
            ExprKind::Literal(text) => Some(text.clone()),
            _ => None,
        };
        match op {
            "<<" | ">>" => {
                let Some(n) =
                    literal(y).and_then(|t| t.trim_start_matches('u').parse::<u128>().ok())
                else {
                    return Ok(());
                };
                if n >= 128 {
                    let value = self.written(x);
                    let shifted = match n % 128 {
                        0 => format!("`{value}`"),
                        m => format!("`{value} {op} {m}`"),
                    };
                    return fail_on(
                        &y,
                        format!(
                            "shift by {n}: Clarity takes the amount modulo 128, so `{value} {op} \
                             {n}` is {shifted}; write an amount below 128"
                        ),
                    );
                }
            }
            "**" => {
                let Some(exponent) = literal(y) else {
                    return Ok(());
                };
                if exponent.starts_with('-') {
                    return fail_on(
                        &y,
                        "`**` with a negative exponent: Clarity aborts the transaction (an integer \
                         power has no fraction), unless the base is 0 or 1",
                    );
                }
                let Some(base) = literal(x) else {
                    return Ok(());
                };
                let digits = |t: &str| t.trim_start_matches('u').to_owned();
                let Ok(exponent) = digits(&exponent).parse::<u128>() else {
                    return Ok(());
                };
                // Beyond 2^32 - 1, Clarity aborts, but for a base of 0 or 1.
                let power = |small: bool, pow: &dyn Fn(u32) -> bool| {
                    small || u32::try_from(exponent).is_ok_and(pow)
                };
                let (fits, kind, hint) = match self.typed.of(e).shape().0 {
                    Ty::Int => (
                        digits(&base)
                            .parse::<i128>()
                            .ok()
                            .map(|b| power(matches!(b, 0 | 1), &|n| b.checked_pow(n).is_some())),
                        "an int (at most 2^127 - 1)",
                        "; for a uint, annotate the declaration (`: uint`) or write the suffix `u`",
                    ),
                    Ty::Uint => (
                        digits(&base)
                            .parse::<u128>()
                            .ok()
                            .map(|b| power(matches!(b, 0 | 1), &|n| b.checked_pow(n).is_some())),
                        "a uint (at most 2^128 - 1)",
                        "",
                    ),
                    _ => (None, "", ""),
                };
                if fits == Some(false) {
                    return fail_on(
                        &e,
                        format!(
                            "`{}` overflows {kind}: Clarity aborts the transaction (the \
                             deployment, in a constant){hint}",
                            self.written(e)
                        ),
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }
    // `r.ok()` is `(match r v (some v) w none)`, `r.err()` is `(match r w none e (some e))`:
    // the side read as an optional, the other side as `none`.
    fn side_value(&mut self, at: At, err: bool, subject: Form) -> Form {
        let (read, other) = self.side_names(err);
        let some = app(at, "some", vec![atom(at, &read)]);
        let mut arms = vec![atom(at, read), some, atom(at, other), atom(at, "none")];
        if err {
            arms.rotate_left(2);
        }
        app(at, "match", [vec![subject], arms].concat())
    }
    // The binders of the side read and of the other side, numbered in the order the `match`
    // writes them: the ok side first.
    fn side_names(&mut self, err: bool) -> (String, String) {
        if err {
            let other = self.fresh("unused");
            (self.fresh("err"), other)
        } else {
            let read = self.fresh("ok");
            (read, self.fresh("unused"))
        }
    }
    // `r.ok() ?? d` is `(match r v v w d)`, `r.err() ?? d` is `(match r w d e e)`: `d` evaluated
    // only on the other side, whatever it is.
    fn side_default(&mut self, at: At, err: bool, subject: Form, default: Form) -> Form {
        let (read, other) = self.side_names(err);
        let mut arms = vec![atom(at, &read), atom(at, read), atom(at, other), default];
        if err {
            arms.rotate_left(2);
        }
        app(at, "match", [vec![subject], arms].concat())
    }
    // `r.ok()!` and `r.ok() ?? return e` say what `r!` and `r ?? return e` already say, on the
    // Result itself: refused with the shorter form. `op` is `!` or `?? return`, `rest` what
    // follows it.
    fn side_refused(&self, x: &Expr, r: &Expr, op: &str, rest: &str) -> Result<Form> {
        let r = self.written(r);
        let space = if op == "!" { "" } else { " " };
        fail_on(
            &x,
            format!(
                "`{r}.ok(){space}{op}{rest}` is `{r}{space}{op}{rest}`: `{op}` already reads the \
                 value of a Result. Write `{r}{space}{op}{rest}`"
            ),
        )
    }
    // `(op (op a b…) c)` as `(op a b… c)` when the left operand is a call of `op` with two
    // operands or more; `(op a c)` otherwise.
    fn join(at: At, op: &str, mut a: Form, b: Form) -> Form {
        if let Body::List(v) = &mut a.body {
            if v.len() >= 3 && matches!(&v[0].body, Body::Atom(h) if h == op) {
                v.push(b);
                // The whole operation, whose end `expr_in` gives.
                a.at = at;
                a.range = None;
                return a;
            }
        }
        app(at, op, vec![a, b])
    }
    // `xs.map(f, ys)`, `xs.filter(f)`, `xs.fold(f, initial)`: the function comes first in
    // Clarity, then the receiver, then the other arguments, evaluated in the order of the
    // source.
    fn sequence_function(
        &mut self,
        at: At,
        receiver: Form,
        row: &(&str, &str, &str),
        method: &Name,
        args: &[Expr],
        locals: &Locals,
    ) -> Result<Form> {
        let (lucid, clarity, parameters) = *row;
        let shown = format!("{lucid}({parameters})");
        self.available(at, clarity, Some(&format!("x.{shown}")))?;
        let wanted = match clarity {
            "map" => 1..=usize::MAX,
            "filter" => 1..=1,
            _ => 2..=2,
        };
        if !wanted.contains(&args.len()) {
            let expected = match clarity {
                "map" => "at least 1 argument, the function to apply".to_owned(),
                "filter" => "1 argument, the function that decides".to_owned(),
                _ => "2 arguments, the function then the initial value".to_owned(),
            };
            return fail_on_coded(
                ARITY,
                &method,
                format!("`{shown}` expects {expected}, found {}", args.len()),
            );
        }
        let mut forms = vec![self.function_name(&args[0], lucid, locals)?, receiver];
        for a in &args[1..] {
            forms.push(self.expr(a, locals)?);
        }
        Ok(app(at, clarity, forms))
    }
    // The function handed to `map`, `filter` or `fold`: Clarity reads a name there, never a
    // value. It is a function of the contract, or `clarity::name` for one of the native
    // functions Clarity accepts at this place.
    fn function_name(&self, e: &Expr, method: &str, locals: &Locals) -> Result<Form> {
        let advice = format!(
            "`{method}` expects the name of a function of the contract (private, readonly or \
             public), or `clarity::name` for a simple native function"
        );
        match &e.kind {
            ExprKind::Name(n) => match self.resolve(n, locals)? {
                Some(Target::Global(name, Role::Function)) => {
                    self.callable(n, &name)?;
                    Ok(atom(e.at, name))
                }
                Some(Target::Local(_)) => fail_on(
                    &e,
                    format!(
                        "`{n}` is a local binding, not a function: Clarity has no function \
                         values. {advice}"
                    ),
                ),
                Some(Target::Global(_, role)) => fail_on(
                    &e,
                    format!(
                        "`{n}` is {} of the contract, not a function. {advice}",
                        role.kind()
                    ),
                ),
                // A name that names nothing: the function close to it (v0.14), or those of the
                // contract.
                None => {
                    let message = format!("unknown function `{n}`: {advice}");
                    let mut error = self.unknown(n, message, None, &[Role::Function]);
                    if !Self::suggests(&error) {
                        let functions: Vec<String> = self
                            .globals
                            .iter()
                            .filter(|(_, symbol)| symbol.role == Role::Function)
                            .map(|(_, symbol)| symbol.source.clone())
                            .collect();
                        error.message = format!(
                            "{}; {}",
                            error.message,
                            names::listed(&functions, "function")
                        );
                    }
                    Err(error)
                }
            },
            ExprKind::Intrinsic(name) => {
                let row = self.available(e.at, name, None)?;
                if row["callback"] == true {
                    return Ok(atom(e.at, name));
                }
                let lucid = row["lucid_name"].as_str().unwrap_or("");
                fail_on(
                    &e,
                    format!(
                        "`{name}` cannot be passed to `{method}`: Clarity accepts there only \
                         its simple native functions (arithmetic, comparisons, and, or, \
                         not, conversions, hashes…), not its special forms. Write a \
                         private function that calls it{}",
                        if lucid.is_empty() || lucid.starts_with("clarity") {
                            String::new()
                        } else {
                            format!(" (Lucid form: `{lucid}`)")
                        }
                    ),
                )
            }
            ExprKind::Call(..) => fail_on(
                &e,
                format!(
                    "{advice}, without parentheses or arguments: the function is called for \
                     each element"
                ),
            ),
            _ => fail_on(
                &e,
                format!(
                    "{advice}. Clarity has neither anonymous functions nor function values: \
                     declare a private function and pass its name"
                ),
            ),
        }
    }
    fn expr(&mut self, e: &Expr, locals: &Locals) -> Result<Form> {
        self.expr_in(e, locals, Pos::Value)
    }
    // A1 (v0.19): `if c { a } else { false }` used as a value, `a` a `bool`, is `(and c a)`,
    // which evaluates `c`, then `a` only when `c` is `true`, and gives `false` or the value of
    // `a`, as `(if c a false)` does, at a fifth of its cost; `if c { true } else { b }` is `(or
    // c b)`. A condition `(and x y)` takes `a` as its last operand, `(or x y)` takes `b` (rule
    // C).
    fn valued(&self, e: &Expr, t: &Block, f: &Block, form: Form) -> Form {
        let boolean = |x: &Expr| *self.typed.of(x) == Ty::Bool;
        let Body::List(v) = &form.body else {
            return form;
        };
        if !boolean(e) {
            form
        } else if is_atom(&v[2], "true") && is_atom(&v[3], "false") {
            // `if c { true } else { false }` is `c`, which `(and c true)` would be with a no-op
            // that Clarinet flags (`noop`).
            let Body::List(mut v) = form.body else {
                unreachable!("an `if`")
            };
            v.swap_remove(1)
        } else if is_atom(&v[3], "false") && boolean(&t.tail) && !literal(&v[2]) {
            joined(form, "and", 2)
        } else if is_atom(&v[2], "true") && boolean(&f.tail) && !literal(&v[3]) {
            joined(form, "or", 3)
        } else {
            form
        }
    }
    // `pos` is passed on to the branches of `if` and `match` only: any other expression
    // reads the value of its operands, where a block cannot end with `return`.
    fn expr_in(&mut self, e: &Expr, locals: &Locals, pos: Pos) -> Result<Form> {
        let mut f = self.expression(e, locals, pos)?;
        // The form of the expression covers it in the source map (clarity.rs), unless it is the
        // form of an operand, which keeps its own range.
        if f.at == e.at && f.range.is_none() {
            f.range = Some((e.at, e.end));
        }
        Ok(f)
    }
    fn expression(&mut self, e: &Expr, locals: &Locals, pos: Pos) -> Result<Form> {
        use ExprKind::*;
        let at = e.at;
        Ok(match &e.kind {
            // An integer written without a suffix that its context makes a uint.
            Literal(v) if self.typed.uint(e) => atom(at, format!("u{v}")),
            Literal(v) => atom(at, v),
            Path(c) => atom(at, self.contract(c, false)?.0),
            Native(t, f) => self.annotated(at, Some(t), raw(f.at, &f.text))?,
            Decode(t, b) => {
                self.available(
                    at,
                    "from-consensus-buff?",
                    Some("from_consensus_buff<T>(buffer)"),
                )?;
                if let Some(held) = self.holds_trait(t, &mut BTreeSet::new()) {
                    return fail(at, undecodable(&held));
                }
                let ty = self.ty(t, at)?;
                let buffer =
                    self.reading("the buffer of `from_consensus_buff`", |l| l.expr(b, locals))?;
                app(at, "from-consensus-buff?", vec![ty, buffer])
            }
            Intrinsic(n) => {
                self.intrinsic(at, n, false)?;
                atom(at, n)
            }
            Name(n) => match self.resolve(n, locals)? {
                Some(Target::Local(local)) => atom(at, local.published),
                Some(Target::Global(name, Role::Value)) => atom(at, name),
                Some(Target::Global(name, Role::State)) => app(at, "var-get", vec![atom(at, name)]),
                _ if n.placeholder() => {
                    return fail(
                        at,
                        "`_` ignores a value and is not read; to read it, name the binding",
                    )
                }
                _ => match FUNCTIONS.iter().find(|f| !n.exact && f.0 == n.text) {
                    Some((_, form)) => {
                        return fail(
                            at,
                            format!(
                                "`{n}` is a function of the standard library: call it, `{form}`"
                            ),
                        )
                    }
                    None => {
                        // The value close to it (v0.14): a binding in scope or a definition
                        // that is read as a value.
                        let message = format!("unknown value `{n}`");
                        return Err(self.unknown(n, message, Some(locals), VALUES));
                    }
                },
            },
            Namespace(n) => {
                return fail(
                    at,
                    format!("expected a context field after `{n}`: {}", Self::members(n)),
                )
            }
            Member(x, n) => match &x.kind {
                Namespace(root) => atom(at, self.context(at, root, n)?),
                Call(target, args) if block_family(target).is_some() => {
                    let family = block_family(target).unwrap();
                    self.block_info(at, family, n, args, locals)?
                }
                _ => app(
                    at,
                    "get",
                    vec![atom(at, self.member(x, n)?), self.expr(x, locals)?],
                ),
            },
            // `m[key]` reads a map, which is a name; on any value, `xs[i]` reads an item of
            // a sequence. The checker verifies that the value is one (typer.rs, `Index`).
            Index(x, k) => {
                let named = match &x.kind {
                    Name(n) => self.resolve(n, locals)?.map(|target| (n, target)),
                    _ => None,
                };
                match named {
                    Some((_, Target::Global(name, Role::Map))) => {
                        app(at, "map-get?", vec![atom(at, name), self.expr(k, locals)?])
                    }
                    Some((
                        n,
                        Target::Global(
                            _,
                            role @ (Role::Ft | Role::Nft | Role::Function | Role::Trait),
                        ),
                    )) => {
                        return fail(
                            at,
                            format!(
                                "`{n}` is {}, not a value: brackets read a map \
                                 (`m[key]`) or an element of a list, a buffer or a \
                                 string (`xs[i]`)",
                                role.kind()
                            ),
                        )
                    }
                    _ => {
                        self.available(at, "element-at?", Some("xs[i]"))?;
                        let sequence = self.expr(x, locals)?;
                        app(at, "element-at?", vec![sequence, self.expr(k, locals)?])
                    }
                }
            }
            Call(target, args) => self.call(at, target, args, locals)?,
            // On an asset block whose body ends with a response (v0.18), `?`, `!` and
            // `?? return e` read the result of its form, then `unwrap-panic` takes the response
            // out of `(some r)`: `(unwrap-panic (try! R))`, where the block alone is a `match`.
            Try(x) => {
                let (value, carried) =
                    self.reading("the value of `?`", |l| l.operand(x, locals))?;
                carry(at, carried, self.propagated(e, x, value))
            }
            // `r.err()!` (v0.14): the error of a Result, the transaction aborted on `ok(…)`.
            Force(x) => match side_call(x) {
                Some((r, false)) => self.side_refused(x, r, "!", "")?,
                Some((r, true)) => {
                    self.available(at, "unwrap-err-panic", Some("r.err()!"))?;
                    let value = self.reading("the value of `!`", |l| l.expr(r, locals))?;
                    app(at, "unwrap-err-panic", vec![value])
                }
                None => {
                    let (value, carried) =
                        self.reading("the value of `!`", |l| l.operand(x, locals))?;
                    carry(at, carried, app(at, "unwrap-panic", vec![value]))
                }
            },
            List(items) => {
                let mut out = vec![];
                for x in items {
                    out.push(self.reading("a list element", |l| l.expr(x, locals))?)
                }
                app(at, "list", out)
            }
            // `unwrap!` leaves the function from any position, so no terminal block is required.
            // It is a native function: the VM evaluates the exit value before it looks at the
            // subject. It only receives an exit value whose evaluation cannot be observed; any
            // other one is evaluated behind `asserts!`, for `none` or `err(…)` only.
            // `r.err() ?? return e` (v0.14): `unwrap-err!`, under the same rule.
            Unwrap(x, exit) if side_call(x).is_some() => {
                let (r, err) = side_call(x).unwrap();
                if !err {
                    let rest = format!(" {}", self.written(exit));
                    return self.side_refused(x, r, "?? return", &rest);
                }
                self.available(at, "unwrap-err!", Some("r.err() ?? return e"))?;
                let subject = self.reading("the value of `?? return`", |l| l.expr(r, locals))?;
                let value =
                    self.reading("the exit value of `?? return`", |l| l.exit(exit, locals))?;
                if self.inert(exit, locals) {
                    app(at, "unwrap-err!", vec![subject, value])
                } else {
                    let v = self.fresh("x");
                    app(
                        at,
                        "let",
                        vec![
                            list(at, vec![list(at, vec![atom(at, &v), subject])]),
                            app(
                                at,
                                "asserts!",
                                vec![app(at, "is-err", vec![atom(at, &v)]), value],
                            ),
                            app(at, "unwrap-err-panic", vec![atom(at, v)]),
                        ],
                    )
                }
            }
            Unwrap(x, exit) => {
                let (subject, carried) =
                    self.reading("the value of `?? return`", |l| l.operand(x, locals))?;
                let value =
                    self.reading("the exit value of `?? return`", |l| l.exit(exit, locals))?;
                let form = if self.inert(exit, locals) {
                    app(at, "unwrap!", vec![subject, value])
                } else {
                    self.lazy_exit(at, x, subject, value)?
                };
                carry(at, carried, form)
            }
            Unary(op, x) => {
                let mut v =
                    self.reading(format!("the operand of `{op}`"), |l| l.expr(x, locals))?;
                if op == "-" {
                    v = self.annotated(at, Some(&Type::Named("int".into())), v)?
                }
                let name = match op.as_str() {
                    "!" => "not",
                    "~" => "bit-not",
                    _ => "-",
                };
                app(at, name, vec![v])
            }
            // `r.ok() ?? d`, `r.err() ?? d` (v0.14): one `match`.
            Binary(op, x, y) if op == "??" && side_call(x).is_some() => {
                let (r, err) = side_call(x).unwrap();
                let what = "an operand of `??`";
                let subject = self.reading(what, |l| l.expr(r, locals))?;
                let default = self.reading(what, |l| l.expr(y, locals))?;
                self.side_default(at, err, subject, default)
            }
            Binary(op, x, y) => self.binary(at, e, op, x, y, locals)?,
            Match(subject, arms, written) => {
                let what = if written.is_some() {
                    "the subject of if let"
                } else {
                    "the subject of match"
                };
                let mut args = vec![self.reading(what, |l| l.expr(subject, locals))?];
                match arms.as_ref() {
                    MatchArms::Optional { some, none } => {
                        args.extend(self.bound_arm(some, locals, pos, "unused")?);
                        args.push(self.block(none, locals, pos)?);
                    }
                    MatchArms::Response { ok, err } => {
                        args.extend(self.bound_arm(ok, locals, pos, "ok")?);
                        args.extend(self.bound_arm(err, locals, pos, "err")?);
                    }
                }
                app(at, "match", args)
            }
            Branch(c, t, f) => {
                let test = self.reading("the condition of if", |l| l.expr(c, locals))?;
                let form = app(
                    at,
                    "if",
                    vec![
                        test,
                        self.block(t, locals, pos)?,
                        self.block(f, locals, pos)?,
                    ],
                );
                self.valued(e, t, f, form)
            }
            Assets(scope) => {
                let (form, carried) = self.asset_scope(at, scope, locals)?;
                if carried {
                    self.carried(at, form)
                } else {
                    form
                }
            }
            Tuple(fields) => {
                let mut out = vec![];
                for (n, x) in fields {
                    let value = self.reading(format!("the field `{n}`"), |l| l.expr(x, locals))?;
                    out.push(list(at, vec![atom(at, self.field(n)), value]))
                }
                app(at, "tuple", out)
            }
            // `{ ...base, f: x }`: `merge` evaluates the base, then the fields in order;
            // `{ f: x, ...base }` (v0.14), the fields then the base, whose fields win. The checker
            // refuses a base that is not a tuple (typer.rs, `Spread`).
            Spread(base, fields, last) => {
                self.available(at, "merge", Some("{ ...base, field: value }"))?;
                let spread =
                    |l: &mut Self| l.reading("the base of the spread", |l| l.expr(base, locals));
                let first = if *last { None } else { Some(spread(self)?) };
                let mut out = vec![];
                for (n, x) in fields {
                    let value = self.reading(format!("the field `{n}`"), |l| l.expr(x, locals))?;
                    out.push(list(at, vec![atom(at, self.field(n)), value]))
                }
                let written = app(at, "tuple", out);
                match first {
                    Some(base) => app(at, "merge", vec![base, written]),
                    None => app(at, "merge", vec![written, spread(self)?]),
                }
            }
        })
    }
    // `as contract with … { … }` and `restrict assets of owner with … { … }`, and whether its
    // body ends with a response, which the form carries out as `(some r)` (v0.18, step 18c):
    // Clarity 7 refuses a response there, not an optional.
    fn asset_scope(&mut self, at: At, scope: &AssetScope, locals: &Locals) -> Result<(Form, bool)> {
        let (written, form) = match scope.owner {
            None => ("as contract", "as-contract?"),
            Some(_) => ("restrict assets", "restrict-assets?"),
        };
        self.available(at, form, Some(written))?;
        if scope.allowances.len() > MAX_ALLOWANCES {
            return fail_on(
                &scope.allowances[MAX_ALLOWANCES].name,
                format!(
                    "too many allocations: `{written}` accepts {MAX_ALLOWANCES} at most, \
                     found {}",
                    scope.allowances.len()
                ),
            );
        }
        // The owner and the allowances are evaluated first, in order, outside the scope.
        let mut args = vec![];
        if let Some(owner) = &scope.owner {
            args.push(self.expr(owner, locals)?);
        }
        let mut allowances = vec![];
        for a in &scope.allowances {
            allowances.push(self.allowance(a, scope, locals)?);
        }
        args.push(list(at, allowances));
        // The target wraps the value of the body in `ok(…)` and refuses a response there: a
        // response that ends the body is carried as `(some r)`. Its value is read: a `return`
        // cannot end it, a guard before its end can.
        if scope.body.end == End::Return {
            return fail(exit_at(&scope.body), RETURN_IN_ASSET_SCOPE);
        }
        let mut body = self.reading(format!("the body of `{written}`"), |l| {
            l.block_forms(&scope.body, locals, Pos::Value)
        })?;
        let carried = self.typed.carried(scope);
        if carried {
            let last = body.pop_back().expect("a body has a value");
            let range = last.range;
            let mut some = app(last.at, "some", vec![last]);
            some.range = range;
            body.push_back(some);
        }
        args.extend(body);
        Ok((app(at, form, args), carried))
    }
    // The value of an asset block whose body ends with a response `r`: its form gives
    // `(ok (some r))` or `(err i)`, the block `(ok r)` or `(err i)`. `(unwrap-panic o)` never
    // aborts, the body ending with `(some r)` unless it leaves the function or aborts.
    fn carried(&mut self, at: At, form: Form) -> Form {
        let (o, i) = (self.fresh("ok"), self.fresh("err"));
        app(
            at,
            "match",
            vec![
                form,
                atom(at, &o),
                app(at, "ok", vec![app(at, "unwrap-panic", vec![atom(at, o)])]),
                atom(at, &i),
                app(at, "err", vec![atom(at, i)]),
            ],
        )
    }
    // The operand of `?`, `!` or `?? return e`, and whether it is an asset block whose body ends
    // with a response: its form is then the one of `as-contract?` or `restrict-assets?`, without
    // the `match` that `carried` adds, and the operator is followed by `unwrap-panic`, which
    // takes the response out of `(some r)` (v0.18, step 18c).
    fn operand(&mut self, x: &Expr, locals: &Locals) -> Result<(Form, bool)> {
        let ExprKind::Assets(scope) = &x.kind else {
            return Ok((self.expr(x, locals)?, false));
        };
        let (mut form, carried) = self.asset_scope(x.at, scope, locals)?;
        // Its range in the source map, as `expr_in` gives it.
        if form.range.is_none() {
            form.range = Some((x.at, x.end));
        }
        Ok((form, carried))
    }
    fn allowance(&mut self, a: &Allowance, scope: &AssetScope, locals: &Locals) -> Result<Form> {
        let n = &a.name;
        let rows = ALLOWANCES.iter().map(|row| (row.0, row));
        let Some(row) = written(n, rows, &|lucid| lucid.to_owned())? else {
            return fail_on(
                &n,
                format!(
                    "unknown allocation {}; allocations: {}",
                    names::code(&n.to_string()),
                    crate::parser::ALLOWANCES
                ),
            );
        };
        let (lucid, clarity, parameters) = *row;
        let shown = if parameters.is_empty() {
            lucid.to_owned()
        } else {
            format!("{lucid}({parameters})")
        };
        if let Err(mut error) = self.available(n.at, clarity, Some(&shown)) {
            if clarity == "with-stacking" && self.available(n.at, "with-staking", None).is_ok() {
                error.message.push_str(
                    "; since Clarity 6 the allocation is written `staking(amount)` \
                     (`with-staking`)",
                );
            }
            return Err(error);
        }
        if clarity == "with-all-assets-unsafe" {
            if scope.owner.is_some() {
                return fail_on(
                    &n,
                    "`all_assets_unsafe` is accepted only by `as contract`: to restrict \
                     nothing, remove `restrict assets`",
                );
            }
            if scope.allowances.len() > 1 {
                return fail_on(
                    &n,
                    "`all_assets_unsafe` allows everything and is used alone: remove the other \
                     allocations, or remove `all_assets_unsafe` so that they apply",
                );
            }
        }
        let given = a.args.as_deref().unwrap_or(&[]);
        let at = n.at;
        // A token declared by this contract is named once: `ft(token, amount)`.
        let own = |role: Role| match given.first().map(|e| &e.kind) {
            Some(ExprKind::Name(token)) => self.global(token, locals, role),
            _ => Ok(None),
        };
        let (role, other) = match clarity {
            "with-ft" => (Some(Role::Ft), Role::Nft),
            "with-nft" => (Some(Role::Nft), Role::Ft),
            _ => (None, Role::Value),
        };
        if let Some(role) = role {
            let what = if role == Role::Ft { "amount" } else { "ids" };
            if let Some(token) = own(role)? {
                if given.len() != 2 {
                    return fail_coded(
                        ARITY,
                        at,
                        format!(
                            "`{lucid}` on the token `{token}` of this contract expects 2 \
                             arguments ({token}, {what}), found {}",
                            given.len()
                        ),
                    );
                }
                self.available(at, "current-contract", Some("contract.self"))?;
                return Ok(app(
                    at,
                    clarity,
                    vec![
                        atom(at, "current-contract"),
                        atom(given[0].at, format!("\"{token}\"")),
                        self.expr(&given[1], locals)?,
                    ],
                ));
            }
            if let Some(token) = own(other)? {
                return fail_on(
                    &given[0],
                    format!(
                        "`{token}` is a {} token: write `{}({token}, …)`",
                        if other == Role::Ft {
                            "fungible"
                        } else {
                            "non-fungible"
                        },
                        if other == Role::Ft { "ft" } else { "nft" }
                    ),
                );
            }
            if given.len() != 3 {
                return fail_coded(
                    ARITY,
                    at,
                    format!(
                        "`{lucid}` expects 3 arguments ({parameters}) or, for a token \
                         declared in this contract, 2 arguments (token, {what}), found {}",
                        given.len()
                    ),
                );
            }
            if let ExprKind::Literal(text) = &given[1].kind {
                let name = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
                // On this very contract the name is known: it has to be a declared token.
                let own = matches!(&given[0].kind, ExprKind::Member(root, member)
                    if matches!(&root.kind, ExprKind::Namespace(r) if r == "contract")
                        && member.text == "self");
                if let (true, Some(name)) = (own, name.filter(|name| *name != "*")) {
                    if self.globals.get(name).map(|symbol| symbol.role) != Some(role) {
                        let declared: Vec<&str> = self
                            .globals
                            .iter()
                            .filter(|(_, symbol)| symbol.role == role)
                            .map(|(clarity, _)| clarity.as_str())
                            .collect();
                        return fail_on(
                            &given[1],
                            format!(
                                "{text} is not a {} token of this contract ({}). Write \
                                 `{lucid}(token, {what})` with the Lucid name of the token, or \
                                 \"*\" for all",
                                if role == Role::Ft {
                                    "fungible"
                                } else {
                                    "non-fungible"
                                },
                                if declared.is_empty() {
                                    "none is declared".to_owned()
                                } else {
                                    format!("declared: {}", declared.join(", "))
                                }
                            ),
                        );
                    }
                }
                if name.is_some_and(|name| !token_name(name)) {
                    return fail_on(
                        &given[1],
                        format!(
                            "invalid token name {text}: write the Clarity name of the token as \
                             its contract declares it (for example \"wrapped-token\"), or \
                             \"*\" for all the tokens of the contract"
                        ),
                    );
                }
            }
        } else if parameters.is_empty() && a.args.is_some() {
            return fail(
                at,
                format!("`{lucid}` is written without parentheses or arguments"),
            );
        } else if given.len() != arity(parameters) {
            return fail_coded(
                ARITY,
                at,
                format!(
                    "`{shown}` expects {}, found {}",
                    plural(arity(parameters)),
                    given.len()
                ),
            );
        }
        let mut forms = vec![];
        for e in given {
            forms.push(self.expr(e, locals)?);
        }
        Ok(app(at, clarity, forms))
    }
    // The binding and the body of a `match` arm. A binding the source does not write (the
    // other side of `if let ok(v) = r`) gets a fresh name: `lucid-err-N`, `lucid-ok-N`.
    fn bound_arm(
        &mut self,
        arm: &BoundArm,
        locals: &Locals,
        pos: Pos,
        side: &str,
    ) -> Result<[Form; 2]> {
        let mut scope = locals.clone();
        let name = if arm.name.text.is_empty() {
            self.fresh(side)
        } else {
            let interface = trait_of(self.typed.binding(&arm.name));
            self.binder(&mut scope, &arm.name, interface)?
        };
        Ok([atom(arm.name.at, name), self.block(&arm.body, &scope, pos)?])
    }
    fn call(&mut self, at: At, target: &Expr, args: &[Expr], locals: &Locals) -> Result<Form> {
        use ExprKind::*;
        if matches!(&target.kind, Name(n) if !n.exact && n.text == "called") && self.invariant {
            return self.called(at, args);
        }
        let mut prefix = vec![];
        let op = match &target.kind {
            Name(n) if !n.exact && matches!(n.text.as_str(), "ok" | "err" | "some" | "print") => {
                n.text.clone()
            }
            Name(n) if !n.exact && n.text == "to_consensus_buff" => {
                self.available(at, "to-consensus-buff?", Some("to_consensus_buff(value)"))?;
                "to-consensus-buff?".to_owned()
            }
            Name(n) => match self.resolve(n, locals)? {
                Some(Target::Global(name, Role::Function)) => {
                    self.callable(n, &name)?;
                    name
                }
                // A name that names nothing, called: the function close to it (v0.15), as for a
                // value (14b-3). A root or a word of the standard library is no such name.
                None if !names::reserved(&n.text) => return Err(self.unknown_call(n)),
                _ => return fail(at, "expected a callable function or method"),
            },
            Intrinsic(n) => {
                self.intrinsic(at, n, true)?;
                n.clone()
            }
            Member(base, method) => {
                if let Namespace(root) = &base.kind {
                    return self.context_call(at, root, method, args, locals);
                }
                // `block.info(h).time()`: a property is a value.
                if let Call(family, _) = &base.kind {
                    if let Some((_, row)) = block_family(family) {
                        if properties(row.1).iter().any(|p| p.lucid == method.text) {
                            return fail_on(
                                &method,
                                format!(
                                    "`block.{}({}).{method}` is a value: write it without \
                                     parentheses",
                                    row.0, row.2
                                ),
                            );
                        }
                    }
                }
                // `r.ok()`, `r.err()`: never a call of a contract (Clarity reserves the names).
                if side_method(base, method).is_some() {
                    return self.value_method(at, base, method, args, locals);
                }
                let receiver = match &base.kind {
                    Name(n) => self.resolve(n, locals)?,
                    _ => None,
                };
                match (&base.kind, receiver) {
                    (
                        Name(n),
                        Some(Target::Global(name, r @ (Role::Ft | Role::Nft | Role::Map))),
                    ) => {
                        prefix.push(atom(at, name));
                        let rows = STORAGE_METHODS
                            .iter()
                            .filter(|row| row.0 == r)
                            .map(|row| (row.1, row.2));
                        let Some(op) = written(method, rows, &|m| format!("{n}.{m}"))? else {
                            return fail(at, format!("unknown method `{method}`"));
                        };
                        op.to_owned()
                    }
                    // Static call: the method is one of the functions the contract exposes.
                    (Path(contract), _) => {
                        let (callee, interface) = self.contract(contract, true)?;
                        let name = self.external(
                            method,
                            interface.map(|i| &i.functions),
                            &format!("from the public and readonly functions of `{callee}`"),
                            names::designated_writing,
                        )?;
                        prefix.extend([atom(at, callee), atom(at, name)]);
                        "contract-call?".to_owned()
                    }
                    // Static call through a constant whose type is a contract literal.
                    (_, Some(Target::Global(name, Role::Value)))
                        if self.typed.contract(&name).is_some() =>
                    {
                        let contract = self.typed.contract(&name).unwrap().clone();
                        let (callee, interface) = self.contract(&contract, true)?;
                        let method = self.external(
                            method,
                            interface.map(|i| &i.functions),
                            &format!("from the public and readonly functions of `{callee}`"),
                            names::designated_writing,
                        )?;
                        prefix.extend([atom(at, name), atom(at, method)]);
                        "contract-call?".to_owned()
                    }
                    // Call through a `Trait<I>` parameter: the method is one of the trait.
                    (_, Some(Target::Local(local))) if local.interface.is_some() => {
                        let interface = local.interface.clone().unwrap_or_default();
                        let methods = self.traits.get(&interface).and_then(Option::as_ref);
                        let shown = self
                            .globals
                            .get(&interface)
                            .map_or(interface.clone(), |s| s.source.clone());
                        let name = self.external(
                            method,
                            methods,
                            &format!("from the trait `{shown}`"),
                            names::designated_writing,
                        )?;
                        prefix.extend([atom(at, local.published), atom(at, name)]);
                        "contract-call?".to_owned()
                    }
                    // Any other receiver is a value: only the value methods apply.
                    _ => return self.value_method(at, base, method, args, locals),
                }
            }
            _ => return fail(at, "expected a callable function or method"),
        };
        let what = format!("an argument of `{}`", self.written(target));
        for a in args {
            prefix.push(self.reading(what.clone(), |l| l.expr(a, locals))?)
        }
        Ok(app(at, &op, prefix))
    }
}
