# Privacy, permissions, performance

Everything local, no telemetry. Each permission asked only when the module needing it is first turned on.
Per-module permissions: `catalog/modules.toml`.

| Permission | macOS | Linux | Needed by |
|---|---|---|---|
| Accessibility | prompt | n/a (extension) | Tiles, Clipboard paste-back, Unlock |
| Input Monitoring | prompt | n/a | Clipboard double-tap, Tiles drags |
| Camera | TCC | PipeWire portal / Howdy | Island Mirror, Unlock |
| Calendar/Reminders/Contacts | EventKit/Contacts | EDS | Up Next, Calendar, Birthdays, Reminders |
| Full Disk Access | protected folders only | n/a | Files |
| Screen Recording | colour pick on old macOS | portal | Colours fallback |
| Bluetooth | prompt | none | Device batteries |
| Network tokens | Keychain | libsecret | GitHub, S3, SFTP |

## Privacy rules
- No network calls except user-configured ones (GitHub, endpoints, remotes) and lyrics (switchable, off in private sessions).
- No analytics in v1; crash reports opt-in only.
- Clipboard secrets never stored; Unlock data never leaves the device; Mirror never records.
- One Privacy page listing every store, its size and a delete button.

## Budgets (M1 / 4-core x86 GNOME)
| Surface | Idle CPU | Memory | Notes |
|---|---|---|---|
| Core defaults | < 0.5% core | < 40 MB | providers sleep unwatched |
| MenuBar defaults | < 1% | ~12 MB | benchmark |
| Dock idle | < 0.5% | < 60 MB | no redraw when unchanged |
| Island compact | < 0.3% | < 30 MB | wake on events only |
| GNOME extension | < 1% of gnome-shell | < 25 MB added | sysprof |
| Files cold start | < 400 ms | < 120 MB | 10k items @ 120 fps |
| Clipboard open | < 80 ms first frame | — | search 10k < 30 ms |
| Tiles snap | < 16 ms to move | — | 0.35 s spring |

No timer faster than 1 s unless a surface showing it is visible; coalesce wake-ups
(DispatchSource leeway / GLib timeout grouping).
