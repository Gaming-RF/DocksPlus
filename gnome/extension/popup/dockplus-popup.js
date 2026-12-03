// DockPlus popups that cannot live in the shell: the island's Terminal (VTE) and Mirror (camera via GStreamer). GJS + GTK 4.
// Usage: gjs -m dockplus-popup.js terminal|mirror. Running it again toggles the window. The extension pins it under the island.

import Gdk from 'gi://Gdk?version=4.0';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';

const mode = ARGV[0] === 'mirror' ? 'mirror' : 'terminal';
const APP_ID = `io.github.gaming_rf.DockPlus.${mode === 'mirror' ? 'Mirror' : 'Terminal'}`;
const CSS = `
window.dockplus-popup { background-color: #000; border-radius: 22px; }
.dockplus-popup-note { color: rgba(255,255,255,0.7); padding: 24px; }
vte-terminal { padding: 10px 14px; }
`;

/** Optional typelib: null when the package is not installed (the window says what to install). */
async function optional(spec) {
    try {
        return (await import(spec)).default;
    } catch (e) {
        return null;
    }
}

function note(text) {
    return new Gtk.Label({ label: text, wrap: true, css_classes: ['dockplus-popup-note'], vexpand: true });
}

async function terminal(win, app) {
    const Vte = await optional('gi://Vte?version=3.91');
    if (!Vte) return note('The terminal needs VTE for GTK 4: sudo apt install gir1.2-vte-3.91 (Fedora: vte291-gtk4).');
    const term = new Vte.Terminal({ hexpand: true, vexpand: true });
    const bg = new Gdk.RGBA();
    bg.parse('#000000');
    const fg = new Gdk.RGBA();
    fg.parse('#f2f2f2');
    term.set_colors(fg, bg, null);
    const shell = GLib.getenv('SHELL') || '/bin/bash';
    term.spawn_async(Vte.PtyFlags.DEFAULT, GLib.get_home_dir(), [shell], null, GLib.SpawnFlags.DEFAULT, null, -1, null, null);
    term.connect('child-exited', () => app.quit());
    win.connect('notify::is-active', () => { if (win.is_active) term.grab_focus(); });
    return term;
}

async function mirror(win) {
    const Gst = await optional('gi://Gst?version=1.0');
    if (!Gst) return note('The mirror needs GStreamer: sudo apt install gir1.2-gstreamer-1.0 gstreamer1.0-gtk4.');
    Gst.init(null);
    let pipeline;
    try {
        pipeline = Gst.parse_launch('v4l2src ! videoconvert ! videoflip method=horizontal-flip ! gtk4paintablesink name=sink');
    } catch (e) {
        return note('No camera, or the GTK 4 video sink is missing (gstreamer1.0-gtk4).');
    }
    const sink = pipeline.get_by_name('sink');
    const picture = new Gtk.Picture({ paintable: sink.paintable, hexpand: true, vexpand: true, content_fit: Gtk.ContentFit.COVER });
    pipeline.set_state(Gst.State.PLAYING);
    // The camera is on only while the window is open.
    win.connect('close-request', () => { pipeline.set_state(Gst.State.NULL); return false; });
    return picture;
}

const app = new Gtk.Application({ application_id: APP_ID, flags: Gio.ApplicationFlags.DEFAULT_FLAGS });
app.connect('activate', async () => {
    const open = app.get_active_window();
    if (open) {
        open.close();
        return;
    }
    const provider = new Gtk.CssProvider();
    provider.load_from_string(CSS);
    Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION);
    const win = new Gtk.ApplicationWindow({
        application: app, decorated: false, resizable: false, default_width: 580, default_height: mode === 'mirror' ? 330 : 280,
        title: mode === 'mirror' ? 'DockPlus Mirror' : 'DockPlus Terminal', css_classes: ['dockplus-popup'],
    });
    const keys = new Gtk.EventControllerKey();
    keys.connect('key-pressed', (_c, keyval, _code, state) => {
        const ctrlShift = Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.SHIFT_MASK;
        const closeKey = mode === 'mirror' ? keyval === Gdk.KEY_Escape : (state & ctrlShift) === ctrlShift && keyval === Gdk.KEY_W;
        if (closeKey) win.close();
        return closeKey;
    });
    win.add_controller(keys);
    win.set_child(mode === 'mirror' ? await mirror(win) : await terminal(win, app));
    win.present();
});
app.run([]);
