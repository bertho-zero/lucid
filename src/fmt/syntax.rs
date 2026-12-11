// The formatter's reading of a source: the grammar of parser.rs, followed token by token, gives
// a document (doc.rs) instead of a tree. Comments and blank lines are not stored anywhere: they
// are read from the gap between two tokens. A comment on the line of the token before it trails
// that token; a block comment on the line of the token after it, before it, is glued to it; the
// others stand on their own lines.
use super::doc::*;
use crate::ast::{fail, At, Result};
use crate::lexer::{Kind, Lexer};
// The precedence of the parser, so that a chain is laid out as it is read.
use crate::parser::{precedence, UNARY};

#[derive(Clone, Debug)]
struct Comment {
    text: String,
    // On the line of the token, before it: `/* c */ x`.
    glued: bool,
    // A blank line before it.
    blank: bool,
}
// The comments before a token, and whether a blank line precedes its line.
#[derive(Clone, Debug, Default)]
struct Lead {
    comments: Vec<Comment>,
    blank: bool,
}
impl Lead {
    // A blank line before the first comment that stands on its own line, or before the token.
    fn first_blank(&self) -> bool {
        match self.comments.iter().find(|c| !c.glued) {
            Some(c) => c.blank,
            None => self.blank,
        }
    }
}
#[derive(Clone, Debug)]
struct Tok {
    kind: Kind,
    // As printed: the source from `at` to `end`.
    text: String,
    at: At,
    end: At,
    lead: Lead,
    // The comments after the token on its line.
    trail: Vec<String>,
}
// Where the nested block comment that starts at `i` ends (the lexer checked it).
pub fn block_end(src: &str, mut i: usize) -> usize {
    let b = src.as_bytes();
    let mut depth = 0usize;
    while i + 1 < b.len() {
        match (b[i], b[i + 1]) {
            (b'/', b'*') => {
                depth += 1;
                i += 2;
            }
            (b'*', b'/') => {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return i;
                }
            }
            _ => i += 1,
        }
    }
    b.len()
}
// The comments between the end of a token, `from`, and the start of the next, `to`: those that
// trail the first, and those before the second. `start`: there is no token before.
fn gap(src: &str, from: At, to: At, start: bool) -> (Vec<String>, Lead) {
    let b = src.as_bytes();
    // Each comment: the line breaks before it, its start and its end.
    let mut pieces: Vec<(usize, At, At)> = vec![];
    let mut newlines = 0;
    let mut i = from;
    loop {
        while i < to && b[i].is_ascii_whitespace() {
            newlines += usize::from(b[i] == b'\n');
            i += 1;
        }
        if i >= to {
            break;
        }
        let at = i;
        if src[i..].starts_with("//") {
            i += src[i..to].find('\n').unwrap_or(to - i);
        } else {
            i = block_end(src, i);
        }
        pieces.push((newlines, at, i));
        newlines = 0;
    }
    let after = newlines;
    let inside = |k: usize| src[pieces[k].1..pieces[k].2].matches('\n').count();
    let mut trail = vec![];
    let mut lead = Lead::default();
    // Line breaks between the token before and the comment.
    let mut before = usize::from(start);
    for k in 0..pieces.len() {
        let (nl, at, end) = pieces[k];
        before += nl;
        let raw = &src[at..end];
        let line = raw.starts_with("//");
        // The end of a line comment loses its spaces (and the `\r` of a CRLF file).
        let text = if line { raw.trim_end() } else { raw }.to_owned();
        let later: usize = (k + 1..pieces.len())
            .map(|j| pieces[j].0 + inside(j))
            .sum::<usize>()
            + after
            + inside(k);
        let glued = later == 0 && !line;
        if before == 0 && !glued {
            trail.push(text);
        } else {
            if glued && !lead.comments.iter().any(|c| c.glued) {
                lead.blank = nl >= 2;
            }
            lead.comments.push(Comment {
                text,
                glued,
                blank: nl >= 2,
            });
        }
        before += inside(k);
    }
    if !lead.comments.iter().any(|c| c.glued) {
        lead.blank = after >= 2;
    }
    (trail, lead)
}
// How a block ends (parser.rs, `End`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    Value,
    Return,
    Open,
}
// The uses of an `if` chain or a `match`, from how their branches end (parser.rs, `shape`).
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Value,
    Statement,
    Diverging,
    Other,
}
fn shape(ends: &[Option<End>], complete: bool) -> Shape {
    let open = !complete || ends.contains(&Some(End::Open));
    let value = ends.iter().any(|e| matches!(e, Some(End::Value)));
    let bare = ends.contains(&None);
    match (open, value, bare) {
        (true, true, _) => Shape::Other,
        (true, false, _) => Shape::Statement,
        (false, false, false) => Shape::Diverging,
        _ => Shape::Value,
    }
}
// A block read: its braces, its items, the comments before `}`.
struct Block {
    open: Doc,
    items: Vec<(Lead, Doc)>,
    close_lead: Lead,
    close: Doc,
    end: End,
    // Only a final value: an expression between braces.
    value: bool,
}
// An `if` chain or a `match`: its document, whether it is a statement, and whether every
// branch of the statement returns.
struct Cond {
    doc: Doc,
    statement: bool,
    diverges: bool,
}
// An expression: a document, or a chain of operators of one precedence, laid out as a whole.
enum E {
    // `true`: a last argument that may break alone (a tuple, a list, an `if`, a `match`, an
    // asset block).
    Leaf(Doc, bool),
    Infix {
        prec: u8,
        first: Box<E>,
        rest: Vec<(Doc, E)>,
    },
}
impl E {
    fn doc(self) -> Doc {
        self.doc_in(true)
    }
    // `indented`: a chain that breaks indents its continuation one level; not when it is all a
    // bracket holds, its operators then at the indentation of its first operand.
    fn doc_in(self, indented: bool) -> Doc {
        match self {
            E::Leaf(d, _) => d,
            E::Infix { first, rest, .. } => {
                let mut tail = vec![];
                for (op, e) in rest {
                    tail.extend([Doc::Line, op, text(" "), e.doc()]);
                }
                let tail = if indented {
                    indent(concat(tail))
                } else {
                    concat(tail)
                };
                let first = first.doc();
                if will_break(&first) {
                    // `} ?? return e`: the operators follow a block that breaks.
                    concat(vec![first, group(tail)])
                } else {
                    group(concat(vec![first, tail]))
                }
            }
        }
    }
    fn hugs(&self) -> bool {
        matches!(self, E::Leaf(_, true))
    }
}
// `e op rhs`: a chain of one precedence grows, `??` to the right, the others to the left.
fn infix(prec: u8, right: bool, lhs: E, op: Doc, rhs: E) -> E {
    match (lhs, rhs) {
        (
            E::Infix {
                prec: p,
                first,
                mut rest,
            },
            rhs,
        ) if p == prec && !right => {
            rest.push((op, rhs));
            E::Infix { prec, first, rest }
        }
        (
            lhs,
            E::Infix {
                prec: p,
                first,
                rest,
            },
        ) if p == prec && right => {
            let mut all = vec![(op, *first)];
            all.extend(rest);
            E::Infix {
                prec,
                first: Box::new(lhs),
                rest: all,
            }
        }
        (lhs, rhs) => E::Infix {
            prec,
            first: Box::new(lhs),
            rest: vec![(op, rhs)],
        },
    }
}

