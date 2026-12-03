// "Settings" in GNOME's Extensions app: opens the DockPlus Settings app (all settings live there and in the core).

import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';
import { ExtensionPreferences, gettext as _ } from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

const APP_ID = 'io.github.gaming_rf.DockPlus.Settings';

/** Start the Settings app; false when it is not installed. */
function launch(): boolean {
    try {
        const info = Gio.AppInfo.get_all().find(a => a.get_id() === `${APP_ID}.desktop`);
        if (info) return info.launch([], null);
        const bin = GLib.find_program_in_path('dockplus-settings') ?? `${GLib.get_home_dir()}/.local/bin/dockplus-settings`;
        if (!GLib.file_test(bin, GLib.FileTest.IS_EXECUTABLE)) return false;
        return GLib.spawn_async(null, [bin], null, GLib.SpawnFlags.DEFAULT, null)[0];
    } catch (e) {
        console.error(`DockPlus prefs: ${e}`);
        return false;
    }
}

export default class DockPlusPrefs extends ExtensionPreferences {
    fillPreferencesWindow(window: Adw.PreferencesWindow): void {
        const page = new Adw.PreferencesPage();
        const group = new Adw.PreferencesGroup({
            title: _('DockPlus Settings'),
            description: _('DockPlus has its own Settings app for the dock, island, widgets, tiles and the rest.'),
        });
        const button = new Gtk.Button({ label: _('Open DockPlus Settings'), halign: Gtk.Align.START, css_classes: ['suggested-action', 'pill'] });
        const missing = new Gtk.Label({
            label: _('The Settings app is not installed. Run ./install.sh from the DockPlus folder, or install the dockplus package.'),
            wrap: true, xalign: 0, visible: false, css_classes: ['dim-label'],
        });
        button.connect('clicked', () => {
            if (launch()) window.close();
            else missing.visible = true;
        });
        group.add(button);
        group.add(missing);
        page.add(group);
        window.add(page);
        // Opening the app is what the button is for: do it straight away, and close this window if it worked.
        GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            if (launch()) window.close();
            else missing.visible = true;
            return GLib.SOURCE_REMOVE;
        });
    }
}
