//! Runs llama.cpp's `llama-server` (bundled with the app) as a child process
//! and talks to its OpenAI-compatible API on localhost.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};

pub const PORT: u16 = 8089;

#[derive(Default)]
pub struct ServerState {
    child: Mutex<Option<Child>>,
    model: Mutex<Option<String>>,
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

/// Finds the bundled llama-server next to the app's resources.
pub fn find_server(app: &AppHandle) -> Option<PathBuf> {
    let res = app.path().resource_dir().ok()?;
    [res.join("llama"), res.join("resources").join("llama")]
        .into_iter()
        .map(|d| d.join(exe_name()))
        .find(|p| p.exists())
}

fn log_path(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("server.log")
}

fn base_url() -> String {
    format!("http://127.0.0.1:{PORT}")
}

fn stop_inner(state: &ServerState) {
    if let Some(mut child) = state.child.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    *state.model.lock().unwrap() = None;
}

pub fn shutdown(app: &AppHandle) {
    stop_inner(&app.state::<ServerState>());
}

#[tauri::command]
pub fn start_server(
    app: AppHandle,
    state: State<'_, ServerState>,
    model_path: String,
    ctx: u32,
    gpu_layers: i32,
    extra_args: Option<String>,
) -> Result<String, String> {
    stop_inner(&state);

    let exe = find_server(&app).ok_or(
        "The llama.cpp engine (llama-server) wasn't found in the app folder. \
         Reinstall from the installer built on GitHub.",
    )?;
    if !std::path::Path::new(&model_path).exists() {
        return Err(format!("Model file not found: {model_path}"));
    }

    let log = File::create(log_path(&app)).map_err(|e| e.to_string())?;
    let log2 = log.try_clone().map_err(|e| e.to_string())?;

    let mut cmd = Command::new(&exe);
    cmd.arg("-m")
        .arg(&model_path)
        .args(["--host", "127.0.0.1"])
        .args(["--port", &PORT.to_string()])
        .args(["-c", &ctx.to_string()])
        .args(["-ngl", &gpu_layers.to_string()])
        .arg("--jinja")
        // One request at a time with the full context (agents take turns on the GPU).
        .args(["-np", "1"]);
    if let Some(extra) = extra_args {
        cmd.args(extra.split_whitespace());
    }
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.stdout(Stdio::from(log)).stderr(Stdio::from(log2));

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Couldn't start llama-server: {e}"))?;
    *state.child.lock().unwrap() = Some(child);
    *state.model.lock().unwrap() = Some(model_path);
    Ok(base_url())
}

#[tauri::command]
pub fn stop_server(state: State<'_, ServerState>) {
    stop_inner(&state);
}

#[derive(Serialize)]
pub struct Status {
    running: bool,
    ready: bool,
    model: Option<String>,
    exit_code: Option<i32>,
}

#[tauri::command]
pub async fn server_status(state: State<'_, ServerState>) -> Result<Status, String> {
    let (running, exit_code) = {
        let mut guard = state.child.lock().unwrap();
        match guard.as_mut() {
            None => (false, None),
            Some(child) => match child.try_wait() {
                Ok(Some(code)) => {
                    *guard = None;
                    (false, code.code())
                }
                Ok(None) => (true, None),
                Err(_) => (false, None),
            },
        }
    };
    let model = state.model.lock().unwrap().clone();
    let mut ready = false;
    if running {
        let client = reqwest::Client::new();
        if let Ok(resp) = client
            .get(format!("{}/health", base_url()))
            .timeout(Duration::from_secs(2))
            .send()
            .await
        {
            ready = resp.status().is_success();
        }
    }
    Ok(Status {
        running,
        ready,
        model,
        exit_code,
    })
}

/// Last few KB of the engine's output, for troubleshooting.
#[tauri::command]
pub fn server_log(app: AppHandle) -> String {
    let Ok(mut f) = File::open(log_path(&app)) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(8000);
    let _ = f.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).to_string()
}

/// Where an agent sends its requests. Empty URL = the built-in local engine.
#[derive(serde::Deserialize, Default)]
pub struct Endpoint {
    #[serde(default)]
    url: String,
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    model: String,
}

/// Builds the request for the agent's model server (built-in engine by default).
fn chat_request(body: &mut Value, endpoint: Option<Endpoint>, port: u16) -> (String, reqwest::RequestBuilder) {
    let ep = endpoint.unwrap_or_default();
    let url = if ep.url.trim().is_empty() {
        format!("http://127.0.0.1:{port}/v1/chat/completions")
    } else {
        let base = ep.url.trim().trim_end_matches('/');
        if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{base}/chat/completions")
        }
    };
    if !ep.model.trim().is_empty() {
        body["model"] = Value::String(ep.model.trim().to_string());
    }
    let mut req = reqwest::Client::new().post(&url).timeout(Duration::from_secs(1800));
    if !ep.api_key.trim().is_empty() {
        req = req.bearer_auth(ep.api_key.trim());
    }
    (url, req)
}

