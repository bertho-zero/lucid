// The documentation of Lucid, embedded in the compiler so that it is the one of its version:
// the pages of docs/ that the site publishes, those about the project, and the table of the
// Clarity primitives generated from src/primitives.json. Each page is cut into sections at its
// headings, `##` and `###`, whose ids are the anchors of the site, `storage#maps`; `lucidc docs`
// searches them (search.rs) and reads them, and the playground's module does the same
// (playground.rs), so that the site ranks as the compiler does. `lucidc docs export` gives them
// to the site, which writes its Markdown pages and llms.txt from them.
#[cfg(feature = "cli")]
pub mod cli;
pub mod search;

use serde_json::{json, Value};
use std::sync::OnceLock;

// Where the site is, and the repository that a link to another file names.
pub const SITE: &str = "https://bertho-zero.github.io/lucid/";
const GITHUB: &str = "https://github.com/bertho-zero/lucid";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
// About 6,000 tokens, at 4 bytes a token: where `read` stops and says how to continue.
pub const READ_LIMIT: usize = 24_000;

// The pages, by their file in docs/, in no order: the index of docs/ gives the order and the
// groups. `true` for a page about the project, which a search leaves out unless asked. The
// command line holds them; the playground's module, which its users rarely search, is given them
// by the page, from `lucidc docs export` (`load`).
#[cfg(feature = "cli")]
static FILES: &[(&str, &str, bool)] = &[
    (
        "getting-started",
        include_str!("../../docs/getting-started.md"),
        false,
    ),
    ("tour", include_str!("../../docs/tour.md"), false),
    (
        "guide-solidity",
        include_str!("../../docs/guide-solidity.md"),
        false,
    ),
    (
        "guide-clarity",
        include_str!("../../docs/guide-clarity.md"),
        false,
    ),
    (
        "guide-testing",
        include_str!("../../docs/guide-testing.md"),
        false,
    ),
    (
        "guide-audit",
        include_str!("../../docs/guide-audit.md"),
        false,
    ),
    ("contracts", include_str!("../../docs/contracts.md"), false),
    ("types", include_str!("../../docs/types.md"), false),
    ("storage", include_str!("../../docs/storage.md"), false),
    ("errors", include_str!("../../docs/errors.md"), false),
    (
        "control-flow",
        include_str!("../../docs/control-flow.md"),
        false,
    ),
    ("lists", include_str!("../../docs/lists.md"), false),
    ("assets", include_str!("../../docs/assets.md"), false),
    ("imports", include_str!("../../docs/imports.md"), false),
    ("naming", include_str!("../../docs/naming.md"), false),
    (
        "documentation",
        include_str!("../../docs/documentation.md"),
        false,
    ),
    (
        "properties",
        include_str!("../../docs/properties.md"),
        false,
    ),
    ("project", include_str!("../../docs/project.md"), false),
    ("import", include_str!("../../docs/import.md"), false),
    (
        "formatting",
        include_str!("../../docs/formatting.md"),
        false,
    ),
    ("editors", include_str!("../../docs/editors.md"), false),
    ("agents", include_str!("../../docs/agents.md"), false),
    ("testnet", include_str!("../../docs/testnet.md"), false),
    ("stdlib", include_str!("../../docs/stdlib.md"), false),
    ("warnings", include_str!("../../docs/warnings.md"), false),
    (
        "verification",
        include_str!("../../docs/verification.md"),
        true,
    ),
    ("mainnet", include_str!("../../docs/mainnet.md"), true),
    ("testing", include_str!("../../docs/testing.md"), true),
    ("migration", include_str!("../../docs/migration.md"), true),
];
// The index of docs/: its groups and the line that says what each page holds.
#[cfg(feature = "cli")]
static INDEX: &str = include_str!("../../docs/README.md");
// The files of docs/ that are not pages here: the index, which the table of contents replaces,
// and the list of the examples, which the site shows as its own page.
#[cfg(test)]
const LEFT_OUT: &[&str] = &["README.md", "examples.md"];
// The pages that the site does not build, on GitHub, and the group of the table of contents
// that holds them with the other pages about the project.
const UNPUBLISHED: &[&str] = &["testing", "migration"];
const PROJECT_GROUP: &str = "The project";
// The page generated from the registry of the compiler, in the group Reference after this page.
const PRIMITIVES: &str = "primitives";
const PRIMITIVES_AFTER: &str = "stdlib";

// Which pages a search covers: those for writing, building and auditing a contract, or all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    User,
    All,
}
impl Scope {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "user" => Ok(Self::User),
            "all" => Ok(Self::All),
            _ => Err(format!("unknown scope `{value}`: `user` or `all`")),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::All => "all",
        }
    }
    pub fn covers(self, page: &Page) -> bool {
        self == Self::All || !page.project
    }
}

