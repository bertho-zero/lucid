// Imports of files (v0.12). Any `.luc` file is a module: it shares its structs and its pure
// constants with the files that import them, `import { Quote, ERR_X } from "./Sale.luc";`.
// A file without `contract` (a library) holds only these; a contract file shares them too.
// Functions, state, maps, tokens and traits are never imported from a file: they belong to a
// deployed contract, imported by its name (`import coin from .clarity_coin;`, parser.rs).
use crate::diagnostics::Stage;
use crate::docs::{self, Mode};
use crate::{ast::*, diagnostic, diagnostic_on, failure, parser::Parser, syntax, Failure};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

type FileResult<T> = std::result::Result<T, Failure>;

// What a file shares with the files that import it.
struct Exports {
    // Its structs, their fields expanded to tuples: an importer needs none of its names.
    structs: BTreeMap<String, Fields>,
    // Its type aliases, expanded likewise.
    aliases: BTreeMap<String, Type>,
    // Its type aliases that cannot be shared, and why.
    refused_aliases: BTreeMap<String, String>,
    // Its pure constants.
    constants: BTreeMap<String, Rc<Shared>>,
    // Its constants that cannot be shared, and why.
    refused: BTreeMap<String, String>,
    // What else it declares, by name, for a message: "a function", "a map"…
    others: BTreeMap<String, &'static str>,
}
// A constant whose value is fixed: literals, `ok`, `err`, `some`, `none`, tuples, lists,
// principals and operators on such constants. It is copied into each contract that imports it,
// `(define-constant NAME value)`, and evaluated at the deployment of that contract.
struct Shared {
    // The file that declares it, and its name there (with `@name`, if any).
    file: PathBuf,
    name: Name,
    line: usize,
    // Its annotation, structs expanded to tuples.
    annotation: Option<Type>,
    value: Expr,
    // The constants its value names, by the name it gives them in its file.
    uses: Vec<(String, Rc<Shared>)>,
    // An integer literal written without a suffix in a constant without annotation: its type
    // would come from the uses in each importing file. Its text.
    untyped: Option<String>,
    // Its doc comment, copied with it (v0.13), and its file as the diagnostics name it, with its
    // text: a line that cannot be published is reported there.
    doc: Option<Doc>,
    shown: PathBuf,
    text: Rc<str>,
}
impl Shared {
    fn id(&self) -> (PathBuf, String) {
        (self.file.clone(), self.name.text.clone())
    }
    fn shown(&self) -> String {
        let file = self.file.file_name().map_or_else(
            || self.file.display().to_string(),
            |f| f.to_string_lossy().into_owned(),
        );
        format!("`{}` of `{file}` (line {})", self.name.text, self.line)
    }
}
// The names the imports of one file bind, and where.
#[derive(Default)]
struct Imported {
    structs: BTreeMap<String, Fields>,
    aliases: BTreeMap<String, Type>,
    constants: BTreeMap<String, Rc<Shared>>,
    // Every imported name: its import (index), its position, the path as written, whether
    // the file reads it.
    items: Vec<ItemInfo>,
}
struct ItemInfo {
    import: usize,
    local: String,
    at: At,
    end: At,
    from: String,
    used: bool,
}

#[derive(Default)]
pub struct Modules {
    loaded: BTreeMap<PathBuf, Rc<Exports>>,
    // The files being read, canonical, and as the diagnostics name them.
    loading: Vec<(PathBuf, PathBuf)>,
    // The warnings of the libraries read (`unused-import`), once per build.
    pub warnings: Vec<crate::Diagnostic>,
    // The `allow` of the manifest.
    pub allow: Vec<String>,
    // What the published Clarity holds of the doc comments: the doc of an imported constant is
    // copied with it.
    pub emission: Mode,
    // Where the sources are read (v0.14): the texts given, the disk otherwise (analysis.rs).
    pub sources: crate::analysis::Sources,
}

impl Modules {
    pub fn inputs(&self) -> impl Iterator<Item = &PathBuf> {
        self.loaded.keys()
    }

    // A contract file, with the structs and the constants of the files it imports.
    pub fn contract(&mut self, path: &Path, source: &str) -> FileResult<Module> {
        let mut module = Parser::parse_all(source).map_err(|e| syntax(path, source, &e))?;
        if let Some(tests) = &module.tests {
            return Err(diagnostic(
                Stage::Imports,
                path,
                source,
                tests.at,
                &format!(
                    "this file is a test file of the contract `{}`: `\"tests\"` attaches it to \
                     its contract in lucid.json, and the build compiles it with the contract",
                    module.name
                ),
            ));
        }
        if module.library {
            let at = source.len() - source.trim_start().len();
            return Err(diagnostic(
                Stage::Imports,
                path,
                source,
                at,
                "this file has no `contract`: it is a module, whose structs and constants other \
                 files import (`import { … } from \"./file.luc\";`). Compile a file that holds a \
                 `contract`",
            ));
        }
        let canonical = self
            .sources
            .canonical(path)
            .unwrap_or_else(|_| path.to_owned());
        self.loading.push((canonical, path.to_owned()));
        let imported = self.imports(path, source, &module);
        self.loading.pop();
        let imported = imported?;
        let declarations = Self::declarations(path, source, &imported, self.emission)?;
        let at = module.preamble();
        module.decls.splice(at..at, declarations);
        module.resolved = true;
        Ok(module)
    }

