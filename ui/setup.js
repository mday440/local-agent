// First-launch setup: one click downloads the models, configures and starts the engines,
// and creates a workspace. Engines marked autoStart start on every launch after that.

const WHISPER = { url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin", file: "ggml-base.en.bin", size: 0.15 };
const presetFiles = (name) => PRESETS.find((p) => p.name === name).files;
const SETUP_PACKS = {
  essentials: {
    title: "Essentials", size: "~5 GB",
    desc: "Qwen3 8B brain, memory search and voice input.",
    items: [
      { label: "Qwen3 8B (main brain)", files: presetFiles("Qwen3 8B"), size: 5.0 },
      { label: "Nomic Embed (memory search)", files: presetFiles("Nomic Embed v1.5"), size: 0.15 },
      { label: "Whisper base (voice input)", files: [WHISPER], size: 0.15 },
    ],
  },
  recommended: {
    title: "Recommended", size: "~9 GB",
    desc: "Essentials plus a speed boost and a vision model so agents can look at screenshots.",
    items: [],
  },
  everything: {
    title: "Everything", size: "~14 GB",
    desc: "Recommended plus Qwen2.5 Coder 7B, set up as the Code agent's own model.",
    items: [],
  },
};
SETUP_PACKS.recommended.items = [
  ...SETUP_PACKS.essentials.items,
  { label: "Qwen3 0.6B (speed boost)", files: presetFiles("Qwen3 0.6B (draft)"), size: 0.6 },
  { label: "Gemma 3 4B Vision (seeing screenshots)", files: presetFiles("Gemma 3 4B Vision"), size: 3.3 },
];
SETUP_PACKS.everything.items = [
  ...SETUP_PACKS.recommended.items,
  { label: "Qwen2.5 Coder 7B (Code agent)", files: presetFiles("Qwen2.5 Coder 7B"), size: 4.7 },
];

let setupPack = "recommended";
let setupCancel = false;

function openSetup() {
  $("setup").classList.remove("hidden");
  setupStep("choose");
  renderSetupChoose();
}
function closeSetup() {
  $("setup").classList.add("hidden");
}
function setupStep(name) {
  document.querySelectorAll("#setup [data-step]").forEach((el) => el.classList.toggle("hidden", el.dataset.step !== name));
}

async function renderSetupChoose() {
  $("setupPacks").innerHTML = Object.entries(SETUP_PACKS)
    .map(([k, p]) => `
      <label class="pack ${k === setupPack ? "picked" : ""}">
        <input type="radio" name="pack" value="${k}" ${k === setupPack ? "checked" : ""} />
        <span class="pack-title">${p.title} <span class="tag">${p.size}</span>${k === "recommended" ? ' <span class="tag">Best for your PC</span>' : ""}</span>
        <span class="pack-desc">${p.desc}</span>
      </label>`)
    .join("");
  $("setupPacks").querySelectorAll("input").forEach((r) =>
    r.addEventListener("change", () => {
      setupPack = r.value;
      renderSetupChoose();
    })
  );
  if (!settings.workspace) {
    try {
      settings.workspace = await invoke("default_workspace");
      saveSettings();
      $("workspace").value = settings.workspace;
    } catch {}
  }
  $("setupWorkspace").textContent = settings.workspace || "(none)";
  try {
    const free = await invoke("free_space");
    const need = SETUP_PACKS[setupPack].items.reduce((n, i) => n + i.size, 0);
    $("setupSpace").textContent = `${(free / 1e9).toFixed(0)} GB free on the drive · this setup needs about ${need.toFixed(1)} GB`;
    $("setupSpace").classList.toggle("warn", free / 1e9 < need + 2);
  } catch {
    $("setupSpace").textContent = "";
  }
}
$("setupChangeWs").addEventListener("click", async () => {
  const p = await invoke("pick_folder");
  if (!p) return;
  settings.workspace = p;
  $("workspace").value = p;
  saveSettings();
  $("setupWorkspace").textContent = p;
});
$("setupSkip").addEventListener("click", () => {
  settings.setupDone = true;
  saveSettings();
  closeSetup();
});

let setupProgress = null; // { file, el }
listen("download-progress", (ev) => {
  const p = ev.payload;
  if (!setupProgress || p.filename !== setupProgress.file) return;
  const pct = p.total ? Math.floor((p.downloaded / p.total) * 100) : 0;
  setupProgress.el.querySelector(".si-state").textContent = p.error ? "failed" : p.done ? "done" : p.total ? `${pct}% · ${fmtSize(p.downloaded)} of ${fmtSize(p.total)}` : fmtSize(p.downloaded);
  setupProgress.el.querySelector(".fill").style.width = (p.done ? 100 : pct) + "%";
});

$("setupGo").addEventListener("click", runSetup);
$("setupCancelBtn").addEventListener("click", () => {
  setupCancel = true;
  invoke("cancel_download");
});
$("setupDoneBtn").addEventListener("click", () => {
  closeSetup();
  document.querySelector('.nav[data-view="team"]').click();
});

async function runSetup() {
  setupCancel = false;
  setupStep("work");
  const pack = SETUP_PACKS[setupPack];
  const list = $("setupItems");
  list.innerHTML = "";
  await refreshModels();
  const have = (f) => installedModels.some((m) => m.name === f) || (f.startsWith("ggml-") && false);
  const voiceHave = await invoke("voice_model").catch(() => null);

  const rows = pack.items.map((item) => {
    const el = document.createElement("div");
    el.className = "setup-item";
    el.innerHTML = `<div class="si-row"><span>${escapeHtml(item.label)}</span><span class="si-state muted">waiting</span></div><div class="bar"><div class="fill"></div></div>`;
    list.appendChild(el);
    return { item, el };
  });

  let failed = 0;
  for (const { item, el } of rows) {
    if (setupCancel) break;
    let ok = true;
    for (const f of item.files) {
      const already = f.file === WHISPER.file ? !!voiceHave : have(f.file);
      if (already) continue;
      setupProgress = { file: f.file, el };
      el.querySelector(".si-state").textContent = "starting…";
      try {
        await invoke("download_model", { url: f.url, filename: f.file });
      } catch (e) {
        ok = false;
        el.querySelector(".si-state").textContent = setupCancel ? "cancelled" : "failed: " + String(e).slice(0, 80);
        break;
      }
    }
    if (ok) {
      el.querySelector(".si-state").textContent = "ready";
      el.querySelector(".fill").style.width = "100%";
      el.classList.add("ok");
    } else failed++;
    $("setupOverall").style.width = Math.round((rows.indexOf(rows.find((r) => r.el === el)) + 1) / rows.length * 100) + "%";
  }
  setupProgress = null;
  await refreshModels();
  if (setupCancel || failed) {
    $("setupWorkMsg").textContent = setupCancel
      ? "Cancelled. Finished downloads are kept; press Try again to continue."
      : `${failed} download(s) failed (check your internet connection). Finished ones are kept.`;
    $("setupRetry").classList.remove("hidden");
    return;
  }

  // Configure engines from what's installed.
  $("setupWorkMsg").textContent = "Setting up the engines…";
  const path = (file) => installedModels.find((m) => m.name === file)?.path || "";
  const E = settings.engines;
  E.main = Object.assign(E.main, { model: path("Qwen3-8B-Q4_K_M.gguf"), ctx: 16384, gpuLayers: 99, slots: 1, autoStart: true });
  if (setupPack !== "essentials") E.main.draft = path("Qwen3-0.6B-Q8_0.gguf");
  E.embed = Object.assign(E.embed, { model: path("nomic-embed-text-v1.5.Q8_0.gguf"), ctx: 2048, gpuLayers: 99, autoStart: true });
  if (setupPack === "recommended") {
    // Vision shares the GPU with the 8B brain, so it's set up but started only when needed.
    E.second = Object.assign(E.second, { model: path("gemma-3-4b-it-Q4_K_M.gguf"), mmproj: path("mmproj-gemma-3-4b-it-f16.gguf"), ctx: 4096, gpuLayers: 99, slots: 1, autoStart: false });
  }
  if (setupPack === "everything") {
    E.second = Object.assign(E.second, { model: path("Qwen2.5-Coder-7B-Instruct-Q4_K_M.gguf"), mmproj: "", ctx: 8192, gpuLayers: 99, slots: 1, autoStart: false });
    settings.agents.code = Object.assign(settings.agents.code || {}, { engine: "second" });
  }
  settings.lastModel = E.main.model;
  settings.setupDone = true;
  saveSettings();
  renderEngineCards();

  $("setupWorkMsg").textContent = "Starting the engines… (loading the model onto your GPU can take a minute)";
  await autoStartEngines();
  for (let i = 0; i < 120 && !engineOk("main"); i++) {
    await new Promise((r) => setTimeout(r, 1000));
    await pollEngine();
  }
  const voice = await invoke("voice_model").catch(() => null);
  if (voice) invoke("voice_start", { modelPath: voice }).catch(() => {});
  refreshVoice();

  $("setupSummary").innerHTML = `
    <li>Main brain: <b>${escapeHtml(baseName(E.main.model))}</b>${E.main.draft ? " with the speed boost" : ""} — ${engineOk("main") ? "running" : "starting (check the Models tab if it doesn't turn green)"}</li>
    <li>Memory search: ${engineOk("embed") ? "running" : "starting"}</li>
    <li>Voice input: ready (mic buttons in Chat and on the Lead's card)</li>
    ${setupPack === "recommended" ? "<li>Vision: set up on the Second engine. It shares your GPU with the main brain, so start it on the Models tab when you want agents to look at screenshots.</li>" : ""}
    ${setupPack === "everything" ? "<li>Coding model: set up on the Second engine for the Code agent. Start it on the Models tab when you need it (it shares GPU memory).</li>" : ""}
    <li>Workspace: <b>${escapeHtml(settings.workspace)}</b></li>`;
  setupStep("done");
}
$("setupRetry").addEventListener("click", () => {
  $("setupRetry").classList.add("hidden");
  $("setupWorkMsg").textContent = "";
  runSetup();
});

// Starts every engine marked autoStart whose model is installed (on each launch).
async function autoStartEngines() {
  await pollEngine();
  for (const [k, c] of Object.entries(settings.engines)) {
    if (!c.autoStart || !c.model || engineState[k]?.running) continue;
    try {
      await invoke("start_server", {
        engine: k,
        modelPath: c.model,
        ctx: c.ctx || 4096,
        gpuLayers: c.gpuLayers ?? 99,
        extraArgs: c.extraArgs || null,
        opts: { slots: c.slots || 1, draft: c.draft || null, mmproj: c.mmproj || null, embedding: k === "embed" },
      });
    } catch (e) {
      console.warn(`auto-start ${k} failed`, e);
    }
  }
  pollEngine();
}


// ---------- Team mode: several agents on the main engine at once ----------
const TEAM_KV = "--cache-type-k q8_0 --cache-type-v q8_0 -fa on";
const MODE_LADDER = [
  { label: "3 agents at once", slots: 3, ctx: 12288, extra: TEAM_KV, draft: false },
  { label: "2 agents at once", slots: 2, ctx: 12288, extra: TEAM_KV, draft: false },
  { label: "2 agents at once (smaller context)", slots: 2, ctx: 8192, extra: "", draft: false },
];
const stripTeamArgs = (s) => String(s || "").replace(/--cache-type-[kv]\s+\S+/g, "").replace(/(^|\s)-fa\s+(on|off|auto)/g, " ").replace(/\s+/g, " ").trim();

async function tryEngineConfig(cfg) {
  const E = settings.engines.main;
  Object.assign(E, { slots: cfg.slots, ctx: cfg.ctx, extraArgs: [stripTeamArgs(E.extraArgs), cfg.extra].filter(Boolean).join(" ") });
  if (!cfg.draft) {
    if (E.draft) E.savedDraft = E.draft;
    E.draft = "";
  } else if (!E.draft && E.savedDraft) E.draft = E.savedDraft;
  saveSettings();
  await invoke("stop_server", { engine: "main" });
  await startEngine("main");
  for (let i = 0; i < 150; i++) {
    await new Promise((r) => setTimeout(r, 1000));
    await pollEngine();
    if (engineOk("main")) return true;
    if (!engineState.main?.running) return false; // crashed while loading (usually out of GPU memory)
  }
  return false;
}

async function setTeamMode(team) {
  if (running.size) return alertBox("Stop the running agents first, then switch modes.");
  if (!settings.engines.main.model) return alertBox("Set up a main model first (Run one-click setup).");
  const msg = $("modeMsg");
  $("teamMode").disabled = $("soloMode").disabled = true;
  try {
    if (!team) {
      msg.textContent = "Switching to solo mode…";
      const ok = await tryEngineConfig({ slots: 1, ctx: 16384, extra: "", draft: true });
      settings.engineMode = "solo";
      msg.textContent = ok ? "Solo mode: one agent at a time, with the speed boost." : "Couldn't start the engine. Check Logs → Engine output.";
    } else {
      let done = null;
      for (const cfg of MODE_LADDER) {
        msg.textContent = `Trying ${cfg.label}… (loading the model takes up to a minute)`;
        if (await tryEngineConfig(cfg)) { done = cfg; break; }
      }
      if (done) {
        settings.engineMode = "team";
        msg.textContent = `Team mode on: ${done.label} (${Math.round(done.ctx / 1024)}k context each).`;
      } else {
        msg.textContent = "Team mode didn't fit in GPU memory. Going back to solo mode…";
        const ok = await tryEngineConfig({ slots: 1, ctx: 16384, extra: "", draft: true });
        settings.engineMode = "solo";
        msg.textContent = ok ? "Team mode didn't fit, so solo mode is back on. Logs → Engine output shows why." : "Couldn't start the engine. Check Logs → Engine output.";
      }
    }
    saveSettings();
  } finally {
    $("teamMode").disabled = $("soloMode").disabled = false;
    renderEngineCards();
  }
}
$("teamMode").addEventListener("click", () => setTeamMode(true));
$("soloMode").addEventListener("click", () => setTeamMode(false));