pub struct Page {
    pub id: String,
    pub title: String,
    // The Markdown, without the HTML comments that only the tests read.
    pub text: String,
    // Its route on the site, `/docs/storage/`, or `None` for a page that the site leaves out.
    pub route: Option<String>,
    pub project: bool,
    pub group: String,
    pub note: String,
}
pub struct Section {
    pub id: String,
    pub page: usize,
    // 1 for the head of a page, before its first `##`; 2 and 3 for `##` and `###`.
    pub level: u8,
    pub title: String,
    pub anchor: Option<String>,
    // Its bytes in the text of its page: from its heading to the next heading (`own`), the part
    // that a search ranks, and to the next heading of its level or above (`end`), what `read`
    // gives.
    pub start: usize,
    pub own: usize,
    pub end: usize,
}
pub struct Corpus {
    pub pages: Vec<Page>,
    pub sections: Vec<Section>,
    // The groups of the table of contents, in order, with their pages.
    pub groups: Vec<(String, Vec<usize>)>,
}
static CORPUS: OnceLock<Corpus> = OnceLock::new();
impl Corpus {
    // The documentation: the pages that the compiler holds, or, in the playground's module, those
    // it was given (`load`), which it must have been first (`loaded`).
    pub fn get() -> &'static Corpus {
        #[cfg(feature = "cli")]
        return CORPUS.get_or_init(build);
        #[cfg(not(feature = "cli"))]
        CORPUS.get().expect("the documentation, loaded first")
    }
    pub fn page(&self, id: &str) -> Option<usize> {
        self.pages.iter().position(|p| p.id == id)
    }
    pub fn section(&self, id: &str) -> Option<usize> {
        self.sections.iter().position(|s| s.id == id)
    }
    // The heading path of a section: its page, then its `##` and `###`.
    pub fn path(&self, s: usize) -> Vec<String> {
        let section = &self.sections[s];
        let mut path = vec![self.pages[section.page].title.clone()];
        if section.level == 3 {
            if let Some(parent) = self.sections[..s]
                .iter()
                .rev()
                .take_while(|p| p.page == section.page)
                .find(|p| p.level == 2)
            {
                path.push(parent.title.clone());
            }
        }
        if section.level > 1 {
            path.push(section.title.clone());
        }
        path
    }
    // The address of a section on the site, or on GitHub for a page that the site leaves out.
    pub fn url(&self, s: usize) -> String {
        let section = &self.sections[s];
        let base = self.page_url(section.page);
        match &section.anchor {
            Some(anchor) => format!("{base}#{anchor}"),
            None => base,
        }
    }
    pub fn page_url(&self, p: usize) -> String {
        let page = &self.pages[p];
        match &page.route {
            Some(route) => format!("{}{}", SITE.trim_end_matches('/'), route),
            None => format!("{GITHUB}/blob/{}/docs/{}.md", git_ref(), page.id),
        }
    }
    // The Markdown of a section as a search ranks it, without its subsections.
    pub fn own_text(&self, s: usize) -> &str {
        let section = &self.sections[s];
        &self.pages[section.page].text[section.start..section.own]
    }
    // The Markdown of a section with its subsections, or of a whole page for its head.
    pub fn text(&self, s: usize) -> &str {
        let section = &self.sections[s];
        let page = &self.pages[section.page].text;
        if section.level == 1 {
            page
        } else {
            &page[section.start..section.end]
        }
    }
}

// The tag of this version on GitHub, which links to other files of the repository name; `main`
// between two releases.
fn git_ref() -> String {
    if VERSION.contains('-') {
        "main".into()
    } else {
        format!("v{VERSION}")
    }
}

#[cfg(feature = "cli")]
fn build() -> Corpus {
    let mut pages: Vec<Page> = FILES
        .iter()
        .map(|(id, text, project)| page(id, text, *project))
        .collect();
    pages.push(page(PRIMITIVES, &primitives_page(), false));
    // The groups and the notes of the index of docs/, its tables of `| [Title](file.md) | … |`.
    let mut groups: Vec<(String, Vec<usize>)> = vec![];
    for line in INDEX.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            groups.push((title.trim().to_owned(), vec![]));
            continue;
        }
        let Some(row) = line.strip_prefix("| [") else {
            continue;
        };
        let (Some(file), Some(group)) = (row.split_once("](").map(|x| x.1), groups.last_mut())
        else {
            continue;
        };
        let (file, rest) = file.split_once(')').unwrap_or((file, ""));
        let note = rest.trim_start_matches([' ', '|']);
        let Some(p) = file
            .strip_suffix(".md")
            .and_then(|id| pages.iter().position(|p| p.id == id))
        else {
            continue;
        };
        pages[p].note = note.trim_end_matches([' ', '|']).to_owned();
        pages[p].group = group.0.clone();
        group.1.push(p);
    }
    groups.retain(|(_, pages)| !pages.is_empty());
    let primitives = pages.len() - 1;
    pages[primitives].note = "Each primitive of Clarity 7, by family, and its Lucid form: where a \
                              Clarity name is looked up"
        .into();
    if let Some(group) = groups
        .iter_mut()
        .find(|g| g.1.iter().any(|&p| pages[p].id == PRIMITIVES_AFTER))
    {
        let at = group
            .1
            .iter()
            .position(|&p| pages[p].id == PRIMITIVES_AFTER);
        group
            .1
            .insert(at.map_or(group.1.len(), |at| at + 1), primitives);
        pages[primitives].group = group.0.clone();
    }
    // The pages about the project: those of the index in their own group, after the others.
    let mut project = vec![];
    for group in &mut groups {
        group.1.retain(|&p| {
            if pages[p].project {
                project.push(p);
            }
            !pages[p].project
        });
    }
    let rest: Vec<usize> = (0..pages.len())
        .filter(|&p| pages[p].project && !project.contains(&p))
        .collect();
    project.extend(rest);
    for &p in &project {
        pages[p].group = PROJECT_GROUP.into();
        if pages[p].note.is_empty() {
            pages[p].note = description(&pages[p].text);
        }
    }
    groups.push((PROJECT_GROUP.into(), project));
    let mut sections = vec![];
    for (p, page) in pages.iter().enumerate() {
        split(p, page, &mut sections);
    }
    Corpus {
        pages,
        sections,
        groups,
    }
}

