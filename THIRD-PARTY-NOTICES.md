# Third-party notices

Supercharger is licensed under the Apache License 2.0 (see [LICENSE](LICENSE)). It uses or adapts the following third-party work. Each item keeps its own license.

## WinUtil

Some tweak facts in `crates/tweaks/catalog/` adapt entries from Chris Titus Tech's WinUtil (https://github.com/ChrisTitusTech/winutil).

- License: MIT
- Copyright: 2022 CT Tech Group LLC
- License text: [crates/tweaks/catalog/WINUTIL-LICENSE](crates/tweaks/catalog/WINUTIL-LICENSE)

## optimizerDuck

Some tweak facts, catalog structure and app workflows follow optimizerDuck (https://github.com/optimizerduck).

- License: GPL-3.0
- Supercharger uses facts and behavior as a reference only. No optimizerDuck source code, artwork or other copyrighted material is included in this repository.
- Catalog entries that use optimizerDuck facts say so in their `credit` field.

## Fonts (npm packages `@fontsource-variable/geist` and `@fontsource-variable/geist-mono`)

- **Geist**: Copyright 2024 The Geist Project Authors (https://github.com/vercel/geist-font) Geist-Italic[wght].ttf: Copyright 2024 The Geist Project Authors (https://github.com/vercel/geist-font). Licensed under the SIL Open Font License, Version 1.1. License text: `docs/licenses/geist-OFL.txt`.
- **Geist Mono**: Copyright 2024 The Geist Project Authors (https://github.com/vercel/geist-font.git) GeistMono-Italic[wght].ttf: Copyright 2024 The Geist Project Authors (https://github.com/vercel/geist-font.git). Licensed under the SIL Open Font License, Version 1.1. License text: `docs/licenses/geist-mono-OFL.txt`.

The fonts are bundled with the app. Nothing is loaded from the network.

## Library dependencies

Rust crates are listed in `Cargo.lock` and npm packages in `app/package-lock.json`. Each is used under its own license. The main UI dependencies are React (MIT), Tauri (Apache-2.0 or MIT), Tailwind CSS (MIT), Radix UI (MIT), shadcn/ui (MIT), Recharts (MIT), Motion (MIT) and Phosphor Icons (MIT).
