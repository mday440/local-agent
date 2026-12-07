//! Runs llama.cpp's `llama-server` (bundled with the app) as a child process
//! and talks to its OpenAI-compatible API on localhost.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};

pub const PORT: u16 = 8089;

/// req_ids the UI has asked to cancel mid-stream (e.g. the model is stuck in a thinking loop).
fn cancels() -> &'static Mutex<HashSet<String>> {
    static C: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Cancels an in-flight chat_stream by req_id. Returns the partial answer already produced.
#[tauri::command]
pub fn cancel_stream(req_id: String) {
    if let Ok(mut c) = cancels().lock() {
        c.insert(req_id);
    }
}

/// Up to three engines run side by side: "main" (chat), "second" (another chat or
/// vision model) and "embed" (embeddings for smarter memory).
#[derive(Default)]
pub struct ServerState {
    engines: Mutex<HashMap<String, (Child, String)>>,
}

pub fn engine_port(engine: &str) -> u16 {
    match engine {
        "voice" => crate::extras::VOICE_PORT,
        "second" => 8091,
        "embed" => 8090,
        _ => PORT,
    }
}

fn engine_name(e: Option<String>) -> String {
    match e.as_deref() {
        Some("second") => "second".into(),
        Some("embed") => "embed".into(),
        Some("voice") => "voice".into(),
        _ => "main".into(),
    }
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

fn log_path(app: &AppHandle, engine: &str) -> PathBuf {
    let name = if engine == "main" { "server.log".to_string() } else { format!("server-{engine}.log") };
    crate::data_dir(app).join(name)
}

fn stop_inner(state: &ServerState, engine: &str) {
    if let Some((mut child, _)) = state.engines.lock().unwrap().remove(engine) {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Kill anything still LISTENING on this local port — e.g. an llama-server orphaned by a previous
/// run of the app. Without this, a stale engine (old flags/model) keeps answering and a freshly
/// started one can't bind the port, so settings changes never take effect.
#[cfg(windows)]
fn free_port(port: u16) {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let Ok(out) = std::process::Command::new("netstat")
        .args(["-ano", "-p", "tcp"])
        .creation_flags(NO_WINDOW)
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let needle = format!(":{port}");
    let mut pids = std::collections::HashSet::new();
    for line in text.lines() {
        if !line.contains("LISTENING") {
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        // columns: proto  local-address  foreign-address  state  pid
        if cols.len() >= 5 && cols[1].ends_with(&needle) && cols[4] != "0" {
            pids.insert(cols[4].to_string());
        }
    }
    for pid in pids {
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid, "/F"])
            .creation_flags(NO_WINDOW)
            .output();
    }
}
#[cfg(not(windows))]
fn free_port(_port: u16) {}

pub fn shutdown(app: &AppHandle) {
    let state = app.state::<ServerState>();
    let names: Vec<String> = state.engines.lock().unwrap().keys().cloned().collect();
    for n in names {
        stop_inner(&state, &n);
    }
}

#[derive(serde::Deserialize, Default)]
pub struct EngineOpts {
    #[serde(default)]
    mmproj: Option<String>,
    #[serde(default)]
    draft: Option<String>,
    #[serde(default)]
    slots: Option<u32>,
    #[serde(default)]
    embedding: Option<bool>,
    #[serde(default)]
    jinja: Option<bool>,
}

#[tauri::command]
pub fn start_server(
    app: AppHandle,
    state: State<'_, ServerState>,
    engine: Option<String>,
    model_path: String,
    ctx: u32,
    gpu_layers: i32,
    extra_args: Option<String>,
    opts: Option<EngineOpts>,
) -> Result<String, String> {
    let engine = engine_name(engine);
    let opts = opts.unwrap_or_default();
    stop_inner(&state, &engine);

    let exe = find_server(&app).ok_or(
        "The llama.cpp engine (llama-server) wasn't found in the app folder. \
         Reinstall from the installer built on GitHub.",
    )?;
    for p in [Some(&model_path), opts.mmproj.as_ref(), opts.draft.as_ref()].into_iter().flatten() {
        if !std::path::Path::new(p).exists() {
            return Err(format!("File not found: {p}"));
        }
    }
    let port = engine_port(&engine);
    // Clear any stale/orphaned listener on this port so our fresh engine (with current flags and
    // model) actually takes over instead of the old one being reused.
    free_port(port);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let slots = opts.slots.unwrap_or(1).clamp(1, 8);
    let embedding = opts.embedding.unwrap_or(engine == "embed");

    let log = File::create(log_path(&app, &engine)).map_err(|e| e.to_string())?;
    let log2 = log.try_clone().map_err(|e| e.to_string())?;

    let mut cmd = Command::new(&exe);
    cmd.arg("-m")
        .arg(&model_path)
        .args(["--host", "127.0.0.1"])
        .args(["--port", &port.to_string()])
        // Each parallel slot gets the full context size.
        .args(["-c", &(ctx * slots).to_string()])
        .args(["-ngl", &gpu_layers.to_string()])
        .args(["-np", &slots.to_string()]);
    if embedding {
        cmd.arg("--embedding");
    } else if opts.jinja.unwrap_or(true) {
        // --jinja enables the engine's own tool-call parsing. With client-side tool mode the app
        // parses tool calls from the model's text instead, so we leave it off to avoid the engine
        // 500ing on malformed tool JSON.
        cmd.arg("--jinja");
    }
    if let Some(m) = &opts.mmproj {
        cmd.arg("--mmproj").arg(m);
    }
    if let Some(d) = &opts.draft {
        cmd.arg("-md").arg(d).args(["-ngld", &gpu_layers.to_string()]);
    }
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
    state.engines.lock().unwrap().insert(engine, (child, model_path));
    Ok(format!("http://127.0.0.1:{port}"))
}

#[tauri::command]
pub fn stop_server(state: State<'_, ServerState>, engine: Option<String>) {
    stop_inner(&state, &engine_name(engine));
}

#[derive(Serialize)]
pub struct Status {
    running: bool,
    ready: bool,
    model: Option<String>,
    exit_code: Option<i32>,
    port: u16,
}

#[tauri::command]
pub async fn server_status(state: State<'_, ServerState>, engine: Option<String>) -> Result<Status, String> {
    let engine = engine_name(engine);
    let (running, exit_code, model) = {
        let mut map = state.engines.lock().unwrap();
        match map.get_mut(&engine) {
            None => (false, None, None),
            Some((child, model)) => {
                let model = Some(model.clone());
                match child.try_wait() {
                    Ok(Some(code)) => {
                        map.remove(&engine);
                        (false, code.code(), model)
                    }
                    Ok(None) => (true, None, model),
                    Err(_) => (false, None, model),
                }
            }
        }
    };
    let port = engine_port(&engine);
    let mut ready = false;
    if running {
        if let Ok(resp) = reqwest::Client::new()
            .get(format!("http://127.0.0.1:{port}/{}", if engine == "voice" { "" } else { "health" }))
            .timeout(Duration::from_secs(2))
            .send()
            .await
        {
            ready = resp.status().is_success();
        }
    }
    Ok(Status { running, ready, model: if running || exit_code.is_some() { model } else { None }, exit_code, port })
}

/// Last few KB of an engine's output, for troubleshooting.
#[tauri::command]
pub fn server_log(app: AppHandle, engine: Option<String>) -> String {
    let Ok(mut f) = File::open(log_path(&app, &engine_name(engine))) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(8000);
    let _ = f.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).to_string()
}

/// Starts whisper.cpp's server for voice input.
#[tauri::command]
pub fn voice_start(app: AppHandle, state: State<'_, ServerState>, model_path: String) -> Result<(), String> {
    stop_inner(&state, "voice");
    let exe = crate::extras::find_whisper(&app).ok_or("The voice engine (whisper-server) isn't in this build.")?;
    if !std::path::Path::new(&model_path).exists() {
        return Err(format!("File not found: {model_path}"));
    }
    let log = File::create(log_path(&app, "voice")).map_err(|e| e.to_string())?;
    let log2 = log.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&exe);
    cmd.arg("-m")
        .arg(&model_path)
        .args(["--host", "127.0.0.1", "--port", &crate::extras::VOICE_PORT.to_string()])
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log2));
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let child = cmd.spawn().map_err(|e| format!("Couldn't start the voice engine: {e}"))?;
    state.engines.lock().unwrap().insert("voice".into(), (child, model_path));
    Ok(())
}

