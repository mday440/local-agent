// Local Agent — UI, agent team and agent loop. Agent definitions live in agents.js.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

const PRESETS = [
  {
    name: "Qwen3 8B (Q4_K_M)",
    desc: "Best all-round pick for a 10 GB card. Good at tools. ~5 GB.",
    url: "https://huggingface.co/Qwen/Qwen3-8B-GGUF/resolve/main/Qwen3-8B-Q4_K_M.gguf",
    file: "Qwen3-8B-Q4_K_M.gguf",
  },
  {
    name: "Qwen3 4B (Q4_K_M)",
    desc: "Faster and lighter, a bit less smart. ~2.5 GB.",
    url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf",
    file: "Qwen3-4B-Q4_K_M.gguf",
  },
  {
    name: "Llama 3.1 8B Instruct (Q4_K_M)",
    desc: "Meta's 8B model. Solid general chat. ~4.9 GB.",
    url: "https://huggingface.co/bartowski/Meta-Llama-3.1-8B-Instruct-GGUF/resolve/main/Meta-Llama-3.1-8B-Instruct-Q4_K_M.gguf",
    file: "Meta-Llama-3.1-8B-Instruct-Q4_K_M.gguf",
  },
];

const store = {
  get(key, fallback) {
    try {
      const v = localStorage.getItem(key);
      return v === null ? fallback : JSON.parse(v);
    } catch {
      return fallback;
    }
  },
  set(key, value) {
    try { localStorage.setItem(key, JSON.stringify(value)); } catch {}
  },
};

const settings = Object.assign(
  {
    workspace: "",
    restrict: true,
    approval: "risky",
    toolsOn: true,
    ctx: 16384,
    gpuLayers: 99,
    extraArgs: "",
    lastModel: "",
    currentAgent: "lead",
    agents: {}, // per-agent overrides: { prompt, url, apiKey, model, temperature, maxSteps, ctx }
  },
  store.get("settings", {})
);
const saveSettings = () => store.set("settings", settings);

// Effective config for an agent = defaults + user overrides.
function agentCfg(id) {
  const d = AGENT_DEFS[id];
  const o = settings.agents[id] || {};
  return {
    id,
    name: d.name,
    color: d.color,
    tools: d.tools,
    prompt: o.prompt || d.prompt,
    temperature: o.temperature ?? d.temperature,
    maxSteps: o.maxSteps || d.maxSteps,
    endpoint: o.url ? { url: o.url, apiKey: o.apiKey || "", model: o.model || "" } : null,
    ctx: o.url ? o.ctx || 32768 : settings.ctx,
  };
}

// ---------- tool schemas ----------
const TOOL_SCHEMAS = {
  list_dir: {
    description: "List files and folders at a path (default: workspace root).",
    parameters: { type: "object", properties: { path: { type: "string" } } },
  },
  read_file: {
    description: "Read a text file.",
    parameters: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
  },
  write_file: {
    description: "Create or overwrite a file with the given full content. Creates folders as needed.",
    parameters: {
      type: "object",
      properties: { path: { type: "string" }, content: { type: "string" } },
      required: ["path", "content"],
    },
  },
  edit_file: {
    description:
      "Replace exact text in an existing file. old_text must match the file exactly (read it first) and be unique unless replace_all is true.",
    parameters: {
      type: "object",
      properties: {
        path: { type: "string" },
        old_text: { type: "string" },
        new_text: { type: "string" },
        replace_all: { type: "boolean" },
      },
      required: ["path", "old_text", "new_text"],
    },
  },
  search_files: {
    description:
      "Search file contents under a folder (regex or plain text, case-insensitive). Skips node_modules, .git, target, build output. Returns file:line matches.",
    parameters: {
      type: "object",
      properties: {
        pattern: { type: "string" },
        path: { type: "string", description: "Folder to search (default: workspace)" },
        file_ext: { type: "string", description: "Only files with this extension, e.g. ts" },
      },
      required: ["pattern"],
    },
  },
  delete_path: {
    description: "Delete a file or folder (folders are deleted with everything inside).",
    parameters: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
  },
  run_shell: {
    description: "Run a PowerShell command in the workspace folder and return its output and exit code.",
    parameters: {
      type: "object",
      properties: {
        command: { type: "string" },
        timeout_secs: { type: "integer", description: "Default 120, max 600" },
      },
      required: ["command"],
    },
  },
  web_search: {
    description: "Search the web. Returns titles, URLs and snippets. Open promising results with fetch_url.",
    parameters: { type: "object", properties: { query: { type: "string" } }, required: ["query"] },
  },
  fetch_url: {
    description: "Download a web page or file over HTTP(S) and return its text.",
    parameters: { type: "object", properties: { url: { type: "string" } }, required: ["url"] },
  },
  delegate: {
    description:
      "Hand a self-contained task to a specialist agent and get its final report back. The specialist does not see this conversation, so include all requirements, paths and what 'done' means.",
    parameters: {
      type: "object",
      properties: {
        agent: { type: "string", enum: ["research", "code", "build", "security"] },
        task: { type: "string" },
      },
      required: ["agent", "task"],
    },
  },
};
const toolsFor = (cfg) =>
  cfg.tools.map((name) => ({ type: "function", function: { name, ...TOOL_SCHEMAS[name] } }));
