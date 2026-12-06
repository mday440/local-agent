//! Minimal MCP (Model Context Protocol) client for local "stdio" servers.
//! Each server is a child process speaking JSON-RPC, one message per line.
//! Its tools are offered to the agents; calls are routed back here.

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, State};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Server {
    child: Mutex<Child>,
    stdin: Arc<Mutex<ChildStdin>>,
    pending: Pending,
    next_id: Mutex<u64>,
    tools: Value,
}

#[derive(Default)]
pub struct McpState {
    servers: Mutex<HashMap<String, Arc<Server>>>,
}

async fn send(stdin: &Mutex<ChildStdin>, msg: &Value) -> Result<(), String> {
    let mut line = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
    line.push(b'\n');
    let mut s = stdin.lock().await;
    s.write_all(&line).await.map_err(|e| format!("MCP server closed: {e}"))?;
    s.flush().await.map_err(|e| e.to_string())
}

impl Server {
    async fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = {
            let mut n = self.next_id.lock().await;
            *n += 1;
            *n
        };
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, tx);
        send(&self.stdin, &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await?;
        let resp = tokio::time::timeout(timeout, rx)
            .await
            .map_err(|_| format!("MCP server didn't answer {method} within {}s", timeout.as_secs()))?
            .map_err(|_| "MCP server stopped".to_string())?;
        if let Some(err) = resp.get("error") {
            return Err(format!("MCP error: {}", err.get("message").and_then(|m| m.as_str()).unwrap_or("unknown")));
        }
        Ok(resp.get("result").cloned().unwrap_or(Value::Null))
    }
}

fn log_path(app: &AppHandle, name: &str) -> std::path::PathBuf {
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    crate::data_dir(app).join(format!("mcp-{safe}.log"))
}

#[tauri::command]
pub async fn mcp_start(
    app: AppHandle,
    state: State<'_, McpState>,
    name: String,
    command: String,
    args: Vec<String>,
    env: HashMap<String, String>,
    cwd: Option<String>,
) -> Result<Value, String> {
    if let Some(old) = state.servers.lock().await.remove(&name) {
        let _ = old.child.lock().await.kill().await;
    }

    // On Windows, launch through cmd so npx.cmd / uvx.exe etc. resolve like in a terminal.
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(&command).args(&args);
        c
    } else {
        let mut c = Command::new(&command);
        c.args(&args);
        c
    };
    cmd.envs(&env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(dir) = cwd.filter(|d| !d.trim().is_empty() && std::path::Path::new(d).is_dir()) {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let log = log_path(&app, &name);
    let (server, tools) = connect(cmd, log).await?;
    state.servers.lock().await.insert(name, server);
    Ok(tools)
}

/// Starts the process, does the MCP handshake and lists its tools.
async fn connect(mut cmd: Command, log: std::path::PathBuf) -> Result<(Arc<Server>, Value), String> {
    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start the tool server: {e}"))?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let stderr = child.stderr.take().ok_or("no stderr")?;

    // stderr -> log file
    let log_for_task = log.clone();
    
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        let mut f = tokio::fs::File::create(log_for_task).await.ok();
        while let Ok(Some(l)) = lines.next_line().await {
            if let Some(f) = f.as_mut() {
                let _ = f.write_all(format!("{l}\n").as_bytes()).await;
            }
        }
    });

    let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
    let stdin = Arc::new(Mutex::new(stdin));
    // stdout -> responses; answer server-initiated requests we don't support.
    {
        let pending = pending.clone();
        let stdin = stdin.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let Ok(msg) = serde_json::from_str::<Value>(&l) else { continue };
                let id = msg.get("id").cloned();
                if msg.get("method").is_some() {
                    if let Some(id) = id {
                        let reply = if msg["method"] == "ping" {
                            json!({"jsonrpc": "2.0", "id": id, "result": {}})
                        } else {
                            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not supported by Shiba10G"}})
                        };
                        let _ = send(&stdin, &reply).await;
                    }
                    continue;
                }
                if let Some(n) = id.and_then(|v| v.as_u64()) {
                    if let Some(tx) = pending.lock().await.remove(&n) {
                        let _ = tx.send(msg);
                    }
                }
            }
            pending.lock().await.clear(); // wakes waiters with "stopped"
        });
    }

    let server = Arc::new(Server {
        child: Mutex::new(child),
        stdin,
        pending,
        next_id: Mutex::new(0),
        tools: Value::Null,
    });

    let init = server
        .request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "Shiba10G", "version": env!("CARGO_PKG_VERSION")}
            }),
            Duration::from_secs(120), // first run of npx/uvx may download the server
        )
        .await;
    if let Err(e) = init {
        let _ = server.child.lock().await.kill().await;
        let log = std::fs::read_to_string(&log).unwrap_or_default();
        let tail: String = log.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect();
        return Err(format!("{e}\n{tail}"));
    }
    send(&server.stdin, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await?;

    let mut tools = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..20 {
        let params = match &cursor {
            Some(c) => json!({"cursor": c}),
            None => json!({}),
        };
        let page = server.request("tools/list", params, Duration::from_secs(60)).await?;
        if let Some(arr) = page.get("tools").and_then(|t| t.as_array()) {
            tools.extend(arr.iter().cloned());
        }
        cursor = page.get("nextCursor").and_then(|c| c.as_str()).map(String::from);
        if cursor.is_none() {
            break;
        }
    }
    let tools = Value::Array(tools);
    let server = Arc::new(Server {
        tools: tools.clone(),
        ..Arc::try_unwrap(server).map_err(|_| "internal error".to_string())?
    });
    Ok((server, tools))
}