// The items of a comma list, read up to its closing token.
struct List {
    open: Tok,
    items: Vec<E>,
    commas: Vec<Tok>,
    close_lead: Lead,
    close: Tok,
}

pub struct Reader<'a> {
    src: &'a str,
    lex: Lexer<'a>,
    t: Tok,
    groups: usize,
    // The end of the last token consumed.
    end: At,
    // The tokens and the comments read, in order: the check of the output compares them.
    pub tokens: Vec<(At, At, String)>,
    pub comments: Vec<String>,
    // Reading the block of a property (v0.20), where `assume(c)` and `assert(c)` are
    // instructions, as a match arm too.
    property: bool,
}
impl<'a> Reader<'a> {
    pub fn new(src: &'a str) -> Result<Self> {
        let mut lex = Lexer::new(src);
        let first = lex.next()?;
        let end = lex.pos;
        let (_, lead) = gap(src, 0, first.at, true);
        let comments = lead.comments.iter().map(|c| c.text.clone()).collect();
        let t = Tok {
            kind: first.kind,
            text: src[first.at..end].to_owned(),
            at: first.at,
            end,
            lead,
            trail: vec![],
        };
        Ok(Self {
            src,
            lex,
            t,
            groups: 0,
            property: false,
            end: 0,
            tokens: vec![],
            comments,
        })
    }
    // The current token, consumed, with the comments that trail it.
    fn bump(&mut self) -> Result<Tok> {
        let raw = self.lex.next()?;
        let end = self.lex.pos;
        let (trail, lead) = gap(self.src, self.t.end, raw.at, false);
        self.comments.extend(trail.iter().cloned());
        self.comments
            .extend(lead.comments.iter().map(|c| c.text.clone()));
        let next = Tok {
            kind: raw.kind,
            text: self.src[raw.at..end].to_owned(),
            at: raw.at,
            end,
            lead,
            trail: vec![],
        };
        let mut current = std::mem::replace(&mut self.t, next);
        current.trail = trail;
        self.end = current.end;
        self.tokens
            .push((current.at, current.end, current.text.clone()));
        Ok(current)
    }
    // Whether the token after the current one is `s`, a word or a symbol.
    fn next_is(&self, s: &str) -> Result<bool> {
        let next = self.lex.clone().next()?;
        Ok(matches!(next.kind, Kind::Word | Kind::Symbol) && next.text == s)
    }
    fn is(&self, s: &str) -> bool {
        matches!(self.t.kind, Kind::Word | Kind::Symbol) && self.t.text == s
    }
    fn expect(&mut self, s: &str) -> Result<Tok> {
        if self.is(s) {
            self.bump()
        } else {
            fail(
                self.t.at,
                format!("expected `{s}`, found `{}`", self.t.text),
            )
        }
    }
    fn take(&mut self, s: &str) -> Result<Option<Tok>> {
        if self.is(s) {
            Ok(Some(self.bump()?))
        } else {
            Ok(None)
        }
    }
    // The comments before the current token, which its item prints.
    fn take_lead(&mut self) -> Lead {
        std::mem::take(&mut self.t.lead)
    }
    fn id(&mut self) -> usize {
        self.groups += 1;
        self.groups
    }
    // A token as printed, with its comments.
    fn leaf(&self, tok: Tok) -> Doc {
        let mut parts = vec![];
        // Before `,`, `;`, `)`… a glued comment follows the token before it.
        let tight = matches!(tok.text.as_str(), "," | ";" | ")" | "]" | "." | "?" | ":");
        for c in &tok.lead.comments {
            if c.glued && tight {
                parts.extend([text(" "), comment(&c.text)]);
            } else if c.glued {
                parts.extend([comment(&c.text), text(" ")]);
            } else {
                parts.extend([Doc::FreshLine, comment(&c.text), Doc::HardLine]);
            }
        }
        parts.push(if tok.text.contains('\n') {
            Doc::Verbatim(tok.text)
        } else {
            text(tok.text)
        });
        parts.extend(tok.trail.into_iter().map(Doc::LineSuffix));
        concat(parts)
    }
    // The current token, whatever it is.
    fn word(&mut self) -> Result<Doc> {
        let tok = self.bump()?;
        Ok(self.leaf(tok))
    }
    fn sym(&mut self, s: &str) -> Result<Doc> {
        let tok = self.expect(s)?;
        Ok(self.leaf(tok))
    }

    // ---- The file, imports and declarations ----

