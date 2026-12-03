// Island module: black pill in the top bar centre (floating pills elsewhere); hover or click opens the tab panel; never takes the keyboard unasked.

import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { IslandState } from '../../gen/api.js';
import { CalendarFeed } from './calendar-feed.js';
import { Compact } from './compact.js';
import { FloatIslands } from './float-islands.js';
import { IslandPanel } from './island-panel.js';
import { startPopups, stopPopups } from './popup-window.js';
import { Signs } from './signs.js';
import { SystemSigns } from './signs-system.js';
import { stopPicker } from './tabs/colour-picker-tab.js';

export const SURFACE = 'island';
const DWELL_MS = 200;
const LEAVE_MS = 300;

export class IslandModule {
    private readonly pill: St.Button;
    private readonly compact: Compact;
    private readonly panel: IslandPanel;
    private readonly signs: Signs;
    private readonly systemSigns: SystemSigns;
    private readonly calendar: CalendarFeed;
    private readonly floats: FloatIslands;
    private readonly offs: (() => void)[] = [];
    private dwellId = 0;
    private leaveId = 0;

    constructor(private readonly core: CoreClient) {
        this.compact = new Compact(core);
        this.pill = new St.Button({ style_class: 'dp-island', accessible_name: 'DockPlus island', reactive: true, track_hover: true, can_focus: false, child: this.compact.actor });
        // The clock keeps its place; the island sits just before it.
        const centre = (Main.panel as unknown as { _centerBox: St.BoxLayout })._centerBox;
        centre.insert_child_at_index(this.pill, 0);

        this.panel = new IslandPanel(core, () => this.collapseSoon());
        this.signs = new Signs(this.compact);
        this.systemSigns = new SystemSigns(this.compact);
        this.calendar = new CalendarFeed(core);
        this.floats = new FloatIslands(core, (x, y) => this.panel.open(x, y));
        startPopups();

        this.pill.connect('notify::hover', () => this.onHover());
        this.pill.connect('clicked', () => (this.panel.isOpen ? this.panel.close() : this.open()));
        this.panel.actor.connect('notify::hover', () => this.onHover());

        this.offs.push(
            core.on('island.state', s => this.apply(s)),
            core.onPresence(up => this.onPresence(up)),
        );
    }

    private onPresence(up: boolean): void {
        this.compact.setUp(up);
        if (!up) return;
        this.core.api.surfaceVisible({ surface: SURFACE, visible: true }).catch(logError);
        // Battery, downloads and devices feed the charging / download / headphones activities; cheap and dropped when we go.
        for (const provider of ['battery', 'downloads', 'devices'])
            this.core.api.providerWatch({ provider, surface: SURFACE, on: true }).catch(logError);
        this.calendar.resend();
        this.core.api.islandState().then(s => this.apply(s)).catch(logError);
        this.compact.reload();
        if (GLib.getenv('DOCKPLUS_E2E_TABS')) {
            const [x, y] = this.pill.get_transformed_position();
            this.panel.selfTest(x, y + 30);
        }
    }

    private apply(s: IslandState): void {
        this.panel.setTabs(s.tabs);
        this.signs.setOn(s.signs);
        this.systemSigns.setOn(s.signs);
    }

    private onHover(): void {
        const inside = this.pill.hover || this.panel.actor.hover;
        if (inside) {
            this.clear('leaveId');
            if (!this.panel.isOpen && !this.dwellId)
                this.dwellId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, DWELL_MS, () => {
                    this.dwellId = 0;
                    if (this.pill.hover) this.open();
                    return GLib.SOURCE_REMOVE;
                });
        } else {
            this.clear('dwellId');
            this.collapseSoon();
        }
    }

    /** Close after a short grace period, unless the pointer came back or a text field holds the keyboard. */
    private collapseSoon(): void {
        if (this.leaveId) return;
        this.leaveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, LEAVE_MS, () => {
            this.leaveId = 0;
            if (!this.pill.hover && !this.panel.actor.hover && !this.panel.typing) this.panel.close();
            return GLib.SOURCE_REMOVE;
        });
    }

    private open(): void {
        const [x, y] = this.pill.get_transformed_position();
        const [w, h] = this.pill.get_transformed_size();
        this.panel.open(x + w / 2, y + h);
    }

    private clear(key: 'dwellId' | 'leaveId'): void {
        if (this[key]) GLib.source_remove(this[key]);
        this[key] = 0;
    }

    destroy(): void {
        this.clear('dwellId');
        this.clear('leaveId');
        this.offs.splice(0).forEach(off => off());
        if (this.core.up) this.core.api.surfaceVisible({ surface: SURFACE, visible: false }).catch(() => {});
        this.signs.destroy();
        this.systemSigns.destroy();
        this.calendar.destroy();
        this.floats.destroy();
        stopPicker();
        stopPopups();
        this.panel.destroy();
        this.compact.destroy();
        this.pill.destroy();
    }
}

export function logError(e: unknown): void {
    console.error(`DockPlus island: ${e}`);
}