const RISKY = new Set(["write_file", "edit_file", "delete_path", "run_shell"]);

// ---------- navigation ----------
document.querySelectorAll(".nav").forEach((btn) =>
  btn.addEventListener("click", () => {
    document.querySelectorAll(".nav").forEach((b) => b.classList.toggle("active", b === btn));
    document.querySelectorAll(".view").forEach((v) => v.classList.toggle("active", v.id === "view-" + btn.dataset.view));
    if (btn.dataset.view === "models") refreshModels();
    if (btn.dataset.view === "logs") refreshLogs();
  })
);

// ---------- helpers ----------
const fmtSize = (b) => (b >= 1e9 ? (b / 1e9).toFixed(2) + " GB" : (b / 1e6).toFixed(0) + " MB");
const baseName = (p) => (p || "").split(/[\\/]/).pop();
function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}
function renderMarkdown(text) {
  const parts = String(text).split(/```(\w*)\n?([\s\S]*?)```/g);
  let html = "";
  for (let i = 0; i < parts.length; i++) {
    if (i % 3 === 0) {
      html += escapeHtml(parts[i])
        .replace(/`([^`\n]+)`/g, "<code>$1</code>")
        .replace(/\*\*([^*\n]+)\*\*/g, "<b>$1</b>");
    } else if (i % 3 === 2) {
      html += "<pre><code>" + escapeHtml(parts[i]) + "</code></pre>";
    }
  }
  return html;
}
function splitThinking(content) {
  let thinking = "";
  const clean = String(content || "").replace(/<think>([\s\S]*?)<\/think>/g, (_, t) => {
    thinking += t;
    return "";
  });
  return { thinking: thinking.trim(), clean: clean.trim() };
}

// ---------- engine ----------
let engineReady = false;
async function pollEngine() {
  try {
    const s = await invoke("server_status");
    engineReady = s.ready;
    $("engineDot").className = "dot " + (s.ready ? "ready" : s.running ? "loading" : s.exit_code != null ? "error" : "");
    $("engineText").textContent = s.ready
      ? "Engine ready"
      : s.running
      ? "Loading model…"
      : s.exit_code != null
      ? "Engine crashed (see Logs)"
      : "Engine stopped";
    $("engineModel").textContent = s.model ? baseName(s.model) : "";
  } catch (e) {
    console.error(e);
  }
}
setInterval(pollEngine, 2000);

$("startEngine").addEventListener("click", async () => {
  const model = $("modelSelect").value;
  if (!model) return ($("engineMsg").textContent = "Download or pick a model first.");
  settings.ctx = parseInt($("ctxSize").value) || 16384;
  settings.gpuLayers = parseInt($("gpuLayers").value);
  if (Number.isNaN(settings.gpuLayers)) settings.gpuLayers = 99;
  settings.extraArgs = $("extraArgs").value.trim();
  settings.lastModel = model;
  saveSettings();
  $("engineMsg").textContent = "Starting…";
  try {
    await invoke("start_server", {
      modelPath: model,
      ctx: settings.ctx,
      gpuLayers: settings.gpuLayers,
      extraArgs: settings.extraArgs || null,
    });
    $("engineMsg").textContent = "Loading the model onto your GPU. The dot turns green when it's ready.";
  } catch (e) {
    $("engineMsg").textContent = String(e);
  }
  pollEngine();
});
$("stopEngine").addEventListener("click", async () => {
  await invoke("stop_server");
  $("engineMsg").textContent = "Stopped.";
  pollEngine();
});

// ---------- models ----------
async function refreshModels() {
  const models = await invoke("list_models");
  const sel = $("modelSelect");
  const keep = sel.value || settings.lastModel;
  sel.innerHTML = "";
  const paths = models.map((m) => m.path);
  if (settings.lastModel && !paths.includes(settings.lastModel)) paths.push(settings.lastModel);
  if (!paths.length) sel.innerHTML = '<option value="">No models yet — download one below</option>';
  for (const p of paths) {
    const o = document.createElement("option");
    o.value = p;
    o.textContent = baseName(p);
    sel.appendChild(o);
  }
  if (keep && paths.includes(keep)) sel.value = keep;

  const box = $("installed");
  box.innerHTML = models.length ? "" : '<p class="hint">Nothing downloaded yet.</p>';
  for (const m of models) {
    const row = document.createElement("div");
    row.className = "model-item";
    row.innerHTML = `<div><div>${escapeHtml(m.name)}</div><div class="model-size">${fmtSize(m.size)}</div></div>`;
    const del = document.createElement("button");
    del.className = "btn ghost small danger";
    del.textContent = "Delete";
    del.onclick = async () => {
      if (!(await askConfirm("Delete model", "", m.name + "\n\nThe file will be removed from disk."))) return;
      try { await invoke("delete_model", { path: m.path }); } catch (e) { alert(e); }
      refreshModels();
    };
    row.appendChild(del);
    box.appendChild(row);
  }
}

function renderPresets() {
  const box = $("presets");
  for (const p of PRESETS) {
    const el = document.createElement("div");
    el.className = "preset";
    el.innerHTML = `<div class="preset-name">${escapeHtml(p.name)}</div><div class="preset-desc">${escapeHtml(p.desc)}</div>`;
    const b = document.createElement("button");
    b.className = "btn small";
    b.textContent = "Download";
    b.onclick = () => startDownload(p.url, p.file);
    el.appendChild(b);
    box.appendChild(el);
  }
}

let downloading = false;
async function startDownload(url, file) {
  if (downloading) return;
  downloading = true;
  $("dlBox").classList.remove("hidden");
  $("dlName").textContent = file;
  $("dlPct").textContent = "starting…";
  $("dlFill").style.width = "0%";
  try {
    const path = await invoke("download_model", { url, filename: file });
    $("dlPct").textContent = "done";
    settings.lastModel = path;
    saveSettings();
  } catch (e) {
    $("dlPct").textContent = String(e);
  }
  downloading = false;
  refreshModels();
}
listen("download-progress", (ev) => {
  const p = ev.payload;
  if (p.error) return;
  const pct = p.total ? Math.floor((p.downloaded / p.total) * 100) : 0;
  $("dlFill").style.width = (p.done ? 100 : pct) + "%";
  $("dlPct").textContent = p.done
    ? "done"
    : p.total
    ? `${pct}% · ${fmtSize(p.downloaded)} of ${fmtSize(p.total)}`
    : fmtSize(p.downloaded);
});
$("dlCancel").addEventListener("click", () => invoke("cancel_download"));
$("customDownload").addEventListener("click", () => {
  const url = $("customUrl").value.trim();
  if (!url) return;
  let file = baseName(url.split("?")[0]);
  if (!file.toLowerCase().endsWith(".gguf")) file += ".gguf";
  startDownload(url, file);
});
$("browseModel").addEventListener("click", async () => {
  const p = await invoke("pick_gguf");
  if (!p) return;
  settings.lastModel = p;
  saveSettings();
  refreshModels();
});
$("openModels").addEventListener("click", async () => {
  const info = await invoke("app_info");
  invoke("open_folder", { path: info.modelsDir });
});

// ---------- settings view ----------
function loadSettingsView() {
  $("workspace").value = settings.workspace;
  $("restrict").checked = settings.restrict;
  $("approval").value = settings.approval;
  $("toolsOn").checked = settings.toolsOn;
  $("ctxSize").value = settings.ctx;
  $("gpuLayers").value = settings.gpuLayers;
  $("extraArgs").value = settings.extraArgs;
}
$("pickWorkspace").addEventListener("click", async () => {
  const p = await invoke("pick_folder");
  if (p) {
    settings.workspace = p;
    $("workspace").value = p;
    saveSettings();
  }
});
$("restrict").addEventListener("change", (e) => { settings.restrict = e.target.checked; saveSettings(); });
$("approval").addEventListener("change", (e) => { settings.approval = e.target.value; saveSettings(); });
$("toolsOn").addEventListener("change", (e) => { settings.toolsOn = e.target.checked; saveSettings(); });

// ---------- agents view ----------
function renderAgentsView() {
  const box = $("agentCards");
  box.innerHTML = "";
  for (const id of AGENT_ORDER) {
    const d = AGENT_DEFS[id];
    const o = settings.agents[id] || {};
    const card = document.createElement("div");
    card.className = "card";
    card.innerHTML = `
      <h3><span class="agent-dot" style="background:${d.color}"></span>${escapeHtml(d.name)} agent
        <span class="hint inline">— ${escapeHtml(d.blurb)}</span></h3>
      <p class="hint">Tools: ${d.tools.join(", ")}</p>
      <div class="row">
        <label>Model
          <select data-k="source">
            <option value="local">Built-in engine (Models tab)</option>
            <option value="remote">Other server (OpenAI-compatible)</option>
          </select>
        </label>
        <label>Temperature <input type="number" data-k="temperature" min="0" max="2" step="0.1" /></label>
        <label>Max steps <input type="number" data-k="maxSteps" min="1" max="200" /></label>
      </div>
      <div class="row remote">
        <label class="grow">Server URL <input type="text" data-k="url" placeholder="http://192.168.1.50:8080/v1" /></label>
        <label>Model name <input type="text" data-k="model" placeholder="qwen3-coder-30b" /></label>
        <label>API key <input type="password" data-k="apiKey" placeholder="optional" /></label>
        <label>Context <input type="number" data-k="ctx" min="2048" step="1024" /></label>
      </div>
      <label>Instructions (system prompt)
        <textarea rows="8" data-k="prompt"></textarea>
      </label>
      <div class="row"><button class="btn ghost small" data-act="reset">Reset to default</button></div>`;
    const q = (k) => card.querySelector(`[data-k="${k}"]`);
    const remoteRow = card.querySelector(".remote");
    q("source").value = o.url ? "remote" : "local";
    remoteRow.classList.toggle("hidden", !o.url);
    q("temperature").value = o.temperature ?? d.temperature;
    q("maxSteps").value = o.maxSteps || d.maxSteps;
    q("url").value = o.url || "";
    q("model").value = o.model || "";
    q("apiKey").value = o.apiKey || "";
    q("ctx").value = o.ctx || 32768;
    q("prompt").value = o.prompt || d.prompt;

    const save = () => {
      const remote = q("source").value === "remote";
      remoteRow.classList.toggle("hidden", !remote);
      const prompt = q("prompt").value.trim();
      settings.agents[id] = {
        prompt: prompt && prompt !== d.prompt.trim() ? prompt : "",
        temperature: parseFloat(q("temperature").value),
        maxSteps: parseInt(q("maxSteps").value) || d.maxSteps,
        url: remote ? q("url").value.trim() : "",
        model: q("model").value.trim(),
        apiKey: q("apiKey").value.trim(),
        ctx: parseInt(q("ctx").value) || 32768,
      };
      if (Number.isNaN(settings.agents[id].temperature)) settings.agents[id].temperature = d.temperature;
      saveSettings();
    };
    card.querySelectorAll("[data-k]").forEach((el) => el.addEventListener("change", save));
    card.querySelector('[data-act="reset"]').onclick = () => {
      delete settings.agents[id];
      saveSettings();
      renderAgentsView();
    };
    box.appendChild(card);
  }
}

// ---------- logs ----------
async function refreshLogs() {
  $("serverLog").textContent = (await invoke("server_log")) || "(no engine output yet)";
  const info = await invoke("app_info");
  $("aboutInfo").textContent =
    `App version: ${info.appVersion}\n` +
    `llama.cpp engine: ${info.llamaFound ? info.llamaVersion || "found" : "NOT FOUND"}\n` +
    `Data folder: ${info.dataDir}\n` +
    `Models folder: ${info.modelsDir}\n` +
    `Tool log: ${info.toolLog}`;
}
$("refreshLog").addEventListener("click", refreshLogs);
$("openData").addEventListener("click", async () => {
  const info = await invoke("app_info");
  invoke("open_folder", { path: info.dataDir });
});

// ---------- approval modal (queued, since several agents can run at once) ----------
let modalChain = Promise.resolve();
function askConfirm(title, subtitle, body) {
  const run = () =>
    new Promise((resolve) => {
      $("approveModal").querySelector("h3").textContent = title;
      $("approveTool").textContent = subtitle;
      $("approveArgs").textContent = body;
      $("approveModal").classList.remove("hidden");
      const done = (v) => {
        $("approveModal").classList.add("hidden");
        $("allowBtn").onclick = $("denyBtn").onclick = null;
        resolve(v);
      };
      $("allowBtn").onclick = () => done(true);
      $("denyBtn").onclick = () => done(false);
    });
  const p = modalChain.then(run);
  modalChain = p.catch(() => {});
  return p;
}
function askApproval(agentName, name, args) {
  const body =
    name === "run_shell" ? args.command :
    name === "write_file" ? `${args.path}\n\n${String(args.content ?? "").slice(0, 3000)}` :
    name === "edit_file" ? `${args.path}\n\n--- replace ---\n${String(args.old_text ?? "").slice(0, 1500)}\n\n--- with ---\n${String(args.new_text ?? "").slice(0, 1500)}` :
    JSON.stringify(args, null, 2);
  return askConfirm("Allow this action?", `${agentName} agent → ${name}`, body);
}

// ---------- context management ----------
// Rough token estimate; trims old tool output so long builds fit the model's context.
const estTokens = (msgs) =>
  Math.ceil(msgs.reduce((n, m) => n + (m.content?.length || 0) + JSON.stringify(m.tool_calls || "").length, 0) / 3.2);
function fitContext(msgs, ctx, reserve) {
  const budget = Math.max(2048, ctx - reserve);
  if (estTokens(msgs) <= budget) return msgs;
  const out = msgs.map((m) => ({ ...m }));
  const keepTail = 8;
  for (const limit of [1500, 400, 120]) {
    for (let i = 1; i < out.length - keepTail; i++) {
      const m = out[i];
      if ((m.role === "tool" || m.role === "assistant") && m.content && m.content.length > limit) {
        m.content = m.content.slice(0, limit) + "\n...[older output trimmed to save context]";
      }
    }
    if (estTokens(out) <= budget) return out;
  }
  return out;
}

// ---------- live status for the Team screen ----------
const STATE_LABEL = {
  idle: "Idle", thinking: "Thinking", tool: "Working", approval: "Needs approval",
  delegating: "Delegating", done: "Done", error: "Error", stopped: "Stopped",
};
const status = {};
for (const id of AGENT_ORDER) status[id] = { state: "idle", task: "", detail: "", step: 0, maxSteps: 0, startedAt: 0, events: [] };

function setStatus(id, patch) {
  Object.assign(status[id], patch);
  scheduleTeamRender();
}
function logEvent(id, kind, text) {
  const ev = status[id].events;
  ev.push({ t: Date.now(), kind, text: String(text).slice(0, 220) });
  if (ev.length > 40) ev.shift();
  scheduleTeamRender();
}
let teamRenderPending = false;
function scheduleTeamRender() {
  if (teamRenderPending) return;
  teamRenderPending = true;
  requestAnimationFrame(() => {
    teamRenderPending = false;
    renderTeam();
  });
}
const fmtElapsed = (ms) => {
  const s = Math.floor(ms / 1000);
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${s % 60}s`;
};
const fmtTime = (t) => new Date(t).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });

function buildTeamCards() {
  const grid = $("teamGrid");
  grid.innerHTML = "";
  for (const id of AGENT_ORDER) {
    const d = AGENT_DEFS[id];
    const card = document.createElement("div");
    card.className = "agent-card" + (id === "lead" ? " lead" : "");
    card.id = "team-" + id;
    card.style.setProperty("--agent", d.color);
    card.innerHTML = `
      <div class="agent-head">
        <div class="agent-avatar">${escapeHtml(d.name[0])}</div>
        <div class="agent-title">
          <div class="agent-name">${escapeHtml(d.name)}</div>
          <div class="agent-blurb">${escapeHtml(d.blurb)}</div>
        </div>
        <span class="badge" data-f="badge"></span>
      </div>
      <div class="agent-task" data-f="task"></div>
      <div class="agent-meta"><span data-f="detail"></span><span data-f="steps"></span></div>
      <div class="stepbar"><div class="stepfill" data-f="stepfill"></div></div>
      <div class="feed" data-f="feed"></div>
      <div class="agent-actions">
        <input type="text" placeholder="Give ${escapeHtml(d.name)} a task…" data-f="input" />
        <button class="btn small primary" data-f="go">Go</button>
        <button class="btn small ghost" data-f="stop">Stop</button>
        <button class="btn small ghost" data-f="open">Open chat</button>
      </div>`;
    const f = (k) => card.querySelector(`[data-f="${k}"]`);
    const go = () => {
      const text = f("input").value.trim();
      if (!text || running.has(id)) return;
      f("input").value = "";
      startRun(id, text);
    };
    f("go").onclick = go;
    f("input").addEventListener("keydown", (e) => e.key === "Enter" && go());
    f("stop").onclick = () => stopRun(id);
    f("open").onclick = () => {
      settings.currentAgent = id;
      saveSettings();
      $("agentSelect").value = id;
      renderHistory();
      document.querySelector('.nav[data-view="chat"]').click();
    };
    grid.appendChild(card);
  }
}

