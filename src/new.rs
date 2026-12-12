// `lucidc new NAME [--template …]` (v0.15, step 15d-1): a project to start from, written into a
// new or empty folder. Its sources are the examples of the repository, embedded: a suite builds
// each template and compares its Clarity with `examples/clarity/`, so that they cannot drift.
use crate::diagnostics::Stage;
use crate::Failure;
use std::fs;
use std::path::Path;

pub const HELP: &str = "Usage: lucidc new NAME [--template token|nft|marketplace|dao]

Writes a project into the folder NAME, new or empty: lucid.json, pinned to this compiler,
with `\"out_dir\": \"contracts\"` and `\"deny_warnings\": true`; the Lucid sources of the
template in src/, which are examples of the compiler; a .gitignore that leaves out build/;
and a README. In NAME, `lucidc build` then writes the Clarity to contracts/.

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
    let Some((_, what, files)) = TEMPLATES.iter().find(|(name, ..)| *name == template) else {
        let names: Vec<&str> = TEMPLATES.iter().map(|(name, ..)| *name).collect();
        return Err(cli(format!(
            "unknown template `{template}`: {}",
            names.join(", ")
        )));
    };
    write(Path::new(&folder), &template, what, files)
        .map_err(|e| Stage::Cli.fail(format!("{folder}: {e}")))?;
    println!(
        "{folder}: the template {template}, {what}; `lucidc build` in that folder compiles it"
    );
    Ok(())
}

fn write(folder: &Path, template: &str, what: &str, files: &[File]) -> Result<(), String> {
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
    let put = |path: &str, text: &str| {
        let path = folder.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    let contracts: Vec<String> = files
        .iter()
        .filter_map(|(deployed, path, _, tests)| {
            let tests = tests.map_or(String::new(), |(test, _)| {
                format!(", \"tests\": [\"src/{test}\"]")
            });
            deployed
                .map(|d| format!("    {{ \"name\": \"{d}\", \"source\": \"src/{path}\"{tests} }}"))
        })
        .collect();
    put(
        "lucid.json",
        &format!(
            "{{\n  \"lucidc\": \"{}\",\n  \"out_dir\": \"contracts\",\n  \"deny_warnings\": true,\n  \
             \"contracts\": [\n{}\n  ]\n}}\n",
            crate::project::VERSION,
            contracts.join(",\n")
        ),
    )?;
    for (_, path, text, tests) in files {
        put(&format!("src/{path}"), text)?;
        if let Some((test, text)) = tests {
            put(&format!("src/{test}"), text)?;
        }
    }
    put(".gitignore", crate::manifest::IGNORED)?;
    // The properties of a template that has some (v0.20), and Rendezvous that runs them.
    let tested = files.iter().any(|f| f.3.is_some());
    let (test, rendezvous) = if tested {
        let v = crate::runner::RENDEZVOUS;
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
    put(
        "README.md",
        &format!(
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
    )?;
    Ok(())
}
