// Dock tool tiles: Shelf, Clipboard, Keep Awake, Color Picker, Mirror, Lock & Sleep, Appearance, Spaces, Sound, Controls.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Volume from 'resource:///org/gnome/shell/ui/status/volume.js';

import { CoreClient } from '../../core-client.js';
import { ICONS } from '../../gen/catalog.js';
import { togglePopup } from '../island/popup-window.js';
import { ClipboardTab } from '../island/tabs/clipboard-tab.js';
import { ColourPickerTab, startPicking } from '../island/tabs/colour-picker-tab.js';
import { KeepAwakeTab } from '../island/tabs/keep-awake-tab.js';
import { ShelfTab } from '../island/tabs/shelf-tab.js';
import { TabHost } from '../island/tabs/tab.js';
import { CardContent, DockCard } from './dock-card.js';
import { Tile, faceLabel } from './tile.js';

function log(e: unknown): void {
    console.error(`DockPlus dock: ${e}`);
}

interface Spec {
    name: string;
    icon: string;
    /** Draws the label now and whenever it changes; returns a teardown. */
    label?: (tile: ToolTile, set: (t: string) => void) => (() => void) | void;
    quick?: (core: CoreClient) => void;
    card?: (core: CoreClient, host: TabHost) => CardContent;
}

class ToolTile extends Tile {
    constructor(core: CoreClient, id: string, size: number, card: DockCard, private readonly spec: Spec) {
        super(core, id, spec.name, size, card);
        this.face.add_child(new St.Icon({ icon_name: ICONS[spec.icon] ?? spec.icon, icon_size: Math.round(size * 0.42), style_class: 'dp-dock-tile-icon' }));
        if (spec.label) {
            const l = faceLabel('');
            this.face.add_child(l);
            const off = spec.label(this, t => { if (!this.gone) l.text = t; });
            if (off) this.later(off);
        }
    }

    listen: Tile['on'] = (topic, fn) => this.on(topic, fn);
    get api() { return this.core.api; }
    present = (fn: (up: boolean) => void) => this.later(this.core.onPresence(fn));

    protected quick(): void {
        if (this.spec.quick) this.spec.quick(this.core);
        else this.openCard();
    }

    protected cardContent(host: TabHost) {
        return this.spec.card ? this.spec.card(this.core, host) : null;
    }
}

function spawn(argv: string[]): void {
    try { GLib.spawn_async(null, argv, null, GLib.SpawnFlags.SEARCH_PATH, null); } catch (e) { log(e); }
}

/** A card of plain buttons. */
function buttons(list: [string, () => void][]): CardContent {
    const box = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-tool-buttons' });
    for (const [label, fn] of list) {
        const b = new St.Button({ label, style_class: 'dp-island-button', can_focus: true, x_expand: true });
        b.connect('clicked', fn);
        box.add_child(b);
    }
    return { actor: box, destroy: () => box.destroy() };
}

const iface = () => new Gio.Settings({ schema_id: 'org.gnome.desktop.interface' });

const SPECS: Record<string, Spec> = {
    shelf: {
        name: 'Shelf', icon: 'shelf',
        label: (t, set) => {
            t.listen('shelf.changed', s => set(String(s.items.length)));
            t.present(up => { if (up) t.api.shelfList().then(l => set(String(l.length))).catch(log); });
        },
        card: (c, h) => new ShelfTab(c, h),
    },
    clipboard: { name: 'Clipboard', icon: 'clipboard', card: (c, h) => new ClipboardTab(c, h) },
    keep_awake: {
        name: 'Keep Awake', icon: 'keep_awake',
        label: (t, set) => {
            t.listen('awake.state', s => set(s.on ? 'On' : 'Off'));
            t.present(up => { if (up) t.api.awakeState().then(s => set(s.on ? 'On' : 'Off')).catch(log); });
        },
        quick: c => { c.api.awakeState().then(s => c.api.awakeSet({ on: !s.on })).catch(log); },
        card: c => new KeepAwakeTab(c),
    },
    color_picker: { name: 'Color Picker', icon: 'colour', quick: c => startPicking(c), card: (c, h) => new ColourPickerTab(c, h) },
    mirror: { name: 'Mirror', icon: 'mirror', quick: () => togglePopup('mirror') },
    lock_sleep: {
        name: 'Lock & Sleep', icon: 'lock_sleep',
        quick: () => spawn(['loginctl', 'lock-session']),
        card: () => buttons([
            ['Lock', () => spawn(['loginctl', 'lock-session'])],
            ['Sleep', () => spawn(['systemctl', 'suspend'])],
            ['Log Out…', () => spawn(['gnome-session-quit', '--logout'])],
        ]),
    },
    appearance: {
        name: 'Appearance', icon: 'appearance',
        label: (_t, set) => {
            const s = iface();
            const draw = () => set(s.get_string('color-scheme') === 'prefer-dark' ? 'Dark' : 'Light');
            const id = s.connect('changed::color-scheme', draw);
            draw();
            return () => s.disconnect(id);
        },
        quick: () => {
            const s = iface();
            s.set_string('color-scheme', s.get_string('color-scheme') === 'prefer-dark' ? 'default' : 'prefer-dark');
        },
    },
    spaces: {
        name: 'Spaces', icon: 'spaces',
        label: (_t, set) => {
            const wm = global.workspace_manager;
            const draw = () => set(`${wm.get_active_workspace_index() + 1} of ${wm.get_n_workspaces()}`);
            const ids = [wm.connect('active-workspace-changed', draw), wm.connect('notify::n-workspaces', draw)];
            draw();
            return () => ids.forEach(i => wm.disconnect(i));
        },
        quick: () => Main.overview.toggle(),
    },
    sound: {
        name: 'Sound', icon: 'volume',
        label: (_t, set) => {
            const mixer = Volume.getMixerControl();
            let sink: any = null;
            let sinkId = 0;
            const draw = () => {
                if (!sink) { set('–'); return; }
                const max = mixer.get_vol_max_norm();
                set(sink.is_muted ? 'Muted' : `${Math.round(100 * sink.volume / max)}%`);
            };
            const follow = () => {
                if (sink && sinkId) sink.disconnect(sinkId);
                sink = mixer.get_default_sink();
                sinkId = sink ? sink.connect('notify', draw) : 0;
                draw();
            };
            const id = mixer.connect('default-sink-changed', follow);
            follow();
            return () => { mixer.disconnect(id); if (sink && sinkId) sink.disconnect(sinkId); };
        },
        quick: () => {
            const sink: any = Volume.getMixerControl().get_default_sink();
            if (sink) sink.change_is_muted(!sink.is_muted);
        },
    },
    controls: {
        name: 'Controls', icon: 'spaces',
        quick: () => (Main.panel.statusArea as unknown as Record<string, { menu: { toggle(): void } }>).quickSettings?.menu.toggle(),
    },
};

/** null for tools not built on GNOME (they are skipped). */
export function buildToolTile(core: CoreClient, id: string, size: number, card: DockCard): Tile | null {
    const spec = SPECS[id];
    return spec ? new ToolTile(core, id, size, card, spec) : null;
}
