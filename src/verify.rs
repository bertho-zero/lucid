// What `lucidc verify` decides (v0.17, step 17b), without the network nor the compiler: a deployed
// contract compared with the Clarity that the project compiles. *Identical*, the same bytes
// deployed in the version of Clarity that the compiler writes; *equivalent*, the same tokens of
// Clarity, comments, whitespace and the commas of tuples aside, a contract that behaves the same
// and costs otherwise at each call that loads it; *different*, from the first definition that
// differs, with whether the interface differs too. Out of the feature `cli`, as fetch.rs is, so
// that the playground can give the same verdict: the network and the compilation are the
// caller's (deps.rs).
use crate::{docs, fetch::Fetched, manifest::VERSION};
use serde::Serialize;
use serde_json::Value;
use std::iter::Peekable;
use std::str::CharIndices;

// A token of Clarity as the comparison reads it: a delimiter, an atom (a name, a literal, a
// principal), or a string, by its value, its escapes read.
#[derive(Debug, PartialEq)]
enum Token {
    Delimiter(char),
    Atom(String),
    Ascii(String),
    Utf8(String),
}

// The tokens of a Clarity source, each with its offset. Whitespace, the commas of a tuple and a
// comment, from `;` to the end of its line, are not tokens; `:` is one, so that `{a:u1}` reads
// as `{ a: u1 }`. Never refused: a source that the chain took is Clarity, and an unterminated
// string runs to the end.
fn tokens(src: &str) -> Vec<(usize, Token)> {
    let mut out = vec![];
    let mut chars = src.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            ',' => {}
            c if c.is_whitespace() => {}
            ';' => {
                for (_, c) in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '(' | ')' | '{' | '}' | ':' => out.push((at, Token::Delimiter(c))),
            '"' => out.push((at, Token::Ascii(string(&mut chars, false)))),
            'u' if chars.peek().is_some_and(|&(_, next)| next == '"') => {
                chars.next();
                out.push((at, Token::Utf8(string(&mut chars, true))));
            }
            _ => {
                let mut end = at + c.len_utf8();
                while let Some(&(i, next)) = chars.peek() {
                    if next.is_whitespace() || "(){}:,;\"".contains(next) {
                        break;
                    }
                    end = i + next.len_utf8();
                    chars.next();
                }
                out.push((at, Token::Atom(src[at..end].to_owned())));
            }
        }
    }
    out
}

// The value of a string whose `"` is read, up to its closing `"`: the escapes of Clarity, `\\`,
// `\"`, `\n`, `\t`, `\r`, `\0`, and `\u{…}` in a UTF-8 string. Another escape is kept as written.
fn string(chars: &mut Peekable<CharIndices>, utf8: bool) -> String {
    let mut value = String::new();
    while let Some((_, c)) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next().map(|(_, e)| e) {
                Some('n') => value.push('\n'),
                Some('t') => value.push('\t'),
                Some('r') => value.push('\r'),
                Some('0') => value.push('\0'),
                Some(e @ ('\\' | '"')) => value.push(e),
                Some('u') if utf8 && chars.peek().is_some_and(|&(_, c)| c == '{') => {
                    chars.next();
                    let mut hex = String::new();
                    let mut closed = false;
                    while let Some((_, c)) = chars.next_if(|&(_, c)| c != '"') {
                        if c == '}' {
                            closed = true;
                            break;
                        }
                        hex.push(c);
                    }
                    let code = u32::from_str_radix(&hex, 16).ok();
                    match code.and_then(char::from_u32).filter(|_| closed) {
                        Some(c) => value.push(c),
                        None => {
                            value.push_str("\\u{");
                            value.push_str(&hex);
                            if closed {
                                value.push('}');
                            }
                        }
                    }
                }
                Some(e) => {
                    value.push('\\');
                    value.push(e);
                }
                None => value.push('\\'),
            },
            c => value.push(c),
        }
    }
    value
}

