// Night shift: one agent studies and practices a skill non-stop until you stop it.
// Each round = STUDY (research, save notes for the team) then PRACTICE (do an exercise for real, offline).
// Everything it learns goes into the shared knowledge library and team memory.

let night = null; // { agent, skill, slug, goal, folder, round, phase, started, passes, fails, errors, skipped, notes, docsBefore, stopReq, oldWorkspace }

const nsSleep = (ms) => new Promise((r) => setTimeout(r, ms));
const nsDur = (ms) => {
  const m = Math.floor(ms / 60000);
  return m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${m % 60}m`;
};

function openNightShift() {
  if (night) return;
  const sel = $("nsAgent");
  sel.innerHTML = AGENT_ORDER.map((id) => `<option value="${id}">${AGENT_DEFS[id].name}${id === "lead" ? " (runs the whole team)" : ""}</option>`).join("");
  sel.value = settings.nightAgent && AGENT_DEFS[settings.nightAgent] ? settings.nightAgent : "studio";
  $("nsSkill").value = settings.nightSkill || "";
  $("nsGoal").value = settings.nightGoal || "";
  $("nsAutoOk").checked = settings.nightAutoOk !== false;
  $("nsAwake").checked = settings.nightAwake !== false;
  $("nightModal").classList.remove("hidden");
  $("nsSkill").focus();
}

async function startNightShift() {
  const agent = $("nsAgent").value;
  const skill = $("nsSkill").value.trim();
  if (!skill) return $("nsSkill").focus();
  if (running.size) return alertBox("Some agents are still working. Let them finish (or stop them) before starting the night shift.");
  Object.assign(settings, { nightAgent: agent, nightSkill: skill, nightGoal: $("nsGoal").value.trim(), nightAutoOk: $("nsAutoOk").checked, nightAwake: $("nsAwake").checked });
  saveSettings();
  $("nightModal").classList.add("hidden");

  const slug = kbSlug(skill) || "practice";
  const base = settings.workspace || (await invoke("default_workspace").catch(() => ""));
  if (!base) return alertBox("Pick a workspace folder in Settings first.");
  const folder = `${base.replace(/[\\/]+$/, "")}\\Practice\\${slug}`;
  await invoke("run_tool", { name: "write_file", args: { path: `Practice\\${slug}\\README.txt`, content: `Night shift practice area for: ${skill}\nEach round's exercise goes in its own round-N folder.\n` }, workspace: base, restrict: false }).catch(() => {});

  // Pick up where earlier nights left off.
  let notes = [];
  try {
    const all = await invoke("agent_read", { agent, name: "notes.md" });
    notes = all.split("\n[ns:").slice(1).filter((b) => b.startsWith(slug + "]")).map((b) => b.slice(slug.length + 1).trim());
  } catch {}
  await refreshKbTopics().catch(() => {});
  night = {
    agent, skill, slug, folder, goal: settings.nightGoal,
    round: notes.length, firstRound: notes.length + 1, phase: "starting", started: Date.now(),
    passes: 0, fails: 0, errors: 0, skipped: [], notes,
    docsBefore: kbTopics.find((k) => k.topic === slug)?.docs || 0,
    stopReq: false, oldWorkspace: settings.workspace, autoOk: settings.nightAutoOk,
  };
  if (settings.nightAwake) invoke("keep_awake", { on: true }).catch(() => {});
  logEvent(agent, "start", `Night shift started: ${skill}`);
  renderNightBanner();
  nightLoop();
}

