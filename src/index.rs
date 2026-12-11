// The names of a source and what each designates (v0.14, step 14b-7): the index behind the hover,
// the go to definition and the document symbols of the language server (lsp.rs). A name is
// resolved as the lowering resolves it (`Lower::resolve`): the bindings in scope, then the
// definitions of the contract, a Lucid spelling by the key of its conversion, `@name` and
// backticks included, a constant copied for another one out of reach; a Rust test checks that
// both give the same declaration for every name of the repository that the lowering resolves.
// The index reads a module whose imports of files are resolved (the analysis) or not (a file read
// alone, a file with a syntax error), with the types of the checker or without them, and never
// fails: what it cannot resolve, it leaves out.
use crate::ast::*;
use crate::names;
use crate::typer::Typed;
use crate::types::Ty;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

// What a name designates.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    // A declaration of the file, by the position under which the lowering knows it: the name of
    // a definition, of a parameter or of a binding, the keyword of a struct, the form of a
    // definition of a `clarity` block, the local name of an import.
    Declared(At),
    // A file imported, by its path as written.
    File(String),
    // A name declared in an imported file: the path as written, the name there.
    Shared(String, String),
    // A contract, written `.coin` or `'ADDRESS.coin`, or by the name it is imported under.
    Contract(Deployed),
    // A definition of a contract, by its Clarity name: a function called, a trait imported.
    Member(Deployed, String),
    // The standard library: `root.member`, `.method`, `function`, or `clarity:name` for
    // `clarity::name` (`stdlib`).
    Std(String),
}

// A contract that a source names: its address when written, its Clarity name.
#[derive(Clone, Debug, PartialEq)]
pub struct Deployed {
    pub address: Option<String>,
    pub name: String,
}
impl Deployed {
    fn of(contract: &ContractRef) -> Self {
        Self {
            address: contract
                .address
                .as_ref()
                .map(|a| a.trim_start_matches('\'').to_owned()),
            name: crate::lower::unresolved(&contract.name),
        }
    }
}

// A name of the source, its range and what it designates.
#[derive(Clone, Debug)]
pub struct Use {
    pub at: At,
    pub end: At,
    pub target: Target,
}

// A declaration, as the hover shows it and the go to definition reaches it.
#[derive(Clone, Debug)]
pub struct Declared {
    // Its name in the file.
    pub at: At,
    pub end: At,
    // What it is, as Lucid writes it: `const`, `state`, `public fn`…, `parameter` or `binding`.
    pub kind: &'static str,
    pub name: String,
    // The Clarity name of a definition of the contract, by which another contract calls it.
    pub published: Option<String>,
    // Its type as Lucid writes it, when the checker gave it: `uint`, `(a: uint): bool`.
    pub ty: Option<String>,
    // Its doc comment.
    pub doc: Option<String>,
    // Where the go to definition leads rather than to the name: the declaration of a name
    // imported from a file, a contract imported by name, a trait of a contract.
    pub goes: Option<Target>,
    // The type of the value of a constant, a state variable, a parameter or a binding, or of the
    // result of a function, when the checker gave it: what the completion proposes after it
    // (v0.14, step 14b-8).
    pub value: Option<Ty>,
    // What a public or read-only function publishes, when it is not the type it declares.
    pub publishes: Option<Published>,
}

// The type that a public or read-only function publishes, when it is not the type it declares
// (v0.17, step 17c): Clarity infers the type of a function from its body, which can leave a side
// undetermined or a bound narrower than the one declared; that type is the interface of the
// contract, what Clarinet gives and what other contracts call.
#[derive(Clone, Debug)]
pub struct Published {
    // The signature as declared: `(amount: uint): Result<bool, uint>`.
    pub declared: String,
    // The type published, as Lucid writes it: `Result<bool, _>`.
    pub ty: String,
    // Why, in one line.
    pub why: String,
}

