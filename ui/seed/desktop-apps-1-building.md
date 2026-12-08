# Building desktop apps (Tauri & Electron)

Most projects here are thick clients. Prefer Tauri for new apps (small, fast, Rust backend);
use Electron where a project already uses it.

## Tauri (preferred)
- Stack: a web UI (HTML/CSS/JS or a framework) + a Rust backend; the OS webview renders the UI.
- Prereqs: Node.js, Rust (rustup), and on Windows the WebView2 runtime (usually present on Win10/11)
  and MSVC build tools for the Rust side.
- Scaffold: `npm create tauri-app@latest`. Dev: `npm run tauri dev`. Build: `npm run tauri build`
  (produces an installer under `src-tauri/target/release/bundle/`).
- Frontend ↔ backend: expose Rust functions with `#[tauri::command]`, register them in the
  `invoke_handler`, and call them from JS via `window.__TAURI__.core.invoke("name", {args})`.
- Keep markup/styles/script organized; put long-running or privileged work in Rust commands, not
  the webview.
- Config lives in `src-tauri/tauri.conf.json` (window, bundle, icons). Icons: generate the set from
  one source with `cargo tauri icon icon.png` (or rsvg/ImageMagick) — ico + pngs under src-tauri/icons.

## Electron (when already chosen)
- Stack: Chromium + Node. Main process (Node, full OS access) + renderer (the UI).
- Keep `nodeIntegration` off and `contextIsolation` on; expose a minimal, typed API via a
  `preload.js` + `contextBridge`, and do privileged work in the main process over IPC.
- Package with electron-builder (`npm run dist`) for a Windows NSIS installer.

## Windows specifics
- Smart App Control stays ON → an unsigned build may be blocked. Deliver via the proper installer;
  code-signing is the real fix if blocking is a problem. Don't tell the user to disable it.
- Build the installer on CI (GitHub Actions) for a clean, reproducible artifact when possible.
- Test the built app, don't just build it: launch it (launch_app), confirm the window opens and
  core features work, read the console/logs, fix startup errors, then call it done.

## Shipping checklist
Runs from a clean install · no missing-runtime errors · icons and app name correct · a README with
how to run/build · dependencies pinned · scratch files removed.
