// Doc comments (v0.13, step 13d). A `///` line before a declaration documents it: the parser
// attaches the lines to the declaration (`Decl::doc`, `Module::doc` for the contract), and keeps
// what documents nothing (`Module::strays`). The text is Markdown: its first paragraph is the
// summary; two tags, `@param name text` and `@error ERR_NAME text`, come last. This file reads
// the comments and checks their form: `unused-doc` for a doc comment that documents nothing,
// `doc-tag` for a tag or a text that Lucid does not read as the writer meant. Nothing here
// changes the Clarity.
use crate::ast::At;
use crate::lexer::Lexer;

pub const UNUSED_DOC: &str = "unused-doc";
pub const DOC_TAG: &str = "doc-tag";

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
    // The text after the name, with the lines that continue it, joined by line breaks.
    pub text: String,
}
// A doc comment read: its tags, and what stands out of place.
#[derive(Debug, Default)]
pub struct Reading {
    pub tags: Vec<Tag>,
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
                continue;
            }
            if text.is_empty() {
                open = false;
                continue;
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
                reading.tags.push(tag);
                continue;
            }
            if open {
                // A line that continues the tag above it.
                if let Some(tag) = reading.tags.last_mut() {
                    tag.text.push('\n');
                    tag.text.push_str(text);
                }
                continue;
            }
            if !reading.tags.is_empty() {
                reading.after_tags.get_or_insert(i);
            }
            if let Some(found) = fence(text) {
                fenced = Some(found);
            } else if let Some(word) = heading(text) {
                reading.headings.push((i, word));
            }
        }
        reading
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
    // A method of an interface.
    Method,
    // A constant, and whether its value is `err(…)`.
    Constant { error: bool },
    State,
    Map,
    Token,
    Struct,
    Field,
    Alias,
    Interface,
}
impl Documented {
    fn what(self) -> &'static str {
        match self {
            Documented::Contract => "the contract",
            Documented::Function => "a function",
            Documented::Method => "an interface method",
            Documented::Constant { error: true } => "an error constant",
            Documented::Constant { error: false } => "a constant",
            Documented::State => "a state variable",
            Documented::Map => "a map",
            Documented::Token => "a token",
            Documented::Struct => "a struct",
            Documented::Field => "a field",
            Documented::Alias => "a type alias",
            Documented::Interface => "an interface",
        }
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
// The `doc-tag` warnings of the doc comment of a declaration of kind `kind`.
pub fn check(doc: &Doc, kind: Documented) -> Vec<Finding> {
    let reading = doc.read();
    let mut out = vec![];
    let tagged = matches!(kind, Documented::Function | Documented::Method);
    for tag in &reading.tags {
        let written = format!("`@{}`", tag.word);
        match tag.word.as_str() {
            "param" if !tagged => out.push(finding(
                tag.at,
                tag.end,
                format!(
                    "{written} documents a parameter of a function or of an interface method; \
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
                         errors the compiler computes; an interface method has no body: say in \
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
pub fn library(module: &crate::ast::Module) -> Vec<Finding> {
    use crate::ast::{DeclKind, Origin};
    let mut out = vec![];
    for d in module.decls.iter().filter(|d| d.origin == Origin::Source) {
        let kind = match &d.kind {
            DeclKind::Const(_, _, value) => Documented::Constant {
                error: is_err(value),
            },
            DeclKind::Struct(..) => Documented::Struct,
            DeclKind::Alias(..) => Documented::Alias,
            _ => continue,
        };
        if let Some(doc) = &d.doc {
            out.extend(check(doc, kind));
        }
        for doc in d.members.iter().flatten() {
            out.extend(check(doc, Documented::Field));
        }
    }
    out.extend(module.strays.iter().map(|s| stray(s, false, false)));
    out.sort_by_key(|f| (f.at, f.end));
    out
}
// The warning of a stray comment (`unused-doc` or `doc-tag`). `function`: it stands in the body
// or the signature of a function; `contract`: the file has a `contract`.
pub fn stray(stray: &Stray, function: bool, contract: bool) -> Finding {
    let (name, message) = match stray.kind {
        StrayKind::Nothing if function => (
            UNUSED_DOC,
            "this doc comment documents nothing: a `///` comment documents a declaration; inside \
             a function, write `//`"
                .to_owned(),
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
            fungible coin: Token;\n\
            /// An NFT.\n\
            nonfungible art: Token<uint>;\n\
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
            /// An interface.\n\
            interface feed {\n\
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
                    | DeclKind::Interface(n, _)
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
            ("feed", vec!["An interface."]),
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
                    DeclKind::Interface(n, _) => n.text == name,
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
            interface i { fn m(\n/// Method parameter.\n x: uint): Result<bool, uint>; /// Last.\n }\n\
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
    fn doc_comments_change_nothing_in_the_clarity() {
        let documented = "/// The contract.\ncontract C {\n\
            /// The reason.\nconst ERR_X = err(1);\n\
            /// A record.\nstruct S {\n/// Field.\na: uint }\n\
            /// A map.\nmap m: Map<uint, S>;\n\
            /// A feed.\ninterface feed { /// Price.\n/// @param a The asset.\nfn price(a: principal): Result<uint, uint>; }\n\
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
