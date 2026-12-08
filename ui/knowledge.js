// Knowledge library: reference documents by topic that agents search before relying on memory.
// Search uses the memory engine (meaning) when it's running, keywords otherwise.

let kbTopics = [];
const kbIndexes = {}; // topic -> { sig, mode, chunks: [{ doc, text, vec? }] }
const kbSlug = (s) => String(s || "").trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 60);

async function refreshKbTopics() {
  kbTopics = await invoke("kb_topics").catch(() => []);
  return kbTopics;
}

function chunkDoc(name, text) {
  const paras = String(text).split(/\n{2,}/);
  const chunks = [];
  let cur = "";
  for (const p of paras) {
    if (cur && cur.length + p.length > 1100) {
      chunks.push(cur);
      cur = cur.slice(-150); // a little overlap keeps context across the cut
    }
    cur += (cur ? "\n\n" : "") + p;
    while (cur.length > 1800) {
      chunks.push(cur.slice(0, 1500));
      cur = cur.slice(1350);
    }
  }
  if (cur.trim()) chunks.push(cur);
  return chunks.map((t) => ({ doc: name, text: t.trim() })).filter((c) => c.text.length > 30);
}

async function kbIndex(topic) {
  const docs = await invoke("kb_read", { topic });
  const sig = docs.map((d) => `${d.name}:${d.content.length}`).join("|");
  const wantEmbed = engineOk("embed");
  let idx = kbIndexes[topic];
  if (!idx || idx.sig !== sig) idx = (await invoke("kb_index_load", { topic }).catch(() => null)) || null;
  if (idx && idx.sig === sig && (idx.mode === "embed" || !wantEmbed)) return (kbIndexes[topic] = idx);
  const chunks = docs.flatMap((d) => chunkDoc(d.name, d.content));
  idx = { sig, mode: "keyword", chunks };
  if (wantEmbed && chunks.length) {
    try {
      const vecs = await embedTexts(chunks.map((c) => c.text), "doc");
      chunks.forEach((c, i) => (c.vec = vecs[i].map((x) => Math.round(x * 1e4) / 1e4)));
      idx.mode = "embed";
    } catch (e) {
      console.warn("knowledge embedding failed; keyword search only", e);
    }
  }
  kbIndexes[topic] = idx;
  invoke("kb_index_save", { topic, index: idx }).catch(() => {});
  return idx;
}

async function searchKnowledge(query, topic) {
  await refreshKbTopics();
  if (!kbTopics.length) return "The knowledge library is empty. (The user can add documents on the Knowledge tab, or ask the Lead to build a library.)";
  const topics = topic ? [kbSlug(topic)].filter((t) => kbTopics.some((k) => k.topic === t)) : kbTopics.map((k) => k.topic);
  if (!topics.length) return `No topic "${topic}". Topics: ${kbTopics.map((k) => k.topic).join(", ")}`;
  const words = String(query).toLowerCase().split(/\W+/).filter((w) => w.length > 2);
  let qvec = null;
  const scored = [];
  for (const t of topics) {
    const idx = await kbIndex(t);
    if (idx.mode === "embed" && !qvec && engineOk("embed")) {
      try { [qvec] = await embedTexts([String(query)], "query"); } catch {}
    }
    for (const c of idx.chunks) {
      let s;
      if (qvec && c.vec) s = cosine(qvec, c.vec);
      else {
        const low = c.text.toLowerCase();
        s = words.reduce((n, w) => n + (low.includes(w) ? 1 + Math.min(3, low.split(w).length - 2) * 0.2 : 0), 0) / Math.max(1, words.length);
      }
      scored.push([s, t, c]);
    }
  }
  const top = scored.filter(([s]) => s > (qvec ? 0.4 : 0.3)).sort((a, b) => b[0] - a[0]).slice(0, 6);
  if (!top.length) return `Nothing in the library matches "${query}" closely.`;
  return top.map(([, t, c]) => `--- ${t}/${c.doc} ---\n${c.text}`).join("\n\n");
}

