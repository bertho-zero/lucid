// What `lucidc verify` decides (v0.17, step 17b), without the network nor the compiler: a deployed
// contract compared with the Clarity that the project compiles. *Identical*, the same bytes
// deployed in the version of Clarity that the compiler writes; *equivalent*, the same tokens of
// Clarity, comments, whitespace and the commas of tuples aside, a contract that behaves the same
// and costs otherwise at each call that loads it; *different*, from the first definition that
// differs, with whether the interface differs too; *converted* (v0.21), a conversion of the
// deployed contract by `lucidc import`, compared by its interface. And what `lucidc abi diff`
// decides (v0.21): each change from one interface to another, breaking or compatible
// (`changes`), which the import's check and the playground's *same interface* read too. Out of
// the feature `cli`, as fetch.rs is, so that the playground can give the same verdict: the
// network and the compilation are the caller's (deps.rs).
use crate::{docs, fetch::Fetched, manifest::VERSION, types};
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
// they agree (`changes`, private functions included, constants by their name).
pub fn interface_difference(compiled: &Value, deployed: &Value) -> Option<String> {
    let options = Options {
        private_functions: true,
        renamed: Some(&[]),
        traits: None,
        sides: ("deployed contract", "compiled Clarity"),
    };
    let first = changes(deployed, compiled, &options).into_iter().next()?;
    Some(format!("the {} `{}`", first.item, first.name))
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
// left undetermined (`none`) admitted anywhere. A type that the checker leaves to Clarinet is
// admitted when its own bound is.
fn within(real: &Value, bound: &Value) -> bool {
    if bound.is_null() || real == "none" {
        return true;
    }
    if let Some(inner) = bound.get("unknown") {
        return within(real, inner);
    }
    if let Some(inner) = real.get("unknown") {
        return within(inner, bound);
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

// ---- The interface comparison (v0.21): `lucidc abi diff`, `verify` on a conversion, the
// import's check and the playground's *same interface* ----

// Whether a change keeps every caller of the old working: the rule of trait conformance in
// Clarity 7, parameters contravariant and results covariant (`within`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Breaking,
    Compatible,
}
impl Class {
    fn of(compatible: bool) -> Self {
        match compatible {
            true => Class::Compatible,
            false => Class::Breaking,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Class::Breaking => "breaking",
            Class::Compatible => "compatible",
        }
    }
}

// An item that the new interface does not have as the old: its kind (`function`, `map`,
// `variable`, `constant`, `token`, `trait`), its name in the old, what changed (`removed`,
// `added`, `access`, `parameters`, `parameter`, `result`, `type`, `renamed`), its class, the
// change in words, and the item on each side, in Clarinet's format.
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub item: &'static str,
    pub name: String,
    pub change: &'static str,
    pub class: Class,
    pub text: String,
    pub old: Option<Value>,
    pub new: Option<Value>,
}

// How two interfaces are compared.
pub struct Options<'a> {
    // The private functions too: a conversion is compared with its original whole.
    pub private_functions: bool,
    // `Some`: the constants of the old renamed in the new (the import's spelling), compared
    // under their new name. `None`: by their name, a constant that the new has under the
    // spelling of Lucid that the import would give it reported as renamed.
    pub renamed: Option<&'a [(String, String)]>,
    // The traits that each side implements, when both are known (`implemented`).
    pub traits: Option<(&'a [String], &'a [String])>,
    // What the words call each side: "old" and "new", "deployed contract" and "Lucid".
    pub sides: (&'a str, &'a str),
}

