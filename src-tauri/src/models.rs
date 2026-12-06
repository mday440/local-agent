//! Model files (GGUF): list, download with progress, delete.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::io::AsyncWriteExt;

#[derive(Default)]
pub struct DownloadState {
    cancel: AtomicBool,
}

pub fn models_dir(app: &AppHandle) -> PathBuf {
    let dir = crate::data_dir(app).join("models");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[derive(Serialize)]
pub struct ModelFile {
    name: String,
    path: String,
    size: u64,
}

#[tauri::command]
pub fn list_models(app: AppHandle) -> Vec<ModelFile> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(models_dir(&app)) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("gguf"))
                == Some(true)
            {
                out.push(ModelFile {
                    name: e.file_name().to_string_lossy().to_string(),
                    path: p.to_string_lossy().to_string(),
                    size: e.metadata().map(|m| m.len()).unwrap_or(0),
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[derive(Clone, Serialize)]
struct Progress {
    filename: String,
    downloaded: u64,
    total: u64,
    done: bool,
    error: Option<String>,
}

fn safe_filename(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name.contains(['/', '\\', ':'])
        || name.starts_with('.')
        || !(name.to_lowercase().ends_with(".gguf") || (name.starts_with("ggml-") && name.ends_with(".bin")))
    {
        return Err("File name must be a plain name ending in .gguf (or a whisper ggml-*.bin)".into());
    }
    Ok(name.to_string())
}

#[tauri::command]
pub async fn download_model(
    app: AppHandle,
    state: State<'_, DownloadState>,
    url: String,
    filename: String,
) -> Result<String, String> {
    let filename = safe_filename(&filename)?;
    state.cancel.store(false, Ordering::SeqCst);
    let dest = models_dir(&app).join(&filename);
    let part = dest.with_extension("part");

    let emit = |downloaded: u64, total: u64, done: bool, error: Option<String>| {
        let _ = app.emit(
            "download-progress",
            Progress {
                filename: filename.clone(),
                downloaded,
                total,
                done,
                error,
            },
        );
    };

    let result: Result<(), String> = async {
        let client = reqwest::Client::builder()
            .user_agent("local-agent/0.1")
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Download failed: HTTP {}", resp.status()));
        }
        let total = resp.content_length().unwrap_or(0);
        let mut file = tokio::fs::File::create(&part)
            .await
            .map_err(|e| e.to_string())?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let mut last_emit: u64 = 0;
        while let Some(chunk) = stream.next().await {
            if state.cancel.load(Ordering::SeqCst) {
                return Err("Cancelled".into());
            }
            let chunk = chunk.map_err(|e| e.to_string())?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            downloaded += chunk.len() as u64;
            if downloaded - last_emit > 4 * 1024 * 1024 {
                last_emit = downloaded;
                emit(downloaded, total, false, None);
            }
        }
        file.flush().await.map_err(|e| e.to_string())?;
        drop(file);
        tokio::fs::rename(&part, &dest)
            .await
            .map_err(|e| e.to_string())?;
        emit(downloaded, total, true, None);
        Ok(())
    }
    .await;

    match result {
        Ok(()) => Ok(dest.to_string_lossy().to_string()),
        Err(e) => {
            let _ = tokio::fs::remove_file(&part).await;
            emit(0, 0, true, Some(e.clone()));
            Err(e)
        }
    }
}

#[tauri::command]
pub fn cancel_download(state: State<'_, DownloadState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn delete_model(app: AppHandle, path: String) -> Result<(), String> {
    let dir = models_dir(&app)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let p = PathBuf::from(&path)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !p.starts_with(&dir) {
        return Err("Only models in the app's models folder can be deleted here.".into());
    }
    std::fs::remove_file(p).map_err(|e| e.to_string())
}
