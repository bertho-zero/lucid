// `lucidc mcp` (v0.22, step 22h): the server of the Model Context Protocol, for an agent, the
// tools of tools.rs on standard input and output, one JSON-RPC message per line. Written by hand
// and synchronous: a thread reads the lines, and the main thread answers them in their order, each
// call of a tool run on a thread of its own with the stack of lucidc's main thread, so that a
// panic becomes an error of that call, and a ping that arrives meanwhile is answered at once.
//
// Both eras of the protocol. A client of revision 2025-11-25 or before opens with `initialize`,
// whose version is negotiated, then lists and calls the tools; a client of revision 2026-07-28,
// stateless, gives the version and its capabilities in the `_meta` of each request, and may ask
// `server/discover` first. A request of neither is refused with what to send. Nothing but the
// messages goes to standard output; the server exits once its input ends and what it read is
// answered.
use crate::diagnostics::{Failure, Stage};
use crate::tools::{self, Host};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;

const HELP_HEAD: &str = "Usage: lucidc mcp [--instructions]

Runs the server of the Model Context Protocol on the standard input and output, one JSON-RPC
message per line, in the revisions 2025-11-25 and 2026-07-28: an agent's client, such as
Claude Code, Codex, Cursor or VS Code, starts it. Its tools, for this version of the
compiler:
";
const HELP_TAIL: &str = "
None writes a source file. lucid_check has Clarinet 4.3.0 validate the Clarity when it finds
it, as `lucidc check` does: the CLARINET variable, then clarinet in the PATH. See
docs/agents.md.

Options:
  --instructions  print the instructions that the server gives an agent, and exit
  -h, --help      print this help";
// The help, with the tools of the table.
fn help() -> String {
    let tools = tools::list(Host::Mcp);
    let lines: Vec<String> = (tools.iter())
        .map(|t| {
            format!(
                "  {:<20}{}",
                t["name"].as_str().unwrap_or(""),
                t["title"].as_str().unwrap_or("")
            )
        })
        .collect();
    format!("{HELP_HEAD}{}\n{HELP_TAIL}", lines.join("\n"))
}

// The revision whose requests carry their version, and those that open with `initialize`, the
// latest first; `server/discover` names the first of each.
const MODERN: &str = "2026-07-28";
const LEGACY: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";
// How long a client may keep the list of the tools and what `server/discover` gives, in
// milliseconds: they change only with lucidc.
const TTL_MS: u64 = 3_600_000;
// The stack of lucidc's main thread, which a call of a tool gets.
const STACK: usize = 8 << 20;

pub fn serve(args: impl Iterator<Item = String>) -> Result<(), Failure> {
    let mut instructions = false;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{}", help());
                return Ok(());
            }
            "--instructions" => instructions = true,
            _ => return Err(Stage::Cli.fail(format!("unknown argument for mcp `{arg}`"))),
        }
    }
    if instructions {
        println!("{}", tools::instructions());
        return Ok(());
    }
    run(io::BufReader::new(io::stdin()), io::stdout().lock());
    Ok(())
}

enum Event {
    Line(String),
    End,
    Done(Result<Value, String>),
}

// The server on `input` and `output`, until the input ends.
pub fn run(input: impl BufRead + Send + 'static, mut output: impl Write) {
    let (events, received) = mpsc::channel();
    let reader = events.clone();
    std::thread::spawn(move || {
        for line in input.lines() {
            match line {
                Ok(line) => {
                    if reader.send(Event::Line(line)).is_err() {
                        return;
                    }
                }
                Err(e) => {
                    eprintln!("lucidc mcp: standard input: {e}");
                    break;
                }
            }
        }
        let _ = reader.send(Event::End);
    });
    let mut server = Server::default();
    let mut waiting: VecDeque<String> = VecDeque::new();
    let mut ended = false;
    loop {
        let line = match waiting.pop_front() {
            Some(line) => line,
            None if ended => return,
            None => match received.recv() {
                Ok(Event::Line(line)) => line,
                Ok(Event::Done(_)) => continue,
                Ok(Event::End) | Err(_) => return,
            },
        };
        let (id, name, arguments, modern) = match server.handle(&line) {
            Handled::Nothing => continue,
            Handled::Reply(reply) => {
                if !write(&mut output, &reply) {
                    return;
                }
                continue;
            }
            Handled::Call {
                id,
                name,
                arguments,
                modern,
            } => (id, name, arguments, modern),
        };
        let done = events.clone();
        let started = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                let result = panic::catch_unwind(AssertUnwindSafe(|| {
                    tools::call(Host::Mcp, &name, &arguments)
                }));
                let result = match result {
                    Ok(Some(result)) => result,
                    Ok(None) => Err(format!("`{name}` does not run in lucidc mcp")),
                    Err(payload) => Err(fault(&name, payload.as_ref())),
                };
                let _ = done.send(Event::Done(result));
            });
        let result = match started {
            Ok(_) => loop {
                match received.recv() {
                    Ok(Event::Done(result)) => break Some(result),
                    // A ping answered at once; a cancellation of this call noted; the rest after.
                    Ok(Event::Line(line)) => match server.meanwhile(&line, &id) {
                        Meanwhile::Reply(reply) => {
                            if !write(&mut output, &reply) {
                                return;
                            }
                        }
                        Meanwhile::Cancelled => server.cancelled = true,
                        Meanwhile::Later => waiting.push_back(line),
                    },
                    Ok(Event::End) => ended = true,
                    Err(_) => break None,
                }
            },
            Err(e) => Some(Err(format!("lucidc mcp could not start the call: {e}"))),
        };
        let cancelled = std::mem::take(&mut server.cancelled);
        if let Some(result) = result.filter(|_| !cancelled) {
            if !write(&mut output, &reply(id, modern, called(result))) {
                return;
            }
        }
    }
}

