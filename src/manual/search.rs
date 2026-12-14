// The search of the documentation: BM25 over the sections, with fields (the heading path, the
// code spans whole, the code, the prose), the heading of the section itself counted apart, terms
// that know identifiers, options and operators, the Clarity and Solidity names of a query given
// in Lucid, and the words a programmer asks with given in those of the documentation. No index is
// stored: the sections are read once per scope, in a few milliseconds.
use super::{fence_marker, inline_parts, Corpus, Scope};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

// The fields of a section and their weights in BM25: the headings above it (its page, its `##`),
// a code span whole, the code, the prose, the text of a link to another page. Its own heading
// and its title whole are counted apart, unsaturated: a section whose heading names the concept
// stands above one that names it often in its text.
const PATH: usize = 0;
const SPAN: usize = 1;
const CODE: usize = 2;
const PROSE: usize = 3;
const LINK: usize = 4;
const OWN: usize = 5;
const TITLE: usize = 6;
const FIELDS: usize = 7;
const WEIGHTS: [f64; FIELDS] = [2.0, 2.0, 1.5, 1.0, 0.3, 0.0, 0.0];
// BM25: the saturation of a term, and how much the length of a field counts.
const K1: f64 = 1.2;
const B: [f64; FIELDS] = [0.3, 0.3, 0.3, 0.5, 0.5, 0.5, 0.0];
// A term of the section's own heading, and the title whole, in units of the term's idf.
const OWN_WEIGHT: f64 = 1.5;
const TITLE_WEIGHT: f64 = 3.0;
// The share of the words of a query that a section matches, to this power, scales its score.
const COORDINATION: f64 = 1.0;
// A part of an identifier (`get` of `map_get`) counts for less than the whole.
const PART: f64 = 0.5;
// A name of Clarity or Solidity in a query adds the terms of its Lucid form, at this weight.
const SYNONYM: f64 = 0.6;
// A word of one or two letters, or a common word that is also a word of Lucid (`as`, `of`).
const DAMPED: f64 = 0.35;
// A word of programming that the documentation says otherwise adds its words at this weight.
const VOCABULARY_WEIGHT: f64 = 0.5;
// A term that no section holds is matched to those at one edit (two from 9 letters), at this
// weight, when it has at least this many letters.
const FUZZY: f64 = 0.5;
const FUZZY_FROM: usize = 5;
// The sections shown in full at the head of the results, and at most how much of each.
pub const FULL: usize = 3;
pub const FULL_LIMIT: usize = 3_200;
pub const LIMIT: usize = 6;
pub const MAX_LIMIT: usize = 15;

// Common words that a query holds and that say nothing of a section.
const STOP: &[&str] = &[
    "a",
    "about",
    "after",
    "all",
    "also",
    "am",
    "an",
    "any",
    "are",
    "at",
    "be",
    "been",
    "before",
    "being",
    "but",
    "by",
    "can",
    "could",
    "did",
    "do",
    "does",
    "doing",
    "done",
    "each",
    "equivalent",
    "for",
    "get",
    "gets",
    "give",
    "gives",
    "has",
    "have",
    "how",
    "i",
    "into",
    "is",
    "it",
    "its",
    "lucid",
    "me",
    "my",
    "need",
    "no",
    "not",
    "on",
    "one",
    "or",
    "our",
    "should",
    "so",
    "than",
    "that",
    "the",
    "their",
    "them",
    "then",
    "there",
    "these",
    "they",
    "this",
    "those",
    "to",
    "use",
    "used",
    "using",
    "want",
    "was",
    "way",
    "we",
    "what",
    "when",
    "where",
    "which",
    "who",
    "why",
    "will",
    "would",
    "write",
    "written",
    "you",
    "your",
];
// Common words that are also words of Lucid: kept, at a lower weight.
const KEYWORDS: &[&str] = &[
    "and", "as", "else", "false", "from", "if", "in", "let", "none", "of", "or", "some", "true",
    "type", "with",
];
// Operators, the longest first: in code only, never in prose.
const OPERATORS: &[&str] = &[
    "...", "??", "=>", "->", "..", "<<", ">>", "**", "&&", "||", "==", "!=", "<=", ">=", "+=",
    "-=", "*=", "/=", "%=", "::", "?", "!", "+", "-", "*", "/", "%", "^", "&", "|", "~", "<", ">",
    "=",
];
// Not terms: they say nothing of what a section is about.
const NOT_TERMS: &[&str] = &["=", "::", "<", ">", "->"];

// Terms and their counts, by field.
type Counts = BTreeMap<String, [f64; FIELDS]>;

// What the code of a section is written in: a fence's language, or a code span.
#[derive(Clone, Copy, PartialEq)]
enum Lang {
    Lucid,
    Clarity,
    Other,
    Span,
}