function renderTeam() {
  let active = 0;
  for (const id of AGENT_ORDER) {
    const card = $("team-" + id);
    if (!card) continue;
    const s = status[id];
    const f = (k) => card.querySelector(`[data-f="${k}"]`);
    const isRunning = running.has(id) || ["thinking", "tool", "approval", "delegating"].includes(s.state);
    if (isRunning) active++;
    card.classList.toggle("active", isRunning);
    f("badge").className = "badge " + s.state;
    f("badge").textContent = STATE_LABEL[s.state] || s.state;
    f("task").textContent = s.task || "No task yet.";
    f("task").classList.toggle("muted", !s.task);
    f("detail").textContent = s.detail || "";
    f("steps").textContent = s.maxSteps
      ? `step ${s.step}/${s.maxSteps}` + (s.startedAt ? ` · ${fmtElapsed((s.endedAt || Date.now()) - s.startedAt)}` : "")
      : "";
    f("stepfill").style.width = s.maxSteps ? Math.min(100, (s.step / s.maxSteps) * 100) + "%" : "0%";
    f("go").disabled = running.has(id);
    f("stop").disabled = !running.has(id);
    const feed = f("feed");
    const atBottom = feed.scrollTop + feed.clientHeight >= feed.scrollHeight - 8;
    feed.innerHTML = s.events.length
      ? s.events
          .map((e) => `<div class="ev ${e.kind}"><span class="ev-t">${fmtTime(e.t)}</span>${escapeHtml(e.text)}</div>`)
          .join("")
      : '<div class="ev muted">Activity shows up here.</div>';
    if (atBottom) feed.scrollTop = feed.scrollHeight;
  }
  $("teamSummary").textContent = active ? `${active} agent${active > 1 ? "s" : ""} working` : "All agents idle";
}
// Keep elapsed timers ticking.
setInterval(() => {
  if (AGENT_ORDER.some((id) => running.has(id))) scheduleTeamRender();
}, 1000);

