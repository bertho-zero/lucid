// `lucidc new NAME [--template …]` (v0.15, step 15d-1): a project to start from, written into a
// new or empty folder. Its sources are the examples of the repository, embedded: a suite builds
// each template and compares its Clarity with `examples/clarity/`, so that they cannot drift. The
// files of a template are the library's (`files`), which the tool `lucid_new` returns on both
// hosts (tools.rs); the command writes them, and an AGENTS.md (`agents`, v0.22, step 22j) for an
// agent that works in the folder, which a tool's agent has from the server already.
#[cfg(feature = "cli")]
use crate::diagnostics::Stage;
#[cfg(feature = "cli")]
use crate::Failure;
#[cfg(feature = "cli")]
use std::fs;
#[cfg(feature = "cli")]
use std::path::Path;

pub const HELP: &str = "Usage: lucidc new NAME [--template token|nft|marketplace|dao]

Writes a project into the folder NAME, new or empty: lucid.json, pinned to this compiler,
with `\"out_dir\": \"contracts\"` and `\"deny_warnings\": true`; the Lucid sources of the
template in src/, which are examples of the compiler; a .gitignore that leaves out build/;
a README; and an AGENTS.md, which tells an agent how to write Lucid with lucidc and indexes
the documentation of this compiler. In NAME, `lucidc build` then writes the Clarity to
contracts/.

Templates:
  token        a SIP-010 fungible token (the default)
  nft          a SIP-009 NFT that its holder can list for sale
  marketplace  that NFT bought with that token
  dao          a DAO that runs proposals, its council and its first proposal

Options:
  --template NAME  the template (default: token)
  -h, --help       print this help";

// A file of a template: its deployment name, for a contract, its path in src/, its text, and the
// path and the text of its test file (v0.20), if it has one.
type File = (
    Option<&'static str>,
    &'static str,
    &'static str,
    Option<(&'static str, &'static str)>,
);
const COIN: File = (
    Some("clarity-coin"),
    "ClarityCoin.luc",
    include_str!("../examples/ClarityCoin.luc"),
    Some((
        "ClarityCoin.test.luc",
        include_str!("../examples/ClarityCoin.test.luc"),
    )),
);
const COLLECTIBLE: File = (
    Some("collectible"),
    "Collectible.luc",
    include_str!("../examples/Collectible.luc"),
    None,
);
const SALE: File = (
    None,
    "types/Sale.luc",
    include_str!("../examples/types/Sale.luc"),
    None,
);
const MARKETPLACE: File = (
    Some("marketplace"),
    "Marketplace.luc",
    include_str!("../examples/Marketplace.luc"),
    None,
);
const DAO: File = (
    Some("dao"),
    "Dao.luc",
    include_str!("../examples/Dao.luc"),
    None,
);
const COUNCIL: File = (
    Some("council"),
    "Council.luc",
    include_str!("../examples/Council.luc"),
    None,
);
const BOOTSTRAP: File = (
    Some("bootstrap"),
    "Bootstrap.luc",
    include_str!("../examples/Bootstrap.luc"),
    None,
);
// The templates: their name, what they hold, their files.
pub const TEMPLATES: &[(&str, &str, &[File])] = &[
    ("token", "a SIP-010 fungible token", &[COIN]),
    (
        "nft",
        "a SIP-009 NFT that its holder can list for sale",
        &[COLLECTIBLE, SALE],
    ),
    (
        "marketplace",
        "an NFT bought with a fungible token",
        &[COIN, COLLECTIBLE, MARKETPLACE, SALE],
    ),
    (
        "dao",
        "a DAO that runs proposals, its council and its first proposal",
        &[DAO, COUNCIL, BOOTSTRAP],
    ),
];

#[cfg(feature = "cli")]
pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let cli = |message: String| Stage::Cli.fail(message);
    let mut folder = None;
    let mut template = "token".to_owned();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--template" => {
                template = args
                    .next()
                    .ok_or_else(|| cli("expected a value for --template".into()))?
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ if folder.is_none() && !arg.starts_with('-') => folder = Some(arg),
            _ => return Err(cli(format!("unknown argument for new `{arg}`"))),
        }
    }
    let folder = folder
        .ok_or_else(|| cli("`lucidc new` takes the folder of the project to write, NAME".into()))?;
    let Some((_, what, _)) = TEMPLATES.iter().find(|(name, ..)| *name == template) else {
        let names: Vec<&str> = TEMPLATES.iter().map(|(name, ..)| *name).collect();
        return Err(cli(format!(
            "unknown template `{template}`: {}",
            names.join(", ")
        )));
    };
    write(Path::new(&folder), &template).map_err(|e| Stage::Cli.fail(format!("{folder}: {e}")))?;
    println!(
        "{folder}: the template {template}, {what}; `lucidc build` in that folder compiles it"
    );
    Ok(())
}

