# Status

**Phase 9 — Polish + release** (started 2026-12-02). Gate: clean install → working setup in under 2 minutes:
`just clean-install` passes in ~6 s on the machine side (package → empty home → first run → preset → timer, dock,
island, Files). The human side (log in, enable the extension, one click in the welcome) is still to be timed.
Phase 7 gate passes (scroll measured). Phase 8 passes on synthetic spoofs; real props are open (see Next).

## Done (phase 9)
- Lyrics: Spicy Lyrics as an optional first source with the user's own secret key (ADR 0008): Settings → Island → Lyrics
  or `dockplus lyrics key`; kept in the system keyring, LRCLIB as fallback, credits shown in the tab and widget. Untried
  with a real key. The tab lights the current line up word by word (`LyricLine.words`, Spicy Lyrics only: LRCLIB has line
  times). Next: macOS Keychain.
- Clipboard window: a burst of events (many copies, a clean-up) while it is open reloads the list in batches; it used to
  rebuild it per event and could freeze the shell for seconds. e2e gates it.
- Clipboard: forgotten, expired and cleared items are wiped from the disk (`secure_delete` + emptied write-ahead log;
  older databases are rebuilt once at start). Database, settings and clipboard images are readable by the user only.
- A broken settings.toml no longer stops the daemon: it is kept as `settings.bad-<time>.toml`, sections that still
  parse are used, the rest goes back to defaults (`settings_recover.rs`; only logged, no shell shows it yet).
- Commands widget: a command that leaves something in the background no longer holds a job slot, and the 120 s limit
  now stops the command's children too (`job_output.rs`).
- Island (GNOME): new tabs Lyrics (LRCLIB, synced line by line, no polling), Up Next (GNOME calendar: countdown,
  Join), Shelf (hold files; add from the clipboard or newest download, copy back as files), Clipboard (search after
  a click only), Color Picker (crosshair over the screen, copied as #rrggbb, shared recents), Keep Awake (daemon
  holds a GNOME session / freedesktop ScreenSaver inhibitor), Downloads, Devices (UPower accessories). Activities:
  meeting within 10 min, download (unfinished files in Downloads), headphones (20 s after a headset connects).
  Signs: mic / camera / screen-recording dots while in use, connection lost and back, Do Not Disturb changes.
  Core: `shelf.*`, `awake.*`, `colour.*`, `calendar.*`, `lyrics.now`; providers `devices`, `downloads`. e2e builds
  every island tab once in the headless shell (`DOCKPLUS_E2E_TABS`) and checks the meeting activity.
- Settings app → Widgets: a gallery (pick a widget and size, Add) and every placed widget with its size, title and
  options (from catalog/widget-options.toml: text, several lines, folder chooser, note picker), and Remove. On GNOME
  a card's right-click menu has Options…, which opens that page.
- Developer widgets: Git (status of repos in option `path`), Endpoints (option `urls`), GitHub (notifications,
  open PRs), Reviews, GitHub Actions (option `repo`), Contributions, Commands (option `commands`, one per line, run
  on click). Jobs run in the daemon off the core thread (`api_jobs.rs`, `dp-providers/src/jobs.rs`); GitHub goes
  through the user's own `gh` login, so DockPlus never handles a token.
- Screen time (GNOME): the shell reports the focused app (none when idle 5 min or locked); the core keeps
  stretches 30 days in SQLite, local only. Seven widgets: Screen Time, Week, Categories (catalog/app-categories.toml),
  Breaks, App Time, Most Used, Focus Time. Settings app: on/off, today's total, Clear All; CLI `dockplus screentime`.
- Widgets act on click: faces carry actions (core commands). Stopwatch and To-do are new shared objects
  (`stopwatch.*`, `todo.*`, also in the CLI); Timer, Pomodoro and Now Playing start / pause / skip from the card.
  Right-click lists every action; To-do's menu has a text field to add items.
- Widgets: 11 more show real data: Up Next, Birthdays (calendar), On This Day (photo dates), Lyrics, Devices,
  Temperature and Fans, Wi-Fi Signal, Backups (Deja Dup / Timeshift), AI Usage, Dev Servers, Containers. New
  read-only providers `sensors` (hwmon), `wifi` (/proc + NetworkManager), `devservers` (/proc/net/tcp), `docker`
  (Docker / Podman socket), `backups`.
