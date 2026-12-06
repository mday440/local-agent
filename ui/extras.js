// Alerts (iPhone via ntfy + Windows notifications), voice in/out, and updates.

// ---------- alerts ----------
settings.alerts = Object.assign(
  { ntfyTopic: "", ntfyServer: "", onDone: true, onApproval: true, onError: true, onSecurity: false, desktop: true },
  settings.alerts || {}
);
const A = settings.alerts;
function loadAlertsView() {
  $("ntfyTopic").value = A.ntfyTopic;
  $("ntfyServer").value = A.ntfyServer;
  $("alertDone").checked = A.onDone;
  $("alertApproval").checked = A.onApproval;
  $("alertError").checked = A.onError;
  $("alertDesktop").checked = A.desktop;
  $("alertSecurity").checked = A.onSecurity;
}
[["ntfyTopic", "ntfyTopic"], ["ntfyServer", "ntfyServer"]].forEach(([id, k]) =>
  $(id).addEventListener("change", (e) => { A[k] = e.target.value.trim(); saveSettings(); })
);
[["alertSecurity", "onSecurity"], ["alertDone", "onDone"], ["alertApproval", "onApproval"], ["alertError", "onError"], ["alertDesktop", "desktop"]].forEach(([id, k]) =>
  $(id).addEventListener("change", (e) => { A[k] = e.target.checked; saveSettings(); })
);
$("ntfyTest").addEventListener("click", async () => {
  try {
    await invoke("push_notify", { server: A.ntfyServer, topic: A.ntfyTopic, title: "Shiba10G", message: "Test alert: your phone is connected to the Kennel.", priority: null });
    $("alertMsg").textContent = "Sent. Check your phone.";
  } catch (e) {
    $("alertMsg").textContent = String(e);
  }
});

/** kind: "done" | "approval" | "error" */
function notifyUser(kind, title, message) {
  const want = { done: A.onDone, approval: A.onApproval, error: A.onError, security: true }[kind];
  if (!want) return;
  if (A.desktop && (document.hidden || !document.hasFocus())) invoke("desktop_notify", { title, body: message }).catch(() => {});
  if (A.ntfyTopic) {
    invoke("push_notify", {
      server: A.ntfyServer, topic: A.ntfyTopic, title, message: message.slice(0, 1000),
      priority: kind === "approval" || kind === "security" ? "high" : "default",
    }).catch((e) => console.warn("push failed", e));
  }
}

// ---------- voice: whisper.cpp speech-to-text, Windows voices for speech ----------
settings.voice = Object.assign({ speak: false, voiceName: "" }, settings.voice || {});
let voiceState = {};
const VOICE_MODEL = { url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin", file: "ggml-base.en.bin" };

async function refreshVoice() {
  try { voiceState = await invoke("server_status", { engine: "voice" }); } catch { voiceState = {}; }
  const model = await invoke("voice_model").catch(() => null);
  const info = await invoke("app_info").catch(() => ({}));
  $("voiceDownload").classList.toggle("hidden", !!model);
  $("voiceStatus").textContent = !info.whisperFound
    ? "This build has no voice engine."
    : !model
    ? "Download the speech model to use the microphone."
    : voiceState.ready
    ? "Voice engine running."
    : voiceState.running
    ? "Voice engine starting…"
    : "Voice engine stopped (starts automatically when you press a mic button).";
  return model;
}
$("voiceDownload").addEventListener("click", async () => {
  document.querySelector('.nav[data-view="models"]').click();
  await startDownload(VOICE_MODEL.url, VOICE_MODEL.file);
  refreshVoice();
});
$("voiceStart").addEventListener("click", () => ensureVoice().catch((e) => alertBox(String(e))));
async function ensureVoice() {
  await refreshVoice();
  if (voiceState.ready) return;
  const model = await invoke("voice_model");
  if (!model) throw new Error("Download the speech model first (Settings → Voice).");
  if (!voiceState.running) await invoke("voice_start", { modelPath: model });
  for (let i = 0; i < 40; i++) {
    await new Promise((r) => setTimeout(r, 500));
    voiceState = await invoke("server_status", { engine: "voice" });
    if (voiceState.ready) return refreshVoice();
  }
  throw new Error("The voice engine didn't start. See Logs.");
}

// Records the mic until the button is pressed again, then returns a 16 kHz mono WAV (base64).
let recorder = null;
async function toggleRecording(button, onText) {
  if (recorder) {
    recorder.stop();
    return;
  }
  try {
    await ensureVoice();
  } catch (e) {
    return alertBox(String(e.message || e));
  }
  let stream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (e) {
    return alertBox("Couldn't use the microphone: " + e.message + "\nCheck Windows Settings → Privacy → Microphone.");
  }
  const chunks = [];
  recorder = new MediaRecorder(stream);
  recorder.ondataavailable = (e) => chunks.push(e.data);
  recorder.onstop = async () => {
    stream.getTracks().forEach((t) => t.stop());
    recorder = null;
    button.classList.remove("recording");
    button.classList.add("busy");
    try {
      const wav = await toWav16k(new Blob(chunks));
      const text = await invoke("transcribe", { wavBase64: wav });
      if (text) onText(text);
    } catch (e) {
      alertBox("Couldn't understand the recording: " + e);
    }
    button.classList.remove("busy");
  };
  recorder.start();
  button.classList.add("recording");
}
async function toWav16k(blob) {
  const buf = await blob.arrayBuffer();
  const ctx = new AudioContext();
  const audio = await ctx.decodeAudioData(buf);
  ctx.close();
  const off = new OfflineAudioContext(1, Math.ceil(audio.duration * 16000), 16000);
  const src = off.createBufferSource();
  src.buffer = audio;
  src.connect(off.destination);
  src.start();
  const pcm = (await off.startRendering()).getChannelData(0);
  const out = new DataView(new ArrayBuffer(44 + pcm.length * 2));
  const w = (o, s) => [...s].forEach((c, i) => out.setUint8(o + i, c.charCodeAt(0)));
  w(0, "RIFF"); out.setUint32(4, 36 + pcm.length * 2, true); w(8, "WAVE"); w(12, "fmt ");
  out.setUint32(16, 16, true); out.setUint16(20, 1, true); out.setUint16(22, 1, true);
  out.setUint32(24, 16000, true); out.setUint32(28, 32000, true); out.setUint16(32, 2, true); out.setUint16(34, 16, true);
  w(36, "data"); out.setUint32(40, pcm.length * 2, true);
  for (let i = 0; i < pcm.length; i++) out.setInt16(44 + i * 2, Math.max(-1, Math.min(1, pcm[i])) * 0x7fff, true);
  let bin = "";
  const bytes = new Uint8Array(out.buffer);
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin);
}

