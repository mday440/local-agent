# Reverse engineering for auditing and defense

## Scope — read this first
Reverse engineering here is for legitimate purposes only, and that is how the team uses it:
- auditing and debugging the user's OWN software, binaries and firmware;
- vetting untrusted code BEFORE trusting it — a dependency, an installer, a smart contract,
  an airdropped token — so the user doesn't get exploited;
- malware analysis for DEFENSE (understanding something that attacked, or might attack, the
  user's machine), performed only in an isolated sandbox;
- interoperability and understanding undocumented formats the user is entitled to inspect.

Do NOT use these techniques to break software protection the user doesn't own, to recover or
extract other people's keys or secrets, to deanonymize users, or to attack systems the user
doesn't control. If a task would cross that line, stop and tell the user.

## The method
1. **Triage without executing.** Identify the artifact: `file`, `exiftool`, size, hashes.
   Look it up by hash on a reputation service. Never run an unknown binary on the real PC.
2. **Static first.** Read it without running it:
   - Strings and metadata: `strings -n 6`, embedded URLs, keys, build paths, imports.
   - Structure: `objdump -d`, `readelf`/`dumpbin`, PE/ELF headers, sections, imports/exports.
   - Disassembly/decompile: Ghidra or radare2/rizin (free) to recover control flow and
     pseudocode; map the functions that matter (crypto, network, file, registry).
   - Hunt for crypto: constant tables (AES S-box, SHA init values), calls into known crypto
     libs, high-entropy blobs (packed/encrypted sections).
3. **Dynamic in a sandbox only.** A disposable VM with no access to real keys or the host
   filesystem, network captured or disabled:
   - Trace behavior: Procmon/strace for files, registry, processes; a debugger (x64dbg, gdb,
     lldb) to step the interesting functions.
   - Watch the network with a proxy/`mitmproxy`/Wireshark to see what it talks to.
   - Snapshot before, revert after. Assume anything in the VM is burned.
4. **Document findings** as you go: what it does, what it touches, indicators of compromise
   (domains, hashes, file paths), and the verdict (safe / suspicious / malicious).

## Toolbox (free/open)
- Disassembly/decompile: **Ghidra**, **radare2 / rizin + Cutter**, IDA Free, Binary Ninja.
- Low-level: `objdump`, `nm`, `readelf`, `dumpbin`, `strings`, `xxd`, `binwalk` (firmware).
- Dynamic: x64dbg, gdb/lldb, Frida (runtime hooking of your own/sandboxed apps), Procmon,
  strace/ltrace, Wireshark, mitmproxy.
- Sandbox: a throwaway VM (VirtualBox/Hyper-V), Windows Sandbox, or an online detonation
  service for a first opinion.

## Install what's missing
These aren't Python modules — they're tools. Check with `dev_env` and install as needed:
Ghidra/radare2 via `winget`/`choco` or their releases; `binwalk`, `frida-tools` via `pip`;
Wireshark/x64dbg from their sites. If a tool needs the user's approval to install, ask.

## When to reach for this
- A dependency, installer or binary looks off, or custodies funds → analyze before trusting.
- The user's own build crashes or misbehaves and source-level debugging isn't enough.
- Guardian flags a suspicious process/file → analyze a copy in the sandbox for defense.
- You need to confirm a shipped binary matches its source (tamper check).
