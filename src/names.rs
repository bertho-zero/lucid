// Mapping between Lucid names and Clarity names.
use crate::ast::{DeclKind, Module, Sexp, FUNCTIONS, ROOTS};
use crate::lexer::Lexer;
use crate::typer::Signatures;
use std::collections::{BTreeMap, BTreeSet};

// Three classes of names, told apart by their form (v0.11):
// - a constant, `[A-Z][A-Z0-9]*(_[A-Z0-9]+)*`, is published as written (`ERR_NOT_FOUND`);
// - a type name (struct, trait alias of a `use`, imported type, label of a module or of a
//   contract), PascalCase `[A-Z][A-Za-z0-9]*`, is never converted: a struct is never emitted,
//   a trait alias is emitted as written; the label of a contract gives its deployment name
//   (`label`);
// - any other name is in snake_case, `[a-z][a-z0-9]*(_[a-z0-9]+)*`: lowercase letters, digits
//   and single `_` between words, starting with a letter. It is converted (`kebab`): every
//   `_` becomes `-`, and nothing else changes (v0.11d).
// A leading `_` marks a binding ignored on purpose; it is published as a trailing `_`.

// A deployment name, as Clarinet accepts it: a letter, then letters, digits, `-` and `_`, 40 at
// most.
pub fn valid_name(s: &str) -> bool {
    name_problem(s).is_none()
}
// The longest name of a contract, in bytes (stacks-core, `CONTRACT_MAX_NAME_LENGTH`): a
// transaction that deploys a contract, or calls one, holds no longer name.
pub const NAME_LIMIT: usize = 40;
// Why `s` is not the name of a contract (stacks-core, `ContractName`: an ASCII letter, then
// ASCII letters, digits, `-` and `_`, 1 to 40 bytes), or `None`.
pub fn name_problem(s: &str) -> Option<String> {
    if s.is_empty() {
        return Some("a contract name has at least one letter".to_owned());
    }
    if s.len() > NAME_LIMIT {
        return Some(format!(
            "a contract name has at most {NAME_LIMIT} bytes, and this one has {}",
            s.len()
        ));
    }
    if !s.as_bytes()[0].is_ascii_alphabetic() {
        return Some("a contract name starts with a letter, a to z or A to Z".to_owned());
    }
    if !s
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Some(
            "a contract name holds ASCII letters, digits, `-` and `_`, and nothing else".to_owned(),
        );
    }
    None
}
// `invalid deployment name `x`: why`, for a deployment name refused; that of an id, `ADDRESS.name`,
// by its name.
pub fn invalid_deployment(name: &str) -> String {
    let own = name.rsplit_once('.').map_or(name, |(_, own)| own);
    match name_problem(own) {
        Some(why) => format!("invalid deployment name `{name}`: {why}"),
        None => format!("invalid deployment name `{name}`"),
    }
}

// Whether `id` is the identifier of a deployed contract, `ADDRESS.name`, on mainnet (SP, SM) or
// on a testnet (ST, SN).
pub fn contract_id(id: &str) -> bool {
    let Some((issuer, contract)) = id.split_once('.') else {
        return false;
    };
    let alphabet = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    valid_name(contract)
        && (3..=41).contains(&issuer.len())
        && ["SP", "ST", "SM", "SN"]
            .iter()
            .any(|prefix| issuer.starts_with(prefix))
        && issuer.bytes().all(|c| alphabet.contains(&c))
}

