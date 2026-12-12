use crate::ast::At;
// A form of the Clarity produced. `at`: where the Lucid source that produced it starts, where an
// error of Clarinet on it is reported. `range`: the Lucid source it covers, when known (an
// expression, lower.rs `expr_in`; a tuple type, its braces), for the source map.
#[derive(Clone)]
pub struct Form {
    pub at: At,
    pub range: Option<(At, At)>,
    pub body: Body,
}
#[derive(Clone)]
pub enum Body {
    Atom(String),
    Raw(String),
    List(Vec<Form>),
}
pub fn atom(at: At, s: impl Into<String>) -> Form {
    Form {
        at,
        range: None,
        body: Body::Atom(s.into()),
    }
}
pub fn raw(at: At, text: &str) -> Form {
    Form {
        at,
        range: None,
        body: Body::Raw(text.to_owned()),
    }
}
pub fn list(at: At, v: Vec<Form>) -> Form {
    Form {
        at,
        range: None,
        body: Body::List(v),
    }
}
pub fn app(at: At, h: &str, args: Vec<Form>) -> Form {
    let mut v = Vec::with_capacity(args.len() + 1);
    v.push(atom(at, h));
    v.extend(args);
    list(at, v)
}
// One entry of the source map of a document: a form of the Clarity text (`clarity`, its bytes)
// and the Lucid source it comes from (`lucid`, `end` equal to the start while unknown).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub clarity: (usize, usize),
    pub lucid: (At, At),
}
#[derive(Clone)]
pub struct Document {
    pub text: String,
    marks: Vec<(usize, At)>,
    raw_ranges: Vec<(usize, usize, At)>,
    // The source map: every form emitted, with its range in the text and in the Lucid source.
    // Metadata only: the text is the same with or without it.
    spans: Vec<Span>,
}
// The doc comment of a top-level form in the published Clarity (v0.13, docs.rs `published`):
// its lines, and for a `define-trait` those of each of its methods.
#[derive(Clone, Default)]
pub struct Comments {
    pub lines: Vec<String>,
    pub methods: Vec<Vec<String>>,
}
impl Document {
    pub fn render(forms: &[Form]) -> Self {
        Self::documented(forms, &[], &[])
    }
    // The forms, each after its doc comment (`comments`, by index, may be shorter), and the doc
    // of the contract (`header`) on the first lines, followed by a blank line. Each line is
    // `;; text` at the indentation of what it documents, directly above it; a trait whose methods
    // are documented is written one method per line. Without comments, the text of `render`.
    pub fn documented(forms: &[Form], comments: &[Comments], header: &[String]) -> Self {
        let mut d = Self {
            text: String::new(),
            marks: vec![],
            raw_ranges: vec![],
            spans: vec![],
        };
        if !header.is_empty() {
            for line in header {
                d.comment(line, 0);
            }
            d.text.push('\n');
        }
        for (i, f) in forms.iter().enumerate() {
            match comments.get(i) {
                Some(c) => {
                    for line in &c.lines {
                        d.comment(line, 0);
                    }
                    if c.methods.iter().any(|m| !m.is_empty()) {
                        d.documented_trait(f, &c.methods);
                    } else {
                        d.emit(f, 0);
                    }
                }
                None => d.emit(f, 0),
            }
            d.text.push_str("\n\n")
        }
        d
    }
    // `;; text` on its line, `;;` for an empty one.
    fn comment(&mut self, line: &str, indent: usize) {
        self.text.push_str(&" ".repeat(indent));
        self.text.push_str(";;");
        if !line.is_empty() {
            self.text.push(' ');
            self.text.push_str(line);
        }
        self.text.push('\n');
    }
    // `(define-trait name (` then each method on its own line, after its doc comment, at two
    // spaces: the methods of a trait are one list, which Clarity reads across lines and comments.
    fn documented_trait(&mut self, f: &Form, methods: &[Vec<String>]) {
        let Body::List(v) = &f.body else {
            return self.emit(f, 0);
        };
        let [head, name, list] = v.as_slice() else {
            return self.emit(f, 0);
        };
        let Body::List(items) = &list.body else {
            return self.emit(f, 0);
        };
        let start = self.text.len();
        let entry = self.spans.len();
        self.spans.push(Span {
            clarity: (start, start),
            lucid: f.range.unwrap_or((f.at, f.at)),
        });
        self.marks.push((start, f.at));
        self.text.push('(');
        self.emit(head, 2);
        self.text.push(' ');
        self.emit(name, 2);
        self.text.push(' ');
        let inner = self.text.len();
        let inner_entry = self.spans.len();
        self.spans.push(Span {
            clarity: (inner, inner),
            lucid: list.range.unwrap_or((list.at, list.at)),
        });
        self.marks.push((inner, list.at));
        self.text.push('(');
        for (k, item) in items.iter().enumerate() {
            self.text.push('\n');
            for line in methods.get(k).into_iter().flatten() {
                self.comment(line, 2);
            }
            self.text.push_str("  ");
            self.emit(item, 2);
        }
        self.text.push(')');
        self.spans[inner_entry].clarity.1 = self.text.len();
        self.text.push(')');
        self.spans[entry].clarity.1 = self.text.len();
    }
    fn emit(&mut self, f: &Form, indent: usize) {
        let start = self.text.len();
        let entry = self.spans.len();
        self.spans.push(Span {
            clarity: (start, start),
            lucid: f.range.unwrap_or((f.at, f.at)),
        });
        self.write(f, indent);
        self.spans[entry].clarity.1 = self.text.len();
    }
    fn write(&mut self, f: &Form, indent: usize) {
        self.marks.push((self.text.len(), f.at));
        match &f.body {
            Body::Atom(s) => self.text.push_str(s),
            Body::Raw(s) => {
                let start = self.text.len();
                self.text.push_str(s);
                self.raw_ranges.push((start, self.text.len(), f.at));
            }
            // A tuple is written with braces, on one line, as `clarinet format` spaces it:
            // `(tuple (a x) (b y))` is `{ a: x, b: y }`, the same program for Clarity (its
            // parser expands the braces into the list form), 5 bytes shorter.
            Body::List(v) if tuple_pairs(v) => {
                self.text.push_str("{ ");
                for (i, pair) in v[1..].iter().enumerate() {
                    if i > 0 {
                        self.text.push_str(", ")
                    }
                    let start = self.text.len();
                    self.marks.push((start, pair.at));
                    let Body::List(kv) = &pair.body else {
                        unreachable!()
                    };
                    self.emit(&kv[0], indent + 2);
                    self.text.push_str(": ");
                    self.emit(&kv[1], indent + 2);
                    self.spans.push(Span {
                        clarity: (start, self.text.len()),
                        lucid: pair.range.unwrap_or((pair.at, pair.at)),
                    });
                }
                self.text.push_str(" }");
            }
            Body::List(v) => {
                self.text.push('(');
                let h = match v.first().map(|n| &n.body) {
                    Some(Body::Atom(s)) => s.as_str(),
                    _ => "",
                };
                for (i, n) in v.iter().enumerate() {
                    if i > 0 {
                        if breaks_before(v, i) {
                            self.text.push('\n');
                            self.text.push_str(&" ".repeat(indent + 2))
                        } else {
                            self.text.push(' ')
                        }
                    }
                    match &n.body {
                        // The bindings of a `let`, one per line, each under the first, as
                        // hand-written Clarity aligns them.
                        Body::List(bindings) if h == "let" && i == 1 && bindings.len() > 1 => {
                            let start = self.text.len();
                            self.marks.push((start, n.at));
                            self.text.push('(');
                            let column =
                                self.text.len() - self.text.rfind('\n').map_or(0, |line| line + 1);
                            for (j, binding) in bindings.iter().enumerate() {
                                if j > 0 {
                                    self.text.push('\n');
                                    self.text.push_str(&" ".repeat(column))
                                }
                                self.emit(binding, indent + 4);
                            }
                            self.text.push(')');
                            self.spans.push(Span {
                                clarity: (start, self.text.len()),
                                lucid: n.range.unwrap_or((n.at, n.at)),
                            });
                        }
                        _ => self.emit(n, indent + 2),
                    }
                }
                self.text.push(')');
            }
        }
    }
    // The position in the source of the text at `pos`.
    pub fn source_at(&self, pos: usize) -> At {
        if let Some((start, _, origin)) = self
            .raw_ranges
            .iter()
            .find(|(start, end, _)| *start <= pos && pos < *end)
        {
            return origin + (pos - start);
        }
        self.marks
            .iter()
            .rev()
            .find(|(i, _)| *i <= pos)
            .map_or(0, |(_, at)| *at)
    }
    pub fn origin(&self, line: usize, col: usize) -> At {
        self.source_at(self.offset(line, col))
    }
    // The Lucid source of the text `start..end`: the exact text of a `clarity` block, or the
    // range of the innermost form that holds it, its end equal to its start when unknown. `None`
    // when no form holds it (between two top-level forms).
    pub fn lucid_range(&self, start: usize, end: usize) -> Option<(At, At)> {
        if let Some((from, to, origin)) = self
            .raw_ranges
            .iter()
            .find(|(from, to, _)| *from <= start && start < *to)
        {
            return Some((origin + (start - from), origin + (end.min(*to) - from)));
        }
        self.spans
            .iter()
            .filter(|s| s.clarity.0 <= start && end <= s.clarity.1)
            .min_by_key(|s| s.clarity.1 - s.clarity.0)
            .map(|s| s.lucid)
    }
    // Every entry of the source map.
    #[cfg(test)]
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }
    // The forms that the form at `start..end` holds directly: their text and their Lucid range.
    pub fn parts(&self, start: usize, end: usize) -> Vec<(&str, (At, At))> {
        let inner: Vec<&Span> = self
            .spans
            .iter()
            .filter(|s| start <= s.clarity.0 && s.clarity.1 <= end && s.clarity != (start, end))
            .collect();
        inner
            .iter()
            .filter(|s| {
                !inner.iter().any(|o| {
                    o.clarity != s.clarity
                        && o.clarity.0 <= s.clarity.0
                        && s.clarity.1 <= o.clarity.1
                })
            })
            .map(|s| (&self.text[s.clarity.0..s.clarity.1], s.lucid))
            .collect()
    }
    // This document followed by `other` (v0.20): the simnet copy of a contract with tests, its
    // Clarity then the forms of its test files, each part keeping its own source map.
    pub fn joined(&self, other: &Document) -> Document {
        let shift = self.text.len();
        let mut out = self.clone();
        out.text.push_str(&other.text);
        out.marks
            .extend(other.marks.iter().map(|(i, at)| (i + shift, *at)));
        out.raw_ranges.extend(
            (other.raw_ranges.iter()).map(|(from, to, at)| (from + shift, to + shift, *at)),
        );
        out.spans.extend(other.spans.iter().map(|s| Span {
            clarity: (s.clarity.0 + shift, s.clarity.1 + shift),
            lucid: s.lucid,
        }));
        out
    }
    // The byte of the text at a line and a column, both from 1, as Clarinet gives them.
    pub fn offset(&self, line: usize, col: usize) -> usize {
        let offset = self
            .text
            .split_inclusive('\n')
            .take(line.saturating_sub(1))
            .map(str::len)
            .sum::<usize>();
        let column = self
            .text
            .get(offset..)
            .unwrap_or("")
            .split('\n')
            .next()
            .unwrap_or("")
            .char_indices()
            .nth(col.saturating_sub(1))
            .map_or(0, |(i, _)| i);
        offset + column
    }
}

