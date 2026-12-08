mod appcontrol;
mod checkpoints;
mod extras;
mod guardian;
mod knowledge;
mod mcp;
mod models;
mod server;
mod tools;

use std::path::PathBuf;
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_dialog::DialogExt;

/// Folder where the app keeps models, logs and settings
/// (%APPDATA%\com.mday440.localagent on Windows).
pub fn data_dir(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[tauri::command]
fn pick_folder(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .map(|p| p.to_string())
}

#[tauri::command]
fn pick_gguf(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .add_filter("GGUF model", &["gguf"])
        .blocking_pick_file()
        .map(|p| p.to_string())
}

#[tauri::command]
fn pick_text_files(app: AppHandle) -> Vec<String> {
    app.dialog()
        .file()
        .add_filter("Text and docs", &["md", "txt", "html", "htm", "cs", "py", "json", "xml", "xaml", "js", "ts"])
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.to_string())
        .collect()
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    #[cfg(windows)]
    let prog = "explorer";
    #[cfg(target_os = "macos")]
    let prog = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let prog = "xdg-open";
    std::process::Command::new(prog)
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn app_info(app: AppHandle) -> serde_json::Value {
    let llama = server::find_server(&app);
    let whisper = extras::find_whisper(&app).is_some();
    let version = llama
        .as_ref()
        .and_then(|p| p.parent().map(|d| d.join("VERSION.txt")))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    serde_json::json!({
        "dataDir": data_dir(&app).to_string_lossy(),
        "modelsDir": models::models_dir(&app).to_string_lossy(),
        "toolLog": tools::log_path(&app).to_string_lossy(),
        "llamaFound": llama.is_some(),
        "whisperFound": whisper,
        "llamaVersion": version.trim(),
        "appVersion": app.package_info().version.to_string(),
        "home": app.path().home_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
    })
}

// ---------- per-agent data (lessons, run history, notes) ----------

const AGENT_FILES: &[&str] = &["lessons.md", "runs.jsonl", "notes.md"];

fn agent_file(app: &AppHandle, agent: &str, name: &str) -> Result<PathBuf, String> {
    if agent.is_empty() || !agent.chars().all(|c| c.is_ascii_lowercase()) {
        return Err("Bad agent id".into());
    }
    if !AGENT_FILES.contains(&name) {
        return Err(format!("Agent files are limited to {AGENT_FILES:?}"));
    }
    let dir = data_dir(app).join("agents").join(agent);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

#[tauri::command]
fn agent_dir(app: AppHandle, agent: String) -> Result<String, String> {
    let p = agent_file(&app, &agent, "lessons.md")?;
    Ok(p.parent().unwrap().to_string_lossy().to_string())
}

#[tauri::command]
fn agent_read(app: AppHandle, agent: String, name: String) -> Result<String, String> {
    let p = agent_file(&app, &agent, &name)?;
    Ok(std::fs::read_to_string(p).unwrap_or_default())
}

#[tauri::command]
fn agent_write(app: AppHandle, agent: String, name: String, content: String) -> Result<(), String> {
    let p = agent_file(&app, &agent, &name)?;
    std::fs::write(p, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn agent_append(app: AppHandle, agent: String, name: String, content: String) -> Result<(), String> {
    use std::io::Write;
    let p = agent_file(&app, &agent, &name)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(content.as_bytes()).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .setup(|app| {
            // Updates only when the build was given an updater key (see SIGNING.md).
            if app.config().plugins.0.get("updater").is_some() {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
                extras::UPDATER_ON.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            Ok(())
        })
        .manage(server::ServerState::default())
        .manage(models::DownloadState::default())
        .manage(mcp::McpState::default())
        .invoke_handler(tauri::generate_handler![
            pick_folder,
            pick_gguf,
            pick_text_files,
            open_folder,
            app_info,
            agent_dir,
            agent_read,
            agent_write,
            agent_append,
            server::start_server,
            server::stop_server,
            server::server_status,
            server::server_log,
            server::chat,
            server::chat_stream,
            server::cancel_stream,
            server::embed,
            server::voice_start,
            extras::push_notify,
            extras::desktop_notify,
            extras::voice_model,
            extras::transcribe,
            extras::mission_save,
            extras::mission_list,
            extras::mission_read,
            extras::training_append,
            extras::training_stats,
            extras::autostart_get,
            extras::autostart_set,
            extras::update_check,
            extras::update_install,
            extras::default_workspace,
            extras::free_space,
            extras::clear_tool_log,
            extras::missions_clear,
            extras::keep_awake,
            tools::project_map,
            tools::read_image,
            tools::blender_find,
            knowledge::kb_topics,
            knowledge::kb_read,
            knowledge::kb_add,
            knowledge::kb_import_file,
            knowledge::kb_delete,
            knowledge::kb_dir_path,
            knowledge::kb_index_load,
            knowledge::kb_index_save,
            checkpoints::checkpoint_create,
            checkpoints::checkpoint_list,
            checkpoints::checkpoint_restore,
            mcp::mcp_start,
            mcp::mcp_stop,
            mcp::mcp_status,
            mcp::mcp_call,
            models::list_models,
            models::download_model,
            models::cancel_download,
            models::delete_model,
            tools::run_tool,
            tools::tool_denied,
            tools::live_apps,
            tools::live_app_stop,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Shiba10G");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            server::shutdown(handle);
            let state = handle.state::<mcp::McpState>();
            tauri::async_runtime::block_on(mcp::shutdown(&state));
        }
    });
}
