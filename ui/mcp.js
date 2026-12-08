// MCP (Model Context Protocol) servers: plug ready-made tool packs into every agent.
// Servers are configured on the Tools tab and started by the Rust side (stdio).

// Build the filesystem-MCP args from the user's actual folders, each quoted (paths can contain spaces).
function filesPresetArgs() {
  const dirs = [settings.workspace, ...(settings.folders || [])].filter(Boolean);
  const quoted = (dirs.length ? dirs : ["%USERPROFILE%\\Documents"]).map((d) => `"${d}"`).join(" ");
  return `-y @modelcontextprotocol/server-filesystem ${quoted}`;
}
const MCP_PRESETS = [
  {
    name: "browser",
    title: "Browser control (Playwright)",
    desc: "Agents can open sites, click, type, fill forms and take snapshots in a real browser. Needs Node.js.",
    command: "npx",
    args: "-y @playwright/mcp@latest",
    trusted: false,
  },
  {
    name: "thinking",
    title: "Step-by-step thinking",
    desc: "A scratchpad tool that helps smaller models plan hard problems in steps. Needs Node.js.",
    command: "npx",
    args: "-y @modelcontextprotocol/server-sequential-thinking",
    trusted: true,
  },
  {
    name: "files",
    title: "Extra folders (filesystem)",
    desc: "Lets agents read and write via MCP in your workspace and the folders you added in Settings. Needs Node.js.",
    command: "npx",
    args: "-y @modelcontextprotocol/server-filesystem",
    trusted: false,
  },
];

settings.mcpServers ||= [];
const mcpLive = {}; // name -> { state: "starting"|"running"|"error"|"stopped", tools: [], error }
let mcpToolMap = {}; // agent-facing tool name -> { server, tool, trusted, def }

// Splits "a b 'c d'" into ["a","b","c d"].
function splitArgs(s) {
  const out = [];
  String(s || "").replace(/"([^"]*)"|'([^']*)'|(\S+)/g, (_, a, b, c) => out.push(a ?? b ?? c));
  return out;
}
function parseEnv(s) {
  const env = {};
  for (const line of String(s || "").split("\n")) {
    const i = line.indexOf("=");
    if (i > 0) env[line.slice(0, i).trim()] = line.slice(i + 1).trim();
  }
  return env;
}
const safeToolPart = (s) => String(s).replace(/[^a-zA-Z0-9_-]/g, "_");

function rebuildMcpToolMap() {
  mcpToolMap = {};
  for (const srv of settings.mcpServers) {
    const live = mcpLive[srv.name];
    if (!srv.enabled || live?.state !== "running") continue;
    for (const t of live.tools) {
      const name = `mcp_${safeToolPart(srv.name)}_${safeToolPart(t.name)}`.slice(0, 64);
      mcpToolMap[name] = {
        server: srv.name,
        tool: t.name,
        trusted: !!srv.trusted,
        def: {
          type: "function",
          function: {
            name,
            description: `[${srv.name}] ${t.description || t.name}`.slice(0, 1024),
            parameters: t.inputSchema && t.inputSchema.type ? t.inputSchema : { type: "object", properties: {} },
          },
        },
      };
    }
  }
}
const mcpToolDefs = () => Object.values(mcpToolMap).map((m) => m.def);
const mcpToolInfo = (name) => mcpToolMap[name] || null;

// Replaces placeholder paths (e.g. the literal C:\Users\YOU\... from an old preset) with the
// real home folder, so a server saved before the path was filled in still works.
function fixPlaceholders(s) {
  const home = (window.APP_HOME || "").replace(/[\\/]+$/, "");
  let out = String(s || "");
  if (home) {
    out = out.replace(/[A-Za-z]:\\Users\\YOU\b/gi, home).replace(/\/Users\/YOU\b/gi, home);
    out = out.replace(/%USERPROFILE%/gi, home).replace(/\$HOME\b/g, home);
  }
  return out;
}

async function startMcp(srv) {
  mcpLive[srv.name] = { state: "starting", tools: [] };
  renderToolsView();
  try {
    const tools = await invoke("mcp_start", {
      name: srv.name,
      command: fixPlaceholders(srv.command),
      args: splitArgs(fixPlaceholders(srv.args)),
      env: parseEnv(srv.env),
      cwd: settings.workspace || null,
    });
    mcpLive[srv.name] = { state: "running", tools: tools || [] };
  } catch (e) {
    mcpLive[srv.name] = { state: "error", tools: [], error: String(e) };
  }
  rebuildMcpToolMap();
  renderToolsView();
}
async function stopMcp(srv) {
  await invoke("mcp_stop", { name: srv.name });
  mcpLive[srv.name] = { state: "stopped", tools: [] };
  rebuildMcpToolMap();
  renderToolsView();
}