// A light stemmer, for words of letters only: plurals, `-ing`, `-ed`, `-er`, `-age`, a final
// `e`; so that `maps`, `storing`, `stored` and `storage` meet `map` and `store`, `making` meets
// `make`, `formatter` meets `format`.
pub fn stem(word: &str) -> String {
    if !word.bytes().all(|b| b.is_ascii_lowercase()) || word.len() <= 3 {
        return word.to_owned();
    }
    let mut w = word.to_owned();
    if w.ends_with("ies") && w.len() > 4 {
        w.truncate(w.len() - 3);
        w.push('y');
    } else if w.ends_with("es")
        && ["ses", "xes", "zes", "ches", "shes"]
            .iter()
            .any(|s| w.ends_with(s))
    {
        w.truncate(w.len() - 2);
    } else if w.ends_with('s') && !["ss", "us", "is"].iter().any(|s| w.ends_with(s)) {
        w.pop();
    }
    // Then the ending of the singular: `warnings`, `warning` and `warn` meet.
    if w.ends_with("ing") && w.len() > 5 {
        w.truncate(w.len() - 3);
        undouble(&mut w);
    } else if (w.ends_with("ed") && w.len() > 4) || (w.ends_with("er") && w.len() > 5) {
        w.truncate(w.len() - 2);
        undouble(&mut w);
    }
    if w.ends_with("age") && w.len() > 6 {
        w.truncate(w.len() - 3);
    }
    if w.ends_with('e') && w.len() > 3 {
        w.pop();
    }
    w
}
fn undouble(w: &mut String) {
    let b = w.as_bytes();
    if b.len() > 2 && b[b.len() - 1] == b[b.len() - 2] && !b"lsz".contains(&b[b.len() - 1]) {
        w.pop();
    }
}

// The terms of a word of prose: the word stemmed, or an identifier written in prose.
fn prose_terms(text: &str, mut add: impl FnMut(String, f64)) {
    for word in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if word.is_empty() || word.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if word.contains('_') {
            identifier_terms(word, Lang::Other, &mut add);
            continue;
        }
        let lower = word.to_lowercase();
        if STOP.contains(&lower.as_str()) {
            continue;
        }
        add(stem(&lower), 1.0);
    }
}

// The terms of an identifier: itself, without its `?` or `!`, then its parts. Kebab-case and
// snake_case are one (`map-get?` and `map_get`); an option is its name (`--deny-warnings` and
// `deny-warnings`); `@allow` is `allow`.
fn identifier_terms(raw: &str, lang: Lang, add: &mut dyn FnMut(String, f64)) {
    // An option is also a term of its own, `--contract`, beside its name.
    if raw.starts_with("--") && raw.len() > 3 {
        add(raw.to_lowercase(), 1.0);
    }
    let raw = raw.trim_start_matches(['-', '@']);
    if raw.is_empty() {
        return;
    }
    let mut parts: Vec<String> = vec![];
    // camelCase and PascalCase, in parts.
    for piece in raw.split(['_', '-', '.', '?', '!']) {
        let mut word = String::new();
        let mut prev_lower = false;
        for c in piece.chars() {
            if c.is_uppercase() && prev_lower && !word.is_empty() {
                parts.push(std::mem::take(&mut word).to_lowercase());
            }
            prev_lower = c.is_lowercase() || c.is_ascii_digit();
            word.push(c);
        }
        if !word.is_empty() {
            parts.push(word.to_lowercase());
        }
    }
    let whole = raw.to_lowercase().replace('-', "_");
    let bare = whole.trim_end_matches(['?', '!']).to_owned();
    if whole != bare {
        add(whole.clone(), 1.0);
        // `x?` and `x!` in Lucid: the operators.
        if lang == Lang::Lucid || (lang == Lang::Span && bare.len() <= 2) {
            add(whole[bare.len()..].to_owned(), 1.0);
        }
    }
    if bare.bytes().all(|b| b.is_ascii_lowercase()) {
        add(stem(&bare), 1.0);
        return;
    }
    add(bare.clone(), 1.0);
    // A dotted name, `stx.transfer`: each segment, whole.
    if bare.contains('.') {
        for segment in bare.split('.').filter(|s| !s.is_empty()) {
            if segment != bare {
                identifier_terms(segment, lang, &mut |t, w| add(t, w * PART));
            }
        }
        return;
    }
    if parts.len() > 1 {
        for part in parts {
            if part.len() > 1 && !part.bytes().all(|b| b.is_ascii_digit()) {
                add(stem(&part), PART);
            }
        }
    }
}

// The terms of code: identifiers, options and operators.
fn code_terms(code: &str, lang: Lang, mut add: impl FnMut(String, f64)) {
    let chars: Vec<char> = code.chars().collect();
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts_option = (c == '-' || c == '@')
            && (i == 0 || !ident(chars[i - 1]))
            && chars[i..]
                .iter()
                .find(|x| **x != '-' && **x != '@')
                .is_some_and(|x| x.is_alphabetic())
            && chars[i..].iter().take_while(|x| **x == '-').count() <= 2
            && lang != Lang::Lucid;
        if ident(c)
            || starts_option
            || (c == '@' && chars.get(i + 1).is_some_and(|x| x.is_alphabetic()))
        {
            let start = i;
            i += 1;
            while i < chars.len() {
                let x = chars[i];
                let joins = (x == '-' || x == '.')
                    && chars.get(i + 1).is_some_and(|n| n.is_alphabetic())
                    && ident(chars[i - 1])
                    && !(x == '-' && lang == Lang::Lucid);
                if ident(x) || joins || (x == '-' && i > start && chars[i - 1] == '-') {
                    i += 1;
                } else {
                    break;
                }
            }
            // A sigil of Clarity, or Lucid's `?` and `!` after a name, but not `!=` and `?.`.
            if i < chars.len()
                && (chars[i] == '?' || chars[i] == '!')
                && chars.get(i + 1).is_none_or(|n| !matches!(n, '=' | '?'))
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if word.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            identifier_terms(&word, lang, &mut add);
            continue;
        }
        if let Some(op) = OPERATORS.iter().find(|op| {
            op.chars()
                .enumerate()
                .all(|(k, o)| chars.get(i + k) == Some(&o))
        }) {
            if !NOT_TERMS.contains(op) {
                add((*op).to_owned(), 1.0);
            }
            i += op.chars().count();
            continue;
        }
        i += 1;
    }
}

