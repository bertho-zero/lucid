// Doc comments (v0.13, step 13d). A `///` line before a declaration documents it: the parser
// attaches the lines to the declaration (`Decl::doc`, `Module::doc` for the contract), and keeps
// what documents nothing (`Module::strays`). The text is Markdown: its first paragraph is the
// summary; two tags, `@param name text` and `@error ERR_NAME text`, come last, and `[name]`
// links to a Lucid name. This file reads the comments and checks them: `unused-doc` for a doc
// comment that documents nothing, `doc-tag` for a tag or a text that Lucid does not read as the
// writer meant, `doc-reference` for a tag or a link that names nothing, `doc-errors` for an
// `@error` list that differs from the errors the function returns (exits.rs). Nothing here
// changes the Clarity.
use crate::ast::{At, DeclKind, Module, Name, Origin, Type};
use crate::exits::ErrorSet;
use crate::lexer::Lexer;
use crate::names;
use std::collections::{BTreeMap, BTreeSet};

pub const UNUSED_DOC: &str = "unused-doc";
pub const DOC_TAG: &str = "doc-tag";
pub const DOC_REFERENCE: &str = "doc-reference";
pub const DOC_ERRORS: &str = "doc-errors";

// A line of a doc comment: its `///`, and its text, after `///` and one space, without the end
// of the line and the spaces before it. `text` is `src[text_at..text_at + text.len()]`.
#[derive(Clone, Debug)]
pub struct DocLine {
    pub at: At,
    pub text_at: At,
    pub text: String,
}
// The doc comment of a declaration: its `///` lines, in order. Blank lines and `//` comments may
// stand between them.
#[derive(Clone, Debug)]
pub struct Doc {
    pub lines: Vec<DocLine>,
}
// A comment that documents nothing, or that looks like a doc comment and is not one.
#[derive(Clone, Debug)]
pub struct Stray {
    pub at: At,
    pub end: At,
    pub kind: StrayKind,
    // Where the `@allow` in force are looked for: the stray itself, or the declaration that a
    // `/** */` comment stands before.
    pub scope: At,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StrayKind {
    // `///` lines before nothing that takes a doc: a statement, the end of a block, the end of
    // the file.
    Nothing,
    // A `///` comment after code, on the same line.
    Trailing,
    // `///` lines before an import, a parameter, a field of a tuple type, a `clarity` block.
    Import,
    Parameter,
    TupleField,
    Clarity,
    // `///` lines before `init` (v0.18), which defines nothing.
    Init,
    // `/** … */` before a declaration (`doc-tag`): an ordinary comment in Lucid.
    Block,
    // `//!` at the top of the file (`doc-tag`): an ordinary comment in Lucid.
    Inner,
}
// What a comment between two tokens is, for the doc comments.
pub enum Comment {
    Doc(DocLine),
    // A `///` line after code on the same line.
    Trailing,
    // `/**`, not `/**/` nor `/***`.
    Block,
    // `//!`.
    Inner,
    Plain,
}
// The comments of the gap `from..to` between two tokens (lexer.rs, `comments`), with their
// start and end.
pub fn comments(src: &str, from: At, to: At) -> Vec<(At, At, Comment)> {
    Lexer::comments(src, from, to)
        .into_iter()
        .map(|(at, end)| (at, end, classify(src, at, end)))
        .collect()
}
fn classify(src: &str, at: At, end: At) -> Comment {
    let raw = &src[at..end];
    let fourth = raw.as_bytes().get(3).copied();
    if raw.starts_with("///") && fourth != Some(b'/') {
        if !src[..at]
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            return Comment::Trailing;
        }
        let mut text_at = at + 3;
        if src[text_at..end].starts_with(' ') {
            text_at += 1;
        }
        let text = src[text_at..end].trim_end().to_owned();
        return Comment::Doc(DocLine { at, text_at, text });
    }
    if raw.starts_with("//!") {
        return Comment::Inner;
    }
    if raw.starts_with("/**") && !matches!(fourth, Some(b'*' | b'/')) {
        return Comment::Block;
    }
    Comment::Plain
}
// Whether the value of a constant is `err(…)`: an error constant, whose doc is the reason of the
// error.
pub fn is_err(value: &crate::ast::Expr) -> bool {
    use crate::ast::ExprKind;
    match &value.kind {
        ExprKind::Call(target, args) => {
            args.len() == 1
                && matches!(&target.kind, ExprKind::Name(n) if !n.exact && n.text == "err")
        }
        _ => false,
    }
}
// Whether a value is an integer literal: `100`, `100u`, `-1`.
fn is_integer(value: &crate::ast::Expr) -> bool {
    match &value.kind {
        crate::ast::ExprKind::Literal(text) => {
            let digits = text.strip_prefix(['u', '-']).unwrap_or(text);
            !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
        }
        _ => false,
    }
}
// The end of the line that starts at `at`, without the spaces before the line break.
pub fn line_end(src: &str, at: At) -> At {
    let rest = &src[at..];
    at + rest[..rest.find('\n').unwrap_or(rest.len())]
        .trim_end()
        .len()
}

