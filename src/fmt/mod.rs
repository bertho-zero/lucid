// The formatter (v0.13, step 13c): one layout for every Lucid source, without options.
//
// It changes only spaces, line breaks and trailing commas. The compiler is not involved:
// `syntax.rs` reads the source again, by the grammar of parser.rs, into a document that
// `doc.rs` lays out in 100 columns. Comments and blank lines are read from the gaps between
// tokens. The rules are documented in docs/formatting.md. Out of the feature `cli` but for its
// command, `cli.rs`: the playground formats a file with it (v0.16, step 16d).
#[cfg(feature = "cli")]
pub mod cli;
mod doc;
mod syntax;
#[cfg(test)]
pub(crate) mod tests;

use crate::ast;
use crate::diagnostics::{Failure, Stage};
use crate::parser::Parser;
use std::path::Path;

#[derive(Debug)]
pub enum Error {
    // The parser of the compiler refuses the source: its errors, the first one that of
    // `Parser::parse`.
    Refused(Vec<ast::Error>),
    // The formatted text failed the check of `format`: nothing is written.
    Internal(String),
}

// The formatted text of `src`. A source that the parser refuses is not formatted. The result is
// checked before it is returned: read again, it has the same tokens, a trailing comma aside, and
// the same comments in the same order, and the parser accepts it. Otherwise the formatter has a
// fault, reported as such, and the source stays as it is.
pub fn format(src: &str) -> Result<String, Error> {
    Parser::parse_all(src).map_err(Error::Refused)?;
    let mut reader = syntax::Reader::new(src).map_err(internal("read the source"))?;
    let document = reader.file().map_err(internal("read the source"))?;
    let out = doc::print(document);
    let mut again = syntax::Reader::new(&out).map_err(internal("read its output"))?;
    again.file().map_err(internal("read its output"))?;
    let before = tokens(&reader.tokens);
    let after = tokens(&again.tokens);
    if before != after {
        let i = before
            .iter()
            .zip(&after)
            .position(|(a, b)| a != b)
            .unwrap_or(before.len().min(after.len()));
        return Err(Error::Internal(format!(
            "the formatted text changes the tokens, from token {i} (`{}` becomes `{}`)",
            before.get(i).unwrap_or(&""),
            after.get(i).unwrap_or(&"")
        )));
    }
    if reader.comments != again.comments {
        return Err(Error::Internal(
            "the formatted text changes the comments".into(),
        ));
    }
    if let Err(e) = Parser::parse(&out) {
        return Err(Error::Internal(format!(
            "the parser refuses the formatted text: {}",
            e.message
        )));
    }
    Ok(out)
}
// The formatted text of a file, or what keeps it from being formatted, as `lucidc fmt` reports
// it: the syntax errors of `lucidc`, each at its range, or a fault of the formatter.
pub fn formatted(path: &Path, src: &str) -> Result<String, Failure> {
    match format(src) {
        Ok(out) => Ok(out),
        Err(Error::Refused(errors)) => Err(crate::syntax(path, src, &errors)),
        Err(Error::Internal(m)) => Err(Stage::Format.fail(format!(
            "{}: the formatter failed ({m}); the file is left as it is. This is a fault of \
             lucidc: please report it with the file",
            path.display()
        ))),
    }
}
fn internal(what: &'static str) -> impl Fn(ast::Error) -> Error {
    move |e| Error::Internal(format!("could not {what}: {} (offset {})", e.message, e.at))
}
// The texts of the tokens, without a comma before a closing bracket: the trailing commas are the
// only tokens the formatter adds or removes.
fn tokens(all: &[(ast::At, ast::At, String)]) -> Vec<&str> {
    let mut out: Vec<&str> = vec![];
    for (_, _, t) in all {
        if matches!(t.as_str(), ")" | "]" | "}") && out.last() == Some(&",") {
            out.pop();
        }
        out.push(t);
    }
    out
}
