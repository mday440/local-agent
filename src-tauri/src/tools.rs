//! The agent's tools: files, shell and web. Every call is written to a log.
//! With "restrict to workspace" on, paths can't leave the workspace folder.

use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use tauri::AppHandle;

const MAX_OUT: usize = 20_000;

// ---------- live processes: launch an app so the user can watch it run, and monitor it ----------
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

struct LiveProc {
    pid: u32,
    log: PathBuf,
    cmd: String,
    started: std::time::SystemTime,
    child: std::process::Child,
    exit: Option<i32>,
}

fn live_procs() -> &'static Mutex<HashMap<String, LiveProc>> {
    static L: OnceLock<Mutex<HashMap<String, LiveProc>>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(HashMap::new()))
}

fn tail_log(path: &Path, max_bytes: usize, max_lines: usize) -> String {
    let data = std::fs::read_to_string(path).unwrap_or_default();
    let data = if data.len() > max_bytes {
        data[data.len() - max_bytes..].to_string()
    } else {
        data
    };
    let lines: Vec<&str> = data.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

fn sanitize_id(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

/// Refreshes exit status for every live process and returns a snapshot for the UI monitor.
pub fn live_snapshot() -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    if let Ok(mut m) = live_procs().lock() {
        let ids: Vec<String> = m.keys().cloned().collect();
        for id in ids {
            let p = m.get_mut(&id).unwrap();
            if p.exit.is_none() {
                if let Ok(Some(st)) = p.child.try_wait() {
                    p.exit = Some(st.code().unwrap_or(-1));
                }
            }
            out.push(serde_json::json!({
                "name": id,
                "pid": p.pid,
                "cmd": p.cmd,
                "running": p.exit.is_none(),
                "exit": p.exit,
                "secs": p.started.elapsed().map(|d| d.as_secs()).unwrap_or(0),
                "log": tail_log(&p.log, 6000, 60),
            }));
        }
    }
    out
}

/// GET with retry + exponential backoff on rate-limit (429/430) and 5xx — for idempotent reads
/// like fetching a page or an explorer. Not used for requests that may have side effects.
async fn get_with_backoff(client: &reqwest::Client, url: &str, tries: u32) -> Result<reqwest::Response, String> {
    let mut last = String::new();
    for i in 0..tries {
        match client.get(url).send().await {
            Ok(r) => {
                let s = r.status().as_u16();
                if (s == 429 || s == 430 || s >= 500) && i + 1 < tries {
                    last = format!("HTTP {s}");
                } else {
                    return Ok(r);
                }
            }
            Err(e) => last = e.to_string(),
        }
        tokio::time::sleep(Duration::from_millis((800u64 << i) + (i as u64) * 150)).await; // ~0.8s,1.6s,3.2s
    }
    Err(format!("request failed after {tries} tries ({last})"))
}

/// Stops one live process (used by the UI monitor's Stop button).
pub fn live_stop(name: &str) -> bool {
    if let Ok(mut m) = live_procs().lock() {
        if let Some(p) = m.get_mut(name) {
            let pid = p.pid;
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).output();
            }
            let _ = pid;
            let _ = p.child.kill();
            let _ = p.child.wait();
            p.exit = Some(-1);
            return true;
        }
    }
    false
}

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

/// Turns Windows "\\?\C:\..." (from canonicalize) back into a normal "C:\..." path.
pub fn plain(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        if !rest.starts_with("UNC") {
            return PathBuf::from(rest.to_string());
        }
    }
    p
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
    let mut base = existing.canonicalize().map(plain).unwrap_or(existing);
    for name in rest.into_iter().rev() {
        base.push(name);
    }
    base
}

/// True if a path key sits inside one of the allowed-root keys (both already normalized/lowercased).
/// A drive-root key like "d:\\" contains anything on that drive; otherwise a child must sit under "root\\".
fn within_roots(tkey: &str, roots: &[String]) -> bool {
    roots.iter().any(|r| {
        let sep = if r.ends_with('\\') { r.clone() } else { format!("{r}\\") };
        tkey == *r || tkey.starts_with(&sep)
    })
}

