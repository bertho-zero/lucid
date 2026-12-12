use super::search::{search, stem};
use super::*;

#[test]
fn every_page_of_docs_is_a_page_or_left_out() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let Some(id) = name.strip_suffix(".md") else {
            continue;
        };
        assert!(
            FILES.iter().any(|f| f.0 == id) || LEFT_OUT.contains(&name.as_str()),
            "docs/{name} is neither a page of src/manual/mod.rs nor left out"
        );
    }
}

#[test]
fn the_index_of_docs_places_every_page() {
    let c = Corpus::get();
    for (p, page) in c.pages.iter().enumerate() {
        assert!(!page.group.is_empty(), "{} has no group", page.id);
        assert!(!page.note.is_empty(), "{} has no note", page.id);
        assert_eq!(
            c.groups.iter().filter(|g| g.1.contains(&p)).count(),
            1,
            "{}",
            page.id
        );
    }
    let titles: Vec<&str> = c.groups.iter().map(|g| g.0.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Start",
            "Guides",
            "The language",
            "Using the compiler",
            "Reference",
            "The project"
        ]
    );
    assert_eq!(
        c.pages[c.page("guide-solidity").unwrap()].route.as_deref(),
        Some("/guides/solidity/")
    );
    assert_eq!(c.pages[c.page("testing").unwrap()].route, None);
}

#[test]
fn ids_are_unique_and_anchors_are_those_of_the_site() {
    let c = Corpus::get();
    let mut ids: Vec<&str> = c.sections.iter().map(|s| s.id.as_str()).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    assert_eq!(
        slug("`@name(\"…\")`: publishing another name"),
        "name-publishing-another-name"
    );
    assert_eq!(
        slug(&inline_text(
            "`contract.caller` is `msg.sender`; `tx.sender` is `tx.origin`"
        )),
        "contractcaller-is-msgsender-txsender-is-txorigin"
    );
    assert_eq!(
        slug("The `_` prefix: a binding ignored on purpose"),
        "the-_-prefix-a-binding-ignored-on-purpose"
    );
    let mut seen = vec![];
    assert_eq!(unique(&mut seen, "a".into()), "a");
    assert_eq!(unique(&mut seen, "a".into()), "a-1");
    assert_eq!(unique(&mut seen, "a".into()), "a-2");
    assert!(c.section("storage#maps").is_some());
    assert!(c.section("warnings#unwrap-panic").is_some());
    assert_eq!(
        c.url(c.section("storage#maps").unwrap()),
        "https://bertho-zero.github.io/lucid/docs/storage/#maps"
    );
}

#[test]
fn every_diagnostic_named_or_coded_has_its_section() {
    let names = crate::lint::WARNINGS
        .iter()
        .map(|w| w.0)
        .chain(crate::lint::RELAYED.iter().copied())
        .chain([
            "arity",
            "default-fields",
            "tuple-fields",
            "fold-initial",
            "empty-element",
            "propagation-always-ok",
            "property",
            "invariant",
        ]);
    for name in names {
        let id = diagnostic_section(name).unwrap_or_else(|| panic!("{name}"));
        assert!(Corpus::get().section(id).is_some(), "{name}: {id}");
        assert!(diagnostic_url(name).unwrap().starts_with(SITE));
    }
    assert_eq!(
        diagnostic_url("unused-binding").unwrap(),
        "https://bertho-zero.github.io/lucid/docs/warnings/#unused-binding"
    );
    assert_eq!(diagnostic_section("syntax"), None);
}

#[test]
fn an_id_finds_its_section_alone() {
    let c = Corpus::get();
    for s in &c.sections {
        let found = search(&s.id, 6, Scope::All);
        assert_eq!(found.found.len(), 1, "{}", s.id);
        assert_eq!(c.sections[found.found[0].section].id, s.id);
    }
}

#[test]
fn nothing_found_gives_the_table_of_contents() {
    assert!(search("", 6, Scope::User).found.is_empty());
    assert!(search("zzqqxx", 6, Scope::User).found.is_empty());
    let json = search::results_json("zzqqxx", 6, Scope::User);
    assert_eq!(json["total"], 0);
    assert!(json["contents"]["groups"].as_array().unwrap().len() >= 5);
    assert!(contents().contains("`storage`, Storage:"));
}

#[test]
fn the_scope_leaves_out_the_pages_about_the_project() {
    let c = Corpus::get();
    let user = search("concordance oracle mutations", 15, Scope::User);
    assert!(user
        .found
        .iter()
        .all(|f| !c.pages[c.sections[f.section].page].project));
    let all = search("concordance oracle mutations", 15, Scope::All);
    assert!(all
        .found
        .iter()
        .any(|f| c.pages[c.sections[f.section].page].id == "verification"));
}

#[test]
fn names_of_clarity_and_solidity_say_their_lucid() {
    let found = search("unwrap!", 6, Scope::User);
    assert_eq!(found.synonyms[0].name, "unwrap!");
    assert_eq!(found.synonyms[0].lucid, "input ?? return thrown");
    let c = Corpus::get();
    assert_eq!(
        c.sections[found.found[0].section].id,
        "errors#leaving-when-a-value-is-absent"
    );
    let found = search("msg.sender", 6, Scope::User);
    assert_eq!(found.synonyms[0].language, "Solidity");
    // A long word misspelt is matched at an edit; a short one is not.
    assert!(!search("invarient", 6, Scope::User).fuzzy.is_empty());
    assert!(search("mapz", 6, Scope::User).fuzzy.is_empty());
}