    pub fn file(&mut self) -> Result<Doc> {
        let mut items = vec![];
        while self.t.kind != Kind::End {
            let lead = self.take_lead();
            let doc = self.item()?;
            items.push((lead, doc));
        }
        let close = self.take_lead();
        self.tokens.push((self.t.at, self.t.at, String::new()));
        if items.is_empty() && close.comments.is_empty() {
            return Ok(Doc::Nil);
        }
        Ok(concat(vec![vertical(items, &close), Doc::HardLine]))
    }
    // Attributes, then an import, a contract or a declaration.
    fn item(&mut self) -> Result<Doc> {
        let mut parts = self.attributes()?;
        // A test file (v0.20), `test Name { … }`, is laid out as a contract.
        parts.push(if self.is("import") {
            self.import()?
        } else if self.is("contract") || self.is("test") {
            self.contract()?
        } else {
            self.decl()?
        });
        Ok(concat(parts))
    }
    // `@allow(…)` and `@abi(kebab)` on their own line; `@name("…")` before what it names.
    fn attributes(&mut self) -> Result<Vec<Doc>> {
        let mut parts = vec![];
        while self.is("@") {
            let at = self.word()?;
            let kind = self.t.text.clone();
            let name = self.word()?;
            let args = if kind == "allow" {
                let open = self.expect("(")?;
                let list = self.list(open, ")", |r| r.warning())?;
                self.layout(list, Doc::SoftLine, false)
            } else {
                concat(vec![self.sym("(")?, self.word()?, self.sym(")")?])
            };
            parts.push(concat(vec![at, name, args]));
            parts.push(if kind == "name" {
                text(" ")
            } else {
                Doc::HardLine
            });
        }
        Ok(parts)
    }
    // A warning name of `@allow(…)`, written without spaces: `unused-binding`,
    // `clarinet:unused_const`.
    fn warning(&mut self) -> Result<E> {
        let mut parts = vec![self.word()?];
        while (self.is("-") || self.is(":")) && self.t.at == self.end {
            parts.push(self.word()?);
            if self.t.at == self.end {
                parts.push(self.word()?);
            }
        }
        Ok(E::Leaf(concat(parts), false))
    }
    fn import(&mut self) -> Result<Doc> {
        let mut parts = vec![self.word()?, text(" ")];
        if self.t.kind == Kind::Word {
            parts.push(self.word()?);
            match self.take(",")? {
                Some(comma) => parts.extend([self.leaf(comma), text(" ")]),
                None => parts.push(text(" ")),
            }
        }
        if self.is("{") {
            let open = self.bump()?;
            let list = self.list(open, "}", |r| {
                let mut item = vec![r.segment()?];
                if r.is("as") {
                    item.extend([text(" "), r.word()?, text(" "), r.word()?]);
                }
                Ok(E::Leaf(concat(item), false))
            })?;
            if list.items.len() == 1 && list.commas.is_empty() {
                // One item stays on the line of `import`: breaking it shortens nothing.
                let List {
                    open,
                    items,
                    close_lead,
                    close,
                    ..
                } = list;
                let mut inner = vec![self.leaf(open), text(" ")];
                inner.extend(items.into_iter().map(E::doc));
                for c in &close_lead.comments {
                    inner.extend([Doc::HardLine, comment(&c.text)]);
                }
                inner.extend([text(" "), self.leaf(close)]);
                parts.push(concat(inner));
            } else {
                parts.push(self.layout(list, Doc::Line, false));
            }
            parts.push(text(" "));
        }
        parts.extend([self.sym("from")?, text(" ")]);
        if self.t.kind == Kind::String {
            parts.push(self.word()?);
        } else {
            parts.push(self.contract_path()?);
        }
        parts.push(self.sym(";")?);
        Ok(concat(parts))
    }
    // A contract or trait name, read with its hyphens (`.clarity-coin`).
    fn segment(&mut self) -> Result<Doc> {
        if self.t.kind == Kind::Word {
            let text = self.lex.segment(self.t.at).to_owned();
            self.t.end = self.lex.pos;
            self.t.text = text;
        }
        self.word()
    }
    fn contract_path(&mut self) -> Result<Doc> {
        let mut parts = vec![];
        if self.t.kind == Kind::Principal {
            parts.push(self.word()?);
        }
        parts.extend([self.sym(".")?, self.segment()?]);
        Ok(concat(parts))
    }
    fn contract(&mut self) -> Result<Doc> {
        let mut parts = vec![self.word()?, text(" "), self.word()?];
        if self.is("implements") {
            parts.extend([text(" "), self.word()?, text(" ")]);
            loop {
                if self.t.kind == Kind::Word {
                    parts.push(self.word()?);
                } else {
                    parts.extend([self.contract_path()?, self.sym("::")?, self.segment()?]);
                }
                match self.take(",")? {
                    Some(comma) => parts.extend([self.leaf(comma), text(" ")]),
                    None => break,
                }
            }
        }
        parts.push(text(" "));
        let open = self.sym("{")?;
        let mut items = vec![];
        while !self.is("}") {
            let lead = self.take_lead();
            let doc = self.item()?;
            items.push((lead, doc));
        }
        let close_lead = self.take_lead();
        let close = self.sym("}")?;
        parts.push(braces(open, items, &close_lead, close));
        Ok(concat(parts))
    }
    fn decl(&mut self) -> Result<Doc> {
        let tag = self.t.text.clone();
        let mut parts = vec![self.word()?];
        match tag.as_str() {
            "clarity" => parts.extend([text(" "), self.native()?]),
            "trait" => {
                parts.extend([text(" "), self.word()?, text(" ")]);
                let open = self.sym("{")?;
                let mut items = vec![];
                while !self.is("}") {
                    let lead = self.take_lead();
                    let mut m = vec![self.word()?, text(" "), self.word()?];
                    let start = flat_width(&concat(m.clone()));
                    let (params, empty) = self.params()?;
                    m.extend([params, self.sym(":")?, text(" ")]);
                    let ret = self.return_type(2 * INDENT, start.filter(|_| empty), ";".len())?;
                    m.extend([ret, self.sym(";")?]);
                    items.push((lead, concat(m)));
                }
                let close_lead = self.take_lead();
                let close = self.sym("}")?;
                parts.push(braces(open, items, &close_lead, close));
            }
            "public" | "readonly" | "private" => {
                parts.extend([text(" "), self.word()?, text(" "), self.word()?]);
                let start = flat_width(&concat(parts.clone()));
                let (params, empty) = self.params()?;
                parts.extend([params, self.sym(":")?, text(" ")]);
                let ret = self.return_type(INDENT, start.filter(|_| empty), " {".len())?;
                parts.extend([ret, text(" ")]);
                // A function body breaks, whatever it holds.
                let block = self.block()?;
                parts.push(lines(block));
            }
            // `init { … }` (v0.18): its statements one per line, as a function body's.
            "init" => {
                parts.push(text(" "));
                let block = self.block()?;
                parts.push(lines(block));
            }
            // A property and an invariant of a test file (v0.20), their blocks as a function's.
            "property" => {
                parts.extend([text(" "), self.word()?]);
                let (params, _) = self.params()?;
                parts.extend([params, text(" ")]);
                self.property = true;
                let block = self.block();
                self.property = false;
                parts.push(lines(block?));
            }
            "invariant" => {
                parts.extend([text(" "), self.word()?, text(" ")]);
                let block = self.block()?;
                parts.push(lines(block));
            }
            "struct" => parts.extend([text(" "), self.word()?, text(" "), self.fields(true)?]),
            "type" => {
                parts.extend([
                    text(" "),
                    self.word()?,
                    text(" "),
                    self.sym("=")?,
                    text(" "),
                ]);
                // The fields of a tuple named by an alias break like those of a struct.
                parts.push(self.ty_in(true)?);
                parts.push(self.sym(";")?);
            }
            "const" | "state" => {
                parts.extend([text(" "), self.word()?]);
                if self.is(":") {
                    parts.extend([self.word()?, text(" "), self.ty()?]);
                }
                parts.extend([text(" "), self.sym("=")?, text(" ")]);
                parts.extend([self.expr(0)?.doc(), self.sym(";")?]);
            }
            "map" => {
                parts.extend([text(" "), self.word()?, self.sym(":")?, text(" ")]);
                parts.extend([self.sym("Map")?, self.sym("<")?, self.ty()?]);
                parts.extend([self.sym(",")?, text(" "), self.ty()?, self.close_type()?]);
                parts.push(self.sym(";")?);
            }
            "fungible" => {
                parts.extend([text(" "), self.word()?, self.sym(":")?, text(" ")]);
                parts.push(self.sym("Token")?);
                if self.is("(") {
                    let open = self.bump()?;
                    let list = self.list(open, ")", |r| {
                        let name = r.word()?;
                        let colon = r.sym(":")?;
                        let e = r.expr(0)?.doc();
                        Ok(E::Leaf(concat(vec![name, colon, text(" "), e]), false))
                    })?;
                    parts.push(self.layout(list, Doc::SoftLine, false));
                }
                parts.push(self.sym(";")?);
            }
            "nonfungible" => {
                parts.extend([text(" "), self.word()?, self.sym(":")?, text(" ")]);
                parts.extend([self.sym("Token")?, self.sym("<")?, self.ty()?]);
                parts.extend([self.close_type()?, self.sym(";")?]);
            }
            _ => return fail(self.t.at, format!("unknown declaration `{tag}`")),
        }
        Ok(concat(parts))
    }
    // A `clarity` block, from `{` to `}`, as the source writes it: its text is published.
    fn native(&mut self) -> Result<Doc> {
        if !self.is("{") {
            return fail(self.t.at, "expected a native block");
        }
        self.lex.native_forms(self.t.at)?;
        self.t.end = self.lex.pos;
        self.t.text = self.src[self.t.at..self.t.end].to_owned();
        self.word()
    }
    // `(a: T, @name("x") b: U)`, and whether it is empty.
    fn params(&mut self) -> Result<(Doc, bool)> {
        let open = self.expect("(")?;
        let list = self.list(open, ")", |r| {
            let mut p = r.attributes()?;
            p.extend([r.word()?, r.sym(":")?, text(" "), r.ty()?]);
            Ok(E::Leaf(concat(p), false))
        })?;
        let empty = list.items.is_empty();
        Ok((self.layout(list, Doc::SoftLine, false), empty))
    }
    // The type after `):` of a function or a method, at the indentation `indent`, before
    // `after` (` {` or `;`). Its tuples break only when it does not fit on its line once the
    // parameters are broken: `): Type {`, or `fn name(): Type {` without parameters (`start`,
    // the width of `fn name`).
    fn return_type(&mut self, indent: usize, start: Option<usize>, after: usize) -> Result<Doc> {
        let t = self.ty_in(true)?;
        let lead = indent + start.map_or("): ".len(), |w| w + "(): ".len());
        let fits = flat_width(&t).is_none_or(|w| lead + w + after <= WIDTH);
        Ok(if fits { flat(t) } else { t })
    }
    // `{ a: T, b: U }`. `breaks`: one field per line when the tuple does not fit (a `struct`, a
    // `type` alias, a long return type); elsewhere a type stays on one line.
    fn fields(&mut self, breaks: bool) -> Result<Doc> {
        let open = self.expect("{")?;
        let list = self.list(open, "}", |r| {
            let name = r.word()?;
            let colon = r.sym(":")?;
            let t = r.ty_in(breaks)?;
            Ok(E::Leaf(concat(vec![name, colon, text(" "), t]), false))
        })?;
        let d = self.layout(list, Doc::Line, false);
        Ok(if breaks { d } else { flat(d) })
    }
    fn close_type(&mut self) -> Result<Doc> {
        // `Buff<2>= 0x0102`: the `>` of the type, then `=`; `>>` two closings, `>>=` a closing
        // then `>=` (parser.rs, `close_type`).
        let rest = match self.t.text.as_str() {
            ">=" => "=",
            ">>" => ">",
            ">>=" => ">=",
            _ => return self.sym(">"),
        };
        let mut tok = self.t.clone();
        tok.text = ">".into();
        tok.end = tok.at + 1;
        self.tokens.push((tok.at, tok.end, tok.text.clone()));
        self.t.lead = Lead::default();
        self.t.at += 1;
        self.t.text = rest.into();
        Ok(self.leaf(tok))
    }
    fn ty(&mut self) -> Result<Doc> {
        self.ty_in(false)
    }
    fn ty_in(&mut self, breaks: bool) -> Result<Doc> {
        let mut parts = vec![];
        if self.is("{") {
            parts.push(self.fields(breaks)?);
        } else {
            let name = self.t.text.clone();
            let quoted = self.t.kind == Kind::Quoted;
            parts.push(self.word()?);
            match name.as_str() {
                _ if quoted => {}
                "Buff" | "Ascii" | "Utf8" | "Trait" => {
                    parts.extend([self.sym("<")?, self.word()?, self.close_type()?]);
                }
                "Result" | "List" => {
                    parts.extend([self.sym("<")?, self.ty_in(breaks)?, self.sym(",")?]);
                    parts.push(text(" "));
                    parts.push(if name == "List" {
                        self.word()?
                    } else {
                        self.ty_in(breaks)?
                    });
                    parts.push(self.close_type()?);
                }
                _ => {}
            }
        }
        while self.is("?") || self.is("??") {
            parts.push(self.word()?);
        }
        Ok(concat(parts))
    }

