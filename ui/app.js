// Local Agent — UI and agent loop.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

// ---------- settings ----------
const DEFAULT_PROMPT = `You are a capable local AI agent running on the user's own Windows PC.
You have tools to list folders, read and write files, delete files, run PowerShell commands, and fetch web pages.
Relative paths are inside the user's workspace folder.
Work step by step: use tools to check things instead of guessing, and read a tool's result before deciding the next step.
When a task is done, reply with a short summary of what you did.`;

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
    maxSteps: 15,
    temperature: 0.6,
    systemPrompt: DEFAULT_PROMPT,
    toolsOn: true,
    ctx: 8192,
    gpuLayers: 99,
    extraArgs: "",
    lastModel: "",
  },
  store.get("settings", {})
);
const saveSettings = () => store.set("settings", settings);

// ---------- tools offered to the model ----------
const TOOLS = [
  {
    type: "function",
    function: {
      name: "list_dir",
      description: "List files and folders at a path (default: workspace root).",
      parameters: { type: "object", properties: { path: { type: "string", description: "Folder path" } } },
    },
  },
  {
    type: "function",
    function: {
      name: "read_file",
      description: "Read a text file.",
      parameters: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
    },
  },
  {
    type: "function",
    function: {
      name: "write_file",
      description: "Create or overwrite a text file with the given content. Creates folders as needed.",
      parameters: {
        type: "object",
        properties: { path: { type: "string" }, content: { type: "string" } },
        required: ["path", "content"],
      },
    },
  },
  {
    type: "function",
    function: {
      name: "delete_path",
      description: "Delete a file or folder (folders are deleted with everything inside).",
      parameters: { type: "object", properties: { path: { type: "string" } }, required: ["path"] },
    },
  },
  {
    type: "function",
    function: {
      name: "run_shell",
      description: "Run a PowerShell command in the workspace folder and return its output.",
      parameters: {
        type: "object",
        properties: {
          command: { type: "string" },
          timeout_secs: { type: "integer", description: "Default 120, max 600" },
        },
        required: ["command"],
      },
    },
  },
  {
    type: "function",
    function: {
      name: "fetch_url",
      description: "Download a web page or file over HTTP(S) and return its text.",
      parameters: { type: "object", properties: { url: { type: "string" } }, required: ["url"] },
    },
  },
];
const RISKY = new Set(["write_file", "delete_path", "run_shell"]);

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
    const dot = $("engineDot");
    dot.className = "dot " + (s.ready ? "ready" : s.running ? "loading" : s.exit_code != null ? "error" : "");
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
  settings.ctx = parseInt($("ctxSize").value) || 8192;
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
      if (!(await askConfirm("Delete model", m.name + "\n\nThe file will be removed from disk."))) return;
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
  $("maxSteps").value = settings.maxSteps;
  $("temperature").value = settings.temperature;
  $("systemPrompt").value = settings.systemPrompt;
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
$("maxSteps").addEventListener("change", (e) => { settings.maxSteps = Math.max(1, parseInt(e.target.value) || 15); saveSettings(); });
$("temperature").addEventListener("change", (e) => { settings.temperature = parseFloat(e.target.value) || 0; saveSettings(); });
$("systemPrompt").addEventListener("change", (e) => { settings.systemPrompt = e.target.value; saveSettings(); });
$("toolsOn").addEventListener("change", (e) => { settings.toolsOn = e.target.checked; saveSettings(); });
$("resetPrompt").addEventListener("click", () => {
  settings.systemPrompt = DEFAULT_PROMPT;
  $("systemPrompt").value = DEFAULT_PROMPT;
  saveSettings();
});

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