- Island (GNOME) has all 17 tabs: AI Usage (provider `ai_usage`: Claude Code and Codex local logs, today and the
  last 5 hours), Terminal and Mirror (a GJS + GTK 4 helper, `popup/dockplus-popup.js`, VTE / GStreamer camera,
  pinned under the island; needs gjs + gir1.2-vte-3.91, the mirror gstreamer1.0-gtk4). e2e opens the terminal.
- GNOME Extensions app has a Settings button (`prefs.js` opens DockPlus Settings). Tiles: centre half is
  Ctrl+Alt+Shift+C ("C" alone stays place-centre).
- DockPlus Settings (`gnome/settings-app`, GTK 4 + libadwaita, GNOME and COSMIC): one window with General (starting
  setups, modules on/off), Dock, Island (set, tabs, little signs), Menu Bar (order + on/off; COSMIC shows how to add
  applets), Tiles (snap, save/restore layouts), Widgets (look), Clipboard (pause, forget) and Face Unlock (strictness,
  setup checks). Lists come from `catalog/` (`shells` marks what each desktop draws); pages follow core events.
  Installed by `./install.sh` and the .deb; `just settings`, `settings-lint`, `install-settings`; CI lints it.
- Tested in Lima VMs (Ubuntu 24.04, GNOME 46): full headless `e2e-gnome.sh` passes; `./install.sh --deps` on a bare
  Ubuntu + GNOME installs everything in ~2.5 min; `--uninstall --purge` leaves nothing. Also installed on Zorin OS 18.
- Dock shrinks its icons to fit the screen (min 24 px) and grows back; it used to keep its first size and run off the
  edge. e2e checks it (left must shrink, bottom grows back). Tiles keeps the originals in memory for give-back.
- `./install.sh`: one-command install from a checkout on any Linux PC (detects GNOME / COSMIC; `--deps` installs
  build packages via apt / dnf / pacman; `--cosmic-shell`, `--no-files`, `--uninstall [--purge]`). Run here on COSMIC.
- Presets + first run: `preset.state` / `preset.apply` (modules, dock tiles, island set, menu bar; never face
  unlock; `keep` = skip). GNOME welcome dialog on first run (closes when chosen anywhere); `dockplus preset`.
- Accessibility: names on icon-only buttons (timer actions, island, Downloads files, welcome choices; dock and
  island tabs had them); Reduce Animation turns dock magnification off (ease() already honours it).
- l10n scaffold: `po/` (POTFILES, LINGUAS, dockplus.pot), `scripts/pot.sh`, gettext domain in metadata.json,
  build.mjs compiles `po/*.po` into the extension. Welcome dialog strings are translatable; the rest is to do.
- Packaging: `.deb` (built + checked here, 4.6 MB), rpm spec, Flathub manifest + AppStream metainfo (validated)
  for Files, EGO zip, macOS signing / notarisation / Sparkle script + Sparkle in project.yml. `docs/release.md`.
- Automatic releases: CI green on `main` + new feat / fix / perf commits → version from the commits, .deb + extension zip,
  GitHub release (`.github/workflows/release.yml`, `just release-plan`). rpm, Flathub and macOS stay by hand.
- CI `release` job: builds the packages and runs the clean-install gate. e2e checks first run.

## Done (phase 8)
- Gate: fails closed on every tested spoof (printed photo, phone screen, replayed video): pass on synthetic spoofs
  (`cargo test -p dp-unlock --test spoofs`); off by default. Real spoofs on a real IR camera still to be tried.
- `dp-unlock` (new crate): policy (off by default; off after reboot / 3 failures / password change), liveness
  (flat-picture homography test, screen cues, IR, 3-turn challenge without IR), Howdy doctor, PAM gate binary.
- Linux design (ADR 0006): Howdy matches, `dockplus-unlock-gate` in front of it on lock-screen services only,
  IR camera required; manual install steps in `packaging/linux/pam/README.md` (never edits PAM itself).
- API `unlock.state` / `unlock.set` / `unlock.liveness`; CLI `dockplus unlock` (doctor); GNOME runs in
  `unlock-dialog`, stops every other module while locked, shows a status pill.