    // A contract and its test files (v0.20), `(path, shown, text)` each: one module, whose
    // source is the contract's text followed by each test file's after a newline, and whose
    // declarations are the contract's then those of its test files, at their positions there.
    // The errors of a test file stand in it.
    pub fn tested(
        &mut self,
        path: &Path,
        source: &str,
        files: &[(PathBuf, String, String)],
    ) -> FileResult<Module> {
        let mut module = self.contract(path, source)?;
        let mut merged = source.to_owned();
        let mut tests = vec![];
        for (test, shown, text) in files {
            merged.push('\n');
            let base = merged.len();
            merged.push_str(text);
            tests.push(TestFile {
                base,
                end: merged.len(),
                shown: shown.clone(),
                path: test.clone(),
                source: text.as_str().into(),
            });
        }
        let first = module.decls.len();
        // The contracts that the contract imports by name, which the test files read too.
        let contracts: Vec<(String, ContractRef)> = (module.decls.iter())
            .filter_map(|d| match &d.kind {
                DeclKind::Contract(n, c) => Some((n.text.clone(), c.clone())),
                _ => None,
            })
            .collect();
        for file in &tests {
            let shift = |mut e: Error| {
                e.at = e.at.saturating_sub(file.base);
                e.end = e.end.map(|end| end.saturating_sub(file.base));
                e
            };
            let parsed = Parser::parse_tests(&merged[..file.end], file.base, &contracts);
            let parsed = parsed.map_err(|errors| {
                let errors: Vec<Error> = errors.into_iter().map(shift).collect();
                syntax(&file.path, &file.source, &errors)
            })?;
            let at = text_start(&file.source);
            if parsed.tests.is_none() {
                return Err(diagnostic(
                    Stage::Imports,
                    &file.path,
                    &file.source,
                    at,
                    &format!(
                        "this file is listed in the `tests` of `{}` in lucid.json, but it is no \
                         test file: a test file holds `test {} {{ … }}`",
                        module.name, module.name
                    ),
                ));
            }
            if parsed.name.text != module.name.text {
                let at = parsed.name.at - file.base;
                return Err(diagnostic(
                    Stage::Imports,
                    &file.path,
                    &file.source,
                    at,
                    &format!(
                        "this test file tests `{}`, but lucid.json lists it in the `tests` of \
                         the contract `{}`: write `test {} {{`",
                        parsed.name, module.name, module.name
                    ),
                ));
            }
            module.decls.extend(parsed.decls);
            module.strays.extend(parsed.strays);
            module.types.extend(parsed.types);
            module.results.extend(parsed.results);
        }
        module.source = merged.into();
        module.tests = Some(Tests {
            at: 0,
            first,
            files: tests,
        });
        Ok(module)
    }

    // The structs and the constants a contract imports, as its declarations: the structs, then
    // the constants in the order of their dependencies. A constant that an imported constant
    // uses is copied too, under its name, without being in the scope of the source.
    fn declarations(
        path: &Path,
        source: &str,
        imported: &Imported,
        emission: Mode,
    ) -> FileResult<Vec<Decl>> {
        let mut decls = vec![];
        let item = |local: &str| {
            imported
                .items
                .iter()
                .find(|i| i.local == local)
                .expect("an imported name")
        };
        let origin = |i: &ItemInfo| Origin::Imported {
            at: i.at,
            end: i.end,
            from: i.from.clone(),
        };
        let mut structs: Vec<(&String, &Fields)> = imported.structs.iter().collect();
        structs.sort_by_key(|(local, _)| item(local).at);
        for (local, fields) in structs {
            let i = item(local);
            decls.push(Decl::new(
                i.at,
                DeclKind::Struct(local.clone(), fields.clone()),
                origin(i),
            ));
        }
        let mut aliases: Vec<(&String, &Type)> = imported.aliases.iter().collect();
        aliases.sort_by_key(|(local, _)| item(local).at);
        for (local, t) in aliases {
            let i = item(local);
            decls.push(Decl::new(
                i.at,
                DeclKind::Alias(Name::new(i.at, local.clone(), false), t.clone()),
                origin(i),
            ));
        }
        // The constants imported by name: their name in the contract, and their import.
        let named: BTreeMap<(PathBuf, String), (String, Origin)> = imported
            .constants
            .iter()
            .map(|(local, shared)| (shared.id(), (local.clone(), origin(item(local)))))
            .collect();
        let mut order: Vec<(&String, &Rc<Shared>)> = imported.constants.iter().collect();
        order.sort_by_key(|(local, _)| item(local).at);
        let mut copy = Copy {
            path,
            source,
            emission,
            named,
            done: BTreeSet::new(),
            decls: &mut decls,
        };
        for (local, shared) in order {
            copy.constant(shared, local, (0, 0))?;
        }
        Ok(decls)
    }

