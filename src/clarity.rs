use crate::ast::At;
#[derive(Clone)]
pub struct Form {
    pub at: At,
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
        body: Body::Atom(s.into()),
    }
}
pub fn raw(at: At, text: &str) -> Form {
    Form {
        at,
        body: Body::Raw(text.to_owned()),
    }
}
pub fn list(at: At, v: Vec<Form>) -> Form {
    Form {
        at,
        body: Body::List(v),
    }
}
pub fn app(at: At, h: &str, args: Vec<Form>) -> Form {
    let mut v = Vec::with_capacity(args.len() + 1);
    v.push(atom(at, h));
    v.extend(args);
    list(at, v)
}
pub struct Document {
    pub text: String,
    marks: Vec<(usize, At)>,
    raw_ranges: Vec<(usize, usize, At)>,
}
impl Document {
    pub fn render(forms: &[Form]) -> Self {
        let mut d = Self {
            text: String::new(),
            marks: vec![],
            raw_ranges: vec![],
        };
        for f in forms {
            d.emit(f, 0);
            d.text.push_str("\n\n")
        }
        d
    }
    fn emit(&mut self, f: &Form, indent: usize) {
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
                    self.marks.push((self.text.len(), pair.at));
                    let Body::List(kv) = &pair.body else {
                        unreachable!()
                    };
                    self.emit(&kv[0], indent + 2);
                    self.text.push_str(": ");
                    self.emit(&kv[1], indent + 2);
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
                        let multiline = matches!(h, "begin")
                            || (i >= 2
                                && matches!(
                                    h,
                                    "let"
                                        | "define-public"
                                        | "define-private"
                                        | "define-read-only"
                                        | "if"
                                ))
                            // A body of several expressions gets one line each.
                            || (i >= 2 && h == "as-contract?" && v.len() > 3)
                            || (i >= 3 && h == "restrict-assets?" && v.len() > 4);
                        if multiline {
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
                            self.marks.push((self.text.len(), n.at));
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
// The simnet of Clarinet 4.2.0 (clarinet-sdk), a WebAssembly build, reads a contract back as
// JSON with the recursion limit of serde_json (128 levels; the native build lifts it, a node
// never meets it: `clarity/src/vm/database/structures.rs`). A list of a function body takes three
// levels, and a value one to five more: the body deploys while each list stays at most 41 deep
// around a name, a number, a bool or `none`, 40 around a buffer or a standard principal, 39
// around a string or a contract principal, a tuple `{ … }` counting two lists. Measured on
// Clarinet 4.2.0; constants and initial values are not stored that way.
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