async function kbToolCall(name, args) {
  try {
    if (name === "search_knowledge") return await searchKnowledge(args.query || "", args.topic || "");
    if (name === "list_knowledge") {
      await refreshKbTopics();
      if (!kbTopics.length) return "The knowledge library is empty.";
      const out = [];
      for (const k of kbTopics) {
        const docs = await invoke("kb_read", { topic: k.topic });
        out.push(`${k.topic} (${k.docs} docs): ${docs.map((d) => d.name).join(", ")}`);
      }
      return out.join("\n");
    }
    if (name === "add_knowledge") {
      const saved = await invoke("kb_add", { topic: args.topic || "", title: args.title || "doc", content: args.content || "", source: args.source_url || null });
      await refreshKbTopics();
      renderKnowledgeView();
      return `Saved "${saved}" to the ${kbSlug(args.topic)} library.`;
    }
  } catch (e) {
    return `ERROR: ${e}`;
  }
  return `ERROR: unknown tool ${name}`;
}
const KB_TOOLS = new Set(["search_knowledge", "list_knowledge", "add_knowledge"]);

function kbPromptLine() {
  if (!kbTopics.length) return "";
  return `\n\nKnowledge library (reference documents the user collected): ${kbTopics.map((k) => `${k.topic} (${k.docs} docs)`).join(", ")}. Search it with search_knowledge before relying on memory for these subjects.`;
}