/// Sends one chat-completions request (OpenAI format) and waits for the whole answer.
#[tauri::command]
pub async fn chat(mut body: Value, endpoint: Option<Endpoint>, port: Option<u16>) -> Result<Value, String> {
    let (url, req) = chat_request(&mut body, endpoint, port.unwrap_or(PORT));
    let resp = req
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Model server not reachable ({url}): {e}"))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Engine error {status}: {text}"));
    }
    serde_json::from_str(&text).map_err(|e| format!("Bad response from engine: {e}"))
}

#[derive(Clone, Serialize)]
struct Delta {
    req_id: String,
    content: String,
    reasoning: String,
}

/// Same as `chat`, but streams the answer: emits "chat-delta" events as text arrives
/// and returns the assembled message (including tool calls) at the end.
#[tauri::command]
pub async fn chat_stream(
    app: AppHandle,
    mut body: Value,
    endpoint: Option<Endpoint>,
    port: Option<u16>,
    req_id: String,
) -> Result<Value, String> {
    use futures_util::StreamExt;
    use tauri::Emitter;
    body["stream"] = Value::Bool(true);
    let (url, req) = chat_request(&mut body, endpoint, port.unwrap_or(PORT));
    let resp = req
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Model server not reachable ({url}): {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("Engine error {status}: {text}"));
    }
    let is_sse = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.contains("event-stream"))
        .unwrap_or(false);
    if !is_sse {
        // Server ignored streaming: treat as a normal response.
        let text = resp.text().await.map_err(|e| e.to_string())?;
        return serde_json::from_str(&text).map_err(|e| format!("Bad response from engine: {e}"));
    }

    let mut content = String::new();
    let mut reasoning = String::new();
    let mut calls: Vec<Value> = Vec::new();
    let mut timings = Value::Null;
    let mut usage = Value::Null;
    let mut finish = Value::Null;
    let mut buf = String::new();
    let mut stream = resp.bytes_stream();
    let mut last_emit = std::time::Instant::now();
    let (mut pend_c, mut pend_r) = (String::new(), String::new());

    'outer: while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        buf.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(pos) = buf.find('\n') {
            let line = buf[..pos].trim().to_string();
            buf.drain(..=pos);
            let Some(data) = line.strip_prefix("data:") else { continue };
            let data = data.trim();
            if data == "[DONE]" {
                break 'outer;
            }
            let Ok(ev) = serde_json::from_str::<Value>(data) else { continue };
            if let Some(t) = ev.get("timings") {
                timings = t.clone();
            }
            if let Some(u) = ev.get("usage").filter(|u| !u.is_null()) {
                usage = u.clone();
            }
            let Some(choice) = ev.pointer("/choices/0") else { continue };
            if let Some(f) = choice.get("finish_reason").filter(|f| !f.is_null()) {
                finish = f.clone();
            }
            let Some(delta) = choice.get("delta") else { continue };
            if let Some(c) = delta.get("content").and_then(|c| c.as_str()) {
                content.push_str(c);
                pend_c.push_str(c);
            }
            if let Some(r) = delta.get("reasoning_content").and_then(|c| c.as_str()) {
                reasoning.push_str(r);
                pend_r.push_str(r);
            }
            for tc in delta.get("tool_calls").and_then(|t| t.as_array()).into_iter().flatten() {
                let idx = tc.get("index").and_then(|i| i.as_u64()).unwrap_or(calls.len() as u64) as usize;
                while calls.len() <= idx {
                    calls.push(json!({"id": "", "type": "function", "function": {"name": "", "arguments": ""}}));
                }
                let slot = &mut calls[idx];
                if let Some(id) = tc.get("id").and_then(|v| v.as_str()) {
                    slot["id"] = Value::String(id.to_string());
                }
                if let Some(n) = tc.pointer("/function/name").and_then(|v| v.as_str()) {
                    let cur = slot["function"]["name"].as_str().unwrap_or("").to_string();
                    slot["function"]["name"] = Value::String(cur + n);
                }
                if let Some(a) = tc.pointer("/function/arguments").and_then(|v| v.as_str()) {
                    let cur = slot["function"]["arguments"].as_str().unwrap_or("").to_string();
                    slot["function"]["arguments"] = Value::String(cur + a);
                }
            }
            if last_emit.elapsed() > Duration::from_millis(60) && !(pend_c.is_empty() && pend_r.is_empty()) {
                let _ = app.emit("chat-delta", Delta { req_id: req_id.clone(), content: std::mem::take(&mut pend_c), reasoning: std::mem::take(&mut pend_r) });
                last_emit = std::time::Instant::now();
            }
        }
    }
    if !(pend_c.is_empty() && pend_r.is_empty()) {
        let _ = app.emit("chat-delta", Delta { req_id, content: pend_c, reasoning: pend_r });
    }
    for (i, c) in calls.iter_mut().enumerate() {
        if c["id"].as_str().unwrap_or("").is_empty() {
            c["id"] = Value::String(format!("call_{i}_{}", chrono::Local::now().timestamp_millis()));
        }
    }
    let mut message = json!({"role": "assistant", "content": content});
    if !reasoning.is_empty() {
        message["reasoning_content"] = Value::String(reasoning);
    }
    if !calls.is_empty() {
        message["tool_calls"] = Value::Array(calls);
    }
    Ok(json!({"choices": [{"message": message, "finish_reason": finish}], "timings": timings, "usage": usage}))
}