// The route of a page on the site: `/docs/storage/`, a guide `/guides/solidity/`, or `None` for a
// page that the site leaves out.
fn route(id: &str) -> Option<String> {
    if UNPUBLISHED.contains(&id) {
        None
    } else if id == PRIMITIVES {
        Some("/reference/primitives/".to_owned())
    } else if let Some(guide) = id.strip_prefix("guide-") {
        Some(format!("/guides/{guide}/"))
    } else {
        Some(format!("/docs/{id}/"))
    }
}

#[cfg_attr(not(feature = "cli"), allow(dead_code))]
fn page(id: &str, text: &str, project: bool) -> Page {
    let text = without_comments(text);
    let title = text
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .map(|t| inline_text(t.trim()))
        .unwrap_or_else(|| id.to_owned());
    Page {
        id: id.to_owned(),
        title,
        text,
        route: route(id),
        project,
        group: String::new(),
        note: String::new(),
    }
}

// The first sentence of a page, after its title: what it covers.
fn description(text: &str) -> String {
    let para: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("# "))
        .skip(1)
        .skip_while(|l| l.trim().is_empty())
        .take_while(|l| !l.trim().is_empty())
        .collect();
    let para = inline_text(&para.join(" "));
    match para.find(". ") {
        Some(end) => para[..=end].to_owned(),
        None => para,
    }
}

// A text without its HTML comments, `<!-- … -->`, outside code: the programs that the tests
// compile for a diagnostic shown, which the page does not show.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<String> = None;
    let mut comment = false;
    for line in text.split_inclusive('\n') {
        if comment {
            if line.contains("-->") {
                comment = false;
            }
            continue;
        }
        if let Some(marker) = fence_marker(line) {
            match &fence {
                None => fence = Some(marker),
                Some(open)
                    if marker.starts_with(open.as_str()) && line.trim().len() == marker.len() =>
                {
                    fence = None
                }
                _ => {}
            }
        } else if fence.is_none() && line.trim_start().starts_with("<!--") {
            if !line.contains("-->") {
                comment = true;
            }
            continue;
        }
        out.push_str(line);
    }
    out
}

// The marker of a fence that a line opens or closes: ```` ``` ```` or `~~~`, three or more.
pub fn fence_marker(line: &str) -> Option<String> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3).then(|| c.to_string().repeat(n))
}

