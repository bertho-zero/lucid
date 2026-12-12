// `lucidc docs`: the documentation of Lucid, searched and read from the compiler, for the
// version it is; `export` gives it to the site.
use super::search::{self, LIMIT, MAX_LIMIT};
use super::{Corpus, Scope, VERSION};
use crate::diagnostics::{self, Failure, Stage};

pub const HELP: &str =
    "Usage: lucidc docs search QUERY… [--limit N] [--scope user|all] [--message-format human|json]
       lucidc docs read [ID] [--offset N] [--message-format human|json]
       lucidc docs export

Searches and reads the documentation of Lucid, the pages of its site for this version of the
compiler, which holds them; `lucidc doc` writes the reference of your own contracts instead.

`search` ranks the sections of the pages for QUERY: words, a name of Clarity or Solidity
(`unwrap!`, `msg.sender`), an operator (`??`), an option (`--deny-warnings`). It gives each
with its id, the first three in full and the others with one line, and the Lucid of a Clarity
or Solidity name that QUERY holds. A QUERY that is an id gives that section; an empty QUERY,
or one that matches nothing, the table of contents.
`read` writes the table of contents, a page (`storage`) or a section with its subsections
(`storage#maps`), in Markdown, its links to other pages written as ids; ID also takes an
address of the site, as a diagnostic's `url` gives it. Past about 6,000 tokens, it stops and
says the --offset that continues.
`export` writes every page and every section as one JSON object, for the site.

Options:
  --limit N         how many sections `search` gives: 6 by default, at most 15
  --scope SCOPE     user (the default): the pages for writing, building and auditing a
                    contract; all: also those about the project, how Lucid is verified, the
                    mainnet imported, its tests and the migration notes
  --offset N        where `read` continues, as the previous `read` said
  --message-format FORMAT
                    human (the default): Markdown; or json: one JSON object on standard
                    output, and a diagnostic as one JSON object on standard error
  -h, --help        print this help";

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let command = args.next();
    let mut words = vec![];
    let mut limit = LIMIT;
    let mut scope = Scope::User;
    let mut offset = 0;
    let mut json = false;
    let mut given = vec![];
    while let Some(arg) = args.next() {
        // After `--`, every argument is a word of the query.
        if arg == "--" {
            words.extend(args.by_ref());
            break;
        }
        let mut value = || {
            args.next()
                .ok_or_else(|| cli(format!("expected a value for {arg}")))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--limit" => {
                limit = value()?
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=MAX_LIMIT).contains(n))
                    .ok_or_else(|| cli(format!("--limit takes a number from 1 to {MAX_LIMIT}")))?;
                given.push("--limit");
            }
            "--scope" => {
                scope = Scope::parse(&value()?).map_err(cli)?;
                given.push("--scope");
            }
            "--offset" => {
                offset = value()?.parse::<usize>().map_err(|_| {
                    cli("--offset takes a number, as `lucidc docs read` gives it".into())
                })?;
                given.push("--offset");
            }
            // Read before the other arguments too (`message_format`).
            "--message-format" => {
                json =
                    diagnostics::Format::parse(&value()?).map_err(cli)? == diagnostics::Format::Json
            }
            // An option of another command is a word of a query: `--deny-warnings`.
            _ => words.push(arg),
        }
    }
    let refuse = |command: &str, allowed: &[&str]| match given.iter().find(|o| !allowed.contains(o))
    {
        Some(o) => Err(cli(format!(
            "{o} is an option of another command than `lucidc docs {command}`"
        ))),
        None => Ok(()),
    };
    match command.as_deref() {
        Some("-h" | "--help") => {
            println!("{HELP}");
            Ok(())
        }
        Some("search") => {
            refuse("search", &["--limit", "--scope"])?;
            let query = words.join(" ");
            if json {
                println!("{}", search::results_json(&query, limit, scope));
            } else {
                print!("{}", human_search(&query, limit, scope));
            }
            Ok(())
        }
        Some("read") => {
            refuse("read", &["--offset"])?;
            if let Some(o) = words.iter().find(|w| w.starts_with('-') && w.len() > 1) {
                return Err(cli(format!("unknown option `{o}`")));
            }
            if words.len() > 1 {
                return Err(cli(format!("`lucidc docs read` reads one page or section; `lucidc docs search {}` searches", words.join(" "))));
            }
            // An address of the site, a diagnostic's `url`, read as the id of its section.
            let id = words.first().map(|w| {
                let url = w.starts_with("https://") || w.starts_with("http://");
                url.then(|| super::id_of_url(w)).flatten().unwrap_or_else(|| w.clone())
            });
            let reading = super::read(id.as_deref(), offset).map_err(cli)?;
            if json {
                println!("{}", super::reading_json(&reading));
            } else {
                print!("{}", human_reading(&reading));
            }
            Ok(())
        }
        Some("export") => {
            refuse("export", &[])?;
            if let Some(w) = words.first() {
                return Err(cli(format!("`lucidc docs export` takes no argument: `{w}`")));
            }
            println!("{}", super::export());
            Ok(())
        }
        Some(other) => Err(cli(format!("unknown command `lucidc docs {other}`: `search`, `read` or `export` (see `lucidc docs --help`)"))),
        None => Err(cli("`lucidc docs` takes a command: `search`, `read` or `export` (see `lucidc docs --help`)".into())),
    }
}

