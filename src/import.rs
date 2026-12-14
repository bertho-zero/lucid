// The core of `lucidc import` (v0.17, step 17d): a Clarity contract in, a Lucid contract out,
// with the report of what could not be written in Lucid. Outside the feature `cli`, as
// `verify.rs` is, so that the playground calls it (step 17g, `lucid_import`); the project written
// and its check are import/project.rs, shared by the command (step 17e, import/cli.rs) and the
// playground.
//
// Exact or refused. Every version of Clarity is read; what has no exact form in Clarity 7, the
// only target, refuses the import with its reason: `at-block` (nothing in Clarity 5 and later
// reads the past), `get-block-info?` (Clarity 1 and 2 read its height as a tenure height since
// epoch 3.0, which no form of Clarity 3 and later maps to a block), `with-stacking` (removed in
// Clarity 6), a published name that Clarity 7 reserves, a parameter or a binding named like a
// definition (Clarity 7 refuses the first, its VM the second). What Lucid cannot write goes,
// whole, into a `clarity { }` block, migrated to Clarity 7, under a `// lucidc import: <reason>`
// line: a fallback per definition (D6), the rest in Lucid, calling and called by the definitions
// of the blocks by name. Since step 17l, what the import did is said in the code, at its line,
// and nowhere else: a migration under the same mark, above the statement or the block that holds
// it, and a constant renamed beyond the rule of Naming by its name in the original.
//
// How it works: the source is read by the reader of `clarity` blocks (lexer.rs,
// `clarity_source`), with its `;;` comments and its tuples split at `:` and `,`. Each definition
// is written in Lucid from the mapping of `primitives.json` (`lucid_name`), or kept in Clarity
// with its reason. The text is then compiled by the stages of Lucid, Clarinet apart, against the
// dependencies given: a definition that Lucid refuses goes into a block with the message of the
// compiler as its reason, until the contract compiles. The return types come from the interface
// when there is one, and from the type checker otherwise (D5): the contract is first checked
// with its results unknown, and the types inferred are written. An integer literal keeps its
// suffix `u` but where the type checker infers it a `uint` (D10), the Clarity compiled
// staying the same. The layout is that of `lucidc fmt`.
//
// Names (PLAN, v0.17): the published names are kept, through `@name` when the Clarity name has
// no Lucid spelling, a field through backticks; the constants take the spelling of Lucid
// (`err-owner-only` becomes `ERR_OWNER_ONLY`), or keep their name through `@name` with
// `keep_names`; a binding is renamed only when it has no spelling or the spelling is taken; a
// trait alias is written in PascalCase. Comments (D11): the `;;` comments before a definition
// stand before its declaration, a comment on the line of a form after it, and a comment inside
// a definition before the statement that holds it.
use crate::ast::{At, Sexp};
use crate::diagnostics::{
    Diagnostic, Stage, ARITY, DEFAULT_FIELDS, EMPTY_ELEMENT, FOLD_INITIAL, PROPAGATION_ALWAYS_OK,
    TUPLE_FIELDS,
};
use crate::lexer::Lexer;
use crate::types::{self, Ty};
use crate::{analysis, modules, names, Parsed};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

// The command, `lucidc import ADDRESS.name | FILE.clar` (step 17e): the network and the folder
// written.
#[cfg(feature = "cli")]
pub mod cli;
// The project that the import writes, its check and its report, which the command and the
// playground share (step 17g).
pub mod project;
// Contracts converted at an id made the project's own, `lucidc own` (step 22e), which the
// playground shares.
pub mod own;

// What the import reads.
pub struct Input<'a> {
    // The Clarity source, as deployed or written.
    pub source: &'a str,
    // Its version of Clarity, 1 to 7.
    pub version: u8,
    // The deployment name of the contract: it gives the label of the Lucid contract. The id of a
    // deployed contract, `SP….name`, for one converted into a project that deploys the Lucid at
    // that id (step 17j): there, `.name` is the contract itself, written by its id too.
    pub name: &'a str,
    // Its interface as Clarinet writes it (`contract interface`, what `lucidc deps add` keeps
    // beside a source), when known: the return types of the functions.
    pub interface: Option<&'a Value>,
    // The contracts it names, as it names them: their results type its calls.
    pub dependencies: &'a [Dependency],
    // The constants keep their Clarity name through `@name` (`--keep-names`).
    pub keep_names: bool,
    // The address that deployed the contract, for a contract imported from its id (step 17e): a
    // contract of that deployer, `.name`, is written `'ADDRESS.name`, and is a dependency under
    // that id. `None` for a local file, whose `.name` stays a contract of the project.
    pub deployer: Option<&'a str>,
}
// A contract that the source names: `name` for `.name`, `ADDRESS.name` for `'ADDRESS.name`.
#[derive(Clone, Debug)]
pub struct Dependency {
    pub name: String,
    pub source: String,
    // Its interface, as Clarinet writes it, or its epoch and version alone (a `.json` beside a
    // file given with `--dep`): its version lets a function take a name of a trait method.
    pub interface: Option<Value>,
}
// The Lucid contract, formatted, and what the import did.
#[derive(Debug)]
pub struct Imported {
    pub lucid: String,
    // The label of the contract, `contract Label { … }`.
    pub label: String,
    // Each definition kept in a `clarity` block, each Clarity 1–3 form migrated, in the order of
    // the source.
    pub notes: Vec<Note>,
    // The `;;` comments of the source kept, in Lucid or in a block, and their number.
    pub comments: (usize, usize),
    // The definitions of the source, `define-…` forms: those of the notes of kind `Clarity` with
    // a definition are in blocks, the others in Lucid.
    pub definitions: usize,
    // The forms run at deployment written in `init` (step 18d); those kept in blocks are notes.
    pub init: usize,
    // The constants that the Lucid publishes under another name, and those that keep their name
    // through `@name` because their spelling is taken (step 17h), in the order of the source.
    pub constants: Vec<Constant>,
    // The `clarity` blocks that keep the lines of the original, line for line (step 23d): where
    // an error that Clarinet finds in one stands in the original.
    pub blocks: Vec<Block>,
}
// A `clarity` block whose lines are those of the original: its first line in the Lucid, the
// line after `clarity {`, the line of the original that it holds, and how many lines it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub line: usize,
    pub lucid_line: usize,
    pub lines: usize,
}
impl Imported {
    // The line of the original that the line `lucid_line` of the Lucid holds, in a block that
    // keeps the original's lines; `None` elsewhere.
    pub fn original_line(&self, lucid_line: usize) -> Option<usize> {
        self.blocks
            .iter()
            .find(|b| b.lucid_line <= lucid_line && lucid_line < b.lucid_line + b.lines)
            .map(|b| b.line + (lucid_line - b.lucid_line))
    }
}
// A constant renamed by the import (`err-owner-only`, `ERR_OWNER_ONLY`), or kept under its name
// (`@name("sBTC") const SBTC_2`) because the spelling of Lucid it would take is taken by another
// constant or a definition (`taken`, that spelling).
#[derive(Clone, Debug, PartialEq)]
pub struct Constant {
    pub clarity: String,
    pub lucid: String,
    pub published: String,
    pub taken: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    // Definitions kept in a `clarity` block.
    Clarity,
    // A form of Clarity 1–3 written as Clarity 7 has it.
    Migration,
    // A principal of the address that deployed the contract, written in its code, in a contract
    // imported from its id into a new project (step 22d): kept, it names that address in a copy
    // deployed from another one.
    Address,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    // The line of the source, from 1.
    pub line: usize,
    // Its line in the Lucid, from 1: in a block, the line of the Clarity it notes; in Lucid, the
    // line of what the migration wrote, or of the declaration that holds it.
    pub lucid_line: usize,
    pub kind: Kind,
    // The definition, by its Clarity name; none for code run at deployment.
    pub definition: Option<String>,
    pub reason: String,
}
// Why the contract cannot be imported, and where, when a line says it.
#[derive(Debug, PartialEq)]
pub struct Refusal {
    pub line: Option<usize>,
    pub reason: String,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Clarity => "clarity",
            Kind::Migration => "migration",
            Kind::Address => "address",
        }
    }
}

// The marker of a definition kept in Clarity, and of a migration that asks for a review.
const MARK: &str = "lucidc import";
// The reason of a principal of the original's deployer, kept (step 22d).
pub(crate) const ADDRESS_NOTE: &str = "the address of the original's deployer: a copy deployed \
                                       from another address still names it";
// The return type written while the type checker infers the real one (D5).
const UNKNOWN_RESULT: &str = "LucidImportResult";
// What `as-contract` asks for in Clarity 7 (D9).
const ALL_ASSETS: &str = "as contract with all_assets_unsafe";
const AS_CONTRACT_NOTE: &str = "`as-contract` (Clarity 1–3) written `as contract with \
                                 all_assets_unsafe`: give the allowances that the body needs";
// `try!` on a response that is never an error, in a `clarity` block (step 17h).
const NEVER_ERRS_NOTE: &str = "`try!` on a response that is never an error written \
                               `unwrap-panic`: Clarity 7 refuses `try!` where the type of the \
                               error is undetermined";
// The reason of the code run at deployment kept in blocks when lucidc refuses it in `init`.
const IN_INIT: &str = "code run at deployment: lucidc refuses it in `init`: ";
// The reason of a definition that lucidc refuses as Clarity 7 refuses its Clarity
// (`clarity7_refuses`), which refuses the import.
const AS_CLARITY_7: &str = "lucidc refuses it as Clarity 7 does: ";
// The line above such a block (D9).
const AS_CONTRACT_LINE: &str = "was `as-contract` (Clarity 1–3): write the allowances the body \
                                needs";
// The reason of a function kept in a block where what never runs, left out, would change the
// type that it publishes (D3 of v0.19).
const NEVER_RUNS: &str = "`var-set` gives `true`, so an exit or a branch never runs; left out, \
                          the function would publish another type";

type R<T> = Result<T, String>;

pub fn import(input: &Input) -> Result<Imported, Refusal> {
    if !(1..=7).contains(&input.version) {
        return Err(refusal(
            None,
            format!(
                "Clarity {} does not exist: the versions are 1 to 7",
                input.version
            ),
        ));
    }
    // A contract imported from its id: the contracts of its deployer named by their id. Into a
    // new project, which deploys it from another address, each principal of that address that its
    // code writes is noted (step 22d); not at its id (step 17j), where it keeps its address.
    let absolute: String;
    let qualified: Input;
    let mut addressed = None;
    let input = match input.deployer {
        Some(deployer) => {
            let named;
            (absolute, named) = of_deployer(input.source, deployer, input.name);
            if !names::contract_id(input.name) {
                addressed = Some((deployer.to_owned(), named.into_iter().collect()));
            }
            qualified = Input {
                source: &absolute,
                deployer: None,
                ..*input
            };
            &qualified
        }
        None => input,
    };
    let read = Lexer::clarity_source(input.source).map_err(|e| {
        refusal(
            Some(line(input.source, e.at)),
            format!("the source is not read as Clarity: {}", e.message),
        )
    })?;
    let plan = Plan {
        addressed,
        ..Plan::new(input, read.forms, read.comments)?
    };
    let mut fallen: BTreeMap<usize, String> = BTreeMap::new();
    // D5: the return types that the interface does not give, from the type checker, which
    // checks the contract with those results unknown.
    let mut results = plan.declared_results();
    if plan.inferred_wanted() {
        let mut rounds = 0;
        loop {
            rounds += 1;
            let written = settle(&plan, &mut fallen, &results, true)?;
            let compiled = compile(&plan, &written.text)?;
            if compiled.parsed {
                plan.infer_results(&mut results, &compiled, &written, &mut fallen);
                break;
            }
            if !fall(&plan, &written, &compiled, &mut fallen)? || rounds > plan.forms.len() + 2 {
                return Err(refused(&compiled));
            }
        }
    }
    // Written, compiled, and each definition that Lucid refuses kept in Clarity, until the
    // contract compiles.
    let mut rounds = 0;
    let (written, compiled) = loop {
        rounds += 1;
        let written = settle(&plan, &mut fallen, &results, false)?;
        let compiled = compile(&plan, &written.text)?;
        if compiled.errors.is_empty() {
            if !never_runs(&plan, &written, &compiled, &results, &mut fallen)? {
                break (written, compiled);
            }
            continue;
        }
        if !fall(&plan, &written, &compiled, &mut fallen)? || rounds > plan.forms.len() + 2 {
            return Err(refused(&compiled));
        }
    };
    // A definition that lucidc refuses as Clarity 7 refuses its Clarity (step 17h): kept in a
    // block, it would not deploy.
    for (&i, reason) in &fallen {
        if let Some(m) = reason.strip_prefix(AS_CLARITY_7) {
            return Err(refusal(
                Some(plan.lines.line(plan.forms[i].at)),
                format!(
                    "Clarity 7 refuses this Clarity, which Clarity {} admitted: {m}",
                    plan.version
                ),
            ));
        }
    }
    let text = literals(&plan, &written, &compiled);
    let lucid = crate::fmt::format(&text).map_err(|e| {
        let why = match e {
            crate::fmt::Error::Refused(errors) => {
                errors.first().map_or(String::new(), |e| e.message.clone())
            }
            crate::fmt::Error::Internal(m) => m,
        };
        refusal(
            None,
            format!("the formatter refuses the Lucid written ({why}): a fault of lucidc import"),
        )
    })?;
    let mut notes = written.notes;
    notes.sort_by_key(|n| (n.line, n.kind));
    notes.dedup();
    let blocks = lucid_lines(&plan, &written.decls, &lucid, &mut notes);
    Ok(Imported {
        lucid,
        label: plan.label.clone(),
        notes,
        comments: (written.comments_kept, plan.comments.len()),
        definitions: plan.forms.iter().filter(|f| defined(f).is_some()).count(),
        init: written.init,
        constants: plan.constants.clone(),
        blocks,
    })
}

// D3, step 17e: the source of a contract imported from its id, each contract of its deployer,
// `.name` or `.name.trait`, written `'DEPLOYER.name`: the project is deployed by another address,
// which has no such contract, and the id names the contract that the original named. The
// contract itself, `.own`, stays: it names the contract that the project deploys; unless the
// project deploys it at its id (step 17j), `own` that id, where `.own` is written by it too. Each
// edit stays on its line, so that the lines of the source are those of the original. With it,
// where the source written holds the principals of the deployer that the original writes,
// `'DEPLOYER` and `'DEPLOYER.name`, as values or contracts called (step 22d); not the traits of
// `use-trait` and `impl-trait`, which name an interface.
fn of_deployer(source: &str, deployer: &str, own: &str) -> (String, Vec<At>) {
    let Ok(read) = Lexer::clarity_source(source) else {
        return (source.to_owned(), vec![]);
    };
    let mut found = vec![];
    let mut named = vec![];
    for form in &read.forms {
        let traits = matches!(head(form), "use-trait" | "impl-trait");
        walk(form, &mut |s| {
            if !is_atom(s) {
                return;
            }
            let contract = s.text.strip_prefix('.').map(|r| r.split('.').next());
            if let Some(Some(contract)) = contract {
                if names::valid_name(contract) && contract != own {
                    found.push(s.at);
                }
            }
            let rest = s
                .text
                .strip_prefix('\'')
                .and_then(|t| t.strip_prefix(deployer));
            if rest.is_some_and(|r| r.is_empty() || r.starts_with('.')) && !traits {
                named.push(s.at);
            }
        });
    }
    let mut out = source.to_owned();
    found.sort_unstable();
    for &at in found.iter().rev() {
        out.insert_str(at, &format!("'{deployer}"));
    }
    // Each one after the insertions before it.
    let shift = deployer.len() + 1;
    let named = (named.into_iter())
        .map(|at| at + shift * found.partition_point(|&f| f < at))
        .collect();
    (out, named)
}

// The line in the Lucid of each note (step 17e), which the report gives. The formatter keeps the
// declarations of the text written in their order, so the declaration that holds a form is found
// among those of the Lucid parsed; a `clarity` block keeps its lines, so a line in it is the line
// of the original counted from its first form; in Lucid, a migration stands where the text it
// wrote (`written `…``) first appears in its declaration, or at the declaration. Gives the blocks
// that keep the lines of the original, line for line: those that hold as many lines as the forms
// that they keep span in the original. A migration may join lines, never split one (`text_of`
// keeps the lines of what it rewrites, and the forms it writes around them hold none), so that a
// block with all its lines lost none.
fn lucid_lines(plan: &Plan, decls: &[Decl], lucid: &str, notes: &mut [Note]) -> Vec<Block> {
    let parsed = crate::parser::Parser::parse(lucid).ok();
    let found: Vec<&crate::ast::Decl> = parsed.as_ref().map_or(vec![], |m| {
        let source = m.decls.iter();
        source
            .filter(|d| matches!(d.origin, crate::ast::Origin::Source))
            .collect()
    });
    let usable = found.len() == decls.len();
    let (lines, src) = (Lines::new(lucid), &plan.lines);
    // How many notes of each declaration and marker were placed already.
    let mut placed: HashMap<(usize, String), usize> = HashMap::new();
    for note in notes.iter_mut() {
        // The form on the line of the note, the one of its definition when two share the line.
        let covers = |f: &Sexp| src.line(f.at) <= note.line && note.line <= src.line(end(f));
        let named = |f: &Sexp| {
            let defines = defined(f).map(|(_, n)| n);
            note.definition.is_none() || defines == note.definition.as_deref()
        };
        let form = (plan.forms.iter().position(|f| covers(f) && named(f)))
            .or_else(|| plan.forms.iter().position(covers));
        let k = form.and_then(|i| decls.iter().position(|d| d.forms.contains(&i)));
        let (Some(k), true) = (k, usable) else {
            note.lucid_line = 1;
            continue;
        };
        let decl = found[k];
        let at = lines.line(decl.at);
        if decls[k].clarity {
            // The line after `clarity {`, which holds the first form of the block.
            let open = lucid[decl.at..].find('\n').map_or(decl.at, |n| decl.at + n);
            let first = src.line(plan.forms[decls[k].forms[0]].at);
            note.lucid_line = lines.line(open) + 1 + note.line.saturating_sub(first);
            continue;
        }
        note.lucid_line = at;
        if note.kind == Kind::Address {
            let text = &lucid[decl.at..decl.end.max(decl.at).min(lucid.len())];
            if let Some(offset) = address_at(plan, &decls[k].forms, text, note.line) {
                note.lucid_line = lines.line(decl.at + offset);
            }
            continue;
        }
        let marker = note
            .reason
            .split_once("written `")
            .and_then(|(_, rest)| rest.split_once('`'))
            .map(|(m, _)| m.to_owned());
        if let Some(marker) = marker {
            let n = placed.entry((k, marker.clone())).or_insert(0);
            let text = &lucid[decl.at..decl.end.max(decl.at).min(lucid.len())];
            // Not in the comment that says the migration (step 17l): in the code under it; and
            // whole, `x =` neither in `max =` nor in `x ==` (v0.19).
            let code = |at: &usize| {
                let start = text[..*at].rfind('\n').map_or(0, |i| i + 1);
                let whole = !text[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
                    && !text[*at + marker.len()..].starts_with('=');
                whole && !text[start..].trim_start().starts_with("//")
            };
            let mut found = text
                .match_indices(marker.as_str())
                .filter(|(at, _)| code(at));
            if let Some((offset, _)) = found.nth(*n) {
                note.lucid_line = lines.line(decl.at + offset);
            }
            *n += 1;
        }
    }
    let mut blocks = vec![];
    for (k, written) in decls.iter().enumerate() {
        if !usable || !written.clarity {
            continue;
        }
        let decl = found[k];
        // From the line after `clarity {` to the line before its `}`.
        let open = lucid[decl.at..].find('\n').map_or(decl.at, |n| decl.at + n);
        let Some(close) = lucid[..decl.end.min(lucid.len())].rfind('}') else {
            continue;
        };
        let lucid_line = lines.line(open) + 1;
        let held = lines.line(close).saturating_sub(lucid_line);
        let (first, last) = (written.forms[0], written.forms[written.forms.len() - 1]);
        let line = src.line(plan.forms[first].at);
        if held == src.line(end(&plan.forms[last])) + 1 - line {
            blocks.push(Block {
                line,
                lucid_line,
                lines: held,
            });
        }
    }
    blocks
}

// Where, in the Lucid `text` of a declaration written from `forms`, stands the first principal of
// the original's deployer that the original writes on its line `line` (step 22d): the principals
// of that address in these forms, those that the import writes by their id included, are those
// of the code of the Lucid, in their order; `None` when their numbers differ.
fn address_at(plan: &Plan, forms: &[usize], text: &str, line: usize) -> Option<At> {
    let (address, noted) = plan.addressed.as_ref()?;
    let marker = format!("'{address}");
    let mut atoms = vec![];
    for &i in forms {
        walk(&plan.forms[i], &mut |s| {
            let rest = s.text.strip_prefix(marker.as_str());
            if is_atom(s) && rest.is_some_and(|r| r.is_empty() || r.starts_with('.')) {
                atoms.push(s.at);
            }
        });
    }
    atoms.sort_unstable();
    // In the code, not in a comment; the whole address.
    let found: Vec<At> = (text.match_indices(marker.as_str()))
        .map(|(at, _)| at)
        .filter(|&at| {
            let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
            let next = text[at + marker.len()..].chars().next();
            !text[start..at].contains("//") && !next.is_some_and(|c| c.is_ascii_alphanumeric())
        })
        .collect();
    if found.len() != atoms.len() {
        return None;
    }
    let k = (atoms.iter()).position(|at| noted.contains(at) && plan.lines.line(*at) == line)?;
    Some(found[k])
}

// Whether a refusal of lucidc on a definition written in Lucid is one that the analysis of
// Clarity 7 makes of the same Clarity, which an older version admitted (step 17h), by the code of
// the error (v0.20): a call with another number of arguments than the function takes; two values
// joined whose tuples have other fields, one the fields of the other and more, `default-to` among
// them (Clarity 7 asks the same fields, as from epoch 4.1); the result of `fold` used where only
// its function's fits, which Clarity 7 types by the initial value too; `replace-at?` given an
// empty element; `try!` on a response whose error type is undetermined.
fn clarity7_refuses(code: Option<&str>) -> bool {
    matches!(
        code,
        Some(
            ARITY
                | DEFAULT_FIELDS
                | TUPLE_FIELDS
                | FOLD_INITIAL
                | EMPTY_ELEMENT
                | PROPAGATION_ALWAYS_OK
        )
    )
}
// Why a word of the source is a name that Clarity reads as a uint literal, `u` and a digit (step
// 17i): `u1x`, which no version of Clarity reads as a name, so that only a file holds one; or a
// contract so named in a reference, `.u1-token`, which Clarity 1 read and Clarity 7 reads as `.`
// and a uint. The import itself renames the bindings that it would spell so.
fn uint_name(text: &str) -> Option<String> {
    // `,` and `:` separate, as Clarity's lexer reads them.
    text.split([',', ':']).find_map(|word| {
        if word.starts_with(['\'', '.']) {
            let contract = word.split('.').skip(1).find(|s| names::uint_literal(s))?;
            return Some(format!(
                "`{word}`: Clarity 7 reads `.{contract}` as `.` and a uint literal, `u` and a \
                 digit, and no form of Clarity 7 names this contract"
            ));
        }
        // `u12` is a uint; `word[1..]` follows an ASCII `u`.
        let name = names::uint_literal(word) && !word[1..].bytes().all(|c| c.is_ascii_digit());
        name.then(|| {
            format!(
                "`{word}`: Clarity reads a word that starts with `u` and a digit as a uint \
                 literal, and refuses this one: no version of Clarity deploys the source"
            )
        })
    })
}
fn refusal(line: Option<usize>, reason: impl Into<String>) -> Refusal {
    Refusal {
        line,
        reason: reason.into(),
    }
}
// The contract written until the converter keeps no more definition in Clarity: a definition
// kept in Clarity changes how the others name it.
fn settle(
    plan: &Plan,
    fallen: &mut BTreeMap<usize, String>,
    results: &HashMap<String, String>,
    unknown_results: bool,
) -> Result<Written, Refusal> {
    loop {
        let mut pass = Pass::new(plan, fallen, results);
        pass.unknown_results = unknown_results;
        let written = pass.write()?;
        if written.fallen.is_empty() {
            return Ok(written);
        }
        for (i, reason) in written.fallen {
            fallen.entry(i).or_insert(reason);
        }
    }
}
// Each declaration that holds an error of the compilation kept in Clarity, with the message as
// its reason; whether one was. An error in a `clarity` block, or outside any declaration,
// refuses the import.
fn fall(
    plan: &Plan,
    written: &Written,
    compiled: &Compiled,
    fallen: &mut BTreeMap<usize, String>,
) -> Result<bool, Refusal> {
    let mut more = false;
    for (at, message, code) in &compiled.errors {
        let Some(decl) = written.decls.iter().find(|d| d.at <= *at && *at < d.end) else {
            return Err(refusal(
                None,
                format!("lucidc refuses the Lucid written: {message}"),
            ));
        };
        if decl.clarity {
            let first = decl.forms[0];
            return Err(refusal(
                Some(plan.lines.line(plan.forms[first].at)),
                format!("lucidc refuses this Clarity: {message}"),
            ));
        }
        // A type error that Clarity 7 makes too, which a refusal of the lowering in the same
        // declaration hides.
        let typed = (compiled.type_errors.iter())
            .find(|(at, _, code)| decl.at <= *at && *at < decl.end && clarity7_refuses(*code));
        let (coded, message) = match typed {
            Some((_, m, _)) if !clarity7_refuses(*code) => (true, m),
            _ => (clarity7_refuses(*code), message),
        };
        // `init`: the code at deployment stays in blocks, all of it (step 18d).
        let reason = if coded {
            format!("{AS_CLARITY_7}{message}")
        } else if plan.deployment.first() == decl.forms.first() {
            format!("{IN_INIT}{message}")
        } else {
            format!("lucidc: {message}")
        };
        for &i in &decl.forms {
            match fallen.entry(i) {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(reason.clone());
                    more = true;
                }
                // An error that Clarity 7 makes too, found after another: kept in a block, the
                // definition would not deploy either.
                std::collections::btree_map::Entry::Occupied(mut e)
                    if coded && !e.get().starts_with(AS_CLARITY_7) =>
                {
                    e.insert(reason.clone());
                }
                _ => {}
            }
        }
    }
    Ok(more)
}
// D3 of v0.19: a function that leaves out what never runs, the exit of `(asserts! (var-set …) e)`
// or the branch `b` of `(if (var-set …) a b)`, must publish the type that it publishes with it:
// the type that the same contract gives, written with them under a test always `true`
// (`require(true, e)`, `if true { a } else { b }`). Otherwise it stays in Clarity. Whether one
// does.
fn never_runs(
    plan: &Plan,
    written: &Written,
    compiled: &Compiled,
    results: &HashMap<String, String>,
    fallen: &mut BTreeMap<usize, String>,
) -> Result<bool, Refusal> {
    if written.left_out.is_empty() {
        return Ok(false);
    }
    let mut pass = Pass::new(plan, fallen, results);
    pass.unreached = true;
    let whole = pass.write()?;
    let typed = compile(plan, &whole.text)?;
    let published = |c: &Compiled, name: &str| {
        (c.published["functions"].as_array().into_iter().flatten())
            .find(|f| f["name"] == name)
            .map(|f| f["outputs"]["type"].clone())
    };
    let mut more = false;
    for &i in &written.left_out {
        let name = plan.defs[i].as_ref().map_or("", |d| d.clarity.as_str());
        let decl = whole.decls.iter().find(|d| d.forms.contains(&i));
        let refused = decl.is_none_or(|d| {
            d.clarity || (typed.errors.iter()).any(|(at, ..)| d.at <= *at && *at < d.end)
        });
        let kept = published(compiled, name);
        if refused || kept.is_none() || kept != published(&typed, name) {
            fallen.insert(i, NEVER_RUNS.to_owned());
            more = true;
        }
    }
    Ok(more)
}
fn refused(compiled: &Compiled) -> Refusal {
    let message = compiled.errors.first().map_or("", |(_, m, _)| m.as_str());
    refusal(None, format!("lucidc refuses the Lucid written: {message}"))
}
// The line of the byte `at`, from 1.
fn line(src: &str, at: At) -> usize {
    src[..at.min(src.len())].matches('\n').count() + 1
}
// The line breaks of a text, for the line of a byte read many times (step 17h): counting the
// breaks before it each time made the import quadratic in the length of the source.
struct Lines(Vec<At>);
impl Lines {
    fn new(src: &str) -> Self {
        Lines(src.match_indices('\n').map(|(at, _)| at).collect())
    }
    // The line of the byte `at`, from 1, as `line` counts it.
    fn line(&self, at: At) -> usize {
        self.0.partition_point(|&b| b < at) + 1
    }
}

// ---- The forms read ----

