# macos/ — SwiftUI + AppKit shell (needs a Mac to build)

The Xcode project is generated from `project.yml` with XcodeGen (`just mac`); `*.xcodeproj` is gitignored.
No Xcode or Apple account? `scripts/build-mac-dev.sh` needs only the Command Line Tools (`xcode-select --install`)
and Rust: it builds an unsigned `macos/build/dev/DockPlus.app` without Sparkle, storing data in Application Support.

| Path | Does |
|---|---|
| `App/DockPlusApp.swift` | entry; LSUIElement agent: MenuBarExtra (Timers + module switches), core test window |
| `App/ModuleHost.swift` | starts / stops each `MacModule` from `module.list` / `module.changed`; app delegate |
| `App/SettingsWindow.swift` | Settings: presets + module switches, Dock, Island tabs, Menu Bar items, Widgets look, Clipboard |
| `Shared/KeepAwake.swift` | IOPM no-idle-sleep assertion following the core's `awake.state` |
| `Shared/CoreStore.swift` | opens Rust core in-process (UniFFI), `DPApi`, `call {}`, `events` stream, timers, `now` ticker |
| `Shared/Catalog.swift` | reads the bundled `catalog/*.toml` (Resources/catalog): module names, tab names, icons, tile keys |
| `Shared/HotKey.swift` | Carbon global hotkeys (no permission needed) + catalog key names → key codes |
| `Shared/Ring.swift` | sound when this app owns a finished timer |
| `Shared/gen/` | generated: `Api.swift`, `Tokens.swift` (dp-codegen), `dockplus_core.swift` + FFI header (UniFFI) |
| `Modules/MenuBar/` | Timers menu, module switches, Settings link; CPU / memory items; Uptime, Keep Awake, To-Dos, Stopwatch |
| `Modules/Clipboard/` | pasteboard poll → `clipboard.add`; ⌥⌘V panel with filter pills, pin, forget; paste-back (AX) |
| `Modules/Island/` | panel over the menu bar centre / notch; Home, Timer, Shelf, Clipboard, Notes, Colour, Keep Awake, Downloads, Stats |
| `Modules/Dock/` | edge panel: pinned / running / recent apps, folder stacks, widget + tool tiles, drag to reorder; hides the system Dock |
| `Modules/Tiles/` | ⌃⌥ + catalog keys → `tiles.place` → AX move/resize of the focused window |
| `Modules/Widgets/` | desktop-level cards drawing `widgets.faces`; gallery, drag to move, sizes |
| `Modules/Files/` | file manager window: places, table, search, new folder, rename, trash + undo |
| `WidgetsExtension/`, `UnlockHelper/` | later: WidgetKit (needs Xcode + signing), Face Unlock (spike) |

## Rules
- Swift types from the API are `DP`-prefixed (`DPTimer`) to avoid clashes (`Foundation.Timer`).
- Core events arrive on a Rust thread → hop to `@MainActor` (see `Listener` in CoreStore).
- Count down with `Text(timerInterval:)` inside windows. The MenuBarExtra *label* cannot draw it (the item collapses
  to nothing): it shows a plain string ticked by `CoreStore.now`, which runs only while a timer runs.
- Views observe `CoreStore.shared` with `@ObservedObject`; MenuBarExtra content did not redraw from `@EnvironmentObject`.
- Modules read the core through `CoreStore.shared.call { }` and react to `CoreStore.shared.events`; no module keeps
  state the core already has.
- Accessibility (Tiles, clipboard paste-back): launch with `open` (from SSH a direct exec makes sshd the asking app).
  Dev builds are signed ad-hoc with a bundle-id designated requirement so the grant survives rebuilds.
- Database lives in the App Group container so WidgetKit can read it. The group id comes from Info.plist `DPAppGroup`
  (team-prefixed, same as the entitlement): asking for an unentitled group blocks on a macOS 15 consent prompt.
- Status: CI (`macos` job, macos-15) builds the core, generates the project and compiles the app unsigned on every push.
  2026-12-05, macOS 15.8 VM (Intel, no Xcode), all by hand on screen: Timers menu; module switches; CPU / memory
  items (live); island pill → hover panel → start a timer → pill counts down; dock seeded from the macOS Dock, system
  Dock hidden, click opens an app with a running dot, magnify; widgets gallery → 3 cards, drag saves x/y; clipboard
  captures, ⌥⌘V search + Return puts it back, a ConcealedType copy is not kept; Files lists home.
  Tiles: 25 shortcuts register and reach the module; the AX move itself waits for an Accessibility grant on this build.
  Second pass, same VM: Settings opens on first run, a preset applies (Designer: dock tool tiles + island tabs); island
  Shelf, Clipboard, Colour Picker, Keep Awake (IOPM assertion seen in `pmset -g assertions`), Downloads, Stats (live).
  Clipboard filter pills (Tab) and ⌘P pin work. Not tried yet: Mirror (VM has no camera), dock drag-reorder.
  Not run yet: paste-back ⌘V, Ring sound, Sparkle, signing / notarizing (`release-mac.sh`).