function nightTask(phase, exercise) {
  const n = night;
  const past = n.notes.slice(-8).join("\n\n").slice(-3500) || "(first round: nothing yet)";
  const goal = n.goal || "practical, expert-level mastery: able to do real projects in it correctly without help";
  if (phase === "study") {
    return `NIGHT SHIFT, round ${n.round}, STUDY phase. You are training overnight to master: ${n.skill}.
Goal: ${goal}.
The user is asleep. Work on your own; actions that need their OK will be skipped, so don't plan on them.

Progress from earlier rounds:
${past}

This round:
1. Pick the single most valuable thing you don't know well yet. The NEXT item from the last practice round comes first, especially anything that failed.
2. Check what the team already has: search_knowledge (topic "${n.slug}") and recall.
3. Research it properly: web_search with focused queries, then fetch_url the official docs and the best sources and read them. Snippets are not enough.
4. Save it for the whole team: add_knowledge with topic "${n.slug}": a clear, self-contained note with concrete steps, code and gotchas, with the source URL. Don't duplicate notes that already exist.
5. save_lesson scope "team" for the 1-3 most important facts.
6. Design one small practice exercise that uses this, doable in 10-20 steps, building on earlier exercises.
Finish with exactly these two lines:
LEARNED: <one line>
EXERCISE: <the specific exercise>`;
  }
  return `NIGHT SHIFT, round ${n.round}, PRACTICE phase for: ${n.skill}.
Your workspace is the practice folder ${n.folder}. Put this round's work in a new subfolder named round-${n.round}.
There's no web access in this phase: use search_knowledge (topic "${n.slug}"), recall and the files from earlier rounds.

Exercise: ${exercise || "pick one yourself from the progress notes that stretches your skills"}

Do it for real: write the files, run, build or render them, check the result (look_at_image for renders and screenshots), and fix problems until it works or you clearly understand why it can't.
Then save_lesson scope "team" for what worked and the fix for anything that broke, and if it succeeded, add_knowledge (topic "${n.slug}") with a short worked example the team can reuse.
Finish with exactly these two lines:
RESULT: PASS or FAIL - <one line>
NEXT: <what to study next to get better, especially the cause of any failure>`;
}

async function nightRound(phase, exercise) {
  const n = night;
  n.phase = phase;
  renderNightBanner();
  settings.workspace = n.folder;
  nightRun = { phase, folder: n.folder, autoOk: n.autoOk, onSkip: (who, tool, args) => n.skipped.includes(`${who}: ${tool} ${shortArgs(tool, args).slice(0, 100)}`) || n.skipped.push(`${who}: ${tool} ${shortArgs(tool, args).slice(0, 100)}`) };
  stopFlags[n.agent] = false;
  const view = { root: n.agent, container: document.createElement("div") }; // off-screen, so a night's output doesn't flood the chat
  try {
    return await runAgent(n.agent, [{ role: "user", content: nightTask(phase, exercise) }], view, 0, `Night shift · round ${n.round} · ${phase}: ${n.skill}`);
  } finally {
    nightRun = null;
    settings.workspace = n.oldWorkspace;
  }
}

async function nightLoop() {
  let streak = 0;
  while (night && !night.stopReq) {
    const n = night;
    n.round++;
    try {
      const study = (await nightRound("study")) || "";
      if (n.stopReq) break;
      const learned = study.match(/LEARNED:\s*(.+)/i)?.[1]?.trim() || firstLine(study, 200);
      const exercise = study.match(/EXERCISE:\s*([\s\S]+)/i)?.[1]?.trim().slice(0, 1200) || "";
      const practice = (await nightRound("practice", exercise)) || "";
      const result = practice.match(/RESULT:\s*(.+)/i)?.[1]?.trim() || firstLine(practice, 200);
      const next = practice.match(/NEXT:\s*(.+)/i)?.[1]?.trim() || "";
      if (/^pass/i.test(result)) n.passes++;
      else n.fails++;
      const entry = `Round ${n.round} (${new Date().toLocaleString()})\nLearned: ${learned}\nExercise: ${firstLine(exercise, 300)}\nResult: ${result}\nNext: ${next}`;
      n.notes.push(entry);
      invoke("agent_append", { agent: n.agent, name: "notes.md", content: `\n[ns:${n.slug}] ${entry}\n` }).catch(() => {});
      streak = 0;
    } catch (e) {
      if (n.stopReq) break;
      n.errors++;
      streak++;
      logEvent(n.agent, "warn", `Night shift round ${n.round} hit a problem: ${e}. Retrying shortly.`);
      n.phase = "recovering";
      renderNightBanner();
      await nsSleep(Math.min(30000 * streak, 300000)); // back off, give the engine time to heal
    }
    renderNightBanner();
    if (!n.stopReq) await nsSleep(5000);
  }
  await finishNightShift();
}

