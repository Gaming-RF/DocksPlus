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