// Every item that `new` does not have as `old` has it, both in Clarinet's format, list by list:
// the functions, the variables and constants, the maps, the tokens, then the traits; in each, the
// items that one of them lacks by their name, then those that differ, by their name. The epoch,
// the Clarity version and the values of the constants are not compared: no interface holds them.
// A change is breaking when a caller of the old may fail on the new:
//   - a public or read-only function removed, its access changed, another number of
//     parameters, a parameter whose new type does not admit the old, a result that the old
//     does not admit (a result that the type checker leaves to Clarinet, by its bound);
//   - a map, a variable or a token removed, the type of a map, a variable or a non-fungible
//     token changed, a variable become a constant or the reverse.
// The rest is compatible: an item added, a parameter renamed or widened, a result narrowed; a
// private function, which no caller calls; a constant, which no other contract nor transaction
// reads; a trait no longer declared, since Clarity 7 admits a contract where a trait is expected
// by the signatures of its functions alone, which their own changes class.
pub fn changes(old: &Value, new: &Value, options: &Options) -> Vec<Change> {
    let (was, now) = options.sides;
    let mut old = old.clone();
    if let Some(renamed) = options.renamed {
        for v in old["variables"].as_array_mut().into_iter().flatten() {
            let name = v["name"].as_str().unwrap_or_default();
            let published = renamed.iter().find(|(clarity, _)| clarity == name);
            if let Some((_, published)) = published.filter(|_| v["access"] == "constant") {
                v["name"] = published.as_str().into();
            }
        }
    }
    let lists: [(&str, &str); 5] = [
        ("functions", "function"),
        ("variables", "variable"),
        ("maps", "map"),
        ("fungible_tokens", "token"),
        ("non_fungible_tokens", "token"),
    ];
    let shown = |ty: &Value| format!("`{}`", types::from_written(ty));
    let name = |item: &Value| item["name"].as_str().unwrap_or_default().to_owned();
    let mut out = vec![];
    for (list, noun) in lists {
        let items = |interface: &Value| -> Vec<Value> {
            let mut items = interface[list].as_array().cloned().unwrap_or_default();
            items.retain(|i| options.private_functions || i["access"] != "private");
            items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
            items
        };
        let (before, after) = (items(&old), items(new));
        let find = |items: &[Value], n: &str| items.iter().find(|i| name(i) == n).cloned();
        let noun_of = |item: &Value| match (list, item["access"].as_str()) {
            ("variables", Some("constant")) => "constant",
            _ => noun,
        };
        let mut lacking: Vec<String> = (before.iter().map(name))
            .filter(|n| find(&after, n).is_none())
            .chain(
                after
                    .iter()
                    .map(name)
                    .filter(|n| find(&before, n).is_none()),
            )
            .collect();
        lacking.sort();
        // A constant renamed to the spelling that the import gives it: one change, when the
        // renames are not given.
        let constant =
            |items: &[Value], n: &str| find(items, n).filter(|c| c["access"] == "constant");
        let mut spelled: Vec<(String, String)> = vec![];
        if options.renamed.is_none() {
            for n in &lacking {
                let spelling = crate::import::constant_of(n);
                if let (Some(a), Some(b)) = (constant(&before, n), constant(&after, &spelling)) {
                    let free = find(&before, &spelling).is_none()
                        && !spelled.iter().any(|(_, s)| *s == spelling);
                    if spelling != *n && free && agree(&b["type"], &a["type"]) {
                        spelled.push((n.clone(), spelling));
                    }
                }
            }
        }
        for n in lacking {
            if spelled.iter().any(|(_, s)| *s == n) {
                continue;
            }
            let (a, b) = (find(&before, &n), find(&after, &n));
            let private = |i: &Option<Value>| i.as_ref().is_some_and(|i| i["access"] == "private");
            let present = a.as_ref().or(b.as_ref()).expect("on a side");
            let item = noun_of(present);
            let change = match spelled.iter().find(|(o, _)| *o == n) {
                Some((_, spelling)) => Change {
                    item,
                    change: "renamed",
                    class: Class::Compatible,
                    text: format!(
                        "the constant `{n}`, `{spelling}` in the {now}: write `@name(\"{n}\")` \
                         before it to keep the old name"
                    ),
                    old: a,
                    new: find(&after, spelling),
                    name: n,
                },
                None if b.is_none() => Change {
                    item,
                    change: "removed",
                    class: Class::of(item == "constant" || private(&a)),
                    text: format!("the {item} `{n}`, which the {now} has not"),
                    old: a,
                    new: None,
                    name: n,
                },
                None => Change {
                    item,
                    change: "added",
                    class: Class::Compatible,
                    text: format!("the {item} `{n}`, which the {was} has not"),
                    old: None,
                    new: b,
                    name: n,
                },
            };
            out.push(change);
        }
        for a in &before {
            let Some(b) = find(&after, &name(a)) else {
                continue;
            };
            let n = name(a);
            let item = match list == "variables" && a["access"] != b["access"] {
                true => "variable",
                false => noun_of(a),
            };
            let change = |change, class, text: String| Change {
                item,
                name: n.clone(),
                change,
                class,
                text: format!("the {item} `{n}`: {text}"),
                old: Some(a.clone()),
                new: Some(b.clone()),
            };
            let both = |x: String, y: String| format!("{x} in the {was}, {y} in the {now}");
            let same = |x: &Value, y: &Value| agree(x, y) || agree(y, x);
            match list {
                "functions" => {
                    // A private function: no caller calls it, nor can call the new one but
                    // through a change of access.
                    let private = a["access"] == "private";
                    let class = |c| if private { Class::Compatible } else { c };
                    let access =
                        |f: &Value| f["access"].as_str().unwrap_or_default().replace('_', "-");
                    if a["access"] != b["access"] {
                        out.push(change(
                            "access",
                            class(Class::Breaking),
                            both(access(a), access(&b)),
                        ));
                        continue;
                    }
                    let (x, y) = (as_list(&a["args"]), as_list(&b["args"]));
                    let parameter = |p: &Value| {
                        format!(
                            "{}: {}",
                            p["name"].as_str().unwrap_or_default(),
                            types::from_written(&p["type"])
                        )
                    };
                    if x.len() != y.len() {
                        let all = |ps: &[Value]| {
                            let all: Vec<String> = ps.iter().map(parameter).collect();
                            format!("`({})`", all.join(", "))
                        };
                        out.push(change(
                            "parameters",
                            class(Class::Breaking),
                            both(all(x), all(y)),
                        ));
                    } else {
                        for (i, (p, q)) in x.iter().zip(y).enumerate() {
                            let kept = same(&p["type"], &q["type"]);
                            if kept && p["name"] == q["name"] {
                                continue;
                            }
                            // A call passes its arguments by position: a parameter renamed or
                            // widened takes what it took.
                            let c = Class::of(kept || within(&p["type"], &q["type"]));
                            let text =
                                both(format!("`{}`", parameter(p)), format!("`{}`", parameter(q)));
                            out.push(change(
                                "parameter",
                                class(c),
                                format!("the parameter {}, {text}", i + 1),
                            ));
                        }
                    }
                    let (r, s) = (&a["outputs"]["type"], &b["outputs"]["type"]);
                    if !same(r, s) {
                        let narrowed = within(s, r);
                        let mut text = format!("the result, {}", both(shown(r), shown(s)));
                        if let (false, Some(bound)) = (narrowed, left(s)) {
                            text.push_str("; the type checker leaves it to Clarinet");
                            if !bound.is_null() {
                                text.push_str(&format!(", within {}", shown(bound)));
                            }
                        }
                        out.push(change("result", class(Class::of(narrowed)), text));
                    }
                }
                "variables" if a["access"] != b["access"] => {
                    let what = |v: &Value| match v["access"] == "constant" {
                        true => "a constant".to_owned(),
                        false => "a variable".to_owned(),
                    };
                    out.push(change("access", Class::Breaking, both(what(a), what(&b))));
                }
                "variables" | "non_fungible_tokens" if !same(&a["type"], &b["type"]) => {
                    let c = Class::of(item == "constant");
                    out.push(change(
                        "type",
                        c,
                        both(shown(&a["type"]), shown(&b["type"])),
                    ));
                }
                "maps" if !(same(&a["key"], &b["key"]) && same(&a["value"], &b["value"])) => {
                    let map = |m: &Value| {
                        format!(
                            "`Map<{}, {}>`",
                            types::from_written(&m["key"]),
                            types::from_written(&m["value"])
                        )
                    };
                    out.push(change("type", Class::Breaking, both(map(a), map(&b))));
                }
                _ => {}
            }
        }
    }
    if let Some((before, after)) = options.traits {
        let has = |all: &[String], t: &str| all.iter().any(|u| same_trait(t, u));
        for t in before.iter().filter(|t| !has(after, t)) {
            out.push(Change {
                item: "trait",
                name: t.clone(),
                change: "removed",
                class: Class::Compatible,
                text: format!(
                    "the trait `{t}`, which the {now} does not declare: Clarity 7 admits a \
                     contract where a trait is expected by the signatures of its functions alone"
                ),
                old: Some(Value::from(t.as_str())),
                new: None,
            });
        }
        for t in after.iter().filter(|t| !has(before, t)) {
            out.push(Change {
                item: "trait",
                name: t.clone(),
                change: "added",
                class: Class::Compatible,
                text: format!("the trait `{t}`, which the {was} does not declare"),
                old: None,
                new: Some(Value::from(t.as_str())),
            });
        }
    }
    out
}
// The first type that the checker leaves to Clarinet in `ty`: its bound, `null` for none.
fn left(ty: &Value) -> Option<&Value> {
    if let Some(bound) = ty.get("unknown") {
        return Some(bound);
    }
    let (k, body) = kind(ty)?;
    match k {
        "list" => left(&body["type"]),
        "optional" => left(body),
        "response" => left(&body["ok"]).or_else(|| left(&body["error"])),
        "tuple" => as_list(body).iter().find_map(|f| left(&f["type"])),
        _ => None,
    }
}

