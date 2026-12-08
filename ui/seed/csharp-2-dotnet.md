# Expert C# — the .NET toolchain & building on Windows

## SDK & projects
- Install the .NET SDK: `winget install --id Microsoft.DotNet.SDK.10 -e`. Check `dotnet --version`.
- **Build with `dotnet`, not msbuild directly** — msbuild often isn't on PATH; `dotnet build`
  drives it correctly. Core commands: `dotnet new`, `dotnet restore`, `dotnet build`,
  `dotnet run`, `dotnet test`, `dotnet publish`.
- Project files are `.csproj` (SDK-style): set `<TargetFramework>net8.0</TargetFramework>`,
  `<Nullable>enable</Nullable>`, `<TreatWarningsAsErrors>true</TreatWarningsAsErrors>`. A `.sln`
  groups projects.
- Packages: `dotnet add package <name>` (NuGet). Commit the lockfile
  (`<RestorePackagesWithLockFile>true</RestorePackagesWithLockFile>`) for reproducible restores.

## App types
- Console / library: `dotnet new console` / `classlib`.
- Desktop GUI on Windows: WPF (`dotnet new wpf`) or WinForms (`dotnet new winforms`) — Windows-only.
- Web/API: ASP.NET Core (`dotnet new webapi`).

## Publishing a Windows binary
- `dotnet publish -c Release -r win-x64 --self-contained true` for a standalone build (bundles the
  runtime; no .NET install needed on the target). Add `-p:PublishSingleFile=true` for one exe,
  `-p:PublishTrimmed=true` to shrink (test it — trimming can remove reflection-used code).
- Framework-dependent (`--self-contained false`) is smaller but needs .NET on the target.
- Smart App Control stays ON: an unsigned published exe may be blocked — that's expected; sign it
  (Authenticode) if blocking is a problem, don't disable SAC.

## Testing & quality
- Tests: `dotnet new xunit` (or nunit/mstest); `dotnet test`. Use xUnit `[Fact]`/`[Theory]`,
  `Assert`, and a mocking lib (Moq/NSubstitute) for dependencies.
- Analyzers: enable .NET analyzers and `dotnet format` for style; treat warnings as errors.

## Common build errors → fix
- `msbuild not recognized` → use `dotnet build`.
- `The framework 'Microsoft.NETCore.App', version 'X' was not found` → install that SDK/runtime,
  or publish `--self-contained`.
- NuGet restore failures → `dotnet restore` first; check the source and the lockfile.
- Build the installer/publish on CI for a clean, reproducible artifact.

## Finish discipline
Restore, build, run it once, run the tests, publish, and confirm the published exe launches on a
clean path. Leave a README with build/run/publish commands.