    // ---- Comma lists ----

    fn list(
        &mut self,
        open: Tok,
        close: &str,
        mut item: impl FnMut(&mut Self) -> Result<E>,
    ) -> Result<List> {
        let mut items = vec![];
        let mut commas = vec![];
        while !self.is(close) {
            items.push(item(self)?);
            match self.take(",")? {
                Some(c) => commas.push(c),
                None => break,
            }
        }
        let close_lead = self.take_lead();
        let close = self.expect(close)?;
        Ok(List {
            open,
            items,
            commas,
            close_lead,
            close,
        })
    }
    // A list on one line, or one item per line, ended by a comma (since 13c-0b, every list
    // that a bracket closes takes one); `pad` stands inside its brackets (a space for braces,
    // nothing otherwise).
    // `hug`: when it holds several lines, the last item, a tuple, a list, an `if`, a `match` or
    // an asset block, may break alone after the others, on the line of `open`.
    fn layout(&self, list: List, pad: Doc, hug: bool) -> Doc {
        let List {
            open,
            items,
            mut commas,
            close_lead,
            close,
        } = list;
        let quiet = open.trail.is_empty()
            && close_lead.comments.is_empty()
            && close.lead.comments.is_empty()
            && commas
                .iter()
                .all(|c| c.trail.is_empty() && c.lead.comments.is_empty());
        let n = items.len();
        let last_hugs = items.last().is_some_and(E::hugs);
        let docs: Vec<Doc> = items.into_iter().map(E::doc).collect();
        let hug =
            hug && quiet && last_hugs && commas.len() < n && !docs[..n - 1].iter().any(will_break);
        let open = self.leaf(open);
        let close = self.leaf(close);
        if n == 0 && close_lead.comments.is_empty() {
            return concat(vec![open, close]);
        }
        // The trailing comma of the source, printed when the list breaks; its comments stay.
        let written = (commas.len() == n).then(|| commas.pop()).flatten();
        let commas: Vec<Doc> = commas.into_iter().map(|c| self.leaf(c)).collect();
        let mut body = vec![];
        for (i, d) in docs.iter().enumerate() {
            if i > 0 {
                body.push(Doc::Line);
            }
            body.push(d.clone());
            if i + 1 < n {
                body.push(commas[i].clone());
            }
        }
        let comma = if n > 0 {
            if_break(text(","), Doc::Nil, None)
        } else {
            Doc::Nil
        };
        match written {
            Some(c) => {
                let Tok { lead, trail, .. } = c;
                body.extend([self.leaf(carrier(lead)), comma]);
                body.extend(trail.into_iter().map(Doc::LineSuffix));
            }
            None => body.push(comma),
        }
        // Before the closing token, a comment on its line follows the last item; the others
        // stand on their own lines.
        for (j, c) in close_lead.comments.iter().enumerate() {
            let first = j == 0 && n == 0;
            if c.glued && !first {
                body.push(text(" "));
            } else if !first {
                body.push(Doc::HardLine);
            }
            body.push(comment(&c.text));
        }
        let all = concat(vec![
            open.clone(),
            indent(concat(vec![pad.clone(), concat(body)])),
            pad,
            close.clone(),
        ]);
        if !hug {
            return group(all);
        }
        let mut flat = vec![open.clone()];
        let mut hugged = vec![open];
        for (i, d) in docs.into_iter().enumerate() {
            if i + 1 < n {
                flat.extend([d.clone(), commas[i].clone(), text(" ")]);
                hugged.extend([d, commas[i].clone(), text(" ")]);
            } else {
                flat.push(d.clone());
                hugged.push(broken(d));
            }
        }
        flat.push(close.clone());
        hugged.push(close);
        conditional(vec![concat(flat), concat(hugged), all])
    }

