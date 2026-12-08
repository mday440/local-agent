// Roundtable: the whole team discusses a subject the user sets. The Lead opens, each chosen agent
// weighs in across rounds (or continuously, aspect by aspect), then the Lead sums up. Pure
// discussion — no tools. State is saved as it goes, so an interrupted discussion can be resumed.

let rtRunning = false;
let rtStop = false;
let rtInterjects = []; // messages the user drops in mid-discussion; applied with priority next turn
let rtSummary = "";
let rtState = null; // { subject, picks, rounds, continuous, transcript:[{id,text}], round, focus, opened, covered }
let rtLessons = ""; // Team memory (shared rules) injected into every roundtable turn, loaded per run

function saveRtState() {
  try { localStorage.setItem("rtState", JSON.stringify(rtState)); } catch {}
}
function clearRtState() {
  rtState = null;
  try { localStorage.removeItem("rtState"); } catch {}
}

function renderRoundtableAgents() {
  const box = $("rtAgents");
  if (!box) return;
  const picks = AGENT_ORDER.filter((id) => id !== "lead");
  box.innerHTML = picks
    .map(
      (id) =>
        `<label class="rt-chip"><input type="checkbox" value="${id}" checked /> <span style="color:${AGENT_DEFS[id].color}">${escapeHtml(AGENT_DEFS[id].name)}</span></label>`
    )
    .join("");
}

function rtAdd(agentId, text, kind) {
  const t = $("rtTranscript");
  const el = document.createElement("div");
  el.className = "rt-msg" + (kind ? " " + kind : "");
  if (kind === "rt-divider") {
    el.textContent = text;
    t.appendChild(el);
    t.scrollTop = t.scrollHeight;
    return el;
  }
  const def = agentId ? AGENT_DEFS[agentId] : null;
  const isUser = agentId === "you";
  const color = def ? def.color : isUser ? "#f0892f" : "#9aa4b2";
  const name = def ? def.name : isUser ? "You" : "System";
  const avatar = def ? shibaSvg(agentId, false, 40) : "";
  el.innerHTML = `<div class="rt-pup">${avatar}</div><div class="rt-body"><div class="who" style="color:${color}">${escapeHtml(name)}</div><div class="rt-text">${renderMarkdown(text)}</div></div>`;
  t.appendChild(el);
  t.scrollTop = t.scrollHeight;
  return el;
}

async function rtSpeak(agentId, subject, transcript, role, focus) {
  const cfg = agentCfg(agentId);
  const sys =
    `${cfg.prompt}\n\nYou are taking part in a team ROUNDTABLE discussion that the user is watching. Stay in character as the ${cfg.name} agent and give your expert view on the subject. ` +
    (role === "open"
      ? "You are the Lead opening the discussion: frame the subject in 2-3 sentences and say what the team should focus on."
      : role === "summary"
      ? "You are the Lead closing the discussion: summarize everything the team covered, any disagreements, and a clear list of concrete decisions and next steps."
      : role === "moderate"
      ? "You are the Lead moderating. Decide the single most important aspect of the subject that has NOT yet been covered well (e.g. an angle, risk, component, edge case, or decision still open). If the subject has been thoroughly covered from every important angle, reply with EXACTLY the word DONE and nothing else. Otherwise reply with ONLY the next aspect to discuss, in a few words."
      : role === "lessons"
      ? "You are the Lead. From this whole discussion, write the most important, reusable takeaways the team should remember for future work on this subject — each as ONE short, specific line. No numbering, no preamble, no commentary: output only the lines (aim for 4-8)."
      : "Respond to and build on what teammates already said — add new points, raise concerns, or propose something concrete. Keep it to 2-4 sentences. Don't repeat points already made.") +
    (focus ? `\nThis round, focus specifically on this aspect: ${focus}.` : "") +
    "\nHonor every constraint the user put in the subject EXACTLY. If the user ruled something out (e.g. \"no API keys\"), do not discuss how to do it or propose steps toward it — find an approach that respects the constraint, or say plainly the goal can't be met within it. Do not reopen a decision the user has already made." +
    (rtLessons.trim()
      ? `\n\nHARD RULES set by the user and the team — these are binding; never propose, plan, or walk through steps for anything they forbid. The user has final say:\n${rtLessons.trim().slice(-2000)}`
      : "") +
    "\nThis is a discussion only: do NOT use tools, write files, or call functions. Just talk.";
  const convo = transcript.length
    ? transcript.map((m) => `${AGENT_DEFS[m.id] ? AGENT_DEFS[m.id].name : "User"}: ${m.text}`).join("\n\n").slice(-7000)
    : "(nothing yet — you're opening)";
  const body = {
    messages: [
      { role: "system", content: sys },
      { role: "user", content: `Subject: ${subject}\n\nDiscussion so far:\n${convo}\n\nYour turn, ${cfg.name}.` },
    ],
    temperature: cfg.temperature,
  };
  const resp = await engineChat(cfg, agentId, () => invoke("chat", { body, endpoint: cfg.endpoint, port: cfg.port || null }));
  return splitThinking(resp?.choices?.[0]?.message?.content || "").clean.trim() || "(no reply)";
}