// The whole of a code span as one term, `` `ok` ``: a query that is that span meets it.
fn span_term(code: &str) -> Option<String> {
    let inner = code.trim_matches('`').trim();
    let inner = inner.trim_start_matches('@');
    let words = inner.split_whitespace().collect::<Vec<_>>().join(" ");
    (!words.is_empty() && words.len() <= 40)
        .then(|| format!("`{}`", words.to_lowercase().replace('-', "_")))
}

// The title of a section as one term: a query that is the title meets it.
fn title_term(title: &str) -> Option<String> {
    let words = title
        .trim()
        .trim_matches('`')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!words.is_empty()).then(|| format!("title:{}", words.to_lowercase().replace('-', "_")))
}

// The terms of a line of Markdown outside fences, into the fields of its code, its prose and
// the text of its links to other pages.
fn line_terms(line: &str, counts: &mut Counts, prose: usize) {
    let mut add = |field: usize, term: String, weight: f64| {
        counts.entry(term).or_insert([0.0; FIELDS])[field] += weight;
    };
    // The text of a link to another page or section counts in its own field.
    let mut text = String::with_capacity(line.len());
    let mut linked = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        text.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after
            .find("](")
            .filter(|close| !after[..*close].contains('['))
        {
            Some(close) => {
                let href_end = after[close + 2..]
                    .find(')')
                    .map_or(after.len(), |e| close + 2 + e + 1);
                let href = &after[close + 2..href_end.saturating_sub(1).max(close + 2)];
                if href.contains("://") {
                    text.push_str(&after[..close]);
                } else {
                    linked.push_str(&after[..close]);
                    linked.push(' ');
                }
                rest = &after[href_end.min(after.len())..];
            }
            None => {
                text.push('[');
                rest = after;
            }
        }
    }
    text.push_str(rest);
    for (field, part_of) in [(prose, &text), (LINK, &linked)] {
        for (code, part) in inline_parts(part_of) {
            if code {
                let code_field = if field == LINK { LINK } else { CODE };
                if field != LINK {
                    if let Some(t) = span_term(part) {
                        add(SPAN, t, 1.0);
                    }
                }
                code_terms(part.trim_matches('`'), Lang::Span, |t, w| {
                    add(code_field, t, w)
                });
            } else {
                // HTML of a table cell, `<br>` and the like, is not prose.
                let plain: String = strip_tags(part);
                prose_terms(&plain, |t, w| add(field, t, w));
            }
        }
    }
}
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut tag = false;
    for c in text.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out
}

// The terms of a section: its heading path, its lines, its fences.
fn section_terms(corpus: &Corpus, s: usize) -> Counts {
    let mut counts = Counts::new();
    if let Some(t) = title_term(&corpus.sections[s].title) {
        counts.entry(t).or_insert([0.0; FIELDS])[TITLE] += 1.0;
    }
    // The headings above the section, then its own; the code of a heading counts as heading.
    let path = corpus.path(s);
    for (i, title) in path.iter().enumerate() {
        let field = if i + 1 == path.len() { OWN } else { PATH };
        let mut heading = Counts::new();
        line_terms(title, &mut heading, PROSE);
        for (t, v) in heading {
            counts.entry(t).or_insert([0.0; FIELDS])[field] += v[PROSE] + v[CODE] + v[SPAN];
        }
    }
    let mut fence: Option<(String, Lang)> = None;
    for line in corpus.own_text(s).lines() {
        if let Some(marker) = fence_marker(line) {
            match &fence {
                None => {
                    let info = line.trim_start()[marker.len()..].trim().to_lowercase();
                    let lang = if info.starts_with("lucid") {
                        Lang::Lucid
                    } else if info.starts_with("clarity") || info.starts_with("clar") {
                        Lang::Clarity
                    } else {
                        Lang::Other
                    };
                    fence = Some((marker, lang));
                }
                Some((open, _))
                    if marker.starts_with(open.as_str()) && line.trim().len() == marker.len() =>
                {
                    fence = None
                }
                _ => {}
            }
            continue;
        }
        match &fence {
            Some((_, lang)) => code_terms(line, *lang, |t, w| {
                counts.entry(t).or_insert([0.0; FIELDS])[CODE] += w;
            }),
            None if line.starts_with('#') => {}
            None => line_terms(line, &mut counts, PROSE),
        }
    }
    counts
}

