pub use crate::docs::{Doc, Stray};
use std::fmt;
use std::rc::Rc;
pub type At = usize;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Default)]
pub struct Error {
    pub at: At,
    // The end of what the error points at, when known; otherwise the end of the token at `at`
    // (lexer.rs, `token_end`).
    pub end: Option<At>,
    pub message: String,
    // What the error says beside its message (`Detail`). Boxed: an `Error` stays small, as deep
    // recursions return it; 16 bytes more cost the test of a chain of 60 `&&` 190 KB of stack in
    // a debug build, past the 2 MiB of a thread (v0.20).
    pub detail: Option<Box<Detail>>,
}
#[derive(Debug, Default)]
pub struct Detail {
    // An error of names (v0.14, step 14b-3), reported by the stage `names`, and what fixes it.
    pub names: Option<Names>,
    // The code of an error that has one (diagnostics.rs, `ARITY`…; v0.20).
    pub code: Option<&'static str>,
}
impl Error {
    // What an error of names says; `None` for another error.
    pub fn names(&self) -> Option<&Names> {
        self.detail.as_ref()?.names.as_ref()
    }
    // What the error says as an error of names, which it becomes.
    pub fn names_mut(&mut self) -> &mut Names {
        let detail = self.detail.get_or_insert_with(Box::default);
        detail.names.get_or_insert_with(Names::default)
    }
    // Its code, if it has one.
    pub fn code(&self) -> Option<&'static str> {
        self.detail.as_ref()?.code
    }
}
// What an error of names says beside its message: a name that names nothing in scope, or that is
// not written as its declaration.
#[derive(Debug, Default)]
pub struct Names {
    // The text to write in place of what the error points at, when one name is close to it.
    pub replacement: Option<String>,
    // The replacement writes the declaration that the reference already names by its Clarity
    // name, under its Lucid name: the spelling changes, not the Clarity (`lucidc check --fix`
    // applies it). Otherwise the name is chosen as close, by case or by letters.
    pub exact: bool,
    // The declaration that the message names, in the same source: its range and what it is.
    pub related: Option<(At, At, String)>,
}
// Context roots: `tx.sender`, `contract.self`, `stx.transfer(…)`, `block.height`, `chain.id`;
// since v0.14 (group B), the roots of the signatures, of Bitcoin, and `principal`, a type
// everywhere else, before `.construct(…)` and `.of(…)`. Written without backticks, these words
// are never an ordinary name. The editor grammars highlight them, and their tests read this list.
pub const ROOTS: &[&str] = &[
    "tx",
    "contract",
    "stx",
    "block",
    "chain",
    "secp256k1",
    "secp256r1",
    "ed25519",
    "bitcoin",
    "principal",
];
// Free functions of the standard library (v0.12): `from_consensus_buff<T>(buffer)` and
// `to_consensus_buff(value)`. Reserved like the roots: never the name of a declaration, a
// parameter or a binding.
pub const FUNCTIONS: &[(&str, &str)] = &[
    ("from_consensus_buff", "from_consensus_buff<T>(buffer)"),
    ("to_consensus_buff", "to_consensus_buff(value)"),
];
// A contract around `body`, for the tests; the imports it holds are written first, before
// `contract`.
#[cfg(test)]
pub fn example(body: &str) -> String {
    let mut imports = String::new();
    let mut rest = String::new();
    let mut text = body;
    while let Some(start) = text.find("import ") {
        let end = start + text[start..].find(';').expect("an import ends with `;`") + 1;
        rest.push_str(&text[..start]);
        imports.push_str(&text[start..end]);
        imports.push('\n');
        text = &text[end..];
    }
    rest.push_str(text);
    format!("{imports}contract Example {{ {rest} }}")
}
pub fn fail<T>(at: At, msg: impl Into<String>) -> Result<T> {
    Err(Error {
        at,
        end: None,
        message: msg.into(),
        ..Error::default()
    })
}
// An error at the range `at..end`.
pub fn fail_span<T>(at: At, end: At, msg: impl Into<String>) -> Result<T> {
    Err(Error {
        at,
        end: Some(end),
        message: msg.into(),
        ..Error::default()
    })
}
// An error that points at a name, an expression or a fragment of Clarity, from its start to its
// end.
pub fn fail_on<T>(x: &impl Spanned, msg: impl Into<String>) -> Result<T> {
    let (at, end) = x.span();
    Err(Error {
        at,
        end: Some(end),
        message: msg.into(),
        ..Error::default()
    })
}
// `fail` and `fail_on` for an error that has a code (diagnostics.rs, `ARITY`…). A call holds
// no more than the `fail` it replaces in the frame of its caller, which deep recursions repeat.
pub fn fail_coded<T>(code: &'static str, at: At, msg: impl Into<String>) -> Result<T> {
    coded(code, fail(at, msg))
}
pub fn fail_on_coded<T>(code: &'static str, x: &impl Spanned, msg: impl Into<String>) -> Result<T> {
    coded(code, fail_on(x, msg))
}
fn coded<T>(code: &'static str, result: Result<T>) -> Result<T> {
    result.map_err(|mut e| {
        e.detail.get_or_insert_with(Box::default).code = Some(code);
        e
    })
}
// What a diagnostic can point at: its start and its end in the source.
pub trait Spanned {
    fn span(&self) -> (At, At);
}
impl<T: Spanned + ?Sized> Spanned for &T {
    fn span(&self) -> (At, At) {
        (**self).span()
    }
}
impl<T: Spanned + ?Sized> Spanned for Box<T> {
    fn span(&self) -> (At, At) {
        (**self).span()
    }
}
impl Spanned for Name {
    fn span(&self) -> (At, At) {
        (self.at, self.end())
    }
}
impl Spanned for Expr {
    fn span(&self) -> (At, At) {
        (self.at, self.end)
    }
}
impl Spanned for Sexp {
    fn span(&self) -> (At, At) {
        (self.at, self.at + self.text.len())
    }
}
impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.message)
    }
}