// A tag of a doc comment: `@word`, at the start of a line, and the lines that follow it until a
// blank line or the next tag.
#[derive(Clone, Debug)]
pub struct Tag {
    // The word after `@`, its letters, digits, `_`, `-` and `:` (`param`, `notice`,
    // `custom:error`, `param:`), and the range of `@word`.
    pub word: String,
    pub at: At,
    pub end: At,
    // For `@param` and `@error`: the name that follows, and its position (letters, digits, `_`
    // and `-`, so that `token-id` is read whole).
    pub name: Option<(At, String)>,
    // A separator written after the name, `:`, `;`, `-` or `|`, and its position: Lucid writes
    // `@param name text`.
    pub separator: Option<(At, char)>,
    // The text after the name, with the lines that continue it, joined by line breaks; where it
    // starts on the line of the tag.
    pub text: String,
    pub rest: At,
}
// What each line of a doc comment is, for its emission.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    Blank,
    Prose,
    // A line of a fenced block of code, its fences included.
    Code,
    // The first line of the tag at this index of `Reading::tags`, and a line that continues it.
    Tag(usize),
    More(usize),
}
// A link of a doc comment, `[name]` or ``[`name`]``: the name, without the backticks, and the
// range of the brackets.
#[derive(Clone, Debug)]
pub struct Link {
    pub at: At,
    pub end: At,
    pub name: String,
}
// A doc comment read: its tags, its links, and what stands out of place.
#[derive(Debug, Default)]
pub struct Reading {
    pub tags: Vec<Tag>,
    pub links: Vec<Link>,
    // What each line is.
    pub lines: Vec<Line>,
    // The first line of prose after the tags, which `doc-tag` reports.
    pub after_tags: Option<usize>,
    // The headings `# Errors`, `# Parameters`, `# Arguments` written in the prose: the line,
    // and the word as written.
    pub headings: Vec<(usize, String)>,
}
// A fence of Markdown, ```` ``` ```` or `~~~`: its character and its length.
fn fence(text: &str) -> Option<(char, usize)> {
    let c = text.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = text.chars().take_while(|x| *x == c).count();
    (n >= 3).then_some((c, n))
}
impl Doc {
    pub fn read(&self) -> Reading {
        let mut reading = Reading::default();
        // In a fenced block of code, nothing is a tag, a heading or a link.
        let mut fenced: Option<(char, usize)> = None;
        // The tag that the current line may continue (no blank line since).
        let mut open = false;
        for (i, line) in self.lines.iter().enumerate() {
            let text = line.text.trim_start();
            let indent = line.text.len() - text.len();
            if let Some((c, n)) = fenced {
                if fence(text).is_some_and(|(d, m)| {
                    d == c && m >= n && text.trim_matches(c).trim().is_empty()
                }) {
                    fenced = None;
                }
                reading.lines.push(Line::Code);
                continue;
            }
            if text.is_empty() {
                open = false;
                reading.lines.push(Line::Blank);
                continue;
            }
            if fence(text).is_none() {
                links(line, &mut reading.links);
            }
            let at = line.text_at + indent;
            let tag = text
                .strip_prefix('@')
                .filter(|rest| rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()));
            if let Some(rest) = tag {
                open = true;
                let word_len = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':')))
                    .unwrap_or(rest.len());
                let word = &rest[..word_len];
                let mut tag = Tag {
                    word: word.to_owned(),
                    at,
                    end: at + 1 + word_len,
                    name: None,
                    separator: None,
                    text: String::new(),
                    rest: at + 1 + word_len,
                };
                let mut after = &rest[word_len..];
                if word == "param" || word == "error" {
                    let skipped = after.len() - after.trim_start().len();
                    after = &after[skipped..];
                    let name_len = after
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                        .unwrap_or(after.len());
                    if name_len > 0 {
                        let name_at = tag.end + skipped;
                        tag.name = Some((name_at, after[..name_len].to_owned()));
                        let mut rest = &after[name_len..];
                        let mut sep_at = name_at + name_len;
                        let glued = rest.chars().next().filter(|c| *c == ':' || *c == ';');
                        let spaced = rest.trim_start();
                        let separator = glued.or_else(|| {
                            let c = spaced.chars().next()?;
                            let lone = spaced[c.len_utf8()..]
                                .chars()
                                .next()
                                .is_none_or(char::is_whitespace);
                            (matches!(c, '-' | '|' | ':' | ';') && lone).then_some(c)
                        });
                        if let Some(c) = separator {
                            if glued.is_none() {
                                sep_at += rest.len() - spaced.len();
                                rest = spaced;
                            }
                            tag.separator = Some((sep_at, c));
                            rest = &rest[c.len_utf8()..];
                        }
                        after = rest;
                    }
                }
                tag.text = after.trim().to_owned();
                tag.rest = line.text_at + line.text.len() - after.trim_start().len();
                reading.lines.push(Line::Tag(reading.tags.len()));
                reading.tags.push(tag);
                continue;
            }
            if open {
                // A line that continues the tag above it.
                if let Some(tag) = reading.tags.last_mut() {
                    tag.text.push('\n');
                    tag.text.push_str(text);
                }
                reading.lines.push(Line::More(reading.tags.len() - 1));
                continue;
            }
            if !reading.tags.is_empty() {
                reading.after_tags.get_or_insert(i);
            }
            if let Some(found) = fence(text) {
                fenced = Some(found);
                reading.lines.push(Line::Code);
            } else {
                if let Some(word) = heading(text) {
                    reading.headings.push((i, word));
                }
                reading.lines.push(Line::Prose);
            }
        }
        reading
    }
}
// The links of a line: `[name]` or ``[`name`]``, outside code spans, where `name` is a name,
// possibly followed by `.member`. Not a link: `[text](url)`, `[text][ref]`, `[ref]: url`, a `[`
// after a name or a bracket (indexing, `xs[i]`), `\[`, the box of a task `- [x]`, and brackets
// around anything else (`[1, 2]`).
fn links(line: &DocLine, out: &mut Vec<Link>) {
    let text = line.text.as_str();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 1 + text[i + 1..].chars().next().map_or(0, char::len_utf8);
                continue;
            }
            b'`' => {
                let n = bytes[i..].iter().take_while(|b| **b == b'`').count();
                let mut j = i + n;
                let mut close = None;
                while j < bytes.len() {
                    let m = bytes[j..].iter().take_while(|b| **b == b'`').count();
                    if m == n {
                        close = Some(j + m);
                        break;
                    }
                    j += m.max(1);
                }
                i = close.unwrap_or(i + n);
                continue;
            }
            b'[' => {
                let indexing = text[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | ')' | ']'));
                let Some(close) = text[i + 1..].find(']') else {
                    break;
                };
                let j = i + 1 + close;
                let inner = &text[i + 1..j];
                let after = text[j + 1..].chars().next();
                let prefix = text[..i].trim();
                let task = matches!(inner, "x" | "X")
                    && (matches!(prefix, "-" | "*" | "+")
                        || prefix.strip_suffix(['.', ')']).is_some_and(|n| {
                            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
                        }));
                if !indexing
                    && !task
                    && !inner.contains('[')
                    && !matches!(after, Some('(' | '[' | ':'))
                {
                    let quoted = inner.strip_prefix('`').and_then(|x| x.strip_suffix('`'));
                    let name = quoted.unwrap_or(inner);
                    if link_name(name, quoted.is_some()) {
                        out.push(Link {
                            at: line.text_at + i,
                            end: line.text_at + j + 1,
                            name: name.to_owned(),
                        });
                    }
                }
                i = j + 1;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}
// What a link can name: a name, then `.member` or not, in Lucid letters (with `-`, so that the
// Clarity spelling of a name is read, for its warning); between backticks, a Clarity name too.
fn link_name(name: &str, quoted: bool) -> bool {
    let part = |p: &str| {
        p.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && p.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || c == '_'
                    || c == '-'
                    || (quoted && "!?+*/=<>".contains(c))
            })
    };
    match name.split_once('.') {
        Some((base, member)) => part(base) && part(member),
        None => part(name),
    }
}
// `# Errors`, `## Parameters`, `# Arguments:`: a heading that a tag replaces. The word as
// written.
fn heading(text: &str) -> Option<String> {
    let hashes = text.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &text[hashes..];
    if !rest.starts_with(' ') {
        return None;
    }
    let word = rest
        .trim()
        .trim_end_matches('#')
        .trim()
        .trim_end_matches(':')
        .trim();
    ["errors", "parameters", "arguments"]
        .contains(&word.to_ascii_lowercase().as_str())
        .then(|| word.to_owned())
}

