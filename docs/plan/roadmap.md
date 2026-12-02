# Roadmap, testing, distribution, risks

Nine phases, ~36 weeks, one developer + coding agent. Each phase ships on both platforms before the next.

| # | Phase | Wks | Gate |
|---|---|---|---|
| 1 | Foundation: core crates, store, bus, settings, UniFFI, dockplusd, empty app + extension + COSMIC applet, tokens, CI, Unlock spike | 3 | CLI timer appears + counts in Mac test window, GNOME top bar and COSMIC panel; Unlock spike verdict written |
| 2 | MenuBar + Clipboard | 4 | see menubar.md, clipboard.md |
| 3 | Island | 4 | see island.md |
| 4 | Dock | 5 | see dock.md |
| 5 | Tiles | 3 | see tiles.md |
| 6 | Widgets | 5 | see widgets.md |
| 7 | Files | 6 | see files.md |
| 8 | Unlock | 3 | see unlock.md |
| 9 | Polish + release: presets, first run, a11y, l10n scaffold, signing, Sparkle, EGO, Flathub | 3 | clean install → working setup < 2 min |

## Testing
- Core: unit tests per crate; property tests for timers and rename planning; provider fixtures from real machines.
- Mac: XCTest stores, XCUITest Settings + Files, widget snapshots in all appearances × sizes.
- GNOME: nested headless gnome-shell in CI; gtk4 test harness for apps.
- Perf: CI job measures idle CPU + memory against budgets; fails when exceeded.
- Manual matrix: macOS 14/15/26 (notch + non-notch); Ubuntu 24.04, 26.04, Fedora 41+, Axon-OS; Pop!_OS COSMIC; single/multi-monitor; light/dark.

## Distribution
| Platform | Channel | Notes |
|---|---|---|
| macOS | Developer ID + notarized DMG, Sparkle 2 | no App Store (AX, event taps, Dock control, helper) |
| Linux extension | extensions.gnome.org | keep small and readable |
| Linux apps + daemon | Flatpak + .deb + .rpm | daemon needs host access |
| Axon-OS | preinstalled, Everyday preset | first-party testbed |

## Risks
| Risk | Mitigation |
|---|---|
| Lock-screen typing blocked on macOS 26+ | spike in phase 1; drop Mac Unlock; Linux keeps Howdy |
| MediaRemote locked down | provider interface; AppleScript fallback |
| GNOME API breaks each release | thin extension; test against GNOME beta |
| WidgetKit refresh budget | measure early; promise only what's real |
| AI-tool formats change | one adapter per tool, version checks, show "unknown" |
| Scope | phase gates; each phase a usable beta |
| Too close to ZincWolf | original name, icons, copy, visuals |
| libcosmic API churn (git-only) | pinned rev; bump deliberately with smoke test |
| COSMIC withholds protocols (toplevel mgmt, data control) | spike per module; Tiles not on COSMIC v1 |
| Battery drain | providers sleep unwatched; CI budgets |