// A name as written in the source. Between backticks it is `exact`: an exact Clarity name,
// emitted as is. Otherwise it is a Lucid spelling, published under its conversion
// (names.rs, `publish`) unless an annotation `@name("…")` fixes the published name.
#[derive(Clone, Debug)]
pub struct Name {
    pub at: At,
    pub text: String,
    pub exact: bool,
    // `@name("…")` before a declaration or a parameter: the position of the string and the
    // Clarity name it publishes.
    pub published: Option<(At, String)>,
}
impl Name {
    pub fn new(at: At, text: impl Into<String>, exact: bool) -> Self {
        Self {
            at,
            text: text.into(),
            exact,
            published: None,
        }
    }
    // The binding the source does not write: the other side of a response in `if let ok(v) =
    // r { … } else { … }`. It gets a fresh Clarity name, and nothing reads it.
    pub fn implicit(at: At) -> Self {
        Self::new(at, "", false)
    }
    // `_`: a binding that names nothing, for a value ignored on purpose; or one the source
    // does not write.
    pub fn placeholder(&self) -> bool {
        !self.exact && (self.text == "_" || self.text.is_empty())
    }
    // `_x`: a binding ignored on purpose, which is never read.
    pub fn ignored(&self) -> bool {
        !self.exact && self.text.len() > 1 && self.text.starts_with('_')
    }
    // Offset just after the name in the source.
    pub fn end(&self) -> At {
        self.at + self.text.len() + if self.exact { 2 } else { 0 }
    }
    // The Clarity name this name publishes, `@name("…")` included.
    pub fn clarity(&self) -> String {
        match &self.published {
            Some((_, published)) => published.clone(),
            None => self.key(),
        }
    }
    // The Clarity name the spelling gives by itself, without `@name`: the key under which a
    // reference written so is looked up.
    pub fn key(&self) -> String {
        if self.exact {
            self.text.clone()
        } else {
            crate::names::publish(&self.text)
        }
    }
}
impl fmt::Display for Name {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.exact {
            write!(out, "`{}`", self.text)
        } else {
            out.write_str(&self.text)
        }
    }
}
// `.name` or `'ADDRESS.name`. Without backticks the name may hold hyphens, as in Clarity.
#[derive(Clone, Debug)]
pub struct ContractRef {
    pub address: Option<String>,
    pub name: Name,
}
#[derive(Clone)]
pub struct TraitPath {
    pub contract: ContractRef,
    pub name: Name,
}

