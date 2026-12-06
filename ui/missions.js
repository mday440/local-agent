// Mission history, scheduled missions and training data.

// ---------- history ----------
let missionCache = [];
const fmtDur = (ms) => (ms > 0 ? fmtElapsed(ms) : "—");
const fmtTok = (n) => (n >= 1000 ? (n / 1000).toFixed(1) + "k" : String(n || 0));

async function refreshMissions() {
  missionCache = await invoke("mission_list", { limit: 300 }).catch(() => []);
  renderMissionList();
}
function renderMissionList() {
  const q = $("missionSearch").value.trim().toLowerCase();
  const list = missionCache.filter((m) => !q || `${m.task} ${m.agent} ${Object.keys(m.agents || {}).join(" ")}`.toLowerCase().includes(q));
  const box = $("missionList");
  if (!list.length) return (box.innerHTML = '<p class="hint">No missions yet. They show up here when a task finishes.</p>');
  box.innerHTML = `<div class="mrow mhead"><span>When</span><span>Task</span><span>Agents</span><span>Result</span><span>Time</span><span>Tokens</span></div>` +
    list.map((m) => `
      <button class="mrow" data-id="${escapeHtml(m.id)}">
        <span>${new Date(m.startedAt).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}</span>
        <span class="mtask">${escapeHtml(m.task)}</span>
        <span>${Object.keys(m.agents || {}).map((a) => `<span class="mdot" style="background:${AGENT_DEFS[a]?.color || "#888"}" title="${escapeHtml(AGENT_DEFS[a]?.name || a)}"></span>`).join("")}</span>
        <span class="mout ${m.outcome === "done" ? "ok" : "bad"}">${escapeHtml(m.outcome)}</span>
        <span>${fmtDur(m.endedAt - m.startedAt)}</span>
        <span>${fmtTok(m.tokens)}</span>
      </button>`).join("");
  box.querySelectorAll("button.mrow").forEach((b) => (b.onclick = () => showMission(b.dataset.id)));
}
async function showMission(id) {
  const m = await invoke("mission_read", { id }).catch(() => null);
  const box = $("missionDetail");
  if (!m) return;
  box.classList.remove("hidden");
  box.innerHTML = `
    <h3>${escapeHtml(m.task)}</h3>
    <p class="hint">${new Date(m.startedAt).toLocaleString()} · ${escapeHtml(AGENT_DEFS[m.agent]?.name || m.agent)} · ${escapeHtml(m.outcome)} · ${fmtDur(m.endedAt - m.startedAt)} · ${fmtTok(m.tokens)} tokens</p>
    <div class="mrow mhead"><span>Agent</span><span>Steps</span><span>Tool calls</span><span>Problems</span><span>Tokens</span><span>Result</span></div>
    ${Object.entries(m.agents || {}).map(([a, s]) => `<div class="mrow"><span style="color:${AGENT_DEFS[a]?.color}">${escapeHtml(AGENT_DEFS[a]?.name || a)}</span><span>${s.steps}</span><span>${s.tools}</span><span>${s.errors}</span><span>${fmtTok(s.tokens)}</span><span>${escapeHtml(s.outcome || "")}</span></div>`).join("")}
    <details open><summary>Final answer</summary><div class="msg assistant">${renderMarkdown(m.final || "")}</div></details>
    <details><summary>Timeline (${(m.timeline || []).length} events)</summary><div class="feed">${(m.timeline || [])
      .map((e) => `<div class="ev ${e.kind}"><span class="ev-t">${fmtTime(e.t)}</span><b style="color:${AGENT_DEFS[e.agent]?.color}">${escapeHtml(AGENT_DEFS[e.agent]?.name || "")}</b> ${escapeHtml(e.text)}</div>`)
      .join("")}</div></details>
    <div class="row"><button class="btn primary" data-a="again">Run again</button><button class="btn ghost" data-a="close">Close</button></div>`;
  box.querySelector('[data-a="again"]').onclick = () => {
    if (running.has(m.agent)) return alertBox(`${AGENT_DEFS[m.agent].name} is busy.`);
    document.querySelector('.nav[data-view="team"]').click();
    startRun(m.agent, m.task);
  };
  box.querySelector('[data-a="close"]').onclick = () => box.classList.add("hidden");
  box.scrollIntoView({ behavior: "smooth", block: "start" });
}
$("missionSearch").addEventListener("input", renderMissionList);
$("missionRefresh").addEventListener("click", refreshMissions);
$("missionClear").addEventListener("click", async () => {
  if (!(await askConfirm("Clear mission history?", "Missions → History", "Deletes every saved mission record. Lessons, training data and undo points are kept."))) return;
  const n = await invoke("missions_clear").catch(() => 0);
  $("missionDetail").classList.add("hidden");
  await refreshMissions();
  alertBox(`Cleared ${n} missions.`);
});

// Live mission bookkeeping, used by the agent loop.
const liveMissions = {}; // root agent id -> record being built
function missionStart(root, task) {
  liveMissions[root] = { id: `${Date.now()}-${root}`, agent: root, task, startedAt: Date.now(), endedAt: 0, outcome: "", tokens: 0, agents: {}, final: "" };
}
function missionTokens(root, agentId, resp) {
  const m = liveMissions[root];
  if (!m) return;
  const t = resp?.usage?.total_tokens || (resp?.timings ? (resp.timings.prompt_n || 0) + (resp.timings.predicted_n || 0) : 0);
  m.tokens += t;
  (m.agents[agentId] ||= { steps: 0, tools: 0, errors: 0, tokens: 0, outcome: "" }).tokens += t;
}
function missionAgentDone(root, agentId, rec) {
  const m = liveMissions[root];
  if (!m) return;
  Object.assign((m.agents[agentId] ||= { tokens: 0 }), { steps: rec.steps, tools: rec.tools.length, errors: rec.errors.length, outcome: rec.outcome });
}
async function missionEnd(root) {
  const m = liveMissions[root];
  if (!m) return null;
  delete liveMissions[root];
  const rec = lastRecord[root] || {};
  m.endedAt = Date.now();
  m.outcome = rec.outcome || "done";
  m.final = rec.final || "";
  m.timeline = Object.keys(m.agents)
    .flatMap((a) => status[a].events.filter((e) => e.t >= m.startedAt).map((e) => ({ ...e, agent: a })))
    .sort((x, y) => x.t - y.t);
  await invoke("mission_save", { record: m }).catch((e) => console.warn(e));
  if ($("view-missions").classList.contains("active")) refreshMissions();
  return m;
}

// ---------- schedules ----------
settings.schedules ||= [];
// A nightly Guardian sweep is offered out of the box (off until you turn it on).
if (!settings.guardianScheduleOffered) {
  settings.schedules.push({
    id: "guardian-nightly", agent: "guardian", time: "03:30", days: [0, 1, 2, 3, 4, 5, 6], enabled: false, lastRun: "",
    task: "Nightly security sweep: compare every baseline section, check recent security events, run ai_audit, raise alerts for anything medium or higher, and save the report.",
  });
  settings.guardianScheduleOffered = true;
  saveSettings();
}
const DAY_NAMES = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
function renderSchedules() {
  $("schedAgent").innerHTML = AGENT_ORDER.map((id) => `<option value="${id}">${escapeHtml(AGENT_DEFS[id].name)}</option>`).join("");
  if (!$("schedDays").childElementCount) {
    $("schedDays").innerHTML = DAY_NAMES.map((d, i) => `<label class="toggle"><input type="checkbox" data-day="${i}" ${i > 0 && i < 6 ? "checked" : ""}/> ${d}</label>`).join("");
  }
  const box = $("scheduleList");
  box.innerHTML = settings.schedules.length ? "" : '<p class="hint">No schedules yet.</p>';
  for (const s of settings.schedules) {
    const row = document.createElement("div");
    row.className = "model-item";
    row.innerHTML = `<div><div><b style="color:${AGENT_DEFS[s.agent]?.color}">${escapeHtml(AGENT_DEFS[s.agent]?.name || s.agent)}</b> ${escapeHtml(s.task)}</div>
      <div class="model-size">${s.days.map((d) => DAY_NAMES[d]).join(", ")} at ${s.time}${s.lastRun ? " · last ran " + s.lastRun : ""}</div></div>`;
    const right = document.createElement("div");
    right.className = "row";
    right.innerHTML = `<label class="toggle"><input type="checkbox" ${s.enabled ? "checked" : ""}/> On</label><button class="btn ghost small">Run now</button><button class="btn ghost small danger">Delete</button>`;
    right.querySelector("input").onchange = (e) => { s.enabled = e.target.checked; saveSettings(); };
    const [runNow, del] = right.querySelectorAll("button");
    runNow.onclick = () => !running.has(s.agent) && startRun(s.agent, `[Scheduled] ${s.task}`);
    del.onclick = () => {
      settings.schedules = settings.schedules.filter((x) => x !== s);
      saveSettings();
      renderSchedules();
    };
    row.appendChild(right);
    box.appendChild(row);
  }
}
$("schedAdd").addEventListener("click", () => {
  const task = $("schedTask").value.trim();
  const days = [...document.querySelectorAll("#schedDays [data-day]")].filter((c) => c.checked).map((c) => +c.dataset.day);
  if (!task || !days.length || !$("schedTime").value) return ($("schedMsg").textContent = "Fill in a task, a time and at least one day.");
  settings.schedules.push({ id: String(Date.now()), agent: $("schedAgent").value, task, time: $("schedTime").value, days, enabled: true, lastRun: "" });
  saveSettings();
  $("schedTask").value = "";
  $("schedMsg").textContent = "Added.";
  renderSchedules();
});
function scheduleTick() {
  const now = new Date();
  const hhmm = now.toTimeString().slice(0, 5);
  const today = now.toISOString().slice(0, 10);
  for (const s of settings.schedules) {
    if (!s.enabled || s.time !== hhmm || !s.days.includes(now.getDay()) || s.lastRun === today) continue;
    if (running.has(s.agent)) continue;
    s.lastRun = today;
    saveSettings();
    startRun(s.agent, `[Scheduled] ${s.task}`);
  }
}
setInterval(scheduleTick, 20000);
$("autostart").addEventListener("change", async (e) => {
  try { await invoke("autostart_set", { on: e.target.checked }); } catch (err) { alertBox(String(err)); e.target.checked = !e.target.checked; }
});

// ---------- training data ----------
async function saveTraining(id, kind, note) {
  const run = lastRun[id];
  if (!run) return;
  const cfg = agentCfg(id);
  const messages = [{ role: "system", content: run.system }, ...historyOf(id).slice(run.startIdx)]
    .map(({ role, content, tool_calls, tool_call_id }) => ({ role, content: content ?? "", ...(tool_calls ? { tool_calls } : {}), ...(tool_call_id ? { tool_call_id } : {}) }));
  const example = { messages, tools: toolsFor(cfg), meta: { agent: id, at: new Date().toISOString(), ...(note ? { feedback: note } : {}) } };
  await invoke("training_append", { agent: id, kind, example }).catch((e) => console.warn(e));
}
async function refreshTraining() {
  const s = await invoke("training_stats").catch(() => ({ files: {} }));
  const entries = Object.entries(s.files || {});
  const good = entries.filter(([f]) => f.endsWith(".good.jsonl")).reduce((n, [, c]) => n + c, 0);
  $("trainingStats").innerHTML = entries.length
    ? `<p><b>${good}</b> good examples so far.</p>` + entries.map(([f, c]) => `<div class="model-item"><span>${escapeHtml(f)}</span><span class="model-size">${c}</span></div>`).join("")
    : '<p class="hint">No examples yet. Rate finished tasks in Chat.</p>';
  $("trainingOpen").onclick = () => invoke("open_folder", { path: s.dir });
}
$("trainingRefresh").addEventListener("click", refreshTraining);
document.querySelector('.nav[data-view="missions"]').addEventListener("click", () => {
  refreshMissions();
  renderSchedules();
  refreshTraining();
  invoke("autostart_get").then((on) => ($("autostart").checked = on)).catch(() => {});
});