// The sections of a scope, their terms, and for each term the sections that hold it.
struct Index {
    sections: Vec<usize>,
    counts: Vec<Counts>,
    lengths: Vec<[f64; FIELDS]>,
    average: [f64; FIELDS],
    postings: BTreeMap<String, Vec<usize>>,
}
fn index(scope: Scope) -> &'static Index {
    static USER: OnceLock<Index> = OnceLock::new();
    static ALL: OnceLock<Index> = OnceLock::new();
    let cell = match scope {
        Scope::User => &USER,
        Scope::All => &ALL,
    };
    cell.get_or_init(|| {
        let corpus = Corpus::get();
        let sections: Vec<usize> = (0..corpus.sections.len())
            .filter(|&s| scope.covers(&corpus.pages[corpus.sections[s].page]))
            .collect();
        let counts: Vec<Counts> = sections.iter().map(|&s| section_terms(corpus, s)).collect();
        let lengths: Vec<[f64; FIELDS]> = counts
            .iter()
            .map(|c| {
                let mut l = [0.0; FIELDS];
                for v in c.values() {
                    for f in 0..FIELDS {
                        l[f] += v[f];
                    }
                }
                l
            })
            .collect();
        let mut average = [0.0; FIELDS];
        for l in &lengths {
            for f in 0..FIELDS {
                average[f] += l[f] / lengths.len() as f64;
            }
        }
        let mut postings: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (d, c) in counts.iter().enumerate() {
            for t in c.keys() {
                postings.entry(t.clone()).or_default().push(d);
            }
        }
        Index {
            sections,
            counts,
            lengths,
            average,
            postings,
        }
    })
}

// A term of a query, its weight, and the word of the query it comes from.
#[derive(Clone, Debug)]
struct Term {
    text: String,
    weight: f64,
    // The words of the query it comes from; none for the query whole.
    words: Vec<usize>,
}
// A name of Clarity or Solidity in a query, and its Lucid form.
#[derive(Clone, Debug, PartialEq)]
pub struct Synonym {
    pub language: &'static str,
    pub name: String,
    pub lucid: String,
}

// The words of Solidity, and of contracts elsewhere, that a query may hold, with what Lucid
// writes: a short table, beside the generated table of Clarity.
// `true` for a word that is Solidity's wherever it stands; the others, common words too, count
// as Solidity only as code or alone in the query.
const SOLIDITY: &[(&str, &str, bool)] = &[
    ("msg.sender", "contract.caller, tx.sender", true),
    ("tx.origin", "tx.sender", true),
    ("msg.value", "stx.transfer(amount, sender, recipient)", true),
    ("mapping", "map", true),
    ("revert", "require(test, thrown), err(code)", true),
    ("modifier", "require(test, thrown)", true),
    ("constructor", "init", true),
    ("payable", "stx.transfer(amount, sender, recipient)", true),
    ("uint256", "uint", true),
    ("int256", "int", true),
    ("emit", "print(value)", true),
    ("erc20", "token, Fungible, SIP-010", true),
    ("erc721", "token, NonFungible, SIP-009", true),
    ("block.number", "block.height", true),
    ("block.timestamp", "block.time", true),
    ("loop", "fold, map, filter", true),
    ("loops", "fold, map, filter", true),
    ("assert", "require(test, thrown)", false),
    ("address", "principal", false),
    ("event", "print(value)", false),
    ("view", "readonly fn", false),
    ("pure", "readonly fn", false),
    ("external", "public fn", false),
    ("internal", "private fn", false),
    ("interface", "trait", false),
    ("while", "fold, map, filter", false),
];

// The Clarity names of the registry, each with its Lucid forms: `unwrap!` and `unwrap`.
fn clarity_names() -> &'static BTreeMap<String, Vec<(String, String)>> {
    static NAMES: OnceLock<BTreeMap<String, Vec<(String, String)>>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut out: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for e in super::primitives() {
            let (Some(name), Some(lucid)) = (e["clarity_name"].as_str(), e["lucid_name"].as_str())
            else {
                continue;
            };
            let key = name.to_lowercase().replace('-', "_");
            let bare = key.trim_end_matches(['?', '!']).to_owned();
            for k in [key.clone(), bare] {
                let list = out.entry(k).or_default();
                if !list.iter().any(|(n, _)| n == name) {
                    list.push((name.to_owned(), lucid.to_owned()));
                }
            }
        }
        out
    })
}