## Done (phase 7)
- `dp-files` (new crate, ADR 0005: the app links it, no daemon hop): listing + natural sort, folder sizes (hard links
  once, cached), search index, Large Files, Duplicates (BLAKE3), batch rename planner, XDG trash, op queue where
  copy / move / rename / trash / new folder are undoable (log survives restarts) and delete needs `confirmed`.
- Gate tests: 10,000 entries list + sort; every op walked through undo or confirm; never overwrites.
- `gnome/files-app` (gtk4-rs + libadwaita, GNOME and COSMIC): `dockplus-files`, sidebar, live folder sizes, search
  everywhere, Ctrl+K palette from `catalog/files-commands.toml`, batch rename preview, Undo toasts, delete confirm.
  `just files-smoke` (CI): 10,000 items shown in ~110 ms on GTK's headless Broadway backend, no GTK criticals;
  scrolling all 10,000 rows: 0-1 of ~1,900 frames over 16.7 ms (avg ~6 ms work per frame). Gate: pass.

## Done (phase 6)
- `dp-widgets` (new crate): faces for all 56 desk widgets (33 with real data, 23 name the provider they need);
  calendar maths, moon phase, sunrise/sunset without a date library; `catalog/words.toml` (word of the day).
- Gate: snapshot test over every widget × size × appearance (125 widget-sizes × 4 looks) + palette contrast checks.
- API: `widgets.add` / `update` / `remove` / `set_appearance` / `state` / `gallery` / `faces`; instances in settings.
- GNOME: desktop cards under windows, "Add Widget" + "Widget Look" in the desktop menu, drag, size / remove menu.
- COSMIC: `dockplus-cosmic-shell widgets` (Bottom-layer surface per widget, autostart entry).
- e2e and cosmic smoke place widgets and check their providers get watched.

## Done (phase 5)
- `dp-tiles` (new crate): all 42 actions, cycles, display moves, snap zones; unit tests run every action on the
  gate's 3 arrangements (single, laptop + offset big screen, landscape + portrait) and check halves/thirds never gap.
- API: `tiles.place`, `tiles.zones`, `tiles.state` / `set`, layouts (`save` / `delete` / `capture` / `restore` /
  `layout_places`, scaled onto missing displays). Codegen also writes the GNOME shortcut schema from the catalog.
- GNOME Tiles (off by default; `dockplus call module.set '{"id":"tiles","on":true}'`): shortcuts, cycling, restore,
  drag snaps with a glass preview, layouts via `dockplus call tiles.capture_layout '{"name":"desk"}'`.
  Takes over mutter edge tiling + clashing shortcuts and gives them back on disable (e2e checks both ways).