    // ---- Blocks and statements ----

    fn block(&mut self) -> Result<Block> {
        let open = self.sym("{")?;
        let mut items = vec![];
        let mut value = false;
        let (end, close_lead) = loop {
            let lead = self.take_lead();
            let mut parts = self.attributes()?;
            if self.is("}") {
                break (End::Open, lead);
            }
            if self.is("return") {
                parts.extend([self.word()?, text(" "), self.expr(0)?.doc(), self.sym(";")?]);
                items.push((lead, concat(parts)));
                break (End::Return, self.take_lead());
            }
            if self.is("let") {
                parts.extend([self.word()?, text(" "), self.word()?]);
                if self.is(":") {
                    parts.extend([self.word()?, text(" "), self.ty()?]);
                }
                parts.extend([text(" "), self.sym("=")?, text(" ")]);
                parts.extend([self.expr(0)?.doc(), self.sym(";")?]);
                items.push((lead, concat(parts)));
                continue;
            }
            if self.is("require") {
                parts.extend([self.word()?, self.call_args()?, self.sym(";")?]);
                items.push((lead, concat(parts)));
                continue;
            }
            let e = if self.is("if") || self.is("match") {
                let c = self.conditional(true)?;
                if c.statement {
                    parts.push(c.doc);
                    if let Some(semi) = self.take(";")? {
                        parts.push(self.leaf(semi));
                    }
                    items.push((lead, concat(parts)));
                    if c.diverges {
                        // Every branch returns: the block ends here (parser.rs, R6).
                        break (End::Return, self.take_lead());
                    }
                    continue;
                }
                let e = self.postfix(E::Leaf(c.doc, true))?;
                self.infix(e, 0)?
            } else {
                self.expr(0)?
            };
            if let Some(op) = self.assignment()? {
                parts.extend([e.doc(), text(" "), op, text(" ")]);
                parts.extend([self.expr(0)?.doc(), self.sym(";")?]);
                items.push((lead, concat(parts)));
            } else if let Some(semi) = self.take(";")? {
                parts.extend([e.doc(), self.leaf(semi)]);
                items.push((lead, concat(parts)));
            } else {
                parts.push(e.doc());
                value = items.is_empty();
                items.push((lead, concat(parts)));
                break (End::Value, self.take_lead());
            }
        };
        let close = self.sym("}")?;
        Ok(Block {
            open,
            items,
            close_lead,
            close,
            end,
            value,
        })
    }
    fn assignment(&mut self) -> Result<Option<Doc>> {
        let assigns = self.t.kind == Kind::Symbol
            && matches!(
                self.t.text.as_str(),
                "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>="
            );
        Ok(if assigns { Some(self.word()?) } else { None })
    }
    // The condition of an `if` or the subject of a `match`, then the `{` that follows it, on its
    // own line when the condition breaks. `parens`: the condition starts with a parenthesis;
    // `{` follows it on the line of its closing parenthesis when that line ends the condition,
    // `) {`, since the body then stands below that line, not below the condition.
    fn head(&mut self, test: Doc, parens: bool) -> Doc {
        let id = self.id();
        concat(vec![
            group_id(test, id),
            if parens {
                Doc::AfterClose(id)
            } else {
                if_break(Doc::HardLine, text(" "), Some(id))
            },
        ])
    }
    // An `if` chain or a `match`, from its first word; `statement`: at the start of a statement,
    // where it may be one (parser.rs, `conditional`).
    fn conditional(&mut self, statement: bool) -> Result<Cond> {
        if self.is("match") {
            return self.matching(statement);
        }
        let mut parts = vec![];
        let mut blocks = vec![];
        let mut complete = false;
        loop {
            parts.extend([self.word()?, text(" ")]);
            let (test, parens) = if self.is("let") {
                let mut p = vec![self.word()?, text(" "), self.word()?];
                p.extend([self.sym("(")?, self.word()?, self.sym(")")?]);
                p.extend([text(" "), self.sym("=")?, text(" ")]);
                let parens = self.is("(");
                p.push(self.expr(0)?.doc());
                (concat(p), parens)
            } else {
                let parens = self.is("(");
                (self.expr(0)?.doc(), parens)
            };
            parts.push(self.head(test, parens));
            blocks.push((parts.len(), self.block()?));
            parts.push(Doc::Nil);
            if !self.is("else") {
                break;
            }
            parts.extend([text(" "), self.word()?, text(" ")]);
            if !self.is("if") {
                blocks.push((parts.len(), self.block()?));
                parts.push(Doc::Nil);
                complete = true;
                break;
            }
        }
        let ends: Vec<Option<End>> = blocks.iter().map(|(_, b)| Some(b.end)).collect();
        let kind = shape(&ends, complete);
        let is_statement = statement && matches!(kind, Shape::Statement | Shape::Diverging);
        // A chain of values stays on one line when it fits: `if c { a } else { b }`.
        let values = blocks
            .iter()
            .all(|(_, b)| b.value && b.close_lead.comments.is_empty());
        for (index, b) in blocks {
            parts[index] = if values { inline_block(b) } else { lines(b) };
        }
        Ok(Cond {
            doc: if values {
                group(concat(parts))
            } else {
                concat(parts)
            },
            statement: is_statement,
            diverges: is_statement && kind == Shape::Diverging,
        })
    }
    // `match x { p => …, q => … }`: one arm per line, each followed by a comma.
    fn matching(&mut self, statement: bool) -> Result<Cond> {
        let mut parts = vec![self.word()?, text(" ")];
        let parens = self.is("(");
        let subject = self.expr(0)?.doc();
        parts.push(self.head(subject, parens));
        let open = self.sym("{")?;
        let mut arms = vec![];
        let mut ends = vec![];
        while !self.is("}") {
            let lead = self.take_lead();
            let tag = self.t.text.clone();
            let mut arm = vec![self.word()?];
            if tag != "none" {
                arm.extend([self.sym("(")?, self.word()?, self.sym(")")?]);
            }
            arm.extend([text(" "), self.sym("=>")?, text(" ")]);
            let (body, end) = self.arm_body()?;
            arm.push(body);
            ends.push(end);
            arm.push(match self.take(",")? {
                Some(c) => self.leaf(c),
                None => text(","),
            });
            arms.push((lead, concat(arm)));
        }
        let close_lead = self.take_lead();
        let close = self.sym("}")?;
        parts.push(braces(open, arms, &close_lead, close));
        let kind = shape(&ends, true);
        let instruction = kind == Shape::Statement || (kind == Shape::Diverging && statement);
        Ok(Cond {
            doc: concat(parts),
            statement: instruction,
            // A match of statements diverges when both arms return.
            diverges: instruction && ends.iter().all(|e| *e == Some(End::Return)),
        })
    }
    // What follows `=>`, and how it ends (`None`: an expression without braces).
    fn arm_body(&mut self) -> Result<(Doc, Option<End>)> {
        // `=> { a: x }` is a tuple (parser.rs, `arm_body`).
        if self.is("{") && !self.lex.opens_tuple()? {
            let b = self.block()?;
            let end = b.end;
            let doc = if b.value && b.close_lead.comments.is_empty() {
                group(inline_block(b))
            } else {
                lines(b)
            };
            return Ok((doc, Some(end)));
        }
        if self.is("return") {
            let r = self.word()?;
            let e = self.expr(0)?.doc();
            return Ok((concat(vec![r, text(" "), e]), Some(End::Return)));
        }
        let check = self.property
            && (self.is("assume") || self.is("assert"))
            && self.lex.clone().next()?.text == "(";
        if self.is("require") || check {
            let r = self.word()?;
            let args = self.call_args()?;
            return Ok((concat(vec![r, args]), Some(End::Open)));
        }
        let e = if self.is("if") || self.is("match") {
            let c = self.conditional(true)?;
            if c.statement {
                let end = if c.diverges { End::Return } else { End::Open };
                return Ok((c.doc, Some(end)));
            }
            let e = self.postfix(E::Leaf(c.doc, true))?;
            self.infix(e, 0)?
        } else {
            self.expr(0)?
        };
        if let Some(op) = self.assignment()? {
            let v = self.expr(0)?.doc();
            let doc = concat(vec![e.doc(), text(" "), op, text(" "), v]);
            return Ok((doc, Some(End::Open)));
        }
        Ok((e.doc(), None))
    }