// The terms of a Lucid form that say what it is: its operators, its keywords, the roots and
// the methods it calls; not the placeholders of its arguments (`input ?? return thrown`).
fn form_terms(form: &str, add: &mut dyn FnMut(String, f64)) {
    let mut words = BTreeSet::new();
    for w in crate::names::RESERVED.iter().chain(crate::ast::ROOTS) {
        words.insert(w.to_lowercase());
    }
    for (f, _) in crate::ast::FUNCTIONS {
        words.insert((*f).to_owned());
    }
    for w in [
        "state",
        "init",
        "as",
        "contract",
        "restrict",
        "assets",
        "with",
        "of",
        "readonly",
        "all_assets_unsafe",
        "token",
        "fungible",
        "nonfungible",
        "implements",
        "print",
    ] {
        words.insert(w.to_owned());
    }
    // Arguments out: what is between brackets is a placeholder.
    let mut flat = String::new();
    let mut depth = 0;
    for c in form.chars() {
        match c {
            '(' | '[' | '<' => {
                depth += 1;
                flat.push(' ');
            }
            ')' | ']' | '>' => {
                depth -= 1;
                flat.push(' ');
            }
            _ if depth > 0 => {}
            _ => flat.push(c),
        }
    }
    code_terms(&flat, Lang::Other, |t, w| {
        let first = t.split('.').next().unwrap_or("");
        let keep = !t
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
            || words.contains(&t)
            || words.contains(first);
        if keep {
            add(t, w);
        }
    });
    // A method of a value, `.mint(…)` of `asset.mint(amount, to)`: its name.
    for (i, _) in flat.match_indices('.') {
        let name: String = flat[i + 1..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let receiver: String = flat[..i]
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if name.len() > 1 && !words.contains(&receiver) {
            identifier_terms(&name, Lang::Other, add);
        }
    }
}

// Whether a word of a query is code: it has what prose does not.
fn is_code(word: &str) -> bool {
    word.contains([
        '_', '-', '.', '?', '!', '@', '(', ')', '[', ']', '{', '}', '<', '>', ':', '=', '*', '/',
        '%', '^', '&', '|', '~', '+',
    ]) || (word.chars().skip(1).any(|c| c.is_uppercase()) && word.chars().any(|c| c.is_lowercase()))
}

// The words a programmer asks with, from other languages and tools, and the words of Lucid's
// documentation for the same thing: general vocabulary, at a weight below the words themselves,
// and not said in the results. A key is one word or two, compared stemmed; `|` separates keys
// with the same words.
const VOCABULARY: &[(&str, &str)] = &[
    ("variable|var|binding", "let, state, binding"),
    ("data var|global|global variable|storage variable", "state"),
    ("constant|immutable", "const"),
    (
        "dictionary|dict|hashmap|hash map|key value|lookup table",
        "map",
    ),
    ("object|record|field", "tuple, struct"),
    ("array|vector|vec|slice|collection", "list"),
    (
        "iterate|iteration|loop|foreach|for each|traverse",
        "map, fold, filter",
    ),
    ("reduce|accumulate|sum|aggregate", "fold"),
    ("null|nil|nullable|undefined|maybe|option", "optional, none"),
    ("exception|throw|raise|reject", "err, require"),
    ("panic|crash|unreachable", "abort, !"),
    ("try catch|catch|handle error|error handling", "match, ?"),
    (
        "error code|errno|error number|error value",
        "error constant, err",
    ),
    (
        "rollback|roll back|undo|atomic|atomicity|transaction fail",
        "exit undoes, abort",
    ),
    (
        "initializer|initialize|initialise|setup code|on deploy|deploy time",
        "init, deployment",
    ),
    (
        "method|procedure|subroutine|declare function|define function",
        "fn, public, readonly, private",
    ),
    ("getter|read only|query function", "readonly"),
    ("setter|mutate|update state", "state, assignment"),
    ("visibility|access modifier", "public, private, readonly"),
    (
        "config|configuration|settings|manifest|project file|toml",
        "lucid.json, manifest",
    ),
    (
        "package|library|crate|vendor|third party",
        "dependency, deps",
    ),
    ("include|require module", "import"),
    (
        "inherit|inheritance|extends|abstract|protocol",
        "trait, implements",
    ),
    ("log|logging|console log|debug print", "print"),
    (
        "fuzz|fuzzing|fuzzer|property based|quickcheck|proptest|stateful test",
        "property, invariant, rendezvous",
    ),
    ("unit test|jest|mocha|test runner|spec file", "vitest, test"),
    ("lint|linter|static analysis|clippy|eslint", "warning"),
    (
        "format|formatter|prettier|rustfmt|gofmt|indent|indentation|pretty print|code style",
        "fmt, layout",
    ),
    (
        "ide|autocomplete|intellisense|vscode|vim|emacs|editor plugin|syntax highlighting",
        "editor, language server",
    ),
    ("timestamp|clock|current time", "block.time"),
    ("wallet|account|address", "principal"),
    ("string", "ascii, utf8"),
    ("bytes|byte array|binary", "buff"),
    (
        "cast|conversion|parse|serialize|serialise|encode|decode",
        "to_int, to_uint, conversions, consensus",
    ),
    ("hash|hashing|digest", "sha256, hash"),
    ("signature|sign|verify signature", "secp256k1, signatures"),
    (
        "overview|introduction|tutorial|syntax|cheat sheet|basics|quick start",
        "tour",
    ),
    ("deploy|deployment|publish|ship", "deploy, deployment"),
    (
        "docstring|jsdoc|rustdoc|javadoc|api docs|api documentation",
        "doc comments, reference",
    ),
    ("parameter|argument|params|args", "param, parameter"),
    (
        "reentrancy|reentrant|re entrancy|recursive call",
        "calling back",
    ),
    ("gas|fee|fees|execution cost", "cost"),
    ("increment|decrement|counter", "compound assignment, +="),
    ("ternary|else if|conditional", "if, else"),
    (
        "lambda|closure|anonymous function|callback|higher order",
        "function is a name, fold, map, filter",
    ),
    ("unsigned|natural number", "uint"),
    ("signed|negative", "int"),
    ("float|decimal|double|fixed point", "decimals, integers"),
    (
        "payment|pay|send|withdraw|deposit",
        "transfer, stx.transfer",
    ),
    (
        "ci|continuous integration|github actions|pipeline",
        "continuous integration",
    ),
    (
        "werror|warnings as errors|strict mode|fail on warning",
        "deny warnings, blocking",
    ),
    (
        "suppress|silence|ignore warning|disable warning|mute",
        "allow",
    ),
    ("contract address|contract id", "principal, id"),
    (
        "external call|invoke|cross contract",
        "calling another contract",
    ),
    (
        "upgrade|new version|breaking change|backward compatible",
        "abi diff, compatible, breaking",
    ),
];

// The keys of the vocabulary, stemmed, each with its words: one word, or two.
fn vocabulary() -> &'static Vec<(Vec<String>, &'static str)> {
    static KEYS: OnceLock<Vec<(Vec<String>, &'static str)>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let mut out = vec![];
        for (keys, words) in VOCABULARY {
            for key in keys.split('|') {
                out.push((key.split_whitespace().map(stem).collect(), *words));
            }
        }
        out
    })
}