// Whether a list is a tuple `(tuple (k v)…)`: the head `tuple`, a word Clarity reserves, and
// pairs whose key is a name.
// Whether the printer starts a line before the item `i` of the list `v`, its head at 0.
fn breaks_before(v: &[Form], i: usize) -> bool {
    let h = head_of(v);
    breaks_by_head(v, i)
        // A `match` whose branches span several lines puts each item after its subject on
        // its own line, as `if` does: a `let` in a branch then starts its line, and its
        // bindings line up under the first one near the margin (F8).
        || (i >= 2 && h == "match" && v[2..].iter().any(spans_lines))
        // An operand of `and` or `or` after the first that spans several lines starts its own
        // line, as a branch of `if` does: `(and c (begin …))` for a statement `if c { … }` (A1
        // of v0.19).
        || (i >= 2 && matches!(h, "and" | "or") && spans_lines(&v[i]))
}
fn head_of(v: &[Form]) -> &str {
    match v.first().map(|n| &n.body) {
        Some(Body::Atom(s)) => s.as_str(),
        _ => "",
    }
}
// The breaks that the head of the list decides, whatever its items.
fn breaks_by_head(v: &[Form], i: usize) -> bool {
    let h = head_of(v);
    i > 0
        && (h == "begin"
            || (i >= 2
                && matches!(
                    h,
                    "let" | "define-public" | "define-private" | "define-read-only" | "if"
                ))
            // A body of several expressions gets one line each.
            || (i >= 2 && h == "as-contract?" && v.len() > 3)
            || (i >= 3 && h == "restrict-assets?" && v.len() > 4))
}
// Whether the printer writes `f` over several lines. The breaks that an item decides span lines
// only when that item does: each item is read once.
fn spans_lines(f: &Form) -> bool {
    match &f.body {
        Body::Atom(_) => false,
        Body::Raw(s) => s.contains('\n'),
        // A tuple stands on one line, unless one of its values does not.
        Body::List(v) if tuple_pairs(v) => v[1..].iter().any(|pair| match &pair.body {
            Body::List(kv) => spans_lines(&kv[1]),
            _ => false,
        }),
        Body::List(v) => (1..v.len()).any(|i| breaks_by_head(v, i)) || v.iter().any(spans_lines),
    }
}
fn tuple_pairs(v: &[Form]) -> bool {
    matches!(v.first().map(|h| &h.body), Some(Body::Atom(h)) if h == "tuple")
        && v.len() > 1
        && v[1..].iter().all(|pair| {
            matches!(&pair.body, Body::List(kv)
                if kv.len() == 2 && matches!(kv[0].body, Body::Atom(_)))
        })
}

