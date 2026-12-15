// The tools of Lucid for an agent (v0.22, step 22h): one table, src/tools.json, which `lucidc mcp`
// serves (mcp.rs) and the site registers with WebMCP from the playground's module (`lucid_tools`,
// `lucid_call`; step 22i), with the same names, descriptions and schemas. Each tool has a host
// list, `mcp`, `web` (every page of the site) and `playground` (the playground's page, tools on the
// project open there), and neutral hints, which each host turns into its annotations
// (`definition`); a property of an input schema marked `"x-hosts"` is given to those hosts only.
// `handler`: `lucidc` for a tool that `call` runs, `page` for one that the page runs itself.
// `command`, for a tool of `lucidc mcp`: the command of `lucidc` that does what it does, which the
// AGENTS.md of `lucidc new` gives an agent without the server (new.rs).
//
// `call` runs a tool on its arguments, JSON in and JSON out, the same on both hosts: the stages of
// the playground's module (playground.rs) and the documentation of `lucidc docs` (manual). Natively,
// `lucid_check` also reads a project on disk (`dir`) and has Clarinet validate the Clarity when
// Clarinet 4.3.0 is found as `lucidc check` finds it, by running `lucidc check` itself;
// `lucid_from_clarity` fetches a deployed contract as `lucidc import ADDRESS.name` fetches it, which
// a page leaves to the playground's own fetch (`lucid_playground_import`); and `lucid_test` runs
// `lucidc test`. A result is the tool's output, a compile error included (`ok:
// false`); an error (`Err`) is an input that the tool cannot use, with what to give instead, or a
// fault of lucidc.
use crate::manual::{self, search, Scope};
use crate::parser::Parser;
use crate::playground;
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Mcp,
    // The site, through the playground's module, which the command line does not build: every
    // page, and the playground's.
    #[cfg_attr(feature = "cli", allow(dead_code))]
    Web,
    #[cfg_attr(feature = "cli", allow(dead_code))]
    Playground,
}
impl Host {
    fn name(self) -> &'static str {
        match self {
            Host::Mcp => "mcp",
            Host::Web => "web",
            Host::Playground => "playground",
        }
    }
}

// The most diagnostics that `lucid_check` returns, the others counted in `omitted`.
const DIAGNOSTICS: usize = 50;

fn table() -> &'static Value {
    static TABLE: OnceLock<Value> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("tools.json")).expect("src/tools.json"))
}
fn tools() -> impl Iterator<Item = &'static Value> {
    table()["tools"].as_array().into_iter().flatten()
}
fn hosted(tool: &Value, host: Host) -> bool {
    let hosts = tool["hosts"].as_array().into_iter().flatten();
    hosts.into_iter().any(|h| h == host.name())
}

// What the server tells an agent about its tools: MCP's `instructions`, `lucidc mcp
// --instructions`.
pub fn instructions() -> String {
    let lines = table()["instructions"].as_array().into_iter().flatten();
    let lines: Vec<&str> = lines.filter_map(Value::as_str).collect();
    lines.join("\n")
}

// The tools of `lucidc mcp`, each with the command of `lucidc` that does what it does, for an
// agent without the server: the AGENTS.md that `lucidc new` writes (new.rs).
#[cfg(feature = "cli")]
pub fn commands() -> Vec<(&'static str, &'static str)> {
    tools()
        .filter(|t| hosted(t, Host::Mcp))
        .filter_map(|t| Some((t["name"].as_str()?, t["command"].as_str()?)))
        .collect()
}

// The tools of a host, in the order of the table, each as the host lists it: MCP's `tools/list`,
// or the dictionary of WebMCP's `registerTool` without `execute`.
pub fn list(host: Host) -> Vec<Value> {
    tools()
        .filter(|t| hosted(t, host))
        .map(|t| definition(t, host))
        .collect()
}
// The names of the tools that the page runs itself, not `call`.
#[cfg_attr(feature = "cli", allow(dead_code))]
pub fn page_tools() -> Vec<&'static str> {
    tools()
        .filter(|t| t["handler"] == "page")
        .filter_map(|t| t["name"].as_str())
        .collect()
}
fn definition(tool: &Value, host: Host) -> Value {
    let read_only = tool["hints"]["read_only"] == true;
    let untrusted = tool["hints"]["untrusted_output"] == true;
    let open_world = tool["hints"]["open_world"] == true;
    let output = match host {
        Host::Mcp => with_defs(&tool["outputSchema"]),
        Host::Web | Host::Playground => refusable(&tool["outputSchema"]),
    };
    let mut out = json!({
        "name": tool["name"],
        "title": tool["title"],
        "description": tool["description"],
        "inputSchema": input_schema(tool, host),
        "outputSchema": output,
    });
    out["annotations"] = match host {
        // No tool deletes or overwrites anything (`lucid_test` adds Rendezvous's regressions), and
        // each works on what it is given and on this machine, but a deployed contract that
        // `lucid_from_clarity` fetches.
        Host::Mcp => json!({
            "title": tool["title"],
            "readOnlyHint": read_only,
            "destructiveHint": false,
            "idempotentHint": read_only,
            "openWorldHint": open_world,
        }),
        // WebMCP's hints, as its specification defines them; `consequentialHint`, for an action
        // significant, real-world or non-reversible, fits no tool: a page's tools change only the
        // project kept in the browser and its simnet, which the page undoes or resets.
        Host::Web | Host::Playground => {
            json!({ "readOnlyHint": read_only, "untrustedContentHint": untrusted })
        }
    };
    out
}
// The input schema of a tool for a host: without the properties of the other hosts.
fn input_schema(tool: &Value, host: Host) -> Value {
    let mut schema = tool["inputSchema"].clone();
    if let Some(properties) = schema["properties"].as_object_mut() {
        properties.retain(|_, p| {
            p.get("x-hosts")
                .is_none_or(|h| hosted(&json!({"hosts": h}), host))
        });
        for p in properties.values_mut() {
            if let Some(p) = p.as_object_mut() {
                p.remove("x-hosts");
            }
        }
    }
    schema
}
// A schema that names a definition of the table, given the definitions: each schema stands alone.
fn with_defs(schema: &Value) -> Value {
    let mut schema = schema.clone();
    if schema.to_string().contains("\"#/$defs/") {
        schema["$defs"] = table()["$defs"].clone();
    }
    schema
}
// The output of a tool for WebMCP: its result, or the refusal of an input that it cannot use. MCP
// has `isError` for the refusal; WebMCP gives the agent what `execute` resolves to, and only the
// name of an exception, so that the page resolves a refusal as `{"error": …}`, which says what to
// give instead. The definitions at the root, where the result's `#/$defs/` points.
fn refusable(schema: &Value) -> Value {
    let refusal = json!({
        "type": "object",
        "properties": {
            "error": { "type": "string", "description": "Why the tool refused the call, and what to give instead." }
        },
        "required": ["error"],
        "additionalProperties": false,
    });
    let mut out = json!({ "type": "object", "anyOf": [schema, refusal] });
    if schema.to_string().contains("\"#/$defs/") {
        out["$defs"] = table()["$defs"].clone();
    }
    out
}
// The properties that a host gives a tool.
fn properties(tool: &Value, host: Host) -> Vec<String> {
    let schema = input_schema(tool, host);
    let properties = schema["properties"].as_object().into_iter().flatten();
    properties.map(|(name, _)| name.clone()).collect()
}

