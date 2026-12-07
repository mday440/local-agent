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

## Everything else it can do

- **Undo button.** An undo point of the workspace is saved before every mission. *Undo last mission* in the Kennel (or Settings → Undo points) puts files back.
- **Tools tab (MCP).** Plug in ready-made tool servers, e.g. browser control (Playwright). Untrusted servers ask before each use.
- **Protection against hidden instructions.** Web pages, search results, images and outside tools are marked as untrusted. After an agent reads them, it must ask before writing, deleting or running anything.
- **Live typing** in Chat and in the Kennel bubbles.
- **Resume.** If the app closes mid-mission, the pups show *Resume*.
- **Smarter memory.** Team memory shared by all agents; with the Memory engine running, `recall` searches by meaning.
- **Project map** of the workspace, given to Code/Build/Security/QA/Docs automatically.
- **Three engines.** Main, second (e.g. Qwen2.5 Coder for the Code agent, or a vision model) and memory. Draft model for speed, parallel slots, per-agent engine choice.
- **Browser and vision.** `browse_page` (JavaScript runs), `screenshot_page`, and `look_at_image` with a vision model so agents can check the UIs they build.
- **git tool.** Read-only commands run freely; anything that changes the repo asks.
- **QA and Docs agents.**
- **Knowledge library.** Reference documents by topic (Knowledge tab): import files, add web pages, paste text, or ask the Lead to build a library on a subject (Research collects and saves the sources). Agents search it by meaning (memory engine) or keywords before relying on memory.
- **Studio agent (3D).** Models, lights, renders and animates in Blender by scripting it (`blender_run`), then checks each render with vision. Needs Blender installed (found automatically).
- **Akita agent (app tester, wears the crown).** Launches any app the team builds (or any program on your PC), reads its window, clicks every button, types into every field, takes screenshots and reports what works and what breaks, then hands bugs back to Code/Build. By default it only controls apps it launched itself; Settings → "Let Akita control any open window" widens that. Launching and closing an app asks for your OK.
- **Bigger toolkits.** New `app` (Windows UI Automation), `http_request` (test APIs; anything other than GET/HEAD asks first) and `download_file` (asks first) tools, and every agent now carries the basic and advanced tools for its job.
- **Research when stuck.** If an agent fails twice, it stops guessing and researches the problem (its past lessons, the knowledge library, a web search of the exact error, the docs) before trying again, then saves the fix as a lesson. If it gets stuck in a loop it gets one research round before giving up. If a teammate fails, the Lead sends Research after the cause and hands the task back with the findings (up to 2 tries).
- **🌙 Night shift.** Pick an agent and a skill before bed. It studies and practices non-stop until you press Stop: each round it researches something new (and saves notes for the whole team), then does a practice exercise for real in its own practice folder with no web access. It keeps the PC awake, skips anything that needs your OK instead of waiting, picks up where the last night left off, and shows a morning report.
- **The whole team shares what it learns.** Every agent can add to the knowledge library, and `recall` searches every agent's lessons plus team memory.
- **Two at a time.** The Lead hands every teammate a task at once; they run two at a time (Settings → "Agents working at once") and the rest queue. Team mode now gives each of the two agents more context.
- **Upgrades itself.** A full developer handoff (`ui/handoff.md`) is loaded into the knowledge library as topic `shiba10g`. Ask the Lead to change Shiba10G and it works on a copy of this repo, pushes the change (with your OK), watches the GitHub build and gives you the installer link.
- **Swap the model without losing anything.** On the Models tab, download any GGUF (there's a one-click "Qwen3 8B (abliterated)" option, a no-refusals drop-in for the standard model) and hit "Use as main model". The engine restarts on the new model; every agent's lessons, team memory, the knowledge library, missions and settings stay exactly as they were, because they're stored separately from the model.
- **Work across several folders.** Settings → "Other folders the agents can use" lets you add your other projects (e.g. your SNEAK app). Agents can then read and work in those folders by full path, while "Restrict to workspace" stays on and new files still go to the main workspace.
- **Knows your dev tools.** Agents can run a `dev_env` check that lists which build tools are installed (dotnet, node, python, git, cargo, msbuild, cmake, go, java) and their versions, so they build with what you actually have instead of guessing.
- **Try again.** Each agent card has a "Try again" button that appears when a run was stopped or errored; it reruns that agent's last task from the start. ("Resume" still appears separately after the app was closed mid-task.)
- **Blinks when it needs you.** When an agent is waiting for your approval, its card pulses with an orange glow and the Kennel tab blinks, so you don't miss the request.
- **Auto-approve toggle.** A switch in the Kennel header: on, agents act without asking; off, they ask before risky actions (writing/deleting files, shell commands, downloads, launching apps). Stays in sync with the detailed approval setting in Settings.
- **Professional crypto knowledge built in.** The library ships with a thorough "crypto-wallet" topic the agents look up before any crypto/wallet/security work: blockchain and consensus fundamentals, UTXO vs account models, keys/addresses, BIP32/39/44 and SLIP standards, signing (ECDSA/Schnorr/EdDSA, PSBT, EIP-712), the exact Python packages, key security and a wallet audit checklist, and real hardware-wallet engineering (secure elements, firmware, attestation, air-gap).
- **Senior-level cryptography track.** A separate "cryptography" topic covers advanced primitives (secp256k1/ed25519/BLS, AEAD, KDFs, constant-time), protocols (Shamir, threshold/MPC, FROST/MuSig2, zero-knowledge proofs, key ceremonies/HSMs), implementation attacks and defenses (nonce reuse, side-channel/fault, test vectors, post-quantum), and secure engineering practice.
- **Roundtable.** A room where the whole team discusses a subject you set: the Lead opens, each agent you pick weighs in, and the Lead sums up with next steps. Run a few fixed rounds, or turn on **Continuous** — the Lead moderates aspect by aspect and keeps the discussion going until every angle of the subject is covered (or you press Stop). Save the summary to the knowledge library. Pure discussion, no tools.
- **Roundtable resumes.** If a discussion is stopped or the app is closed partway, the transcript is saved; reopen the Roundtable and press Resume to pick up exactly where it left off. The transcript scrolls on its own, too.
- **The team learns from roundtables.** When a discussion finishes, the summary is saved to the knowledge library and the Lead distils a few team lessons — both auto-pulled into agents' context on future tasks, so a roundtable actually teaches the team.
- **Work mode in the roundtable.** Turn on "Work mode" and the agents don't just discuss — they use their tools to actually build their suggestions as they go, reporting back into the discussion. A "Live work" panel beside the transcript shows the code being written, commands, builds, tests and screenshots in real time.
- **Applies what it learns, automatically.** At the start of every task, each agent is auto-fed the most relevant documents from the knowledge library (no need to remember to search), and is pushed to use its tools to actually do the work — build, run, test — not just plan or acknowledge.
- **Reliable tool mode (default on).** The engine runs without its built-in tool parser, so it can never error on the model's tool-call JSON. The app reads the model's tool calls itself and parses them leniently (even fixing small mistakes like a trailing comma). Turn it off in Settings to use the engine's native tool parsing instead.
- **Guardian (intrusion detection).** Read-only checks of listening ports, connections, processes, services, scheduled tasks, users, startup items, Defender, firewall, devices on your network and Windows security events. Compares against a known-good baseline, audits Shiba10G itself (engines local-only, model files untampered, suspicious agent commands), logs incidents and alerts your phone for high/critical findings. A nightly sweep is ready in Missions → Scheduled (off until you turn it on). Some Windows security events need the app to run as administrator.
- **Alerts** to your iPhone (ntfy app) and Windows notifications when a mission finishes, fails or needs you.
- **Voice.** Microphone buttons (speech-to-text runs locally with whisper.cpp) and optional spoken answers.
- **Missions tab.** History with per-agent steps, tokens and timeline; scheduled missions; start with Windows.
- **Training data.** Tasks rated *Good* are saved in chat fine-tuning format toward a future Shiba10G model.
- **Auto-update** from GitHub Releases once the update keys are set (SIGNING.md).

## Getting the installer

GitHub Actions builds it on every push to `main`:
**Actions → latest "Build Windows installer" run → Artifacts → Shiba10G-Windows-Installer**.

Tag a version (`v0.1.0`) to also publish it as a Release.

> Until signing is set up, Windows Smart App Control blocks the installer. Follow **SIGNING.md**; once the secrets are added, every build is signed automatically.

## First run

The first time Shiba10G opens, a setup screen does everything in one click: it downloads the models (Essentials ~5 GB, **Recommended ~9 GB**, or Everything ~14 GB), creates `Documents\Shiba10G Workspace`, sets up the engines and starts them. After that, the engines start automatically every time the app opens. To run it again: **Models → Run one-click setup**.

(The models aren't inside the installer: Windows installers and GitHub files are limited to about 2 GB, and the models are 5–14 GB.)

## Where things live

`%APPDATA%\com.mday440.shiba10g\` holds `models\`, `server.log` (engine output) and `tool-log.txt` (every tool call).

## Project layout

- `ui/agents.js`: the agents' instructions and tool sets
- `ui/app.js`: the interface, Team screen and agent loop
- `src-tauri/src/server.rs`: starts/stops llama-server, sends chat requests
- `src-tauri/src/models.rs`: model downloads and listing
- `src-tauri/src/tools.rs`: the agent's tools
- `.github/workflows/build.yml`: Windows installer build
