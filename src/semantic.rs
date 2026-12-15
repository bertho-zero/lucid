// Semantic tokens (v0.14, step 14b-9): the kind of each name of a source that the index of the
// names resolves (index.rs), in the standard types and modifiers of the protocol, so that a theme
// colours them without a configuration of its own. A parameter, a binding, a constant (readonly),
// a state variable, a function, a struct, a contract (a namespace), a primitive of the standard
// library (defaultLibrary); its declaration marked. The rest, the words of the language, the
// literals, the comments, the roots, a field, is the TextMate grammar's, and is left to it.
use crate::ast::At;
use crate::index::{Index, Target, Use};
use crate::{lower, names};

// The types and the modifiers, in the order of the legend.
pub const TYPES: &[&str] = &[
    "namespace",
    "type",
    "struct",
    "interface",
    "parameter",
    "variable",
    "property",
    "function",
    "method",
];
pub const MODIFIERS: &[&str] = &["declaration", "readonly", "defaultLibrary"];

fn kind(name: &str) -> u32 {
    TYPES
        .iter()
        .position(|t| *t == name)
        .expect("a type of the legend") as u32
}
const DECLARATION: u32 = 1;
const READONLY: u32 = 2;
const LIBRARY: u32 = 4;

// The type and the modifiers of a name of `text`, as far as the index knows it.
fn classify(index: &Index, text: &str, u: &Use) -> Option<(u32, u32)> {
    // A name imported from a file, by its spelling: a type in PascalCase, a constant in capitals,
    // a function in snake_case (v0.23).
    let spelled = |name: &str| {
        if !name.chars().any(|c| c.is_ascii_lowercase()) {
            Some((kind("variable"), READONLY))
        } else if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            Some((kind("type"), 0))
        } else {
            Some((kind("function"), 0))
        }
    };
    match &u.target {
        Target::Declared(key) => {
            let d = index.declaration(*key)?;
            let declaration = if u.at == d.at { DECLARATION } else { 0 };
            let (t, modifiers) = match d.kind {
                "parameter" => (kind("parameter"), 0),
                "const" => (kind("variable"), READONLY),
                "binding" | "state" | "map" | "token" => (kind("variable"), 0),
                "public fn" | "readonly fn" | "private fn" | "fn" | "property" | "invariant" => {
                    (kind("function"), 0)
                }
                "struct" => (kind("struct"), 0),
                "type" => (kind("type"), 0),
                "trait" => (kind("interface"), 0),
                "contract" => (kind("namespace"), 0),
                "import" => spelled(&d.name)?,
                _ => return None,
            };
            Some((t, modifiers | declaration))
        }
        Target::Contract(_) => Some((kind("namespace"), 0)),
        // A function of another contract, called; a trait that an import names.
        Target::Member(..) => {
            let called = text.get(u.end..)?.trim_start().starts_with('(');
            Some((kind(if called { "function" } else { "interface" }), 0))
        }
        Target::Shared(_, name) => spelled(name),
        Target::File(_) => None,
        Target::Std(key) => {
            let library = |t: &str| Some((kind(t), LIBRARY));
            if let Some(clarity) = key.strip_prefix("clarity:") {
                return (!crate::index::stdlib(&format!("clarity:{clarity}")).is_empty())
                    .then(|| (kind("function"), LIBRARY));
            }
            if let Some(method) = key.strip_prefix('.') {
                let known = lower::methods(&crate::types::Ty::Unknown)
                    .iter()
                    .any(|(m, _)| *m == method)
                    || ["map", "fungible", "nonfungible"]
                        .iter()
                        .any(|k| lower::storage_methods(k).contains(&method));
                return if known { library("method") } else { None };
            }
            if let Some((root, member)) = key.split_once('.') {
                if lower::CONTEXT.iter().any(|r| r.0 == root && r.1 == member) {
                    return library("property");
                }
                let called = lower::CONTEXT_CALLS
                    .iter()
                    .any(|r| r.0 == root && r.1 == member)
                    || (root == "block" && lower::BLOCK_FAMILIES.iter().any(|r| r.0 == member));
                return if called { library("function") } else { None };
            }
            // `called(f)` in an invariant (v0.20); `assume` and `assert` are words of the language.
            if key == "called" {
                return library("function");
            }
            // A free function; `ok`, `err`, `some` are words of the language.
            if names::RESERVED.contains(&key.as_str()) || crate::index::stdlib(key).is_empty() {
                return None;
            }
            library("function")
        }
    }
}