- COSMIC: still out of v1 (no protocol to move other apps' windows).

## Done (phase 4)
- API: `dock.state` / `set_items` / `set` / `apply_starter` / `app_opened`, `folder.recent`; types DockItem,
  DockSettings, DockState, FileEntry. Starter docks are the `catalog/presets` dock lists.
- GNOME dock: pinned apps (first run = GNOME favourites), running dots, recents, magnification, auto-hide,
  right-click menu, Downloads tile + card, 8 widget tiles (click = quick job, hold = card). Overview dash hidden
  while on, restored on disable (shell state only, so a crash or kill restores it too).
- COSMIC dock: `dockplus-cosmic-shell dock` with apps from .desktop files (first run = COSMIC dock favourites;
  12 of 13 on this machine resolve), Downloads card, 7 tiles. Never changes COSMIC's own dock settings.
- e2e checks the GNOME dock seeded apps; cosmic smoke boots the dock. Perf unchanged (daemon ~0%, ~10 MB).

## Done (phase 3)
- API: battery provider, now playing (`media.now`, `media.control`, `media.changed`), live activities
  (`island.activities`), island tabs / sets / signs, notes (`note.*`).
- Core: `activities.rs` picks live activities by catalog priority and re-sends only on change; island settings;
  Note object. `dp-media` (new): MPRIS over D-Bus signals, no polling; ignores the playerctld mirror; local art only.
  Verified end to end against a fake MPRIS player on a private bus (detect, activity, play/pause, seek, player gone).
- dp-providers: `battery` from /sys/class/power_supply (accessory batteries like a mouse are skipped).
- GNOME: island pill in the top bar centre; hover 200 ms or click opens a black panel that grows out of it;
  tabs Home, Now Playing, Timer, Battery, Notes, Stats (built on open, gone on close); compact shows two live
  activities; signs: volume/brightness (replaces the OSD while on), Caps Lock. Typechecked + bundled; not run in a shell.
- COSMIC: `dockplus-cosmic-shell island` (Overlay layer surface, autostart entry); tabs Home, Now Playing, Timer,
  Notes. Builds, clippy clean; not yet seen on a COSMIC desktop.
- Keyboard rule: only Notes, only after a click in its text (GNOME pushModal released by Esc / click outside / close;
  COSMIC: the surface is on-demand only while Notes shows, so the compositor focuses it on a click; Esc or focus
  elsewhere ends typing). Clicking empty desktop on COSMIC gives focus to nothing, so typing stays until Esc.
- e2e (CI) checks the island watches battery and a timer becomes a live activity; cosmic smoke boots the island.
- Perf: daemon with defaults + media listener = ~0% of one core, 9.7 MB.

## Done (phase 2, gate checks open)
MenuBar items (overview, cpu, memory, disk, network, timers) on GNOME + COSMIC; Clipboard on GNOME (capture,
password-manager guard, secrets, search, transforms, pins); daemon drops a client's watches when it leaves the bus.

## Next
0b. Release: on a real desktop, log in, enable the extension and pick a preset (the machine half, scripts/clean-install-test.sh:
    .deb -> working setup in 6 s). The rpm builds, installs and runs on Fedora 45 (rpmbuild in a fresh VM, 2026-12-03).
    Files Flatpak: flatpak-builder builds it on GNOME 51 (was the end-of-life 47) and it opens in the sandbox; Files now
    has its own icon. Left: `scripts/release-mac.sh` on a Mac (untested).
0a. Unlock: on a laptop with an IR camera + Howdy, follow packaging/linux/pam/README.md; try a photo and a phone.
0. Files: `just install-files`, try rename / trash / Ctrl+Z on a real desktop (scrolling is measured in CI). Done in a
   Fedora 45 VM on cosmic-comp (2026-12-04): F2 rename, Delete to Trash, and two Ctrl+Z undo both; the name field now
   has focus when the dialog opens (it had none, so typing went nowhere).
1a. COSMIC: turn off COSMIC's dock (Settings > Desktop > Dock), `just install-cosmic`, log in again; check the dock on
    real hardware. (Checked in a Fedora 45 VM on cosmic-comp 1.12, 2026-12-03: the dock draws, a timer shows on its tile,
    auto-hide hides and comes back from the screen edge, the Downloads stack is a tile like the others.)
1d. Phase 6 on GNOME: right-click the desktop > Add Widget; drag, resize, Widget Look. (Idle CPU is measured in the e2e:
    6 widgets add ~0% to gnome-shell; it was ~4.5% before faces stopped changing on every fetch. Top Apps alone ~2.5%.)
1c. Phase 5 gate on GNOME: try every shortcut on 1, 2 and rotated displays; disable / kill the shell, check
    edge tiling and Ctrl+Alt+arrow workspace keys are back.
1b. Phase 4 gate on GNOME: dash back after a shell restart. (Measured in the e2e: the dock adds < 0.5% idle CPU, and
    GNOME's dash is back after disabling DockPlus.)
2. COSMIC: `just install-cosmic`, log out/in (island autostarts) on real hardware. (Checked in the same VM: pill, live
   timer, hover opens / leaving closes, tabs, one click in Notes then typing saves the note, Esc gives the keyboard back.)
3. Phase 3 gate: check focus on GNOME (typing in a window while hovering / opening the island never loses keys).
4. Island on a real GNOME desktop: Lyrics, Color Picker, Keep Awake (does the screen stay on?), Up Next with a real
   calendar, mic / recording dots, Terminal typing, Mirror with a webcam (Ubuntu 24.04 lacks gstreamer1.0-gtk4).
5. Phase 2 gate: clipboard window open < 80 ms on a real desktop GPU. Measured so far: 10k-item search 21-26 ms
   (`cargo test --release -p dp-core --test clipboard_speed -- --ignored`); the e2e opens the window with a full 1000-item
   history and gates the warm open (58-89 ms in the software-rendered VM; the first open there takes ~6 s while llvmpipe
   compiles shaders, which a GPU caches). KeePassXC tried on COSMIC in a Fedora VM (2026-12-04): its copy is on the
   clipboard and never reaches history. Left: KeePassXC / 1Password / Bitwarden on a real GNOME desktop.
6. COSMIC clipboard: `./install.sh --cosmic-shell`, log out/in, copy in a few apps, pick one from the island's
   Clipboard tab and paste (tried here with wl-copy; KeePassXC should never show up).
7. macOS: every module but Face Unlock now has a first macOS shell (Dock, Island, Clipboard, Menu Bar stats, Tiles,
   Widgets as desktop cards, Files), built with `scripts/build-mac-dev.sh` and tried by hand in a macOS 15.8 VM
   (details in macos/AGENTS.md). CPU / memory providers read Mach / sysctl on macOS (`mac_stats.rs`). Also: Settings
   window (presets, first run), 9 island tabs, dock tool tiles / folder stacks / reorder / recents, menu bar Uptime,
   Keep Awake, To-Dos, Stopwatch, clipboard filters + pins. Left: Tiles'
   window move once Accessibility is granted, paste-back, WidgetKit widgets and signing need Xcode + a Developer ID.

## Known gaps
- Widgets: all 56 have faces with real data; COSMIC widgets
  only on the active output and moved via the CLI; analog clocks are digital on COSMIC.
- Tiles: size picker, Todo mode, drags and layout shortcuts are untried on a real desktop; a crash leaves GNOME tiling off until
  Tiles is next enabled or disabled (originals are kept in our settings).
- Dock: GNOME has Genie, overflow pages and drag and drop (pin from the app grid, reorder, drag off); file drops onto
  dock icons are impossible on GNOME Wayland. COSMIC dock has running dots, auto-hide and focus-on-click (a
  click on an open app brings its next window forward; untried by hand). Ubuntu Dock (if on) shows next to ours on GNOME.
- GNOME island: in full-screen apps and on other monitors a floating pill shows at the top centre while something is
  live (timer, music, download); click opens the panel there. Untried on a real multi-monitor / full-screen desktop.
- COSMIC island sits below the panel (respects its zone), not in it. Little signs on COSMIC: connection lost / back
  (NetworkManager) and Do Not Disturb changes; volume is left to COSMIC's own OSD, Caps Lock and mic/camera have no
  COSMIC source yet.
- Now playing art: local files by default; Settings → Island → "Album art from the web" fetches https art once into
  ~/.cache/dockplus/art (ADR 0007).
- GNOME double-tap Super: the shell's Super handler is held while double-tap is on, so a single tap opens the overview
  after 300 ms and a double tap opens the clipboard with no overview flash (untried with a real keyboard).
- Clipboard keeps text, links, images and files, and the rich text (HTML) of text copies. COSMIC captures via
  ext-data-control-v1 and copies an item again with its HTML (island Clipboard tab; you paste yourself). GNOME keeps
  the HTML but pastes plain text: an extension cannot offer two types at once (GJS has no async vfuncs).
- Dock (GNOME): 46 of 47 dock widgets have tiles: face tiles for every widget the core draws (value on the tile,
  click = its action, hold = the widget card), tool tiles (Shelf, Clipboard, Keep Awake, Color Picker, Mirror,
  Lock & Sleep, Appearance, Spaces, Sound, Controls, Mic & Camera, Desktop Icons, Breathe) and quick tools
  (Calculator, Converter, Timestamp, Generator, Text Tools, QR Code, Emoji; query `tools.run`). Counter, Dictionary
  (offline spelling) and Shortcuts too: all 46 Linux dock widgets (Simulators is macOS only). The e2e builds every starter dock and every tool tile.
- Tiles (GNOME): size picker (Ctrl+Alt+Space; arrows, Shift+arrows, drag, Enter), Todo mode (Ctrl+Alt+B, refit
  Ctrl+Alt+N), Super+right-drag resize while on, drag-away restores the old size, Ctrl+Alt+Super+1-4 restore
  layouts, and a layout comes back when its displays are plugged in. Grid and strip settings in the Settings app.
- Settings app → Dock → Tiles: the dock's items in order (move up / down, remove) and adding an app, a dock
  widget, a folder or a separator.
- COSMIC Tiles is out of v1 (no protocol to move other clients' windows); see docs/plan/cosmic.md.
- Dev box (Pop!_OS COSMIC) has no `just`, Node or gnome-shell: run recipe commands directly; e2e runs in CI.