// The traits that a Clarity source implements, `(impl-trait …)`, each by its id: a trait of the
// same deployer, `.traits.sip-010`, under `deployer` when it is known.
pub fn implemented(source: &str, deployer: Option<&str>) -> Vec<String> {
    let all = tokens(source);
    let mut out = vec![];
    for form in forms(&all) {
        if let [(_, Token::Delimiter('(')), (_, Token::Atom(head)), (_, Token::Atom(t)), (_, Token::Delimiter(')'))] =
            &all[form]
        {
            if head == "impl-trait" {
                let t = t.trim_start_matches('\'');
                out.push(match (t.starts_with('.'), deployer) {
                    (true, Some(deployer)) => format!("{deployer}{t}"),
                    _ => t.to_owned(),
                });
            }
        }
    }
    out
}
// Whether two ids name the same trait: the same, or one of the same deployer, `.traits.t`, whose
// deployer is not known, and the other ending with it.
fn same_trait(a: &str, b: &str) -> bool {
    a == b || (a.starts_with('.') && b.ends_with(a)) || (b.starts_with('.') && a.ends_with(b))
}

// The verdict of `lucidc abi diff`, and its exit status, as `verify`'s: 0 the same interface, 3
// compatible changes only, 2 a breaking one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AbiVerdict {
    Same,
    Compatible,
    Breaking,
}
impl AbiVerdict {
    pub fn of(changes: &[Change]) -> Self {
        if changes.iter().any(|c| c.class == Class::Breaking) {
            AbiVerdict::Breaking
        } else if changes.is_empty() {
            AbiVerdict::Same
        } else {
            AbiVerdict::Compatible
        }
    }
    pub fn status(self) -> u8 {
        match self {
            AbiVerdict::Same => 0,
            AbiVerdict::Compatible => 3,
            AbiVerdict::Breaking => 2,
        }
    }
    fn name(self) -> &'static str {
        match self {
            AbiVerdict::Same => "same",
            AbiVerdict::Compatible => "compatible",
            AbiVerdict::Breaking => "breaking",
        }
    }
}
// A side of `lucidc abi diff`: what was given, its kind (`deployed`, `interface`, `lucid`), and
// the contract: the id deployed, or the contract of a Lucid source.
#[derive(Debug, Serialize)]
pub struct Side {
    pub input: String,
    pub kind: &'static str,
    pub contract: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Traits {
    pub compared: bool,
}
// The report of `lucidc abi diff`, as one JSON object under `--message-format json`.
#[derive(Debug, Serialize)]
pub struct AbiReport {
    schema: u32,
    #[serde(rename = "type")]
    kind: &'static str,
    compiler: &'static str,
    pub old: Side,
    pub new: Side,
    pub verdict: AbiVerdict,
    pub changes: Vec<Change>,
    pub traits: Traits,
}
impl AbiReport {
    // `old` and `new` compared, each with its interface, and its traits when it says them.
    pub fn new(
        old: (Side, &Value, Option<Vec<String>>),
        new: (Side, &Value, Option<Vec<String>>),
    ) -> Self {
        let traits = match (&old.2, &new.2) {
            (Some(a), Some(b)) => Some((a.as_slice(), b.as_slice())),
            _ => None,
        };
        let options = Options {
            private_functions: false,
            renamed: None,
            traits,
            sides: ("old", "new"),
        };
        let changes = changes(old.1, new.1, &options);
        AbiReport {
            schema: crate::diagnostics::SCHEMA,
            kind: "abi-diff",
            compiler: VERSION,
            verdict: AbiVerdict::of(&changes),
            traits: Traits {
                compared: traits.is_some(),
            },
            changes,
            old: old.0,
            new: new.0,
        }
    }
    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("a report is serialisable")
    }
    // The verdict, then a line per change, with its class.
    pub fn text(&self) -> String {
        let (old, new) = (&self.old.input, &self.new.input);
        let mut lines = vec![format!("{old} → {new}: {}", self.verdict.name())];
        for c in &self.changes {
            lines.push(format!("{}: {}", c.class.name(), c.text));
        }
        if !self.traits.compared {
            lines.push(
                "the traits implemented are not compared: an interface file does not say them"
                    .into(),
            );
        }
        lines.join("\n")
    }
}