// The entries of the playground's module (playground.rs): the tools as WebMCP takes them, those of
// every page and those of the playground's, the names of those that the page runs itself, and the
// instructions; a call, `{"name": …, "arguments": {…}}`, which gives `{"result": …}`, the tool's
// output, or `{"error": …}`, the refusal that the page gives the agent.
#[cfg_attr(feature = "cli", allow(dead_code))]
pub fn web_tools(_input: &str) -> String {
    json!({
        "tools": list(Host::Web),
        "playground": list(Host::Playground),
        "page": page_tools(),
        "instructions": instructions(),
    })
    .to_string()
}
#[cfg_attr(feature = "cli", allow(dead_code))]
pub fn web_call(input: &str) -> String {
    let input: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let name = input["name"].as_str().unwrap_or_default();
    let out = match call(Host::Web, name, &input["arguments"]) {
        Some(Ok(result)) => json!({ "result": result }),
        Some(Err(message)) => json!({ "error": message }),
        None => json!({ "error": format!("the module runs no tool `{name}`") }),
    };
    out.to_string()
}

// A tool run on its arguments: `None` for a tool that the host does not run.
pub fn call(host: Host, name: &str, arguments: &Value) -> Option<Result<Value, String>> {
    let tool = tools().find(|t| t["name"] == name && hosted(t, host))?;
    if tool["handler"] != "lucidc" {
        return None;
    }
    let args = match arguments {
        Value::Null => Map::new(),
        Value::Object(args) => args.clone(),
        _ => return Some(Err(format!("the arguments of `{name}` are a JSON object"))),
    };
    // A page fetches a deployed contract only on the playground's, where the user sees it.
    if name == "lucid_from_clarity" && host != Host::Mcp && args.contains_key("id") {
        return Some(Err(
            "this page does not fetch deployed contracts: on the playground's page, \
             lucid_playground_import converts one by its id; here, give its Clarity in `source`, \
             with `name` and `clarity_version`"
                .into(),
        ));
    }
    let known = properties(tool, host);
    if let Some(key) = args.keys().find(|k| !known.contains(k)) {
        return Some(Err(format!(
            "`{name}` takes no `{key}`: its arguments are {}",
            known
                .iter()
                .map(|k| format!("`{k}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let required = tool["inputSchema"]["required"]
        .as_array()
        .into_iter()
        .flatten();
    if let Some(key) = required
        .filter_map(Value::as_str)
        .find(|k| !args.contains_key(*k))
    {
        return Some(Err(format!("`{name}` needs `{key}`")));
    }
    let args = Args(&args);
    Some(match name {
        "lucid_docs_search" => docs_search(args),
        "lucid_docs_read" => docs_read(args),
        "lucid_check" => check(host, args),
        "lucid_format" => format(args),
        "lucid_from_clarity" => from_clarity(args),
        "lucid_new" => new(args),
        #[cfg(feature = "cli")]
        "lucid_test" => native::test(args),
        _ => Err(format!("`{name}` does not run here")),
    })
}

// The arguments of a call, each read with its type.
#[derive(Clone, Copy)]
struct Args<'a>(&'a Map<String, Value>);
impl<'a> Args<'a> {
    fn text(self, key: &str) -> Result<Option<&'a str>, String> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(format!("`{key}` is a string")),
        }
    }
    fn number(self, key: &str, min: i64, max: i64) -> Result<Option<i64>, String> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v
                .as_i64()
                .filter(|n| (min..=max).contains(n))
                .map(Some)
                .ok_or_else(|| match max {
                    i64::MAX => format!("`{key}` is a whole number from {min}"),
                    _ => format!("`{key}` is a whole number from {min} to {max}"),
                }),
        }
    }
    fn flag(self, key: &str) -> Result<bool, String> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(on)) => Ok(*on),
            Some(_) => Err(format!("`{key}` is true or false")),
        }
    }
    // Texts by path: `{"src/Token.luc": "contract …"}`.
    fn files(self, key: &str) -> Result<Option<&'a Map<String, Value>>, String> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Object(files)) if files.values().all(Value::is_string) => Ok(Some(files)),
            Some(_) => Err(format!(
                "`{key}` gives the text of each file by its path: {{\"src/Token.luc\": \"contract …\"}}"
            )),
        }
    }
}

const NOT_LOADED: &str = "the documentation is not loaded in this page yet: try again once it is";

fn docs_search(args: Args) -> Result<Value, String> {
    if !manual::loaded() {
        return Err(NOT_LOADED.into());
    }
    let query = args.text("query")?.unwrap_or("");
    let limit = args.number("limit", 1, search::MAX_LIMIT as i64)?;
    let scope = match args.text("scope")? {
        None => Scope::User,
        Some(scope) => Scope::parse(scope)?,
    };
    let limit = limit.map_or(search::LIMIT, |n| n as usize);
    Ok(search::results_json(query, limit, scope))
}

fn docs_read(args: Args) -> Result<Value, String> {
    if !manual::loaded() {
        return Err(NOT_LOADED.into());
    }
    let offset = args.number("offset", 0, i64::MAX)?.unwrap_or(0) as usize;
    let id = match args.text("id")?.map(str::trim).filter(|i| !i.is_empty()) {
        Some(id) if id.starts_with("http://") || id.starts_with("https://") => {
            Some(manual::id_of_url(id).ok_or_else(|| {
                format!(
                    "`{id}` is no page or section of the documentation of Lucid {}: give an id \
                     (`storage#maps`), which lucid_docs_read without an id lists, or an address \
                     under {}",
                    manual::VERSION,
                    manual::SITE
                )
            })?)
        }
        Some(id) => Some(id.to_owned()),
        None => None,
    };
    if let Some(id) = &id {
        let page = id.split_once('#').map_or(id.as_str(), |(page, _)| page);
        let corpus = manual::Corpus::get();
        if corpus.section(id).is_none() && corpus.page(page).is_none() {
            return Err(format!(
                "no page or section `{id}` in the documentation of Lucid {}: lucid_docs_read \
                 without an id gives the table of contents, lucid_docs_search finds a section",
                manual::VERSION
            ));
        }
    }
    let reading =
        manual::read(id.as_deref(), offset).map_err(|e| e.replace("--offset", "offset"))?;
    Ok(manual::reading_json(&reading))
}