// The sections of a page: its head, then each `##` and `###`, with the anchors that the site
// gives its headings (`slug`), counted over every heading below the title.
fn split(p: usize, page: &Page, out: &mut Vec<Section>) {
    let first = out.len();
    out.push(Section {
        id: page.id.clone(),
        page: p,
        level: 1,
        title: page.title.clone(),
        anchor: None,
        start: 0,
        own: page.text.len(),
        end: page.text.len(),
    });
    let mut seen: Vec<(String, usize)> = vec![];
    let mut fence: Option<String> = None;
    let mut at = 0;
    for line in page.text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        if let Some(marker) = fence_marker(line) {
            match &fence {
                None => fence = Some(marker),
                Some(open)
                    if marker.starts_with(open.as_str()) && line.trim().len() == marker.len() =>
                {
                    fence = None
                }
                _ => {}
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let level = line.chars().take_while(|c| *c == '#').count();
        if !(2..=6).contains(&level) || !line[level..].starts_with(' ') {
            continue;
        }
        let title = inline_text(line[level..].trim());
        let anchor = unique(&mut seen, slug(&title));
        if level > 3 {
            continue;
        }
        let last = out.len() - 1;
        out[last].own = out[last].own.min(start);
        for s in &mut out[first..] {
            if s.level as usize >= level && s.end == page.text.len() && s.level > 1 {
                s.end = s.end.min(start);
            }
        }
        out.push(Section {
            id: format!("{}#{anchor}", page.id),
            page: p,
            level: level as u8,
            title,
            anchor: Some(anchor),
            start,
            own: page.text.len(),
            end: page.text.len(),
        });
    }
}

// The anchor of a heading as the site writes it (github-slugger, which Starlight uses): the text
// in lower case, without what is neither a letter, a digit, `-`, `_` nor a space, each space a
// `-`.
pub fn slug(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}
// A slug made unique on its page, as github-slugger does: `-1`, `-2` after the first.
fn unique(seen: &mut Vec<(String, usize)>, slug: String) -> String {
    let mut result = slug.clone();
    loop {
        if !seen.iter().any(|(s, _)| *s == result) {
            seen.push((result.clone(), 0));
            return result;
        }
        let count = seen.iter_mut().find(|(s, _)| *s == slug).map(|(_, n)| {
            *n += 1;
            *n
        });
        result = format!("{slug}-{}", count.unwrap_or(1));
    }
}

// The text of a heading or a line as a reader sees it: code without its backticks, a link by
// its text, without emphasis.
pub fn inline_text(markdown: &str) -> String {
    let mut out = String::new();
    for (code, part) in inline_parts(markdown) {
        if code {
            out.push_str(part.trim_matches('`').trim());
            continue;
        }
        let mut rest = part;
        while let Some(open) = rest.find('[') {
            out.push_str(&rest[..open].replace('*', ""));
            rest = &rest[open + 1..];
            if let Some((text, after)) = link_at(rest) {
                out.push_str(&text.replace('*', ""));
                rest = after;
            } else {
                out.push('[');
            }
        }
        out.push_str(&rest.replace('*', ""));
    }
    out
}
// After a `[`: the text of a link and what follows its `(…)`, when it is one.
fn link_at(rest: &str) -> Option<(&str, &str)> {
    let close = rest.find(']')?;
    let after = rest[close + 1..].strip_prefix('(')?;
    let end = after.find(')')?;
    Some((&rest[..close], &after[end + 1..]))
}

// A line cut into prose and code spans, in order: `true` for a span, with its backticks.
pub fn inline_parts(line: &str) -> Vec<(bool, &str)> {
    let mut out = vec![];
    let bytes = line.as_bytes();
    let (mut i, mut from) = (0, 0);
    while i < bytes.len() {
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let n = bytes[i..].iter().take_while(|b| **b == b'`').count();
        let ticks = &line[i..i + n];
        let mut j = i + n;
        let mut close = None;
        while let Some(k) = line[j..].find(ticks) {
            let at = j + k;
            let run = bytes[at..].iter().take_while(|b| **b == b'`').count();
            if run == n {
                close = Some(at);
                break;
            }
            j = at + run;
        }
        match close {
            Some(at) => {
                if from < i {
                    out.push((false, &line[from..i]));
                }
                out.push((true, &line[i..at + n]));
                i = at + n;
                from = i;
            }
            None => i += n,
        }
    }
    if from < line.len() {
        out.push((false, &line[from..]));
    }
    out
}

// The links of a text rewritten by `map`, outside code: `[text](href)`, `[label]: href` and
// `<a href="…">`. `map` returns `None` to keep a link as it is.
pub fn rewrite_links(text: &str, map: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<String> = None;
    for line in text.split_inclusive('\n') {
        if let Some(marker) = fence_marker(line) {
            match &fence {
                None => fence = Some(marker),
                Some(open)
                    if marker.starts_with(open.as_str()) && line.trim().len() == marker.len() =>
                {
                    fence = None
                }
                _ => {}
            }
            out.push_str(line);
            continue;
        }
        if fence.is_some() {
            out.push_str(line);
            continue;
        }
        // A reference definition, `[label]: href`.
        if let Some((head, href)) = line
            .strip_prefix('[')
            .and_then(|l| l.split_once("]: "))
            .filter(|(label, _)| !label.contains(']'))
        {
            let (href, rest) = href.split_at(href.find(char::is_whitespace).unwrap_or(href.len()));
            out.push_str(&format!(
                "[{head}]: {}{rest}",
                map(href).unwrap_or_else(|| href.to_owned())
            ));
            continue;
        }
        for (code, part) in inline_parts(line) {
            if code {
                out.push_str(part);
                continue;
            }
            let mut rest = part;
            loop {
                let link = rest.find("](");
                let anchor = rest.find("<a href=\"");
                match (link, anchor) {
                    (Some(at), a) if a.is_none_or(|a| at < a) => {
                        let after = &rest[at + 2..];
                        let end = after.find([')', ' ']).unwrap_or(after.len());
                        let href = after[..end].trim_start_matches('<').trim_end_matches('>');
                        out.push_str(&rest[..at + 2]);
                        out.push_str(&map(href).unwrap_or_else(|| after[..end].to_owned()));
                        rest = &after[end..];
                    }
                    (_, Some(at)) => {
                        let after = &rest[at + 9..];
                        let end = after.find('"').unwrap_or(after.len());
                        out.push_str(&rest[..at + 9]);
                        out.push_str(
                            &map(&after[..end]).unwrap_or_else(|| after[..end].to_owned()),
                        );
                        rest = &after[end..];
                    }
                    _ => break,
                }
            }
            out.push_str(rest);
        }
    }
    out
}

// What a link of a page of docs/ names: a page or a section of the documentation by its id, or
// another file of the repository, by its path from the root.
pub enum Target {
    Id(String),
    File(String, String),
}
pub fn target(corpus: &Corpus, page: &str, href: &str) -> Option<Target> {
    if href.contains("://") || href.starts_with("mailto:") {
        return None;
    }
    let (path, anchor) = match href.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (href, None),
    };
    let with = |id: &str| match anchor {
        Some(anchor) => format!("{id}#{anchor}"),
        None => id.to_owned(),
    };
    if path.is_empty() {
        return Some(Target::Id(with(page)));
    }
    // From docs/: `../SPEC.md` is `SPEC.md`, `storage.md` is `docs/storage.md`.
    let mut parts: Vec<&str> = vec!["docs"];
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let file = parts.join("/");
    if let Some(id) = file
        .strip_prefix("docs/")
        .and_then(|f| f.strip_suffix(".md"))
    {
        if corpus.page(id).is_some() {
            return Some(Target::Id(with(id)));
        }
    }
    let file = if path.ends_with('/') {
        format!("{file}/")
    } else {
        file
    };
    Some(Target::File(
        file,
        anchor.map(|a| format!("#{a}")).unwrap_or_default(),
    ))
}
// The address of a file of the repository, at the tag of this version.
pub fn github(file: &str) -> String {
    let kind = if file.ends_with('/') { "tree" } else { "blob" };
    format!(
        "{GITHUB}/{kind}/{}/{}",
        git_ref(),
        file.trim_end_matches('/')
    )
}

