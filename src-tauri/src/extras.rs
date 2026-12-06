//! Alerts (phone + desktop), voice input (whisper.cpp), mission history,
//! training data, start-with-Windows and in-app updates.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{json, Value};
use tauri::AppHandle;

// ---------- alerts ----------

/// Sends a push notification through ntfy (free iPhone/Android app).
#[tauri::command]
pub async fn push_notify(server: String, topic: String, title: String, message: String, priority: Option<String>) -> Result<(), String> {
    let topic = topic.trim();
    if topic.is_empty() || !topic.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("Topic must be letters, numbers, - or _".into());
    }
    let server = if server.trim().is_empty() { "https://ntfy.sh".to_string() } else { server.trim().trim_end_matches('/').to_string() };
    let resp = reqwest::Client::new()
        .post(format!("{server}/{topic}"))
        .header("Title", title.chars().filter(|c| c.is_ascii() && !c.is_control()).collect::<String>())
        .header("Priority", priority.unwrap_or_else(|| "default".into()))
        .header("Tags", "dog")
        .body(message)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("Couldn't reach {server}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("ntfy answered {}", resp.status()));
    }
    Ok(())
}

#[tauri::command]
pub fn desktop_notify(app: AppHandle, title: String, body: String) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    app.notification().builder().title(title).body(body).show().map_err(|e| e.to_string())
}

// ---------- voice input ----------

pub const VOICE_PORT: u16 = 8092;

pub fn find_whisper(app: &AppHandle) -> Option<PathBuf> {
    use tauri::Manager;
    let res = app.path().resource_dir().ok()?;
    let exe = if cfg!(windows) { "whisper-server.exe" } else { "whisper-server" };
    [res.join("whisper"), res.join("resources").join("whisper")]
        .into_iter()
        .map(|d| d.join(exe))
        .find(|p| p.exists())
}

/// The downloaded whisper model (ggml-*.bin in the models folder), if any.
#[tauri::command]
pub fn voice_model(app: AppHandle) -> Option<String> {
    std::fs::read_dir(crate::models::models_dir(&app))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            n.starts_with("ggml-") && n.ends_with(".bin")
        })
        .map(|p| p.to_string_lossy().to_string())
}

/// Turns recorded speech (16 kHz mono WAV, base64) into text.
#[tauri::command]
pub async fn transcribe(wav_base64: String) -> Result<String, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(wav_base64.trim())
        .map_err(|e| e.to_string())?;
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name("speech.wav")
        .mime_str("audio/wav")
        .map_err(|e| e.to_string())?;
    let form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("response_format", "json")
        .text("temperature", "0.0");
    let resp = reqwest::Client::new()
        .post(format!("http://127.0.0.1:{VOICE_PORT}/inference"))
        .multipart(form)
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| format!("Voice engine not reachable: {e}"))?;
    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(v.get("text").and_then(|t| t.as_str()).unwrap_or("").trim().to_string())
}

// ---------- mission history & training data ----------

fn safe_id(s: &str) -> Result<String, String> {
    if s.is_empty() || s.len() > 80 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("Bad id".into());
    }
    Ok(s.to_string())
}

fn missions_dir(app: &AppHandle) -> PathBuf {
    let d = crate::data_dir(app).join("missions");
    let _ = std::fs::create_dir_all(&d);
    d
}

#[tauri::command]
pub fn mission_save(app: AppHandle, record: Value) -> Result<(), String> {
    let id = safe_id(record.get("id").and_then(|v| v.as_str()).unwrap_or(""))?;
    std::fs::write(missions_dir(&app).join(format!("{id}.json")), serde_json::to_vec(&record).unwrap()).map_err(|e| e.to_string())
}

/// Newest first, without the bulky timeline.
#[tauri::command]
pub fn mission_list(app: AppHandle, limit: Option<usize>) -> Vec<Value> {
    let mut out: Vec<Value> = std::fs::read_dir(missions_dir(&app))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read(e.path()).ok())
        .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|mut v| {
            if let Some(o) = v.as_object_mut() {
                o.remove("timeline");
                o.remove("final");
            }
            v
        })
        .collect();
    out.sort_by(|a, b| b["startedAt"].as_f64().unwrap_or(0.0).total_cmp(&a["startedAt"].as_f64().unwrap_or(0.0)));
    out.truncate(limit.unwrap_or(300));
    out
}

#[tauri::command]
pub fn mission_read(app: AppHandle, id: String) -> Result<Value, String> {
    let id = safe_id(&id)?;
    let b = std::fs::read(missions_dir(&app).join(format!("{id}.json"))).map_err(|_| "Mission not found".to_string())?;
    serde_json::from_slice(&b).map_err(|e| e.to_string())
}

