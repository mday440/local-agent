//! Knowledge library: reference documents grouped by topic (e.g. "csharp", "blender"),
//! stored as plain text in the app's data folder. Search runs in the UI (embeddings or
//! keywords); its index is cached here as knowledge/<topic>/.index.json.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;
use tauri::AppHandle;

fn kb_dir(app: &AppHandle) -> PathBuf {
    let d = crate::data_dir(app).join("knowledge");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Lowercase letters, digits and dashes: "C# / WPF" -> "c-wpf".
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').chars().take(60).collect::<String>();
    out
}

fn topic_dir(app: &AppHandle, topic: &str) -> Result<PathBuf, String> {
    let t = slug(topic);
    if t.is_empty() {
        return Err("Give the topic a name, e.g. \"csharp\" or \"blender\".".into());
    }
    let d = kb_dir(app).join(t);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

fn is_doc(p: &std::path::Path) -> bool {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    p.is_file() && !name.starts_with('.') && (name.ends_with(".md") || name.ends_with(".txt"))
}

#[derive(Serialize)]
pub struct Topic {
    topic: String,
    docs: usize,
    bytes: u64,
}

#[tauri::command]
pub fn kb_topics(app: AppHandle) -> Vec<Topic> {
    let mut out: Vec<Topic> = std::fs::read_dir(kb_dir(&app))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let docs: Vec<_> = std::fs::read_dir(e.path()).into_iter().flatten().flatten().filter(|d| is_doc(&d.path())).collect();
            Topic {
                topic: e.file_name().to_string_lossy().to_string(),
                docs: docs.len(),
                bytes: docs.iter().map(|d| d.metadata().map(|m| m.len()).unwrap_or(0)).sum(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.topic.cmp(&b.topic));
    out
}

#[derive(Serialize)]
pub struct Doc {
    name: String,
    content: String,
}

/// All documents of a topic (for indexing and listing).
#[tauri::command]
pub fn kb_read(app: AppHandle, topic: String) -> Result<Vec<Doc>, String> {
    let d = topic_dir(&app, &topic)?;
    let mut out: Vec<Doc> = std::fs::read_dir(&d)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| is_doc(&e.path()))
        .map(|e| Doc {
            name: e.file_name().to_string_lossy().to_string(),
            content: std::fs::read_to_string(e.path()).unwrap_or_default(),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Saves a document; returns the file name used (made unique if needed).
#[tauri::command]
pub fn kb_add(app: AppHandle, topic: String, title: String, content: String, source: Option<String>) -> Result<String, String> {
    if content.trim().len() < 20 {
        return Err("That document is empty or too short to be useful.".into());
    }
    let d = topic_dir(&app, &topic)?;
    let base = {
        let s = slug(&title);
        if s.is_empty() { "doc".to_string() } else { s }
    };
    let mut name = format!("{base}.md");
    let mut n = 2;
    while d.join(&name).exists() {
        name = format!("{base}-{n}.md");
        n += 1;
    }
    let header = match source.filter(|s| !s.trim().is_empty()) {
        Some(src) => format!("# {}\nSource: {}\nSaved: {}\n\n", title.trim(), src.trim(), chrono::Local::now().format("%Y-%m-%d")),
        None => format!("# {}\nSaved: {}\n\n", title.trim(), chrono::Local::now().format("%Y-%m-%d")),
    };
    let body: String = content.chars().take(400_000).collect();
    std::fs::write(d.join(&name), header + &body).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(d.join(".index.json")); // stale
    Ok(name)
}

/// Imports a text-like file from disk into a topic.
#[tauri::command]
pub fn kb_import_file(app: AppHandle, topic: String, path: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    let raw = std::fs::read(&p).map_err(|e| format!("{path}: {e}"))?;
    if raw.len() > 8 * 1024 * 1024 {
        return Err("File is over 8 MB.".into());
    }
    let text = String::from_utf8_lossy(&raw).to_string();
    let content = match ext.as_str() {
        "html" | "htm" => crate::tools::strip_html(&text),
        "md" | "txt" | "cs" | "py" | "json" | "xml" | "xaml" | "csproj" | "js" | "ts" | "rs" | "toml" | "yaml" | "yml" | "ini" | "cfg" | "log" => text,
        _ => return Err("Only text files can be imported (md, txt, html, code files). For PDFs, copy the text and paste it.".into()),
    };
    let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or("doc").to_string();
    kb_add(app, topic, title, content, Some(path))
}

#[tauri::command]
pub fn kb_delete(app: AppHandle, topic: String, name: Option<String>) -> Result<(), String> {
    let d = topic_dir(&app, &topic)?;
    match name {
        Some(n) => {
            if n.contains(['/', '\\']) || n.starts_with('.') {
                return Err("Bad document name".into());
            }
            std::fs::remove_file(d.join(&n)).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(d.join(".index.json"));
            Ok(())
        }
        None => std::fs::remove_dir_all(&d).map_err(|e| e.to_string()),
    }
}

#[tauri::command]
pub fn kb_dir_path(app: AppHandle, topic: Option<String>) -> Result<String, String> {
    let d = match topic {
        Some(t) => topic_dir(&app, &t)?,
        None => kb_dir(&app),
    };
    Ok(d.to_string_lossy().to_string())
}

#[tauri::command]
pub fn kb_index_load(app: AppHandle, topic: String) -> Option<Value> {
    let d = topic_dir(&app, &topic).ok()?;
    std::fs::read(d.join(".index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

#[tauri::command]
pub fn kb_index_save(app: AppHandle, topic: String, index: Value) -> Result<(), String> {
    let d = topic_dir(&app, &topic)?;
    std::fs::write(d.join(".index.json"), serde_json::to_vec(&index).unwrap()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn slugs() {
        assert_eq!(super::slug("C# / WPF"), "c-wpf");
        assert_eq!(super::slug("  Blender Python API "), "blender-python-api");
        assert_eq!(super::slug("///"), "");
    }
}