fn format(args: Args) -> Result<Value, String> {
    let source = args.text("source")?.unwrap_or("");
    let file = args.text("file")?.unwrap_or("Main.luc");
    let out = parsed(&playground::format(
        &json!({ "file": file, "source": source }).to_string(),
    ))?;
    Ok(match out["formatted"].as_str() {
        Some(formatted) => json!({
            "ok": true,
            "formatted": formatted,
            "changed": formatted != source,
            "diagnostics": [],
        }),
        None => json!({ "ok": false, "diagnostics": out["diagnostics"] }),
    })
}

fn from_clarity(args: Args) -> Result<Value, String> {
    let keep_names = args.flag("keep_names")?;
    if let Some(id) = args.text("id")? {
        let given = ["source", "name", "clarity_version", "dependencies"];
        if let Some(key) = given.iter().find(|k| args.0.contains_key(**k)) {
            return Err(format!(
                "give `id` without `{key}`: the node gives the contract's source, its version \
                 and the contracts it calls"
            ));
        }
        // A page refuses `id` before (`call`).
        #[cfg(feature = "cli")]
        {
            let (api, allow) = (args.text("api")?, args.flag("allow_abi_change")?);
            return native::from_id(id.trim(), api, keep_names, allow).map(imported);
        }
        #[cfg(not(feature = "cli"))]
        return Err(format!(
            "`{id}`: this host does not fetch deployed contracts"
        ));
    }
    if args.text("api")?.is_some() {
        return Err("`api` goes with `id`, the node that serves a deployed contract".into());
    }
    let Some(source) = args.text("source")? else {
        return Err(
            "give `source`, the Clarity of the contract, with `name` and `clarity_version`, or, \
             to lucidc mcp, `id`, a deployed contract"
                .into(),
        );
    };
    let name = args.text("name")?.unwrap_or("").trim();
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err("`name` is the contract's deployment name, `counter` for counter.clar".into());
    }
    let Some(version) = args.number("clarity_version", 1, 7)? else {
        return Err(
            "`clarity_version` is the Clarity version the contract is written for, 1 to 7: \
             7 for a new contract"
                .into(),
        );
    };
    let mut files = Map::new();
    let mut dependencies = vec![];
    for (called, text) in args.files("dependencies")?.into_iter().flatten() {
        let called = called.trim_start_matches(['.', '\'']);
        if called.is_empty() || called.contains(['/', '\\']) {
            return Err(
                "`dependencies` gives the Clarity of each contract by its name: \
                        {\"feed\": \"(define-…\"}"
                    .into(),
            );
        }
        let file = format!("deps/{called}.clar");
        files.insert(file.clone(), text.clone());
        dependencies.push(json!({ "name": called, "file": file }));
    }
    let input = json!({
        "file": format!("{name}.clar"),
        "source": source,
        "name": name,
        "clarity_version": version,
        "dependencies": dependencies,
        "files": files,
        "keep_names": keep_names,
        "allow_abi_change": args.flag("allow_abi_change")?,
    });
    Ok(imported(parsed(&playground::import(&input.to_string()))?))
}
// The output of the playground's `import`: the project's files by path, or its refusal.
fn imported(out: Value) -> Value {
    if out["diagnostics"].is_array() {
        return json!({ "ok": false, "diagnostics": out["diagnostics"] });
    }
    let written = out["files"].as_array().into_iter().flatten();
    let files: Map<String, Value> = written
        .filter_map(|f| Some((f[0].as_str()?.to_owned(), f[1].clone())))
        .collect();
    json!({
        "ok": true,
        "contract": out["contract"],
        "files": files,
        "notes": out["notes"],
        "definitions": out["definitions"],
        "interface": out["interface"],
        "diagnostics": [],
    })
}

// `lucid_new`: the files of a template of `lucidc new` (new.rs).
fn new(args: Args) -> Result<Value, String> {
    let name = args.text("name")?.unwrap_or("").trim();
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
        return Err("`name` is the project's name, the name of its folder: `vault`".into());
    }
    let template = args.text("template")?.unwrap_or("token");
    let files = crate::new::files(name, template)?;
    let files: Map<String, Value> = (files.into_iter())
        .map(|(path, text)| (path, Value::String(text)))
        .collect();
    Ok(json!({ "template": template, "files": files }))
}

// The JSON of an entry of the playground.
fn parsed(output: &str) -> Result<Value, String> {
    serde_json::from_str(output).map_err(|e| format!("a fault of lucidc, its output unread: {e}"))
}

// `lucid_check`: the project or the contract given, checked as `lucidc check` checks it.
fn check(host: Host, args: Args) -> Result<Value, String> {
    let clarity = args.flag("clarity")?;
    let file = args.text("file")?;
    let files = args.files("files")?;
    let dir = match host {
        Host::Mcp => args.text("dir")?,
        Host::Web | Host::Playground => None,
    };
    let checked = match (files, dir) {
        (Some(_), Some(_)) => {
            return Err("give `files` or `dir`, not both".into());
        }
        (Some(files), None) => Checked::of(Given::new(files, file)?, clarity)?,
        #[cfg(feature = "cli")]
        (None, Some(dir)) => {
            if file.is_some() {
                return Err(
                    "`file` goes with `files`: with `dir`, lucid.json names the contracts".into(),
                );
            }
            native::check_dir(dir, clarity)?
        }
        _ => {
            return Err(match host {
                Host::Mcp => {
                    "give `files`, the texts of a lucid.json and the files of its project or of \
                              one contract's .luc, or `dir`, the folder of a lucid.json on disk"
                }
                Host::Web | Host::Playground => {
                    "give `files`, the texts of a lucid.json and the files of its project or of \
                              one contract's .luc"
                }
            }
            .into());
        }
    };
    Ok(checked.json())
}
// What a check found: whether the contracts pass, whether Clarinet validated them, the
// diagnostics, and the Clarity when asked.
struct Checked {
    ok: bool,
    clarinet: bool,
    diagnostics: Vec<Value>,
    contracts: Option<Vec<Value>>,
}
impl Checked {
    // The files given, checked by the stages of the playground's module.
    fn of(given: Given, clarity: bool) -> Result<Checked, String> {
        #[cfg(feature = "cli")]
        if native::clarinet() {
            return native::check_given(&given, clarity);
        }
        let out = given.build(playground::Reading::Given)?;
        Ok(Checked::built(&out, false, clarity))
    }
    // The output of the playground's `compile` or `build`.
    fn built(out: &Value, clarinet: bool, clarity: bool) -> Checked {
        let diagnostics = out["diagnostics"].as_array().cloned().unwrap_or_default();
        Checked {
            ok: !diagnostics.iter().any(|d| d["severity"] == "error"),
            clarinet,
            diagnostics,
            contracts: clarity.then(|| contracts(out)),
        }
    }
    fn json(self) -> Value {
        let count = |severity: &str| {
            (self.diagnostics.iter())
                .filter(|d| d["severity"] == severity)
                .count()
        };
        let (errors, warnings) = (count("error"), count("warning"));
        let omitted = self.diagnostics.len().saturating_sub(DIAGNOSTICS);
        let mut diagnostics = self.diagnostics;
        diagnostics.truncate(DIAGNOSTICS);
        let mut out = json!({
            "ok": self.ok,
            "clarinet": self.clarinet,
            "errors": errors,
            "warnings": warnings,
            "diagnostics": diagnostics,
            "omitted": omitted,
        });
        if let Some(contracts) = self.contracts {
            out["contracts"] = contracts.into();
        }
        out
    }
}
// The contracts of the playground's output: name, file and Clarity.
fn contracts(out: &Value) -> Vec<Value> {
    let contracts = out["contracts"].as_array().into_iter().flatten();
    contracts
        .map(|c| json!({ "name": c["name"], "file": c["file"], "clarity": c["clarity"] }))
        .collect()
}