// ---------- chat rendering ----------
// `view` = { root, container }: output is only drawn while that agent's chat is on screen.
const visible = (view) => settings.currentAgent === view.root && document.body.contains(view.container);
function add(view, el) {
  if (!visible(view)) return el;
  $("emptyState")?.remove();
  view.container.appendChild(el);
  placeTyping(view.root);
  $("messages").scrollTop = $("messages").scrollHeight;
  return el;
}
function showText(view, role, text, agentId) {
  const d = document.createElement("div");
  d.className = "msg " + role;
  if (role === "assistant") {
    const cfg = AGENT_DEFS[agentId];
    d.innerHTML =
      (cfg ? `<div class="who" style="color:${cfg.color}">${escapeHtml(cfg.name)}</div>` : "") + renderMarkdown(text);
  } else d.textContent = text;
  return add(view, d);
}
function showThinking(view, text) {
  if (!text) return;
  const d = document.createElement("details");
  d.className = "think";
  d.innerHTML = `<summary>Thinking</summary><pre>${escapeHtml(text)}</pre>`;
  add(view, d);
}
const shortArgs = (name, args) =>
  String(name === "run_shell" ? args.command : args.path || args.query || args.url || args.task || JSON.stringify(args));
function showTool(view, name, args, result, denied) {
  const d = document.createElement("details");
  d.className = "tool" + (denied ? " denied" : "");
  d.innerHTML =
    `<summary><b>${escapeHtml(name)}</b> ${escapeHtml(shortArgs(name, args).slice(0, 120))}${denied ? " — denied" : ""}</summary>` +
    `<pre>${escapeHtml(JSON.stringify(args, null, 2))}</pre><pre>${escapeHtml(result)}</pre>`;
  add(view, d);
}
function showDelegation(view, agentId, task) {
  const cfg = AGENT_DEFS[agentId];
  const d = document.createElement("details");
  d.className = "delegation";
  d.open = true;
  d.style.borderLeftColor = cfg.color;
  d.innerHTML = `<summary><b style="color:${cfg.color}">→ ${escapeHtml(cfg.name)} agent</b> ${escapeHtml(task.slice(0, 160))}</summary>`;
  const inner = document.createElement("div");
  inner.className = "delegation-body";
  d.appendChild(inner);
  add(view, d);
  return { root: view.root, container: inner };
}