// The terms of a query and the synonyms it names.
fn query_terms(query: &str) -> (Vec<Term>, Vec<Synonym>, Vec<usize>) {
    let mut terms: Vec<Term> = vec![];
    let push = |terms: &mut Vec<Term>, text: String, weight: f64, words: &[usize]| {
        if NOT_TERMS.contains(&text.as_str()) || text.is_empty() {
            return;
        }
        match terms.iter_mut().find(|t| t.text == text) {
            Some(t) => {
                t.weight = t.weight.max(weight);
                for w in words {
                    if !t.words.contains(w) {
                        t.words.push(*w);
                    }
                }
            }
            None => terms.push(Term {
                text,
                weight,
                words: words.to_vec(),
            }),
        }
    };
    let mut synonyms: Vec<Synonym> = vec![];
    let words: Vec<String> = query
        .split_whitespace()
        .map(|w| {
            let w = w.trim_matches(|c| matches!(c, '`' | '"' | '\'' | ',' | ';' | '«' | '»'));
            // A full stop or a colon that ends a word of prose, not an operator.
            let w = if w.len() > 1 && w.chars().any(|c| c.is_alphanumeric()) {
                w.trim_end_matches(['.', ':'])
            } else {
                w
            };
            w.to_owned()
        })
        .filter(|w| !w.is_empty())
        .collect();
    // The question mark that ends a sentence, not the sigil of a Clarity name given alone.
    let mut words = words;
    if words.len() > 1 {
        if let Some(last) = words.last_mut() {
            let bare = last.trim_end_matches('?');
            if bare.len() < last.len() && bare.chars().all(char::is_alphabetic) && !bare.is_empty()
            {
                *last = bare.to_owned();
            }
        }
    }
    let alone = words.len() == 1;
    // The whole query as a code span, and as a title.
    let whole = words.join(" ");
    if let Some(t) = span_term(&whole) {
        push(&mut terms, t, 1.0, &[]);
    }
    if let Some(t) = title_term(&whole) {
        push(&mut terms, t, 1.0, &[]);
    }
    // The words that count: those that are not common words.
    let mut counted = vec![];
    let stems: Vec<String> = words.iter().map(|w| stem(&w.to_lowercase())).collect();
    for (i, word) in words.iter().enumerate() {
        let lower = word.to_lowercase();
        let code = is_code(word);
        let at = [i];
        if code {
            if let Some(t) = span_term(word) {
                push(&mut terms, t, 1.0, &at);
            }
            code_terms(word, Lang::Span, |t, w| push(&mut terms, t, w, &at));
            counted.push(i);
        } else if STOP.contains(&lower.as_str()) && !alone {
            continue;
        } else {
            let weight = if KEYWORDS.contains(&lower.as_str()) || lower.chars().count() <= 2 {
                DAMPED
            } else {
                counted.push(i);
                1.0
            };
            prose_terms(&lower, |t, w| push(&mut terms, t, w * weight, &at));
        }
        // A name of Clarity: in code, or alone in the query.
        let key = lower.trim_start_matches(['-', '@']).replace('-', "_");
        if code || alone {
            if let Some(found) = clarity_names().get(&key) {
                for (name, lucid) in found {
                    let mut expansion = vec![];
                    for form in super::lucid_forms(lucid) {
                        form_terms(form, &mut |t, w| expansion.push((t, w)));
                    }
                    for (t, w) in expansion {
                        push(&mut terms, t, w * SYNONYM, &at);
                    }
                    let synonym = Synonym {
                        language: "Clarity",
                        name: name.clone(),
                        lucid: lucid.clone(),
                    };
                    if !synonyms.contains(&synonym) && name.to_lowercase() != lucid.to_lowercase() {
                        synonyms.push(synonym);
                    }
                }
            }
        }
        if let Some((name, lucid, _)) = SOLIDITY
            .iter()
            .find(|(n, _, always)| *n == lower && (*always || code || alone))
        {
            // The table names no placeholder but in the arguments of a call.
            for form in super::lucid_forms(lucid) {
                let head = form.split('(').next().unwrap_or(form);
                code_terms(head, Lang::Other, |t, w| {
                    push(&mut terms, t, w * SYNONYM, &at)
                });
            }
            synonyms.push(Synonym {
                language: "Solidity",
                name: (*name).to_owned(),
                lucid: (*lucid).to_owned(),
            });
        }
        // The vocabulary: a key of one word here, or of two from here.
        if code {
            continue;
        }
        for (key, lucid) in vocabulary() {
            let span = key.len();
            if i + span > words.len() || stems[i..i + span] != key[..] {
                continue;
            }
            let from: Vec<usize> = (i..i + span).collect();
            for item in lucid.split(", ") {
                if is_code(item) {
                    code_terms(item, Lang::Other, |t, w| {
                        push(&mut terms, t, w * VOCABULARY_WEIGHT, &from)
                    });
                } else {
                    prose_terms(item, |t, w| {
                        push(&mut terms, t, w * VOCABULARY_WEIGHT, &from)
                    });
                }
            }
        }
    }
    (terms, synonyms, counted)
}