#[cfg(feature = "cli")]
fn write(folder: &Path, template: &str) -> Result<(), String> {
    if folder.exists() {
        let mut entries = fs::read_dir(folder).map_err(|e| e.to_string())?;
        if entries.next().is_some() {
            return Err(
                "the folder is not empty; `lucidc new` writes into a new or empty folder".into(),
            );
        }
    }
    let name = folder
        .canonicalize()
        .ok()
        .or_else(|| std::path::absolute(folder).ok())
        .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "project".into());
    let mut files = files(&name, template)?;
    files.push((AGENTS.to_owned(), agents()));
    for (path, text) in files {
        let path = folder.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

// What an agent working in a project of Lucid needs first, written by `lucidc new` as AGENTS.md,
// which Codex, Cursor, Claude Code and the other agents read in the folder where they start, and
// by the skill of the plugin for Claude Code (editors/claude-code, checked by tests/agents.mjs):
// the instructions of `lucidc mcp`, the command of each of its tools, and the index of the
// documentation of this compiler (`manual::index`). Nothing in it names the project or the
// version, so that the plugin's skill changes with the documentation only.
#[cfg(feature = "cli")]
pub const AGENTS: &str = "AGENTS.md";
#[cfg(feature = "cli")]
pub fn agents() -> String {
    let corpus = crate::manual::Corpus::get();
    let rows: Vec<String> = (crate::tools::commands().into_iter())
        .map(|(tool, command)| format!("| `{tool}` | `{}` |", command.replace('|', "\\|")))
        .collect();
    format!(
        "# Lucid\n\n\
         {instructions}\n\n\
         ## The commands\n\n\
         `lucidc mcp` gives these tools to the client of an agent ({site}). Each \
         is a command of `lucidc` too, run in the folder of `lucid.json`:\n\n\
         | Tool | Command |\n\
         |---|---|\n\
         {rows}\n\n\
         `lucidc build` compiles the project as `lucidc check` does, and writes its Clarity. \
         `--message-format json` gives each diagnostic with its `url`, which `lucidc docs read` \
         takes.\n\n\
         ## The documentation\n\n\
         The pages of the documentation of this compiler, by id, each with the anchors of its \
         sections: `lucidc docs read storage` reads a page, `lucidc docs read storage#maps` a \
         section, and `lucidc docs read` alone the table of contents, with what each page \
         holds.\n\
         {index}",
        instructions = crate::tools::instructions(),
        site = (corpus.page("agents")).map_or(String::new(), |p| corpus.page_url(p)),
        rows = rows.join("\n"),
        index = crate::manual::index(),
    )
}

// The files of the template `template` for the project `name`, by path, lucid.json first: what
// `lucidc new NAME` writes in the folder NAME. An unknown template is refused with the names.
pub fn files(name: &str, template: &str) -> Result<Vec<(String, String)>, String> {
    let Some((_, what, sources)) = TEMPLATES.iter().find(|(t, ..)| *t == template) else {
        let names: Vec<&str> = TEMPLATES.iter().map(|(name, ..)| *name).collect();
        return Err(format!(
            "unknown template `{template}`: {}",
            names.join(", ")
        ));
    };
    let mut out = vec![];
    let contracts: Vec<String> = sources
        .iter()
        .filter_map(|(deployed, path, _, tests)| {
            let tests = tests.map_or(String::new(), |(test, _)| {
                format!(", \"tests\": [\"src/{test}\"]")
            });
            deployed
                .map(|d| format!("    {{ \"name\": \"{d}\", \"source\": \"src/{path}\"{tests} }}"))
        })
        .collect();
    out.push((
        "lucid.json".to_owned(),
        format!(
            "{{\n  \"lucidc\": \"{}\",\n  \"out_dir\": \"contracts\",\n  \"deny_warnings\": true,\n  \
             \"contracts\": [\n{}\n  ]\n}}\n",
            crate::manifest::VERSION,
            contracts.join(",\n")
        ),
    ));
    for (_, path, text, tests) in *sources {
        out.push((format!("src/{path}"), (*text).to_owned()));
        if let Some((test, text)) = tests {
            out.push((format!("src/{test}"), (*text).to_owned()));
        }
    }
    out.push((".gitignore".to_owned(), crate::manifest::IGNORED.to_owned()));
    // The properties of a template that has some (v0.20), and Rendezvous that runs them.
    let tested = sources.iter().any(|f| f.3.is_some());
    let (test, rendezvous) = if tested {
        let v = crate::lower::RENDEZVOUS;
        (
            "lucidc test      # runs the properties and the invariants of src/*.test.luc\n",
            format!(
                "; `lucidc test` runs Rendezvous {v}, which `npm install --save-dev --save-exact \
                 @stacks/rendezvous@{v} @stacks/clarinet-sdk@4.3.0` installs in this folder"
            ),
        )
    } else {
        ("", String::new())
    };
    out.push((
        "README.md".to_owned(),
        format!(
            "# {name}\n\n\
             A Lucid project from the template `{template}` of `lucidc new`: {what}.\n\n\
             ```bash\n\
             lucidc build     # compiles src/ to contracts/, validated by Clarinet\n\
             lucidc check     # the same, writing nothing\n\
             lucidc fmt src   # lays out the sources\n\
             {test}```\n\n\
             `lucidc build` runs Clarinet 4.3.0, which must be in the `PATH`{rendezvous}. Deploying is \
             Clarinet's: `clarinet new .` makes this folder a Clarinet project as well, whose \
             `Clarinet.toml` then lists each file of `contracts/`. The guide of Lucid: \
             https://github.com/bertho-zero/lucid/tree/main/docs.\n"
        ),
    ));
    Ok(out)
}

#[cfg(all(test, feature = "cli"))]
mod tests {
    use super::*;
    use crate::manual::{Corpus, Scope};

    // The AGENTS.md of `lucidc new`: the instructions of `lucidc mcp` as the server gives them,
    // each tool of the server with its command, and each page that a search covers, by its id,
    // with the anchor of each of its sections, in the order of the table of contents; no page
    // about the project. Short enough to be read at each start of an agent: under 8,000 bytes.
    #[test]
    fn agents_md_holds_the_instructions_and_the_index() {
        let text = agents();
        assert!(text.contains(&format!("\n\n{}\n\n", crate::tools::instructions())));
        for (tool, command) in crate::tools::commands() {
            let row = format!("| `{tool}` | `{}` |", command.replace('|', "\\|"));
            assert!(text.contains(&row), "{row}");
        }
        assert_eq!(crate::tools::commands().len(), 7);
        let c = Corpus::get();
        let mut at = 0;
        for (_, pages) in &c.groups {
            for &p in pages {
                let page = &c.pages[p];
                let line = text
                    .lines()
                    .find(|l| l.starts_with(&format!("- `{}` ", page.id)));
                if !Scope::User.covers(page) {
                    assert!(line.is_none(), "{}", page.id);
                    continue;
                }
                let line = line.unwrap_or_else(|| panic!("{} is not in AGENTS.md", page.id));
                let here = text.find(line).unwrap();
                assert!(here > at, "{} is out of order", page.id);
                at = here;
                let anchors: Vec<&str> = line.split(' ').filter(|w| w.starts_with('#')).collect();
                let sections: Vec<String> = (c.sections.iter())
                    .filter(|s| s.page == p && s.level == 2)
                    .filter_map(|s| s.anchor.as_ref().map(|a| format!("#{a}")))
                    .collect();
                assert_eq!(anchors, sections, "{}", page.id);
                for anchor in anchors {
                    let id = format!("{}{anchor}", page.id);
                    assert!(c.section(&id).is_some(), "{id}");
                }
            }
        }
        assert!(!text.contains(crate::manual::VERSION));
        assert!(text.len() < 8_000, "{} bytes", text.len());
    }

    // The command writes AGENTS.md beside the files of the template, which `lucid_new` returns
    // without it.
    #[test]
    fn new_writes_agents_md() {
        let folder = tempfile::tempdir().unwrap();
        let project = folder.path().join("vault");
        write(&project, "dao").unwrap();
        let written = fs::read_to_string(project.join(AGENTS)).unwrap();
        assert_eq!(written, agents());
        let files = files("vault", "dao").unwrap();
        assert!(files.iter().all(|(path, _)| path != AGENTS));
        for (path, text) in files {
            assert_eq!(
                fs::read_to_string(project.join(&path)).unwrap(),
                text,
                "{path}"
            );
        }
    }
}