// The tokens of a source, as the protocol encodes them: for each, its line and its start relative
// to the previous token (the start relative only on the same line), its length, in UTF-16 code
// units, its type and its modifiers. In the order of the text, on one line each, never two over
// one another.
pub fn tokens(index: &Index, text: &str) -> Vec<[u32; 5]> {
    let mut found: Vec<(At, At, u32, u32)> = index
        .uses
        .iter()
        .filter_map(|u| classify(index, text, u).map(|(t, m)| (u.at, u.end, t, m)))
        .collect();
    found.sort_by_key(|&(at, end, ..)| (at, end));
    let mut out = vec![];
    let (mut line, mut line_start, mut scanned) = (0usize, 0usize, 0usize);
    let (mut last_line, mut last_column, mut last_end) = (0usize, 0usize, 0usize);
    for (at, end, t, modifiers) in found {
        let Some(name) = text.get(at..end) else {
            continue;
        };
        if at < last_end || name.is_empty() || name.contains('\n') {
            continue;
        }
        for (i, c) in text[scanned..at].char_indices() {
            if c == '\n' {
                line += 1;
                line_start = scanned + i + 1;
            }
        }
        scanned = at;
        let column = text[line_start..at].encode_utf16().count();
        let length = name.encode_utf16().count();
        let delta_line = line - last_line;
        let delta_start = if delta_line == 0 {
            column - last_column
        } else {
            column
        };
        out.push([
            delta_line as u32,
            delta_start as u32,
            length as u32,
            t,
            modifiers,
        ]);
        (last_line, last_column, last_end) = (line, column, end);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::parser::Parser;

    // The tokens decoded: line, column, length (UTF-16), type, modifiers.
    pub fn decoded(data: &[[u32; 5]]) -> Vec<(u32, u32, u32, u32, u32)> {
        let (mut line, mut column) = (0, 0);
        data.iter()
            .map(|&[dl, ds, length, t, m]| {
                if dl > 0 {
                    line += dl;
                    column = ds;
                } else {
                    column += ds;
                }
                (line, column, length, t, m)
            })
            .collect()
    }
    // The tokens of `text` are in its order, one after the other, each within its line.
    fn well_formed(text: &str, data: &[[u32; 5]], label: &str) {
        let lines: Vec<usize> = text.split('\n').map(|l| l.encode_utf16().count()).collect();
        let mut previous: Option<(u32, u32, u32)> = None;
        for (line, column, length, t, m) in decoded(data) {
            assert!(length > 0 && (t as usize) < TYPES.len() && m < 8, "{label}");
            let width = lines.get(line as usize).copied().expect(label);
            assert!(
                (column + length) as usize <= width,
                "{label}: {line}:{column}"
            );
            if let Some((l, c, n)) = previous {
                assert!(
                    line > l || (line == l && column >= c + n),
                    "{label}: {line}:{column}"
                );
            }
            previous = Some((line, column, length));
        }
    }

    // Every source of the repository, and each cut at a third, at the half and at two thirds
    // of it: its tokens are in order, never over one another, within its lines.
    #[test]
    fn the_tokens_of_any_text_are_in_order_and_apart() {
        let (mut texts, mut count) = (0, 0);
        for path in crate::fmt::tests::sources() {
            let source = std::fs::read_to_string(&path).expect("a source");
            let cut = |at: usize| {
                let mut at = at.min(source.len());
                while !source.is_char_boundary(at) {
                    at -= 1;
                }
                &source[..at]
            };
            let n = source.len();
            for text in [&source[..], cut(n / 3), cut(n / 2), cut(2 * n / 3)] {
                if let Some(module) = Parser::parse_partial(text).0 {
                    let data = tokens(&crate::index::index(&module, None), text);
                    well_formed(text, &data, &path.display().to_string());
                    texts += 1;
                    count += data.len();
                }
            }
        }
        assert!(texts > 1500 && count > 20_000, "{texts} {count}");
    }
}