// What a panic in a call gives: an error of the call.
fn fault(name: &str, payload: &(dyn std::any::Any + Send)) -> String {
    let said = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    format!(
        "{name} stopped on a fault of lucidc ({said}), not of the input; report it with the input \
         at https://github.com/bertho-zero/lucid/issues"
    )
}

// One message per line: false once the output is closed.
fn write(output: &mut impl Write, message: &Value) -> bool {
    let line = message.to_string();
    writeln!(output, "{line}")
        .and_then(|()| output.flush())
        .is_ok()
}

#[derive(Default)]
struct Server {
    // The version that `initialize` negotiated, for the requests without `_meta` that follow it.
    legacy: Option<String>,
    // Whether the call under way was cancelled: its result is not sent.
    cancelled: bool,
}
enum Handled {
    Nothing,
    Reply(Value),
    Call {
        id: Value,
        name: String,
        arguments: Value,
        modern: bool,
    },
}
enum Meanwhile {
    Reply(Value),
    Cancelled,
    Later,
}

fn server_info() -> Value {
    json!({ "name": "lucidc", "title": "Lucid", "version": crate::manual::VERSION })
}
// The response to a request: its result, with what revision 2026-07-28 adds to each.
fn reply(id: Value, modern: bool, mut result: Value) -> Value {
    if modern {
        result["resultType"] = "complete".into();
        result["_meta"] = json!({ SERVER_INFO_KEY: server_info() });
    }
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}
fn error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } })
}
// The result of `tools/call`: the tool's output, structured and as text, or its error.
fn called(result: Result<Value, String>) -> Value {
    match result {
        Ok(output) => json!({
            "content": [{ "type": "text", "text": output.to_string() }],
            "structuredContent": output,
            "isError": false,
        }),
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true,
        }),
    }
}

