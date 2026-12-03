# Module: Tiles

Snap windows to halves, thirds, fourths, sixths, corners via shortcuts or edge drags; 42 actions;
glass size grid; nothing moves until asked. Actions + default keys: `catalog/tiles-actions.toml`.
Geometry (pure, tested): `core/dp-tiles`.

## Tools
- Glass snap preview while dragging, naming the target ("Left half").
- Cycle: repeating Left half → two-thirds → one-third; all halves/corners cycle; or carry to next display.
- Snap areas: 8 edges/corners, each mapped to any snap; separate landscape/portrait maps; dragging
  away restores old size; a hold key skips snapping.
- Move/resize from anywhere: modifier + drag; right-drag resizes from nearest corner.
- Size picker (mod+Space): glass grid 4×3 to 12×8 (default 6×4); drag or arrows, Shift resizes.
- Todo mode (mod+B): one window in a side strip; other snaps use the rest; mod+N refits.
- Layouts: save all window places with name + shortcut; restore in one go; closed apps skipped
  (never launched); auto-restore on display plug-in; scales to other screens.
- Room for Dock and Stage Manager; Glide/Jump; Restore pre-snap size.

## macOS
AX API (`kAXPositionAttribute`, `kAXSizeAttribute`) on focused window; animate at 120 Hz with the
shared spring. Edge/modifier drags via CGEventTap; hotkeys via RegisterEventHotKey or KeyboardShortcuts.
Disable macOS 15+ edge tiling (`com.apple.WindowManager EnableTilingByEdgeDrag`…) while on, restore on quit.
Layouts keyed by CGDisplay UUID set; auto-restore on `didChangeScreenParametersNotification`.

## GNOME
`Meta.Window.move_resize_frame()` + `get_work_area_current_monitor()`. Keybindings via
`Main.wm.addKeybinding` + GSettings schema; drags via `grab-op-begin/end`. Disable
`org.gnome.mutter edge-tiling` while on, restore on disable. Layouts keyed by connector + EDID.

## Gate (phase 5)
Every action correct on 3 display arrangements; built-in tiling restored on quit.

**COSMIC:** not in v1 (cosmic-comp tiling; no window-move protocol). See `cosmic.md`.

## Status (phase 5, started 2026-12-02)
- Core: `dp-tiles` computes all 42 actions, cycles (left half -> two thirds -> one third), next/previous display
  (keeps the share), snap zones and landscape/portrait snap maps; tested on the gate's 3 display arrangements.
  API `tiles.place`, `tiles.zones`, layouts (`tiles.capture_layout` / `restore_layout` / `layout_places`).
- GNOME: every action on Ctrl+Alt + catalog key (generated GSettings schema); repeat cycles; "restore" goes back to
  the pre-snap size; edge/corner drags show a glass preview naming the target, Ctrl held skips; layouts saved and
  restored by app (+ title), closed apps skipped. While on: mutter edge-tiling off and GNOME shortcuts that clash
  (Ctrl+Alt+arrows = workspaces) removed; originals saved in our settings first and put back on disable (or at the
  next enable after a crash). Typechecked + bundled; not yet run in a real shell (e2e checks the takeover/restore).
- Phase 9 (GNOME): size picker (Ctrl+Alt+Space, `tiles-picker.ts`, cells -> rect in `dp-tiles/src/tools.rs`),
  Todo mode (Ctrl+Alt+B / N, `tiles-todo.ts`; other snaps use the rest), Super+drag move (GNOME's own) and
  Super+right-drag resize (turned on while Tiles is on), drag-away restores the pre-snap size, Ctrl+Alt+Super+1-4
  restore the first four layouts, a layout restores itself when its displays are plugged in; Settings app page.
  Tools are `tool = [...]` in catalog/tiles-actions.toml (not among the 42). Typechecked; the picker, Todo mode
  and drags need a real desktop (no windows in the headless e2e).
- Not yet: Glide/Jump animation, macOS.
- Display key on GNOME is size@position (no connector name in the shell's JS API), not connector + EDID.
- Ubuntu binds Ctrl+Alt+T to the terminal (media keys, not freed): "last two thirds" may not fire there.