fn is_atom(s: &Sexp) -> bool {
    s.items.is_empty() && !s.text.starts_with(['(', '{'])
}
fn is_list(s: &Sexp) -> bool {
    s.text.starts_with('(')
}
fn is_tuple(s: &Sexp) -> bool {
    s.text.starts_with('{')
}
// The name a list applies, when it starts with one.
fn head(s: &Sexp) -> &str {
    match s.items.first() {
        Some(first) if is_list(s) && is_atom(first) => &first.text,
        _ => "",
    }
}
fn args(s: &Sexp) -> &[Sexp] {
    s.items.get(1..).unwrap_or(&[])
}
fn end(s: &Sexp) -> At {
    s.at + s.text.len()
}
fn atom_is(s: &Sexp, text: &str) -> bool {
    is_atom(s) && s.text == text
}
// The function, constant, variable… a top-level form defines, and its name.
fn defined(form: &Sexp) -> Option<(&str, &str)> {
    let h = head(form);
    if !h.starts_with("define-") {
        return None;
    }
    let target = form.items.get(1)?;
    let name = if is_list(target) {
        target.items.first().filter(|n| is_atom(n))?
    } else {
        target
    };
    is_atom(name).then_some((h, name.text.as_str()))
}
// Every node of a form, the form included.
fn walk<'s>(s: &'s Sexp, f: &mut dyn FnMut(&'s Sexp)) {
    f(s);
    for x in &s.items {
        walk(x, f);
    }
}

// The primitives of `primitives.json`: every name of a function or a keyword, of every
// version, which no definition and no binding can take (SPEC, Collisions).
fn primitives() -> &'static BTreeMap<String, (u8, Option<u8>)> {
    static ALL: OnceLock<BTreeMap<String, (u8, Option<u8>)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let registry: Value =
            serde_json::from_str(include_str!("primitives.json")).expect("bundled registry");
        registry["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .filter(|e| matches!(e["kind"].as_str(), Some("function" | "keyword")))
            .map(|e| {
                let n = |k: &str| e[k].as_u64().map(|v| v as u8);
                (
                    e["clarity_name"].as_str().unwrap_or_default().to_owned(),
                    (n("introduced_in").unwrap_or(1), n("removed_in")),
                )
            })
            .collect()
    })
}
fn primitive(name: &str) -> bool {
    primitives().contains_key(name)
}
// Whether the primitive `name` is a function, not a keyword.
fn native_function(name: &str) -> bool {
    static FUNCTIONS: OnceLock<HashSet<String>> = OnceLock::new();
    FUNCTIONS
        .get_or_init(|| {
            let registry: Value =
                serde_json::from_str(include_str!("primitives.json")).expect("bundled registry");
            (registry["entries"].as_array().expect("entries").iter())
                .filter(|e| e["kind"] == "function")
                .filter_map(|e| e["clarity_name"].as_str().map(str::to_owned))
                .collect()
        })
        .contains(name)
}
// Whether Clarity `version` reserves `name`: a primitive it has.
fn reserved_in(name: &str, version: u8) -> bool {
    primitives()
        .get(name)
        .is_some_and(|(since, removed)| *since <= version && removed.is_none_or(|r| version < r))
}
// The primitives that return a response.
const RESPONSES: &[&str] = &[
    "ok",
    "err",
    "stx-transfer?",
    "stx-transfer-memo?",
    "stx-burn?",
    "ft-mint?",
    "ft-transfer?",
    "ft-burn?",
    "nft-mint?",
    "nft-transfer?",
    "nft-burn?",
    "secp256k1-recover?",
    "secp256k1-decompress?",
    "principal-construct?",
    "principal-of?",
    "principal-destruct?",
    "to-ascii?",
    "contract-hash?",
    "get-bitcoin-tx-output?",
    "as-contract?",
    "restrict-assets?",
];

// ---- Names, types and what the contract defines ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum DefKind {
    Const,
    Var,
    Map,
    Ft,
    Nft,
    Function(&'static str),
    Trait,
}
struct Def {
    kind: DefKind,
    // The Clarity name of the source.
    clarity: String,
    // The Clarity name of the contract written: the constants take the spelling of Lucid.
    published: String,
    // Its Lucid spelling, and `@name("…")` when the spelling does not give `published`.
    lucid: String,
    at_name: bool,
}
// What a contract named by the source offers: its functions (whether each returns a response,
// when known) and its traits (whether each method does).
#[derive(Default)]
struct Offered {
    functions: HashMap<String, Option<bool>>,
    traits: HashMap<String, HashMap<String, bool>>,
    // The functions whose response is never an error, its error type `none` in the interface.
    never_err: HashSet<String>,
}
struct Plan<'a> {
    input: &'a Input<'a>,
    src: &'a str,
    version: u8,
    forms: Vec<Sexp>,
    comments: Vec<(At, At)>,
    label: String,
    // The definition of each top-level form, when it is one.
    defs: Vec<Option<Def>>,
    // The definitions by their Clarity name in the source.
    globals: HashMap<String, usize>,
    // The Clarity names a binding cannot take: the definitions, the primitives, and the
    // Clarity names that the Lucid spellings of the definitions give.
    taken: HashSet<String>,
    // `use-trait` aliases: their Lucid alias (PascalCase), and the trait they import.
    aliases: HashMap<String, (String, String, String)>,
    // The imports written, by contract, and the traits that the header implements.
    imports: Vec<(String, Vec<(String, String)>)>,
    implements: Vec<String>,
    // Whether each method of a trait returns a response, by the alias or the name the source
    // gives the trait.
    traits: HashMap<String, HashMap<String, bool>>,
    // The contracts named, by the name the source gives them.
    offered: HashMap<String, Offered>,
    // The type of the result of each function, as the interface gives it.
    interface: HashMap<String, Ty>,
    // The constants renamed, and those kept under their name through `@name`.
    constants: Vec<Constant>,
    // The line breaks of the source.
    lines: Lines,
    // The top-level expressions, the code run at deployment, in the order of the source.
    deployment: Vec<usize>,
    // Why that code stays in `clarity` blocks rather than in `init` (step 18d), when it does.
    kept: Option<String>,
    // A contract imported from its id into a new project (step 22d): the address of its
    // deployer, and where the source holds the principals of that address that the original
    // writes, each noted.
    addressed: Option<(String, BTreeSet<At>)>,
}

impl<'a> Plan<'a> {
    fn new(
        input: &'a Input<'a>,
        forms: Vec<Sexp>,
        comments: Vec<(At, At)>,
    ) -> Result<Self, Refusal> {
        let src = input.source;
        let mut plan = Plan {
            input,
            src,
            version: input.version,
            forms,
            comments,
            // The name of the contract, of its id when it keeps it (step 17j).
            label: label_of(input.name.rsplit('.').next().unwrap_or(input.name)),
            defs: vec![],
            globals: HashMap::new(),
            taken: HashSet::new(),
            aliases: HashMap::new(),
            imports: vec![],
            implements: vec![],
            traits: HashMap::new(),
            offered: HashMap::new(),
            interface: HashMap::new(),
            constants: vec![],
            lines: Lines::new(src),
            deployment: vec![],
            kept: None,
            addressed: None,
        };
        plan.refusals()?;
        plan.name_definitions()?;
        plan.read_traits();
        plan.read_interface()?;
        plan.deployment = (plan.forms.iter().enumerate())
            .filter(|(_, f)| defined(f).is_none() && !matches!(head(f), "use-trait" | "impl-trait"))
            .map(|(i, _)| i)
            .collect();
        plan.kept = plan.observed();
        Ok(plan)
    }

    // Whether the code run at deployment can move to `init` (step 18d), which runs after every
    // declaration (D2 of v0.18): Clarity runs each top-level expression in the order of the
    // source, after the definitions it names, so that a definition written after the first one
    // may be computed after it. Computed first, its value must not depend on that code, nor show
    // when it runs: a constant, a variable or a supply written after it that reads the state,
    // writes it, prints or calls keeps all of that code in blocks, at its place; its reason,
    // when one does.
    fn observed(&self) -> Option<String> {
        let first = *self.deployment.first()?;
        for form in &self.forms[first + 1..] {
            let value = match (defined(form), form.items.as_slice()) {
                (Some(("define-constant", _)), [_, _, v])
                | (Some(("define-data-var", _)), [_, _, _, v])
                | (Some(("define-fungible-token", _)), [_, _, v]) => v,
                _ => continue,
            };
            let mut found: Option<String> = None;
            walk(value, &mut |s| {
                if found.is_none() {
                    found = self.effect(s);
                }
            });
            if let (Some(what), Some((_, name))) = (found, defined(form)) {
                return Some(format!(
                    "code run at deployment: the value of `{name}`, declared after it, {what}; \
                     `init` runs after every declaration"
                ));
            }
        }
        None
    }
    // What a node of a value does that the code at deployment can change or see: it reads the
    // state, writes it, prints, or calls a function, which may do any of these.
    fn effect(&self, s: &Sexp) -> Option<String> {
        const STATE: &[&str] = &[
            "var-get",
            "map-get?",
            "stx-get-balance",
            "stx-account",
            "ft-get-balance",
            "ft-get-supply",
            "nft-get-owner?",
        ];
        const WRITES: &[&str] = &[
            "var-set",
            "map-set",
            "map-insert",
            "map-delete",
            "stx-transfer?",
            "stx-transfer-memo?",
            "stx-burn?",
            "ft-mint?",
            "ft-transfer?",
            "ft-burn?",
            "nft-mint?",
            "nft-transfer?",
            "nft-burn?",
        ];
        let function = |n: &str| {
            self.def(n)
                .is_some_and(|d| matches!(d.kind, DefKind::Function(_)))
        };
        if is_atom(s) {
            return (s.text == "stx-liquid-supply")
                .then(|| "reads the state (`stx-liquid-supply`)".into());
        }
        let h = head(s);
        // A function of the contract given to `map`, `filter` or `fold`.
        let callback = matches!(h, "map" | "filter" | "fold")
            .then(|| s.items.get(1).filter(|f| is_atom(f) && function(&f.text)))
            .flatten();
        if let Some(f) = callback {
            Some(format!("calls `{}`", f.text))
        } else if STATE.contains(&h) {
            Some(format!("reads the state (`{h}`)"))
        } else if WRITES.contains(&h) {
            Some(format!("writes the state (`{h}`)"))
        } else if h == "print" {
            Some("prints".into())
        } else if h == "contract-call?" {
            Some("calls another contract".into())
        } else if function(h) {
            Some(format!("calls `{h}`"))
        } else {
            None
        }
    }

    // What has no exact form in Clarity 7 refuses the import.
    fn refusals(&mut self) -> Result<(), Refusal> {
        let lines = &self.lines;
        let version = self.version;
        let mut found: Option<Refusal> = None;
        for form in &self.forms {
            walk(form, &mut |s| {
                if found.is_some() {
                    return;
                }
                let at = Some(lines.line(s.at));
                if let Some(reason) = is_atom(s).then(|| uint_name(&s.text)).flatten() {
                    found = Some(refusal(at, reason));
                    return;
                }
                match head(s) {
                    "at-block" => {
                        found = Some(refusal(
                            at,
                            "`at-block` reads the state of a past block: Clarity 5 removed it, \
                             and no form of Clarity 7 reads the past",
                        ))
                    }
                    "get-block-info?" if version <= 2 => {
                        found = Some(refusal(
                            at,
                            "`get-block-info?` of Clarity 1 and 2 reads its height as a tenure \
                             height since epoch 3.0, and no form of Clarity 3 and later maps a \
                             tenure height to a block",
                        ))
                    }
                    // Natives of a fixed arity whose analysis read their first arguments and
                    // ignored the others, which Clarity 7 refuses (stacks-core 4.1,
                    // `get_fixed_arguments`, `checks_exact_argument_count`).
                    h @ ("var-set" | "map-get?" | "map-delete" | "map-set" | "map-insert") => {
                        let wanted = if matches!(h, "map-set" | "map-insert") {
                            3
                        } else {
                            2
                        };
                        let given = s.items.len() - 1;
                        if given > wanted {
                            found = Some(refusal(
                                at,
                                format!(
                                    "Clarity 7 refuses this Clarity, which Clarity {version} \
                                     admitted: `{h}` takes {wanted} arguments, found {given}"
                                ),
                            ))
                        }
                    }
                    "with-stacking" => {
                        found = Some(refusal(
                            at,
                            "the allowance `with-stacking` was removed in Clarity 6; Clarity 7 \
                             has `with-staking`, which the import does not take for the same \
                             allowance",
                        ))
                    }
                    _ => {}
                }
            });
        }
        if let Some(r) = found {
            return Err(r);
        }
        // Names that Clarity 7 refuses.
        let mut definitions = HashSet::new();
        for form in &self.forms {
            if let Some((_, name)) = defined(form) {
                definitions.insert(name.to_owned());
            }
        }
        for form in &self.forms {
            let Some((h, name)) = defined(form) else {
                continue;
            };
            let at = Some(self.lines.line(form.at));
            if primitive(name) && !self.unlocked(h, name) {
                return Err(refusal(
                    at,
                    format!(
                        "`{name}` is the name of a Clarity primitive, which Clarity 7 refuses to \
                         a definition: the contract cannot be deployed in Clarity 7 under the \
                         names it publishes"
                    ),
                ));
            }
            if matches!(h, "define-public" | "define-read-only" | "define-private") {
                for p in form.items[1].items.iter().skip(1) {
                    let Some(n) = p.items.first().filter(|n| is_atom(n)) else {
                        continue;
                    };
                    if definitions.contains(&n.text) || primitive(&n.text) {
                        let what = if primitive(&n.text) {
                            "a Clarity primitive"
                        } else {
                            "a definition of the contract"
                        };
                        return Err(refusal(
                            at,
                            format!(
                                "the parameter `{}` of `{name}` has the name of {what}, which \
                                 Clarity 7 refuses: no exact form keeps the interface",
                                n.text
                            ),
                        ));
                    }
                }
            }
            // A binding named like a definition: Clarity 7 refuses it, and the VM of the
            // versions that deployed it aborts when it runs.
            let mut shadow = None;
            walk(form, &mut |s| {
                if shadow.is_some() {
                    return;
                }
                for b in bindings(s) {
                    if definitions.contains(&b.text) {
                        shadow = Some(b.text.clone());
                    }
                }
            });
            if let Some(b) = shadow {
                return Err(refusal(
                    at,
                    format!(
                        "the binding `{b}` in `{name}` has the name of a definition of the \
                         contract: Clarity 7 refuses it, and the VM aborts the call where it \
                         runs"
                    ),
                ));
            }
        }
        // A function that takes a primitive's name to implement a trait (`unlocked`), applied
        // by that name: Clarity 7 applies the primitive there, a native function.
        for form in &self.forms {
            let Some((h, name)) = defined(form) else {
                continue;
            };
            if !primitive(name) || !self.unlocked(h, name) || !native_function(name) {
                continue;
            }
            let mut applied = None;
            for other in &self.forms {
                // A definition's signature is not an application.
                let body = match defined(other) {
                    Some(_) => &other.items[2.min(other.items.len())..],
                    None => std::slice::from_ref(other),
                };
                for s in body {
                    walk(s, &mut |s| {
                        let callback = matches!(head(s), "map" | "filter" | "fold")
                            && s.items.get(1).is_some_and(|f| atom_is(f, name));
                        if applied.is_none() && (head(s) == name || callback) {
                            applied = Some(s.at);
                        }
                    });
                }
            }
            if let Some(at) = applied {
                return Err(refusal(
                    Some(self.lines.line(at)),
                    format!(
                        "`({name} …)` applies the function `{name}` in Clarity {version}, and the \
                         primitive `{name}` in Clarity 7: no form of Clarity 7 calls the \
                         function from the contract"
                    ),
                ));
            }
        }
        // A method of a trait defined by the contract named like a primitive of Clarity 7,
        // `slice?` in a trait of Clarity 1: Clarity 7 refuses to define it (step 17h).
        for form in &self.forms {
            let Some(("define-trait", name)) = defined(form) else {
                continue;
            };
            let methods = form.items.get(2).map_or(&[][..], |m| &m.items[..]);
            let reserved = methods
                .iter()
                .filter_map(|m| m.items.first())
                .find(|n| is_atom(n) && reserved_in(&n.text, 7));
            if let Some(n) = reserved {
                return Err(refusal(
                    Some(self.lines.line(form.at)),
                    format!(
                        "the method `{}` of the trait `{name}` has the name of a primitive of \
                         Clarity 7, which refuses to define the trait",
                        n.text
                    ),
                ));
            }
        }
        // A binding named like a primitive of the version of the source, `len` or `err`: its VM
        // refuses the name where the binding runs, and aborts the call (step 17h); renamed, the
        // binding would run.
        for form in &self.forms {
            let mut reserved = None;
            walk(form, &mut |s| {
                for b in bindings(s) {
                    if reserved.is_none() && reserved_in(&b.text, version) {
                        reserved = Some(b.text.clone());
                    }
                }
            });
            if let Some(b) = reserved {
                let what = match defined(form) {
                    Some((_, name)) => format!("in `{name}`"),
                    None => "in code run at deployment".to_owned(),
                };
                return Err(refusal(
                    Some(self.lines.line(form.at)),
                    format!(
                        "the binding `{b}` {what} has the name of a primitive of Clarity \
                         {version}: the VM of Clarity {version} aborts the call where the \
                         binding runs, and no form of Clarity 7 keeps that"
                    ),
                ));
            }
        }
        Ok(())
    }

    // Whether the definition `h` of `name`, a name that Clarity 7 reserves, takes it to implement
    // the method of that name of a trait defined in a version that left it free, which the
    // contract implements: Clarity 7 accepts a public or read-only function so named (stacks-core
    // 4.1, `TraitChecker::run`). The version of the trait's contract is that of its `.json`.
    fn unlocked(&self, h: &str, name: &str) -> bool {
        if !matches!(h, "define-public" | "define-read-only") || !reserved_in(name, 7) {
            return false;
        }
        self.forms.iter().any(|form| {
            let path = match form.items.as_slice() {
                [k, path] if atom_is(k, "impl-trait") => path,
                _ => return false,
            };
            let Some((contract, t)) = trait_path(&path.text) else {
                return false;
            };
            let key = contract.trim_start_matches(['\'', '.']);
            let Some(d) = self.input.dependencies.iter().find(|d| d.name == key) else {
                return false;
            };
            let version = d.interface.as_ref().and_then(names::clarity_version);
            let methods = Lexer::clarity_source(&d.source).ok().and_then(|read| {
                read.forms
                    .iter()
                    .filter(|f| defined(f) == Some(("define-trait", t.as_str())))
                    .find_map(trait_methods)
            });
            version.is_some_and(|v| v < 7 && !reserved_in(name, v))
                && methods.is_some_and(|(_, m)| m.contains_key(name))
        })
    }

    // The names of the definitions, in Lucid and in the Clarity written.
    fn name_definitions(&mut self) -> Result<(), Refusal> {
        let keep = self.input.keep_names;
        // The Clarity names of the source, which a spelling of Lucid must not take.
        let mut clarity: HashSet<String> = HashSet::new();
        for form in &self.forms {
            if let Some((_, n)) = defined(form) {
                clarity.insert(n.to_owned());
            }
        }
        let mut lucid_taken: HashSet<String> = HashSet::new();
        let mut defs = vec![];
        // The constants first: their new Clarity names join the names taken. A constant whose
        // spelling is taken, by another constant or by a definition of that Clarity name, keeps
        // its name through `@name`, under a spelling of its own (step 17h).
        let mut constant_names: HashMap<usize, (String, String, bool)> = HashMap::new();
        for (i, form) in self.forms.iter().enumerate() {
            let Some(("define-constant", name)) = defined(form) else {
                continue;
            };
            let base = constant_of(name);
            let taken = |s: &str| lucid_taken.contains(s) || (s != name && clarity.contains(s));
            let mut spelling = base.clone();
            let mut n = 2;
            while taken(&spelling) {
                spelling = format!("{base}_{n}");
                n += 1;
            }
            lucid_taken.insert(spelling.clone());
            let collides = spelling != base;
            let (published, at_name) = if keep || collides || spelling == name {
                (name.to_owned(), spelling != name)
            } else {
                (spelling.clone(), false)
            };
            if published != name {
                self.constants.push(Constant {
                    clarity: name.to_owned(),
                    lucid: spelling.clone(),
                    published: published.clone(),
                    taken: None,
                });
            } else if collides && !keep {
                self.constants.push(Constant {
                    clarity: name.to_owned(),
                    lucid: spelling.clone(),
                    published: published.clone(),
                    taken: Some(base.clone()),
                });
            }
            constant_names.insert(i, (spelling, published, at_name));
        }
        let mut published_all: HashSet<String> = clarity.clone();
        for (_, p, _) in constant_names.values() {
            published_all.insert(p.clone());
        }
        for (i, form) in self.forms.iter().enumerate() {
            let Some((h, name)) = defined(form) else {
                defs.push(None);
                continue;
            };
            let kind = match h {
                "define-constant" => DefKind::Const,
                "define-data-var" => DefKind::Var,
                "define-map" => DefKind::Map,
                "define-fungible-token" => DefKind::Ft,
                "define-non-fungible-token" => DefKind::Nft,
                "define-public" => DefKind::Function("public"),
                "define-read-only" => DefKind::Function("readonly"),
                "define-private" => DefKind::Function("private"),
                "define-trait" => DefKind::Trait,
                _ => {
                    defs.push(None);
                    continue;
                }
            };
            if self.globals.insert(name.to_owned(), i).is_some() {
                return Err(refusal(
                    Some(self.lines.line(form.at)),
                    format!("`{name}` is defined twice"),
                ));
            }
            let def = if kind == DefKind::Const {
                let (lucid, published, at_name) = constant_names[&i].clone();
                Def {
                    kind,
                    clarity: name.to_owned(),
                    published,
                    lucid,
                    at_name,
                }
            } else {
                // A name in capitals is a constant's spelling: a variable, a token, a function
                // in capitals keeps its name through `@name` (step 17h).
                let plain = names::spelled(name).filter(|s| {
                    !s.starts_with('_') && !names::is_constant(s) && !lucid_taken.contains(s)
                });
                let (lucid, at_name) = match plain {
                    Some(s) => (s, false),
                    None => {
                        let base = names::snake_case(name).trim_start_matches('_').to_owned();
                        let base = if base.is_empty() {
                            "name".to_owned()
                        } else {
                            base
                        };
                        let fresh = fresh_spelling(&base, &|s: &str| {
                            lucid_taken.contains(s)
                                || published_all.contains(&names::kebab(s))
                                || primitive(&names::kebab(s))
                        });
                        (fresh, true)
                    }
                };
                lucid_taken.insert(lucid.clone());
                published_all.insert(names::kebab(&lucid));
                Def {
                    kind,
                    clarity: name.to_owned(),
                    published: name.to_owned(),
                    lucid,
                    at_name,
                }
            };
            defs.push(Some(def));
        }
        self.defs = defs;
        self.taken = published_all;
        for l in &lucid_taken {
            self.taken.insert(names::kebab(l));
        }
        self.taken.extend(primitives().keys().cloned());
        // The trait aliases, in PascalCase, a trait imported twice under one alias.
        let mut types_taken: HashSet<String> = HashSet::from([self.label.clone()]);
        let mut by_trait: HashMap<(String, String), String> = HashMap::new();
        for form in &self.forms {
            if head(form) != "use-trait" {
                continue;
            }
            let [_, alias, path] = form.items.as_slice() else {
                return Err(refusal(
                    Some(self.lines.line(form.at)),
                    "`use-trait` takes an alias and a trait",
                ));
            };
            let Some((contract, t)) = trait_path(&path.text) else {
                return Err(refusal(
                    Some(self.lines.line(form.at)),
                    format!("`{}` is not the path of a trait", path.text),
                ));
            };
            let key = (contract.clone(), t.clone());
            let lucid = match by_trait.get(&key) {
                Some(l) => l.clone(),
                None => {
                    let base = names::type_spelling(&alias.text);
                    let base = if names::is_type(&base) {
                        base
                    } else {
                        format!("T{base}")
                    };
                    let mut l = base.clone();
                    let mut n = 2;
                    while types_taken.contains(&l) || self.taken.contains(&l) {
                        l = format!("{base}{n}");
                        n += 1;
                    }
                    types_taken.insert(l.clone());
                    by_trait.insert(key, l.clone());
                    match self.imports.iter_mut().find(|(c, _)| *c == contract) {
                        Some((_, items)) => items.push((t.clone(), l.clone())),
                        None => self
                            .imports
                            .push((contract.clone(), vec![(t.clone(), l.clone())])),
                    }
                    l
                }
            };
            self.aliases
                .insert(alias.text.clone(), (lucid, contract, t));
        }
        for form in &self.forms {
            if head(form) != "impl-trait" {
                continue;
            }
            let Some((contract, t)) = form.items.get(1).and_then(|p| trait_path(&p.text)) else {
                return Err(refusal(
                    Some(self.lines.line(form.at)),
                    "`impl-trait` takes the path of a trait",
                ));
            };
            let alias = self
                .aliases
                .values()
                .find(|(_, c, tr)| *c == contract && *tr == t)
                .map(|(l, ..)| l.clone());
            let written =
                alias.unwrap_or_else(|| format!("{}::{}", contract_path(&contract), path_name(&t)));
            if !self.implements.contains(&written) {
                self.implements.push(written);
            }
        }
        Ok(())
    }