impl Server {
    fn handle(&mut self, line: &str) -> Handled {
        if line.trim().is_empty() {
            return Handled::Nothing;
        }
        let message: Value = match serde_json::from_str(line) {
            Ok(message) => message,
            Err(e) => {
                return Handled::Reply(error(
                    Value::Null,
                    -32700,
                    format!("Parse error: {e}; each line holds one JSON-RPC message"),
                ))
            }
        };
        let Some(object) = message.as_object() else {
            return Handled::Reply(error(
                Value::Null,
                -32600,
                "Invalid Request: a message is one JSON object; MCP has no batches",
            ));
        };
        let id = object.get("id").cloned();
        let method = object.get("method").and_then(Value::as_str);
        // A response: this server sends no request, so none is awaited.
        if method.is_none() && (object.contains_key("result") || object.contains_key("error")) {
            return Handled::Nothing;
        }
        let (Some(method), true) = (method, object.get("jsonrpc") == Some(&json!("2.0"))) else {
            return Handled::Reply(error(
                id.unwrap_or(Value::Null),
                -32600,
                "Invalid Request: a request has `\"jsonrpc\": \"2.0\"`, a `method` and an `id`",
            ));
        };
        // A notification: `notifications/initialized`, or a cancellation of a call already
        // answered; none is answered.
        let Some(id) = id else {
            return Handled::Nothing;
        };
        if !(id.is_string() || id.is_i64() || id.is_u64()) {
            return Handled::Reply(error(
                Value::Null,
                -32600,
                "Invalid Request: an `id` is a string or an integer",
            ));
        }
        let params = object.get("params").cloned().unwrap_or_else(|| json!({}));
        if !params.is_object() {
            return Handled::Reply(error(id, -32602, "Invalid params: `params` is an object"));
        }
        let version = params["_meta"][VERSION_KEY].as_str();
        match method {
            "initialize" => return Handled::Reply(self.initialize(id, &params)),
            "ping" => return Handled::Reply(reply(id, version.is_some(), json!({}))),
            _ => {}
        }
        let supported = [MODERN, LEGACY[0]];
        let modern = match version {
            Some(version) if supported.contains(&version) => {
                if version == MODERN && !params["_meta"][CAPABILITIES_KEY].is_object() {
                    return Handled::Reply(error(
                        id,
                        -32602,
                        format!("Invalid params: `_meta` gives no `{CAPABILITIES_KEY}`"),
                    ));
                }
                true
            }
            Some(version) => {
                return Handled::Reply(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {
                        "code": -32022,
                        "message": "Unsupported protocol version",
                        "data": { "supported": supported, "requested": version },
                    },
                }))
            }
            None if self.legacy.is_some() => false,
            None => {
                return Handled::Reply(error(
                    id,
                    -32602,
                    format!(
                    "Invalid params: `_meta` gives no `{VERSION_KEY}`, and no `initialize` came \
                         first: send `initialize` ({}), or give the version in the `_meta` of each \
                         request ({MODERN})",
                    LEGACY[0]
                ),
                ))
            }
        };
        match method {
            "server/discover" => Handled::Reply(reply(id, true, discover())),
            "tools/list" => {
                let mut result = json!({ "tools": tools::list(Host::Mcp) });
                if modern {
                    result["ttlMs"] = TTL_MS.into();
                    result["cacheScope"] = "public".into();
                }
                Handled::Reply(reply(id, modern, result))
            }
            "tools/call" => {
                let Some(name) = params["name"].as_str() else {
                    return Handled::Reply(error(
                        id,
                        -32602,
                        "Invalid params: `name`, the name of the tool, is a string",
                    ));
                };
                if !tools::list(Host::Mcp).iter().any(|t| t["name"] == name) {
                    return Handled::Reply(error(id, -32602, format!("Unknown tool: {name}")));
                }
                Handled::Call {
                    id,
                    name: name.to_owned(),
                    arguments: params.get("arguments").cloned().unwrap_or(Value::Null),
                    modern,
                }
            }
            _ => Handled::Reply(error(id, -32601, format!("Method not found: {method}"))),
        }
    }

    // `initialize` (2025-11-25 and before): the version asked when the server speaks it, its
    // latest otherwise.
    fn initialize(&mut self, id: Value, params: &Value) -> Value {
        let asked = params["protocolVersion"].as_str().unwrap_or_default();
        let version = LEGACY.iter().find(|v| **v == asked).unwrap_or(&LEGACY[0]);
        self.legacy = Some(version.to_string());
        reply(
            id,
            false,
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": server_info(),
                "instructions": tools::instructions(),
            }),
        )
    }

    // A line read while a call runs: a ping, answered; the cancellation of that call; or what
    // waits for the call to end.
    fn meanwhile(&mut self, line: &str, call: &Value) -> Meanwhile {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return Meanwhile::Later;
        };
        match message["method"].as_str() {
            Some("ping") if message.get("id").is_some() => match self.handle(line) {
                Handled::Reply(reply) => Meanwhile::Reply(reply),
                _ => Meanwhile::Later,
            },
            Some("notifications/cancelled") if message["params"]["requestId"] == *call => {
                Meanwhile::Cancelled
            }
            _ => Meanwhile::Later,
        }
    }
}