// ---------- approval modal ----------
function askConfirm(title, body) {
  return new Promise((resolve) => {
    $("approveModal").querySelector("h3").textContent = title;
    $("approveTool").textContent = "";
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
}
function askApproval(name, args) {
  const pretty =
    name === "run_shell" ? args.command :
    name === "write_file" ? `${args.path}\n\n${String(args.content ?? "").slice(0, 3000)}` :
    JSON.stringify(args, null, 2);
  const p = askConfirm("Allow this action?", pretty);
  $("approveTool").textContent = name;
  return p;
}

// ---------- chat ----------
let history = store.get("history", []); // OpenAI-format messages, without the system prompt
let busy = false;
let stopRequested = false;

function addEl(el) {
  $("emptyState")?.remove();
  $("messages").appendChild(el);
  $("messages").scrollTop = $("messages").scrollHeight;
  return el;
}
function showText(role, text) {
  const d = document.createElement("div");
  d.className = "msg " + role;
  if (role === "assistant") d.innerHTML = renderMarkdown(text);
  else d.textContent = text;
  return addEl(d);
}
function showThinking(text) {
  if (!text) return;
  const d = document.createElement("details");
  d.className = "think";
  d.innerHTML = `<summary>Thinking</summary><pre>${escapeHtml(text)}</pre>`;
  addEl(d);
}
function showTool(name, args, result, denied) {
  const d = document.createElement("details");
  d.className = "tool" + (denied ? " denied" : "");
  const argText = name === "run_shell" ? args.command : JSON.stringify(args);
  d.innerHTML =
    `<summary><b>${escapeHtml(name)}</b> ${escapeHtml(String(argText).slice(0, 120))}${denied ? " — denied" : ""}</summary>` +
    `<pre>${escapeHtml(JSON.stringify(args, null, 2))}</pre><pre>${escapeHtml(result)}</pre>`;
  addEl(d);
}
function renderHistory() {
  $("messages").innerHTML = "";
  if (!history.length) {
    $("messages").innerHTML = `<div class="empty" id="emptyState"><h2>Your model, your machine.</h2><p>Load a model on the <b>Models</b> tab, pick a workspace folder in <b>Settings</b>, then start chatting.</p></div>`;
    return;
  }
  const results = {};
  for (const m of history) if (m.role === "tool") results[m.tool_call_id] = m.content;
  for (const m of history) {
    if (m.role === "user") showText("user", m.content);
    if (m.role === "assistant") {
      if (m.content) showText("assistant", m.content);
      for (const tc of m.tool_calls || []) {
        let args = {};
        try { args = JSON.parse(tc.function.arguments || "{}"); } catch {}
        const r = results[tc.id] ?? "";
        showTool(tc.function.name, args, r, r.startsWith("DENIED"));
      }
    }
  }
}
const saveHistory = () => store.set("history", history.slice(-200));

function setBusy(v) {
  busy = v;
  $("sendBtn").disabled = v;
  $("stopBtn").disabled = !v;
}

async function send() {
  const text = $("input").value.trim();
  if (!text || busy) return;
  if (!engineReady) {
    showText("error", "The engine isn't ready. Start a model on the Models tab first.");
    return;
  }
  $("input").value = "";
  history.push({ role: "user", content: text });
  showText("user", text);
  saveHistory();
  setBusy(true);
  stopRequested = false;
  const typing = addEl(Object.assign(document.createElement("div"), { className: "typing", textContent: "Thinking…" }));

  try {
    for (let step = 0; step < settings.maxSteps; step++) {
      if (stopRequested) break;
      const body = {
        messages: [{ role: "system", content: settings.systemPrompt }, ...history],
        temperature: settings.temperature,
      };
      if (settings.toolsOn) body.tools = TOOLS;
      const resp = await invoke("chat", { body });
      const msg = resp.choices?.[0]?.message || {};
      const { thinking, clean } = splitThinking(msg.content);
      showThinking(msg.reasoning_content || thinking);

      const entry = { role: "assistant", content: clean };
      if (msg.tool_calls?.length) entry.tool_calls = msg.tool_calls;
      history.push(entry);
      saveHistory();
      if (clean) showText("assistant", clean);
      typing.remove();
      addEl(typing);

      if (!msg.tool_calls?.length) break;

      for (const tc of msg.tool_calls) {
        const name = tc.function?.name;
        let args = {};
        try { args = JSON.parse(tc.function?.arguments || "{}"); } catch {}
        const needsOk =
          settings.approval === "all" || (settings.approval === "risky" && RISKY.has(name));
        let result;
        let denied = false;
        if (stopRequested || (needsOk && !(await askApproval(name, args)))) {
          denied = true;
          result = "DENIED: the user did not allow this action.";
          invoke("tool_denied", { name, args });
        } else {
          typing.textContent = `Running ${name}…`;
          result = await invoke("run_tool", {
            name,
            args,
            workspace: settings.workspace,
            restrict: settings.restrict,
          });
          typing.textContent = "Thinking…";
        }
        history.push({ role: "tool", tool_call_id: tc.id, content: result });
        saveHistory();
        showTool(name, args, result, denied);
        typing.remove();
        addEl(typing);
      }
      if (step === settings.maxSteps - 1) showText("error", `Stopped after ${settings.maxSteps} tool steps (change this in Settings).`);
    }
  } catch (e) {
    showText("error", String(e));
  }
  typing.remove();
  setBusy(false);
}

$("sendBtn").addEventListener("click", send);
$("stopBtn").addEventListener("click", () => {
  stopRequested = true;
  $("stopBtn").disabled = true;
});
$("input").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    send();
  }
});
$("newChat").addEventListener("click", () => {
  if (busy) return;
  history = [];
  saveHistory();
  renderHistory();
});

// ---------- start ----------
(async function init() {
  loadSettingsView();
  renderPresets();
  renderHistory();
  try {
    const info = await invoke("app_info");
    $("appVersion").textContent = "v" + info.appVersion;
  } catch {}
  refreshModels();
  pollEngine();
})();