// Live work panel: shows the code being written, commands run, builds/tests, and screenshots as the
// agents work during a roundtable. Driven by window.workHook, which the agent loop calls per tool.
function rtWorkClear() {
  const f = $("rtWorkFeed");
  if (f) f.innerHTML = '<div class="rt-empty muted" style="padding:8px">Waiting for the team to start working…</div>';
}
function rtWorkRender(agentId, name, args, result, bad) {
  const feed = $("rtWorkFeed");
  if (!feed) return;
  const ph = feed.querySelector(".rt-empty"); if (ph) ph.remove();
  name = String(name || "tool");
  args = args || {};
  const color = AGENT_DEFS[agentId] ? AGENT_DEFS[agentId].color : "#9aa4b2";
  const who = AGENT_DEFS[agentId] ? AGENT_DEFS[agentId].name : String(agentId || "");
  let icon = "•", head = name.replace(/_/g, " "), bodyText = "", img = "";
  const res = String(result || "");
  if (name === "write_file") { icon = "✎"; head = `wrote ${args.path || ""}`; bodyText = String(args.content || ""); }
  else if (name === "edit_file") { icon = "✎"; head = `edited ${args.path || ""}`; bodyText = (args.old_text ? `- ${args.old_text}\n` : "") + `+ ${args.new_text || ""}`; }
  else if (name === "run_shell") { icon = "⚙"; head = String(args.command || "command").slice(0, 120); bodyText = res; }
  else if (name === "dev_env") { icon = "⚙"; head = "checked installed tools"; bodyText = res; }
  else if (name === "blender_run") { icon = "▲"; head = `blender ${args.script || ""}`; bodyText = res; }
  else if (name === "app") { icon = "🖱"; head = `app: ${args.action || ""} ${args.target || args.text || ""}`.slice(0, 120); bodyText = res; }
  else if (name === "git") { icon = "⎇"; head = `git ${args.command || ""}`.slice(0, 120); bodyText = res; }
  else if (name === "http_request") { icon = "🌐"; head = `${(args.method || "GET").toUpperCase()} ${args.url || ""}`.slice(0, 120); bodyText = res.slice(0, 1500); }
  else if (name === "read_file") { icon = "📄"; head = `read ${args.path || ""}`; }
  else if (name === "list_dir") { icon = "📁"; head = `listed ${args.path || "."}`; }
  else { bodyText = res.slice(0, 800); }
  if (/^data:image\//.test(res)) { img = `<img src="${res}" style="max-width:100%;border-radius:6px;margin-top:6px"/>`; bodyText = ""; }
  const safeBody = bodyText ? `<pre class="rt-work-pre">${escapeHtml(bodyText.slice(0, 4000))}</pre>` : "";
  const el = document.createElement("div");
  el.className = "rt-work-item" + (bad ? " err" : "");
  el.innerHTML = `<div class="rt-work-top"><span class="rt-work-icon">${icon}</span><span style="color:${color}">${escapeHtml(who)}</span> <span class="muted">${escapeHtml(head)}</span></div>${safeBody}${img}`;
  feed.appendChild(el);
  feed.scrollTop = feed.scrollHeight;
}

// In work mode, an agent actually DOES its part using its full toolset (runAgent), then reports back
// into the discussion. Its step-by-step runs on its own Kennel card; the roundtable shows the report.
async function rtWorkTurn(id, S, focusOverride) {
  const focus = focusOverride !== undefined ? focusOverride : S.focus;
  const convo = S.transcript.map((m) => `${AGENT_DEFS[m.id] ? AGENT_DEFS[m.id].name : "User"}: ${m.text}`).join("\n\n").slice(-6000);
  const task =
    `Team roundtable — subject: ${S.subject}.${focus ? ` Current focus: ${focus}.` : ""}\n\n` +
    `Discussion so far:\n${convo || "(you're first)"}\n\n` +
    `Your job now, ${AGENT_DEFS[id].name}: propose your contribution AND actually do your part of the work using your tools — create/edit/run files in the workspace, test, etc. Build toward the subject${focus ? " and the current focus" : ""}. When finished, give a short report: what you did, what you found, and what you suggest next for the team.`;
  const view = { root: id, container: document.createElement("div") }; // off-screen; details go to the agent's card/logs
  try {
    const report = await runAgent(id, [{ role: "user", content: task }], view, 0, `Roundtable: ${S.subject.slice(0, 60)}`);
    return report || "(did the work; no written report)";
  } catch (e) {
    return `(couldn't complete its part: ${e})`;
  }
}

// The core loop, driven by rtState. Works for a fresh start and for resume (rtState.opened/round/focus
// carry the progress). State is saved after every turn so an interruption loses at most one turn.
async function runRoundtable() {
  if (rtRunning || !rtState) return;
  rtRunning = true;
  rtStop = false;
  rtInterjects = [];
  rtSummary = "";
  $("rtStart").disabled = true;
  $("rtStop").disabled = false;
  if ($("rtSayRow")) $("rtSayRow").classList.remove("hidden");
  $("rtSave").disabled = true;
  if ($("rtResume")) $("rtResume").disabled = true;
  const S = rtState;
  rtLessons = await loadLessons("team").catch(() => ""); // bind the team's shared rules to every turn
  if (S.work) {
    $("rtWorkPanel").classList.remove("hidden");
    if (!$("rtWorkFeed").children.length) rtWorkClear();
    window.workHook = rtWorkRender; // the agent loop calls this per tool while work mode runs
  } else {
    $("rtWorkPanel").classList.add("hidden");
  }
  const status = $("rtStatus");
  const say = (id, role) =>
    (status.textContent = `${AGENT_DEFS[id].name} is ${role === "summary" ? "summing up" : role === "moderate" ? "checking what's left" : "thinking"}…`);

  try {
    if (!S.opened) {
      say("lead", "open");
      const t = await rtSpeak("lead", S.subject, S.transcript, "open");
      if (rtStop) throw "stopped";
      S.transcript.push({ id: "lead", text: t });
      rtAdd("lead", t);
      S.opened = true;
      saveRtState();
    }

    while (S.round < S.rounds && !rtStop) {
      S.round++;
      rtAdd(null, S.focus ? `— Round ${S.round}: ${S.focus} —` : `— Round ${S.round} —`, "rt-divider");
      for (const id of S.picks) {
        if (rtStop) break;
        if (!AGENT_DEFS[id]) continue;
        status.textContent = `${AGENT_DEFS[id].name} is ${S.work ? "working" : "thinking"}…`;
        // Apply anything the user typed in mid-discussion, with priority, on this next turn.
        let turnFocus = S.focus;
        if (rtInterjects.length) {
          const msgs = rtInterjects.splice(0);
          turnFocus = (S.focus ? S.focus + " — " : "") +
            "PRIORITY — the user just interjected: " + msgs.map((m) => `"${m}"`).join(" ") +
            ". Treat it as a correction/instruction that overrides the current direction: fix what they flagged, adjust course, and acknowledge it before anything else.";
        }
        let t = S.work ? await rtWorkTurn(id, S, turnFocus) : await rtSpeak(id, S.subject, S.transcript, "turn", turnFocus);
        if (rtStop) break;
        // Anti-repeat: if this just echoes a recent turn, ask once for something genuinely new;
        // if it still repeats (or passes), post a short note instead of the duplicate.
        if (!S.work) {
          const recent = S.transcript.slice(-5).filter((m) => m.id && m.id !== id);
          if (recent.some((m) => nearDuplicate(t, m.text))) {
            const t2 = await rtSpeak(id, S.subject, S.transcript, "turn",
              (S.focus ? S.focus + " — " : "") + "A teammate ALREADY made the point you were about to make. Do NOT repeat or reword it. Add only a genuinely new, different point; if you have nothing new, reply with exactly: PASS");
            if (!rtStop && t2) t = t2;
          }
          if (/^\s*pass\b/i.test(t.trim()) || recent.some((m) => nearDuplicate(t, m.text))) {
            t = `(${AGENT_DEFS[id].name} had nothing new to add.)`;
          }
        }
        S.transcript.push({ id, text: t });
        rtAdd(id, t);
        saveRtState();
      }
      if (rtStop) break;
      if (S.continuous) {
        status.textContent = "Lead is checking what's left to cover…";
        const next = await rtSpeak("lead", S.subject, S.transcript, "moderate");
        if (rtStop) break;
        if (/^\s*done\b/i.test(next) || !next || next === "(no reply)") { S.covered = true; break; }
        S.focus = next.split("\n")[0].replace(/^[-*\d.\s]+/, "").slice(0, 120);
        saveRtState();
      }
    }

    if (!rtStop) {
      say("lead", "summary");
      rtSummary = await rtSpeak("lead", S.subject, S.transcript, "summary");
      rtAdd("lead", rtSummary, "rt-summary");
      $("rtSave").disabled = false;
      status.textContent = "Saving what the team learned…";
      const learned = await rtRetain(S);
      status.textContent =
        (S.continuous ? (S.covered ? "Discussion complete — covered every aspect. " : "Reached the round limit. ") : "Discussion complete. ") +
        `Saved to the knowledge library${learned ? ` and ${learned} team lesson${learned > 1 ? "s" : ""}` : ""} — the team will use this next time.`;
      clearRtState();
    } else {
      status.textContent = "Stopped — press Resume to pick up where you left off.";
      saveRtState();
    }
  } catch (e) {
    if (String(e) === "stopped") { status.textContent = "Stopped — press Resume to pick up where you left off."; saveRtState(); }
    else { status.textContent = `Problem: ${e}`; saveRtState(); }
  } finally {
    rtRunning = false;
    rtStop = false;
    window.workHook = null;
    $("rtStart").disabled = false;
    $("rtStop").disabled = true;
    if ($("rtResume")) $("rtResume").disabled = !rtState;
    if ($("rtSayRow")) $("rtSayRow").classList.add("hidden");
  }
}

// Let the user drop a message into a running discussion without stopping it. It's shown in the
// transcript immediately and applied with priority on the next agent's turn.
function rtSay(text) {
  text = String(text || "").trim();
  if (!text) return;
  if (!rtRunning || !rtState) return;
  rtState.transcript.push({ id: "you", text });
  rtAdd("you", text, "rt-you");
  rtInterjects.push(text);
  saveRtState();
  const st = $("rtStatus");
  if (st) st.textContent = "Got your message — the team will pick it up on the next turn.";
}

// After a discussion finishes, keep what was learned: save the summary to the knowledge library and
// distil team lessons. Both are auto-pulled into agents' context on future tasks, so the roundtable
// actually teaches the team instead of being throwaway talk.
async function rtRetain(S) {
  let saved = 0;
  try {
    await invoke("kb_add", {
      topic: "roundtables",
      title: `Roundtable: ${S.subject.slice(0, 80)}`,
      content: `Subject: ${S.subject}\n\nSummary & decisions:\n${rtSummary}`,
      source: "Team roundtable",
    });
    const raw = await rtSpeak("lead", S.subject, S.transcript, "lessons");
    const lines = raw
      .split("\n")
      .map((l) => l.replace(/^[-*\d.\s]+/, "").trim())
      .filter((l) => l.length > 8)
      .slice(0, 8);
    if (lines.length) { const added = await addLessons("team", lines, "roundtable"); saved = added.length; }
    refreshKbTopics && refreshKbTopics().catch(() => {});
  } catch (e) {
    console.warn("roundtable retain failed", e);
  }
  return saved;
}

async function startRoundtable() {
  if (rtRunning) return;
  const subject = $("rtSubject").value.trim();
  if (!subject) return $("rtSubject").focus();
  const picks = [...$("rtAgents").querySelectorAll("input:checked")].map((i) => i.value);
  if (!picks.length) return $("rtStatus") && ($("rtStatus").textContent = "Pick at least one agent.");
  if (running.size) return alertBox("Some agents are busy. Let them finish (or stop them) before a roundtable.");
  const continuous = $("rtContinuous") && $("rtContinuous").checked;
  const work = $("rtWork") && $("rtWork").checked;
  const rounds = continuous ? 20 : (Number($("rtRounds").value) || 2); // 20 = safety cap; the Lead ends it sooner, or you Stop
  $("rtTranscript").innerHTML = "";
  rtState = { subject, picks, rounds, continuous, work, transcript: [], round: 0, focus: "", opened: false, covered: false };
  saveRtState();
  runRoundtable();
}

function resumeRoundtable() {
  if (rtRunning || !rtState) return;
  $("rtStatus").textContent = "Resuming…";
  runRoundtable();
}

// On load, restore an interrupted discussion if one was saved.
function restoreRoundtable() {
  let s = null;
  try { s = JSON.parse(localStorage.getItem("rtState") || "null"); } catch {}
  if (!s || !s.transcript || !s.transcript.length) return;
  rtState = s;
  if ($("rtSubject")) $("rtSubject").value = s.subject || "";
  if ($("rtContinuous")) $("rtContinuous").checked = !!s.continuous;
  if ($("rtWork")) $("rtWork").checked = !!s.work;
  if (!s.continuous && $("rtRounds")) $("rtRounds").value = String(s.rounds || 2);
  [...$("rtAgents").querySelectorAll("input")].forEach((i) => (i.checked = (s.picks || []).includes(i.value)));
  $("rtTranscript").innerHTML = "";
  for (const m of s.transcript) rtAdd(m.id, m.text);
  if (s.work && $("rtWorkPanel")) { $("rtWorkPanel").classList.remove("hidden"); rtWorkClear(); }
  if ($("rtResume")) $("rtResume").disabled = false;
  $("rtStatus").textContent = "A previous discussion was interrupted — press Resume to continue, or Start a new one.";
}

$("rtStart").addEventListener("click", startRoundtable);
$("rtResume").addEventListener("click", resumeRoundtable);
const rtSendInterject = () => {
  const inp = $("rtSay");
  if (!inp) return;
  rtSay(inp.value);
  inp.value = "";
  inp.focus();
};
$("rtSaySend")?.addEventListener("click", rtSendInterject);
$("rtSay")?.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); rtSendInterject(); } });
$("rtStop").addEventListener("click", () => {
  if (rtRunning) {
    rtStop = true;
    for (const id of AGENT_ORDER) if (running.has(id)) stopRun(id);
    $("rtStatus").textContent = "Stopping after this turn…";
  }
});
$("rtSave").addEventListener("click", async () => {
  if (!rtSummary) return;
  const subject = $("rtSubject").value.trim().slice(0, 60) || "roundtable";
  try {
    await invoke("kb_add", { topic: "roundtables", title: `Roundtable: ${subject}`, content: `Subject: ${$("rtSubject").value.trim()}\n\n${rtSummary}`, source: "Team roundtable" });
    $("rtStatus").textContent = "Summary saved to the knowledge library (topic: roundtables).";
    refreshKbTopics && refreshKbTopics().catch(() => {});
  } catch (e) {
    $("rtStatus").textContent = `Couldn't save: ${e}`;
  }
});

renderRoundtableAgents();
restoreRoundtable();
