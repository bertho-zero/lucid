use crate::ast::{fail, At, Result, Sexp};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Word,
    Quoted,
    Number,
    Principal,
    String,
    Symbol,
    End,
}
#[derive(Clone)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub at: At,
    // Where the spaces and comments before the token start: `gap..at` holds nothing else. The
    // parser reads the doc comments there (docs.rs).
    pub gap: At,
}
#[derive(Clone)]
pub struct Lexer<'a> {
    pub src: &'a str,
    pub pos: At,
}
fn space(b: u8) -> bool {
    b.is_ascii_whitespace()
}
impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }
    fn first(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }
    fn eat_while(&mut self, f: impl Fn(u8) -> bool) {
        while self.first().is_some_and(&f) {
            self.pos += 1;
        }
    }
    fn line(&mut self) {
        self.pos += self.rest().find('\n').unwrap_or(self.rest().len());
    }
    fn string(&mut self) -> Result<()> {
        let start = self.pos;
        self.pos += 1;
        let mut escaped = false;
        for (off, c) in self.rest().char_indices() {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                self.pos += off + 1;
                return Ok(());
            }
        }
        fail(start, "unterminated string")
    }
    // A block comment, from its `/*`. Block comments nest, as in Rust: a `/*` inside one
    // opens a comment that its own `*/` closes, so a comment can hold code that already
    // contains one. Inside, `//` and `"` are plain text. An unterminated comment is reported
    // at its first `/*`, the outermost one left open.
    fn block_comment(&mut self) -> Result<()> {
        let open = self.pos;
        let bytes = self.src.as_bytes();
        let mut depth = 0usize;
        // The last `/*` opened inside the comment, for the message.
        let mut nested = None;
        let mut i = open;
        while i + 1 < bytes.len() {
            match (bytes[i], bytes[i + 1]) {
                (b'/', b'*') => {
                    if depth > 0 {
                        nested = Some(i);
                    }
                    depth += 1;
                    i += 2;
                }
                (b'*', b'/') => {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        self.pos = i;
                        return Ok(());
                    }
                }
                _ => i += 1,
            }
        }
        let Some(inner) = nested else {
            return fail(open, "unterminated comment");
        };
        let before = &self.src[..inner];
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        fail(
            open,
            format!(
                "unterminated comment: comments nest, and the `/*` at line {line}, column \
                 {column} opens a comment inside this one; each `/*` needs its own `*/`"
            ),
        )
    }
    pub fn next(&mut self) -> Result<Token> {
        let gap = self.pos;
        loop {
            self.eat_while(space);
            if self.rest().starts_with("//") {
                self.line();
            } else if self.rest().starts_with("/*") {
                self.block_comment()?;
            } else {
                break;
            }
        }
        let at = self.pos;
        let kind = match self.first() {
            None => Kind::End,
            Some(b'u') if self.rest().starts_with("u\"") => {
                self.pos += 1;
                self.string()?;
                Kind::String
            }
            Some(b'"') => {
                self.string()?;
                Kind::String
            }
            Some(b'`') => {
                self.pos += 1;
                let Some(n) = self.rest().find('`') else {
                    return fail(at, "unterminated name between backticks");
                };
                let name = &self.rest()[..n];
                if name.is_empty()
                    || !name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_!?+*/=<>".contains(&c))
                {
                    return fail(at, "invalid Clarity identifier");
                }
                self.pos += n + 1;
                return Ok(Token {
                    at,
                    kind: Kind::Quoted,
                    text: name.to_owned(),
                    gap,
                });
            }
            Some(b'\'') => {
                self.pos += 1;
                self.eat_while(|c| c.is_ascii_alphanumeric());
                if self.pos == at + 1 {
                    return fail(at, "expected an address after the apostrophe");
                }
                Kind::Principal
            }
            Some(b) if b.is_ascii_digit() => {
                self.eat_while(|c| c.is_ascii_alphanumeric() || c == b'_');
                Kind::Number
            }
            Some(b) if b.is_ascii_alphabetic() || b == b'_' => {
                self.eat_while(|c| c.is_ascii_alphanumeric() || c == b'_');
                Kind::Word
            }
            // `*/` closes nothing outside a comment. `*/*` and `*//` stay a `*` followed by a
            // comment, as before comments nested.
            Some(b'*')
                if self.rest().starts_with("*/")
                    && !matches!(self.src.as_bytes().get(self.pos + 2), Some(b'*' | b'/')) =>
            {
                return fail(at, "`*/` outside a comment: no `/*` is open here");
            }
            Some(b) if b"@{}(),.;:<>?[]=!+-*/%&|^~".contains(&b) => {
                // `...` opens a spread (`{ ...p, f: x }`); `+=` and its siblings assign. `**`,
                // `<<` and `>>` are operators of v0.14; where a type closes, the parser splits
                // `>>` and `>>=` (`List<Buff<2>, 3>>`, parser.rs, `close_type`).
                let len = [
                    "...", "<<=", ">>=", "=>", "::", "??", "**", "<<", ">>", ">=", "<=", "!=",
                    "==", "&&", "||", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
                ]
                .iter()
                .find(|s| self.rest().starts_with(**s))
                .map_or(1, |s| s.len());
                self.pos += len;
                Kind::Symbol
            }
            _ => return fail(at, "unexpected character"),
        };
        Ok(Token {
            at,
            kind,
            text: self.src[at..self.pos].into(),
            gap,
        })
    }
    // The comments between two tokens, in `from..to`, which holds only spaces and comments (the
    // `gap` of a token): the start and the end of each one, the line break after a `//` comment
    // excluded.
    pub fn comments(src: &str, from: At, to: At) -> Vec<(At, At)> {
        let mut lexer = Lexer { src, pos: from };
        let mut out = vec![];
        loop {
            lexer.eat_while(space);
            let at = lexer.pos;
            if at >= to {
                break;
            }
            if lexer.rest().starts_with("//") {
                lexer.line();
            } else if !lexer.rest().starts_with("/*") || lexer.block_comment().is_err() {
                break;
            }
            out.push((at, lexer.pos.min(to)));
        }
        out
    }
    // The end of the token that starts at `at`: the range a diagnostic gets when its producer
    // gives only a start (a name, a keyword, a literal, a symbol). One character when no token
    // starts there (a space, a comment, a token the lexer refuses); nothing at the end.
    pub fn token_end(src: &str, at: At) -> At {
        if at >= src.len() || !src.is_char_boundary(at) {
            return at.min(src.len());
        }
        let mut lexer = Lexer { src, pos: at };
        match lexer.next() {
            Ok(token) if token.at == at && token.kind != Kind::End => lexer.pos,
            _ => at + src[at..].chars().next().map_or(0, char::len_utf8),
        }
    }
    // Whether the tokens from here, just after a `{`, start the content of a tuple: a name and
    // `:`, or `...`. No statement starts so (Lucid has no labels), so the two tokens tell a
    // tuple from a block where an expression may start with a brace (v0.14).
    pub fn opens_tuple(&self) -> Result<bool> {
        let mut ahead = self.clone();
        let first = ahead.next()?;
        Ok(match first.kind {
            Kind::Symbol => first.text == "...",
            Kind::Word | Kind::Quoted => {
                let second = ahead.next()?;
                second.kind == Kind::Symbol && second.text == ":"
            }
            _ => false,
        })
    }
    // A contract or trait name in a path, read from `at` with its hyphens as in Clarity
    // (`.clarity-coin`, `'SP….sip-010-trait-ft-standard::sip-010-trait`).
    pub fn segment(&mut self, at: At) -> &'a str {
        self.pos = at;
        self.eat_while(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
        &self.src[at..self.pos]
    }
    fn native_space(&mut self) {
        loop {
            self.eat_while(space);
            if self.rest().starts_with(";;") {
                self.line()
            } else {
                break;
            }
        }
    }
    pub fn native_forms(&mut self, open: At) -> Result<Vec<Sexp>> {
        self.native_children(open, b'}', 0)
    }
    fn native_children(&mut self, start: At, close: u8, depth: usize) -> Result<Vec<Sexp>> {
        if depth > 256 {
            return fail(start, "Clarity nesting too deep");
        }
        let mut children = Vec::new();
        loop {
            self.native_space();
            let at = self.pos;
            let Some(b) = self.first() else {
                return fail(start, "unterminated Clarity block");
            };
            if b == close {
                self.pos += 1;
                break;
            }
            let mut items = Vec::new();
            match b {
                b')' | b'}' => return fail(at, "unexpected Clarity delimiter"),
                b'(' | b'{' => {
                    self.pos += 1;
                    items =
                        self.native_children(at, if b == b'(' { b')' } else { b'}' }, depth + 1)?;
                }
                b'"' => self.string()?,
                b'u' if self.rest().starts_with("u\"") => {
                    self.pos += 1;
                    self.string()?;
                }
                _ => {
                    for (off, c) in self.rest().char_indices() {
                        if c.is_whitespace()
                            || "(){}\"".contains(c)
                            || self.src[at + off..].starts_with(";;")
                        {
                            break;
                        }
                        self.pos = at + off + c.len_utf8();
                    }
                    if self.pos == at {
                        return fail(at, "invalid Clarity token");
                    }
                }
            }
            children.push(Sexp {
                at,
                text: self.src[at..self.pos].into(),
                items,
            });
        }
        Ok(children)
    }
}