#[test]
fn identifiers_options_and_words() {
    assert_eq!(stem("maps"), "map");
    assert_eq!(stem("entries"), "entry");
    assert_eq!(stem("storing"), stem("stored"));
    assert_eq!(stem("storage"), stem("store"));
    assert_eq!(stem("making"), stem("make"));
    assert_eq!(stem("formatter"), stem("format"));
    assert_eq!(stem("warnings"), stem("warning"));
    assert_eq!(stem("as_max_len"), "as_max_len");
    let terms = |q: &str| {
        search(q, 1, Scope::User)
            .terms
            .into_iter()
            .map(|t| t.0)
            .collect::<Vec<_>>()
    };
    let t = terms("map-get?");
    for want in ["map_get?", "map_get", "map", "get"] {
        assert!(t.contains(&want.to_owned()), "{want}: {t:?}");
    }
    let t = terms("--deny-warnings");
    for want in ["--deny-warnings", "deny_warnings", "warn"] {
        assert!(t.contains(&want.to_owned()), "{want}: {t:?}");
    }
    assert!(terms("deny-warnings").contains(&"deny_warnings".to_owned()));
    assert!(terms("what does ?? do").contains(&"??".to_owned()));
    assert!(!terms("how do I store a map").contains(&"how".to_owned()));
}

#[test]
fn a_read_gives_markdown_with_ids_for_links() {
    let r = read(Some("errors#error-constants"), 0).unwrap();
    assert!(r.markdown.starts_with("## Error constants"));
    assert!(
        r.markdown.contains("[Guards](control-flow#guards)"),
        "{}",
        r.markdown
    );
    assert!(!r.markdown.contains(".md)"));
    let r = read(Some("errors#forcing-a-value"), 0).unwrap();
    assert_eq!(r.previous.as_deref(), Some("errors#a-default-value"));
    assert_eq!(r.next.as_deref(), Some("errors#what-an-exit-undoes"));
    // A section with its subsections; the head of a page, the whole page.
    let r = read(Some("warnings#the-warnings"), 0).unwrap();
    assert!(r.markdown.contains("### `unwrap-panic`"));
    let r = read(Some("errors"), 0).unwrap();
    assert!(r.markdown.starts_with("# Reporting errors"));
    assert!(r.markdown.contains("## What an exit undoes"));
    // A link out of docs/, on GitHub.
    let r = read(Some("getting-started"), 0).unwrap();
    assert!(!r.markdown.contains("](../"), "{}", r.markdown);
    assert!(
        r.markdown
            .contains("](https://github.com/bertho-zero/lucid/"),
        "{}",
        r.markdown
    );
    let e = read(Some("storage#nothing"), 0).err().unwrap();
    assert!(e.contains("#maps"), "{e}");
    assert!(read(Some("nothing"), 0).is_err());
    assert!(read(None, 0).unwrap().markdown.contains("## The language"));
}

#[test]
fn a_long_page_is_read_in_parts_that_make_it_whole() {
    let id = "testing";
    let mut offset = 0;
    let mut parts = 0;
    let mut texts = vec![];
    loop {
        let r = read(Some(id), offset).unwrap();
        assert!(r.markdown.len() <= READ_LIMIT + 200, "{}", r.markdown.len());
        texts.push(r.markdown);
        parts += 1;
        match r.next_offset {
            Some(next) => {
                assert!(next > offset);
                offset = next;
            }
            None => break,
        }
    }
    assert!(parts > 1);
    // Each part's fences are balanced.
    for t in &texts {
        let fences = t.lines().filter(|l| fence_marker(l).is_some()).count();
        assert_eq!(fences % 2, 0, "{t}");
    }
    assert!(read(Some(id), 7).is_ok());
    assert!(read(Some(id), 10_000_000).is_err());
}

#[test]
fn the_export_holds_every_page_and_section() {
    let e = export();
    let c = Corpus::get();
    assert_eq!(e["schema"], 1);
    assert_eq!(e["type"], "docs-export");
    assert_eq!(e["pages"].as_array().unwrap().len(), c.pages.len());
    assert_eq!(e["sections"].as_array().unwrap().len(), c.sections.len());
    let primitives = &e["pages"][c.page("primitives").unwrap()];
    assert_eq!(primitives["route"], "/reference/primitives/");
    assert!(primitives["markdown"]
        .as_str()
        .unwrap()
        .contains("| `stx.transfer(amount, sender, recipient)` |"));
    assert!(primitives["markdown"]
        .as_str()
        .unwrap()
        .contains("`sequence.map(f, …sequences)`"));
}

#[test]
fn the_export_gives_back_the_same_documentation() {
    let c = Corpus::get();
    let again = from_export(&export()).unwrap();
    let key = |c: &Corpus| -> Vec<(String, usize, usize, usize, u8, Option<String>)> {
        c.sections
            .iter()
            .map(|s| {
                (
                    s.id.clone(),
                    s.start,
                    s.own,
                    s.end,
                    s.level,
                    c.pages[s.page].route.clone(),
                )
            })
            .collect()
    };
    assert_eq!(key(c), key(&again));
    let groups = |c: &Corpus| -> Vec<(String, Vec<String>)> {
        c.groups
            .iter()
            .map(|(t, p)| {
                (
                    t.clone(),
                    p.iter().map(|&p| c.pages[p].id.clone()).collect(),
                )
            })
            .collect()
    };
    assert_eq!(groups(c), groups(&again));
    for (a, b) in c.pages.iter().zip(&again.pages) {
        assert_eq!(
            (&a.title, &a.note, &a.group, a.project),
            (&b.title, &b.note, &b.group, b.project)
        );
    }
    let mut other = export();
    other["version"] = "0.0.0".into();
    assert!(load(&other).unwrap_err().contains("Lucid 0.0.0"));
    assert!(load(&export()).is_ok());
}
