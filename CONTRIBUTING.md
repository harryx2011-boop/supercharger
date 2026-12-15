# Contributing to Supercharger

Thanks for helping. This page covers how to run Supercharger from source, test a change, and cut a release.

## Layout

| Folder | What is in it |
| --- | --- |
| `app/` | The desktop app: React 19 and TypeScript (Vite) in `src/`, Tauri 2 in `src-tauri/`. |
| `crates/core` | Shared rules: tweak, cleaner, sensor and profile registries, memory rules, the tool list. |
| `crates/tweaks` | The tweak catalog (`catalog/*.json`), detect, apply and revert, the undo log, restore points. |
| `crates/service` | `supercharge-service`: the elevated engine, samplers, cleaners, named-pipe server. |
| `crates/cli` | `supercharge-cli`: the pipe client and the elevated tool runner. |
| `crates/mcp` | `supercharge-mcp`: the stdio MCP server for coding agents. |
| `scripts/` | `install-elevated.ps1` and `cpu-sample.ps1`. |
| `.github/workflows/` | `ci.yml` checks every push; `release.yml` builds an installer for a version tag. |

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before a change that touches the service, the pipe or the tool registry.

## Run from source

You need Windows 10 or 11 (64-bit), Rust stable 1.85 or newer, Node.js 22.12 or newer, and the Visual Studio C++ build tools with the Windows SDK.

```
cd app
npm ci
npm run tauri dev
```

`npm run tauri dev` first builds the release service, CLI and MCP binaries, then starts Vite on port 1420 and opens the app. `npm run dev` alone opens the UI in a browser; every call answers with sample data marked "sample" (`src/lib/api/call.ts`).

Changes that need admin rights go through the elevated service. Install a build to test them.

To build the installer, run `npm run tauri build` in `app/`. It writes an NSIS setup to `target/release/bundle/nsis/`. The installer accepts only `C:\Program Files\Supercharger` (`app/src-tauri/windows/hooks.nsh`).

## Test a change

| What | Where | Command |
| --- | --- | --- |
| Rust tests | repository root | `cargo test --workspace` |
| Rust lint | repository root | `cargo clippy --workspace --all-targets` |
| Type check | `app/` | `npx tsc --noEmit` |
| Unit tests | `app/` | `npm test` |
| UI build | `app/` | `npm run build` |

Run the Rust tests from an **unelevated** shell. The suite must never write to HKLM or to real services. `tests_run_unelevated` in `crates/tweaks/tests/sys.rs` fails if the shell is elevated. Some tests are marked `#[ignore]` (GPU load, a network request, a real toast); run them with `cargo test -- --ignored` only when you mean to.

The `ci.yml` workflow does not run the Rust tests. GitHub-hosted Windows runners are elevated, and the test suite needs a normal user token. CI runs `clippy`, compiles the tests, and runs the app type check, unit tests and build. Run `cargo test --workspace` locally before you open a pull request.

## Rules for changes

- **Safety first.** A tweak or cleaner must name the exact registry key, service, task or setting it changes. It needs a detect, apply and revert path. The undo log stores the old value.
- **No telemetry.** Do not add analytics, tracking or network calls that run without the user's action.
- **Windows only.** The code uses Windows APIs directly. Keep Windows-specific code out of shared crates where you can.
- **No new elevated path.** New admin work goes through the service and the tool registry, not a new helper that asks for UAC.
- **Tests.** Add or update a test with each fix. Test code must clean up after itself and work from an unelevated shell.
- **Catalog entries.** Keep `what`, `source`, `credit`, `evidence` and `risk` accurate. Add `credit` when the facts come from WinUtil or optimizerDuck. Do not copy GPL code or art from optimizerDuck; facts only.
- **No secrets.** Never commit API keys, tokens, signing keys or personal paths.

## Pull requests

1. Fork the repository and make a branch from `main`.
2. Keep one purpose per pull request. Say what changed and how you tested it.
3. Run the checks above and paste the result in the pull request.
4. By contributing, you agree that your work is licensed under the Apache License 2.0.

For a security problem, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

## Releases

Maintainers cut a release like this:

1. Set the same version in `Cargo.toml` (`[workspace.package]`), `app/src-tauri/Cargo.toml`, `app/package.json`, `app/package-lock.json` and `app/src-tauri/tauri.conf.json`.
2. Move the changes into a new dated section in `CHANGELOG.md`.
3. Commit, then push a tag: `git tag v1.0.1 && git push origin v1.0.1`.
4. `release.yml` builds the installer on a Windows runner and creates a **draft** GitHub release with the setup file attached.
5. Test the installer, then publish the draft release.

The installer is built unsigned. If you fork the repository, the same workflow builds and publishes your fork's own releases.
