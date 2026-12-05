//! The agent's tools: files, shell and web. Every call is written to a log.
//! With "restrict to workspace" on, paths can't leave the workspace folder.

use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use tauri::AppHandle;

const MAX_OUT: usize = 20_000;

pub fn log_path(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("tool-log.txt")
}

fn log(app: &AppHandle, name: &str, args: &Value, result: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path(app))
    {
        let preview: String = result.chars().take(300).collect();
        let _ = writeln!(
            f,
            "[{}] {} {}\n  -> {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            name,
            args,
            preview.replace('\n', "\n     ")
        );
    }
}

fn truncate(s: String, max: usize) -> String {
    if s.chars().count() <= max {
        s
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}\n...[truncated, {} chars total]", s.chars().count())
    }
}

/// Removes `.` and resolves `..` without touching the disk.
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Canonicalizes the deepest part of the path that exists, then adds the rest.
/// Works for files that don't exist yet and follows symlinks/junctions.
fn real_path(p: &Path) -> PathBuf {
    let mut existing = p.to_path_buf();
    let mut rest = Vec::new();
    while !existing.exists() {
        match existing.file_name() {
            Some(name) => {
                rest.push(name.to_os_string());
                existing.pop();
            }
            None => break,
        }
    }
    let mut base = existing.canonicalize().unwrap_or(existing);
    for name in rest.into_iter().rev() {
        base.push(name);
    }
    base
}

fn resolve(workspace: &str, input: &str, restrict: bool) -> Result<PathBuf, String> {
    let ws = PathBuf::from(workspace);
    let given = Path::new(input.trim());
    let full = if given.is_absolute() {
        given.to_path_buf()
    } else {
        if workspace.trim().is_empty() {
            return Err("No workspace folder is set. Pick one in Settings.".into());
        }
        ws.join(given)
    };
    let full = normalize(&full);
    if restrict {
        if workspace.trim().is_empty() {
            return Err("No workspace folder is set. Pick one in Settings.".into());
        }
        let ws_real = ws
            .canonicalize()
            .map_err(|e| format!("Workspace folder problem: {e}"))?;
        let target = real_path(&full);
        if !target.starts_with(&ws_real) {
            return Err(format!(
                "Blocked: {} is outside the workspace folder. Turn off \"Restrict to workspace\" in Settings to allow this.",
                full.display()
            ));
        }
        return Ok(target);
    }
    Ok(full)
}

fn arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("Missing argument: {key}"))
}

fn strip_html(html: &str) -> String {
    let mut s = html.to_string();
    for tag in ["script", "style", "noscript", "svg"] {
        loop {
            let lower = s.to_lowercase();
            let Some(start) = lower.find(&format!("<{tag}")) else { break };
            let end_tag = format!("</{tag}>");
            match lower[start..].find(&end_tag) {
                Some(rel) => s.replace_range(start..start + rel + end_tag.len(), " "),
                None => {
                    s.truncate(start);
                    break;
                }
            }
        }
    }
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn exec(name: &str, args: &Value, workspace: &str, restrict: bool) -> Result<String, String> {
    match name {
        "list_dir" => {
            let path = resolve(workspace, args.get("path").and_then(|v| v.as_str()).unwrap_or("."), restrict)?;
            let mut lines = Vec::new();
            let entries = std::fs::read_dir(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            for e in entries.flatten().take(500) {
                let meta = e.metadata().ok();
                let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                let name = e.file_name().to_string_lossy().to_string();
                if is_dir {
                    lines.push(format!("[dir]  {name}"));
                } else {
                    let size = meta.map(|m| m.len()).unwrap_or(0);
                    lines.push(format!("[file] {name} ({size} bytes)"));
                }
            }
            lines.sort();
            Ok(format!("{}\n{}", path.display(), lines.join("\n")))
        }
        "read_file" => {
            let path = resolve(workspace, arg(args, "path")?, restrict)?;
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(truncate(String::from_utf8_lossy(&bytes).to_string(), 50_000))
        }
        "write_file" => {
            let path = resolve(workspace, arg(args, "path")?, restrict)?;
            let content = arg(args, "content")?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(format!("Wrote {} bytes to {}", content.len(), path.display()))
        }
        "delete_path" => {
            let path = resolve(workspace, arg(args, "path")?, restrict)?;
            if restrict {
                let ws_real = PathBuf::from(workspace).canonicalize().map_err(|e| e.to_string())?;
                if path == ws_real {
                    return Err("Refusing to delete the workspace folder itself.".into());
                }
            }
            if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            }
            .map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(format!("Deleted {}", path.display()))
        }
        "run_shell" => {
            let command = arg(args, "command")?;
            let secs = args
                .get("timeout_secs")
                .and_then(|v| v.as_u64())
                .unwrap_or(120)
                .clamp(1, 600);
            let mut cmd = if cfg!(windows) {
                let mut c = tokio::process::Command::new("powershell");
                c.args(["-NoProfile", "-NonInteractive", "-Command", command]);
                c
            } else {
                let mut c = tokio::process::Command::new("sh");
                c.args(["-c", command]);
                c
            };
            if !workspace.trim().is_empty() && Path::new(workspace).is_dir() {
                cmd.current_dir(workspace);
            }
            cmd.kill_on_drop(true);
            #[cfg(windows)]
            {
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = tokio::time::timeout(Duration::from_secs(secs), cmd.output())
                .await
                .map_err(|_| format!("Timed out after {secs}s"))?
                .map_err(|e| format!("Couldn't run command: {e}"))?;
            let mut text = String::new();
            text.push_str(&String::from_utf8_lossy(&out.stdout));
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.trim().is_empty() {
                text.push_str("\n[stderr]\n");
                text.push_str(&err);
            }
            Ok(truncate(
                format!("exit code: {}\n{}", out.status.code().unwrap_or(-1), text),
                MAX_OUT,
            ))
        }
        "fetch_url" => {
            let url = arg(args, "url")?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("URL must start with http:// or https://".into());
            }
            let client = reqwest::Client::builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) local-agent/0.1")
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|e| e.to_string())?;
            let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
            let status = resp.status();
            let is_html = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .map(|v| v.contains("html"))
                .unwrap_or(false);
            let body = resp.text().await.map_err(|e| e.to_string())?;
            let body = if is_html { strip_html(&body) } else { body };
            Ok(truncate(format!("HTTP {status}\n{body}"), MAX_OUT))
        }
        other => Err(format!("Unknown tool: {other}")),
    }
}

/// Runs one tool call. Errors come back as text so the model can see them.
#[tauri::command]
pub async fn run_tool(
    app: AppHandle,
    name: String,
    args: Value,
    workspace: String,
    restrict: bool,
) -> Result<String, String> {
    let result = match exec(&name, &args, &workspace, restrict).await {
        Ok(s) => s,
        Err(e) => format!("ERROR: {e}"),
    };
    log(&app, &name, &args, &result);
    Ok(result)
}

/// Records that the user denied a tool call.
#[tauri::command]
pub fn tool_denied(app: AppHandle, name: String, args: Value) {
    log(&app, &name, &args, "DENIED by user");
}
