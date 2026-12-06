//! Workspace checkpoints: a snapshot of the workspace taken before each mission,
//! so a bad run can be rolled back with one click. Stored in the app's data folder,
//! never inside the user's project. Build output and dependency folders are skipped.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

const MAX_FILE: u64 = 25 * 1024 * 1024;
const MAX_TOTAL: u64 = 2 * 1024 * 1024 * 1024;
const KEEP: usize = 15;

#[derive(Serialize, Deserialize, Clone)]
pub struct Manifest {
    pub id: String,
    pub label: String,
    pub at: String,
    pub workspace: String,
    pub files: Vec<String>,
    pub bytes: u64,
}

fn ws_key(workspace: &str) -> String {
    // FNV-1a: a short, stable folder name per workspace path.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in workspace.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn root(app: &AppHandle, workspace: &str) -> PathBuf {
    crate::data_dir(app).join("checkpoints").join(ws_key(workspace))
}

/// Every file in the workspace we snapshot (relative paths, forward slashes).
fn walk(ws: &Path) -> Result<Vec<(String, u64)>, String> {
    let mut out = Vec::new();
    let mut stack = vec![ws.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if !crate::tools::SKIP_DIRS.contains(&name.as_str()) {
                    stack.push(p);
                }
                continue;
            }
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            if size > MAX_FILE {
                continue;
            }
            if let Ok(rel) = p.strip_prefix(ws) {
                out.push((rel.to_string_lossy().replace('\\', "/"), size));
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn checkpoint_create(app: AppHandle, workspace: String, label: String) -> Result<Manifest, String> {
    tauri::async_runtime::spawn_blocking(move || create(&app, &workspace, &label))
        .await
        .map_err(|e| e.to_string())?
}

fn create(app: &AppHandle, workspace: &str, label: &str) -> Result<Manifest, String> {
    let ws = PathBuf::from(workspace);
    if workspace.trim().is_empty() || !ws.is_dir() {
        return Err("No workspace folder to snapshot.".into());
    }
    let files = walk(&ws)?;
    let total: u64 = files.iter().map(|(_, s)| s).sum();
    if total > MAX_TOTAL {
        return Err(format!(
            "Workspace is too big to snapshot ({:.1} GB, limit 2 GB). Use a smaller workspace folder or git.",
            total as f64 / 1e9
        ));
    }
    let id = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
    let dir = root(app, workspace).join(&id);
    let store = dir.join("files");
    // Create the folder up front: an empty workspace has no files to create it on the way.
    std::fs::create_dir_all(&store).map_err(|e| format!("Couldn't create {}: {e}", store.display()))?;
    for (rel, _) in &files {
        let dest = store.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(ws.join(rel), &dest).map_err(|e| format!("{rel}: {e}"))?;
    }
    let manifest = Manifest {
        id,
        label: label.chars().take(200).collect(),
        at: chrono::Local::now().to_rfc3339(),
        workspace: workspace.to_string(),
        files: files.into_iter().map(|(r, _)| r).collect(),
        bytes: total,
    };
    std::fs::write(dir.join("manifest.json"), serde_json::to_vec_pretty(&manifest).unwrap())
        .map_err(|e| format!("Couldn't save the undo point list in {}: {e}", dir.display()))?;
    prune(app, workspace);
    Ok(manifest)
}

fn list_inner(app: &AppHandle, workspace: &str) -> Vec<Manifest> {
    let mut out: Vec<Manifest> = std::fs::read_dir(root(app, workspace))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read(e.path().join("manifest.json")).ok())
        .filter_map(|b| serde_json::from_slice::<Manifest>(&b).ok())
        .collect();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

fn prune(app: &AppHandle, workspace: &str) {
    for old in list_inner(app, workspace).into_iter().skip(KEEP) {
        let _ = std::fs::remove_dir_all(root(app, workspace).join(&old.id));
    }
}

#[derive(Serialize)]
pub struct Summary {
    id: String,
    label: String,
    at: String,
    files: usize,
    bytes: u64,
}

#[tauri::command]
pub fn checkpoint_list(app: AppHandle, workspace: String) -> Vec<Summary> {
    list_inner(&app, &workspace)
        .into_iter()
        .map(|m| Summary { id: m.id, label: m.label, at: m.at, files: m.files.len(), bytes: m.bytes })
        .collect()
}

#[tauri::command]
pub async fn checkpoint_restore(app: AppHandle, workspace: String, id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || restore(&app, &workspace, &id))
        .await
        .map_err(|e| e.to_string())?
}

fn restore(app: &AppHandle, workspace: &str, id: &str) -> Result<String, String> {
    if id.contains(['/', '\\', '.']) {
        return Err("Bad checkpoint id".into());
    }
    let dir = root(app, workspace).join(id);
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(dir.join("manifest.json")).map_err(|_| "Checkpoint not found".to_string())?,
    )
    .map_err(|e| e.to_string())?;
    // Safety net: snapshot the current state first so the restore itself can be undone.
    let _ = create(app, workspace, &format!("Before restoring \"{}\"", manifest.label));

    let ws = PathBuf::from(workspace);
    let keep: HashSet<&str> = manifest.files.iter().map(|s| s.as_str()).collect();
    let mut removed = 0;
    for (rel, _) in walk(&ws)? {
        if !keep.contains(rel.as_str()) && std::fs::remove_file(ws.join(&rel)).is_ok() {
            removed += 1;
        }
    }
    let mut restored = 0;
    for rel in &manifest.files {
        let dest = ws.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(dir.join("files").join(rel), &dest).map_err(|e| format!("{rel}: {e}"))?;
        restored += 1;
    }
    Ok(format!(
        "Restored {restored} files and removed {removed} files that were added after \"{}\".",
        manifest.label
    ))
}
