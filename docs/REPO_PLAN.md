# DockPlus repo plan

Goal: any file can be found in one step, and an agent only has to read what the task touches.

## 1. Rules (the parts that save tokens)

1. **One name per module, used everywhere.** `dock island widgets files tiles unlock clipboard menubar`.
   Each module has the same path pattern on every layer, so `fd clipboard` lists all of its files.
2. **Catalogs are data, not code.** The 47 dock widgets, 56 desktop widgets, 33 menu items, 17 island tabs,
   42 tile actions, providers, presets and icon names are TOML tables in `catalog/`. An agent reads one
   table instead of scanning code, and the UI code loops over it.
3. **One contract, generated outward.** Commands, queries and events are defined once in `api/dockplus.api.toml`.
   A generator writes the Rust traits, UniFFI Swift, D-Bus XML and TS types into `gen/` folders. Nobody edits or reads `gen/`.
4. **Small, uniquely named files.** About 300 lines at most, about 15 files per folder. No `mod.rs` or `index.ts`:
   use `clipboard.rs` or `clipboard.ts`, so a filename alone says where you are.
5. **One-line header in every file.** For example `//! Clipboard: secret detection (cards, tokens, OTPs)`.
   `just map` gathers these lines into `docs/MAP.md`, the file index agents read instead of `ls -R`.
6. **Layered agent docs.** A root `AGENTS.md` (80 lines or fewer) gives the map, the commands and the rules.
   `core/`, `macos/` and `gnome/` each get their own `AGENTS.md` (40 lines or fewer), read only when working there.
   `CLAUDE.md` is a symlink to `AGENTS.md`.
7. **The plan is split by module.** `docs/plan/clipboard.md` holds only Clipboard, so a Clipboard task never loads the other 7 modules.
8. **Noise is ignored.** `.ignore` (rg/fd) and `.claudeignore` cover `gen/ target/ build/ node_modules/ *.lock *.xcodeproj/
   tests/fixtures/**/*.bin`. The Xcode project is generated from `macos/project.yml` (XcodeGen), so no pbxproj is ever read.
9. **`justfile` is the only command list.** Build, test, lint, gen and map recipes for both platforms live there, so agents never explore build systems.
10. **`docs/STATUS.md` is the starting point.** It names the current phase, the gate, the next 3 tasks and known breakages, in 30 lines or fewer.

## 2. Tree

