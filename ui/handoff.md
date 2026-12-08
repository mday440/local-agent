# Shiba10G developer handoff

This is the handoff for Shiba10G's own source code, written so the agent team (led by the Lead) can maintain and upgrade the app themselves. Read it fully before changing anything.

## 1. What Shiba10G is

- A Windows desktop app: a team of AI agents that run on the user's own PC using a local LLM on an Intel Arc B570 (10 GB) GPU.
- Owner: Michael (GitHub `mday440`). Repo: https://github.com/mday440/local-agent (branch `main`).
- Stack: Tauri v2 (Rust backend) + a plain HTML/CSS/JavaScript UI (no framework, no bundler).
- Engines: bundled llama.cpp `llama-server` (Vulkan) and whisper.cpp `whisper-server`, run as child processes on 127.0.0.1.
- Installer: Windows NSIS (per-user), built by GitHub Actions. The app downloads the models itself on first launch. They're too big for the installer.
- The user keeps Windows Smart App Control ON. Unsigned builds get blocked until signing is set up (see SIGNING.md). Never suggest turning Smart App Control off.

## 2. Where things live (repo layout)

| Path | What it is |
|---|---|
| `ui/index.html` | All screens: Kennel, Chat, Missions, Agents, Knowledge, Tools, Models, Settings, Logs. Dialogs (approval, night shift, setup) are at the bottom. Scripts load in a fixed order at the end. |
| `ui/style.css` | All styling (dark theme, orange accent). |
| `ui/agents.js` | **The agent team**: `AGENT_DEFS` (name, blurb, color, prompt, tools, maxSteps, temperature) and `AGENT_ORDER`. `ENV_NOTE` holds rules every agent gets. |
| `ui/app.js` | The core. Settings, engines, `TOOL_SCHEMAS` (every tool the model can call), risk rules (`RISKY`, `isRisky`, `UNTRUSTED`), the **agent loop `runAgent()`**, self-checks, approvals, memory (lessons, `recall`), Kennel rendering, chat. |
| `ui/avatars.js` | Shiba SVG art and each agent's gear (`SHIBA_GEAR`). |
| `ui/setup.js` | First-launch setup (model packs), Team/Solo mode (`MODE_LADDER`). |
| `ui/knowledge.js` | Knowledge library tools (`search_knowledge`, `list_knowledge`, `add_knowledge`) and the Knowledge tab. Also loads this handoff into the library. |
| `ui/nightshift.js` | Night shift: endless study + practice rounds until the user stops it. |
| `ui/missions.js` | Mission history, schedules, training data. |
| `ui/extras.js` | Alerts (phone/desktop), voice, auto-update, Blender settings. |
| `ui/mcp.js` | MCP tool servers (presets, start/stop). |
| `ui/boot.js` | Startup order. |
| `src-tauri/src/lib.rs` | Tauri setup, the command list (`invoke_handler`), per-agent data files. |
| `src-tauri/src/tools.rs` | Tool implementations: files, shell (PowerShell), web search/fetch, headless Edge browsing, git, Blender, http_request, download_file. Entry point: `run_tool`. |
| `src-tauri/src/appcontrol.rs` | The `app` tool (Windows UI Automation) Akita uses to drive apps. Windows-only. |
| `src-tauri/src/server.rs` | Starts and stops llama-server and whisper-server. Chat, streaming and embeddings. |
| `src-tauri/src/guardian.rs` | Guardian's fixed PowerShell scans, baselines and AI-setup audit. |
| `src-tauri/src/checkpoints.rs` | Undo points for the workspace. |
| `src-tauri/src/knowledge.rs` | Knowledge library storage (AppData). |
| `src-tauri/src/mcp.rs` | MCP stdio client. |
| `src-tauri/src/models.rs` | Model downloads. |
| `src-tauri/src/extras.rs` | Notifications, voice, missions, autostart, updater, keep-awake, misc. |
| `src-tauri/tauri.conf.json` | App name, id, **version**, bundled resources, installer settings. |
| `src-tauri/Cargo.toml` | Rust dependencies and **version**. |
| `package.json` | Tauri CLI and **version**. |
| `.github/workflows/build.yml` | CI: downloads llama.cpp, builds whisper-server, optional signing, builds the installer, uploads it. Tags `v*` also publish a release. |
| `README.md`, `SIGNING.md` | User-facing docs. |
| `app-icon-source.py` | Regenerates the app icon and avatar art. |