// The top-level forms of a token list, as ranges of it: from a token at depth 0 to the delimiter
// that closes it. An unclosed form runs to the end.
fn forms(tokens: &[(usize, Token)]) -> Vec<std::ops::Range<usize>> {
    let mut forms = vec![];
    let (mut depth, mut start) = (0usize, 0);
    for (i, (_, token)) in tokens.iter().enumerate() {
        if depth == 0 {
            start = i;
        }
        match token {
            Token::Delimiter('(' | '{') => depth += 1,
            Token::Delimiter(')' | '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            forms.push(start..i + 1);
        }
    }
    if depth > 0 {
        forms.push(start..tokens.len());
    }
    forms
}

// What a top-level form is called in a verdict: a definition by its keyword and its name,
// `define-public transfer`, `define-constant ERR_OWNER_ONLY`, and so a trait used or implemented,
// `impl-trait 'SP….sip-010-trait`; another form by its head, `(map-set …)`.
fn label(form: &[(usize, Token)]) -> String {
    let atom = |i: usize| match form.get(i) {
        Some((_, Token::Atom(a))) => Some(a.as_str()),
        _ => None,
    };
    let opens = |i: usize| matches!(form.get(i), Some((_, Token::Delimiter('('))));
    let Some(head) = atom(1).filter(|_| opens(0)) else {
        return match form.first() {
            Some((_, Token::Atom(a))) => a.clone(),
            Some((_, Token::Delimiter('{'))) => "{…}".into(),
            _ => "(…)".into(),
        };
    };
    if !head.starts_with("define-") && !matches!(head, "use-trait" | "impl-trait") {
        return format!("({head} …)");
    }
    match atom(2).or_else(|| atom(3).filter(|_| opens(2))) {
        Some(name) => format!("{head} {name}"),
        None => head.to_owned(),
    }
}

// The line of an offset, from 1.
fn line(src: &str, at: usize) -> usize {
    src[..at].bytes().filter(|&b| b == b'\n').count() + 1
}

// Where two Clarity texts first differ: the definition that holds the first token that differs
// (the deployed one, or the compiled one when the deployed source ends before), and the line of
// that token in each text, `None` in a text that ends before it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Difference {
    pub definition: String,
    pub deployed_line: Option<usize>,
    pub compiled_line: Option<usize>,
    // The definition of the compiled Clarity at that place, when it is another one.
    #[serde(skip)]
    pub compiled_definition: Option<String>,
}

// How a deployed source compares with the Clarity compiled: the same bytes, the same tokens, or
// where they first differ.
#[derive(Debug, PartialEq)]
pub enum Texts {
    Identical,
    SameTokens,
    Differ(Difference),
}

pub fn compare(deployed: &str, compiled: &str) -> Texts {
    if deployed == compiled {
        return Texts::Identical;
    }
    let (ours, theirs) = (tokens(deployed), tokens(compiled));
    let Some(first) = (0..ours.len().max(theirs.len()))
        .find(|&i| ours.get(i).map(|(_, t)| t) != theirs.get(i).map(|(_, t)| t))
    else {
        return Texts::SameTokens;
    };
    // The definition of each text that holds the token `first`: the same in both up to it.
    let holding = |all: &[(usize, Token)]| {
        let found = forms(all).into_iter().find(|f| f.contains(&first));
        found.map(|f| label(&all[f]))
    };
    let (deployed_definition, compiled_definition) = (holding(&ours), holding(&theirs));
    let definition = deployed_definition
        .clone()
        .or_else(|| compiled_definition.clone())
        .unwrap_or_default();
    Texts::Differ(Difference {
        deployed_line: ours.get(first).map(|&(at, _)| line(deployed, at)),
        compiled_line: theirs.get(first).map(|&(at, _)| line(compiled, at)),
        compiled_definition: compiled_definition
            .filter(|c| deployed_definition.as_ref().is_some_and(|d| d != c)),
        definition,
    })
}

// The first item of the interface `compiled`, as the type checker infers it, that the interface
// `deployed`, as a node serves it, does not have as it is: `the function `transfer``; `None` when
// they agree. Both are in Clarinet's format; the epoch and the version are not compared. A type
// that the checker leaves to Clarinet, `{"unknown": bound}`, agrees with every type that its bound
// admits, as tests/oracle.mjs reads it.
pub fn interface_difference(compiled: &Value, deployed: &Value) -> Option<String> {
    let first = interface_differences(compiled, deployed)
        .into_iter()
        .next()?;
    Some(format!("the {} `{}`", first.noun, first.name))
}

