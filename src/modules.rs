// Imports of files (v0.12). Any `.luc` file is a module: it shares its structs and its pure
// constants with the files that import them, `import { Quote, ERR_X } from "./Sale.luc";`.
// A file without `contract` (a library) holds only these and, since v0.23 (step 23h), functions,
// `fn name(…): T { … }`, which each contract that imports one copies as a private function, and
// which call the contracts and take the traits that it imports (step 23k); a contract file shares
// its structs and its constants. The functions of a contract, its state, maps, tokens and traits
// are never imported from a file: they belong to a deployed contract, imported by its name
// (`import coin from .clarity_coin;`, parser.rs).
use crate::diagnostics::Stage;
use crate::docs::{self, Mode};
use crate::{ast::*, diagnostic, diagnostic_on, failure, parser::Parser, syntax, Failure};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

type FileResult<T> = std::result::Result<T, Failure>;
// The constants of a file, each shared or refused with why.
type Values = BTreeMap<String, std::result::Result<Rc<Shared>, String>>;
// A trait by the contract that defines it and its name there (v0.23, step 23k): the same trait
// imported by a module and by a contract, under two aliases or one, is one `use-trait`.
type TraitKey = (Option<String>, String, String);
fn trait_key(path: &TraitPath) -> TraitKey {
    (
        path.contract.address.clone(),
        crate::lower::unresolved(&path.contract.name),
        crate::lower::unresolved(&path.name),
    )
}
// The traits that the declarations of a file import, by their key, each under its alias.
fn aliases(decls: &[Decl]) -> BTreeMap<TraitKey, String> {
    let mut out = BTreeMap::new();
    for d in decls {
        if let DeclKind::Use(alias, path) = &d.kind {
            out.entry(trait_key(path))
                .or_insert_with(|| alias.text.clone());
        }
    }
    out
}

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
    // The functions of a library (v0.23).
    functions: BTreeMap<String, Rc<SharedFn>>,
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
// A function of a library (v0.23, step 23h), `fn name(…): T { … }`: each contract that imports
// it, or a function that uses it, holds a copy, `(define-private …)`, read again from the text of
// its file placed after the contract's in the source of the contract (`Module::segments`), so
// that a diagnostic of the copy stands in its file. It reads only the names of its file and of
// the files that it imports, which the copy names as the contract does.
pub struct SharedFn {
    file: PathBuf,
    name: Name,
    line: usize,
    // The constants that its body names, by the name it gives them in its file; the functions,
    // likewise, each known by its file and its name there (`Modules::functions`).
    constants: Vec<(String, Rc<Shared>)>,
    calls: Vec<(String, (PathBuf, String))>,
    // The traits that its types name (v0.23, step 23k), by the alias that its file imports them
    // under: the copy names each as the contract does, or brings it hidden.
    traits: Vec<(String, TraitPath)>,
    // The structs and the type aliases that its file declares or imports, expanded: the copy
    // writes their types.
    types: Rc<BTreeMap<String, Type>>,
    // Its file as the diagnostics name it, and its text.
    shown: PathBuf,
    text: Rc<str>,
}
impl SharedFn {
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
    functions: BTreeMap<String, Rc<SharedFn>>,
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
    // The functions of the libraries read, by their file and their name (v0.23).
    functions: BTreeMap<(PathBuf, String), Rc<SharedFn>>,
    // The files being read, canonical, and as the diagnostics name them.
    loading: Vec<(PathBuf, PathBuf)>,
    // The warnings of the libraries read (`unused-import`), once per build.
    pub warnings: Vec<crate::Diagnostic>,
    // The libraries with functions read, each checked alone (v0.23, step 23i, `alone`), in the
    // order they were read: what `lucidc check` of a library reports, and the index of the
    // language server.
    pub libraries: Vec<crate::analysis::Analysed>,
    // The `allow` of the manifest.
    pub allow: Vec<String>,
    // What the published Clarity holds of the doc comments: the doc of an imported constant is
    // copied with it.
    pub emission: Mode,
    // Where the sources are read (v0.14): the texts given, the disk otherwise (analysis.rs).
    pub sources: crate::analysis::Sources,
    // The contracts of the build that reads the modules (v0.23, step 23k), which a module that
    // imports a contract or a trait is checked against: those of the project, by name, and the
    // dependencies. Out of any build, the module knows the contracts of the compiler only.
    pub contracts: Vec<String>,
    pub dependencies: Vec<(String, PathBuf)>,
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
                "this file has no `contract`: it is a module, whose structs, constants and \
                 functions other files import (`import { … } from \"./file.luc\";`). Compile a \
                 file that holds a `contract`; `lucidc check` checks a module alone",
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
        let traits = aliases(&module.decls);
        let copied = Self::declarations(
            (path, source),
            &imported,
            traits,
            self.emission,
            &self.functions,
        )?;
        let (declarations, merged, segments) = copied;
        let at = module.preamble();
        module.decls.splice(at..at, declarations);
        if !segments.is_empty() {
            let taken = clarity_names(&module.decls);
            for d in &mut module.decls {
                if let (DeclKind::Fn(_, _, params, ret, body), false) =
                    (&mut d.kind, d.origin == Origin::Source)
                {
                    rebind(params, ret, body, d.at, &taken);
                }
            }
            module.source = merged.into();
            module.segments = segments;
        }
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
        // After the modules whose functions the contract copies (v0.23).
        let mut merged = module.source.to_string();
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

