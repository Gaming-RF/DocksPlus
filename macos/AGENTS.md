# macos/ — SwiftUI + AppKit shell (needs a Mac to build)

The Xcode project is generated from `project.yml` with XcodeGen (`just mac`); `*.xcodeproj` is gitignored.

| Path | Does |
|---|---|
| `App/DockPlusApp.swift` | entry; LSUIElement agent with MenuBarExtra + core test window |
| `Shared/CoreStore.swift` | opens Rust core in-process (UniFFI), `DPApi`, publishes state, maps `DPEvent` |
| `Shared/Ring.swift` | sound when this app owns a finished timer |
| `Shared/gen/` | generated: `Api.swift`, `Tokens.swift` (dp-codegen), `dockplus_core.swift` + FFI header (UniFFI) |
| `Modules/<Module>/` | one folder per module (`MenuBar`, later `Dock`, `Island`…) |
| `Widgets/`, `WidgetsExtension/`, `UnlockHelper/` | later phases |

## Rules
- Swift types from the API are `DP`-prefixed (`DPTimer`) to avoid clashes (`Foundation.Timer`).
- Core events arrive on a Rust thread → hop to `@MainActor` (see `Listener` in CoreStore).
- Count down with `Text(timerInterval:)`, not per-second state updates.
- Database lives in the App Group container so WidgetKit can read it.
- Status: CI (`macos` job, macos-15) builds the core, generates the project and compiles the app unsigned on every push.
  Never run by hand yet: launching it, the menu bar, and signing / notarizing (`scripts/release-mac.sh`) need a real Mac.
