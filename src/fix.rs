// `lucidc check --fix` (v0.23, step 23e): the edits that the diagnostics carry, applied to the
// sources, when they are exact; then the check reports what remains (lib.rs, `check`).
//
// An edit is exact when it writes a reference under the Lucid name of the declaration that it
// already names by its Clarity name (ast.rs, `Names::exact`): `` `lastId` `` for the state
// variable `last_id` published as `lastId` by `@name`, `total` for `@name("total") state amount`.
// The Clarity compiled is the one that the reference names, and no declaration is touched, so
// that no published name changes: a function, a parameter, a map, a token, a constant, a trait or
// a contract keeps its name. A name chosen as close, by case or by letters (`totl` for `total`,
// `prnt` for `print`), may be another declaration than the one meant, and is left to the reader.
//
// The stages of Lucid stop a contract at its first error of names, so the edits come in rounds:
// the stages run, their exact edits are written, and the stages run again, until a round writes
// nothing, at most `ROUNDS` times. Clarinet runs once, in the check that follows.
use crate::diagnostics::{Diagnostic, Failure, Location, Stage};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

// The kind of an exact edit, in the report: a reference written under the Lucid name of the
// declaration that it names by its Clarity name. The only kind that `--fix` applies.
pub const LUCID_NAME: &str = "lucid-name";
// What a kind does, in the human report.
fn described(kind: &str, count: usize) -> String {
    let s = if count == 1 { "" } else { "s" };
    match kind {
        LUCID_NAME => format!("{count} name{s} written as declared ({kind})"),
        _ => format!("{count} {kind}"),
    }
}
// The rounds of stages and edits, at most: each round writes at least one edit, the first error of
// names of each contract.
const ROUNDS: usize = 100;

// An edit: the text to write in place of the bytes `start..end` of a file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