    // The traits the contract names, and what the contracts it names offer.
    fn read_traits(&mut self) {
        for form in &self.forms {
            if head(form) == "define-trait" {
                if let Some((name, methods)) = trait_methods(form) {
                    self.traits.insert(name, methods);
                }
            }
        }
        let mut offered: HashMap<String, Offered> = HashMap::new();
        let shipped = names::SHIPPED
            .iter()
            .map(|(id, source, _)| (id.to_string(), source.to_string(), None));
        let given = self
            .input
            .dependencies
            .iter()
            .map(|d| (d.name.clone(), d.source.clone(), d.interface.clone()));
        for (name, source, interface) in shipped.chain(given) {
            let mut o = Offered::default();
            if let Ok(read) = Lexer::clarity_source(&source) {
                for form in &read.forms {
                    match defined(form) {
                        Some(("define-public", n)) => {
                            o.functions.insert(n.to_owned(), Some(true));
                        }
                        Some(("define-read-only", n)) => {
                            o.functions.insert(n.to_owned(), None);
                        }
                        Some(("define-trait", _)) => {
                            if let Some((t, methods)) = trait_methods(form) {
                                o.traits.insert(t, methods);
                            }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(functions) = interface.as_ref().and_then(|i| i["functions"].as_array()) {
                for f in functions {
                    if let Some(n) = f["name"].as_str() {
                        let response = f["outputs"]["type"].get("response");
                        o.functions.insert(n.to_owned(), Some(response.is_some()));
                        if response.is_some_and(|r| r["error"] == "none") {
                            o.never_err.insert(n.to_owned());
                        }
                    }
                }
            }
            offered.insert(name, o);
        }
        for (alias, (_, contract, t)) in &self.aliases {
            let key = contract.trim_start_matches(['\'', '.']).to_owned();
            if let Some(methods) = offered.get(&key).and_then(|o| o.traits.get(t)) {
                self.traits.insert(alias.clone(), methods.clone());
            }
        }
        self.offered = offered;
    }

    // The result of each function, from the interface.
    fn read_interface(&mut self) -> Result<(), Refusal> {
        let Some(interface) = self.input.interface else {
            return Ok(());
        };
        let Some(functions) = interface["functions"].as_array() else {
            return Err(refusal(None, "the interface given has no `functions`"));
        };
        for f in functions {
            let (Some(name), Some(output)) = (f["name"].as_str(), f["outputs"].get("type")) else {
                continue;
            };
            let ty = types::from_interface(output)
                .map_err(|e| refusal(None, format!("the interface of `{name}`: {e}")))?;
            self.interface.insert(name.to_owned(), ty);
        }
        Ok(())
    }

    // The return types that the interface gives, written in Lucid; those it does not give (no
    // interface, or a trait reference, which it does not name) are inferred (D5).
    fn declared_results(&self) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for d in self.defs.iter().flatten() {
            if !matches!(d.kind, DefKind::Function(_)) {
                continue;
            }
            if let Some(ty) = self.interface.get(&d.clarity) {
                if let Some(text) = lucid_type(ty) {
                    out.insert(d.clarity.clone(), text);
                }
            }
        }
        out
    }
    fn inferred_wanted(&self) -> bool {
        self.defs
            .iter()
            .flatten()
            .filter(|d| matches!(d.kind, DefKind::Function(_)))
            .any(|d| {
                self.interface
                    .get(&d.clarity)
                    .is_none_or(|ty| lucid_type(ty).is_none())
            })
    }
    // The results inferred by the type checker, where the interface gives none: a trait
    // reference in it is the one inferred. A function whose result is not inferred is kept in
    // Clarity, with the type error found in it, if any.
    fn infer_results(
        &self,
        results: &mut HashMap<String, String>,
        compiled: &Compiled,
        written: &Written,
        fallen: &mut BTreeMap<usize, String>,
    ) {
        for (i, d) in self.defs.iter().enumerate() {
            let Some(d) = d else { continue };
            if !matches!(d.kind, DefKind::Function(_))
                || results.contains_key(&d.clarity)
                || fallen.contains_key(&i)
            {
                continue;
            }
            let found = compiled.values.get(&d.clarity);
            let ty = match (self.interface.get(&d.clarity), found) {
                (Some(declared), Some(found)) => with_traits(declared, found),
                (None, Some(found)) => Some(found.clone()),
                _ => None,
            };
            if let Some(text) = ty.as_ref().and_then(lucid_type) {
                results.insert(d.clarity.clone(), text);
                continue;
            }
            let decl = written.decls.iter().find(|x| x.forms.contains(&i));
            // An error that Clarity 7 makes too, before the others: kept in a block, the
            // definition would not deploy.
            let error = decl.and_then(|x| {
                let mut within = (compiled.type_errors.iter())
                    .filter(|(at, ..)| x.at <= *at && *at < x.end)
                    .peekable();
                let first = within.peek().copied();
                within.find(|(.., code)| clarity7_refuses(*code)).or(first)
            });
            let reason = match error {
                Some((_, m, code)) if clarity7_refuses(*code) => format!("{AS_CLARITY_7}{m}"),
                Some((_, m, _)) => format!("lucidc: {m}"),
                None if self.interface.contains_key(&d.clarity) => {
                    "return type: its result holds a trait reference that the type checker does \
                     not name"
                        .to_owned()
                }
                None => "return type: the type checker does not infer it, and no interface \
                         gives it"
                    .to_owned(),
            };
            fallen.insert(i, reason);
        }
    }

    // How Lucid refers to a definition: its spelling, or, kept in Clarity, the spelling whose
    // conversion is its name.
    fn reference(&self, clarity: &str, fallen: &BTreeMap<usize, String>) -> Option<String> {
        let i = *self.globals.get(clarity)?;
        let d = self.defs[i].as_ref()?;
        Some(if fallen.contains_key(&i) {
            names::writing(&d.published)
        } else {
            d.lucid.clone()
        })
    }
    fn def(&self, clarity: &str) -> Option<&Def> {
        self.defs[*self.globals.get(clarity)?].as_ref()
    }
}

// The bindings a form introduces: those of a `let`, the names of the branches of a `match`.
fn bindings(s: &Sexp) -> Vec<&Sexp> {
    match head(s) {
        "let" => s
            .items
            .get(1)
            .map(|b| {
                b.items
                    .iter()
                    .filter_map(|pair| pair.items.first().filter(|n| is_atom(n)))
                    .collect()
            })
            .unwrap_or_default(),
        "match" => match s.items.len() {
            5 => vec![&s.items[2]],
            6 => vec![&s.items[2], &s.items[4]],
            _ => vec![],
        },
        _ => vec![],
    }
}
// `'SP….contract.trait` or `.contract.trait`: the contract (as the source writes it) and the trait.
fn trait_path(text: &str) -> Option<(String, String)> {
    let (contract, t) = text.rsplit_once('.')?;
    if contract.is_empty() || t.is_empty() || !(text.starts_with('\'') || text.starts_with('.')) {
        return None;
    }
    if contract.starts_with('\'') && !contract.contains('.') {
        return None;
    }
    Some((contract.to_owned(), t.to_owned()))
}
// A contract or trait name in a path, as the contract publishes it: with its hyphens, which a
// path reads as written (`.import-trait`, `.BNS-V2`); without one, its spelling, capitals
// included (`.zvstBTC`, step 17h); otherwise between backticks (`.my_token`, whose `_` the
// spelling would read as a `-`).
fn path_name(n: &str) -> String {
    let b = n.as_bytes();
    let segment = b.first().is_some_and(u8::is_ascii_alphabetic)
        && !n.ends_with('-')
        && !n.contains("--")
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'));
    if segment && n.contains('-') {
        return n.to_owned();
    }
    designated_name(n)
}
// A name of another contract (a contract, a trait, a function called) as Lucid writes it: as
// published, capitals included, each `-` written `_` (names.rs, `designated`), or between
// backticks; a spelling with a leading `_` too, which marks a binding ignored.
fn designated_name(n: &str) -> String {
    match names::designated(n) {
        Some(s) if !s.starts_with('_') => s,
        _ => format!("`{n}`"),
    }
}
// A contract principal as Lucid writes it: `.name`, `'ADDRESS.name`.
fn contract_path(text: &str) -> String {
    if let Some(n) = text.strip_prefix('.') {
        return format!(".{}", path_name(n));
    }
    match text.split_once('.') {
        Some((a, n)) => format!("{a}.{}", path_name(n)),
        None => text.to_owned(),
    }
}
// The methods of a `define-trait`, and whether each returns a response.
fn trait_methods(form: &Sexp) -> Option<(String, HashMap<String, bool>)> {
    let name = form.items.get(1).filter(|n| is_atom(n))?;
    let mut methods = HashMap::new();
    for m in &form.items.get(2)?.items {
        let (Some(n), Some(result)) = (m.items.first(), m.items.get(2)) else {
            continue;
        };
        methods.insert(n.text.clone(), head(result) == "response");
    }
    Some((name.text.clone(), methods))
}
// Why the method `k` of a trait is left out: the trait declares its name again further on, which
// Clarity 1 admits, keeping the last declaration (`TypeSignature::parse_trait_type_repr` of
// stacks-core), where Clarity 2 and later refuse it. The trait written with that last declaration
// alone is the same. `None` in another version, whose analysis refuses the source.
fn declared_again(version: u8, methods: &[Sexp], k: usize) -> Option<String> {
    let name = methods[k].items.first().filter(|n| is_atom(n))?;
    let again = methods[k + 1..]
        .iter()
        .any(|m| m.items.first().is_some_and(|n| atom_is(n, &name.text)));
    (version == 1 && again).then(|| {
        format!(
            "`{}`, declared again, written once: Clarity 1 keeps its last declaration, and \
             Clarity 7 refuses a second",
            name.text
        )
    })
}
// The label of the contract, in PascalCase with one capital per word.
fn label_of(name: &str) -> String {
    let spelled = names::type_spelling(name);
    let mut out = String::new();
    let mut previous_capital = false;
    for c in spelled.chars() {
        let capital = c.is_ascii_uppercase();
        if capital && previous_capital {
            out.push(c.to_ascii_lowercase());
            previous_capital = false;
        } else {
            out.push(c);
            previous_capital = capital;
        }
    }
    if !out.starts_with(|c: char| c.is_ascii_uppercase()) {
        out = format!("C{out}");
        if out.chars().nth(1).is_some_and(|c| c.is_ascii_uppercase()) {
            out = format!("C{}", out[1..].to_ascii_lowercase());
        }
    }
    out
}
// The spelling of Lucid of a constant (steps 17h, 19a): its name when it is one; otherwise its
// name uppercased whole, each `-` written `_` (`err-owner-only` gives `ERR_OWNER_ONLY`, `sBTC`
// gives `SBTC`, `T_atALEX` gives `T_ATALEX`), so that it differs from the original by case and
// `-` only, its words being no business of the import; a name that this does not make a
// constant (`err--x`) converted word by word, `C_` before one that does not start with a letter.
pub(crate) fn constant_of(name: &str) -> String {
    if names::is_constant(name) {
        return name.to_owned();
    }
    let whole = name.to_ascii_uppercase().replace('-', "_");
    if names::is_constant(&whole) {
        return whole;
    }
    let s = names::constant_spelling(name);
    if names::is_constant(&s) {
        s
    } else {
        format!("C_{s}")
    }
}
// Whether the constant `clarity`, published as `published`, is renamed beyond the rule of Naming
// (step 17l): more than each `-` written `_` of a name in lowercase or in capitals, `sBTC` published
// `SBTC` or `T_atALEX` published `T_ATALEX`, which a comment at its declaration then says;
// `err-too-big` published `ERR_TOO_BIG` follows the rule, and has none.
fn renamed(clarity: &str, published: &str) -> bool {
    let kebab = published.replace('_', "-");
    clarity != published && clarity != kebab && clarity != kebab.to_ascii_lowercase()
}
// The first spelling `base`, `base_2`, `base_3`… that `taken` refuses.
fn fresh_spelling(base: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let fine = |s: &str| {
        names::spelled(&names::kebab(s)).as_deref() == Some(s)
            && !names::is_constant(s)
            && !taken(s)
    };
    if fine(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base}_{n}"))
        .find(|s| fine(s))
        .expect("a fresh name")
}
// A type as Lucid writes it; `None` when a part is unknown or a trait reference unnamed. The
// type Clarity could not determine (`none` in an interface: the error side of a function that
// never fails) is written `uint`: a return type is checked, then erased, and admits it.
fn lucid_type(ty: &Ty) -> Option<String> {
    Some(match ty {
        Ty::Unknown => return None,
        Ty::No => "uint".into(),
        Ty::Int => "int".into(),
        Ty::Uint => "uint".into(),
        Ty::Bool => "bool".into(),
        Ty::Principal | Ty::Contract(_) => "principal".into(),
        Ty::Trait(alias) if &**alias == "_" => return None,
        // An alias of an imported trait, or the Clarity name of a trait of the contract, which
        // Lucid spells (step 17h).
        Ty::Trait(alias) if names::is_type(alias) => format!("Trait<{alias}>"),
        Ty::Trait(name) => format!("Trait<{}>", names::writing(name)),
        Ty::Buff(n) => format!("Buff<{n}>"),
        Ty::Ascii(n) => format!("Ascii<{n}>"),
        Ty::Utf8(n) => format!("Utf8<{n}>"),
        Ty::List(item, n) => format!("List<{}, {n}>", lucid_type(item)?),
        Ty::Optional(inner) => format!("{}?", lucid_type(inner)?),
        Ty::Response(ok, err) => format!("Result<{}, {}>", lucid_type(ok)?, lucid_type(err)?),
        Ty::Tuple(fields) => {
            let mut parts = vec![];
            for f in fields.iter() {
                parts.push(format!(
                    "{}: {}",
                    names::writing(&f.name),
                    lucid_type(&f.ty)?
                ));
            }
            format!("{{ {} }}", parts.join(", "))
        }
        Ty::Sub(bound) => return lucid_type(bound),
    })
}
// The type of the interface, each trait reference in it replaced by the one inferred.
fn with_traits(declared: &Ty, found: &Ty) -> Option<Ty> {
    let found = match found {
        Ty::Sub(b) => b,
        other => other,
    };
    Some(match (declared, found) {
        (Ty::Trait(_), Ty::Trait(alias)) => Ty::Trait(alias.clone()),
        (Ty::Trait(_), _) => return None,
        (Ty::List(a, n), Ty::List(b, _)) => types::list(with_traits(a, b)?, *n),
        (Ty::Optional(a), Ty::Optional(b)) => types::optional(with_traits(a, b)?),
        (Ty::Response(a, e), Ty::Response(b, f)) => {
            types::response(with_traits(a, b)?, with_traits(e, f)?)
        }
        (Ty::Tuple(fs), Ty::Tuple(gs)) => {
            let mut out = vec![];
            for f in fs.iter() {
                let g = gs.iter().find(|g| g.name == f.name);
                let ty = match g {
                    Some(g) => with_traits(&f.ty, &g.ty)?,
                    None => f.ty.clone(),
                };
                out.push(types::clarity_field(&f.name, ty));
            }
            types::tuple(out)
        }
        (declared, _) => declared.clone(),
    })
}

// ---- One writing of the contract ----

// A declaration of the text written: its range, the forms it comes from, and whether it is a
// `clarity` block.
struct Decl {
    at: At,
    end: At,
    forms: Vec<usize>,
    clarity: bool,
}
struct Written {
    text: String,
    decls: Vec<Decl>,
    notes: Vec<Note>,
    // Definitions that the converter itself cannot write, with the reason.
    fallen: Vec<(usize, String)>,
    comments_kept: usize,
    // The forms run at deployment written in `init`.
    init: usize,
    // The functions that leave out what never runs (D3 of v0.19), by their form.
    left_out: BTreeSet<usize>,
}
// Where a block of Lucid stands: the body of a function (its value is the result), a value
// read, or statements whose value is dropped.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Terminal,
    Value,
    Statement,
}
// What reads the value of an `as-contract`.
enum AsContract {
    Plain,
    Try,
    Unwrap(String),
    Panic,
    Tail,
}
// Precedences of the grammar of Lucid, from the loosest.
const LOOSE: u8 = 0;
const COALESCE: u8 = 1;
const OR: u8 = 2;
const AND: u8 = 3;
const EQ: u8 = 4;
const CMP: u8 = 5;
const BOR: u8 = 6;
const BXOR: u8 = 7;
const BAND: u8 = 8;
const SHIFT: u8 = 9;
const SUM: u8 = 10;
const PROD: u8 = 11;
const POW: u8 = 12;
const UNARY: u8 = 13;
const POSTFIX: u8 = 14;
const PRIMARY: u8 = 15;
type Expr = (String, u8);
fn paren((text, p): Expr, need: u8) -> String {
    if p >= need {
        text
    } else {
        format!("({text})")
    }
}

struct Pass<'p> {
    plan: &'p Plan<'p>,
    fallen: &'p BTreeMap<usize, String>,
    results: &'p HashMap<String, String>,
    // Every return type written `LucidImportResult`, for the type checker to infer it.
    unknown_results: bool,
    notes: Vec<Note>,
    // The comments, by index: those written so far, and the first one not written.
    used: Vec<bool>,
    unused: usize,
    // The definition being written: its bindings, by Clarity name, innermost last, and their
    // Lucid spellings; whether each binding holds a response, when known.
    scope: Vec<(String, String, Option<bool>)>,
    // The function written: its Clarity name, and whether its error side is a `uint`.
    function: Option<(String, bool)>,
    // Comment lines for the next statement written (a migration to review).
    pending: Vec<String>,
    // The Clarity name of the definition being written.
    current: Option<String>,
    // The migrations of the definition being written.
    migrations: Vec<Note>,
    // The top-level expression being written in `init`.
    top: Option<usize>,
    // Whether the definition being written leaves out what never runs, and the functions that
    // do (D3 of v0.19); whether to write it instead, under a test always `true`, in a text
    // compiled only for the types it gives (`never_runs`).
    leaves_out: bool,
    left_out: BTreeSet<usize>,
    unreached: bool,
}

impl<'p> Pass<'p> {
    fn new(
        plan: &'p Plan<'p>,
        fallen: &'p BTreeMap<usize, String>,
        results: &'p HashMap<String, String>,
    ) -> Self {
        Pass {
            plan,
            fallen,
            results,
            unknown_results: false,
            notes: vec![],
            used: vec![false; plan.comments.len()],
            unused: 0,
            scope: vec![],
            function: None,
            pending: vec![],
            current: None,
            migrations: vec![],
            top: None,
            leaves_out: false,
            left_out: BTreeSet::new(),
            unreached: false,
        }
    }
    fn src(&self) -> &'p str {
        self.plan.src
    }

