# Module: Files

Fast, keyboard-first file manager beside Finder/Nautilus: search-as-you-type, ⌘K/Ctrl+K palette, real folder sizes.
Engine: `core/dp-files` (jwalk walk, size cache, dupes BLAKE3, rename planner, op queue + undo log,
remote: russh SFTP, object_store S3, archive listing).

## Window
- Sidebar: Favorites (Recents, Home, Desktop, Documents, Downloads), Locations, Tools (Large Files,
  Duplicates, Disk Usage), Tags, Remote places.
- List: Name / Size / Kind / Modified, real folder sizes, type badges. Status: count + free space.
- Views: Columns, List, Icons, Gallery; tabs; unlimited windows; dual pane.

## Features
| Feature | Detail |
|---|---|
| Search (⌘F) | whole-machine results before the word is finished |
| Palette (⌘K) | every command with its shortcut |
| Dual pane | copy/move between sides; background queue with progress + pause |
| Folder sizes | background scanner + cache, updated by FS events |
| Disk Usage | treemap or sunburst |
| Large Files, Duplicates | threshold scan; dupes by size then BLAKE3 |
| Preview | Space quick look; pane with Markdown, code, PDF, archives (no extract), images, audio, video |
| Ask | plain-words job → exact before/after diff → runs only after approval |
| Tags, batch rename | patterns, counters, dates, find/replace, regex |
| Remote | SFTP, S3, WebDAV, Docker container files |
| Git status | branch + per-file status |
| Default handler | optional: open folders in Files |

## macOS
SwiftUI window in DockPlus.app, NSTableView/NSOutlineView bridge. Search: NSMetadataQuery + core
index. QLPreviewPanel. Ask via Foundation Models (macOS 26; off before). Register `public.folder`
(document limits). Full Disk Access only when opening a protected folder.

## GNOME
`gnome/files-app` (gtk4-rs + libadwaita, Gtk.ColumnView). Search: LocalSearch (Tracker 3) + core
index. Preview in pane; sushi if installed. Ask via Ollama if present. `inode/directory` MIME default.

## Gate (phase 7)
10,000-item folder scrolls smoothly; every destructive op undoable or confirmed.

**COSMIC:** the GTK app as-is; see `cosmic.md`.

## Status (phase 7, started 2026-12-02)
- Engine `core/dp-files` (ADR 0005): listing + natural sort, real folder sizes (one disk, links not followed,
  hard links once, cached + invalidated by file monitors), search index (skips caches / build output), Large
  Files, Duplicates (size -> BLAKE3 of the first 64 kB -> full BLAKE3), batch rename planner (tokens {name} {ext}
  {n} {n:03} {date}, find/replace plain or regex, clash + overwrite checks, swap-safe), op queue: copy / move /
  rename / trash / new folder all undoable (undo log kept across runs), permanent delete refused unless confirmed,
  nothing ever overwritten ("name (2).ext"); XDG trash with .trashinfo, restore, cross-disk copy.
- Gate: engine tests list + sort 10,000 entries (debug < 1.5 s; release ~0.1 s) and walk every destructive op
  through undo or confirm. App smoke (`just files-smoke`, CI): 10,000 items shown in ~110 ms on GTK Broadway.
  Smooth scroll, measured: the app scrolls the 10,000-item list end to end (120 px per frame, a fast flick) with
  frames paced by a headless browser on Broadway; per-frame work avg ~6 ms, p95 ~8 ms, 0-1 of ~1,900 frames over
  16.7 ms (`just files-smoke` fails above 1%). Broadway's renderer, not the GL one a desktop uses.
- GNOME/COSMIC app `gnome/files-app` (gtk4-rs + libadwaita): sidebar (Favorites, Large Files, Duplicates, Trash),
  Name / Size / Kind / Modified with live folder sizes, back / forward / up, search everywhere as you type,
  Ctrl+K palette from `catalog/files-commands.toml`, rename (one or many with a live before/after preview),
  copy / cut / paste, trash with an Undo toast, delete for good behind a confirm, open in terminal, copy path.
- Not yet: views other than List (Columns, Icons, Gallery), tabs, dual pane, pause in the queue UI, preview pane,
  Disk Usage chart, tags, remote places, Git status, Ask, drag and drop, LocalSearch integration, macOS window.