// What `--fix` wrote: each file edited, as the diagnostics name it, with the count of its edits
// by kind, in the order of their first edit.
#[derive(Debug, Default, PartialEq)]
pub struct Fixed {
    pub files: Vec<(PathBuf, BTreeMap<&'static str, usize>)>,
}
impl Fixed {
    fn add(&mut self, file: &Path, kind: &'static str, count: usize) {
        let i = match self.files.iter().position(|(f, _)| f == file) {
            Some(i) => i,
            None => {
                self.files.push((file.to_owned(), BTreeMap::new()));
                self.files.len() - 1
            }
        };
        *self.files[i].1.entry(kind).or_default() += count;
    }
}

// The exact edit that a diagnostic carries, and where it stands.
fn exact(d: &Diagnostic) -> Option<(&Location, Edit)> {
    let location = d.location.as_ref()?;
    let text = d.replacement.clone().filter(|_| d.exact)?;
    let edit = Edit {
        start: location.start.offset,
        end: location.end.offset,
        text,
    };
    Some((location, edit))
}

// Whether `edit` still stands where its diagnostic saw it in `src`: in it, on boundaries of
// characters, in the same line, and changing it.
fn stands(src: &str, location: &Location, edit: &Edit) -> bool {
    let Some(written) = src.get(edit.start..edit.end) else {
        return false;
    };
    let start = src[..edit.start].rfind('\n').map_or(0, |i| i + 1);
    let stop = src[edit.start..]
        .find('\n')
        .map_or(src.len(), |i| edit.start + i);
    src[start..stop] == location.line_text && written != edit.text && !written.contains('\n')
}

// `src` with `edits` applied, and the count of the edits applied. Two identical edits are one;
// edits whose ranges overlap are all left out, whichever came first, so that the result does not
// depend on their order.
pub fn apply(src: &str, edits: &[Edit]) -> (String, usize) {
    let mut edits = edits.to_vec();
    edits.sort();
    edits.dedup();
    let overlaps = |a: &Edit, b: &Edit| (a.start < b.end && b.start < a.end) || a.start == b.start;
    let kept: Vec<&Edit> = (edits.iter().enumerate())
        .filter(|(i, e)| {
            !(edits.iter().enumerate()).any(|(j, other)| j != *i && overlaps(e, other))
        })
        .map(|(_, e)| e)
        .collect();
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for edit in &kept {
        out.push_str(&src[at..edit.start]);
        out.push_str(&edit.text);
        at = edit.end;
    }
    out.push_str(&src[at..]);
    (out, kept.len())
}

// Runs `stages` and writes the exact edits of its diagnostics in the files that `editable`
// accepts, round after round, until a round writes nothing. A file is written only if it parses
// before and after its edits. `stages` succeeding, or failing with no exact edit, ends it: what
// remains is for the check to report.
pub fn fix(
    mut stages: impl FnMut() -> Result<(), Failure>,
    editable: impl Fn(&Path) -> bool,
) -> Result<Fixed, Failure> {
    let mut fixed = Fixed::default();
    for _ in 0..ROUNDS {
        let Err(failure) = stages() else {
            break;
        };
        let mut by_file: BTreeMap<&Path, Vec<(&Location, Edit)>> = BTreeMap::new();
        for (location, edit) in failure.0.iter().filter_map(exact) {
            if editable(&location.file) {
                by_file
                    .entry(&location.file)
                    .or_default()
                    .push((location, edit));
            }
        }
        let mut written = false;
        for (file, edits) in by_file {
            let fail = |e: std::io::Error| Stage::Cli.fail(format!("{}: {e}", file.display()));
            let src = fs::read_to_string(file).map_err(fail)?;
            let edits: Vec<Edit> = (edits.into_iter())
                .filter(|(location, edit)| stands(&src, location, edit))
                .map(|(_, edit)| edit)
                .collect();
            let (text, count) = apply(&src, &edits);
            let parses = |text: &str| crate::parser::Parser::parse_all(text).is_ok();
            if count == 0 || text == src || !parses(&src) || !parses(&text) {
                continue;
            }
            crate::fmt::cli::rewrite(file, &text).map_err(fail)?;
            fixed.add(file, LUCID_NAME, count);
            written = true;
        }
        if !written {
            break;
        }
    }
    Ok(fixed)
}

// What `--fix` wrote, on standard output: as one JSON object with `--message-format json`,
// otherwise a line for each file edited, nothing when none is.
pub fn report(fixed: &Fixed) {
    if crate::diagnostics::json() {
        println!("{}", json(fixed));
    } else {
        print!("{}", human(fixed));
    }
}
fn human(fixed: &Fixed) -> String {
    (fixed.files.iter())
        .map(|(file, kinds)| {
            let each: Vec<String> = kinds.iter().map(|(k, n)| described(k, *n)).collect();
            format!("fixed {}: {}\n", file.display(), each.join(", "))
        })
        .collect()
}
fn json(fixed: &Fixed) -> serde_json::Value {
    let files: Vec<serde_json::Value> = (fixed.files.iter())
        .map(|(file, kinds)| {
            serde_json::json!({
                "file": file.display().to_string(),
                "fixes": kinds.values().sum::<usize>(),
                "kinds": kinds,
            })
        })
        .collect();
    serde_json::json!({
        "schema": 1,
        "type": "fix",
        "compiler": crate::manifest::VERSION,
        "files": files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Command, Options};

    fn edit(start: usize, end: usize, text: &str) -> Edit {
        Edit {
            start,
            end,
            text: text.into(),
        }
    }
    // `lucidc check INPUT.luc --fix`, Clarinet apart: what was fixed.
    fn fix_file(input: &Path) -> Fixed {
        let args = [input.display().to_string()];
        let options = crate::file_options(args.into_iter(), crate::Output::Nothing)
            .unwrap()
            .unwrap();
        crate::fix_input(&options).unwrap()
    }
    // `lucidc check --fix` on the project of `manifest`, Clarinet apart.
    fn fix_project(manifest: &Path) -> Fixed {
        let args = ["--manifest".to_owned(), manifest.display().to_string()];
        let options: Options = crate::project::options(args.into_iter(), Command::Check)
            .unwrap()
            .unwrap();
        crate::project::fix(&options).unwrap()
    }
    fn counted(fixed: &Fixed) -> Vec<(PathBuf, usize)> {
        (fixed.files.iter())
            .map(|(file, kinds)| (file.clone(), kinds[LUCID_NAME]))
            .collect()
    }

    // Identical edits are one; edits that overlap are all left out, the others applied, in any
    // order.
    #[test]
    fn overlapping_edits_are_left_out_and_identical_ones_applied_once() {
        let src = "return totl + cnt + amout;";
        let total = edit(7, 11, "total");
        let count = edit(14, 17, "count");
        let amount = edit(20, 25, "amount");
        assert_eq!(
            apply(src, &[amount.clone(), total.clone(), total.clone()]),
            ("return total + cnt + amount;".to_owned(), 2)
        );
        // Two edits of the same range, or of ranges that cross: neither.
        for other in [
            edit(14, 17, "counter"),
            edit(12, 16, "x"),
            edit(16, 16, "y"),
        ] {
            let edits = [total.clone(), count.clone(), other.clone(), amount.clone()];
            assert_eq!(
                apply(src, &edits),
                ("return total + cnt + amount;".to_owned(), 2),
                "{other:?}"
            );
            let mut reversed = edits.to_vec();
            reversed.reverse();
            assert_eq!(apply(src, &edits), apply(src, &reversed));
        }
        // Edits that touch without overlapping are both applied.
        assert_eq!(
            apply("ab", &[edit(0, 1, "x"), edit(1, 2, "y")]),
            ("xy".to_owned(), 2)
        );
    }

    // Each exact edit, the reference written under the Clarity name of a declaration given its
    // Lucid name: a published name between backticks, the Clarity name of a state variable and
    // that of a parameter, both given by `@name`; in rounds, as the stages stop a contract at its
    // first error of names. The declarations do not change, nor the name that is only close to
    // one declared. A second `--fix` changes nothing.
    #[test]
    fn exact_edits_write_references_as_declared_and_a_second_fix_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("Names.luc");
        let declarations = "contract Names {
    @name(\"lastId\") state last_id: uint = 0;
    @name(\"total\") state amount: uint = 0;
    state count: uint = 0;
";
        let src = format!(
            "{declarations}    readonly fn get_last(): uint {{ return `lastId`; }}
    readonly fn get_total(): uint {{ return total + `lastId`; }}
    readonly fn weigh(@name(\"weight\") item_weight: uint): uint {{ return weight; }}
    readonly fn get_count(): uint {{ return cont; }}
}}
"
        );
        fs::write(&input, &src).unwrap();
        assert_eq!(counted(&fix_file(&input)), [(input.clone(), 4)]);
        let fixed = format!(
            "{declarations}    readonly fn get_last(): uint {{ return last_id; }}
    readonly fn get_total(): uint {{ return amount + last_id; }}
    readonly fn weigh(@name(\"weight\") item_weight: uint): uint {{ return item_weight; }}
    readonly fn get_count(): uint {{ return cont; }}
}}
"
        );
        assert_eq!(fs::read_to_string(&input).unwrap(), fixed);
        assert_eq!(fix_file(&input), Fixed::default());
        assert_eq!(fs::read_to_string(&input).unwrap(), fixed);
        // The report.
        let report = Fixed {
            files: vec![(input.clone(), BTreeMap::from([(LUCID_NAME, 4)]))],
        };
        assert_eq!(
            human(&report),
            format!(
                "fixed {}: 4 names written as declared (lucid-name)\n",
                input.display()
            )
        );
        assert_eq!(
            json(&report),
            serde_json::json!({"schema": 1, "type": "fix", "compiler": crate::manifest::VERSION,
                "files": [{"file": input.display().to_string(), "fixes": 4, "kinds": {"lucid-name": 4}}]})
        );
    }

    // A name close to a declaration, by letters or by case, is not an exact edit: a public
    // function, a constant or a function of the standard library, each stays as written, and
    // the file too.
    #[test]
    fn a_close_name_is_left_as_written() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("Close.luc");
        for body in [
            "public fn transfer(amount: uint): Result<bool, uint> { return ok(true); }
    public fn send(): Result<bool, uint> { return tranfer(1); }",
            "const ERR_OWNER = err(1);
    public fn f(): Result<bool, uint> { require(false, Err_Owner); return ok(true); }",
            "public fn f(): Result<bool, uint> { prnt(1); return ok(true); }",
            "state total: uint = 0;
    readonly fn f(): uint { return Total; }",
        ] {
            let src = format!("contract Close {{\n    {body}\n}}\n");
            fs::write(&input, &src).unwrap();
            assert_eq!(fix_file(&input), Fixed::default(), "{body}");
            assert_eq!(fs::read_to_string(&input).unwrap(), src);
        }
    }

    // In a project: the sources of its contracts, not a contract deployed at an id, nor a source
    // in deps/ or out of the folder of the manifest. A file that does not parse keeps every
    // file of the project as it is.
    #[test]
    fn a_project_edits_its_own_sources_only_and_none_while_one_does_not_parse() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        for folder in ["src", "deps"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let contract = |name: &str| {
            format!(
                "contract {name} {{
    @name(\"total\") state amount: uint = 0;
    readonly fn get_total(): uint {{ return total; }}
}}
"
            )
        };
        let files = [
            ("src/Main.luc", "Main"),
            ("deps/Vault.luc", "Vault"),
            ("deps/Local.luc", "Local"),
            ("Outside.luc", "Outside"),
        ];
        for (path, name) in files {
            let file = match path {
                "Outside.luc" => dir.path().join(path),
                _ => root.join(path),
            };
            fs::write(file, contract(name)).unwrap();
        }
        let manifest = root.join("lucid.json");
        fs::write(
            &manifest,
            "{\"contracts\": [
                {\"name\": \"main\", \"source\": \"src/Main.luc\"},
                {\"name\": \"SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.vault\", \"source\": \"deps/Vault.luc\"},
                {\"name\": \"local\", \"source\": \"deps/Local.luc\"},
                {\"name\": \"outside\", \"source\": \"../Outside.luc\"}
            ]}",
        )
        .unwrap();
        let main = root.join("src/Main.luc");
        let fixed = fix_project(&manifest);
        assert_eq!(fixed.files.len(), 1, "{fixed:?}");
        assert_eq!(
            fixed.files[0].0.canonicalize().unwrap(),
            main.canonicalize().unwrap()
        );
        assert_eq!(
            fs::read_to_string(&main).unwrap(),
            contract("Main").replace("return total;", "return amount;")
        );
        for (path, name) in &files[1..3] {
            assert_eq!(fs::read_to_string(root.join(path)).unwrap(), contract(name));
        }
        assert_eq!(
            fs::read_to_string(dir.path().join("Outside.luc")).unwrap(),
            contract("Outside")
        );
        assert_eq!(fix_project(&manifest), Fixed::default());
        // A source that does not parse: nothing is edited, in it or elsewhere.
        fs::write(&main, contract("Main")).unwrap();
        let broken = "contract Local {\n    readonly fn f(): uint { return `total`\n}\n";
        fs::write(root.join("deps/Local.luc"), broken).unwrap();
        let manifest_text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            manifest_text.replace("deps/Local.luc", "src/Main2.luc"),
        )
        .unwrap();
        fs::write(root.join("src/Main2.luc"), broken.replace("Local", "Main2")).unwrap();
        assert_eq!(fix_project(&manifest), Fixed::default());
        assert_eq!(fs::read_to_string(&main).unwrap(), contract("Main"));
        assert_eq!(
            fs::read_to_string(root.join("src/Main2.luc")).unwrap(),
            broken.replace("Local", "Main2")
        );
        // And alone, given on the command line.
        let alone = root.join("src/Main2.luc");
        assert_eq!(fix_file(&alone), Fixed::default());
        assert_eq!(
            fs::read_to_string(&alone).unwrap(),
            broken.replace("Local", "Main2")
        );
    }
}
