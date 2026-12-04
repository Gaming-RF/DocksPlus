# macos/ — SwiftUI + AppKit shell (needs a Mac to build)

The Xcode project is generated from `project.yml` with XcodeGen (`just mac`); `*.xcodeproj` is gitignored.
No Xcode or Apple account? `scripts/build-mac-dev.sh` needs only the Command Line Tools (`xcode-select --install`)
and Rust: it builds an unsigned `macos/build/dev/DockPlus.app` without Sparkle, storing data in Application Support.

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
- Count down with `Text(timerInterval:)` inside windows. The MenuBarExtra *label* cannot draw it (the item collapses
  to nothing): it shows a plain string ticked by `CoreStore.now`, which runs only while a timer runs.
- Views observe `CoreStore.shared` with `@ObservedObject`; MenuBarExtra content did not redraw from `@EnvironmentObject`.
- Database lives in the App Group container so WidgetKit can read it. The group id comes from Info.plist `DPAppGroup`
  (team-prefixed, same as the entitlement): asking for an unentitled group blocks on a macOS 15 consent prompt.
- Status: CI (`macos` job, macos-15) builds the core, generates the project and compiles the app unsigned on every push.
  2026-12-04, macOS 15.8 VM (Intel, no Xcode): the dev build launches; the Timers menu starts, counts down in the
  menu bar, pauses, cancels and clears. Not run yet: the Ring sound, Sparkle, signing / notarizing (`release-mac.sh`).