    // Reads the files a file imports, and binds the names it imports from them.
    fn imports(&mut self, path: &Path, source: &str, module: &Module) -> FileResult<Imported> {
        let mut imported = Imported::default();
        let at_line = |at: At| source[..at.min(source.len())].matches('\n').count() + 1;
        // The names bound by the imports of contracts: a name is imported once.
        let mut bound: BTreeMap<String, At> = BTreeMap::new();
        for import in &module.imports {
            let Source::Contract(_) = import.from else {
                continue;
            };
            for name in import
                .binding
                .iter()
                .chain(import.items.iter().map(Item::local))
            {
                bound.entry(name.text.clone()).or_insert(name.at);
            }
        }
        let mut files: BTreeMap<PathBuf, At> = BTreeMap::new();
        for (index, import) in module.imports.iter().enumerate() {
            let Source::File(at, file) = &import.from else {
                continue;
            };
            let written = format!("\"{file}\"");
            let requested = joined(path.parent().unwrap_or(Path::new("")), file);
            let resolved = self.sources.canonical(&requested).map_err(|e| {
                diagnostic(
                    Stage::Imports,
                    path,
                    source,
                    *at,
                    &format!("import {written}: {e}"),
                )
            })?;
            if let Some(first) = files.insert(resolved.clone(), import.at) {
                return Err(diagnostic(
                    Stage::Imports,
                    path,
                    source,
                    import.at,
                    &format!(
                        "duplicate import: {written} is already imported (line {}); add the \
                         names to that import",
                        at_line(first)
                    ),
                ));
            }
            if self.loading.iter().any(|(p, _)| *p == resolved) {
                let mut chain: Vec<_> = self
                    .loading
                    .iter()
                    .map(|(_, p)| p.display().to_string())
                    .collect();
                chain.push(requested.display().to_string());
                return Err(diagnostic(
                    Stage::Imports,
                    path,
                    source,
                    *at,
                    &format!("import cycle: {}", chain.join(" → ")),
                ));
            }
            if self.loading.len() >= 160 {
                return Err(diagnostic(
                    Stage::Imports,
                    path,
                    source,
                    *at,
                    "imports nested too deeply",
                ));
            }
            let exports = self.load(&resolved, &requested)?;
            let mut seen = BTreeSet::new();
            for item in &import.items {
                let name = &item.name.text;
                let local = item.local();
                let fail = |message: String| {
                    Err(diagnostic_on(
                        Stage::Imports,
                        path,
                        source,
                        &item.name,
                        &message,
                    ))
                };
                if !seen.insert(name) {
                    return fail(format!(
                        "duplicate import: `{name}` is already imported from {written}"
                    ));
                }
                if let Some(&other) = bound.get(&local.text) {
                    // Reported at the second of the two, which a contract import may be.
                    let (at, first) = (local.at.max(other), local.at.min(other));
                    return Err(diagnostic(
                        Stage::Imports,
                        path,
                        source,
                        at,
                        &format!(
                            "duplicate import `{local}`: the name is already imported (line {}); \
                             import it under another name with `as`",
                            at_line(first)
                        ),
                    ));
                }
                // The form of a local name given with `as`: that of what it names.
                let alias = |problem: Option<String>| match (&item.alias, problem) {
                    (Some(alias), Some(problem)) => {
                        Err(diagnostic_on(Stage::Imports, path, source, alias, &problem))
                    }
                    _ => Ok(()),
                };
                if let Some(alias) = item.alias.as_ref().filter(|a| a.exact) {
                    return Err(diagnostic_on(
                        Stage::Imports,
                        path,
                        source,
                        alias,
                        &format!(
                            "{}: an imported name is written without backticks",
                            names::code(&alias.to_string())
                        ),
                    ));
                }
                if let Some(fields) = exports.structs.get(name) {
                    alias(names::type_problem(&local.text, "imported struct"))?;
                    imported.structs.insert(local.text.clone(), fields.clone());
                } else if let Some(t) = exports.aliases.get(name) {
                    alias(names::type_problem(&local.text, "imported type alias"))?;
                    imported.aliases.insert(local.text.clone(), t.clone());
                } else if let Some(why) = exports.refused_aliases.get(name) {
                    return fail(format!(
                        "type alias `{name}` of {written} cannot be imported: {why}"
                    ));
                } else if let Some(shared) = exports.constants.get(name) {
                    alias(names::constant_problem(&local.text))?;
                    if let Some((first, _)) = imported
                        .constants
                        .iter()
                        .find(|(_, other)| other.id() == shared.id())
                    {
                        return fail(format!(
                            "duplicate import: the constant `{name}` is already imported as \
                             `{first}`"
                        ));
                    }
                    imported
                        .constants
                        .insert(local.text.clone(), shared.clone());
                } else if let Some(why) = exports.refused.get(name) {
                    return fail(format!(
                        "constant `{name}` of {written} cannot be imported: {why}"
                    ));
                } else if let Some(what) = exports.others.get(name) {
                    let advice = if *what == "a trait" {
                        format!(
                            "a trait is imported from the deployed contract that defines it, \
                             `import {{ {name} as {} }} from .contract;`",
                            names::type_spelling(name)
                        )
                    } else {
                        "a function, a variable, a map or a token belongs to a deployed \
                         contract: import the contract, `import name from .contract;`, and \
                         call it"
                            .to_owned()
                    };
                    return fail(format!(
                        "`{name}` is {what} of {written}: a file shares its structs and its \
                         constants; {advice}"
                    ));
                } else {
                    let known: Vec<String> = exports
                        .structs
                        .keys()
                        .chain(exports.aliases.keys())
                        .chain(exports.refused_aliases.keys())
                        .chain(exports.constants.keys())
                        .chain(exports.refused.keys())
                        .cloned()
                        .collect();
                    return fail(format!(
                        "`{name}` is not declared in {written}; {}",
                        names::hint(name, &known, "struct, type alias or constant")
                    ));
                }
                bound.insert(local.text.clone(), local.at);
                imported.items.push(ItemInfo {
                    import: index,
                    local: local.text.clone(),
                    at: local.at,
                    end: local.end(),
                    from: written.clone(),
                    used: false,
                });
            }
        }
        Ok(imported)
    }