// Whether Clarity reads a name as a uint literal: `u` and a digit (v0.17, step 17i). Its lexer
// reads the digits after `u` as a number and refuses any other character before a separator,
// `u33d-er` at its `d`; Clarity 1's took `u[0-9]+` first too. No name that a source defines,
// binds or reads, no field and no contract in a reference can be spelled so; a deployment name
// can, which no source then names: `.u1-token` reads as `.` and a uint.
pub fn uint_literal(clarity: &str) -> bool {
    let b = clarity.as_bytes();
    b.len() > 1 && b[0] == b'u' && b[1].is_ascii_digit()
}
// A spelling that Clarity does not read as a uint literal: `_` after the `u` (`u33d_er` gives
// `u_33d_er`, published `u-33d-er`), a leading `_` kept.
pub fn not_uint_literal(lucid: &str) -> String {
    let (prefix, body) = match lucid.strip_prefix('_') {
        Some(body) => ("_", body),
        None => ("", lucid),
    };
    match body.strip_prefix('u') {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => format!("{prefix}u_{rest}"),
        _ => lucid.to_owned(),
    }
}
// `[A-Z][A-Z0-9]*(_[A-Z0-9]+)*`
pub fn is_constant(name: &str) -> bool {
    let b = name.as_bytes();
    b.first().is_some_and(u8::is_ascii_uppercase)
        && !name.ends_with('_')
        && !name.contains("__")
        && b.iter()
            .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
}
// `[A-Z][A-Za-z0-9]*`
pub fn is_type(name: &str) -> bool {
    let b = name.as_bytes();
    b.first().is_some_and(u8::is_ascii_uppercase) && b.iter().all(u8::is_ascii_alphanumeric)
}
// The conversion of any other name: every `_` becomes `-`. A leading `_` becomes a trailing
// one: `_total_due` gives `total-due_`, a name distinct from `total-due`. Defined for any
// word, valid or not: a capital stays as it is (the parser refuses it where a name is
// declared or read, lower.rs where it designates an external name).
pub fn kebab(source: &str) -> String {
    let (body, ignored) = match source.strip_prefix('_') {
        Some(rest) if !rest.is_empty() => (rest, true),
        _ => (source, false),
    };
    let mut name = body.replace('_', "-");
    if ignored {
        name.push('_');
    }
    name
}
// The Clarity name a Lucid spelling publishes: a constant as written, any other converted.
pub fn publish(name: &str) -> String {
    if is_constant(name) {
        name.to_owned()
    } else {
        kebab(name)
    }
}
// The Lucid spelling of a Clarity name, when it has one: the inverse of `publish`, every `-`
// written `_`. `None` for a name no Lucid spelling gives (`getRawValue`, `ERR-AUTH`,
// `sha512/256`, `a_sum`): it is written between backticks. For every name `n` it accepts,
// `publish(&lucid(n)?) == n`.
pub fn lucid(clarity: &str) -> Option<String> {
    if is_constant(clarity) {
        return Some(clarity.to_owned());
    }
    let (body, ignored) = match clarity.strip_suffix('_') {
        Some(rest) => (rest, true),
        None => (clarity, false),
    };
    let lower = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    if !body.as_bytes().first().is_some_and(u8::is_ascii_lowercase) || !body.split('-').all(lower) {
        return None;
    }
    let spelled = body.replace('-', "_");
    Some(if ignored {
        format!("_{spelled}")
    } else {
        spelled
    })
}
// The deployment name of a contract compiled alone, from its label in PascalCase: a `-`
// opens each word at a capital that does not start the label, and everything is lowercased
// (`ClarityCoin` gives `clarity-coin`, `Sip010Token` gives `sip010-token`). The parser has
// checked the form (`label_problem`).
pub fn label(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}
// Words of the language, never names (parser.rs). `type`, `state`, `token` and `from` are
// contextual: words where a declaration or an import expects them, names anywhere else (`state`
// and `from` since v0.14, `token` since v0.23), as `as`, `restrict`, `assets`, `of` and `with`
// are outside an asset block; so are `Fungible` and `NonFungible`, the kinds of a token, after
// its name, and type names elsewhere (`import { sip_010_trait as Fungible }`).
pub const RESERVED: &[&str] = &[
    "const",
    "map",
    "struct",
    "trait",
    "fn",
    "public",
    "private",
    "readonly",
    "use",
    "implements",
    "clarity",
    "if",
    "match",
    "else",
    "return",
    "let",
    "require",
    "true",
    "false",
    "none",
    "int",
    "uint",
    "principal",
    "bool",
    "List",
    "Result",
    "Buff",
    "Ascii",
    "Utf8",
    "Map",
    "Trait",
    "some",
    "ok",
    "err",
];
// The Lucid spelling of a Clarity name when the source can write it as a plain name: neither
// a word of the language, nor a context root (`block` names the root; `` `block` `` a name),
// nor a function of the standard library (`to_consensus_buff`).
pub fn spelled(clarity: &str) -> Option<String> {
    lucid(clarity).filter(|l| !RESERVED.contains(&l.as_str()) && !reserved(l))
}
// A context root or a free function of the standard library: never an ordinary name.
pub fn reserved(spelling: &str) -> bool {
    ROOTS.contains(&spelling) || FUNCTIONS.iter().any(|f| f.0 == spelling)
}
// How a Clarity name is written in Lucid: its Lucid spelling, or the name between backticks.
pub fn writing(clarity: &str) -> String {
    spelled(clarity).unwrap_or_else(|| format!("`{clarity}`"))
}
// How a name that the source designates in another contract is spelled (v0.17, step 17h): a
// contract, a trait, a function, a method. Nothing is published there, and a spelling that names
// nothing is refused, so the name is written as that contract publishes it, capitals and mixed
// case included: its Lucid spelling when it has one (`get-price` as `get_price`), otherwise the
// name itself, each `-` written `_` (`getRaw`, `zvstBTC`, `Wrapped-Bitcoin` as
// `Wrapped_Bitcoin`), when that spelling publishes it. `None` for a name that no spelling gives
// (`a_sum`, `slice?`, a word of the language): it is written between backticks.
pub fn designated(clarity: &str) -> Option<String> {
    if let Some(spelled) = spelled(clarity) {
        return Some(spelled);
    }
    let plain = clarity
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        && clarity
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric()));
    let spelling = clarity.replace('-', "_");
    (plain
        && publish(&spelling) == clarity
        && !RESERVED.contains(&spelling.as_str())
        && !reserved(&spelling))
    .then_some(spelling)
}
// How a name designated in another contract is written: its spelling, or the name between
// backticks.
pub fn designated_writing(clarity: &str) -> String {
    designated(clarity).unwrap_or_else(|| format!("`{clarity}`"))
}
// How a contract or a trait of a path is written: as `designated_writing`, or the name itself
// when a path reads it with its hyphens, as in Clarity (`.BNS-V2`).
pub fn path_writing(real: &str) -> String {
    if let Some(spelled) = designated(real) {
        return spelled;
    }
    let segment = real.starts_with(|c: char| c.is_ascii_alphabetic())
        && real
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
    if segment && real.contains('-') && !real.ends_with('-') {
        real.to_owned()
    } else {
        format!("`{real}`")
    }
}
// The words of a spelling, lowercased, for suggestions: `_` or `-` separates, a capital after a
// lowercase letter or a digit opens a word, and so does the last capital of a run followed
// by a lowercase letter, unless that letter is a plural `s` (`getNFTById` gives get, nft, by,
// id; `tokenURI` gives token, uri; `NFTs` gives nfts).
fn words(name: &str) -> Vec<String> {
    let b = name.as_bytes();
    let mut out: Vec<String> = vec![];
    let mut word = String::new();
    for (i, &ch) in b.iter().enumerate() {
        if !ch.is_ascii_alphanumeric() {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            continue;
        }
        if ch.is_ascii_uppercase() && i > 0 && !word.is_empty() {
            let prev = b[i - 1];
            let next = b.get(i + 1).copied();
            let plural = next == Some(b's') && !b.get(i + 2).is_some_and(u8::is_ascii_lowercase);
            let ends_run = prev.is_ascii_uppercase()
                && next.is_some_and(|c| c.is_ascii_lowercase())
                && !plural;
            if prev.is_ascii_lowercase() || prev.is_ascii_digit() || ends_run {
                out.push(std::mem::take(&mut word));
            }
        }
        word.push(char::from(ch.to_ascii_lowercase()));
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}
// The snake_case spelling of the words of `name` (`getNFTById` gives `get_nft_by_id`,
// `MAX_SUPPLY` gives `max_supply`), a leading `_` kept. A word of the language or a root gets
// `_value`: `Principal` gives `principal_value`.
pub fn snake_case(name: &str) -> String {
    let spelled = words(name).join("_");
    let spelled = if RESERVED.contains(&spelled.as_str()) || reserved(&spelled) {
        format!("{spelled}_value")
    } else {
        spelled
    };
    if name.starts_with('_') {
        format!("_{spelled}")
    } else {
        spelled
    }
}
// A Lucid spelling of the other class for any name: its own when it has one.
pub fn suggest(name: &str) -> String {
    spelled(name).unwrap_or_else(|| snake_case(name))
}
// The constant spelling of `name` (`max_supply` gives `MAX_SUPPLY`).
pub fn constant_spelling(name: &str) -> String {
    words(name).join("_").to_ascii_uppercase()
}
// The PascalCase spelling of `name` (`quote` gives `Quote`, `NFTMarket` gives `NftMarket`).
pub fn type_spelling(name: &str) -> String {
    words(name)
        .iter()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}
// Whether `name` is a name of the other class, a leading `_` allowed:
// `_?[a-z][a-z0-9]*(_[a-z0-9]+)*`. The tests check it against `other_problem`.
#[cfg(test)]
pub fn other_valid(name: &str) -> bool {
    let body = name.strip_prefix('_').unwrap_or(name);
    let b = body.as_bytes();
    b.first().is_some_and(u8::is_ascii_lowercase)
        && !body.contains("__")
        && !body.ends_with('_')
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}
// Why `name` is not a name of the other class, or `None`. `publishable`: the name is
// published (declaration, parameter), so that `@name` can fix another published name. A
// leading `_` is accepted here; where it is allowed is the caller's business.
pub fn other_problem(name: &str, publishable: bool) -> Option<String> {
    let body = name.strip_prefix('_').unwrap_or(name);
    let b = body.as_bytes();
    if !b.first().is_some_and(u8::is_ascii_alphabetic) {
        return Some(if body.is_empty() {
            format!("`{name}` names nothing")
        } else {
            format!("`{name}`: a name starts with a letter")
        });
    }
    let has_lower = b.iter().any(u8::is_ascii_lowercase);
    let has_upper = b.iter().any(u8::is_ascii_uppercase);
    if has_upper && !has_lower {
        return Some(format!(
            "`{name}`: all capitals are reserved for constants; write `{}`",
            snake_case(name)
        ));
    }
    if has_upper {
        // A capital would change the published name: `_` ↔ `-` cannot convert it.
        let fixed = snake_case(name);
        let other = if publishable {
            "; for another published name, @name(\"…\")"
        } else {
            ""
        };
        return Some(format!(
            "`{name}`: capital letter in a name. Names are written in snake_case: write \
             `{fixed}` (→ {}){other}",
            kebab(&fixed)
        ));
    }
    if body.contains("__") {
        return Some(format!(
            "`{name}`: doubled `_`; write `{}`",
            snake_case(name)
        ));
    }
    if body.ends_with('_') {
        return Some(format!(
            "`{name}`: trailing `_`. A leading `_` marks a binding ignored on purpose \
             (`_{}`); otherwise, write `{}`",
            snake_case(name.trim_end_matches('_')),
            snake_case(name)
        ));
    }
    None
}
// Why a plain name read in the source (a value, a function, `Trait<…>`) is not one: a name
// that starts with a lowercase letter and has a capital (`lastId`, `getNFTById`), which no
// declaration has. `None` otherwise: a name that starts with a capital is a constant, a type,
// or a mistake that lower.rs reports with the close declaration (`Timelock`, `Err_X`).
pub fn reference_problem(name: &str) -> Option<String> {
    let body = name.strip_prefix('_').unwrap_or(name);
    let lowercase = body.as_bytes().first().is_some_and(u8::is_ascii_lowercase);
    (lowercase && capital(name))
        .then(|| other_problem(name, false))
        .flatten()
}
// Why `name` is not a constant, or `None`.
pub fn constant_problem(name: &str) -> Option<String> {
    (!is_constant(name)).then(|| {
        format!(
            "constant `{name}` is written {}: it is published as written (Clarity/Clarinet \
             convention)",
            constant_spelling(name)
        )
    })
}
// Why `name` is not a type name, or `None`.
pub fn type_problem(name: &str, what: &str) -> Option<String> {
    (!is_type(name)).then(|| {
        format!(
            "{what} `{name}` is written in PascalCase, without `_`: `{}`",
            type_spelling(name)
        )
    })
}
// Why `name` is not the label of a contract, or `None`: PascalCase, one capital per word, so
// that its deployment name (`label`) has a `-` at each capital and nowhere else.
pub fn label_problem(name: &str) -> Option<String> {
    let b = name.as_bytes();
    let pascal = is_type(name)
        && b.windows(2)
            .all(|w| !(w[0].is_ascii_uppercase() && w[1].is_ascii_uppercase()));
    if pascal {
        return None;
    }
    let fixed = type_spelling(name);
    let fixed = if fixed.is_empty() {
        "Contract".to_owned()
    } else {
        fixed
    };
    let why = if is_type(name) {
        ", one capital per word, an acronym is written as a word"
    } else if name.contains('_') {
        ", without `_`"
    } else {
        ""
    };
    Some(format!(
        "contract `{name}` is written in PascalCase{why}: `{fixed}` (deployed as `{}` \
         without --contract-name)",
        label(&fixed)
    ))
}

// Comparison key, for suggestions only: lowercase, no `-` nor `_`.
pub fn key(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '-' | '_'))
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