User data (not in the repo) lives in the app's AppData folder: `agents/<id>/` (lessons.md, runs.jsonl, notes.md), `agents/team/` (team memory), `knowledge/<topic>/`, `checkpoints/`, `guardian/`, `models/`, `tool-log.txt`.

## 3. How the pieces connect

- The UI calls Rust with `window.__TAURI__.core.invoke("command_name", { args })`. Each command is a `#[tauri::command]` function and must be listed in `invoke_handler` in `lib.rs`.
- **Engine ports:** main 8089, second 8091, embed (memory) 8090, voice 8092.
- **Agent loop** (`runAgent` in app.js):
  1. Builds the system prompt: the agent's prompt, ENV_NOTE, its lessons, team memory, the project map and knowledge topics.
  2. Calls the model, then runs its tool calls. Risky ones need approval, depending on the approval setting and the web guard.
  3. Feeds the results back, and loops until the agent answers without tools or hits `maxSteps`.
  4. Self-checks along the way:
     - a failure nudge;
     - research after 2 failures;
     - a block on the third identical call;
     - stuck detection with one research round;
     - Code and Build must verify before they finish.
  5. Afterwards, a reflection step saves lessons.
- **Delegation:** the Lead's `delegate` tool runs another agent. Several delegate calls in one reply run in parallel, up to `settings.agentsAtOnce` (default 2) and the engine's slots. The rest queue.
- **Adding a tool:**
  1. Implement it in `tools.rs` `exec` (or its own module, dispatched from `run_tool`).
  2. Add its schema to `TOOL_SCHEMAS` in app.js.
  3. If it changes things, add it to `RISKY`. If it returns outside content, add it to `UNTRUSTED`.
  4. Add a `shortArgs` format.
  5. Add it to the right agents' `tools` arrays in agents.js.
- **Adding an agent:**
  1. Add an entry to `AGENT_DEFS` and `AGENT_ORDER`.
  2. Add it to the `delegate` enum in app.js and to the Lead's team list and flow in agents.js.
  3. Add its gear in avatars.js.

## 4. Rules for changing Shiba10G

1. **Work on a copy of the source.** Clone or update it in the workspace folder `Shiba10G-source`. Never edit the installed app's files.
2. **Keep the safety features**, unless the user explicitly asks to change one:
   - approval prompts for risky actions;
   - untrusted-content wrapping and the web guard;
   - undo points;
   - Guardian being detection-only;
   - night shift skipping actions that need approval.
   The user has said the app should have no restrictions on what he asks it to do. These features are there so he stays in control, not to limit him.
3. Never commit secrets (API keys, tokens, passwords, signing certificates).
4. Keep changes small and focused. One feature or fix per version. Don't rewrite files wholesale.
5. Keep tool names and saved-data formats stable, because users' lessons and settings depend on them. If a format must change, migrate the old data.
6. Windows only. Shell commands are PowerShell.
7. Bump the version in **all three** places: `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`. Use semantic versioning: patch for fixes, minor for features.
8. Update `README.md` for anything the user will notice.

## 5. The upgrade workflow (Lead runs this)

The Lead plans and checks. **Build** handles the source copy, git, version bumps and watching CI, because it has `git`, `run_shell` and `http_request`. **Code** makes the changes.

1. **Get the source** (Build).
   - If `Shiba10G-source` doesn't exist, run: `git clone https://github.com/mday440/local-agent.git Shiba10G-source`.
   - If it does, run `git -C Shiba10G-source pull`.
2. **Understand it.** Read this handoff (`search_knowledge`, topic `shiba10g`) and the files involved. Use `project_map` and `search_files`.
3. **Plan.** Write the plan in a few lines: which files, what changes, how to verify.
4. **Delegate.** Code makes the change. Security reviews anything that touches tools, approvals, the shell, the network or file access. Docs updates the README.
5. **Verify locally** (Build), as far as the PC allows:
   - `node --check ui\<file>.js` for each changed JS file, if Node is installed.
   - `cargo check` in `src-tauri`, if Rust is installed.
   - Otherwise CI is the compiler: read the code changes very carefully.