function renderToolsView() {
  const box = $("mcpList");
  if (!box) return;
  box.innerHTML = settings.mcpServers.length ? "" : '<p class="hint">No tool servers yet. Add one from the list below.</p>';
  for (const srv of settings.mcpServers) {
    const live = mcpLive[srv.name] || { state: "stopped", tools: [] };
    const row = document.createElement("div");
    row.className = "mcp-row";
    const dot = live.state === "running" ? "ready" : live.state === "starting" ? "loading" : live.state === "error" ? "error" : "";
    row.innerHTML = `
      <div class="mcp-head">
        <span class="dot ${dot}"></span>
        <b>${escapeHtml(srv.name)}</b>
        <span class="muted">${escapeHtml(srv.command)} ${escapeHtml(srv.args)}</span>
        <span class="spacer"></span>
        <span class="muted">${live.state === "running" ? live.tools.length + " tools" : live.state}</span>
      </div>
      ${live.error ? `<pre class="log">${escapeHtml(live.error)}</pre>` : ""}
      <div class="row">
        <label class="toggle"><input type="checkbox" data-a="enabled" ${srv.enabled ? "checked" : ""}/> On (starts with the app)</label>
        <label class="toggle"><input type="checkbox" data-a="trusted" ${srv.trusted ? "checked" : ""}/> Trusted (no approval, output not treated as web content)</label>
        <span class="spacer"></span>
        <button class="btn small" data-a="start">${live.state === "running" ? "Restart" : "Start"}</button>
        <button class="btn small ghost" data-a="stop" ${live.state === "running" ? "" : "disabled"}>Stop</button>
        <button class="btn small ghost danger" data-a="remove">Remove</button>
      </div>
      ${live.tools.length ? `<details><summary>Tools</summary><div class="hint">${live.tools.map((t) => `<div><b>${escapeHtml(t.name)}</b> — ${escapeHtml((t.description || "").slice(0, 160))}</div>`).join("")}</div></details>` : ""}`;
    const q = (a) => row.querySelector(`[data-a="${a}"]`);
    q("enabled").onchange = (e) => {
      srv.enabled = e.target.checked;
      saveSettings();
      rebuildMcpToolMap();
    };
    q("trusted").onchange = (e) => {
      srv.trusted = e.target.checked;
      saveSettings();
      rebuildMcpToolMap();
    };
    q("start").onclick = () => {
      srv.enabled = true;
      saveSettings();
      startMcp(srv);
    };
    q("stop").onclick = () => stopMcp(srv);
    q("remove").onclick = async () => {
      await invoke("mcp_stop", { name: srv.name }).catch(() => {});
      settings.mcpServers = settings.mcpServers.filter((s) => s !== srv);
      delete mcpLive[srv.name];
      saveSettings();
      rebuildMcpToolMap();
      renderToolsView();
    };
    box.appendChild(row);
  }

  const presets = $("mcpPresets");
  if (!presets.childElementCount) {
    for (const p of MCP_PRESETS) {
      const el = document.createElement("div");
      el.className = "preset";
      el.innerHTML = `<div class="preset-name">${escapeHtml(p.title)}</div><div class="preset-desc">${escapeHtml(p.desc)}</div>`;
      const b = document.createElement("button");
      b.className = "btn small";
      b.textContent = "Use this";
      b.onclick = () => {
        $("mcpName").value = p.name;
        $("mcpCommand").value = p.command;
        $("mcpArgs").value = p.name === "files" ? filesPresetArgs() : p.args;
        $("mcpEnv").value = "";
        $("mcpTrusted").checked = p.trusted;
        $("mcpName").scrollIntoView({ behavior: "smooth", block: "center" });
      };
      el.appendChild(b);
      presets.appendChild(el);
    }
  }
}

$("mcpAdd").addEventListener("click", () => {
  const name = safeToolPart($("mcpName").value.trim()).toLowerCase();
  const command = $("mcpCommand").value.trim();
  if (!name || !command) return ($("mcpMsg").textContent = "Name and command are required.");
  if (settings.mcpServers.some((s) => s.name === name)) return ($("mcpMsg").textContent = "That name is already used.");
  const srv = { name, command, args: $("mcpArgs").value.trim(), env: $("mcpEnv").value, enabled: true, trusted: $("mcpTrusted").checked };
  settings.mcpServers.push(srv);
  saveSettings();
  $("mcpMsg").textContent = "";
  ["mcpName", "mcpCommand", "mcpArgs", "mcpEnv"].forEach((id) => ($(id).value = ""));
  startMcp(srv);
});

function startEnabledMcp() {
  for (const srv of settings.mcpServers) if (srv.enabled) startMcp(srv);
  renderToolsView();
}