// A type that the editor shows inside the text (v0.17, step 17c): after the return type of a
// public or read-only function that publishes another type, or after the name of a `let` or a
// `const` written without a type.
#[derive(Clone, Debug)]
pub struct Hint {
    pub at: At,
    // `⇒ Result<bool, _>` after a return type, `: uint` after a name.
    pub label: String,
    // The explanation of a type published; `None` for a binding.
    pub why: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Index {
    // In the order of the text.
    pub uses: Vec<Use>,
    pub declared: BTreeMap<At, Declared>,
    // Where each parameter and each binding can be read: from its end, or the end of its `let`,
    // to the end of its block; by the key of its declaration.
    pub scopes: Vec<(At, At, At)>,
    // The types shown inside the text, in its order, when the checker gave them.
    pub hints: Vec<Hint>,
    // Where the keyword of `init { … }` stands (v0.18), which is not a name: its hover, and the
    // completion of `init` among the declarations of a contract that has none.
    pub init: Option<At>,
}
impl Index {
    // The innermost name at `offset`, its end included.
    pub fn at(&self, offset: At) -> Option<&Use> {
        self.uses
            .iter()
            .filter(|u| u.at <= offset && offset <= u.end)
            .min_by_key(|u| u.end - u.at)
    }
    // The declaration that `at` designates, imported ones followed by the caller.
    pub fn declaration(&self, at: At) -> Option<&Declared> {
        self.declared.get(&at)
    }
    // The parameters and the bindings that can be read at `offset`.
    pub fn locals(&self, offset: At) -> impl Iterator<Item = &Declared> {
        self.scopes
            .iter()
            .filter(move |(from, to, _)| *from <= offset && offset <= *to)
            .filter_map(|(_, _, key)| self.declared.get(key))
    }
    // The definitions of the file that an expression can name: its constants, state variables,
    // maps, tokens and functions, and those it imports.
    pub fn definitions(&self) -> impl Iterator<Item = &Declared> {
        self.declared.values().filter(|d| {
            matches!(
                d.kind,
                "const"
                    | "state"
                    | "map"
                    | "fungible"
                    | "nonfungible"
                    | "public fn"
                    | "readonly fn"
                    | "private fn"
                    | "contract"
                    | "import"
                    | "clarity"
            )
        })
    }
    // The definition of the contract that another contract calls `published`.
    pub fn published(&self, published: &str) -> Option<&Declared> {
        self.declared
            .values()
            .find(|d| d.published.as_deref() == Some(published))
    }
    // The index of a test file (v0.20), from that of its contract merged with it (`self`): its
    // names at their positions in it. A definition of the contract that it names is kept under a
    // key past the end of its text, leading to the contract `contract` of the project; one that
    // leads nowhere from there is left out.
    pub fn excerpt(&self, file: &TestFile, contract: &str) -> Index {
        let inside = |at: At| file.base <= at && at <= file.end;
        let past = file.end - file.base + 1;
        let moved = |key: At| -> Option<At> {
            if inside(key) {
                return Some(key - file.base);
            }
            let d = self.declared.get(&key)?;
            (d.goes.is_some() || d.published.is_some()).then_some(past + key)
        };
        let mut out = Index::default();
        for (key, d) in &self.declared {
            let Some(at) = moved(*key) else { continue };
            let mut d = d.clone();
            if inside(*key) {
                d.at -= file.base;
                d.end -= file.base;
            } else {
                d.at = at;
                d.end = at;
                let deployed = Deployed {
                    address: None,
                    name: contract.to_owned(),
                };
                d.goes = d
                    .goes
                    .or_else(|| Some(Target::Member(deployed, d.published.clone()?)));
            }
            out.declared.insert(at, d);
        }
        for u in self.uses.iter().filter(|u| inside(u.at)) {
            let target = match &u.target {
                Target::Declared(key) => match moved(*key) {
                    Some(at) => Target::Declared(at),
                    None => continue,
                },
                other => other.clone(),
            };
            out.uses.push(Use {
                at: u.at - file.base,
                end: u.end - file.base,
                target,
            });
        }
        for (from, to, key) in &self.scopes {
            if inside(*key) {
                out.scopes
                    .push((from - file.base, to - file.base, key - file.base));
            }
        }
        for h in self.hints.iter().filter(|h| inside(h.at)) {
            out.hints.push(Hint {
                at: h.at - file.base,
                ..h.clone()
            });
        }
        out
    }
}

// A definition of the contract, under its published name, as `Lower::define` records it.
struct Global {
    at: At,
    // The Lucid spelling a reference repeats; `None` for a definition of a `clarity` block.
    lucid: Option<String>,
    // A constant copied because an imported one uses it: out of reach of the source.
    hidden: bool,
}
// A parameter or a binding, under the key of its spelling: its spelling, its published name, its
// position.
type Locals = BTreeMap<String, (String, String, At)>;

struct Walker<'a> {
    src: &'a str,
    typed: Option<&'a Typed>,
    // Where the return type of each function ends (`Module::results`).
    results: &'a [(At, At)],
    globals: BTreeMap<String, Global>,
    renamed: BTreeMap<String, String>,
    types: BTreeMap<String, At>,
    out: Index,
}

// The index of `module`, with the types of `typed` when the checker ran on it.
pub fn index(module: &Module, typed: Option<&Typed>) -> Index {
    let mut w = Walker {
        src: &module.source,
        typed,
        results: &module.results,
        globals: BTreeMap::new(),
        renamed: BTreeMap::new(),
        types: BTreeMap::new(),
        out: Index::default(),
    };
    for d in &module.decls {
        w.declaration(module, d);
    }
    if !module.resolved {
        w.imported(module);
    }
    for import in &module.imports {
        w.import(import);
    }
    for n in &module.types {
        w.type_name(n);
    }
    for d in module.decls.iter().filter(|d| d.origin == Origin::Source) {
        w.body(d);
    }
    let mut out = w.out;
    out.init = module
        .decls
        .iter()
        .find(|d| d.origin == Origin::Source && matches!(d.kind, DeclKind::Init(_)))
        .map(|d| d.at);
    out.hints.sort_by_key(|h| h.at);
    out.uses.sort_by_key(|u| (u.at, u.end));
    out.uses
        .dedup_by(|a, b| a.at == b.at && a.end == b.end && a.target == b.target);
    out
}