    // ---- Expressions ----

    fn expr(&mut self, min: u8) -> Result<E> {
        let e = self.prefix()?;
        self.infix(e, min)
    }
    fn infix(&mut self, mut e: E, min: u8) -> Result<E> {
        while let Some((prec, right)) = precedence(&self.t.text) {
            if self.t.kind != Kind::Symbol || prec < min {
                break;
            }
            let mut op = vec![self.word()?];
            // `x ?? return e` leaves the function.
            if prec == 1 && self.is("return") {
                op.extend([text(" "), self.word()?]);
            }
            let rhs = self.expr(if right { prec } else { prec + 1 })?;
            e = infix(prec, right, e, concat(op), rhs);
        }
        Ok(e)
    }
    fn prefix(&mut self) -> Result<E> {
        let e = if self.is("!") || self.is("-") || self.is("~") {
            let op = self.word()?;
            let operand = if self.t.kind == Kind::Number {
                self.word()?
            } else {
                self.expr(UNARY)?.doc()
            };
            E::Leaf(concat(vec![op, operand]), false)
        } else if self.is("match") || self.is("if") {
            E::Leaf(self.conditional(false)?.doc, true)
        } else if self.is("clarity") {
            let mut p = vec![self.word()?];
            if self.is("::") {
                p.extend([self.word()?, self.word()?]);
            } else {
                p.extend([self.sym("<")?, self.ty()?, self.close_type()?]);
                p.extend([text(" "), self.native()?]);
            }
            E::Leaf(concat(p), false)
        } else if self.is("(") {
            E::Leaf(self.bracket(")")?, false)
        } else if self.is("[") {
            let open = self.bump()?;
            let list = self.list(open, "]", |r| r.expr(0))?;
            let some = !list.items.is_empty();
            E::Leaf(self.layout(list, Doc::SoftLine, false), some)
        } else if self.is("{") {
            let open = self.bump()?;
            let list = self.list(open, "}", |r| {
                if r.is("...") {
                    let dots = r.word()?;
                    let base = r.expr(0)?.doc();
                    return Ok(E::Leaf(concat(vec![dots, base]), false));
                }
                let name = r.word()?;
                let colon = r.sym(":")?;
                let v = r.expr(0)?.doc();
                Ok(E::Leaf(concat(vec![name, colon, text(" "), v]), false))
            })?;
            E::Leaf(self.layout(list, Doc::Line, false), true)
        } else if (self.t.kind == Kind::Principal && self.next_is(".")?) || self.is(".") {
            E::Leaf(self.contract_path()?, false)
        } else if (self.is("as") && self.next_is("contract")?)
            || (self.is("restrict") && self.next_is("assets")?)
        {
            E::Leaf(self.asset_scope()?, true)
        } else if self.is("from_consensus_buff") {
            let mut p = vec![self.word()?, self.sym("<")?, self.ty()?];
            p.extend([self.close_type()?, self.call_args()?]);
            E::Leaf(concat(p), false)
        } else if self.t.kind == Kind::End {
            return fail(self.t.at, "expected an expression");
        } else {
            // A name, a literal, a root, `ok`, `err`, `some`.
            E::Leaf(self.word()?, false)
        };
        self.postfix(e)
    }
    // `(a, b)` after a callee, `require` or `from_consensus_buff<T>`.
    fn call_args(&mut self) -> Result<Doc> {
        let open = self.expect("(")?;
        let list = self.list(open, ")", |r| r.expr(0))?;
        Ok(self.layout(list, Doc::SoftLine, true))
    }
    // `(e)`, or `[e]` after a value, from the current token, its opening bracket.
    fn bracket(&mut self, close: &str) -> Result<Doc> {
        let mut open = self.bump()?;
        let inner = self.expr(0)?;
        let close_lead = self.take_lead();
        let close = self.expect(close)?;
        // The comments before the opening bracket stand before it, outside its group: they do
        // not break it.
        let before = self.leaf(carrier(std::mem::take(&mut open.lead)));
        Ok(concat(vec![
            before,
            self.enclose(open, inner, close_lead, close),
        ]))
    }
    // A bracket and what it holds: on one line when it fits, otherwise its content one level
    // deeper and the closing bracket on its own line, as the arguments of a call. A comment that
    // stands on its own line or ends a line inside breaks it, wherever it stands (v0.14, E13).
    // A tuple, a list, an `if`, a `match` or an asset block may break alone, `(match x {` …
    // `})`, as the last argument of a call.
    fn enclose(&self, open: Tok, inner: E, close_lead: Lead, close: Tok) -> Doc {
        let hugs = inner.hugs();
        let inner = inner.doc_in(false);
        let quiet = open.trail.is_empty() && close_lead.comments.is_empty();
        let forced = !open.trail.is_empty()
            || close_lead.comments.iter().any(|c| !c.glued)
            || will_break(&inner)
            || ends_a_line(&inner);
        let open = self.leaf(open);
        let close = self.leaf(close);
        // Before the closing bracket, a comment on its line follows the content; the others
        // stand on their own lines, at the indentation of the content.
        let mut body = vec![Doc::SoftLine, inner.clone()];
        for c in &close_lead.comments {
            body.extend([
                if c.glued { text(" ") } else { Doc::HardLine },
                comment(&c.text),
            ]);
        }
        let all = concat(vec![
            open.clone(),
            indent(concat(body)),
            Doc::SoftLine,
            close.clone(),
        ]);
        // A comment that ends the content would end up after the closing bracket.
        if hugs && quiet && !ends_with_comment(&inner) {
            if will_break(&inner) {
                // Broken whatever the width: without other layouts, so that the groups around
                // it break too (`1` / `+ (if c {` … `})`).
                return concat(vec![open, inner, close]);
            }
            let flat = concat(vec![open.clone(), inner.clone(), close.clone()]);
            let hugged = concat(vec![open, broken(inner), close]);
            return conditional(vec![flat, hugged, all]);
        }
        if forced {
            broken(group(all))
        } else {
            group(all)
        }
    }
    fn postfix(&mut self, mut e: E) -> Result<E> {
        loop {
            let after = if self.is("(") {
                self.call_args()?
            } else if self.is("[") {
                self.bracket("]")?
            } else if self.is(".") {
                concat(vec![self.word()?, self.word()?])
            } else if self.is("?") || self.is("!") {
                self.word()?
            } else {
                return Ok(e);
            };
            e = E::Leaf(concat(vec![e.doc(), after]), false);
        }
    }
    // `as contract [with …] { … }` or `restrict assets of e [with …] { … }`.
    fn asset_scope(&mut self) -> Result<Doc> {
        let restrict = self.is("restrict");
        let mut p = vec![self.word()?, text(" "), self.word()?];
        if restrict {
            p.extend([text(" "), self.sym("of")?, text(" "), self.expr(0)?.doc()]);
        }
        if self.is("with") {
            p.extend([text(" "), self.word()?, text(" ")]);
            loop {
                p.push(self.word()?);
                if self.is("(") {
                    let open = self.bump()?;
                    let list = self.list(open, ")", |r| r.expr(0))?;
                    p.push(self.layout(list, Doc::SoftLine, false));
                }
                match self.take(",")? {
                    Some(c) => p.extend([self.leaf(c), text(" ")]),
                    None => break,
                }
            }
        }
        p.push(text(" "));
        // A body that holds only a value stays on the line when it fits.
        let b = self.block()?;
        p.push(if b.value && b.close_lead.comments.is_empty() {
            group(inline_block(b))
        } else {
            lines(b)
        });
        Ok(concat(p))
    }
}
// A token without text, to print the comments before another one apart from it: before a
// trailing comma that may be dropped, before a bracket, outside its group.
fn carrier(lead: Lead) -> Tok {
    Tok {
        kind: Kind::Symbol,
        text: String::new(),
        at: 0,
        end: 0,
        lead,
        trail: vec![],
    }
}
fn comment(s: &str) -> Doc {
    if s.contains('\n') {
        Doc::Verbatim(s.to_owned())
    } else {
        text(s)
    }
}
// Items one per line, the comments before each one, a blank line kept between them (one at
// most), then the comments before the closing token.
fn vertical(items: Vec<(Lead, Doc)>, close: &Lead) -> Doc {
    let mut parts = vec![];
    let any = !items.is_empty();
    for (i, (lead, doc)) in items.into_iter().enumerate() {
        if i > 0 {
            parts.push(Doc::HardLine);
            if lead.first_blank() {
                parts.push(Doc::HardLine);
            }
        }
        let mut own = 0;
        for c in &lead.comments {
            if c.glued {
                parts.extend([comment(&c.text), text(" ")]);
                continue;
            }
            if own > 0 && c.blank {
                parts.push(Doc::HardLine);
            }
            parts.extend([comment(&c.text), Doc::HardLine]);
            own += 1;
        }
        if own > 0 && lead.blank {
            parts.push(Doc::HardLine);
        }
        parts.push(doc);
    }
    for (j, c) in close.comments.iter().enumerate() {
        if any || j > 0 {
            parts.push(Doc::HardLine);
            if c.blank {
                parts.push(Doc::HardLine);
            }
        }
        parts.push(comment(&c.text));
    }
    concat(parts)
}
// `{`, items one per line, `}`; `{}` when it holds nothing.
fn braces(open: Doc, items: Vec<(Lead, Doc)>, close_lead: &Lead, close: Doc) -> Doc {
    if items.is_empty() && close_lead.comments.is_empty() {
        return concat(vec![open, close]);
    }
    concat(vec![
        open,
        indent(concat(vec![Doc::HardLine, vertical(items, close_lead)])),
        Doc::HardLine,
        close,
    ])
}
// A block, one statement per line.
fn lines(b: Block) -> Doc {
    braces(b.open, b.items, &b.close_lead, b.close)
}
// `{ value }`, or the value on its own line when the group around it breaks.
fn inline_block(b: Block) -> Doc {
    let Block {
        open,
        mut items,
        close_lead,
        close,
        ..
    } = b;
    match items.pop() {
        Some((lead, item)) if items.is_empty() && close_lead.comments.is_empty() => {
            let mut inner = vec![Doc::Line];
            for c in &lead.comments {
                inner.extend(if c.glued {
                    [comment(&c.text), text(" ")]
                } else {
                    [comment(&c.text), Doc::HardLine]
                });
            }
            inner.push(item);
            concat(vec![open, indent(concat(inner)), Doc::Line, close])
        }
        Some(item) => {
            items.push(item);
            braces(open, items, &close_lead, close)
        }
        None => braces(open, items, &close_lead, close),
    }
}
