// Dock Shortcuts tile card: the desktop's own key shortcuts (window manager, shell, media keys) and DockPlus's, read live.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import St from 'gi://St';

import { CardContent } from './dock-card.js';

const SCHEMAS: [string, string][] = [
    ['org.gnome.shell.keybindings', 'Shell'],
    ['org.gnome.desktop.wm.keybindings', 'Windows'],
    ['org.gnome.settings-daemon.plugins.media-keys', 'Keys'],
];

/** "switch-to-workspace-left" -> "Switch to workspace left". */
function title(key: string): string {
    const t = key.replace(/-/g, ' ');
    return t.charAt(0).toUpperCase() + t.slice(1);
}

/** "<Super><Shift>Page_Down" -> "Super+Shift+Page Down". */
export function pretty(accel: string): string {
    return accel.replace(/<([^>]+)>/g, '$1+').replace(/_/g, ' ').replace(/Primary/g, 'Ctrl').replace(/Control/g, 'Ctrl');
}

function rows(): [string, string, string][] {
    const out: [string, string, string][] = [];
    const src = Gio.SettingsSchemaSource.get_default();
    for (const [id, group] of SCHEMAS) {
        const schema = src?.lookup(id, true);
        if (!schema) continue;
        const s = new Gio.Settings({ schema_id: id });
        for (const key of schema.list_keys()) {
            const v = s.get_value(key);
            if (v.get_type_string() !== 'as') continue;
            const accels = (v.deep_unpack() as string[]).filter(a => a);
            if (accels.length) out.push([group, title(key), accels.map(pretty).join(', ')]);
        }
    }
    return out;
}

export function shortcutsCard(): CardContent {
    const box = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-quick' });
    const entry = new St.Entry({ hint_text: 'Search shortcuts', can_focus: true, style_class: 'dp-dock-quick-entry' });
    const list = new St.BoxLayout({ vertical: true });
    const scroll = new St.ScrollView({ style_class: 'dp-dock-quick-scroll', hscrollbar_policy: St.PolicyType.NEVER });
    scroll.set_child(list);
    box.add_child(entry);
    box.add_child(scroll);
    const all = rows();
    const draw = () => {
        list.destroy_all_children();
        const q = (entry.text ?? '').toLowerCase();
        for (const [group, name, keys] of all.filter(r => r.join(' ').toLowerCase().includes(q)).slice(0, 60)) {
            const row = new St.BoxLayout({ style_class: 'dp-dock-quick-line' });
            row.add_child(new St.Label({ text: `${name}`, x_expand: true, y_align: Clutter.ActorAlign.CENTER }));
            row.add_child(new St.Label({ text: keys, style_class: 'dp-dock-quick-label', y_align: Clutter.ActorAlign.CENTER }));
            row.accessible_name = `${group}: ${name}, ${keys}`;
            list.add_child(row);
        }
    };
    entry.clutter_text.connect('text-changed', draw);
    draw();
    return { actor: box, destroy: () => box.destroy() };
}
