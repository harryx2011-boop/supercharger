# Changelog

All notable changes to Supercharger (called Supercharge until 2026-11-07). The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions are `MAJOR.MINOR.BUILD`: BUILD goes up by 1 with every release, and what a release contains is said here, not in the number. Releases from 1.0.0 onward are on the GitHub Releases page. Versions before 1.0.0 were private development builds.

## [1.0.1] - 2026-12-21

The interface from the 0.5.0 beta is back, on top of the 1.0.0 service.

### Changed

- The app uses the 0.5.0-beta.1 interface again: the tab bar, the Tweaks library with cards and a steps panel, the Customize and Task manager tabs, and the Geist fonts. The nine-place Ledger interface from 1.0.0 is removed.
- The browser sign-in for Claude and ChatGPT is still marked unofficial.
- Versions are `MAJOR.MINOR.BUILD` from this release on.

### Kept from 1.0.0

- The service, command-line tool, MCP server, tweak catalog and every fix to them.
- The strict Content-Security-Policy, the Windows prompt for Expert changes and the service pipe locked to the installing user.
- The move of old `Supercharge` data folders to `Supercharger` on first run, with the old data kept.

## [1.0.0] - 2026-12-15

First public release. Supercharger is now open source under the Apache License 2.0. The app has the Ledger look with nine places, and the unsigned installer is on the Releases page.

### Added

- A new app shell: a rail of nine places (Dashboard, Optimize, Memory, Storage, Apps, GPU, Diagnose, Safety, AI) in place of the 13 tabs, a place registry that still accepts the old tab ids, Ledger design tokens, and bundled Archivo and Azeret Mono fonts.
- Ledger parts in `app/src/ui/`: Button, Row, TabsWithCount, RiskFilter, SearchField, RowSkeleton, Notice, Section, Switch, ApplyBar and RunStages.
- Optimize: tabs with counts, search, a risk filter, an Expert switch for high-risk tweaks, and one Apply bar. The 19 Windows settings rows join the same queue, and tweak history lives in Optimize.
- Storage: a card with a dot bar, one action with a preview of what it clears, and ruled lists for biggest folders, duplicates and moving to another drive. A clear run shows its stages.
- Dashboard, Memory and Apps rebuilt in the same look. Analytics is now the History section of Dashboard, with an area chart for the last 24 hours. Scheduled-task columns are named.
- `ai_sign_in_cancel`: a Rust command that stops a browser sign-in that is waiting.
- A cost line on the SysMain tweak about memory compression.
- `runPlan` takes an optional progress callback.
- Tests for the Apply hook failure paths, the Undo all reply, and the Task Manager task and service helpers.
- Open-source project files: README, CONTRIBUTING, SECURITY, architecture notes, third-party notices, the Apache 2.0 license and CI workflows.

### Changed

- The source code is public under the Apache License 2.0.
- The data folders are now `Supercharger`: `%ProgramData%\Supercharger`, `%LOCALAPPDATA%\Supercharger`, `%APPDATA%\Supercharger` and `HKLM\SOFTWARE\Supercharger`. The service installer and the app move old `Supercharge` folders and files on first run, so old undo history, profiles, vault and settings are kept. Old HKLM key and folder are read as a fallback.
- The webview runs with a strict Content-Security-Policy.
- Claude subscription sign-in is marked `unofficial` and the API key is the default choice in Accounts.
- The installer records the signed-in user's SID for the service pipe, not the elevated process's SID.
- The old Tweaks, Customize and Storage screens are removed; their work moved into Optimize and Storage.
- App fonts are Archivo and Azeret Mono. The Supercharger Dot, Switzer and Commit Mono faces added in 0.5.0-beta.2 are not used by the new shell.
- The AI tab uses the Robot icon instead of a sparkle. Library headings are real headings, and a card's category and Expert label sit under its title.

### Fixed

- The built-in AI now asks you before every Recycle Bin call, at any level, and a no stops it. Before, it could send your folders to the Recycle Bin without asking once Storage was set to Clean.
- The elevated tools refuse a result file when any folder above it is a junction or link, not only its direct folder, and the process and startup tools make that file before they act, so a change is never made without a report.
- The 12 scheduled-task tweaks no longer read "Can't read" without admin rights. Tasks are read with `schtasks /Query /XML` (one process per refresh, about 0.3 s) instead of a registry key a normal user cannot open.
- The Safety list no longer lists a restore point that Windows skipped as "made".
- A benchmark that throws no longer leaves the Apply bar on "Applying"; the change runs without the before/after if measuring fails first, and the list always reloads.
- A tweak whose put-back fails after a failed write now says so and keeps an undo record for the half-written setting; a batch is listed before the first write so a crash mid-batch can still be reverted.
- One stale record in the undo log no longer hides its whole batch from History and Undo all; undo files are written to a temp file and renamed.
- Mouse acceleration, the Sticky, Filter and Toggle Keys pop-ups, scrollbars, Num Lock and "end tasks automatically" now say "Needs sign-out"; the Xbox services cost line names controllers and accessories.
- A GPU write whose offset cannot be read back is reported as a mismatch, not as a proven zero.
- A move that could not link the old folder back says the data moved and to use Move back.
- A release build starts the elevated helper only from the installed Supercharger folder; ending or changing a process after the Windows prompt is refused if the process id now belongs to another program.
- Recycling or compressing a folder by a path with `..`, forward slashes or a trailing dot can no longer reach a system folder or a whole drive; the path is resolved by Windows before the check.
- Clean junk and CompactOS create their result file before they start, so a result file that cannot be made stops the change instead of leaving it unreported.
- An agent's `tweaks_apply` call that names an Expert tweak now needs the Windows prompt and a High-integrity approver for that one call; the gate never fired before because no tool was marked Expert. Ordinary tweaks stay one click.
- The profile switch "Pauses the memory cleaner" is now "Skips the Optimize run when it turns on", and the Save summary says the same: it only stops the one Optimize run a Surge profile starts, because there is no scheduled cleaner.
- A profile that skips the Optimize run no longer gets the automatic Optimize a Surge profile asks for, and a profile with "Stutter recorder: sensitive" now marks a hang after 1 s instead of 2 s.
- Undo all in Optimize reads the service's reply through one tested function, so a failed or declined undo shows its words and never reads as success.
- `cn()` kept a text colour and dropped a type-rung size such as `text-14`, so buttons drew at 16 px.
- Font licence files now carry the upstream OFL texts.