// What a doc comment documents, for its checks: which tags it may hold.
#[derive(Clone, Copy, PartialEq)]
pub enum Documented {
    Contract,
    // A function of the contract (`public`, `readonly`, `private`).
    Function,
    // A method of a trait.
    Method,
    // A constant, and whether its value is `err(…)`.
    Constant { error: bool },
    State,
    Map,
    Token,
    Struct,
    Field,
    Alias,
    Trait,
}
impl Documented {
    fn what(self) -> &'static str {
        match self {
            Documented::Contract => "the contract",
            Documented::Function => "a function",
            Documented::Method => "a trait method",
            Documented::Constant { error: true } => "an error constant",
            Documented::Constant { error: false } => "a constant",
            Documented::State => "a state variable",
            Documented::Map => "a map",
            Documented::Token => "a token",
            Documented::Struct => "a struct",
            Documented::Field => "a field",
            Documented::Alias => "a type alias",
            Documented::Trait => "a trait",
        }
    }
}
// What a doc comment documents: its kind, and for a function or a trait method, its name
// and its parameters, which `@param` and the links name.
pub struct Subject<'a> {
    pub kind: Documented,
    pub owner: Option<&'a Name>,
    pub params: &'a [(Name, Type)],
    // For a function, the error constants it returns, which its `@error` list must give.
    pub errors: Option<&'a ErrorSet>,
    // A function of a module (v0.23), which calls the functions of its module.
    pub module: bool,
}
impl<'a> Subject<'a> {
    pub fn of(kind: Documented) -> Self {
        Self {
            kind,
            owner: None,
            params: &[],
            errors: None,
            module: false,
        }
    }
    pub fn function(kind: Documented, owner: &'a Name, params: &'a [(Name, Type)]) -> Self {
        Self {
            kind,
            owner: Some(owner),
            params,
            errors: None,
            module: false,
        }
    }
    // `transfer`, or the method `price`.
    fn owner(&self) -> String {
        let name = self.owner.map_or_else(String::new, |n| format!("`{n}`"));
        match self.kind {
            Documented::Method => format!("the method {name}"),
            _ => name,
        }
    }
}
// The names that the doc comments of a file can name: its declarations, the names it imports,
// the contract, by their Lucid spelling, with the Clarity name each publishes; the members of
// its structs and traits; and its constants, with whether each is an error, and those that hold
// an integer, an error code once a function returns `err(C)` (exits.rs).
pub struct Scope {
    names: Vec<(String, String)>,
    members: BTreeMap<String, (&'static str, Vec<String>)>,
    constants: BTreeMap<String, bool>,
    codes: BTreeSet<String>,
    // The names imported under another name (`ERR_X as ERR_SALE`): the name in its file, and
    // the name here.
    renamed: BTreeMap<String, String>,
}
impl Scope {
    pub fn of(module: &Module) -> Self {
        let mut names: Vec<(String, String)> = vec![];
        let mut members = BTreeMap::new();
        let mut values = BTreeMap::new();
        let mut constants = BTreeMap::new();
        let mut codes = BTreeSet::new();
        // The constants copied with an imported one, which no doc names: only the chain of names
        // goes through them (`const ERR_X = ERR_BASE;`, `ERR_BASE` hidden).
        let mut hidden = BTreeSet::new();
        let mut add = |n: &Name| names.push((n.text.clone(), n.clarity()));
        if !module.library {
            add(&module.name);
        }
        for d in &module.decls {
            if matches!(d.origin, Origin::Hidden { .. }) {
                if let DeclKind::Const(n, _, value) = &d.kind {
                    hidden.insert(n.text.clone());
                    values.insert(n.text.clone(), value);
                }
                continue;
            }
            match &d.kind {
                DeclKind::Const(n, _, value) => {
                    add(n);
                    values.insert(n.text.clone(), value);
                }
                DeclKind::State(n, ..)
                | DeclKind::Map(n, ..)
                | DeclKind::Ft(n, _)
                | DeclKind::Nft(n, _)
                | DeclKind::Fn(_, n, ..)
                | DeclKind::Alias(n, _)
                | DeclKind::Use(n, _)
                | DeclKind::Contract(n, _) => add(n),
                DeclKind::Struct(n, fields) => {
                    add(&Name::new(d.at, n.clone(), false));
                    let fields = fields.iter().map(|(f, _)| f.text.clone()).collect();
                    members.insert(n.clone(), ("field", fields));
                }
                DeclKind::Trait(n, methods) => {
                    add(n);
                    let methods = methods.iter().map(|(m, ..)| m.text.clone()).collect();
                    members.insert(n.text.clone(), ("method", methods));
                }
                DeclKind::Implements(_)
                | DeclKind::Init(_)
                | DeclKind::Property(..)
                | DeclKind::Invariant(..) => {}
                // A definition of a `clarity` block, by its Clarity name.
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
                        if f.head() == "define-constant" {
                            let error = f.items.get(2).is_some_and(|v| v.head() == "err");
                            constants.insert(name.clone(), error);
                        }
                        add(&Name::new(f.at, name, true));
                    }
                }
            }
        }
        let renamed = module
            .imports
            .iter()
            .flat_map(|i| &i.items)
            .filter_map(|i| Some((i.name.text.clone(), i.alias.as_ref()?.text.clone())))
            .collect();
        // The names of the imports, for a file whose imports are not read (a library).
        for import in &module.imports {
            for n in import
                .binding
                .iter()
                .chain(import.items.iter().map(|i| i.local()))
            {
                if !names.iter().any(|(lucid, _)| *lucid == n.text) {
                    names.push((n.text.clone(), n.text.clone()));
                }
            }
        }
        // A constant whose value is `err(…)`, or the name of such a constant; one whose value is
        // an integer, or the name of such a constant.
        for name in values.keys().filter(|n| !hidden.contains(*n)) {
            let mut current = name;
            let mut error = false;
            for _ in 0..values.len() {
                let value: &crate::ast::Expr = values[current];
                if is_err(value) {
                    error = true;
                    break;
                }
                match &value.kind {
                    crate::ast::ExprKind::Name(n) if !n.exact && values.contains_key(&n.text) => {
                        current = &n.text;
                    }
                    _ => break,
                }
            }
            if !error && is_integer(values[current]) {
                codes.insert(name.clone());
            }
            constants.insert(name.clone(), error);
        }
        Self {
            names,
            members,
            constants,
            codes,
            renamed,
        }
    }
    // Whether `name` is a constant, and an error constant (`None`: no constant).
    pub fn error(&self, name: &str) -> Option<bool> {
        self.constants.get(name).copied()
    }
    // Whether `name` is a constant that holds an integer.
    pub fn code(&self, name: &str) -> bool {
        self.codes.contains(name)
    }
    // A name written in its file's spelling or in its Clarity spelling: the name to write
    // instead, and why.
    fn spelled(&self, written: &str) -> Option<(String, String)> {
        if let Some(local) = self.renamed.get(written) {
            return Some((
                local.clone(),
                format!("`{written}` is imported under the name `{local}`: write `{local}`"),
            ));
        }
        let (lucid, _) = self
            .names
            .iter()
            .find(|(lucid, clarity)| clarity == written && lucid != written)?;
        Some((
            lucid.clone(),
            format!("write the Lucid name, `{lucid}`; `{written}` is its Clarity name"),
        ))
    }
}
// A warning found in a doc comment: its name, its range and its message.
pub struct Finding {
    pub name: &'static str,
    pub at: At,
    pub end: At,
    pub message: String,
}
fn finding(at: At, end: At, message: String) -> Finding {
    Finding {
        name: DOC_TAG,
        at,
        end,
        message,
    }
}
fn reference(at: At, end: At, message: String) -> Finding {
    Finding {
        name: DOC_REFERENCE,
        at,
        end,
        message,
    }
}
// `a`, `b` and `c`.
fn listed(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|i| names::code(i)).collect();
    match quoted.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}