// An item that one interface does not have as the other has it: its noun (`function`, `constant`…)
// and its name, and the item in each interface, `None` in the one that lacks it.
pub struct Item {
    pub noun: &'static str,
    pub name: String,
    pub compiled: Option<Value>,
    pub deployed: Option<Value>,
}
// Every item that the interfaces do not have alike (`lucidc import`, step 17e), list by list:
// the functions, the variables and constants, the maps, the tokens; in each, the items that one
// of them lacks by their name, then those that differ, by their name.
pub fn interface_differences(compiled: &Value, deployed: &Value) -> Vec<Item> {
    let lists: [(&str, &str); 5] = [
        ("functions", "function"),
        ("variables", "variable"),
        ("maps", "map"),
        ("fungible_tokens", "token"),
        ("non_fungible_tokens", "token"),
    ];
    let mut found = vec![];
    for (list, noun) in lists {
        let items = |interface: &Value| -> Vec<Value> {
            let mut items = interface[list].as_array().cloned().unwrap_or_default();
            items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
            items
        };
        let (mine, real) = (items(compiled), items(deployed));
        let name = |item: &Value| item["name"].as_str().unwrap_or_default().to_owned();
        let find = |items: &[Value], n: &str| items.iter().find(|i| name(i) == n).cloned();
        let mut lacking: Vec<String> = (mine.iter().map(name))
            .filter(|n| find(&real, n).is_none())
            .chain(real.iter().map(name).filter(|n| find(&mine, n).is_none()))
            .collect();
        lacking.sort();
        for n in lacking {
            found.push(Item {
                noun,
                compiled: find(&mine, &n),
                deployed: find(&real, &n),
                name: n,
            });
        }
        for a in &mine {
            let Some(b) = find(&real, &name(a)) else {
                continue;
            };
            let same = match list {
                "functions" => {
                    let (x, y) = (as_list(&a["args"]), as_list(&b["args"]));
                    a["access"] == b["access"]
                        && x.len() == y.len()
                        && x.iter()
                            .zip(y)
                            .all(|(p, q)| p["name"] == q["name"] && agree(&p["type"], &q["type"]))
                        && agree(&a["outputs"]["type"], &b["outputs"]["type"])
                }
                "variables" => a["access"] == b["access"] && agree(&a["type"], &b["type"]),
                "maps" => agree(&a["key"], &b["key"]) && agree(&a["value"], &b["value"]),
                "non_fungible_tokens" => agree(&a["type"], &b["type"]),
                _ => true,
            };
            if !same {
                let noun = match (list, a["access"].as_str()) {
                    ("variables", Some("constant")) => "constant",
                    _ => noun,
                };
                found.push(Item {
                    noun,
                    name: name(a),
                    compiled: Some(a.clone()),
                    deployed: Some(b),
                });
            }
        }
    }
    found
}
fn as_list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
// The single key of a type that is an object, and what it holds.
fn kind(ty: &Value) -> Option<(&str, &Value)> {
    let object = ty.as_object().filter(|o| o.len() == 1)?;
    object.iter().next().map(|(k, v)| (k.as_str(), v))
}
// The fields of a tuple type, by name.
fn fields(body: &Value) -> Vec<&Value> {
    let mut fields: Vec<&Value> = as_list(body).iter().collect();
    fields.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    fields
}
// Whether the type `mine`, the checker's, is the type `real`, Clarinet's.
fn agree(mine: &Value, real: &Value) -> bool {
    if let Some(bound) = mine.get("unknown") {
        return bound.is_null() || within(real, bound);
    }
    if mine.is_string() || real.is_string() {
        return mine == real;
    }
    let (Some((k, a)), Some((l, b))) = (kind(mine), kind(real)) else {
        return false;
    };
    if k != l {
        return false;
    }
    match k {
        "buffer" | "string-ascii" | "string-utf8" => a["length"] == b["length"],
        "list" => a["length"] == b["length"] && agree(&a["type"], &b["type"]),
        "optional" => agree(a, b),
        "response" => agree(&a["ok"], &b["ok"]) && agree(&a["error"], &b["error"]),
        "tuple" => {
            let (x, y) = (fields(a), fields(b));
            x.len() == y.len()
                && x.iter()
                    .zip(&y)
                    .all(|(f, g)| f["name"] == g["name"] && agree(&f["type"], &g["type"]))
        }
        _ => false,
    }
}
// Whether the type `real` is admitted by `bound`: the same shapes, lengths at most equal, a side
// left undetermined (`none`) admitted anywhere.
fn within(real: &Value, bound: &Value) -> bool {
    if bound.is_null() || real == "none" {
        return true;
    }
    if let Some(inner) = bound.get("unknown") {
        return within(real, inner);
    }
    let principal = |t: &Value| t == "principal" || t == "trait_reference";
    if bound.is_string() || real.is_string() {
        return bound == real || (principal(bound) && principal(real));
    }
    let (Some((k, a)), Some((l, b))) = (kind(bound), kind(real)) else {
        return false;
    };
    if k != l {
        return false;
    }
    let shorter = || b["length"].as_u64() <= a["length"].as_u64();
    match k {
        "buffer" | "string-ascii" | "string-utf8" => shorter(),
        "list" => shorter() && within(&b["type"], &a["type"]),
        "optional" => within(b, a),
        "response" => within(&b["ok"], &a["ok"]) && within(&b["error"], &a["error"]),
        "tuple" => {
            let (x, y) = (fields(a), fields(b));
            x.len() == y.len()
                && x.iter()
                    .zip(&y)
                    .all(|(f, g)| f["name"] == g["name"] && within(&g["type"], &f["type"]))
        }
        _ => false,
    }
}