6. **Bump the version** (Build, rule 7). Commit with a clear message, e.g. `git -C Shiba10G-source commit -am "v0.12.1: ..."`.
7. **Push** (Build) with `git -C Shiba10G-source push`. This needs the user's OK, and the PC must be signed in to GitHub. Git for Windows asks the first time.
8. **Watch the build** (Build). The Lead can also check it with `fetch_url`. The Windows build takes about 10–15 minutes.
   - Poll `http_request` GET `https://api.github.com/repos/mday440/local-agent/actions/runs?per_page=1` until `status` is `completed`.
   - If it failed, GET `https://api.github.com/repos/mday440/local-agent/actions/runs/<run id>/jobs` to see which step failed. Fix it, then push again.
9. **Report to the user**, always with the direct installer link:
   - GET `.../actions/runs/<run id>/artifacts` → `https://github.com/mday440/local-agent/actions/runs/<run id>/artifacts/<artifact id>`.
   - Also give the build page `https://github.com/mday440/local-agent/actions/runs/<run id>`.
   - The user downloads it (signed in to GitHub), unzips it and runs the setup .exe. Auto-update only works once signing is set up.
10. **Learn.** Save a team lesson about anything that went wrong, and update this handoff (`add_knowledge`, topic `shiba10g`) if the architecture changed.

## 6. Known limits and gotchas

- The GPU has 10 GB. Team mode runs 2 agents at once (2 slots of the main model). Bigger models or more slots run out of GPU memory.
- Each tool's description costs prompt tokens. Only give agents the tools their job needs.
- `appcontrol.rs` and other `#[cfg(windows)]` code only compile on Windows, so CI is where they're checked.
- The installer is around 25 MB. Models are downloaded at first launch.
- CI downloads the newest llama.cpp release that has a `win-vulkan-x64` zip, searching the last 30 releases.
- The GitHub artifact download needs the user to be signed in to GitHub. Artifacts expire after 90 days.

## 7. Build toolchain (everything used to create this app)

To build Shiba10G from source you need, and the team should assume the user may need to install:
- **Rust** (stable, MSVC toolchain) + Cargo — the backend. Install via rustup (`winget install Rustlang.Rustup`), target `x86_64-pc-windows-msvc`.
- **Node.js** + npm — the Tauri CLI (`@tauri-apps/cli`). `winget install OpenJS.NodeJS.LTS`.
- **Tauri v2 CLI** — `npx tauri build`. Pulled in by `npm install`.
- **Visual Studio C++ Build Tools** (MSVC, Windows SDK) — required to compile the Rust backend and the Tauri shell on Windows.
- **WebView2 runtime** — the app's UI host (preinstalled on Windows 11).
- **Bundled at runtime, not build:** llama.cpp `llama-server` (Vulkan) and whisper.cpp `whisper-server`, fetched by CI into `src-tauri/resources/`.
- **CI** builds the real Windows installer (GitHub Actions, `.github/workflows/build.yml`); local Windows is only needed if building by hand.

Tools the AGENTS use while running a project (install on demand, per project):
- **.NET SDK** (`winget install --id Microsoft.DotNet.SDK.10 -e`) for C# apps — gives `dotnet build` (there is no bare `msbuild` without Visual Studio Build Tools).
- **Python** for Python backends/scripts.
- **Blender** for the Studio agent's 3D work (found automatically if installed).
- **Git** for version control actions.
- Agents can run the `dev_env` tool to see which of these are installed before building, and the shared instructions tell them to INSTALL a missing tool (pip install, npm install -g, winget install) and retry instead of giving up.

## 8. Troubleshooting & how known issues were fixed (read when the team gets stuck)

