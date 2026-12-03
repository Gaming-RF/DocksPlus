// Dock tool tiles: Shelf, Clipboard, Keep Awake, Color Picker, Mirror, Lock & Sleep, Appearance, Spaces, Sound, Mic & Camera, Breathe, quick tools…

import Clutter from 'gi://Clutter';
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
import { QUICK, QuickCard } from './quick-tiles.js';
import { shortcutsCard } from './shortcuts-card.js';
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
const privacy = () => new Gio.Settings({ schema_id: 'org.gnome.desktop.privacy' });

interface ExtensionManager {
    lookup(uuid: string): { state: number } | undefined;
    enableExtension(uuid: string): boolean;
    disableExtension(uuid: string): boolean;
    connect(sig: string, fn: () => void): number;
    disconnect(id: number): void;
}
const extensions = () => (Main as unknown as { extensionManager: ExtensionManager }).extensionManager;
/** Desktop icons on GNOME come from an extension (Ubuntu ships DING); none = nothing to switch. */
const DING = ['ding@rastersoft.com', 'gtk4-ding@smedius.gitlab.com', 'desktop-icons@csoriano'];
const dingUuid = () => DING.find(u => extensions().lookup(u));

/** Breathe: the card's dot grows for 4 s and shrinks for 6 s until the card closes. */
function breathe(): CardContent {
    const box = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-breathe' });
    const dot = new St.Widget({ style_class: 'dp-dock-breathe-dot', width: 120, height: 120, x_align: Clutter.ActorAlign.CENTER });
    const say = new St.Label({ text: 'Breathe in', x_align: Clutter.ActorAlign.CENTER });
    box.add_child(dot);
    box.add_child(say);
    dot.set_pivot_point(0.5, 0.5);
    // A timer drives the rhythm: ease() completes at once when animations are off, so it can't chain itself.
    let timer = 0;
    const cycle = (inhale: boolean) => {
        const ms = inhale ? 4000 : 6000;
        say.text = inhale ? 'Breathe in' : 'Breathe out';
        (dot as unknown as { ease(p: object): void }).ease({
            scale_x: inhale ? 1 : 0.45, scale_y: inhale ? 1 : 0.45, duration: ms, mode: Clutter.AnimationMode.EASE_IN_OUT_SINE,
        });
        timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => { cycle(!inhale); return GLib.SOURCE_REMOVE; });
    };
    dot.set_scale(0.45, 0.45);
    cycle(true);
    return { actor: box, destroy: () => { GLib.source_remove(timer); box.destroy(); } };
}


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
    mic_camera: {
        name: 'Mic & Camera', icon: 'recording',
        label: (t, set) => {
            const g = privacy();
            const draw = () => set(g.get_boolean('disable-microphone') || g.get_boolean('disable-camera') ? 'Blocked' : 'Allowed');
            const ids = ['disable-microphone', 'disable-camera'].map(k => g.connect(`changed::${k}`, draw));
            draw();
            void t;
            return () => ids.forEach(i => g.disconnect(i));
        },
        card: () => buttons([
            ['Block or allow the microphone', () => { const g = privacy(); g.set_boolean('disable-microphone', !g.get_boolean('disable-microphone')); }],
            ['Block or allow the camera', () => { const g = privacy(); g.set_boolean('disable-camera', !g.get_boolean('disable-camera')); }],
        ]),
    },
    desktop_icons: {
        name: 'Desktop Icons', icon: 'spaces',
        label: (_t, set) => {
            const em = extensions();
            const draw = () => { const u = dingUuid(); set(!u ? 'None' : em.lookup(u)?.state === 1 ? 'Shown' : 'Hidden'); };
            const id = em.connect('extension-state-changed', draw);
            draw();
            return () => em.disconnect(id);
        },
        quick: () => {
            const u = dingUuid();
            if (!u) return;
            const em = extensions();
            (em.lookup(u)?.state === 1 ? em.disableExtension(u) : em.enableExtension(u));
        },
    },
    breathe: { name: 'Breathe', icon: 'focus', card: () => breathe() },
    shortcuts: { name: 'Shortcuts', icon: 'input-keyboard-symbolic', card: () => shortcutsCard() },
    counter: {
        name: 'Counter', icon: 'list-add-symbolic',
        label: (t, set) => {
            t.listen('counter.changed', c => set(String(c.count)));
            t.present(up => { if (up) t.api.counterGet().then(c => set(String(c.count))).catch(log); });
        },
        quick: c => { c.api.counterAdd({ by: 1 }).catch(log); },
        card: c => buttons([
            ['+1', () => { c.api.counterAdd({ by: 1 }).catch(log); }],
            ['−1', () => { c.api.counterAdd({ by: -1 }).catch(log); }],
            ['Reset to 0', () => { c.api.counterSet({ count: 0 }).catch(log); }],
        ]),
    },
    controls: {
        name: 'Controls', icon: 'spaces',
        quick: () => (Main.panel.statusArea as unknown as Record<string, { menu: { toggle(): void } }>).quickSettings?.menu.toggle(),
    },
};

for (const [id, q] of Object.entries(QUICK))
    SPECS[id] = { name: q.name, icon: q.icon, card: c => new QuickCard(c, id) };

/** Every tool that has a card, for the e2e self-test. */
export function toolCards(): [string, NonNullable<Spec['card']>][] {
    return Object.entries(SPECS).flatMap(([id, s]) => (s.card ? [[id, s.card] as [string, NonNullable<Spec['card']>]] : []));
}

/** null for tools not built on GNOME (they are skipped). */
export function buildToolTile(core: CoreClient, id: string, size: number, card: DockCard): Tile | null {
    const spec = SPECS[id];
    return spec ? new ToolTile(core, id, size, card, spec) : null;
}