    // The structs, the constants and the functions a contract imports, as its declarations: the
    // structs, the constants in the order of their dependencies, then the functions (v0.23), each
    // after those it calls. A constant or a function that an imported one uses is copied too,
    // under its name, without being in the scope of the source. Also the source of the contract
    // followed by the text of each library whose functions it copies, and where each stands.
    // `traits`: the traits that the contract imports, by their key (`trait_key`), each under its
    // alias, which a copied function names them by (v0.23, step 23k).
    fn declarations(
        (path, source): (&Path, &str),
        imported: &Imported,
        traits: BTreeMap<TraitKey, String>,
        emission: Mode,
        registry: &BTreeMap<(PathBuf, String), Rc<SharedFn>>,
    ) -> FileResult<Copied> {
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
        // The constants and the functions imported by name: their name in the contract, and their
        // import.
        let named: BTreeMap<(PathBuf, String), (String, Origin)> = (imported.constants.iter())
            .map(|(local, shared)| (shared.id(), (local.clone(), origin(item(local)))))
            .chain(
                (imported.functions.iter())
                    .map(|(local, f)| (f.id(), (local.clone(), origin(item(local))))),
            )
            .collect();
        let mut order: Vec<(&String, &Rc<Shared>)> = imported.constants.iter().collect();
        order.sort_by_key(|(local, _)| item(local).at);
        let mut functions: Vec<(&String, &Rc<SharedFn>)> = imported.functions.iter().collect();
        functions.sort_by_key(|(local, _)| item(local).at);
        let mut copy = Copy {
            path,
            source,
            emission,
            named,
            done: BTreeSet::new(),
            decls: &mut decls,
            registry,
            merged: source.to_owned(),
            segments: vec![],
            parsed: BTreeMap::new(),
            functions: vec![],
            traits,
            uses: vec![],
        };
        for (local, shared) in order {
            copy.constant(shared, local, (0, 0), "constant")?;
        }
        for (local, f) in functions {
            copy.function(f, local, (0, 0))?;
        }
        let (merged, segments, functions, uses) =
            (copy.merged, copy.segments, copy.functions, copy.uses);
        // The traits brought hidden first, as the contract's own `use-trait` are.
        decls.splice(0..0, uses);
        decls.extend(functions);
        Ok((decls, merged, segments))
    }