// `; did you mean `x`?`, for the closest of `real` to `wanted`, if one is close.
fn close(wanted: &str, real: &[String]) -> String {
    match names::nearest(wanted, real).first() {
        Some(n) => format!("; did you mean {}?", names::code(n)),
        None => String::new(),
    }
}
// `doc-reference` for a `@param`: a parameter of the documented function, written once, with a
// text.
fn param_tag(tag: &Tag, subject: &Subject, seen: &mut BTreeSet<String>, out: &mut Vec<Finding>) {
    let Some((at, name)) = &tag.name else {
        out.push(reference(
            tag.at,
            tag.end,
            "`@param` names no parameter: write `@param name text`, the name as the signature \
             writes it"
                .to_owned(),
        ));
        return;
    };
    let end = at + name.len();
    let params = subject.params;
    if params.iter().any(|(p, _)| p.text == *name) {
        if !seen.insert(name.clone()) {
            out.push(reference(
                *at,
                end,
                format!(
                    "`@param {name}` is written twice in the doc of {}: one line per parameter",
                    subject.owner()
                ),
            ));
        } else if tag.text.is_empty() {
            out.push(reference(
                *at,
                end,
                format!(
                    "`@param {name}` has no text: say what the parameter is, or remove the line"
                ),
            ));
        }
        return;
    }
    let message = if let Some((p, _)) = params
        .iter()
        .find(|(p, _)| p.clarity() == *name || p.key() == *name)
    {
        format!(
            "`@param {name}`: write the parameter as the signature does, `{p}`; `{name}` is its \
             Clarity name"
        )
    } else if params.is_empty() {
        format!(
            "`@param {name}` names no parameter: {} has none",
            subject.owner()
        )
    } else {
        let all: Vec<String> = params.iter().map(|(p, _)| p.text.clone()).collect();
        format!(
            "`@param {name}` names no parameter of {}: {} {}{}",
            subject.owner(),
            if all.len() == 1 {
                "its parameter is"
            } else {
                "its parameters are"
            },
            listed(&all),
            close(name, &all)
        )
    };
    out.push(reference(*at, end, message));
}
// `doc-reference` for an `@error`: an error constant, written once.
fn error_tag(tag: &Tag, scope: &Scope, seen: &mut BTreeSet<String>, out: &mut Vec<Finding>) {
    let Some((at, name)) = &tag.name else {
        out.push(reference(
            tag.at,
            tag.end,
            "`@error` names no error constant: write `@error ERR_NAME text`".to_owned(),
        ));
        return;
    };
    let end = at + name.len();
    let message = match scope.constants.get(name) {
        Some(true) if seen.insert(name.clone()) => return,
        Some(true) => format!("`@error {name}` is written twice: one line per error"),
        Some(false) => format!(
            "`@error {name}` names a constant that is not an error: an `@error` names a constant \
             whose value is `err(…)`"
        ),
        None => {
            let errors: Vec<String> = scope
                .constants
                .iter()
                .filter(|(_, error)| **error)
                .map(|(n, _)| n.clone())
                .collect();
            match scope
                .spelled(name)
                .filter(|(lucid, _)| scope.constants.contains_key(lucid))
            {
                Some((_, hint)) => format!("`@error {name}`: {hint}"),
                None => format!(
                    "`@error {name}` names no constant of the contract{}",
                    match close(name, &errors).as_str() {
                        "" if errors.is_empty() => "; an `@error` names a constant whose value \
                                                    is `err(…)`, declared in the contract or \
                                                    imported, and the contract has none"
                            .to_owned(),
                        "" if errors.len() <= 8 => {
                            format!("; its error constants are {}", listed(&errors))
                        }
                        "" => "; an `@error` names a constant whose value is `err(…)`, declared \
                               in the contract or imported"
                            .to_owned(),
                        close => close.to_owned(),
                    }
                ),
            }
        }
    };
    out.push(reference(*at, end, message));
}
// `doc-reference` for a link: a name of the file, a parameter of the documented function, a
// field of a struct or a method of a trait.
fn link(link: &Link, written: &str, subject: &Subject, scope: &Scope) -> Option<Finding> {
    let shown = names::code(written);
    let name = link.name.as_str();
    let message = if let Some((base, member)) = name.split_once('.') {
        match scope.members.get(base) {
            Some((_, all)) if all.iter().any(|m| m == member) => return None,
            Some((what, all)) => format!(
                "{shown} links to nothing: `{base}` has no {what} `{member}`; its {what}s are \
                 {}{}",
                listed(all),
                close(member, all)
            ),
            None => format!(
                "{shown} links to nothing: `{base}` is not a struct or a trait of the \
                 contract; code is written {}",
                names::code(&format!("`{name}`"))
            ),
        }
    } else {
        let params = subject
            .params
            .iter()
            .map(|(p, _)| (p.text.clone(), p.clarity()));
        let all: Vec<(String, String)> = params.chain(scope.names.iter().cloned()).collect();
        if all.iter().any(|(lucid, _)| lucid == name) {
            return None;
        }
        let param = subject
            .params
            .iter()
            .find(|(p, _)| p.clarity() == name || p.key() == name);
        let hint = match param {
            Some((p, _)) => Some(format!(
                "write the Lucid name, `{p}`; `{name}` is its Clarity name"
            )),
            None => scope.spelled(name).map(|(_, hint)| hint),
        };
        match hint {
            Some(hint) => format!("{shown}: {hint}"),
            None => {
                let lucid: Vec<String> = all.into_iter().map(|(l, _)| l).collect();
                let close = close(name, &lucid);
                format!(
                    "{shown} links to nothing: no declaration, import or parameter is named \
                     `{name}`{close}{} Brackets without a link are written `\\[{name}\\]`, \
                     and code {}",
                    if close.is_empty() { "." } else { "" },
                    names::code(&format!("`{name}`"))
                )
            }
        }
    };
    Some(reference(link.at, link.end, message))
}
// The tags of other conventions, and what Lucid writes instead (`doc-tag`).
fn foreign(word: &str) -> Option<String> {
    let base = word
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .next()
        .unwrap_or(word);
    let written = format!("`@{word}`");
    let lowered = base.to_ascii_lowercase();
    let custom_error = lowered == "custom" && word[base.len()..].eq_ignore_ascii_case(":error");
    let advice = match lowered.as_str() {
        "param" | "params" | "arg" | "argument" => {
            "write `@param name text`, one line per parameter, the name as the signature writes it"
                .to_owned()
        }
        "error" | "errors" | "throws" | "throw" | "exception" | "err" => {
            "write `@error ERR_NAME text`, one line per error constant that the function returns"
                .to_owned()
        }
        _ if custom_error => {
            "write `@error ERR_NAME text`, one line per error constant that the function returns"
                .to_owned()
        }
        "notice" | "desc" | "description" | "summary" | "brief" => {
            format!("the first paragraph of a doc comment is its summary; remove {written}")
        }
        "dev" | "details" | "remarks" => {
            format!("the paragraphs after the first one are the details; remove {written}")
        }
        "return" | "returns" | "post" => "say what the function returns in its summary \
             (\"Returns …\"); the type is in the signature, and errors are written \
             `@error ERR_NAME text`"
            .to_owned(),
        "title" | "author" | "contract" | "version" => format!(
            "describe the contract in the prose of the doc comment before `contract`; remove \
             {written}"
        ),
        "allow" | "name" | "abi" => {
            return Some(format!(
                "{written} is an attribute, not a doc tag: write it on its own line before the \
                 declaration, outside the doc comment"
            ))
        }
        _ => return None,
    };
    Some(format!("{written} is not a Lucid doc tag: {advice}"))
}
// `doc-errors`: once the doc of a function lists an `@error`, its list gives each error constant
// that the function returns (`set`), and, when the set is complete, no other.
fn error_list(
    reading: &Reading,
    subject: &Subject,
    set: &ErrorSet,
    scope: &Scope,
    src: &str,
) -> Vec<Finding> {
    let listed: Vec<&Tag> = reading.tags.iter().filter(|t| t.word == "error").collect();
    let Some(last) = listed.last() else {
        return vec![];
    };
    let owner = subject.owner();
    let named: BTreeSet<&str> = listed
        .iter()
        .filter_map(|t| t.name.as_ref())
        .map(|(_, n)| n.as_str())
        .collect();
    let mut out = vec![];
    for (constant, exit) in &set.constants {
        if named.contains(constant.as_str()) {
            continue;
        }
        let line = src[..exit.at].matches('\n').count() + 1;
        let start = src[..exit.at].rfind('\n').map_or(0, |i| i + 1);
        let text = src[start..line_end(src, start)].trim();
        let shown = if text.chars().count() <= 60 {
            format!(" ({})", names::code(text))
        } else {
            String::new()
        };
        let through = exit
            .through
            .as_ref()
            .map_or_else(String::new, |g| format!(" through `{g}`"));
        out.push(Finding {
            name: DOC_ERRORS,
            at: last.at,
            end: last.end,
            message: format!(
                "the doc of {owner} lists its errors but not `{constant}`, which {owner} \
                 returns{through} at line {line}{shown}: add `@error {constant}`"
            ),
        });
    }
    if set.named() {
        let mut seen = BTreeSet::new();
        for tag in &listed {
            let Some((at, name)) = &tag.name else {
                continue;
            };
            if scope.error(name) != Some(true)
                || set.constants.contains_key(name)
                || !seen.insert(name)
            {
                continue;
            }
            let called = match subject.module {
                true => "the functions it calls",
                false => "the functions of the contract it calls",
            };
            out.push(Finding {
                name: DOC_ERRORS,
                at: *at,
                end: at + name.len(),
                message: format!(
                    "`@error {name}`: {owner} never returns it, neither directly nor through \
                     {called}; remove the line"
                ),
            });
        }
    }
    out
}
// `doc-errors` alone, for a function of a library checked alone (v0.23, step 23i, modules.rs
// `alone`): the other warnings of its doc comment are its file's (`library`).
pub fn error_list_of(doc: &Doc, subject: &Subject, scope: &Scope, src: &str) -> Vec<Finding> {
    match subject.errors {
        Some(set) => error_list(&doc.read(), subject, set, scope, src),
        None => vec![],
    }
}
// The `doc-tag`, `doc-reference` and `doc-errors` warnings of the doc comment of `subject`,
// whose names are looked up in `scope`.
pub fn check(doc: &Doc, subject: &Subject, scope: &Scope, src: &str) -> Vec<Finding> {
    let kind = subject.kind;
    let reading = doc.read();
    let mut out = vec![];
    let tagged = matches!(kind, Documented::Function | Documented::Method);
    let mut params = BTreeSet::new();
    let mut errors = BTreeSet::new();
    for tag in &reading.tags {
        let written = format!("`@{}`", tag.word);
        match tag.word.as_str() {
            "param" if !tagged => out.push(finding(
                tag.at,
                tag.end,
                format!(
                    "{written} documents a parameter of a function or of a trait method; \
                     {} has none: say it in the prose",
                    kind.what()
                ),
            )),
            "error" if kind != Documented::Function => out.push(finding(
                tag.at,
                tag.end,
                match kind {
                    Documented::Constant { error: true } => format!(
                        "{written} is written in the doc of a function, for an error it returns; \
                         the doc of an error constant is the reason of the error, in prose"
                    ),
                    Documented::Method => format!(
                        "{written} is written in the doc of a function of the contract, whose \
                         errors the compiler computes; a trait method has no body: say in \
                         the prose what an implementation returns"
                    ),
                    _ => format!(
                        "{written} is written in the doc of a function, for an error it \
                         returns; {} returns none",
                        kind.what()
                    ),
                },
            )),
            "param" | "error" => {
                if tag.word == "param" {
                    param_tag(tag, subject, &mut params, &mut out);
                } else {
                    error_tag(tag, scope, &mut errors, &mut out);
                }
                if let (Some((_, name)), Some((at, c))) = (&tag.name, tag.separator) {
                    out.push(finding(
                        at,
                        at + c.len_utf8(),
                        format!(
                            "`@{} {name}{}`: write `@{} {name} text`, the name then the text, \
                             without `{c}`",
                            tag.word,
                            if c == ':' || c == ';' {
                                c.to_string()
                            } else {
                                format!(" {c}")
                            },
                            tag.word
                        ),
                    ));
                }
            }
            word => {
                let message = foreign(word).unwrap_or_else(|| {
                    let known = ["param".to_owned(), "error".to_owned()];
                    let base = word
                        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                        .next()
                        .unwrap_or(word);
                    let close = match crate::names::nearest(base, &known).first() {
                        Some(close) => format!("; did you mean `@{close}`?"),
                        None => String::new(),
                    };
                    format!(
                        "{written} is not a Lucid doc tag: Lucid has two, `@param name text` \
                         and `@error ERR_NAME text`{close}"
                    )
                });
                out.push(finding(tag.at, tag.end, message));
            }
        }
    }
    for l in &reading.links {
        out.extend(link(l, &src[l.at..l.end], subject, scope));
    }
    if let (Documented::Function, Some(set)) = (kind, subject.errors) {
        out.extend(error_list(&reading, subject, set, scope, src));
    }
    if let Some(i) = reading.after_tags {
        let line = &doc.lines[i];
        out.push(finding(
            line.text_at,
            line.text_at + line.text.len(),
            "this paragraph follows the tags: the tags come last in a doc comment, after the \
             summary and the details; move it before the first tag"
                .to_owned(),
        ));
    }
    for (i, word) in &reading.headings {
        let lowered = word.to_ascii_lowercase();
        let (tag, form) = match lowered.as_str() {
            "errors" if kind == Documented::Function => ("@error", "`@error ERR_NAME text`"),
            "parameters" | "arguments" if tagged => ("@param", "`@param name text`"),
            _ => continue,
        };
        let line = &doc.lines[*i];
        let what = if tag == "@error" {
            "the error constants that the function returns"
        } else {
            "the parameters of the signature"
        };
        let shown = line.text.trim();
        out.push(finding(
            line.text_at,
            line.text_at + line.text.len(),
            format!(
                "the compiler does not read a section `{shown}`: write one {form} line per \
                 entry instead, which it checks against {what}"
            ),
        ));
    }
    out.sort_by_key(|f| (f.at, f.end));
    out
}
// The warnings of the doc comments of a library, a file without `contract`: what its
// declarations hold, and what documents nothing.
pub fn library(module: &Module) -> Vec<Finding> {
    let scope = Scope::of(module);
    let src = &module.source;
    let mut out = vec![];
    for d in module.decls.iter().filter(|d| d.origin == Origin::Source) {
        let kind = match &d.kind {
            DeclKind::Const(_, _, value) => Documented::Constant {
                error: is_err(value),
            },
            DeclKind::Struct(..) => Documented::Struct,
            DeclKind::Alias(..) => Documented::Alias,
            // A function of the library (v0.23): its `@error` list is compared with the errors
            // it returns where the library is checked alone (modules.rs, `alone`).
            DeclKind::Fn(_, n, params, ..) => {
                if let Some(doc) = &d.doc {
                    let subject = Subject::function(Documented::Function, n, params);
                    out.extend(check(doc, &subject, &scope, src));
                }
                continue;
            }
            _ => continue,
        };
        if let Some(doc) = &d.doc {
            out.extend(check(doc, &Subject::of(kind), &scope, src));
        }
        for doc in d.members.iter().flatten() {
            out.extend(check(doc, &Subject::of(Documented::Field), &scope, src));
        }
    }
    // A stray in the body of a function (v0.23) says so.
    let body = |at: At| {
        (module.decls.iter())
            .any(|d| matches!(d.kind, DeclKind::Fn(..)) && d.at <= at && at < d.end)
            .then_some("a function")
    };
    out.extend(module.strays.iter().map(|s| stray(s, body(s.at), false)));
    out.sort_by_key(|f| (f.at, f.end));
    out
}
// The warning of a stray comment (`unused-doc` or `doc-tag`). `body`: what it stands in, the
// body or the signature of a function (`a function`), or the block of `init` (v0.18);
// `contract`: the file has a `contract`.
pub fn stray(stray: &Stray, body: Option<&str>, contract: bool) -> Finding {
    let (name, message) = match stray.kind {
        StrayKind::Nothing if body.is_some() => (
            UNUSED_DOC,
            format!(
                "this doc comment documents nothing: a `///` comment documents a declaration; \
                 inside {}, write `//`",
                body.unwrap_or_default()
            ),
        ),
        StrayKind::Nothing => (
            UNUSED_DOC,
            "this doc comment documents nothing: a `///` comment goes just before the \
             declaration it documents"
                .to_owned(),
        ),
        StrayKind::Trailing => (
            UNUSED_DOC,
            "a doc comment stands on its own lines, just before the declaration it documents; \
             after code, write `//`"
                .to_owned(),
        ),
        StrayKind::Import => (
            UNUSED_DOC,
            format!(
                "an import takes no doc comment: an imported declaration keeps the doc of its own \
                 file{}",
                if contract {
                    "; to document the contract, write the doc just before `contract`"
                } else {
                    ""
                }
            ),
        ),
        StrayKind::Parameter => (
            UNUSED_DOC,
            "a parameter takes no doc comment: document it in the doc of the function, with \
             `@param name text`"
                .to_owned(),
        ),
        StrayKind::TupleField => (
            UNUSED_DOC,
            "a field of a tuple type takes no doc comment: declare a `struct`, whose fields take \
             one, or describe the field in the doc of the declaration"
                .to_owned(),
        ),
        StrayKind::Clarity => (
            UNUSED_DOC,
            "a `clarity` block takes no doc comment: write `//`".to_owned(),
        ),
        StrayKind::Init => (
            UNUSED_DOC,
            "`init` takes no doc comment: Clarity defines nothing there to document; write `//`"
                .to_owned(),
        ),
        StrayKind::Block => (
            DOC_TAG,
            "`/** … */` is an ordinary comment in Lucid: a doc comment is written with `///` at \
             the start of each line"
                .to_owned(),
        ),
        StrayKind::Inner if contract => (
            DOC_TAG,
            "`//!` is an ordinary comment in Lucid: document the contract with `///` lines just \
             before `contract`"
                .to_owned(),
        ),
        StrayKind::Inner => (
            DOC_TAG,
            "`//!` is an ordinary comment in Lucid: a module has no doc comment of its own; \
             document each of its declarations with `///`"
                .to_owned(),
        ),
    };
    Finding {
        name,
        at: stray.at,
        end: stray.end,
        message,
    }
}