// Typing indicator per running chat.
const typingText = {};
function setTyping(root, text) {
  typingText[root] = text;
  placeTyping(root);
}
function placeTyping(root) {
  if (settings.currentAgent !== root) return;
  let el = $("typing");
  if (!running.has(root)) return el?.remove();
  if (!el) {
    el = document.createElement("div");
    el.id = "typing";
    el.className = "typing";
  }
  el.textContent = typingText[root] || "Working…";
  $("messages").appendChild(el); // keep it last
}

// ---------- agent loop ----------
const running = new Set(); // agents currently running (top-level or delegated)
const stopFlags = {}; // per top-level run
const histories = store.get("histories", {}); // per agent, OpenAI-format messages without the system prompt
const historyOf = (id) => (histories[id] ||= []);
const saveHistories = () => {
  for (const k of Object.keys(histories)) histories[k] = histories[k].slice(-300);
  store.set("histories", histories);
};

function systemPrompt(cfg) {
  return `${cfg.prompt}\n\nYou are part of Shiba10G, a team of AI agents running on the user's own PC.\n${ENV_NOTE}\nWorkspace folder: ${settings.workspace || "(none set; ask the user to pick one in Settings)"}\nToday's date: ${new Date().toDateString()}`;
}

/**
 * Runs one agent until it answers without tool calls (or hits its step limit).
 * Mutates `history`. Returns the agent's final text.
 */
