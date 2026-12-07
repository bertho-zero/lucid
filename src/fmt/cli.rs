// `lucidc fmt`: formats files in place, the `.luc` files of folders, standard input, or the
// sources of a project; `--check` writes nothing and reports each file that is not formatted.
use super::{format, Error};
use crate::ast::Module;
use crate::diagnostics::{Diagnostic, Failure, Severity, Stage};
use crate::parser::Parser;
use std::{
    collections::HashSet,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub const HELP: &str = "Usage: lucidc fmt [FILE.luc… | FOLDER… | -] [--check] [--exclude PATH]…
                 [--manifest lucid.json] [--message-format human|json]

Formats Lucid sources in the one layout of Lucid, which has no options: four spaces, 100
columns, comments and blank lines kept. Only spaces, line breaks and trailing commas change, so
the compiler reads the same tokens and produces the same Clarity. A file is rewritten in place
when it changes, and left untouched otherwise; a file that the parser refuses is not
formatted, and its error is reported.

A folder stands for the `.luc` files below it, at any depth, but in hidden folders and in
`node_modules`. Without a file, formats the project of the manifest: the sources of its
`contracts` and the files they import. `-` reads a source on standard input and writes it
formatted on standard output, for an editor.

Options:
  --check          write nothing, and fail if a file is not formatted, at its first line that
                   differs: for continuous integration
  --exclude PATH   leave out this file or the files of this folder, written as the files
                   given (relative to the current folder); `*` in it stands for any part of
                   a name: `tests/*/invalid`. Can be repeated
  --manifest PATH  the manifest of the project to format, without a file (default:
                   lucid.json)
  --message-format FORMAT
                   human (the default), or json: each diagnostic as one JSON object per
                   line, on standard error
  -h, --help       print this help

The rules are in docs/formatting.md.";

// What to format: files, standard input, or the project of a manifest.
enum Input {
    Files(Vec<PathBuf>),
    Stdin,
    Project(PathBuf, bool),
}

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let mut check = false;
    let mut manifest = None;
    let mut files = vec![];
    let mut excluded = vec![];
    let mut stdin = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--exclude" => {
                let path = args
                    .next()
                    .ok_or_else(|| Stage::Cli.fail("expected a value for --exclude"))?;
                excluded.push(path);
            }
            "--manifest" => {
                let path = args
                    .next()
                    .ok_or_else(|| Stage::Cli.fail("expected a value for --manifest"))?;
                manifest = Some(PathBuf::from(path));
            }
            // Read before the other arguments (main.rs, `message_format`).
            "--message-format" => {
                args.next();
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "-" => stdin = true,
            _ if arg.starts_with('-') => {
                return Err(Stage::Cli.fail(format!("unknown argument for fmt `{arg}`")))
            }
            _ => files.push(PathBuf::from(arg)),
        }
    }
    let input = match (stdin, files.is_empty(), manifest) {
        (true, true, None) => Input::Stdin,
        (true, ..) => {
            return Err(Stage::Cli
                .fail("`-` reads standard input: give it alone, without a file or --manifest"))
        }
        (false, false, Some(_)) => {
            return Err(Stage::Cli
                .fail("--manifest formats the sources of a project: give it without a file"))
        }
        (false, false, None) => Input::Files(files),
        (false, true, Some(path)) => Input::Project(path, true),
        (false, true, None) => Input::Project(PathBuf::from("lucid.json"), false),
    };
    // Where the files come from: the command line, or the manifest and the imports.
    let setup = match input {
        Input::Project(..) => Stage::Project,
        _ => Stage::Cli,
    };
    let files = match input {
        Input::Stdin => return standard_input(check),
        Input::Files(paths) => {
            let mut files = vec![];
            for path in paths {
                if path.is_dir() {
                    walk(&path, &mut files)
                        .map_err(|e| Stage::Cli.fail(format!("{}: {e}", path.display())))?;
                } else {
                    files.push(path);
                }
            }
            files
        }
        Input::Project(path, given) => {
            if !given && !path.exists() {
                return Err(Stage::Cli.fail(
                    "no file to format: give FILE.luc… or `-`, or run `lucidc fmt` in the \
                     folder of a project (lucid.json)",
                ));
            }
            project(&path)?
        }
    };
    let mut seen = HashSet::new();
    let files = files
        .into_iter()
        .filter(|f| !excluded.iter().any(|pattern| excludes(pattern, f)))
        .filter(|f| seen.insert(identity(f)));
    let mut diagnostics = vec![];
    let mut unformatted = 0;
    for path in files {
        let src = match fs::read_to_string(&path) {
            Ok(src) => src,
            Err(e) => {
                diagnostics.push(Diagnostic::error(setup, format!("{}: {e}", path.display())));
                continue;
            }
        };
        let out = match formatted(&path, &src) {
            Ok(out) => out,
            Err(failure) => {
                diagnostics.extend(failure.0);
                continue;
            }
        };
        if out == src {
            continue;
        }
        if check {
            unformatted += 1;
            diagnostics.push(difference(&path, &src, &out));
        } else if let Err(e) = rewrite(&path, &out) {
            diagnostics.push(Diagnostic::error(setup, format!("{}: {e}", path.display())));
        }
    }
    if unformatted > 0 {
        diagnostics.push(Diagnostic::error(
            Stage::Check,
            if unformatted == 1 {
                "1 file is not formatted: `lucidc fmt` rewrites it".to_owned()
            } else {
                format!("{unformatted} files are not formatted: `lucidc fmt` rewrites them")
            },
        ));
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(Failure(diagnostics))
    }
}
// The formatted text of a file, or what keeps it from being formatted.
fn formatted(path: &Path, src: &str) -> Result<String, Failure> {
    match format(src) {
        Ok(out) => Ok(out),
        Err(Error::Refused(e)) => Err(crate::failure(Stage::Syntax, path, src, &e)),
        Err(Error::Internal(m)) => Err(Stage::Format.fail(format!(
            "{}: the formatter failed ({m}); the file is left as it is. This is a fault of \
             lucidc: please report it with the file",
            path.display()
        ))),
    }
}
// A source read on standard input, written formatted on standard output; with `check`, nothing
// is written.
fn standard_input(check: bool) -> Result<(), Failure> {
    let mut src = String::new();
    io::stdin()
        .read_to_string(&mut src)
        .map_err(|e| Stage::Cli.fail(format!("standard input: {e}")))?;
    let path = Path::new("<stdin>");
    let out = formatted(path, &src)?;
    if check {
        if out != src {
            return Err(difference(path, &src, &out).into());
        }
        return Ok(());
    }
    io::stdout()
        .lock()
        .write_all(out.as_bytes())
        .map_err(|e| Stage::Cli.fail(format!("standard output: {e}")))
}
// The error of `--check` for a file that is not formatted: at the first line that differs,
// underlined to its end.
fn difference(path: &Path, src: &str, out: &str) -> Diagnostic {
    let mut at = src
        .bytes()
        .zip(out.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !src.is_char_boundary(at) {
        at -= 1;
    }
    let start = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = src[start..].find('\n').map_or(src.len(), |i| start + i);
    Diagnostic::at(
        path,
        src,
        (start, end),
        Severity::Error,
        Stage::Check,
        "not formatted from this line on: `lucidc fmt` rewrites it",
    )
}
// The text replaces the file, all at once: written beside it with its permissions, then moved
// over it. A link is followed: the file it names is rewritten, the link stays.
fn rewrite(path: &Path, text: &str) -> io::Result<()> {
    let target = fs::canonicalize(path)?;
    let permissions = fs::metadata(&target)?.permissions();
    let folder = target.parent().unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(text.as_bytes())?;
    fs::set_permissions(file.path(), permissions)?;
    file.persist(&target).map_err(|e| e.error)?;
    Ok(())
}
// The sources of a project: the contracts of its manifest, then the files they import, and those
// that these import, each once.
fn project(manifest: &Path) -> Result<Vec<PathBuf>, Failure> {
    let mut files = crate::project::sources(manifest)?;
    let mut seen: HashSet<PathBuf> = files.iter().map(|f| identity(f)).collect();
    let mut i = 0;
    while i < files.len() {
        // A file that does not parse is reported when it is formatted; its imports are unknown.
        let imports = fs::read_to_string(&files[i])
            .ok()
            .and_then(|src| Parser::parse(&src).ok())
            .map_or(vec![], |module| imported(&files[i], &module));
        for file in imports {
            if seen.insert(identity(&file)) {
                files.push(file);
            }
        }
        i += 1;
    }
    Ok(files)
}
// The files that a source imports, from its folder.
fn imported(path: &Path, module: &Module) -> Vec<PathBuf> {
    let folder = path.parent().unwrap_or(Path::new(""));
    module
        .imports
        .iter()
        .filter_map(|import| match &import.from {
            crate::ast::Source::File(_, file) => Some(crate::modules::joined(folder, file)),
            crate::ast::Source::Contract(_) => None,
        })
        .collect()
}
// The `.luc` files below a folder, in the order of their names, but those of hidden folders and
// of `node_modules`. A link to a folder is not followed.
fn walk(folder: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if !name.starts_with('.') && name != "node_modules" {
                walk(&path, out)?;
            }
        } else if name.ends_with(".luc") {
            out.push(path);
        }
    }
    Ok(())
}
// Whether `--exclude pattern` leaves out `path`: the pattern names it or one of its folders,
// component by component, `*` standing for any part of a name; `.` components are ignored.
fn excludes(pattern: &str, path: &Path) -> bool {
    let parts = |p: &Path| -> Vec<String> {
        p.components()
            .filter(|c| !matches!(c, std::path::Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let pattern = parts(Path::new(pattern));
    let path = parts(path);
    !pattern.is_empty()
        && pattern.len() <= path.len()
        && pattern.iter().zip(&path).all(|(p, n)| matches(p, n))
}
// Whether `name` matches `pattern`, where `*` stands for any run of characters.
fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, rest)) => {
            let Some(tail) = name.strip_prefix(head) else {
                return false;
            };
            (0..=tail.len())
                .filter(|&i| tail.is_char_boundary(i))
                .any(|i| matches(rest, &tail[i..]))
        }
    }
}
// A file, whatever the path that names it.
fn identity(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_exclusion_names_a_file_or_a_folder_with_stars_for_parts_of_names() {
        for (pattern, name, expected) in [
            ("invalid", "invalid", true),
            ("*", "anything", true),
            ("inv*", "invalid", true),
            ("*lid", "invalid", true),
            ("in*l*d", "invalid", true),
            ("in*x", "invalid", false),
            ("invalid", "invalids", false),
            ("*é", "café", true),
        ] {
            assert_eq!(matches(pattern, name), expected, "{pattern} {name}");
        }
        let path = Path::new("tests/typing/invalid/a.luc");
        assert!(excludes("tests/*/invalid", path));
        assert!(excludes("./tests/typing", path));
        assert!(excludes("tests/typing/invalid/a.luc", path));
        assert!(!excludes("tests/*/valid", path));
        assert!(!excludes("typing", path));
        assert!(!excludes("tests/typing/invalid/a.luc/more", path));
        assert!(!excludes("", path));
    }
}
