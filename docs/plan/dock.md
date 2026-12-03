# Module: Dock

Glass dock replacing the system dock: app icons plus 47 widget tiles. Click = the widget's quick job;
press-and-hold (350 ms) grows it into a full card in place (shared spring); click outside / Esc closes.
Widget list: `catalog/widgets.toml` (entries with `dock` in `surfaces`).

## Behaviour
- Apps: pinned, running indicators, recent section, open animation (Genie, Scale, None), magnification with size slider.
- Folders (Downloads, any): newest file as icon, live download progress ring, one "hop" on finish;
  click opens a card grouped by day (previews, kinds, sizes, times), searchable, drag-out.
- Overflow: paged sets (chevron + dots) or a stack above the dock that stays under the pointer.
- Settings with live preview (point at preview, real dock follows): size, magnification, position
  (bottom/left/right), auto-hide, animation, indicators, recents, overflow mode.
- Starter docks: Everyday, Developer, Productivity, Student, System Monitor.
- Drag files onto app icons to open; onto Shelf tile to store.

## macOS
- Borderless non-activating NSPanel at `.statusBar` level on chosen edge; collectionBehavior
  `.canJoinAllSpaces, .stationary, .fullScreenAuxiliary`.
- Hide system Dock: save `com.apple.dock` autohide + autohide-delay, set autohide with huge delay,
  restart Dock; restore on quit and crash (launch-time check repairs a missed restore).
- Running apps via NSWorkspace notifications; icons `NSWorkspace.icon(forFile:)`; launch `openApplication`.
- Genie is our own Core Animation mesh warp.
- Downloads: FSEvents; `.download/.crdownload/.part` for progress.
- Spaces, Desktop Icons, Lock & Sleep: public routes only; drop anything needing private APIs.

## GNOME
- Own St.Widget dock on `Main.layoutManager` with struts (reference: Dash to Dock / Dash to Panel).
- Apps: Shell.AppSystem, Shell.AppFavorites; running: Shell.WindowTracker.
- Magnification by scaling actors; Genie via Clutter deform effect. Downloads via Gio.FileMonitor.
- Disable stock dash while on; restore on disable.

## Gate (phase 4)
System dock always restored after quit, crash and kill; idle CPU < 0.5%.

**COSMIC:** layer-shell dock; see `cosmic.md`.

## Status (phase 4, started 2026-12-02)
- Core: items, settings, starter docks (= presets), recents, folder listing.
- GNOME: dock with struts (or auto-hide with an edge strip), pinned apps seeded from GNOME favourites, running dots,
  running + recent unpinned apps after a separator, cosine magnification, right-click pin / new window / quit,
  launch hop ("scale"), Downloads tile (FileMonitor, ring while downloading, hop when done, card by day with search),
  tiles Clock, Timer, Now Playing, Battery, Note, Activity, Storage, Network (click = quick job, hold 350 ms = card).
  Overview dash hidden while on. Not run in a real shell yet.
- COSMIC: same items and tiles except Note; apps from .desktop files; first run takes COSMIC's dock favourites.
- Phase 9 (GNOME): face tiles (`face-tile.ts`) show any widget the core has a face for (query `widgets.face`):
  value on the tile, click = its first action, hold = the widget card; tool tiles (`tool-tiles.ts`): Shelf,
  Clipboard, Keep Awake, Color Picker (island tabs as cards), Mirror, Lock & Sleep, Appearance, Spaces, Sound,
  Controls. Settings app edits the tiles (Dock → Tiles).
- Quick tools (query `tools.run`, logic in `dp-widgets/src/quick.rs` + `quick_text.rs`, units and emoji in `catalog/`):
  Calculator, Converter, Timestamp, Generator (passwords, PINs, UUIDs from /dev/urandom), Text Tools (cases,
  counts, Base64, URL), QR Code, Emoji. Card = an entry and answers; click or Enter copies. Also Breathe,
  Mic & Camera (GNOME privacy keys), Desktop Icons (switches the DING extension when installed).
- Genie (GNOME, `dock-genie.ts`): animation "genie" pours a minimizing window into its dock icon with a Clutter
  DeformEffect and back out on restore. The shell's minimize / unminimize handlers are blocked only while it is on;
  windows without a dock icon (and Reduce Animation) use the shell's own animation. e2e minimizes a real GTK window.
- Drag and drop (GNOME, `dock-dnd.ts`): drag an app from the app grid onto the dock to pin it where it lands, drag
  dock icons to reorder, drag one well off the dock to unpin. Files can't be dropped on Shell actors on Wayland,
  so "drop files on an app / the Shelf tile" stays a macOS and COSMIC item.
- Overflow (GNOME, `dock-pages.ts`): icons shrink to 24 px first; past that the row splits into pages turned by a
  chevron or the scroll wheel (e2e: an overfull left dock pages, each page fits).
- COSMIC: running dots from `ext_foreign_toplevel_list` + `zcosmic_toplevel_info` on a Wayland thread
  (`dock_toplevels.rs`; checked on a live COSMIC session); auto-hide shrinks the surface to a 4 px edge strip
  700 ms after the pointer leaves and grows it back on touch.
- Counter (counter.*, shared count), Dictionary (offline spelling against /usr/share/dict/words, tools.run) and
  Shortcuts (the desktop's key bindings, searchable) tiles.
- Not yet: live preview, a "stack" overflow mode, running-but-unpinned apps
  and focus-on-click on COSMIC, Ubuntu Dock detection on GNOME, macOS.