    fn write(mut self) -> Result<Written, Refusal> {
        let plan = self.plan;
        let forms = &plan.forms;
        // Each declaration, the forms it comes from, whether it is Clarity, and whether a blank
        // line stands before it in the source.
        let mut body: Vec<(String, Vec<usize>, bool, bool)> = vec![];
        let mut header: Vec<String> = self.file_header();
        let mut fallen_now: Vec<(usize, String)> = vec![];
        // The code run at deployment, in one `init` at the place of its first form (step 18d),
        // unless it stays in blocks at its place, all of it, with this reason: a definition
        // written after it that `init` would change (`Plan::observed`), a form that Lucid cannot
        // write, or a refusal of lucidc in `init`.
        let kept = plan
            .kept
            .clone()
            .or_else(|| (plan.deployment.iter()).find_map(|k| self.fallen.get(k).cloned()));
        let mut init: Vec<String> = vec![];
        // Where `init` stands among the declarations, and whether a blank line precedes it.
        let mut init_at: Option<(usize, bool)> = None;
        let mut init_scope = vec![];
        let mut unwritten: Option<String> = None;
        let mut i = 0;
        while i < forms.len() {
            let form = &forms[i];
            let lead = self.leading(i);
            let h = head(form);
            if h == "use-trait" || h == "impl-trait" {
                header.extend(lead);
                self.trailing_into(form, &mut header, true);
                i += 1;
                continue;
            }
            let deployed = defined(form).is_none();
            if deployed && kept.is_none() {
                init_at.get_or_insert((body.len(), self.blank_before(i)));
                // Its bindings stay in scope until the end of `init`, the declarations between
                // the forms apart.
                std::mem::swap(&mut self.scope, &mut init_scope);
                match self.deployed_form(i) {
                    Ok(lines) => {
                        init.extend(lead);
                        init.extend(lines);
                        self.notes.append(&mut self.migrations);
                    }
                    Err(why) => {
                        self.migrations.clear();
                        let line = plan.lines.line(form.at);
                        unwritten
                            .get_or_insert(format!("code run at deployment: line {line}: {why}"));
                    }
                }
                std::mem::swap(&mut self.scope, &mut init_scope);
                i += 1;
                continue;
            }
            let reason = match self.fallen.get(&i) {
                Some(r) => Some(r.clone()),
                None if deployed => {
                    let reason = kept.clone().unwrap_or_default();
                    fallen_now.push((i, reason.clone()));
                    Some(reason)
                }
                None => match self.declaration(i) {
                    Ok(text) => {
                        let mut lines = lead;
                        let mut text = text;
                        if let Some(c) = self.trailing(form) {
                            text.push(' ');
                            text.push_str(&c);
                        }
                        lines.push(text);
                        self.notes.append(&mut self.migrations);
                        if self.leaves_out {
                            self.left_out.insert(i);
                        }
                        body.push((lines.join("\n"), vec![i], false, self.blank_before(i)));
                        i += 1;
                        continue;
                    }
                    Err(reason) => {
                        self.migrations.clear();
                        fallen_now.push((i, reason.clone()));
                        Some(reason)
                    }
                },
            };
            let reason = reason.unwrap_or_default();
            // Consecutive top-level expressions with one reason share a block.
            let mut last = i;
            if deployed {
                while last + 1 < forms.len()
                    && defined(&forms[last + 1]).is_none()
                    && !matches!(head(&forms[last + 1]), "use-trait" | "impl-trait")
                    && self.fallen.get(&(last + 1)).map_or_else(
                        || kept.as_deref() == Some(reason.as_str()),
                        |r| *r == reason,
                    )
                {
                    last += 1;
                }
            }
            let block = self.block_text(i, last, &reason)?;
            let mut lines = lead;
            lines.push(block);
            body.push((
                lines.join("\n"),
                (i..=last).collect(),
                true,
                self.blank_before(i),
            ));
            i = last + 1;
        }
        let mut init_forms = 0;
        if let Some(why) = unwritten {
            for &k in &plan.deployment {
                fallen_now.push((k, why.clone()));
            }
        } else if let (None, Some((at, blank))) = (&kept, init_at) {
            init_forms = plan.deployment.len();
            let text = format!("init {{\n{}\n}}", init.join("\n"));
            body.insert(at, (text, plan.deployment.clone(), false, blank));
        }
        // The comments after the last form.
        let tail = self.claim(self.src().len());
        // The text: the imports, the contract and its declarations.
        let mut text = String::new();
        for c in &header {
            text.push_str(c);
            text.push('\n');
        }
        // A trait imported is a name designated in another contract, each `-` written `_`
        // (`flash_callback`, step 17k), as a call names a function; its contract is a path,
        // which keeps its hyphens.
        for (contract, items) in &plan.imports {
            let items: Vec<String> = items
                .iter()
                .map(|(t, alias)| {
                    let name = names::designated(t)
                        .filter(|s| !s.starts_with('_'))
                        .unwrap_or_else(|| path_name(t));
                    format!("{name} as {alias}")
                })
                .collect();
            text.push_str(&format!(
                "import {{ {} }} from {};\n",
                items.join(", "),
                contract_path(contract)
            ));
        }
        if !plan.imports.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!("contract {}", plan.label));
        if !plan.implements.is_empty() {
            text.push_str(&format!(" implements {}", plan.implements.join(", ")));
        }
        text.push_str(" {\n");
        let mut decls = vec![];
        let mut tall = false;
        for (k, (decl, forms, clarity, blank)) in body.into_iter().enumerate() {
            // A blank line where the source has one, and around a declaration of several lines.
            let lines = decl
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .count()
                > 1;
            if k > 0 && (blank || lines || tall) {
                text.push('\n');
            }
            tall = lines;
            let at = text.len();
            text.push_str(&decl);
            decls.push(Decl {
                at,
                end: text.len(),
                forms,
                clarity,
            });
            text.push('\n');
        }
        for c in tail {
            text.push_str(&c);
            text.push('\n');
        }
        text.push_str("}\n");
        let comments_kept = self.used.iter().filter(|u| **u).count();
        Ok(Written {
            text,
            decls,
            notes: self.notes,
            fallen: fallen_now,
            comments_kept,
            init: init_forms,
            left_out: self.left_out,
        })
    }

    // ---- Comments ----

    // The comments before `limit` not yet written, as `//` lines.
    fn claim(&mut self, limit: At) -> Vec<String> {
        let mut out = vec![];
        // The comments before the first unused one are all written.
        while self.unused < self.used.len() && self.used[self.unused] {
            self.unused += 1;
        }
        let comments = &self.plan.comments;
        let stop = comments.partition_point(|&(at, _)| at < limit);
        for k in self.unused..stop.max(self.unused) {
            if !self.used[k] {
                self.used[k] = true;
                let (at, end) = comments[k];
                out.push(lucid_comment(&self.plan.src[at..end]));
            }
        }
        out
    }
    // Whether a blank line stands between the form `i` (or the comments before it) and the line of
    // the form before it.
    fn blank_before(&self, i: usize) -> bool {
        let src = self.plan.src;
        let Some(previous) = i.checked_sub(1).map(|p| &self.plan.forms[p]) else {
            return false;
        };
        let after = end(previous);
        let start = src[after..].find('\n').map_or(src.len(), |n| after + n);
        let stop = src[start..]
            .find(|c: char| !c.is_whitespace())
            .map_or(src.len(), |n| start + n);
        src[start..stop].matches('\n').count() >= 2
    }
    // The comments at the head of the file, apart from the first form by a blank line: they stand
    // before the contract.
    fn file_header(&mut self) -> Vec<String> {
        let plan = self.plan;
        let first = plan.forms.first().map_or(plan.src.len(), |f| f.at);
        let before: Vec<(At, At)> = plan
            .comments
            .iter()
            .copied()
            .take_while(|(at, _)| *at < first)
            .collect();
        // Between two comments, or a comment and the form, only spaces: a blank line is two
        // line breaks.
        let blank = |from: At, to: At| plan.src[from..to].matches('\n').count() >= 2;
        let mut cut = 0;
        for (k, &(_, e)) in before.iter().enumerate() {
            let next = before.get(k + 1).map_or(first, |c| c.0);
            if blank(e, next) {
                cut = k + 1;
            }
        }
        let limit = before.get(cut).map_or(first, |c| c.0);
        if cut == 0 {
            return vec![];
        }
        self.claim(limit)
    }
    // The comments before the top-level form `i`, but the one on the line of the form before.
    fn leading(&mut self, i: usize) -> Vec<String> {
        if i > 0 {
            let previous = &self.plan.forms[i - 1];
            let _ = self.trailing(previous);
        }
        self.claim(self.plan.forms[i].at)
    }
    // The comment on the line of the end of `form`, after it, when there is one and it is not
    // written yet: the closing parentheses of the forms around it may stand between them.
    fn trailing(&mut self, form: &Sexp) -> Option<String> {
        let src = self.plan.src;
        let after = end(form);
        let k = self.plan.comments.partition_point(|&(at, _)| at < after);
        if k == self.plan.comments.len() {
            return None;
        }
        let (at, stop) = self.plan.comments[k];
        if self.used[k]
            || src[after..at]
                .chars()
                .any(|c| !matches!(c, ' ' | '\t' | ')'))
        {
            return None;
        }
        self.used[k] = true;
        Some(lucid_comment(&src[at..stop]))
    }
    fn trailing_into(&mut self, form: &Sexp, lines: &mut Vec<String>, own_line: bool) {
        if let Some(c) = self.trailing(form) {
            match lines.last_mut() {
                Some(last) if !own_line => {
                    last.push(' ');
                    last.push_str(&c);
                }
                _ => lines.push(c),
            }
        }
    }
    // A statement written from the form `src`: the comments before it and inside it first, then
    // the lines of the statement, the comment on its line after it.
    fn statement(
        &mut self,
        out: &mut Vec<String>,
        src: &Sexp,
        write: impl FnOnce(&mut Self) -> R<Vec<String>>,
    ) -> R<()> {
        let lead = self.claim(src.at);
        let lines = write(self)?;
        let inside = self.claim(end(src));
        out.extend(lead);
        out.extend(inside);
        out.append(&mut self.pending);
        let had = !lines.is_empty();
        out.extend(lines);
        if had {
            self.trailing_into(src, out, false);
        }
        Ok(())
    }

    // ---- Clarity blocks ----

    // The forms `first..=last`, kept in Clarity: migrated to Clarity 7, the constants and the
    // trait aliases under their names in the contract written, under the line of the reason.
    fn block_text(&mut self, first: usize, last: usize, reason: &str) -> Result<String, Refusal> {
        let plan = self.plan;
        let src = plan.src;
        let at = plan.forms[first].at;
        let mut stop = end(&plan.forms[last]);
        // The comment on the line of the last form stays with it, in the block.
        let next = plan.comments.partition_point(|&(c, _)| c < stop);
        if let Some(&(c, e)) = plan.comments.get(next) {
            if !src[stop..c].contains('\n') {
                stop = e;
            }
        }
        // The comments inside are kept in Clarity.
        let from = plan.comments.partition_point(|&(c, _)| c < at);
        let to = plan.comments.partition_point(|&(c, _)| c < stop);
        for used in &mut self.used[from..to.max(from)] {
            *used = true;
        }
        let mut edits: Vec<(At, At, String)> = vec![];
        // Above the block, its reason, then what its migrations changed and the constants it
        // renames beyond the rule of Naming (step 17l).
        let mut above = vec![format!("// {MARK}: {}", reason.replace('\n', " "))];
        for form in &plan.forms[first..=last] {
            let mut m = Migrate {
                pass: self,
                edits: vec![],
                notes: vec![],
            };
            m.form(form)
                .map_err(|e| refusal(Some(plan.lines.line(form.at)), e))?;
            let Migrate {
                edits: e, notes, ..
            } = m;
            edits.extend(e);
            for n in &notes {
                let line = format!("// {MARK}: {}", n.reason);
                if !above.contains(&line) {
                    above.push(line);
                }
            }
            if let Some(("define-constant", name)) = defined(form) {
                if let Some(d) = plan.def(name).filter(|d| renamed(&d.clarity, &d.published)) {
                    above.push(format!("// {} in the original", d.clarity));
                }
            }
            self.notes.extend(notes);
            let name = defined(form).map(|(_, n)| n.to_owned());
            self.notes.push(Note {
                line: plan.lines.line(form.at),
                lucid_line: 0,
                kind: Kind::Clarity,
                definition: name,
                reason: reason.to_owned(),
            });
        }
        edits.sort_by_key(|e| std::cmp::Reverse(e.0));
        let mut raw = src[at..stop].to_owned();
        for (s, e, rep) in edits {
            raw.replace_range(s - at..e - at, &rep);
        }
        // Each line under the indentation of the block, unless a string spans lines.
        let multiline_string = (first..=last).any(|i| {
            let mut found = false;
            walk(&plan.forms[i], &mut |s| {
                found |= is_atom(s) && s.text.contains('"') && s.text.contains('\n');
            });
            found
        });
        let raw = if multiline_string {
            raw
        } else {
            raw.lines()
                .map(|l| {
                    if l.trim().is_empty() {
                        String::new()
                    } else {
                        format!("        {l}")
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        // The closing brace at the indentation of the contract's declarations: the formatter
        // keeps a block as written.
        Ok(format!("{}\nclarity {{\n{raw}\n    }}", above.join("\n")))
    }

    // ---- Declarations ----

    fn reference(&self, clarity: &str) -> Option<String> {
        self.plan.reference(clarity, self.fallen)
    }
    fn declaration(&mut self, i: usize) -> R<String> {
        let plan = self.plan;
        let form = &plan.forms[i];
        self.scope.clear();
        self.function = None;
        self.pending.clear();
        self.migrations.clear();
        self.leaves_out = false;
        let Some(def) = plan.defs[i].as_ref() else {
            return Err(format!(
                "`{}` is not a definition that Lucid writes",
                head(form)
            ));
        };
        self.current = Some(def.clarity.clone());
        let it = &form.items;
        let attribute = if def.at_name {
            format!("@name(\"{}\") ", def.published)
        } else {
            String::new()
        };
        let lucid = &def.lucid;
        let text = match def.kind {
            DefKind::Const => {
                let [_, _, value] = it.as_slice() else {
                    return Err("a constant takes a name and a value".into());
                };
                let v = self.expr(value)?.0;
                format!("{attribute}const {lucid} = {v};")
            }
            DefKind::Var => {
                let [_, _, ty, value] = it.as_slice() else {
                    return Err("a data variable takes a name, a type and a value".into());
                };
                let t = self.ctype(ty)?;
                let v = self.expr(value)?.0;
                format!("{attribute}state {lucid}: {t} = {v};")
            }
            DefKind::Map => {
                let [_, _, k, v] = it.as_slice() else {
                    return Err("a map takes a name, a key type and a value type".into());
                };
                format!(
                    "{attribute}map {lucid}: Map<{}, {}>;",
                    self.ctype(k)?,
                    self.ctype(v)?
                )
            }
            // The cap of `Fungible<N>` is a decimal number or a constant; another expression
            // keeps the definition in Clarity, whose published text stays the same.
            DefKind::Ft => match it.as_slice() {
                [_, _] => format!("{attribute}token {lucid}: Fungible;"),
                [_, _, cap] => {
                    let digits = (is_atom(cap))
                        .then(|| cap.text.strip_prefix('u'))
                        .flatten()
                        .filter(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()));
                    let cap = match digits {
                        Some(digits) => digits.to_owned(),
                        None => self.global(cap, &[DefKind::Const], "constant").map_err(|_| {
                            "the supply cap is an expression, and `Fungible<N>` takes a decimal \
                             number or a constant"
                                .to_owned()
                        })?,
                    };
                    format!("{attribute}token {lucid}: Fungible<{cap}>;")
                }
                _ => return Err("a fungible token takes a name and a supply cap".into()),
            },
            DefKind::Nft => {
                let [_, _, ty] = it.as_slice() else {
                    return Err("a non-fungible token takes a name and a type".into());
                };
                format!(
                    "{attribute}token {lucid}: NonFungible<{}>;",
                    self.ctype(ty)?
                )
            }
            DefKind::Trait => self.define_trait(form, def)?,
            DefKind::Function(visibility) => self.function(form, def, visibility, &attribute)?,
        };
        // The comments inside a declaration that holds no statement stand before it; then a
        // constant renamed beyond the rule of Naming says its name in the original (step 17l).
        let mut lines = self.claim(end(form));
        lines.append(&mut self.pending);
        if def.kind == DefKind::Const && renamed(&def.clarity, &def.published) {
            lines.push(format!("// {} in the original", def.clarity));
        }
        lines.push(text);
        Ok(lines.join("\n"))
    }

    fn define_trait(&mut self, form: &Sexp, def: &Def) -> R<String> {
        if def.at_name {
            return Err(format!(
                "the trait `{}` has no Lucid spelling, and a trait takes no `@name`",
                def.clarity
            ));
        }
        let Some(methods) = form.items.get(2) else {
            return Err("a trait takes its methods".into());
        };
        let mut lines = vec![];
        for (k, m) in methods.items.iter().enumerate() {
            if let Some(reason) = declared_again(self.plan.version, &methods.items, k) {
                self.migration(m, &reason);
                continue;
            }
            let [n, params, result] = m.items.as_slice() else {
                return Err("a method of a trait takes a name, its parameters and a result".into());
            };
            let spelled = names::spelled(&n.text);
            let Some(spelled) = spelled.filter(|s| !s.starts_with('_') && !names::is_constant(s))
            else {
                return Err(format!(
                    "the method `{}` has no Lucid spelling, and a method takes no `@name`",
                    n.text
                ));
            };
            let mut ps = vec![];
            for (k, p) in params.items.iter().enumerate() {
                ps.push(format!("arg{}: {}", k + 1, self.ctype(p)?));
            }
            lines.push(format!(
                "fn {spelled}({}): {};",
                ps.join(", "),
                self.ctype(result)?
            ));
        }
        Ok(format!("trait {} {{\n{}\n}}", def.lucid, lines.join("\n")))
    }

    fn function(&mut self, form: &Sexp, def: &Def, visibility: &str, attribute: &str) -> R<String> {
        let signature = &form.items[1];
        let result = if self.unknown_results {
            UNKNOWN_RESULT.to_owned()
        } else {
            match self.results.get(&def.clarity) {
                Some(r) => r.clone(),
                None => return Err("the return type is not known".into()),
            }
        };
        let error_uint = self
            .plan
            .interface
            .get(&def.clarity)
            .is_some_and(|t| matches!(t, Ty::Response(_, e) if matches!(**e, Ty::Uint)))
            || result.ends_with(", uint>") && result.starts_with("Result<");
        self.function = Some((def.clarity.clone(), error_uint));
        let mut params = vec![];
        for p in signature.items.iter().skip(1) {
            let [n, ty] = p.items.as_slice() else {
                return Err("a parameter takes a name and a type".into());
            };
            let t = self.ctype(ty)?;
            // A parameter is published: its own spelling, or `@name`. A name that ends with `_`
            // is spelled with a leading `_`, which Lucid reads as ignored: when it is not read.
            let read = form.items[2..].iter().any(|b| {
                let mut found = false;
                walk(b, &mut |s| found |= atom_is(s, &n.text));
                found
            });
            let plain = names::spelled(&n.text).filter(|s| {
                (!s.starts_with('_') || !read)
                    && !names::is_constant(s)
                    && !self.plan.taken.contains(&n.text)
                    && !self.scope.iter().any(|(_, l, _)| l == s)
            });
            let response = (head(ty) == "response").then_some(true);
            let (lucid, attr) = match plain {
                Some(s) => (s, String::new()),
                None => {
                    let base = names::snake_case(&n.text)
                        .trim_start_matches('_')
                        .to_owned();
                    let fresh = self.fresh_binding(&base);
                    (fresh, format!("@name(\"{}\") ", n.text))
                }
            };
            self.scope.push((n.text.clone(), lucid.clone(), response));
            params.push(format!("{attr}{lucid}: {t}"));
        }
        let body: Vec<&Sexp> = form.items.iter().skip(2).collect();
        if body.is_empty() {
            return Err("a function takes a body".into());
        }
        let mut lines = self.block(&body, Mode::Terminal)?;
        // The comments left inside the function stand at the end of its body.
        lines.extend(self.claim(end(form)));
        Ok(format!(
            "{attribute}{visibility} fn {}({}): {result} {{\n{}\n}}",
            def.lucid,
            params.join(", "),
            lines.join("\n")
        ))
    }

    // ---- Types ----

    fn ctype(&self, t: &Sexp) -> R<String> {
        if is_atom(t) {
            let a = t.text.as_str();
            return match a {
                "int" | "uint" | "bool" | "principal" => Ok(a.to_owned()),
                _ => match a.strip_prefix('<').and_then(|x| x.strip_suffix('>')) {
                    Some(alias) => match self.plan.aliases.get(alias) {
                        Some((l, ..)) => Ok(format!("Trait<{l}>")),
                        // A trait that the contract defines, by its name (step 17h).
                        None if self
                            .plan
                            .def(alias)
                            .is_some_and(|d| d.kind == DefKind::Trait) =>
                        {
                            Ok(format!(
                                "Trait<{}>",
                                self.reference(alias).expect("a trait")
                            ))
                        }
                        None => Err(format!("the trait `{alias}` is not defined nor imported")),
                    },
                    None => Err(format!("unknown type `{a}`")),
                },
            };
        }
        if is_tuple(t) {
            return self.tuple_type(t.items.chunks(2).map(|c| (&c[0], c.get(1))));
        }
        let a = args(t);
        match (head(t), a) {
            ("buff", [n]) => Ok(format!("Buff<{}>", bound(n)?)),
            ("string-ascii", [n]) => Ok(format!("Ascii<{}>", bound(n)?)),
            ("string-utf8", [n]) => Ok(format!("Utf8<{}>", bound(n)?)),
            ("list", [n, item]) => Ok(format!("List<{}, {}>", self.ctype(item)?, bound(n)?)),
            ("optional", [inner]) => Ok(format!("{}?", self.ctype(inner)?)),
            ("response", [ok, err]) => {
                Ok(format!("Result<{}, {}>", self.ctype(ok)?, self.ctype(err)?))
            }
            ("tuple", fields) => {
                self.tuple_type(fields.iter().map(|f| (&f.items[0], f.items.get(1))))
            }
            // Clarity 1: `((name type) …)`.
            ("", fields) if !t.items.is_empty() && t.items.iter().all(|p| p.items.len() == 2) => {
                let _ = fields;
                self.tuple_type(t.items.iter().map(|f| (&f.items[0], f.items.get(1))))
            }
            _ => Err(format!("unknown type `{}`", t.text)),
        }
    }
    fn tuple_type<'s>(
        &self,
        fields: impl Iterator<Item = (&'s Sexp, Option<&'s Sexp>)>,
    ) -> R<String> {
        let mut parts = vec![];
        for (k, v) in fields {
            let v = v.ok_or("a field of a tuple type takes a type")?;
            if !is_atom(k) {
                return Err("a field of a tuple type is a name".into());
            }
            parts.push(format!("{}: {}", names::writing(&k.text), self.ctype(v)?));
        }
        if parts.is_empty() {
            return Err("an empty tuple type".into());
        }
        Ok(format!("{{ {} }}", parts.join(", ")))
    }

    // ---- Bindings ----

    fn lookup(&self, clarity: &str) -> Option<&(String, String, Option<bool>)> {
        self.scope.iter().rev().find(|(c, ..)| c == clarity)
    }
    // A Lucid spelling for a binding of the Clarity name `clarity`: its own when it has one
    // that no other name takes.
    fn bind(&mut self, clarity: &str, response: Option<bool>) -> String {
        let own = names::spelled(clarity).filter(|s| {
            !s.starts_with('_')
                && !names::is_constant(s)
                && names::kebab(s) == clarity
                && !primitive(clarity)
                && !self.scope.iter().any(|(_, l, _)| l == s)
                && !self.plan.taken.contains(clarity)
        });
        let lucid = match own {
            Some(s) => s,
            None => {
                let base = names::snake_case(clarity)
                    .trim_start_matches('_')
                    .to_owned();
                // A binding publishes its spelling: `U33dER` would be `u33d_er`, `u33d-er` in
                // Clarity, a uint literal there (step 17i).
                self.fresh_binding(&names::not_uint_literal(&base))
            }
        };
        self.scope
            .push((clarity.to_owned(), lucid.clone(), response));
        lucid
    }
    fn fresh_binding(&self, base: &str) -> String {
        let base = if base.is_empty() { "value" } else { base };
        let scope = &self.scope;
        let plan = self.plan;
        fresh_spelling(base, &|s: &str| {
            let k = names::kebab(s);
            scope.iter().any(|(c, l, _)| l == s || *c == k) || plan.taken.contains(&k)
        })
    }

    // ---- Blocks ----

    // The lines of a block of Lucid holding the forms of a sequence (a body, a `begin`, the
    // body of a `let`): the forms but the last as statements, then the last as the block ends
    // in `mode`.
    fn block(&mut self, forms: &[&Sexp], mode: Mode) -> R<Vec<String>> {
        let depth = self.scope.len();
        let mut out = vec![];
        self.sequence(&mut out, forms, mode)?;
        self.scope.truncate(depth);
        Ok(out)
    }
    fn sequence(&mut self, out: &mut Vec<String>, forms: &[&Sexp], mode: Mode) -> R<()> {
        let Some((last, before)) = forms.split_last() else {
            return Err("an empty sequence".into());
        };
        for g in before {
            self.statement(out, g, |p| p.stmt(g))?;
        }
        match (head(last), mode) {
            ("begin", _) if last.items.len() > 1 => {
                let inner: Vec<&Sexp> = args(last).iter().collect();
                let lead = self.claim(last.at);
                out.extend(lead);
                self.sequence(out, &inner, mode)
            }
            ("let", _) if last.items.len() > 2 => {
                let lead = self.claim(last.at);
                out.extend(lead);
                self.let_bindings(out, &last.items[1])?;
                let inner: Vec<&Sexp> = last.items.iter().skip(2).collect();
                self.sequence(out, &inner, mode)
            }
            (_, Mode::Statement) => self.statement(out, last, |p| p.stmt(last)),
            (_, mode) => self.statement(out, last, |p| p.tail(last, mode)),
        }
    }
    // The bindings of a `let`, each a `let` statement, in order.
    fn let_bindings(&mut self, out: &mut Vec<String>, bindings: &Sexp) -> R<()> {
        if !is_list(bindings) {
            return Err("the bindings of a `let` are a list".into());
        }
        for b in &bindings.items {
            let [n, value] = b.items.as_slice() else {
                return Err("a binding of a `let` takes a name and a value".into());
            };
            if !is_atom(n) {
                return Err("a binding of a `let` takes a name".into());
            }
            self.statement(out, b, |p| {
                let mut lines = vec![];
                let mut value = value;
                // `(let ((x (begin a b c))) …)`: the statements first, then `x` bound to the
                // last value, which Clarity evaluates in that order.
                loop {
                    match head(value) {
                        "begin" if value.items.len() > 2 => {
                            for x in &args(value)[..args(value).len() - 1] {
                                p.statement(&mut lines, x, |q| q.stmt(x))?;
                            }
                            value = value.items.last().expect("an item");
                        }
                        "begin" if value.items.len() == 2 => value = &value.items[1],
                        "let" if value.items.len() > 2 => {
                            p.let_bindings(&mut lines, &value.items[1])?;
                            let rest = &value.items[2..];
                            for x in &rest[..rest.len() - 1] {
                                p.statement(&mut lines, x, |q| q.stmt(x))?;
                            }
                            value = rest.last().expect("an item");
                        }
                        _ => break,
                    }
                }
                // `(let ((check (asserts! …))) …)`: a statement, its value, `true`, bound only
                // when it is read.
                if gives_true(value) {
                    lines.extend(p.stmt(value)?);
                    if p.read_later(&n.text) {
                        let l = p.bind(&n.text, Some(false));
                        lines.push(format!("let {l} = true;"));
                    }
                    return Ok(lines);
                }
                let (pre, value) = p.hoist(value)?;
                lines.extend(pre);
                let response = p.response(&value);
                let v = p.expr(&value)?.0;
                let l = p.bind(&n.text, response);
                lines.push(format!("let {l} = {v};"));
                Ok(lines)
            })?;
        }
        Ok(())
    }
    // Whether a binding of the function written is read: any atom of that name in its body
    // after its own binding (Clarity forbids shadowing).
    fn read_later(&self, clarity: &str) -> bool {
        let function = self.function.as_ref();
        let Some(i) = function.map_or(self.top, |f| self.plan.globals.get(&f.0).copied()) else {
            return true;
        };
        let mut count = 0;
        walk(&self.plan.forms[i], &mut |s| {
            if is_atom(s) && s.text == clarity {
                count += 1;
            }
        });
        count > 1
    }

    // ---- Code run at deployment (step 18d) ----

    // The top-level expression `i` as statements of `init`, the comments in it and on its line
    // with them.
    fn deployed_form(&mut self, i: usize) -> R<Vec<String>> {
        let form = &self.plan.forms[i];
        self.current = None;
        self.function = None;
        self.pending.clear();
        self.migrations.clear();
        self.top = Some(i);
        let mut out = vec![];
        let written = self.statement(&mut out, form, |p| p.deployed(form));
        self.top = None;
        written?;
        if let Some(c) = self.trailing(form) {
            out.push(c);
        }
        Ok(out)
    }
    // A form run at deployment, `begin` and `let` opened: its last form, or the form itself,
    // ignored by `let _ = …;` when its value may be a response, which Clarity leaves unchecked at
    // the top level and Lucid refuses to (D4 of v0.18). The forms before the last one are
    // statements, a response among them refused by Clarity as in a function.
    fn deployed(&mut self, g: &Sexp) -> R<Vec<String>> {
        let it = &g.items;
        let mut out = vec![];
        let rest = match head(g) {
            "begin" if it.len() > 1 => &it[1..],
            "let" if it.len() > 2 => {
                self.let_bindings(&mut out, &it[1])?;
                &it[2..]
            }
            _ => {
                let (mut pre, g) = self.hoist(g)?;
                if !inert(&g) && self.may_respond(&g) {
                    let e = self.expr(&g)?.0;
                    pre.push(format!("let _ = {e};"));
                } else {
                    pre.extend(self.stmt(&g)?);
                }
                return Ok(pre);
            }
        };
        let (last, before) = rest.split_last().expect("a form");
        for x in before {
            self.statement(&mut out, x, |p| p.stmt(x))?;
        }
        self.statement(&mut out, last, |p| p.deployed(last))?;
        Ok(out)
    }
    // Whether the value of a form may be a response: known, or a call whose result is not known
    // (`let _ = …;` takes any value).
    fn may_respond(&self, g: &Sexp) -> bool {
        if let Some(known) = self.response(g) {
            return known;
        }
        match head(g) {
            "as-contract" => {
                g.items.len() == 2 && !self.as_contract_sender(g) && self.may_respond(&g.items[1])
            }
            "contract-call?" => true,
            "print" => g.items.len() == 2 && self.may_respond(&g.items[1]),
            h => {
                self.lookup(h).is_none()
                    && (self.plan.def(h)).is_some_and(|d| matches!(d.kind, DefKind::Function(_)))
            }
        }
    }

    // A form whose value is dropped.
    fn stmt(&mut self, g: &Sexp) -> R<Vec<String>> {
        let (mut pre, g) = self.hoist(g)?;
        let g = &g;
        let it = &g.items;
        let lines = match head(g) {
            "asserts!" if it.len() == 3 && head(&it[1]) == "var-set" => self.never_fails(g)?,
            "asserts!" => {
                let [_, c, e] = it.as_slice() else {
                    return Err("`asserts!` takes a test and a value".into());
                };
                vec![format!(
                    "require({}, {});",
                    self.expr(c)?.0,
                    self.expr(e)?.0
                )]
            }
            "var-set" => vec![self.assign(g)?],
            "map-set" => {
                let [_, m, k, v] = it.as_slice() else {
                    return Err("`map-set` takes a map, a key and a value".into());
                };
                let m = self.map_name(m)?;
                let k = self.map_value(k)?;
                let v = self.map_value(v)?;
                vec![format!("{m}[{k}] = {v};")]
            }
            "begin" => {
                let mut out = vec![];
                for x in args(g) {
                    self.statement(&mut out, x, |p| p.stmt(x))?;
                }
                out
            }
            "let" if it.len() > 2 => {
                let mut out = vec![];
                self.let_bindings(&mut out, &it[1])?;
                for x in &it[2..] {
                    self.statement(&mut out, x, |p| p.stmt(x))?;
                }
                out
            }
            // D2 of v0.19: an `and` whose operands all give `true`, assignments, assertions and
            // `map-set`s, never stops before its last: each one, in order.
            "and" if always_true(g) && holds_statements(g) => {
                let mut out = vec![];
                for x in args(g) {
                    self.statement(&mut out, x, |p| p.stmt(x))?;
                }
                out
            }
            "and" if statements_last(g) => vec![self.and_if(g, Mode::Statement)?],
            "if" if it.len() == 4 && head(&it[1]) == "var-set" => {
                self.set_then(g, Mode::Statement)?
            }
            "if" if it.len() == 4 => self.if_chain(g, Mode::Statement)?,
            "match" => self.matching(g, Mode::Statement)?,
            _ if inert(g) => vec![],
            _ => {
                let e = self.expr(g)?.0;
                vec![format!("{e};")]
            }
        };
        pre.extend(lines);
        Ok(pre)
    }
    // `(var-set x e)`: `x = e;`, or `x op= e;` for `(var-set x (op (var-get x) e))`.
    fn assign(&mut self, g: &Sexp) -> R<String> {
        let [_, v, value] = g.items.as_slice() else {
            return Err("`var-set` takes a variable and a value".into());
        };
        let name = self.var_name(v)?;
        let op = match head(value) {
            "+" => Some("+="),
            "-" => Some("-="),
            "*" => Some("*="),
            "/" => Some("/="),
            "mod" => Some("%="),
            _ => None,
        };
        if let (Some(op), [_, first, second]) = (op, value.items.as_slice()) {
            if head(first) == "var-get" && first.items.get(1).is_some_and(|x| atom_is(x, &v.text)) {
                let e = self.expr(second)?.0;
                return Ok(format!("{name} {op} {e};"));
            }
        }
        let e = self.expr(value)?.0;
        Ok(format!("{name} = {e};"))
    }
    // The last form of a block whose value is read (`Value`), or is the result of the function
    // (`Terminal`): its statements, then its value, or `return` and its value.
    fn tail(&mut self, g: &Sexp, mode: Mode) -> R<Vec<String>> {
        let (mut pre, g) = self.hoist(g)?;
        let g = &g;
        let finish = |value: String| match mode {
            Mode::Terminal => format!("return {value};"),
            _ => value,
        };
        let h = head(g);
        let it = &g.items;
        let lines = match h {
            "if" if it.len() == 4 && head(&it[1]) == "var-set" => self.set_then(g, mode)?,
            _ if gives_true(g) => {
                let mut lines = self.stmt(g)?;
                lines.push(finish("true".into()));
                lines
            }
            "ok" | "some" | "err" if it.len() == 2 && gives_true(&it[1]) => {
                let mut lines = self.stmt(&it[1])?;
                lines.push(finish(format!("{h}(true)")));
                lines
            }
            // A branching whose branches are values is returned as a value; otherwise each branch
            // returns.
            "if" | "match" if mode == Mode::Terminal && flat(g) => vec![finish(self.expr(g)?.0)],
            "if" if it.len() == 4 && mode == Mode::Terminal => self.if_chain(g, mode)?,
            "match" if mode == Mode::Terminal => self.matching(g, mode)?,
            "as-contract" if mode == Mode::Terminal && it.len() == 2 => {
                let (text, _) = self.as_contract(g, AsContract::Tail)?;
                vec![finish(text)]
            }
            _ => vec![finish(self.expr(g)?.0)],
        };
        pre.extend(lines);
        Ok(pre)
    }
    // `(begin a b c)` or `(let (…) a b c)` where a wrapper evaluates it first (`ok`, `some`,
    // `unwrap-panic`…): the statements before, then the wrapper around the last value, which
    // Clarity evaluates in that order.
    fn hoist<'g>(&mut self, g: &'g Sexp) -> R<(Vec<String>, Cow<'g, Sexp>)> {
        const WRAPPERS: &[&str] = &[
            "ok",
            "some",
            "err",
            "unwrap-panic",
            "unwrap-err-panic",
            "try!",
            "not",
            "is-some",
            "is-none",
            "is-ok",
            "is-err",
            "print",
        ];
        let h = head(g);
        // `(unwrap! x e)` whose exit value is not inert (step 19a): Clarity evaluates `x`, then
        // `e`, then unwraps, where `?? return e` would evaluate `e` only on failure. Both bound
        // first, in their order, then `value ?? return exit_value`, whose operands are inert.
        if matches!(h, "unwrap!" | "unwrap-err!") && g.items.len() == 3 && !inert(&g.items[2]) {
            let mut pre = vec![];
            let mut items = vec![g.items[0].clone()];
            for (value, base) in [(&g.items[1], "value"), (&g.items[2], "exit_value")] {
                let response = self.response(value);
                let text = self.expr(value)?.0;
                let lucid = self.fresh_binding(base);
                // A key that no Clarity name can be: the binding is the import's own.
                let key = format!(" {lucid}");
                self.scope.push((key.clone(), lucid.clone(), response));
                pre.push(format!("let {lucid} = {text};"));
                items.push(Sexp {
                    text: key,
                    items: vec![],
                    at: value.at,
                });
            }
            let bound = Sexp {
                text: g.text.clone(),
                items,
                at: g.at,
            };
            return Ok((pre, Cow::Owned(bound)));
        }
        // The operand evaluated first: that of a wrapper; the value of `var-set`, its variable
        // being a name, when it is a `begin` or a `let` of statements (v0.19).
        let statements = |s: &Sexp| matches!(head(s), "begin" | "let") && s.items.len() > 2;
        let k = match g.items.len() {
            2 if WRAPPERS.contains(&h) => 1,
            3 if h == "var-set" && statements(&g.items[2]) => 2,
            _ => return Ok((vec![], Cow::Borrowed(g))),
        };
        let inner = &g.items[k];
        let rewrap = |x: &Sexp| {
            let mut items = g.items.clone();
            items[k] = x.clone();
            let texts: Vec<&str> = items.iter().map(|s| s.text.as_str()).collect();
            Sexp {
                text: format!("({})", texts.join(" ")),
                items,
                at: g.at,
            }
        };
        let mut pre = vec![];
        let last = match head(inner) {
            "begin" if inner.items.len() > 1 => {
                let xs = args(inner);
                for x in &xs[..xs.len() - 1] {
                    self.statement(&mut pre, x, |p| p.stmt(x))?;
                }
                &xs[xs.len() - 1]
            }
            "let" if inner.items.len() > 2 => {
                self.let_bindings(&mut pre, &inner.items[1])?;
                let xs = &inner.items[2..];
                for x in &xs[..xs.len() - 1] {
                    self.statement(&mut pre, x, |p| p.stmt(x))?;
                }
                &xs[xs.len() - 1]
            }
            _ => {
                let (more, inner) = self.hoist(inner)?;
                if more.is_empty() {
                    return Ok((more, Cow::Borrowed(g)));
                }
                return Ok((more, Cow::Owned(rewrap(&inner))));
            }
        };
        let wrapped = rewrap(last);
        let (more, last) = self.hoist(&wrapped)?;
        pre.extend(more);
        Ok((pre, Cow::Owned(last.into_owned())))
    }

    // `(if c a b)`, a chain when `b` is an `if` again, in `mode`.
    fn if_chain(&mut self, g: &Sexp, mode: Mode) -> R<Vec<String>> {
        let mut lines = vec![];
        let mut text = String::new();
        let mut g = g;
        // What a migration in a test says stands above the `if`, not in its first branch.
        let mut above = vec![];
        loop {
            let [_, c, a, b] = g.items.as_slice() else {
                return Err("`if` takes a test and two branches".into());
            };
            // A test that is an `and` holding statements (D2 of v0.19), a value `if`: bound
            // first to a name when the `if` is a statement, which evaluates its test first; in
            // parentheses otherwise.
            let c = if !statements_last(c) {
                self.expr(c)?.0
            } else if text.is_empty() && mode != Mode::Value {
                let test = self.and_if(c, Mode::Value)?;
                let name = self.fresh_binding("condition");
                // A key that no Clarity name can be: the binding is the import's own.
                let key = format!(" {name}");
                self.scope.push((key, name.clone(), Some(false)));
                lines.push(format!("let {name} = {test};"));
                name
            } else {
                format!("({})", self.and_if(c, Mode::Value)?)
            };
            above.append(&mut self.pending);
            let then = self.branch(a, mode)?;
            text.push_str(&format!("if {c} {then}"));
            if head(b) == "if" && b.items.len() == 4 {
                text.push_str(" else ");
                g = b;
                continue;
            }
            if mode == Mode::Statement && inert(b) {
                break;
            }
            let other = self.block(&[b], mode)?;
            if mode == Mode::Statement && other.is_empty() {
                break;
            }
            text.push_str(&format!(" else {{\n{}\n}}", other.join("\n")));
            break;
        }
        above.append(&mut self.pending);
        self.pending = above;
        lines.push(text);
        Ok(lines)
    }
    // D2 of v0.19: `(and a… s)` whose last operand only holds statements: `if a… { s }`, its
    // value dropped; `if a… { s; v } else { false }`, read, `v` the value of `s` (`true` after an
    // assignment or an assertion). The test evaluates the other operands in order and stops at
    // the first `false`, then the block runs, as `and` does.
    fn and_if(&mut self, g: &Sexp, mode: Mode) -> R<String> {
        let (last, before) = args(g).split_last().ok_or("`and` takes an operand")?;
        let mut test = paren(self.expr(&before[0])?, AND);
        for x in &before[1..] {
            test.push_str(&format!(" && {}", paren(self.expr(x)?, AND + 1)));
        }
        // What a migration in the test says stands above the `if`, not in its block.
        let mut above = std::mem::take(&mut self.pending);
        let then = self.branch(last, mode)?;
        above.append(&mut self.pending);
        self.pending = above;
        Ok(match mode {
            Mode::Statement => format!("if {test} {then}"),
            _ => format!("if {test} {then} else {{\nfalse\n}}"),
        })
    }
    // D3 of v0.19: `(asserts! (var-set x v) e)` never fails, `var-set` giving `true`: `x = v;`,
    // without `e`, which the original never evaluates.
    fn never_fails(&mut self, g: &Sexp) -> R<Vec<String>> {
        let [_, set, e] = g.items.as_slice() else {
            return Err("`asserts!` takes a test and a value".into());
        };
        let mut lines = self.stmt(set)?;
        if self.unreached {
            lines.push(format!("require(true, {});", self.expr(e)?.0));
        } else {
            let written = assignment(&lines);
            self.leave_out(
                g,
                &format!(
                    "`(asserts! (var-set …) e)` written `{written}`, without the assertion: \
                     `var-set` gives `true`, so it never fails"
                ),
            );
        }
        Ok(lines)
    }
    // D3 of v0.19: `(if (var-set x v) a b)` is `x = v;` then `a`, in `mode`; `b` never runs,
    // `var-set` giving `true`.
    fn set_then(&mut self, g: &Sexp, mode: Mode) -> R<Vec<String>> {
        let [h, set, a, b] = g.items.as_slice() else {
            return Err("`if` takes a test and two branches".into());
        };
        let mut lines = self.stmt(set)?;
        if self.unreached {
            let test = Sexp {
                text: "true".into(),
                items: vec![],
                at: set.at,
            };
            let whole = Sexp {
                text: g.text.clone(),
                items: vec![h.clone(), test, a.clone(), b.clone()],
                at: g.at,
            };
            lines.extend(match mode {
                Mode::Statement => self.stmt(&whole)?,
                _ => self.tail(&whole, mode)?,
            });
            return Ok(lines);
        }
        let written = assignment(&lines);
        self.leave_out(
            g,
            &format!(
                "`(if (var-set …) a b)` written `{written}` then `a`: `var-set` gives `true`, so \
                 `b` never runs"
            ),
        );
        // The line above the assignment, which the statements of `a` would take.
        let mut out = std::mem::take(&mut self.pending);
        out.append(&mut lines);
        self.sequence(&mut out, &[a], mode)?;
        Ok(out)
    }
    // What never runs, left out under a line that says it (D3 of v0.19).
    fn leave_out(&mut self, g: &Sexp, reason: &str) {
        self.migration(g, reason);
        self.leaves_out = true;
    }
    // A branch of an `if` or a `match`: a block in `mode`.
    fn branch(&mut self, g: &Sexp, mode: Mode) -> R<String> {
        let lines = self.block(&[g], mode)?;
        Ok(format!("{{\n{}\n}}", lines.join("\n")))
    }
    // `(match o v a b)` or `(match r v a e b)`, in `mode`.
    fn matching(&mut self, g: &Sexp, mode: Mode) -> R<Vec<String>> {
        let it = &g.items;
        let subject_response = match it.len() {
            5 => false,
            6 => true,
            _ => return Err("`match` takes 4 or 6 arguments".into()),
        };
        let subject = self.expr(&it[1])?.0;
        // Above the `match`, what a migration in its subject says.
        let above = std::mem::take(&mut self.pending);
        let arm = |p: &mut Self, binding: Option<&Sexp>, body: &Sexp| -> R<(String, String)> {
            let depth = p.scope.len();
            let name = match binding {
                Some(b) if is_atom(b) => Some(p.bind(&b.text, None)),
                Some(_) => return Err("a branch of `match` binds a name".into()),
                None => None,
            };
            let written = p.used.iter().filter(|u| **u).count();
            let lines = p.block(&[body], mode)?;
            p.scope.truncate(depth);
            // A value on one line, but not one that a comment ends (`true // counted once`),
            // which would hide the comma after it (step 17k).
            let commented = p.used.iter().filter(|u| **u).count() > written;
            let arm = match mode {
                Mode::Value if lines.len() == 1 && !commented => lines[0].clone(),
                Mode::Statement if lines.is_empty() => "{}".into(),
                _ => format!("{{\n{}\n}}", lines.join("\n")),
            };
            Ok((name.unwrap_or_default(), arm))
        };
        let arms = if subject_response {
            let (v, a) = arm(self, Some(&it[2]), &it[3])?;
            let (e, b) = arm(self, Some(&it[4]), &it[5])?;
            vec![format!("ok({v}) => {a}"), format!("err({e}) => {b}")]
        } else {
            let (v, a) = arm(self, Some(&it[2]), &it[3])?;
            let (_, b) = arm(self, None, &it[4])?;
            vec![format!("some({v}) => {a}"), format!("none => {b}")]
        };
        let mut later = std::mem::replace(&mut self.pending, above);
        self.pending.append(&mut later);
        let text = format!("match {subject} {{\n{},\n}}", arms.join(",\n"));
        Ok(vec![match mode {
            Mode::Statement if !arms.iter().any(|a| a.ends_with('}')) => format!("{text};"),
            _ => text,
        }])
    }

    // ---- Expressions ----

    fn expr(&mut self, g: &Sexp) -> R<Expr> {
        if is_tuple(g) {
            let fields = g.items.chunks(2).map(|c| (&c[0], c.get(1)));
            return Ok((self.tuple(fields)?, PRIMARY));
        }
        if is_atom(g) {
            return self.atom(g);
        }
        let h = head(g);
        let it = &g.items;
        let a = args(g);
        if it.is_empty() {
            return Err("an empty list".into());
        }
        if h.is_empty() {
            return Err("an application of something that is not a name".into());
        }
        // A function of the contract.
        if self.lookup(h).is_none() {
            if let Some(d) = self.plan.def(h) {
                if matches!(d.kind, DefKind::Function(_)) {
                    let f = self.reference(h).expect("a definition");
                    let args = self.list(a)?;
                    return Ok((format!("{f}({args})"), POSTFIX));
                }
            }
        }
        if statements_last(g) {
            return Ok((self.and_if(g, Mode::Value)?, LOOSE));
        }
        if let Some(e) = self.operator(g)? {
            return Ok(e);
        }
        let single: R<&Sexp> = match a {
            [x] => Ok(x),
            _ => Err(format!("`{h}` takes one argument")),
        };
        Ok(match h {
            "if" if it.len() == 4 => {
                let lines = self.if_chain(g, Mode::Value)?;
                (lines.join("\n"), LOOSE)
            }
            "match" => (self.matching(g, Mode::Value)?.join("\n"), LOOSE),
            "begin" if it.len() == 2 => self.expr(&it[1])?,
            "begin" | "let" => {
                return Err(format!(
                    "`{h}` in an expression: Lucid has no block expression"
                ))
            }
            "asserts!" => return Err("`asserts!` used as a value: `require` is a statement".into()),
            "var-set" => {
                return Err("`var-set` used as a value: an assignment is a statement".into())
            }
            "var-get" => {
                let x = single.clone()?;
                (self.var_name(x)?, PRIMARY)
            }
            "map-get?" => {
                let [m, k] = a else {
                    return Err("`map-get?` takes a map and a key".into());
                };
                (
                    format!("{}[{}]", self.map_name(m)?, self.map_value(k)?),
                    POSTFIX,
                )
            }
            "map-set" | "map-insert" => {
                let [m, k, v] = a else {
                    return Err(format!("`{h}` takes a map, a key and a value"));
                };
                let name = if h == "map-set" { "set" } else { "insert" };
                (
                    format!(
                        "{}.{name}({}, {})",
                        self.map_name(m)?,
                        self.map_value(k)?,
                        self.map_value(v)?
                    ),
                    POSTFIX,
                )
            }
            "map-delete" => {
                let [m, k] = a else {
                    return Err("`map-delete` takes a map and a key".into());
                };
                (
                    format!("{}.delete({})", self.map_name(m)?, self.map_value(k)?),
                    POSTFIX,
                )
            }
            "try!" => {
                let x = single.clone()?;
                if head(x) == "as-contract" && !self.as_contract_sender(x) {
                    return self.as_contract(x, AsContract::Try);
                }
                // A response that is never an error: nothing to propagate, `!` never panics.
                if self.never_errs(x) {
                    return Ok((format!("{}!", self.receiver(x)?), POSTFIX));
                }
                let r = self.receiver(x)?;
                let r = if r.ends_with('?') {
                    format!("({r})")
                } else {
                    r
                };
                (format!("{r}?"), POSTFIX)
            }
            "unwrap-panic" => {
                let x = single.clone()?;
                if head(x) == "as-contract" && !self.as_contract_sender(x) {
                    return self.as_contract(x, AsContract::Panic);
                }
                (format!("{}!", self.receiver(x)?), POSTFIX)
            }
            "unwrap-err-panic" => {
                let x = single.clone()?;
                (format!("{}.err()!", self.receiver(x)?), POSTFIX)
            }
            "unwrap!" | "unwrap-err!" => {
                let [x, e] = a else {
                    return Err(format!("`{h}` takes a value and an exit value"));
                };
                if !inert(e) {
                    return Err(format!(
                        "`{h}` with an exit value that is not inert: Clarity evaluates it \
                         first, `?? return` only on failure"
                    ));
                }
                let thrown = self.expr(e)?.0;
                if h == "unwrap!" && head(x) == "as-contract" && !self.as_contract_sender(x) {
                    return self.as_contract(x, AsContract::Unwrap(thrown));
                }
                let x = if h == "unwrap!" {
                    paren(self.expr(x)?, OR)
                } else {
                    format!("{}.err()", self.receiver(x)?)
                };
                (format!("{x} ?? return {thrown}"), COALESCE)
            }
            "default-to" => {
                let [d, o] = a else {
                    return Err("`default-to` takes a default and an optional".into());
                };
                if inert(d) {
                    let o = paren(self.expr(o)?, OR);
                    let d = paren(self.expr(d)?, COALESCE);
                    (format!("{o} ?? {d}"), COALESCE)
                } else {
                    (format!("clarity::default_to({})", self.list(a)?), POSTFIX)
                }
            }
            "ok" | "some" | "err" => {
                let x = single.clone()?;
                (format!("{h}({})", self.expr(x)?.0), POSTFIX)
            }
            "list" => (format!("[{}]", self.list(a)?), PRIMARY),
            "tuple" => {
                let mut fields = vec![];
                for f in a {
                    let [k, v] = f.items.as_slice() else {
                        return Err("a field of `tuple` takes a name and a value".into());
                    };
                    fields.push((k, Some(v)));
                }
                (self.tuple(fields.into_iter())?, PRIMARY)
            }
            "get" => {
                let [k, x] = a else {
                    return Err("`get` takes a field and a tuple".into());
                };
                if !is_atom(k) {
                    return Err("`get` takes the name of a field".into());
                }
                (
                    format!("{}.{}", self.receiver(x)?, names::writing(&k.text)),
                    POSTFIX,
                )
            }
            "merge" => {
                let [x, y] = a else {
                    return Err("`merge` takes two tuples".into());
                };
                if is_tuple(y) && !y.items.is_empty() {
                    let base = self.expr(x)?.0;
                    let fields = self.fields(y.items.chunks(2).map(|c| (&c[0], c.get(1))))?;
                    (format!("{{ ...{base}, {fields} }}"), PRIMARY)
                } else if is_tuple(x) && !x.items.is_empty() {
                    let fields = self.fields(x.items.chunks(2).map(|c| (&c[0], c.get(1))))?;
                    let base = self.expr(y)?.0;
                    (format!("{{ {fields}, ...{base} }}"), PRIMARY)
                } else {
                    (format!("clarity::merge({})", self.list(a)?), POSTFIX)
                }
            }
            "not" => {
                let x = single.clone()?;
                if head(x) == "is-eq" && x.items.len() == 3 {
                    let l = paren(self.expr(&x.items[1])?, CMP);
                    let r = paren(self.expr(&x.items[2])?, CMP);
                    (format!("{l} != {r}"), EQ)
                } else {
                    (format!("!{}", paren(self.expr(x)?, UNARY)), UNARY)
                }
            }
            "bit-not" => {
                let x = single.clone()?;
                (format!("~{}", paren(self.expr(x)?, UNARY)), UNARY)
            }
            "is-some" => self.method(single.clone(), "is_some")?,
            "is-none" => self.method(single.clone(), "is_none")?,
            "is-ok" => self.method(single.clone(), "is_ok")?,
            "is-err" => self.method(single.clone(), "is_err")?,
            "len" => self.method(single.clone(), "len")?,
            "to-int" => self.method(single.clone(), "to_int")?,
            "to-uint" => self.method(single.clone(), "to_uint")?,
            "int-to-ascii" => self.method(single.clone(), "to_ascii")?,
            "int-to-utf8" => self.method(single.clone(), "to_utf8")?,
            "string-to-int?" => self.method(single.clone(), "parse_int")?,
            "string-to-uint?" => self.method(single.clone(), "parse_uint")?,
            "buff-to-int-be" => self.method(single.clone(), "to_int_be")?,
            "buff-to-int-le" => self.method(single.clone(), "to_int_le")?,
            "buff-to-uint-be" => self.method(single.clone(), "to_uint_be")?,
            "buff-to-uint-le" => self.method(single.clone(), "to_uint_le")?,
            "sha256" => self.method(single.clone(), "sha256")?,
            "sha512" => self.method(single.clone(), "sha512")?,
            "sha512/256" => self.method(single.clone(), "sha512_256")?,
            "keccak256" => self.method(single.clone(), "keccak256")?,
            "hash160" => self.method(single.clone(), "hash160")?,
            "sqrti" => self.method(single.clone(), "sqrt")?,
            "log2" => self.method(single.clone(), "log2")?,
            "is-standard" => self.method(single.clone(), "is_standard")?,
            "principal-destruct?" => self.method(single.clone(), "destruct")?,
            "to-ascii?" => (format!("clarity::`to-ascii?`({})", self.list(a)?), POSTFIX),
            "concat" | "append" | "index-of" | "index-of?" | "slice?" | "replace-at?" => {
                let Some((x, rest)) = a.split_first() else {
                    return Err(format!("`{h}` takes a sequence"));
                };
                let name = match h {
                    "concat" => "concat",
                    "append" => "append",
                    "index-of" | "index-of?" => "index_of",
                    "slice?" => "slice",
                    _ => "replace_at",
                };
                let r = self.receiver(x)?;
                if name == "concat" && rest.len() > 1 {
                    // `(concat a b c)` is `a.concat(b).concat(c)` (E11 of the lowering).
                    let mut text = r;
                    for y in rest {
                        text.push_str(&format!(".concat({})", self.expr(y)?.0));
                    }
                    return Ok((text, POSTFIX));
                }
                (format!("{r}.{name}({})", self.list(rest)?), POSTFIX)
            }
            "element-at" | "element-at?" => {
                let [x, i] = a else {
                    return Err(format!("`{h}` takes a sequence and an index"));
                };
                (
                    format!("{}[{}]", self.receiver(x)?, self.expr(i)?.0),
                    POSTFIX,
                )
            }
            "as-max-len?" => {
                let [x, n] = a else {
                    return Err("`as-max-len?` takes a sequence and a bound".into());
                };
                let n = n
                    .text
                    .strip_prefix('u')
                    .filter(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()))
                    .ok_or("`as-max-len?` with a bound that is not a literal")?;
                (format!("{}.as_max_len({n})", self.receiver(x)?), POSTFIX)
            }
            "map" | "filter" | "fold" => {
                let Some((f, rest)) = a.split_first() else {
                    return Err(format!("`{h}` takes a function"));
                };
                let f = self.callback(f)?;
                match (h, rest) {
                    ("map", [xs, more @ ..]) => {
                        let mut parts = vec![f];
                        for m in more {
                            parts.push(self.expr(m)?.0);
                        }
                        (
                            format!("{}.map({})", self.receiver(xs)?, parts.join(", ")),
                            POSTFIX,
                        )
                    }
                    ("filter", [xs]) => (format!("{}.filter({f})", self.receiver(xs)?), POSTFIX),
                    ("fold", [xs, initial]) => {
                        let r = self.receiver(xs)?;
                        let i = self.expr(initial)?.0;
                        (format!("{r}.fold({f}, {i})"), POSTFIX)
                    }
                    _ => return Err(format!("`{h}` with {} arguments", a.len())),
                }
            }
            "stx-transfer?" => self.call("stx.transfer", a)?,
            "stx-transfer-memo?" => self.call("stx.transfer_memo", a)?,
            "stx-burn?" => self.call("stx.burn", a)?,
            "stx-get-balance" => self.call("stx.balance_of", a)?,
            "stx-account" => self.call("stx.account", a)?,
            "contract-of" => self.call("contract.of", a)?,
            "contract-hash?" => self.call("contract.hash", a)?,
            "secp256k1-verify" => self.call("secp256k1.verify", a)?,
            "secp256k1-recover?" => self.call("secp256k1.recover", a)?,
            "secp256k1-decompress?" => self.call("secp256k1.decompress", a)?,
            "secp256r1-verify" => self.call("secp256r1.verify", a)?,
            "ed25519-verify" => self.call("ed25519.verify", a)?,
            "get-bitcoin-tx-output?" => self.call("bitcoin.tx_output", a)?,
            "verify-merkle-proof" => self.call("bitcoin.verify_merkle_proof", a)?,
            "principal-construct?" => self.call("principal.construct", a)?,
            "principal-of?" => self.call("principal.of", a)?,
            "to-consensus-buff?" => self.call("to_consensus_buff", a)?,
            "print" => self.call("print", a)?,
            "from-consensus-buff?" => {
                let [t, b] = a else {
                    return Err("`from-consensus-buff?` takes a type and a buffer".into());
                };
                (
                    format!(
                        "from_consensus_buff<{}>({})",
                        self.ctype(t)?,
                        self.expr(b)?.0
                    ),
                    POSTFIX,
                )
            }
            "ft-mint?" | "ft-transfer?" | "ft-burn?" | "ft-get-balance" | "ft-get-supply"
            | "nft-mint?" | "nft-transfer?" | "nft-burn?" | "nft-get-owner?" => {
                let Some((t, rest)) = a.split_first() else {
                    return Err(format!("`{h}` takes a token"));
                };
                let token = self.token(t)?;
                let name = match h {
                    "ft-mint?" | "nft-mint?" => "mint",
                    "ft-transfer?" | "nft-transfer?" => "transfer",
                    "ft-burn?" | "nft-burn?" => "burn",
                    "ft-get-balance" => "balance_of",
                    "ft-get-supply" => "total_supply",
                    _ => "owner_of",
                };
                (format!("{token}.{name}({})", self.list(rest)?), POSTFIX)
            }
            "get-stacks-block-info?" | "get-tenure-info?" | "get-burn-block-info?" => {
                let [p, height] = a else {
                    return Err(format!("`{h}` takes a property and a height"));
                };
                let root = match h {
                    "get-stacks-block-info?" => "info",
                    "get-tenure-info?" => "tenure_info",
                    _ => "burn_info",
                };
                let property = p.text.replace('-', "_");
                (
                    format!("block.{root}({}).{property}", self.expr(height)?.0),
                    POSTFIX,
                )
            }
            "as-contract" => {
                if self.as_contract_sender(g) {
                    self.migration(g, "`(as-contract tx-sender)` written `contract.self`");
                    ("contract.self".into(), POSTFIX)
                } else {
                    return self.as_contract(g, AsContract::Plain);
                }
            }
            "as-contract?" | "restrict-assets?" => self.asset_block(g)?,
            "contract-call?" => self.contract_call(g)?,
            _ if primitive(h) => {
                return Err(format!("the primitive `{h}` is not written in Lucid here"))
            }
            _ => {
                return Err(format!(
                    "a call of `{h}`, which the contract does not define"
                ))
            }
        })
    }

    // The arithmetic, comparison, logic and bitwise operators.
    fn operator(&mut self, g: &Sexp) -> R<Option<Expr>> {
        let h = head(g);
        let a = args(g);
        let (op, p) = match h {
            "+" => ("+", SUM),
            "-" => ("-", SUM),
            "*" => ("*", PROD),
            "/" => ("/", PROD),
            "mod" => ("%", PROD),
            "pow" => ("**", POW),
            "<" | "<=" | ">" | ">=" => (h, CMP),
            "is-eq" => ("==", EQ),
            "and" => ("&&", AND),
            "or" => ("||", OR),
            "bit-and" => ("&", BAND),
            "bit-or" => ("|", BOR),
            "bit-xor" | "xor" => ("^", BXOR),
            "bit-shift-left" => ("<<", SHIFT),
            "bit-shift-right" => (">>", SHIFT),
            _ => return Ok(None),
        };
        // `(and x)`, `(or x)`: `x`, a `bool` (step 17h).
        if matches!(h, "and" | "or") && a.len() == 1 {
            return Ok(Some(self.expr(&a[0])?));
        }
        if h == "-" && a.len() == 1 {
            return Ok(Some((
                format!("-{}", paren(self.expr(&a[0])?, UNARY)),
                UNARY,
            )));
        }
        // A chain of more than two operands is one call in Lucid when its operator cannot fail
        // (`and`, `or`, bitwise), or when the operands after the second are inert (rule C of
        // the lowering); the arithmetic of other operands keeps the call of Clarity.
        let chain = match h {
            "and" | "or" | "bit-and" | "bit-or" | "bit-xor" => a.len() >= 2,
            "+" | "-" | "*" | "/" => a.len() == 2 || (a.len() > 2 && a[2..].iter().all(inert)),
            _ => a.len() == 2,
        };
        if !chain {
            let name = names::lucid(h)
                .filter(|l| !l.starts_with('_'))
                .unwrap_or_else(|| format!("`{h}`"));
            return Ok(Some((
                format!("clarity::{name}({})", self.list(a)?),
                POSTFIX,
            )));
        }
        let (left, right) = match op {
            "==" | "<" | "<=" | ">" | ">=" => (p + 1, p + 1),
            "**" => (POSTFIX, POW),
            _ => (p, p + 1),
        };
        let mut text = paren(self.expr(&a[0])?, left);
        for x in &a[1..] {
            text.push_str(&format!(" {op} {}", paren(self.expr(x)?, right)));
        }
        Ok(Some((text, p)))
    }

    fn atom(&mut self, g: &Sexp) -> R<Expr> {
        let a = g.text.as_str();
        if a.starts_with('"') || a.starts_with("u\"") {
            return Ok((a.to_owned(), PRIMARY));
        }
        if let Some((_, l, _)) = self.lookup(a) {
            return Ok((l.clone(), PRIMARY));
        }
        if let Some(d) = self.plan.def(a) {
            if d.kind == DefKind::Const {
                return Ok((self.reference(a).expect("a constant"), PRIMARY));
            }
        }
        let keyword = match a {
            "tx-sender" => Some("tx.sender"),
            "contract-caller" => Some("contract.caller"),
            "current-contract" => Some("contract.self"),
            "stacks-block-height" => Some("block.height"),
            "stacks-block-time" => Some("block.time"),
            "burn-block-height" => Some("block.burn_height"),
            "tenure-height" => Some("block.tenure_height"),
            "chain-id" => Some("chain.id"),
            "is-in-mainnet" => Some("chain.is_mainnet"),
            "is-in-regtest" => Some("chain.is_regtest"),
            "tx-sponsor?" => Some("tx.sponsor"),
            "stx-liquid-supply" => Some("stx.liquid_supply"),
            "true" | "false" | "none" => return Ok((a.to_owned(), PRIMARY)),
            "block-height" if self.plan.version <= 2 => {
                self.migration(
                    g,
                    "`block-height` (Clarity 1–2) written `block.tenure_height`: since epoch \
                     3.0 it reads the tenure height",
                );
                Some("block.tenure_height")
            }
            _ => None,
        };
        if let Some(k) = keyword {
            return Ok((k.to_owned(), POSTFIX));
        }
        let b = a.as_bytes();
        if let Some(digits) = a.strip_prefix('u') {
            if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) {
                return Ok((format!("{digits}u"), PRIMARY));
            }
        }
        if b.first().is_some_and(u8::is_ascii_digit) {
            return Ok((a.to_owned(), PRIMARY));
        }
        if a.starts_with('-') && b.len() > 1 && b[1..].iter().all(u8::is_ascii_digit) {
            return Ok((a.to_owned(), UNARY));
        }
        if a.starts_with('\'') || a.starts_with('.') {
            self.address(g);
            return Ok((contract_path(a), PRIMARY));
        }
        Err(format!("`{a}` names nothing that Lucid reads here"))
    }

    fn method(&mut self, x: R<&Sexp>, name: &str) -> R<Expr> {
        Ok((format!("{}.{name}()", self.receiver(x?)?), POSTFIX))
    }
    fn list(&mut self, xs: &[Sexp]) -> R<String> {
        let mut parts = vec![];
        for x in xs {
            parts.push(self.expr(x)?.0);
        }
        Ok(parts.join(", "))
    }
    fn call(&mut self, f: &str, xs: &[Sexp]) -> R<Expr> {
        Ok((format!("{f}({})", self.list(xs)?), POSTFIX))
    }
    // The receiver of a method, a field or an index.
    fn receiver(&mut self, x: &Sexp) -> R<String> {
        Ok(paren(self.expr(x)?, POSTFIX))
    }
    fn fields<'s>(
        &mut self,
        fields: impl Iterator<Item = (&'s Sexp, Option<&'s Sexp>)>,
    ) -> R<String> {
        let mut parts = vec![];
        for (k, v) in fields {
            let v = v.ok_or("a field of a tuple takes a value")?;
            if !is_atom(k) {
                return Err("a field of a tuple is a name".into());
            }
            parts.push(format!("{}: {}", names::writing(&k.text), self.expr(v)?.0));
        }
        if parts.is_empty() {
            return Err("an empty tuple".into());
        }
        Ok(parts.join(", "))
    }
    fn tuple<'s>(
        &mut self,
        fields: impl Iterator<Item = (&'s Sexp, Option<&'s Sexp>)>,
    ) -> R<String> {
        Ok(format!("{{ {} }}", self.fields(fields)?))
    }
    // A key or a value of a map: Clarity 1 writes a tuple `((name value) …)`.
    fn map_value(&mut self, k: &Sexp) -> R<String> {
        let implicit = is_list(k)
            && !k.items.is_empty()
            && head(k).is_empty()
            && k.items
                .iter()
                .all(|p| is_list(p) && p.items.len() == 2 && is_atom(&p.items[0]));
        if implicit {
            return self.tuple(k.items.iter().map(|p| (&p.items[0], p.items.get(1))));
        }
        Ok(self.expr(k)?.0)
    }
    fn global(&self, x: &Sexp, kinds: &[DefKind], what: &str) -> R<String> {
        let found = is_atom(x)
            .then(|| self.plan.def(&x.text))
            .flatten()
            .filter(|d| kinds.contains(&d.kind));
        match found {
            Some(_) => Ok(self.reference(&x.text).expect("a definition")),
            None => Err(format!("`{}` is not a {what} of the contract", x.text)),
        }
    }
    fn var_name(&self, x: &Sexp) -> R<String> {
        self.global(x, &[DefKind::Var], "data variable")
    }
    fn map_name(&self, x: &Sexp) -> R<String> {
        self.global(x, &[DefKind::Map], "map")
    }
    fn token(&self, x: &Sexp) -> R<String> {
        self.global(x, &[DefKind::Ft, DefKind::Nft], "token")
    }
    // The function given to `map`, `filter` or `fold`: of the contract, or a native one.
    fn callback(&self, f: &Sexp) -> R<String> {
        if !is_atom(f) {
            return Err("`map`, `filter` and `fold` take the name of a function".into());
        }
        if let Some(d) = self.plan.def(&f.text) {
            if matches!(d.kind, DefKind::Function(_)) {
                return Ok(self.reference(&f.text).expect("a function"));
            }
        }
        if primitive(&f.text) {
            let name = names::lucid(&f.text)
                .filter(|l| !l.starts_with('_'))
                .unwrap_or_else(|| format!("`{}`", f.text));
            return Ok(format!("clarity::{name}"));
        }
        Err(format!("`{}` is not a function", f.text))
    }

    // `(contract-call? target method args…)`.
    fn contract_call(&mut self, g: &Sexp) -> R<Expr> {
        let [_, target, method, rest @ ..] = g.items.as_slice() else {
            return Err("`contract-call?` takes a contract and a function".into());
        };
        let m = designated_name(&method.text);
        let args = self.list(rest)?;
        let t = if target.text.starts_with('\'') || target.text.starts_with('.') {
            self.address(target);
            contract_path(&target.text)
        } else if let Some((_, l, _)) = self.lookup(&target.text) {
            l.clone()
        } else if self
            .plan
            .def(&target.text)
            .is_some_and(|d| d.kind == DefKind::Const)
        {
            self.reference(&target.text).expect("a constant")
        } else {
            return Err(format!("`contract-call?` on `{}`", target.text));
        };
        Ok((format!("{t}.{m}({args})"), POSTFIX))
    }

    // `(as-contract? (allowances) body…)`, `(restrict-assets? owner (allowances) body…)`.
    fn asset_block(&mut self, g: &Sexp) -> R<Expr> {
        let a = args(g);
        let (head_text, allowances, body) = if head(g) == "as-contract?" {
            let [allow, body @ ..] = a else {
                return Err("`as-contract?` takes allowances and a body".into());
            };
            ("as contract".to_owned(), allow, body)
        } else {
            let [owner, allow, body @ ..] = a else {
                return Err("`restrict-assets?` takes an owner, allowances and a body".into());
            };
            let o = paren(self.expr(owner)?, POSTFIX);
            (format!("restrict assets of {o}"), allow, body)
        };
        if !is_list(allowances) || body.is_empty() {
            return Err(format!("`{}` takes allowances and a body", head(g)));
        }
        let mut list = vec![];
        for x in &allowances.items {
            list.push(self.allowance(x)?);
        }
        let mut text = head_text;
        if !list.is_empty() {
            text.push_str(&format!(" with {}", list.join(", ")));
        }
        // Above the block, what a note of its owner or its allowances says (step 22d), as for the
        // subject of a `match`.
        let above = std::mem::take(&mut self.pending);
        let forms: Vec<&Sexp> = body.iter().collect();
        let lines = self.block(&forms, Mode::Value)?;
        let mut later = std::mem::replace(&mut self.pending, above);
        self.pending.append(&mut later);
        Ok((format!("{text} {{\n{}\n}}", lines.join("\n")), PRIMARY))
    }
    fn allowance(&mut self, x: &Sexp) -> R<String> {
        let a = args(x);
        Ok(match (head(x), a) {
            ("with-stx", [n]) => format!("stx({})", self.expr(n)?.0),
            ("with-all-assets-unsafe", []) => "all_assets_unsafe".into(),
            ("with-staking", [n]) => format!("staking({})", self.expr(n)?.0),
            ("with-pox", []) => "pox".into(),
            ("with-ft" | "with-nft", [c, n, amount]) => {
                let kind = &head(x)[5..];
                let wanted = if kind == "ft" {
                    DefKind::Ft
                } else {
                    DefKind::Nft
                };
                let own = atom_is(c, "current-contract")
                    && n.text.starts_with('"')
                    && self
                        .plan
                        .defs
                        .iter()
                        .flatten()
                        .any(|d| d.published == n.text.trim_matches('"') && d.kind == wanted);
                if own {
                    let token = self.token(&Sexp {
                        text: n.text.trim_matches('"').to_owned(),
                        items: vec![],
                        at: n.at,
                    })?;
                    format!("{kind}({token}, {})", self.expr(amount)?.0)
                } else {
                    format!("{kind}({})", self.list(a)?)
                }
            }
            _ => return Err(format!("the allowance `{}`", x.text)),
        })
    }

    // `(as-contract tx-sender)`.
    fn as_contract_sender(&self, g: &Sexp) -> bool {
        g.items.get(1).is_some_and(|b| atom_is(b, "tx-sender")) && g.items.len() == 2
    }
    // `as-contract` (Clarity 1–3) as `as contract with all_assets_unsafe` (D9), read as `how`
    // reads it: exact where the response of the body is propagated, unwrapped or returned.
    fn as_contract(&mut self, g: &Sexp, how: AsContract) -> R<Expr> {
        let [_, body] = g.items.as_slice() else {
            return Err("`as-contract` takes a body".into());
        };
        if self.as_contract_sender(g) {
            self.migration(g, "`(as-contract tx-sender)` written `contract.self`");
            return Ok(("contract.self".into(), POSTFIX));
        }
        let response = self.response(body);
        let never_errs = self.never_errs(body);
        let depth = self.scope.len();
        let (lines, value) = self.value_parts(body)?;
        self.scope.truncate(depth);
        let wrap = |last: String| {
            let mut all = lines.clone();
            all.push(last);
            format!("{ALL_ASSETS} {{\n{}\n}}", all.join("\n"))
        };
        let (text, p) = match how {
            // A response that is never an error: its value, `ok(…)` again where it is read.
            AsContract::Plain | AsContract::Tail if never_errs => (
                format!("ok({}!)", wrap(format!("{}!", paren(value, POSTFIX)))),
                POSTFIX,
            ),
            AsContract::Try if never_errs => (
                format!("{}!", wrap(format!("{}!", paren(value, POSTFIX)))),
                POSTFIX,
            ),
            // A response read gives the body's response under `!` (step 18d): the block is a
            // `Result<Result<T, E>, uint>` (D5 of v0.18), whose `!` never panics here, since
            // nothing exceeds `all_assets_unsafe`.
            AsContract::Plain => (format!("{}!", wrap(value.0)), POSTFIX),
            AsContract::Try => (format!("{}!", wrap(try_of(value))), POSTFIX),
            AsContract::Unwrap(e) => (
                format!("{}!", wrap(format!("{} ?? return {e}", paren(value, OR)))),
                POSTFIX,
            ),
            AsContract::Panic => (
                format!("{}!", wrap(format!("{}!", paren(value, POSTFIX)))),
                POSTFIX,
            ),
            AsContract::Tail => {
                if response == Some(false) {
                    (format!("{}!", wrap(value.0)), POSTFIX)
                } else {
                    let error_uint = self.function.as_ref().is_some_and(|f| f.1);
                    // `(as-contract (ok x))`: the block gives `ok(x)`.
                    let inner = match strip_ok(&value.0) {
                        Some(x) => x,
                        None => try_of(value),
                    };
                    if error_uint {
                        (wrap(inner), PRIMARY)
                    } else {
                        (format!("ok({}!)", wrap(inner)), POSTFIX)
                    }
                }
            }
        };
        self.migration(g, AS_CONTRACT_NOTE);
        self.pending.push(format!("// {MARK}: {AS_CONTRACT_LINE}"));
        Ok((text, p))
    }
    // The statements of a block whose value is read, and that value: `begin` and `let` opened,
    // an assignment or a `require` at the end followed by `true`.
    fn value_parts(&mut self, body: &Sexp) -> R<(Vec<String>, Expr)> {
        let mut out = vec![];
        let mut g = body;
        loop {
            match head(g) {
                "begin" if g.items.len() > 1 => {
                    let xs = args(g);
                    for x in &xs[..xs.len() - 1] {
                        self.statement(&mut out, x, |p| p.stmt(x))?;
                    }
                    g = &xs[xs.len() - 1];
                }
                "let" if g.items.len() > 2 => {
                    out.extend(self.claim(g.at));
                    self.let_bindings(&mut out, &g.items[1])?;
                    let xs = &g.items[2..];
                    for x in &xs[..xs.len() - 1] {
                        self.statement(&mut out, x, |p| p.stmt(x))?;
                    }
                    g = &xs[xs.len() - 1];
                }
                _ => break,
            }
        }
        out.extend(self.claim(g.at));
        let (pre, last) = self.hoist(g)?;
        out.extend(pre);
        let value = if gives_true(&last) {
            out.extend(self.stmt(&last)?);
            ("true".to_owned(), PRIMARY)
        } else {
            self.expr(&last)?
        };
        out.extend(self.claim(end(g)));
        Ok((out, value))
    }
    fn migration(&mut self, g: &Sexp, reason: &str) {
        let name = self.current.clone();
        self.migrations.push(Note {
            line: self.plan.lines.line(g.at),
            lucid_line: 0,
            kind: Kind::Migration,
            definition: name,
            reason: reason.to_owned(),
        });
        // What changed, above the statement that holds it (step 17l); `as-contract` has its own
        // line, which asks for the allowances.
        let line = format!("// {MARK}: {reason}");
        if reason != AS_CONTRACT_NOTE && !self.pending.contains(&line) {
            self.pending.push(line);
        }
    }
    // A principal of the original's deployer that the original writes, kept in a contract
    // imported into a new project (step 22d): noted as a migration, above the statement that
    // holds it.
    fn address(&mut self, g: &Sexp) {
        if !(self.plan.addressed.as_ref()).is_some_and(|(_, at)| at.contains(&g.at)) {
            return;
        }
        self.migrations.push(Note {
            line: self.plan.lines.line(g.at),
            lucid_line: 0,
            kind: Kind::Address,
            definition: self.current.clone(),
            reason: ADDRESS_NOTE.to_owned(),
        });
        let line = format!("// {MARK}: {ADDRESS_NOTE}");
        if !self.pending.contains(&line) {
            self.pending.push(line);
        }
    }

    // Whether a form gives a response, when it is known.
    fn response(&self, g: &Sexp) -> Option<bool> {
        if is_atom(g) {
            return match self.lookup(&g.text) {
                Some((_, _, r)) => *r,
                None if g.text == "none" => Some(false),
                None => None,
            };
        }
        if is_tuple(g) {
            return Some(false);
        }
        let h = head(g);
        let it = &g.items;
        if RESPONSES.contains(&h) {
            return Some(true);
        }
        match h {
            "begin" | "let" => it.last().and_then(|x| self.response(x)),
            // `print` gives its argument (step 18d: `(print (f))` at the top level).
            "print" if it.len() == 2 => self.response(&it[1]),
            "if" if it.len() == 4 => match (self.response(&it[2]), self.response(&it[3])) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            },
            "match" if it.len() >= 5 => {
                let arms: Vec<Option<bool>> = it[3..]
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| !(it.len() == 6 && *k == 1))
                    .map(|(_, x)| self.response(x))
                    .collect();
                if arms.contains(&Some(true)) {
                    Some(true)
                } else if arms.iter().all(|a| *a == Some(false)) {
                    Some(false)
                } else {
                    None
                }
            }
            "contract-call?" => self.called(g),
            "unwrap!" | "unwrap-panic" | "unwrap-err!" | "unwrap-err-panic" | "try!"
            | "default-to" | "as-contract" | "get" | "element-at" | "element-at?" | "fold" => None,
            _ => {
                if let Some(d) = self.plan.def(h) {
                    if let DefKind::Function(v) = d.kind {
                        if let Some(ty) = self.plan.interface.get(h) {
                            return Some(matches!(ty, Ty::Response(..)));
                        }
                        if let Some(t) = self.results.get(h) {
                            return Some(t.starts_with("Result<"));
                        }
                        return (v == "public").then_some(true);
                    }
                }
                if primitive(h) {
                    Some(false)
                } else {
                    None
                }
            }
        }
    }
    // Whether a form gives a response that is never an error (step 17h): its error type is
    // undetermined, `none`, and Clarity 7 refuses `try!` and `match` on it, which Clarity 1
    // admitted. `(ok x)`, a function of the contract or of a contract called whose interface
    // says so, a sequence or a branching whose values are such responses.
    fn never_errs(&self, g: &Sexp) -> bool {
        let it = &g.items;
        match head(g) {
            "ok" => it.len() == 2,
            "begin" | "let" => it.len() > 1 && it.last().is_some_and(|x| self.never_errs(x)),
            "if" => it.len() == 4 && self.never_errs(&it[2]) && self.never_errs(&it[3]),
            "as-contract" => it.len() == 2 && self.never_errs(&it[1]),
            "contract-call?" => {
                let (Some(target), Some(method)) = (it.get(1), it.get(2)) else {
                    return false;
                };
                let key = target.text.trim_start_matches(['\'', '.']);
                (target.text.starts_with(['\'', '.']))
                    && (self.plan.offered.get(key))
                        .is_some_and(|o| o.never_err.contains(&method.text))
            }
            h => {
                self.lookup(h).is_none()
                    && self
                        .plan
                        .def(h)
                        .is_some_and(|d| matches!(d.kind, DefKind::Function(_)))
                    && matches!(self.plan.interface.get(h), Some(Ty::Response(_, e)) if matches!(**e, Ty::No))
            }
        }
    }
    // Whether a `contract-call?` gives a response: a public function does, a method of a trait
    // as the trait says, a read-only function as the interface of its contract says.
    fn called(&self, g: &Sexp) -> Option<bool> {
        let target = &g.items.get(1)?.text;
        let method = &g.items.get(2)?.text;
        if target.starts_with('\'') || target.starts_with('.') {
            let key = target.trim_start_matches(['\'', '.']);
            return self.plan.offered.get(key)?.functions.get(method).copied()?;
        }
        // A trait reference: a parameter typed `<alias>`.
        let i = *self.plan.globals.get(&self.function.as_ref()?.0)?;
        let signature = &self.plan.forms[i].items.get(1)?.items;
        let p = signature
            .iter()
            .skip(1)
            .find(|p| p.items.first().is_some_and(|n| n.text == *target))?;
        let alias = p
            .items
            .get(1)?
            .text
            .trim_start_matches('<')
            .trim_end_matches('>');
        Some(*self.plan.traits.get(alias)?.get(method).unwrap_or(&true))
    }
}

