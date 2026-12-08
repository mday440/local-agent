# Windows build environment — install & verify the toolchain

This machine is Windows with an Intel Arc B570. Before building, know what's installed and
install what's missing instead of failing. Run `dev_env` first to see versions.

## Check, then install (winget is the default installer)
- **.NET SDK** (C#/.NET): check `dotnet --version`. Install: `winget install --id Microsoft.DotNet.SDK.10 -e`.
  Build with `dotnet build` / `dotnet run`, NOT msbuild (msbuild alone often isn't on PATH).
- **Node.js** (JS/TS, npm, npx, Tauri/Electron, MCP servers): `node --version`, `npm --version`.
  Install: `winget install --id OpenJS.NodeJS.LTS -e`.
- **Python**: `python --version`, `pip --version`. Install: `winget install --id Python.Python.3.12 -e`.
  Install packages with `pip install <pkg>` (add `--user` if you hit permission errors). Common
  misses: `pip install cryptography`, `pip install pyinstaller`, `pip install bip-utils`.
- **Rust** (Tauri backends): `cargo --version`, `rustc --version`. Install: `winget install --id Rustlang.Rustup -e`.
- **Git**: `git --version`. Install: `winget install --id Git.Git -e`.
- **C/C++ build tools** (native modules, some pip wheels): if a build complains about a missing
  compiler/MSVC, install `winget install --id Microsoft.VisualStudio.2022.BuildTools -e` with the
  "Desktop development with C++" workload.
- **CMake / Go / Java** as a project needs them: `winget install --id Kitware.CMake -e`,
  `GoLang.Go`, `Microsoft.OpenJDK.21`.

## Common Windows build errors → fix
- `'X' is not recognized as an internal or external command` / `command not found` → the tool
  isn't installed or not on PATH. Install it (above); if just installed, a new shell/session may
  be needed for PATH to update — or call the exe by full path.
- `No module named X` (Python) → `pip install X` and re-run.
- `msbuild : error` / msbuild not found → use `dotnet build` instead.
- `ScriptBlock should only be specified as a value of the Command parameter` → you passed
  multi-line code to `python -c`/`node -e` through PowerShell. Write the code to a file and run
  the file instead.
- pip "Access is denied" / permission → add `--user`, or run in the workspace, not a protected dir.
- A freshly built, unsigned .exe is blocked → that's **Smart App Control** (keep it ON). Don't try
  to disable it; tell the user, or ship through the normal installer flow / sign the binary.
- PowerShell quoting: prefer writing a `.ps1` or a script file over long inline one-liners;
  single quotes are safest, and avoid apostrophes inside double-quoted strings.

## Discipline
Run the thing after building. Install dependencies and create requirements.txt / package.json so
it's reproducible. If an install needs the user's approval, ask for it rather than giving up.
