//! App control for Akita: launch a Windows app, read its window as an accessibility tree
//! (the same information screen readers use), click, type, press keys, read values and
//! take screenshots. By default only apps Akita launched itself can be controlled.

use serde_json::Value;

#[cfg(windows)]
use std::collections::HashSet;
#[cfg(windows)]
use std::sync::Mutex;

#[cfg(windows)]
static LAUNCHED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

#[cfg(windows)]
fn launched() -> HashSet<u32> {
    LAUNCHED.lock().unwrap().clone().unwrap_or_default()
}

pub async fn run(args: Value, workspace: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || run_blocking(&args, &workspace))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(not(windows))]
fn run_blocking(_args: &Value, _workspace: &str) -> Result<String, String> {
    Err("App control works on Windows only.".into())
}

#[cfg(windows)]
fn run_blocking(args: &Value, workspace: &str) -> Result<String, String> {
    win::run(args, workspace)
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::path::PathBuf;
    use uiautomation::patterns::{UIInvokePattern, UIValuePattern};
    use uiautomation::screenshots::Screenshot;
    use uiautomation::{UIAutomation, UIElement, UITreeWalker};

    fn es(e: uiautomation::Error) -> String {
        e.to_string()
    }

    fn s(args: &Value, k: &str) -> String {
        args.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
    }

    fn describe(e: &UIElement) -> String {
        let kind = e.get_localized_control_type().unwrap_or_default();
        let name = e.get_name().unwrap_or_default();
        let id = e.get_automation_id().unwrap_or_default();
        let enabled = e.is_enabled().unwrap_or(true);
        let mut out = if kind.is_empty() { "element".to_string() } else { kind };
        if !name.is_empty() {
            out.push_str(&format!(" \"{}\"", name.chars().take(80).collect::<String>()));
        }
        if !id.is_empty() {
            out.push_str(&format!(" id={id}"));
        }
        if !enabled {
            out.push_str(" (disabled)");
        }
        out
    }

    fn top_windows(a: &UIAutomation, w: &UITreeWalker) -> Result<Vec<UIElement>, String> {
        let root = a.get_root_element().map_err(es)?;
        let mut out = Vec::new();
        let mut cur = w.get_first_child(&root).ok();
        while let Some(e) = cur {
            let next = w.get_next_sibling(&e).ok();
            out.push(e);
            cur = next;
        }
        Ok(out)
    }

    /// The window to act on: launched by Akita (unless allow_any), matching `window` (title text or pid).
    fn find_window(a: &UIAutomation, w: &UITreeWalker, args: &Value) -> Result<UIElement, String> {
        let want = s(args, "window").to_lowercase();
        let allow_any = args.get("_allow_any").and_then(|v| v.as_bool()).unwrap_or(false);
        let mine = launched();
        let mut candidates = Vec::new();
        for e in top_windows(a, w)? {
            let pid = e.get_process_id().unwrap_or(0);
            if !allow_any && !mine.contains(&pid) {
                continue;
            }
            let title = e.get_name().unwrap_or_default();
            let matches = want.is_empty() || title.to_lowercase().contains(&want) || want == pid.to_string();
            if matches {
                candidates.push(e);
            }
        }
        candidates.into_iter().next().ok_or_else(|| {
            if allow_any {
                format!("No window matching \"{want}\". Use action \"windows\" to list them.")
            } else {
                format!("No window matching \"{want}\" from an app you launched. Launch the app first with action \"launch\" (only apps you launched can be controlled unless the user allows any window in Settings).")
            }
        })
    }

    fn tree(w: &UITreeWalker, el: &UIElement, path: &str, depth: usize, max_depth: usize, out: &mut Vec<String>) {
        if out.len() >= 400 {
            return;
        }
        out.push(format!("{}[{}] {}", "  ".repeat(depth), path, describe(el)));
        if depth >= max_depth {
            return;
        }
        let mut i = 0;
        let mut cur = w.get_first_child(el).ok();
        while let Some(c) = cur {
            let next = w.get_next_sibling(&c).ok();
            let p = if path.is_empty() { i.to_string() } else { format!("{path}.{i}") };
            tree(w, &c, &p, depth + 1, max_depth, out);
            cur = next;
            i += 1;
            if out.len() >= 400 {
                out.push("...(tree cut at 400 elements; inspect a smaller part with ref)".into());
                return;
            }
        }
    }

    fn by_ref(w: &UITreeWalker, window: UIElement, r: &str) -> Result<UIElement, String> {
        let mut cur = window;
        for part in r.split('.').filter(|p| !p.is_empty()) {
            let idx: usize = part.parse().map_err(|_| format!("Bad ref \"{r}\" (use the numbers in brackets from inspect)"))?;
            let mut child = w.get_first_child(&cur).map_err(|_| format!("ref \"{r}\" not found (the window changed? inspect again)"))?;
            for _ in 0..idx {
                child = w.get_next_sibling(&child).map_err(|_| format!("ref \"{r}\" not found (the window changed? inspect again)"))?;
            }
            cur = child;
        }
        Ok(cur)
    }

    fn target(a: &UIAutomation, w: &UITreeWalker, window: UIElement, args: &Value) -> Result<UIElement, String> {
        let r = s(args, "ref");
        if !r.is_empty() {
            return by_ref(w, window, &r);
        }
        let name = s(args, "name");
        if name.is_empty() {
            return Ok(window);
        }
        a.create_matcher()
            .from_ref(&window)
            .contains_name(name.clone())
            .depth(15)
            .timeout(2500)
            .find_first()
            .map_err(|_| format!("No element named like \"{name}\" in that window. Use inspect to see what's there."))
    }

    fn screenshot_dir(workspace: &str) -> Result<PathBuf, String> {
        let base = if workspace.trim().is_empty() { std::env::temp_dir() } else { PathBuf::from(workspace) };
        let d = base.join(".shiba").join("screens");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        Ok(d)
    }

    pub fn run(args: &Value, workspace: &str) -> Result<String, String> {
        let action = s(args, "action");
        if action == "launch" {
            let path = s(args, "path");
            if path.is_empty() {
                return Err("launch needs path (the .exe or file to open)".into());
            }
            let mut cmd = std::process::Command::new(&path);
            if let Some(a) = args.get("args").and_then(|v| v.as_str()) {
                cmd.args(crate::tools::split_args(a));
            }
            if !workspace.trim().is_empty() {
                cmd.current_dir(workspace);
            }
            let child = cmd.spawn().map_err(|e| format!("Couldn't start {path}: {e}"))?;
            let pid = child.id();
            LAUNCHED.lock().unwrap().get_or_insert_with(HashSet::new).insert(pid);
            // Give the window time to appear, then report it.
            let a = UIAutomation::new().map_err(es)?;
            let w = a.get_control_view_walker().map_err(es)?;
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let titles: Vec<String> = top_windows(&a, &w)?
                    .into_iter()
                    .filter(|e| e.get_process_id().unwrap_or(0) == pid)
                    .map(|e| e.get_name().unwrap_or_default())
                    .collect();
                if !titles.is_empty() {
                    return Ok(format!("Launched pid {pid}. Window: {}", titles.join(" | ")));
                }
            }
            return Ok(format!(
                "Launched pid {pid}, but no window appeared within 15s. If the app opens its window from a different process, use action \"windows\" and ask the user to allow any window in Settings."
            ));
        }

        let a = UIAutomation::new().map_err(es)?;
        let w = a.get_control_view_walker().map_err(es)?;
        match action.as_str() {
            "windows" => {
                let allow_any = args.get("_allow_any").and_then(|v| v.as_bool()).unwrap_or(false);
                let mine = launched();
                let mut out = Vec::new();
                for e in top_windows(&a, &w)? {
                    let pid = e.get_process_id().unwrap_or(0);
                    let title = e.get_name().unwrap_or_default();
                    if title.is_empty() {
                        continue;
                    }
                    let ok = allow_any || mine.contains(&pid);
                    out.push(format!("{} \"{}\" pid={pid}", if ok { "controllable" } else { "not launched by you" }, title));
                }
                Ok(if out.is_empty() { "No windows.".into() } else { out.join("\n") })
            }
            "inspect" => {
                let win = find_window(&a, &w, args)?;
                let r = s(args, "ref");
                let start = if r.is_empty() { win } else { by_ref(&w, win, &r)? };
                let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(6).clamp(1, 12) as usize;
                let mut out = Vec::new();
                tree(&w, &start, &r, 0, depth, &mut out);
                Ok(format!(
                    "Use the numbers in [brackets] as ref for click/type/read.\n{}",
                    out.join("\n")
                ))
            }
            "click" => {
                let win = find_window(&a, &w, args)?;
                let el = target(&a, &w, win, args)?;
                let what = describe(&el);
                if let Ok(p) = el.get_pattern::<UIInvokePattern>() {
                    if p.invoke().is_ok() {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        return Ok(format!("Clicked {what}"));
                    }
                }
                el.click().map_err(es)?;
                std::thread::sleep(std::time::Duration::from_millis(400));
                Ok(format!("Clicked {what} (mouse)"))
            }
            "type" => {
                let win = find_window(&a, &w, args)?;
                let el = target(&a, &w, win, args)?;
                let text = s(args, "text");
                let clear = args.get("clear").and_then(|v| v.as_bool()).unwrap_or(true);
                if let Ok(p) = el.get_pattern::<UIValuePattern>() {
                    let value = if clear { text.clone() } else { format!("{}{}", p.get_value().unwrap_or_default(), text) };
                    if p.set_value(&value).is_ok() {
                        return Ok(format!("Set {} to \"{}\"", describe(&el), value.chars().take(200).collect::<String>()));
                    }
                }
                el.set_focus().map_err(es)?;
                if clear {
                    let _ = el.send_keys("{ctrl}a{del}", 20);
                }
                el.send_text(&text, 15).map_err(es)?;
                Ok(format!("Typed into {}", describe(&el)))
            }
            "keys" => {
                let win = find_window(&a, &w, args)?;
                let el = target(&a, &w, win, args)?;
                let keys = s(args, "keys");
                let _ = el.set_focus();
                el.send_keys(&keys, 30).map_err(es)?;
                std::thread::sleep(std::time::Duration::from_millis(300));
                Ok(format!("Sent keys {keys}"))
            }
            "read" => {
                let win = find_window(&a, &w, args)?;
                let el = target(&a, &w, win, args)?;
                let mut out = describe(&el);
                if let Ok(p) = el.get_pattern::<UIValuePattern>() {
                    if let Ok(v) = p.get_value() {
                        out.push_str(&format!("\nvalue: {}", v.chars().take(4000).collect::<String>()));
                    }
                }
                Ok(out)
            }
            "screenshot" => {
                let win = find_window(&a, &w, args)?;
                let el = target(&a, &w, win, args)?;
                let shot = Screenshot::capture_element(&el).map_err(es)?;
                let file = screenshot_dir(workspace)?.join(format!("app-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")));
                shot.save_png(&file).map_err(es)?;
                Ok(format!("Saved screenshot: {}\nUse look_at_image on this path to see it.", file.display()))
            }
            "close" => {
                let win = find_window(&a, &w, args)?;
                let pid = win.get_process_id().map_err(es)?;
                let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T"]).output();
                if let Some(set) = LAUNCHED.lock().unwrap().as_mut() {
                    set.remove(&pid);
                }
                Ok(format!("Asked the app (pid {pid}) to close."))
            }
            "wait" => {
                let ms = args.get("ms").and_then(|v| v.as_u64()).unwrap_or(1000).min(30_000);
                std::thread::sleep(std::time::Duration::from_millis(ms));
                Ok(format!("Waited {ms} ms"))
            }
            other => Err(format!(
                "Unknown action \"{other}\". Use launch, windows, inspect, click, type, keys, read, screenshot, close or wait."
            )),
        }
    }
}