fn resolve(workspace: &str, input: &str, restrict: bool, extra: &[String]) -> Result<PathBuf, String> {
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
        // A bare drive letter ("D:") means "current dir of D:" to Windows, not the root; fix it to "D:\\".
        fn fixup(s: &str) -> PathBuf {
            let t = s.trim();
            if t.len() == 2 && t.ends_with(':') && t.as_bytes()[0].is_ascii_alphabetic() {
                PathBuf::from(format!("{t}\\"))
            } else {
                PathBuf::from(t)
            }
        }
        // Comparison key: canonicalized if possible (else lexical), lowercased (Windows is
        // case-insensitive), back-slashes, no trailing slash except on a drive root like "d:\".
        fn key(p: &Path) -> String {
            let real = p.canonicalize().map(plain).unwrap_or_else(|_| normalize(p));
            let mut s = real.to_string_lossy().to_lowercase().replace('/', "\\");
            while s.len() > 3 && s.ends_with('\\') {
                s.pop();
            }
            s
        }
        // Allowed roots: the primary workspace plus any extra folders the user added.
        let mut roots: Vec<String> = Vec::new();
        if !workspace.trim().is_empty() {
            roots.push(key(&fixup(workspace)));
        }
        for f in extra {
            if !f.trim().is_empty() {
                roots.push(key(&fixup(f)));
            }
        }
        if roots.is_empty() {
            return Err("No workspace folder is set. Pick one in Settings.".into());
        }
        let target = real_path(&full);
        let tkey = key(&target);
        if within_roots(&tkey, &roots) {
            return Ok(target);
        }
        return Err(format!(
            "Blocked: {} is outside the workspace and the allowed folders. Allowed right now: {}. Add its folder under Settings, or turn off \"Restrict to workspace\".",
            full.display(),
            roots.join("; ")
        ));
    }
    Ok(full)
}

fn arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("Missing argument: {key}"))
}

pub fn strip_html(html: &str) -> String {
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

/// Splits a command line into arguments, honouring "double" and 'single' quotes.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '\'') => {
                quote = Some(c);
                has = true;
            }
            (None, c) if c.is_whitespace() => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Finds Blender: the newest "Blender x.y" folder under Program Files, or blender on PATH.
pub fn blender_path() -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(var) {
            let root = PathBuf::from(base).join("Blender Foundation");
            for e in std::fs::read_dir(&root).into_iter().flatten().flatten() {
                let exe = e.path().join("blender.exe");
                if exe.exists() {
                    found.push(exe);
                }
            }
        }
    }
    found.sort();
    if let Some(p) = found.pop() {
        return Some(p);
    }
    for p in ["/usr/bin/blender", "/Applications/Blender.app/Contents/MacOS/Blender"] {
        if std::path::Path::new(p).exists() {
            return Some(PathBuf::from(p));
        }
    }
    None
}

#[tauri::command]
pub fn blender_find() -> Option<String> {
    blender_path().map(|p| p.to_string_lossy().to_string())
}

/// Finds Microsoft Edge (always on Windows) or Chrome/Chromium.
fn browser_path() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(var) {
            c.push(PathBuf::from(&base).join("Microsoft/Edge/Application/msedge.exe"));
            c.push(PathBuf::from(&base).join("Google/Chrome/Application/chrome.exe"));
        }
    }
    for p in ["/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"] {
        c.push(PathBuf::from(p));
    }
    c.into_iter().find(|p| p.exists())
}