// Files given to `lucid_check`: a project, by its lucid.json, or one contract and what it imports.
struct Given<'a> {
    files: &'a Map<String, Value>,
    target: Target,
}
enum Target {
    Manifest(String),
    Contract(String),
}
impl<'a> Given<'a> {
    fn new(files: &'a Map<String, Value>, file: Option<&str>) -> Result<Given<'a>, String> {
        if files.is_empty() {
            return Err(
                "`files` is empty: give the texts of a lucid.json and the files of its \
                        project, or of one contract's .luc"
                    .into(),
            );
        }
        if let Some(path) = files.keys().find(|p| relative(p).is_none()) {
            return Err(format!(
                "`{path}` is not a path from the project's folder: give each file by a relative \
                 path, `src/Token.luc`"
            ));
        }
        let manifests: Vec<&String> = (files.keys())
            .filter(|p| p.rsplit('/').next() == Some("lucid.json"))
            .collect();
        let target = match (manifests.as_slice(), file) {
            ([manifest], None) => Target::Manifest((*manifest).clone()),
            ([_], Some(_)) => {
                return Err(
                    "`file` goes without a lucid.json: with one, it names the contracts".into(),
                )
            }
            ([], Some(file)) if files.contains_key(file) => Target::Contract(file.to_owned()),
            ([], Some(file)) => {
                return Err(format!(
                    "`file` names `{file}`, which `files` does not hold"
                ))
            }
            ([], None) => {
                let sources: Vec<&String> = files.keys().filter(|p| p.ends_with(".luc")).collect();
                match sources.as_slice() {
                    [source] => Target::Contract((*source).clone()),
                    [] => return Err("`files` holds no lucid.json and no .luc".into()),
                    _ => {
                        return Err(format!(
                        "`files` holds {} .luc files and no lucid.json: name the one that holds \
                             the contract in `file`, or give the project's lucid.json",
                        sources.len()
                    ))
                    }
                }
            }
            _ => {
                return Err("`files` holds several lucid.json: check one project at a time".into())
            }
        };
        Ok(Given { files, target })
    }
    // Checked by the stages of the playground's module, which read the files given only.
    fn build(&self, reading: playground::Reading) -> Result<Value, String> {
        match &self.target {
            Target::Manifest(manifest) => parsed(&playground::build_as(
                &json!({ "manifest": manifest, "files": self.files }).to_string(),
                reading,
            )),
            Target::Contract(file) => {
                let mut files = self.files.clone();
                let source = files.remove(file).unwrap_or_default();
                let input = json!({ "file": file, "source": source, "files": files }).to_string();
                // A file without `contract`, a module, checked alone as `lucidc check` checks it.
                let module = source.as_str().and_then(|s| Parser::parse_partial(s).0);
                match module.is_some_and(|m| m.library) {
                    true => parsed(&playground::check_module(&input)),
                    false => parsed(&playground::compile(&input)),
                }
            }
        }
    }
}
// A path from a project's folder, its steps, `..` included: none for an absolute path.
fn relative(path: &str) -> Option<Vec<&str>> {
    let steps: Vec<&str> = path
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    let absolute = path.starts_with('/') || path.contains('\\') || path.contains(':');
    (!absolute && !steps.is_empty()).then_some(steps)
}

// What only the command line does: a project on disk, Clarinet, and `lucidc test`, each by running
// lucidc itself, so that the server writes nothing on its standard output but its messages.
#[cfg(feature = "cli")]
mod native {
    use super::{json, playground, Args, Checked, Given, Target, Value};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::OnceLock;

    // Whether Clarinet 4.3.0 is there, found as `lucidc check` finds it: once per process. Never in
    // the unit tests, whose program is not lucidc.
    pub fn clarinet() -> bool {
        static FOUND: OnceLock<bool> = OnceLock::new();
        *FOUND.get_or_init(|| !cfg!(test) && crate::clarinet_found(&crate::clarinet_tool()))
    }

    // The diagnostics that `lucidc ARGS --message-format json` writes, and whether it succeeded.
    fn lucidc(args: &[&str], folder: Option<&Path>) -> Result<(bool, Vec<Value>, String), String> {
        let program = std::env::current_exe().map_err(|e| format!("lucidc not found: {e}"))?;
        let mut command = Command::new(program);
        command.args(args).args(["--message-format", "json"]);
        if let Some(folder) = folder {
            command.current_dir(folder);
        }
        let out = command
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("lucidc {} did not run: {e}", args[0]))?;
        let mut diagnostics = vec![];
        let mut other = vec![];
        for line in String::from_utf8_lossy(&out.stderr).lines() {
            match serde_json::from_str::<Value>(line) {
                Ok(d) if d["type"] == "diagnostic" => diagnostics.push(d),
                _ => other.push(line.to_owned()),
            }
        }
        if out.status.code().is_none() || (!out.status.success() && diagnostics.is_empty()) {
            return Err(format!(
                "a fault of lucidc {}: {}; {}",
                args[0],
                out.status,
                other.join("\n").trim()
            ));
        }
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        Ok((out.status.success(), diagnostics, stdout))
    }