// The verdict, and the exit status of `lucidc verify`: 0 is the only success; a script tells the
// weaker verdict apart by its status. `converted`: a conversion of the deployed contract by
// `lucidc import`, with its interface, whose bytes are not compared.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Identical,
    Equivalent,
    Different,
    Converted,
}
impl Verdict {
    pub fn status(self) -> u8 {
        match self {
            Verdict::Identical => 0,
            Verdict::Equivalent => 3,
            Verdict::Different => 2,
            Verdict::Converted => 4,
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
    // A conversion of the deployed contract, whose first line names it: its interface compared
    // with the deployed one, each change with its class; `null` when the bytes are compared.
    pub converted: bool,
    pub interface_changes: Option<Vec<Change>>,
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
            converted: false,
            interface_changes: None,
            same_tokens,
            version: written,
            interface,
        }
    }

    // The contract `contract` of the project, a conversion of the contract `deployed` as `id`
    // (its first line, `// Imported from ID.`): the changes of its interface from the deployed
    // one (import::project, `interface_changes`); its Clarity `compiled`, whose bytes are not
    // compared, written by lucidc and never the original's.
    pub fn converted(
        id: &str,
        contract: &str,
        deployed: &Fetched,
        compiled: &str,
        changes: Vec<Change>,
        mode: docs::Mode,
    ) -> Self {
        let field = |key: &str| {
            deployed.interface[key]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        Report {
            schema: crate::diagnostics::SCHEMA,
            kind: "verify",
            id: id.to_owned(),
            contract: contract.to_owned(),
            verdict: match changes.is_empty() {
                true => Verdict::Converted,
                false => Verdict::Different,
            },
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
                clarity_version: field("clarity_version"),
                epoch: field("epoch"),
                publish_height: deployed.publish_height,
            },
            first_difference: None,
            interface_differs: !changes.is_empty(),
            converted: true,
            interface_changes: Some(changes),
            same_tokens: false,
            version: String::new(),
            interface: None,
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
        if let Some(changes) = &self.interface_changes {
            let contract = format!("`{}` of {manifest}, imported from it,", self.contract);
            let not_compared =
                "a conversion is Clarity written by lucidc, not the bytes deployed, \
                                which are not compared";
            if changes.is_empty() {
                lines.push(format!(
                    "{id}: converted: {contract} has its interface, each constant under the name \
                     that the import gave it; {not_compared}: compare their behaviour by running \
                     the same calls on both"
                ));
            } else {
                lines.push(format!(
                    "{id}: different: {contract} does not have its interface; {not_compared}"
                ));
                for c in changes {
                    lines.push(format!("{}: {}", c.class.name(), c.text));
                }
            }
            return lines.join("\n");
        }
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
            // Said above, with the changes of the interface.
            Verdict::Converted => {}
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
            Some("the variable `total`")
        );
        // A bound too narrow for the real type.
        let mut narrow = bounded.clone();
        narrow["outputs"]["type"]["response"]["ok"] =
            json!({"unknown": {"string-ascii": {"length": 3}}});
        assert_eq!(
            interface_difference(&with(narrow), &real).as_deref(),
            Some("the function `get-name`")
        );
        // Every difference, list by list: the items that one lacks, then those that differ, each
        // with the item on each side.
        let mut several = interface(
            json!([add]),
            json!([{"name": "m", "key": "uint128", "value": "bool"}]),
        );
        several["variables"] = json!([{"name": "total", "type": "uint128", "access": "constant"}]);
        let all: Vec<(&str, &str, bool, bool)> = changes(&real, &several, &options(None))
            .iter()
            .map(|c| (c.item, c.change, c.old.is_some(), c.new.is_some()))
            .collect();
        assert_eq!(
            all,
            [
                ("function", "removed", true, false),
                ("variable", "access", true, true),
                ("map", "type", true, true),
            ]
        );
    }