// A source file (v0.12): its imports, then a `contract`, or the structs and constants of a
// library that other files import.
pub struct Module {
    pub name: Name,
    // A file without `contract`: it only holds structs and constants, for other files.
    pub library: bool,
    // The text of the file: diagnostics quote the expressions of the source as written
    // (`balances[who] = (balances[who] ?? 0) + amount;`).
    pub source: Rc<str>,
    // The declarations of the file. Those that come from the header and from the imports
    // stand first (`origin`): `implements` of the header, a contract imported by name, a
    // trait (`Use`), then, once the files are read (modules.rs), the structs and the
    // constants imported from them.
    pub decls: Vec<Decl>,
    pub imports: Vec<Import>,
    // Whether the imports of files were read (modules.rs): their structs and constants are in
    // `decls`.
    pub resolved: bool,
    // `@allow(name, …)` before `contract`, and the `allow` of the manifest: warnings silenced in
    // the whole contract, its imports included.
    pub allow: Vec<Allow>,
    // The doc comment before `contract` (v0.13, docs.rs).
    pub doc: Option<Doc>,
    // The doc comments that document nothing, and the comments that look like doc comments
    // (`/** */` before a declaration, `//!` at the top), in the order of the file.
    pub strays: Vec<Stray>,
    // What the published Clarity holds of the doc comments (`doc_comments` of lucid.json,
    // `--doc-comments`): nothing by default.
    pub emission: crate::docs::Mode,
    // Each type name written in the file, at its position, a struct or an alias among others
    // (`uint` too): `Type` keeps no position (v0.14, step 14b-7, the index of the names).
    pub types: Vec<Name>,
    // The position of the name of each function and where its return type ends, in the order of
    // the file: where an editor shows the type that the function publishes (v0.17, step 17c).
    pub results: Vec<(At, At)>,
    // The address that deploys the contract, when the manifest names it by the id of a deployed
    // contract that the project replaces, `SP….name` (v0.17, step 17j): there, `.token` names
    // `SP….token`, not a contract of the project.
    pub issuer: Option<String>,
    // A test file, `test C { … }` (v0.20): read alone, its declarations; merged after the
    // contract `C` that it extends in the simnet (modules.rs, `tested`), where they start.
    pub tests: Option<Tests>,
    // The files without `contract` whose functions the contract copies (v0.23, step 23h): the
    // text of each follows the contract's in `source`, after a newline, where the copies of its
    // functions stand, so that a diagnostic in a copy stands in its file. Before those of the
    // test files.
    pub segments: Vec<TestFile>,
}
// The declarations of the test files of a contract, after its own in `decls` from `first`, and
// the files they come from: the text of each follows the contract's in `source`, after a newline,
// and after the modules whose functions it copies (`Module::segments`).
pub struct Tests {
    // The keyword `test` of a test file read alone.
    pub at: At,
    pub first: usize,
    pub files: Vec<TestFile>,
}
// A file whose text follows the contract's in the source of a module: a test file (v0.20), or a
// module whose functions the contract copies (v0.23).
#[derive(Clone, Debug)]
pub struct TestFile {
    // Where its text starts and ends in the source of the module.
    pub base: At,
    pub end: At,
    // Its path relative to the manifest, `/` between folders, as a failure names it.
    pub shown: String,
    pub path: std::path::PathBuf,
    // Shared with the thread of the language server that runs Clarinet.
    pub source: std::sync::Arc<str>,
}
impl Tests {
    // The test file that holds `at`, a position of the merged source.
    pub fn file(&self, at: At) -> Option<&TestFile> {
        self.files.iter().find(|f| f.base <= at && at <= f.end)
    }
}
// The line of `at` in `source`, from 1, or in the file of `files` that holds it, a test file
// (v0.20) or a module whose functions the contract copies (v0.23): what a message names as
// `(line N)`.
pub fn line_at(source: &str, files: &[TestFile], at: At) -> usize {
    let (text, at) = match placed(files, at) {
        Some(f) => (&f.source[..], at - f.base),
        None => (source, at),
    };
    text[..at.min(text.len())].matches('\n').count() + 1
}
// Where `at` stands, as a message of the contract names it: `line N`, or `line N of `Math.luc``
// in a library whose function the contract copies (v0.23, `Module::segments`).
pub fn line_in(source: &str, segments: &[TestFile], at: At) -> String {
    let line = line_at(source, segments, at);
    match placed(segments, at) {
        Some(f) => {
            let path = std::path::Path::new(&f.shown);
            let name = path
                .file_name()
                .map_or(f.shown.clone(), |n| n.to_string_lossy().into_owned());
            format!("line {line} of `{name}`")
        }
        None => format!("line {line}"),
    }
}
// The file of `files` that holds `at`, a position of the merged source.
pub fn placed(files: &[TestFile], at: At) -> Option<&TestFile> {
    files.iter().find(|f| f.base <= at && at <= f.end)
}
impl Module {
    // The files whose text follows the contract's in `source`: the modules whose functions it
    // copies, then its test files.
    pub fn files(&self) -> Vec<TestFile> {
        let tests = self.tests.iter().flat_map(|t| t.files.iter());
        self.segments.iter().chain(tests).cloned().collect()
    }
    // Where the declarations imported from files are inserted: after those of the header and
    // of the imports of contracts.
    pub fn preamble(&self) -> usize {
        self.decls
            .iter()
            .take_while(|d| d.origin != Origin::Source)
            .count()
    }
}
// `import { Quote, ERR_X as ERR_SALE } from "./types/Sale.luc";`,
// `import coin, { sip_010_trait as Sip010 } from .clarity_coin;`.
pub struct Import {
    // The keyword `import`.
    pub at: At,
    // `@allow(…)` before the import.
    pub allow: Vec<Allow>,
    pub from: Source,
    // `import coin from .clarity_coin`: the name the contract is called by.
    pub binding: Option<Name>,
    // Whether the source reads the binding: the parser replaces each use with the contract.
    pub used: bool,
    pub items: Vec<Item>,
}
pub enum Source {
    // A file, by its path as written between double quotes, at its position.
    File(At, String),
    // A deployed contract, `.name` or `'ADDRESS.name`.
    Contract(ContractRef),
}
// A name imported, as written (a trait may be written with its hyphens), and its local name.
pub struct Item {
    pub name: Name,
    pub alias: Option<Name>,
}
impl Item {
    pub fn local(&self) -> &Name {
        self.alias.as_ref().unwrap_or(&self.name)
    }
}
// Where a declaration comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    // The body of the contract or of the file.
    Source,
    // `implements` in the header of the contract; the alias of the imported trait when it is
    // named by one.
    Header(Option<String>),
    // An import, by the position of the local name in it; `from` is the path or the contract
    // as written.
    Imported {
        at: At,
        end: At,
        from: String,
    },
    // A constant that an imported constant uses (`by`), copied without being imported: its
    // name is in the Clarity of the contract, not in the scope of the source. Since v0.23, a
    // function or a constant that an imported function uses, likewise: `kinds` says what each
    // is, `("constant", "constant")`, `("function", "function")`…
    Hidden {
        from: String,
        by: String,
        kinds: (&'static str, &'static str),
    },
}
// A warning silenced by `@allow(name)`. `at` is where the name is written, for the warning
// `unused-allow` when it silences nothing; `None` for a warning silenced by the manifest
// (`allow` of lucid.json) or by the compiler itself, which is never reported.
#[derive(Clone, Debug)]
pub struct Allow {
    pub name: String,
    pub at: Option<(At, At)>,
}
impl Allow {
    pub fn implied(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            at: None,
        }
    }
}
pub struct Decl {
    pub at: At,
    // Offset just after its last token, for a declaration of the source; `at` otherwise.
    pub end: At,
    pub kind: DeclKind,
    // `@allow(name, …)` before a function, `init`, a constant, a state variable, a map or a
    // token: warnings silenced in this declaration.
    pub allow: Vec<Allow>,
    pub origin: Origin,
    // Its doc comment (v0.13, docs.rs), and those of its members: the fields of a struct, the
    // methods of a trait, in their order (empty for another declaration).
    pub doc: Option<Doc>,
    pub members: Vec<Option<Doc>>,
}
impl Decl {
    pub fn new(at: At, kind: DeclKind, origin: Origin) -> Self {
        Self {
            at,
            end: at,
            kind,
            allow: vec![],
            origin,
            doc: None,
            members: vec![],
        }
    }
}
pub type Params = Vec<(Name, Type)>;
pub type Fields = Rc<Params>;
pub enum DeclKind {
    Const(Name, Option<Type>, Expr),
    State(Name, Type, Expr),
    Map(Name, Type, Type),
    Struct(String, Fields),
    // `type Memo = Buff<34>?;` (v0.12): a synonym for a type, expanded at each use; nothing is
    // emitted. The name is a type name, like that of a struct.
    Alias(Name, Type),
    Ft(Name, Option<Expr>),
    Nft(Name, Type),
    Fn(String, Name, Params, Type, Block),
    Trait(Name, Vec<(Name, Params, Type)>),
    // A trait imported under an alias: `(use-trait Alias path)`, emitted when a type names it.
    Use(Name, TraitPath),
    Implements(TraitPath),
    // `import coin from .clarity_coin`: a name for a deployed contract. The parser replaces
    // each use with the contract literal; nothing is emitted.
    Contract(Name, ContractRef),
    Native(Vec<Sexp>),
    // `init { … }` (v0.18): the code that the contract runs once, at its deployment. Its
    // statements are lowered last, after every declaration, wherever the block is written; it
    // has no value, and its exits stop the deployment. One per contract.
    Init(Block),
    // `property p(params) { … }` of a test file (v0.20): the private function `test-p` of the
    // simnet copy, which Rendezvous calls with arguments generated from the types. Its block is
    // statements only; it passes when it ends.
    Property(Name, Params, Block),
    // `invariant i { e }` of a test file: the read-only function `invariant-i`, a `bool` that
    // Rendezvous checks between random calls of the public functions.
    Invariant(Name, Block),
}
#[derive(Clone)]
pub enum Type {
    Alias(String),
    Named(String),
    Form(String, Vec<Type>),
    Tuple(Fields),
    Trait(Name),
    Bound(String),
}
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Box<Expr>,
    // Position of the `return` keyword when the tail was written `return e;`.
    // A return always leaves the enclosing function; lowering refuses it
    // where the value of the block is read (a `let`, an argument, an operand…).
    pub returns: Option<At>,
    pub end: End,
    // `@allow(name, …)` before a statement of the block, by the index of the statement in
    // `stmts`; `stmts.len()` for the tail.
    pub allow: Vec<(usize, Vec<Allow>)>,
    // The arm of a `match` written as a single instruction, without braces:
    // `some(m) => require(c, e)`. Lowered as that instruction alone when it is a boolean
    // (`asserts!`, `var-set`, `map-set`), without the `true` an instruction block ends with.
    pub bare: bool,
}
// How a block ends, which decides how it can be used (R1 of the v0.11, three positions).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    // A final expression: the value of the block.
    Value,
    // `return e;`, or a statement whose branches all end with `return`: the block never
    // reaches its end.
    Return,
    // Instructions only: the tail is a `true` the parser adds.
    Open,
}
impl Block {
    // A block made of its final value alone: a branch written as an expression.
    pub fn value(tail: Expr) -> Self {
        Self {
            stmts: vec![],
            tail: Box::new(tail),
            returns: None,
            end: End::Value,
            allow: vec![],
            bare: false,
        }
    }
    // The `@allow(…)` before the statement at `index` (`stmts.len()` for the tail).
    pub fn allowed(&self, index: usize) -> &[Allow] {
        self.allow
            .iter()
            .find(|(i, _)| *i == index)
            .map_or(&[], |(_, allow)| allow.as_slice())
    }
}
// `if let some(v) = x`, `if let ok(v) = x`, `if let err(e) = x`: the side of the value the first
// block receives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    Some,
    Ok,
    Err,
}
impl Pattern {
    pub fn word(self) -> &'static str {
        match self {
            Pattern::Some => "some",
            Pattern::Ok => "ok",
            Pattern::Err => "err",
        }
    }
}
// What an `if` statement tests: a condition, or a value it opens (`if let`, or a `match` used
// as a statement, whose arms become the two blocks).
pub enum Test {
    Bool(Expr),
    Let {
        pattern: Pattern,
        // Bound in the first block.
        binding: Name,
        subject: Expr,
        // Bound in the other block, for a response: the binder of the other arm of a `match`,
        // or `Name::implicit` for an `if let`.
        other: Option<Name>,
        // Written as a `match`, for the diagnostics.
        matched: bool,
    },
}
// An `if`, `if let`, `else if` chain or `match` used as a statement: its blocks are
// instructions, each one open or ending with `return` (R4 of the v0.11). Without `otherwise`,
// the missing branch does nothing.
pub struct Cond {
    pub at: At,
    pub test: Test,
    pub then: Block,
    pub otherwise: Option<Else>,
}
pub enum Else {
    If(Box<Cond>),
    Block(Block),
}
pub enum Stmt {
    Let(At, Name, Option<Type>, Expr),
    // `place = e;`, or `place op= e;` where `op` is `+`, `-`, `*`, `/` or `%`. The place is read
    // as an expression: the lowering tells the ones that can be assigned (a `state` variable, an
    // entry `m[k]` of a map) from the others, which get a dedicated diagnostic.
    Store(At, Expr, Option<String>, Expr),
    Require(At, Expr, Expr),
    // `if`, `if let` or `match` used as a statement.
    If(Box<Cond>),
    Eval(Expr),
    // `assume(c);` or `assert(c);`, in a property (v0.20).
    Check(At, Check, Expr),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Check {
    // Discards the case when false.
    Assume,
    // Fails the case when false.
    Assert,
}
impl Check {
    pub fn word(self) -> &'static str {
        match self {
            Check::Assume => "assume",
            Check::Assert => "assert",
        }
    }
}
pub struct Expr {
    pub at: At,
    // Offset just after the last token of the expression: diagnostics underline `at..end`.
    pub end: At,
    pub kind: ExprKind,
}
// The parts of a spread in the order Clarity evaluates them, which is the order written: the
// base then the fields, or the fields then the base when the spread is written last.
pub fn spread_parts<'e>(base: &'e Expr, fields: &'e [(Name, Expr)], last: bool) -> Vec<&'e Expr> {
    let written = fields.iter().map(|(_, x)| x);
    if last {
        written.chain([base]).collect()
    } else {
        [base].into_iter().chain(written).collect()
    }
}
pub struct BoundArm {
    pub name: Name,
    pub body: Block,
}
// `as contract with … { … }` (`owner` is `None`: the contract itself) and
// `restrict assets of owner with … { … }`. The body is an ordinary block whose value is
// wrapped in `ok(…)` by the target; it is never the result of the function.
pub struct AssetScope {
    pub owner: Option<Expr>,
    pub allowances: Vec<Allowance>,
    pub body: Block,
}
// `stx(amount)`, `ft(contract, name, amount)`, `all_assets_unsafe`… `args` is `None` when
// the allowance is written without parentheses.
pub struct Allowance {
    pub name: Name,
    pub args: Option<Vec<Expr>>,
}
pub enum MatchArms {
    Optional { some: BoundArm, none: Block },
    Response { ok: BoundArm, err: BoundArm },
}
pub enum ExprKind {
    Namespace(String),
    Literal(String),
    Name(Name),
    Path(ContractRef),
    Intrinsic(String),
    Member(Box<Expr>, Name),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Try(Box<Expr>),
    // `x!`: the content of `some(…)` or `ok(…)`, aborts the transaction otherwise.
    Force(Box<Expr>),
    // `[a, b, c]`
    List(Vec<Expr>),
    // `x ?? return e`: leaves the function with `e` when `x` is `none` or an `err`.
    Unwrap(Box<Expr>, Box<Expr>),
    Branch(Box<Expr>, Block, Block),
    // `match x { … }`, or `if let p(v) = x { … } else { … }` used as a value (`Some(p)`).
    Match(Box<Expr>, Box<MatchArms>, Option<Pattern>),
    Tuple(Vec<(Name, Expr)>),
    // `{ ...base, f: x }`: the tuple `base` with the fields written replaced or added, `(merge
    // base { f: x })`, the base evaluated first. `true` when the spread is written last (v0.14),
    // `{ f: x, ...base }`: `(merge { f: x } base)`, the fields evaluated first and those of the
    // base winning. Either way the later part wins, as in `merge`.
    Spread(Box<Expr>, Vec<(Name, Expr)>, bool),
    // `as-contract?` or `restrict-assets?`: a `Result<T, uint>` where `T` is the body value, a
    // response included (v0.18).
    Assets(Box<AssetScope>),
    Native(Type, Sexp),
    // `from_consensus_buff<T>(buffer)`: `(from-consensus-buff? T buffer)`, a `T?`.
    Decode(Type, Box<Expr>),
}

// Native fragments retain their exact spelling. A tree is also available for resolution,
// single-expression checks and hygiene. Braces and punctuation in quoted strings stay opaque.
#[derive(Clone, Debug)]
pub struct Sexp {
    pub text: String,
    pub items: Vec<Sexp>,
    pub at: At,
}
impl Sexp {
    pub fn head(&self) -> &str {
        self.items.first().map_or("", |v| v.text.as_str())
    }
}
