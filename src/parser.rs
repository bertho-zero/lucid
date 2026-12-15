use crate::ast::*;
use crate::diagnostics::ARITY;
use crate::docs::{self, Comment, DocLine, StrayKind};
use crate::lexer::{Kind, Lexer, Token};
use std::collections::BTreeMap;

use crate::names::{self, RESERVED};
// Where `@name("…")` is accepted.
const NAME_PLACE: &str = "`@name(\"…\")` is written before a published declaration (fn, state, \
    map, token, const) or before a function parameter";
const ALLOW_PLACE: &str =
    "`@allow(…)` is written before a function, a constant, a state variable, \
    a map or a token, before a statement, before an import, or before `contract` for the whole \
    contract";
// `@allow` in a file without `contract`, before a declaration or a statement (v0.23).
const LIBRARY_ALLOW: &str = "`@allow(…)` is written before an import in a file without \
    `contract`: the `allow` of lucid.json silences a warning of its declarations, and the \
    `@allow` before `contract` a warning of the copy of a function in that contract";
// Clarity has neither closures nor loops: both are refused with what to write instead.
const NO_ANONYMOUS_FUNCTION: &str = "Lucid has no anonymous functions: Clarity has neither \
    closures nor functions as values, and a function cannot read the bindings of the one that \
    uses it. Declare a private function and pass its name: `xs.map(double)`, \
    `xs.filter(is_big)`, `xs.fold(sum, 0)`";
const NO_LOOP: &str = "Lucid has no loops: Clarity has none. Walk a sequence with \
    `xs.map(f)`, `xs.filter(f)` or `xs.fold(f, initial)`, where f is the name of a function \
    of the contract; fold carries a state from one element to the next";
const NO_NFT_SUPPLY: &str =
    "a non-fungible token has no supply cap: `NonFungible<T>` takes the type of its identifiers \
     alone, and a cap is written with `Fungible<N>`";
const NFT_ID: &str = "`NonFungible` requires the type of its identifiers: `NonFungible<uint>`";
// What the supply cap of a fungible token can be.
const SUPPLY_CAP: &str = "the supply cap of a fungible token is a decimal number or a constant: \
    `Fungible<1_000_000>`, `Fungible<MAX_SUPPLY>`; declare another expression as a constant";
// The kind of a token, after its name.
const TOKEN_KIND: &str = "a token is `Fungible`, with an optional supply cap, or \
    `NonFungible<T>`, with the type of its identifiers: `token gold: Fungible<1_000_000>;`, \
    `token badge: NonFungible<uint>;`";
const TOKEN_EXAMPLES: &str =
    "`token gold: Fungible<1_000_000>;`, `token badge: NonFungible<uint>;`";
const DECODE_ARGUMENT: &str =
    "`from_consensus_buff<T>(buffer)` takes one argument, the buffer to decode";
pub const ALLOWANCES: &str = "stx(amount), ft(contract, name, amount), ft(token, amount), \
    nft(contract, name, ids), nft(token, ids), staking(amount), pox, all_assets_unsafe";
// What a block has to end with: a value (the body of a function), or anything (a branch, the
// body of an asset scope).
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Value,
    Any,
}
// How a test of an `if` chain is written: a condition, or `if let p(v) = x`.
enum Link {
    Bool(Expr),
    Let(Pattern, Name, Expr),
}
// One `if` or `else if` of a chain, and its block.
struct Arm {
    at: At,
    test: Link,
    block: Block,
}
// The body of a `match` arm: a block, or an expression written without braces, which is a value
// in a `match` of values and an ignored one (`e;`) in a `match` of instructions.
enum Body {
    Block(Block),
    Bare(Expr),
}
// An `if` chain or a `match`, once its branches are read. Its use depends on how they end
// (R4): a value when each ends with a value or a return, an instruction when each is a block of
// instructions or ends with a return. A statement whose branches all return ends its block.
enum Conditional {
    Value(ExprKind),
    Statement(Box<Cond>),
}
// The two uses a conditional may have, and the reason it has none.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Value,
    Statement,
    // Every branch returns: the conditional fits both uses.
    Diverging,
    // A value-form conditional without its else.
    NoElse,
    Mixed,
}
fn shape(ends: &[Option<End>], complete: bool) -> Shape {
    // `None`: an expression written without braces, a value or an ignored one.
    let open = !complete || ends.contains(&Some(End::Open));
    let value = ends.iter().any(|e| matches!(e, Some(End::Value)));
    let bare = ends.contains(&None);
    match (open, value, bare) {
        (true, true, _) if complete => Shape::Mixed,
        (true, true, _) => Shape::NoElse,
        (true, false, _) => Shape::Statement,
        (false, false, false) => Shape::Diverging,
        _ => Shape::Value,
    }
}
const MIXED_BRANCHES: &str = "inconsistent branches: used as a value, each branch ends with a \
    value; used as a statement, each branch is a block of statements terminated by `;` or ends \
    with return";
const UNREACHABLE: &str = "unreachable statement: all the preceding branches end with \
    return";
// `return` in `init` (v0.18): the deployment has no result, and Clarity has no top-level exit
// that does not abort it.
const RETURN_IN_INIT: &str = "`init` has no result, and `return` cannot leave it: to stop the \
    deployment, `require(c, e);` or `x?` (the contract is then not created)";
// What a property writes in place of an exit (v0.20): it has no result of its own.
const EXIT_IN_PROPERTY: &str = "a property has no result: `assert(c);` fails the case when `c` \
    is false, `assume(c);` discards it, and `x?` fails it on an error or `none`";
// An import in a test file (v0.20).
const IMPORT_IN_TESTS: &str = "a test file takes no imports: it reads the names of its contract, \
    the contract's imports included, and calls another contract by its literal, \
    `.token.get_balance(who)`";