/// Embeddings from the memory engine (OpenAI format), one vector per text.
#[tauri::command]
pub async fn embed(texts: Vec<String>) -> Result<Vec<Vec<f32>>, String> {
    let resp = reqwest::Client::new()
        .post(format!("http://127.0.0.1:{}/v1/embeddings", engine_port("embed")))
        .json(&json!({ "input": texts }))
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| format!("Memory engine not reachable: {e}"))?;
    let status = resp.status();
    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Memory engine error {status}: {v}"));
    }
    let mut out = Vec::new();
    for d in v.get("data").and_then(|d| d.as_array()).into_iter().flatten() {
        let vec: Vec<f32> = d
            .get("embedding")
            .and_then(|e| e.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect())
            .unwrap_or_default();
        out.push(vec);
    }
    Ok(out)
}

/// Where an agent sends its requests. Empty URL = a built-in engine.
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

    let mut cancelled = false;
    'outer: while let Some(chunk) = stream.next().await {
        // The UI can cancel mid-stream (e.g. it detected a degenerate thinking loop).
        if cancels().lock().map(|mut c| c.remove(&req_id)).unwrap_or(false) {
            cancelled = true;
            break 'outer;
        }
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
            // A mid-stream error (e.g. the server failing to parse the model's tool-call JSON)
            // arrives as an error object; surface it instead of silently ending the stream.
            if let Some(err) = ev.get("error") {
                let msg = err
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("unknown engine error");
                return Err(format!("Engine error (stream): {msg}"));
            }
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
    let _ = cancels().lock().map(|mut c| c.remove(&req_id)); // drop any stale cancel flag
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
    if cancelled {
        finish = Value::String("cancelled".into());
    }
    Ok(json!({"choices": [{"message": message, "finish_reason": finish}], "timings": timings, "usage": usage}))
}
