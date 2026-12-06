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
const MAX_FILES: usize = 20_000;

#[derive(Serialize, Deserialize, Clone)]
pub struct Manifest {
    pub id: String,
    pub label: String,
    pub at: String,
    pub workspace: String,
    pub files: Vec<String>,
    pub bytes: u64,
    /// size and modified time per file, so the next undo point can reuse unchanged files
    #[serde(default)]
    pub stamps: std::collections::HashMap<String, (u64, u64)>,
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

fn base_dir(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("checkpoints")
}

fn root(base: &Path, workspace: &str) -> PathBuf {
    base.join(ws_key(workspace))
}

/// True for OneDrive/cloud files that aren't downloaded: reading them would download them.
#[cfg(windows)]
fn cloud_only(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x40000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x400000;
    meta.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}
#[cfg(not(windows))]
fn cloud_only(_meta: &std::fs::Metadata) -> bool {
    false
}

fn mtime(meta: &std::fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Every file in the workspace we snapshot: (relative path with forward slashes, size, modified ms).
fn walk(ws: &Path) -> Result<Vec<(String, u64, u64)>, String> {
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
            let Ok(meta) = e.metadata() else { continue };
            let size = meta.len();
            if size > MAX_FILE || cloud_only(&meta) {
                continue;
            }
            if let Ok(rel) = p.strip_prefix(ws) {
                out.push((rel.to_string_lossy().replace('\\', "/"), size, mtime(&meta)));
                if out.len() > MAX_FILES {
                    return Err(format!(
                        "The workspace has more than {MAX_FILES} files, too many for an undo point. Pick a smaller workspace folder (Settings), or use git for this project."
                    ));
                }
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn checkpoint_create(app: AppHandle, workspace: String, label: String) -> Result<Manifest, String> {
    let base = base_dir(&app);
    tauri::async_runtime::spawn_blocking(move || create(&base, &workspace, &label))
        .await
        .map_err(|e| e.to_string())?
}

fn create(base: &Path, workspace: &str, label: &str) -> Result<Manifest, String> {
    let ws = PathBuf::from(workspace);
    if workspace.trim().is_empty() || !ws.is_dir() {
        return Err("No workspace folder to snapshot.".into());
    }
    let files = walk(&ws)?;
    let total: u64 = files.iter().map(|(_, s, _)| s).sum();
    if total > MAX_TOTAL {
        return Err(format!(
            "Workspace is too big to snapshot ({:.1} GB, limit 2 GB). Use a smaller workspace folder or git.",
            total as f64 / 1e9
        ));
    }
    let id = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
    let dir = root(base, workspace).join(&id);
    let store = dir.join("files");
    // Create the folder up front: an empty workspace has no files to create it on the way.
    std::fs::create_dir_all(&store).map_err(|e| format!("Couldn't create {}: {e}", store.display()))?;
    // The newest earlier undo point: files with the same size and time are linked, not copied.
    let prev = list_inner(base, workspace).into_iter().find(|m| !m.stamps.is_empty());
    let prev_dir = prev.as_ref().map(|m| root(base, workspace).join(&m.id).join("files"));
    let mut stamps = std::collections::HashMap::new();
    for (rel, size, mt) in &files {
        let dest = store.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let unchanged = prev.as_ref().and_then(|m| m.stamps.get(rel)).map(|s| *s == (*size, *mt)).unwrap_or(false);
        let linked = unchanged && prev_dir.as_ref().map(|d| std::fs::hard_link(d.join(rel), &dest).is_ok()).unwrap_or(false);
        if !linked {
            std::fs::copy(ws.join(rel), &dest).map_err(|e| format!("{rel}: {e}"))?;
        }
        stamps.insert(rel.clone(), (*size, *mt));
    }
    let manifest = Manifest {
        id,
        label: label.chars().take(200).collect(),
        at: chrono::Local::now().to_rfc3339(),
        workspace: workspace.to_string(),
        files: files.into_iter().map(|(r, _, _)| r).collect(),
        bytes: total,
        stamps,
    };
    std::fs::write(dir.join("manifest.json"), serde_json::to_vec_pretty(&manifest).unwrap())
        .map_err(|e| format!("Couldn't save the undo point list in {}: {e}", dir.display()))?;
    prune(base, workspace);
    Ok(manifest)
}

fn list_inner(base: &Path, workspace: &str) -> Vec<Manifest> {
    let mut out: Vec<Manifest> = std::fs::read_dir(root(base, workspace))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read(e.path().join("manifest.json")).ok())
        .filter_map(|b| serde_json::from_slice::<Manifest>(&b).ok())
        .collect();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

fn prune(base: &Path, workspace: &str) {
    for old in list_inner(base, workspace).into_iter().skip(KEEP) {
        let _ = std::fs::remove_dir_all(root(base, workspace).join(&old.id));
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
    list_inner(&base_dir(&app), &workspace)
        .into_iter()
        .map(|m| Summary { id: m.id, label: m.label, at: m.at, files: m.files.len(), bytes: m.bytes })
        .collect()
}

#[tauri::command]
pub async fn checkpoint_restore(app: AppHandle, workspace: String, id: String) -> Result<String, String> {
    let base = base_dir(&app);
    tauri::async_runtime::spawn_blocking(move || restore(&base, &workspace, &id))
        .await
        .map_err(|e| e.to_string())?
}

fn restore(base: &Path, workspace: &str, id: &str) -> Result<String, String> {
    if id.contains(['/', '\\', '.']) {
        return Err("Bad checkpoint id".into());
    }
    let dir = root(base, workspace).join(id);
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(dir.join("manifest.json")).map_err(|_| "Checkpoint not found".to_string())?,
    )
    .map_err(|e| e.to_string())?;
    // Safety net: snapshot the current state first so the restore itself can be undone.
    let _ = create(base, workspace, &format!("Before restoring \"{}\"", manifest.label));

    let ws = PathBuf::from(workspace);
    let keep: HashSet<&str> = manifest.files.iter().map(|s| s.as_str()).collect();
    let mut removed = 0;
    for (rel, _, _) in walk(&ws)? {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_change_restore() {
        let t = std::env::temp_dir().join(format!("shiba-ckpt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let ws = t.join("ws");
        let base = t.join("store");
        std::fs::create_dir_all(ws.join("src")).unwrap();
        std::fs::create_dir_all(ws.join("node_modules/x")).unwrap();
        std::fs::write(ws.join("src/a.txt"), "one").unwrap();
        std::fs::write(ws.join("b.txt"), "keep").unwrap();
        std::fs::write(ws.join("node_modules/x/big.js"), "skip me").unwrap();
        let w = ws.to_string_lossy().to_string();

        // empty-folder case and a normal one
        let empty = t.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(create(&base, &empty.to_string_lossy(), "empty").unwrap().files.len(), 0);

        let first = create(&base, &w, "first").unwrap();
        assert_eq!(first.files.len(), 2, "node_modules skipped");
        std::thread::sleep(std::time::Duration::from_millis(20));

        // second undo point: b.txt unchanged (linked), a.txt changed (copied)
        std::fs::write(ws.join("src/a.txt"), "two").unwrap();
        let second = create(&base, &w, "second").unwrap();
        assert_eq!(second.files.len(), 2);

        // agent damage: edit, add, delete
        std::fs::write(ws.join("src/a.txt"), "broken").unwrap();
        std::fs::write(ws.join("new.txt"), "junk").unwrap();
        std::fs::remove_file(ws.join("b.txt")).unwrap();

        let msg = restore(&base, &w, &first.id).unwrap();
        assert!(msg.contains("Restored 2"), "{msg}");
        assert_eq!(std::fs::read_to_string(ws.join("src/a.txt")).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(ws.join("b.txt")).unwrap(), "keep");
        assert!(!ws.join("new.txt").exists());
        assert!(ws.join("node_modules/x/big.js").exists(), "skipped folders are left alone");

        // the second snapshot still holds its own versions
        let msg = restore(&base, &w, &second.id).unwrap();
        assert!(msg.contains("Restored 2"), "{msg}");
        assert_eq!(std::fs::read_to_string(ws.join("src/a.txt")).unwrap(), "two");
        assert_eq!(std::fs::read_to_string(ws.join("b.txt")).unwrap(), "keep");
        let _ = std::fs::remove_dir_all(&t);
    }
}
