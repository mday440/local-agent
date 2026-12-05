# Local Agent

A Windows desktop app that runs its own AI model on your GPU (no Ollama, no cloud) and gives it tools to work on your PC.

- **Built-in engine:** llama.cpp (Vulkan build), so it runs on Intel Arc, AMD and NVIDIA cards.
- **Models:** download any GGUF model (presets for Qwen3 and Llama 3.1, or paste any Hugging Face link), or load one from disk.
- **Agent tools:** list folders, read/write/delete files, run PowerShell, fetch web pages.
- **Your rules:** pick a workspace folder, choose whether file tools are fenced into it, and choose when it asks before acting (risky actions, everything, or never). Every tool call is logged.

## Getting the installer

GitHub Actions builds it on every push to `main`:
**Actions → latest "Build Windows installer" run → Artifacts → LocalAgent-Windows-Installer**.

Tag a version (`v0.1.0`) to also publish it as a Release.

> The installer isn't code-signed yet, so Windows Smart App Control will block it. It runs once the build is signed (e.g. with Microsoft Artifact Signing) or Smart App Control is off.

## First run

1. **Models** tab → download *Qwen3 8B* (about 5 GB) → **Start**. Wait for the green dot.
2. **Settings** → pick a workspace folder.
3. **Chat**.

## Where things live

`%APPDATA%\com.mday440.localagent\` holds `models\`, `server.log` (engine output) and `tool-log.txt` (every tool call).

## Project layout

- `ui/`: the interface (plain HTML/CSS/JS, includes the agent loop)
- `src-tauri/src/server.rs`: starts/stops llama-server, sends chat requests
- `src-tauri/src/models.rs`: model downloads and listing
- `src-tauri/src/tools.rs`: the agent's tools
- `.github/workflows/build.yml`: Windows installer build
