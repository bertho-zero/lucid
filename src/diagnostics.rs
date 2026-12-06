// What `lucidc` reports, kept as a structure from the place where a problem is found to the
// place where it is printed: an error or a warning, its message, and where it is in a source.
// Printing is the last step, so that every diagnostic of a run is written in the same format.
//
// The human format is the one of gcc and clang: `file:line:column: error: message`, or
// `warning[name]:` for a warning, then, for a diagnostic that asks for it, the line of the
// source with the range underlined; `lucidc: error: message` for an error without a position in
// a source (the command line, the manifest, a file that cannot be read, Clarinet).
use crate::ast::At;
use std::fmt;
use std::path::{Path, PathBuf};

// An error stops the build. A warning (lint.rs) is shown under its stable name and lets the
// build go on, unless `--deny-warnings` is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Severity {
    Error,
    Warning(&'static str),
}
// A place in a text: the line and the column from 1, the column counting characters (Unicode
// scalar values), and the offset in bytes from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
    pub offset: usize,
}
impl Position {
    // The position of the byte `at` of `src`; beyond its end, the end.
    pub fn of(src: &str, at: At) -> Self {
        let offset = at.min(src.len());
        let before = &src[..offset];
        Self {
            line: before.bytes().filter(|&b| b == b'\n').count() + 1,
            column: before.rsplit('\n').next().unwrap_or("").chars().count() + 1,
            offset,
        }
    }
    // The position of a line and a column, both from 1, as Clarinet gives them in a Clarity
    // text; the offset is found in `src` (its end if the place is not in it).
    pub fn at_line(src: &str, line: usize, column: usize) -> Self {
        let start: usize = src
            .split_inclusive('\n')
            .take(line.saturating_sub(1))
            .map(str::len)
            .sum();
        let rest = src.get(start..).unwrap_or("");
        let within = rest
            .split('\n')
            .next()
            .unwrap_or("")
            .char_indices()
            .nth(column.saturating_sub(1))
            .map_or_else(|| rest.split('\n').next().unwrap_or("").len(), |(i, _)| i);
        Self {
            line,
            column,
            offset: (start + within).min(src.len()),
        }
    }
}
// Where a diagnostic is: a file, a range of its text (`end` excluded), and the line of the
// start, for the excerpt.
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub file: PathBuf,
    pub start: Position,
    pub end: Position,
    pub line_text: String,
}
impl Location {
    // The range `at..end` of the source `src` of `file`. An end before the start is the start.
    pub fn new(file: &Path, src: &str, at: At, end: At) -> Self {
        let start = Position::of(src, at);
        Self {
            file: file.to_owned(),
            start,
            end: Position::of(src, end.max(start.offset)),
            line_text: line_of(src, start.offset).to_owned(),
        }
    }
    // A place that Clarinet gives by its line and column in a Clarity text.
    pub fn at_line(file: &Path, src: &str, line: usize, column: usize) -> Self {
        let start = Position::at_line(src, line, column);
        Self {
            file: file.to_owned(),
            start,
            end: start,
            line_text: line_of(src, start.offset).to_owned(),
        }
    }
}
// The line of `src` that holds the byte `at`, without its newline.
fn line_of(src: &str, at: usize) -> &str {
    let start = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let stop = src[at..].find('\n').map_or(src.len(), |i| at + i);
    &src[start..stop]
}
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    // `None`: an error without a position in a source.
    pub location: Option<Location>,
    // Whether the human format shows the line of the source with the range underlined.
    pub excerpt: bool,
}
impl Diagnostic {
    // An error without a position in a source.
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            location: None,
            excerpt: false,
        }
    }
    // An error or a warning at the range `at..end` of the source `src` of `file`.
    pub fn at(
        file: &Path,
        src: &str,
        (at, end): (At, At),
        severity: Severity,
        message: impl Into<String>,
        excerpt: bool,
    ) -> Self {
        Self {
            severity,
            message: message.into(),
            location: Some(Location::new(file, src, at, end)),
            excerpt,
        }
    }
    // The human format: the first line, then the excerpt if the diagnostic has one. The excerpt
    // underlines the range up to the end of its first line, a tab shown as one space.
    pub fn human(&self) -> String {
        let severity = match self.severity {
            Severity::Error => "error".to_owned(),
            Severity::Warning(name) => format!("warning[{name}]"),
        };
        let Some(l) = &self.location else {
            return format!("lucidc: {severity}: {}", self.message);
        };
        let first = format!(
            "{}:{}:{}: {severity}: {}",
            l.file.display(),
            l.start.line,
            l.start.column,
            self.message
        );
        if !self.excerpt {
            return first;
        }
        let width = if l.end.line == l.start.line {
            l.end.column - l.start.column
        } else {
            l.line_text.chars().count() + 1 - l.start.column
        };
        let gutter = l.start.line.to_string();
        format!(
            "{first}\n {gutter} | {}\n {} | {}{}",
            l.line_text.replace('\t', " "),
            " ".repeat(gutter.len()),
            " ".repeat(l.start.column - 1),
            "^".repeat(width.max(1))
        )
    }
}
// Why `lucidc` stops: one or more diagnostics, the last one an error.
#[derive(Debug, PartialEq)]
pub struct Failure(pub Vec<Diagnostic>);
impl From<Diagnostic> for Failure {
    fn from(diagnostic: Diagnostic) -> Self {
        Self(vec![diagnostic])
    }
}
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Diagnostic::error(message).into()
    }
}
impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Diagnostic::error(message).into()
    }
}
impl fmt::Display for Failure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&render(&self.0))
    }
}
// Diagnostics in the human format, one after the other.
pub fn render(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(Diagnostic::human)
        .collect::<Vec<_>>()
        .join("\n")
}
// Writes diagnostics on the error output.
pub fn print(diagnostics: &[Diagnostic]) {
    if !diagnostics.is_empty() {
        eprintln!("{}", render(diagnostics));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_lines_and_characters_from_1_and_bytes_from_0() {
        let src = "ab\ncé\td\n";
        assert_eq!(
            Position::of(src, 0),
            Position {
                line: 1,
                column: 1,
                offset: 0
            }
        );
        // `é` is two bytes and one character.
        assert_eq!(
            Position::of(src, 6),
            Position {
                line: 2,
                column: 3,
                offset: 6
            }
        );
        assert_eq!(
            Position::of(src, 100),
            Position {
                line: 3,
                column: 1,
                offset: 9
            }
        );
        assert_eq!(Position::at_line(src, 2, 3).offset, 6);
        assert_eq!(Position::at_line(src, 2, 4).offset, 7);
        assert_eq!(Position::at_line(src, 9, 1).offset, 9);
    }
    #[test]
    fn the_human_format_is_the_one_of_gcc() {
        let src = "contract A {\n\tx + 1\n}";
        let file = Path::new("A.luc");
        let plain = Diagnostic::at(file, src, (14, 15), Severity::Error, "unknown", false);
        assert_eq!(plain.human(), "A.luc:2:2: error: unknown");
        let shown = Diagnostic::at(file, src, (14, 19), Severity::Warning("w"), "sum", true);
        assert_eq!(
            shown.human(),
            "A.luc:2:2: warning[w]: sum\n 2 |  x + 1\n   |  ^^^^^"
        );
        // Over several lines: underlined to the end of the first; an empty range gets one caret.
        let long = Diagnostic::at(file, src, (14, 21), Severity::Error, "m", true);
        assert!(long.human().ends_with("\n   |  ^^^^^"), "{}", long.human());
        let empty = Diagnostic::at(file, src, (16, 10), Severity::Error, "m", true);
        assert!(empty.human().ends_with("\n   |    ^"), "{}", empty.human());
        assert_eq!(
            Failure::from("no input file").to_string(),
            "lucidc: error: no input file"
        );
        assert_eq!(
            Failure(vec![plain, Diagnostic::error("refused")]).to_string(),
            "A.luc:2:2: error: unknown\nlucidc: error: refused"
        );
    }
}