    fn options(traits: Option<(&'static [String], &'static [String])>) -> Options<'static> {
        Options {
            private_functions: false,
            renamed: None,
            traits,
            sides: ("old", "new"),
        }
    }
    fn function(name: &str, access: &str, args: Value, result: Value) -> Value {
        json!({"name": name, "access": access, "args": args, "outputs": {"type": result}})
    }
    fn faces(functions: Value, variables: Value, maps: Value) -> Value {
        json!({"functions": functions, "variables": variables, "maps": maps,
            "fungible_tokens": [{"name": "gold"}], "non_fungible_tokens": [{"name": "ape", "type": "uint128"}]})
    }
    // The changes from `old` to `new`, by abi diff's rules: each as (kind, name, change, class),
    // and their texts.
    fn classed(old: &Value, new: &Value, o: &Options) -> Vec<(String, String)> {
        changes(old, new, o)
            .into_iter()
            .map(|c| {
                let row = format!("{} {} {} {}", c.item, c.name, c.change, c.class.name());
                (row, c.text)
            })
            .collect()
    }
    fn buff(n: u64) -> Value {
        json!({"buffer": {"length": n}})
    }
    fn response(ok: Value, error: Value) -> Value {
        json!({"response": {"ok": ok, "error": error}})
    }

    // Each rule of compatibility for functions: removed and added; the access either way; the
    // number of parameters; a parameter renamed, widened (a buffer, a string, a list) or
    // narrowed; a result narrowed or widened, a response with a side `none`, a tuple with other
    // fields; a result that the type checker leaves to Clarinet, within the old or beyond it.
    #[test]
    fn the_rules_for_functions() {
        let p = |name: &str, ty: Value| json!({"name": name, "type": ty});
        let ascii = |n: u64| json!({"string-ascii": {"length": n}});
        let list = |n: u64| json!({"list": {"type": "uint128", "length": n}});
        let ok = |ty: Value| response(ty, json!("uint128"));
        let old = faces(
            json!([
                function("gone", "public", json!([]), ok(json!("bool"))),
                function(
                    "pay",
                    "public",
                    json!([p("amount", json!("uint128"))]),
                    ok(json!("bool"))
                ),
                function("look", "read_only", json!([]), ok(json!("bool"))),
                function(
                    "hash",
                    "public",
                    json!([p("data", buff(32)), p("memo", ascii(10)), p("ids", list(5))]),
                    ok(buff(64))
                ),
                function(
                    "narrow",
                    "public",
                    json!([p("data", buff(32))]),
                    ok(buff(32))
                ),
                function(
                    "info",
                    "read_only",
                    json!([]),
                    response(json!("bool"), json!("none"))
                ),
                function(
                    "pair",
                    "read_only",
                    json!([]),
                    ok(json!({"tuple": [{"name": "a", "type": "bool"}]}))
                ),
                function(
                    "left",
                    "read_only",
                    json!([]),
                    ok(json!({"string-ascii": {"length": 32}}))
                ),
                function(
                    "bound",
                    "read_only",
                    json!([]),
                    ok(json!({"string-ascii": {"length": 5}}))
                ),
                function("open", "read_only", json!([]), ok(json!("uint128"))),
                function(
                    "beyond",
                    "read_only",
                    json!([]),
                    ok(json!({"string-ascii": {"length": 5}}))
                ),
                function("helper", "private", json!([]), json!("bool")),
            ]),
            json!([]),
            json!([]),
        );
        let new = faces(
            json!([
                function(
                    "pay",
                    "read_only",
                    json!([p("amount", json!("uint128"))]),
                    ok(json!("bool"))
                ),
                function("look", "public", json!([]), ok(json!("bool"))),
                function(
                    "hash",
                    "public",
                    json!([
                        p("bytes", buff(64)),
                        p("memo", ascii(20)),
                        p("ids", list(10))
                    ]),
                    ok(buff(32))
                ),
                function(
                    "narrow",
                    "public",
                    json!([p("data", buff(16)), p("more", json!("bool"))]),
                    ok(buff(64))
                ),
                function(
                    "info",
                    "read_only",
                    json!([]),
                    response(json!("bool"), json!("uint128"))
                ),
                function(
                    "pair",
                    "read_only",
                    json!([]),
                    ok(json!({"tuple": [{"name": "b", "type": "bool"}]}))
                ),
                function(
                    "left",
                    "read_only",
                    json!([]),
                    ok(json!({"unknown": {"string-ascii": {"length": 10}}}))
                ),
                function(
                    "bound",
                    "read_only",
                    json!([]),
                    ok(json!({"unknown": {"string-ascii": {"length": 40}}}))
                ),
                function("open", "read_only", json!([]), ok(json!({"unknown": null}))),
                function(
                    "beyond",
                    "read_only",
                    json!([]),
                    ok(json!({"unknown": buff(9)}))
                ),
                function("burn", "public", json!([]), ok(json!("bool"))),
                function(
                    "helper",
                    "private",
                    json!([p("x", json!("int128"))]),
                    json!("int128")
                ),
            ]),
            json!([]),
            json!([]),
        );
        let found = classed(&old, &new, &options(None));
        let rows: Vec<&str> = found.iter().map(|(row, _)| row.as_str()).collect();
        assert_eq!(
            rows,
            [
                "function burn added compatible",
                "function gone removed breaking",
                "function beyond result breaking",
                "function hash parameter compatible",
                "function hash parameter compatible",
                "function hash parameter compatible",
                "function hash result compatible",
                "function info result breaking",
                "function left result compatible",
                "function look access breaking",
                "function narrow parameters breaking",
                "function narrow result breaking",
                "function pair result breaking",
                "function pay access breaking",
            ]
        );
        let text = |row: &str| &found.iter().find(|(r, _)| r == row).unwrap().1;
        assert_eq!(
            text("function burn added compatible"),
            "the function `burn`, which the old has not"
        );
        assert_eq!(
            text("function gone removed breaking"),
            "the function `gone`, which the new has not"
        );
        assert_eq!(
            text("function pay access breaking"),
            "the function `pay`: public in the old, read-only in the new"
        );
        assert_eq!(found[3].1, "the function `hash`: the parameter 1, `data: Buff<32>` in the old, `bytes: Buff<64>` in the new");
        assert_eq!(
            text("function narrow parameters breaking"),
            "the function `narrow`: `(data: Buff<32>)` in the old, `(data: Buff<16>, more: bool)` in the new"
        );
        assert_eq!(text("function hash result compatible"), "the function `hash`: the result, `Result<Buff<64>, uint>` in the old, `Result<Buff<32>, uint>` in the new");
        assert_eq!(
            text("function beyond result breaking"),
            "the function `beyond`: the result, `Result<Ascii<5>, uint>` in the old, `Result<Buff<9>, uint>` in the new; the type checker leaves it to Clarinet, within `Buff<9>`"
        );
        // A parameter narrowed, one at a time; a response whose error side was `none`, narrowed.
        let mut narrowed = new.clone();
        narrowed["functions"][3]["args"] = json!([p("data", buff(16))]);
        narrowed["functions"][4]["outputs"]["type"] = response(json!("bool"), json!("none"));
        let mut widened = old.clone();
        widened["functions"][5]["outputs"]["type"] = response(json!("bool"), json!("uint128"));
        let rows: Vec<String> = classed(&widened, &narrowed, &options(None))
            .into_iter()
            .map(|(row, _)| row)
            .filter(|row| row.contains("narrow ") || row.contains("info "))
            .collect();
        assert_eq!(
            rows,
            [
                "function info result compatible",
                "function narrow parameter breaking",
                "function narrow result breaking"
            ]
        );
        // The private functions, compared for a conversion: no caller calls them.
        let whole = Options {
            private_functions: true,
            ..options(None)
        };
        let private: Vec<(String, String)> = classed(&old, &new, &whole)
            .into_iter()
            .filter(|(row, _)| row.contains("helper"))
            .collect();
        assert_eq!(
            private
                .iter()
                .map(|(row, _)| row.as_str())
                .collect::<Vec<_>>(),
            [
                "function helper parameters compatible",
                "function helper result compatible"
            ]
        );
        let mut public = old.clone();
        public["functions"][11]["access"] = json!("public");
        let access: Vec<String> = classed(&old, &public, &whole)
            .into_iter()
            .map(|(row, _)| row)
            .collect();
        assert_eq!(access, ["function helper access compatible"]);
        let access: Vec<String> = classed(&public, &old, &whole)
            .into_iter()
            .map(|(row, _)| row)
            .collect();
        assert_eq!(access, ["function helper access breaking"]);
    }

    // Maps, variables, constants and tokens: removed, added, of another type; a variable become
    // a constant; a constant renamed to the spelling of Lucid, with the advice of `@name`, or
    // compared under the name that a conversion gave it.
    #[test]
    fn the_rules_for_storage_constants_and_tokens() {
        let var = |name: &str, ty: &str, access: &str| json!({"name": name, "type": ty, "access": access});
        let map = |name: &str, key: Value, value: Value| json!({"name": name, "key": key, "value": value});
        let old = faces(
            json!([]),
            json!([
                var("total", "uint128", "variable"),
                var("owner", "principal", "variable"),
                var("gone", "bool", "variable"),
                var("err-x", "uint128", "constant"),
                var("LIMIT", "uint128", "constant"),
                var("CAP", "uint128", "constant")
            ]),
            json!([
                map("balances", json!("principal"), json!("uint128")),
                map("keys", json!("uint128"), json!("bool")),
                map("old", json!("uint128"), json!("bool"))
            ]),
        );
        let mut new = faces(
            json!([]),
            json!([
                var("total", "int128", "variable"),
                var("owner", "principal", "constant"),
                var("fresh", "bool", "variable"),
                var("ERR_X", "uint128", "constant"),
                var("LIMIT", "int128", "constant")
            ]),
            json!([
                map(
                    "balances",
                    json!("principal"),
                    json!({"tuple": [{"name": "amount", "type": "uint128"}]})
                ),
                map("keys", json!("int128"), json!("bool")),
                map("added", json!("uint128"), json!("bool"))
            ]),
        );
        new["fungible_tokens"] = json!([{"name": "silver"}]);
        new["non_fungible_tokens"] = json!([{"name": "ape", "type": "int128"}]);
        let found = classed(&old, &new, &options(None));
        let rows: Vec<&str> = found.iter().map(|(row, _)| row.as_str()).collect();
        assert_eq!(
            rows,
            [
                "constant CAP removed compatible",
                "constant err-x renamed compatible",
                "variable fresh added compatible",
                "variable gone removed breaking",
                "constant LIMIT type compatible",
                "variable owner access breaking",
                "variable total type breaking",
                "map added added compatible",
                "map old removed breaking",
                "map balances type breaking",
                "map keys type breaking",
                "token gold removed breaking",
                "token silver added compatible",
                "token ape type breaking",
            ]
        );
        let text = |row: &str| &found.iter().find(|(r, _)| r == row).unwrap().1;
        assert_eq!(
            text("constant err-x renamed compatible"),
            "the constant `err-x`, `ERR_X` in the new: write `@name(\"err-x\")` before it to keep the old name"
        );
        assert_eq!(
            text("variable owner access breaking"),
            "the variable `owner`: a variable in the old, a constant in the new"
        );
        assert_eq!(
            text("map balances type breaking"),
            "the map `balances`: `Map<principal, uint>` in the old, `Map<principal, { amount: uint }>` in the new"
        );
        assert_eq!(
            text("token ape type breaking"),
            "the token `ape`: `uint` in the old, `int` in the new"
        );
        // A conversion: the constant under the name that the import gave it is the same.
        let renamed = [("err-x".to_owned(), "ERR_X".to_owned())];
        let conversion = Options {
            renamed: Some(&renamed),
            ..options(None)
        };
        assert!(!classed(&old, &new, &conversion)
            .iter()
            .any(|(row, _)| row.contains("err-x") || row.contains("ERR_X")));
    }

    // The traits that each side implements, when both are known: one removed or added is
    // compatible, the functions classing what a caller sees; a trait of the same deployer matches
    // its id.
    #[test]
    fn the_rules_for_traits() {
        let source =
            "(impl-trait 'SP000000000000000000002Q6VF78.sip-010.ft)\n(impl-trait .traits.owned)\n\
                      (define-public (f) (ok true))\n;; (impl-trait .no.comment)\n";
        let address = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM";
        assert_eq!(
            implemented(source, Some(address)),
            [
                "SP000000000000000000002Q6VF78.sip-010.ft".to_owned(),
                format!("{address}.traits.owned")
            ]
        );
        assert_eq!(
            implemented(source, None),
            ["SP000000000000000000002Q6VF78.sip-010.ft", ".traits.owned"]
        );
        let empty = faces(json!([]), json!([]), json!([]));
        let old: &'static [String] = Vec::leak(implemented(source, Some(address)));
        let new: &'static [String] =
            Vec::leak(vec![".traits.owned".into(), ".traits.burnable".into()]);
        let rows: Vec<String> = classed(&empty, &empty, &options(Some((old, new))))
            .into_iter()
            .map(|(row, _)| row)
            .collect();
        assert_eq!(
            rows,
            [
                "trait SP000000000000000000002Q6VF78.sip-010.ft removed compatible",
                "trait .traits.burnable added compatible"
            ]
        );
        assert!(classed(&empty, &empty, &options(None)).is_empty());
    }

    // A conversion of the deployed contract: its interface compared, not its bytes; `converted`
    // (4) with no change, `different` (2) with each change classed; its text and its JSON.
    #[test]
    fn a_conversion_is_verified_by_its_interface() {
        let id = "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.token";
        let deployed = fetched("(define-constant err-x (err u1))\n", "Clarity2");
        let compiled = "(define-constant ERR_X (err u1))\n";
        let converted =
            Report::converted(id, "token", &deployed, compiled, vec![], docs::Mode::None);
        assert_eq!(
            (converted.verdict, converted.verdict.status()),
            (Verdict::Converted, 4)
        );
        assert_eq!(
            converted.text("lucid.json", false),
            format!(
                "{id}: converted: `token` of lucid.json, imported from it, has its interface, each \
                 constant under the name that the import gave it; a conversion is Clarity written by \
                 lucidc, not the bytes deployed, which are not compared: compare their behaviour by \
                 running the same calls on both"
            )
        );
        let json: Value = serde_json::from_str(&converted.json()).unwrap();
        assert_eq!(
            [
                &json["verdict"],
                &json["first_difference"],
                &json["interface_differs"],
                &json["converted"],
                &json["interface_changes"],
                &json["bytes"]
            ],
            [
                &json!("converted"),
                &Value::Null,
                &json!(false),
                &json!(true),
                &json!([]),
                &json!({"deployed": 33, "compiled": 33})
            ]
        );
        let pay = |ty: &str| {
            function(
                "pay",
                "public",
                json!([{"name": "amount", "type": ty}]),
                response(json!("bool"), json!("uint128")),
            )
        };
        let old = faces(json!([pay("uint128")]), json!([]), json!([]));
        let new = faces(
            json!([
                pay("int128"),
                function(
                    "burn",
                    "public",
                    json!([]),
                    response(json!("bool"), json!("uint128"))
                )
            ]),
            json!([]),
            json!([]),
        );
        let options = Options {
            private_functions: true,
            renamed: Some(&[]),
            traits: None,
            sides: ("deployed contract", "Lucid"),
        };
        let found = changes(&old, &new, &options);
        let different =
            Report::converted(id, "token", &deployed, compiled, found, docs::Mode::None);
        assert_eq!(
            (different.verdict, different.verdict.status()),
            (Verdict::Different, 2)
        );
        assert_eq!(
            different.text("lucid.json", false),
            format!(
                "{id}: different: `token` of lucid.json, imported from it, does not have its \
                 interface; a conversion is Clarity written by lucidc, not the bytes deployed, which \
                 are not compared\ncompatible: the function `burn`, which the deployed contract has \
                 not\nbreaking: the function `pay`: the parameter 1, `amount: uint` in the deployed \
                 contract, `amount: int` in the Lucid"
            )
        );
        let json: Value = serde_json::from_str(&different.json()).unwrap();
        let classes: Vec<(&Value, &Value)> = (json["interface_changes"].as_array().unwrap().iter())
            .map(|c| (&c["name"], &c["class"]))
            .collect();
        assert_eq!(
            classes,
            [
                (&json!("burn"), &json!("compatible")),
                (&json!("pay"), &json!("breaking"))
            ]
        );
        assert_eq!(
            [&json["verdict"], &json["interface_differs"]],
            [&json!("different"), &json!(true)]
        );
    }

    // The report of `lucidc abi diff`: the verdict, its status, the JSON and the text.
    #[test]
    fn an_abi_report_gives_the_verdict() {
        let side = |input: &str, kind| Side {
            input: input.into(),
            kind,
            contract: None,
        };
        let old = faces(
            json!([function(
                "pay",
                "public",
                json!([]),
                response(json!("bool"), json!("uint128"))
            )]),
            json!([]),
            json!([]),
        );
        let same = AbiReport::new(
            (side("old.json", "interface"), &old, None),
            (side("new.json", "interface"), &old, None),
        );
        assert_eq!((same.verdict, same.verdict.status()), (AbiVerdict::Same, 0));
        assert_eq!(same.text(), "old.json → new.json: same\nthe traits implemented are not compared: an interface file does not say them");
        let mut added = old.clone();
        let burn = function(
            "burn",
            "public",
            json!([]),
            response(json!("bool"), json!("uint128")),
        );
        added["functions"].as_array_mut().unwrap().push(burn);
        let traits = Some(vec![]);
        let compatible = AbiReport::new(
            (
                side(
                    "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.token",
                    "deployed",
                ),
                &old,
                traits.clone(),
            ),
            (side("src/Token.luc", "lucid"), &added, traits.clone()),
        );
        assert_eq!(
            (compatible.verdict, compatible.verdict.status()),
            (AbiVerdict::Compatible, 3)
        );
        assert_eq!(
            compatible.text(),
            "ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM.token → src/Token.luc: compatible\ncompatible: the function `burn`, which the old has not"
        );
        let breaking = AbiReport::new(
            (side("a.json", "interface"), &added, None),
            (side("b.json", "interface"), &old, None),
        );
        assert_eq!(
            (breaking.verdict, breaking.verdict.status()),
            (AbiVerdict::Breaking, 2)
        );
        let json: Value = serde_json::from_str(&breaking.json()).unwrap();
        assert_eq!(
            json,
            json!({"schema": 1, "type": "abi-diff", "compiler": VERSION,
                "old": {"input": "a.json", "kind": "interface", "contract": null},
                "new": {"input": "b.json", "kind": "interface", "contract": null},
                "verdict": "breaking",
                "changes": [{"item": "function", "name": "burn", "change": "removed", "class": "breaking",
                    "text": "the function `burn`, which the new has not", "old": added["functions"][1], "new": null}],
                "traits": {"compared": false}})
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
                 \"interface_differs\":false,\"converted\":false,\"interface_changes\":null}}"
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