// A Clarity source as `clarity_source` reads it.
pub struct ClaritySource {
    pub forms: Vec<Sexp>,
    // The range of each `;;` comment, in the order of the source.
    pub comments: Vec<(At, At)>,
}
impl Lexer<'_> {
    // A whole Clarity source, for `lucidc import` (v0.17, step 17d): its top-level forms read as
    // a `clarity` block is (`native_forms`, unchanged), each keeping its text and its offset, then
    // the `;;` comments that the reader skips, found between the forms and their items, each
    // from its first `;` to the end of its line; and inside the braces of a tuple, `:` and `,`
    // read as separators, `{a: u1, b: u2}` holding `a`, `u1`, `b`, `u2`, where the reader keeps
    // `a:` and `u1,` as written.
    pub fn clarity_source(src: &str) -> Result<ClaritySource> {
        let closed = format!("{src}\n}}");
        let mut lexer = Lexer::new(&closed);
        let forms = lexer.native_forms(0)?;
        if lexer.pos != closed.len() {
            return fail(lexer.pos - 1, "unexpected Clarity delimiter");
        }
        let mut comments = vec![];
        let mut each = |from: At, to: At| {
            let mut i = from;
            while let Some(k) = src[i..to].find(";;") {
                let at = i + k;
                let end = src[at..].find('\n').map_or(src.len(), |n| at + n);
                comments.push((at, end));
                i = end.min(to);
            }
        };
        gaps(&forms, 0, src.len(), &mut each);
        Ok(ClaritySource {
            forms: forms.into_iter().map(split).collect(),
            comments,
        })
    }
}
// The spaces between the forms of `items`, which stand in `from..to`, and inside each form.
fn gaps(items: &[Sexp], from: At, to: At, each: &mut dyn FnMut(At, At)) {
    let mut at = from;
    for x in items {
        each(at, x.at);
        if x.text.starts_with(['(', '{']) {
            gaps(&x.items, x.at + 1, x.at + x.text.len() - 1, each);
        }
        at = x.at + x.text.len();
    }
    each(at, to);
}
// A form whose tuples hold their names and values apart: an item of a tuple cut at each `:` and
// `,`. The lint reads a `clarity` block so too (lint.rs, `native`, step 17i).
pub fn split(form: Sexp) -> Sexp {
    let tuple = form.text.starts_with('{');
    let mut items = vec![];
    for x in form.items {
        if !tuple || x.text.starts_with(['(', '{', '"']) || x.text.starts_with("u\"") {
            items.push(split(x));
            continue;
        }
        let mut start = 0;
        for (k, c) in x.text.char_indices().chain([(x.text.len(), ',')]) {
            if c == ':' || c == ',' {
                if k > start {
                    items.push(Sexp {
                        text: x.text[start..k].to_owned(),
                        items: vec![],
                        at: x.at + start,
                    });
                }
                start = k + 1;
            }
        }
    }
    Sexp { items, ..form }
}

