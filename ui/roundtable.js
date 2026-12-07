// Roundtable: the whole team discusses a subject the user sets. The Lead opens, each chosen agent
// weighs in across a few rounds, then the Lead sums up. Pure discussion — no tools, so it's light
// and never hits tool-parse issues.

let rtRunning = false;
let rtStop = false;
let rtSummary = "";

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
  const color = agentId ? AGENT_DEFS[agentId].color : "#9aa4b2";
  const name = agentId ? AGENT_DEFS[agentId].name : "System";
  el.innerHTML = `<div class="rt-pup">${agentId ? shibaSvg(agentId, false, 40) : ""}</div><div class="rt-body"><div class="who" style="color:${color}">${escapeHtml(name)}</div><div class="rt-text">${renderMarkdown(text)}</div></div>`;
  t.appendChild(el);
  t.scrollTop = t.scrollHeight;
  return el;
}

async function rtSpeak(agentId, subject, transcript, role) {
  const cfg = agentCfg(agentId);
  const sys =
    `${cfg.prompt}\n\nYou are taking part in a team ROUNDTABLE discussion that the user is watching. Stay in character as the ${cfg.name} agent and give your expert view on the subject. ` +
    (role === "open"
      ? "You are the Lead opening the discussion: frame the subject in 2-3 sentences and say what the team should focus on."
      : role === "summary"
      ? "You are the Lead closing the discussion: summarize the key points the team made, any disagreements, and a short list of concrete next steps or decisions."
      : "Respond to and build on what teammates already said — add new points, raise concerns, or propose something concrete. Keep it to 2-4 sentences. Don't repeat points already made.") +
    "\nThis is a discussion only: do NOT use tools, write files, or call functions. Just talk.";
  const convo = transcript.length
    ? transcript.map((m) => `${AGENT_DEFS[m.id] ? AGENT_DEFS[m.id].name : "User"}: ${m.text}`).join("\n\n").slice(-6000)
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

async function startRoundtable() {
  if (rtRunning) return;
  const subject = $("rtSubject").value.trim();
  if (!subject) return $("rtSubject").focus();
  const picks = [...$("rtAgents").querySelectorAll("input:checked")].map((i) => i.value);
  if (!picks.length) return $("rtStatus") && ($("rtStatus").textContent = "Pick at least one agent.");
  if (running.size) return alertBox("Some agents are busy. Let them finish (or stop them) before a roundtable.");
  const rounds = Number($("rtRounds").value) || 2;

  rtRunning = true;
  rtStop = false;
  rtSummary = "";
  $("rtStart").disabled = true;
  $("rtStop").disabled = false;
  $("rtSave").disabled = true;
  $("rtTranscript").innerHTML = "";
  const status = $("rtStatus");
  const transcript = [];
  const say = (id, role) => (status.textContent = `${AGENT_DEFS[id].name} is ${role === "summary" ? "summing up" : "thinking"}…`);

  try {
    // Lead opens
    say("lead", "open");
    let text = await rtSpeak("lead", subject, transcript, "open");
    if (rtStop) throw "stopped";
    transcript.push({ id: "lead", text });
    rtAdd("lead", text);

    for (let r = 1; r <= rounds && !rtStop; r++) {
      if (rounds > 1) rtAdd(null, `— Round ${r} —`, "rt-divider");
      for (const id of picks) {
        if (rtStop) break;
        say(id);
        text = await rtSpeak(id, subject, transcript, "turn");
        if (rtStop) break;
        transcript.push({ id, text });
        rtAdd(id, text);
      }
    }

    if (!rtStop) {
      say("lead", "summary");
      rtSummary = await rtSpeak("lead", subject, transcript, "summary");
      rtAdd("lead", rtSummary, "rt-summary");
      $("rtSave").disabled = false;
      status.textContent = "Discussion complete.";
    } else {
      status.textContent = "Stopped.";
    }
  } catch (e) {
    status.textContent = String(e) === "stopped" ? "Stopped." : `Problem: ${e}`;
  } finally {
    rtRunning = false;
    rtStop = false;
    $("rtStart").disabled = false;
    $("rtStop").disabled = true;
  }
}

$("rtStart").addEventListener("click", startRoundtable);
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
