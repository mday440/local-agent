//! Runs llama.cpp's `llama-server` (bundled with the app) as a child process
//! and talks to its OpenAI-compatible API on localhost.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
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

/// Sends one chat-completions request (OpenAI format) to the local engine,
/// or to another OpenAI-compatible server if the agent has one set.
#[tauri::command]
pub async fn chat(mut body: Value, endpoint: Option<Endpoint>) -> Result<Value, String> {
    let ep = endpoint.unwrap_or_default();
    let url = if ep.url.trim().is_empty() {
        format!("{}/v1/chat/completions", base_url())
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
    let client = reqwest::Client::new();
    let mut req = client
        .post(&url)
        .json(&body)
        .timeout(Duration::from_secs(1800));
    if !ep.api_key.trim().is_empty() {
        req = req.bearer_auth(ep.api_key.trim());
    }
    let resp = req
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
