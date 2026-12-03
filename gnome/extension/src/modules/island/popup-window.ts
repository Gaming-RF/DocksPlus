// Popup windows (Terminal, Mirror): starts the GJS helper and pins its window under the island, above other windows.

import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const IDS: Record<string, string> = {
    terminal: 'io.github.gaming_rf.DockPlus.Terminal',
    mirror: 'io.github.gaming_rf.DockPlus.Mirror',
};
const GAP = 6;

/** Folder of the built extension (this bundle is dist/extension.js). */
function extensionDir(): string {
    const [path] = GLib.filename_from_uri(import.meta.url);
    return GLib.path_get_dirname(path);
}

export class PopupWindows {
    private readonly createdId: number;
    private anchor: [number, number] = [0, 0];

    constructor() {
        this.createdId = global.display.connect('window-created', (_d: unknown, w: Meta.Window) => this.place(w));
    }

    setAnchor(x: number, y: number): void {
        this.anchor = [x, y];
    }

    /** Open (or, if open, close) the popup; it appears centred under the anchor. */
    toggle(mode: 'terminal' | 'mirror'): void {
        const gjs = GLib.find_program_in_path('gjs');
        if (!gjs) {
            Main.notify('DockPlus', 'The terminal and mirror need gjs (sudo apt install gjs).');
            return;
        }
        try {
            GLib.spawn_async(null, [gjs, '-m', `${extensionDir()}/popup/dockplus-popup.js`, mode], null, GLib.SpawnFlags.DEFAULT, null);
        } catch (e) {
            console.error(`DockPlus popup: ${e}`);
        }
    }

    private place(w: Meta.Window): void {
        const id = w.get_wm_class() ?? '';
        if (!id) {
            // Wayland clients name themselves (app id) a moment after the window exists.
            const nid = w.connect('notify::wm-class', () => { w.disconnect(nid); this.place(w); });
            return;
        }
        if (!Object.values(IDS).includes(id)) return;
        const go = () => {
            const r = w.get_frame_rect();
            const mon = Main.layoutManager.primaryMonitor!;
            const x = Math.min(Math.max(mon.x + 8, this.anchor[0] - r.width / 2), mon.x + mon.width - r.width - 8);
            w.move_frame(true, Math.round(x), Math.round(this.anchor[1] + GAP));
            w.make_above();
            w.stick();
            Main.activateWindow(w);
            if (GLib.getenv('DOCKPLUS_E2E_TABS')) console.log(`DockPlus popup: placed ${id} at ${Math.round(x)},${Math.round(this.anchor[1] + GAP)}`);
        };
        // Place once the window has a size (it may already have one when the app id arrives late).
        if (w.get_frame_rect().width > 0) go();
        else {
            const sid = w.connect('size-changed', () => { w.disconnect(sid); go(); });
        }
    }

    destroy(): void {
        global.display.disconnect(this.createdId);
    }
}

let popups: PopupWindows | null = null;

/** The island starts this so popup windows get placed however they were opened. */
export function startPopups(): void {
    popups ??= new PopupWindows();
    const mon = Main.layoutManager.primaryMonitor;
    if (mon) popups.setAnchor(mon.x + mon.width / 2, mon.y + Main.panel.height);
}

/** Toggle a popup under the top bar's centre (where the island sits). */
export function togglePopup(mode: 'terminal' | 'mirror'): void {
    startPopups();
    popups!.toggle(mode);
}

export function stopPopups(): void {
    popups?.destroy();
    popups = null;
}