// One section found, its score and its rank.
pub struct Found {
    pub section: usize,
    pub score: f64,
}
pub struct Results {
    pub found: Vec<Found>,
    pub total: usize,
    pub synonyms: Vec<Synonym>,
    // The words of the query matched to others, at an edit.
    pub fuzzy: Vec<(String, String)>,
    pub terms: Vec<(String, f64)>,
}

// The sections of `scope` ranked for `query`, the first `limit`. A query that is the id of a
// section gives that section alone.
pub fn search(query: &str, limit: usize, scope: Scope) -> Results {
    let corpus = Corpus::get();
    let trimmed = query.trim().trim_matches('`');
    if let Some(s) = corpus.section(trimmed) {
        return Results {
            found: vec![Found {
                section: s,
                score: 0.0,
            }],
            total: 1,
            synonyms: vec![],
            fuzzy: vec![],
            terms: vec![],
        };
    }
    let index = index(scope);
    let (mut terms, synonyms, counted) = query_terms(query);
    // A term that no section holds: those at an edit, when it is long enough.
    let mut fuzzy = vec![];
    let unmatched: Vec<Term> = terms
        .iter()
        .filter(|t| {
            !index.postings.contains_key(&t.text)
                && !t.text.starts_with('`')
                && !t.text.starts_with("title:")
        })
        .cloned()
        .collect();
    for t in unmatched {
        let n = t.text.chars().count();
        if n < FUZZY_FROM || !t.text.chars().all(char::is_alphanumeric) {
            continue;
        }
        let max = if n >= 9 { 2 } else { 1 };
        for known in index.postings.keys() {
            let m = known.chars().count();
            if m.abs_diff(n) <= max
                && known.chars().all(char::is_alphanumeric)
                && edits(&t.text, known, max)
            {
                fuzzy.push((t.text.clone(), known.clone()));
                terms.push(Term {
                    text: known.clone(),
                    weight: t.weight * FUZZY,
                    words: t.words.clone(),
                });
            }
        }
    }
    let n = index.sections.len() as f64;
    let mut scores = vec![0.0f64; index.sections.len()];
    // The words of the query that each section matches.
    let mut matched: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); index.sections.len()];
    for t in &terms {
        let Some(docs) = index.postings.get(&t.text) else {
            continue;
        };
        let idf_of = |df: f64| (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
        let idf = idf_of(docs.len() as f64);
        // Among headings, a word is rare where it is common in the text (`function`).
        let headed = docs
            .iter()
            .filter(|&&d| index.counts[d][&t.text][OWN] > 0.0)
            .count();
        let idf_heading = idf_of(headed as f64);
        for &d in docs {
            let tf = index.counts[d][&t.text];
            let norm =
                |f: usize| 1.0 - B[f] + B[f] * index.lengths[d][f] / index.average[f].max(1.0);
            let mut weighted = 0.0;
            for f in [PATH, SPAN, CODE, PROSE, LINK] {
                if tf[f] > 0.0 {
                    weighted += WEIGHTS[f] * tf[f] / norm(f);
                }
            }
            let mut score = idf * weighted * (K1 + 1.0) / (weighted + K1);
            if tf[OWN] > 0.0 {
                score += idf_heading * OWN_WEIGHT * tf[OWN].min(1.0) / norm(OWN);
            }
            if tf[TITLE] > 0.0 {
                score += idf * TITLE_WEIGHT;
            }
            scores[d] += t.weight * score;
            matched[d].extend(t.words.iter().filter(|w| counted.contains(w)));
        }
    }
    // A section that matches more of the words of the query stands above one that matches
    // fewer, however often.
    if counted.len() > 1 {
        for (d, score) in scores.iter_mut().enumerate() {
            *score *= (matched[d].len().max(1) as f64 / counted.len() as f64).powf(COORDINATION);
        }
    }
    // Ranked by score, quantised so that the compiler and its WebAssembly rank alike, then in
    // the order of the documentation.
    let mut ranked: Vec<(i64, usize)> = scores
        .iter()
        .enumerate()
        .filter(|(_, s)| **s > 0.0)
        .map(|(d, s)| ((s * 1e6).round() as i64, d))
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let total = ranked.len();
    Results {
        found: ranked
            .into_iter()
            .take(limit)
            .map(|(q, d)| Found {
                section: index.sections[d],
                score: q as f64 / 1e6,
            })
            .collect(),
        total,
        synonyms,
        fuzzy,
        terms: terms.into_iter().map(|t| (t.text, t.weight)).collect(),
    }
}
// Whether `a` and `b` are at most `max` edits apart (Levenshtein).
fn edits(a: &str, b: &str, max: usize) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        if cur.iter().min().copied().unwrap_or(0) > max {
            return false;
        }
        prev = cur;
    }
    prev[b.len()] <= max
}