// The results in Markdown: a line for the query, the Lucid of the names it holds, the first
// sections in full, the others with their best line.
pub fn human_search(query: &str, limit: usize, scope: Scope) -> String {
    let corpus = Corpus::get();
    let results = search::search(query, limit, scope);
    if results.found.is_empty() {
        let said = if query.trim().is_empty() {
            "No query".to_owned()
        } else {
            format!("Nothing matches \"{}\"", query.trim())
        };
        return format!("{said}: the table of contents.\n\n{}", super::contents());
    }
    let mut out = format!(
        "Lucid {VERSION} docs: {} of {} sections for \"{}\"{}.\n",
        results.found.len(),
        results.total,
        query.trim(),
        if scope == Scope::All {
            ", all pages"
        } else {
            ""
        }
    );
    for s in &results.synonyms {
        let forms: Vec<String> = super::lucid_forms(&s.lucid)
            .iter()
            .map(|f| format!("`{f}`"))
            .collect();
        out.push_str(&format!(
            "{} `{}` is written {} in Lucid.\n",
            s.language,
            s.name,
            forms.join(" or ")
        ));
    }
    for (rank, f) in results.found.iter().enumerate() {
        let s = &corpus.sections[f.section];
        let tokens = super::tokens(corpus.own_text(f.section));
        out.push_str(&format!(
            "\n{}. {} — {} (~{tokens} tokens)\n   {}\n",
            rank + 1,
            s.id,
            corpus.path(f.section).join(" › "),
            corpus.url(f.section)
        ));
        if rank < search::FULL {
            let (markdown, more) = search::full(f.section);
            out.push_str(&format!("\n{markdown}\n"));
            if more {
                out.push_str(&format!("\n… the rest: `lucidc docs read {}`\n", s.id));
            }
        } else {
            out.push_str(&format!(
                "   {}\n",
                search::snippet(f.section, &results.terms)
            ));
        }
    }
    out.push_str("\nRead a section or its page with `lucidc docs read ID`.\n");
    out
}

fn human_reading(r: &super::Reading) -> String {
    let Some(id) = &r.id else {
        return r.markdown.clone();
    };
    let mut out = format!(
        "{id} — {}\n{} · Lucid {VERSION} · ~{} tokens{}\nA link to another page is its id, which `lucidc docs read` takes.\n\n",
        r.path.join(" › "),
        r.url,
        r.tokens,
        if r.offset > 0 { format!(" · from byte {}", r.offset) } else { String::new() }
    );
    out.push_str(r.markdown.trim_end());
    out.push('\n');
    if let Some(next) = r.next_offset {
        out.push_str(&format!(
            "\n… continued by `lucidc docs read {id} --offset {next}`\n"
        ));
    }
    let around: Vec<String> = [("Previous", &r.previous), ("Next", &r.next)]
        .iter()
        .filter_map(|(what, id)| id.as_ref().map(|id| format!("{what}: {id}")))
        .collect();
    if !around.is_empty() {
        out.push_str(&format!("\n{}\n", around.join(" · ")));
    }
    out
}