// ---- Nesting of the published Clarity (F1 of v0.12) ----
//
// Clarity refuses at publication an expression nested too deep, which stacks-core 4.1.0 counts
// twice, the outermost form at 1 (`clarity/src/vm/ast`). The `VaryStackDepthChecker`
// (`stack_depth_checker.rs`) counts a list or a tuple `{ … }` one level each and refuses from
// MAX_CALL_STACK_DEPTH (128) + AST_CALL_STACK_DEPTH_BUFFER (5): 132 levels at most. The parser
// (`parser/v2/mod.rs`) counts a tuple `{ … }` two levels, the list of pairs it becomes, and
// refuses beyond one more than that: 134 at most. A tuple written `(tuple (k v))` is two lists
// for both. A Stacks node and `clarinet check` apply both limits.
pub const PUBLISHED_DEPTH: usize = 132;
pub const PARSED_DEPTH: usize = 134;
// The simnet of Clarinet 4.3.0 (clarinet-sdk), a WebAssembly build, reads a contract back as
// JSON with the recursion limit of serde_json (128 levels; the native build lifts it, a node
// never meets it: `clarity/src/vm/database/structures.rs`). A list of a function body takes three
// levels, and a value one to five more: the body deploys while each list stays at most 41 deep
// around a name, a number, a bool or `none`, 40 around a buffer or a standard principal, 39
// around a string or a contract principal, a tuple `{ … }` counting two lists. Measured on
// Clarinet 4.3.0; constants and initial values are not stored that way.
pub const SIMNET_DEPTH: usize = 41;
// One top-level form of a published contract.
pub struct Nesting {
    // The Clarity name of a function definition (`define-public`, `define-private`,
    // `define-read-only`).
    pub function: Option<String>,
    // Its deepest list as the checker counts it (a tuple `{ … }` one level), and the first list
    // that Clarity refuses: its offset, its depth and the limit it exceeds (PUBLISHED_DEPTH for
    // the checker's count, PARSED_DEPTH for the parser's, a tuple `{ … }` two levels).
    pub depth: usize,
    pub refused: Option<(usize, usize, usize)>,
    // For a function: the largest depth plus weight of a value (0 for a name, a number, a bool,
    // 1 for a buffer or a standard principal, 2 for a string or a contract principal), and the
    // first value beyond SIMNET_DEPTH: the offset of its list, the depth of that list (a tuple
    // `{ … }` counting two) and the weight of the value.
    pub simnet: usize,
    pub beyond: Option<(usize, usize, usize)>,
}
// What a leaf weighs for the simnet beyond the list that holds it.
fn weight(atom: &str) -> usize {
    if atom.starts_with('"') || atom.starts_with("u\"") || atom.starts_with('.') {
        2
    } else if let Some(principal) = atom.strip_prefix('\'') {
        if principal.contains('.') {
            2
        } else {
            1
        }
    } else if atom.starts_with("0x") {
        1
    } else {
        0
    }
}
// Measures each top-level form of a Clarity text.
pub fn nesting(text: &str) -> Vec<Nesting> {
    let bytes = text.as_bytes();
    let mut out = vec![];
    // The lists open: their offset and what they count for the parser and the simnet, which
    // count a tuple `{ … }` two levels alike.
    let mut open: Vec<(usize, usize)> = vec![];
    let mut parsed = 0;
    // The leaves read since the top-level form opened, to find the name of a function.
    let mut words: Vec<&str> = vec![];
    let mut form: Option<Nesting> = None;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b";;") {
            i = bytes[i..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |n| i + n);
            continue;
        }
        if c == b'(' || c == b'{' {
            let counted = if c == b'{' { 2 } else { 1 };
            open.push((i, counted));
            parsed += counted;
            let f = form.get_or_insert(Nesting {
                function: None,
                depth: 0,
                refused: None,
                simnet: 0,
                beyond: None,
            });
            f.depth = f.depth.max(open.len());
            if f.refused.is_none() {
                if open.len() > PUBLISHED_DEPTH {
                    f.refused = Some((i, open.len(), PUBLISHED_DEPTH));
                } else if parsed > PARSED_DEPTH {
                    f.refused = Some((i, parsed, PARSED_DEPTH));
                }
            }
            // The simnet stores a tuple `{ … }` expanded, `(tuple (k v)…)`: the word `tuple`
            // stands in the first of its two lists, one level above the fields.
            if c == b'{' && f.function.is_some() {
                let need = parsed - 1;
                f.simnet = f.simnet.max(need);
                if need > SIMNET_DEPTH && f.beyond.is_none() {
                    f.beyond = Some((i, need, 0));
                }
            }
            i += 1;
            continue;
        }
        if c == b')' || c == b'}' {
            if let Some((_, counted)) = open.pop() {
                parsed -= counted;
            }
            if open.is_empty() {
                out.extend(form.take());
                words.clear();
            }
            i += 1;
            continue;
        }
        // A leaf: a string, or an atom up to a space, a delimiter or a comment.
        let start = i;
        if c == b'"' || bytes[i..].starts_with(b"u\"") {
            i += if c == b'"' { 1 } else { 2 };
            while i < bytes.len() && bytes[i] != b'"' {
                i += if bytes[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
        } else {
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && !b"(){}\"".contains(&bytes[i])
                && !bytes[i..].starts_with(b";;")
            {
                i += 1;
            }
        }
        let leaf = text.get(start..i.min(bytes.len())).unwrap_or("");
        let Some(f) = form.as_mut() else { continue };
        if words.len() < 2 {
            words.push(leaf);
            if let ["define-public" | "define-private" | "define-read-only", name] =
                words.as_slice()
            {
                f.function = Some((*name).to_owned());
            }
        }
        if f.function.is_some() {
            let need = parsed + weight(leaf);
            f.simnet = f.simnet.max(need);
            if need > SIMNET_DEPTH && f.beyond.is_none() {
                let list = open.last().map_or(start, |(at, _)| *at);
                f.beyond = Some((list, parsed, weight(leaf)));
            }
        }
    }
    out
}
