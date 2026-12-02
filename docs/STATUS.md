# Status

**Phase 1 — Foundation** (started 2026-12-02). Gate: a CLI timer appears and counts in the GNOME top bar,
the COSMIC panel and a Mac test window; Unlock spike verdict written.

## Done
- Repo layout, catalogs (counts tested), plan split per module, agent docs, `just` recipes, file map.
- `dp-core`: SQLite (WAL, migrations), event bus, timers (start/pause/resume/cancel/dismiss), scheduler
  (sleeps to next deadline), ring ownership, settings TOML. 15 tests.
- `dockplusd` (D-Bus `org.dockplus.Core1`), `dockplus` CLI, D-Bus activation + systemd user unit.
- `dp-codegen`: typed TS + Swift clients and tokens; `dp-ffi` UniFFI Swift bindings generated.
- GNOME extension: Timers top-bar item (countdown, menu with pause/resume/cancel, presets, ring).
  `just e2e` passes in headless gnome-shell 46.
- COSMIC (added 2026-12-02): `dp-client` (generated Rust D-Bus client) + Timers panel applet (libcosmic,
  pinned rev). `just cosmic-smoke` passes: the applet boots under a headless compositor and claims its timer.
- macOS: XcodeGen project, CoreStore, MenuBarExtra Timers + test window — **written, not compiled**.

## Next
1. On a Mac: `just mac`, fix build errors, check that the timer counts in the menu bar (gate half 2).
2. Unlock spike on macOS 26: can a helper draw at `CGShieldingWindowLevel` and type into the lock screen? Write `docs/adr/0004-mac-unlock.md`.
3. COSMIC: run `just install-cosmic` in a COSMIC session/VM, add the applet to the panel, confirm countdown + popup.
4. CI: GitHub Actions for Linux (lint, test, e2e) is in `.github/workflows/ci.yml`; add a macOS job after step 1.

## Known gaps
- Tile keys: the plan gave "C" to both centre-half and place-centre; centre-half is unassigned (catalog/tiles-actions.toml).
- Preset contents are a first guess from the plan; review them in phase 9.
- COSMIC Tiles is out of v1 (no protocol to move other clients' windows); see docs/plan/cosmic.md.
- No perf-budget CI job yet (phase 2, with the first providers).