#[cfg(test)]
mod tests {
    use super::*;
    // The tokens of `src`, as (offset, text), or the error that stops the lexer.
    fn tokens(src: &str) -> std::result::Result<Vec<(At, String)>, (At, String)> {
        let mut lexer = Lexer::new(src);
        let mut out = Vec::new();
        loop {
            match lexer.next() {
                Ok(token) if token.kind == Kind::End => return Ok(out),
                Ok(token) => out.push((token.at, token.text)),
                Err(e) => return Err((e.at, e.message)),
            }
        }
    }
    fn texts(src: &str) -> Vec<String> {
        tokens(src)
            .unwrap_or_else(|e| panic!("{src}: {e:?}"))
            .into_iter()
            .map(|(_, text)| text)
            .collect()
    }
    #[test]
    fn a_diagnostic_without_an_end_covers_the_token_where_it_starts() {
        let src = "let `is-ok` = u\"é\" + 10_000; // c\n\"open";
        let range = |at: At| &src[at..Lexer::token_end(src, at)];
        assert_eq!(range(0), "let");
        assert_eq!(range(4), "`is-ok`");
        assert_eq!(range(12), "=");
        assert_eq!(range(14), "u\"é\"");
        assert_eq!(range(20), "+");
        assert_eq!(range(22), "10_000");
        // Not a token: a space, a comment, an unterminated string give one character; the end
        // of the text, nothing.
        assert_eq!(range(3), " ");
        assert_eq!(range(30), "/");
        assert_eq!(range(35), "\"");
        assert_eq!(Lexer::token_end(src, src.len()), src.len());
        assert_eq!(Lexer::token_end(src, src.len() + 5), src.len());
    }
    #[test]
    fn block_comments_nest() {
        // Depth 3: each `*/` closes the innermost open comment.
        let src = "a /* 1 /* 2 /* 3 */ 2 */ 1 */ b";
        assert_eq!(
            tokens(src),
            Ok(vec![(0, "a".into()), (src.len() - 1, "b".into())])
        );
        // What used to end the comment at the first `*/` is now one comment.
        assert_eq!(texts("/* a /* b */ c */ x"), ["x"]);
        // Inside a block comment, `//` and `"` are plain text.
        assert_eq!(texts("/* a // b */ x"), ["x"]);
        assert_eq!(texts("/* \" */ x"), ["x"]);
        assert_eq!(texts("/* // /* */ */ x"), ["x"]);
        // A line comment holds no block comment.
        assert_eq!(texts("x // a /* b\ny"), ["x", "y"]);
        // `/**/`, `/***/` and `/*/ */` are complete comments.
        assert_eq!(texts("/**/ x /***/ y /*/ */ z"), ["x", "y", "z"]);
        // Over several lines.
        assert_eq!(texts("x /*\n /* a\n */\n*/ y"), ["x", "y"]);
    }
    #[test]
    fn comment_markers_inside_a_string_are_text() {
        assert_eq!(
            texts("\"a /* b\" x u\"*/\" y \"//\""),
            ["\"a /* b\"", "x", "u\"*/\"", "y", "\"//\""]
        );
    }
    #[test]
    fn an_unterminated_comment_is_reported_at_its_outermost_open() {
        assert_eq!(
            tokens("x /* a"),
            Err((2, "unterminated comment".to_owned()))
        );
        // Depth 2 at the end of the file: the error is on the first `/*`, and names the
        // last `/*` opened inside it.
        let nested = "unterminated comment: comments nest, and the `/*` at line 2, column 6 \
                      opens a comment inside this one; each `/*` needs its own `*/`";
        assert_eq!(tokens("x\n/* a /* b"), Err((2, nested.to_owned())));
        // The inner comment is closed, the outer one is not: the `*/` meant for the outer
        // comment closed the inner one.
        assert_eq!(tokens("x\n/* a /* b */ c"), Err((2, nested.to_owned())));
        // A complete comment before the open one does not count.
        assert_eq!(
            tokens("/* a */ /* b\n /* c */"),
            Err((
                8,
                "unterminated comment: comments nest, and the `/*` at line 2, column 2 \
                 opens a comment inside this one; each `/*` needs its own `*/`"
                    .to_owned()
            ))
        );
    }
    #[test]
    fn a_stray_end_of_comment_is_refused() {
        let stray = "`*/` outside a comment: no `/*` is open here".to_owned();
        assert_eq!(tokens("x */ y"), Err((2, stray.clone())));
        assert_eq!(tokens("/* a */ b */"), Err((10, stray.clone())));
        assert_eq!(tokens("a */"), Err((2, stray)));
        // A `*` followed by a comment is still a multiplication.
        assert_eq!(texts("a */* c */ b"), ["a", "*", "b"]);
        assert_eq!(texts("a *// c\n b"), ["a", "*", "b"]);
        assert_eq!(texts("a *= b * c"), ["a", "*=", "b", "*", "c"]);
    }
}
