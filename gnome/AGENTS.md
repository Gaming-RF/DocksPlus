# gnome/ — GNOME Shell extension (TS → GJS) and later GTK apps

UUID `dockplus@gaming-rf.github.io`, GNOME 46+. Built with esbuild into `extension/dist/` (`just ext`).

| Path | Does |
|---|---|
| `extension/src/extension.ts` | enable/disable; starts `CoreClient` + modules |
| `extension/src/core-client.ts` | D-Bus to dockplusd: typed `api`, `on(topic)`, `onPresence(up)` |
| `extension/src/timer-format.ts` | remaining time / text helpers shared by surfaces |
| `extension/src/modules/<module>/<module>.ts` | one module; items/tabs/widgets in subfolders, one file per catalog id |
| `extension/src/gen/` | generated (api.ts, tokens.ts, tokens.css) — don't edit or read |
| `extension/src/stylesheet.css` | hand styles; build prepends gen/tokens.css |

## Rules
- Keep the extension thin: no business logic, no persistence — call the core.
- `disable()` must undo everything (actors, signals, timeouts, settings overrides). EGO review checks this.
- No timers faster than 1 s, and only while something visible is counting.
- Report on-screen surfaces with `api.surfaceVisible` (ring ownership, provider subscriptions).
- Imports: `gi://X` and `resource:///org/gnome/shell/...` (external in esbuild). Types from `@girs/*`.
- Test: `just e2e` runs a headless gnome-shell in a private D-Bus session. Your own session is never touched.
- Installing for real (`just install`) needs a log out/in on Wayland before the extension loads.