    // What the file at `canonical` shares, read once per build. Its diagnostics name it
    // `path`, from the file that imports it.
    fn load(&mut self, canonical: &Path, path: &Path) -> FileResult<Rc<Exports>> {
        if let Some(exports) = self.loaded.get(canonical) {
            return Ok(exports.clone());
        }
        let source = self
            .sources
            .read(path)
            .map_err(|e| Stage::Imports.fail(format!("{}: {e}", path.display())))?;
        let module = Parser::parse_all(&source).map_err(|e| syntax(path, &source, &e))?;
        self.loading.push((canonical.to_owned(), path.to_owned()));
        let imported = self.imports(path, &source, &module);
        self.loading.pop();
        let mut imported = imported?;
        // A contract file reports the warnings of its doc comments when it is compiled.
        let documented = if module.library {
            crate::docs::library(&module)
        } else {
            vec![]
        };
        let exports = Self::exports(path, canonical, &source, module, &mut imported)?;
        if exports.1 {
            self.unused(path, &source, &imported, &exports.2, documented);
        }
        let exports = Rc::new(exports.0);
        self.loaded.insert(canonical.to_owned(), exports.clone());
        Ok(exports)
    }

    // The structs and the pure constants of a file, read with the names it imports. Also
    // whether it is a library, and its imports.
    fn exports(
        path: &Path,
        canonical: &Path,
        source: &str,
        module: Module,
        imported: &mut Imported,
    ) -> FileResult<(Exports, bool, Vec<Import>)> {
        let failure = |e: Error| failure(Stage::Imports, path, source, &e);
        let line = |at: At| source[..at.min(source.len())].matches('\n').count() + 1;
        let library = module.library;
        let mut structs = vec![];
        let mut values = BTreeMap::new();
        let mut others = BTreeMap::new();
        for d in module.decls {
            if d.origin != Origin::Source {
                continue;
            }
            match d.kind {
                DeclKind::Struct(name, fields) => structs.push(Decl::new(
                    d.at,
                    DeclKind::Struct(name, fields),
                    Origin::Source,
                )),
                DeclKind::Alias(name, t) => {
                    structs.push(Decl::new(d.at, DeclKind::Alias(name, t), Origin::Source))
                }
                DeclKind::Const(name, annotation, value) => {
                    if let Some(item) = imported.items.iter().find(|i| i.local == name.text) {
                        return Err(diagnostic_on(
                            Stage::Imports,
                            path,
                            source,
                            &name,
                            &format!(
                                "`{name}` is already imported (line {}); rename the constant, or \
                                 import it under another name with `as`",
                                line(item.at)
                            ),
                        ));
                    }
                    values.insert(name.text.clone(), (name, annotation, value, d.doc));
                }
                DeclKind::Fn(_, name, ..) => {
                    others.insert(name.text.clone(), "a function");
                }
                DeclKind::State(name, ..) => {
                    others.insert(name.text.clone(), "a state variable");
                }
                DeclKind::Map(name, ..) => {
                    others.insert(name.text.clone(), "a map");
                }
                DeclKind::Ft(name, _) | DeclKind::Nft(name, _) => {
                    others.insert(name.text.clone(), "a token");
                }
                DeclKind::Trait(name, _) => {
                    others.insert(name.text.clone(), "a trait");
                }
                _ => {}
            }
        }
        let mut scope = Scope::default();
        for (name, fields) in &imported.structs {
            scope
                .resolved
                .insert(name.clone(), Type::Tuple(fields.clone()));
        }
        for (name, t) in &imported.aliases {
            scope.resolved.insert(name.clone(), t.clone());
            scope.aliases.insert(name.clone());
        }
        let (resolved, aliases, refused_aliases) = scope.resolve(structs).map_err(failure)?;
        for name in &scope.read {
            imported.mark(name);
        }
        let mut constants = Constants {
            path: canonical,
            source,
            line: &line,
            values,
            shown: path,
            text: source.into(),
            imported,
            scope: &mut scope,
            done: BTreeMap::new(),
            visiting: vec![],
        };
        let names: Vec<String> = constants.values.keys().cloned().collect();
        for name in &names {
            let _ = constants.constant(name);
        }
        let mut shared = BTreeMap::new();
        let mut refused = BTreeMap::new();
        for (name, result) in constants.done {
            match result {
                Ok(constant) => {
                    shared.insert(name, constant);
                }
                Err(why) => {
                    refused.insert(name, why);
                }
            }
        }
        Ok((
            Exports {
                structs: resolved,
                aliases,
                refused_aliases,
                constants: shared,
                refused,
                others,
            },
            library,
            module.imports,
        ))
    }

