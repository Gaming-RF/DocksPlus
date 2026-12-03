# ADR 0005: the Files app links its engine; it does not go through dockplusd

Status: accepted (phase 7, 2026-12-02)

## Context
"All logic in the Rust core, shells only draw" has meant: shells talk to `dockplusd` over D-Bus. Files is
different: it lists folders with 10,000+ entries, walks whole disks for sizes, search and duplicates, and moves
gigabytes. Sending every entry through D-Bus JSON would cost far more than the work itself, and the daemon
would need the user's whole file system for something only one window uses.

## Decision
- File logic lives in `core/dp-files` (pure Rust, tested: listings, natural sort, sizes, index, duplicates, rename
  planner, op queue + undo, XDG trash). It is still "the core", just a library, not a daemon service.
- The GTK app (`gnome/files-app`, also used on COSMIC) links `dp-files` in-process and only draws. macOS will link
  it through `dp-ffi` the same way.
- The undo log is the app's (`$XDG_STATE_HOME/dockplus/files-undo.json`), not the core store.
- The daemon keeps its read-only `folder.recent` (dock folder tiles) on the shared `dp_files::places`.

## Consequences
- No IPC on the hot path; the app works when the daemon is not running.
- Two processes may change files at once (two windows): ops never overwrite (free names), and undo refuses
  to clobber anything that appeared since.