// Where a declared name stands: its class (names.rs), whether `@name` and a leading `_` are
// allowed there, and how the diagnostics call it.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Label,
    // The name a contract is imported under: `import coin from .clarity_coin`.
    Contract,
    Constant,
    // A struct, the alias of a `use`, an imported type.
    Type(&'static str),
    // A function, a variable, a map, a token.
    Definition,
    Trait,
    Method,
    Parameter(&'static str),
    Field,
    Binding,
}
impl Place {
    fn what(self) -> &'static str {
        match self {
            Place::Label => "contract",
            Place::Contract => "imported contract",
            Place::Constant => "constant",
            Place::Type(what) => what,
            Place::Definition => "declaration",
            Place::Trait => "trait",
            Place::Method => "method",
            Place::Parameter(_) => "parameter",
            Place::Field => "field",
            Place::Binding => "binding",
        }
    }
    // A name `@name("…")` may replace in the published contract.
    fn publishable(self) -> bool {
        matches!(
            self,
            Place::Constant
                | Place::Definition
                | Place::Parameter("public" | "readonly" | "private")
        )
    }
}
// `@allow(…)` and `@name("…")` before a declaration, `@name("…")` before a parameter.
#[derive(Default)]
struct Attributes {
    allow: Vec<Allow>,
    // Position of `@`, position of the string, published name.
    name: Option<(At, At, String)>,
}
pub struct Parser<'a> {
    lex: Lexer<'a>,
    t: Token,
    depth: usize,
    // Offset just after the last consumed token.
    end: At,
    // The contracts imported by name (`import coin from .clarity_coin`): a use of the name is
    // the contract literal. Whether the source reads it.
    contracts: Vec<(String, ContractRef, bool)>,
    // The doc comments read in the gaps before the tokens and not yet attached to a declaration
    // (docs.rs), each line with the number of its gap; the `/**` comments read likewise; how many
    // gaps were read; the comments that document nothing, once known.
    docs: Vec<(usize, DocLine)>,
    blocks: Vec<(At, At)>,
    gaps: usize,
    strays: Vec<Stray>,
    // `parse_all` (v0.14): after an error in a declaration, the parser keeps it and resumes at
    // the next declaration (`recover`); the errors kept, in the order found.
    recovering: bool,
    errors: Vec<Error>,
    // The type names written (v0.14, step 14b-7): `Module::types`.
    types: Vec<Name>,
    // Where the return type of each function ends (v0.17, step 17c): `Module::results`.
    results: Vec<(At, At)>,
    // The `init` of the contract, once read (v0.18): a second one is refused. Whether the parser
    // reads its block, where `return` is refused.
    init: Option<At>,
    in_init: bool,
    // Reading a test file (v0.20), and the block of a property in it, where `assume` and
    // `assert` are statements and `return`, `require` and `?? return` are refused.
    testing: bool,
    in_property: bool,
    // Reading a file without `contract` (v0.23, step 23h), whose functions are written `fn`, and
    // where `@allow` is written before an import only.
    library: bool,
}
// The words that start a declaration and nothing else: a line that starts with one of them is
// where the parser resumes after an error (`recover`). `state`, `map`, `type` and `token` are
// also names: they count when a name and `:` or `=` follow them.
const DECLARATION_WORDS: &[&str] = &[
    "public", "readonly", "private", "struct", "trait", "clarity", "const",
];
const DECLARATION_NAMES: &[&str] = &["state", "map", "type", "token"];
impl<'a> Parser<'a> {
    // A source file (v0.12): its imports, at the top, then a `contract`, or the structs and
    // constants of a library. Stops at the first error.
    pub fn parse(src: &'a str) -> Result<Module> {
        Self::read(src, false).map_err(|mut errors| errors.swap_remove(0))
    }
    // A source file, and every syntax error in it (v0.14, step 14b-1): after an error in a
    // declaration of a contract or of a library, the parser resumes at the next declaration, so
    // that an error does not hide the rest of the file. The first error is the one of `parse`;
    // the others follow in the order of the text, never two at the same position.
    pub fn parse_all(src: &'a str) -> std::result::Result<Module, Vec<Error>> {
        Self::read(src, true)
    }
    // What `parse_all` reads of a source that has syntax errors (v0.14, step 14b-7): the module
    // with the declarations that parsed, when its header did, and the errors. The language server
    // answers from it while a file does not parse.
    pub fn parse_partial(src: &'a str) -> (Option<Module>, Vec<Error>) {
        let mut p = match Self::new(src) {
            Ok(p) => p,
            Err(e) => return (None, vec![e]),
        };
        p.recovering = true;
        match Self::file(&mut p, src) {
            Ok(module) => (Some(module), p.errors),
            Err(e) => {
                p.keep(e);
                (None, p.errors)
            }
        }
    }
    fn read(src: &'a str, recovering: bool) -> std::result::Result<Module, Vec<Error>> {
        let mut p = Self::new(src).map_err(|e| vec![e])?;
        p.recovering = recovering;
        match Self::file(&mut p, src) {
            Ok(module) if p.errors.is_empty() => Ok(module),
            Ok(_) => Err(p.errors),
            Err(e) => {
                p.keep(e);
                Err(p.errors)
            }
        }
    }
    fn file(p: &mut Self, src: &'a str) -> Result<Module> {
        let mut imports = vec![];
        let mut decls = vec![];
        let (attributes, abi, attributes_at, from) = loop {
            let attributes_at = p.t.at;
            // Where the doc comment of what follows may start.
            let from = p.t.gap;
            let mut attributes = Attributes::default();
            let mut abi = None;
            while p.is("@") {
                // `@abi(kebab)` is obsolete since v0.8: the conversion applies to every contract.
                if p.lex.clone().next()?.text == "abi" {
                    abi = Some(p.t.at);
                    p.bump()?;
                    p.expect("abi")?;
                    p.expect("(")?;
                    p.expect("kebab")?;
                    p.expect(")")?;
                } else {
                    p.attribute(&mut attributes)?;
                }
            }
            if !p.is("import") {
                break (attributes, abi, attributes_at, from);
            }
            p.refuse_doc(from, StrayKind::Import);
            if let Some(at) = abi {
                return fail(at, "`@abi(kebab)` is written before `contract`");
            }
            if let Some((at, ..)) = attributes.name {
                return fail(at, NAME_PLACE);
            }
            Self::relayed_on_declaration(&attributes.allow, "an import")?;
            let import = p.import(attributes.allow, &mut decls)?;
            imports.push(import);
        };
        if p.is("module") {
            return fail(p.t.at, Self::module_form(p));
        }
        // A test file (v0.20): `test` before a name, at the top of the file.
        if p.is("test") && matches!(p.lex.clone().next()?.kind, Kind::Word | Kind::Quoted) {
            return Self::test_file(p, src, imports, attributes, (abi, attributes_at), from);
        }
        let mut doc = None;
        let (name, library, allow) = if p.is("contract") {
            doc = p.take_doc(from);
            if let Some((at, ..)) = attributes.name {
                return fail(
                    at,
                    "`@name(\"…\")` is not written before `contract`: the deployment name comes \
                     from lucid.json, or from --contract-name for a contract compiled alone",
                );
            }
            p.bump()?;
            // A contract label is metadata, and may match a type constructor (e.g. Token).
            if !matches!(p.t.kind, Kind::Word | Kind::Quoted) {
                return fail(p.t.at, "expected the contract name");
            }
            let name = p.declared(Place::Label)?;
            if p.take("implements")? {
                // `impl-trait` comes first in the Clarity, then the `use-trait` of the imports.
                let mut header = vec![];
                p.implemented(&decls, &mut header)?;
                decls.splice(0..0, header);
            }
            p.expect("{")?;
            loop {
                // The end of the text after an error: the brace that closes the contract was
                // taken by the declaration in error, or is missing with it.
                if p.t.kind == Kind::End && !p.errors.is_empty() {
                    break;
                }
                if p.take("}")? {
                    break;
                }
                let at = p.t.at;
                let depth = p.depth;
                match p.member(&name) {
                    Ok(decl) => decls.push(decl),
                    Err(e) => p.recover(e, at, depth)?,
                }
            }
            if p.t.kind != Kind::End {
                return fail(p.t.at, "text after the end of the contract");
            }
            (name, false, attributes.allow)
        } else {
            if let Some(at) = abi {
                return fail(at, "`@abi(kebab)` is written before `contract`");
            }
            // A library: structs and constants, which other files import.
            if let Some(import) = imports
                .iter()
                .find(|i| matches!(i.from, Source::Contract(_)))
            {
                return fail(
                    import.at,
                    "a file without `contract` imports the structs, constants and functions of \
                     other files; a contract or a trait is imported by the contract that uses it",
                );
            }
            let mut attributes = attributes;
            let mut at = attributes_at;
            let mut from = from;
            p.library = true;
            while p.t.kind != Kind::End {
                let depth = p.depth;
                match p.library_member(at, from, std::mem::take(&mut attributes)) {
                    Ok(decl) => decls.push(decl),
                    Err(e) => p.recover(e, at, depth)?,
                }
                at = p.t.at;
                from = p.t.gap;
            }
            p.library = false;
            (Name::new(0, "", false), true, vec![])
        };
        for import in &mut imports {
            if let Some(binding) = &import.binding {
                import.used = p
                    .contracts
                    .iter()
                    .any(|(text, _, used)| *used && *text == binding.text);
            }
        }
        let strays = p.strays();
        Ok(Module {
            name,
            library,
            source: src.into(),
            decls,
            imports,
            resolved: false,
            allow,
            doc,
            strays,
            emission: crate::docs::Mode::None,
            types: std::mem::take(&mut p.types),
            results: std::mem::take(&mut p.results),
            issuer: None,
            tests: None,
            segments: vec![],
        })
    }
    // A test file (v0.20), `test C { … }`: the properties, invariants, private functions and
    // constants that extend the contract `C` in the simnet. It takes no imports and no
    // attribute; a doc comment before `test` documents the file, and nothing publishes it.
    fn test_file(
        p: &mut Self,
        src: &'a str,
        imports: Vec<Import>,
        attributes: Attributes,
        (abi, attributes_at): (Option<At>, At),
        from: At,
    ) -> Result<Module> {
        if let Some(import) = imports.first() {
            return fail(import.at, IMPORT_IN_TESTS);
        }
        if let Some(at) = abi {
            return fail(at, "`@abi(kebab)` is written before `contract`");
        }
        if attributes.name.is_some() || !attributes.allow.is_empty() {
            return fail(
                attributes_at,
                "an attribute is written before a declaration of the test file, not before \
                 `test`",
            );
        }
        let at = p.t.at;
        p.take_doc(from);
        p.bump()?;
        let name = p.declared(Place::Label)?;
        p.expect("{")?;
        p.testing = true;
        let mut decls = vec![];
        loop {
            if p.t.kind == Kind::End && !p.errors.is_empty() {
                break;
            }
            if p.take("}")? {
                break;
            }
            let at = p.t.at;
            let depth = p.depth;
            match p.test_member() {
                Ok(decl) => decls.push(decl),
                Err(e) => p.recover(e, at, depth)?,
            }
        }
        p.testing = false;
        if p.t.kind != Kind::End {
            return fail(p.t.at, "text after the end of the test file");
        }
        let strays = p.strays();
        Ok(Module {
            name,
            library: false,
            source: src.into(),
            decls,
            imports: vec![],
            resolved: true,
            allow: vec![],
            doc: None,
            strays,
            emission: crate::docs::Mode::None,
            types: std::mem::take(&mut p.types),
            results: std::mem::take(&mut p.results),
            issuer: None,
            tests: Some(Tests {
                at,
                first: 0,
                files: vec![],
            }),
            segments: vec![],
        })
    }
    // A declaration of a test file, with its attributes: a property, an invariant, a private
    // function or a constant.
    fn test_member(&mut self) -> Result<Decl> {
        let at = self.t.at;
        let from = self.t.gap;
        let mut attributes = Attributes::default();
        while self.is("@") {
            self.attribute(&mut attributes)?;
        }
        let what = match self.t.text.as_str() {
            _ if self.t.kind != Kind::Word => None,
            "import" => return fail(self.t.at, IMPORT_IN_TESTS),
            "public" | "readonly" => {
                return fail(
                    self.t.at,
                    "a test file declares private functions only: Rendezvous calls the public \
                     functions of the contract at random, and runs a read-only `invariant-…`; \
                     write `private fn`",
                )
            }
            "struct" | "type" => Some("a type"),
            "state" | "map" => Some("a state variable or a map"),
            "token" => Some("a token"),
            "trait" => Some("a trait"),
            "clarity" => Some("a `clarity` block"),
            "init" => Some("`init`"),
            "property" | "invariant" | "const" | "private" => None,
            other => {
                return fail(
                    self.t.at,
                    format!(
                        "expected `property`, `invariant`, `private fn` or `const` in a test \
                         file, found `{other}`"
                    ),
                )
            }
        };
        if let Some(what) = what {
            return fail(
                self.t.at,
                format!(
                    "a test file declares properties, invariants, private functions and \
                     constants; {what} belongs to the contract"
                ),
            );
        }
        self.declaration(at, from, attributes)
    }
    fn new(src: &'a str) -> Result<Self> {
        let mut lex = Lexer::new(src);
        let t = lex.next()?;
        let mut p = Self {
            lex,
            t,
            depth: 0,
            end: 0,
            contracts: vec![],
            docs: vec![],
            blocks: vec![],
            gaps: 0,
            strays: vec![],
            recovering: false,
            errors: vec![],
            types: vec![],
            results: vec![],
            init: None,
            in_init: false,
            testing: false,
            in_property: false,
            library: false,
        };
        p.gap(p.t.gap, p.t.at);
        Ok(p)
    }
    // A parser of `src` from `at` (v0.20): a test file merged after its contract, whose
    // positions are those of the merged text (modules.rs, `tested`).
    fn new_at(src: &'a str, at: At) -> Result<Self> {
        let mut lex = Lexer::new(src);
        lex.pos = at;
        let t = lex.next()?;
        let mut p = Self::new("")?;
        p.lex = lex;
        p.t = t;
        p.end = at;
        p.gap(p.t.gap, p.t.at);
        Ok(p)
    }
    // A test file merged after its contract (v0.20): the text of `src` from `at`, every error
    // kept, at its position in `src`. `contracts`: the contracts that the contract imports by
    // name, whose names the test file reads as the contract does.
    pub fn parse_tests(
        src: &'a str,
        at: At,
        contracts: &[(String, ContractRef)],
    ) -> std::result::Result<Module, Vec<Error>> {
        let mut p = Self::new_at(src, at).map_err(|e| vec![e])?;
        p.contracts = (contracts.iter())
            .map(|(name, c)| (name.clone(), c.clone(), false))
            .collect();
        p.recovering = true;
        match Self::file(&mut p, src) {
            Ok(module) if p.errors.is_empty() => Ok(module),
            Ok(_) => Err(p.errors),
            Err(e) => {
                p.keep(e);
                Err(p.errors)
            }
        }
    }
    // A library placed at `at` in `src` (v0.23, step 23h), after the source of a contract that
    // copies its functions, whose positions are those of `src` (modules.rs, `Copy::read`).
    pub fn parse_at(src: &'a str, at: At) -> std::result::Result<Module, Vec<Error>> {
        Self::parse_tests(src, at, &[])
    }
    // A declaration of a contract, with its attributes; `label`: the name of the contract.
    fn member(&mut self, label: &Name) -> Result<Decl> {
        let at = self.t.at;
        let from = self.t.gap;
        let mut attributes = Attributes::default();
        while self.is("@") {
            self.attribute(&mut attributes)?;
        }
        self.misplaced(label)?;
        self.declaration(at, from, attributes)
    }
    // A declaration of a library, with `attributes` read before it and its own; `at`: where its
    // attributes start, `from`: where its doc comment may start.
    fn library_member(&mut self, at: At, from: At, mut attributes: Attributes) -> Result<Decl> {
        while self.is("@") {
            self.attribute(&mut attributes)?;
        }
        self.library_misplaced()?;
        // In a file without `contract`, the `allow` of the manifest silences the warnings of the
        // declarations, as no `contract` holds them.
        if !attributes.allow.is_empty() {
            return fail(at, LIBRARY_ALLOW);
        }
        self.declaration(at, from, attributes)
    }
    // Keeps an error of `parse_all`, unless one is already kept at its position.
    fn keep(&mut self, e: Error) {
        if !self.errors.iter().any(|kept| kept.at == e.at) {
            self.errors.push(e);
        }
    }
    // After the error `e` in the declaration that starts at `start` (its attributes included):
    // with `parse`, the error stops the parser; with `parse_all`, it is kept, and the parser
    // resumes at the first of these points after `start`, read from `start` with the brackets
    // matched (`(`, `[`, `{`, each closed by its own; a closing bracket without its opening one
    // is skipped):
    // - at or after the error, a line that starts with a word that only starts a declaration
    //   (`DECLARATION_WORDS`, and `DECLARATION_NAMES` before a name and `:` or `=`), or with `@`
    //   outside any bracket;
    // - a `}` outside any bracket, at the first column of its line or last in the text: the end
    //   of the contract;
    // - the end of the text.
    // The point is after `start`: each error consumes at least one token, so the number of errors
    // is bounded by the number of tokens, and the parser ends. A lexical error stops the reading:
    // the text after it is not reliable (an unterminated string or comment).
    fn recover(&mut self, e: Error, start: At, depth: usize) -> Result<()> {
        if !self.recovering {
            return Err(e);
        }
        let error_at = e.at;
        self.keep(e);
        self.depth = depth;
        let src = self.lex.src;
        let starts_line = |at: At| src[..at].rfind('\n').map_or(0, |i| i + 1);
        let first_on_line = |at: At| src[starts_line(at)..at].trim().is_empty();
        let mut lex = Lexer { src, pos: start };
        let mut open: Vec<u8> = vec![];
        let resume = loop {
            let Ok(t) = lex.next() else {
                break None;
            };
            if t.kind == Kind::End {
                break Some(t.gap);
            }
            let after = t.at > start && t.at >= error_at;
            // `fn` starts a function of a library (v0.23), and a method in a trait elsewhere.
            let word = matches!(t.kind, Kind::Word)
                && (DECLARATION_WORDS.contains(&t.text.as_str())
                    || (self.library && t.text == "fn"));
            let named =
                matches!(t.kind, Kind::Word) && DECLARATION_NAMES.contains(&t.text.as_str()) && {
                    let mut ahead = lex.clone();
                    matches!(ahead.next(), Ok(n) if matches!(n.kind, Kind::Word))
                        && matches!(ahead.next(), Ok(n) if n.text == ":" || n.text == "=")
                };
            let attribute = t.kind == Kind::Symbol && t.text == "@" && open.is_empty();
            // `init {` (v0.18): `init` is a name elsewhere.
            let init = matches!(t.kind, Kind::Word)
                && t.text == "init"
                && matches!(lex.clone().next(), Ok(n) if n.text == "{");
            // `property p` and `invariant i` of a test file (v0.20): names elsewhere.
            let test = self.testing
                && matches!(t.kind, Kind::Word)
                && matches!(t.text.as_str(), "property" | "invariant")
                && matches!(lex.clone().next(), Ok(n) if matches!(n.kind, Kind::Word));
            if after && first_on_line(t.at) && (word || named || attribute || init || test) {
                break Some(t.gap);
            }
            if t.kind != Kind::Symbol {
                continue;
            }
            match t.text.as_str() {
                "(" | "[" | "{" => open.push(t.text.as_bytes()[0]),
                ")" | "]" | "}" => {
                    let opening = match t.text.as_str() {
                        ")" => b'(',
                        "]" => b'[',
                        _ => b'{',
                    };
                    if let Some(i) = open.iter().rposition(|&o| o == opening) {
                        open.truncate(i);
                    } else if t.text == "}"
                        && t.at > start
                        && (starts_line(t.at) == t.at || src[t.at + 1..].trim().is_empty())
                    {
                        break Some(t.gap);
                    }
                }
                _ => {}
            }
        };
        // The comments read in the declaration in error are read again after the point.
        self.docs.retain(|(_, line)| line.at < start);
        self.blocks.retain(|block| block.0 < start);
        self.strays.retain(|stray| stray.at < start);
        let Some(resume) = resume else {
            // A lexical error: nothing more is read.
            self.lex.pos = src.len();
            self.t = Token {
                kind: Kind::End,
                text: String::new(),
                at: src.len(),
                gap: src.len(),
            };
            return Ok(());
        };
        self.lex.pos = resume;
        self.t = self.next_token()?;
        debug_assert!(
            self.t.at > start || self.t.kind == Kind::End,
            "recovery must consume a token"
        );
        Ok(())
    }
    // The next token, once the doc comments before it are read.
    fn next_token(&mut self) -> Result<Token> {
        let t = self.lex.next()?;
        self.gap(t.gap, t.at);
        Ok(t)
    }
    // Reads the comments of the gap `from..to` before a token: the `///` lines wait for the
    // declaration that takes them (`take_doc`); `//!` counts at the top of the file only.
    fn gap(&mut self, from: At, to: At) {
        let gap = self.gaps;
        self.gaps += 1;
        let mut inner = false;
        for (at, end, comment) in docs::comments(self.lex.src, from, to) {
            let stray = |kind| Stray {
                at,
                end: (at + 3).min(end),
                kind,
                scope: at,
            };
            match comment {
                Comment::Doc(line) => self.docs.push((gap, line)),
                Comment::Trailing => {
                    let mut trailing = stray(StrayKind::Trailing);
                    trailing.end = docs::line_end(self.lex.src, at);
                    self.strays.push(trailing);
                }
                Comment::Block => self.blocks.push((at, end)),
                Comment::Inner if gap == 0 && !inner => {
                    inner = true;
                    self.strays.push(stray(StrayKind::Inner));
                }
                Comment::Inner | Comment::Plain => {}
            }
        }
    }
    // The doc comment of the declaration whose first token (an attribute, or its keyword) has
    // its gap at `from`: the `///` lines read since, up to the current token, its keyword. A
    // `/**` comment among them is reported (`doc-tag`), under the `@allow` of the declaration.
    fn take_doc(&mut self, from: At) -> Option<Doc> {
        let first = self.docs.partition_point(|(_, l)| l.at < from);
        let lines: Vec<DocLine> = self.docs.drain(first..).map(|(_, l)| l).collect();
        let first = self.blocks.partition_point(|b| b.0 < from);
        let scope = self.t.at;
        for (at, end) in self.blocks.drain(first..).collect::<Vec<_>>() {
            self.strays.push(Stray {
                at,
                end: (at + 3).min(end),
                kind: StrayKind::Block,
                scope,
            });
        }
        (!lines.is_empty()).then_some(Doc { lines })
    }
    // The `///` lines read since `from`, before something that takes no doc comment (`kind`): a
    // comment that documents nothing for each gap.
    fn refuse_doc(&mut self, from: At, kind: StrayKind) {
        let first = self.docs.partition_point(|(_, l)| l.at < from);
        let lines: Vec<(usize, DocLine)> = self.docs.drain(first..).collect();
        let first = self.blocks.partition_point(|b| b.0 < from);
        self.blocks.truncate(first);
        self.strays.extend(Self::grouped(self.lex.src, lines, kind));
    }
    // One stray per gap of `lines`, at its first line.
    fn grouped(src: &str, lines: Vec<(usize, DocLine)>, kind: StrayKind) -> Vec<Stray> {
        let mut out: Vec<Stray> = vec![];
        let mut last = None;
        for (gap, line) in lines {
            if last != Some(gap) {
                out.push(Stray {
                    at: line.at,
                    end: docs::line_end(src, line.at),
                    kind,
                    scope: line.at,
                });
            }
            last = Some(gap);
        }
        out
    }
    // The comments that document nothing, once the file is read: those refused, and the `///`
    // lines that no declaration took.
    fn strays(&mut self) -> Vec<Stray> {
        let lines = std::mem::take(&mut self.docs);
        let mut out = std::mem::take(&mut self.strays);
        out.extend(Self::grouped(self.lex.src, lines, StrayKind::Nothing));
        out.sort_by_key(|s| s.at);
        out
    }
    // A declaration of a contract or of a library, after its attributes.
    // `at`: where its attributes start; `from`: where its doc comment may start.
    fn declaration(&mut self, at: At, from: At, attributes: Attributes) -> Result<Decl> {
        let doc = if self.is("clarity") {
            self.refuse_doc(from, StrayKind::Clarity);
            None
        } else if self.is("init") {
            self.refuse_doc(from, StrayKind::Init);
            None
        } else {
            self.take_doc(from)
        };
        let mut decl = self.decl()?;
        decl.doc = doc;
        decl.end = self.end;
        if !attributes.allow.is_empty()
            && !matches!(
                decl.kind,
                DeclKind::Fn(..)
                    | DeclKind::Init(_)
                    | DeclKind::Property(..)
                    | DeclKind::Invariant(..)
                    | DeclKind::Const(..)
                    | DeclKind::State(..)
                    | DeclKind::Map(..)
                    | DeclKind::Ft(..)
                    | DeclKind::Nft(..)
            )
        {
            return fail(at, ALLOW_PLACE);
        }
        if let Some(name) = attributes.name {
            let declared = match &mut decl.kind {
                DeclKind::Fn(_, n, ..)
                | DeclKind::State(n, ..)
                | DeclKind::Map(n, ..)
                | DeclKind::Ft(n, _)
                | DeclKind::Nft(n, _)
                | DeclKind::Const(n, ..) => n,
                _ => return fail(name.0, NAME_PLACE),
            };
            Self::rename(declared, name)?;
        }
        decl.allow = attributes.allow;
        Ok(decl)
    }
    // `import …;` at the top of the file. An import of a contract gives its declarations here
    // (the contract by name, its traits); that of a file is read by modules.rs.
    fn import(&mut self, allow: Vec<Allow>, decls: &mut Vec<Decl>) -> Result<Import> {
        let at = self.t.at;
        if let Some(message) = self.import_type()? {
            return fail(at, message);
        }
        self.expect("import")?;
        let binding = if self.t.kind == Kind::Word && !self.is("{") {
            Some(self.declared(Place::Contract)?)
        } else {
            None
        };
        let mut items = vec![];
        let braces = self.t.at;
        if binding.is_none() || self.take(",")? {
            self.expect("{")?;
            loop {
                if self.is("}") && !items.is_empty() {
                    break;
                }
                if self.is("}") {
                    return fail(
                        self.t.at,
                        "expected a name: an import names what it takes, `import { Quote } from \
                         \"./types/Sale.luc\";`",
                    );
                }
                let name = self.segment()?;
                let alias = if self.take("as")? {
                    Some(self.name()?)
                } else {
                    None
                };
                items.push(Item { name, alias });
                if !self.take(",")? {
                    break;
                }
            }
            self.expect("}")?;
        }
        let braces = self.lex.src.get(braces..self.end).unwrap_or("{ … }");
        if !self.is("from") {
            return fail(
                self.t.at,
                format!(
                    "expected `from`, found `{}`: `import {{ … }} from \"./file.luc\";`, `import \
                     name from .contract;` or `import name, {{ … }} from .contract;`",
                    self.t.text
                ),
            );
        }
        self.bump()?;
        let from = if self.t.kind == Kind::String && self.t.text.starts_with('"') {
            let token = self.bump()?;
            let file: String = serde_json::from_str(&token.text).map_err(|e| Error {
                end: None,
                at: token.at,
                message: format!("invalid path: {e}"),
                ..Error::default()
            })?;
            if file.is_empty() {
                return fail(token.at, "empty path");
            }
            Source::File(token.at, file)
        } else {
            let start = self.t.at;
            let Some(contract) = self.contract_path()? else {
                return fail(
                    start,
                    "expected a file between double quotes (`\"./types/Sale.luc\"`) or a \
                     contract (`.clarity_coin`, `'SP….name`)",
                );
            };
            if self.is("::") {
                let contract = &self.lex.src[start..self.end];
                return fail(
                    self.t.at,
                    format!(
                        "a trait is imported from its contract, by name: `import {braces} from \
                         {contract};`"
                    ),
                );
            }
            Source::Contract(contract)
        };
        self.expect(";")?;
        match &from {
            Source::File(_, file) => {
                if let Some(binding) = &binding {
                    return fail_on(
                        &binding,
                        format!(
                            "a file is imported by the names it declares: `import {{ … }} from \
                             \"{file}\";`. `import {binding} from …` names a deployed contract, \
                             `.name` or `'ADDRESS.name`"
                        ),
                    );
                }
                if let Some(item) = items
                    .iter()
                    .find(|i| i.name.exact || i.name.text.contains('-'))
                {
                    return fail_on(
                        &item.name,
                        format!(
                            "{}: a file shares its structs and its constants, imported under \
                             the name they are declared with",
                            names::code(&item.name.to_string())
                        ),
                    );
                }
            }
            Source::Contract(contract) => {
                let shown = format!(
                    "{}.{}",
                    contract.address.as_deref().unwrap_or(""),
                    contract.name
                );
                let line = |at: At| self.lex.src[..at].matches('\n').count() + 1;
                // A contract is imported once, its name and its traits in one import.
                let key = |c: &ContractRef| (c.address.clone(), crate::lower::unresolved(&c.name));
                let earlier = decls.iter().find_map(|d| match &d.kind {
                    DeclKind::Contract(_, c) | DeclKind::Use(_, TraitPath { contract: c, .. })
                        if key(c) == key(contract) =>
                    {
                        Some(d.at)
                    }
                    _ => None,
                });
                if let Some(first) = earlier {
                    return fail(
                        at,
                        format!(
                            "duplicate import: `{shown}` is already imported (line {}); import \
                             its name and its traits in one import, `import name, {{ … }} from \
                             {shown};`",
                            line(first)
                        ),
                    );
                }
                // A local name is bound once.
                let locals = binding
                    .iter()
                    .chain(items.iter().filter_map(|i| i.alias.as_ref()));
                let mut current: Vec<&Name> = vec![];
                for local in locals {
                    let first = decls
                        .iter()
                        .find_map(|d| match &d.kind {
                            DeclKind::Contract(n, _) | DeclKind::Use(n, _)
                                if n.text == local.text =>
                            {
                                Some(n.at)
                            }
                            _ => None,
                        })
                        .or_else(|| current.iter().find(|n| n.text == local.text).map(|n| n.at));
                    current.push(local);
                    if let Some(first) = first {
                        return fail_on(
                            &local,
                            format!(
                                "duplicate import `{local}`: the name is already imported (line \
                                 {}); import it under another name",
                                line(first)
                            ),
                        );
                    }
                }
                let mut traits: Vec<String> = vec![];
                for item in &items {
                    let trait_key = crate::lower::unresolved(&item.name);
                    if traits.contains(&trait_key) {
                        return fail_on(
                            &item.name,
                            format!(
                                "duplicate import: the trait `{trait_key}` of `{shown}` is \
                                 already imported"
                            ),
                        );
                    }
                    traits.push(trait_key);
                }
                if let Some(binding) = &binding {
                    self.contracts
                        .push((binding.text.clone(), contract.clone(), false));
                    decls.push(Decl::new(
                        binding.at,
                        DeclKind::Contract(binding.clone(), contract.clone()),
                        Origin::Imported {
                            at: binding.at,
                            end: binding.end(),
                            from: shown.clone(),
                        },
                    ));
                }
                for item in &items {
                    let Some(alias) = &item.alias else {
                        let alias = names::type_spelling(&names::suggest(&item.name.text));
                        return fail_on(
                            &item.name,
                            format!(
                                "a trait is imported under a type name, in PascalCase: \
                                 `import {{ {} as {alias} }} from {shown};`",
                                item.name
                            ),
                        );
                    };
                    if alias.exact {
                        return fail_on(
                            &alias,
                            Self::backticked(Place::Type("trait alias"), &alias.text),
                        );
                    }
                    if let Some(problem) = names::type_problem(&alias.text, "trait alias") {
                        return fail_on(&alias, problem);
                    }
                    let path = TraitPath {
                        contract: contract.clone(),
                        name: item.name.clone(),
                    };
                    decls.push(Decl::new(
                        item.name.at,
                        DeclKind::Use(alias.clone(), path),
                        Origin::Imported {
                            at: alias.at,
                            end: alias.end(),
                            from: shown.clone(),
                        },
                    ));
                }
            }
        }
        Ok(Import {
            at,
            allow,
            from,
            binding,
            used: false,
            items,
        })
    }
    // `contract Name implements Sip010, .traits::reader {`: the traits the contract
    // implements, by the alias of an imported trait or by their path.
    fn implemented(&mut self, imports: &[Decl], decls: &mut Vec<Decl>) -> Result<()> {
        let mut seen: Vec<String> = vec![];
        loop {
            let at = self.t.at;
            let (path, alias) = if self.t.kind == Kind::Word {
                let alias = self.name()?;
                let path = imports.iter().find_map(|d| match &d.kind {
                    DeclKind::Use(n, path) if n.text == alias.text => Some(path.clone()),
                    _ => None,
                });
                let Some(path) = path else {
                    return fail(
                        at,
                        format!(
                            "`{alias}` is not an imported trait: import it at the top of the \
                             file, `import {{ trait_name as {alias} }} from .contract;`, or \
                             write its path, `implements .contract::trait_name`"
                        ),
                    );
                };
                (path, Some(alias.text))
            } else {
                (self.trait_path()?, None)
            };
            let written = self.lex.src[at..self.end].to_owned();
            let key = format!(
                "{}.{}::{}",
                path.contract.address.as_deref().unwrap_or(""),
                crate::lower::unresolved(&path.contract.name),
                crate::lower::unresolved(&path.name)
            );
            if seen.contains(&key) {
                return fail(at, format!("`{written}` is already in `implements`"));
            }
            seen.push(key);
            decls.push(Decl::new(
                at,
                DeclKind::Implements(path),
                Origin::Header(alias),
            ));
            if !self.take(",")? {
                return Ok(());
            }
        }
    }
    // `import type { … } from "…";`, the form of v0.6 to v0.11: the message that gives the new
    // one, when the current token starts it.
    fn import_type(&self) -> Result<Option<String>> {
        let mut ahead = self.lex.clone();
        if !self.is("import") || ahead.next()?.text != "type" || ahead.next()?.text != "{" {
            return Ok(None);
        }
        let rest = &self.lex.src[self.t.at..];
        let statement = &rest[..rest.find(';').map_or(rest.len(), |end| end + 1)];
        let rewrite = statement.replacen("type", "", 1);
        Ok(Some(format!(
            "`import type` is written `import` since v0.12, at the top of the file: `{}`",
            rewrite.split_whitespace().collect::<Vec<_>>().join(" ")
        )))
    }
    // `module Sale { … }`, the form of the type modules until v0.11.
    fn module_form(&self) -> String {
        "`module` no longer exists since v0.12: a file without `contract` is a module. Write \
         its structs and constants at the top level of the file, without `module … {` and its \
         closing `}`"
            .to_owned()
    }
    // A form of the body of a contract that belongs elsewhere since v0.12: an import, `use`,
    // `implements`.
    fn misplaced(&mut self, label: &Name) -> Result<()> {
        let at = self.t.at;
        if self.is("import") {
            let message = self.import_type()?.unwrap_or_else(|| {
                "imports are written at the top of the file, before `contract`".to_owned()
            });
            return fail(at, message);
        }
        if self.is("use") {
            self.bump()?;
            let alias = self.name()?;
            self.expect("from")?;
            let start = self.t.at;
            if self.contract_path()?.is_none() {
                return fail(start, "expected a trait path");
            }
            let contract = self.lex.src[start..self.end].to_owned();
            self.expect("::")?;
            let name = self.segment()?;
            return fail(
                at,
                format!(
                    "`use` is replaced by an import at the top of the file since v0.12: \
                     `import {{ {name} as {alias} }} from {contract};`, before `contract`"
                ),
            );
        }
        if self.is("implements") {
            self.bump()?;
            let start = self.t.at;
            self.trait_path()?;
            let path = &self.lex.src[start..self.end];
            return fail(
                at,
                format!(
                    "`implements` is written in the header of the contract since v0.12: \
                     `contract {label} implements {path} {{`"
                ),
            );
        }
        Ok(())
    }
    // What a library cannot hold: it declares structs, constants and functions (v0.23).
    fn library_misplaced(&mut self) -> Result<()> {
        let at = self.t.at;
        if self.is("struct") || self.is("const") || self.is("type") || self.is("fn") {
            return Ok(());
        }
        if matches!(self.t.text.as_str(), "public" | "private" | "readonly")
            && self.t.kind == Kind::Word
            && self.lex.clone().next()?.text == "fn"
        {
            return fail(
                at,
                format!(
                    "a function of a file without `contract` is written `fn name(…): T {{ … }}`, \
                     without `{}`: each contract that imports it holds a private copy of it",
                    self.t.text
                ),
            );
        }
        if self.is("import") {
            let message = self.import_type()?.unwrap_or_else(|| {
                "imports are written at the top of the file, before the declarations".to_owned()
            });
            return fail(at, message);
        }
        if self.is("contract") {
            return fail(
                at,
                "`contract` after declarations: a file holds one contract, which contains its \
                 declarations, or structs and constants alone, for other files to import",
            );
        }
        if self.is("module") {
            return fail(at, self.module_form());
        }
        let what =
            match self.t.text.as_str() {
                "state" => "a state variable",
                "map" => "a map",
                "token" => "a token",
                "trait" => "a trait",
                "use" | "implements" => "a trait import",
                "clarity" => "a `clarity` block",
                "init" => return fail(
                    at,
                    "a file without `contract` is not deployed and has no `init`: the code run \
                     at deployment belongs to the contract",
                ),
                _ => {
                    return fail(
                        at,
                        format!(
                            "expected `contract`, `struct`, `type`, `const` or `fn`, found `{}`",
                            self.t.text
                        ),
                    )
                }
            };
        fail(
            at,
            format!(
                "a file without `contract` declares structs, constants and functions, for other \
                 files to import; {what} belongs to a contract"
            ),
        )
    }
    // A typing of the registry: a type, or `(A | B, C) -> T` for a function.
    pub fn typing(src: &'a str) -> Result<(Option<Vec<Vec<Type>>>, Type)> {
        let mut p = Self::new(src)?;
        let params = if p.take("(")? {
            let mut params = vec![];
            while !p.take(")")? {
                let mut accepted = vec![p.ty()?];
                while p.take("|")? {
                    accepted.push(p.ty()?);
                }
                params.push(accepted);
                if !p.is(")") {
                    p.expect(",")?;
                }
            }
            p.expect("-")?;
            p.expect(">")?;
            Some(params)
        } else {
            None
        };
        let result = p.ty()?;
        if p.t.kind != Kind::End {
            return fail(p.t.at, "text after the type");
        }
        Ok((params, result))
    }
    // `@allow(unwrap-panic, unused-binding)`: the warnings named are silenced in the
    // function, the statement or the contract that follows. A name that is not a warning is
    // refused.
    // `@name("Megapont-Ape-Club")`: the Clarity name the declaration or the parameter that
    // follows publishes, instead of the conversion of its Lucid name.
    fn attribute(&mut self, into: &mut Attributes) -> Result<()> {
        let start = self.t.at;
        self.expect("@")?;
        if self.is("name") {
            self.bump()?;
            self.expect("(")?;
            let at = self.t.at;
            if self.t.kind != Kind::String || !self.t.text.starts_with('"') {
                return fail(
                    at,
                    "expected a Clarity name between double quotes: @name(\"published-name\")",
                );
            }
            let token = self.bump()?;
            let text: String = serde_json::from_str(&token.text).map_err(|e| Error {
                end: None,
                at,
                message: format!("invalid name: {e}"),
                ..Error::default()
            })?;
            let legal = text.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                && text
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_!?+<>=/*".contains(&c));
            if !legal {
                return fail(
                    at,
                    format!(
                        "@name(\"{text}\"): {} is not a Clarity name. A name starts with a \
                         letter and contains only letters, digits and - _ ! ? + < > = / *",
                        names::code(&text)
                    ),
                );
            }
            if text.len() > 128 {
                return fail(
                    at,
                    format!(
                        "@name(\"…\"): a Clarity name has at most 128 bytes, this one has {}",
                        text.len()
                    ),
                );
            }
            if names::uint_literal(&text) {
                return fail(
                    at,
                    format!(
                        "@name(\"{text}\"): Clarity reads `{text}` as a uint literal, `u` and a \
                         digit: no Clarity name starts so"
                    ),
                );
            }
            self.expect(")")?;
            if into.name.is_some() {
                return fail(start, "duplicate `@name(\"…\")`: only one published name");
            }
            into.name = Some((start, at, text));
            return Ok(());
        }
        if !self.is("allow") {
            return fail(
                self.t.at,
                format!(
                    "unknown attribute `@{}`: only `@allow(…)` and `@name(\"…\")` exist",
                    self.t.text
                ),
            );
        }
        self.bump()?;
        self.expect("(")?;
        loop {
            let at = self.t.at;
            if self.t.kind != Kind::Word {
                return fail(at, "expected a warning name in `@allow(…)`");
            }
            let mut name = self.bump()?.text;
            // A lint of Clarinet relayed by Lucid: `clarinet:unused_const`.
            if name == "clarinet" && self.is(":") && self.t.at == self.end {
                self.bump()?;
                if self.t.kind != Kind::Word || self.t.at != self.end {
                    return fail(at, "invalid Clarinet lint name in `@allow(…)`");
                }
                name.push(':');
                name.push_str(&self.bump()?.text);
            }
            // A warning name is written with hyphens, which the lexer reads as symbols.
            while self.is("-") && self.t.at == self.end {
                self.bump()?;
                if self.t.kind != Kind::Word || self.t.at != self.end {
                    return fail(at, "invalid warning name in `@allow(…)`");
                }
                name.push('-');
                name.push_str(&self.bump()?.text);
            }
            crate::lint::known(&name, "`@allow(…)`", false).map_err(|message| Error {
                at,
                end: Some(self.end),
                message,
                ..Error::default()
            })?;
            into.allow.push(Allow {
                name,
                at: Some((at, self.end)),
            });
            // A trailing comma is allowed (v0.13).
            if !self.take(",")? || self.is(")") {
                break;
            }
        }
        self.expect(")")
    }
    // A lint of Clarinet is found in the Clarity produced. Before an import, no `@allow` of one
    // applies. Before a statement (since v0.13), only the lints that Lucid places at an
    // expression: a lint on a declaration (`unused_const`…) is silenced before that declaration
    // or before `contract`.
    fn relayed_on_declaration(allow: &[Allow], place: &str) -> Result<()> {
        let statement = place == "a statement";
        let misplaced = allow.iter().find(|a| {
            a.name
                .strip_prefix("clarinet:")
                .is_some_and(|lint| !statement || crate::lint::ON_DECLARATIONS.contains(&lint))
        });
        match misplaced {
            Some(a) if statement => fail_span(
                a.at.map_or(0, |(at, _)| at),
                a.at.map_or(0, |(_, end)| end),
                format!(
                    "`@allow({})` is written before the declaration that the lint names, or \
                     before `contract`, not before a statement: Lucid reports this lint of \
                     Clarinet at the declaration it names",
                    a.name
                ),
            ),
            Some(a) => fail_span(
                a.at.map_or(0, |(at, _)| at),
                a.at.map_or(0, |(_, end)| end),
                format!(
                    "`@allow({})` is written before a declaration of the contract, a statement \
                     or `contract`, not before {place}: Lucid reports a lint of Clarinet in the \
                     code of the contract",
                    a.name
                ),
            ),
            None => Ok(()),
        }
    }
    // Attaches `@name("…")` to the name it publishes. A published name that the Lucid name
    // already gives would only repeat it; a root or a function of the standard library is no
    // Lucid name at all, which the lowering says with the `@name` to write.
    fn rename(n: &mut Name, (_, at, text): (At, At, String)) -> Result<()> {
        if names::publish(&n.text) == text && !names::reserved(&n.text) {
            return fail(
                at,
                format!(
                    "@name(\"{text}\") is redundant: `{}` already publishes `{text}`",
                    n.text
                ),
            );
        }
        n.published = Some((at, text));
        Ok(())
    }
    // A name being declared: written without backticks (a field excepted, whose name has no
    // Lucid spelling), in the form of its class (names.rs).
    fn declared(&mut self, place: Place) -> Result<Name> {
        let at = self.t.at;
        if self.t.kind == Kind::Quoted && place != Place::Field {
            return fail(at, Self::backticked(place, &self.t.text));
        }
        let word = self.t.kind == Kind::Word && RESERVED.contains(&self.t.text.as_str());
        if word && place != Place::Label {
            // `principal`, `map`, `list`… are words of the language, not names.
            let text = &self.t.text;
            let lucid = match place {
                Place::Type(_) => format!("{text}Type"),
                _ => format!("{text}_value"),
            };
            return fail(
                at,
                if place.publishable() {
                    format!(
                        "`{text}` is a Lucid keyword, not a name. To publish `{text}`, write \
                         @name(\"{text}\") before {}, which takes a Lucid name: for example \
                         `@name(\"{text}\") {lucid}`",
                        if matches!(place, Place::Parameter(_)) {
                            "the parameter"
                        } else {
                            "the declaration"
                        }
                    )
                } else {
                    format!(
                        "`{text}` is a Lucid keyword, not a name: rename the {}, for example \
                         `{lucid}`",
                        place.what()
                    )
                },
            );
        }
        let name = match place {
            // A label is metadata and may be a word of the language (`contract Token`).
            Place::Label if self.t.kind == Kind::Word => {
                let token = self.bump()?;
                Name::new(token.at, token.text, false)
            }
            _ => {
                let n = self.bare_name()?;
                Self::quoted(&n, names::spelled)?;
                n
            }
        };
        let text = name.text.as_str();
        let problem = match place {
            _ if name.exact => None,
            Place::Constant => names::constant_problem(text),
            Place::Type(what) => names::type_problem(text, what),
            Place::Label => names::label_problem(text),
            _ => Self::other(place, &name),
        };
        // A field has no `@name`: what it publishes is known here (step 17i). The other names are
        // checked where `@name` may replace them (lower.rs, `legal`).
        let problem = problem.or_else(|| {
            let key = name.key();
            (place == Place::Field && names::uint_literal(&key)).then(|| {
                let subject = if key == name.text {
                    format!("{} is", names::code(&name.to_string()))
                } else {
                    format!("`{name}` becomes `{key}`, which is")
                };
                let instead = if name.exact {
                    String::new()
                } else {
                    format!(", for example `{}`", names::not_uint_literal(text))
                };
                format!(
                    "{subject} read by Clarity as a uint literal, `u` and a digit: the deployment \
                     would fail; rename the field{instead}"
                )
            })
        });
        match problem {
            Some(message) => fail(at, message),
            None => Ok(name),
        }
    }
    // Why a name of the other class is not right where it stands.
    fn other(place: Place, n: &Name) -> Option<String> {
        let text = n.text.as_str();
        let bare = text.trim_start_matches('_');
        if n.placeholder() {
            return (place != Place::Binding).then(|| {
                "`_` names nothing. `_` alone ignores a value in a let, a match or an if let; \
                 elsewhere, a name is expected"
                    .to_owned()
            });
        }
        if n.ignored() {
            match place {
                // A parameter of a public or readonly function too (v0.14): `_memo` publishes
                // `memo_`, as on a private one.
                Place::Binding | Place::Parameter("private" | "public" | "readonly") => {}
                Place::Field => {
                    return Some(format!(
                        "`{text}`: the prefix `_` marks a binding ignored on purpose, not a \
                         field; write `{bare}`"
                    ))
                }
                _ => {
                    return Some(format!(
                        "`{text}`: the prefix `_` marks a binding ignored on purpose (let, match \
                         or if let binder, parameter of a function); rename the {} `{bare}`",
                        place.what()
                    ))
                }
            }
        }
        // A field in capitals is published as written, as a constant is (step 17h): `{ MASK: … }`.
        if place == Place::Field && names::is_constant(text) {
            return None;
        }
        let problem = names::other_problem(text, place.publishable())?;
        // A field publishes a name with capitals when written between backticks (v0.17), as
        // `@name` publishes one for a declaration.
        let capital = text.bytes().any(|c| c.is_ascii_uppercase());
        Some(
            if place == Place::Field && capital && names::valid_name(text) {
                format!(
                    "{problem}; to publish the field as `{text}`, write it between backticks: \
                 `` `{text}` ``"
                )
            } else {
                problem
            },
        )
    }
    fn backticked(place: Place, text: &str) -> String {
        let lucid = match place {
            Place::Constant => names::constant_spelling(text),
            Place::Type(_) => text.to_owned(),
            Place::Label => names::type_spelling(text),
            _ => names::suggest(text),
        };
        let named = place.publishable() || matches!(place, Place::Trait | Place::Method);
        if named && names::spelled(text).is_some_and(|spelled| spelled == lucid) {
            return format!(
                "`` `{text}` ``: a declared name is written without backticks; write `{lucid}`, \
                 which publishes `{text}`"
            );
        }
        match place {
            _ if place.publishable() => format!(
                "`` `{text}` ``: a declared name is written without backticks. To publish \
                 `{text}`, write @name(\"{text}\") before {}, which takes a Lucid name: for \
                 example `@name(\"{text}\") {lucid}`",
                if matches!(place, Place::Parameter(_)) {
                    "the parameter"
                } else {
                    "the declaration"
                }
            ),
            Place::Label => format!(
                "`` `{text}` ``: the contract is named without backticks, for example \
                 `{lucid}`. Its deployment name comes from lucid.json, or from --contract-name"
            ),
            _ => format!(
                "`` `{text}` ``: the {} is named without backticks, for example `{lucid}`",
                place.what()
            ),
        }
    }
    fn spelled_between_backticks(text: &str, spelled: &str) -> String {
        format!(
            "`` `{text}` ``: backticks designate a name without a Lucid spelling; write \
             `{spelled}`"
        )
    }
    fn bump(&mut self) -> Result<Token> {
        // The lexer stands just after the current token.
        self.end = self.lex.pos;
        let next = self.next_token()?;
        Ok(std::mem::replace(&mut self.t, next))
    }
    fn is(&self, s: &str) -> bool {
        matches!(self.t.kind, Kind::Word | Kind::Symbol) && self.t.text == s
    }
    fn take(&mut self, s: &str) -> Result<bool> {
        if self.is(s) {
            self.bump()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if self.take(s)? {
            Ok(())
        } else {
            fail(
                self.t.at,
                format!("expected `{s}`, found `{}`", self.t.text),
            )
        }
    }
    fn name(&mut self) -> Result<Name> {
        let n = self.bare_name()?;
        Self::quoted(&n, names::spelled)?;
        Ok(n)
    }
    // A name, its backticks not yet checked (`quoted`).
    fn bare_name(&mut self) -> Result<Name> {
        if self.t.kind == Kind::Quoted
            || (self.t.kind == Kind::Word && !RESERVED.contains(&self.t.text.as_str()))
        {
            let token = self.bump()?;
            let exact = token.kind == Kind::Quoted;
            Ok(Name::new(token.at, token.text, exact))
        } else {
            fail(self.t.at, "expected an identifier")
        }
    }
    // Backticks hold a name without a Lucid spelling. `spelling`: how the name is spelled where
    // it stands, `names::spelled`, or `names::designated` for a name of another contract (a
    // contract, a trait, a function called; v0.17, step 17h), which keeps its capitals.
    fn quoted(n: &Name, spelling: fn(&str) -> Option<String>) -> Result<()> {
        if !n.exact {
            return Ok(());
        }
        match spelling(&n.text) {
            Some(spelled) => fail(n.at, Self::spelled_between_backticks(&n.text, &spelled)),
            None => Ok(()),
        }
    }
    // A plain name read in the source: a value, a function, a trait. No name of the third class
    // has a capital (names.rs); the declaration it designates says the rest.
    fn reference(&mut self) -> Result<Name> {
        let n = self.name()?;
        match names::reference_problem(&n.text).filter(|_| !n.exact) {
            Some(problem) => fail_on(&n, problem),
            None => Ok(n),
        }
    }
    // Name of a contract or of a trait in a path. Hyphens are read as in Clarity, so
    // that `.clarity-coin` needs no backticks.
    fn segment(&mut self) -> Result<Name> {
        let at = self.t.at;
        if self.t.kind == Kind::Quoted {
            let n = self.bare_name()?;
            Self::quoted(&n, names::designated)?;
            return Ok(n);
        }
        if self.t.kind != Kind::Word || !self.t.text.as_bytes()[0].is_ascii_alphabetic() {
            return fail(at, "expected a contract or trait name");
        }
        let text = self.lex.segment(at).to_owned();
        self.end = self.lex.pos;
        self.t = self.next_token()?;
        if text.ends_with('-') {
            return fail(at, format!("invalid contract or trait name `{text}`"));
        }
        Ok(Name::new(at, text, false))
    }
    fn contract_path(&mut self) -> Result<Option<ContractRef>> {
        let address = if self.t.kind == Kind::Principal {
            let next = self.lex.clone().next()?;
            if next.kind != Kind::Symbol || next.text != "." {
                return Ok(None);
            }
            Some(self.bump()?.text)
        } else if self.is(".") {
            None
        } else {
            return Ok(None);
        };
        self.expect(".")?;
        let name = self.segment()?;
        Ok(Some(ContractRef { address, name }))
    }
    // Two spellings of one scope that yield the same Clarity name.
    // Two names of one scope (fields of a tuple, parameters of a function) that publish the
    // same Clarity name, or whose Lucid spellings give the same one: both names of a
    // parameter renamed by `@name` are checked.
    fn distinct(seen: &mut BTreeMap<String, Name>, n: &Name) -> Result<()> {
        let mut keys = vec![n.clarity()];
        if n.key() != keys[0] {
            keys.push(n.key());
        }
        for key in keys {
            if let Some(first) = seen.get(&key) {
                return fail_on(
                    &n,
                    if first.text == n.text {
                        format!(
                            "duplicate field or parameter {}",
                            names::code(&n.to_string())
                        )
                    } else {
                        format!(
                            "duplicate field or parameter: {} and {} give the same Clarity name \
                             `{key}`; rename one of them",
                            names::code(&first.to_string()),
                            names::code(&n.to_string())
                        )
                    },
                );
            }
            seen.insert(key, n.clone());
        }
        Ok(())
    }
    fn native(&mut self) -> Result<Vec<Sexp>> {
        if !self.is("{") {
            return fail(self.t.at, "expected a native block between braces");
        }
        let out = self.lex.native_forms(self.t.at)?;
        self.end = self.lex.pos;
        self.t = self.next_token()?;
        Ok(out)
    }
    fn decl(&mut self) -> Result<Decl> {
        use DeclKind::*;
        let at = self.t.at;
        if self.t.kind != Kind::Word {
            return fail(at, "expected a declaration");
        }
        let tag = self.bump()?.text;
        // The doc comments of the fields of a struct, of the methods of a trait.
        let mut members = vec![];
        let kind = match tag.as_str() {
            "clarity" => Native(self.native()?),
            // `init { … }` (v0.18): a keyword only here, before `{`; a name everywhere else.
            "init" => {
                if self.is("(") {
                    return fail(
                        self.t.at,
                        "Clarity gives the deployment no arguments: `init { … }` takes none",
                    );
                }
                if !self.is("{") {
                    return fail(
                        self.t.at,
                        "expected `{`: `init { … }` holds the code run at deployment",
                    );
                }
                if let Some(first) = self.init {
                    let line = self.lex.src[..first].matches('\n').count() + 1;
                    return fail_span(
                        at,
                        at + tag.len(),
                        format!(
                            "a contract has one `init` block, at line {line}: write these \
                             statements in it"
                        ),
                    );
                }
                self.init = Some(at);
                self.in_init = true;
                let body = self.block_body(Mode::Any);
                self.in_init = false;
                Init(body?)
            }
            // A property and an invariant (v0.20), in a test file only.
            "property" | "invariant" if !self.testing => {
                return fail_span(
                    at,
                    at + tag.len(),
                    format!(
                        "`{tag}` is declared in a test file, `test Contract {{ … }}`, which \
                         `\"tests\"` attaches to its contract in lucid.json"
                    ),
                );
            }
            "property" => {
                let n = self.declared(Place::Definition)?;
                let p = self.params("private")?;
                if self.is(":") {
                    return fail(
                        self.t.at,
                        "a property has no result type: it passes when its block ends; \
                         `assert(c);` fails it, and `assume(c);` discards the case",
                    );
                }
                self.in_property = true;
                let body = self.block_body(Mode::Any);
                self.in_property = false;
                let body = body?;
                if body.end == End::Value {
                    return fail_on(
                        &*body.tail,
                        "a property has no value: end this statement with `;`",
                    );
                }
                Property(n, p, body)
            }
            "invariant" => {
                let n = self.declared(Place::Definition)?;
                if self.is("(") {
                    return fail(
                        self.t.at,
                        "an invariant takes no parameters: `invariant name { condition }` reads \
                         the state of the contract",
                    );
                }
                if self.is(":") {
                    return fail(
                        self.t.at,
                        "an invariant is a `bool`, written without its type: `invariant name { \
                         condition }`",
                    );
                }
                Invariant(n, self.block()?)
            }
            "trait" => {
                let n = self.declared(Place::Trait)?;
                self.expect("{")?;
                let mut fns = vec![];
                while !self.take("}")? {
                    let from = self.t.gap;
                    members.push(self.take_doc(from));
                    self.expect("fn")?;
                    let f = self.declared(Place::Method)?;
                    let p = self.params("method")?;
                    self.expect(":")?;
                    let ret = self.ty()?;
                    self.expect(";")?;
                    fns.push((f, p, ret))
                }
                Trait(n, fns)
            }
            // `fn name(…): T { … }` (v0.23, step 23h): a function of a file without `contract`,
            // copied into each contract that imports it as a private function.
            "fn" if self.library => {
                let name = self.declared(Place::Definition)?;
                let p = self.params("private")?;
                self.expect(":")?;
                let t = self.ty()?;
                self.results.push((name.at, self.t.gap));
                Fn(tag, name, p, t, self.block()?)
            }
            "fn" => {
                return fail(
                    at,
                    "a function of a contract is written with its visibility: `public fn`, \
                     `readonly fn` or `private fn`; `fn` alone declares a function of a file \
                     without `contract`",
                )
            }
            "public" | "readonly" | "private" => {
                self.expect("fn")?;
                let name = self.declared(Place::Definition)?;
                let p = self.params(match tag.as_str() {
                    "public" => "public",
                    "readonly" => "readonly",
                    _ => "private",
                })?;
                self.expect(":")?;
                let t = self.ty()?;
                self.results.push((name.at, self.t.gap));
                Fn(tag, name, p, t, self.block()?)
            }
            "struct" => {
                let n = self.declared(Place::Type("struct"))?.text;
                self.expect("{")?;
                Struct(
                    n,
                    self.fields("}", Place::Field, Some(&mut members))?.into(),
                )
            }
            // `type Memo = Buff<34>?;`: a synonym, expanded wherever the name stands for a type.
            "type" => {
                let n = self.declared(Place::Type("type alias"))?;
                if self.is("{") {
                    return fail(
                        self.t.at,
                        format!(
                            "a type alias names an existing type, `type {n} = Buff<34>?;`; for a \
                             tuple with named fields, write `struct {n} {{ … }}` or \
                             `type {n} = {{ … }};`"
                        ),
                    );
                }
                self.expect("=")?;
                let t = self.ty()?;
                self.expect(";")?;
                Alias(n, t)
            }
            "const" => {
                let n = self.declared(Place::Constant)?;
                let ty = self.annotation()?;
                self.expect("=")?;
                let e = self.expr(0)?;
                self.expect(";")?;
                Const(n, ty, e)
            }
            "state" => {
                let n = self.declared(Place::Definition)?;
                self.expect(":")?;
                let ty = self.ty()?;
                self.expect("=")?;
                let e = self.expr(0)?;
                self.expect(";")?;
                State(n, ty, e)
            }
            "map" => {
                let n = self.declared(Place::Definition)?;
                self.expect(":")?;
                self.expect("Map")?;
                self.expect("<")?;
                let k = self.ty()?;
                self.expect(",")?;
                let v = self.ty()?;
                self.close_type()?;
                self.expect(";")?;
                Map(n, k, v)
            }
            // `token gold: Fungible<1_000_000>;`, `token badge: NonFungible<uint>;` (v0.23): a
            // keyword only at the start of a declaration; a name everywhere else.
            "token" => {
                let n = self.declared(Place::Definition)?;
                self.expect(":")?;
                let kind = self.t.text.clone();
                match kind.as_str() {
                    "Fungible" if self.t.kind == Kind::Word => {
                        self.bump()?;
                        let cap = self.supply_cap()?;
                        self.expect(";")?;
                        Ft(n, cap)
                    }
                    "NonFungible" if self.t.kind == Kind::Word => {
                        self.bump()?;
                        if !self.is("<") {
                            return fail(self.t.at, NFT_ID);
                        }
                        self.expect("<")?;
                        let t = self.ty()?;
                        if self.is(",") {
                            return fail(self.t.at, NO_NFT_SUPPLY);
                        }
                        self.close_type()?;
                        self.expect(";")?;
                        Nft(n, t)
                    }
                    _ => return fail(self.t.at, TOKEN_KIND),
                }
            }
            // The declaration of a token before v0.23, refused with the one to write.
            "fungible" | "nonfungible" if self.t.kind == Kind::Word => {
                return fail_span(at, at + tag.len(), self.former_token(&tag)?);
            }
            _ => return fail(at, format!("unknown declaration `{tag}`")),
        };
        let mut decl = Decl::new(at, kind, Origin::Source);
        decl.members = members;
        Ok(decl)
    }
    // The supply cap of a fungible token, after `Fungible`: `Fungible<1_000_000>`,
    // `Fungible<MAX_SUPPLY>`, or nothing. As everywhere in Lucid, a number between chevrons is a
    // maximum: the supply starts at 0, and a mint beyond the cap aborts the transaction
    // (`SupplyOverflow`). The cap is a decimal number without suffix or the name of a constant,
    // which the type checker checks; `= cap`, as an initial supply, is refused.
    fn supply_cap(&mut self) -> Result<Option<Expr>> {
        if self.is("=") {
            let at = self.t.at;
            self.bump()?;
            let cap = self.expr(0)?;
            return fail(
                at,
                format!(
                    "the supply cap is not an initial supply: the supply starts at 0 and a mint \
                     beyond it aborts the transaction; write `Fungible<{}>`",
                    self.text(&cap)
                ),
            );
        }
        if !self.take("<")? {
            return Ok(None);
        }
        let at = self.t.at;
        let cap = match self.t.kind {
            Kind::Number => {
                let token = self.bump()?;
                let Ok(digits) = decimal(&token.text, at) else {
                    return fail_span(at, self.end, SUPPLY_CAP);
                };
                if digits.parse::<u128>().is_err() {
                    return fail_span(at, self.end, "supply cap out of range");
                }
                Expr {
                    at,
                    end: self.end,
                    kind: ExprKind::Literal(digits),
                }
            }
            // A type: `Fungible<uint>`, `Fungible<Entry>`.
            Kind::Word
                if matches!(self.t.text.as_str(), "int" | "uint" | "bool" | "principal")
                    || (self.t.text.starts_with(char::is_uppercase)
                        && !names::is_constant(&self.t.text)) =>
            {
                return fail(
                    at,
                    "a fungible token has no identifier type: `NonFungible<…>` declares a \
                     non-fungible token, and `Fungible<…>` takes a supply cap",
                );
            }
            Kind::Word | Kind::Quoted => {
                let n = self.reference()?;
                Expr {
                    at,
                    end: self.end,
                    kind: ExprKind::Name(n),
                }
            }
            _ => return fail(at, SUPPLY_CAP),
        };
        if !matches!(self.t.text.as_str(), ">" | ">=" | ">>" | ">>=") || self.t.kind != Kind::Symbol
        {
            return fail(at, SUPPLY_CAP);
        }
        self.close_type()?;
        Ok(Some(cap))
    }
    // The message that refuses a token declared as before v0.23, `fungible gold: Token(max_supply:
    // 1_000_000);` or `nonfungible badge: Token<uint>;`, with the declaration to write when the
    // rest reads so, up to its `;`.
    fn former_token(&mut self, tag: &str) -> Result<String> {
        Ok(match self.former_rewrite(tag == "fungible") {
            Ok(Some(rewrite)) => {
                format!("a token is declared with `token`, its kind as its type: write `{rewrite}`")
            }
            _ => {
                format!("a token is declared with `token`, its kind as its type: {TOKEN_EXAMPLES}")
            }
        })
    }
    fn former_rewrite(&mut self, fungible: bool) -> Result<Option<String>> {
        if !matches!(self.t.kind, Kind::Word | Kind::Quoted) {
            return Ok(None);
        }
        let name = self.lex.src[self.t.at..self.lex.pos].to_owned();
        self.bump()?;
        if !self.take(":")? || !self.take("Token")? {
            return Ok(None);
        }
        let kind = if fungible {
            if !self.take("(")? {
                "Fungible".to_owned()
            } else {
                if !self.take("max_supply")? || !self.take(":")? {
                    return Ok(None);
                }
                let cap = self.expr(0)?;
                self.take(",")?;
                if !self.is(")") {
                    return Ok(None);
                }
                self.bump()?;
                let cap = self.text(&cap);
                let digits = cap.strip_suffix('u').filter(|d| decimal(d, 0).is_ok());
                format!("Fungible<{}>", digits.unwrap_or(&cap))
            }
        } else {
            if !self.is("<") {
                return Ok(None);
            }
            let from = self.t.at;
            self.bump()?;
            self.ty()?;
            self.close_type()?;
            format!("NonFungible{}", &self.lex.src[from..self.end])
        };
        Ok(self.is(";").then(|| format!("token {name}: {kind}")))
    }
    fn annotation(&mut self) -> Result<Option<Type>> {
        if self.take(":")? {
            Ok(Some(self.ty()?))
        } else {
            Ok(None)
        }
    }
    // `visibility`: of the function (`public`, `readonly`, `private`), or `method` for the
    // method of a trait.
    fn params(&mut self, visibility: &'static str) -> Result<Params> {
        self.expect("(")?;
        if self.take(")")? {
            Ok(vec![])
        } else {
            self.fields(")", Place::Parameter(visibility), None)
        }
    }
    // The fields of a struct or a tuple type, or the parameters of a function or of a method,
    // up to `end`, a trailing comma allowed (since v0.13 for parameters). `docs`: where the doc
    // comments of the fields of a struct go; the fields of a tuple type and the parameters take
    // none.
    fn fields(
        &mut self,
        end: &str,
        place: Place,
        mut docs: Option<&mut Vec<Option<Doc>>>,
    ) -> Result<Params> {
        let mut out = vec![];
        let mut seen = BTreeMap::new();
        loop {
            let from = self.t.gap;
            let mut attributes = Attributes::default();
            while self.is("@") {
                self.attribute(&mut attributes)?;
            }
            if let Some((at, ..)) = attributes.name.as_ref().filter(|_| !place.publishable()) {
                return fail(
                    *at,
                    if place == Place::Field {
                        "`@name(\"…\")` is not yet written on a field: write the Clarity name \
                         of the field between backticks, for example `` `Raw_Field`: uint ``"
                    } else {
                        NAME_PLACE
                    },
                );
            }
            if !attributes.allow.is_empty() {
                return fail(self.t.at, ALLOW_PLACE);
            }
            match docs.as_deref_mut() {
                Some(docs) => docs.push(self.take_doc(from)),
                None if place == Place::Field => self.refuse_doc(from, StrayKind::TupleField),
                None => self.refuse_doc(from, StrayKind::Parameter),
            }
            let mut n = self.declared(place)?;
            if let Some(name) = attributes.name {
                Self::rename(&mut n, name)?;
            }
            Self::distinct(&mut seen, &n)?;
            self.expect(":")?;
            out.push((n, self.ty()?));
            if self.take(end)? {
                break;
            }
            self.expect(",")?;
            if self.take(end)? {
                break;
            }
        }
        Ok(out)
    }
    // The comma that ends a list of a fixed number of items, `require(c, e,)`: taken only when
    // `close` follows, so that an extra item is still reported at its comma.
    fn trailing_comma(&mut self, close: &str) -> Result<()> {
        if self.is(",") && self.lex.clone().next()?.text == close {
            self.bump()?;
        }
        Ok(())
    }
    // The `>` that closes the arguments of a type. A `>=` that follows the type is its `>`
    // then `=` (`Buff<2>= 0x0102`); since v0.14, `>>` is two closings and `>>=` a closing then
    // `>=` (`Result<uint, Result<uint, uint>>= r`).
    fn close_type(&mut self) -> Result<()> {
        let rest = match self.t.text.as_str() {
            ">=" => "=",
            ">>" => ">",
            ">>=" => ">=",
            _ => return self.expect(">"),
        };
        if self.t.kind != Kind::Symbol {
            return self.expect(">");
        }
        self.t.text = rest.into();
        self.t.at += 1;
        Ok(())
    }
    fn bound(&mut self) -> Result<Type> {
        let at = self.t.at;
        if self.t.kind != Kind::Number {
            return fail(at, "expected a decimal bound");
        }
        let n = decimal(&self.bump()?.text, at)?;
        n.parse::<u32>().map_err(|_| Error {
            end: None,
            at,
            message: "bound out of range".into(),
            ..Error::default()
        })?;
        Ok(Type::Bound(n))
    }
    fn ty(&mut self) -> Result<Type> {
        self.depth += 1;
        if self.depth > 160 {
            return fail(self.t.at, "types nested too deeply");
        }
        let mut t = if self.take("{")? {
            Type::Tuple(self.fields("}", Place::Field, None)?.into())
        } else {
            if !matches!(self.t.kind, Kind::Word | Kind::Quoted) {
                return fail(self.t.at, "expected a type");
            }
            let token = self.bump()?;
            let n = token.text;
            if token.kind == Kind::Quoted {
                self.types.push(Name::new(token.at, n.clone(), true));
                Type::Alias(n)
            } else {
                match n.as_str() {
                    "Buff" | "Ascii" | "Utf8" => {
                        self.expect("<")?;
                        let b = self.bound()?;
                        self.close_type()?;
                        Type::Form(n, vec![b])
                    }
                    "Trait" => {
                        self.expect("<")?;
                        let a = self.reference()?;
                        self.types.push(a.clone());
                        self.close_type()?;
                        Type::Trait(a)
                    }
                    "Result" | "List" => {
                        self.expect("<")?;
                        let a = self.ty()?;
                        self.expect(",")?;
                        let b = if n == "List" {
                            self.bound()?
                        } else {
                            self.ty()?
                        };
                        self.close_type()?;
                        Type::Form(n, vec![a, b])
                    }
                    _ => {
                        self.types.push(Name::new(token.at, n.clone(), false));
                        Type::Named(n)
                    }
                }
            }
        };
        let mut nested = 0;
        while self.is("?") || self.is("??") {
            let times = self.bump()?.text.len();
            nested += times;
            if nested > 128 {
                return fail(self.t.at, "too many nested optional types");
            }
            for _ in 0..times {
                t = Type::Form("optional".into(), vec![t])
            }
        }
        self.depth -= 1;
        Ok(t)
    }
    fn trait_path(&mut self) -> Result<TraitPath> {
        let at = self.t.at;
        let Some(contract) = self.contract_path()? else {
            return fail(at, "expected a trait path");
        };
        self.expect("::")?;
        let name = self.segment()?;
        Ok(TraitPath { contract, name })
    }
    fn block(&mut self) -> Result<Block> {
        self.block_body(Mode::Value)
    }
    // A `true` the parser adds where an instruction block ends: its value is never read.
    fn open_tail(at: At) -> Box<Expr> {
        Box::new(Expr {
            at,
            end: at,
            kind: ExprKind::Literal("true".into()),
        })
    }
    fn block_body(&mut self, mode: Mode) -> Result<Block> {
        if self.is("{") && self.tuple_ahead()? {
            return fail(self.lex.clone().next()?.at, self.tuple_for_block()?);
        }
        self.expect("{")?;
        let mut stmts = vec![];
        let mut allow = vec![];
        let mut returns = None;
        let (tail, end) = loop {
            // `@allow(…)` before a statement: the warnings named are silenced in it.
            let mut attributes = Attributes::default();
            while self.is("@") {
                self.attribute(&mut attributes)?;
            }
            if let Some((at, ..)) = attributes.name {
                return fail(
                    at,
                    "`@name(\"…\")` is written before a published declaration (fn, state, \
                     map, token, const) or before a parameter, not before a statement",
                );
            }
            let at = self.t.at;
            Self::relayed_on_declaration(&attributes.allow, "a statement")?;
            if let (Some(first), true) = (attributes.allow.first(), self.library) {
                let at = first.at.map_or(at, |(at, _)| at);
                return fail(at, LIBRARY_ALLOW);
            }
            if !attributes.allow.is_empty() {
                if self.is("}") {
                    return fail(
                        at,
                        "expected a statement after `@allow(…)`: it is written before a \
                         statement, a function or `contract`",
                    );
                }
                allow.push((stmts.len(), attributes.allow));
            }
            if self.is("}") {
                if mode == Mode::Value {
                    return fail(at, Self::no_final_value(stmts.last()));
                }
                self.bump()?;
                break (Self::open_tail(at), End::Open);
            }
            if self.in_init && self.is("return") {
                return fail_span(at, at + "return".len(), RETURN_IN_INIT);
            }
            if let Some(check) = self.check()? {
                stmts.push(check);
                self.expect(";")?;
                continue;
            }
            if self.in_property && (self.is("return") || self.is("require")) {
                return fail_span(at, at + self.t.text.len(), EXIT_IN_PROPERTY);
            }
            if self.take("return")? {
                if self.is(";") || self.is("}") {
                    return fail(
                        self.t.at,
                        "return expects a value: `return e;`. A function always returns a \
                         value, for example ok(true) or true",
                    );
                }
                let e = self.expr(0)?;
                self.expect(";")?;
                if !self.is("}") {
                    return fail(
                        self.t.at,
                        "unreachable statement: return ends the block, expected `}`",
                    );
                }
                self.bump()?;
                returns = Some(at);
                break (Box::new(e), End::Return);
            }
            if self.take("let")? {
                if self.is("{") {
                    return self.destructuring(at);
                }
                if self.is("mut") && matches!(self.lex.clone().next()?.kind, Kind::Word) {
                    return fail(
                        self.t.at,
                        "`let mut`: a binding is immutable, Clarity has no mutable local \
                         variable. Bind each new value under another name; for a value that \
                         changes between two calls, a `state` variable",
                    );
                }
                let n = self.declared(Place::Binding)?;
                let t = self.annotation()?;
                self.expect("=")?;
                let e = self.expr(0)?;
                self.expect(";")?;
                stmts.push(Stmt::Let(at, n, t, e));
                continue;
            }
            if self.take("require")? {
                stmts.push(self.require(at)?);
                self.expect(";")?;
                continue;
            }
            if self.t.kind == Kind::Word && matches!(self.t.text.as_str(), "for" | "while") {
                let next = self.lex.clone().next()?;
                if matches!(next.kind, Kind::Word | Kind::Quoted) || next.text == "(" {
                    return fail(at, NO_LOOP);
                }
            }
            let e = if self.is("if") || self.is("match") {
                match self.conditional(true)? {
                    Conditional::Statement(cond) => {
                        self.take(";")?;
                        let diverges = Self::diverges(&cond);
                        stmts.push(Stmt::If(cond));
                        if !diverges {
                            continue;
                        }
                        // Every branch returns: nothing after the statement can run (R6).
                        if !self.is("}") {
                            return fail(self.t.at, UNREACHABLE);
                        }
                        let close = self.t.at;
                        self.bump()?;
                        break (Self::open_tail(close), End::Return);
                    }
                    Conditional::Value(kind) => {
                        let end = self.end;
                        let e = self.postfix(Expr { at, end, kind })?;
                        self.infix(e, 0, at)?
                    }
                }
            } else {
                self.expr(0)?
            };
            if let Some(op) = self.assignment()? {
                // The lowering tells the places that can be assigned from the others.
                let v = self.expr(0)?;
                self.expect(";")?;
                stmts.push(Stmt::Store(at, e, op, v));
            } else if self.take(";")? {
                stmts.push(Stmt::Eval(e))
            } else if matches!(e.kind, ExprKind::Assets(_)) && !self.is("}") {
                return fail(
                    self.t.at,
                    "the result of this block is a Result<T, uint>: handle it with `?`, \
                     `?? return e`, `match` or `let _ = …;`",
                );
            } else {
                if !self.is("}") {
                    let what = match &e.kind {
                        ExprKind::Match(_, _, None) => Some("this match"),
                        ExprKind::Match(_, _, Some(_)) => Some("this if let"),
                        ExprKind::Branch(..) => Some("this if"),
                        _ => None,
                    };
                    if let Some(what) = what {
                        return fail(
                            self.t.at,
                            format!(
                                "expected `;` after {what} used as a statement: its branches \
                                 end with values, which the statement ignores. Write `;` after \
                                 `}}`, or branches of statements `{{ …; }}`"
                            ),
                        );
                    }
                }
                self.expect("}")?;
                break (Box::new(e), End::Value);
            }
        };
        Ok(Block {
            stmts,
            tail,
            returns,
            end,
            allow,
            bare: false,
        })
    }
    // Whether the brace that is the current token opens a tuple (lexer.rs, `opens_tuple`).
    fn tuple_ahead(&self) -> Result<bool> {
        self.lex.opens_tuple()
    }
    // A tuple where a block is required (the body of a function, a branch of `if` or `else`, an
    // asset block): what to write.
    fn tuple_for_block(&self) -> Result<String> {
        let mut ahead = self.lex.clone();
        let first = ahead.next()?;
        Ok(if first.text == "..." {
            let next = ahead.next()?;
            let base = match next.kind {
                Kind::Word => next.text,
                Kind::Quoted => format!("`{}`", next.text),
                _ => "base".to_owned(),
            };
            format!(
                "a block opens here, not a tuple: `...` starts no statement. A tuple that is the \
                 value of the block is written inside it, `{{ {{ ...{base}, … }} }}`"
            )
        } else {
            let name = match first.kind {
                Kind::Quoted => format!("`{}`", first.text),
                _ => first.text,
            };
            format!(
                "a block opens here, not a tuple: `{name}:` starts no statement. A tuple that is \
                 the value of the block is written inside it, `{{ {{ {name}: … }} }}`; a binding \
                 is written `let {name} = …;`"
            )
        })
    }
    // Why a function body has no final value: what to write.
    fn no_final_value(last: Option<&Stmt>) -> String {
        let continues = matches!(last, Some(Stmt::If(_)));
        format!(
            "expected a final value before `}}`: a function ends with `return e;` or with a \
             value{}",
            if continues {
                ". The preceding statement has a branch that continues (no else, or a block \
                 that does not end with return): end with `return e;`"
            } else {
                ""
            }
        )
    }
    // `require(c, e)`, `require` consumed.
    // `assume(c)` or `assert(c)` in a property (v0.20), when the current token starts one: a
    // name everywhere else.
    fn check(&mut self) -> Result<Option<Stmt>> {
        let check = match self.t.text.as_str() {
            "assume" => Check::Assume,
            "assert" => Check::Assert,
            _ => return Ok(None),
        };
        if !self.in_property || self.t.kind != Kind::Word || self.lex.clone().next()?.text != "(" {
            return Ok(None);
        }
        let at = self.bump()?.at;
        self.expect("(")?;
        let c = self.expr(0)?;
        // A trailing comma, which the formatter writes when the condition breaks.
        self.trailing_comma(")")?;
        if self.is(",") {
            return fail(
                self.t.at,
                format!(
                    "`{}(c)` takes a condition only: a failure is reported at its line, with its \
                     text",
                    check.word()
                ),
            );
        }
        self.expect(")")?;
        Ok(Some(Stmt::Check(at, check, c)))
    }
    fn require(&mut self, at: At) -> Result<Stmt> {
        self.expect("(")?;
        let c = self.expr(0)?;
        self.expect(",")?;
        let e = self.expr(0)?;
        self.trailing_comma(")")?;
        self.expect(")")?;
        Ok(Stmt::Require(at, c, e))
    }
    // `let { a, b } = t;`: not yet in the language. What to write, with the names of the source.
    fn destructuring<T>(&mut self, at: At) -> Result<T> {
        self.expect("{")?;
        let mut names = vec![];
        while matches!(self.t.kind, Kind::Word) && !self.is("}") {
            names.push(self.bump()?.text);
            if !self.take(",")? {
                break;
            }
        }
        let source = if self.take("}")? && self.take("=")? {
            let e = self.expr(0)?;
            Some(self.text(&e))
        } else {
            None
        };
        let rewrite = match (&source, names.is_empty()) {
            (Some(t), false) => names
                .iter()
                .map(|n| format!("let {n} = {t}.{n};"))
                .collect::<Vec<_>>()
                .join(" "),
            _ => "let a = t.a;".to_owned(),
        };
        fail(
            at,
            format!(
                "destructuring `let {{ … }} = …` is not available yet: bind each field, \
                 `{rewrite}`"
            ),
        )
    }
    // Whether every branch of a statement ends with `return`: nothing after it runs.
    fn diverges(cond: &Cond) -> bool {
        cond.then.end == End::Return
            && match &cond.otherwise {
                None => false,
                Some(Else::Block(b)) => b.end == End::Return,
                Some(Else::If(next)) => Self::diverges(next),
            }
    }
    // `=` or a compound assignment `+=`, `-=`, `*=`, `/=`, `%=`, and since v0.14 `&=`, `|=`, `^=`,
    // `<<=`, `>>=`, consumed: `Some(None)` for `=`,
    // `Some(Some(op))` for `op=`; `None` when no assignment follows.
    fn assignment(&mut self) -> Result<Option<Option<String>>> {
        if self.t.kind != Kind::Symbol {
            return Ok(None);
        }
        let op = match self.t.text.as_str() {
            "=" => None,
            "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" => {
                Some(self.t.text[..self.t.text.len() - 1].to_owned())
            }
            _ => return Ok(None),
        };
        self.bump()?;
        Ok(Some(op))
    }
    // An `if` chain or a `match`, from its first word. `statement`: it stands at the start of a
    // statement, where it may be an instruction; anywhere else it is a value (R4).
    fn conditional(&mut self, statement: bool) -> Result<Conditional> {
        let start = self.t.at;
        self.depth += 1;
        if self.depth > 160 {
            return fail(start, "if or match nested too deeply");
        }
        let parsed = if self.take("match")? {
            self.matching(start, statement)
        } else {
            self.expect("if")?;
            self.chain(start, statement)
        };
        self.depth -= 1;
        parsed
    }
    // `if c { … } else if let some(v) = x { … } else { … }`, `if` consumed.
    fn chain(&mut self, start: At, statement: bool) -> Result<Conditional> {
        let mut arms: Vec<Arm> = vec![];
        let mut last = None;
        let mut at = start;
        loop {
            if arms.len() == 64 {
                return fail(at, "else if chain too long");
            }
            let test = if self.take("let")? {
                self.pattern()?
            } else {
                Link::Bool(self.expr(0)?)
            };
            let block = self.block_body(Mode::Any)?;
            arms.push(Arm { at, test, block });
            if !self.is("else") {
                break;
            }
            self.bump()?;
            at = self.t.at;
            if !self.take("if")? {
                last = Some(self.block_body(Mode::Any)?);
                break;
            }
        }
        let ends: Vec<Option<End>> = arms
            .iter()
            .map(|a| Some(a.block.end))
            .chain(last.iter().map(|b| Some(b.end)))
            .collect();
        let letting = matches!(arms[0].test, Link::Let(..));
        match (shape(&ends, last.is_some()), statement) {
            (Shape::Statement | Shape::Diverging, true) => Ok(Conditional::Statement(Box::new(
                Self::statement_chain(arms, last),
            ))),
            (Shape::Value | Shape::Diverging, _) => {
                Ok(Conditional::Value(self.value_chain(arms, last.unwrap())))
            }
            (Shape::Statement, false) => fail(
                start,
                if letting {
                    "an if let without a value is only used as a statement: end each branch \
                     with a value, else included"
                } else {
                    "an if without a value is only used as a statement: end each branch with a \
                     value, else included"
                },
            ),
            (Shape::NoElse, _) => fail(
                self.t.at,
                if letting {
                    "expected `else`: an if let used as a value gives a value in each case, \
                     else included. To act only when the value is present, end its statements \
                     with `;`"
                } else {
                    "expected `else`: an if without else produces no value (end its statements \
                     with `;`)"
                },
            ),
            (Shape::Mixed, _) => fail(start, MIXED_BRANCHES),
        }
    }
    // `some(v) = x`, `ok(v) = x` or `err(e) = x`, after `if let`.
    fn pattern(&mut self) -> Result<Link> {
        let at = self.t.at;
        let pattern = match self.t.text.as_str() {
            "some" if self.t.kind == Kind::Word => Pattern::Some,
            "ok" if self.t.kind == Kind::Word => Pattern::Ok,
            "err" if self.t.kind == Kind::Word => Pattern::Err,
            "none" => {
                return fail(
                    at,
                    "`if let none` does not exist: test the absence with \
                     `if x.is_none() { … }`, or open the value with \
                     `if let some(v) = x { … } else { … }`",
                )
            }
            "Some" | "Ok" | "Err" | "None" => {
                return fail(
                    at,
                    format!(
                        "`{}`: patterns are written in lowercase, `if let {}(v) = x`",
                        self.t.text,
                        self.t.text.to_lowercase()
                    ),
                )
            }
            _ => {
                return fail(
                    at,
                    "expected a pattern after `if let`: some(v), ok(v) or err(e)",
                )
            }
        };
        self.bump()?;
        self.expect("(")?;
        let name = self.declared(Place::Binding)?;
        self.expect(")")?;
        self.expect("=")?;
        let subject = self.expr(0)?;
        Ok(Link::Let(pattern, name, subject))
    }
    // The arms of a response opened by `if let ok(v)` or `if let err(e)`: the other side gets a
    // binding of its own, which the source does not write.
    fn response(pattern: Pattern, name: Name, then: Block, other: Block, at: At) -> MatchArms {
        let written = BoundArm { name, body: then };
        let implicit = BoundArm {
            name: Name::implicit(at),
            body: other,
        };
        match pattern {
            Pattern::Err => MatchArms::Response {
                ok: implicit,
                err: written,
            },
            _ => MatchArms::Response {
                ok: written,
                err: implicit,
            },
        }
    }
    // A chain used as a value: nested `if` and `match`, each `else` holding the rest.
    fn value_chain(&self, mut arms: Vec<Arm>, mut other: Block) -> ExprKind {
        let end = self.end;
        loop {
            let Arm { at, test, block } = arms.pop().unwrap();
            let kind = match test {
                Link::Bool(test) => ExprKind::Branch(Box::new(test), block, other),
                Link::Let(Pattern::Some, name, subject) => ExprKind::Match(
                    Box::new(subject),
                    Box::new(MatchArms::Optional {
                        some: BoundArm { name, body: block },
                        none: other,
                    }),
                    Some(Pattern::Some),
                ),
                Link::Let(pattern, name, subject) => ExprKind::Match(
                    Box::new(subject),
                    Box::new(Self::response(pattern, name, block, other, at)),
                    Some(pattern),
                ),
            };
            if arms.is_empty() {
                return kind;
            }
            other = Block::value(Expr { at, end, kind });
        }
    }
    // A chain used as a statement: each `else if` is the `else` of the one before.
    fn statement_chain(mut arms: Vec<Arm>, last: Option<Block>) -> Cond {
        let mut otherwise = last.map(Else::Block);
        loop {
            let Arm { at, test, block } = arms.pop().unwrap();
            let test = match test {
                Link::Bool(e) => Test::Bool(e),
                Link::Let(pattern, binding, subject) => Test::Let {
                    pattern,
                    binding,
                    subject,
                    other: (pattern != Pattern::Some).then(|| Name::implicit(at)),
                    matched: false,
                },
            };
            let cond = Cond {
                at,
                test,
                then: block,
                otherwise,
            };
            if arms.is_empty() {
                return cond;
            }
            otherwise = Some(Else::If(Box::new(cond)));
        }
    }
    fn expr(&mut self, min: u8) -> Result<Expr> {
        let at = self.t.at;
        let e = self.prefix()?;
        self.infix(e, min, at)
    }
    // The operators that follow a first operand `e`, which starts at `at`.
    fn infix(&mut self, mut e: Expr, min: u8, at: At) -> Result<Expr> {
        self.depth += 1;
        if self.depth > 160 {
            return fail(self.t.at, "expression nested too deeply");
        }
        let mut previous = 0;
        let mut count = 0;
        while let Some((prec, right)) = precedence(&self.t.text) {
            if self.t.kind != Kind::Symbol || prec < min {
                break;
            }
            if previous == prec && matches!(prec, 4 | 5) {
                return fail(self.t.at, "ambiguous chained comparison");
            }
            count += 1;
            if count > 256 {
                return fail(at, "infix expression too long");
            }
            let op = self.bump()?;
            if op.text == "??" && self.ends_operand() {
                return self.two_propagations(&e, op.at);
            }
            if op.text == "!=" && self.is("=") && self.t.at == op.at + 2 {
                return fail(
                    op.at,
                    "`!==` is ambiguous: write `x! == y` or `(x!) == y` to compare the forced \
                     value, `x != y` for an inequality",
                );
            }
            let op = op.text;
            // `-x ** 2` (v0.14): JavaScript refuses it, Python reads `-(x ** 2)`, Solidity
            // `(-x) ** 2`. Lucid refuses it too, with both readings, as a negative literal.
            let unary = matches!(&e.kind, ExprKind::Unary(..))
                || matches!(&e.kind, ExprKind::Literal(l) if l.starts_with('-'));
            if op == "**" && unary && e.at == at {
                return self.ambiguous_power(&e, at, prec);
            }
            // `x ?? return e` leaves the function; without `return`, `??` is a lazy default.
            if op == "??" && self.in_property && self.is("return") {
                let at = self.t.at;
                return fail_span(at, at + "return".len(), EXIT_IN_PROPERTY);
            }
            let exits = op == "??" && self.t.kind == Kind::Word && self.take("return")?;
            if exits && (self.is(";") || self.is(")") || self.is(",") || self.is("}")) {
                return fail(self.t.at, "expected an exit value after `?? return`");
            }
            let rhs = self.expr(if right { prec } else { prec + 1 })?;
            let kind = if exits {
                ExprKind::Unwrap(Box::new(e), Box::new(rhs))
            } else {
                ExprKind::Binary(op, Box::new(e), Box::new(rhs))
            };
            let end = self.end;
            e = Expr { at, end, kind };
            previous = prec;
        }
        self.depth -= 1;
        Ok(e)
    }
    // Whether the current token ends an operand: an operator before it has no right operand.
    fn ends_operand(&self) -> bool {
        self.t.kind == Kind::End || [";", ")", ",", "}", "]", "?"].iter().any(|s| self.is(s))
    }
    // `x??`, two propagations (v0.17): the lexer reads the operator `??`, whose default value is
    // missing. Accepting it as `(x?)?` would make `x?? - 1` and `x?? -1` mean two different things;
    // the diagnostic says how it was read and how to write the two propagations.
    #[inline(never)]
    fn two_propagations(&self, e: &Expr, at: At) -> Result<Expr> {
        let found = match self.t.kind {
            Kind::End => "the end of the file".to_owned(),
            _ => format!("`{}`", self.t.text),
        };
        let written = self.text(e);
        let operand = !matches!(
            e.kind,
            ExprKind::Binary(..) | ExprKind::Unwrap(..) | ExprKind::Unary(..)
        );
        let message = if operand && written.len() <= 40 {
            format!(
                "`{written}??` is read as `{written} ?? …`, the operator `??` without its \
                 default value (found {found}); two propagations are written `({written}?)?`"
            )
        } else {
            format!(
                "the operator `??` has no default value after it (found {found}); two \
                 propagations, `x??`, are written `(x?)?`"
            )
        };
        fail(at, message)
    }
    // `-x ** 2`, refused with both readings. Apart from `infix`, whose frame every level of an
    // expression holds on the stack.
    #[inline(never)]
    fn ambiguous_power(&mut self, e: &Expr, at: At, prec: u8) -> Result<Expr> {
        let written = self.text(e);
        let (sign, operand) = match &e.kind {
            ExprKind::Unary(sign, x) => (sign.clone(), self.text(x)),
            _ => ("-".to_owned(), written[1..].to_owned()),
        };
        let exponent = self.expr(prec)?;
        let exponent = self.text(&exponent);
        fail(
            at,
            format!(
                "`{written} ** {exponent}` is ambiguous: write `({written}) ** {exponent}` or \
                 `{sign}({operand} ** {exponent})`"
            ),
        )
    }
    fn prefix(&mut self) -> Result<Expr> {
        use ExprKind::*;
        let at = self.t.at;
        let k = if self.is("!") || self.is("-") || self.is("~") {
            let op = self.bump()?.text;
            if op == "-"
                && self.t.kind == Kind::Number
                && !self.t.text.starts_with("0x")
                && !self.t.text.ends_with('u')
            {
                let raw = self.bump()?.text;
                let n = decimal(&raw, at)?;
                let signed = format!("-{n}").parse::<i128>().map_err(|_| Error {
                    end: None,
                    at,
                    message: "signed integer out of range".into(),
                    ..Error::default()
                })?;
                Literal(signed.to_string())
            } else {
                Unary(op, Box::new(self.expr(UNARY)?))
            }
        } else if self.is("match") || self.is("if") {
            match self.conditional(false)? {
                Conditional::Value(kind) => kind,
                Conditional::Statement(_) => unreachable!("a value position gives a value"),
            }
        } else if self.is("return") {
            return fail(
                at,
                "return is written at the start of a statement, `return e;`, and leaves the \
                 function. Inside an expression, `x ?? return e` leaves the function when x is \
                 none or err(…)",
            );
        } else if self.is("else") {
            return fail(
                at,
                "else without if: `else` directly follows the block of an if, without `;` \
                 between them",
            );
        } else if self.take("clarity")? {
            if self.take("::")? {
                // A plain name is a Lucid spelling of the primitive (`clarity::is_standard`);
                // backticks give the exact one, needed for `?`, `!` and `/`.
                match self.t.kind {
                    Kind::Quoted => {
                        let token = self.bump()?;
                        // After `clarity::` a word of the language is read as a name too.
                        if let Some(spelled) = names::lucid(&token.text) {
                            return fail(
                                token.at,
                                format!(
                                    "`` clarity::`{}` ``: backticks designate a name without a \
                                     Lucid spelling; write `clarity::{spelled}`",
                                    token.text
                                ),
                            );
                        }
                        Intrinsic(token.text)
                    }
                    Kind::Word => {
                        let token = self.bump()?;
                        if names::capital(&token.text) {
                            // The name of the documentation of Clarity, each `-` written `_`.
                            return fail(
                                token.at,
                                format!(
                                    "`clarity::{}`: capital letter in a name. A primitive is \
                                     written as in Clarity, each `-` turned into `_`: write \
                                     `clarity::{}`",
                                    token.text,
                                    names::snake_case(&token.text)
                                ),
                            );
                        }
                        if let Some(problem) = names::other_problem(&token.text, false) {
                            return fail(token.at, problem);
                        }
                        Intrinsic(names::kebab(&token.text))
                    }
                    _ => {
                        return fail(
                            self.t.at,
                            "expected a primitive name after `clarity::`: a plain name \
                             (clarity::merge) or an exact name between backticks \
                             (clarity::`sha512/256`)",
                        )
                    }
                }
            } else {
                self.expect("<")?;
                let t = self.ty()?;
                self.close_type()?;
                let mut forms = self.native()?;
                if forms.len() != 1 {
                    return fail(at, "expected exactly one Clarity expression");
                }
                Native(t, forms.remove(0))
            }
        } else if self.take("(")? {
            let e = self.expr(0)?;
            self.expect(")")?;
            return self.postfix(e);
        } else if self.take("[")? {
            let mut items = vec![];
            while !self.take("]")? {
                items.push(self.expr(0)?);
                if !self.is("]") {
                    self.expect(",")?;
                }
            }
            List(items)
        } else if self.take("{")? {
            // `{ ...base, f: x }`: one spread, first.
            let base = if self.take("...")? {
                let base = self.expr(0)?;
                if !self.is("}") {
                    self.expect(",")?;
                }
                if self.is("}") {
                    let text = self.text(&base);
                    return fail(
                        at,
                        format!(
                            "`{{ ...{text} }}` changes nothing: write `{text}`. A spread is \
                             written with the fields it replaces or adds: `{{ ...{text}, \
                             field: value }}`"
                        ),
                    );
                }
                Some(base)
            } else {
                None
            };
            let mut fields = vec![];
            let mut seen = BTreeMap::new();
            // `{ f: x, ...base }` (v0.14): the spread written last, after one field at least.
            let mut tail = None;
            loop {
                if self.is("...") {
                    if let Some(base) = &base {
                        let written = self.written(&fields);
                        return self.misplaced_spread(base, &written);
                    }
                    let spread = self.t.at;
                    self.bump()?;
                    let last = self.expr(0)?;
                    self.take(",")?;
                    if !self.is("}") {
                        return self.middle_spread(spread, &fields, &last);
                    }
                    self.bump()?;
                    tail = Some(last);
                    break;
                }
                let n = self.declared(Place::Field)?;
                Self::distinct(&mut seen, &n)?;
                self.expect(":")?;
                fields.push((n, self.expr(0)?));
                if self.take("}")? {
                    break;
                }
                self.expect(",")?;
                if self.take("}")? {
                    break;
                }
            }
            match (base, tail) {
                (Some(base), _) => Spread(Box::new(base), fields, false),
                (None, Some(last)) => Spread(Box::new(last), fields, true),
                (None, None) => Tuple(fields),
            }
        } else if let Some(contract) = self.contract_path()? {
            Path(contract)
        } else if self.t.kind == Kind::Principal {
            Literal(self.bump()?.text)
        } else if self.t.kind == Kind::Number {
            let s = self.bump()?.text;
            Literal(number(&s, at)?)
        } else if self.t.kind == Kind::String
            || self.is("true")
            || self.is("false")
            || self.is("none")
        {
            Literal(self.bump()?.text)
        } else if self.opens("as", "contract")? || self.opens("restrict", "assets")? {
            Assets(Box::new(self.asset_scope()?))
        } else if self.t.kind == Kind::Word && ROOTS.contains(&self.t.text.as_str()) {
            Namespace(self.bump()?.text)
        } else if self.is("from_consensus_buff") {
            // `from_consensus_buff<T>(buffer)`: the type to decode, then the buffer.
            self.bump()?;
            if !self.is("<") {
                return fail(
                    at,
                    "`from_consensus_buff` takes the type to decode: write \
                     `from_consensus_buff<T>(buffer)`, for example \
                     `from_consensus_buff<uint>(b)`; the result is a T?",
                );
            }
            self.expect("<")?;
            let t = self.ty()?;
            self.close_type()?;
            self.expect("(")?;
            if self.is(")") {
                return fail_coded(ARITY, self.t.at, DECODE_ARGUMENT);
            }
            let buffer = self.expr(0)?;
            self.trailing_comma(")")?;
            if !self.is(")") {
                return fail_coded(ARITY, self.t.at, DECODE_ARGUMENT);
            }
            self.expect(")")?;
            Decode(t, Box::new(buffer))
        } else if self.is("ok") || self.is("err") || self.is("some") {
            let text = self.bump()?.text;
            let exact = false;
            Name(crate::ast::Name::new(at, text, exact))
        } else {
            // Nothing above starts with this token, and a name cannot: `return 1u +;`.
            let named = self.t.kind == Kind::Quoted
                || (self.t.kind == Kind::Word && !RESERVED.contains(&self.t.text.as_str()));
            if !named {
                return fail(
                    self.t.at,
                    match self.t.kind {
                        Kind::End => "expected an expression, found the end of the file".into(),
                        _ => format!("expected an expression, found `{}`", self.t.text),
                    },
                );
            }
            let n = self.reference()?;
            // A contract imported by name: its literal.
            let imported = self
                .contracts
                .iter_mut()
                .find(|(text, ..)| !n.exact && *text == n.text);
            match imported {
                Some((_, contract, used)) => {
                    *used = true;
                    Path(contract.clone())
                }
                None => Name(n),
            }
        };
        let end = self.end;
        self.postfix(Expr { at, end, kind: k })
    }
    // An expression as the source writes it, on one line, for a diagnostic.
    fn text(&self, e: &Expr) -> String {
        self.lex.src[e.at..e.end]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    // The fields written, as the source writes them, for a diagnostic.
    fn written(&self, fields: &[(Name, Expr)]) -> Vec<String> {
        fields
            .iter()
            .map(|(n, x)| format!("{n}: {}", self.text(x)))
            .collect()
    }
    // A second spread: `merge` joins two tuples, the base and the fields written. What to write
    // instead, with the names of the source. `base`: the first spread, `written` the fields.
    fn misplaced_spread(&mut self, base: &Expr, written: &[String]) -> Result<Expr> {
        let at = self.t.at;
        self.expect("...")?;
        let other = self.expr(0)?;
        let other = self.text(&other);
        let base = self.text(base);
        let fields = if written.is_empty() {
            "field: value".to_owned()
        } else {
            written.join(", ")
        };
        fail(
            at,
            format!(
                "a single spread per tuple, first or last: `{{ ...{base}, {fields} }}` replaces \
                 or adds the fields written, `{{ {fields}, ...{other} }}` keeps those of \
                 `{other}`. To join two whole tuples: `clarity::merge({base}, {other})`"
            ),
        )
    }
    // A spread between fields, from the item after it: `{ x: 1, ...a, y: 2 }`. Each part replaces
    // the fields before it, which `{ ...{ x: 1, ...a }, y: 2 }` writes with one spread per tuple.
    fn middle_spread(&mut self, at: At, before: &[(Name, Expr)], spread: &Expr) -> Result<Expr> {
        let before = self.written(before);
        let mut after = vec![];
        loop {
            if self.is("...") {
                let mut written = before.clone();
                written.extend(after);
                return self.misplaced_spread(spread, &written);
            }
            let n = self.declared(Place::Field)?;
            self.expect(":")?;
            let x = self.expr(0)?;
            after.push(format!("{n}: {}", self.text(&x)));
            if self.take("}")? {
                break;
            }
            self.expect(",")?;
            if self.take("}")? {
                break;
            }
        }
        fail(
            at,
            format!(
                "a spread is written first or last in a tuple, not between fields. Read in \
                 order, each part replacing the fields before it, this tuple is `{{ ...{{ {}, \
                 ...{} }}, {} }}`",
                before.join(", "),
                self.text(spread),
                after.join(", ")
            ),
        )
    }
    // Two words that open a form only when they follow each other (`as contract`,
    // `restrict assets`): alone, each stays an ordinary name.
    fn opens(&self, first: &str, second: &str) -> Result<bool> {
        if self.t.kind != Kind::Word || self.t.text != first {
            return Ok(false);
        }
        let next = self.lex.clone().next()?;
        Ok(next.kind == Kind::Word && next.text == second)
    }
    // `as contract [with allowances] { … }` or
    // `restrict assets of owner [with allowances] { … }`, from its first word.
    fn asset_scope(&mut self) -> Result<AssetScope> {
        let restrict = self.bump()?.text == "restrict";
        self.bump()?;
        let owner = if restrict {
            if !self.take("of")? {
                return fail(
                    self.t.at,
                    "expected `of`: restrict assets of <owner> with … { … }",
                );
            }
            Some(self.expr(0)?)
        } else {
            None
        };
        let mut allowances = vec![];
        if self.take("with")? {
            loop {
                if self.t.kind != Kind::Word && self.t.kind != Kind::Quoted {
                    return fail(self.t.at, format!("expected an allocation: {ALLOWANCES}"));
                }
                let token = self.bump()?;
                let name = Name::new(token.at, token.text, token.kind == Kind::Quoted);
                let args = if self.take("(")? {
                    let mut args = vec![];
                    while !self.take(")")? {
                        args.push(self.expr(0)?);
                        if !self.is(")") {
                            self.expect(",")?;
                        }
                    }
                    Some(args)
                } else {
                    None
                };
                allowances.push(Allowance { name, args });
                if !self.take(",")? {
                    break;
                }
            }
        }
        if !self.is("{") {
            return fail(
                self.t.at,
                format!(
                    "expected `{{`, found `{}`: the body of the block follows the allocations \
                     ({ALLOWANCES})",
                    self.t.text
                ),
            );
        }
        let body = self.block_body(Mode::Any)?;
        Ok(AssetScope {
            owner,
            allowances,
            body,
        })
    }
    // `match x { some(v) => …, none => … }` or `{ ok(v) => …, err(e) => … }`, `match`
    // consumed. An arm is a block, or one instruction or expression without braces.
    fn matching(&mut self, start: At, statement: bool) -> Result<Conditional> {
        let subject = self.expr(0)?;
        let open = self.t.at;
        self.expect("{")?;
        let mut arms: Vec<(At, String, Option<Name>, Body)> = Vec::with_capacity(2);
        while !self.take("}")? {
            let at = self.t.at;
            if arms.len() == 2 {
                return fail(at, "match accepts exactly two branches");
            }
            let expected_pattern = "expected a pattern some(v), none, ok(v) or err(e): match \
                opens an optional value or a Result. To compare values, write if / else if";
            if self.t.kind != Kind::Word {
                return fail(at, expected_pattern);
            }
            let tag = self.bump()?.text;
            let name = match tag.as_str() {
                "none" => None,
                "some" | "ok" | "err" => {
                    self.expect("(")?;
                    let name = self.declared(Place::Binding)?;
                    self.expect(")")?;
                    Some(name)
                }
                _ => return fail(at, expected_pattern),
            };
            self.expect("=>")?;
            let body = self.arm_body()?;
            arms.push((at, tag, name, body));
            if !self.take(",")? {
                self.expect("}")?;
                break;
            }
        }
        let tags: Vec<&str> = arms.iter().map(|a| a.1.as_str()).collect();
        let optional = match tags.as_slice() {
            ["some", "none"] | ["none", "some"] => true,
            ["ok", "err"] | ["err", "ok"] => false,
            _ => {
                return fail(
                    open,
                    "match must cover some and none, or ok and err, once each",
                )
            }
        };
        let ends: Vec<Option<End>> = arms
            .iter()
            .map(|a| match &a.3 {
                Body::Block(b) => Some(b.end),
                Body::Bare(_) => None,
            })
            .collect();
        let kind = shape(&ends, true);
        // The first arm, in the order of Clarity: `some` or `ok`.
        if matches!(arms[0].1.as_str(), "none" | "err") {
            arms.swap(0, 1);
        }
        let [(_, _, first, a), (_, _, second, b)]: [_; 2] = arms.try_into().ok().unwrap();
        let instruction =
            matches!(kind, Shape::Statement) || (matches!(kind, Shape::Diverging) && statement);
        let block = |body: Body| match body {
            Body::Block(b) => b,
            // In a match of instructions, an expression without braces is an ignored value.
            Body::Bare(e) if instruction => Block {
                stmts: vec![Stmt::Eval(e)],
                tail: Self::open_tail(start),
                returns: None,
                end: End::Open,
                allow: vec![],
                bare: false,
            },
            Body::Bare(e) => Block::value(e),
        };
        let (then, other) = (block(a), block(b));
        match kind {
            Shape::Mixed => return fail(start, MIXED_BRANCHES),
            Shape::NoElse => unreachable!("a match has its two arms"),
            Shape::Statement if !statement => {
                return fail(
                    start,
                    "a match of statements is only used as a statement: used as a value, each \
                     branch ends with a value",
                )
            }
            _ => {}
        }
        let first = first.unwrap();
        if instruction {
            return Ok(Conditional::Statement(Box::new(Cond {
                at: start,
                test: Test::Let {
                    pattern: if optional { Pattern::Some } else { Pattern::Ok },
                    binding: first,
                    subject,
                    other: second,
                    matched: true,
                },
                then,
                otherwise: Some(Else::Block(other)),
            })));
        }
        let arms = if optional {
            MatchArms::Optional {
                some: BoundArm {
                    name: first,
                    body: then,
                },
                none: other,
            }
        } else {
            MatchArms::Response {
                ok: BoundArm {
                    name: first,
                    body: then,
                },
                err: BoundArm {
                    name: second.unwrap(),
                    body: other,
                },
            }
        };
        Ok(Conditional::Value(ExprKind::Match(
            Box::new(subject),
            Box::new(arms),
            None,
        )))
    }
    // What follows `=>`: a block, `return e`, `require(c, e)`, an assignment, or an expression.
    fn arm_body(&mut self) -> Result<Body> {
        let at = self.t.at;
        let bare = |stmts: Vec<Stmt>, end: At| Block {
            stmts,
            tail: Self::open_tail(end),
            returns: None,
            end: End::Open,
            allow: vec![],
            bare: true,
        };
        // `=> { a: x }` and `=> { ...b, a: x }` are tuples (v0.14); any other brace opens a block.
        if self.is("{") && !self.tuple_ahead()? {
            return Ok(Body::Block(self.block_body(Mode::Any)?));
        }
        if self.in_init && self.is("return") {
            return fail_span(at, at + "return".len(), RETURN_IN_INIT);
        }
        if self.in_property && (self.is("return") || self.is("require")) {
            return fail_span(at, at + self.t.text.len(), EXIT_IN_PROPERTY);
        }
        if let Some(check) = self.check()? {
            return Ok(Body::Block(bare(vec![check], self.end)));
        }
        if self.take("return")? {
            let e = self.expr(0)?;
            return Ok(Body::Block(Block {
                stmts: vec![],
                tail: Box::new(e),
                returns: Some(at),
                end: End::Return,
                allow: vec![],
                bare: true,
            }));
        }
        if self.take("require")? {
            let stmt = self.require(at)?;
            return Ok(Body::Block(bare(vec![stmt], self.end)));
        }
        if self.is("let") {
            return fail(
                at,
                "`let` in a match branch is written in a block: `=> { let x = …; … }`",
            );
        }
        let e = if self.is("if") || self.is("match") {
            match self.conditional(true)? {
                // An `if` or a `match` of instructions is one instruction.
                Conditional::Statement(cond) => {
                    let end = if Self::diverges(&cond) {
                        End::Return
                    } else {
                        End::Open
                    };
                    return Ok(Body::Block(Block {
                        stmts: vec![Stmt::If(cond)],
                        tail: Self::open_tail(self.end),
                        returns: None,
                        end,
                        allow: vec![],
                        bare: false,
                    }));
                }
                Conditional::Value(kind) => {
                    let end = self.end;
                    let e = self.postfix(Expr { at, end, kind })?;
                    self.infix(e, 0, at)?
                }
            }
        } else {
            self.expr(0)?
        };
        if let Some(op) = self.assignment()? {
            let v = self.expr(0)?;
            return Ok(Body::Block(bare(vec![Stmt::Store(at, e, op, v)], self.end)));
        }
        Ok(Body::Bare(e))
    }
    fn postfix(&mut self, mut e: Expr) -> Result<Expr> {
        let at = e.at;
        let mut count = 0;
        loop {
            let k = if self.take("(")? {
                let mut a = vec![];
                if !self.take(")")? {
                    loop {
                        a.push(self.expr(0)?);
                        if self.is("=>") {
                            return fail(
                                a.last().map_or(self.t.at, |x| x.at),
                                NO_ANONYMOUS_FUNCTION,
                            );
                        }
                        if self.take(")")? {
                            break;
                        }
                        self.expect(",")?;
                        // A trailing comma is allowed (v0.13).
                        if self.take(")")? {
                            break;
                        }
                    }
                }
                ExprKind::Call(Box::new(e), a)
            } else if self.take("[")? {
                let k = self.expr(0)?;
                self.expect("]")?;
                ExprKind::Index(Box::new(e), Box::new(k))
            } else if self.take(".")? {
                // `map` declares a storage; after a dot it is the method of a sequence. `ok` and
                // `err` build a response; after a dot and before `(` they are the methods of a
                // Result, `r.ok()` and `r.err()` (v0.14). A field of that name is written
                // between backticks.
                let n = if self.is("map") {
                    let token = self.bump()?;
                    Name::new(token.at, token.text, false)
                } else if self.is("ok") || self.is("err") {
                    let token = self.bump()?;
                    if !self.is("(") {
                        return fail(
                            token.at,
                            format!(
                                "`.{0}` is the method `.{0}()` of a Result: a field named \
                                 `{0}` is written between backticks, x.`{0}`",
                                token.text
                            ),
                        );
                    }
                    Name::new(token.at, token.text, false)
                } else {
                    // Before `(`, a method or a function of another contract, spelled as
                    // published (step 17h); otherwise a field.
                    let n = self.bare_name()?;
                    let designated = self.is("(");
                    Self::quoted(
                        &n,
                        if designated {
                            names::designated
                        } else {
                            names::spelled
                        },
                    )?;
                    n
                };
                ExprKind::Member(Box::new(e), n)
            } else if self.take("?")? {
                ExprKind::Try(Box::new(e))
            } else if self.take("!")? {
                // The lexer reads `!=` first: `x!=y` stays a comparison, and the forced
                // value of a comparison is written `x! == y` or `(x!) == y`.
                ExprKind::Force(Box::new(e))
            } else {
                break;
            };
            count += 1;
            if count > 256 {
                return fail(at, "too many postfix operations");
            }
            let end = self.end;
            e = Expr { at, end, kind: k };
        }
        Ok(e)
    }
}
// The binary operators, from the loosest: their precedence, and whether they group to the right.
// The bitwise operators and `**` (v0.14) take the places Rust gives them, `**` that of Solidity
// and JavaScript; tree-sitter's grammar repeats the table (editors/tree-sitter-lucid, `PREC`).
pub fn precedence(s: &str) -> Option<(u8, bool)> {
    Some(match s {
        "??" => (1, true),
        "||" => (2, false),
        "&&" => (3, false),
        "==" | "!=" => (4, false),
        "<" | ">" | ">=" | "<=" => (5, false),
        "|" => (6, false),
        "^" => (7, false),
        "&" => (8, false),
        "<<" | ">>" => (9, false),
        "+" | "-" => (10, false),
        "*" | "/" | "%" => (11, false),
        "**" => (12, true),
        _ => return None,
    })
}
// The operand of a prefix operator binds tighter than every binary operator.
pub const UNARY: u8 = 13;
fn decimal(s: &str, at: At) -> Result<String> {
    if s.is_empty()
        || !s.bytes().all(|c| c.is_ascii_digit() || c == b'_')
        || s.starts_with('_')
        || s.ends_with('_')
        || s.contains("__")
    {
        return fail(at, "invalid decimal literal");
    }
    Ok(s.replace('_', ""))
}
fn number(s: &str, at: At) -> Result<String> {
    if let Some(hex) = s.strip_prefix("0x") {
        if hex.len() % 2 != 0 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return fail(at, "invalid hexadecimal buffer");
        }
        return Ok(s.into());
    }
    if let Some(raw) = s.strip_suffix('u') {
        let v = decimal(raw, at)?.parse::<u128>().map_err(|_| Error {
            end: None,
            at,
            message: "uint out of range".into(),
            ..Error::default()
        })?;
        Ok(format!("u{v}"))
    } else {
        // Beyond the bound of an int, the literal can only be a uint: the type checker
        // tells whether its context makes it one.
        let v = decimal(s, at)?.parse::<u128>().map_err(|_| Error {
            end: None,
            at,
            message: "integer out of range".into(),
            ..Error::default()
        })?;
        Ok(v.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // An expression with every operator in parentheses: `(a + (b * c))`, `(-a)`; a negative
    // literal is one token, `-2`.
    fn grouped(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Binary(op, x, y) => format!("({} {op} {})", grouped(x), grouped(y)),
            ExprKind::Unary(op, x) => format!("({op}{})", grouped(x)),
            ExprKind::Literal(text) => text.clone(),
            ExprKind::Name(n) => n.text.clone(),
            _ => panic!("not an operator, a name or a literal"),
        }
    }
    // A test file (v0.20): its declarations, and what a property and a test file refuse, each at
    // its position (line, column).
    #[test]
    fn a_test_file_holds_properties_and_invariants() {
        let src = "/// The tests.\ntest Vault {\n    /// Adds.\n    @allow(unused-binding)\n    property adds(a: uint) {\n        assume(a > 0);\n        if a > 1 {\n            assert(a > 1);\n        }\n        let x = some(a)?;\n    }\n\n    invariant bounded {\n        called(f) == 0\n    }\n\n    private fn h(): bool {\n        return true;\n    }\n\n    const K = 1;\n}\n";
        let module = Parser::parse(src).expect("a test file");
        assert_eq!(module.name.text, "Vault");
        assert_eq!(module.tests.as_ref().map(|t| t.at), Some(15));
        let kinds: Vec<&str> = (module.decls.iter())
            .map(|d| match &d.kind {
                DeclKind::Property(..) => "property",
                DeclKind::Invariant(..) => "invariant",
                DeclKind::Fn(..) => "fn",
                DeclKind::Const(..) => "const",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["property", "invariant", "fn", "const"]);
        assert_eq!(module.decls[0].allow[0].name, "unused-binding");
        let DeclKind::Property(_, _, body) = &module.decls[0].kind else {
            unreachable!()
        };
        assert!(matches!(body.stmts[0], Stmt::Check(_, Check::Assume, _)));
        let refused = |src: &str| {
            let e = Parser::parse(src).err().expect("refused");
            let line = src[..e.at].matches('\n').count() + 1;
            let column = e.at - src[..e.at].rfind('\n').map_or(0, |i| i + 1) + 1;
            (line, column, e.message)
        };
        let property = |body: &str| {
            format!("test V {{\n    property p(a: uint) {{\n        {body}\n    }}\n}}\n")
        };
        for (src, line, column, message) in [
            (
                property("require(a > 0, err(1));"),
                3,
                9,
                "a property has no result",
            ),
            (property("return;"), 3, 9, "a property has no result"),
            (
                property("let x = some(a) ?? return err(1);"),
                3,
                28,
                "a property has no result",
            ),
            (
                property("match some(a) { some(v) => return v, none => assert(false) }"),
                3,
                36,
                "a property has no result",
            ),
            (
                property("assert(a > 0, err(1));"),
                3,
                21,
                "`assert(c)` takes a condition only",
            ),
            (property("a"), 3, 9, "a property has no value"),
            (
                "test V {\n    property p(): bool { }\n}\n".into(),
                2,
                17,
                "a property has no result type",
            ),
            (
                "test V {\n    invariant i() { true }\n}\n".into(),
                2,
                16,
                "an invariant takes no parameters",
            ),
            (
                "test V {\n    invariant i: bool { true }\n}\n".into(),
                2,
                16,
                "an invariant is a `bool`",
            ),
            (
                "import { X } from \"./x.luc\";\ntest V {\n}\n".into(),
                1,
                1,
                "a test file takes no imports",
            ),
            (
                "@allow(unused-binding)\ntest V {\n}\n".into(),
                1,
                1,
                "an attribute is written before",
            ),
            (
                "test V {\n    public fn f(): Result<bool, uint> { return ok(true); }\n}\n".into(),
                2,
                5,
                "a test file declares private functions only",
            ),
            (
                "test V {\n    state s: uint = 0;\n}\n".into(),
                2,
                5,
                "a test file declares properties, invariants",
            ),
            (
                "test V {\n    widget w;\n}\n".into(),
                2,
                5,
                "expected `property`, `invariant`, `private fn` or `const`",
            ),
            (
                "contract C {\n    property p() { }\n}\n".into(),
                2,
                5,
                "`property` is declared in a test file",
            ),
            (
                "test V {\n}\ncontract C {\n}\n".into(),
                3,
                1,
                "text after the end of the test file",
            ),
        ] {
            let (l, c, found) = refused(&src);
            assert_eq!((l, c), (line, column), "{src}: {found}");
            assert!(found.starts_with(message), "{src}: {found}");
        }
        // Elsewhere, `assume` and `assert` are names; `test` before no name, a declaration.
        assert!(Parser::parse("contract C {\n    private fn f(): bool {\n        assert(true);\n        return true;\n    }\n}\n").is_ok());
        assert!(Parser::parse("test {\n}\n").is_err());
    }
    // The same table as the tree-sitter grammar (editors/tree-sitter-lucid/test/precedence.mjs).
    #[test]
    fn the_precedence_of_the_grammar_is_that_of_the_parser() {
        let table = include_str!("../editors/tree-sitter-lucid/test/precedence.txt");
        let mut count = 0;
        for line in table
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let (expr, expected) = line.split_once(" => ").expect("expression => tree");
            let src = format!("contract P {{ readonly fn f(): uint {{ return {expr}; }} }}");
            let parsed = Parser::parse(&src);
            if expected == "refused" {
                assert!(parsed.is_err(), "{expr} is refused");
                count += 1;
                continue;
            }
            let module = parsed.unwrap_or_else(|e| panic!("{expr}: {e}"));
            let body = module.decls.iter().find_map(|d| match &d.kind {
                DeclKind::Fn(_, _, _, _, body) => Some(body),
                _ => None,
            });
            let body = body.expect("a function");
            assert_eq!(grouped(&body.tail), expected, "{expr}");
            count += 1;
        }
        assert!(count > 30, "{count} lines read");
    }

    // `x??` is read as the operator `??`, whose default value is missing: the diagnostic says so,
    // at the operator, and how to write two propagations (v0.17).
    #[test]
    fn two_propagations_are_written_in_parentheses() {
        let refused = |body: &str| {
            let src = format!("contract P {{ private fn f(x: uint?): uint? {{ {body} }} }}");
            let error = Parser::parse(&src)
                .err()
                .unwrap_or_else(|| panic!("{body}"));
            (src[error.at..].to_owned(), error.message)
        };
        for (body, at, message) in [
            ("return x??;", "??;",
             "`x??` is read as `x ?? …`, the operator `??` without its default value (found `;`); two propagations are written `(x?)?`"),
            ("return g(x, 1u)??;", "??;",
             "`g(x, 1u)??` is read as `g(x, 1u) ?? …`, the operator `??` without its default value (found `;`); two propagations are written `(g(x, 1u)?)?`"),
            ("return some(x??);", "??)", "(found `)`); two propagations are written `(x?)?`"),
            ("return x???;", "???", "(found `?`); two propagations are written `(x?)?`"),
            ("return 1u + x??;", "??;",
             "the operator `??` has no default value after it (found `;`); two propagations, `x??`, are written `(x?)?`"),
        ] {
            let (position, found) = refused(body);
            assert!(found.contains(message), "{body} : {found}");
            assert!(position.starts_with(at), "{body} : {position}");
        }
        // The two propagations in parentheses, a default value, `?? return`: read.
        for body in [
            "return (x?)?;",
            "return x ?? 1u;",
            "return x?? 1u;",
            "return x ?? return none;",
        ] {
            let src = format!("contract P {{ private fn f(x: uint?): uint? {{ {body} }} }}");
            assert!(Parser::parse(&src).is_ok(), "{body}");
        }
    }

    // ---- Recovery (v0.14, step 14b-1) ----

    // The errors of `parse_all` on `src`, checked against `parse`: the same first error, never
    // two errors at one position, no more errors than tokens. Their number.
    fn recovered(src: &str, label: &str) -> usize {
        let errors = match (Parser::parse(src), Parser::parse_all(src)) {
            (Ok(_), Ok(_)) => return 0,
            (Err(first), Err(errors)) => {
                let kept = &errors[0];
                assert_eq!(
                    (kept.at, kept.end, &kept.message),
                    (first.at, first.end, &first.message),
                    "{label}: the first error of parse_all is that of parse"
                );
                errors
            }
            (one, all) => panic!(
                "{label}: parse {} and parse_all {}",
                if one.is_ok() { "accepts" } else { "refuses" },
                if all.is_ok() { "accepts" } else { "refuses" }
            ),
        };
        let mut positions: Vec<At> = errors.iter().map(|e| e.at).collect();
        positions.sort_unstable();
        positions.dedup();
        assert_eq!(
            positions.len(),
            errors.len(),
            "{label}: two errors at one position"
        );
        assert!(
            errors.len() <= tokens(src).len() + 1,
            "{label}: more errors than tokens"
        );
        errors.len()
    }
    // The tokens of `src` up to its end or its first lexical error, each as its range.
    fn tokens(src: &str) -> Vec<(At, At)> {
        let mut lex = Lexer::new(src);
        let mut out = vec![];
        while let Ok(t) = lex.next() {
            if t.kind == Kind::End {
                break;
            }
            out.push((t.at, lex.pos));
        }
        out
    }
    // Each error of `parse_all` as `LINE:COLUMN: message`.
    fn all_errors(src: &str) -> Vec<String> {
        let errors = Parser::parse_all(src).err().unwrap_or_default();
        errors
            .iter()
            .map(|e| {
                let p = crate::diagnostics::Position::of(src, e.at);
                format!("{}:{}: {}", p.line, p.column, e.message)
            })
            .collect()
    }

    #[test]
    fn recovery_keeps_the_first_error_of_every_source_of_the_repository() {
        let (mut accepted, mut refused) = (0, 0);
        for path in crate::fmt::tests::sources() {
            let src = std::fs::read_to_string(&path).expect("a source");
            match recovered(&src, &path.display().to_string()) {
                0 => accepted += 1,
                _ => refused += 1,
            }
        }
        assert!(
            accepted > 400 && refused > 80,
            "{accepted} accepted, {refused} refused"
        );
    }

    // Seeded mutations of every source: a token deleted, a token inserted after another, the
    // text cut after a token. Whatever the text, `parse_all` ends, and keeps the first error of
    // `parse`. (The suite tests/recovery.mjs runs the same kinds of texts through `lucidc` under a
    // limit of time and memory.)
    #[test]
    fn recovery_keeps_the_first_error_of_mutated_sources() {
        let mut seed: u64 = 0x14b1;
        let mut next = move |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        const INSERTED: &[&str] = &[")", ";", "{", "}", "=", ".", ",", "@", "\"", "/*", "fn"];
        let (mut cases, mut several) = (0, 0);
        for path in crate::fmt::tests::sources() {
            let src = std::fs::read_to_string(&path).expect("a source");
            let spans = tokens(&src);
            if spans.is_empty() {
                continue;
            }
            for kind in 0..4 {
                let (at, end) = spans[next(spans.len())];
                let text = match kind {
                    0 | 1 => format!("{}{}", &src[..at], &src[end..]),
                    2 => format!(
                        "{}{}{}",
                        &src[..end],
                        INSERTED[next(INSERTED.len())],
                        &src[end..]
                    ),
                    _ => src[..end].to_owned(),
                };
                let label = format!("{} (mutation {kind} at {at})", path.display());
                if recovered(&text, &label) > 1 {
                    several += 1;
                }
                cases += 1;
            }
        }
        assert!(
            cases > 1500 && several > 0,
            "{cases} cases, {several} with several errors"
        );
    }

    #[test]
    fn recovery_resumes_at_the_next_declaration() {
        let cases: &[(&str, &[&str])] = &[
            // Two functions in error, and one that parses between them.
            (
                "contract A {\n    state total: uint = 0;\n    public fn add(n: uint): Result<bool, uint> {\n        total = total + ;\n        return ok(true);\n    }\n    readonly fn get_total(): uint { return total; }\n    public fn sub(n: uint): Result<bool, uint> {\n        total = total - n\n        return ok(true);\n    }\n}\n",
                &["4:25: expected an expression, found `;`", "10:9: expected `;`, found `return`"],
            ),
            // A declaration whose `;` is missing: the next one starts where the error is.
            (
                "contract A {\n    state x: uint = 0\n    public fn f(): uint { return ; }\n}\n",
                &["3:5: expected `;`, found `public`", "3:34: return expects a value: `return e;`. A function always returns a value, for example ok(true) or true"],
            ),
            // A function without its closing brace, then another function.
            (
                "contract A {\n    public fn f(): uint {\n        return 1;\n\n    public fn g(): uint { return ; }\n}\n",
                &["5:5: unreachable statement: return ends the block, expected `}`", "5:34: return expects a value: `return e;`. A function always returns a value, for example ok(true) or true"],
            ),
            // The error is on the `@` that starts the declaration: the parser goes past it.
            (
                "contract A {\n    @allow(unused-import)\n    type Fee = uint;\n    readonly fn f(): uint { return ; }\n}\n",
                &["2:5: `@allow(…)` is written before a function, a constant, a state variable, a map or a token, before a statement, before an import, or before `contract` for the whole contract", "4:36: return expects a value: `return e;`. A function always returns a value, for example ok(true) or true"],
            ),
            // `init {` starts a declaration (v0.18); a second one is refused, and `return` in it.
            (
                "contract A {\n    state x: uint = 0\n    init {\n        return 1;\n    }\n    init {\n        x = 1;\n    }\n}\n",
                &["3:5: expected `;`, found `init`", "4:9: `init` has no result, and `return` cannot leave it: to stop the deployment, `require(c, e);` or `x?` (the contract is then not created)", "6:5: a contract has one `init` block, at line 3: write these statements in it"],
            ),
            // A library.
            (
                "const A = ;\nconst B: uint = 1;\nstruct S { x: uint }\nconst C = 2 +;\n",
                &["1:11: expected an expression, found `;`", "4:14: expected an expression, found `;`"],
            ),
            // A lexical error ends the reading: what follows an unterminated string is not
            // reliable.
            (
                "contract A {\n    readonly fn f(): uint { return \"abc; }\n    readonly fn g(): uint { return ; }\n}\n",
                &["2:36: unterminated string"],
            ),
            // The points where the parser resumes start a line: a contract written on one line
            // gives its first error only.
            (
                "contract A { readonly fn f(): uint { return 1 } readonly fn g(): uint { return ; } }\n",
                &["1:47: expected `;`, found `}`"],
            ),
        ];
        for (src, expected) in cases {
            assert_eq!(all_errors(src), *expected, "{src}");
            recovered(src, src);
        }
    }

    #[test]
    fn recovery_keeps_one_error_per_position() {
        let mut p = Parser::new("contract A { }").expect("a token");
        let error = |message: &str| Error {
            at: 3,
            end: None,
            message: message.into(),
            ..Error::default()
        };
        p.keep(error("first"));
        p.keep(error("second"));
        assert_eq!(p.errors.len(), 1);
        assert_eq!(p.errors[0].message, "first");
    }
}
