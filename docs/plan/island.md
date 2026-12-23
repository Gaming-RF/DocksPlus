# Module: Island

The notch (or a top-centre pill without one, and on all Linux screens) becomes a black surface with
small live activities that opens into a 17-tab panel. Tabs: `catalog/island-tabs.toml`.

## States
- Compact: exactly notch-sized until something is live; then an activity left and/or right.
- Expanded: hover (200 ms dwell) or click opens a black panel with a tab row; moving away closes.
- Never steals the keyboard: only Notes, Clipboard search, Terminal take focus, and only when clicked.
  Stays visible beside full-screen apps.

## Live activities
Now playing, timer counting, charging, download, headphones connecting, meeting within 10 min.
A priority order picks which two show.

## Little signs (each switchable)
Volume/brightness, Caps Lock, mic/camera dot (never hidden), connectivity lost/rejoined,
screen-recording dot, Focus/DND changes.

Sets (Everyday, Developer, Designer, Student, Minimal) turn their tabs on and the rest off.

## macOS
- Borderless NSPanel at `.mainMenu + 1`; notch from `NSScreen.auxiliaryTopLeftArea/RightArea`
  and `safeAreaInsets.top`; pill fallback when insets are zero.
- Hover via tracking area on a transparent strip; non-activating panel.
- Volume/brightness: CoreAudio property listeners + brightness keys; system OSD can't be suppressed — ours sits beside it (documented).
- Mic/camera: `kAudioDevicePropertyDeviceIsRunningSomewhere` + CoreMediaIO.
- Terminal: SwiftTerm in a PTY with the login shell. Mirror: AVCaptureSession only while tab open.

## GNOME
- Pill actor in `Main.panel` centre box or floating top-centre (reference: Nublet).
- Media via MPRIS; volume/brightness via Gvc + brightness D-Bus; replace OSD by overriding
  `Main.osdWindowManager.show` while on.
- Mic/camera: PipeWire node state; screen recording from `org.gnome.Shell.Screencast`.
- Terminal: VTE can't live in the shell → small borderless GTK window anchored under the pill.
- Key focus taken only when a text actor is clicked.

## Gate (phase 3)
Never takes keyboard focus unless a text field is clicked; works on notch, non-notch, multi-monitor.

**COSMIC:** layer-shell pill; see `cosmic.md`.

## Status (phase 3, started 2026-12-02)
- Core: live activities (timer, now playing, charging) with the catalog priority; tabs / sets / signs in settings;
  notes; now playing from MPRIS (`dp-media`, signal-driven) with controls; battery provider (system battery only).
- GNOME: pill before the clock in the top bar centre (follows the primary monitor's panel); hover 200 ms or click
  opens the panel; tabs Home, Now Playing, Timer, Battery, Notes, Stats; signs: volume/brightness (OSD replaced
  while on), Caps Lock. Keyboard: only Notes, only after a click in its text (pushModal; click outside/Esc releases).
- COSMIC: `dockplus-cosmic-shell island`; tabs Home, Now Playing, Timer, Notes; keyboard on demand only after a click in Notes.
- Phase 9 (GNOME): Lyrics, Up Next, Shelf, Clipboard, Color Picker, Keep Awake, Downloads, Devices tabs;
  meeting / download / headphones activities; mic, camera (GNOME 47+ indicator), screen-recording dots;
  connectivity and Do Not Disturb signs. Up Next reads the date menu's loaded range (the shown month), never
  changes it. Lyrics: LRCLIB (or Spicy Lyrics first, with the user's own key: ADR 0008) only when the tab asks,
  lit up word by word when the source has word times; the next word or line is a one-shot timeout (no polling).
  Shelf: shells can't take drops from apps (Wayland DnD stops at the compositor), so files come from the clipboard.
- AI Usage reads local logs only (provider `ai_usage`). Terminal and Mirror are a GJS helper process
  (`gnome/extension/popup/dockplus-popup.js`) the island pins under the pill (`popup-window.ts`).
- Not yet: COSMIC versions of the new tabs and signs; macOS.