async function runAgent(agentId, history, view, depth, task) {
  const cfg = agentCfg(agentId);
  const root = view.root;
  stopFlags[agentId] = false;
  const stopped = () => stopFlags[root] || stopFlags[agentId];
  if (!cfg.endpoint && !engineReady)
    throw new Error("The engine isn't ready. Start a model on the Models tab (or give this agent its own server on the Agents tab).");
  running.add(agentId);
  setStatus(agentId, { state: "thinking", task, detail: "", step: 0, maxSteps: cfg.maxSteps, startedAt: Date.now(), endedAt: 0 });
  logEvent(agentId, "start", depth ? `Task from Lead: ${task}` : `Task: ${task}`);
  let lastText = "";
  try {
    for (let step = 1; step <= cfg.maxSteps; step++) {
      if (stopped()) {
        setStatus(agentId, { state: "stopped", detail: "Stopped by you", endedAt: Date.now() });
        logEvent(agentId, "warn", "Stopped");
        return lastText || "(stopped by user)";
      }
      setStatus(agentId, { state: "thinking", step, detail: "Thinking…" });
      setTyping(root, `${cfg.name} is thinking…`);
      const messages = fitContext([{ role: "system", content: systemPrompt(cfg) }, ...history], cfg.ctx, 2500);
      const body = { messages, temperature: cfg.temperature };
      if (settings.toolsOn) body.tools = toolsFor(cfg).filter((t) => depth === 0 || t.function.name !== "delegate");
      const resp = await invoke("chat", { body, endpoint: cfg.endpoint });
      const msg = resp.choices?.[0]?.message || {};
      const { thinking, clean } = splitThinking(msg.content);
      showThinking(view, msg.reasoning_content || thinking);

      const entry = { role: "assistant", content: clean };
      if (msg.tool_calls?.length) entry.tool_calls = msg.tool_calls;
      history.push(entry);
      saveHistories();
      if (clean) {
        lastText = clean;
        showText(view, "assistant", clean, agentId);
        logEvent(agentId, "say", clean);
      }
      if (!msg.tool_calls?.length) {
        setStatus(agentId, { state: "done", detail: "Finished", endedAt: Date.now() });
        logEvent(agentId, "done", "Finished");
        return lastText;
      }

      for (const tc of msg.tool_calls) {
        const name = tc.function?.name;
        let args = {};
        try { args = JSON.parse(tc.function?.arguments || "{}"); } catch {}
        let result;
        let denied = false;

        if (name === "delegate") {
          const target = AGENT_DEFS[args.agent] && args.agent !== "lead" ? args.agent : null;
          if (!target || !args.task) {
            result = "ERROR: delegate needs agent (research, code, build or security) and task.";
            showTool(view, name, args, result, false);
          } else if (running.has(target)) {
            result = `ERROR: the ${target} agent is busy with another task. Wait for it or choose another agent.`;
            showTool(view, name, args, result, false);
          } else {
            setStatus(agentId, { state: "delegating", detail: `Waiting on ${AGENT_DEFS[target].name}` });
            logEvent(agentId, "tool", `→ ${AGENT_DEFS[target].name}: ${args.task}`);
            const sub = showDelegation(view, target, args.task);
            try {
              const report = await runAgent(target, [{ role: "user", content: args.task }], sub, depth + 1, args.task);
              result = `${AGENT_DEFS[target].name} agent report:\n${report || "(no report)"}`;
            } catch (e) {
              result = `ERROR from ${target} agent: ${e}`;
              showText(sub, "error", String(e));
            }
            logEvent(agentId, "result", `${AGENT_DEFS[target].name} reported back`);
          }
        } else {
          const needsOk = settings.approval === "all" || (settings.approval === "risky" && RISKY.has(name));
          let ok = !stopped();
          if (ok && needsOk) {
            setStatus(agentId, { state: "approval", detail: `Wants to ${name}` });
            setTyping(root, `${cfg.name} is waiting for your approval…`);
            ok = await askApproval(cfg.name, name, args);
          }
          if (!ok) {
            denied = true;
            result = "DENIED: the user did not allow this action.";
            invoke("tool_denied", { name, args });
            logEvent(agentId, "warn", `${name} denied`);
          } else {
            setStatus(agentId, { state: "tool", detail: `${name}: ${shortArgs(name, args).slice(0, 80)}` });
            setTyping(root, `${cfg.name} is running ${name}…`);
            logEvent(agentId, "tool", `${name} ${shortArgs(name, args)}`);
            result = await invoke("run_tool", { name, args, workspace: settings.workspace, restrict: settings.restrict });
            logEvent(agentId, result.startsWith("ERROR") ? "error" : "result", result.split("\n")[0]);
          }
          showTool(view, name, args, result, denied);
        }
        history.push({ role: "tool", tool_call_id: tc.id, content: result });
        saveHistories();
      }
    }
    const note = `Stopped after ${cfg.maxSteps} steps (raise "Max steps" on the Agents tab).`;
    showText(view, "error", note);
    setStatus(agentId, { state: "stopped", detail: "Step limit reached", endedAt: Date.now() });
    logEvent(agentId, "warn", note);
    return (lastText ? lastText + "\n\n" : "") + note;
  } catch (e) {
    setStatus(agentId, { state: "error", detail: String(e).slice(0, 120), endedAt: Date.now() });
    logEvent(agentId, "error", String(e));
    throw e;
  } finally {
    running.delete(agentId);
    scheduleTeamRender();
  }
}