// The real name that a spelling designates among `real`, the names of another contract (v0.11):
// written with hyphens (a path), the name itself; otherwise the name its conversion gives, and
// no other, capitals included since v0.17 (step 17h): `getRaw` designates `getRaw`.
pub fn find<'a>(wanted: &str, real: impl IntoIterator<Item = &'a String>) -> Option<String> {
    let target = if wanted.contains('-') {
        wanted.to_owned()
    } else {
        publish(wanted)
    };
    real.into_iter().find(|n| **n == target).cloned()
}
// Whether a plain spelling has a capital and is not a constant: it designates no name of the
// third class, nor any external name (a contract, a trait, a method, a field).
pub fn capital(name: &str) -> bool {
    name.bytes().any(|c| c.is_ascii_uppercase()) && !is_constant(name)
}
// The real names close to `wanted`: the ones it differs from by case and separators only,
// otherwise the closest ones.
pub fn nearest<'a>(wanted: &str, real: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let folded = key(wanted);
    let real: Vec<&String> = real.into_iter().collect();
    let same: Vec<String> = real
        .iter()
        .filter(|n| key(n) == folded)
        .map(|n| (*n).clone())
        .collect();
    if !same.is_empty() {
        return same;
    }
    let mut ranked: Vec<(usize, &String)> = real
        .iter()
        .map(|n| (distance(&folded, &key(n)), *n))
        .collect();
    ranked.sort();
    let limit = close_limit(folded.chars().count());
    ranked
        .into_iter()
        .filter(|(d, _)| *d <= limit)
        .take(3)
        .map(|(_, n)| n.clone())
        .collect()
}
// The one name of `real` close to `wanted` (v0.14, step 14b-3), the suggestion for a name that
// names nothing: the same but for case and separators, otherwise the nearest by edit distance
// on the comparison keys, at most `LIMIT`; none when two names are as close, the choice being
// the reader's.
pub fn closest<'a>(wanted: &str, real: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let folded = key(wanted);
    let limit = close_limit(folded.chars().count());
    let mut best: Option<(usize, &str)> = None;
    let mut tied = false;
    for name in real {
        let k = key(name);
        let d = if k == folded {
            0
        } else {
            distance(&folded, &k)
        };
        match best {
            _ if d > limit => {}
            Some((nearest, chosen)) if d == nearest && chosen != name => tied = true,
            Some((nearest, _)) if d >= nearest => {}
            _ => {
                best = Some((d, name));
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(|(_, name)| name)
}
// The largest edit distance of a close name, by the length of the key of the name written: two
// edits, a third of the length beyond six characters. Measured in step 14b-3 on 171 typos of
// names read in the sources of the repository (one character deleted, inserted, replaced, or
// two swapped): the right name for 161, a wrong one for none; on 171 unknown names that are no
// typo, a suggestion for 4. One edit at most gives 128 right names, three at most 10 wrong
// suggestions out of 171.
fn close_limit(length: usize) -> usize {
    (length / 3).max(2)
}
// A fragment of code quoted in a message: between backticks, or between double backticks
// with inner spaces when it holds a backtick itself (`` `getRawValue` ``), as in Markdown.
pub fn code(text: &str) -> String {
    if text.contains('`') {
        format!("`` {text} ``")
    } else {
        format!("`{text}`")
    }
}
// Sentence, without its final period, that ends a diagnostic about an external name: the real
// names close to `wanted` and how to write them.
pub fn advice<'a>(
    wanted: &str,
    real: impl IntoIterator<Item = &'a String> + Clone,
    kind: &str,
    write: impl Fn(&str) -> String,
) -> String {
    let close = nearest(wanted, real.clone());
    match close.as_slice() {
        [] => hint(wanted, real, kind).trim_end_matches('.').to_owned(),
        [one] => format!("close actual name: {one}; write {}", code(&write(one))),
        many => format!(
            "close actual names: {}",
            many.iter()
                .map(|n| format!("{n} ({})", code(&write(n))))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let substitution = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

// The names of `real`, for a diagnostic that suggests none of them (v0.14): the first eight.
pub fn listed(real: &[String], kind: &str) -> String {
    if real.is_empty() {
        return format!("no {kind} name is known here");
    }
    let mut all: Vec<&str> = real.iter().map(String::as_str).collect();
    all.sort();
    let more = if all.len() > 8 { ", …" } else { "" };
    all.truncate(8);
    format!("available names: {}{more}", all.join(", "))
}
// Sentence appended to a "not found" diagnostic: the closest real names when there are
// some, otherwise the first known names.
pub fn hint<'a>(wanted: &str, real: impl IntoIterator<Item = &'a String>, kind: &str) -> String {
    let wanted = key(wanted);
    let mut ranked: Vec<(usize, &String)> = real
        .into_iter()
        .map(|n| (distance(&wanted, &key(n)), n))
        .collect();
    if ranked.is_empty() {
        return format!("no {kind} name is known here");
    }
    ranked.sort();
    let limit = (wanted.chars().count() / 3).max(2);
    let close: Vec<&str> = ranked
        .iter()
        .filter(|(d, _)| *d <= limit)
        .take(3)
        .map(|(_, n)| n.as_str())
        .collect();
    if !close.is_empty() {
        return format!("close names: {}", close.join(", "));
    }
    let mut all: Vec<&str> = ranked.iter().map(|(_, n)| n.as_str()).collect();
    all.sort();
    let more = if all.len() > 8 { ", …" } else { "" };
    all.truncate(8);
    format!("available names: {}{more}", all.join(", "))
}

// What a contract offers to its callers, under its real Clarity names.
#[derive(Clone, Default, Debug)]
pub struct Interface {
    pub functions: BTreeSet<String>,
    // Those of `functions` that are read-only: the only ones a read-only function can call
    // (`contract-call?` of a public function counts as a write for Clarity).
    pub read_only: BTreeSet<String>,
    pub traits: BTreeMap<String, BTreeSet<String>>,
    // The same, typed. For a Lucid contract of the project they are known (`ready`) once
    // the contract is checked: its functions have the types inferred from their bodies.
    pub signatures: Signatures,
    pub ready: bool,
    // The version of Clarity that deployed it, when a `.json` gives it: a trait of an earlier
    // version lets a function take a name that Clarity 7 reserves (SPEC, Collisions). `None`
    // for a contract deployed as those of the build.
    pub clarity: Option<u8>,
}
// `"ClarityN"`, the version of a contract's `.json`: N.
pub fn clarity_version(json: &serde_json::Value) -> Option<u8> {
    let version = json["clarity_version"].as_str()?.strip_prefix("Clarity")?;
    version.parse().ok().filter(|v| (1..=7).contains(v))
}
impl Interface {
    pub fn native(&mut self, form: &Sexp) {
        match form.head() {
            head @ ("define-public" | "define-read-only") => {
                if let Some(name) = form.items.get(1).and_then(|sig| sig.items.first()) {
                    self.functions.insert(name.text.clone());
                    if head == "define-read-only" {
                        self.read_only.insert(name.text.clone());
                    }
                }
                if let Some((name, signature)) = crate::typer::clarity_function(form) {
                    self.signatures.functions.insert(name, signature);
                }
            }
            "define-trait" => {
                if let [_, name, methods, ..] = form.items.as_slice() {
                    let methods = methods
                        .items
                        .iter()
                        .filter_map(|m| m.items.first())
                        .map(|m| m.text.clone())
                        .collect();
                    self.traits.insert(name.text.clone(), methods);
                }
                if let Some((name, methods)) = crate::typer::clarity_trait(form) {
                    self.signatures.traits.insert(name, methods);
                }
            }
            _ => {}
        }
    }
    // A Clarity dependency. `None` when the file is not readable as S-expressions:
    // the contract is then known by name only.
    pub fn from_clarity(source: &str) -> Option<Self> {
        let closed = format!("{source}\n}}");
        let forms = Lexer::new(&closed).native_forms(0).ok()?;
        let mut interface = Self {
            ready: true,
            ..Self::default()
        };
        for form in &forms {
            interface.native(form);
        }
        Some(interface)
    }
    // A contract known by its interface as Clarinet writes it (v0.15): its public and read-only
    // functions, their parameters and their results typed. A form that is not Clarinet's is
    // refused, with where it was found.
    pub fn from_contract_interface(json: &serde_json::Value) -> Result<Self, String> {
        let mut interface = Self {
            ready: true,
            clarity: clarity_version(json),
            ..Self::default()
        };
        let functions = json["functions"]
            .as_array()
            .ok_or("`functions` is not a list")?;
        for f in functions {
            let name = f["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .ok_or("a function has no `name`")?;
            let read_only = match f["access"].as_str() {
                Some("public") => false,
                Some("read_only") => true,
                Some("private") => continue,
                _ => return Err(format!("`{name}`: unknown access {}", f["access"])),
            };
            let mut params = vec![];
            for a in f["args"]
                .as_array()
                .ok_or_else(|| format!("`{name}`: `args` is not a list"))?
            {
                let param = a["name"]
                    .as_str()
                    .filter(|n| !n.is_empty())
                    .ok_or_else(|| format!("`{name}`: a parameter has no `name`"))?;
                let ty = crate::types::from_interface(&a["type"])
                    .map_err(|e| format!("{e} in the parameter `{param}` of `{name}`"))?;
                params.push((writing(param), ty));
            }
            let result = crate::types::from_interface(&f["outputs"]["type"])
                .map_err(|e| format!("{e} in the result of `{name}`"))?;
            interface.functions.insert(name.to_owned());
            if read_only {
                interface.read_only.insert(name.to_owned());
            }
            let signature = crate::typer::Signature { params, result };
            interface
                .signatures
                .functions
                .insert(name.to_owned(), signature);
        }
        // The traits it defines, which the table of the compiler gives in the same grammar
        // (Clarinet's interface has none): the parameters of a method are unnamed, as in Clarity.
        let traits = match json.get("traits") {
            None => &vec![],
            Some(traits) => traits.as_array().ok_or("`traits` is not a list")?,
        };
        for t in traits {
            let name = t["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .ok_or("a trait has no `name`")?;
            let mut methods = crate::typer::Methods::new();
            for m in t["functions"]
                .as_array()
                .ok_or_else(|| format!("the trait `{name}`: `functions` is not a list"))?
            {
                let method = m["name"]
                    .as_str()
                    .filter(|n| !n.is_empty())
                    .ok_or_else(|| format!("the trait `{name}`: a method has no `name`"))?;
                let mut params = vec![];
                for (i, a) in m["args"]
                    .as_array()
                    .ok_or_else(|| format!("`{method}` of `{name}`: `args` is not a list"))?
                    .iter()
                    .enumerate()
                {
                    let ty = crate::types::from_interface(&a["type"])
                        .map_err(|e| format!("{e} in `{method}` of the trait `{name}`"))?;
                    params.push((format!("arg{}", i + 1), ty));
                }
                let result = crate::types::from_interface(&m["outputs"]["type"])
                    .map_err(|e| format!("{e} in `{method}` of the trait `{name}`"))?;
                methods.insert(
                    method.to_owned(),
                    crate::typer::Signature { params, result },
                );
            }
            interface
                .traits
                .insert(name.to_owned(), methods.keys().cloned().collect());
            interface.signatures.traits.insert(name.to_owned(), methods);
        }
        Ok(interface)
    }
    // A Clarity dependency typed by the interface kept beside its source (v0.15): the results of
    // its functions come from the interface, which must declare the same public and read-only
    // functions, with the same parameters, as the source.
    pub fn typed_by(mut self, typed: Self) -> Result<Self, String> {
        let differs = |what: &str, name: &str| {
            Err(format!(
                "this interface does not match the source beside it: {what} `{name}`"
            ))
        };
        if let Some(name) = self.functions.symmetric_difference(&typed.functions).next() {
            let side = if self.functions.contains(name) {
                "the source has a function that the interface lacks,"
            } else {
                "the interface has a function that the source lacks,"
            };
            return differs(side, name);
        }
        if let Some(name) = self.read_only.symmetric_difference(&typed.read_only).next() {
            return differs("read-only in one and public in the other:", name);
        }
        for (name, signature) in &typed.signatures.functions {
            let Some(source) = self.signatures.functions.get(name) else {
                continue;
            };
            let same = source.params.len() == signature.params.len()
                && source
                    .params
                    .iter()
                    .zip(&signature.params)
                    .all(|((_, a), (_, b))| crate::types::same_shape(a, b));
            if !same {
                return differs("other parameters for", name);
            }
        }
        self.signatures.functions = typed.signatures.functions;
        self.clarity = self.clarity.or(typed.clarity);
        Ok(self)
    }
    pub fn from_module(module: &Module) -> Self {
        let mut interface = Self::default();
        for d in &module.decls {
            match &d.kind {
                DeclKind::Fn(visibility, name, ..) if visibility != "private" => {
                    interface.functions.insert(name.clarity());
                    if visibility == "readonly" {
                        interface.read_only.insert(name.clarity());
                    }
                }
                DeclKind::Trait(name, methods) => {
                    let methods = methods.iter().map(|(m, ..)| m.clarity()).collect();
                    interface.traits.insert(name.clarity(), methods);
                }
                DeclKind::Native(forms) => forms.iter().for_each(|f| interface.native(f)),
                _ => {}
            }
        }
        interface
    }
}

// The contracts that Clarinet resolves without any declaration, known to the compiler (v0.15):
// the boot contracts at both boot addresses and the sBTC contracts that Clarinet embeds, by
// identifier. src/contracts.json holds their interfaces, one contract per line, as
// tests/contracts.mjs generates them from the Clarinet SDK; the line of a contract is read when
// a source calls it.
const KNOWN: &str = include_str!("contracts.json");
fn known() -> &'static BTreeMap<String, &'static str> {
    static INDEX: std::sync::OnceLock<BTreeMap<String, &'static str>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut boot: Vec<String> = vec![];
        let mut index = BTreeMap::new();
        for line in KNOWN.lines() {
            let Some((key, value)) = line.strip_prefix('"').and_then(|l| l.split_once("\": "))
            else {
                continue;
            };
            let value = value.strip_suffix(',').unwrap_or(value);
            match key {
                "generator" | "contracts" => {}
                "boot" => boot = serde_json::from_str(value).expect("contracts.json: boot"),
                id if id.contains('.') => {
                    index.insert(id.to_owned(), value);
                }
                name => {
                    for address in &boot {
                        index.insert(format!("{address}.{name}"), value);
                    }
                }
            }
        }
        index
    })
}
// The SIP traits that the compiler ships (v0.15, step 15a-4), at their mainnet identifiers: the
// source of each as deployed, and the epoch and the version of Clarity that Clarinet keeps beside
// a requirement. Their documents are CC0-1.0; src/traits/SOURCES.md gives their provenance.
pub const SHIPPED: &[(&str, &str, &str)] = &[
    (
        "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait",
        include_str!("traits/SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait.clar"),
        include_str!("traits/SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait.json"),
    ),
    (
        "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard",
        include_str!(
            "traits/SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.clar"
        ),
        include_str!(
            "traits/SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.json"
        ),
    ),
    (
        "SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait",
        include_str!(
            "traits/SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait.clar"
        ),
        include_str!(
            "traits/SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-semi-fungible-token-trait.json"
        ),
    ),
    (
        "SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-transfer-many-trait",
        include_str!(
            "traits/SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-transfer-many-trait.clar"
        ),
        include_str!(
            "traits/SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-transfer-many-trait.json"
        ),
    ),
];
fn shipped(id: &str) -> Option<&'static str> {
    SHIPPED
        .iter()
        .find(|(i, ..)| *i == id)
        .map(|(_, source, _)| *source)
}
// Whether the compiler knows the contract `id` (`ADDRESS.name`): what gives Clarinet the
// contract, when it does.
pub fn provided(id: &str) -> Option<&'static str> {
    if known().contains_key(id) {
        Some("Clarinet provides it")
    } else if shipped(id).is_some() {
        Some("the compiler gives Clarinet its source")
    } else {
        None
    }
}

// Whether Clarinet deploys the contract `id` at its id itself (v0.17, step 17j): a boot contract,
// the sBTC contracts; a contract of the project cannot take that id.
pub fn known_to_clarinet(id: &str) -> bool {
    known().contains_key(id)
        || id.starts_with("SP000000000000000000002Q6VF78.")
        || id.starts_with("ST000000000000000000002AMW42H.")
}

// Contracts whose real names are known while compiling: the contracts of the project and
// the dependencies. Keys are `name` for a contract of the same deployer, `ADDRESS.name`
// for a published one. The contracts known to the compiler (the table, the shipped traits) come
// after them, each read once, when asked for.
#[derive(Debug)]
pub struct Externals {
    pub contracts: BTreeMap<String, Option<Interface>>,
    known: BTreeMap<&'static str, std::cell::OnceCell<Interface>>,
}
impl Default for Externals {
    fn default() -> Self {
        Self {
            contracts: BTreeMap::new(),
            known: known()
                .keys()
                .map(String::as_str)
                .chain(SHIPPED.iter().map(|(id, ..)| *id))
                .map(|id| (id, std::cell::OnceCell::new()))
                .collect(),
        }
    }
}
impl Externals {
    // Real names of the known contracts deployed at `address` (`None`: same deployer).
    pub fn names(&self, address: Option<&str>) -> Vec<String> {
        let ids = self.contracts.keys().map(String::as_str);
        let mut names: Vec<String> = ids
            .chain(self.known.keys().copied())
            .filter_map(|id| match (id.split_once('.'), address) {
                (None, None) => Some(id.to_owned()),
                (Some((a, n)), Some(wanted)) if a == wanted => Some(n.to_owned()),
                _ => None,
            })
            .collect();
        names.sort();
        names.dedup();
        names
    }
    pub fn interface(&self, address: Option<&str>, name: &str) -> Option<&Interface> {
        let id = match address {
            Some(a) => format!("{a}.{name}"),
            None => name.to_owned(),
        };
        if let Some(declared) = self.contracts.get(&id) {
            return declared.as_ref();
        }
        let cell = self.known.get(id.as_str())?;
        Some(cell.get_or_init(|| match known().get(&id) {
            Some(line) => {
                let json = serde_json::from_str(line).expect("contracts.json");
                Interface::from_contract_interface(&json).expect("contracts.json")
            }
            None => {
                let (_, source, metadata) = (SHIPPED.iter())
                    .find(|(shipped, ..)| *shipped == id)
                    .expect("a shipped trait");
                let metadata = serde_json::from_str(metadata).expect("a shipped trait");
                Interface {
                    clarity: clarity_version(&metadata),
                    ..Interface::from_clarity(source).expect("a shipped trait")
                }
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every name a Clarity definition, parameter, binding or field of the corpus carries, in
    // the eight originals and their dependencies (corpus/*/original.clar, corpus/deps).
    const REAL_NAMES: &str = "
    APE-LIMIT BNS-V2 CONTRACT-OWNER DEPLOYER ERR-AUTH ERR-CHARSET-INVALID ERR-DAO
    ERR-FAST-MINTED-BEFORE ERR-HASH-MALFORMED ERR-IMPL-UPDATE-NOT-READY
    ERR-IMPL-UPDATE-PENDING ERR-IMPORTED-BEFORE ERR-INIT ERR-INVALID-PERIOD
    ERR-LIFETIME-EQUAL-0 ERR-LISTED ERR-LISTING ERR-METADATA-FROZEN
    ERR-MIGRATION-IN-PROGRESS ERR-MINT-ALREADY-SET ERR-NAME-BLANK ERR-NAME-NOT-AVAILABLE
    ERR-NAME-NOT-CLAIMABLE-YET ERR-NAME-PREORDERED-BEFORE-NAMESPACE-LAUNCH ERR-NAME-REVOKED
    ERR-NAMESPACE-ALREADY-EXISTS ERR-NAMESPACE-ALREADY-LAUNCHED ERR-NAMESPACE-BLANK
    ERR-NAMESPACE-HAS-MANAGER ERR-NAMESPACE-NOT-FOUND ERR-NAMESPACE-NOT-LAUNCHED
    ERR-NAMESPACE-PREORDER-LAUNCHABILITY-EXPIRED ERR-NO-NAME ERR-NO-NAMESPACE
    ERR-NO-NAMESPACE-MANAGER ERR-NO-PRIMARY-NAME ERR-NO-ZONEFILE-FOUND ERR-NOT-AUTHORIZED
    ERR-NOT-FOUND ERR-NOT-LISTED ERR-OPERATION-UNAUTHORIZED ERR-OVERFLOW
    ERR-PREORDER-CLAIMABILITY-EXPIRED ERR-PREORDER-NOT-FOUND ERR-PREORDERED-BEFORE
    ERR-PROPOSAL-EXPIRED ERR-SANITY-PROPOSAL ERR-SANITY-SIGNER ERR-SIGNER ERR-SOLD-OUT
    ERR-STX-BURNT-INSUFFICIENT ERR-UNWRAP ERR-WRONG-COMMISSION HASH160LEN
    IMPL-UPDATE-TIMELOCK MAX-SIGNERS Megapont-Ape-Club NAME-GRACE-PERIOD-DURATION
    NAMESPACE-LAUNCHABILITY-TTL NAMESPACE-PRICE-TIERS PREORDER-CLAIMABILITY-TTL TIMELOCK
    WALLET_1 WALLET_2 WALLET_3 WALLET_4 ZEST-STX-WRAPPER-CONTRACT a account add-signer addr
    amount approvals approve asset-contract b base base-uri beneficiary bns-index borrow
    buckets buy-in-ustx buyer calculate-accrued-interest called-from-mint
    can-namespace-be-registered can-resolve-name can-update-price can-update-price-function
    cancel-impl-update cancelled-impl char check-dao-auth check-err check-impl-auth
    check-signer-auth claim-preorder claim-yield claimed coeff comm comm-trait commission
    compute-name-price construct contract-uri count created-at current-balance
    current-loan-details default-expiry-duration deposit deposits duration elapsed-blocks
    enabled err-already-executed err-invalid-extension err-no-interest err-overborrow
    err-overpay err-unauthorised event executable-at execute execute-impl-update
    execute-proposal executed executed-at executed-proposals executive expires-at exponent
    extension extension-list extension-trait extensions flip-migration-complete
    freeze-manager freeze-metadata ft-trait get-amount-owed get-approval-count get-balance
    get-balance-by-sender get-bns-from-id get-bns-info get-contract-uri get-decimals
    get-exp-at-index get-id-from-bns get-impl get-last-token-id get-listing-in-ustx get-name
    get-name-price get-namespace-price get-namespace-properties get-nonce get-owner
    get-owner-name get-pending-impl-update get-primary get-primary-name get-proposal
    get-renewal-height get-signer-count get-symbol get-threshold get-token-uri
    get-total-supply handle-existing-name handle-renewal-after-grace-period
    handle-renewal-in-grace-period has-approved has-invalid-chars has-nonalpha-chars
    has-vowels-chars hashed-salted-fqn hashed-salted-fqn-preorder hashed-salted-namespace id
    id-to-be-minted impl import imported-at index index-to-name init is-char-valid is-digit
    is-extension is-lowercase-alpha is-namespace-available is-nonalpha is-self-or-extension
    is-sender-owner is-signer is-special-char is-vowel item last-id last-interaction-block
    launched-at lifetime list-in-ustx listing loan-interest-rate loans manager
    manager-frozen manager-transferable manager-transfers market max memo metadata-frozen
    migration-complete min mint mint-address mint-index mintpass-sale-active mng-burn
    mng-manager-transfer mng-name-preorder mng-name-register mng-transfer name name-airdrop
    name-and-namespace name-claim-fast name-id name-import name-index name-namespace
    name-preorder name-preorders name-properties name-register name-renewal name-resolve
    name-single-preorder name-to-index namespace namespace-airdrop namespace-freeze-price
    namespace-import namespace-launch namespace-len namespace-manager namespace-preorder
    namespace-preorders namespace-properties namespace-props namespace-reveal namespace-salt
    namespace-single-preorder namespace-update-price namespaces new-base-uri
    new-contract-uri new-duration new-impl new-manager new-owner new-threshold new-token-uri
    new-zonefile next-id nft-trait no-vowel-discount nonalpha-discount nonce old-duration
    old-threshold owner p-func-b1 p-func-b10 p-func-b11 p-func-b12 p-func-b13 p-func-b14
    p-func-b15 p-func-b16 p-func-b2 p-func-b3 p-func-b4 p-func-b5 p-func-b6 p-func-b7
    p-func-b8 p-func-b9 p-func-base p-func-coeff p-func-no-vowel-discount
    p-func-non-alpha-discount pending-impl-update pool-reserve preorder preordered-by price
    price-function pricing primary-name primary-name-id prior proof-hash properties proposal
    proposal-script proposal-trait proposals propose purchase-transfer recipient recipients
    register-new-name registered-at remove-signer renewal renewal-height repay
    request-extension-callback resolve-name result revealed-at revoke-name revoked salt
    schedule-impl-update scheduled-at script send-many send-stx send-to sender
    sender-balance set-base-uri set-default-expiry-duration set-extension set-extensions
    set-extensions-iter set-impl set-mint-address set-primary-name set-signer set-threshold
    signer signer-count signer-list signers signers-count sip-010-trait start-block status
    stub-set-name stub-set-namespace stx-burn stx-burned stx-to-burn the-mint threshold to
    token token-count token-decimals token-name token-symbol token-uri topic total-deposits
    transfer trnsfr turn-off-manager-transfers unlist-in-ustx update update-contract-uri
    update-primary-name-owner update-primary-name-recipient update-token-uri update-zonefile
    upgradable urgent user-deposit ustx who withdraw zonefile
    ";

    // Clarity names `publish` gives: `[a-z][a-z0-9]*(-[a-z0-9]+)*`, then an optional `_`.
    fn in_image(name: &str) -> bool {
        let body = name.strip_suffix('_').unwrap_or(name);
        body.starts_with(|c: char| c.is_ascii_lowercase())
            && body.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            })
    }
    fn valid(name: &str) -> bool {
        is_constant(name) || other_problem(name, true).is_none()
    }

    #[test]
    fn conversion_follows_the_documented_rule() {
        for (lucid, clarity) in [
            ("get_balance", "get-balance"),
            ("last_id", "last-id"),
            ("to_print", "to-print"),
            ("transfer", "transfer"),
            ("nfts", "nfts"),
            ("get_nft_by_id", "get-nft-by-id"),
            ("token_id", "token-id"),
            ("token_uri", "token-uri"),
            ("sip010_trait", "sip010-trait"),
            ("sip_010_trait", "sip-010-trait"),
            ("get_pool_v_1_2", "get-pool-v-1-2"),
            ("get_x_coordinate", "get-x-coordinate"),
            ("swap_x_for_y", "swap-x-for-y"),
            ("v2_pool", "v2-pool"),
            ("pool_v2", "pool-v2"),
            ("sha256_hash", "sha256-hash"),
            ("to_uint128", "to-uint128"),
            ("amount1", "amount1"),
            ("amount_1", "amount-1"),
            ("x2y", "x2y"),
            ("is_ok", "is-ok"),
            ("_total_due", "total-due_"),
            ("_memo", "memo_"),
            ("_ok_value", "ok-value_"),
        ] {
            assert_eq!(other_problem(lucid, true), None, "{lucid}");
            assert_eq!(kebab(lucid), clarity, "{lucid}");
            assert_eq!(publish(lucid), clarity, "{lucid}");
            // A converted name converts to itself.
            assert_eq!(
                kebab(clarity.trim_end_matches('_')),
                clarity.trim_end_matches('_')
            );
        }
        // A constant is published as written.
        for constant in ["ERR_NOT_FOUND", "WALLET_1", "OWNER", "A", "MAX_2X"] {
            assert!(is_constant(constant), "{constant}");
            assert_eq!(publish(constant), constant);
        }
        // `_x` and `x` are two Clarity names.
        assert_ne!(publish("_total"), publish("total"));
        // The label of a contract gives its deployment name.
        for (lucid, clarity) in [
            ("ClarityCoin", "clarity-coin"),
            ("MegapontApeClub", "megapont-ape-club"),
            ("Sip010Token", "sip010-token"),
            ("Token", "token"),
            ("P", "p"),
        ] {
            assert_eq!(label_problem(lucid), None, "{lucid}");
            assert_eq!(label(lucid), clarity, "{lucid}");
        }
    }
    #[test]
    fn the_inverse_writes_every_hyphen_as_an_underscore() {
        for (clarity, expected) in [
            ("get-balance", Some("get_balance")),
            ("clarity-coin", Some("clarity_coin")),
            ("sip-010-trait", Some("sip_010_trait")),
            ("sip010-trait", Some("sip010_trait")),
            ("get-pool-v-1-2", Some("get_pool_v_1_2")),
            ("get-x-coordinate", Some("get_x_coordinate")),
            ("a-b-c", Some("a_b_c")),
            ("total-due_", Some("_total_due")),
            ("x_", Some("_x")),
            ("ERR_NOT_FOUND", Some("ERR_NOT_FOUND")),
            ("getRawValue", None),
            ("ERR-AUTH", None),
            ("Megapont-Ape-Club", None),
            ("BNS-V2", None),
            ("sha512/256", None),
            ("slice?", None),
            ("raw_field", None),
            ("a_sum_no_deci", None),
            ("cityId", None),
            ("a--b", None),
            ("-a", None),
            ("a-", None),
            ("1a", None),
            ("", None),
        ] {
            assert_eq!(lucid(clarity).as_deref(), expected, "{clarity}");
        }
        // A word of the language is written between backticks.
        assert_eq!(writing("principal"), "`principal`");
        assert_eq!(writing("block"), "`block`");
        assert_eq!(writing("get-raw"), "get_raw");
        assert_eq!(writing("getRawValue"), "`getRawValue`");
        assert_eq!(writing("a_sum"), "`a_sum`");
        // A field in capitals is written as a constant is, as published (step 17h).
        assert_eq!(writing("L"), "L");
        assert_eq!(writing("MASK"), "MASK");
        assert_eq!(writing("Raw_Field"), "`Raw_Field`");
        // A name designated in another contract is written as published, capitals included,
        // each `-` written `_` (step 17h); a name that no spelling publishes, between backticks.
        for (clarity, written) in [
            ("get-price", "get_price"),
            ("getRaw", "getRaw"),
            ("zvstBTC", "zvstBTC"),
            ("Wrapped-Bitcoin", "Wrapped_Bitcoin"),
            ("PRICE", "PRICE"),
            ("MY_PRICE", "MY_PRICE"),
            ("MY-PRICE", "`MY-PRICE`"),
            ("Raw_Field", "`Raw_Field`"),
            ("a_sum", "`a_sum`"),
            ("slice?", "`slice?`"),
            ("a--b", "`a--b`"),
            ("map", "`map`"),
            ("block", "`block`"),
        ] {
            assert_eq!(designated_writing(clarity), written, "{clarity}");
            if let Some(spelling) = designated(clarity) {
                assert_eq!(publish(&spelling), clarity, "{clarity}");
            }
        }
    }
    #[test]
    fn conversion_and_inverse_round_trip() {
        // Every Clarity name of the image, up to four words taken among a few shapes, with
        // and without the trailing `_` of an ignored binding.
        let words = ["a", "b", "z", "ab", "q9", "x2y", "0", "12", "7b"];
        let mut names: Vec<String> = vec![];
        let mut frontier: Vec<String> = words
            .iter()
            .filter(|w| !w.starts_with(|c: char| c.is_ascii_digit()))
            .map(|w| (*w).to_owned())
            .collect();
        for _ in 0..4 {
            names.extend(frontier.iter().cloned());
            frontier = frontier
                .iter()
                .flat_map(|n| words.iter().map(move |w| format!("{n}-{w}")))
                .collect();
        }
        let mut count = 0;
        for name in names.iter().flat_map(|n| [n.clone(), format!("{n}_")]) {
            assert!(in_image(&name), "{name}");
            let spelled = lucid(&name).unwrap_or_else(|| panic!("{name}"));
            assert!(valid(&spelled), "{name} → {spelled}");
            assert_eq!(publish(&spelled), name, "{name} → {spelled}");
            assert_eq!(lucid(&publish(&spelled)).as_deref(), Some(spelled.as_str()));
            // Character for character: `-` and `_` swap, and nothing else moves.
            let swapped: String = name
                .trim_end_matches('_')
                .chars()
                .map(|c| if c == '-' { '_' } else { c })
                .collect();
            assert_eq!(spelled.trim_start_matches('_'), swapped, "{name}");
            count += 1;
        }
        assert_eq!(count, 9840);
        // Every Lucid spelling, valid or not, made of a few parts: a valid one publishes a
        // name of the image whose inverse gives it back, so that each Clarity name has exactly
        // one spelling; an invalid one is refused with a valid spelling to write.
        let parts = [
            "get", "x", "_balance", "_id", "_2", "2", "_v", "B", "Balance", "_", "__", "Id",
        ];
        let mut spellings: BTreeSet<String> = BTreeSet::new();
        let mut frontier: Vec<String> = ["get", "x", "Get", "_get", "_x", "NFT"]
            .iter()
            .map(|w| (*w).to_owned())
            .collect();
        for _ in 0..4 {
            spellings.extend(frontier.iter().cloned());
            frontier = frontier
                .iter()
                .flat_map(|n| parts.iter().map(move |p| format!("{n}{p}")))
                .collect();
        }
        let (mut accepted, mut refused) = (0, 0);
        let mut published: BTreeMap<String, String> = BTreeMap::new();
        for spelling in &spellings {
            assert_eq!(
                other_valid(spelling),
                other_problem(spelling, true).is_none(),
                "{spelling}"
            );
            if !other_valid(spelling) {
                if is_constant(spelling) {
                    continue;
                }
                refused += 1;
                let fixed = snake_case(spelling);
                assert!(other_valid(&fixed), "{spelling} → {fixed}");
                assert!(
                    other_problem(spelling, true)
                        .unwrap()
                        .contains(&format!("`{fixed}`")),
                    "{spelling} → {fixed}"
                );
                continue;
            }
            accepted += 1;
            let clarity = publish(spelling);
            assert!(in_image(&clarity), "{spelling} → {clarity}");
            assert_eq!(lucid(&clarity).as_ref(), Some(spelling), "{spelling}");
            if let Some(other) = published.insert(clarity.clone(), spelling.clone()) {
                panic!("{other} and {spelling} both publish {clarity}");
            }
        }
        assert_eq!((accepted, refused), (1720, 8967));
        // The real names of the corpus: those of the image, and the constants, have a Lucid
        // spelling that publishes them; the others are written between backticks or given
        // to `@name`.
        let real: Vec<&str> = REAL_NAMES.split_whitespace().collect();
        let mut spelled = 0;
        for name in &real {
            match lucid(name) {
                Some(spelling) => {
                    assert!(valid(&spelling), "{name} → {spelling}");
                    assert_eq!(publish(&spelling), *name);
                    assert_eq!(spelling.replace('_', "-"), name.replace('_', "-"));
                    spelled += 1;
                }
                None => assert!(!in_image(name) && !is_constant(name), "{name}"),
            }
        }
        assert_eq!((real.len(), spelled), (390, 330));
    }
    #[test]
    fn the_three_classes_are_told_apart_by_their_form() {
        for constant in ["ERR_X", "WALLET_1", "T", "MAX_SUPPLY"] {
            assert!(is_constant(constant), "{constant}");
            assert!(other_problem(constant, true).is_some(), "{constant}");
        }
        for not_constant in ["Err_X", "ERR__X", "ERR_", "_ERR", "max_supply", "ERR-X"] {
            assert!(!is_constant(not_constant), "{not_constant}");
        }
        assert_eq!(
            constant_problem("max_supply").unwrap(),
            "constant `max_supply` is written MAX_SUPPLY: it is published as written \
             (Clarity/Clarinet convention)"
        );
        for ty in ["Quote", "T", "Sip010Trait", "NFTTrait"] {
            assert!(is_type(ty), "{ty}");
        }
        for not_type in ["quote", "Sale_Quote", "_Quote"] {
            assert!(type_problem(not_type, "struct").is_some(), "{not_type}");
        }
        for (name, message) in [
            ("getBalance", "`getBalance`: capital letter in a name. Names are written in snake_case: write `get_balance` (→ get-balance); for another published name, @name(\"…\")"),
            ("getNFTById", "write `get_nft_by_id` (→ get-nft-by-id)"),
            ("tokenURI", "write `token_uri` (→ token-uri)"),
            ("tokenID", "write `token_id` (→ token-id)"),
            ("lastId", "write `last_id` (→ last-id)"),
            ("NFTs", "`NFTs`: capital letter in a name. Names are written in snake_case: write `nfts` (→ nfts)"),
            ("LastId", "write `last_id`"),
            ("last_Id", "write `last_id`"),
            ("sip010Trait", "write `sip010_trait`"),
            ("swapXForY", "write `swap_x_for_y` (→ swap-x-for-y)"),
            ("_totalDue", "write `_total_due` (→ total-due_)"),
            ("Principal", "write `principal_value`"),
            ("TOTAL", "`TOTAL`: all capitals are reserved for constants; write `total`"),
            ("TOTAL_SUPPLY", "write `total_supply`"),
            ("a__b", "`a__b`: doubled `_`; write `a_b`"),
            ("total_", "`total_`: trailing `_`"),
            ("2x", "`2x`: a name starts with a letter"),
        ] {
            let problem = other_problem(name, true).unwrap_or_default();
            assert!(problem.contains(message), "{name} : {problem}");
        }
        // A binding cannot be published under another name: no `@name` advice.
        assert!(!other_problem("lastId", false).unwrap().contains("@name"));
        for name in ["x", "last_id", "sip_010_trait", "_memo", "a1_b2"] {
            assert_eq!(other_problem(name, true), None, "{name}");
        }
        // A reference: constants and types are left to their declaration.
        assert!(reference_problem("lastId").is_some());
        assert!(reference_problem("_totalDue").is_some());
        for name in [
            "last_id", "ERR_X", "Quote", "Timelock", "T", "Err_X", "Last_id",
        ] {
            assert_eq!(reference_problem(name), None, "{name}");
        }
        // The label of a contract is in PascalCase, one capital per word.
        for (name, message) in [
            ("clarity_coin", "contract `clarity_coin` is written in PascalCase, without `_`: `ClarityCoin` (deployed as `clarity-coin` without --contract-name)"),
            ("NFTMarket", "contract `NFTMarket` is written in PascalCase, one capital per word, an acronym is written as a word: `NftMarket` (deployed as `nft-market` without --contract-name)"),
            ("Clarity_Coin", "`ClarityCoin`"),
            ("vault", "contract `vault` is written in PascalCase: `Vault` (deployed as `vault` without --contract-name)"),
        ] {
            let problem = label_problem(name).unwrap_or_default();
            assert!(problem.contains(message), "{name} : {problem}");
        }
    }
    #[test]
    fn a_spelling_designates_the_name_its_conversion_gives() {
        let real = ["get-raw-value", "getRawValue", "BNS-V2", "naming-vault"].map(String::from);
        assert_eq!(
            find("get_raw_value", &real).as_deref(),
            Some("get-raw-value")
        );
        assert_eq!(find("naming_vault", &real).as_deref(), Some("naming-vault"));
        // Written with hyphens, a path is the name itself.
        assert_eq!(find("BNS-V2", &real).as_deref(), Some("BNS-V2"));
        // A name of another contract keeps its capitals (step 17h): `getRawValue` designates
        // `getRawValue`, and `bnsV2` nothing.
        assert_eq!(find("getRawValue", &real).as_deref(), Some("getRawValue"));
        assert_eq!(find("bnsV2", &real), None);
        assert_eq!(nearest("bnsV2", &real), ["BNS-V2"]);
        let only = ["getRawValue".to_owned()];
        assert_eq!(find("getRawValue", &only).as_deref(), Some("getRawValue"));
        assert_eq!(
            advice("getRawvalue", &only, "function", designated_writing),
            "close actual name: getRawValue; write `getRawValue`"
        );
        assert_eq!(
            advice("getRawValue", &real[..1], "function", designated_writing),
            "close actual name: get-raw-value; write `get_raw_value`"
        );
    }
    #[test]
    fn comparison_key_ignores_case_and_separators() {
        for (lucid, clarity) in [
            ("sip010Trait", "sip-010-trait"),
            ("sip_010_trait", "sip-010-trait"),
            ("clarityCoin", "clarity-coin"),
            ("get_bns_info", "get-bns-info"),
            ("bnsV2", "BNS-V2"),
            ("get_owner", "get-owner"),
        ] {
            assert_eq!(key(lucid), key(clarity), "{lucid}");
        }
        assert_ne!(key("get_owner"), key("get-owners"));
    }
    #[test]
    fn clarity_dependencies_expose_functions_and_traits() {
        let interface = Interface::from_clarity(
            ";; ) comment
             (define-constant label \"(define-public (fake))\")
             (define-private (hidden) u1)
             (define-public (set-owner (who principal)) (ok true))
             (define-read-only (get-owner) (ok none))
             (define-trait sip-010-trait ((get-balance (principal) (response uint uint)) (transfer (uint) (response bool uint))))",
        )
        .unwrap();
        let functions: Vec<_> = interface.functions.iter().map(String::as_str).collect();
        assert_eq!(functions, ["get-owner", "set-owner"]);
        let methods: Vec<_> = interface.traits["sip-010-trait"].iter().collect();
        assert_eq!(methods, ["get-balance", "transfer"]);
        assert!(Interface::from_clarity("(define-public (f) (ok true)").is_none());
    }
    #[test]
    fn one_name_is_suggested_when_it_is_close_and_alone() {
        let real = ["total", "total_due", "owner", "OWNER_ONLY", "balances"];
        let closest = |wanted: &str| super::closest(wanted, real);
        // Case and separators, then one or two edits, a swap of two characters included.
        assert_eq!(closest("Total"), Some("total"));
        assert_eq!(closest("OWNERONLY"), Some("OWNER_ONLY"));
        assert_eq!(closest("totl"), Some("total"));
        assert_eq!(closest("balnaces"), Some("balances"));
        assert_eq!(closest("ownr"), Some("owner"));
        // Two edits at most, a third of the length on a longer name: three on eight characters
        // are too many, three on nine are not.
        assert_eq!(closest("tozzz"), None);
        assert_eq!(closest("bxxxnces"), None);
        assert_eq!(closest("totaldxx"), Some("total_due"));
        assert_eq!(
            super::closest("bxxxncesx", ["balancesx"]),
            Some("balancesx")
        );
        // Two names as close: none, the choice being the reader's.
        assert_eq!(super::closest("cat", ["bat", "hat"]), None);
        assert_eq!(super::closest("cat", ["bat", "bat"]), Some("bat"));
        assert_eq!(super::closest("x", []), None);
    }
    #[test]
    fn a_contract_interface_gives_typed_functions() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"functions":[
                {"name":"stake","access":"public","args":[{"name":"bond-index","type":"uint128"},{"name":"manager","type":"trait_reference"}],"outputs":{"type":{"response":{"ok":{"tuple":[{"name":"sats-total","type":"uint128"}]},"error":"uint128"}}}},
                {"name":"get-balance","access":"read_only","args":[{"name":"who","type":"principal"}],"outputs":{"type":{"response":{"ok":"uint128","error":"none"}}}},
                {"name":"helper","access":"private","args":[],"outputs":{"type":{"weird":1}}}
            ],"variables":[],"maps":[],"fungible_tokens":[],"non_fungible_tokens":[],"epoch":"Epoch30","clarity_version":"Clarity3"}"#,
        )
        .unwrap();
        let interface = Interface::from_contract_interface(&json).unwrap();
        assert!(interface.ready);
        // A private function is not offered, whatever its types.
        assert_eq!(
            interface.functions.iter().collect::<Vec<_>>(),
            ["get-balance", "stake"]
        );
        assert_eq!(
            interface.read_only.iter().collect::<Vec<_>>(),
            ["get-balance"]
        );
        let shown = |name: &str| {
            let s = &interface.signatures.functions[name];
            let params: Vec<String> = s.params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
            format!("({}): {}", params.join(", "), s.result)
        };
        // Parameters and fields in Lucid spelling; the result typed.
        assert_eq!(
            shown("stake"),
            "(bond_index: uint, manager: Trait<_>): Result<{ sats_total: uint }, uint>"
        );
        assert_eq!(shown("get-balance"), "(who: principal): Result<uint, _>");
        // What is not Clarinet's interface is refused, with where it stands.
        let refused = |functions: &str| {
            let json = serde_json::from_str(&format!(r#"{{"functions":{functions}}}"#)).unwrap();
            Interface::from_contract_interface(&json).err().unwrap()
        };
        for (functions, error) in [
            ("{}", "`functions` is not a list"),
            (
                r#"[{"access":"public","args":[],"outputs":{"type":"bool"}}]"#,
                "a function has no `name`",
            ),
            (
                r#"[{"name":"f","access":"open","args":[],"outputs":{"type":"bool"}}]"#,
                r#"`f`: unknown access "open""#,
            ),
            (
                r#"[{"name":"f","access":"public","outputs":{"type":"bool"}}]"#,
                "`f`: `args` is not a list",
            ),
            (
                r#"[{"name":"f","access":"public","args":[{"type":"bool"}],"outputs":{"type":"bool"}}]"#,
                "`f`: a parameter has no `name`",
            ),
            (
                r#"[{"name":"f","access":"public","args":[{"name":"to-who","type":"principals"}],"outputs":{"type":"bool"}}]"#,
                r#"unknown type `"principals"` in the parameter `to-who` of `f`"#,
            ),
            (
                r#"[{"name":"f","access":"read_only","args":[],"outputs":{}}]"#,
                "unknown type `null` in the result of `f`",
            ),
        ] {
            assert_eq!(refused(functions), error, "{functions}");
        }
    }
    #[test]
    fn an_interface_types_the_source_beside_it() {
        let source = "(define-public (stake (bond-index uint)) (ok {sats-total: u1}))
                      (define-read-only (get-balance (who principal)) (ok u0))
                      (define-trait manager ((validate (uint) (response bool uint))))";
        let typed = |functions: &str| {
            let json = serde_json::from_str(&format!(r#"{{"functions":[{functions}]}}"#)).unwrap();
            Interface::from_clarity(source)
                .unwrap()
                .typed_by(Interface::from_contract_interface(&json).unwrap())
        };
        let stake = r#"{"name":"stake","access":"public","args":[{"name":"bond-index","type":"uint128"}],"outputs":{"type":{"response":{"ok":{"tuple":[{"name":"sats-total","type":"uint128"}]},"error":"none"}}}}"#;
        let balance = r#"{"name":"get-balance","access":"read_only","args":[{"name":"who","type":"principal"}],"outputs":{"type":{"response":{"ok":"uint128","error":"none"}}}}"#;
        let interface = typed(&format!("{stake},{balance}")).unwrap();
        // The results come from the interface; the traits stay those of the source.
        assert_eq!(
            interface.signatures.functions["get-balance"]
                .result
                .to_string(),
            "Result<uint, _>"
        );
        assert!(interface.traits.contains_key("manager"));
        assert!(interface.signatures.traits.contains_key("manager"));
        // The interface must say what the source declares.
        let mismatch = |functions: &str| typed(functions).err().unwrap();
        assert_eq!(
            mismatch(stake),
            "this interface does not match the source beside it: the source has a function that the interface lacks, `get-balance`"
        );
        let other = balance.replace("get-balance", "get-owner");
        assert_eq!(
            mismatch(&format!("{stake},{balance},{other}")),
            "this interface does not match the source beside it: the interface has a function that the source lacks, `get-owner`"
        );
        assert_eq!(
            mismatch(&format!("{stake},{}", balance.replace("read_only", "public"))),
            "this interface does not match the source beside it: read-only in one and public in the other: `get-balance`"
        );
        assert_eq!(
            mismatch(&format!("{stake},{}", balance.replace("\"principal\"", "\"uint128\""))),
            "this interface does not match the source beside it: other parameters for `get-balance`"
        );
    }
    // The contracts known to the compiler (v0.15, step 15a-2): the 14 boot contracts at both boot
    // addresses and the 3 sBTC contracts that Clarinet embeds, read from src/contracts.json when
    // asked for, each with its functions, results and traits.
    #[test]
    fn the_contracts_clarinet_provides_are_known() {
        let (main, test, sbtc) = (
            "SP000000000000000000002Q6VF78",
            "ST000000000000000000002AMW42H",
            "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4",
        );
        let boot = [
            "bns",
            "cost-voting",
            "costs",
            "costs-2",
            "costs-3",
            "costs-4",
            "lockup",
            "pox",
            "pox-2",
            "pox-3",
            "pox-4",
            "pox-5",
            "signers",
            "signers-voting",
        ];
        let known = Externals::default();
        for address in [main, test] {
            assert_eq!(known.names(Some(address)), boot.map(String::from));
        }
        assert_eq!(
            known.names(Some(sbtc)),
            ["sbtc-deposit", "sbtc-registry", "sbtc-token"].map(String::from)
        );
        assert!(known.names(None).is_empty());
        // Every one is read, and a boot contract has one interface at both addresses.
        for name in boot {
            let [a, b] = [main, test].map(|address| known.interface(Some(address), name).unwrap());
            assert!(!a.functions.is_empty(), "{name}");
            assert_eq!(a.functions, b.functions, "{name}");
            for address in [main, test] {
                assert_eq!(
                    provided(&format!("{address}.{name}")),
                    Some("Clarinet provides it")
                );
            }
        }
        assert!(provided(&format!("{main}.sip-031")).is_none());
        assert!(provided(&format!("{sbtc}.sbtc-withdrawal")).is_none());
        let signature = |address, contract, function: &str| {
            let s = &known
                .interface(Some(address), contract)
                .unwrap()
                .signatures
                .functions[function];
            let params: Vec<String> = s.params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
            format!("({}): {}", params.join(", "), s.result)
        };
        assert_eq!(
            signature(sbtc, "sbtc-token", "transfer"),
            "(amount: uint, sender: principal, recipient: principal, memo: Buff<34>?): Result<bool, uint>"
        );
        assert_eq!(
            signature(sbtc, "sbtc-token", "get-balance"),
            "(who: principal): Result<uint, _>"
        );
        assert_eq!(
            signature(main, "pox-5", "bond-period-to-burn-height"),
            "(bond_index: uint): uint"
        );
        // The trait of pox-5, which Clarinet's interface does not give.
        let pox = known.interface(Some(main), "pox-5").unwrap();
        let methods = &pox.signatures.traits["signer-manager-trait"];
        assert_eq!(methods["validate-stake!"].params.len(), 7);
        assert_eq!(
            methods["validate-stake!"].result.to_string(),
            "Result<bool, uint>"
        );
        assert!(pox.read_only.contains("get-pox-info") && !pox.read_only.contains("stake"));
        // A contract the build declares comes first; a contract known by its name only stays so.
        let mut declared = Externals::default();
        declared.contracts.insert(format!("{main}.pox-5"), None);
        assert!(declared.interface(Some(main), "pox-5").is_none());
        assert_eq!(declared.names(Some(main)).len(), boot.len());
    }
    // The SIP traits shipped with the compiler (v0.15, step 15a-4): known at their mainnet ids,
    // their traits typed from their sources.
    #[test]
    fn the_sip_traits_are_shipped() {
        let known = Externals::default();
        for (id, source, metadata) in SHIPPED {
            assert_eq!(provided(id), Some("the compiler gives Clarinet its source"));
            let (address, name) = id.split_once('.').unwrap();
            assert!(
                known.names(Some(address)).contains(&name.to_owned()),
                "{id}"
            );
            let interface = known.interface(Some(address), name).unwrap();
            assert!(
                interface.functions.is_empty() && interface.traits.len() == 1,
                "{id}"
            );
            assert!(
                source.is_ascii() && source.contains("(define-trait "),
                "{id}"
            );
            let metadata: serde_json::Value = serde_json::from_str(metadata).unwrap();
            assert_eq!(metadata["clarity_version"], "Clarity1", "{id}");
        }
        let methods = |id: &str, t: &str| {
            let (address, name) = id.split_once('.').unwrap();
            let interface = known.interface(Some(address), name).unwrap();
            interface.signatures.traits[t]
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(
            methods(
                "SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait",
                "nft-trait"
            ),
            [
                "get-last-token-id",
                "get-owner",
                "get-token-uri",
                "transfer"
            ]
        );
        assert_eq!(
            methods(
                "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard",
                "sip-010-trait"
            )
            .len(),
            7
        );
        assert_eq!(
            methods(
                "SPDBEG5X8XD50SPM1JJH0E5CTXGDV5NJTKAKKR5V.sip013-transfer-many-trait",
                "sip013-transfer-many-trait"
            ),
            ["transfer-many", "transfer-many-memo"]
        );
    }
    #[test]
    fn hints_prefer_close_names() {
        let real = ["get-balance", "get-owner", "transfer"].map(String::from);
        assert_eq!(
            hint("getBalanse", &real, "function"),
            "close names: get-balance"
        );
        assert_eq!(
            hint("zzzzzzzzzzzz", &real, "function"),
            "available names: get-balance, get-owner, transfer"
        );
    }
}