    // The files given, written in a temporary folder and checked there by `lucidc check`, Clarinet
    // included; the Clarity, when asked, from the stages of the playground's module.
    pub fn check_given(given: &Given, clarity: bool) -> Result<Checked, String> {
        let work = tempfile::tempdir().map_err(|e| e.to_string())?;
        // As many folders down as the files go up (`../deps/feed.clar`).
        let up = (given.files.keys())
            .filter_map(|p| super::relative(p))
            .map(|steps| {
                let mut depth: i64 = 0;
                let mut lowest: i64 = 0;
                for step in steps {
                    depth += if step == ".." { -1 } else { 1 };
                    lowest = lowest.min(depth);
                }
                -lowest
            })
            .max()
            .unwrap_or(0);
        let mut root = work.path().to_owned();
        for level in 0..up {
            root.push(format!("project-{level}"));
        }
        for (path, text) in given.files {
            let file = root.join(path);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&file, text.as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
        }
        let args: Vec<&str> = match &given.target {
            Target::Manifest(manifest) => vec!["check", "--manifest", manifest],
            Target::Contract(file) => vec!["check", file],
        };
        let (ok, diagnostics, _) = lucidc(&args, Some(&root))?;
        // `lucidc check` names the files of a project by their absolute paths: each is named as
        // it was given, from the project's folder.
        let mut folders = vec![];
        let mut folder = root.clone();
        for up in 0..=up {
            let back = "../".repeat(up as usize);
            if let Ok(canonical) = folder.canonicalize() {
                folders.push((format!("{}/", canonical.display()), back.clone()));
            }
            folders.push((format!("{}/", folder.display()), back));
            folder.pop();
        }
        let diagnostics = (diagnostics.into_iter())
            .map(|d| {
                let mut text = d.to_string();
                for (absolute, given) in &folders {
                    text = text.replace(absolute.as_str(), given);
                }
                serde_json::from_str(&text).unwrap_or(d)
            })
            .collect();
        let contracts = match clarity {
            true => Some(super::contracts(&given.build(playground::Reading::Given)?)),
            false => None,
        };
        Ok(Checked {
            ok,
            clarinet: true,
            diagnostics,
            contracts,
        })
    }

    // The manifest of a project on disk: `dir/lucid.json`, or `dir` when it names one.
    fn manifest(dir: &str) -> Result<PathBuf, String> {
        let path = std::path::absolute(Path::new(dir)).map_err(|e| format!("`{dir}`: {e}"))?;
        let manifest = match path.is_file() && path.file_name().is_some_and(|n| n == "lucid.json") {
            true => path.clone(),
            false => path.join("lucid.json"),
        };
        if !manifest.is_file() {
            return Err(format!(
                "no lucid.json in `{}`: give the folder that holds the project's lucid.json",
                path.display()
            ));
        }
        Ok(manifest)
    }

    // A project on disk: `lucidc check` on it when Clarinet is there, the stages of the playground's
    // module reading the disk otherwise, and for its Clarity.
    pub fn check_dir(dir: &str, clarity: bool) -> Result<Checked, String> {
        let manifest = manifest(dir)?;
        let shown = manifest.display().to_string();
        let build = || {
            super::parsed(&playground::build_as(
                &json!({ "manifest": shown, "files": {} }).to_string(),
                playground::Reading::Disk,
            ))
        };
        if !clarinet() {
            return Ok(Checked::built(&build()?, false, clarity));
        }
        let (ok, diagnostics, _) = lucidc(&["check", "--manifest", &shown], None)?;
        let contracts = match clarity {
            true => Some(super::contracts(&build()?)),
            false => None,
        };
        Ok(Checked {
            ok,
            clarinet: true,
            diagnostics,
            contracts,
        })
    }

    // `lucid_from_clarity` on a deployed contract: the playground's `import`, given the answers of
    // the node as `lucidc import ADDRESS.name` asks for them (deps.rs, `ask`), one contract after
    // the other, until it has the project or its refusal.
    pub fn from_id(
        id: &str,
        api: Option<&str>,
        keep_names: bool,
        allow_abi_change: bool,
    ) -> Result<Value, String> {
        if let Some(api) = api {
            if !api.starts_with("https://") && !api.starts_with("file://") {
                return Err(format!(
                    "`api` is the URL of a node, `https://…`, not `{api}`"
                ));
            }
        }
        let mut answers = serde_json::Map::new();
        loop {
            let input = json!({
                "import": id,
                "api": api,
                "keep_names": keep_names,
                "allow_abi_change": allow_abi_change,
                "answers": answers,
            });
            let out = super::parsed(&playground::import(&input.to_string()))?;
            let Some(next) = out["next"]["id"].as_str() else {
                return fetched(out);
            };
            let (base, served, body) = crate::deps::ask(next, api).map_err(|e| unanswered(&e))?;
            let text = |bytes: Option<Vec<u8>>| match bytes {
                None => Ok(Value::Null),
                Some(bytes) => String::from_utf8(bytes)
                    .map(Value::String)
                    .map_err(|_| format!("{base} answered for `{next}` a body that is not UTF-8")),
            };
            let answer = json!({ "interface": text(served)?, "source": text(body)? });
            answers.insert(next.to_owned(), answer);
        }
    }
    // The project, or the refusal of the import; an id that names no contract of the node, or that
    // the node serves wrongly, refused as an input that the tool cannot use.
    fn fetched(out: Value) -> Result<Value, String> {
        let diagnostics = out["diagnostics"].as_array().into_iter().flatten();
        let fetching: Vec<&str> = diagnostics
            .filter(|d| d["origin"] == "cli")
            .filter_map(|d| d["message"].as_str())
            .collect();
        match fetching.first() {
            Some(message) if message.contains("is not deployed") => Err(format!(
                "{message}: check the contract's address and name, and its network, SP or SM \
                 on mainnet, ST or SN on testnet"
            )),
            Some(message) if message.contains("is not the id of") => Err(format!(
                "{message}: give `SP….name` on mainnet, `ST….name` on testnet"
            )),
            Some(message) => Err((*message).to_owned()),
            None => Ok(out),
        }
    }
    // A request that the node did not answer, and what to do.
    fn unanswered(error: &str) -> String {
        if error.contains(" 429") {
            return format!(
                "{error}: the node refused the request, too many requests; wait a minute, then \
                 call again"
            );
        }
        if error.contains("curl, which is not in the PATH") {
            return error.to_owned();
        }
        format!(
            "{error}: the node did not answer; check that this machine reaches it, or give \
             another node in `api`, then call again"
        )
    }

    // The last lines of a log, at most about 4,000 bytes.
    fn tail(log: &str) -> String {
        let lines: Vec<&str> = log.lines().collect();
        let mut start = lines.len();
        let mut size = 0;
        while start > 0 && size + lines[start - 1].len() < 4_000 && lines.len() - start < 40 {
            start -= 1;
            size += lines[start].len() + 1;
        }
        lines[start..].join("\n")
    }