async function startRun(id, text) {
  if (running.has(id)) return;
  const history = historyOf(id);
  history.push({ role: "user", content: text });
  saveHistories();
  stopFlags[id] = false;
  const view = { root: id, container: $("messages") };
  showText(view, "user", text);
  updateChatButtons();
  try {
    await runAgent(id, history, view, 0, text);
  } catch (e) {
    showText(view, "error", String(e));
  }
  if (settings.currentAgent === id) $("typing")?.remove();
  updateChatButtons();
}
function stopRun(id) {
  stopFlags[id] = true; // a delegated agent stops and reports back to the Lead
  setTyping(id, "Stopping after the current step…");
  scheduleTeamRender();
}

// ---------- chat UI ----------
function renderAgentPicker() {
  const sel = $("agentSelect");
  sel.innerHTML = "";
  for (const id of AGENT_ORDER) {
    const o = document.createElement("option");
    o.value = id;
    o.textContent = `${AGENT_DEFS[id].name} — ${AGENT_DEFS[id].blurb}`;
    sel.appendChild(o);
  }
  sel.value = settings.currentAgent in AGENT_DEFS ? settings.currentAgent : "lead";
}
$("agentSelect").addEventListener("change", (e) => {
  settings.currentAgent = e.target.value;
  saveSettings();
  renderHistory();
});

function renderHistory() {
  const id = settings.currentAgent;
  const box = $("messages");
  box.innerHTML = "";
  const view = { root: id, container: box };
  const history = historyOf(id);
  if (!history.length) {
    const d = AGENT_DEFS[id];
    box.innerHTML = `<div class="empty" id="emptyState"><h2 style="color:${d.color}">${escapeHtml(d.name)} agent</h2><p>${escapeHtml(d.blurb)}</p><p>Start a model on the <b>Models</b> tab and pick a workspace folder in <b>Settings</b>. Each agent keeps its own conversation; watch them all on the <b>Team</b> tab.</p></div>`;
  } else {
    const results = {};
    for (const m of history) if (m.role === "tool") results[m.tool_call_id] = m.content;
    for (const m of history) {
      if (m.role === "user") showText(view, "user", m.content);
      if (m.role === "assistant") {
        if (m.content) showText(view, "assistant", m.content, id);
        for (const tc of m.tool_calls || []) {
          let args = {};
          try { args = JSON.parse(tc.function.arguments || "{}"); } catch {}
          const r = results[tc.id] ?? "";
          showTool(view, tc.function.name, args, r, r.startsWith("DENIED"));
        }
      }
    }
  }
  placeTyping(id);
  updateChatButtons();
}

function updateChatButtons() {
  const busy = running.has(settings.currentAgent);
  $("sendBtn").disabled = busy;
  $("stopBtn").disabled = !busy;
}

function send() {
  const text = $("input").value.trim();
  if (!text || running.has(settings.currentAgent)) return;
  $("input").value = "";
  startRun(settings.currentAgent, text);
}

$("sendBtn").addEventListener("click", send);
$("stopBtn").addEventListener("click", () => stopRun(settings.currentAgent));
$("input").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    send();
  }
});
$("newChat").addEventListener("click", () => {
  const id = settings.currentAgent;
  if (running.has(id)) return;
  histories[id] = [];
  saveHistories();
  status[id] = { state: "idle", task: "", detail: "", step: 0, maxSteps: 0, startedAt: 0, events: [] };
  renderHistory();
  scheduleTeamRender();
});

// ---------- start ----------
(async function init() {
  loadSettingsView();
  renderPresets();
  renderAgentPicker();
  renderAgentsView();
  buildTeamCards();
  renderTeam();
  renderHistory();
  try {
    const info = await invoke("app_info");
    $("appVersion").textContent = "v" + info.appVersion;
  } catch {}
  refreshModels();
  pollEngine();
})();
