# Shiba10G

A Windows desktop app that runs its own AI model on your GPU (no Ollama, no cloud) and puts a team of AI agents to work on your PC.

**The team** (watch them all live on the **Team** screen):
- **Lead**: takes big requests and hands work to the specialists.
- **Research**: web search, reads sources, writes cited notes.
- **Code**: plans and writes full applications, edits precisely, tests as it goes.
- **Build**: compiles, runs tests, fixes build errors, packages installers.
- **Security**: audits your code, dependencies and configs, and fixes what it finds.

Each agent can run on the built-in engine or its own OpenAI-compatible server (e.g. a bigger coding model on another machine).

**The Kennel** (main screen): each agent is a Shiba (drawn from the real Shiba10G) with its own gear. You see what each one is doing, its progress, the Lead's handoff trail, and a "Needs you" bar for approvals.

**Self-learning and self-correction.** The model's weights don't change; each agent builds its own memory:
- After every task the agent reviews its work and saves up to 3 lessons. Lessons are added to its instructions on the next task.
- Agents can save lessons themselves (`save_lesson`) and search their past tasks (`recall`).
- Rate a finished task **Good** or **Needs work** in Chat; "Needs work" plus a note becomes a lesson.
- While working: failed commands get a "find the cause first" nudge, an identical call made a third time is blocked, an agent that keeps repeating itself stops, and Code/Build must verify changes before saying they're done.
- Edit or erase what an agent has learned on the **Agents** tab. When a list passes 50 lessons it's tidied automatically.

Each agent's data lives in `%APPDATA%\com.mday440.shiba10g\agents\<agent>\`: `lessons.md` (what it learned) and `runs.jsonl` (task history).


- **Built-in engine:** llama.cpp (Vulkan build), so it runs on Intel Arc, AMD and NVIDIA cards.
- **Models:** download any GGUF model (presets for Qwen3 and Llama 3.1, or paste any Hugging Face link), or load one from disk.
- **Agent tools:** list folders, read/write/edit/delete files, search code, run PowerShell, web search, fetch pages.
- **Your rules:** pick a workspace folder, choose whether file tools are fenced into it, and choose when it asks before acting (risky actions, everything, or never). Every tool call is logged.

## Getting the installer

GitHub Actions builds it on every push to `main`:
**Actions → latest "Build Windows installer" run → Artifacts → Shiba10G-Windows-Installer**.

Tag a version (`v0.1.0`) to also publish it as a Release.

> The installer isn't code-signed yet, so Windows Smart App Control will block it. It runs once the build is signed (e.g. with Microsoft Artifact Signing) or Smart App Control is off.

## First run

1. **Models** tab → download *Qwen3 8B* (about 5 GB) → **Start**. Wait for the green dot.
2. **Settings** → pick a workspace folder.
3. **Team** tab: give the Lead a task, or any agent its own task.

## Where things live

`%APPDATA%\com.mday440.shiba10g\` holds `models\`, `server.log` (engine output) and `tool-log.txt` (every tool call).

## Project layout

- `ui/agents.js`: the agents' instructions and tool sets
- `ui/app.js`: the interface, Team screen and agent loop
- `src-tauri/src/server.rs`: starts/stops llama-server, sends chat requests
- `src-tauri/src/models.rs`: model downloads and listing
- `src-tauri/src/tools.rs`: the agent's tools
- `.github/workflows/build.yml`: Windows installer build