impl Walker<'_> {
    fn push(&mut self, at: At, end: At, target: Target) {
        if at < end && end <= self.src.len() {
            self.out.uses.push(Use { at, end, target });
        }
    }
    // A definition, as `Lower::define` records it: its published name free, the key of its
    // spelling when `@name` publishes another one. The first one stays (a second is an error).
    fn define(&mut self, n: Option<&Name>, at: At, published: String, lucid: Option<String>) {
        if self.globals.contains_key(&published) {
            return;
        }
        if let Some(key) = n.map(Name::key).filter(|key| *key != published) {
            self.renamed.entry(key).or_insert_with(|| published.clone());
        }
        let hidden = false;
        self.globals.insert(published, Global { at, lucid, hidden });
    }
    fn declare(&mut self, n: &Name, verbatim: bool) {
        let published = if verbatim {
            n.text.clone()
        } else {
            n.clarity()
        };
        let renamed = (!verbatim).then_some(n);
        self.define(renamed, n.at, published, Some(n.text.clone()));
    }
    fn record(&mut self, key: At, at: At, end: At, kind: &'static str, name: &str, d: &Decl) {
        use DeclKind::*;
        let published = match &d.kind {
            Const(n, ..) | State(n, ..) | Map(n, ..) | Ft(n, _) | Nft(n, _) | Fn(_, n, ..) => {
                (d.origin == Origin::Source).then(|| n.clarity())
            }
            Native(_) => Some(name.to_owned()),
            _ => None,
        };
        let ty = match (&d.kind, self.typed) {
            (DeclKind::Const(n, ..), Some(typed))
            | (DeclKind::State(n, ..), Some(typed))
            | (DeclKind::Map(n, ..), Some(typed))
            | (DeclKind::Ft(n, _), Some(typed))
            | (DeclKind::Nft(n, _), Some(typed))
            | (DeclKind::Fn(_, n, ..), Some(typed)) => typed.declared.get(&n.clarity()).cloned(),
            _ => None,
        };
        let value = match (&d.kind, self.typed) {
            (Const(n, ..) | State(n, ..) | Fn(_, n, ..), Some(typed)) => {
                typed.values.get(&n.clarity()).cloned()
            }
            _ => None,
        };
        // A public or read-only function of the file: the type it publishes, when it is another
        // one, and its hint after the return type.
        let publishes = match (&d.kind, self.typed) {
            (Fn(visibility, n, ..), Some(typed))
                if visibility != "private" && d.origin == Origin::Source =>
            {
                let key = n.clarity();
                let signature = typed.written.get(&key);
                match (typed.returns.get(&key), signature, typed.values.get(&key)) {
                    (Some(declared), Some(signature), Some(found)) => {
                        published_type(declared, found).map(|(ty, why)| Published {
                            declared: signature.clone(),
                            ty,
                            why,
                        })
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        if let (Some(p), Fn(_, n, ..)) = (&publishes, &d.kind) {
            if let Some(&(_, end)) = self.results.iter().find(|(at, _)| *at == n.at) {
                self.hint(end, format!("⇒ {}", p.ty), Some(p.why.clone()));
            }
        }
        let doc = d.doc.as_ref().map(|doc| {
            doc.lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        });
        self.out.declared.insert(
            key,
            Declared {
                at,
                end,
                kind,
                name: name.to_owned(),
                published,
                ty,
                doc,
                goes: None,
                value,
                publishes,
            },
        );
        if d.origin == Origin::Source && at < end {
            self.push(at, end, Target::Declared(key));
        }
    }
    // A declaration of the module: in the definitions, and in the index.
    fn declaration(&mut self, module: &Module, d: &Decl) {
        use DeclKind::*;
        let hidden = matches!(d.origin, Origin::Hidden { .. });
        match &d.kind {
            Const(n, ..)
            | State(n, ..)
            | Map(n, ..)
            | Ft(n, _)
            | Nft(n, _)
            | Fn(_, n, ..)
            | Trait(n, _)
            | Contract(n, _) => {
                self.declare(n, false);
                if hidden {
                    if let Some(g) = self.globals.get_mut(&n.clarity()) {
                        g.hidden = true;
                    }
                    return;
                }
                let kind = match &d.kind {
                    Const(..) => "const",
                    State(..) => "state",
                    Map(..) => "map",
                    Ft(..) => "fungible",
                    Nft(..) => "nonfungible",
                    Fn(visibility, ..) => match visibility.as_str() {
                        "public" => "public fn",
                        "readonly" => "readonly fn",
                        _ => "private fn",
                    },
                    Trait(..) => "trait",
                    _ => "contract",
                };
                self.record(n.at, n.at, n.end(), kind, &n.text, d);
            }
            Use(n, _) => {
                self.declare(n, true);
                self.record(n.at, n.at, n.end(), "trait", &n.text, d);
            }
            Struct(name, _) => {
                self.types.entry(name.clone()).or_insert(d.at);
                let at = self.name_after(d.at, name);
                self.record(d.at, at, at + name.len(), "struct", name, d);
            }
            Alias(n, _) => {
                self.types.entry(n.text.clone()).or_insert(n.at);
                self.record(n.at, n.at, n.end(), "type", &n.text, d);
            }
            Native(forms) => {
                for f in forms {
                    let Some(arg) = f.items.get(1) else { continue };
                    let named = match f.head() {
                        "define-constant"
                        | "define-data-var"
                        | "define-map"
                        | "define-trait"
                        | "define-fungible-token"
                        | "define-non-fungible-token"
                        | "use-trait" => arg,
                        "define-public" | "define-private" | "define-read-only" => {
                            let Some(n) = arg.items.first() else { continue };
                            n
                        }
                        _ => continue,
                    };
                    self.define(None, f.at, named.text.clone(), None);
                    let end = named.at + named.text.len();
                    self.record(f.at, named.at, end, "clarity", &named.text, d);
                }
            }
            // A property or an invariant of a test file (v0.20): no name of the scope.
            Property(n, ..) => self.record(n.at, n.at, n.end(), "property", &n.text, d),
            Invariant(n, _) => self.record(n.at, n.at, n.end(), "invariant", &n.text, d),
            Implements(_) | Init(_) => {}
        }
        // An imported declaration leads to where it is declared.
        if let Origin::Imported { at, .. } = &d.origin {
            let goes = match &d.kind {
                Contract(_, contract) => Some(Target::Contract(Deployed::of(contract))),
                Use(_, path) => Some(Target::Member(
                    Deployed::of(&path.contract),
                    crate::lower::unresolved(&path.name),
                )),
                _ => module.imports.iter().find_map(|i| {
                    let Source::File(_, path) = &i.from else {
                        return None;
                    };
                    let item = i.items.iter().find(|item| item.local().at == *at)?;
                    Some(Target::Shared(path.clone(), item.name.text.clone()))
                }),
            };
            let key = match &d.kind {
                Struct(..) => d.at,
                Const(n, ..) | Alias(n, _) | Contract(n, _) | Use(n, _) => n.at,
                _ => return,
            };
            if let Some(declared) = self.out.declared.get_mut(&key) {
                declared.goes = goes;
            }
        }
    }
    // The names that a file not resolved imports from files: what the analysis declares for them,
    // a constant or a type, by their local name.
    fn imported(&mut self, module: &Module) {
        for import in &module.imports {
            let Source::File(_, path) = &import.from else {
                continue;
            };
            for item in &import.items {
                let local = item.local();
                self.define(Some(local), local.at, local.key(), Some(local.text.clone()));
                self.types.entry(local.text.clone()).or_insert(local.at);
                self.out.declared.insert(
                    local.at,
                    Declared {
                        at: local.at,
                        end: local.end(),
                        kind: "import",
                        name: local.text.clone(),
                        published: None,
                        ty: None,
                        doc: None,
                        goes: Some(Target::Shared(path.clone(), item.name.text.clone())),
                        value: None,
                        publishes: None,
                    },
                );
            }
        }
    }
    // An import: its path, the contract, and each name it imports.
    fn import(&mut self, import: &Import) {
        match &import.from {
            Source::File(at, path) => {
                self.push(*at, at + path.len() + 2, Target::File(path.clone()));
                for item in &import.items {
                    let target = Target::Shared(path.clone(), item.name.text.clone());
                    self.push(item.name.at, item.name.end(), target.clone());
                    if let Some(alias) = &item.alias {
                        self.push(alias.at, alias.end(), target);
                    }
                }
            }
            Source::Contract(contract) => {
                let n = &contract.name;
                self.push(n.at, n.end(), Target::Contract(Deployed::of(contract)));
                if let Some(binding) = &import.binding {
                    let target = Target::Contract(Deployed::of(contract));
                    self.push(binding.at, binding.end(), target);
                }
                for item in &import.items {
                    let member = crate::lower::unresolved(&item.name);
                    let target = Target::Member(Deployed::of(contract), member);
                    self.push(item.name.at, item.name.end(), target.clone());
                    if let Some(alias) = &item.alias {
                        self.push(alias.at, alias.end(), target);
                    }
                }
            }
        }
    }
    // A type name: a struct or an alias of the file, or a trait (`Trait<I>`), as the lowering
    // finds it (`Lower::trait_named`).
    fn type_name(&mut self, n: &Name) {
        let declared = match self.types.get(&n.text) {
            Some(&at) if !n.exact => Some(at),
            _ => match self.globals.get(&n.text) {
                Some(g) if !n.exact && g.lucid.as_deref() == Some(n.text.as_str()) => Some(g.at),
                _ => self.resolve(n, &Locals::new()),
            },
        };
        if let Some(at) = declared {
            self.push(n.at, n.end(), Target::Declared(at));
        }
    }
    // Where `name` is written after the keyword at `at`.
    fn name_after(&self, at: At, name: &str) -> At {
        let from = (at + 1).min(self.src.len());
        self.src
            .get(from..)
            .and_then(|rest| rest.find(name))
            .map_or(at, |i| from + i)
    }

    // What `n` designates, as `Lower::resolve` finds it, when it does without an error.
    fn resolve(&self, n: &Name, locals: &Locals) -> Option<At> {
        if n.exact {
            if locals
                .values()
                .any(|(_, published, _)| *published == n.text)
            {
                return None;
            }
            let g = self.globals.get(&n.text)?;
            return g.lucid.is_none().then_some(g.at);
        }
        if names::capital(&n.text) {
            return None;
        }
        let key = n.key();
        if let Some((source, _, at)) = locals.get(&key) {
            return (*source == n.text && !n.ignored()).then_some(*at);
        }
        let published = self.renamed.get(&key).unwrap_or(&key);
        let g = self.globals.get(published)?;
        if g.hidden || g.lucid.as_ref().is_some_and(|lucid| *lucid != n.text) {
            return None;
        }
        Some(g.at)
    }
    // A parameter or a binding, read from `from` to `to`: in scope after it, and in the index.
    // `_` binds nothing.
    fn bind(&mut self, locals: &mut Locals, n: &Name, kind: &'static str, (from, to): (At, At)) {
        if n.placeholder() {
            return;
        }
        locals.insert(n.key(), (n.text.clone(), n.clarity(), n.at));
        self.out.scopes.push((from, to, n.at));
        let value = self
            .typed
            .map(|typed| typed.binding(n).clone())
            .filter(|ty| !matches!(ty, Ty::Unknown));
        let ty = value.as_ref().map(Ty::to_string);
        self.out.declared.insert(
            n.at,
            Declared {
                at: n.at,
                end: n.end(),
                kind,
                name: n.text.clone(),
                published: None,
                ty,
                doc: None,
                goes: None,
                value,
                publishes: None,
            },
        );
        self.push(n.at, n.end(), Target::Declared(n.at));
    }
    // A type shown inside the text, when it is in the text.
    fn hint(&mut self, at: At, label: String, why: Option<String>) {
        if at <= self.src.len() && self.src.is_char_boundary(at) {
            self.out.hints.push(Hint { at, label, why });
        }
    }
    // The type of a `let` or a `const` written without one, after its name, when the checker
    // gave it.
    fn inferred(&mut self, n: &Name, ty: Option<&Ty>) {
        if let Some(ty) = ty.filter(|ty| !ty.is_unknown() && !n.placeholder()) {
            self.hint(n.end(), format!(": {}", written(ty)), None);
        }
    }
    // Where a block ends: just after its `}`, the first one after what it holds; at the end of
    // what it holds for an arm written without braces.
    fn block_end(&self, b: &Block) -> At {
        let end = b
            .stmts
            .iter()
            .map(|s| self.statement_end(s))
            .fold(b.tail.end, At::max);
        let rest = self.src.get(end..).unwrap_or("");
        let mut chars = rest.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '}' => return end + i + 1,
                ';' => {}
                c if c.is_whitespace() => {}
                '/' if rest[i..].starts_with("//") => {
                    while chars.next_if(|(_, c)| *c != '\n').is_some() {}
                }
                _ => break,
            }
        }
        end
    }
    fn statement_end(&self, s: &Stmt) -> At {
        match s {
            Stmt::Let(_, _, _, e) | Stmt::Eval(e) | Stmt::Store(_, _, _, e) => e.end,
            Stmt::Require(_, _, thrown) => thrown.end,
            Stmt::Check(_, _, test) => test.end,
            Stmt::If(cond) => self.cond_end(cond),
        }
    }
    fn cond_end(&self, c: &Cond) -> At {
        match &c.otherwise {
            Some(Else::If(next)) => self.cond_end(next),
            Some(Else::Block(b)) => self.block_end(b),
            None => self.block_end(&c.then),
        }
    }
    // The body of a declaration of the source.
    fn body(&mut self, d: &Decl) {
        use DeclKind::*;
        let none = Locals::new();
        match &d.kind {
            Const(n, annotation, e) => {
                if annotation.is_none() {
                    let ty = self.typed.and_then(|typed| typed.values.get(&n.clarity()));
                    self.inferred(n, ty);
                }
                self.expr(e, &none);
            }
            State(_, _, e) | Ft(_, Some(e)) => self.expr(e, &none),
            Fn(_, _, params, _, body) => {
                let mut locals = Locals::new();
                for (n, _) in params {
                    self.bind(&mut locals, n, "parameter", (n.end(), d.end));
                }
                self.block(body, &locals);
            }
            // The code run at deployment (v0.18), which binds no parameter.
            Init(body) | Invariant(_, body) => self.block(body, &none),
            Property(_, params, body) => {
                let mut locals = Locals::new();
                for (n, _) in params {
                    self.bind(&mut locals, n, "parameter", (n.end(), d.end));
                }
                self.block(body, &locals);
            }
            _ => {}
        }
    }
    fn block(&mut self, b: &Block, locals: &Locals) {
        let mut locals = locals.clone();
        let end = self.block_end(b);
        for s in &b.stmts {
            match s {
                Stmt::Let(_, n, annotation, e) => {
                    self.expr(e, &locals);
                    self.bind(&mut locals, n, "binding", (e.end, end));
                    if annotation.is_none() {
                        self.inferred(n, self.typed.map(|typed| typed.binding(n)));
                    }
                }
                Stmt::Store(_, place, _, value) => {
                    self.expr(place, &locals);
                    self.expr(value, &locals);
                }
                Stmt::Require(_, test, thrown) => {
                    self.expr(test, &locals);
                    self.expr(thrown, &locals);
                }
                Stmt::If(cond) => self.cond(cond, &locals),
                Stmt::Eval(e) => self.expr(e, &locals),
                // `assume` and `assert` of a property (v0.20), words of a test file.
                Stmt::Check(at, check, e) => {
                    let word = check.word();
                    self.push(*at, at + word.len(), Target::Std(word.to_owned()));
                    self.expr(e, &locals);
                }
            }
        }
        self.expr(&b.tail, &locals);
    }
    fn cond(&mut self, c: &Cond, locals: &Locals) {
        let (mut first, mut second) = (locals.clone(), locals.clone());
        match &c.test {
            Test::Bool(e) => self.expr(e, locals),
            Test::Let {
                binding,
                subject,
                other,
                ..
            } => {
                self.expr(subject, locals);
                let then = (binding.end(), self.block_end(&c.then));
                self.bind(&mut first, binding, "binding", then);
                if let Some(other) = other {
                    let to = match &c.otherwise {
                        Some(Else::Block(b)) => self.block_end(b),
                        Some(Else::If(next)) => self.cond_end(next),
                        None => other.end(),
                    };
                    self.bind(&mut second, other, "binding", (other.end(), to));
                }
            }
        }
        self.block(&c.then, &first);
        match &c.otherwise {
            Some(Else::If(next)) => self.cond(next, &second),
            Some(Else::Block(b)) => self.block(b, &second),
            None => {}
        }
    }
    fn arm(&mut self, arm: &BoundArm, locals: &Locals) {
        let mut locals = locals.clone();
        let scope = (arm.name.end(), self.block_end(&arm.body));
        self.bind(&mut locals, &arm.name, "binding", scope);
        self.block(&arm.body, &locals);
    }
    // A name read: its declaration, or the standard library when it names a function there.
    fn name(&mut self, n: &Name, locals: &Locals, called: bool) {
        match self.resolve(n, locals) {
            Some(at) => self.push(n.at, n.end(), Target::Declared(at)),
            None if called && !n.exact => self.push(n.at, n.end(), Target::Std(n.text.clone())),
            None => {}
        }
    }
    // `base.member`: a definition of a contract, a member of a root, a method of a value when it
    // is called; a field otherwise, which the index leaves out.
    fn member(&mut self, base: &Expr, member: &Name, locals: &Locals, called: bool) {
        self.expr(base, locals);
        let target = match &base.kind {
            ExprKind::Path(contract) => Some(Target::Member(
                Deployed::of(contract),
                crate::lower::unresolved(member),
            )),
            ExprKind::Namespace(root) => Some(Target::Std(format!("{root}.{}", member.text))),
            _ if called => Some(Target::Std(format!(".{}", member.text))),
            _ => None,
        };
        if let Some(target) = target {
            self.push(member.at, member.end(), target);
        }
    }
    fn expr(&mut self, e: &Expr, locals: &Locals) {
        use ExprKind::*;
        match &e.kind {
            Name(n) => self.name(n, locals, false),
            Path(contract) => self.push(e.at, e.end, Target::Contract(Deployed::of(contract))),
            Intrinsic(name) => self.push(e.at, e.end, Target::Std(format!("clarity:{name}"))),
            Member(base, member) => self.member(base, member, locals, false),
            Call(target, args) => {
                match &target.kind {
                    Name(n) => self.name(n, locals, true),
                    Member(base, member) => self.member(base, member, locals, true),
                    _ => self.expr(target, locals),
                }
                for a in args {
                    self.expr(a, locals);
                }
            }
            Index(a, b) | Binary(_, a, b) | Unwrap(a, b) => {
                self.expr(a, locals);
                self.expr(b, locals);
            }
            Unary(_, x) | Try(x) | Force(x) | Decode(_, x) => self.expr(x, locals),
            List(items) => {
                for x in items {
                    self.expr(x, locals);
                }
            }
            Branch(test, then, otherwise) => {
                self.expr(test, locals);
                self.block(then, locals);
                self.block(otherwise, locals);
            }
            Match(subject, arms, _) => {
                self.expr(subject, locals);
                match &**arms {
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
            Tuple(fields) => {
                for (_, x) in fields {
                    self.expr(x, locals);
                }
            }
            Spread(base, fields, _) => {
                self.expr(base, locals);
                for (_, x) in fields {
                    self.expr(x, locals);
                }
            }
            Assets(scope) => {
                if let Some(owner) = &scope.owner {
                    self.expr(owner, locals);
                }
                for allowance in &scope.allowances {
                    for x in allowance.args.iter().flatten() {
                        self.expr(x, locals);
                    }
                }
                self.block(&scope.body, locals);
            }
            Namespace(_) | Literal(_) | Native(..) => {}
        }
    }
}

// The entries of the registry of Clarity (src/primitives.json) that `key` names (`Target::Std`):
// a member of a root (`stx.transfer`), a method (`.sha256`), a function (`ok`), or a Clarity
// name after `clarity::`. Those removed from Clarity are left out.
pub fn stdlib(key: &str) -> Vec<&'static Value> {
    static REGISTRY: OnceLock<Value> = OnceLock::new();
    let registry = REGISTRY.get_or_init(|| {
        serde_json::from_str(include_str!("primitives.json")).expect("bundled registry")
    });
    let after = |text: &str, at: usize| {
        text[at..]
            .chars()
            .next()
            .is_none_or(|c| matches!(c, '(' | '<' | ' '))
    };
    let named = |lucid: &str| -> bool {
        if let Some(method) = key.strip_prefix('.') {
            let dotted = format!(".{method}");
            return lucid.match_indices(&dotted).any(|(i, _)| {
                let receiver = lucid[..i].rsplit([' ', '(']).next().unwrap_or("");
                after(lucid, i + dotted.len())
                    && !receiver.is_empty()
                    && !receiver.starts_with('.')
                    && !ROOTS.contains(&receiver)
            });
        }
        lucid.starts_with(key) && after(lucid, key.len())
    };
    registry["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["removed_in"].is_null())
        .filter(|entry| match key.strip_prefix("clarity:") {
            Some(clarity) => entry["clarity_name"] == clarity,
            None => entry["lucid_name"].as_str().is_some_and(named),
        })
        .collect()
}

// How the type that a function publishes, `found`, differs from the one it declares (v0.17, step
// 17c): the type published, as Lucid writes it, and why, from the parts that differ; `None` when
// both publish the same type, or when what the checker leaves to Clarinet may make them so. The
// type published is the one of the interface that the checker infers (`Typed::interface`), which
// `tests/oracle.mjs` compares with Clarinet's.
fn published_type(declared: &Ty, found: &Ty) -> Option<(String, String)> {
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
fn written(ty: &Ty) -> String {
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

// A declaration of the outline of a file (document symbols): its name, its kind, its range and
// that of its name, the members it holds.
pub struct Symbol {
    pub name: String,
    pub kind: &'static str,
    pub detail: Option<String>,
    pub range: (At, At),
    pub selection: (At, At),
    pub children: Vec<Symbol>,
}

// The outline of a module: the contract and its declarations, or the declarations of a module
// without `contract`; a struct with its fields, a trait with its methods.
pub fn symbols(module: &Module) -> Vec<Symbol> {
    use DeclKind::*;
    let src: &str = &module.source;
    let symbol = |n: &Name, kind: &'static str, d: &Decl, children: Vec<Symbol>| Symbol {
        name: n.text.clone(),
        kind,
        detail: None,
        range: (d.at, d.end.max(n.end())),
        selection: (n.at, n.end()),
        children,
    };
    let member = |n: &Name, kind: &'static str| Symbol {
        name: n.text.clone(),
        kind,
        detail: None,
        range: (n.at, n.end()),
        selection: (n.at, n.end()),
        children: vec![],
    };
    let mut out = vec![];
    for d in module.decls.iter().filter(|d| d.origin == Origin::Source) {
        let made = match &d.kind {
            Const(n, ..) => symbol(n, "const", d, vec![]),
            State(n, ..) => symbol(n, "state", d, vec![]),
            Map(n, ..) => symbol(n, "map", d, vec![]),
            Ft(n, _) => symbol(n, "fungible", d, vec![]),
            Nft(n, _) => symbol(n, "nonfungible", d, vec![]),
            Fn(visibility, n, ..) => Symbol {
                detail: Some(visibility.clone()),
                ..symbol(n, "fn", d, vec![])
            },
            Alias(n, _) => symbol(n, "type", d, vec![]),
            Trait(n, methods) => {
                let children = methods.iter().map(|(m, ..)| member(m, "method")).collect();
                symbol(n, "trait", d, children)
            }
            Struct(name, fields) => {
                let from = (d.at + 1).min(src.len());
                let at = src[from..].find(name.as_str()).map_or(d.at, |i| from + i);
                let n = Name::new(at, name.clone(), false);
                let children = fields.iter().map(|(f, _)| member(f, "field")).collect();
                symbol(&n, "struct", d, children)
            }
            // The code run at deployment (v0.18), named by its keyword.
            Init(_) => Symbol {
                detail: Some("at deployment".to_owned()),
                ..symbol(&Name::new(d.at, "init", false), "init", d, vec![])
            },
            // A property and an invariant of a test file (v0.20).
            Property(n, ..) => symbol(n, "property", d, vec![]),
            Invariant(n, _) => symbol(n, "invariant", d, vec![]),
            _ => continue,
        };
        out.push(made);
    }
    if module.library {
        return out;
    }
    let n = &module.name;
    let end = src.trim_end().len().max(n.end());
    vec![Symbol {
        name: n.text.clone(),
        kind: if module.tests.is_some() {
            "test"
        } else {
            "contract"
        },
        detail: None,
        range: (n.at, end),
        selection: (n.at, n.end()),
        children: out,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{self, Analysed};
    use crate::diagnostics::Stage;
    use crate::modules::Modules;
    use crate::Parsed;
    use std::path::{Path, PathBuf};

    // The manifests of the repository: that of its root, and those of examples/, corpus/ and
    // tests/.
    fn manifests() -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
                .expect("a folder")
                .map(|e| e.expect("an entry").path())
                .collect();
            entries.sort();
            for path in entries {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if path.is_dir() && !matches!(name, "node_modules" | "build" | "target") {
                    walk(&path, out);
                } else if name == "lucid.json" {
                    out.push(path);
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut out = vec![root.join("lucid.json")];
        for dir in ["examples", "corpus", "tests"] {
            walk(&root.join(dir), &mut out);
        }
        out
    }
    // The contracts of the repository through the analysis: each project, then each source
    // alone with the dependencies of its `// --dep` lines.
    fn analysed() -> Vec<Analysed> {
        let mut out = vec![];
        for manifest in manifests() {
            let text = std::fs::read_to_string(&manifest).expect("a manifest");
            let Ok(setup) = crate::project::setup(&manifest, &text, None, false) else {
                continue;
            };
            let mut modules = Modules::default();
            let parsed: Vec<Parsed> = crate::project::read(&setup, &mut modules)
                .into_iter()
                .flatten()
                .collect();
            let (deps, version) = (&setup.deps, setup.version);
            if let Ok(found) =
                analysis::analyse(parsed, &[], deps, version, Some(&setup), &modules.sources)
            {
                out.extend(found);
            }
        }
        for path in crate::fmt::tests::sources() {
            let source = std::fs::read_to_string(&path).expect("a source");
            let dir = path.parent().expect("a folder");
            let deps: Vec<(String, PathBuf)> = source
                .lines()
                .filter_map(|l| l.strip_prefix("// --dep "))
                .filter_map(|d| d.trim().split_once('='))
                .map(|(name, file)| (name.to_owned(), dir.join(file)))
                .collect();
            let mut modules = Modules::default();
            let Ok(parsed) = Parsed::load(path.clone(), None, &mut modules, Stage::Cli) else {
                continue;
            };
            if let Ok(found) =
                analysis::analyse(vec![parsed], &[], &deps, 7, None, &modules.sources)
            {
                out.extend(found);
            }
        }
        out
    }

    // Every name that the lowering resolves, in every contract of the repository that it lowers,
    // is resolved by the index to the same declaration.
    #[test]
    fn the_index_resolves_every_name_as_the_lowering() {
        let (mut contracts, mut compared, mut indexed, mut owned, mut typenames) = (0, 0, 0, 0, 0);
        let mut files = std::collections::BTreeSet::new();
        let (mut differences, mut beyond) = (vec![], vec![]);
        for a in analysed() {
            let Some(built) = &a.built else { continue };
            contracts += 1;
            files.insert(a.path.clone());
            let index = index(&a.module, Some(&a.typed));
            declared(&index, &a.source);
            let found: BTreeMap<At, At> = index
                .uses
                .iter()
                .filter_map(|u| match u.target {
                    Target::Declared(at) => Some((u.at, at)),
                    _ => None,
                })
                .collect();
            for &(name, declared) in &built.resolved {
                compared += 1;
                if found.get(&name) != Some(&declared) {
                    let p = crate::diagnostics::Position::of(&a.source, name);
                    differences.push(format!(
                        "{}:{}:{}: {:?} for {declared}",
                        a.path.display(),
                        p.line,
                        p.column,
                        found.get(&name)
                    ));
                }
            }
            indexed += found.len();
            // The names of the index that the lowering does not resolve: the declarations
            // themselves, and the type names, which it finds by their spelling.
            let lowered: BTreeMap<At, At> = built.resolved.iter().copied().collect();
            let types: std::collections::BTreeSet<At> =
                a.module.types.iter().map(|n| n.at).collect();
            for (&name, &declared) in &found {
                let own = index.declaration(declared).is_some_and(|d| d.at == name);
                owned += usize::from(own);
                typenames += usize::from(!own && types.contains(&name));
                if !own && !types.contains(&name) && !lowered.contains_key(&name) {
                    let p = crate::diagnostics::Position::of(&a.source, name);
                    beyond.push(format!("{}:{}:{}", a.path.display(), p.line, p.column));
                }
            }
        }
        eprintln!(
            "index: {contracts} contracts lowered ({} files), {compared} names resolved by the \
             lowering, {} the same in the index; {indexed} names of the index designate a \
             declaration: those, {owned} declarations and {typenames} type names",
            files.len(),
            compared - differences.len()
        );
        assert!(differences.is_empty(), "{}", differences.join("\n"));
        assert!(beyond.is_empty(), "{}", beyond.join("\n"));
        assert!(contracts > 100 && compared > 5000, "{contracts} {compared}");
    }

    // The hints of the repository's contracts (v0.17, step 17c): a published type after the
    // return type of a public or read-only function, the body's `{` next; a binding's type after
    // its name, `=` next; the published type the one of the interface, and another than the type
    // declared.
    #[test]
    fn hints_stand_after_a_return_type_or_a_name() {
        let (mut functions, mut published, mut bindings) = (0, 0, 0);
        let (mut unknown, mut bounded, mut constants) = (0, 0, 0);
        let mut files = std::collections::BTreeSet::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
        for a in analysed() {
            if a.built.is_none() || !seen.insert(a.path.clone()) {
                continue;
            }
            files.insert(a.path.clone());
            let index = index(&a.module, Some(&a.typed));
            let functions_of = a.typed.interface["functions"].as_array().unwrap();
            for d in a.module.decls.iter().filter(|d| d.origin == Origin::Source) {
                let DeclKind::Fn(visibility, n, ..) = &d.kind else {
                    continue;
                };
                if visibility == "private" {
                    continue;
                }
                functions += 1;
                let declared = index.declaration(n.at).expect("a declaration");
                let Some(p) = &declared.publishes else {
                    continue;
                };
                published += 1;
                // The type of the interface, which Clarinet gives.
                let key = n.clarity();
                let entry = functions_of.iter().find(|f| f["name"] == key).unwrap();
                let found = &a.typed.values[&key];
                assert_eq!(entry["outputs"]["type"], crate::types::interface(found));
                let declared_ty = &a.typed.returns[&key];
                assert_ne!(
                    crate::types::interface(declared_ty),
                    entry["outputs"]["type"],
                    "{key}"
                );
                // The functions by what makes the difference, one function under several.
                let kinds = ["never constructed", "narrower", "always empty"];
                for kind in kinds.iter().filter(|kind| p.why.contains(*kind)) {
                    *reasons.entry(kind.to_string()).or_default() += 1;
                }
                if !kinds.iter().any(|kind| p.why.contains(kind)) {
                    *reasons.entry(p.why.clone()).or_default() += 1;
                }
                let (_, end) = *a.module.results.iter().find(|(at, _)| *at == n.at).unwrap();
                let hint = index.hints.iter().find(|h| h.at == end).expect("a hint");
                assert_eq!(hint.label, format!("⇒ {}", p.ty));
                assert!(a.source[end..].trim_start().starts_with('{'), "{key}");
                assert!(!a.source[..end].ends_with(char::is_whitespace), "{key}");
            }
            for h in index.hints.iter().filter(|h| h.why.is_none()) {
                bindings += 1;
                let rest = a.source[h.at..].trim_start();
                assert!(rest.starts_with('='), "{}: {}", a.path.display(), h.at);
                assert!(h.label.starts_with(": "), "{}", h.label);
                unknown += usize::from(h.label.contains('…'));
                bounded += usize::from(h.label.contains('≤'));
                let before =
                    a.source[..h.at].trim_end_matches(|c: char| c == '_' || c.is_alphanumeric());
                constants += usize::from(before.trim_end().ends_with("const"));
            }
        }
        eprintln!(
            "hints: {} files; {functions} public or read-only functions, {published} publish \
             another type ({reasons:?}); {bindings} bindings ({constants} constants, {unknown} \
             with a part left to Clarinet, {bounded} bounded)",
            files.len()
        );
        assert!(functions > 500 && published > 0 && bindings > 500);
    }

    // Every name of an index designates a declaration that it holds, within the text.
    fn declared(index: &Index, text: &str) {
        for u in &index.uses {
            assert!(u.at < u.end && u.end <= text.len());
            if let Target::Declared(at) = u.target {
                let d = index.declaration(at).expect("a declaration");
                assert!(d.at <= d.end && d.end <= text.len());
            }
        }
    }

    // Whatever the text, the index and the outline are read: every source of the repository,
    // and each cut at a third, at the half and at two thirds of it, as an editor holds a source
    // while it is typed.
    #[test]
    fn the_index_reads_any_text() {
        let mut read = 0;
        for path in crate::fmt::tests::sources() {
            let source = std::fs::read_to_string(&path).expect("a source");
            let cut = |at: usize| {
                let mut at = at.min(source.len());
                while !source.is_char_boundary(at) {
                    at -= 1;
                }
                &source[..at]
            };
            let n = source.len();
            for text in [&source[..], cut(n / 3), cut(n / 2), cut(2 * n / 3)] {
                if let Some(module) = crate::parser::Parser::parse_partial(text).0 {
                    declared(&index(&module, None), text);
                    for s in symbols(&module) {
                        assert!(s.selection.0 >= s.range.0 && s.range.1 <= text.len());
                    }
                    read += 1;
                }
            }
        }
        assert!(read > 1500, "{read}");
    }
}
