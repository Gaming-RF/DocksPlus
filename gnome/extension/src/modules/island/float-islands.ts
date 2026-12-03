// Floating islands: a pill at the top centre of every monitor without a visible top bar (other monitors, full-screen apps),
// shown only while something is live; a click opens the island panel there.

import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { Compact } from './compact.js';

const TOP_GAP = 6;
const TRACE = GLib.getenv('DOCKPLUS_E2E_TABS') !== null;

interface Float {
    monitor: number;
    pill: St.Button;
    compact: Compact;
}

export class FloatIslands {
    private floats: Float[] = [];
    private readonly sigs: [{ disconnect(id: number): void }, number][] = [];

    /** `openAt` opens the island panel centred at x, hanging from y. */
    constructor(private readonly core: CoreClient, private readonly openAt: (x: number, y: number) => void) {
        this.sigs.push(
            [Main.layoutManager, Main.layoutManager.connect('monitors-changed', () => this.build())],
            [global.display, global.display.connect('in-fullscreen-changed', () => this.sync())],
        );
        this.build();
    }

    /** One pill per monitor; the primary's only matters while it is full screen (the top bar hides then). */
    private build(): void {
        this.clear();
        Main.layoutManager.monitors.forEach((_m, i) => {
            const compact = new Compact(this.core);
            const pill = new St.Button({ style_class: 'dp-island dp-island-float', accessible_name: 'DockPlus island', can_focus: false, child: compact.actor, visible: false });
            Main.layoutManager.addTopChrome(pill, { trackFullscreen: false });
            pill.connect('clicked', () => {
                const [x, y] = pill.get_transformed_position();
                const [w, h] = pill.get_transformed_size();
                this.openAt(x + w / 2, y + h);
            });
            pill.connect('notify::width', () => this.place(i, pill));
            compact.onLive = () => this.sync();
            compact.reload();
            this.floats.push({ monitor: i, pill, compact });
        });
        this.sync();
    }

    private place(i: number, pill: St.Button): void {
        const m = Main.layoutManager.monitors[i];
        if (m) pill.set_position(Math.round(m.x + (m.width - pill.width) / 2), m.y + TOP_GAP);
    }

    private sync(): void {
        const primary = Main.layoutManager.primaryIndex;
        let shown = 0;
        for (const f of this.floats) {
            const m = Main.layoutManager.monitors[f.monitor];
            const noBar = f.monitor !== primary || (m as unknown as { inFullscreen: boolean })?.inFullscreen === true;
            f.pill.visible = noBar && f.compact.live;
            if (f.pill.visible) { this.place(f.monitor, f.pill); shown++; }
        }
        if (TRACE) console.log(`DockPlus island: floating pills ${shown} of ${this.floats.length} monitors`);
    }

    private clear(): void {
        for (const f of this.floats) {
            f.compact.destroy();
            Main.layoutManager.removeChrome(f.pill);
            f.pill.destroy();
        }
        this.floats = [];
    }

    destroy(): void {
        this.sigs.splice(0).forEach(([o, id]) => o.disconnect(id));
        this.clear();
    }
}