    // `unused-import` in a library: an imported name that none of its structs and constants
    // reads. `@allow(unused-import)` before the import, or the `allow` of the manifest,
    // silences it; an `@allow` before an import that silences nothing is `unused-allow`.
    // Also the warnings of the doc comments of the library (`documented`), which only the `allow`
    // of the manifest silences: a library has no `contract` to write `@allow` before.
    fn unused(
        &mut self,
        path: &Path,
        source: &str,
        imported: &Imported,
        imports: &[Import],
        documented: Vec<crate::docs::Finding>,
    ) {
        use crate::lint::{UNUSED_ALLOW, UNUSED_IMPORT};
        let manifest = |name: &str| self.allow.iter().any(|a| a == name);
        let mut out = vec![];
        for f in documented {
            if !manifest(f.name) {
                out.push((f.at, f.end, f.name, f.message));
            }
        }
        for (index, import) in imports.iter().enumerate() {
            let mut silenced = vec![false; import.allow.len()];
            for item in imported
                .items
                .iter()
                .filter(|i| i.import == index && !i.used)
            {
                if manifest(UNUSED_IMPORT) {
                    continue;
                }
                if let Some(i) = import.allow.iter().position(|a| a.name == UNUSED_IMPORT) {
                    silenced[i] = true;
                    continue;
                }
                out.push((
                    item.at,
                    item.end,
                    UNUSED_IMPORT,
                    format!(
                        "`{}` is imported and never used; remove it from the import",
                        item.local
                    ),
                ));
            }
            for (allow, used) in import.allow.iter().zip(silenced) {
                if used || manifest(UNUSED_ALLOW) {
                    continue;
                }
                if let Some((at, end)) = allow.at {
                    out.push((
                        at,
                        end,
                        UNUSED_ALLOW,
                        format!(
                            "`@allow({})` silences no warning where it is written: remove it. An \
                             @allow without purpose would later silence, unreviewed, a new warning",
                            allow.name
                        ),
                    ));
                }
            }
        }
        out.sort_by_key(|w| (w.0, w.1));
        for (at, end, name, message) in out {
            let diagnostic = crate::typer::Diagnostic {
                at,
                end,
                message,
                severity: crate::typer::Severity::Warning(name),
                code: None,
            };
            self.warnings
                .push(crate::located(path, source, &diagnostic));
        }
    }
}