#[tauri::command]
pub async fn mcp_stop(state: State<'_, McpState>, name: String) -> Result<(), String> {
    if let Some(s) = state.servers.lock().await.remove(&name) {
        let _ = s.child.lock().await.kill().await;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct ServerInfo {
    name: String,
    running: bool,
    tools: Value,
}

#[tauri::command]
pub async fn mcp_status(state: State<'_, McpState>) -> Result<Vec<ServerInfo>, String> {
    let mut out = Vec::new();
    for (name, s) in state.servers.lock().await.iter() {
        let running = matches!(s.child.lock().await.try_wait(), Ok(None));
        out.push(ServerInfo { name: name.clone(), running, tools: s.tools.clone() });
    }
    Ok(out)
}

/// Calls a tool. Text parts are joined; other content types are summarized.
#[tauri::command]
pub async fn mcp_call(state: State<'_, McpState>, server: String, tool: String, arguments: Value) -> Result<String, String> {
    let s = state
        .servers
        .lock()
        .await
        .get(&server)
        .cloned()
        .ok_or_else(|| format!("MCP server \"{server}\" isn't running. Start it on the Tools tab."))?;
    let res = match s
        .request("tools/call", json!({"name": tool, "arguments": arguments}), Duration::from_secs(300))
        .await
    {
        Ok(r) => r,
        Err(e) => return Ok(format!("ERROR: {e}")),
    };
    let mut parts = Vec::new();
    for c in res.get("content").and_then(|c| c.as_array()).into_iter().flatten() {
        match c.get("type").and_then(|t| t.as_str()) {
            Some("text") => parts.push(c.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string()),
            Some("image") => parts.push("[image returned]".into()),
            Some("resource") => parts.push(
                c.pointer("/resource/text")
                    .and_then(|t| t.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| "[resource returned]".into()),
            ),
            Some(other) => parts.push(format!("[{other} returned]")),
            None => {}
        }
    }
    if parts.is_empty() {
        if let Some(sc) = res.get("structuredContent") {
            parts.push(sc.to_string());
        }
    }
    let text = parts.join("\n");
    let text: String = if text.chars().count() > 20_000 {
        format!("{}\n...[truncated]", text.chars().take(20_000).collect::<String>())
    } else {
        text
    };
    if res.get("isError").and_then(|b| b.as_bool()) == Some(true) {
        Ok(format!("ERROR: {text}"))
    } else {
        Ok(text)
    }
}

pub async fn shutdown(state: &McpState) {
    for (_, s) in state.servers.lock().await.drain() {
        let _ = s.child.lock().await.kill().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn handshake_list_and_call() {
        let script = r#"
import sys, json
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m or "method" not in m: continue
    if m["method"] == "initialize":
        r = {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "fake", "version": "1"}}
        # ask the client something it doesn't support, to check we answer it
        print(json.dumps({"jsonrpc":"2.0","id":"srv-1","method":"roots/list"}), flush=True)
    elif m["method"] == "tools/list":
        r = {"tools": [{"name": "echo", "description": "Echo", "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}}}]}
    elif m["method"] == "tools/call":
        r = {"content": [{"type": "text", "text": "echo: " + m["params"]["arguments"]["text"]}]}
    else:
        continue
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": r}), flush=True)
"#;
        let mut cmd = Command::new("python3");
        cmd.arg("-c").arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        let (server, tools) = connect(cmd, std::env::temp_dir().join("mcp-test.log")).await.unwrap();
        assert_eq!(tools[0]["name"], "echo");
        let r = server
            .request("tools/call", json!({"name": "echo", "arguments": {"text": "hi"}}), Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(r["content"][0]["text"], "echo: hi");
    }
}
