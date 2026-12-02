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