// `file`, written in an import, from the folder of the importing file: `./` steps are dropped.
pub fn joined(folder: &Path, file: &str) -> PathBuf {
    let mut out = folder.to_owned();
    for part in Path::new(file).components() {
        match part {
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

impl Imported {
    fn mark(&mut self, local: &str) {
        for item in self.items.iter_mut().filter(|i| i.local == local) {
            item.used = true;
        }
    }
}

use crate::names;

// The constants of a file, made shareable one by one: a constant is pure when its value is, and
// it names only pure constants.
struct Constants<'a, 'b> {
    path: &'a Path,
    source: &'a str,
    line: &'a dyn Fn(At) -> usize,
    values: BTreeMap<String, (Name, Option<Type>, Expr, Option<Doc>)>,
    // The file as the diagnostics name it, and its text.
    shown: &'a Path,
    text: Rc<str>,
    imported: &'b mut Imported,
    scope: &'b mut Scope,
    done: BTreeMap<String, std::result::Result<Rc<Shared>, String>>,
    visiting: Vec<String>,
}
impl Constants<'_, '_> {
    fn constant(&mut self, name: &str) -> std::result::Result<Rc<Shared>, String> {
        if let Some(done) = self.done.get(name) {
            return done.clone();
        }
        if self.visiting.iter().any(|v| v == name) {
            return Err(format!(
                "its value names itself, through {}",
                self.visiting
                    .iter()
                    .map(|v| format!("`{v}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let Some((n, annotation, value, doc)) = self.values.remove(name) else {
            return Err(format!("`{name}` is not a constant"));
        };
        self.visiting.push(name.to_owned());
        let result = self.shared(n, annotation, value, doc);
        self.visiting.pop();
        self.done.insert(name.to_owned(), result.clone());
        result
    }
    fn shared(
        &mut self,
        name: Name,
        annotation: Option<Type>,
        value: Expr,
        doc: Option<Doc>,
    ) -> std::result::Result<Rc<Shared>, String> {
        let mut names = vec![];
        if let Err((at, end, why)) = pure(&value, &mut names) {
            let text = self.source.get(at..end).unwrap_or("…");
            let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            return Err(format!(
                "its value is not fixed: {} (line {}) {why}. A constant is shared when its value \
                 is made of literals, `ok`, `err`, `some`, `none`, tuples, lists, principals and \
                 operators on such constants",
                names::code(&text),
                (self.line)(at)
            ));
        }
        let mut uses = vec![];
        for (used, at) in names {
            if uses.iter().any(|(u, _)| *u == used) {
                continue;
            }
            let found = if let Some(shared) = self.imported.constants.get(&used).cloned() {
                self.imported.mark(&used);
                Ok(shared)
            } else if self.values.contains_key(&used)
                || self.done.contains_key(&used)
                || self.visiting.contains(&used)
            {
                self.constant(&used)
            } else {
                return Err(format!(
                    "its value reads `{used}` (line {}), which is not a constant",
                    (self.line)(at)
                ));
            };
            match found {
                Ok(shared) => uses.push((used, shared)),
                Err(why) if why.starts_with("its value names itself") => return Err(why),
                Err(_) => {
                    return Err(format!(
                        "its value uses the constant `{used}` (line {}), which cannot be shared",
                        (self.line)(at)
                    ))
                }
            }
        }
        let annotation = match annotation {
            Some(t) => {
                let resolved = self.scope.ty(&t, name.at).map_err(|e| e.message)?;
                for n in std::mem::take(&mut self.scope.read) {
                    self.imported.mark(&n);
                }
                Some(resolved)
            }
            None => None,
        };
        let untyped = match &annotation {
            Some(_) => None,
            None => untyped(&value),
        };
        Ok(Rc::new(Shared {
            file: self.path.to_owned(),
            line: (self.line)(name.at),
            name,
            annotation,
            value,
            uses,
            untyped,
            doc,
            shown: self.shown.to_owned(),
            text: self.text.clone(),
        }))
    }
}

// Whether a value is fixed, the same wherever it is evaluated; the constants it names (by name
// and position) are added to `names`. Otherwise the part that is not, its end, and what it is.
fn pure(
    e: &Expr,
    names: &mut Vec<(String, At)>,
) -> std::result::Result<(), (At, At, &'static str)> {
    use ExprKind::*;
    let refused = |what| Err((e.at, e.end, what));
    match &e.kind {
        Literal(_) | Path(_) => Ok(()),
        Name(n) if n.exact => refused("is a name between backticks"),
        Name(n) => {
            names.push((n.text.clone(), n.at));
            Ok(())
        }
        Call(target, args) => match (&target.kind, args.as_slice()) {
            (Name(n), [x]) if !n.exact && matches!(n.text.as_str(), "ok" | "err" | "some") => {
                pure(x, names)
            }
            _ => refused("is a call"),
        },
        Tuple(fields) => fields.iter().try_for_each(|(_, x)| pure(x, names)),
        Spread(base, fields, last) => spread_parts(base, fields, *last)
            .into_iter()
            .try_for_each(|x| pure(x, names)),
        List(items) => items.iter().try_for_each(|x| pure(x, names)),
        Unary(_, x) => pure(x, names),
        Binary(_, x, y) | Index(x, y) => {
            pure(x, names)?;
            pure(y, names)
        }
        Member(base, _) if matches!(base.kind, Namespace(_)) => {
            refused("depends on the contract, the transaction or the block that evaluates it")
        }
        Member(base, _) => pure(base, names),
        Namespace(_) => {
            refused("depends on the contract, the transaction or the block that evaluates it")
        }
        Intrinsic(_) => refused("is a call"),
        Native(..) => refused("is Clarity code"),
        Try(_) | Force(_) | Unwrap(..) => refused("opens a value, and can exit"),
        Branch(..) | Match(..) => refused("chooses between values"),
        Assets(_) => refused("moves assets"),
        Decode(..) => refused("decodes a buffer"),
    }
}

// The first integer literal written without a suffix.
fn untyped(e: &Expr) -> Option<String> {
    use ExprKind::*;
    match &e.kind {
        Literal(text) if text.bytes().all(|c| c.is_ascii_digit()) => Some(text.clone()),
        Call(_, items) | List(items) => items.iter().find_map(untyped),
        Tuple(fields) => fields.iter().find_map(|(_, x)| untyped(x)),
        Spread(base, fields, last) => spread_parts(base, fields, *last)
            .into_iter()
            .find_map(untyped),
        Unary(_, x) | Member(x, _) => untyped(x),
        Binary(_, x, y) | Index(x, y) => untyped(x).or_else(|| untyped(y)),
        _ => None,
    }
}

// Copies imported constants into a contract, the constants they use first.
struct Copy<'a> {
    path: &'a Path,
    source: &'a str,
    emission: Mode,
    // The constants imported by name: their name in the contract and their import. Any other
    // is copied under its own name.
    named: BTreeMap<(PathBuf, String), (String, Origin)>,
    done: BTreeSet<(PathBuf, String)>,
    decls: &'a mut Vec<Decl>,
}
impl Copy<'_> {
    // The name of a constant in the contract, copied there first if it is not yet. A constant
    // imported by name stands at its name in the import; one copied for another (`by`) stands
    // where that one does (`place`).
    fn constant(&mut self, shared: &Rc<Shared>, by: &str, place: (At, At)) -> FileResult<String> {
        let id = shared.id();
        let (local, origin) = match self.named.get(&id) {
            Some((local, origin)) => (local.clone(), origin.clone()),
            None => (
                shared.name.text.clone(),
                Origin::Hidden {
                    from: shared.shown(),
                    by: by.to_owned(),
                },
            ),
        };
        if !self.done.insert(id) {
            return Ok(local);
        }
        let (at, end) = match &origin {
            Origin::Imported { at, end, .. } => (*at, *end),
            _ => place,
        };
        let mut rename = BTreeMap::new();
        for (used, dependency) in &shared.uses {
            let name = self.constant(dependency, &local, (at, end))?;
            rename.insert(used.clone(), name);
        }
        if let Some(literal) = &shared.untyped {
            let subject = match &origin {
                Origin::Hidden { by, .. } => format!(
                    "constant {}, which the imported constant `{by}` uses,",
                    shared.shown()
                ),
                Origin::Imported { from, .. } => format!(
                    "constant `{}` of {from} (line {})",
                    shared.name.text, shared.line
                ),
                _ => format!("constant {}", shared.shown()),
            };
            return Err(diagnostic(
                Stage::Imports,
                self.path,
                self.source,
                at,
                &format!(
                    "{subject} has an integer literal without a suffix, `{literal}`: a shared \
                     constant gives the type of its literals, which would otherwise come from \
                     the uses in each file that imports it. Write `{literal}u` for a uint, or \
                     annotate the constant with its type (`const {}: … = …`)",
                    shared.name.text
                ),
            ));
        }
        let mut name = Name::new(at, local.clone(), false);
        if local == shared.name.text {
            name.published = shared.name.published.clone();
        }
        let value = copy(&shared.value, &rename, at, end);
        let mut decl = Decl::new(
            at,
            DeclKind::Const(name, shared.annotation.clone(), value),
            origin,
        );
        // Its doc comment is published with it: a line that cannot be is reported in its file.
        if let Some(doc) = &shared.doc {
            if let Err((at, _, message)) =
                docs::published(doc, self.emission, &|n| Some(n.to_owned()))
            {
                return Err(diagnostic(
                    Stage::Lowering,
                    &shared.shown,
                    &shared.text,
                    at,
                    &message,
                ));
            }
        }
        decl.doc = shared.doc.clone();
        self.decls.push(decl);
        Ok(local)
    }
}

// A pure value, standing at `at..end` in the importing file, each constant it names under the
// name `rename` gives it there.
fn copy(e: &Expr, rename: &BTreeMap<String, String>, at: At, end: At) -> Expr {
    use crate::ast::Name as Written;
    use ExprKind::*;
    let name = |n: &Written| {
        let mut out = Written::new(at, n.text.clone(), n.exact);
        if let Some(local) = rename.get(&n.text).filter(|_| !n.exact) {
            out.text = local.clone();
        }
        out
    };
    let field = |n: &Written| Written::new(at, n.text.clone(), n.exact);
    let each = |x: &Expr| copy(x, rename, at, end);
    let kind = match &e.kind {
        Literal(text) => Literal(text.clone()),
        Path(c) => Path(ContractRef {
            address: c.address.clone(),
            name: Written::new(at, c.name.text.clone(), c.name.exact),
        }),
        Name(n) => Name(name(n)),
        Call(target, args) => Call(Box::new(each(target)), args.iter().map(each).collect()),
        Tuple(fields) => Tuple(fields.iter().map(|(n, x)| (field(n), each(x))).collect()),
        Spread(base, fields, last) => Spread(
            Box::new(each(base)),
            fields.iter().map(|(n, x)| (field(n), each(x))).collect(),
            *last,
        ),
        List(items) => List(items.iter().map(each).collect()),
        Unary(op, x) => Unary(op.clone(), Box::new(each(x))),
        Binary(op, x, y) => Binary(op.clone(), Box::new(each(x)), Box::new(each(y))),
        Member(x, n) => Member(Box::new(each(x)), field(n)),
        Index(x, i) => Index(Box::new(each(x)), Box::new(each(i))),
        _ => unreachable!("a shared constant is pure"),
    };
    Expr { at, end, kind }
}

// Imported fields already refer to concrete tuple shapes. Look up nested
// names in the defining module before handing the result to another scope. A type alias stands
// for its type, expanded likewise.
#[derive(Default)]
struct Scope {
    definitions: BTreeMap<String, (At, Type)>,
    resolved: BTreeMap<String, Type>,
    // The names of the type aliases, imported or declared.
    aliases: BTreeSet<String>,
    visiting: BTreeSet<String>,
    // The names of imported structs and type aliases that were read.
    read: BTreeSet<String>,
    imported: BTreeSet<String>,
}
// The structs of a file, their fields expanded; its type aliases, expanded; and the type aliases
// that cannot be shared (a trait), with why.
type Resolved = (
    BTreeMap<String, Fields>,
    BTreeMap<String, Type>,
    BTreeMap<String, String>,
);
impl Scope {
    fn resolve(&mut self, declarations: Vec<Decl>) -> Result<Resolved> {
        self.imported = self.resolved.keys().cloned().collect();
        let mut names = Vec::new();
        for d in declarations {
            let (name, at, t) = match d.kind {
                DeclKind::Struct(name, fields) => (name, d.at, Type::Tuple(fields)),
                DeclKind::Alias(name, t) => {
                    self.aliases.insert(name.text.clone());
                    (name.text, name.at, t)
                }
                _ => unreachable!(),
            };
            if self.resolved.contains_key(&name) || self.definitions.contains_key(&name) {
                return fail(at, format!("duplicate type `{name}`"));
            }
            self.definitions.insert(name.clone(), (at, t));
            names.push((at, name));
        }
        let mut structs = BTreeMap::new();
        let mut aliases = BTreeMap::new();
        let mut refused = BTreeMap::new();
        for (at, name) in names {
            if !self.aliases.contains(&name) {
                let Type::Tuple(fields) = self.named(&name, at)? else {
                    unreachable!("a struct is a tuple")
                };
                structs.insert(name, fields);
                continue;
            }
            // An alias that names a trait is the business of the contract that declares it.
            let visiting = self.visiting.clone();
            match self.named(&name, at) {
                Ok(t) => {
                    aliases.insert(name, t);
                }
                Err(e) if e.message.starts_with("`Trait`") => {
                    self.visiting = visiting;
                    refused.insert(name, e.message);
                }
                Err(e) => return Err(e),
            }
        }
        Ok((structs, aliases, refused))
    }

    // The type a type name stands for, expanded: the tuple of a struct, the type of an alias.
    fn named(&mut self, name: &str, at: At) -> Result<Type> {
        if self.imported.contains(name) {
            self.read.insert(name.to_owned());
        }
        if let Some(t) = self.resolved.get(name) {
            return Ok(t.clone());
        }
        let (origin, t) = self.definitions.get(name).cloned().ok_or_else(|| Error {
            end: None,
            at,
            message: format!("unknown type `{name}`"),
            ..Error::default()
        })?;
        if !self.visiting.insert(name.to_owned()) {
            return fail(
                at,
                if self.aliases.contains(name) {
                    format!(
                        "recursive type alias `{name}`: a type alias is replaced by its type, \
                         which cannot contain the alias, directly or through another type"
                    )
                } else {
                    format!("recursive struct `{name}`")
                },
            );
        }
        if self.visiting.len() > 160 {
            return fail(at, "structs nested too deeply");
        }
        let t = self.ty(&t, origin)?;
        self.visiting.remove(name);
        self.resolved.insert(name.to_owned(), t.clone());
        Ok(t)
    }

    fn fields(&mut self, fields: &Fields, at: At) -> Result<Fields> {
        let fields: Params = fields
            .iter()
            .map(|(n, t)| Ok((n.clone(), self.ty(t, at)?)))
            .collect::<Result<_>>()?;
        Ok(fields.into())
    }

    fn ty(&mut self, ty: &Type, at: At) -> Result<Type> {
        Ok(match ty {
            Type::Named(n) if matches!(n.as_str(), "uint" | "int" | "bool" | "principal") => {
                ty.clone()
            }
            Type::Bound(_) => ty.clone(),
            Type::Named(n) | Type::Alias(n) => self.named(n, at)?,
            Type::Tuple(fields) => Type::Tuple(self.fields(fields, at)?),
            Type::Form(n, args) => Type::Form(
                n.clone(),
                args.iter().map(|t| self.ty(t, at)).collect::<Result<_>>()?,
            ),
            Type::Trait(_) => return fail(
                at,
                "`Trait` belongs to the contract that imports the trait; a file shares data types",
            ),
        })
    }
}
// Where the text of a file starts, after its spaces.
fn text_start(source: &str) -> At {
    source.len() - source.trim_start().len()
}