// Whether a form holds no statement: no binding, no assignment, no `asserts!`, no sequence,
// no `as-contract`.
fn flat(g: &Sexp) -> bool {
    let mut found = false;
    walk(g, &mut |s| {
        found |= matches!(
            head(s),
            "let" | "asserts!" | "var-set" | "map-set" | "as-contract"
        ) || (head(s) == "begin" && s.items.len() > 2);
    });
    !found
}
// Whether Lucid writes a form only as statements (D2 of v0.19): an assignment, an assertion, a
// `begin` of several forms, a `let`, or an `and` that holds one.
fn holds_statements(g: &Sexp) -> bool {
    match head(g) {
        "var-set" | "asserts!" => true,
        "begin" | "let" => g.items.len() > 2,
        "and" => args(g).iter().any(holds_statements),
        _ => false,
    }
}
// Whether a form gives `true` whenever it returns: `var-set`, `map-set`, `asserts!`, and an
// `and` of them.
fn always_true(g: &Sexp) -> bool {
    match head(g) {
        "var-set" | "map-set" | "asserts!" => true,
        "and" => g.items.len() > 1 && args(g).iter().all(always_true),
        _ => false,
    }
}
// A form written as statements, its value `true`: an assignment, an assertion, `map-set`, or an
// `and` of them that holds an assignment or an assertion.
fn gives_true(g: &Sexp) -> bool {
    matches!(head(g), "asserts!" | "var-set" | "map-set")
        || (head(g) == "and" && always_true(g) && holds_statements(g))
}
// `(and a… s)` whose last operand only, `s`, holds statements (D2 of v0.19).
fn statements_last(g: &Sexp) -> bool {
    let Some((last, before)) = args(g).split_last().filter(|_| head(g) == "and") else {
        return false;
    };
    !before.is_empty() && holds_statements(last) && !before.iter().any(holds_statements)
}
// The start of an assignment written, `x =` or `x +=`, at which the line of its note stands.
fn assignment(lines: &[String]) -> String {
    let last = lines.last().map_or("", |l| l.as_str());
    last.splitn(3, ' ').take(2).collect::<Vec<_>>().join(" ")
}
// `v?`, in parentheses when `v` binds less tightly or ends with `?` (`x??` reads as the operator
// `??`).
fn try_of(value: Expr) -> String {
    let text = paren(value, POSTFIX);
    if text.ends_with('?') {
        format!("({text})?")
    } else {
        format!("{text}?")
    }
}
// `x` from `ok(x)`.
fn strip_ok(value: &str) -> Option<String> {
    let inner = value.strip_prefix("ok(")?.strip_suffix(')')?;
    // The parentheses must match: `ok(a) + ok(b)` is not `ok(…)`.
    let mut depth = 0i32;
    for c in inner.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            _ => {}
        }
    }
    (depth == 0).then(|| inner.to_owned())
}
// A `;;` comment as a `//` comment, never a doc comment (`///`) nor a `//!`: `;;` and `;;;` are
// `//`, a longer run of `;` as many `/` (a banner).
fn lucid_comment(text: &str) -> String {
    let marks = text.len() - text.trim_start_matches(';').len();
    let body = text[marks..].trim_end();
    let slashes = if marks >= 4 {
        "/".repeat(marks)
    } else {
        "//".into()
    };
    if body.is_empty() {
        slashes
    } else if body.starts_with(['/', '!']) || !body.starts_with(char::is_whitespace) {
        format!("{slashes} {body}")
    } else {
        format!("{slashes}{body}")
    }
}
// A bound of a type: a decimal.
fn bound(n: &Sexp) -> R<String> {
    let d = n.text.strip_prefix('u').unwrap_or(&n.text);
    if !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()) {
        Ok(d.to_owned())
    } else {
        Err(format!("the bound `{}` of a type", n.text))
    }
}
// A value whose evaluation cannot be observed, as the lowering of Lucid decides it (lower.rs,
// `inert`), read on the Clarity: literals, names, keywords, reads, and the forms that cannot
// fail over inert values.
fn inert(g: &Sexp) -> bool {
    if is_atom(g) {
        return true;
    }
    if is_tuple(g) {
        return g.items.chunks(2).all(|c| c.get(1).is_some_and(inert));
    }
    let a = args(g);
    match head(g) {
        "var-get" => true,
        "map-get?" => a.len() == 2 && inert(&a[1]),
        "element-at" | "element-at?" | "get" | "ok" | "err" | "some" | "not" | "<" | "<=" | ">"
        | ">=" | "default-to" | "bit-and" | "bit-or" | "bit-xor" | "xor" | "bit-not"
        | "bit-shift-left" | "bit-shift-right" => a.iter().all(inert),
        "list" => a.iter().all(inert),
        "tuple" => a.iter().all(|f| f.items.get(1).is_some_and(inert)),
        "merge" => a.len() == 2 && (is_tuple(&a[0]) || is_tuple(&a[1])) && a.iter().all(inert),
        "is-eq" => a.len() == 2 && a.iter().all(inert),
        "and" | "or" => !a.is_empty() && a.iter().all(inert),
        _ => false,
    }
}

