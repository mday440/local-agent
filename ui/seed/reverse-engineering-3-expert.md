# Expert reverse engineering (deep dive)

Same scope as the rest of the reverse-engineering topic: for auditing the user's OWN software,
vetting untrusted code before they trust it, and sandboxed malware analysis for defense — never to
break protection the user doesn't own, extract others' secrets, or attack systems they don't
control. If a task would cross that line, stop and say so.

## Executable formats & ABIs
- **PE** (Windows .exe/.dll): DOS header → NT headers → section table (.text code, .data, .rdata,
  .rsrc, .reloc); Import Address Table (IAT) names the APIs it calls; exports for DLLs. `dumpbin`,
  `PE-bthe`-style tools, CFF Explorer.
- **ELF** (Linux): headers + sections/segments; `readelf`, `objdump -d`, `nm`.
- Calling conventions: Windows x64 (RCX, RDX, R8, R9, then stack; RAX returns); System V (RDI, RSI,
  RDX, RCX, R8, R9). Knowing these lets you read function args in a disassembly.

## Static analysis workflow
1. Triage without running: `file`, hashes, `strings -n 6`, entropy (high = packed/encrypted).
2. Imports/exports → what the binary can do (network, crypto, file, registry, process injection).
3. Disassemble/decompile: **Ghidra** (free; decompiler, scripting), radare2/rizin + Cutter, IDA.
   Recover control flow; rename functions as you identify them; follow the interesting calls
   (crypto, C2/network, persistence).
4. Spot crypto by constants: AES S-box, SHA/MD5 init values, base64 tables, known S-boxes.
5. Packed? Identify the packer (Detect It Easy), find the OEP, dump after unpacking in a sandbox.

## Dynamic analysis (sandbox ONLY)
- Disposable VM, no real secrets, network captured or disabled, snapshot/revert.
- Debuggers: x64dbg/WinDbg (Windows), gdb/lldb (Linux); set breakpoints on suspicious APIs
  (`VirtualAlloc`, `WriteProcessMemory`, `CreateRemoteThread`, `WinHttp*`, crypto calls).
- **Frida** for runtime instrumentation of your own/sandboxed apps: hook functions, dump args,
  trace behavior without full static RE.
- Observe: Procmon (files/registry/processes), API Monitor, Wireshark/mitmproxy for network.

## Other targets
- **Bytecode/managed**: .NET → dnSpy/ILSpy (near-source decompile); Java → jadx/procyon;
  Python → decompile `.pyc` (decompyle3) or read bundled source. EVM bytecode → Panoramix/heimdall.
- **Firmware** (the user's own device): `binwalk` to carve, identify the arch, locate the crypto /
  key-handling and confirm secrets stay in the secure element.
- **Mobile/other**: apk → jadx; always within the ownership/authorization scope above.

## Output
RE produces a verdict and findings (what it does, indicators, red flags, safe/unsafe), not a fix.
Hand remediation to Code and the risk call to Security; save indicators with add_knowledge.
