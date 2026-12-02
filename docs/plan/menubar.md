# Module: MenuBar

33 small live items in the menu bar / GNOME top bar, five display styles, fixed widths, glass panel
on click. Items: `catalog/menubar.toml`.

Styles: Symbol, Figure ("32%"), Graph, Graph+figure, Labelled. Default on: Overview, CPU, Memory.
Read-only: Git never commits, Docker never starts/stops, Sensors never sets fans.
Budget: < 1% of one core, ~12 MB with defaults.

## macOS
One NSStatusItem per item, fixed length from widest tabular string; graphs drawn into a small NSImage
per tick. NSPopover-style glass panels; ⌘-drag removes. Colour picking via NSColorSampler.

## GNOME
One `PanelMenu.Button` per item in `Main.panel` right box; fixed natural_width; graphs with
`St.DrawingArea` + Cairo. Panels as PopupMenu with glass style. Colour pick via
`org.gnome.Shell.Screenshot.PickColor`. Reminders: EDS tasks. Eject: `Gio.VolumeMonitor`.

## Gate (phase 2)
Defaults < 1% CPU / ~12 MB.

**COSMIC:** one panel applet per item; Timers built. See `cosmic.md`.