// The line of a section that best shows why it was found: the one whose terms weigh most, a
// line of code before prose; at most about 200 characters around its first term.
pub fn snippet(section: usize, terms: &[(String, f64)]) -> String {
    let corpus = Corpus::get();
    let text = corpus.own_text(section);
    let wanted: BTreeMap<&str, f64> = terms.iter().map(|(t, w)| (t.as_str(), *w)).collect();
    let mut best: Option<(f64, &str)> = None;
    let mut fence = false;
    for line in text.lines() {
        if fence_marker(line).is_some() {
            fence = !fence;
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("|---") {
            continue;
        }
        let mut found = BTreeSet::new();
        let mut collect = |t: String, _: f64| {
            if wanted.contains_key(t.as_str()) {
                found.insert(t);
            }
        };
        if fence {
            code_terms(line, Lang::Other, &mut collect);
        } else {
            for (code, part) in inline_parts(line) {
                if code {
                    if let Some(t) = span_term(part) {
                        collect(t, 1.0);
                    }
                    code_terms(part.trim_matches('`'), Lang::Span, &mut collect);
                } else {
                    prose_terms(part, &mut collect);
                }
            }
        }
        let score: f64 =
            found.iter().map(|t| wanted[t.as_str()]).sum::<f64>() * if fence { 1.1 } else { 1.0 };
        if score > 0.0 && best.is_none_or(|(b, _)| score > b) {
            best = Some((score, trimmed));
        }
    }
    let line = best.map(|(_, l)| l).unwrap_or_else(|| {
        text.lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('#'))
            .unwrap_or("")
    });
    shorten(line, 200)
}
fn shorten(line: &str, max: usize) -> String {
    if line.chars().count() <= max {
        return line.to_owned();
    }
    let cut: String = line.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(at) if at > max / 2 => &cut[..at],
        _ => &cut,
    };
    format!("{cut} …")
}

// The Markdown of a section shown in full in the results, cut past `FULL_LIMIT` bytes.
pub fn full(section: usize) -> (String, bool) {
    let corpus = Corpus::get();
    let page = &corpus.pages[corpus.sections[section].page];
    let text = super::rewrite_links(corpus.own_text(section), &|href| {
        Some(match super::target(corpus, &page.id, href)? {
            super::Target::Id(id) => id,
            super::Target::File(file, anchor) => format!("{}{anchor}", super::github(&file)),
        })
    });
    let (cut, more) = super::cut(&text, 0, FULL_LIMIT);
    (cut.trim_end().to_owned(), more.is_some())
}

// The results as JSON, as `lucidc docs search --message-format json` and the playground's module
// give them.
pub fn results_json(query: &str, limit: usize, scope: Scope) -> Value {
    let corpus = Corpus::get();
    let results = search(query, limit, scope);
    let found: Vec<Value> = results
        .found
        .iter()
        .enumerate()
        .map(|(rank, f)| {
            let s = &corpus.sections[f.section];
            let mut entry = json!({
                "id": s.id,
                "path": corpus.path(f.section),
                "url": corpus.url(f.section),
                "tokens": super::tokens(corpus.own_text(f.section)),
                "score": f.score,
                "snippet": snippet(f.section, &results.terms),
            });
            if rank < FULL {
                let (markdown, more) = full(f.section);
                entry["markdown"] = json!(markdown);
                entry["truncated"] = json!(more);
            }
            entry
        })
        .collect();
    let synonyms: Vec<Value> = results
        .synonyms
        .iter()
        .map(|s| json!({ "language": s.language, "name": s.name, "lucid": s.lucid }))
        .collect();
    let mut out = json!({
        "schema": 1,
        "type": "docs-search",
        "version": super::VERSION,
        "query": query,
        "scope": scope.name(),
        "total": results.total,
        "synonyms": synonyms,
        "results": found,
    });
    if results.found.is_empty() {
        out["contents"] = super::contents_json();
    }
    out
}