    // `lucid_test`: `lucidc test` on the project of `dir`.
    pub fn test(args: Args) -> Result<Value, String> {
        let manifest = manifest(args.text("dir")?.unwrap_or(""))?;
        let shown = manifest.display().to_string();
        let mut command = vec!["test".to_owned(), "--manifest".into(), shown];
        if let Some(runs) = args.number("runs", 1, u32::MAX as i64)? {
            command.extend(["--runs".into(), runs.to_string()]);
        }
        if let Some(seed) = args.number("seed", i32::MIN as i64, i32::MAX as i64)? {
            command.extend(["--seed".into(), seed.to_string()]);
        }
        if args.flag("bail")? {
            command.push("--bail".into());
        }
        let command: Vec<&str> = command.iter().map(String::as_str).collect();
        let (ok, diagnostics, log) = lucidc(&command, None)?;
        Ok(json!({ "ok": ok, "diagnostics": diagnostics, "log": tail(&log) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_tools() -> Vec<&'static Value> {
        tools().collect()
    }

    // What the hosts take: a name of `[a-z_]` under `lucid_`, at most 30 characters, a
    // description of at most 500, a parameter's of at most 150 (Chrome's guidance for WebMCP),
    // the instructions under the 4,096 characters that Claude Code keeps; each host a known one,
    // each handler `lucidc` or `page`.
    #[test]
    fn the_table_fits_its_hosts() {
        let mut names = vec![];
        for tool in table_tools() {
            let name = tool["name"].as_str().unwrap();
            assert!(name.starts_with("lucid_") && name.len() <= 30, "{name}");
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{name}"
            );
            let description = tool["description"].as_str().unwrap();
            assert!(
                description.chars().count() <= 500,
                "{name}: {} characters",
                description.chars().count()
            );
            assert!(tool["title"].is_string(), "{name}");
            for (key, p) in tool["inputSchema"]["properties"].as_object().unwrap() {
                let said = p["description"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{name}.{key}"));
                assert!(
                    said.chars().count() <= 150,
                    "{name}.{key}: {}",
                    said.chars().count()
                );
            }
            assert_eq!(tool["inputSchema"]["type"], "object");
            assert_eq!(tool["outputSchema"]["type"], "object");
            let hosts = tool["hosts"].as_array().unwrap();
            for host in hosts {
                assert!(
                    host == "mcp" || host == "web" || host == "playground",
                    "{name}: {host}"
                );
            }
            // The playground's page registers the tools of every page too: a tool of both would
            // be registered twice, which WebMCP refuses; and the page runs the playground's.
            if hosts.contains(&json!("playground")) {
                assert_eq!(hosts, &vec![json!("playground")], "{name}");
                assert_eq!(tool["handler"], "page", "{name}");
            }
            assert!(
                tool["handler"] == "lucidc" || tool["handler"] == "page",
                "{name}"
            );
            assert!(
                tool["hints"]["read_only"].is_boolean()
                    && tool["hints"]["untrusted_output"].is_boolean()
                    && tool["hints"]["open_world"].is_boolean(),
                "{name}"
            );
            // A tool of `lucidc mcp` names its command, a command of `lucidc --help`.
            if hosts.contains(&json!("mcp")) {
                let command = tool["command"].as_str().unwrap_or_else(|| panic!("{name}"));
                let words: Vec<&str> = command.split(' ').take(2).collect();
                assert!(
                    words[0] == "lucidc"
                        && crate::HELP.contains(&format!("       {} ", words.join(" "))),
                    "{name}: `{command}`"
                );
            } else {
                assert!(tool["command"].is_null(), "{name}");
            }
            names.push(name);
        }
        let said = instructions();
        assert!(
            said.chars().count() <= 4_096,
            "{} characters",
            said.chars().count()
        );
        // The first 512 characters stand alone (Codex's guidance): they name the loop's tools.
        let head: String = said.chars().take(512).collect();
        for tool in ["lucid_docs_search", "lucid_check"] {
            assert!(
                head.contains(tool),
                "{tool} is not in the first 512 characters"
            );
        }
        for word in said.split(|c: char| !(c.is_ascii_lowercase() || c == '_')) {
            if word.starts_with("lucid_") {
                assert!(names.contains(&word), "the instructions name `{word}`");
            }
        }
    }

    // Each host gets its annotations, the properties of its own, and every definition it names.
    #[test]
    fn each_host_gets_its_own_definitions() {
        let mcp = list(Host::Mcp);
        let web = list(Host::Web);
        let check = |tools: &[Value]| {
            tools
                .iter()
                .find(|t| t["name"] == "lucid_check")
                .unwrap()
                .clone()
        };
        assert!(check(&mcp)["inputSchema"]["properties"]["dir"].is_object());
        assert!(check(&web)["inputSchema"]["properties"]["dir"].is_null());
        assert!(!check(&mcp).to_string().contains("x-hosts"));
        assert!(check(&mcp)["outputSchema"]["$defs"]["diagnostic"].is_object());
        assert!(mcp.iter().any(|t| t["name"] == "lucid_test"));
        assert!(!web.iter().any(|t| t["name"] == "lucid_test"));
        assert!(!mcp.iter().any(|t| t["name"] == "lucid_playground_link"));
        let from = web
            .iter()
            .find(|t| t["name"] == "lucid_from_clarity")
            .unwrap();
        assert_eq!(
            from["annotations"],
            json!({"readOnlyHint": true, "untrustedContentHint": true})
        );
        let test = mcp.iter().find(|t| t["name"] == "lucid_test").unwrap();
        assert_eq!(test["annotations"]["readOnlyHint"], false);
        // For WebMCP, the output is the result or a refusal, the definitions at the root.
        let schema = &check(&web)["outputSchema"];
        assert_eq!(
            schema["anyOf"][0],
            tools().find(|t| t["name"] == "lucid_check").unwrap()["outputSchema"]
        );
        assert_eq!(schema["anyOf"][1]["required"], json!(["error"]));
        assert!(schema["$defs"]["diagnostic"].is_object());
        assert!(check(&mcp)["outputSchema"].get("anyOf").is_none());
        let playground = list(Host::Playground);
        assert!(!playground.is_empty());
        for tool in &playground {
            let name = tool["name"].as_str().unwrap();
            assert!(name.starts_with("lucid_playground_"), "{name}");
            assert!(!web.iter().chain(&mcp).any(|t| t["name"] == name), "{name}");
        }
        let write = playground
            .iter()
            .find(|t| t["name"] == "lucid_playground_write_file")
            .unwrap();
        assert_eq!(
            write["annotations"],
            json!({"readOnlyHint": false, "untrustedContentHint": true})
        );
        let mut page = vec!["lucid_playground_link"];
        page.extend(playground.iter().map(|t| t["name"].as_str().unwrap()));
        assert_eq!(page_tools(), page);
        let refused = call(Host::Web, "lucid_check", &json!({"dir": "."}));
        assert!(matches!(refused, Some(Err(m)) if m.contains("takes no `dir`")));
        assert!(call(Host::Web, "lucid_test", &json!({})).is_none());
        // A deployed contract is fetched by `lucidc mcp`, and by the playground's own tool.
        let from = |tools: &[Value]| {
            (tools.iter())
                .find(|t| t["name"] == "lucid_from_clarity")
                .unwrap()
                .clone()
        };
        assert!(from(&mcp)["inputSchema"]["properties"]["id"].is_object());
        assert_eq!(from(&mcp)["annotations"]["openWorldHint"], true);
        assert_eq!(check(&mcp)["annotations"]["openWorldHint"], false);
        assert!(from(&web)["inputSchema"]["properties"]["id"].is_null());
        assert!(from(&web)["inputSchema"]["properties"]["api"].is_null());
        let refused = call(Host::Web, "lucid_from_clarity", &json!({"id": "SP1.x"}));
        assert!(
            matches!(&refused, Some(Err(m)) if m.contains("lucid_playground_import")),
            "{refused:?}"
        );
    }

    // `lucid_new` takes the templates of `lucidc new`, and gives the files that it writes.
    #[test]
    fn new_gives_the_files_of_a_template() {
        let tool = tools().find(|t| t["name"] == "lucid_new").unwrap();
        let names: Vec<&str> = crate::new::TEMPLATES.iter().map(|(n, ..)| *n).collect();
        assert_eq!(
            tool["inputSchema"]["properties"]["template"]["enum"],
            json!(names)
        );
        let open = tools()
            .find(|t| t["name"] == "lucid_playground_open")
            .unwrap();
        assert_eq!(
            open["inputSchema"]["properties"]["template"]["enum"],
            json!(names)
        );
        let out = call(Host::Mcp, "lucid_new", &json!({"name": "vault"}))
            .unwrap()
            .unwrap();
        assert_eq!(out["template"], "token");
        let files = out["files"].as_object().unwrap();
        let expected: Vec<(String, String)> = crate::new::files("vault", "token").unwrap();
        assert_eq!(files.len(), expected.len());
        for (path, text) in &expected {
            assert_eq!(files[path], json!(text), "{path}");
        }
        assert!(files["README.md"]
            .as_str()
            .unwrap()
            .starts_with("# vault\n"));
        assert!(files["lucid.json"]
            .as_str()
            .unwrap()
            .contains(crate::manifest::VERSION));
        let dao = call(
            Host::Web,
            "lucid_new",
            &json!({"name": "d", "template": "dao"}),
        )
        .unwrap()
        .unwrap();
        assert!(dao["files"]["src/Council.luc"].is_string());
        for (args, said) in [
            (json!({}), "needs `name`"),
            (json!({"name": "a/b"}), "the name of its folder"),
            (
                json!({"name": "x", "template": "nope"}),
                "unknown template `nope`: token",
            ),
        ] {
            let refused = call(Host::Mcp, "lucid_new", &args).unwrap();
            assert!(
                matches!(&refused, Err(m) if m.contains(said)),
                "{args}: {refused:?}"
            );
        }
    }

    // The page about agents lists every tool, of `lucidc mcp` and of the site.
    #[test]
    fn docs_agents_lists_every_tool() {
        let page = include_str!("../docs/agents.md");
        for tool in tools() {
            let name = tool["name"].as_str().unwrap();
            assert!(
                page.contains(&format!("`{name}`")),
                "docs/agents.md does not name {name}"
            );
        }
    }

    fn checked(args: Value) -> Value {
        call(Host::Mcp, "lucid_check", &args).unwrap().unwrap()
    }
    const GOOD: &str = "contract Main {\n    public fn f(): Result<bool, uint> {\n        return ok(true);\n    }\n}\n";
    const BAD: &str = "contract Main {\n    public fn f(): Result<bool, uint> {\n        return ok(truee);\n    }\n}\n";

    #[test]
    fn check_takes_a_contract_or_a_project_and_a_compile_error_is_a_result() {
        let out = checked(json!({"files": {"Main.luc": GOOD}, "clarity": true}));
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["clarinet"], false);
        assert!(out["contracts"][0]["clarity"]
            .as_str()
            .unwrap()
            .contains("(define-public (f)"));
        let out = checked(json!({"files": {"Main.luc": BAD}}));
        assert_eq!(
            (out["ok"].clone(), out["errors"].clone()),
            (json!(false), json!(1)),
            "{out}"
        );
        assert_eq!(out["diagnostics"][0]["file"], "Main.luc");
        assert!(out.get("contracts").is_none());
        let manifest = r#"{ "contracts": [{ "name": "main", "source": "src/Main.luc" }] }"#;
        let out = checked(json!({"files": {"lucid.json": manifest, "src/Main.luc": BAD}}));
        assert_eq!(out["diagnostics"][0]["file"], "src/Main.luc", "{out}");
        // A file that the project does not hold is missing, whatever the disk holds.
        let out = checked(
            json!({"files": {"lucid.json": r#"{ "contracts": [{ "name": "c", "source": "Cargo.toml" }] }"#}}),
        );
        assert_eq!(out["ok"], false);
        assert!(
            out["diagnostics"][0]["message"]
                .as_str()
                .unwrap()
                .contains("No such file"),
            "{out}"
        );
        for (args, said) in [
            (json!({}), "give `files`"),
            (json!({"files": {}}), "is empty"),
            (
                json!({"files": {"/etc/x.luc": GOOD}}),
                "not a path from the project's folder",
            ),
            (
                json!({"files": {"A.luc": GOOD, "B.luc": GOOD}}),
                "name the one that holds the contract",
            ),
            (
                json!({"files": {"A.luc": GOOD}, "file": "B.luc"}),
                "does not hold",
            ),
            (
                json!({"files": {"A.luc": 3}}),
                "gives the text of each file",
            ),
            (json!({"dir": "/nowhere/at/all"}), "no lucid.json in"),
            (
                json!({"clarity": "yes", "files": {"A.luc": GOOD}}),
                "true or false",
            ),
        ] {
            let refused = call(Host::Mcp, "lucid_check", &args).unwrap();
            assert!(
                matches!(&refused, Err(m) if m.contains(said)),
                "{args}: {refused:?}"
            );
        }
    }

    // A module, a file without `contract`, checked alone as `lucidc check lib/Math.luc` checks it:
    // with the module that it imports, its error at its line, and no contract.
    #[test]
    fn check_takes_a_module() {
        let math = "fn half(a: uint): uint {\n    return a / 2;\n}\n";
        let fees = "import { half } from \"./Math.luc\";\n\nfn fee(a: uint): uint {\n    \
                    return half(a) + 1;\n}\n";
        let out = checked(json!({"files": {"lib/Math.luc": math}, "clarity": true}));
        assert_eq!(
            (out["ok"].clone(), out["errors"].clone()),
            (json!(true), json!(0)),
            "{out}"
        );
        assert_eq!(out["contracts"], json!([]), "{out}");
        let files = json!({"lib/Math.luc": math, "lib/Fees.luc": fees});
        let out = checked(json!({"files": files, "file": "lib/Fees.luc"}));
        assert_eq!(out["ok"], true, "{out}");
        let wrong = math.replace("a / 2", "a > 2");
        let files = json!({"lib/Math.luc": wrong, "lib/Fees.luc": fees});
        let out = checked(json!({"files": files, "file": "lib/Fees.luc"}));
        assert_eq!(out["ok"], false, "{out}");
        assert_eq!(out["diagnostics"][0]["file"], "lib/Math.luc", "{out}");
        assert_eq!(out["diagnostics"][0]["range"]["start"]["line"], 2, "{out}");
    }

    #[test]
    fn check_reads_a_project_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(
            dir.path().join("lucid.json"),
            r#"{ "contracts": [{ "name": "main", "source": "src/Main.luc" }] }"#,
        )
        .unwrap();
        std::fs::write(dir.path().join("src/Main.luc"), BAD).unwrap();
        let out = checked(json!({"dir": dir.path().display().to_string()}));
        assert_eq!(out["ok"], false);
        let file = out["diagnostics"][0]["file"].as_str().unwrap();
        assert!(
            file.ends_with("src/Main.luc") && file.starts_with('/'),
            "{file}"
        );
        std::fs::write(dir.path().join("src/Main.luc"), GOOD).unwrap();
        let out = checked(
            json!({"dir": dir.path().join("lucid.json").display().to_string(), "clarity": true}),
        );
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(out["contracts"][0]["name"], "main");
    }

    #[test]
    fn format_and_from_clarity() {
        let out = call(
            Host::Mcp,
            "lucid_format",
            &json!({"source": "contract  A {}"}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            out,
            json!({"ok": true, "formatted": "contract A {}\n", "changed": true, "diagnostics": []})
        );
        let out = call(
            Host::Mcp,
            "lucid_format",
            &json!({"source": "contract A {", "file": "src/A.luc"}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(out["ok"], false);
        assert_eq!(out["diagnostics"][0]["file"], "src/A.luc");
        let counter = "(define-data-var n uint u0)\n(define-public (bump) (begin (var-set n (+ (var-get n) u1)) (ok (var-get n))))\n";
        let out = call(
            Host::Mcp,
            "lucid_from_clarity",
            &json!({"source": counter, "name": "counter", "clarity_version": 2}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(out["ok"], true, "{out}");
        assert!(
            out["files"]["src/Counter.luc"]
                .as_str()
                .unwrap()
                .contains("contract Counter"),
            "{out}"
        );
        assert!(out["files"]["lucid.json"].is_string());
        let calls = "(define-read-only (price) (contract-call? .feed get-price))\n";
        let out = call(
            Host::Mcp,
            "lucid_from_clarity",
            &json!({"source": calls, "name": "reader", "clarity_version": 2}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(out["ok"], false);
        assert!(out["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains(".feed"));
        let feed = "(define-read-only (get-price) (ok u1))\n";
        let out = call(Host::Mcp, "lucid_from_clarity", &json!({"source": calls, "name": "reader", "clarity_version": 2, "dependencies": {"feed": feed}})).unwrap().unwrap();
        assert_eq!(out["ok"], true, "{out}");
        let refused = call(
            Host::Mcp,
            "lucid_from_clarity",
            &json!({"source": counter, "name": "counter", "clarity_version": 9}),
        )
        .unwrap();
        assert!(
            matches!(&refused, Err(m) if m.contains("from 1 to 7")),
            "{refused:?}"
        );
        for (args, said) in [
            (
                json!({"source": counter}),
                "`name` is the contract's deployment name",
            ),
            (
                json!({"source": counter, "name": "counter"}),
                "`clarity_version` is the Clarity version",
            ),
            (json!({}), "give `source`"),
            (
                json!({"id": "SP000000000000000000002Q6VF78.pox-4", "source": counter}),
                "give `id` without `source`",
            ),
            (
                json!({"source": counter, "name": "c", "clarity_version": 2, "api": "https://x"}),
                "`api` goes with `id`",
            ),
            (
                json!({"id": "SP000000000000000000002Q6VF78.pox-4", "api": "http://x"}),
                "`api` is the URL of a node",
            ),
        ] {
            let refused = call(Host::Mcp, "lucid_from_clarity", &args).unwrap();
            assert!(
                matches!(&refused, Err(m) if m.contains(said)),
                "{args}: {refused:?}"
            );
        }
    }

    #[test]
    fn docs_search_and_read() {
        let out = call(Host::Mcp, "lucid_docs_search", &json!({"query": "unwrap!"}))
            .unwrap()
            .unwrap();
        assert_eq!(out["type"], "docs-search");
        assert_eq!(
            out,
            search::results_json("unwrap!", search::LIMIT, Scope::User)
        );
        let out = call(Host::Mcp, "lucid_docs_read", &json!({"id": "storage#maps"}))
            .unwrap()
            .unwrap();
        assert_eq!(out["id"], "storage#maps");
        let url = "https://bertho-zero.github.io/lucid/docs/warnings/#unused-binding";
        let out = call(Host::Mcp, "lucid_docs_read", &json!({"id": url}))
            .unwrap()
            .unwrap();
        assert_eq!(out["id"], "warnings#unused-binding", "{out}");
        let out = call(
            Host::Mcp,
            "lucid_docs_read",
            &json!({"id": "https://bertho-zero.github.io/lucid/docs/storage/index.md"}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(out["id"], "storage");
        let out = call(Host::Mcp, "lucid_docs_read", &json!({}))
            .unwrap()
            .unwrap();
        assert_eq!(out["type"], "docs-contents");
        for (args, said) in [
            (
                json!({"id": "nothing"}),
                "lucid_docs_search finds a section",
            ),
            (
                json!({"id": "storage#nothing"}),
                "has no section `#nothing`",
            ),
            (
                json!({"id": "https://example.com/x"}),
                "is no page or section",
            ),
            (
                json!({"id": "storage", "offset": 99_999_999}),
                "offset 99999999",
            ),
        ] {
            let refused = call(Host::Mcp, "lucid_docs_read", &args).unwrap();
            assert!(
                matches!(&refused, Err(m) if m.contains(said)),
                "{args}: {refused:?}"
            );
        }
        let refused = call(
            Host::Mcp,
            "lucid_docs_search",
            &json!({"query": "x", "limit": 16}),
        )
        .unwrap();
        assert!(
            matches!(&refused, Err(m) if m.contains("from 1 to 15")),
            "{refused:?}"
        );
    }
}