// The families of the primitives, by the effect of each one, as the site's page groups them.
const FAMILIES: &[(&str, &[&str])] = &[
    ("Values and operators", &["value"]),
    ("Storage", &["state-read", "state-write"]),
    ("Assets", &["asset-write", "allowance"]),
    (
        "Context and chain",
        &["context", "context-read", "chain-read"],
    ),
    (
        "Control flow and errors",
        &["control", "early-exit", "abort-on-empty"],
    ),
    ("Lists and callbacks", &["callback"]),
    ("Calls and events", &["call", "event"]),
    ("Declarations", &["declaration"]),
];
// The primitives of Clarity 7 that the registry lists as active.
pub fn primitives() -> Vec<&'static Value> {
    crate::index::registry()["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["removed_in"].is_null())
        .collect()
}
// The forms of a primitive in Lucid, which its `lucid_name` separates by `, ` outside brackets.
pub fn lucid_forms(lucid: &str) -> Vec<&str> {
    let mut out = vec![];
    let (mut depth, mut from) = (0i32, 0);
    let bytes = lucid.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        match b {
            b'(' | b'[' | b'{' | b'<' => depth += 1,
            b')' | b']' | b'}' | b'>' => depth -= 1,
            b',' if depth <= 0 && bytes.get(i + 1) == Some(&b' ') => {
                out.push(lucid[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(lucid[from..].trim());
    out.retain(|f| !f.is_empty());
    out
}
// The page of the primitives, in Markdown: a table for each family.
fn primitives_page() -> String {
    let all = primitives();
    let code = |s: &str| format!("`{}`", s.replace('|', "\\|"));
    let mut out = format!(
        "# Clarity primitives\n\nThe {} primitives of Clarity 7, by family, each with its form in \
         Lucid: look up a Clarity name here to find how Lucid writes it. From \
         [src/primitives.json](../src/primitives.json), the registry of the compiler; \
         [Standard library](stdlib.md) explains each family, with examples.\n",
        all.len()
    );
    for (title, effects) in FAMILIES {
        let mut entries: Vec<&Value> = all
            .iter()
            .copied()
            .filter(|e| effects.contains(&e["effects"].as_str().unwrap_or("")))
            .collect();
        if entries.is_empty() {
            continue;
        }
        entries.sort_by_key(|e| e["clarity_name"].as_str().unwrap_or(""));
        out.push_str(&format!(
            "\n## {title}\n\n{} entries.\n\n| Lucid | Type | Clarity |\n|---|---|---|\n",
            entries.len()
        ));
        for e in entries {
            let forms: Vec<String> = lucid_forms(e["lucid_name"].as_str().unwrap_or(""))
                .into_iter()
                .map(code)
                .collect();
            let typing = e["typing"].as_str().map(code).unwrap_or_default();
            let alias = e["alias_of"]
                .as_str()
                .map(|a| format!(", alias of {}", code(a)))
                .unwrap_or_default();
            out.push_str(&format!(
                "| {} | {typing} | {}{alias} |\n",
                forms.join(", "),
                code(e["clarity_name"].as_str().unwrap_or(""))
            ));
        }
    }
    out
}

// The section of the documentation that describes a diagnostic, by its name or its code: a
// warning has its own, a lint of Clarinet the section of the relayed lints, an error with a code
// the table of the codes. The JSON diagnostics give its address (`url`), the language server and
// the playground link to it.
pub fn diagnostic_section(code: &str) -> Option<&'static str> {
    static IDS: OnceLock<Vec<String>> = OnceLock::new();
    if code.starts_with("clarinet:") {
        return Some("warnings#lints-of-clarinet");
    }
    let ids = IDS.get_or_init(|| {
        crate::lint::WARNINGS
            .iter()
            .map(|(name, _)| format!("warnings#{name}"))
            .collect()
    });
    if let Some(id) = ids
        .iter()
        .find(|id| id.strip_prefix("warnings#") == Some(code))
    {
        return Some(id.as_str());
    }
    use crate::diagnostics::{
        ARITY, DEFAULT_FIELDS, EMPTY_ELEMENT, FOLD_INITIAL, PROPAGATION_ALWAYS_OK, TUPLE_FIELDS,
    };
    [
        ARITY,
        DEFAULT_FIELDS,
        TUPLE_FIELDS,
        FOLD_INITIAL,
        EMPTY_ELEMENT,
        PROPAGATION_ALWAYS_OK,
        "property",
        "invariant",
    ]
    .contains(&code)
    .then_some("project#diagnostics-as-json")
}
// Its address on the site.
pub fn diagnostic_url(code: &str) -> Option<String> {
    let (page, anchor) = diagnostic_section(code)?.split_once('#')?;
    Some(format!(
        "{}{}#{anchor}",
        SITE.trim_end_matches('/'),
        route(page)?
    ))
}

// The id of a page or a section from its address, as `url` gives it, or its Markdown on the site
// (`…/storage/index.md#maps`) (v0.22, step 22h): what an agent's tool reads from a diagnostic.
pub fn id_of_url(url: &str) -> Option<String> {
    let c = Corpus::get();
    let (address, anchor) = url.trim().split_once('#').unwrap_or((url.trim(), ""));
    let address = address.strip_suffix("index.md").unwrap_or(address);
    let page = (0..c.pages.len()).find(|&p| {
        let own = c.page_url(p);
        own == address || own.strip_suffix('/') == Some(address)
    })?;
    let id = match anchor {
        "" => c.pages[page].id.clone(),
        anchor => format!("{}#{anchor}", c.pages[page].id),
    };
    Some(id)
}

// The documentation given to the playground's module: the JSON of `lucidc docs export`, its pages
// and groups (its sections are read again from the pages, as the compiler reads them), for this
// version of the compiler. Once; a second call with the same version changes nothing.
pub fn load(export: &Value) -> Result<(), String> {
    if export["schema"] != 1 || export["type"] != "docs-export" {
        return Err("not the documentation that `lucidc docs export` writes".into());
    }
    if export["version"] != VERSION {
        return Err(format!(
            "the documentation of Lucid {}, for the compiler of Lucid {VERSION}",
            export["version"].as_str().unwrap_or("?")
        ));
    }
    if CORPUS.get().is_none() {
        let _ = CORPUS.set(from_export(export)?);
    }
    Ok(())
}
fn from_export(export: &Value) -> Result<Corpus, String> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let pages: Vec<Page> = export["pages"]
        .as_array()
        .ok_or("no pages")?
        .iter()
        .map(|p| Page {
            id: text(&p["id"]),
            title: text(&p["title"]),
            text: text(&p["markdown"]),
            route: p["route"].as_str().map(str::to_owned),
            project: p["scope"] == "all",
            group: text(&p["group"]),
            note: text(&p["note"]),
        })
        .collect();
    let groups = export["groups"]
        .as_array()
        .ok_or("no groups")?
        .iter()
        .map(|g| {
            let ids = g["pages"].as_array().into_iter().flatten();
            let pages = ids.filter_map(|id| {
                pages
                    .iter()
                    .position(|p| Some(p.id.as_str()) == id.as_str())
            });
            (text(&g["title"]), pages.collect())
        })
        .collect();
    let mut sections = vec![];
    for (p, page) in pages.iter().enumerate() {
        split(p, page, &mut sections);
    }
    Ok(Corpus {
        pages,
        sections,
        groups,
    })
}
// Whether the documentation is there to search and read.
pub fn loaded() -> bool {
    cfg!(feature = "cli") || CORPUS.get().is_some()
}

// An estimate of the tokens of a text, at 4 bytes a token.
pub fn tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

// Every page and every section as one JSON object (`lucidc docs export`): what the site writes
// its Markdown pages, llms.txt and llms-full.txt from.
pub fn export() -> Value {
    let c = Corpus::get();
    let pages: Vec<Value> = c
        .pages
        .iter()
        .enumerate()
        .map(|(p, page)| {
            json!({
                "id": page.id,
                "title": page.title,
                "group": page.group,
                "note": page.note,
                "scope": if page.project { "all" } else { "user" },
                "route": page.route,
                "url": c.page_url(p),
                "markdown": page.text,
                "tokens": tokens(&page.text),
            })
        })
        .collect();
    let sections: Vec<Value> = (0..c.sections.len())
        .map(|s| {
            let section = &c.sections[s];
            json!({
                "id": section.id,
                "page": c.pages[section.page].id,
                "level": section.level,
                "anchor": section.anchor,
                "path": c.path(s),
                "url": c.url(s),
                "markdown": c.own_text(s),
                "tokens": tokens(c.own_text(s)),
            })
        })
        .collect();
    let groups: Vec<Value> = c
        .groups
        .iter()
        .map(|(title, pages)| json!({ "title": title, "pages": pages.iter().map(|&p| &c.pages[p].id).collect::<Vec<_>>() }))
        .collect();
    json!({
        "schema": 1,
        "type": "docs-export",
        "version": VERSION,
        "site": SITE,
        "groups": groups,
        "pages": pages,
        "sections": sections,
    })
}

// What `read` gives: the table of contents without an id, a page, or a section with its
// subsections, its links written as ids, cut past `READ_LIMIT` bytes from `offset`.
pub struct Reading {
    pub id: Option<String>,
    pub path: Vec<String>,
    pub url: String,
    pub markdown: String,
    pub tokens: usize,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub previous: Option<String>,
    pub next: Option<String>,
}
pub fn read(id: Option<&str>, offset: usize) -> Result<Reading, String> {
    let c = Corpus::get();
    let Some(id) = id.map(str::trim).filter(|i| !i.is_empty()) else {
        let markdown = contents();
        return Ok(Reading {
            id: None,
            path: vec![],
            url: SITE.into(),
            tokens: tokens(&markdown),
            markdown,
            offset: 0,
            next_offset: None,
            previous: None,
            next: None,
        });
    };
    let s = c.section(id).ok_or_else(|| unknown(c, id))?;
    let section = &c.sections[s];
    let page = &c.pages[section.page];
    let mapped = rewrite_links(c.text(s), &|href| {
        Some(match target(c, &page.id, href)? {
            Target::Id(id) => id,
            Target::File(file, anchor) => format!("{}{anchor}", github(&file)),
        })
    });
    let whole = tokens(&mapped);
    if offset > mapped.len() || !mapped.is_char_boundary(offset) {
        return Err(format!(
            "`{id}` has {} bytes: --offset {offset} is not a place where a read continues",
            mapped.len()
        ));
    }
    let (markdown, next_offset) = cut(&mapped, offset, READ_LIMIT);
    // The sections before and after, on the same page and at the level of this one or above.
    let neighbour = |range: &mut dyn Iterator<Item = usize>| {
        range
            .map(|i| &c.sections[i])
            .find(|o| o.page == section.page && o.level <= section.level.max(2) && o.level > 1)
            .map(|o| o.id.clone())
    };
    let (previous, next) = if section.level == 1 {
        (None, None)
    } else {
        (
            neighbour(&mut (0..s).rev()),
            neighbour(&mut (s + 1..c.sections.len())),
        )
    };
    Ok(Reading {
        id: Some(section.id.clone()),
        path: c.path(s),
        url: c.url(s),
        markdown,
        tokens: whole,
        offset,
        next_offset,
        previous,
        next,
    })
}
// What an id that names nothing gets: the sections of its page, or the way to find one.
fn unknown(c: &Corpus, id: &str) -> String {
    let (page, anchor) = id.split_once('#').unwrap_or((id, ""));
    match c.page(page) {
        Some(p) if !anchor.is_empty() => {
            let anchors: Vec<&str> = c
                .sections
                .iter()
                .filter(|s| s.page == p && s.level == 2)
                .filter_map(|s| s.anchor.as_deref())
                .collect();
            format!(
                "the page `{page}` has no section `#{anchor}`; its sections: {}",
                anchors
                    .iter()
                    .map(|a| format!("#{a}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        _ => format!(
            "no page or section `{id}` in the documentation of Lucid {VERSION}: `lucidc docs \
             read` lists the pages, `lucidc docs search QUERY` finds a section"
        ),
    }
}
// `text` from `offset`, at most about `limit` bytes, cut at a blank line outside a fence, or at
// the end of a line; a fence cut open is closed, and opened again where the read continues.
pub fn cut(text: &str, offset: usize, limit: usize) -> (String, Option<usize>) {
    let mut fence: Option<String> = None;
    let mut opener = String::new();
    let mut at = 0;
    for line in text[..offset].split_inclusive('\n') {
        at += line.len();
        track_fence(line, &mut fence, &mut opener);
    }
    debug_assert_eq!(at, offset);
    let mut out = String::new();
    if fence.is_some() {
        out.push_str(&opener);
    }
    let rest = &text[offset..];
    if rest.len() <= limit {
        out.push_str(rest);
        return (out, None);
    }
    let (mut blank, mut newline) = (None, None);
    let mut state = fence.clone();
    let mut state_at_newline = fence.clone();
    let mut pos = 0;
    for line in rest.split_inclusive('\n') {
        if pos + line.len() > limit && newline.is_some() {
            break;
        }
        pos += line.len();
        let mut o = String::new();
        track_fence(line, &mut state, &mut o);
        if line.trim().is_empty() && state.is_none() {
            blank = Some(pos);
        }
        newline = Some(pos);
        state_at_newline = state.clone();
    }
    let (end, open) = match blank {
        Some(b) if b * 2 > limit => (b, None),
        _ => (newline.unwrap_or(rest.len()), state_at_newline),
    };
    out.push_str(&rest[..end]);
    if let Some(marker) = open {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&marker);
        out.push('\n');
    }
    (out, (offset + end < text.len()).then_some(offset + end))
}
fn track_fence(line: &str, fence: &mut Option<String>, opener: &mut String) {
    if let Some(marker) = fence_marker(line) {
        match fence {
            None => {
                *fence = Some(marker);
                *opener = line.trim_end_matches('\n').to_owned() + "\n";
            }
            Some(open)
                if marker.starts_with(open.as_str()) && line.trim().len() == marker.len() =>
            {
                *fence = None
            }
            _ => {}
        }
    }
}

// A reading as JSON: the table of contents, or a page or a section.
pub fn reading_json(r: &Reading) -> Value {
    match &r.id {
        None => {
            let mut out = contents_json();
            out["schema"] = 1.into();
            out["type"] = "docs-contents".into();
            out["version"] = VERSION.into();
            out
        }
        Some(id) => json!({
            "schema": 1,
            "type": "docs-read",
            "version": VERSION,
            "id": id,
            "path": r.path,
            "url": r.url,
            "tokens": r.tokens,
            "offset": r.offset,
            "next_offset": r.next_offset,
            "previous": r.previous,
            "next": r.next,
            "markdown": r.markdown,
        }),
    }
}

// The table of contents: each group, each page with what it holds and the ids of its sections.
pub fn contents() -> String {
    let c = Corpus::get();
    let mut out = format!(
        "# Lucid {VERSION}: the documentation\n\nLucid is a language for Stacks smart contracts that \
         compiles to readable Clarity. `lucidc docs read ID` reads a page or a section, \
         `lucidc docs search QUERY` finds one.\n"
    );
    for (title, pages) in &c.groups {
        out.push_str(&format!("\n## {title}\n\n"));
        if title == PROJECT_GROUP {
            out.push_str("Searched with `--scope all`.\n\n");
        }
        for &p in pages {
            let page = &c.pages[p];
            out.push_str(&format!("- `{}`, {}: {}\n", page.id, page.title, page.note));
            let anchors = anchors(c, p);
            if !anchors.is_empty() {
                out.push_str(&format!("  {anchors}\n"));
            }
        }
    }
    out
}
// The anchors of the `##` sections of a page, `#maps #tokens`.
fn anchors(c: &Corpus, p: usize) -> String {
    let anchors: Vec<String> = c
        .sections
        .iter()
        .filter(|s| s.page == p && s.level == 2)
        .filter_map(|s| s.anchor.as_ref().map(|a| format!("#{a}")))
        .collect();
    anchors.join(" ")
}
// The index of the pages that a search covers by default, for the AGENTS.md that `lucidc new`
// writes (new.rs): the table of contents without the notes nor the pages about the project, each
// group a `###` heading, each page its id, its title and the anchors of its sections.
#[cfg(feature = "cli")]
pub fn index() -> String {
    let c = Corpus::get();
    let mut out = String::new();
    for (title, pages) in &c.groups {
        let pages: Vec<usize> = (pages.iter().copied())
            .filter(|&p| Scope::User.covers(&c.pages[p]))
            .collect();
        if pages.is_empty() {
            continue;
        }
        out.push_str(&format!("\n### {title}\n\n"));
        for p in pages {
            let page = &c.pages[p];
            out.push_str(&format!(
                "- `{}` {}: {}\n",
                page.id,
                page.title,
                anchors(c, p)
            ));
        }
    }
    out
}
// The table of contents as JSON.
pub fn contents_json() -> Value {
    let c = Corpus::get();
    let groups: Vec<Value> = c
        .groups
        .iter()
        .map(|(title, pages)| {
            let pages: Vec<Value> = pages
                .iter()
                .map(|&p| {
                    let page = &c.pages[p];
                    let sections: Vec<&str> = c
                        .sections
                        .iter()
                        .filter(|s| s.page == p && s.level == 2)
                        .map(|s| s.id.as_str())
                        .collect();
                    json!({ "id": page.id, "title": page.title, "note": page.note, "url": c.page_url(p), "sections": sections })
                })
                .collect();
            json!({ "title": title, "pages": pages })
        })
        .collect();
    json!({ "groups": groups })
}

// `search` and `read` for the playground's module: the input and the output as JSON, the output
// that of `lucidc docs … --message-format json`, or `{"error": …}`.
pub fn load_entry(input: &str) -> String {
    match serde_json::from_str::<Value>(input)
        .map_err(|e| e.to_string())
        .and_then(|v| load(&v))
    {
        Ok(()) => json!({ "loaded": true, "sections": Corpus::get().sections.len() }).to_string(),
        Err(e) => json!({ "error": e }).to_string(),
    }
}
const NOT_LOADED: &str =
    "the documentation is not loaded: give the module the JSON of `lucidc docs export` first";
pub fn search_entry(input: &str) -> String {
    if !loaded() {
        return json!({ "error": NOT_LOADED }).to_string();
    }
    let input: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let query = input["query"].as_str().unwrap_or("");
    let limit = input["limit"]
        .as_u64()
        .map_or(search::LIMIT, |n| n as usize);
    if !(1..=search::MAX_LIMIT).contains(&limit) {
        return json!({ "error": format!("limit takes a number from 1 to {}", search::MAX_LIMIT) })
            .to_string();
    }
    match Scope::parse(input["scope"].as_str().unwrap_or("user")) {
        Ok(scope) => search::results_json(query, limit, scope).to_string(),
        Err(e) => json!({ "error": e }).to_string(),
    }
}
pub fn read_entry(input: &str) -> String {
    if !loaded() {
        return json!({ "error": NOT_LOADED }).to_string();
    }
    let input: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let offset = input["offset"].as_u64().unwrap_or(0) as usize;
    match read(input["id"].as_str(), offset) {
        Ok(reading) => reading_json(&reading).to_string(),
        Err(e) => json!({ "error": e }).to_string(),
    }
}

#[cfg(test)]
mod tests;
