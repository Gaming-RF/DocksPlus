// e2e helper window (GJS, GTK 4): app id io.github.gaming_rf.DockPlusE2E; minimizes itself, then quits (the shell restores it in e2e).
imports.gi.versions.Gtk = '4.0';
const { Gtk, GLib } = imports.gi;

const app = new Gtk.Application({ application_id: 'io.github.gaming_rf.DockPlusE2E' });
app.connect('activate', () => {
    const win = new Gtk.ApplicationWindow({ application: app, title: 'DockPlus e2e', default_width: 480, default_height: 320 });
    win.present();
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1500, () => { win.minimize(); return GLib.SOURCE_REMOVE; });
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, 4500, () => { app.quit(); return GLib.SOURCE_REMOVE; });
});
app.run([]);
