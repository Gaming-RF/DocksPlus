# Platform: COSMIC (System76)

Third shell, beside macOS and GNOME. COSMIC (Epoch 1+, cosmic-comp, Wayland only) has no extension API:
each DockPlus surface is its own libcosmic (iced, Rust) client of `dockplusd`, using the generated
`dp-client` crate. Code: `cosmic/` (own Cargo workspace). Targets: Pop!_OS 24.04+, Fedora COSMIC, Arch.

## Process model
| Piece | COSMIC |
|---|---|
| Core | same `dockplusd` + D-Bus activation as GNOME |
| MenuBar | panel applets: `X-CosmicApplet=true` .desktop per item; one binary (`dockplus-cosmic-applet`) |
| Island, Dock, Widgets | layer-shell surfaces from a `dockplus-cosmic-shell` process (phase 3+) |
| Files, Settings | the GTK4 apps (run fine on COSMIC); libcosmic ports later if wanted |
| Look | libcosmic theme (follows COSMIC light/dark, accent, roundness); spring from `design/tokens.json` |

## Module feasibility (verify each ★ with a spike before its phase)
| Module | Plan on COSMIC | Limits |
|---|---|---|
| MenuBar | applets in cosmic-panel; popups via `app_popup` | panel decides placement/order |
| Island | top-centre layer-shell overlay, pill (no notch); hover = pointer enter; keyboard "on demand" only when a field is clicked | ★ OSD replacement not possible: signs show beside cosmic-osd |
| Dock | layer-shell bottom/left/right with exclusive zone; apps from .desktop + ★ `ext_foreign_toplevel_list` / `zcosmic_toplevel_info`; activate via ★ `zcosmic_toplevel_management` | user turns COSMIC Dock off (we tell them how); no Genie |
| Widgets | layer-shell on the background/bottom layer, one surface per widget | edit mode is ours (no desktop menu hook) |
| Tiles | **not in v1**: cosmic-comp has its own tiling; no protocol lets clients move other windows | offer a page linking to COSMIC tiling settings |
| Clipboard | ★ `ext-data-control-v1` (cosmic-comp: needs `COSMIC_DATA_CONTROL_ENABLED=1`); open via a custom shortcut running `dockplus clipboard open` | no double-tap modifier; paste-back needs ★ virtual-keyboard |
| Files | GTK app; `inode/directory` default | — |
| Unlock | Howdy through PAM (cosmic-greeter/locker use PAM) | no lock-screen visuals hook |

## Rules
- Applets stay thin like the GNOME extension: state comes from the core, never stored locally.
- Report surfaces with `surface_visible` (ids: `cosmic-panel`, `cosmic-island`, `cosmic-dock`, `cosmic-widgets`).
- libcosmic is git-only: pinned `rev` in `cosmic/Cargo.toml`; bump on purpose, then `just cosmic cosmic-lint cosmic-smoke`.

## Status
Phase 1: Timers applet built; `just cosmic-smoke` boots it under a headless compositor and checks its
D-Bus link. Phase 2: Overview, CPU, Memory, Disk, Network applets (`dockplus-cosmic-applet <id>`, one .desktop
each). Not yet run inside a real cosmic-panel. Clipboard on COSMIC still needs the data-control spike.
Phase 3: Island = `dockplus-cosmic-shell island`, an Overlay layer surface anchored top-centre (below the panel),
autostarted; builds and links to the core in the smoke test (gnome-shell has no layer-shell), not yet seen on COSMIC.
Phase 4: Dock = `dockplus-cosmic-shell dock` (Top layer, exclusive zone); first run takes COSMIC's dock favourites.
Running dots via ext_foreign_toplevel_list + zcosmic_toplevel_info (`dock_toplevels.rs`); auto-hide to a 4 px strip; the user turns COSMIC's own dock off.
Phase 6: Widgets = `dockplus-cosmic-shell widgets`, one Bottom-layer surface per instance on the active output;
add / move via the CLI (no desktop menu hook); analog clocks drawn as digital time, rings as circular bars.

Clipboard (done, 2026-12-03): `dockplus-cosmic-shell clipboard` (`clip_capture.rs`, `clip_source.rs`,
`clip_wayland.rs`, `clip_main.rs`) captures via ext-data-control-v1 and puts chosen items back; the island's
Clipboard tab lists the newest eight. Checked on a live COSMIC session (capture, focused-app source, put-back,
own selection not re-recorded).

Island little signs (2026-12-03): connectivity (NetworkManager StateChanged on the system bus) and focus (COSMIC
notifications `do_not_disturb`, looked at every 2 s) in `island_signs.rs`; Clipboard tab in the island.

Dock focus-on-click (2026-12-03): a click on an app with windows asks the toplevel thread (`dock_toplevels::focus`) to
activate the window after the focused one via zcosmic_toplevel_manager; it launches only when nothing is open.