$("micChat").addEventListener("click", (e) =>
  toggleRecording(e.currentTarget, (text) => {
    $("input").value = ($("input").value + " " + text).trim();
    $("input").focus();
  })
);

function speak(text) {
  if (!settings.voice.speak || !("speechSynthesis" in window)) return;
  const plain = String(text).replace(/```[\s\S]*?```/g, " (code omitted) ").replace(/[`*#>_]/g, "").slice(0, 1500);
  const u = new SpeechSynthesisUtterance(plain);
  const v = speechSynthesis.getVoices().find((v) => v.name === settings.voice.voiceName);
  if (v) u.voice = v;
  speechSynthesis.cancel();
  speechSynthesis.speak(u);
}
function loadVoiceView() {
  $("voiceSpeak").checked = settings.voice.speak;
  const fill = () => {
    const voices = "speechSynthesis" in window ? speechSynthesis.getVoices() : [];
    $("voiceName").innerHTML = '<option value="">Windows default</option>' +
      voices.map((v) => `<option ${v.name === settings.voice.voiceName ? "selected" : ""}>${escapeHtml(v.name)}</option>`).join("");
  };
  fill();
  if ("speechSynthesis" in window) speechSynthesis.onvoiceschanged = fill;
  refreshVoice();
}
$("voiceSpeak").addEventListener("change", (e) => { settings.voice.speak = e.target.checked; saveSettings(); });
$("voiceName").addEventListener("change", (e) => { settings.voice.voiceName = e.target.value; saveSettings(); });

// ---------- updates ----------
async function checkUpdates(silent) {
  try {
    const r = await invoke("update_check");
    if (!r.enabled) {
      $("updateStatus").textContent = "Updates aren't set up for this build yet (see SIGNING.md, \"Auto-update keys\").";
      return;
    }
    if (r.available) {
      $("updateStatus").textContent = `Version ${r.version} is available.`;
      $("updateInstall").classList.remove("hidden");
      $("updatePill").classList.remove("hidden");
      $("updatePill").textContent = `Update to v${r.version}`;
    } else {
      $("updateStatus").textContent = "You're on the latest version.";
    }
  } catch (e) {
    if (!silent) $("updateStatus").textContent = "Couldn't check: " + e;
  }
}
async function installUpdate() {
  if (running.size) return alertBox("Wait for the agents to finish (or stop them) before updating.");
  $("updateStatus").textContent = "Downloading the update… the app restarts when it's done.";
  try {
    await invoke("update_install");
  } catch (e) {
    $("updateStatus").textContent = "Update failed: " + e;
  }
}
$("updateCheck").addEventListener("click", () => checkUpdates(false));
$("updateInstall").addEventListener("click", installUpdate);
$("updatePill").addEventListener("click", installUpdate);


// ---------- Blender ----------
async function refreshBlender() {
  $("blenderPath").value = settings.blenderPath || "";
  const found = await invoke("blender_find").catch(() => null);
  $("blenderStatus").textContent = settings.blenderPath ? "Using the path below." : found ? `Found Blender: ${found}` : "Blender not found. Install it, then reopen Settings.";
}
$("blenderPath").addEventListener("change", (e) => { settings.blenderPath = e.target.value.trim(); saveSettings(); refreshBlender(); });
document.querySelector('.nav[data-view="settings"]').addEventListener("click", refreshBlender);
