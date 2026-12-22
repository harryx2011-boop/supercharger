# Supercharger

Supercharger is a free, open-source tune-up app for Windows. It shows how your PC is doing, finds what slows it down, and applies changes that you can undo. A desktop app (Tauri 2, React 19) reads live data and shows the changes. An elevated Rust service does the work that needs admin rights. A command-line tool and an MCP server let coding agents use the same tools within the levels you set.

Version 1.0.1. Windows 11 is the official target. Windows 10 works for most features.

## What it does

- **Dashboard**: CPU, memory, disk and GPU at a glance, plus history from real local data.
- **Tweaks**: 209 tweaks as cards, with the exact steps in words. High-risk tweaks sit behind an Expert switch. Changes queue up, then one review applies them with a restore point and an undo record.
- **Customize**: 19 live Windows settings.
- **Memory**: memory cleaner and Surge mode (max performance).
- **Storage**: clears junk, finds the biggest folders and duplicate files, and moves folders to another drive with a link back.
- **Task manager**: running apps, startup apps, services, scheduled tasks, and a Store app remover.
- **GPU**: NVIDIA clock and power control, stress test and auto-tune. The other tools do not need an NVIDIA GPU.
- **Diagnose**: finds slow boots, stutter, heat and memory leaks.
- **Safety**: restore points, the undo history and Undo all.
- **AI**: a built-in chat that uses your own Claude or ChatGPT sign-in or an API key. It asks before it changes a setting.

## Safety and privacy

- Each catalog entry lists every registry key, service, task or setting it touches.
- Changes go through the undo log, and the app keeps a restore point.
- The service is a local Windows service behind a named pipe. Only the installing user's account can open the pipe. The app starts the elevated CLI only from its install folder.
- Supercharger sends no telemetry. It contacts the network only for the features you turn on, such as the built-in AI.
- AI API keys and sign-in sessions are stored locally and encrypted with Windows DPAPI.

## Install

Download `Supercharger_1.0.1_x64-setup.exe` from [Releases](../../releases) and run it. The installer needs admin rights, installs to `C:\Program Files\Supercharger`, and registers the Supercharger service.

The installer is not code-signed, so Windows SmartScreen may warn the first time. Choose **More info**, then **Run anyway**.

To install a build from an elevated PowerShell window without prompts:

```
powershell -ExecutionPolicy Bypass -File scripts/install-elevated.ps1 -Installer <path to setup.exe>
```

## Build from source

You need Windows 10 or 11 (64-bit), Rust stable 1.85 or newer, Node.js 22.12 or newer, and the Visual Studio C++ build tools with the Windows SDK. The WebView2 runtime is needed to run the app; Windows 11 has it.

```
cd app
npm ci
npm run tauri dev
```

`npm run tauri dev` builds the release service, CLI and MCP binaries, then starts Vite on port 1420 and opens the app. `npm run dev` alone opens the UI in a browser with sample data.

To build the installer, run `npm run tauri build` in `app/`. The NSIS setup lands in `target/release/bundle/nsis/`.

## Test

From the repository root:

```
cargo test --workspace
cargo clippy --workspace --all-targets
```

From `app/`:

```
npx tsc --noEmit
npm test
```

Run the Rust tests from an unelevated shell. The suite must never write to HKLM or to real services, and `tests_run_unelevated` in `crates/tweaks/tests/sys.rs` fails if the shell is elevated. A few tests are marked `#[ignore]` (GPU load, a network request, a real toast); run them with `cargo test -- --ignored` when you mean to.

## Folder map

| Path | What is in it |
| --- | --- |
| `app/` | The desktop app. `src/` is the React UI (`places/`, `shell/`, `ui/`, `lib/`, `features/`). `src-tauri/` is its Rust side and Tauri config. |
| `crates/core` | Shared rules: tweak, cleaner, sensor and profile registries, memory rules, the tool list. |
| `crates/tweaks` | The tweak catalog (`catalog/*.json`: 209 tweaks and 19 Windows settings), detect, apply and revert, the undo log, restore points. |
| `crates/service` | `supercharge-service`, the elevated engine: sampler, cleaners, tweaks, named-pipe server. |
| `crates/cli` | `supercharge-cli`: talks to the service over the pipe. Also runs the elevated tools. |
| `crates/mcp` | `supercharge-mcp`: the stdio MCP server for coding agents. |
| `scripts/` | The silent installer script and a CPU sampler. |
| `docs/` | [ARCHITECTURE.md](docs/ARCHITECTURE.md). |
| `.github/workflows/` | `ci.yml` runs checks on every push and pull request; `release.yml` builds a draft installer for a version tag. |

## Documentation

- [CHANGELOG.md](CHANGELOG.md): what each version changed.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to run, test and send a change.
- [SECURITY.md](SECURITY.md): how to report a security problem.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the parts fit together.
- [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md): credits and licenses.

## Credits

Tweak facts come from Chris Titus Tech's WinUtil (MIT) and optimizerDuck (GPL-3.0). Supercharger uses facts from them and includes no code or art from optimizerDuck. The app bundles the Archivo and Azeret Mono fonts under the SIL Open Font License 1.1.

## License

Apache License 2.0, see [LICENSE](LICENSE).