// ---- Migration of a form kept in Clarity ----

// The edits that write a top-level form of the source in the Clarity 7 of the contract
// written: the constants and the trait aliases under their new names, `block-height` as
// `tenure-height`, `as-contract` as `as-contract?` (Clarity 1–3).
struct Migrate<'m, 'p> {
    pass: &'m mut Pass<'p>,
    edits: Vec<(At, At, String)>,
    notes: Vec<Note>,
}
impl Migrate<'_, '_> {
    fn note(&mut self, g: &Sexp, reason: &str) {
        self.notes.push(Note {
            line: self.pass.plan.lines.line(g.at),
            lucid_line: 0,
            kind: Kind::Migration,
            definition: None,
            reason: reason.to_owned(),
        });
    }
    fn form(&mut self, form: &Sexp) -> R<()> {
        // A binding named like a primitive that the version of the source did not have:
        // Clarity 7 refuses it, and a block keeps the names.
        let version = self.pass.plan.version;
        let mut reserved = None;
        walk(form, &mut |s| {
            for b in bindings(s) {
                if let Some((since, _)) = primitives().get(&b.text) {
                    if *since > version && reserved.is_none() {
                        reserved = Some(b.text.clone());
                    }
                }
            }
        });
        if let Some(b) = reserved {
            return Err(format!(
                "the binding `{b}` is a name that Clarity 7 reserves, in a definition kept in \
                 Clarity"
            ));
        }
        let tail = matches!(
            head(form),
            "define-public" | "define-read-only" | "define-private"
        );
        // The function whose body is migrated: `called` reads the traits of its parameters.
        self.pass.scope.clear();
        self.pass.function = defined(form)
            .filter(|_| tail)
            .map(|(_, name)| (name.to_owned(), false));
        // Code run at deployment: the form itself (step 17h), `(as-contract …)` included; and a
        // trait, whose methods `walk` reads.
        if defined(form).is_none() || head(form) == "define-trait" {
            return self.walk(form, false);
        }
        let n = form.items.len();
        for (k, x) in form.items.iter().enumerate() {
            self.walk(x, tail && k == n - 1)?;
        }
        Ok(())
    }
    fn rename(&mut self, s: &Sexp) {
        let plan = self.pass.plan;
        if let Some(d) = plan.def(&s.text) {
            if d.kind == DefKind::Const && d.published != d.clarity {
                self.edits.push((s.at, end(s), d.published.clone()));
            }
            return;
        }
        if let Some(alias) = s.text.strip_prefix('<').and_then(|x| x.strip_suffix('>')) {
            if let Some((l, ..)) = plan.aliases.get(alias) {
                if l != alias {
                    self.edits.push((s.at, end(s), format!("<{l}>")));
                }
            }
        }
    }
    fn walk(&mut self, g: &Sexp, tail: bool) -> R<()> {
        let version = self.pass.plan.version;
        if is_atom(g) {
            if g.text == "block-height" && version <= 2 {
                self.edits.push((g.at, end(g), "tenure-height".into()));
                self.note(
                    g,
                    "`block-height` (Clarity 1–2) written `tenure-height`: since epoch 3.0 it \
                     reads the tenure height",
                );
                return Ok(());
            }
            let plan = self.pass.plan;
            if (plan.addressed.as_ref()).is_some_and(|(_, at)| at.contains(&g.at)) {
                self.notes.push(Note {
                    line: plan.lines.line(g.at),
                    lucid_line: 0,
                    kind: Kind::Address,
                    definition: None,
                    reason: ADDRESS_NOTE.to_owned(),
                });
            }
            self.rename(g);
            return Ok(());
        }
        if is_tuple(g) {
            for (k, x) in g.items.iter().enumerate() {
                if k % 2 == 1 {
                    self.walk(x, false)?;
                }
            }
            return Ok(());
        }
        let it = &g.items;
        let h = head(g);
        match h {
            "get" if it.len() == 3 => return self.walk(&it[2], false),
            "tuple" => {
                for f in &it[1..] {
                    if let Some(v) = f.items.get(1) {
                        self.walk(v, false)?;
                    }
                }
                return Ok(());
            }
            "contract-call?" if it.len() >= 3 => {
                self.walk(&it[1], false)?;
                for x in &it[3..] {
                    self.walk(x, false)?;
                }
                return Ok(());
            }
            "let" if it.len() > 2 => {
                for b in &it[1].items {
                    if let Some(v) = b.items.get(1) {
                        self.walk(v, false)?;
                    }
                }
                let last = it.len() - 1;
                for (k, x) in it.iter().enumerate().skip(2) {
                    self.walk(x, tail && k == last)?;
                }
                return Ok(());
            }
            "begin" => {
                let last = it.len() - 1;
                for (k, x) in it.iter().enumerate().skip(1) {
                    self.walk(x, tail && k == last)?;
                }
                return Ok(());
            }
            "if" if it.len() == 4 => {
                self.walk(&it[1], false)?;
                self.walk(&it[2], tail)?;
                return self.walk(&it[3], tail);
            }
            "match" if it.len() >= 5 => {
                self.walk(&it[1], false)?;
                self.walk(&it[3], tail)?;
                return self.walk(it.last().expect("a branch"), tail);
            }
            "try!" | "unwrap!" | "unwrap-panic"
                if it.len() >= 2 && head(&it[1]) == "as-contract" && version <= 3 =>
            {
                let x = &it[1];
                if x.items.len() == 2 && !atom_is(&x.items[1], "tx-sender") {
                    // The form replaced whole: the edits inside it are those of `text_of`.
                    let body = self.text_of(&x.items[1])?;
                    let inner = match h {
                        "try!" if self.pass.never_errs(&x.items[1]) => {
                            format!("(unwrap-panic {body})")
                        }
                        "try!" => format!("(try! {body})"),
                        "unwrap-panic" => format!("(unwrap-panic {body})"),
                        _ => format!("(unwrap! {body} {})", self.text_of(&it[2])?),
                    };
                    self.edits.push((
                        g.at,
                        end(g),
                        format!("(unwrap-panic (as-contract? ((with-all-assets-unsafe)) {inner}))"),
                    ));
                    self.note(g, AS_CONTRACT_NOTE);
                    return Ok(());
                }
            }
            // `try!` on a response that is never an error, which Clarity 7 refuses: `unwrap-panic`,
            // which never panics on it (step 17h).
            "try!"
                if it.len() == 2
                    && head(&it[1]) != "as-contract"
                    && self.pass.never_errs(&it[1]) =>
            {
                let body = self.text_of(&it[1])?;
                self.edits
                    .push((g.at, end(g), format!("(unwrap-panic {body})")));
                self.note(g, NEVER_ERRS_NOTE);
                return Ok(());
            }
            "as-contract" if it.len() == 2 && version <= 3 => {
                if atom_is(&it[1], "tx-sender") {
                    self.edits.push((g.at, end(g), "current-contract".into()));
                    self.note(g, "`(as-contract tx-sender)` written `current-contract`");
                    return Ok(());
                }
                let body = self.text_of(&it[1])?;
                let response = self
                    .pass
                    .response(&it[1])
                    .unwrap_or_else(|| head(&it[1]) == "contract-call?");
                let unsafe_ = "(with-all-assets-unsafe)";
                let text = if self.pass.never_errs(&it[1]) {
                    // A response that is never an error: its value, `(ok …)` again.
                    format!("(ok (unwrap-panic (as-contract? ({unsafe_}) (unwrap-panic {body}))))")
                } else if !response {
                    format!("(unwrap-panic (as-contract? ({unsafe_}) {body}))")
                } else if tail {
                    format!("(ok (unwrap-panic (as-contract? ({unsafe_}) (try! {body}))))")
                } else {
                    // The response read: carried out of `as-contract?` in an optional, which
                    // Clarity 7 admits as the value of its body, as Lucid lowers it (D5 of
                    // v0.18).
                    format!(
                        "(unwrap-panic (unwrap-panic (as-contract? ({unsafe_}) (some {body}))))"
                    )
                };
                self.edits.push((g.at, end(g), text));
                self.note(g, AS_CONTRACT_NOTE);
                return Ok(());
            }
            _ => {}
        }
        // Every item, the name applied included: neither a constant nor a trait alias.
        // `(define-trait n ((method (args) result)))`: the names of the methods stay, and a
        // method declared again further on keeps its last declaration alone.
        if h == "define-trait" {
            let methods = it.get(2).map_or(&[][..], |m| &m.items);
            for (k, m) in methods.iter().enumerate() {
                if let Some(reason) = declared_again(version, methods, k) {
                    self.edits.push((m.at, end(m), String::new()));
                    self.note(m, &reason);
                    continue;
                }
                for x in m.items.iter().skip(1) {
                    self.walk(x, false)?;
                }
            }
            return Ok(());
        }
        for x in it {
            self.walk(x, false)?;
        }
        Ok(())
    }
    // The text of a form with the edits inside it applied, those edits taken.
    fn text_of(&mut self, g: &Sexp) -> R<String> {
        let mut inner = Migrate {
            pass: &mut *self.pass,
            edits: vec![],
            notes: vec![],
        };
        inner.walk(g, false)?;
        let Migrate { edits, notes, .. } = inner;
        self.notes.extend(notes);
        let mut text = g.text.clone();
        let mut edits = edits;
        edits.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (s, e, rep) in edits {
            text.replace_range(s - g.at..e - g.at, &rep);
        }
        Ok(text)
    }
}

// ---- Compiling the Lucid written ----

