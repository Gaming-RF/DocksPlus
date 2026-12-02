# DockPlus — agent guide

One app = 8 modules (dock, island, widgets, files, tiles, unlock, clipboard, menubar) on macOS, GNOME and COSMIC.
All logic/state in a Rust core; Swift (macOS), GJS/TS (GNOME) and libcosmic (COSMIC) shells only draw and capture input.

**Start here:** `docs/STATUS.md` (phase, next tasks) → `docs/MAP.md` (every file + purpose).
Read only the plan file for the module you touch: `docs/plan/<module>.md`.

## Find things
| Want | Look in |
|---|---|
| Anything about module X | `fd X` · `docs/plan/X.md` |
| Lists (widgets, menu items, tabs, tile actions, providers, presets, icons) | `catalog/*.toml` — data, not code |
| API command / query / event | `api/dockplus.api.toml` (never read `gen/`) |
| Shared object (timer, note…) | `core/dp-core/src/objects/<name>.rs` |
| Data provider | `core/dp-providers/src/<name>.rs` (phase 2+) |
| Spacing, radii, spring, sizes | `design/tokens.json` |
| GNOME shell code | `gnome/extension/src/modules/<module>/` · `gnome/AGENTS.md` |
| macOS code | `macos/Modules/<Module>/` · `macos/AGENTS.md` |
| COSMIC code | `cosmic/applet/src/` · `cosmic/AGENTS.md` · `docs/plan/cosmic.md` |
| Rust crates | `core/AGENTS.md` |
| Why a choice was made | `docs/adr/` |

## Commands (`just` is in ~/.cargo/bin; all commands live in `justfile`)
`just build` · `just test` · `just lint` · `just gen` · `just map` · `just ext` · `just e2e` · `just cosmic` · `just cosmic-smoke` · `just cli timer start 5m Tea`

## Rules
- One name per module everywhere; file names unique (no `mod.rs`, `index.ts`).
- First line of every file says what it does (`//!`, `//`, `#`); `just map` builds MAP.md from it.
- Files ≲300 lines. Split before growing.
- Change `api/dockplus.api.toml` → update `core/dp-core/src/api.rs` → `just gen`. `gen/` is generated, committed, never hand-edited.
- New list entries go in `catalog/`; code loops over the catalog.
- Developer/sensor providers are read-only. No network calls except user-configured ones + lyrics.
- Original name, icons, copy: never reuse ZincWolf names or assets.
- Before finishing: `just lint && just test` (`just e2e` if you touched gnome/ or the daemon; `just cosmic-lint cosmic-smoke` if you touched cosmic/ or dp-client); update STATUS.md.
- Commits: conventional (`feat:`, `fix:`…), no AI co-author trailers.
