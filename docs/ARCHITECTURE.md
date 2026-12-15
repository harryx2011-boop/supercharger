# Architecture

Supercharger has two sides: an unelevated app that the user sees, and an elevated Windows service that makes the changes that need admin rights.

```
+---------------------+     commands      +---------------------------+
|  Supercharger app   | <---------------> |  supercharge-app (Rust)   |
|  (React UI, Tauri)  |                   |  in the user's session    |
+---------------------+                   +---------------------------+
                                              |  named pipe (installing
                                              |  user's SID only)
                                              v
                                    +---------------------------+
                                    | supercharge-service       |
                                    | LocalSystem / admin       |
                                    | sampler, cleaners, tweaks |
                                    +---------------------------+
                                              ^
                                              | named pipe
                      +-----------------------+-----------------------+
                      |                                               |
            +-------------------+                         +-------------------+
            | supercharge-cli   |                         | built-in AI       |
            | elevated tools    | <---------------------- | tool calls        |
            +-------------------+   approval + UAC        +-------------------+
                      ^
                      | same tool registry
            +-------------------+
            | supercharge-mcp   |  coding agents (Claude Code, Codex, Gemini)
            +-------------------+
```

## Parts

| Part | Path | Role |
| --- | --- | --- |
| Desktop app UI | `app/src/` | React 19, TypeScript, Vite, Tailwind 4 and shadcn with Radix. Nine places: Dashboard, Optimize, Memory, Storage, Apps, GPU, Diagnose, Safety, AI. |
| App Rust side | `app/src-tauri/` | Tauri 2 commands, window, tray, toasts, AI, undo/restore glue, sample data fallback. |
| Core | `crates/core/` | Shared rules: tweak, cleaner, sensor and profile registries, memory rules, and the tool list (`TOOLS`). |
| Tweaks | `crates/tweaks/` | The catalog (`catalog/*.json`), detect, apply and revert, the undo log, restore points and Windows helpers. |
| Service | `crates/service/` | `supercharge-service.exe`: runs as local admin, samples the system, runs cleaners and tweaks, serves the named pipe. |
| CLI | `crates/cli/` | `supercharge-cli.exe`: the pipe client. Also runs single tools in an elevated process for the UAC path. |
| MCP | `crates/mcp/` | `supercharge-mcp.exe`: a stdio MCP server that exposes the tool registry to coding agents. |

## Trust boundaries

- **Service pipe.** The service listens on a named pipe that accepts only the account that installed Supercharger. The installer records that user's SID, not the elevated process's SID.
- **Elevated tools.** In a release build the app starts the elevated CLI only from its install folder (`C:\Program Files\Supercharger`). The installer refuses any other folder so that a normal user cannot replace an executable that later runs as admin.
- **Approvals.** Tool calls are grouped by level (Look, Tune, Clean, Expert). Expert calls need a High-integrity approver, and the app shows the call and its arguments before it asks for Allow.
- **Result files.** Elevated tools write their report through a result file that is checked against links and junctions. A change is never reported as done without its result.
- **Webview.** The app webview has a strict Content-Security-Policy (`app/src-tauri/tauri.conf.json`).
- **AI credentials.** API keys and sign-in sessions are stored locally in the app data folder, encrypted with Windows DPAPI. Claude subscription sign-in is marked unofficial; the API key path is the default.

## Tweak catalog and undo

Each catalog entry describes one change:

- `what`: one plain sentence about the change.
- `source`: documentation link.
- `credit`: origin of the fact, such as WinUtil or optimizerDuck.
- `evidence`: `proven` or `unproven`.
- `risk`: `low`, `medium`, `high` or `expert`.
- `actions`: the exact registry writes, services, tasks and settings.
- `when`: optional conditions, such as a Windows build or GPU vendor.

Applying a batch first writes a restore point, then records the old values in an undo batch, then applies each change. Revert reads the undo log. A failed change reports its result and keeps a record when a half-written setting can still be reverted.

## Data locations

- `%ProgramData%\Supercharger`: service data and undo records.
- `%LOCALAPPDATA%\Supercharger`: caches and app-local state.
- `%APPDATA%\Supercharger`: user settings, AI sessions and vault files.
- `HKLM\SOFTWARE\Supercharger`: service and install settings.

The installer and the app move old `Supercharge` folders on first run and keep their contents.

## AI and agents

The built-in AI and the MCP server use the same tool registry and approval rules. The built-in AI can use a Claude or ChatGPT subscription, or an API key. The helper process for a tool call runs unelevated unless the call needs admin rights, in which case the app asks for UAC.

## Build and test

- `npm run tauri dev` in `app/` builds the release binaries for the service, CLI and MCP, starts Vite, and launches the app.
- `npm run tauri build` builds the NSIS installer. The config bundles `supercharge-service.exe`, `supercharge-cli.exe` and `supercharge-mcp.exe` into `bin/` under the install folder.
- Rust tests run from an unelevated shell. `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `npx tsc --noEmit` and `npm test` cover the workspace.