fn training_dir(app: &AppHandle) -> PathBuf {
    let d = crate::data_dir(app).join("training");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Appends one example: kind "good" (rated Good) or "bad" (rated Needs work).
#[tauri::command]
pub fn training_append(app: AppHandle, agent: String, kind: String, example: Value) -> Result<(), String> {
    use std::io::Write;
    let agent = safe_id(&agent)?;
    let kind = if kind == "bad" { "needs-work" } else { "good" };
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(training_dir(&app).join(format!("{agent}.{kind}.jsonl")))
        .map_err(|e| e.to_string())?;
    writeln!(f, "{}", serde_json::to_string(&example).unwrap()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn training_stats(app: AppHandle) -> Value {
    let dir = training_dir(&app);
    let mut files = serde_json::Map::new();
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.ends_with(".jsonl") {
            let n = std::fs::read_to_string(e.path()).map(|t| t.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0);
            files.insert(name, json!(n));
        }
    }
    json!({ "dir": dir.to_string_lossy(), "files": files })
}

// ---------- start with Windows ----------

#[tauri::command]
pub fn autostart_get(app: AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, on: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let m = app.autolaunch();
    if on { m.enable() } else { m.disable() }.map_err(|e| e.to_string())
}

// ---------- updates ----------

pub static UPDATER_ON: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Value, String> {
    if !UPDATER_ON.load(Ordering::SeqCst) {
        return Ok(json!({ "enabled": false }));
    }
    use tauri_plugin_updater::UpdaterExt;
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(match update {
        Some(u) => json!({ "enabled": true, "available": true, "version": u.version, "notes": u.body.unwrap_or_default() }),
        None => json!({ "enabled": true, "available": false }),
    })
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    if !UPDATER_ON.load(Ordering::SeqCst) {
        return Err("Updates aren't set up for this build.".into());
    }
    use tauri_plugin_updater::UpdaterExt;
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Already up to date.")?;
    crate::server::shutdown(&app);
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.restart();
}

// ---------- first-launch setup ----------

/// Creates (if needed) and returns <home>\Shiba10G Workspace. Not under Documents,
/// which OneDrive often syncs (syncing can lock files while agents work on them).
#[tauri::command]
pub fn default_workspace(app: AppHandle) -> Result<String, String> {
    use tauri::Manager;
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let ws = home.join("Shiba10G Workspace");
    std::fs::create_dir_all(&ws).map_err(|e| e.to_string())?;
    Ok(ws.to_string_lossy().to_string())
}

/// Free space (bytes) on the drive that holds the models folder.
#[tauri::command]
pub fn free_space(app: AppHandle) -> Result<u64, String> {
    fs2::available_space(crate::models::models_dir(&app)).map_err(|e| e.to_string())
}

// ---------- clearing logs ----------

/// Empties the agents' tool log (every tool call) used by Logs and Guardian's audit.
#[tauri::command]
pub fn clear_tool_log(app: AppHandle) -> Result<(), String> {
    std::fs::write(crate::tools::log_path(&app), "").map_err(|e| e.to_string())
}

/// Deletes all saved mission records (Missions → History).
#[tauri::command]
pub fn missions_clear(app: AppHandle) -> Result<usize, String> {
    let mut n = 0;
    for e in std::fs::read_dir(missions_dir(&app)).map_err(|e| e.to_string())?.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) == Some("json") && std::fs::remove_file(e.path()).is_ok() {
            n += 1;
        }
    }
    Ok(n)
}

// ---------- keep the PC awake (night shift) ----------
static AWAKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn SetThreadExecutionState(es_flags: u32) -> u32;
}

/// While on, Windows won't go to sleep (the screen can still turn off).
#[tauri::command]
pub fn keep_awake(on: bool) {
    use std::sync::atomic::Ordering;
    if !on {
        AWAKE.store(false, Ordering::SeqCst);
        return;
    }
    if AWAKE.swap(true, Ordering::SeqCst) {
        return; // already holding it
    }
    std::thread::spawn(|| {
        #[cfg(windows)]
        unsafe {
            // ES_CONTINUOUS | ES_SYSTEM_REQUIRED: held for as long as this thread asks.
            SetThreadExecutionState(0x8000_0000 | 0x0000_0001);
        }
        while AWAKE.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        #[cfg(windows)]
        unsafe {
            SetThreadExecutionState(0x8000_0000);
        }
    });
}