struct Compiled {
    // Whether the parser accepts the text.
    parsed: bool,
    // The errors, by their offset in the text, with their code, and those of the type checker,
    // which the lowering holds back while it fails.
    errors: Vec<(At, String, Option<&'static str>)>,
    type_errors: Vec<(At, String, Option<&'static str>)>,
    values: BTreeMap<String, Ty>,
    // The interface that the type checker infers: what the contract publishes.
    published: Value,
    clarity: Option<String>,
    // The integer literals with the suffix `u`, by their range, and those the type checker
    // infers `uint` when written without it.
    literals: Vec<(At, At, String)>,
    uints: BTreeSet<At>,
}
const ROOT: &str = "/lucid-import";
// The stages of Lucid on the text written, Clarinet apart, against the dependencies given.
fn compile(plan: &Plan, text: &str) -> Result<Compiled, Refusal> {
    let mut modules = modules::Modules::default();
    let path = PathBuf::from(format!("{ROOT}/src/{}.luc", plan.label));
    modules.sources.open(&path, text);
    let mut deps = vec![];
    for d in plan.input.dependencies {
        if names::provided(&d.name).is_some() {
            continue;
        }
        let file = PathBuf::from(format!("{ROOT}/deps/{}.clar", d.name));
        modules.sources.open(&file, d.source.as_str());
        // A contract of the project without `.json` is deployed as those of the build; a deployed
        // one has its version.
        let beside = file.with_extension("json");
        let json = match &d.interface {
            Some(json) => Some(json.clone()),
            None if names::contract_id(&d.name) => {
                Some(json!({ "epoch": "Epoch21", "clarity_version": "Clarity2" }))
            }
            None => None,
        };
        if let Some(json) = json {
            modules.sources.open(&beside, json.to_string());
        }
        deps.push((d.name.clone(), file));
    }
    let located = |d: &Diagnostic| -> (At, String, Option<&'static str>) {
        let at = d.location.as_ref().map_or(usize::MAX, |l| l.start.offset);
        (at, d.message.clone(), d.code)
    };
    let parsed = match Parsed::load(
        path.clone(),
        Some(plan.input.name.to_owned()),
        &mut modules,
        Stage::Cli,
    ) {
        Ok(p) => p,
        Err(failure) => {
            return Ok(Compiled {
                parsed: false,
                errors: failure.0.iter().map(located).collect(),
                type_errors: vec![],
                values: BTreeMap::new(),
                published: Value::Null,
                clarity: None,
                literals: vec![],
                uints: BTreeSet::new(),
            })
        }
    };
    let analysed =
        analysis::analyse(vec![parsed], &[], &deps, 7, None, &modules.sources).map_err(|f| {
            let m = f.0.first().map_or(String::new(), |d| d.message.clone());
            refusal(None, format!("the dependencies: {m}"))
        })?;
    let a = analysed.into_iter().next().expect("one contract");
    let mut literals = vec![];
    let mut uints = BTreeSet::new();
    for d in &a.module.decls {
        each_expr(&d.kind, &mut |e| {
            // The parser reads `10u` as `u10`, and `10` as `10`.
            if let crate::ast::ExprKind::Literal(t) = &e.kind {
                let digits = |d: &str| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit());
                if t.strip_prefix('u').is_some_and(digits) {
                    literals.push((e.at, e.end, t.clone()));
                } else if digits(t) && a.typed.uint(e) {
                    uints.insert(e.at);
                }
            }
        });
    }
    Ok(Compiled {
        parsed: true,
        errors: a.errors.iter().map(located).collect(),
        type_errors: a
            .typed
            .errors
            .iter()
            .map(|d| (d.at, d.message.clone(), d.code))
            .collect(),
        values: a.typed.values.clone(),
        published: a.typed.interface.clone(),
        clarity: a.built.map(|b| b.program.text),
        literals,
        uints,
    })
}
// Every expression of a declaration.
fn each_expr<'e>(d: &'e crate::ast::DeclKind, f: &mut dyn FnMut(&'e crate::ast::Expr)) {
    use crate::ast::DeclKind::*;
    match d {
        Const(_, _, e) | State(_, _, e) | Ft(_, Some(e)) => crate::lint::visit(e, f),
        Fn(.., body) | Init(body) => crate::lint::visit_block(body, f),
        _ => {}
    }
}
// D10: each literal `5u` written `5` where the type checker infers it a `uint`, when the
// Clarity compiled stays the same. Every literal is first written without its suffix; where the
// type checker refuses that text, the declaration of the error keeps its suffixes (then every
// constant, whose type its uses read), until it accepts it.
fn literals(plan: &Plan, written: &Written, compiled: &Compiled) -> String {
    let text = &written.text;
    let max = i128::MAX as u128;
    let mut candidates: Vec<(At, At)> = compiled
        .literals
        .iter()
        .filter(|(at, e, t)| {
            *e > *at
                && text[..*e].ends_with('u')
                && t.trim_start_matches('u')
                    .parse::<u128>()
                    .is_ok_and(|v| v <= max)
        })
        .map(|(at, e, _)| (*at, *e))
        .collect();
    candidates.sort();
    // The text without the suffix of `chosen`.
    let strip = |chosen: &[(At, At)]| -> String {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for (_, e) in chosen {
            out.push_str(&text[last..e - 1]);
            last = *e;
        }
        out.push_str(&text[last..]);
        out
    };
    let decl_of = |at: At| written.decls.iter().position(|d| d.at <= at && at < d.end);
    let constants: BTreeSet<usize> = written
        .decls
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            d.forms.iter().any(|&i| {
                plan.defs[i]
                    .as_ref()
                    .is_some_and(|x| x.kind == DefKind::Const)
            })
        })
        .map(|(k, _)| k)
        .collect();
    let mut kept: BTreeSet<usize> = BTreeSet::new();
    let mut constants_kept = false;
    for _ in 0..16 {
        let chosen: Vec<(At, At)> = candidates
            .iter()
            .filter(|(at, _)| decl_of(*at).is_none_or(|d| !kept.contains(&d)))
            .copied()
            .collect();
        if chosen.is_empty() {
            return text.clone();
        }
        let removed: Vec<At> = chosen.iter().map(|(_, e)| e - 1).collect();
        let Ok(read) = compile(plan, &strip(&chosen)) else {
            return text.clone();
        };
        if read.errors.is_empty() {
            let variant = |at: At| at - removed.partition_point(|&r| r < at);
            let uints: Vec<(At, At)> = chosen
                .iter()
                .filter(|(at, _)| read.uints.contains(&variant(*at)))
                .copied()
                .collect();
            if uints.is_empty() {
                return text.clone();
            }
            let final_text = strip(&uints);
            return match compile(plan, &final_text) {
                Ok(again) if again.errors.is_empty() && again.clarity == compiled.clarity => {
                    final_text
                }
                _ => text.clone(),
            };
        }
        let original = |at: At| {
            let mut o = at;
            for &r in &removed {
                if r <= o {
                    o += 1;
                } else {
                    break;
                }
            }
            o
        };
        let before = kept.len();
        for (at, ..) in &read.errors {
            if let Some(d) = decl_of(original(*at)) {
                kept.insert(d);
            }
        }
        if kept.len() == before {
            if constants_kept {
                return text.clone();
            }
            kept.extend(&constants);
            constants_kept = true;
        }
    }
    text.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn imported(src: &str, version: u8, keep_names: bool) -> Result<Imported, Refusal> {
        import(&Input {
            source: src,
            version,
            name: "sample",
            interface: None,
            dependencies: &[],
            keep_names,
            deployer: None,
        })
    }
    // The Lucid of a source, its body only: the lines inside `contract … { … }`, unindented.
    fn lucid(src: &str, version: u8) -> String {
        let out = imported(src, version, false).unwrap_or_else(|r| panic!("{src}: {r:?}"));
        out.lucid
    }

    #[test]
    fn a_whole_source_is_read_with_its_comments_and_its_tuples_split() {
        let src = ";; head\n(define-constant A {a:u1,b: u2, c :(list u1)}) ;; tail\n(f \"a;;b\")";
        let read = Lexer::clarity_source(src).expect("read");
        assert_eq!(read.forms.len(), 2);
        let tuple = &read.forms[0].items[2];
        let items: Vec<&str> = tuple.items.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(items, ["a", "u1", "b", "u2", "c", "(list u1)"]);
        let comments: Vec<&str> = read.comments.iter().map(|&(a, e)| &src[a..e]).collect();
        assert_eq!(comments, [";; head", ";; tail"]);
        assert_eq!(read.forms[1].items[1].text, "\"a;;b\"");
        // A `clarity` block is read as before: `a:` and `u1,` stay words.
        let block = Lexer::new("{a:u1,b: u2}}").native_forms(0).expect("read");
        let words: Vec<&str> = block[0].items.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(words, ["a:u1,b:", "u2"]);
        // An unclosed form is an error at its start.
        assert!(Lexer::clarity_source("(define-data-var x uint u0").is_err());
    }

    // A `clarity` block that keeps the lines of the original gives the line of the original of
    // each of its lines (step 23d); one whose migration joins two lines gives none.
    #[test]
    fn a_block_gives_the_lines_of_the_original_while_it_keeps_them() {
        let src = "(define-data-var n uint u0)\n;; Kept.\n(define-read-only (h)\n  \
                   (+ (let ((a u1)) a)\n     u1))\n(define-public (g) (ok (var-get n)))\n";
        let found = imported(src, 2, false).expect("imported");
        let lines: Vec<&str> = found.lucid.lines().collect();
        let open = lines
            .iter()
            .position(|l| l.trim() == "clarity {")
            .expect("a block")
            + 1;
        assert_eq!(found.blocks.len(), 1, "{}", found.lucid);
        // Line `open + 1` of the Lucid is the first of the block, `(define-read-only (h)`.
        for (k, line) in [(1, 3), (2, 4), (3, 5)] {
            assert_eq!(found.original_line(open + k), Some(line), "{}", found.lucid);
            let original = src.lines().nth(line - 1).unwrap();
            assert_eq!(lines[open + k - 1].trim(), original.trim());
        }
        // `clarity {`, its `}` and the Lucid around them are no line of the original.
        for lucid in [1, open, open + 4, lines.len()] {
            assert_eq!(found.original_line(lucid), None, "line {lucid}");
        }
        // `(try! (as-contract` and the line after it are written on one line.
        let joined = "(define-data-var n uint u0)\n(define-public (pay)\n  (begin\n    \
                      (var-set n (+ (let ((a u1)) a) u1))\n    (try! (as-contract\n      \
                      (stx-transfer? u1 tx-sender tx-sender)))\n    (ok (var-get n))))\n";
        let found = imported(joined, 2, false).expect("imported");
        assert!(found.lucid.contains("clarity {"), "{}", found.lucid);
        assert_eq!(found.blocks, []);
    }

    #[test]
    fn the_constants_take_the_spelling_of_lucid_or_keep_their_name() {
        let src = "(define-constant err-not-found (err u404))\n(define-constant MAX u3)\n\
                   (define-read-only (f) (if true err-not-found (ok MAX)))";
        let out = lucid(src, 2);
        assert!(out.contains("const ERR_NOT_FOUND = err(404);"), "{out}");
        assert!(out.contains("const MAX = 3;"), "{out}");
        let kept = imported(src, 2, true).expect("imported").lucid;
        assert!(kept.contains("@name(\"err-not-found\") const ERR_NOT_FOUND = err(404);"));
        assert!(kept.contains("const MAX = 3;"), "{kept}");
        // Two constants that the spelling would merge stay apart: the one renamed keeps its
        // name through `@name` (step 17h).
        let both = lucid(
            "(define-constant err-x u1)\n(define-constant ERR_X u2)\n(define-read-only (f) (+ err-x ERR_X))",
            2,
        );
        assert!(
            both.contains("@name(\"err-x\") const ERR_X_2 = 1"),
            "{both}"
        );
        assert!(both.contains("ERR_X_2 + ERR_X"), "{both}");
    }

    // A name is uppercased whole, each `-` written `_`, its words left alone (step 19a: a name
    // with a separator too, `T_atALEX` no longer split at the change of case); one whose spelling
    // another constant takes keeps its name through `@name`, and the import lists each (step
    // 17h).
    #[test]
    fn a_constant_is_uppercased_whole() {
        let src = "(define-constant sBTC 'SP000000000000000000002Q6VF78)\n\
                   (define-constant stSTXbtc u2)\n(define-constant zUSDC u3)\n\
                   (define-constant err-owner-only (err u100))\n(define-constant SBTC u5)\n\
                   (define-constant s-btc u6)\n(define-constant S_BTC u7)\n\
                   (define-constant T_atALEX u8)\n(define-constant err-notOwner-x u9)\n\
                   (define-read-only (f) (+ stSTXbtc zUSDC SBTC s-btc S_BTC T_atALEX err-notOwner-x))";
        let found = imported(src, 2, false).expect("imported");
        let out = &found.lucid;
        for written in [
            "@name(\"sBTC\") const SBTC_2 = 'SP000000000000000000002Q6VF78;",
            "const STSTXBTC = 2;",
            "const ZUSDC = 3;",
            "const ERR_OWNER_ONLY = err(100u);",
            "const SBTC = 5;",
            "@name(\"s-btc\") const S_BTC_2 = 6;",
            "const S_BTC = 7;",
            "STSTXBTC + ZUSDC + SBTC + S_BTC_2 + S_BTC + T_ATALEX + ERR_NOTOWNER_X",
            // A rename beyond each `-` written `_` says the name in the original, at its
            // declaration; `err-owner-only` follows the rule of Naming (step 17l).
            "    // stSTXbtc in the original\n    const STSTXBTC = 2;",
            "    // zUSDC in the original\n    const ZUSDC = 3;",
            "    // T_atALEX in the original\n    const T_ATALEX = 8;",
            "    // err-notOwner-x in the original\n    const ERR_NOTOWNER_X = 9;",
        ] {
            assert!(out.contains(written), "{written}\n{out}");
        }
        assert_eq!(out.matches("in the original").count(), 4, "{out}");
        assert!(renamed("T_atALEX", "T_ATALEX") && renamed("sBTC", "SBTC"));
        assert!(!renamed("err-x", "ERR_X") && !renamed("ERR-X", "ERR_X") && !renamed("X", "X"));
        let constant =
            |clarity: &str, lucid: &str, published: &str, taken: Option<&str>| Constant {
                clarity: clarity.into(),
                lucid: lucid.into(),
                published: published.into(),
                taken: taken.map(str::to_owned),
            };
        assert_eq!(
            found.constants,
            [
                constant("sBTC", "SBTC_2", "sBTC", Some("SBTC")),
                constant("stSTXbtc", "STSTXBTC", "STSTXBTC", None),
                constant("zUSDC", "ZUSDC", "ZUSDC", None),
                constant("err-owner-only", "ERR_OWNER_ONLY", "ERR_OWNER_ONLY", None),
                constant("s-btc", "S_BTC_2", "s-btc", Some("S_BTC")),
                constant("T_atALEX", "T_ATALEX", "T_ATALEX", None),
                constant("err-notOwner-x", "ERR_NOTOWNER_X", "ERR_NOTOWNER_X", None),
            ]
        );
        // What uppercasing does not make a constant is converted word by word.
        assert_eq!(constant_of("err--x"), "ERR_X");
        assert_eq!(constant_of("max-"), "MAX");
        // `--keep-names`: every constant keeps its name, nothing is listed.
        let kept = imported(src, 2, true).expect("imported");
        assert!(
            kept.lucid.contains("@name(\"sBTC\") const SBTC_2"),
            "{}",
            kept.lucid
        );
        assert!(
            kept.lucid
                .contains("@name(\"stSTXbtc\") const STSTXBTC = 2;"),
            "{}",
            kept.lucid
        );
        assert!(kept.constants.is_empty());
    }

    #[test]
    fn the_published_names_are_kept_and_the_bindings_renamed() {
        let out = lucid(
            "(define-data-var lastId uint u0)\n\
             (define-read-only (getIt (newValue uint) (memo_ (optional (buff 2)))) (+ newValue (var-get lastId)))\n\
             (define-read-only (roots) (let ((block u1) (contract u2) (tx-sender-copy tx-sender)) (+ block contract)))\n\
             (define-read-only (fields) (get L {L: u1, low: u2}))",
            2,
        );
        assert!(
            out.contains("@name(\"lastId\") state last_id: uint = 0;"),
            "{out}"
        );
        assert!(out.contains(
            "@name(\"getIt\") readonly fn get_it(@name(\"newValue\") new_value: uint, _memo: Buff<2>?): uint"
        ), "{out}");
        assert!(out.contains("let block_value = 1;"), "{out}");
        assert!(out.contains("let contract_value = 2;"), "{out}");
        assert!(out.contains("{ L: 1u, low: 2u }.L"), "{out}");
        assert_eq!(label_of("zonefile-resolver"), "ZonefileResolver");
        assert_eq!(label_of("BNS-V2"), "BnsV2");
        assert_eq!(label_of("a-b-c"), "AbC");
        assert_eq!(label_of("1x"), "C1x");
    }

    #[test]
    fn a_literal_keeps_its_suffix_unless_the_type_checker_infers_a_uint() {
        let out = lucid(
            "(define-constant UNUSED u5)\n(define-data-var total uint u0)\n\
             (define-read-only (next) (+ (var-get total) u1))\n\
             (define-read-only (pair) (list (> u2 u1) (< 3 4)))\n\
             (define-read-only (big) u340282366920938463463374607431768211455)",
            2,
        );
        assert!(out.contains("const UNUSED = 5u;"), "{out}");
        assert!(out.contains("state total: uint = 0;"), "{out}");
        assert!(out.contains("return total + 1;"), "{out}");
        // Two literals compared: nothing makes them `uint`.
        assert!(out.contains("[2u > 1u, 3 < 4]"), "{out}");
        assert!(
            out.contains("return 340282366920938463463374607431768211455u;"),
            "{out}"
        );
    }

    #[test]
    fn the_comments_stand_before_their_declaration_or_their_statement() {
        assert_eq!(lucid_comment(";; text"), "// text");
        assert_eq!(lucid_comment(";;text"), "// text");
        assert_eq!(lucid_comment(";;; text"), "// text");
        assert_eq!(lucid_comment(";;;;;;"), "//////");
        assert_eq!(lucid_comment(";;/ x"), "// / x");
        assert_eq!(lucid_comment(";;! x"), "// ! x");
        assert_eq!(lucid_comment(";;"), "//");
        let out = lucid(
            ";; File.\n\n;; The total.\n(define-data-var total uint u0) ;; zero\n\
             (define-public (add (n uint))\n  ;; read\n  (let ((t (var-get total)))\n    \
             ;; write\n    (var-set total (+ t n))\n    (ok true)))\n;; end\n",
            2,
        );
        let expected = "// File.\ncontract Sample {\n    // The total.\n    state total: uint = 0; // zero\n\n    \
                        public fn add(n: uint): Result<bool, uint> {\n        // read\n        let t = total;\n        \
                        // write\n        total = t + n;\n        return ok(true);\n    }\n    // end\n}\n";
        assert_eq!(out, expected);
        let kept = imported(
            ";; a\n(define-data-var x uint u0)\n(var-set x u1) ;; b",
            2,
            false,
        )
        .expect("imported");
        assert_eq!(kept.comments, (2, 2));
    }

    #[test]
    fn what_lucid_cannot_write_stays_clarity_migrated_to_clarity_7() {
        // The code run at deployment, which a constant declared after it reads.
        let src = "(define-constant owner tx-sender)\n(define-map m uint principal)\n\
                   (map-set m u1 owner)\n(map-set m u2 owner)\n\
                   (define-constant first (map-get? m u1))\n\
                   (define-read-only (h) (+ u1 (let ((a block-height)) a)))\n\
                   (define-read-only (get-owner) (map-get? m u1))";
        let out = imported(src, 1, false).expect("imported");
        assert!(out.lucid.contains(
            "    // lucidc import: code run at deployment: the value of `first`, declared after it, reads the state (`map-get?`); `init` runs after every declaration\n    \
             clarity {\n        (map-set m u1 OWNER)\n        (map-set m u2 OWNER)\n    }"
        ), "{}", out.lucid);
        assert!(
            out.lucid
                .contains("(define-read-only (h) (+ u1 (let ((a tenure-height)) a)))"),
            "{}",
            out.lucid
        );
        assert!(out.lucid.contains("return m[1];"), "{}", out.lucid);
        // `as-contract` and `block-height` inside it, migrated together.
        let nested = imported(
            "(define-public (g) (begin (print (+ u1 (let ((a u1)) a))) \
             (try! (as-contract (stx-transfer? block-height tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5))) \
             (ok true)))",
            2,
            false,
        )
        .expect("imported");
        assert!(nested.lucid.contains(
            "(unwrap-panic (as-contract? ((with-all-assets-unsafe)) (try! (stx-transfer? tenure-height tx-sender"
        ), "{}", nested.lucid);
        let kinds: Vec<(usize, Kind)> = out.notes.iter().map(|n| (n.line, n.kind)).collect();
        assert_eq!(
            kinds,
            [
                (3, Kind::Clarity),
                (4, Kind::Clarity),
                (6, Kind::Clarity),
                (6, Kind::Migration)
            ]
        );
    }

    // Step 18d: the code run at deployment in one `init` at the place of its first form, each
    // form a statement in the order of the source, its comments before it; or all of it in
    // blocks at its place, with the reason, when a definition written after it would see it run
    // later, or when one form has no Lucid form.
    #[test]
    fn the_code_run_at_deployment_is_written_in_init() {
        let src = "(define-fungible-token t)\n(define-data-var n uint u0)\n\
                   ;; first\n(ft-mint? t u5 tx-sender) ;; unchecked\n\
                   (define-private (f) (begin (asserts! (< (var-get n) u5) (err u4)) (ok true)))\n\
                   (let ((a u1)) (print a))\n(begin (var-set n u2) (f))\n\
                   (define-constant c (+ u1 u2))\n\
                   (let ((a u2)) (try! (f)) (asserts! (> a u1) (err u3)) (print (f)))\n\
                   (define-read-only (get-n) (var-get n))";
        let out = imported(src, 2, false).expect("imported");
        // At the place of the first form: after `n`, before `f`.
        let (before, rest) = out.lucid.split_once("    init {\n").expect("an init");
        assert!(
            before.ends_with("    state n: uint = 0;\n\n"),
            "{}",
            out.lucid
        );
        let (body, after) = rest.split_once("    }\n").expect("its end");
        assert_eq!(
            body,
            "        // first\n        let _ = t.mint(5, tx.sender); // unchecked\n        \
             let a = 1u;\n        print(a);\n        n = 2;\n        let _ = f();\n        \
             let a_2 = 2u;\n        f()?;\n        require(a_2 > 1u, err(3u));\n        \
             let _ = print(f());\n",
            "{}",
            out.lucid
        );
        assert!(after.starts_with("\n    private fn f()"), "{}", out.lucid);
        assert!(out
            .lucid
            .contains("const C = 1u + 2u;\n\n    readonly fn get_n()"));
        assert_eq!((out.init, out.notes.len()), (4, 0));
        // A definition written after the code that reads the state, prints or calls: blocks.
        for (value, what) in [
            ("(var-get n)", "reads the state (`var-get`)"),
            ("(print u1)", "prints"),
            ("(f)", "calls `f`"),
            ("(fold g (list u1) u0)", "calls `g`"),
        ] {
            let src = format!(
                "(define-data-var n uint u0)\n(define-private (f) u1)\n\
                 (define-private (g (x uint) (y uint)) (+ x y))\n(var-set n u1)\n\
                 (define-constant c {value})\n(var-set n u2)"
            );
            let out = imported(&src, 2, false).expect("imported");
            let reason = format!(
                "code run at deployment: the value of `c`, declared after it, {what}; `init` runs \
                 after every declaration"
            );
            assert!(!out.lucid.contains("init {"), "{}", out.lucid);
            assert_eq!(out.init, 0);
            let lines: Vec<(usize, &str)> = (out.notes.iter())
                .map(|n| (n.line, n.reason.as_str()))
                .collect();
            assert_eq!(lines, [(4, reason.as_str()), (6, reason.as_str())]);
        }
        // A form that Lucid cannot write: all of the code in blocks, each at its place.
        let out = imported(
            "(define-data-var n uint u0)\n(var-set n u1)\n(define-read-only (g) u1)\n\
             (print (+ u1 (let ((a u2)) a)))\n(var-set n u3)",
            2,
            false,
        )
        .expect("imported");
        let reason = "code run at deployment: line 4: `let` in an expression: Lucid has no block \
                      expression";
        assert!(
            out.lucid.contains(&format!(
                "    // lucidc import: {reason}\n    clarity {{\n        (var-set n u1)\n    }}"
            )),
            "{}",
            out.lucid
        );
        assert!(out
            .lucid
            .contains("(print (+ u1 (let ((a u2)) a)))\n        (var-set n u3)"));
        assert_eq!(out.notes.len(), 3);
        // What lucidc refuses in `init`: in blocks; refused if Clarity 7 refuses it too.
        let out = imported(
            "(define-map m uint (response uint uint))\n(map-set m u1 (ok u1))\n\
             (print (unwrap-panic (map-get? m u1)))",
            2,
            false,
        )
        .expect("imported");
        assert!(
            (out.notes[0].reason).starts_with(
                "code run at deployment: lucidc refuses it in `init`: ignored response"
            ),
            "{:?}",
            out.notes
        );
        let refused =
            imported("(define-public (g) (ok u1))\n(try! (g))", 2, false).expect_err("refused");
        assert_eq!(refused.line, Some(2));
        assert!(refused.reason.starts_with("Clarity 7 refuses this Clarity"));
        // A function named `init`, called there.
        let out = lucid(
            "(define-data-var n uint u0)\n\
             (define-public (init) (begin (asserts! (is-eq (var-get n) u0) (err u1)) (ok true)))\n\
             (init)",
            2,
        );
        assert!(
            out.contains("    public fn init(): Result<bool, uint> {"),
            "{out}"
        );
        assert!(
            out.contains("    init {\n        let _ = init();\n    }"),
            "{out}"
        );
    }

    #[test]
    fn what_clarity_7_cannot_say_refuses_the_import() {
        for (src, version, why) in [
            ("(define-read-only (f) (at-block 0x00 u1))", 2, "`at-block`"),
            (
                "(define-read-only (f) (get-block-info? time u1))",
                2,
                "`get-block-info?`",
            ),
            (
                "(define-public (f) (as-contract? ((with-stacking u1)) true))",
                4,
                "`with-stacking`",
            ),
            (
                "(define-private (len) u1)",
                1,
                "`len` is the name of a Clarity primitive",
            ),
            (
                "(define-data-var a uint u0)\n(define-public (f (a uint)) (ok a))",
                2,
                "the parameter `a`",
            ),
            (
                "(define-constant a u0)\n(define-read-only (f) (let ((a u1)) a))",
                2,
                "the binding `a`",
            ),
            ("(define-read-only (f) u1", 2, "is not read as Clarity"),
            ("(define-read-only (f) u1)", 9, "Clarity 9 does not exist"),
        ] {
            let refused = imported(src, version, false).expect_err(src);
            assert!(refused.reason.contains(why), "{src}: {}", refused.reason);
        }
    }

    #[test]
    fn the_return_types_come_from_the_interface_or_from_the_type_checker() {
        let src = "(define-read-only (never-fails) (ok true))\n\
                   (define-read-only (pair) {a: u1, b: (list 2 3)})\n\
                   (define-public (call) (contract-call? .other get-it u1))";
        // An interface as Clarinet writes one: the error side that the body never builds is
        // `none`, written `uint`.
        let interface = json!({ "functions": [
            { "name": "never-fails", "access": "read_only", "args": [],
              "outputs": { "type": { "response": { "ok": "bool", "error": "none" } } } },
            { "name": "pair", "access": "read_only", "args": [],
              "outputs": { "type": { "tuple": [
                  { "name": "a", "type": "uint128" },
                  { "name": "b", "type": { "list": { "type": "int128", "length": 2 } } } ] } } },
            { "name": "call", "access": "public", "args": [],
              "outputs": { "type": { "response": { "ok": "uint128", "error": "uint128" } } } } ] });
        let other = Dependency {
            name: "other".into(),
            source: "(define-public (get-it (n uint)) (ok n))".into(),
            interface: Some(json!({ "functions": [
                { "name": "get-it", "access": "public",
                  "args": [{ "name": "n", "type": "uint128" }],
                  "outputs": { "type": { "response": { "ok": "uint128", "error": "none" } } } } ] })),
        };
        let with = |interface: Option<&Value>, deps: &[Dependency]| {
            import(&Input {
                source: src,
                version: 2,
                name: "sample",
                interface,
                dependencies: deps,
                keep_names: false,
                deployer: None,
            })
            .expect("imported")
        };
        let given = with(Some(&interface), std::slice::from_ref(&other));
        assert!(given
            .lucid
            .contains("readonly fn never_fails(): Result<bool, uint> {"));
        assert!(given
            .lucid
            .contains("readonly fn pair(): { a: uint, b: List<int, 2> } {"));
        assert!(given
            .lucid
            .contains("public fn call(): Result<uint, uint> {"));
        assert!(given.notes.is_empty());
        // Without the interface, the type checker infers the same types, the call typed by the
        // interface of the contract called.
        let inferred = with(None, std::slice::from_ref(&other));
        assert_eq!(inferred.lucid, given.lucid);
        // A call that nothing types: the function is kept in Clarity, with the reason.
        let alone = with(
            None,
            &[Dependency {
                interface: None,
                ..other
            }],
        );
        assert_eq!(alone.notes.len(), 1, "{:?}", alone.notes);
        assert_eq!(alone.notes[0].definition.as_deref(), Some("call"));
        assert!(alone.notes[0].reason.starts_with("return type:"));
    }

    #[test]
    fn as_contract_is_written_exactly_where_its_response_is_propagated_or_read() {
        let w = "'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5";
        let out = lucid(
            &format!(
                "(define-public (a) (begin (try! (as-contract (stx-transfer? u1 tx-sender {w}))) (ok true)))\n\
                 (define-public (b) (as-contract (stx-transfer? u1 tx-sender {w})))\n\
                 (define-public (c) (ok (is-ok (as-contract (stx-transfer? u1 tx-sender {w})))))"
            ),
            2,
        );
        let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            out.contains(&format!(
                "as contract with all_assets_unsafe {{ stx.transfer(1, tx.sender, {w})? }}!;"
            )),
            "{out}"
        );
        assert!(
            out.contains(&format!(
                "return as contract with all_assets_unsafe {{ stx.transfer(1, tx.sender, {w})? }};"
            )),
            "{out}"
        );
        assert!(out.contains("// lucidc import: was `as-contract`"), "{out}");
        // Read (step 18d): the block gives the body's response, under a `!` that never panics.
        assert!(
            out.contains(&format!(
                "return ok( as contract with all_assets_unsafe {{ stx.transfer(1, tx.sender, {w}) }}!.is_ok(), );"
            )),
            "{out}"
        );
        // In a block, kept for another reason, carried out of `as-contract?` in an optional.
        let block = lucid(
            &format!(
                "(define-public (d) (ok (+ u1 (let ((a u1)) (if (is-ok (as-contract (stx-transfer? u1 tx-sender {w}))) a u0)))))"
            ),
            2,
        );
        assert!(
            block.contains(&format!(
                "(unwrap-panic (unwrap-panic (as-contract? ((with-all-assets-unsafe)) (some (stx-transfer? u1 tx-sender {w})))))"
            )),
            "{block}"
        );
    }
    // Step 17e: in a contract imported from its id, a contract of its deployer is named by its
    // id, a trait of one too, and the contract itself stays `.name`; the lines do not move.
    #[test]
    fn a_contract_of_the_deployer_is_named_by_its_id() {
        let d = "ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG";
        let src = "(use-trait reader .traits.reader)\n\
                   (define-read-only (price) (contract-call? .feed get-price))\n\
                   (define-read-only (is-pool (p principal)) (is-eq p .pool))\n\
                   (define-read-only (is-self (p principal)) (is-eq p .sample))\n\
                   (define-public (read (r <reader>)) (contract-call? r read u1))";
        let feed = Dependency {
            name: format!("{d}.feed"),
            source: "(define-read-only (get-price) (ok u1))".into(),
            interface: Some(json!({ "functions": [
                { "name": "get-price", "access": "read_only", "args": [],
                  "outputs": { "type": { "response": { "ok": "uint128", "error": "none" } } } } ] })),
        };
        let traits = Dependency {
            name: format!("{d}.traits"),
            source: "(define-trait reader ((read (uint) (response uint uint))))".into(),
            interface: None,
        };
        assert_eq!(
            of_deployer(src, d, "sample").0,
            src.replace(".traits", &format!("'{d}.traits"))
                .replace(".feed", &format!("'{d}.feed"))
                .replace(".pool", &format!("'{d}.pool"))
        );
        let out = import(&Input {
            source: src,
            version: 2,
            name: "sample",
            interface: None,
            dependencies: &[feed, traits],
            keep_names: false,
            deployer: Some(d),
        })
        .expect("imported");
        for text in [
            format!("import {{ reader as Reader }} from '{d}.traits;"),
            format!("return '{d}.feed.get_price();"),
            format!("return p == '{d}.pool;"),
            "return p == .sample;".to_owned(),
        ] {
            assert!(out.lucid.contains(&text), "{text}\n{}", out.lucid);
        }
        assert!(out.notes.is_empty(), "{:?}", out.notes);
        assert_eq!(out.definitions, 4);
    }

    // Step 22d: imported from its id into a new project, each principal of its deployer that the
    // original writes is noted, at its line, above the statement that holds it, in Lucid and in a
    // `clarity` block: a standard principal, a contract called, a contract as a value, two on one
    // line; not another address, nor `.feed`, which the import writes by its id, nor a trait. At
    // its id (`--into`), the contract keeps its address: no note.
    #[test]
    fn the_address_of_the_deployer_is_noted_in_a_new_project() {
        let d = "ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG";
        let other = "ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5";
        let src = format!(
            "(use-trait reader '{d}.traits.reader)\n\
             (define-constant owner '{d})\n\
             (define-constant stranger '{other})\n\
             (define-public (set (n uint))\n  (begin\n    (asserts! (is-eq tx-sender '{d}) (err u401))\n    (ok n)))\n\
             (define-read-only (price) (contract-call? '{d}.feed get-price))\n\
             (define-read-only (feed-price) (contract-call? .feed get-price))\n\
             (define-read-only (is-pool (p principal)) (or (is-eq p '{d}.pool) (is-eq p '{d})))\n\
             (define-read-only (owners) (list (let ((o '{d})) o) owner stranger))\n\
             (define-public (read (r <reader>)) (contract-call? r read u1))"
        );
        let feed = Dependency {
            name: format!("{d}.feed"),
            source: "(define-read-only (get-price) (ok u1))".into(),
            interface: Some(json!({ "functions": [
                { "name": "get-price", "access": "read_only", "args": [],
                  "outputs": { "type": { "response": { "ok": "uint128", "error": "none" } } } } ] })),
        };
        let traits = Dependency {
            name: format!("{d}.traits"),
            source: "(define-trait reader ((read (uint) (response uint uint))))".into(),
            interface: None,
        };
        let imported = |name: &str| {
            import(&Input {
                source: &src,
                version: 2,
                name,
                interface: None,
                dependencies: &[feed.clone(), traits.clone()],
                keep_names: false,
                deployer: Some(d),
            })
            .expect("imported")
        };
        let out = imported("sample");
        let lines: Vec<&str> = out.lucid.lines().collect();
        let at = |n: usize| lines[n - 1].trim();
        let noted: Vec<(Kind, usize, &str)> = (out.notes.iter())
            .map(|n| (n.kind, n.line, at(n.lucid_line)))
            .collect();
        let block = format!("(define-read-only (owners) (list (let ((o '{d})) o) OWNER STRANGER))");
        assert_eq!(
            noted,
            [
                (Kind::Address, 2, format!("const OWNER = '{d};").as_str()),
                (
                    Kind::Address,
                    6,
                    format!("require(tx.sender == '{d}, err(401));").as_str()
                ),
                (
                    Kind::Address,
                    8,
                    format!("return '{d}.feed.get_price();").as_str()
                ),
                (Kind::Address, 10, format!("return p == '{d}.pool").as_str()),
                (Kind::Clarity, 11, block.as_str()),
                (Kind::Address, 11, block.as_str()),
            ],
            "{}",
            out.lucid
        );
        let mark = format!("// {MARK}: {ADDRESS_NOTE}");
        let marked: Vec<usize> = (lines.iter().enumerate())
            .filter(|(_, l)| l.trim() == mark)
            .map(|(k, _)| k + 1)
            .collect();
        // Each among the comments above what it notes, or above its block.
        assert_eq!(marked.len(), 5, "{}", out.lucid);
        for n in out.notes.iter().filter(|n| n.kind == Kind::Address) {
            let mut first = n.lucid_line;
            if at(first - 1) == "clarity {" {
                first -= 1;
            }
            let comments = (1..first).rev().take_while(|&k| at(k).starts_with("//"));
            assert!(
                comments.into_iter().any(|k| marked.contains(&k)),
                "{n:?}\n{}",
                out.lucid
            );
        }
        assert!(
            out.lucid.contains(&format!(
                "    readonly fn feed_price(): Result<uint, uint> {{\n        return '{d}.feed.get_price();"
            )),
            "{}",
            out.lucid
        );
        assert!(!out.lucid.contains(&format!("{mark}\n    const STRANGER")));
        // In the allowances of an asset block, above the statement that holds the block, not in
        // the block.
        let src = format!(
            "(define-public (give (id uint))\n  (as-contract? ((with-nft '{d}.nft \"token\" (list id)))\n    (try! (contract-call? '{d}.nft transfer id current-contract tx-sender))))"
        );
        let nft = Dependency {
            name: format!("{d}.nft"),
            source: "(define-non-fungible-token token uint)\n(define-public (transfer (id uint) (from principal) (to principal)) (nft-transfer? token id from to))".into(),
            interface: Some(json!({ "functions": [
                { "name": "transfer", "access": "public", "args": [
                    { "name": "id", "type": "uint128" }, { "name": "from", "type": "principal" },
                    { "name": "to", "type": "principal" } ],
                  "outputs": { "type": { "response": { "ok": "bool", "error": "uint128" } } } } ] })),
        };
        let out = import(&Input {
            source: &src,
            version: 7,
            name: "giver",
            interface: None,
            dependencies: &[nft],
            keep_names: false,
            deployer: Some(d),
        })
        .expect("imported");
        let lines: Vec<&str> = out.lucid.lines().collect();
        let at = |n: usize| lines[n - 1].trim();
        let noted: Vec<(usize, &str, &str)> = (out.notes.iter())
            .map(|n| (n.line, at(n.lucid_line - 1), at(n.lucid_line)))
            .collect();
        assert_eq!(
            noted,
            [
                (
                    2,
                    mark.as_str(),
                    format!("return as contract with nft('{d}.nft, \"token\", [id]) {{").as_str()
                ),
                (
                    3,
                    mark.as_str(),
                    format!("'{d}.nft.transfer(id, contract.self, tx.sender)?").as_str()
                ),
            ],
            "{}",
            out.lucid
        );
        // At its id, none.
        let at_id = imported(&format!("{d}.sample"));
        assert!(
            at_id.notes.iter().all(|n| n.kind != Kind::Address),
            "{:?}",
            at_id.notes
        );
        assert!(!at_id.lucid.contains(ADDRESS_NOTE), "{}", at_id.lucid);
    }

    // What the measure of mainnet and the review of 17j found (step 17k): a trait of another
    // contract imported under its designated name, each `-` written `_`, its contract keeping its
    // hyphens; a branch of a `match` that a comment ends, a block, so that the comment does not
    // hide the comma after it, which made the Lucid refused and the definition kept in Clarity.
    #[test]
    fn a_trait_imported_and_a_branch_ended_by_a_comment_are_written_in_lucid() {
        let traits = Dependency {
            name: "vault-traits".into(),
            source: "(define-trait flash-callback ((on-flash (uint) (response bool uint))))".into(),
            interface: None,
        };
        let src = "(use-trait flash-callback .vault-traits.flash-callback)\n\
                   (define-map tallies uint uint)\n\
                   (define-public (go (cb <flash-callback>) (n uint)) (contract-call? cb on-flash n))\n\
                   (define-read-only (seen (id uint))\n  (match (map-get? tallies id)\n    found true ;; counted once\n    false))";
        let out = import(&Input {
            source: src,
            version: 2,
            name: "sample",
            interface: None,
            dependencies: &[traits],
            keep_names: false,
            deployer: None,
        })
        .expect("imported");
        for text in [
            "import { flash_callback as FlashCallback } from .vault-traits;",
            "some(found) => {\n                true // counted once\n            },\n            none => false,",
        ] {
            assert!(out.lucid.contains(text), "{text}\n{}", out.lucid);
        }
        assert!(out.notes.is_empty(), "{:?}", out.notes);
    }

    // Each note at its line in the Lucid (step 17e): a form run at deployment at its line in the
    // block, a migration in Lucid where it wrote its text, a definition kept at its `(define-`.
    #[test]
    fn each_note_has_its_line_in_the_lucid() {
        let src = "(define-data-var n uint u0)\n\
                   (var-set n block-height)\n\
                   (print n)\n\
                   (define-read-only (age)\n  (- block-height (var-get n)))\n\
                   (define-public (pay)\n  (as-contract (stx-transfer? u1 tx-sender 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5)))\n\
                   (define-read-only (wide) (bit-shift-left 1 u200))";
        let out = imported(src, 2, false).expect("imported");
        let lines: Vec<&str> = out.lucid.lines().collect();
        let at: Vec<(usize, Kind, &str)> = out
            .notes
            .iter()
            .map(|n| (n.line, n.kind, lines[n.lucid_line - 1].trim()))
            .collect();
        assert_eq!(
            at,
            [
                (2, Kind::Clarity, "(var-set n tenure-height)"),
                (2, Kind::Migration, "(var-set n tenure-height)"),
                (3, Kind::Clarity, "(print n)"),
                (5, Kind::Migration, "return block.tenure_height - n;"),
                (
                    7,
                    Kind::Migration,
                    "return as contract with all_assets_unsafe {"
                ),
                (
                    8,
                    Kind::Clarity,
                    "(define-read-only (wide) (bit-shift-left 1 u200))"
                ),
            ],
            "{}",
            out.lucid
        );
        // What each migration changed, in a comment above the statement or the block that holds
        // it (step 17l), the line of the note on the code.
        let migrated = "// lucidc import: `block-height` (Clarity 1–2) written";
        let above = |n: usize| lines[out.notes[n].lucid_line - 2].trim();
        assert!(above(3).starts_with(&format!("{migrated} `block.tenure_height`")));
        assert!(above(4).starts_with("// lucidc import: was `as-contract`"));
        let block = lines
            .iter()
            .position(|l| l.trim() == "clarity {")
            .expect("a block");
        assert!(lines[block - 1]
            .trim()
            .starts_with(&format!("{migrated} `tenure-height`")));
        assert!(lines[block - 2]
            .trim()
            .starts_with("// lucidc import: code run at deployment"));
    }

    // What importing Zest Protocol found (step 17h): the names of other contracts as they publish
    // them, a token or a variable in capitals through `@name`, a trait of the contract in its own
    // signatures, `and` and `or` of one operand, a response that is never an error, the code run
    // at deployment migrated, `as-contract` included.
    #[test]
    fn the_names_and_forms_that_importing_zest_found() {
        let d = "SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR";
        let src = "(define-trait flash-callback ((callback (uint) (response bool uint))))\n\
                   (define-trait flashloan ((flashloan (uint <flash-callback>) (response bool uint))))\n\
                   (define-fungible-token TOKEN)\n\
                   (define-data-var TOTAL uint u0)\n\
                   (define-read-only (balance) (contract-call? 'D.zvstBTC getBalance))\n\
                   (define-read-only (raw) (ok (try! (contract-call? 'D.zvstBTC getBalance))))\n\
                   (define-public (run (cb <flash-callback>)) (contract-call? cb callback u1))\n\
                   (define-read-only (check (a bool)) (and a))\n\
                   (define-read-only (either (a bool)) (or (not a)))\n\
                   (define-public (wrapped) (as-contract (contract-call? 'D.zvstBTC getBalance)))\n\
                   (as-contract (contract-call? 'D.zvstBTC setup))"
            .replace("'D.", &format!("'{d}."));
        let zvst = Dependency {
            name: format!("{d}.zvstBTC"),
            source: "(define-read-only (getBalance) (ok u1))\n(define-public (setup) (ok true))"
                .into(),
            interface: Some(json!({ "functions": [
                { "name": "getBalance", "access": "read_only", "args": [],
                  "outputs": { "type": { "response": { "ok": "uint128", "error": "none" } } } },
                { "name": "setup", "access": "public", "args": [],
                  "outputs": { "type": { "response": { "ok": "bool", "error": "uint128" } } } } ] })),
        };
        let out = import(&Input {
            source: &src,
            version: 2,
            name: "sample",
            interface: None,
            dependencies: &[zvst],
            keep_names: false,
            deployer: None,
        })
        .expect("imported");
        let lucid = &out.lucid;
        for text in [
            "trait flash_callback {".to_owned(),
            "fn flashloan(arg1: uint, arg2: Trait<flash_callback>): Result<bool, uint>;".to_owned(),
            "@name(\"TOKEN\") token token: Fungible;".to_owned(),
            "@name(\"TOTAL\") state total: uint = 0;".to_owned(),
            format!("return '{d}.zvstBTC.getBalance();"),
            format!("return ok('{d}.zvstBTC.getBalance()!);"),
            "public fn run(cb: Trait<flash_callback>)".to_owned(),
            "return cb.callback(".to_owned(),
            "return a;".to_owned(),
            "return !a;".to_owned(),
            format!(
                "return ok(\n            as contract with all_assets_unsafe {{\n                \
                 '{d}.zvstBTC.getBalance()!\n            }}!,\n        );"
            ),
            format!(
                "init {{\n        // lucidc import: was `as-contract` (Clarity 1–3): write the allowances the body needs\n        \
                 let _ = as contract with all_assets_unsafe {{\n            '{d}.zvstBTC.setup()\n        }}!;\n    }}"
            ),
        ] {
            assert!(lucid.contains(&text), "{text}\n{lucid}");
        }
        assert!(!lucid.contains("(as-contract ("), "{lucid}");
        assert!(
            out.notes.iter().all(|n| n.kind == Kind::Migration),
            "{:?}",
            out.notes
        );
        // In a block, `try!` on a response that is never an error is `unwrap-panic`, which
        // Clarity 7 admits; so is the body of an `as-contract`.
        let block =
            "(define-public (g) (begin (try! (contract-call? 'D.zvstBTC getBalance)) (ok true)))\n\
                     (define-public (h) (begin (print (try! (contract-call? 'D.zvstBTC getBalance))) \
                     (ok (+ u1 (let ((a u1)) a)))))"
                .replace("'D.", &format!("'{d}."));
        let zvst = Dependency {
            name: format!("{d}.zvstBTC"),
            source: "(define-read-only (getBalance) (ok u1))".into(),
            interface: Some(json!({ "functions": [
                { "name": "getBalance", "access": "read_only", "args": [],
                  "outputs": { "type": { "response": { "ok": "uint128", "error": "none" } } } } ] })),
        };
        let out = import(&Input {
            source: &block,
            version: 1,
            name: "sample",
            interface: None,
            dependencies: &[zvst],
            keep_names: false,
            deployer: None,
        })
        .expect("imported");
        assert!(
            out.lucid.contains(&format!(
                "(print (unwrap-panic (contract-call? '{d}.zvstBTC getBalance)))"
            )),
            "{}",
            out.lucid
        );
        assert!(
            out.lucid.contains(&format!("'{d}.zvstBTC.getBalance()!;")),
            "{}",
            out.lucid
        );
        assert!(
            out.notes.iter().any(|n| n.reason == NEVER_ERRS_NOTE),
            "{:?}",
            out.notes
        );
    }

    // What Clarity 7 refuses of an older version refuses the import (step 17h): a binding named
    // like a primitive of the version, whose VM aborts where it runs; a method of a trait named
    // like a primitive of Clarity 7; a call with another number of arguments; `default-to` with
    // tuples of other fields.
    #[test]
    fn what_clarity_7_refuses_of_an_older_version_refuses_the_import() {
        for (src, version, line, reason) in [
            (
                "(define-read-only (f (x (list 3 uint))) (let ((len (len x))) len))",
                2,
                1,
                "the binding `len` in `f` has the name of a primitive of Clarity 2: the VM of \
                 Clarity 2 aborts the call where the binding runs",
            ),
            (
                "(define-data-var n uint u0)\n(define-read-only (f (x (response uint uint))) (match x v v err u0))",
                1,
                2,
                "the binding `err` in `f` has the name of a primitive of Clarity 1",
            ),
            (
                "(define-trait t ((slice? (int) (response bool uint))))",
                1,
                1,
                "the method `slice?` of the trait `t` has the name of a primitive of Clarity 7",
            ),
            (
                "(define-read-only (g (a uint) (b (optional uint))) a)\n(define-read-only (f) (g u1))",
                3,
                2,
                "Clarity 7 refuses this Clarity, which Clarity 3 admitted: `g` expects 2 arguments",
            ),
            (
                "(define-map m uint {a: bool, b: uint})\n\
                 (define-read-only (f (k uint)) (get a (default-to {a: false} (map-get? m k))))",
                1,
                2,
                "Clarity 7 refuses this Clarity, which Clarity 1 admitted: default value of `??`: \
                 expected { a: bool, b: uint }",
            ),
        ] {
            let refused = imported(src, version, false).expect_err(src);
            assert!(refused.reason.starts_with(reason), "{src}\n{}", refused.reason);
            assert_eq!(refused.line, Some(line), "{src}");
        }
        // A binding named like a primitive that its version did not have is renamed, which
        // keeps what it does.
        let renamed = lucid(
            "(define-read-only (f (x uint)) (let ((tenure-height x)) tenure-height))",
            2,
        );
        assert!(renamed.contains("let tenure_height_2 = x;"), "{renamed}");
    }

    // A name that Clarity reads as a uint literal, `u` and a digit (step 17i). A binding in
    // capitals, `U33dER`, which Clarity reads as a name, is renamed `u_33d_er`, where its
    // snake_case would publish `u33d-er`, a uint that fails at its `d`; a parameter keeps its name
    // through `@name`. A word so spelled, which only a file can hold, and a contract so named,
    // which Clarity 1 could name, refuse the import at their line.
    #[test]
    fn a_name_read_as_a_uint_literal_is_renamed_or_refused() {
        let src = "(define-read-only (f (U1x uint))\n  (let ((U33dER (+ U1x u1)) (U7 u2)) (+ U33dER U7)))";
        let out = lucid(src, 4);
        assert!(out.contains("@name(\"U1x\") u1x: uint"), "{out}");
        assert!(out.contains("let u_33d_er = "), "{out}");
        assert!(out.contains("let u_7 = "), "{out}");
        for (src, line, reason) in [
            (
                "(define-data-var n uint u0)\n(define-read-only (f) (let ((u1x u2)) u1x))",
                2,
                "`u1x`: Clarity reads a word that starts with `u` and a digit as a uint literal, \
                 and refuses this one: no version of Clarity deploys the source",
            ),
            (
                "(define-read-only (f) {u2a: u1})",
                1,
                "`u2a`: Clarity reads a word that starts with `u` and a digit",
            ),
            (
                "(define-read-only (f (p principal))\n  (is-eq p .u1-token))",
                2,
                "`.u1-token`: Clarity 7 reads `.u1-token` as `.` and a uint literal, `u` and a \
                 digit, and no form of Clarity 7 names this contract",
            ),
        ] {
            let refused = imported(src, 1, false).expect_err(src);
            assert!(
                refused.reason.starts_with(reason),
                "{src}\n{}",
                refused.reason
            );
            assert_eq!(refused.line, Some(line), "{src}");
        }
    }

    // The statements that Clarity reads as values (v0.19): an `and` that holds them, written with
    // a statement `if` or a value `if`, its operands tested in order; one of assignments only, in
    // order; `(asserts! (var-set …) e)` and the branch that `(if (var-set …) a b)` never takes
    // left out under a line, unless what never runs gives the function its type, with or
    // without the interface; a `let` as the value of an assignment, its bindings first.
    #[test]
    fn the_statements_that_clarity_reads_as_values_are_written_as_statements() {
        let src = "(define-data-var n uint u0)\n\
                   (define-data-var m (optional principal) none)\n\
                   (define-map seen principal bool)\n\
                   (define-private (g (k uint)) (if (< k u9) (ok (> k u1)) (err u2)))\n\
                   (define-private (f (c bool) (k uint))\n\
                   \x20 (begin\n\
                   \x20   (and c (asserts! (< k u5) (err u1)))\n\
                   \x20   (and c (> k u0) (begin (try! (g k)) (var-set n k) true))\n\
                   \x20   (and c (try! (g k)))\n\
                   \x20   (ok (and c (var-set n u2)))))\n\
                   (define-public (claim (who principal))\n\
                   \x20 (ok (and (is-none (var-get m)) (var-set m (some who)))))\n\
                   (define-public (walk (k uint))\n\
                   \x20 (if (and (> k u0) (let ((p (try! (g k)))) p)) (ok u1) (ok u2)))\n\
                   (define-public (all) (ok (and (and (var-set n u1) (map-set seen tx-sender true)) (var-set n u3))))\n\
                   (define-public (set-n (k uint))\n\
                   \x20 (begin\n\
                   \x20   (asserts! (> k u0) (err u4))\n\
                   \x20   (asserts! (var-set n k) (err u5))\n\
                   \x20   (if (var-set n (+ (var-get n) k)) (ok (var-get n)) (err u6))))\n\
                   (define-public (take (k uint))\n\
                   \x20 (begin\n\
                   \x20   (var-set n (let ((old (var-get n))) (if (>= old k) (- old k) u0)))\n\
                   \x20   (ok (var-get n))))";
        let out = imported(src, 2, false).expect("imported");
        let flat = out.lucid.split_whitespace().collect::<Vec<_>>().join(" ");
        for text in [
            "if c { require(k < 5, err(1)); }",
            "if c && k > 0 { g(k)?; n = k; }",
            "c && g(k)?;",
            "return ok(if c { n = 2; true } else { false });",
            "return ok(if m.is_none() { m = some(who); true } else { false });",
            "let condition = if k > 0 { let p = g(k)?; p } else { false }; if condition { return \
             ok(1); } else { return ok(2); }",
            "n = 1; seen[tx.sender] = true; n = 3; return ok(true);",
            "require(k > 0, err(4)); // lucidc import: `(asserts! (var-set …) e)` written `n =`, \
             without the assertion: `var-set` gives `true`, so it never fails n = k; // lucidc \
             import: `(if (var-set …) a b)` written `n +=` then `a`: `var-set` gives `true`, so \
             `b` never runs n += k; return ok(n);",
            "let old = n; n = if old >= k { old - k } else { 0 }; return ok(n);",
        ] {
            assert!(flat.contains(text), "{text}\n{}", out.lucid);
        }
        assert!(out.notes.iter().all(|n| n.kind == Kind::Migration));
        let lines: Vec<&str> = out.lucid.lines().collect();
        let placed: Vec<&str> = (out.notes.iter())
            .map(|n| lines[n.lucid_line - 1].trim())
            .collect();
        assert_eq!(placed, ["n = k;", "n += k;"]);

        // What never runs is all that gives these functions their type, an error, or a longer
        // one: each stays in Clarity, with or without the interface; another exit gives the type
        // of the last.
        let src = "(define-data-var n uint u0)\n\
                   (define-public (only) (if (var-set n u1) (ok (var-get n)) (err u9)))\n\
                   (define-public (longer)\n\
                   \x20 (begin\n\
                   \x20   (asserts! (> (var-get n) u0) (err \"no\"))\n\
                   \x20   (asserts! (var-set n u2) (err \"too long to say\"))\n\
                   \x20   (ok true)))\n\
                   (define-public (other)\n\
                   \x20 (begin (asserts! (> (var-get n) u0) (err u1)) (asserts! (var-set n u2) (err u3)) (ok true)))";
        let interface = json!({ "functions": [
            { "name": "only", "access": "public", "args": [],
              "outputs": { "type": { "response": { "ok": "uint128", "error": "uint128" } } } },
            { "name": "longer", "access": "public", "args": [],
              "outputs": { "type": { "response": { "ok": "bool",
                  "error": { "string-ascii": { "length": 15 } } } } } },
            { "name": "other", "access": "public", "args": [],
              "outputs": { "type": { "response": { "ok": "bool", "error": "uint128" } } } } ] });
        for interface in [None, Some(&interface)] {
            let out = import(&Input {
                source: src,
                version: 2,
                name: "sample",
                interface,
                dependencies: &[],
                keep_names: false,
                deployer: None,
            })
            .expect("imported");
            let kept: Vec<(Option<&str>, &str)> = (out.notes.iter())
                .filter(|n| n.kind == Kind::Clarity)
                .map(|n| (n.definition.as_deref(), n.reason.as_str()))
                .collect();
            assert_eq!(
                kept,
                [(Some("only"), NEVER_RUNS), (Some("longer"), NEVER_RUNS)],
                "{}",
                out.lucid
            );
            assert!(
                out.lucid.contains("require(n > 0, err(1));"),
                "{}",
                out.lucid
            );
        }
    }

    // A method that a trait of Clarity 1 declares again: Clarity 1 keeps the last declaration,
    // where Clarity 2 and later refuse a second. The trait is written with that one, at its place,
    // under a line for each declaration left out, the same signature or another; in a `clarity`
    // block too, whose methods keep their names. In Clarity 2, the source is kept as it is.
    #[test]
    fn a_method_declared_again_keeps_its_last_declaration() {
        let reason = |m: &str| {
            format!(
                "`{m}`, declared again, written once: Clarity 1 keeps its last declaration, and \
                 Clarity 7 refuses a second"
            )
        };
        let sft = "(define-trait sft\n  (\n\
                   \x20   (get-supply (uint) (response uint uint))\n\
                   \x20   (get-supply (uint) (response uint uint))\n\
                   \x20   (foo (uint) (response uint uint))\n\
                   \x20   (bar () (response bool uint))\n\
                   \x20   (foo (bool) (response bool bool))\n  )\n)";
        let out = imported(sft, 1, false).expect("imported");
        assert!(
            out.lucid.contains(
                "    trait sft {\n        fn get_supply(arg1: uint): Result<uint, uint>;\n        \
                 fn bar(): Result<bool, uint>;\n        fn foo(arg1: bool): Result<bool, bool>;\n    }"
            ),
            "{}",
            out.lucid
        );
        // A note for each declaration left out, at the trait, under the lines that say them.
        let lines: Vec<&str> = out.lucid.lines().collect();
        let at: Vec<(usize, Kind, usize)> = (out.notes.iter())
            .map(|n| (n.line, n.kind, n.lucid_line))
            .collect();
        let line = 1 + lines
            .iter()
            .position(|l| l.trim() == "trait sft {")
            .expect("the trait");
        assert_eq!(at, [(3, Kind::Migration, line), (5, Kind::Migration, line)]);
        for (k, m) in ["get-supply", "foo"].into_iter().enumerate() {
            let above = format!("// lucidc import: {}", reason(m));
            assert_eq!(lines[line - 3 + k].trim(), above, "{}", out.lucid);
            assert_eq!(out.notes[k].reason, reason(m));
        }

        // In a block: the declaration left out, the other methods as written, `get-it` not
        // renamed after the constant `get-it`.
        let src = "(define-constant get-it u1)\n(define-trait t\n  (\n\
                   \x20   (get-it () (response uint uint))\n\
                   \x20   (GET-IT (uint) (response uint uint))\n\
                   \x20   (GET-IT (bool) (response bool uint))\n  )\n)\n\
                   (define-read-only (f) get-it)";
        let out = imported(src, 1, false).expect("imported");
        let kept = "(define-trait t\n          (\n\
                    \x20           (get-it () (response uint uint))\n\n\
                    \x20           (GET-IT (bool) (response bool uint))\n          )\n        )";
        assert!(out.lucid.contains(kept), "{}", out.lucid);
        let left_out = (out.notes.iter())
            .find(|n| n.kind == Kind::Migration)
            .map(|n| (n.line, n.reason.clone()));
        assert_eq!(left_out, Some((5, reason("GET-IT"))));

        // In Clarity 2, whose analysis refuses the trait: kept whole in a block, as it is.
        let out = imported(sft, 2, false).expect("imported");
        assert!(out.lucid.contains("(foo (uint)"), "{}", out.lucid);
        assert!(out.notes.iter().all(|n| n.kind == Kind::Clarity));
    }
}