```
DockPlus/
  AGENTS.md  CLAUDE.md->AGENTS.md  justfile  .ignore  .claudeignore  Cargo.toml (workspace)
  api/
    dockplus.api.toml          commands/queries/events, the single contract
  catalog/                     data tables (source of truth for lists)
    modules.toml               8 modules: providers, permissions, default on/off
    widgets.toml               every widget: id, group, surfaces[dock|desk|island|menubar], sizes, provider
    menubar.toml  island-tabs.toml  tiles-actions.toml (+ default keys)
    providers.toml             interval, mac source, linux source
    icons.toml                 SF Symbol <-> Adwaita name
    presets/everyday.json developer.json designer.json student.json minimal.json sysmon.json
  design/
    tokens.json                spacing, radii, spring, type -> gen/ Swift + CSS
  core/                        Rust; crates prefixed dp-
    AGENTS.md
    dp-core/src/               store.rs bus.rs settings.rs presets.rs ring.rs
      objects/                 timer.rs stopwatch.rs pomodoro.rs note.rs todo.rs shelf.rs
                               clip.rs pinboard.rs colour.rs countdown.rs keep_awake.rs layout.rs
    dp-providers/src/          sched.rs + one file per provider: cpu.rs gpu.rs disk.rs net.rs sensors.rs
                               battery.rs wifi.rs media.rs calendar.rs screentime.rs git.rs github.rs
                               docker.rs devservers.rs endpoints.rs backups.rs ...
      ai_usage/                claude_code.rs codex.rs gemini_cli.rs opencode.rs copilot_cli.rs droid.rs
    dp-clipboard/              search, transforms, secret detection, retention
    dp-tiles/                  pure geometry: action -> rect, cycles, grid, layouts (unit-testable)
    dp-files/                  walk, size cache, dupes, rename planner, op queue + undo, remote/
    dp-unlock/                 policy only: lockout, liveness thresholds, template crypto
    dp-ffi/                    UniFFI exports (thin)
    dp-daemon/                 dockplusd, zbus (thin)
    dp-codegen/                api + tokens + catalog -> gen/
  macos/
    AGENTS.md  project.yml (XcodeGen)
    App/                       DockPlusApp.swift, AppDelegate, permissions, Sparkle
    Shared/                    CoreStore.swift, Glass.swift, Spring.swift, gen/ (bindings, tokens)
    Modules/
      Dock/ Island/ MenuBar/ Tiles/ Clipboard/ Files/ Unlock/ Settings/
        <Module>Panel.swift, <Module>Store.swift, Views/...
    Widgets/                   one view per widget, named by id: NowPlayingWidget.swift ...
      (shared by Dock tiles, WidgetKit and Island, so a widget has one place)
    WidgetsExtension/          WidgetKit appex: providers + intents only
    UnlockHelper/
  gnome/
    AGENTS.md
    extension/                 TS -> esbuild; metadata.json
      src/extension.ts  core-proxy.ts  glass.ts  spring.ts  gen/
      src/modules/dock/ island/ menubar/ tiles/ clipboard/ widgets/ unlock/
      src/widgets/             one file per widget id: now-playing.ts ...
    files-app/                 gtk4-rs (dockplus-files)
    settings-app/              gtk4-rs (dockplus-settings)
  packaging/macos/ deb/ rpm/ flatpak/ ego/
  scripts/                     map.sh, perf-budget.sh, nested-shell-test.sh
  tests/fixtures/              recorded provider outputs (large binaries ignored)
  docs/
    STATUS.md  MAP.md (generated)  REPO_PLAN.md
    plan/overview.md architecture.md core.md design.md perf-privacy.md roadmap.md
         dock.md island.md widgets.md files.md tiles.md unlock.md clipboard.md menubar.md
    adr/0001-license.md ...    one decision per file, 20 lines or fewer
```

## 3. Finding things (put this table in root AGENTS.md)

| Want | Look in |
|---|---|
| Anything about module X | `fd X`, or `docs/plan/X.md` first |
| A widget's list, sizes, surfaces | `catalog/widgets.toml` |
| A widget's view | `macos/Widgets/<Id>Widget.swift`, `gnome/extension/src/widgets/<id>.ts` |
| Shared object (timer, note...) | `core/dp-core/src/objects/<name>.rs` |
| A data source | `core/dp-providers/src/<name>.rs` |
| API command/event | `api/dockplus.api.toml` (never `gen/`) |
| Colours, radii, spring | `design/tokens.json` |
| What to do next | `docs/STATUS.md` |
| Every file + purpose | `docs/MAP.md` |

## 4. Why logic sits in Rust crates per module

Clipboard search, tile geometry, the files engine and unlock policy are pure Rust with unit tests.
The Swift and GJS shells only draw and capture input, so a logic bug is fixed once, in one small file,
without reading two UI codebases. It also keeps the GNOME extension small for EGO review and each
6-month API break.

## 5. Setup order (Phase 1, day 1)

1. `git init`, workspace `Cargo.toml`, `.ignore`, `.claudeignore`, `justfile`.
2. Split the master plan into `docs/plan/*.md`, then write `STATUS.md`.
3. Root and area `AGENTS.md`.
4. `catalog/*.toml` filled from the plan tables (they're already written as tables).
5. `api/dockplus.api.toml` with timer.* only, plus `dp-codegen`, then `just gen`.
6. `scripts/map.sh` plus a CI check that fails when a file lacks a header line or `MAP.md` is out of date.
