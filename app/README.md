# Supercharger app

The desktop app: a React 19 and TypeScript UI in Vite (`src/`) inside a Tauri 2 shell (`src-tauri/`). The repository's `README.md` covers what Supercharger is and how to run the whole thing; this file covers the `app/` folder.

The stack is Tauri 2, React 19, Tailwind 4, shadcn with Radix, Recharts, and Phosphor icons. The theme is dark only.

## Commands

Run from this folder.

| Command | What it does |
| --- | --- |
| `npm ci` | Installs the UI dependencies. |
| `npm run tauri dev` | Builds the release service, CLI and MCP binaries, then starts Vite on port 1420 and the app window. |
| `npm run dev` | Vite alone, in a browser. Every call answers with sample data marked "sample" (`src/lib/api/call.ts`). |
| `npm run build` | `tsc`, then `vite build` into `dist/`. |
| `npm run tauri build` | The NSIS installer, into `../target/release/bundle/nsis/`. |
| `npx tsc --noEmit` | Typecheck only. |
| `npm test` | `vitest run`. |

## UI layout (`src/`)

- `places/`: the nine places the rail opens. `registry.ts` lists them and maps the old 13 tab ids to a place and section. Each place has a `Place.tsx`.
- `shell/`: the rail, the place header and the host that loads a place.
- `ui/`: the Ledger parts (Row, Switch, ApplyBar, TabsWithCount, RunStages and others) that the places share.
- `lib/`: data hooks and helpers. `lib/api/call.ts` is the one way the UI calls Rust, with sample data in a browser.
- `features/`: logic and screens per area.
- `components/`: shared pieces (brand bolt, dial, charts, shadcn `ui/`).
- `assets/fonts/`: Archivo and Azeret Mono, each with its license file.

`src-tauri/src/` holds the commands the UI calls. It talks to the elevated service through the named pipe and does unelevated reads itself. `src-tauri/tauri.conf.json` sets the window (1320 by 860, minimum 960 by 640), the NSIS installer and the three bundled binaries.

See [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) for how the app, service, CLI and MCP server fit together.

## Editor setup

[VS Code](https://code.visualstudio.com/) with the [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) and [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) extensions.