function stopNightShift() {
  if (!night) return;
  night.stopReq = true;
  night.phase = "stopping";
  for (const id of AGENT_ORDER) if (running.has(id)) stopRun(id);
  renderNightBanner();
}

async function finishNightShift() {
  const n = night;
  if (!n) return;
  invoke("keep_awake", { on: false }).catch(() => {});
  settings.workspace = n.oldWorkspace;
  await refreshKbTopics().catch(() => {});
  const docsNow = kbTopics.find((k) => k.topic === n.slug)?.docs || 0;
  const done = n.passes + n.fails;
  const report = `Night shift report: ${n.skill}
Agent: ${AGENT_DEFS[n.agent].name} · ran ${nsDur(Date.now() - n.started)} · ${n.round - n.firstRound + 1} round${n.round - n.firstRound ? "s" : ""} tonight (round ${n.round} overall)
Practice: ${n.passes} passed, ${n.fails} failed${done ? ` (${Math.round((100 * n.passes) / done)}% pass rate)` : ""}${n.errors ? ` · ${n.errors} rounds hit errors and were retried` : ""}
Knowledge library "${n.slug}": ${docsNow} notes (${Math.max(0, docsNow - n.docsBefore)} new tonight)
Practice files: ${n.folder}
${n.skipped.length ? `\nSkipped because they needed your OK (${n.skipped.length}):\n${n.skipped.slice(0, 15).map((s) => "- " + s).join("\n")}\n` : ""}
Last rounds:
${n.notes.slice(-5).join("\n\n") || "(no full rounds finished)"}`;
  if (done) invoke("kb_add", { topic: n.slug, title: `Night shift report ${new Date().toISOString().slice(0, 10)}`, content: report, source: null }).catch(() => {});
  logEvent(n.agent, "done", `Night shift ended: ${n.round} rounds, ${n.passes} passed, ${n.fails} failed`);
  night = null;
  renderNightBanner();
  notifyUser("done", "Night shift finished", firstLine(report.split("\n").slice(1, 3).join(" · "), 300));
  showNightReport(report);
}

function showNightReport(text) {
  $("nsReport").textContent = text;
  $("nightReportModal").classList.remove("hidden");
}

function renderNightBanner() {
  const b = $("nightBanner");
  if (!b) return;
  if (!night) return b.classList.add("hidden");
  const n = night;
  const phase = { study: "studying", practice: "practicing", starting: "starting", recovering: "recovering from an error", stopping: "stopping after this step" }[n.phase] || n.phase;
  b.classList.remove("hidden");
  $("nsBannerText").innerHTML = `<b>${escapeHtml(AGENT_DEFS[n.agent].name)}</b> is ${phase}: <b>${escapeHtml(n.skill)}</b> · round ${n.round} · ${nsDur(Date.now() - n.started)} · ${n.passes} passed, ${n.fails} failed${n.skipped.length ? ` · ${n.skipped.length} things skipped` : ""}`;
  $("nsStop").disabled = n.phase === "stopping";
}

$("nightShift").addEventListener("click", openNightShift);
$("nsCancel").addEventListener("click", () => $("nightModal").classList.add("hidden"));
$("nsStart").addEventListener("click", startNightShift);
$("nsStop").addEventListener("click", stopNightShift);
$("nsReportClose").addEventListener("click", () => $("nightReportModal").classList.add("hidden"));
setInterval(renderNightBanner, 30000);