// `server/discover` (2026-07-28): the versions, the capabilities and the instructions.
fn discover() -> Value {
    json!({
        "supportedVersions": [MODERN, LEGACY[0]],
        "capabilities": { "tools": {} },
        "instructions": tools::instructions(),
        "ttlMs": TTL_MS,
        "cacheScope": "public",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The server on these lines, its output as JSON values.
    pub(crate) fn session(lines: &[Value]) -> Vec<Value> {
        let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let mut output = vec![];
        run(io::Cursor::new(input.into_bytes()), &mut output);
        String::from_utf8(output)
            .expect("UTF-8")
            .lines()
            .map(|l| serde_json::from_str(l).expect("one JSON message per line"))
            .collect()
    }
    fn modern(id: u64, method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({
            VERSION_KEY: MODERN,
            CAPABILITIES_KEY: {},
            "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
        });
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    }

    // The drift test: what `tools/list` gives, in both eras, is the table, and each tool of the
    // table that `lucidc mcp` lists has a handler.
    #[test]
    fn tools_list_is_the_table_and_every_tool_has_a_handler() {
        let out = session(&[
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            modern(3, "tools/list", json!({})),
        ]);
        assert_eq!(out.len(), 3, "{out:?}");
        let table = tools::list(Host::Mcp);
        assert_eq!(out[1]["result"]["tools"], Value::from(table.clone()));
        assert_eq!(out[2]["result"]["tools"], Value::from(table.clone()));
        let table_json: Value = serde_json::from_str(include_str!("tools.json")).unwrap();
        let in_table: Vec<&Value> = (table_json["tools"].as_array().unwrap().iter())
            .filter(|t| t["hosts"].as_array().unwrap().contains(&json!("mcp")))
            .collect();
        assert_eq!(table.len(), in_table.len());
        for (listed, tool) in table.iter().zip(&in_table) {
            assert_eq!(listed["name"], tool["name"]);
            assert_eq!(listed["description"], tool["description"]);
            assert_eq!(tool["handler"], "lucidc", "{}", tool["name"]);
            let name = listed["name"].as_str().unwrap();
            // Called with arguments it does not take, a tool refuses them: it has a handler.
            let refused = tools::call(Host::Mcp, name, &json!({"nothing": 1}));
            assert!(
                matches!(&refused, Some(Err(m)) if m.contains("takes no `nothing`")),
                "{name}: {refused:?}"
            );
        }
        for host in [Host::Web, Host::Playground] {
            for tool in tools::list(host) {
                let name = tool["name"].as_str().unwrap();
                let handled = tools::call(host, name, &json!({"nothing": 1}));
                assert_eq!(
                    handled.is_some(),
                    !tools::page_tools().contains(&name),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn both_handshakes_ping_and_errors() {
        let out = session(&[
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            modern(2, "server/discover", json!({})),
            json!({"jsonrpc": "2.0", "id": 3, "method": "ping"}),
            json!({"jsonrpc": "2.0", "id": 4, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "old", "version": "1"}}}),
            json!({"jsonrpc": "2.0", "id": 5, "method": "initialize", "params": {"protocolVersion": "1999-01-01"}}),
            json!({"jsonrpc": "2.0", "id": 6, "method": "resources/list"}),
            json!({"jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {"_meta": {VERSION_KEY: "1900-01-01"}}}),
            json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": {"name": "lucid_nothing"}}),
            json!({"jsonrpc": "2.0", "id": 9, "method": "tools/list", "params": {"_meta": {VERSION_KEY: MODERN}}}),
        ]);
        assert_eq!(
            out[0]["error"]["code"], -32602,
            "a request before initialize"
        );
        let discovered = &out[1]["result"];
        assert_eq!(
            discovered["supportedVersions"],
            json!([MODERN, "2025-11-25"])
        );
        assert_eq!(discovered["resultType"], "complete");
        assert_eq!(discovered["_meta"][SERVER_INFO_KEY]["name"], "lucidc");
        assert_eq!(
            discovered["instructions"],
            Value::from(tools::instructions())
        );
        assert_eq!(out[2]["result"], json!({}));
        assert_eq!(out[3]["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(out[4]["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(out[5]["error"]["code"], -32601);
        assert_eq!(out[6]["error"]["code"], -32022);
        assert_eq!(out[6]["error"]["data"]["requested"], "1900-01-01");
        assert_eq!(out[7]["error"]["code"], -32602);
        assert_eq!(out[8]["error"]["code"], -32602, "no clientCapabilities");
        assert!(tools::instructions().len() <= 4_096);
    }

    #[test]
    fn a_malformed_line_and_a_compile_error() {
        let out = session(&[
            json!("not an object"),
            modern(
                1,
                "tools/call",
                json!({"name": "lucid_format", "arguments": {"source": "contract A {"}}),
            ),
            modern(
                2,
                "tools/call",
                json!({"name": "lucid_format", "arguments": {"source": 3}}),
            ),
        ]);
        assert_eq!(out[0]["error"]["code"], -32600);
        assert_eq!(out[1]["result"]["isError"], false);
        assert_eq!(out[1]["result"]["structuredContent"]["ok"], false);
        assert_eq!(out[2]["result"]["isError"], true);
        let mut input = b"{\"jsonrpc\": \"2.0\", \"id\": 1,\n".to_vec();
        input.extend(b"\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n");
        let mut output = vec![];
        run(io::Cursor::new(input), &mut output);
        let lines: Vec<Value> = (String::from_utf8(output).unwrap().lines())
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines[0]["error"]["code"], -32700);
        assert_eq!(lines[1]["result"], json!({}));
    }
}