/// Runs the browser headless (separate profile, so it never touches your normal browser) and returns stdout.
async fn headless_browser(extra: &[&str]) -> Result<String, String> {
    let exe = browser_path().ok_or("No Edge or Chrome found for the built-in browser.")?;
    let url = extra.last().copied().unwrap_or("");
    if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file:")) {
        return Err("URL must start with http://, https:// or file:".into());
    }
    let profile = std::env::temp_dir().join("shiba10g-browser");
    let mut cmd = tokio::process::Command::new(exe);
    cmd.arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-first-run")
        .arg("--disable-extensions")
        .arg(format!("--user-data-dir={}", profile.display()))
        .args(extra)
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = tokio::time::timeout(Duration::from_secs(60), cmd.output())
        .await
        .map_err(|_| "The page took too long to load (60s)".to_string())?
        .map_err(|e| format!("Couldn't start the browser: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Reads an image for the vision model, as a data URL.
#[tauri::command]
pub fn read_image(workspace: String, path: String, restrict: bool, extra_folders: Option<Vec<String>>) -> Result<String, String> {
    use base64::Engine as _;
    let extra = extra_folders.unwrap_or_default();
    let p = resolve(&workspace, &path, restrict, &extra)?;
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => return Err("Only png, jpg, webp, gif or bmp images can be viewed.".into()),
    };
    let bytes = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    if bytes.len() > 12 * 1024 * 1024 {
        return Err("Image is over 12 MB.".into());
    }
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

pub const SKIP_DIRS: &[&str] = &[
    ".git", "node_modules", "target", "dist", "build", "__pycache__", ".venv", "venv", ".next", "bin", "obj",
];

/// Pulls (title, url, snippet) out of DuckDuckGo's HTML results page.
fn parse_ddg(html: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for chunk in html.split("class=\"result__a\"").skip(1) {
        let href = chunk
            .split("href=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("")
            .replace("&amp;", "&");
        let title = chunk
            .split_once('>')
            .map(|(_, rest)| rest.split("</a>").next().unwrap_or(""))
            .unwrap_or("");
        let snippet = chunk
            .split("class=\"result__snippet\"")
            .nth(1)
            .and_then(|s| s.split_once('>'))
            .map(|(_, rest)| rest.split("</a>").next().unwrap_or(""))
            .unwrap_or("");
        let full = if href.starts_with("//") { format!("https:{href}") } else { href.clone() };
        let real = reqwest::Url::parse(&full)
            .ok()
            .and_then(|u| u.query_pairs().find(|(k, _)| k == "uddg").map(|(_, v)| v.to_string()))
            .unwrap_or(full);
        if real.contains("duckduckgo.com/y.js") {
            continue; // ads
        }
        out.push((strip_html(title), real, strip_html(snippet)));
    }
    out
}

async fn exec(name: &str, args: &Value, workspace: &str, restrict: bool, extra: &[String]) -> Result<String, String> {
    match name {
        "list_dir" => {
            let path = resolve(workspace, args.get("path").and_then(|v| v.as_str()).unwrap_or("."), restrict, extra)?;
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
            let path = resolve(workspace, arg(args, "path")?, restrict, extra)?;
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(truncate(String::from_utf8_lossy(&bytes).to_string(), 50_000))
        }
        "write_file" => {
            let path = resolve(workspace, arg(args, "path")?, restrict, extra)?;
            let content = arg(args, "content")?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(format!("Wrote {} bytes to {}", content.len(), path.display()))
        }
        "edit_file" => {
            let path = resolve(workspace, arg(args, "path")?, restrict, extra)?;
            let old = arg(args, "old_text")?;
            let new = args.get("new_text").and_then(|v| v.as_str()).unwrap_or("");
            let all = args.get("replace_all").and_then(|v| v.as_bool()).unwrap_or(false);
            if old.is_empty() {
                return Err("old_text can't be empty. Use write_file to create a file.".into());
            }
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            // Tolerate Windows line endings in the file when the model sends \n.
            let crlf = text.contains("\r\n") && !old.contains("\r\n");
            let (old_s, new_s) = if crlf {
                (old.replace('\n', "\r\n"), new.replace('\n', "\r\n"))
            } else {
                (old.to_string(), new.to_string())
            };
            let count = text.matches(&old_s).count();
            if count == 0 {
                return Err("old_text was not found in the file. Read the file again and copy the exact text.".into());
            }
            if count > 1 && !all {
                return Err(format!(
                    "old_text appears {count} times. Include more surrounding lines to make it unique, or set replace_all."
                ));
            }
            let updated = if all { text.replace(&old_s, &new_s) } else { text.replacen(&old_s, &new_s, 1) };
            std::fs::write(&path, updated).map_err(|e| e.to_string())?;
            Ok(format!("Edited {} ({} replacement{})", path.display(), if all { count } else { 1 }, if all && count > 1 { "s" } else { "" }))
        }
        "search_files" => {
            let pattern = arg(args, "pattern")?;
            let root = resolve(workspace, args.get("path").and_then(|v| v.as_str()).unwrap_or("."), restrict, extra)?;
            let ext = args.get("file_ext").and_then(|v| v.as_str()).map(|s| s.trim_start_matches('.').to_lowercase());
            let re = regex::RegexBuilder::new(pattern)
                .case_insensitive(true)
                .build()
                .or_else(|_| regex::RegexBuilder::new(&regex::escape(pattern)).case_insensitive(true).build())
                .map_err(|e| e.to_string())?;
            let mut hits = Vec::new();
            let mut stack = vec![root.clone()];
            let mut files_seen = 0usize;
            'walk: while let Some(dir) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else { continue };
                for e in entries.flatten() {
                    let p = e.path();
                    let name = e.file_name().to_string_lossy().to_string();
                    let Ok(ft) = e.file_type() else { continue };
                    if ft.is_dir() {
                        if !SKIP_DIRS.contains(&name.as_str()) {
                            stack.push(p);
                        }
                        continue;
                    }
                    if let Some(want) = &ext {
                        let has = p.extension().and_then(|x| x.to_str()).map(|x| x.to_lowercase());
                        if has.as_deref() != Some(want.as_str()) {
                            continue;
                        }
                    }
                    if e.metadata().map(|m| m.len() > 2_000_000).unwrap_or(true) {
                        continue;
                    }
                    files_seen += 1;
                    if files_seen > 20_000 {
                        break 'walk;
                    }
                    let Ok(bytes) = std::fs::read(&p) else { continue };
                    if bytes.iter().take(4096).any(|b| *b == 0) {
                        continue;
                    }
                    let text = String::from_utf8_lossy(&bytes);
                    let rel = p.strip_prefix(&root).unwrap_or(&p).display().to_string();
                    for (i, line) in text.lines().enumerate() {
                        if re.is_match(line) {
                            let line: String = line.trim().chars().take(200).collect();
                            hits.push(format!("{rel}:{}: {line}", i + 1));
                            if hits.len() >= 200 {
                                break 'walk;
                            }
                        }
                    }
                }
            }
            if hits.is_empty() {
                Ok(format!("No matches for {pattern:?} in {}", root.display()))
            } else {
                Ok(format!("{} match(es):\n{}", hits.len(), hits.join("\n")))
            }
        }
        "web_search" => {
            let query = arg(args, "query")?;
            let url = reqwest::Url::parse_with_params("https://html.duckduckgo.com/html/", &[("q", query)])
                .map_err(|e| e.to_string())?;
            let client = reqwest::Client::builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
                .timeout(Duration::from_secs(20))
                .build()
                .map_err(|e| e.to_string())?;
            let html = client.get(url).send().await.map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
            let results = parse_ddg(&html);
            if results.is_empty() {
                return Err("No results (the search service may be rate-limiting). Try fetch_url on a known site instead.".into());
            }
            Ok(results
                .iter()
                .take(10)
                .enumerate()
                .map(|(i, (t, u, s))| format!("{}. {t}\n   {u}\n   {s}", i + 1))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "project_map" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
            let root = resolve(workspace, path, restrict, extra)?;
            if !root.is_dir() {
                return Err(format!("{} is not a folder", root.display()));
            }
            Ok(format!("{}\n{}", root.display(), build_map(&root, 12_000)))
        }
        "browse_page" => {
            let url = arg(args, "url")?;
            let html = headless_browser(&["--dump-dom", "--virtual-time-budget=8000", url]).await?;
            let text = strip_html(&html);
            let title = html
                .split("<title")
                .nth(1)
                .and_then(|t| t.split_once('>'))
                .map(|(_, r)| r.split("</title>").next().unwrap_or("").trim().to_string())
                .unwrap_or_default();
            Ok(truncate(format!("Title: {title}\n{text}"), MAX_OUT))
        }
        "screenshot_page" => {
            let url = arg(args, "url")?;
            let width = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1280).clamp(320, 3840);
            let height = args.get("height").and_then(|v| v.as_u64()).unwrap_or(900).clamp(240, 4000);
            let dir = if workspace.trim().is_empty() {
                std::env::temp_dir().join("shiba10g-screens")
            } else {
                PathBuf::from(workspace).join(".shiba").join("screens")
            };
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join(format!("shot-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S")));
            let shot = format!("--screenshot={}", file.display());
            let size = format!("--window-size={width},{height}");
            headless_browser(&[&shot, &size, "--hide-scrollbars", "--virtual-time-budget=8000", url]).await?;
            if !file.exists() {
                return Err("The browser didn't save a screenshot (is the URL reachable?)".into());
            }
            Ok(format!("Saved screenshot: {}\nUse look_at_image on this path to see it.", file.display()))
        }
        "git" => {
            let line = arg(args, "args")?;
            let parts = split_args(line);
            if parts.is_empty() {
                return Err("Give git arguments, e.g. \"status\"".into());
            }
            let mut cmd = tokio::process::Command::new("git");
            cmd.args(&parts).kill_on_drop(true);
            if !workspace.trim().is_empty() && Path::new(workspace).is_dir() {
                cmd.current_dir(workspace);
            }
            #[cfg(windows)]
            {
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = tokio::time::timeout(Duration::from_secs(180), cmd.output())
                .await
                .map_err(|_| "git timed out".to_string())?
                .map_err(|e| format!("Couldn't run git (is Git for Windows installed?): {e}"))?;
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.trim().is_empty() {
                text.push_str("\n[stderr]\n");
                text.push_str(&err);
            }
            Ok(truncate(format!("exit code: {}\n{}", out.status.code().unwrap_or(-1), text), MAX_OUT))
        }
        "blender_run" => {
            let script = arg(args, "script")?;
            let exe = match args.get("_blender_path").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                Some(p) => PathBuf::from(p),
                None => blender_path().ok_or("Blender isn't installed (or wasn't found). Install it from blender.org or with: winget install BlenderFoundation.Blender — or set its path in Settings.")?,
            };
            let ws = if workspace.trim().is_empty() { std::env::temp_dir() } else { PathBuf::from(workspace) };
            let dir = ws.join(".shiba").join("blender");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join(format!("script-{}.py", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")));
            std::fs::write(&file, script).map_err(|e| e.to_string())?;
            let secs = args.get("timeout_secs").and_then(|v| v.as_u64()).unwrap_or(600).clamp(10, 1800);
            let mut cmd = tokio::process::Command::new(&exe);
            cmd.arg("-b");
            if let Some(blend) = args.get("blend_file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                cmd.arg(resolve(workspace, blend, restrict, extra)?);
            }
            cmd.arg("--python-exit-code").arg("1").arg("--python").arg(&file).current_dir(&ws).kill_on_drop(true);
            #[cfg(windows)]
            cmd.creation_flags(0x0800_0000);
            let out = tokio::time::timeout(Duration::from_secs(secs), cmd.output())
                .await
                .map_err(|_| format!("Blender timed out after {secs}s"))?
                .map_err(|e| format!("Couldn't start Blender: {e}"))?;
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.trim().is_empty() {
                text.push_str("\n[stderr]\n");
                text.push_str(&err);
            }
            // Keep the end: that's where errors and "Saved:" lines are.
            let tail: String = if text.chars().count() > 12_000 {
                format!("...[earlier output cut]\n{}", text.chars().skip(text.chars().count() - 12_000).collect::<String>())
            } else {
                text
            };
            Ok(format!("exit code: {}\nscript: {}\n{}", out.status.code().unwrap_or(-1), file.display(), tail))
        }
        "http_request" => {
            let url = arg(args, "url")?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("URL must start with http:// or https://".into());
            }
            let method = args.get("method").and_then(|v| v.as_str()).unwrap_or("GET").to_uppercase();
            let m = reqwest::Method::from_bytes(method.as_bytes()).map_err(|_| format!("Bad method {method}"))?;
            let secs = args.get("timeout_secs").and_then(|v| v.as_u64()).unwrap_or(30).clamp(1, 300);
            let mut req = reqwest::Client::new().request(m, url).timeout(Duration::from_secs(secs));
            if let Some(h) = args.get("headers").and_then(|v| v.as_object()) {
                for (k, v) in h {
                    req = req.header(k.as_str(), v.as_str().unwrap_or(&v.to_string()));
                }
            }
            if let Some(b) = args.get("body") {
                req = match b {
                    Value::String(s) => req.body(s.clone()),
                    other => req.json(other),
                };
            }
            let started = std::time::Instant::now();
            let resp = req.send().await.map_err(|e| e.to_string())?;
            let status = resp.status();
            let mut head = String::new();
            for k in ["content-type", "content-length", "location", "set-cookie", "server", "cache-control"] {
                if let Some(v) = resp.headers().get(k).and_then(|v| v.to_str().ok()) {
                    head.push_str(&format!("{k}: {}\n", v.chars().take(200).collect::<String>()));
                }
            }
            let body = resp.text().await.map_err(|e| e.to_string())?;
            Ok(truncate(format!("HTTP {status} in {} ms\n{head}\n{body}", started.elapsed().as_millis()), MAX_OUT))
        }
        "download_file" => {
            use futures_util::StreamExt;
            use tokio::io::AsyncWriteExt;
            let url = arg(args, "url")?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("URL must start with http:// or https://".into());
            }
            let path = resolve(workspace, arg(args, "path")?, restrict, extra)?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let resp = reqwest::Client::builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Shiba10G")
                .build()
                .map_err(|e| e.to_string())?
                .get(url)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("Download failed: HTTP {}", resp.status()));
            }
            let mut file = tokio::fs::File::create(&path).await.map_err(|e| e.to_string())?;
            let mut stream = resp.bytes_stream();
            let mut n: u64 = 0;
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| e.to_string())?;
                n += chunk.len() as u64;
                if n > 2 * 1024 * 1024 * 1024 {
                    return Err("Download is over 2 GB; stopped.".into());
                }
                file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            }
            file.flush().await.map_err(|e| e.to_string())?;
            Ok(format!("Downloaded {} bytes to {}", n, path.display()))
        }
        "delete_path" => {
            let path = resolve(workspace, arg(args, "path")?, restrict, extra)?;
            if restrict {
                let ws_real = PathBuf::from(workspace).canonicalize().map(plain).map_err(|e| e.to_string())?;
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
        "dev_env" => {
            // Report which developer tools are installed, so agents can adapt (e.g. use `dotnet build`
            // when msbuild is missing) instead of failing on a command that isn't there.
            let ps = "function V($n,$a){ $c=Get-Command $n -ErrorAction SilentlyContinue; if($c){ try{ $o=(& $n $a 2>&1 | Select-Object -First 1) } catch { $o='installed' }; \"$n: $o\" } else { \"$n: NOT FOUND\" } }\nV node '--version'; V npm '--version'; V dotnet '--version'; V python '--version'; V pip '--version'; V pyinstaller '--version'; V git '--version'; V cargo '--version'; V rustc '--version'; V cmake '--version'; V go 'version'; V java '-version'; V msbuild '-version'";
            let sh = "for t in node npm dotnet python3 pip3 git cargo rustc cmake go java; do if command -v $t >/dev/null 2>&1; then echo \"$t: $($t --version 2>&1 | head -n1)\"; else echo \"$t: NOT FOUND\"; fi; done";
            let mut cmd = if cfg!(windows) {
                let mut c = tokio::process::Command::new("powershell");
                c.args(["-NoProfile", "-NonInteractive", "-Command", ps]);
                c
            } else {
                let mut c = tokio::process::Command::new("sh");
                c.args(["-c", sh]);
                c
            };
            cmd.kill_on_drop(true);
            #[cfg(windows)]
            {
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = tokio::time::timeout(Duration::from_secs(60), cmd.output())
                .await
                .map_err(|_| "Timed out checking tools".to_string())?
                .map_err(|e| format!("Couldn't check tools: {e}"))?;
            Ok(truncate(
                format!(
                    "Developer tools on this PC (for building apps):\n{}",
                    String::from_utf8_lossy(&out.stdout)
                ),
                MAX_OUT,
            ))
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
            let resp = get_with_backoff(&client, url, 3).await?;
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
        "launch_app" => {
            let command = arg(args, "command")?;
            let id = args
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("app{}", live_procs().lock().map(|m| m.len() + 1).unwrap_or(1)));
            let base = if !workspace.trim().is_empty() && Path::new(workspace).is_dir() {
                PathBuf::from(workspace)
            } else {
                std::env::temp_dir()
            };
            let rundir = base.join(".shiba-run");
            let _ = std::fs::create_dir_all(&rundir);
            let logp = rundir.join(format!("{}.log", sanitize_id(&id)));
            let file = std::fs::File::create(&logp).map_err(|e| format!("Couldn't create log file: {e}"))?;
            let errf = file.try_clone().map_err(|e| e.to_string())?;
            let mut cmd = if cfg!(windows) {
                let mut c = std::process::Command::new("powershell");
                c.args(["-NoProfile", "-NonInteractive", "-Command", command]);
                c
            } else {
                let mut c = std::process::Command::new("sh");
                c.args(["-c", command]);
                c
            };
            if base.is_dir() {
                cmd.current_dir(&base);
            }
            cmd.stdin(std::process::Stdio::null());
            cmd.stdout(std::process::Stdio::from(file));
            cmd.stderr(std::process::Stdio::from(errf));
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let child = cmd.spawn().map_err(|e| format!("Couldn't launch: {e}"))?;
            let pid = child.id();
            if let Ok(mut m) = live_procs().lock() {
                if let Some(mut old) = m.remove(&id) {
                    let _ = old.child.kill();
                }
                m.insert(id.clone(), LiveProc { pid, log: logp.clone(), cmd: command.to_string(), started: std::time::SystemTime::now(), child, exit: None });
            }
            Ok(format!(
                "Launched \"{id}\" (pid {pid}) — it's running now, so the user can watch it. Output is captured to a log. Call app_status (name \"{id}\") in a moment to confirm it started without errors, and stop_app to stop it. If it exits immediately with an error, read the output and fix it. Log: {}",
                logp.display()
            ))
        }
        "app_status" => {
            let want = args.get("name").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty());
            let snap = live_snapshot();
            if snap.is_empty() {
                return Ok("No apps have been launched yet. Use launch_app to start one so the user can watch it run.".into());
            }
            let mut out = String::new();
            for p in &snap {
                let id = p["name"].as_str().unwrap_or("");
                if let Some(w) = want {
                    if w != id {
                        continue;
                    }
                }
                let state = if p["running"].as_bool().unwrap_or(false) {
                    "RUNNING".to_string()
                } else {
                    match p["exit"].as_i64() {
                        Some(0) => "exited cleanly (0)".to_string(),
                        Some(c) => format!("exited with error (code {c})"),
                        None => "stopped".to_string(),
                    }
                };
                let log = p["log"].as_str().unwrap_or("");
                out.push_str(&format!(
                    "\"{id}\" pid {} — {state}, up {}s\n$ {}\n--- latest output ---\n{}\n\n",
                    p["pid"].as_u64().unwrap_or(0),
                    p["secs"].as_u64().unwrap_or(0),
                    p["cmd"].as_str().unwrap_or(""),
                    if log.trim().is_empty() { "(no output yet)" } else { log },
                ));
            }
            if out.is_empty() {
                out = format!("No launched app named \"{}\".", want.unwrap_or(""));
            }
            Ok(truncate(out, MAX_OUT))
        }
        "stop_app" => {
            let id = arg(args, "name")?;
            if live_stop(id) {
                Ok(format!("Stopped \"{id}\"."))
            } else {
                Ok(format!("No launched app named \"{id}\" (nothing to stop)."))
            }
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
    extra_folders: Option<Vec<String>>,
) -> Result<String, String> {
    let extra = extra_folders.unwrap_or_default();
    let outcome = if ["system_snapshot", "security_baseline", "ai_audit"].contains(&name.as_str()) {
        crate::guardian::run(&app, &name, &args).await
    } else if name == "app" {
        crate::appcontrol::run(args.clone(), workspace.clone()).await
    } else {
        exec(&name, &args, &workspace, restrict, &extra).await
    };
    let result = match outcome {
        Ok(s) => s,
        Err(e) => format!("ERROR: {e}"),
    };
    log(&app, &name, &args, &result);
    Ok(result)
}

/// Live-apps monitor: snapshot of every app the agents launched (for the UI panel).
#[tauri::command]
pub fn live_apps() -> Vec<Value> {
    live_snapshot()
}

/// Stops a live app from the UI monitor's Stop button.
#[tauri::command]
pub fn live_app_stop(name: String) -> bool {
    live_stop(&name)
}

/// Records that the user denied a tool call.
#[tauri::command]
pub fn tool_denied(app: AppHandle, name: String, args: Value) {
    log(&app, &name, &args, "DENIED by user");
}

// ---------- project map: folder tree + main symbols, so agents don't waste steps exploring ----------

const CODE_EXTS: &[&str] = &[
    "rs", "ts", "tsx", "js", "jsx", "mjs", "py", "cs", "go", "java", "kt", "swift", "rb", "php", "c", "cc", "cpp", "h", "hpp", "vue", "svelte",
];

fn symbol_line(ext: &str, line: &str) -> bool {
    let t = line.trim_start();
    let starts = |ps: &[&str]| ps.iter().any(|p| t.starts_with(p));
    match ext {
        "rs" => starts(&["pub fn ", "fn ", "pub async fn ", "async fn ", "pub struct ", "struct ", "pub enum ", "enum ", "pub trait ", "trait ", "impl ", "pub mod ", "mod "]),
        "py" => starts(&["def ", "async def ", "class "]),
        "go" => starts(&["func ", "type "]),
        "cs" | "java" | "kt" | "swift" => {
            (t.contains("class ") || t.contains("interface ") || t.contains("struct ") || t.contains("enum ") || t.contains(" fun ") || t.starts_with("fun ") || t.starts_with("func "))
                || ((t.starts_with("public ") || t.starts_with("private ") || t.starts_with("internal ") || t.starts_with("protected ")) && t.contains('(') && !t.ends_with(';'))
        }
        "c" | "cc" | "cpp" | "h" | "hpp" => {
            !line.starts_with(' ') && !line.starts_with('\t') && (t.contains('(') && !t.ends_with(';') && !t.starts_with('#') && !t.starts_with("//") || t.starts_with("struct ") || t.starts_with("class "))
        }
        "rb" => starts(&["def ", "class ", "module "]),
        "php" => t.contains("function ") || starts(&["class ", "interface "]),
        _ => starts(&["export ", "function ", "async function ", "class ", "interface ", "type "]) || (t.starts_with("const ") && t.contains("=>")),
    }
}

pub fn build_map(root: &Path, max_chars: usize) -> String {
    let mut out = String::new();
    let mut entries = 0usize;
    fn walk(dir: &Path, root: &Path, depth: usize, out: &mut String, entries: &mut usize, max: usize) {
        if depth > 5 || out.len() > max || *entries > 600 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut items: Vec<_> = rd.flatten().collect();
        items.sort_by_key(|e| (!e.path().is_dir(), e.file_name()));
        for e in items {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && name != ".env.example" {
                continue;
            }
            let p = e.path();
            let indent = "  ".repeat(depth);
            *entries += 1;
            if p.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    out.push_str(&format!("{indent}{name}/ (skipped)\n"));
                    continue;
                }
                out.push_str(&format!("{indent}{name}/\n"));
                walk(&p, root, depth + 1, out, entries, max);
            } else {
                out.push_str(&format!("{indent}{name}\n"));
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
                if CODE_EXTS.contains(&ext.as_str()) && e.metadata().map(|m| m.len() < 400_000).unwrap_or(false) {
                    if let Ok(text) = std::fs::read_to_string(&p) {
                        let mut n = 0;
                        for (i, line) in text.lines().enumerate() {
                            if symbol_line(&ext, line) {
                                let l: String = line.trim().trim_end_matches('{').trim().chars().take(110).collect();
                                out.push_str(&format!("{indent}  · L{}: {l}\n", i + 1));
                                n += 1;
                                if n >= 25 {
                                    out.push_str(&format!("{indent}  · …\n"));
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            if out.len() > max {
                out.push_str("…(map truncated)\n");
                return;
            }
        }
    }
    walk(root, root, 0, &mut out, &mut entries, max_chars);
    out
}

/// The project map, as a tool for agents and for the automatic summary at the start of a task.
#[tauri::command]
pub fn project_map(workspace: String, path: Option<String>, max_chars: Option<usize>, restrict: Option<bool>, extra_folders: Option<Vec<String>>) -> Result<String, String> {
    let extra = extra_folders.unwrap_or_default();
    let root = resolve(&workspace, path.as_deref().unwrap_or("."), restrict.unwrap_or(true), &extra)?;
    if !root.is_dir() {
        return Err(format!("{} is not a folder", root.display()));
    }
    let map = build_map(&root, max_chars.unwrap_or(12_000));
    Ok(if map.trim().is_empty() { format!("{} is empty.", root.display()) } else { format!("{}\n{map}", root.display()) })
}

#[cfg(test)]
mod map_tests {
    #[test]
    fn map_lists_symbols_and_skips_deps() {
        let m = super::build_map(std::path::Path::new("/tmp/pmtest"), 5000);
        println!("{m}");
        assert!(m.contains("export function getUser"));
        assert!(m.contains("def main"));
        assert!(m.contains("node_modules/ (skipped)"));
    }
}

#[cfg(test)]
mod split_tests {
    #[test]
    fn splits_quotes() {
        assert_eq!(super::split_args(r#"commit -m "fix the build" --quiet"#), vec!["commit", "-m", "fix the build", "--quiet"]);
        assert_eq!(super::split_args("log -n 5"), vec!["log", "-n", "5"]);
    }
}

#[cfg(test)]
mod plain_tests {
    #[test]
    fn strips_verbatim_prefix() {
        use std::path::PathBuf;
        assert_eq!(super::plain(PathBuf::from(r"\\?\C:\Users\a")), PathBuf::from(r"C:\Users\a"));
        assert_eq!(super::plain(PathBuf::from(r"\\?\UNC\server\share")), PathBuf::from(r"\\?\UNC\server\share"));
        assert_eq!(super::plain(PathBuf::from("/home/x")), PathBuf::from("/home/x"));
    }
}

#[cfg(test)]
mod folder_tests {
    use super::within_roots;
    #[test]
    fn drive_root_contains_children() {
        let roots = vec!["c:\\shiba10g workspace".to_string(), "d:\\".to_string()];
        assert!(within_roots("d:\\firmware\\wallet.csproj", &roots));
        assert!(within_roots("d:\\", &roots));
        assert!(within_roots("c:\\shiba10g workspace\\a.txt", &roots));
        assert!(within_roots("c:\\shiba10g workspace", &roots));
    }
    #[test]
    fn blocks_outside_and_sibling_prefixes() {
        let roots = vec!["c:\\ws".to_string()];
        assert!(!within_roots("c:\\ws2\\a.txt", &roots)); // sibling, not a child
        assert!(!within_roots("e:\\secret\\a.txt", &roots));
        assert!(within_roots("c:\\ws\\sub\\a.txt", &roots));
    }
}