// The verdict, and the exit status of `lucidc verify`: 0 is the only success; a script tells the
// weaker verdict apart by its status.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Identical,
    Equivalent,
    Different,
}
impl Verdict {
    pub fn status(self) -> u8 {
        match self {
            Verdict::Identical => 0,
            Verdict::Equivalent => 3,
            Verdict::Different => 2,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct DocComments {
    pub manifest: &'static str,
    // Another mode that gives the deployed bytes, when the verdict is `equivalent`: the first in
    // the order none, summary, full; the text names each one (`summary` and `full` give the same
    // bytes when every doc comment is one paragraph).
    pub identical_with: Option<&'static str>,
    #[serde(skip)]
    pub all: Vec<&'static str>,
}
#[derive(Debug, Serialize)]
pub struct Bytes {
    pub deployed: usize,
    pub compiled: usize,
}
#[derive(Debug, Serialize)]
pub struct Deployed {
    pub clarity_version: String,
    pub epoch: String,
    pub publish_height: u64,
}

// The report of `lucidc verify`: its verdict and what it rests on, as one JSON object under
// `--message-format json`, in the order of its fields.
#[derive(Debug, Serialize)]
pub struct Report {
    schema: u32,
    #[serde(rename = "type")]
    kind: &'static str,
    pub id: String,
    pub contract: String,
    pub verdict: Verdict,
    pub compiler: &'static str,
    pub doc_comments: DocComments,
    pub bytes: Bytes,
    pub deployed: Deployed,
    pub first_difference: Option<Difference>,
    pub interface_differs: bool,
    // What the text says beyond the JSON: whether the tokens are the same, the version that the
    // compiler writes, the item of the interface that differs.
    #[serde(skip)]
    same_tokens: bool,
    #[serde(skip)]
    version: String,
    #[serde(skip)]
    interface: Option<String>,
}

impl Report {
    // The contract `deployed`, deployed as `id`, against the contract `contract` of the project:
    // its Clarity `compiled` in the mode `mode` of the manifest and its `interface` as the type
    // checker infers it, in Clarity `version`. The same text deployed in another version is
    // different.
    pub fn new(
        id: &str,
        contract: &str,
        deployed: &Fetched,
        compiled: &str,
        interface: &Value,
        version: u8,
        mode: docs::Mode,
    ) -> Self {
        let texts = compare(&deployed.source, compiled);
        let field = |key: &str| {
            deployed.interface[key]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        let clarity_version = field("clarity_version");
        let written = format!("Clarity{version}");
        let other_version = clarity_version != written;
        let verdict = match &texts {
            _ if other_version => Verdict::Different,
            Texts::Identical => Verdict::Identical,
            Texts::SameTokens => Verdict::Equivalent,
            Texts::Differ(_) => Verdict::Different,
        };
        // The same tokens are the same interface; another version or other tokens may not be.
        let interface = match verdict {
            Verdict::Different => interface_difference(interface, &deployed.interface),
            _ => None,
        };
        let same_tokens = !matches!(texts, Texts::Differ(_));
        Report {
            schema: crate::diagnostics::SCHEMA,
            kind: "verify",
            id: id.to_owned(),
            contract: contract.to_owned(),
            verdict,
            compiler: VERSION,
            doc_comments: DocComments {
                manifest: mode.name(),
                identical_with: None,
                all: vec![],
            },
            bytes: Bytes {
                deployed: deployed.source.len(),
                compiled: compiled.len(),
            },
            deployed: Deployed {
                clarity_version,
                epoch: field("epoch"),
                publish_height: deployed.publish_height,
            },
            first_difference: match texts {
                Texts::Differ(difference) => Some(difference),
                _ => None,
            },
            interface_differs: interface.is_some(),
            same_tokens,
            version: written,
            interface,
        }
    }

    // `"doc_comments": mode` gives the deployed bytes, when the manifest gives the same tokens.
    pub fn identical_with(&mut self, mode: docs::Mode) {
        let modes = &mut self.doc_comments;
        modes.identical_with.get_or_insert(mode.name());
        modes.all.push(mode.name());
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("a report is serialisable")
    }

    // The verdict in words, for the contract `contract` of the manifest `manifest`; `pinned`:
    // whether the manifest pins the compiler.
    pub fn text(&self, manifest: &str, pinned: bool) -> String {
        let id = &self.id;
        let compiled = format!(
            "the Clarity that lucidc {VERSION} compiles from `{}` of {manifest}",
            self.contract
        );
        let version = spaced(&self.deployed.clarity_version);
        let mut lines = vec![];
        match self.verdict {
            Verdict::Identical => lines.push(format!(
                "{id}: identical: {compiled}, byte for byte ({} bytes), deployed in {version} at \
                 height {}",
                self.bytes.deployed, self.deployed.publish_height
            )),
            Verdict::Equivalent => {
                let (deployed, ours) = (self.bytes.deployed, self.bytes.compiled);
                let cost = match deployed.abs_diff(ours) {
                    0 => "as many bytes, which cost the same".to_owned(),
                    n => format!(
                        "each call that loads the contract pays for {n} {} than the compiled \
                         Clarity would, in read_length and in runtime",
                        if deployed > ours {
                            "bytes more"
                        } else {
                            "bytes fewer"
                        }
                    ),
                };
                lines.push(format!(
                    "{id}: equivalent, not identical: {compiled}, comments, whitespace and the \
                     commas of tuples aside; the same code, which behaves the same, in {deployed} \
                     bytes where the compiled Clarity has {ours}: {cost}"
                ));
                let modes = &self.doc_comments;
                if !modes.all.is_empty() {
                    let all: Vec<String> = modes.all.iter().map(|m| format!("\"{m}\"")).collect();
                    lines.push(format!(
                        "identical with \"doc_comments\": {}; the manifest says \"{}\"",
                        all.join(" or "),
                        modes.manifest
                    ));
                }
            }
            Verdict::Different => {
                let mut line = match &self.first_difference {
                    Some(d) => {
                        let at = |line: Option<usize>, text: &str| match line {
                            Some(line) => format!("line {line} of the {text}"),
                            None => format!("the end of the {text}"),
                        };
                        let place = match &d.compiled_definition {
                            Some(other) => format!(
                                "{}, where the compiled Clarity has `{other}`, at its line {}",
                                at(d.deployed_line, "deployed source"),
                                d.compiled_line.unwrap_or_default()
                            ),
                            None => format!(
                                "{} and {}",
                                at(d.deployed_line, "deployed source"),
                                at(d.compiled_line, "compiled Clarity")
                            ),
                        };
                        format!(
                            "{id}: different from {compiled}, from `{}`: {place}",
                            d.definition
                        )
                    }
                    None => format!(
                        "{id}: different: {compiled}, {}, but deployed in {version}",
                        if self.same_tokens && self.bytes.deployed == self.bytes.compiled {
                            "byte for byte"
                        } else {
                            "comments and whitespace aside"
                        }
                    ),
                };
                if self.first_difference.is_some() && self.deployed.clarity_version != self.version
                {
                    line.push_str(&format!(", and deployed in {version}"));
                }
                match &self.interface {
                    Some(item) => line.push_str(&format!("; the interface differs too, at {item}")),
                    None => line.push_str("; the interface is the same"),
                }
                lines.push(line);
                if self.deployed.clarity_version != self.version {
                    lines.push(format!(
                        "lucidc writes {}: the same text in another version of Clarity may be \
                         read otherwise",
                        spaced(&self.version)
                    ));
                }
            }
        }
        if !pinned && self.verdict != Verdict::Identical {
            lines.push(format!(
                "the manifest pins no compiler: another version than lucidc {VERSION} may have \
                 compiled the deployed contract"
            ));
        }
        lines.join("\n")
    }
}

// `Clarity7` as `Clarity 7`.
fn spaced(version: &str) -> String {
    match version.strip_prefix("Clarity") {
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => format!("Clarity {n}"),
        _ => version.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn texts(src: &str) -> Vec<String> {
        tokens(src)
            .into_iter()
            .map(|(_, t)| match t {
                Token::Delimiter(c) => c.to_string(),
                Token::Atom(a) => a,
                Token::Ascii(s) => format!("{s:?}"),
                Token::Utf8(s) => format!("u{s:?}"),
            })
            .collect()
    }

    // Whitespace, comments and the commas of a tuple are no tokens; `:` is one; a string is read
    // with its escapes, a `;` or a `"` in it is text, and it is compared by its value and its kind.
    #[test]
    fn the_tokens_of_clarity() {
        assert_eq!(
            texts("(define-constant A {a:u1,b: \"x;y\"}) ; one\n;; two\n\t(ok A)"),
            [
                "(",
                "define-constant",
                "A",
                "{",
                "a",
                ":",
                "u1",
                "b",
                ":",
                "\"x;y\"",
                "}",
                ")",
                "(",
                "ok",
                "A",
                ")"
            ]
        );
        assert_eq!(
            texts(
                r#"(print "a\"b\\c\n") 'SP000000000000000000002Q6VF78.pox-4 .token u"\u{e9}" u1"#
            ),
            [
                "(",
                "print",
                "\"a\\\"b\\\\c\\n\"",
                ")",
                "'SP000000000000000000002Q6VF78.pox-4",
                ".token",
                "u\"é\"",
                "u1"
            ]
        );
        assert_eq!(tokens(r#"u"\u{41}""#), tokens(r#"u"A""#));
        assert_ne!(tokens(r#""A""#), tokens(r#"u"A""#));
        assert_eq!(texts("{ a: u1, b: u2 }"), texts("{a:u1 b:u2}"));
        // An escape that Clarity does not have, kept as written; an unterminated string.
        assert_eq!(
            texts(r#""a\qb" u"\u{zz}""#),
            ["\"a\\\\qb\"", "u\"\\\\u{zz}\""]
        );
        assert_eq!(texts("(f \"open"), ["(", "f", "\"open\""]);
    }

    // A definition is named by its keyword and its name; another form by its head.
    #[test]
    fn a_definition_is_named() {
        let named = |src: &str| -> Vec<String> {
            let all = tokens(src);
            forms(&all).into_iter().map(|f| label(&all[f])).collect()
        };
        assert_eq!(
            named(
                "(define-public (transfer (amount uint)) (ok true))\n\
                 (define-constant ERR_OWNER_ONLY (err u100))\n(define-map m uint bool)\n\
                 (map-set m u1 true) (define-read-only) x {a: u1} ((f) x)\n\
                 (use-trait ft .sip-010.sip-010-trait) (impl-trait .sip-010.sip-010-trait) (open"
            ),
            [
                "define-public transfer",
                "define-constant ERR_OWNER_ONLY",
                "define-map m",
                "(map-set …)",
                "define-read-only",
                "x",
                "{…}",
                "(…)",
                "use-trait ft",
                "impl-trait .sip-010.sip-010-trait",
                "(open …)"
            ]
        );
    }

    // Identical bytes; the same tokens laid out otherwise; and where two texts first differ:
    // the definition, the line of each text, the other definition when they differ there, and
    // a text that ends before the other.
    #[test]
    fn two_texts_compared() {
        let compiled = "(define-data-var total uint u0)\n\n(define-public (add (amount uint))\n  (begin\n    (var-set total (+ (var-get total) amount))\n    (ok (var-get total))))\n";
        assert_eq!(compare(compiled, compiled), Texts::Identical);
        let laid_out = ";; Adds.\n(define-data-var total uint u0)\n(define-public (add (amount uint)) (begin (var-set total (+ (var-get total) amount)) (ok (var-get total))))";
        assert_eq!(compare(laid_out, compiled), Texts::SameTokens);
        let changed = compiled.replace("(ok (var-get total))", "(ok u1)");
        assert_eq!(
            compare(&changed, compiled),
            Texts::Differ(Difference {
                definition: "define-public add".into(),
                deployed_line: Some(6),
                compiled_line: Some(6),
                compiled_definition: None,
            })
        );
        let longer = format!("{compiled}(define-read-only (get-total) (var-get total))\n");
        assert_eq!(
            compare(compiled, &longer),
            Texts::Differ(Difference {
                definition: "define-read-only get-total".into(),
                deployed_line: None,
                compiled_line: Some(7),
                compiled_definition: None,
            })
        );
        assert_eq!(
            compare(&longer, compiled),
            Texts::Differ(Difference {
                definition: "define-read-only get-total".into(),
                deployed_line: Some(7),
                compiled_line: None,
                compiled_definition: None,
            })
        );
        let inserted = compiled.replace(
            "\n(define-public",
            "\n(define-constant LIMIT u5)\n(define-public",
        );
        assert_eq!(
            compare(compiled, &inserted),
            Texts::Differ(Difference {
                definition: "define-public add".into(),
                deployed_line: Some(3),
                compiled_line: Some(3),
                compiled_definition: Some("define-constant LIMIT".into()),
            })
        );
    }

    fn interface(functions: Value, maps: Value) -> Value {
        json!({"functions": functions, "variables": [{"name": "total", "type": "uint128", "access": "variable"}],
            "maps": maps, "fungible_tokens": [], "non_fungible_tokens": [], "epoch": "Epoch41",
            "clarity_version": "Clarity7"})
    }

    // The interfaces agree item by item, in any order, the bound of the type checker admitting a
    // narrower type; a function, a parameter, a result, a map or its absence is a difference.
    #[test]
    fn two_interfaces_compared() {
        let add = json!({"name": "add", "access": "public", "args": [{"name": "amount", "type": "uint128"}],
            "outputs": {"type": {"response": {"ok": "uint128", "error": "none"}}}});
        let name = json!({"name": "get-name", "access": "read_only", "args": [],
            "outputs": {"type": {"response": {"ok": {"string-ascii": {"length": 5}}, "error": "none"}}}});
        let bounded = json!({"name": "get-name", "access": "read_only", "args": [],
            "outputs": {"type": {"response": {"ok": {"unknown": {"string-ascii": {"length": 32}}}, "error": "none"}}}});
        let map = json!([{"name": "m", "key": {"tuple": [{"name": "b", "type": "bool"}, {"name": "a", "type": "uint128"}]}, "value": "bool"}]);
        let real = interface(json!([add, name]), map.clone());
        let mut mine = interface(
            json!([bounded, add]),
            json!([{"name": "m",
            "key": {"tuple": [{"name": "a", "type": "uint128"}, {"name": "b", "type": "bool"}]}, "value": "bool"}]),
        );
        mine.as_object_mut().unwrap().remove("epoch");
        assert_eq!(interface_difference(&mine, &real), None);
        // The interface with `f` in place of the function of its name.
        let with = |f: Value| {
            let functions: Vec<Value> = [add.clone(), name.clone()]
                .into_iter()
                .map(|g| if g["name"] == f["name"] { f.clone() } else { g })
                .collect();
            interface(json!(functions), map.clone())
        };
        let mut param = add.clone();
        param["args"][0]["type"] = json!("int128");
        assert_eq!(
            interface_difference(&with(param), &real).as_deref(),
            Some("the function `add`")
        );
        let mut result = add.clone();
        result["outputs"]["type"]["response"]["ok"] = json!("bool");
        assert_eq!(
            interface_difference(&with(result), &real).as_deref(),
            Some("the function `add`")
        );
        let mut private = add.clone();
        private["access"] = json!("private");
        assert_eq!(
            interface_difference(&with(private), &real).as_deref(),
            Some("the function `add`")
        );
        let missing = interface(json!([add]), map.clone());
        assert_eq!(
            interface_difference(&missing, &real).as_deref(),
            Some("the function `get-name`")
        );
        let wider = interface(
            json!([add, name]),
            json!([{"name": "m", "key": "uint128", "value": "bool"}]),
        );
        assert_eq!(
            interface_difference(&wider, &real).as_deref(),
            Some("the map `m`")
        );
        let mut constant = real.clone();
        constant["variables"] = json!([{"name": "total", "type": "uint128", "access": "constant"}]);
        assert_eq!(
            interface_difference(&constant, &real).as_deref(),
            Some("the constant `total`")
        );
        // A bound too narrow for the real type.
        let mut narrow = bounded.clone();
        narrow["outputs"]["type"]["response"]["ok"] =
            json!({"unknown": {"string-ascii": {"length": 3}}});
        assert_eq!(
            interface_difference(&with(narrow), &real).as_deref(),
            Some("the function `get-name`")
        );
        // Every difference (`lucidc import`, step 17e), list by list: the items that one lacks,
        // then those that differ, each with the item in each interface.
        let mut several = interface(
            json!([add]),
            json!([{"name": "m", "key": "uint128", "value": "bool"}]),
        );
        several["variables"] = json!([{"name": "total", "type": "uint128", "access": "constant"}]);
        let all: Vec<(&str, String, bool, bool)> = interface_differences(&several, &real)
            .into_iter()
            .map(|i| (i.noun, i.name, i.compiled.is_some(), i.deployed.is_some()))
            .collect();
        assert_eq!(
            all,
            [
                ("function", "get-name".to_owned(), false, true),
                ("constant", "total".to_owned(), true, true),
                ("map", "m".to_owned(), true, true),
            ]
        );
    }

    fn fetched(source: &str, version: &str) -> Fetched {
        let interface = json!({"functions": [], "variables": [], "maps": [], "fungible_tokens": [],
            "non_fungible_tokens": [], "epoch": "Epoch41", "clarity_version": version});
        Fetched {
            id: "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.token".into(),
            source: source.into(),
            publish_height: 12,
            served: vec![],
            interface,
        }
    }

    // The verdicts, their status, their JSON and their text.
    #[test]
    fn a_report_gives_the_verdict() {
        let id = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.token";
        let compiled = "(define-constant A u1)\n";
        let empty = json!({"functions": [], "variables": [], "maps": [], "fungible_tokens": [],
            "non_fungible_tokens": []});
        let report = |source: &str, version: &str| {
            let deployed = fetched(source, version);
            Report::new(
                id,
                "token",
                &deployed,
                compiled,
                &empty,
                7,
                docs::Mode::None,
            )
        };
        let identical = report(compiled, "Clarity7");
        assert_eq!(identical.verdict.status(), 0);
        assert_eq!(
            identical.json(),
            format!(
                "{{\"schema\":1,\"type\":\"verify\",\"id\":\"{id}\",\"contract\":\"token\",\
                 \"verdict\":\"identical\",\"compiler\":\"{VERSION}\",\"doc_comments\":\
                 {{\"manifest\":\"none\",\"identical_with\":null}},\"bytes\":{{\"deployed\":23,\
                 \"compiled\":23}},\"deployed\":{{\"clarity_version\":\"Clarity7\",\"epoch\":\
                 \"Epoch41\",\"publish_height\":12}},\"first_difference\":null,\
                 \"interface_differs\":false}}"
            )
        );
        assert_eq!(
            identical.text("lucid.json", true),
            format!("{id}: identical: the Clarity that lucidc {VERSION} compiles from `token` of lucid.json, byte for byte (23 bytes), deployed in Clarity 7 at height 12")
        );
        let mut equivalent = report(";; A.\n(define-constant A u1)\n", "Clarity7");
        assert_eq!(equivalent.verdict.status(), 3);
        equivalent.identical_with(docs::Mode::Summary);
        equivalent.identical_with(docs::Mode::Full);
        let text = equivalent.text("lucid.json", false);
        assert!(text.contains(": equivalent, not identical: "), "{text}");
        assert!(text.contains("in 29 bytes where the compiled Clarity has 23: each call that loads the contract pays for 6 bytes more than the compiled Clarity would, in read_length and in runtime"), "{text}");
        assert!(text.contains("\nidentical with \"doc_comments\": \"summary\" or \"full\"; the manifest says \"none\"\nthe manifest pins no compiler"), "{text}");
        assert!(equivalent.json().contains("\"identical_with\":\"summary\""));
        let different = report("(define-constant A u2)\n", "Clarity7");
        assert_eq!(different.verdict.status(), 2);
        assert_eq!(
            different.text("lucid.json", true),
            format!("{id}: different from the Clarity that lucidc {VERSION} compiles from `token` of lucid.json, from `define-constant A`: line 1 of the deployed source and line 1 of the compiled Clarity; the interface is the same")
        );
        assert!(different.json().contains("\"first_difference\":{\"definition\":\"define-constant A\",\"deployed_line\":1,\"compiled_line\":1}"));
        let older = report(compiled, "Clarity3");
        assert_eq!(older.verdict, Verdict::Different);
        assert_eq!(
            older.text("lucid.json", true),
            format!("{id}: different: the Clarity that lucidc {VERSION} compiles from `token` of lucid.json, byte for byte, but deployed in Clarity 3; the interface is the same\nlucidc writes Clarity 7: the same text in another version of Clarity may be read otherwise")
        );
    }
}