// ---------- Knowledge tab ----------
async function renderKnowledgeView() {
  const box = $("kbTopics");
  if (!box) return;
  await refreshKbTopics();
  $("kbTopicList").innerHTML = kbTopics.map((k) => `<option value="${escapeHtml(k.topic)}"></option>`).join("");
  box.innerHTML = kbTopics.length ? "" : '<p class="hint">No topics yet. Add documents below, or ask the Lead to build a library.</p>';
  for (const k of kbTopics) {
    const el = document.createElement("details");
    el.className = "kb-topic";
    el.innerHTML = `<summary><b>${escapeHtml(k.topic)}</b> <span class="muted">${k.docs} docs · ${fmtSize(k.bytes)}</span></summary><div class="kb-docs">Loading…</div>
      <div class="row"><button class="btn ghost small" data-a="open">Open folder</button><button class="btn ghost small danger" data-a="del">Delete topic</button></div>`;
    el.addEventListener("toggle", async () => {
      if (!el.open) return;
      const docs = await invoke("kb_read", { topic: k.topic }).catch(() => []);
      const list = el.querySelector(".kb-docs");
      list.innerHTML = docs.length ? "" : '<p class="hint">Empty.</p>';
      for (const d of docs) {
        const row = document.createElement("div");
        row.className = "model-item";
        const src = (d.content.match(/^Source: (.+)$/m) || [])[1];
        row.innerHTML = `<div><div>${escapeHtml(d.name)}</div><div class="model-size">${fmtSize(d.content.length)}${src ? " · " + escapeHtml(src.slice(0, 90)) : ""}</div></div>`;
        const b = document.createElement("button");
        b.className = "btn ghost small danger";
        b.textContent = "Remove";
        b.onclick = async () => {
          await invoke("kb_delete", { topic: k.topic, name: d.name });
          delete kbIndexes[k.topic];
          renderKnowledgeView();
        };
        row.appendChild(b);
        list.appendChild(row);
      }
    });
    el.querySelector('[data-a="open"]').onclick = async () => invoke("open_folder", { path: await invoke("kb_dir_path", { topic: k.topic }) });
    el.querySelector('[data-a="del"]').onclick = async () => {
      if (!(await askConfirm("Delete this topic?", k.topic, `Removes all ${k.docs} documents in "${k.topic}".`))) return;
      await invoke("kb_delete", { topic: k.topic, name: null });
      delete kbIndexes[k.topic];
      renderKnowledgeView();
    };
    box.appendChild(el);
  }
}
const kbMsg = (t) => ($("kbMsg").textContent = t);
$("kbSave").addEventListener("click", async () => {
  try {
    const name = await invoke("kb_add", { topic: $("kbTopic").value, title: $("kbTitle").value || "Notes", content: $("kbContent").value, source: null });
    kbMsg(`Saved ${name}.`);
    $("kbContent").value = "";
    $("kbTitle").value = "";
    renderKnowledgeView();
  } catch (e) { kbMsg(String(e)); }
});
$("kbImport").addEventListener("click", async () => {
  if (!kbSlug($("kbTopic").value)) return kbMsg("Type a topic name first.");
  const files = await invoke("pick_text_files");
  let ok = 0;
  for (const f of files) {
    try { await invoke("kb_import_file", { topic: $("kbTopic").value, path: f }); ok++; } catch (e) { kbMsg(String(e)); }
  }
  if (files.length) kbMsg(`Imported ${ok} of ${files.length} files.`);
  renderKnowledgeView();
});
$("kbUrlAdd").addEventListener("click", async () => {
  const url = $("kbUrl").value.trim();
  if (!kbSlug($("kbTopic").value)) return kbMsg("Type a topic name first.");
  if (!/^https?:\/\//.test(url)) return kbMsg("Enter a full web address (https://…).");
  kbMsg("Fetching…");
  let text = await invoke("run_tool", { name: "browse_page", args: { url }, workspace: settings.workspace, restrict: settings.restrict });
  if (text.startsWith("ERROR")) text = await invoke("run_tool", { name: "fetch_url", args: { url }, workspace: settings.workspace, restrict: settings.restrict });
  if (text.startsWith("ERROR")) return kbMsg(text);
  const title = (text.match(/^Title: (.+)$/m) || [])[1] || url.replace(/^https?:\/\//, "");
  try {
    const name = await invoke("kb_add", { topic: $("kbTopic").value, title, content: text.replace(/^(Title: .*|HTTP \d+.*)\n/, ""), source: url });
    kbMsg(`Saved ${name}.`);
    $("kbUrl").value = "";
    renderKnowledgeView();
  } catch (e) { kbMsg(String(e)); }
});
$("kbBuild").addEventListener("click", () => {
  const subject = $("kbSubject").value.trim();
  if (!subject) return kbMsg("Describe what the library should cover.");
  if (running.has("lead")) return kbMsg("The Lead is busy. Try again when it's done.");
  $("kbSubject").value = "";
  document.querySelector('.nav[data-view="team"]').click();
  startRun("lead", `Build a knowledge library on: ${subject}. Plan the key subtopics, have Research collect authoritative reference material (official documentation, guides, API references, worked examples) and save each source with add_knowledge under a short topic name, then check the result with list_knowledge and tell me what's in it.`);
});
document.querySelector('.nav[data-view="knowledge"]').addEventListener("click", renderKnowledgeView);

// ---------- Shiba10G's own developer handoff ----------
// Loaded into the shared library (topic "shiba10g") so the Lead can upgrade the app itself.
async function seedHandoff(version) {
  if (settings.handoffVersion === version) return;
  try {
    const text = await (await fetch("handoff.md")).text();
    if (text.length < 200) return;
    const old = await invoke("kb_read", { topic: "shiba10g" }).catch(() => []);
    for (const d of old) if (/developer-handoff/i.test(d.name)) await invoke("kb_delete", { topic: "shiba10g", name: d.name }).catch(() => {});
    await invoke("kb_add", { topic: "shiba10g", title: `Shiba10G developer handoff v${version}`, content: text, source: "https://github.com/mday440/local-agent" });
    if (!settings.handoffVersion) {
      await addLessons("team", ["Shiba10G's own source code is github.com/mday440/local-agent. To upgrade Shiba10G itself, the Lead follows the developer handoff in the knowledge library (topic \"shiba10g\")."], "setup").catch(() => {});
    }
    settings.handoffVersion = version;
    saveSettings();
    await refreshKbTopics().catch(() => {});
  } catch (e) {
    console.warn("couldn't load the handoff", e);
  }
}

// Built-in knowledge packs bundled with the app, auto-loaded into the knowledge library so agents
// can look them up with search_knowledge. Add more here over time.
const SEED_PACKS = [
  { topic: "crypto-wallet", file: "seed/crypto-wallet-1-basics.md", title: "Crypto wallet — core concepts" },
  { topic: "crypto-wallet", file: "seed/crypto-wallet-2-building.md", title: "Crypto wallet — how to build one (Python)" },
  { topic: "crypto-wallet", file: "seed/crypto-wallet-3-security.md", title: "Crypto wallet — security" },
  { topic: "crypto-wallet", file: "seed/crypto-wallet-4-hardware.md", title: "Hardware / USB crypto wallet" },
  { topic: "crypto-wallet", file: "seed/crypto-wallet-5-fundamentals.md", title: "Cryptocurrency fundamentals" },
  { topic: "crypto-wallet", file: "seed/crypto-wallet-6-standards.md", title: "Cryptography and wallet standards" },
  { topic: "crypto-wallet", file: "seed/crypto-wallet-7-hardware-engineering.md", title: "Hardware wallet engineering" },
  { topic: "crypto-wallet", file: "seed/crypto-wallet-8-security-audit.md", title: "Wallet security, threat modeling and auditing" },
  { topic: "cryptography", file: "seed/cryptography-1-primitives.md", title: "Advanced cryptographic primitives" },
  { topic: "cryptography", file: "seed/cryptography-2-protocols.md", title: "Cryptographic protocols & key management" },
  { topic: "cryptography", file: "seed/cryptography-3-attacks-defense.md", title: "Cryptanalysis & implementation attacks (defensive)" },
  { topic: "cryptography", file: "seed/cryptography-4-engineering.md", title: "Secure cryptographic engineering" },
  { topic: "crypto-security", file: "seed/crypto-security-1-attacks.md", title: "Crypto attacks and how they work (defensive)" },
  { topic: "crypto-security", file: "seed/crypto-security-2-prevention.md", title: "Preventing crypto attacks: concrete defenses" },
  { topic: "reverse-engineering", file: "seed/reverse-engineering-1-method.md", title: "Reverse engineering for auditing and defense" },
  { topic: "reverse-engineering", file: "seed/reverse-engineering-2-crypto.md", title: "Reverse engineering applied to crypto (vetting/defense)" },
  { topic: "wallet-recovery", file: "seed/wallet-recovery-1-triage.md", title: "Wallet recovery — triage & diagnostics (own wallet)" },
  { topic: "wallet-recovery", file: "seed/wallet-recovery-2-discovery.md", title: "Wallet recovery — local file & clue discovery" },
  { topic: "wallet-recovery", file: "seed/wallet-recovery-3-candidates.md", title: "Wallet recovery — password/passphrase modeling" },
  { topic: "wallet-recovery", file: "seed/wallet-recovery-4-tools.md", title: "Wallet recovery — offline tool orchestration (BTCRecover)" },
  { topic: "wallet-recovery", file: "seed/wallet-recovery-5-verify.md", title: "Wallet recovery — read-only address/balance verification" },
  { topic: "windows-build", file: "seed/windows-build-1-toolchain.md", title: "Windows build environment — install & verify the toolchain" },
  { topic: "house-style", file: "seed/house-style-1-conventions.md", title: "Shiba10G house style — how we build here" },
  { topic: "debugging", file: "seed/debugging-1-method.md", title: "Debugging method — check, don't guess" },
  { topic: "desktop-apps", file: "seed/desktop-apps-1-building.md", title: "Building desktop apps (Tauri & Electron)" },
  { topic: "arc-tuning", file: "seed/arc-tuning-1-llamacpp.md", title: "Intel Arc + llama.cpp (Vulkan) tuning" },
  { topic: "python", file: "seed/python-1-expert.md", title: "Expert Python — language mastery" },
  { topic: "python", file: "seed/python-2-ecosystem.md", title: "Expert Python — environments, packaging, testing, shipping" },
  { topic: "csharp", file: "seed/csharp-1-expert.md", title: "Expert C# — language mastery" },
  { topic: "csharp", file: "seed/csharp-2-dotnet.md", title: "Expert C# — the .NET toolchain & building on Windows" },
  { topic: "network-security", file: "seed/network-security-1-expert.md", title: "Expert network security (defensive & authorized testing)" },
  { topic: "reverse-engineering", file: "seed/reverse-engineering-3-expert.md", title: "Expert reverse engineering (deep dive)" },
  { topic: "digital-design", file: "seed/digital-design-1.md", title: "Digital design — 2D graphics & visual design" },
  { topic: "cad", file: "seed/cad-1.md", title: "CAD — AutoCAD, FreeCAD & parametric design" },
  { topic: "3d-modeling", file: "seed/3d-modeling-1.md", title: "Expert 3D modeling (Blender)" },
  { topic: "3d-animation", file: "seed/3d-animation-1.md", title: "Expert 3D animation (Blender)" },
  { topic: "design-tooling", file: "seed/design-tooling-1.md", title: "Building design & 3D tools (for Build, to support Studio)" },
];
async function seedKnowledgePacks(version) {
  if (settings.seededPacks === version) return;
  try {
    // Non-destructive seeding: add a built-in doc only when the topic doesn't already have one
    // with that title. We NEVER delete, so the user can freely edit, rename or add their own
    // docs (Knowledge tab → open the topic folder) and updates won't wipe their changes.
    const firstTime = !settings.seededPacks;
    const byTopic = {};
    for (const p of SEED_PACKS) (byTopic[p.topic] ||= []).push(p);
    const titleOf = (content) => (String(content || "").split("\n")[0] || "").replace(/^#\s*/, "").trim().toLowerCase();
    for (const topic of Object.keys(byTopic)) {
      const existing = await invoke("kb_read", { topic }).catch(() => []);
      const have = new Set((existing || []).map((d) => titleOf(d.content)));
      for (const p of byTopic[topic]) {
        if (have.has(p.title.toLowerCase())) continue; // already present (built-in or user-edited) — leave it alone
        const text = await (await fetch(p.file)).text().catch(() => "");
        if (!text || text.length < 100) continue;
        await invoke("kb_add", { topic, title: p.title, content: text, source: "Shiba10G built-in knowledge" }).catch(() => {});
      }
    }
    if (firstTime) {
      await addLessons("team", ['The knowledge library has a professional "crypto-wallet" topic: blockchain and crypto fundamentals, keys/BIP39/BIP44, signing standards (ECDSA/Schnorr/EdDSA, PSBT, EIP-712), the required Python packages, key security and auditing, and real hardware-wallet engineering. search_knowledge it before any crypto/wallet/security work. There is also a senior-level "cryptography" topic (primitives, threshold/MPC, ZK, side-channel and implementation attacks, secure engineering) — consult it for anything cryptographic.'], "setup").catch(() => {});
      await addLessons("team", ['Two more library topics: "crypto-security" (how crypto attacks work — drainers, approval/signature abuse, key-theft malware, contract exploits, supply-chain — and the concrete defenses against each; Security consults this to PREVENT attacks on the user\'s own wallets/funds/code) and "reverse-engineering" (static/dynamic analysis of binaries, EVM bytecode, dependencies and firmware, for AUDITING the user\'s own software and VETTING untrusted code before trusting it; Code and Security use it, in a sandbox, for defense only — never to attack others or extract anyone\'s keys). search_knowledge these before security-review, contract-vetting or malware-analysis work.'], "setup").catch(() => {});
      await addLessons("team", ['Library topic "wallet-recovery" (Akita owns this): recovering the USER\'S OWN lost/forgotten wallet — seed triage (12/18/24 words, BIP-39 wordlist, BIP-32/44/49/84 paths, missing word vs scrambled vs passphrase vs encrypted file), finding their own wallet files/backups, modeling THEIR remembered password/passphrase fragments into bounded candidate lists, running offline tools (BTCRecover) air-gapped, and read-only address/balance verification (mempool.space). Strict scope: the user\'s own wallets only, from their own remembered fragments — never accessing anyone else\'s wallet and never blind/mass brute-forcing. Never put a seed or private key online; go offline before entering real secrets.'], "setup").catch(() => {});
      await addLessons("team", ['Workflow library topics: "windows-build" (install/verify the toolchain on this PC and fix common Windows build errors), "house-style" (how we build here: keyless/offline-first, no external APIs, Smart App Control stays on, Arc B570 target, finish clean), "debugging" (check the fact with a tool instead of guessing; do not loop), "desktop-apps" (Tauri/Electron building), "arc-tuning" (fit model+context in 10GB VRAM). search_knowledge the relevant one before building, debugging, or configuring a model.'], "setup").catch(() => {});
      await addLessons("team", ['Expert language/skill topics: "python" (Code and Build: idioms, data model, performance, concurrency/GIL, typing, venvs, pytest, PyInstaller, crypto/data libs), "csharp" (Build: modern C#/.NET, async, and building/publishing with dotnet on Windows), "network-security" (Akita: defensive and AUTHORIZED-only assessment of the user\'s own systems — recon, OWASP, hardening, detection), and the deeper "reverse-engineering" expert doc (Akita: PE/ELF, Ghidra/Frida, packers, sandboxed malware analysis — own/authorized targets only). search_knowledge the relevant topic before writing code, building, or doing security/RE work.'], "setup").catch(() => {});
      await addLessons("team", ['Design topics (Studio): "digital-design" (2D/vector/raster — Inkscape, GIMP, ImageMagick, SVG), "3d-modeling" and "3d-animation" (Blender via bpy), and "cad" (FreeCAD/AutoCAD, parametric, DWG/DXF/STEP/STL). Studio drives these tools (installing via winget) and hands custom tool/app building to Build, which has the "design-tooling" topic. Route all design work to Studio.'], "setup").catch(() => {});
    }
    settings.seededPacks = version;
    saveSettings();
    await refreshKbTopics().catch(() => {});
  } catch (e) {
    console.warn("couldn't load knowledge packs", e);
  }
}
