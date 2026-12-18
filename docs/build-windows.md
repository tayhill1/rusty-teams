# Build the Windows exe (no admin, no Visual Studio)

Cross-compile from WSL with `cargo-xwin`. Verified 2026-10-07 on `spikes/gpui-list` (gpui-kit 0.7.1, gpui-pre-windows 0.3.8).

## Clear Glass

To try the optional Windows scheme, run the demo and open **Settings → Appearance and accessibility → Color scheme → Clear Glass**. Start at the 35% default, select 65% or 80% for a clearer view, or choose 0% to hide the desktop. **Blur background** softens details behind the window. Windows transparency effects must be on and high contrast off for these controls to appear. They also require DirectComposition. When you return to the app it rechecks Windows preferences.

A plain Cargo build omits the Windows renderer patches. Without `translucent-layers.patch`, overlapping translucent layers can become opaque.

Both the WSL build below and Windows CI apply all files in `scripts/gpui-windows-patches`. For a native x64 build, use PowerShell 7 in a Visual Studio x64 developer shell with Rust, Git and the Windows SDK installed. Start at the repository root. These commands stage a local copy of the Windows renderer so the Cargo registry remains untouched.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$config = 'patch.crates-io.gpui-pre-windows.path="target/gpui-pre-windows"'
if (!(Test-Path 'target/gpui-pre-windows/Cargo.toml')) {
    $meta = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -AsHashtable
    $crate = $meta.packages | Where-Object { $_.name -eq 'gpui-pre-windows' } | Select-Object -First 1
    if (!$crate.manifest_path) { throw 'Missing GPUI Windows dependency' }
    New-Item -ItemType Directory -Force -Path target | Out-Null
    Copy-Item -LiteralPath (Split-Path $crate.manifest_path) -Destination 'target/gpui-pre-windows' -Recurse
    foreach ($patch in Get-ChildItem scripts/gpui-windows-patches/*.patch) {
        git apply --directory=target/gpui-pre-windows $patch.FullName
    }
}
git apply --reverse --check --directory=target/gpui-pre-windows scripts/gpui-windows-patches/translucent-layers.patch
$flags = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS = '-C target-feature=-crt-static'
    cargo build --release --manifest-path tools/onnxruntime-dll/Cargo.toml
} finally {
    $env:RUSTFLAGS = $flags
}
$env:CALLING_ONNXRUNTIME_DLL = "$PWD\tools\onnxruntime-dll\target\release\onnxruntime.dll"
cargo build --release -p app --config $config
& .\target\release\teams.exe --demo --open-conversation demo-chat-atlas
```

The reverse check verifies that the patch is already present. For a staged copy from before this change, run `git apply --directory=target/gpui-pre-windows scripts/gpui-windows-patches/translucent-layers.patch` once. The local Cargo override removes the registry source and checksum for this one dependency in `Cargo.lock`. Keep the original registry entry when sharing the source.

## Commands

| Step | Command |
|---|---|
| Build spike | `scripts/build-windows.sh` |
| Build app | `scripts/build-windows.sh crates/app teams` (arg 2 = binary name) |
| Deploy app | `scripts/deploy-windows.sh`: copies the exe to `%LOCALAPPDATA%\Programs\ms-teams-linux\update\`. The running app swaps itself when idle, or on click in the status bar. Refuses an exe whose build stamp is not the checkout's HEAD (stale build in a shared `CARGO_TARGET_DIR`) |
| Output | `<crate>/target/x86_64-pc-windows-msvc/release/<name>.exe` (`CARGO_TARGET_DIR` overrides, default `<crate>/target`) |
| Copy to Windows | `cp <exe> /mnt/c/Users/$USER/Desktop/` (never run from `\\wsl.localhost`) |
| Run | double-click, or `cmd.exe /c start "" C:\path\app.exe` |
| Screenshot (CI/agent) | `scripts/window-shot.ps1` (PrintWindow flag `2`). `CopyFromScreen` returns black |

## What the script does

| Problem | Fix |
|---|---|
| No MSVC / Windows SDK | `cargo xwin` downloads CRT + SDK, `XWIN_ACCEPT_LICENSE=1` |
| `gpui-pre-windows/build.rs` skips shaders when the host is not Windows | Patched copy in `target/patched/`, injected with `--config patch.crates-io` |
| Needs `fxc.exe` (Windows SDK, needs admin) | `GPUI_FXC_PATH=scripts/fxc-wsl.sh`: runs `d3dcompiler_47.dll` (ships with Windows) via PowerShell |
| `gpui` build.rs needs `llvm-rc`, bundled sqlite needs `llvm-lib` | Symlink `llvm-rc-<ver>`, `llvm-lib-<ver>` as plain names on PATH |

## One-time setup

| Need | Install |
|---|---|
| Rust + target | `rustup target add x86_64-pc-windows-msvc` (script does it) |
| `cargo-xwin` | `cargo install cargo-xwin --locked` (script does it) |
| `clang`, `llvm-rc`, `python3` | `sudo apt install clang llvm` (already present) |
| Windows side | Nothing. No Rust, no VS, no admin |

## Facts

| Item | Value |
|---|---|
| Cold build | 3 min 04 s (xwin download of CRT + SDK included, cached in `~/.cache/cargo-xwin`) |
| Exe size | 23 MB (release) |
| Cargo feature | None needed. `gpui` default `windows-manifest` works with `llvm-rc` |
| Shaders | Compiled at build time (release only). Debug builds read `shaders.hlsl` from the build path at runtime: do not ship debug |
| Fonts | Windows system fonts. Bold renders (unlike WSLg) |
| Renderer | DirectX 11 |

## Fails if

| Symptom | Cause |
|---|---|
| `Failed to find fxc.exe` | `GPUI_FXC_PATH` unset: run through the script |
| `NotAttempted("llvm-rc")` | No `llvm-rc` installed |
| `failed to find tool "llvm-lib"` | No `llvm-lib` installed (`sudo apt install llvm`) |
| Black screenshot | Wrong capture API, window is fine |
| Powershell cannot find the shim | WSL interop disabled |

## UI font (Google Sans Flex, OFL 1.1)

| Item | Value |
|---|---|
| Source | `github.com/google/fonts` -> `ofl/googlesansflex/GoogleSansFlex[GRAD,ROND,opsz,slnt,wdth,wght].ttf` + `OFL.txt` |
| Embedded | `crates/app/assets/fonts/GoogleSansFlex-{Regular,SemiBold,Bold,Italic}.ttf`, loaded in `theme::load_fonts` |
| Why static | The variable font is not used: static instances switch weights reliably under DirectWrite |
| Regenerate | `python3 scripts/font-instances.py <variable.ttf> crates/app/assets/fonts` (needs `pip install fonttools`) |
| Pinned axes | wght 400/600/700, wdth 100, opsz 14, GRAD 0, ROND 0, slnt 0 (Italic: -10) |
| Not used | Plain "Google Sans" is not openly licensed |
| Code blocks | Cascadia Code, else Consolas |

## Frame log (perf debugging)

| Item | Value |
|---|---|
| Enable | Set `RUSTY_TEAMS_FRAME_LOG=<file>` before starting the exe (`--demo` for tests) |
| Output | First line: GPU adapter. Then once per second: draws, longest gap, prepaint-to-paint mean/max |
| Idle baseline | 2 draws/s (caret blink) |
| Window drag | Every WM_MOVE forces a full uncached redraw in gpui-pre. Cost per frame must stay flat in chat count |
