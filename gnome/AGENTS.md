# gnome/ — GNOME Shell extension (TS → GJS) and later GTK apps

UUID `dockplus@gaming-rf.github.io`, GNOME 46+. Built with esbuild into `extension/dist/` (`just ext`).

| Path | Does |
|---|---|
| `extension/src/extension.ts` | enable/disable; starts `CoreClient` + modules |
| `extension/src/core-client.ts` | D-Bus to dockplusd: typed `api`, `on(topic)`, `onPresence(up)` |
| `extension/src/timer-format.ts` | remaining time / text helpers shared by surfaces |
| `extension/src/units.ts` | bytes / rate / percent formatting |
| `extension/src/modules/menubar/` | items from `menubar.items` in order; `stat-item.ts` base watches providers while shown |
| `extension/src/modules/clipboard/` | capture (Meta.Selection), window (Ctrl+Super+V or double-tap Super), paste-back |
| `extension/src/modules/island/` | pill in the top bar centre (`island.ts`), compact activities + signs, panel with tabs in `tabs/` (built on open, destroyed on close) |
| `extension/src/modules/dock/` | dock on the primary monitor edge (`dock.ts`), `dock-row.ts` (items, recents, magnification), app icons, folder tile, widget tiles (`tiles.ts`, cards reuse island tabs) |
| `extension/src/modules/widgets/` | desktop widgets in the background group: `widget-card.ts` draws a core face by kind, `widget-paint.ts` (Cairo clocks, rings, moon, dots), desktop right-click "Add Widget" / "Widget Look", drag to move, card menu (size, remove) |
| `extension/src/modules/tiles/` | Tiles: Ctrl+Alt shortcuts (generated schema `src/gen/*.tiles.gschema.xml`), drag snaps + glass preview, layouts; `tiles-system.ts` turns mutter edge tiling off and frees clashing GNOME shortcuts, saving the originals first |
| `extension/schemas/` | GSettings for keybindings only (compiled into dist/ by build.mjs) |
| `extension/src/modules/<module>/<module>.ts` | one module; items/tabs/widgets in subfolders, one file per catalog id |
| `extension/src/gen/` | generated (api.ts, tokens.ts, tokens.css, catalog.ts) — don't edit or read |
| `extension/src/stylesheet.css` | hand styles; build prepends gen/tokens.css |

## Rules
- Keep the extension thin: no business logic, no persistence — call the core.
- Modules start/stop from the core's `module.list` / `module.changed` (extension.ts).
- `disable()` must undo everything (actors, signals, timeouts, settings overrides). EGO review checks this.
- No timers faster than 1 s, and only while something visible is counting.
- Report on-screen surfaces with `api.surfaceVisible` (ring ownership, provider subscriptions).
- Imports: `gi://X` and `resource:///org/gnome/shell/...` (external in esbuild). Types from `@girs/*`.
- Test: `just e2e` runs a headless gnome-shell in a private D-Bus session. Your own session is never touched.
- Installing for real (`just install`) needs a log out/in on Wayland before the extension loads.

## Files app (`gnome/files-app`)
Not part of the extension: a gtk4-rs + libadwaita app (own Cargo workspace) linking `core/dp-files` directly
(ADR 0005). Commands come from `catalog/files-commands.toml` (GAction `win.<id>`, accel). `just files`,
`just files-lint`, `just files-smoke` (headless Broadway). Every op goes through `dp_files::ops::Files::run`;
never delete or overwrite outside it.

## Settings app (`gnome/settings-app`)
gtk4-rs + libadwaita app (own Cargo workspace) talking to the daemon through `dp-client` on a tokio runtime; GTK
work stays on the main loop (`settings_core::Ctx::call` / `write`). One `settings_<module>.rs` per page; rows
come from `catalog/` filtered by `shells`. A test checks the GNOME `shells` marks against menubar.ts and
island-panel.ts. `just settings`, `just settings-lint`.

## Lock screen
The extension declares `unlock-dialog`. While `Main.sessionMode.isLocked`, `extension.ts` stops every module not
in `LOCKED_OK` (only `unlock`) and restarts them on unlock. Never add input handling or password code there.

## Strings and accessibility
User-visible strings in new code: `import { gettext as _ } from 'resource:///org/gnome/shell/extensions/extension.js'`,
wrap with `_()`, add the file to `po/POTFILES`, run `just pot`. Icon-only `St.Button`s need `accessible_name`.
First run lives in `src/welcome-dialog.ts` (presets come from `preset.state`, never hard-coded).