    // Reads the files a file imports, and binds the names it imports from them.
    fn imports(&mut self, path: &Path, source: &str, module: &Module) -> FileResult<Imported> {
        let mut imported = Imported::default();
        let at_line = |at: At| source[..at.min(source.len())].matches('\n').count() + 1;
        // The names bound by the imports of contracts: a name is imported once.
        let mut bound: BTreeMap<String, At> = BTreeMap::new();
        for (index, import) in module.imports.iter().enumerate() {
            let Source::Contract(contract) = &import.from else {
                continue;
            };
            // Each with whether the file reads it (v0.23, step 23k): `unused-import` in a module,
            // whose functions name the contract (the parser marks it) and the traits.
            let binding = (import.binding.iter()).map(|n| (n, import.used));
            let traits = (import.items.iter()).map(|i| (i.local(), false));
            for (name, used) in binding.chain(traits) {
                bound.entry(name.text.clone()).or_insert(name.at);
                imported.items.push(ItemInfo {
                    import: index,
                    local: name.text.clone(),
                    at: name.at,
                    end: name.end(),
                    from: format!(
                        "{}.{}",
                        contract.address.as_deref().unwrap_or(""),
                        contract.name
                    ),
                    used,
                });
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
                } else if let Some(f) = exports.functions.get(name) {
                    alias(names::other_problem(&local.text, false).or_else(|| {
                        names::is_constant(&local.text)
                            .then(|| format!("`{local}`: all capitals are reserved for constants"))
                    }))?;
                    if let Some((first, _)) =
                        (imported.functions.iter()).find(|(_, other)| other.id() == f.id())
                    {
                        return fail(format!(
                            "duplicate import: the function `{name}` is already imported as \
                             `{first}`"
                        ));
                    }
                    imported.functions.insert(local.text.clone(), f.clone());
                } else if let Some(what) = exports.others.get(name) {
                    let advice = if *what == "a trait" {
                        format!(
                            "a trait is imported from the deployed contract that defines it, \
                             `import {{ {name} as {} }} from .contract;`",
                            names::type_spelling(name)
                        )
                    } else {
                        let moved = match *what {
                            "a function" => {
                                "; a function that reads none of them can move to a file \
                                 without `contract`, which shares its functions"
                            }
                            _ => "",
                        };
                        format!(
                            "a function, a variable, a map or a token belongs to a deployed \
                             contract: import the contract, `import name from .contract;`, and \
                             call it{moved}"
                        )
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
                        .chain(exports.functions.keys())
                        .cloned()
                        .collect();
                    return fail(format!(
                        "`{name}` is not declared in {written}; {}",
                        names::hint(name, &known, "struct, type alias, constant or function")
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
        for f in exports.0.functions.values() {
            self.functions.insert(f.id(), f.clone());
        }
        // A library of functions checked alone (v0.23, step 23i): its errors are those of every
        // build that reads it, as those of its scope, reported once.
        if !exports.0.functions.is_empty() {
            let checked = self.alone(path, canonical, &source, &exports.0)?;
            if !checked.errors.is_empty() {
                return Err(Failure(checked.errors));
            }
            // Its `@error` lists against the errors that its functions return, with the other
            // warnings of its doc comments; those of their bodies are the copies'.
            let listed = (checked.warnings.iter())
                .filter(|d| d.severity == crate::typer::Severity::Warning(docs::DOC_ERRORS))
                .map(|d| crate::placed(&checked.path, &checked.module, d));
            self.warnings.extend(listed);
            self.libraries.push(checked);
        }
        if exports.1 {
            self.unused(path, &source, &imported, &exports.2, documented);
        }
        let exports = Rc::new(exports.0);
        self.loaded.insert(canonical.to_owned(), exports.clone());
        Ok(exports)
    }

    // A file without `contract` given alone (v0.23, step 23i), `lucidc check Math.luc`: read as a
    // build reads it, its functions checked in it. With functions, it is the last of `libraries`,
    // after those that it imports.
    pub fn library(&mut self, path: &Path) -> FileResult<()> {
        let canonical = self
            .sources
            .canonical(path)
            .unwrap_or_else(|_| path.to_owned());
        self.load(&canonical, path).map(|_| ())
    }

    // The library of `path` checked alone (v0.23, step 23i): a contract without declarations of
    // its own that holds each function of the library and each of its constants whose text gives
    // the type, copied as a contract that imports them copies them, but at their place in the file
    // (its text is the source of the contract), with what they use of the libraries that it
    // imports. The type checker, the lowering and the warnings run on it as on a contract; Clarinet
    // does not. A diagnostic stands in the library, or in the library that it imports whose
    // function or constant it is about.
    fn alone(
        &self,
        path: &Path,
        canonical: &Path,
        source: &str,
        exports: &Exports,
    ) -> FileResult<crate::analysis::Analysed> {
        let shown = path.file_name().map_or_else(
            || path.display().to_string(),
            |f| f.to_string_lossy().into_owned(),
        );
        let origin = |n: &Name| Origin::Imported {
            at: n.at,
            end: n.end(),
            from: format!("\"./{shown}\""),
        };
        let constants: Vec<&Rc<Shared>> = (exports.constants.values())
            .filter(|c| c.file == canonical && c.untyped.is_none())
            .collect();
        let functions: Vec<&Rc<SharedFn>> = exports.functions.values().collect();
        let named = (constants
            .iter()
            .map(|c| (c.id(), (c.name.text.clone(), origin(&c.name)))))
        .chain(
            functions
                .iter()
                .map(|f| (f.id(), (f.name.text.clone(), origin(&f.name)))),
        )
        .collect();
        let mut module = Parser::parse_all(source).map_err(|e| syntax(path, source, &e))?;
        // The contracts and the traits that it imports (v0.23, step 23k), checked at their place
        // there as a contract's imports are.
        let (imports, others): (Vec<Decl>, Vec<Decl>) = (std::mem::take(&mut module.decls)
            .into_iter())
        .partition(|d| matches!(d.kind, DeclKind::Contract(..) | DeclKind::Use(..)));
        let traits = aliases(&imports);
        // Its functions, read again by the copy, and its structs and type aliases, which the
        // copies write expanded, kept for the index of its names (index.rs) once it is checked.
        let (own, types): (Vec<Decl>, Vec<Decl>) = (others.into_iter())
            .filter(|d| d.origin == Origin::Source)
            .filter(|d| {
                matches!(
                    d.kind,
                    DeclKind::Fn(..) | DeclKind::Struct(..) | DeclKind::Alias(..)
                )
            })
            .partition(|d| matches!(d.kind, DeclKind::Fn(..)));
        let preamble = imports.len();
        let mut decls = imports;
        let mut copy = Copy {
            path,
            source,
            emission: self.emission,
            named,
            done: BTreeSet::new(),
            decls: &mut decls,
            registry: &self.functions,
            merged: source.to_owned(),
            segments: vec![],
            parsed: BTreeMap::from([(canonical.to_owned(), own)]),
            functions: vec![],
            traits,
            uses: vec![],
        };
        let mut constants = constants;
        constants.sort_by_key(|c| c.name.at);
        for c in constants {
            copy.constant(c, &c.name.text, (0, 0), "constant")?;
        }
        let mut functions = functions;
        functions.sort_by_key(|f| f.name.at);
        for f in functions {
            copy.function(f, &f.name.text, (0, 0))?;
        }
        let (merged, segments, functions, uses) =
            (copy.merged, copy.segments, copy.functions, copy.uses);
        decls.splice(preamble..preamble, uses);
        decls.extend(functions);
        module.decls = decls;
        module.source = merged.into();
        module.segments = segments;
        module.resolved = true;
        // Its doc comments and its imports are its file's (`unused`).
        module.strays = vec![];
        module.allow = self.allow.iter().map(|a| Allow::implied(a)).collect();
        module.emission = self.emission;
        let parsed = crate::Parsed {
            name: "module".to_owned(),
            path: path.to_owned(),
            source: source.to_owned(),
            module,
            entry: None,
            tested: None,
        };
        let version = crate::clarity_version(crate::EPOCH).expect("the target");
        let known = crate::analysis::externals(&self.contracts, &self.dependencies, &self.sources);
        let mut analysed = crate::analysis::analysed(vec![parsed], known, version);
        let mut checked = analysed.remove(0);
        checked.module.decls.extend(types);
        Ok(checked)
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
        let mut fns = vec![];
        // The traits that the file imports, by alias, which its functions name (v0.23, step 23k).
        let traits: BTreeMap<String, TraitPath> = (module.decls.iter())
            .filter_map(|d| match &d.kind {
                DeclKind::Use(alias, path) => Some((alias.text.clone(), path.clone())),
                _ => None,
            })
            .collect();
        for d in module.decls {
            if d.origin != Origin::Source {
                continue;
            }
            if library && matches!(d.kind, DeclKind::Fn(..)) {
                fns.push(d);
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
        let done = std::mem::take(&mut constants.done);
        let functions = Self::functions(
            (path, canonical, source),
            fns,
            (&done, &traits),
            imported,
            &mut scope,
        )?;
        let mut shared = BTreeMap::new();
        let mut refused = BTreeMap::new();
        for (name, result) in done {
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
                functions,
                others,
            },
            library,
            module.imports,
        ))
    }

    // The functions of a library (v0.23), checked in its scope: each name that a body reads is a
    // binding of the function, or a constant, a function, a struct or a type alias of the file or
    // of the files it imports, or a word of the standard library; each trait that a type names,
    // one that the file imports (step 23k). A `clarity` block is refused. Every error of every
    // function, each at its place in the file.
    fn functions(
        (path, canonical, source): (&Path, &Path, &str),
        fns: Vec<Decl>,
        (constants, traits): (&Values, &BTreeMap<String, TraitPath>),
        imported: &mut Imported,
        scope: &mut Scope,
    ) -> FileResult<BTreeMap<String, Rc<SharedFn>>> {
        let line = |at: At| source[..at.min(source.len())].matches('\n').count() + 1;
        let mut errors = vec![];
        let mut own: BTreeMap<String, At> = BTreeMap::new();
        for d in &fns {
            let DeclKind::Fn(_, n, ..) = &d.kind else {
                continue;
            };
            if let Some(item) = imported.items.iter().find(|i| i.local == n.text) {
                errors.push(error_on(
                    n,
                    format!(
                        "`{n}` is already imported (line {}); rename the function, or import it \
                         under another name with `as`",
                        line(item.at)
                    ),
                ));
            } else if let Some(&first) = own.get(&n.text) {
                errors.push(error_on(
                    n,
                    format!(
                        "duplicate name `{n}`: the function `{n}` (line {}) already has it; \
                         rename the function",
                        line(first)
                    ),
                ));
            }
            own.entry(n.text.clone()).or_insert(n.at);
        }
        let types = Rc::new(scope.resolved.clone());
        let text: Rc<str> = source.into();
        let mut out = BTreeMap::new();
        // A trait stands in the type of a function, not in a struct nor in a type alias.
        scope.traits = true;
        for mut d in fns {
            let DeclKind::Fn(_, n, params, ret, body) = &mut d.kind else {
                continue;
            };
            let mut walk = Body {
                constants,
                traits,
                functions: &own,
                imported: &mut *imported,
                scope: &mut *scope,
                canonical,
                line: &line,
                uses: vec![],
                calls: vec![],
                named: vec![],
                errors: vec![],
            };
            visit_fn(&mut walk, params, ret, body, n.at);
            let (uses, calls, named, found) = (walk.uses, walk.calls, walk.named, walk.errors);
            if !found.is_empty() {
                errors.extend(found);
                continue;
            }
            out.insert(
                n.text.clone(),
                Rc::new(SharedFn {
                    file: canonical.to_owned(),
                    line: line(n.at),
                    name: n.clone(),
                    constants: uses,
                    calls,
                    traits: named,
                    types: types.clone(),
                    shown: path.to_owned(),
                    text: text.clone(),
                }),
            );
        }
        if errors.is_empty() {
            return Ok(out);
        }
        errors.sort_by_key(|e| e.at);
        Err(Failure(
            (errors.iter())
                .flat_map(|e| failure(Stage::Imports, path, source, e).0)
                .collect(),
        ))
    }

    // `unused-import` in a library: an imported name that none of its structs, constants and
    // functions reads. `@allow(unused-import)` before the import, or the `allow` of the manifest,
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

// The declarations copied into a contract, its source followed by the libraries whose functions
// it copies, and where each of these stands in it.
type Copied = (Vec<Decl>, String, Vec<TestFile>);
// Copies imported constants and functions into a contract, the constants and the functions they
// use first.
struct Copy<'a> {
    path: &'a Path,
    source: &'a str,
    emission: Mode,
    // The constants and the functions imported by name: their name in the contract and their
    // import. Any other is copied under its own name.
    named: BTreeMap<(PathBuf, String), (String, Origin)>,
    done: BTreeSet<(PathBuf, String)>,
    decls: &'a mut Vec<Decl>,
    // The functions of the libraries read (v0.23).
    registry: &'a BTreeMap<(PathBuf, String), Rc<SharedFn>>,
    // The source of the contract followed by the text of each library whose functions it copies,
    // where each stands, and the functions of each, read there.
    merged: String,
    segments: Vec<TestFile>,
    parsed: BTreeMap<PathBuf, Vec<Decl>>,
    functions: Vec<Decl>,
    // The traits that the contract names, by their key, each under its alias: its own imports,
    // then those brought hidden (`uses`) for a copied function (v0.23, step 23k).
    traits: BTreeMap<TraitKey, String>,
    uses: Vec<Decl>,
}
impl Copy<'_> {
    // The name of a constant in the contract, copied there first if it is not yet. A constant
    // imported by name stands at its name in the import; one copied for another (`by`) stands
    // where that one does (`place`).
    // `user`: what `by` is, a constant or a function (v0.23).
    fn constant(
        &mut self,
        shared: &Rc<Shared>,
        by: &str,
        place: (At, At),
        user: &'static str,
    ) -> FileResult<String> {
        let id = shared.id();
        let (local, origin) = match self.named.get(&id) {
            Some((local, origin)) => (local.clone(), origin.clone()),
            None => (
                shared.name.text.clone(),
                Origin::Hidden {
                    from: shared.shown(),
                    by: by.to_owned(),
                    kinds: ("constant", user),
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
            let name = self.constant(dependency, &local, (at, end), "constant")?;
            rename.insert(used.clone(), name);
        }
        if let Some(literal) = &shared.untyped {
            let subject = match &origin {
                Origin::Hidden { by, kinds, .. } => format!(
                    "constant {}, which the imported {} `{by}` uses,",
                    shared.shown(),
                    kinds.1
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
    // The name of a function in the contract, copied there first if it is not yet (v0.23), with
    // the constants and the functions it uses; as for a constant, one imported by name stands at
    // its name in the import, one copied for another (`by`) where that one does (`place`). Its
    // parameters, its type and its body stand in the text of its file, after the contract's.
    fn function(&mut self, f: &Rc<SharedFn>, by: &str, place: (At, At)) -> FileResult<String> {
        let id = f.id();
        let (local, origin) = match self.named.get(&id) {
            Some((local, origin)) => (local.clone(), origin.clone()),
            None => (
                f.name.text.clone(),
                Origin::Hidden {
                    from: f.shown(),
                    by: by.to_owned(),
                    kinds: ("function", "function"),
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
        for (used, constant) in &f.constants {
            let name = self.constant(constant, &local, (at, end), "function")?;
            rename.insert(used.clone(), name);
        }
        for (used, callee) in &f.calls {
            let callee = self.registry.get(callee).cloned().expect("a function read");
            let name = self.function(&callee, &local, (at, end))?;
            rename.insert(used.clone(), name);
        }
        let mut traits = BTreeMap::new();
        for (alias, path) in &f.traits {
            let name = self.used_trait(f, alias, path, &local, (at, end));
            traits.insert(alias.clone(), name);
        }
        let mut decl = self.read(f);
        let DeclKind::Fn(visibility, name, params, ret, body) = &mut decl.kind else {
            unreachable!("a function of a library")
        };
        let mut copied = Name::new(at, local.clone(), false);
        if local == f.name.text {
            copied.published = f.name.published.clone();
        }
        *name = copied;
        *visibility = "private".to_owned();
        let mut renamer = Renamer {
            rename: &rename,
            types: &f.types,
            traits: &traits,
        };
        visit_fn(&mut renamer, params, ret, body, decl.at);
        decl.origin = origin;
        self.functions.push(decl);
        Ok(local)
    }
    // The alias of a trait that the function `f` names by `alias` (v0.23, step 23k): the contract's
    // when it imports the same trait, else `alias`, under which it is brought hidden, standing
    // where the function that uses it (`by`) does (`place`), as a constant copied for it does.
    fn used_trait(
        &mut self,
        f: &SharedFn,
        alias: &str,
        path: &TraitPath,
        by: &str,
        place: (At, At),
    ) -> String {
        let key = trait_key(path);
        if let Some(name) = self.traits.get(&key) {
            return name.clone();
        }
        let file = f.shown.file_name().map_or_else(
            || f.shown.display().to_string(),
            |f| f.to_string_lossy().into_owned(),
        );
        let line = f.text[..path.name.at.min(f.text.len())]
            .matches('\n')
            .count()
            + 1;
        let mut trait_path = path.clone();
        trait_path.contract.name.at = place.0;
        trait_path.name.at = place.0;
        self.uses.push(Decl::new(
            place.0,
            DeclKind::Use(Name::new(place.0, alias.to_owned(), false), trait_path),
            Origin::Hidden {
                from: format!("`{alias}` of `{file}` (line {line})"),
                by: by.to_owned(),
                kinds: ("trait", "function"),
            },
        ));
        self.traits.insert(key, alias.to_owned());
        alias.to_owned()
    }
    // The declaration of `f` read in the text of its file, placed after the contract's source and
    // the files placed before it.
    fn read(&mut self, f: &SharedFn) -> Decl {
        if !self.parsed.contains_key(&f.file) {
            self.merged.push('\n');
            let base = self.merged.len();
            self.merged.push_str(&f.text);
            let end = self.merged.len();
            let parsed = Parser::parse_at(&self.merged[..end], base)
                .unwrap_or_else(|_| unreachable!("a library read"));
            self.segments.push(TestFile {
                base,
                end,
                shown: f.shown.display().to_string(),
                path: f.shown.clone(),
                source: f.text.as_ref().into(),
            });
            let fns = (parsed.decls.into_iter())
                .filter(|d| d.origin == Origin::Source && matches!(d.kind, DeclKind::Fn(..)))
                .collect();
            self.parsed.insert(f.file.clone(), fns);
        }
        let fns = self.parsed.get_mut(&f.file).expect("parsed");
        let i = (fns.iter())
            .position(|d| matches!(&d.kind, DeclKind::Fn(_, n, ..) if n.text == f.name.text))
            .expect("a function of its file");
        fns.swap_remove(i)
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
    // Reading the types of the functions of a library (v0.23, step 23k), where a trait that the
    // file imports stands (`Body::ty`).
    traits: bool,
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
            Type::Trait(_) if self.traits => ty.clone(),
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

// ---- The functions of a library (v0.23, step 23h) ----

const CLARITY_BLOCK: &str = "a `clarity` block is not available in a function of a module: write \
    the expression in Lucid, or declare the function in the contract";

// An error at a name or an expression of a library.
fn error_on(x: &impl Spanned, message: String) -> Error {
    let (at, end) = x.span();
    Error {
        at,
        end: Some(end),
        message,
        ..Error::default()
    }
}

// What a name of a function is where it stands: a binding it introduces, a name it reads, or a
// function it calls.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Bound,
    Read,
    Called,
}
// The bindings in scope, by the key of their spelling (`Name::key`), each with its position.
type InScope = Vec<(String, At)>;
fn local(scope: &InScope, n: &Name) -> bool {
    let key = n.key();
    scope.iter().any(|(k, _)| *k == key)
}
// What a walk of a function does with its names, its expressions and its types.
trait Visit {
    fn name(&mut self, n: &mut Name, used: Use, scope: &InScope);
    fn expr(&mut self, _e: &Expr, _scope: &InScope) {}
    fn ty(&mut self, _t: &mut Type, _at: At) {}
}
// The parameters, the type and the body of a function, in the order of the source.
fn visit_fn(v: &mut dyn Visit, params: &mut Params, ret: &mut Type, body: &mut Block, at: At) {
    let mut scope = vec![];
    for (n, t) in params.iter_mut() {
        v.ty(t, n.at);
        bind(v, n, &mut scope);
    }
    v.ty(ret, at);
    visit_block(v, body, &mut scope);
}
fn bind(v: &mut dyn Visit, n: &mut Name, scope: &mut InScope) {
    if n.placeholder() {
        return;
    }
    v.name(n, Use::Bound, scope);
    scope.push((n.key(), n.at));
}
fn visit_block(v: &mut dyn Visit, b: &mut Block, scope: &mut InScope) {
    let mark = scope.len();
    for s in &mut b.stmts {
        match s {
            Stmt::Let(_, n, t, e) => {
                if let Some(t) = t {
                    v.ty(t, n.at);
                }
                visit_expr(v, e, scope);
                bind(v, n, scope);
            }
            Stmt::Store(_, place, _, e) | Stmt::Require(_, place, e) => {
                visit_expr(v, place, scope);
                visit_expr(v, e, scope);
            }
            Stmt::If(c) => visit_cond(v, c, scope),
            Stmt::Eval(e) | Stmt::Check(_, _, e) => visit_expr(v, e, scope),
        }
    }
    visit_expr(v, &mut b.tail, scope);
    scope.truncate(mark);
}
fn visit_cond(v: &mut dyn Visit, c: &mut Cond, scope: &mut InScope) {
    let mark = scope.len();
    let mut other = None;
    match &mut c.test {
        Test::Bool(e) => visit_expr(v, e, scope),
        Test::Let {
            binding,
            subject,
            other: o,
            ..
        } => {
            visit_expr(v, subject, scope);
            bind(v, binding, scope);
            other = o.as_mut();
        }
    }
    visit_block(v, &mut c.then, scope);
    scope.truncate(mark);
    if let Some(o) = other {
        bind(v, o, scope);
    }
    match &mut c.otherwise {
        Some(Else::If(next)) => visit_cond(v, next, scope),
        Some(Else::Block(b)) => visit_block(v, b, scope),
        None => {}
    }
    scope.truncate(mark);
}
fn visit_expr(v: &mut dyn Visit, e: &mut Expr, scope: &mut InScope) {
    use ExprKind::*;
    v.expr(e, scope);
    let at = e.at;
    match &mut e.kind {
        Namespace(_) | Literal(_) | Path(_) | Intrinsic(_) | Native(..) => {}
        Name(n) => v.name(n, Use::Read, scope),
        Member(x, _) | Unary(_, x) | Try(x) | Force(x) => visit_expr(v, x, scope),
        Index(x, y) | Binary(_, x, y) | Unwrap(x, y) => {
            visit_expr(v, x, scope);
            visit_expr(v, y, scope);
        }
        Call(target, args) => {
            match &mut target.kind {
                Name(n) => v.name(n, Use::Called, scope),
                _ => visit_expr(v, target, scope),
            }
            for a in args {
                visit_expr(v, a, scope);
            }
        }
        List(items) => {
            for x in items {
                visit_expr(v, x, scope);
            }
        }
        Branch(c, then, otherwise) => {
            visit_expr(v, c, scope);
            visit_block(v, then, scope);
            visit_block(v, otherwise, scope);
        }
        Match(x, arms, _) => {
            visit_expr(v, x, scope);
            let arm = |v: &mut dyn Visit, a: &mut BoundArm, scope: &mut InScope| {
                let mark = scope.len();
                bind(v, &mut a.name, scope);
                visit_block(v, &mut a.body, scope);
                scope.truncate(mark);
            };
            match &mut **arms {
                MatchArms::Optional { some, none } => {
                    arm(v, some, scope);
                    visit_block(v, none, scope);
                }
                MatchArms::Response { ok, err } => {
                    arm(v, ok, scope);
                    arm(v, err, scope);
                }
            }
        }
        Tuple(fields) => {
            for (_, x) in fields {
                visit_expr(v, x, scope);
            }
        }
        Spread(base, fields, _) => {
            visit_expr(v, base, scope);
            for (_, x) in fields {
                visit_expr(v, x, scope);
            }
        }
        Assets(assets) => {
            if let Some(owner) = &mut assets.owner {
                visit_expr(v, owner, scope);
            }
            for a in &mut assets.allowances {
                for x in a.args.iter_mut().flatten() {
                    visit_expr(v, x, scope);
                }
            }
            visit_block(v, &mut assets.body, scope);
        }
        Decode(t, x) => {
            v.ty(t, at);
            visit_expr(v, x, scope);
        }
    }
}

// A function of a library read in its scope (`Modules::functions`): the constants and the
// functions it names, and the errors.
struct Body<'a, 'b> {
    constants: &'a Values,
    // The traits that the file imports, by alias (v0.23, step 23k).
    traits: &'a BTreeMap<String, TraitPath>,
    // The functions of the file, by name, at the position of the name.
    functions: &'a BTreeMap<String, At>,
    imported: &'b mut Imported,
    scope: &'b mut Scope,
    canonical: &'a Path,
    line: &'a dyn Fn(At) -> usize,
    uses: Vec<(String, Rc<Shared>)>,
    calls: Vec<(String, (PathBuf, String))>,
    // The traits that its types name.
    named: Vec<(String, TraitPath)>,
    errors: Vec<Error>,
}
impl Body<'_, '_> {
    // A name of the file or of its imports, recorded as a use, once: whether it is one.
    fn found(&mut self, n: &Name) -> bool {
        let text = &n.text;
        if self.uses.iter().any(|(u, _)| u == text) || self.calls.iter().any(|(c, _)| c == text) {
            return true;
        }
        if let Some(constant) = self.constants.get(text) {
            match constant {
                Ok(shared) => self.uses.push((text.clone(), shared.clone())),
                Err(why) => self.errors.push(error_on(
                    n,
                    format!("the constant `{n}` cannot be copied with the function: {why}"),
                )),
            }
            return true;
        }
        if let Some(shared) = self.imported.constants.get(text).cloned() {
            self.imported.mark(text);
            self.uses.push((text.clone(), shared));
            return true;
        }
        if self.functions.contains_key(text) {
            let id = (self.canonical.to_owned(), text.clone());
            self.calls.push((text.clone(), id));
            return true;
        }
        if let Some(f) = self.imported.functions.get(text).cloned() {
            self.imported.mark(text);
            self.calls.push((text.clone(), f.id()));
            return true;
        }
        false
    }
    // An unknown name, with the name of the scope close to it (lower.rs, `unknown`).
    fn unknown(&mut self, n: &Name, message: String, scope: &InScope) {
        let mut candidates: Vec<(&str, String, Option<usize>)> = vec![];
        for (key, at) in scope {
            candidates.push(("binding", key.replace('-', "_"), Some((self.line)(*at))));
        }
        for (name, c) in self.constants {
            if let Ok(shared) = c {
                candidates.push(("constant", name.clone(), Some(shared.line)));
            }
        }
        for (name, at) in self.functions {
            candidates.push(("function", name.clone(), Some((self.line)(*at))));
        }
        for item in &self.imported.items {
            if self.imported.constants.contains_key(&item.local)
                || self.imported.functions.contains_key(&item.local)
            {
                candidates.push((
                    "imported name",
                    item.local.clone(),
                    Some((self.line)(item.at)),
                ));
            }
        }
        candidates.retain(|c| !c.1.starts_with('_'));
        let chosen = names::closest(&n.text, candidates.iter().map(|c| c.1.as_str()));
        let mut e = error_on(n, message);
        if let Some(chosen) = chosen.map(str::to_owned) {
            let (label, spelled, line) = candidates
                .into_iter()
                .find(|c| c.1 == chosen)
                .expect("a candidate");
            let line = line.map_or(String::new(), |l| format!(" (line {l})"));
            e.message = format!(
                "{}; close name: {label} {}{line}",
                e.message,
                names::code(&spelled)
            );
            e.names_mut().replacement = Some(spelled);
        } else {
            e.names_mut();
        }
        self.errors.push(e);
    }
    // Each trait that `t` names, one that the file imports: recorded once.
    fn traits(&mut self, t: &Type) {
        match t {
            Type::Trait(n) => {
                if self.named.iter().any(|(alias, _)| *alias == n.text) {
                    return;
                }
                match self.traits.get(&n.text).filter(|_| !n.exact) {
                    Some(path) => {
                        self.imported.mark(&n.text);
                        self.named.push((n.text.clone(), path.clone()));
                    }
                    // As in a contract (lower.rs).
                    None => self
                        .errors
                        .push(error_on(n, format!("unknown trait `{n}`"))),
                }
            }
            Type::Tuple(fields) => {
                for (_, t) in fields.iter() {
                    self.traits(t);
                }
            }
            Type::Form(_, args) => {
                for t in args {
                    self.traits(t);
                }
            }
            Type::Named(_) | Type::Alias(_) | Type::Bound(_) => {}
        }
    }
}
impl Visit for Body<'_, '_> {
    fn name(&mut self, n: &mut Name, used: Use, scope: &InScope) {
        if used == Use::Bound || local(scope, n) {
            return;
        }
        if used == Use::Called
            && !n.exact
            && matches!(
                n.text.as_str(),
                "ok" | "err" | "some" | "print" | "to_consensus_buff"
            )
        {
            return;
        }
        // A root or a function of the standard library misplaced: the copy says what it is.
        if !n.exact && names::reserved(&n.text) {
            return;
        }
        if !n.exact && self.found(n) {
            return;
        }
        let message = match used {
            Use::Called => format!("unknown function `{n}`"),
            _ => format!("unknown value `{n}`"),
        };
        self.unknown(n, message, scope);
    }
    fn expr(&mut self, e: &Expr, _scope: &InScope) {
        if let ExprKind::Native(..) = &e.kind {
            self.errors.push(error_on(e, CLARITY_BLOCK.to_owned()));
        }
    }
    fn ty(&mut self, t: &mut Type, at: At) {
        self.traits(t);
        if let Err(e) = self.scope.ty(t, at) {
            self.errors.push(e);
        }
        for n in std::mem::take(&mut self.scope.read) {
            self.imported.mark(&n);
        }
    }
}

// The copy of a function in a contract: each constant and function it names under its name in
// the contract, each struct and type alias expanded.
struct Renamer<'a> {
    rename: &'a BTreeMap<String, String>,
    types: &'a BTreeMap<String, Type>,
    // Each trait under its alias in the contract (v0.23, step 23k).
    traits: &'a BTreeMap<String, String>,
}
impl Visit for Renamer<'_> {
    fn name(&mut self, n: &mut Name, used: Use, scope: &InScope) {
        if used == Use::Bound || n.exact || local(scope, n) {
            return;
        }
        if let Some(local) = self.rename.get(&n.text) {
            n.text = local.clone();
        }
    }
    fn ty(&mut self, t: &mut Type, _at: At) {
        *t = expanded(t, self.types, self.traits);
    }
}
// A type of a library written with the structs and the type aliases expanded, and each trait under
// its alias in the contract.
fn expanded(t: &Type, types: &BTreeMap<String, Type>, traits: &BTreeMap<String, String>) -> Type {
    match t {
        Type::Named(n) | Type::Alias(n) => types.get(n).cloned().unwrap_or_else(|| t.clone()),
        Type::Tuple(fields) => Type::Tuple(Rc::new(
            fields
                .iter()
                .map(|(n, t)| (n.clone(), expanded(t, types, traits)))
                .collect(),
        )),
        Type::Form(n, args) => Type::Form(
            n.clone(),
            args.iter().map(|t| expanded(t, types, traits)).collect(),
        ),
        Type::Trait(n) => {
            let mut n = n.clone();
            if let Some(alias) = traits.get(&n.text) {
                n.text = alias.clone();
            }
            Type::Trait(n)
        }
        Type::Bound(_) => t.clone(),
    }
}

// The names that the declarations of a contract take in its Clarity, and the keys of the
// spellings that `@name` publishes under another name, which a binding cannot take either.
fn clarity_names(decls: &[Decl]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for d in decls {
        match &d.kind {
            DeclKind::Const(n, ..)
            | DeclKind::State(n, ..)
            | DeclKind::Map(n, ..)
            | DeclKind::Ft(n, _)
            | DeclKind::Nft(n, _)
            | DeclKind::Fn(_, n, ..)
            | DeclKind::Trait(n, _)
            | DeclKind::Contract(n, _) => {
                out.insert(n.clarity());
                out.insert(n.key());
            }
            DeclKind::Native(forms) => {
                for f in forms {
                    let named = match (f.head(), f.items.get(1)) {
                        ("define-public" | "define-private" | "define-read-only", Some(sig)) => {
                            sig.items.first()
                        }
                        (head, named) if head.starts_with("define-") => named,
                        _ => None,
                    };
                    if let Some(n) = named {
                        out.insert(n.text.clone());
                    }
                }
            }
            _ => {}
        }
    }
    out
}
// Collisions: a parameter or a binding of the copy of a function whose Clarity name a declaration
// of the contract takes (`taken`), which Clarity would refuse, is published in the copy under
// that name followed by `-1`, or the first number that makes it free, in the copy only: its
// references find it by its spelling. The same binding gets the same name in each copy of the
// function in a contract.
fn rebind(params: &mut Params, ret: &mut Type, body: &mut Block, at: At, taken: &BTreeSet<String>) {
    struct Bindings(BTreeSet<String>);
    impl Visit for Bindings {
        fn name(&mut self, n: &mut Name, used: Use, _: &InScope) {
            if used == Use::Bound {
                self.0.insert(n.clarity());
            }
        }
    }
    struct Rebind<'a> {
        taken: &'a BTreeSet<String>,
        bound: BTreeSet<String>,
        fresh: BTreeMap<String, String>,
    }
    impl Visit for Rebind<'_> {
        fn name(&mut self, n: &mut Name, used: Use, _: &InScope) {
            let clarity = n.clarity();
            if used != Use::Bound
                || !(self.taken.contains(&clarity) || self.taken.contains(&n.key()))
            {
                return;
            }
            let fresh = match self.fresh.get(&clarity) {
                Some(fresh) => fresh.clone(),
                None => {
                    let fresh = (1..)
                        .map(|i| format!("{clarity}-{i}"))
                        .find(|f| !self.taken.contains(f) && !self.bound.contains(f))
                        .expect("a free name");
                    self.bound.insert(fresh.clone());
                    self.fresh.insert(clarity, fresh.clone());
                    fresh
                }
            };
            n.published = Some((n.at, fresh));
        }
    }
    let mut bindings = Bindings(BTreeSet::new());
    visit_fn(&mut bindings, params, ret, body, at);
    let mut rebind = Rebind {
        taken,
        bound: bindings.0,
        fresh: BTreeMap::new(),
    };
    visit_fn(&mut rebind, params, ret, body, at);
}