// What the published Clarity holds of the doc comments (v0.13, step 13d-4), from `doc_comments`
// in lucid.json or `--doc-comments`: nothing (the default), the first paragraph of each
// published declaration, or every line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    None,
    Summary,
    Full,
}
impl Mode {
    pub fn parse(text: &str) -> Option<Mode> {
        match text {
            "none" => Some(Mode::None),
            "summary" => Some(Mode::Summary),
            "full" => Some(Mode::Full),
            _ => None,
        }
    }
    // As the manifest writes it (`lucidc verify`, v0.17).
    pub fn name(self) -> &'static str {
        match self {
            Mode::None => "none",
            Mode::Summary => "summary",
            Mode::Full => "full",
        }
    }
}
// A doc comment that cannot be published: where, and why.
pub type Unpublishable = (At, At, String);
// The lines of `doc` in the published Clarity, without their `;; `: the first paragraph in the
// mode `summary`, every line in the mode `full`, blank lines at either end left out. A link
// resolved by `name` (a Lucid name, a member `A.m`, to the name it publishes) becomes that name
// between backticks; `@param token_id text` becomes `@param token-id; text`, the form of
// Clarigen and of the SIP-014 draft, followed by a blank line when another line follows the
// parameters; `@error ERR_X text` gives the published name of the constant. A line that cannot
// be published is an error: a character outside printable ASCII (a deploy transaction refuses
// it, even in a comment), or a directive of Clarinet (`#[` at its start, `@format-ignore`).
pub fn published(
    doc: &Doc,
    mode: Mode,
    name: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<String>, Unpublishable> {
    let reading = doc.read();
    let kinds = &reading.lines;
    let mut chosen: Vec<usize> = match mode {
        Mode::None => return Ok(vec![]),
        Mode::Full => (0..doc.lines.len()).collect(),
        // The first paragraph: from the first line that is not blank to a blank line or a tag.
        Mode::Summary => kinds
            .iter()
            .enumerate()
            .skip_while(|(_, k)| **k == Line::Blank)
            .take_while(|(_, k)| matches!(k, Line::Prose | Line::Code))
            .map(|(i, _)| i)
            .collect(),
    };
    while chosen.last().is_some_and(|&i| kinds[i] == Line::Blank) {
        chosen.pop();
    }
    let start = chosen
        .iter()
        .position(|&i| kinds[i] != Line::Blank)
        .unwrap_or(chosen.len());
    chosen.drain(..start);
    let param = |i: usize| match kinds[i] {
        Line::Tag(k) | Line::More(k) => reading.tags[k].word == "param",
        _ => false,
    };
    let mut out = vec![];
    for (n, &i) in chosen.iter().enumerate() {
        let line = &doc.lines[i];
        if let Some((offset, c)) = line
            .text
            .char_indices()
            .find(|(_, c)| !(*c == '\t' || (' '..='~').contains(c)))
        {
            let at = line.text_at + offset;
            return Err((
                at,
                at + c.len_utf8(),
                format!(
                    "`{c}` cannot be published in the Clarity: a deploy transaction carries \
                     printable ASCII only, comments included; write it in ASCII, or publish no \
                     doc comments (`doc_comments`: `none`)"
                ),
            ));
        }
        let text = match kinds[i] {
            Line::Blank => String::new(),
            Line::Code => line.text.clone(),
            Line::Prose | Line::More(_) => convert(line, line.text_at, &reading.links, name),
            Line::Tag(k) => {
                let tag = &reading.tags[k];
                let rest = convert(line, tag.rest, &reading.links, name);
                match (&tag.name, tag.word.as_str()) {
                    (Some((_, written)), "param" | "error") => {
                        let shown = name(written).unwrap_or_else(|| written.clone());
                        let separator = if tag.word == "param" { ";" } else { "" };
                        let rest = rest.trim();
                        if rest.is_empty() {
                            format!("@{} {shown}{separator}", tag.word)
                        } else {
                            format!("@{} {shown}{separator} {rest}", tag.word)
                        }
                    }
                    _ => convert(line, line.text_at, &reading.links, name),
                }
            }
        };
        let text = text.trim_end().to_owned();
        let trimmed = text.trim_start();
        if trimmed.starts_with("#[") || text.contains("@format-ignore") {
            let what = if trimmed.starts_with("#[") {
                "Clarinet reads a comment that starts with `#[` as an annotation of the contract \
                 (`;; #[allow(…)]`)"
            } else {
                "the formatter of Clarinet reads `@format-ignore` in a comment as a directive"
            };
            return Err((
                line.text_at,
                line.text_at + line.text.len(),
                format!("this line cannot be published in the Clarity: {what}; reword it"),
            ));
        }
        out.push(text);
        // The parameters end with a blank line when another line follows them.
        let next = chosen.get(n + 1).copied();
        if param(i) && next.is_some_and(|j| kinds[j] != Line::Blank && !param(j)) {
            out.push(String::new());
        }
    }
    Ok(out)
}
// The text of `line` from `from` (a position in the source), each link that `name` resolves
// written as the name it publishes, between backticks.
fn convert(
    line: &DocLine,
    from: At,
    links: &[Link],
    name: &dyn Fn(&str) -> Option<String>,
) -> String {
    let end = line.text_at + line.text.len();
    let mut out = String::new();
    let mut at = from.max(line.text_at);
    for link in links {
        if link.at < at || link.end > end {
            continue;
        }
        let Some(published) = name(&link.name) else {
            continue;
        };
        out.push_str(&line.text[at - line.text_at..link.at - line.text_at]);
        out.push_str(&names::code(&published));
        at = link.end;
    }
    out.push_str(&line.text[at - line.text_at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{DeclKind, Module};
    use crate::parser::Parser;

    fn parse(src: &str) -> Module {
        Parser::parse(src).unwrap_or_else(|e| panic!("{src}: {e}"))
    }
    // The texts of the lines of a doc comment.
    fn texts(doc: &Option<Doc>) -> Vec<&str> {
        doc.iter()
            .flat_map(|d| d.lines.iter().map(|l| l.text.as_str()))
            .collect()
    }
    // The strays of a source: their kind and the text they underline.
    fn strays(src: &str) -> Vec<(StrayKind, &str)> {
        parse(src)
            .strays
            .iter()
            .map(|s| (s.kind, &src[s.at..s.end]))
            .collect()
    }
    #[test]
    fn a_doc_line_is_three_slashes() {
        // The comments after the first token of `src` (`x`), or from its start.
        let kinds = |src: &str| -> Vec<String> {
            let from = usize::from(src.starts_with('x'));
            comments(src, from, src.len())
                .into_iter()
                .map(|(_, _, c)| match c {
                    Comment::Doc(line) => format!("doc {:?} at {}", line.text, line.text_at),
                    Comment::Trailing => "trailing".into(),
                    Comment::Block => "block".into(),
                    Comment::Inner => "inner".into(),
                    Comment::Plain => "plain".into(),
                })
                .collect()
        };
        // One space after `///` is not part of the text; the end of the line is dropped, a CRLF
        // included; `////` is a separator, not a doc line.
        assert_eq!(
            kinds("/// a  \n///b\n///   c\r\n///\n//// d\n// e\n"),
            [
                "doc \"a\" at 4",
                "doc \"b\" at 11",
                "doc \"  c\" at 17",
                "doc \"\" at 25",
                "plain",
                "plain"
            ]
        );
        // `/**` opens a block that looks like a doc comment; `/**/` and `/***` do not.
        assert_eq!(
            kinds("/** a */ /**/ /*** b */ /* c */ //! d"),
            ["block", "plain", "plain", "plain", "inner"]
        );
        // After code on the same line, `///` documents nothing.
        assert_eq!(
            kinds("x /// a\n /* b */ /// c\n  /// d"),
            ["trailing", "plain", "trailing", "doc \"d\" at 29"]
        );
    }
    #[test]
    fn a_doc_comment_belongs_to_the_declaration_that_follows() {
        let src = "/// The contract.\n\
            ///\n\
            // An ordinary comment between doc lines.\n\
            \n\
            /// Second paragraph.\n\
            @allow(unwrap-panic)\n\
            /// After the attribute.\n\
            contract Doc {\n\
            /// A constant.\n\
            const ERR_X = err(1);\n\
            /// A state.\n\
            state count: uint = 0;\n\
            /// A map.\n\
            map m: Map<uint, uint>;\n\
            /// A token.\n\
            token coin: Fungible;\n\
            /// An NFT.\n\
            token art: NonFungible<uint>;\n\
            /// A struct.\n\
            struct S {\n\
            /// Field a.\n\
            a: uint,\n\
            b: uint,\n\
            /// Field c.\n\
            @name(\"x\")\n\
            c: uint,\n\
            }\n\
            /// An alias.\n\
            type Memo = Buff<34>?;\n\
            /// A trait.\n\
            trait feed {\n\
            /// A method.\n\
            fn price(a: principal): Result<uint, uint>;\n\
            fn other(): Result<uint, uint>;\n\
            }\n\
            /// Before the attributes.\n\
            @allow(unwrap-panic)\n\
            /// Between them.\n\
            @name(\"f-x\")\n\
            /// After them.\n\
            public fn f(o: uint?): Result<uint, uint> { return ok(o!); }\n\
            readonly fn g(): uint { return 1; }\n\
            }";
        let module = parse(src.replace("@name(\"x\")\n", "").as_str());
        assert_eq!(
            texts(&module.doc),
            [
                "The contract.",
                "",
                "Second paragraph.",
                "After the attribute."
            ]
        );
        let docs: Vec<(String, Vec<&str>)> = module
            .decls
            .iter()
            .map(|d| {
                let name = match &d.kind {
                    DeclKind::Const(n, ..)
                    | DeclKind::State(n, ..)
                    | DeclKind::Map(n, ..)
                    | DeclKind::Ft(n, _)
                    | DeclKind::Nft(n, _)
                    | DeclKind::Alias(n, _)
                    | DeclKind::Trait(n, _)
                    | DeclKind::Fn(_, n, ..) => n.text.clone(),
                    DeclKind::Struct(n, _) => n.clone(),
                    _ => String::new(),
                };
                (name, texts(&d.doc))
            })
            .collect();
        let expected: Vec<(String, Vec<&str>)> = [
            ("ERR_X", vec!["A constant."]),
            ("count", vec!["A state."]),
            ("m", vec!["A map."]),
            ("coin", vec!["A token."]),
            ("art", vec!["An NFT."]),
            ("S", vec!["A struct."]),
            ("Memo", vec!["An alias."]),
            ("feed", vec!["A trait."]),
            (
                "f",
                vec!["Before the attributes.", "Between them.", "After them."],
            ),
            ("g", vec![]),
        ]
        .into_iter()
        .map(|(n, d)| (n.to_owned(), d))
        .collect();
        assert_eq!(docs, expected);
        let members = |name: &str| -> Vec<Vec<&str>> {
            let d = module
                .decls
                .iter()
                .find(|d| match &d.kind {
                    DeclKind::Struct(n, _) => n == name,
                    DeclKind::Trait(n, _) => n.text == name,
                    _ => false,
                })
                .unwrap();
            d.members.iter().map(texts).collect()
        };
        assert_eq!(members("S"), [vec!["Field a."], vec![], vec!["Field c."]]);
        assert_eq!(members("feed"), [vec!["A method."], vec![]]);
        assert!(module.strays.is_empty(), "{:?}", module.strays);
        // A library: its structs, aliases and constants, the first one included.
        let library = parse("/// A.\nconst A = 1u;\n/// S.\nstruct S {\n/// x.\n x: uint }");
        assert_eq!(texts(&library.decls[0].doc), ["A."]);
        assert_eq!(texts(&library.decls[1].doc), ["S."]);
        assert_eq!(texts(&library.decls[1].members[0]), ["x."]);
        assert!(library.strays.is_empty());
        // `@name` before a field is refused as before, its doc comment read.
        assert!(Parser::parse(src).is_err());
    }
    #[test]
    fn a_doc_comment_before_nothing_to_document_is_kept_apart() {
        use StrayKind::*;
        let src = "//! Header.\n//! Two lines.\n/// Before an import.\nimport { A } from \"./a.luc\";\n\
            /** Block. */\n/// The contract.\ncontract C {\n\
            /// Raw.\nclarity { (define-constant B u1) }\n\
            const X = 1u; /// Trailing.\n\
            map m: Map<{\n/// In a tuple type.\n a: uint }, uint>;\n\
            public fn f(\n/// A parameter.\n@name(\"aa\") a: uint): Result<bool, uint> {\n\
            /// A statement.\n\n/// Same gap.\nlet b = a;\nprint(b);\nreturn ok(true);\n/// The end of the body.\n}\n\
            /** Before g. */ readonly fn g(): uint { return 1; }\n\
            trait i { fn m(\n/// Method parameter.\n x: uint): Result<bool, uint>; /// Last.\n }\n\
            /// End of the contract.\n}\n/// End of the file.";
        assert_eq!(
            strays(src),
            [
                (Inner, "//!"),
                (Import, "/// Before an import."),
                (Block, "/**"),
                (Clarity, "/// Raw."),
                (Trailing, "/// Trailing."),
                (TupleField, "/// In a tuple type."),
                (Parameter, "/// A parameter."),
                (Nothing, "/// A statement."),
                (Nothing, "/// The end of the body."),
                (Block, "/**"),
                (Parameter, "/// Method parameter."),
                (Trailing, "/// Last."),
                (Nothing, "/// End of the contract."),
                (Nothing, "/// End of the file."),
            ]
        );
        // `/**` before a declaration is reported under its `@allow`: its scope is the keyword.
        let module = parse(src);
        let g = src.find("readonly fn g").unwrap();
        assert_eq!(
            module
                .strays
                .iter()
                .filter(|s| s.kind == Block)
                .map(|s| s.scope)
                .collect::<Vec<_>>(),
            [src.find("contract C").unwrap(), g]
        );
        // `//!` is reported at the top of the file only.
        assert_eq!(strays("contract C {\n//! Not at the top.\n}"), []);
    }
    #[test]
    fn the_tags_of_a_doc_comment_are_read() {
        let doc = |text: &str| Doc {
            lines: text
                .lines()
                .enumerate()
                .map(|(i, t)| DocLine {
                    at: i * 1000,
                    text_at: i * 1000 + 4,
                    text: t.to_owned(),
                })
                .collect(),
        };
        let reading = doc(
            "Moves tokens.\n\n```\n@param inside a fence\n# Errors\n```\n# Errors\n\
             @param amount The amount,\n  continued.\n@param who: The receiver.\n\n\
             @error ERR_X - When.\n@custom:error x\nProse after a tag.\n\nProse after the tags.",
        )
        .read();
        let tags: Vec<(String, Option<String>, Option<char>, String)> = reading
            .tags
            .iter()
            .map(|t| {
                (
                    t.word.clone(),
                    t.name.as_ref().map(|n| n.1.clone()),
                    t.separator.map(|s| s.1),
                    t.text.clone(),
                )
            })
            .collect();
        assert_eq!(
            tags,
            [
                (
                    "param".into(),
                    Some("amount".into()),
                    None,
                    "The amount,\ncontinued.".into()
                ),
                (
                    "param".into(),
                    Some("who".into()),
                    Some(':'),
                    "The receiver.".into()
                ),
                (
                    "error".into(),
                    Some("ERR_X".into()),
                    Some('-'),
                    "When.".into()
                ),
                (
                    "custom:error".into(),
                    None,
                    None,
                    "x\nProse after a tag.".into()
                ),
            ]
        );
        // The heading in the fence is code; the one after it is a heading.
        assert_eq!(reading.headings, [(6, "Errors".to_owned())]);
        assert_eq!(reading.after_tags, Some(15));
        // `@param` reads a kebab-case name whole, for its warning; `-1` is not a separator.
        let reading = doc("@param token-id The id.\n@param delta -1 to go down.").read();
        assert_eq!(reading.tags[0].name.as_ref().unwrap().1, "token-id");
        assert_eq!(reading.tags[1].separator, None);
        assert_eq!(reading.tags[1].text, "-1 to go down.");
        // An `@` that starts no word is text.
        assert!(doc("@ 1\n@1").read().tags.is_empty());
    }
    #[test]
    fn the_links_of_a_doc_comment_are_read() {
        let links = |text: &str| -> Vec<(String, String)> {
            let doc = Doc {
                lines: text
                    .lines()
                    .enumerate()
                    .map(|(i, t)| DocLine {
                        at: i * 1000,
                        text_at: i * 1000,
                        text: t.to_owned(),
                    })
                    .collect(),
            };
            doc.read()
                .links
                .iter()
                .map(|l| {
                    let line = &doc.lines[l.at / 1000].text;
                    (l.name.clone(), line[l.at % 1000..l.end % 1000].to_owned())
                })
                .collect()
        };
        let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> {
            list.iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect()
        };
        assert_eq!(
            links("See [mint], [`get_balance`], [Quote.price], [`raw-sum`] and [get-balance]."),
            pairs(&[
                ("mint", "[mint]"),
                ("get_balance", "[`get_balance`]"),
                ("Quote.price", "[Quote.price]"),
                ("raw-sum", "[`raw-sum`]"),
                ("get-balance", "[get-balance]"),
            ])
        );
        // Not links: a code span, a link with a URL or a reference, a definition, indexing, an
        // escaped bracket, a list, the box of a task, a fenced block, a name that starts with a
        // digit, a quoted name with a space.
        assert_eq!(
            links(
                "`[mint]` [text](https://x.y) [text][ref] balances[who] f(x)[0] \\[mint\\] \
                 [1, 2] [1a] [`a b`]\n[ref]: https://x.y\n- [x] done\n1. [x] done\n```\n[mint]\n```"
            ),
            []
        );
        // In the text of a tag, and after a code span on the same line.
        assert_eq!(
            links("@param amount See [limit].\n`a` then [b]"),
            pairs(&[("limit", "[limit]"), ("b", "[b]")])
        );
    }
    #[test]
    fn the_published_lines_of_a_doc_comment() {
        let doc = |text: &str| Doc {
            lines: text
                .lines()
                .enumerate()
                .map(|(i, t)| DocLine {
                    at: i * 1000,
                    text_at: i * 1000,
                    text: t.to_owned(),
                })
                .collect(),
        };
        let name = |n: &str| -> Option<String> {
            match n {
                "token_id" => Some("token-id".into()),
                "Quote.unit_price" => Some("Quote.unit-price".into()),
                "ERR_X" | "Quote" => Some(n.into()),
                _ => None,
            }
        };
        let text = "\nMoves [token_id], a [Quote.unit_price];\nsecond line [nothing].\n\nDetails.\n```\n[token_id] in code\n```\n\n@param token_id: The [Quote].\n  More.\n@error ERR_X\n@notice As written.\n\n";
        let lines = |mode| published(&doc(text), mode, &name).unwrap();
        assert_eq!(lines(Mode::None), Vec::<String>::new());
        assert_eq!(
            lines(Mode::Summary),
            [
                "Moves `token-id`, a `Quote.unit-price`;",
                "second line [nothing]."
            ]
        );
        assert_eq!(
            lines(Mode::Full),
            [
                "Moves `token-id`, a `Quote.unit-price`;",
                "second line [nothing].",
                "",
                "Details.",
                "```",
                "[token_id] in code",
                "```",
                "",
                "@param token-id; The `Quote`.",
                "  More.",
                "",
                "@error ERR_X",
                "@notice As written."
            ]
        );
        // A doc that starts with its tags has no summary.
        assert_eq!(
            published(&doc("@param token_id The id."), Mode::Summary, &name).unwrap(),
            Vec::<String>::new()
        );
        // What cannot be published, at its position.
        let refused = |text: &str, mode| published(&doc(text), mode, &name).unwrap_err();
        assert_eq!(refused("A µ.", Mode::Summary).0, 2);
        assert_eq!(refused("A.\n\nIn µ.", Mode::Full).0, 2003);
        assert!(published(&doc("A.\n\nIn µ."), Mode::Summary, &name).is_ok());
        assert!(refused(" #[allow(x)]", Mode::Full).2.contains("`#[`"));
        assert!(refused("see @format-ignore", Mode::Full)
            .2
            .contains("@format-ignore"));
        // A tab is printable for Clarity.
        assert_eq!(
            published(&doc("a\tb"), Mode::Full, &name).unwrap(),
            ["a\tb"]
        );
    }
    #[test]
    fn the_clarity_holds_the_doc_comments_of_its_mode() {
        let src = "/// The contract.\ncontract C {\n\
            /// The reason.\nconst ERR_X = err(1);\n\
            /// A record, published nowhere.\nstruct S {\n/// µ.\na: uint }\n\
            /// Records by [S].\nmap m: Map<uint, S>;\n\
            /// A feed.\ntrait feed {\n/// The price of [asset].\n///\n/// @param asset The asset.\n\
            fn price(asset: principal): Result<uint, uint>;\nfn other(): Result<uint, uint>; }\n\
            /// Sets [k].\n///\n/// @param k The key.\n/// @error ERR_X Always.\n\
            public fn set(k: uint): Result<bool, uint> {\nrequire(k > 0, ERR_X);\nm[k] = { a: k };\n\
            return ok(helper()); }\n\
            /// A helper.\nprivate fn helper(): bool { return true; } }";
        let compiled = |mode| {
            let mut module = Parser::parse(src).unwrap();
            module.emission = mode;
            let typed = crate::typer::check(&module, None);
            assert!(typed.errors.is_empty());
            crate::lower::lower(src, 7, &module, None, &typed)
                .unwrap()
                .program
                .text
        };
        let none = compiled(Mode::None);
        assert!(!none.contains(";;"));
        assert_eq!(none, crate::lower::compile(src, 7).unwrap().program.text);
        let summary = compiled(Mode::Summary);
        assert!(summary.starts_with(";; The contract.\n\n;; The reason.\n(define-constant ERR_X"));
        assert!(summary.contains(";; The reason.\n(define-constant ERR_X"));
        assert!(summary.contains(";; Records by `S`.\n(define-map m"));
        assert!(summary.contains(
            ";; A feed.\n(define-trait feed (\n  ;; The price of `asset`.\n  (price (principal) (response uint uint))\n  (other () (response uint uint))))"
        ));
        assert!(summary.contains(";; Sets `k`.\n(define-public (set"));
        assert!(summary.contains("\n\n(define-private (helper)"));
        let full = compiled(Mode::Full);
        assert!(
            full.contains(";; Sets `k`.\n;;\n;; @param k; The key.\n;;\n;; @error ERR_X Always.\n")
        );
        assert!(full.contains(";; A helper.\n(define-private (helper)"));
        assert!(full.contains("  ;; @param asset; The asset.\n  (price"));
        // Comments aside, the same forms.
        let forms = |text: &str| -> String {
            text.lines()
                .filter(|l| !l.trim_start().starts_with(";;"))
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .replace("( ", "(")
        };
        assert_eq!(forms(&summary), forms(&none));
        assert_eq!(forms(&full), forms(&none));
    }
    #[test]
    fn doc_comments_change_nothing_in_the_clarity() {
        let documented = "/// The contract.\ncontract C {\n\
            /// The reason.\nconst ERR_X = err(1);\n\
            /// A record.\nstruct S {\n/// Field.\na: uint }\n\
            /// A map.\nmap m: Map<uint, S>;\n\
            /// A feed.\ntrait feed { /// Price.\n/// @param a The asset.\nfn price(a: principal): Result<uint, uint>; }\n\
            /// Sets.\n///\n/// @param k The key.\n/// @error ERR_X Always.\n\
            public fn set(k: uint): Result<bool, uint> {\n/// Inside.\nrequire(k > 0, ERR_X);\nm[k] = { a: k };\nreturn ok(true);\n} }";
        let plain: String = documented
            .lines()
            .map(|l| match l.find("///") {
                Some(i) => &l[..i],
                None => l,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(documented, plain);
        let compiled = |src: &str| crate::lower::compile(src, 7).unwrap().program.text;
        assert_eq!(compiled(documented), compiled(&plain));
    }
}