- **"Engine error 500 … Failed to parse tool call arguments as JSON", often instantly (0s) at the start of a mission.** CONFIRMED root cause: a single malformed tool_call saved in an agent history (from an earlier failed run) is sent back on the next request, and the engine rejects the whole request at template-apply time, before any generation. FIXED: sanitizeMessages cleans every request before it is sent (validArgs repairs or empties any tool_call whose arguments are not valid JSON; in client-tool mode stored tool_calls and tool-role messages are folded into plain text). Start fresh also clears history as a manual workaround. Separately, with --jinja the engine parses the model OUTPUT tool calls and can 500 on malformed JSON there too. FIXED for good by **client-side tool calling** (default on, Settings → "Reliable tool mode"): the engine starts WITHOUT `--jinja`, so it never parses tool calls and can't 500. The app describes the tools in the system prompt (`clientToolDoc`), the model emits `<tool_call>{"name":...,"arguments":{...}}</tool_call>` blocks (its native format), and the app parses them itself with a lenient parser (`parseClientToolCalls` → `lenientJson`, which fixes trailing commas). Tool results are fed back as plain user messages ("Result of <tool>: ...") so the non-jinja template handles them. The old `--jinja` path still exists (toggle off) with a temperature-retry + text-fallback (`salvageToolCall`). server.rs: `--jinja` is now conditional on `EngineOpts.jinja`; the engine must restart when the toggle changes.
- **C# build fails with `msbuild` "not recognized" / exit code 1.** The .NET SDK provides `dotnet build`, not a bare `msbuild`. Use `dotnet build <proj>.csproj -c Release`. Only Visual Studio Build Tools provide `msbuild`. Tell the user to install the .NET SDK and restart the app so the new PATH is picked up.
- **"Blocked: … outside the workspace and the allowed folders" / can't use the USB drive (D:\).** With "Restrict to workspace" on, agents can only touch the workspace plus folders added under Settings → Other folders. Set the workspace to the drive, or add the drive there. Drive roots are handled correctly (a bare `D:` is normalized to `D:\`); the Blocked message lists the currently-allowed folders.
- **A command failed but the feed only showed "exit code: 1".** Failed-command errors now show the real stderr/error line in the activity feed (`errorLine` in app.js). Read it to find the cause before retrying.
- **Lead wrote a plan but didn't assign work, or used only one agent.** Self-checks nudge it to call the `delegate` tool and to involve the whole relevant team. If it persists, it is usually the model's tool-calling; prefer standard Qwen3-8B.
- **Filesystem MCP preset failed with "Cannot access directory C:\\Users\\YOU\\Documents".** The preset had a placeholder path. FIXED: the "Extra folders (filesystem)" preset now fills in your real workspace and added folders (quoted) when you click "Use this". The built-in "Other folders" setting also covers this without MCP.
- **A run was stopped or errored.** Each agent card has a "Try again" button that reruns its last task. The engine self-heals (restarts) if it stops answering.
- **Lead investigates the target, finds it empty, and quits without delegating (for example: D: only has System Volume Information, nothing to do).** A build/create mission means an empty target is where to BUILD, not a reason to stop. FIXED: a self-check fires when the Lead finishes a build-type mission having delegated to nobody, and makes it assign the team.
- **Nothing changes no matter what you ship / "the model didn't really change" / the same error survives updates.** Root cause: a previous `llama-server` was orphaned and kept LISTENING on the engine port, and the app's auto-start skipped launching its own engine when something already answered — so every new build talked to the stale engine (old flags, old model). FIXED: `start_server` now kills whatever holds the port first (`free_port`, Windows netstat+taskkill), and `autoStartEngines` always (re)starts via `startEngine` instead of reusing a live port. Also, `autoStartEngines` previously omitted the `jinja` flag, so boot always started WITH `--jinja` regardless of Reliable tool mode — now it routes through `startEngine`, which passes the flag. If you ever suspect a stale engine, fully quit the app (check Task Manager for stray `llama-server.exe`) and relaunch.
- **An agent said it built the program, but the program doesn't actually work (e.g. a wallet script that errors on first run).** The loop used to clear its "unverified" flag whenever anything was run, even a run that failed — so an agent could run a broken script and still report "done". FIXED (v0.18.0): the loop now tracks whether the *last* run succeeded (`lastRunOk`). Code/Build/QA agents cannot report finished while their last run is failing — a self-check sends them back to fix the real cause (missing module → `pip install`, wrong path, syntax) and run it again, up to 3 rounds. If it still fails, the task returns as "finished with errors", which trips the Lead's handoff check so the Lead researches and retries rather than passing broken work off as done.
- **The team needs to run the app live so the user can watch it (GUI, game, server, website).** Use the `launch_app` tool, not `run_shell`. `run_shell` waits for the process to exit, so it blocks on a GUI/server and the agent hangs. `launch_app` (tools.rs) spawns the process detached with its own window, captures stdout/stderr to `<workspace>/.shiba-run/<name>.log`, and returns immediately with a pid. `app_status` reports running/exited + tails the log (agents call it right after launching to confirm startup); `stop_app` kills it (taskkill /T /F on Windows). The **Live** tab in the UI polls `live_apps` every ~2.5s and shows each launched app's state and latest output with a Stop button, so the user can monitor everything the team is running. Backend commands: `tools::live_apps`, `tools::live_app_stop`.
- **An agent (often the wrong one) gets stuck "thinking" — repeating the same sentence over and over and never acting.** Small models fall into reasoning loops, especially in long `<think>` blocks; the whole token budget burns with no tool call. FIXED (v0.19.0): a thinking-loop breaker. Backend `cancel_stream(req_id)` (server.rs) lets the UI abort an in-flight `chat_stream` mid-token; the stream returns the partial answer with finish_reason "cancelled". The UI (`chatOnce`) watches the streaming thinking and, via `isLoopingText`, trips cancel when the same ≥15-char sentence repeats 4+ times in the recent tail. `runAgent` then drops the useless turn and injects a nudge to STOP reasoning and check the fact with a tool (inspect the package, `pip show`, read the file, web_search the error) — up to 3 breaks per task. Also catches it non-streaming by running `isLoopingText` on the finished turn.
- **The Lead assigned work to the wrong specialist (e.g. Guardian debugging a Python import).** The "involve the whole team" push was handing jobs to agents outside their lane. FIXED (v0.19.0): the Lead prompt now has an explicit routing map — coding/bug-fixing/debugging ALWAYS go to Code (compile/packaging to Build), never to security/guardian/qa/docs/studio/akita; Security only reviews, QA/Akita only test and report, Guardian only monitors for intrusion, Docs only writes docs, Studio only graphics. When a specialist hits a problem outside its lane, the fix is routed to Code. The fanout self-check (app.js) carries the same routing so it no longer forces misassigned work just to involve an agent.
- **Crypto security + reverse-engineering knowledge (v0.20.0).** Two new built-in library topics seed on version change (ui/seed, registered in SEED_PACKS): "crypto-security" (how crypto attacks work — drainers, approval/signature abuse, key-theft malware, contract exploits, supply-chain — with the concrete defense for each) and "reverse-engineering" (static/dynamic analysis of binaries, EVM bytecode, dependencies and firmware, for auditing the user's OWN software and vetting untrusted code before trusting it, sandboxed, defense-only). The Security agent prompt now makes it the crypto-security specialist (prevent attacks) and uses reverse-engineering to vet untrusted code and hand fixes to Code; the Code agent prompt uses crypto-wallet + crypto-security to build safe wallets and reverse-engineering to debug its own builds and inspect dependencies. Scope is explicit in both the packs and the prompts: the user's own systems and defensive vetting only — never attacking others or extracting anyone's keys.
- **Kuro GUI + new logo (v0.21.0).** The playful "Kennel" look was replaced with the Kuro operations-cockpit direction. Logo: the cartoon shiba-in-a-scarf was replaced by mark E — a Shiba head knocked out of a solid amber tile (ui/index.html inline `.logo`, ui/favicon.svg, and the full Tauri icon set in src-tauri/icons regenerated from src-tauri/icon-source.svg via rsvg-convert + ImageMagick). Per-agent cartoon avatars were replaced by restrained monogram tiles (agent color + 2-letter code) — done entirely inside `shibaSvg()` in ui/avatars.js (AGENT_GLYPH map), so every call site updated at once; keep that signature `(agentId, sleeping, size)`. De-cartoned wording: nav "Kennel"→"Team", header "The Kennel"→"Team", "Napping"→"Idle", "working/napping"→"active/idle". CSS: a "KURO refinements" override block at the END of ui/style.css tightens radii, adds monospace telemetry type (`--mono`), flattens panels, swaps the active-den glow+bob for a calm amber left-spine, and restyles the pup boxes to show the monogram tiles. To add another theme later, prefer a scoped override block over editing the base rules. If you change the logo again, update BOTH ui/index.html's inline `.logo` and ui/favicon.svg and regenerate src-tauri/icons from icon-source.svg.
- **"Engine error 400: request (N tokens) exceeds the available context size" (v0.22.0).** llama-server gives each parallel slot n_ctx tokens (default 16384). The old fitContext() kept the last 8 messages untrimmed, so a tail of big tool results (each capped at MAX_OUT=20000 chars ≈ 5k tokens) could push a request well past the window and the engine rejected it with a 400. FIXED: fitContext() now guarantees a fit — it trims large bodies everywhere except the current last message, then drops the oldest turns, then hard-caps the final message and the system prompt as a last resort; estTokens() is more conservative (≈3.1 chars/token + per-message overhead). Also added self-heal: chatLive() catches the context-size error (ctxError) and retries with a progressively tighter budget (0.65/0.5/0.35 × cfg.ctx) instead of dying. Note: raising the engine's context isn't free on a 10GB card (KV cache grows), so the fix is to fit the window, not enlarge it. If you see this again, check that each engine's "Context size" (Models tab) matches what the engine actually started with (Logs → Engine output).
- **Wallet-recovery knowledge for Akita + editable knowledge (v0.23.0).** New library topic "wallet-recovery" (5 docs in ui/seed) for recovering the USER'S OWN lost wallet: triage (seed length, BIP-39 wordlist, BIP-32/44/49/84 paths, missing-word vs scrambled vs passphrase vs encrypted file), local file/clue discovery (read-only), password/passphrase pattern modeling (bounded candidate lists/masks from the owner's own memory — not blind brute force), offline tool orchestration (BTCRecover / custom Python, air-gapped), and read-only address/balance verification (mempool.space). Scope is explicit everywhere: the user's own wallets only, from their own remembered fragments; never access anyone else's wallet, never mass/blind brute-force, never put a seed/key online. Akita is now the recovery specialist (its prompt + the Lead routing map); it hands substantial script-writing to Code. Added fetch_url to Akita's tools.
- **Seeding is now NON-DESTRUCTIVE (so built-in knowledge is user-editable).** seedKnowledgePacks() used to delete every doc in each seeded topic and re-add, which wiped any user edit on a version bump. It now adds a built-in doc only if the topic has no doc with that title (matched on the `# Title` header line), and NEVER deletes. Users edit built-in knowledge via the Knowledge tab (open the topic folder, edit the .md), rename, or add their own docs, and updates leave all of that alone. Trade-off: to push a NEW version of a built-in doc's content, change its title in SEED_PACKS (same title = treated as already present and skipped). The first-install-only team lessons stay gated on firstTime.
- **Token-spiral loops that the sentence-based breaker missed (v0.24.0).** An agent degenerated into a delimiter-less repeating string ("7vqj6g8w6qD7vqj6g8w6qD…"). The v0.19.0 loop-breaker only matched repeated SENTENCES (split on .!?\n, ≥15 chars), so a continuous token cycle with no punctuation slipped through. FIXED: isRepeatingChars() detects a short repeating cycle (period ≤60, ≥92% match across a ≥200-char tail); isLoopingText() now also calls it, and the mid-stream detector (chatOnce.checkLoop) probes the VISIBLE OUTPUT stream (`text`) as well as the thinking — the earlier version only watched thinking, but this spiral was in the output. On a loop break, runAgent now also sets loopHardening, which adds repeat_penalty 1.3 / repeat_last_n 256 to subsequent requests so the model can't immediately re-enter the spiral. Verified it flags the exact garbage and not prose/code/base64/hex keys.
- **Roundtable ignored Team memory and the user's constraints (v0.25.0).** rtSpeak() built each turn's system prompt from the agent's base prompt only — it never injected Team memory (shared rules) and didn't treat the subject's constraints as binding, so agents drifted back to things the user had ruled out (e.g. kept discussing how to get an API key after the user said no APIs). FIXED: runRoundtable() now loads team lessons into module var rtLessons, and rtSpeak() injects them as "HARD RULES … binding; never propose or walk through steps for anything they forbid," plus an explicit instruction to honor every constraint in the subject exactly and not reopen a decision the user made. Work-mode turns (rtWorkTurn → runAgent) already loaded team lessons. So a rule set in the Agents → Team memory box now governs roundtable discussions too.
- **Agents duplicating each other's work (v0.26.0).** When the Lead delegated several agents in one step, each sub-agent ran with only its own task ([{role:"user",content:args.task}]) and no awareness of the others, so overlapping assignments made Build/Research/Akita repeat each other. FIXED: the parallel-delegate block now builds a `batch` summary and prepends each agent's task with "you're working in parallel, stay in your lane, don't duplicate — teammates are doing: <peer tasks>". The Lead prompt also now requires distinct non-overlapping slices, says agents delegated together run simultaneously and can't see each other (so only batch independent tasks), and says dependent tasks (QA/Akita testing what Code built, Build packaging Code's output, Docs writing up a finished feature) must be delegated in a LATER step with the earlier agents' findings included.
- **Agents ignoring user-specified values (e.g. wallet addresses) (v0.27.0).** Two causes: the Lead delegates a self-contained task and can drop the exact values the user gave (specialists can't see the chat), and the 8B model substitutes its own/example values. FIXED with prompt guardrails: ENV_NOTE now tells every agent to use the EXACT identifiers given (addresses, keys, paths, filenames, URLs, numbers) verbatim, never invent/guess/substitute/placeholder, never reuse a value from the knowledge library or a past task, and to STOP and ask if a needed value is missing (with a crypto note: wrong address = lost funds). The Lead prompt now requires passing the user's exact details verbatim into each agent's task. (This is prompt-level; the 8B may still slip, so Team memory remains the most reliable place for standing values.)
- **Agents echoing each other's output verbatim (v0.28.0).** Separate from the overlapping-task fix (v0.26): agents were reproducing a prior agent's whole message word-for-word instead of contributing. Added a general near-duplicate detector — nearDuplicate(a,b) in app.js uses word-set Jaccard (≥0.72 on 20+ word texts, ignoring <think>/<tool_call> noise). Two guards use it: (1) runAgent — if an agent's reply (no tool calls) near-duplicates its own task/instructions, it's nudged once to do original work (echoNudged); (2) roundtable turn loop — if a discussion turn near-duplicates a recent teammate's turn, it retries once asking for a genuinely new point or "PASS", and if it still duplicates, posts "(<agent> had nothing new to add.)" instead of the echo. Verified it flags verbatim echoes and not distinct contributions.
- **Saved MCP "files" server failed with "Cannot access directory C:\Users\YOU\Documents" (v0.29.0).** The preset fix (earlier) only helps NEW servers; a server already saved with the literal `YOU` placeholder still failed. FIXED app-wide: app_info (lib.rs) now returns `home` (the real home dir); boot.js stashes it as window.APP_HOME; startMcp (mcp.js) runs fixPlaceholders() on the command and args before spawn, rewriting `C:\Users\YOU\...`, `/Users/YOU/...`, `%USERPROFILE%` and `$HOME` to the real home folder. The stored config is left as-is (not mutated); the substitution happens at spawn, so the existing broken server now starts correctly. APP_HOME is set before startEnabledMcp() runs.
- **Knowledge packs + lesson curation (v0.30.0, batch 1 of recommended enhancements).** Five new library topics (ui/seed, SEED_PACKS): windows-build (toolchain install/verify + common Windows build errors), house-style (keyless/offline-first conventions, Smart App Control, Arc B570, finish-clean), debugging (check-with-a-tool anti-loop method), desktop-apps (Tauri/Electron), arc-tuning (fit model+context in 10GB VRAM). Lesson curation in addLessons(): near-duplicate dedup (similarLesson, word-Jaccard ≥0.7 on 4+ word lines) + a quality gate (lowQualityLesson) that rejects vague platitudes and content-free advice (e.g. "split large API requests into smaller chunks") for agent-saved lessons only — user feedback (tag "user feedback") and seeded packs (tag "setup") bypass the gate. Added a "Clean up" button to both the per-agent lessons box and the Team memory box that runs consolidateLessons on demand. NOTE: per-agent model routing already existed (the Model dropdown: main/second engine or a remote server) — batch 3 will build on that.
- **Mission ground-truth + plan-approve + verification (v0.31.0, batch 2).** Root-cause fix for the drift/ignore/duplicate-values family. (1) Mission brief: startRun captures the user's mission into `currentMission`; runAgent injects it into EVERY agent's system prompt each step ("## THE MISSION … ground truth"), so constraints and exact values survive context trimming and reach specialists (who can't see the chat). (2) Plan-approve (settings.planApprove, default off): the Lead drafts a short plan (proposePlan) and startRun gates on askConfirm before the team starts. (3) Verification (settings.verifyMissions, default on): after a lead mission, verifyMission runs a fresh QA pass (its own history) that checks the result against the mission using tools and reports CONFIRMED/GAPS. Both toggles are in Settings. Note: verification runs only for id==="lead" missions with tools on, and not if stopped.
- **Trace view, HTTP backoff, local-node, model routing (v0.32.0, batch 3).** (1) Trace view: a new "Trace" tab merges every agent's status[id].events in time order into one mission timeline (renderTrace), with tools-only filter and auto-refresh — for spotting hand-offs, loops and failures fast. (2) HTTP backoff: get_with_backoff() in tools.rs retries idempotent GETs (fetch_url) on 429/430/5xx with exponential backoff (~0.8/1.6/3.2s); not applied to http_request (may have side effects). (3) Local node: settings.nodeUrl + a Settings field; when set, runAgent injects "prefer the user's node/RPC over external explorers/APIs" into every agent. (4) Model routing was ALREADY present — the per-agent Model dropdown routes each agent to the main engine, a second engine, or a remote OpenAI-compatible server (settings.agents[id].engine/url/model); no new work needed.
- **Live interject in the roundtable (v0.33.0).** The user can drop a message into a running discussion without stopping/restarting. UI: a #rtSayRow (input + "Send to team") that shows while a roundtable runs. rtSay() pushes the message to the transcript (id "you", shown immediately) and onto rtInterjects. The round loop drains rtInterjects at the top of each agent's turn and folds them into that turn's focus as a PRIORITY correction ("the user just interjected … treat it as an instruction that overrides the current direction"), for both discussion (rtSpeak) and work mode (rtWorkTurn gained a focusOverride param). rtAdd was hardened to render a non-agent id ("you" → "You", no avatar) instead of crashing on AGENT_DEFS[id]. rtInterjects resets at run start; the bar hides when the run ends.
- **Expert language & security knowledge packs (v0.34.0).** Added library topics: "python" (python-1-expert language mastery + python-2-ecosystem venvs/packaging/testing/PyInstaller/libs) for Code and Build; "csharp" (csharp-1-expert language + csharp-2-dotnet toolchain/build-publish on Windows) for Build; "network-security" (network-security-1-expert, defensive & AUTHORIZED-only) and a deeper "reverse-engineering-3-expert" doc for Akita. Scope on the security/RE packs is the same defensive/own-or-authorized line held all session. Prompt pointers added: Code → search "python"; Build → "python"+"csharp"+"windows-build"; Akita → "network-security"+"reverse-engineering" (own/authorized only). Non-destructive seeding, so edits survive; first-time team lesson added for new installs, prompts cover existing users.
- **Studio expanded to full design + unhidden (v0.35.0).** HIDDEN_AGENTS is now [] (Studio shows again). Studio broadened from Blender-only to four domains with new library topics: "digital-design" (2D/vector/raster — Inkscape/GIMP/ImageMagick/SVG), "3d-modeling" and "3d-animation" (Blender/bpy, expert), "cad" (FreeCAD/AutoCAD, parametric, DWG/DXF/STEP/STL). Its prompt now routes by domain and drives 2D/CAD tools via run_shell (installing via winget), keeping the detailed Blender workflow. Build got a "design-tooling" topic and a prompt line: when Studio needs a tool/app it doesn't have, Build installs the engines and builds the tool, testing it end-to-end. Lead routing updated (studio = all design; Build makes Studio's custom tools). Studio already had blender_run; 2D/CAD run through run_shell + external programs, so no new tool infra was needed.