## [0.5.0-beta.2] - 2026-11-19

Private development build.

### Added

- A sidebar that opens wide with icon and name, collapses to icons with a button or Ctrl+B, and remembers the choice.
- A risk level on every catalog entry and on every card.
- Fonts Supercharger Dot, Switzer and Commit Mono in place of Geist.

### Fixed

- A scheduled task the PC lacks is skipped like a missing service, instead of failing the whole tweak.
- Autologger keys the PC lacks are skipped, not created, and no longer make `autologgers-off` read as On.
- `svc-telemetry-extra-off` is hidden on a PC with neither of its services.
- The lean services change line reads "Automatic to Manual", not "Manual to Manual".
- `copilot-off` is listed on Windows 10 21H2 and later (`minBuild` 19044, was 22000).
- The library grid drops the picked card when a filter hides it.

## [0.5.0-beta.1] - 2026-11-18

Private development build.

### Added

- Library facts from optimizerDuck joined to catalog entries by `odKey`, plus an `od_sync` parser, a merge check against the live system, a live watcher and a `useOdSync` hook.
- Ported tweaks: telemetry, error reporting, ads, location, Cortana and content, Recall, Click to Do and Copilot per account, ten boot-time event loggers, and a fast-response power plan.
- Faceplate design tokens, tweak cards, a steps panel with the steps in words on every library row, and a phone tab bar under 760 px.
- An install script for test builds.

### Fixed

- Four medium and four low findings from code reviews of the v0.5 sync and the junk cache.

## [0.4.1] - 2026-11-18

Private development build.

### Fixed

- The dashboard health poll no longer walks the disk every 10 seconds, which caused a CPU spike.

## [0.4.0] - 2026-11-16

Private development build. Folds the missing parts of optimizerDuck into Supercharger.

### Added

- A tweak's `when` condition (GPU, Windows build) hides tweaks a PC does not fit; vendor GPU tweaks and a lean services list.
- A Customize tab with 19 live Windows settings that read and write both ways.
- A Scheduled tasks panel in the Task manager, with an elevated `task-set` tool that runs, ends, enables, disables, deletes (with a backup) and restores.
- A Store app remover with Safe, Caution and Leave-on tags, removal for this account only, and an 8 second undo.
- Junk cleanup for thumbnail caches, app crash dumps and system crash reports.

## [0.3.0] - 2026-11-09

Private development build.

### Added

- Why-is-it-slow: culprits first, then detectors for hang stutters, slow boots, overheating and memory leaks, with Diagnose, Checkup and Safety screens.
- Profiles that switch when a game or an AI tool starts, and a services manager.
- `supercharge-mcp`, which serves the tools to coding agents within levels the user sets.
- Upkeep: a tray icon, toasts, a periodic checkup and a driver check.
- A built-in AI chat with Claude and ChatGPT sign-in, with a confirm step before it changes another app's settings and a view of the tool, program and full arguments before Allow.

### Changed

- One shared `program_data()` replaces the copies in the CLI and the app.
- The app stops polling while its window is hidden in the tray.

### Fixed

- Findings from the UI and Rust reviews, including backing off for an hour after a failed save, keeping every config backup, and keeping the chat and big-folder moves across tab switches.

## [0.2.0] - 2026-11-08

Private development build. The product is renamed Supercharger (2026-11-07).

### Added

- A Task Manager tab: process actions, startup apps, network by process and boot times.
- Working Tweaks and Storage screens, a CUDA tab, GPU stress test and auto-tune, and PC health on the dashboard.
- The tweaks library crate: a compiled catalog, an undo log and a restore point.
- Junk cleaning from a fixed catalog, CompactOS, a duplicate finder, and scheduling-latency and CPU benchmarks.

### Fixed

- Blockers and important findings from the UI and Rust reviews.

## [0.1.0] - 2026-11-07

Private development build. First installer.

### Added

- An elevated service with a named pipe locked to the installing user, and a CLI client.
- Memory rules and memory cleaners.
- An app shell with a thermostat dial, live data, an Analytics tab, and a V/F curve editor.
- GPU clock and power writes through NVML, applied by the service behind a High-integrity client check.
