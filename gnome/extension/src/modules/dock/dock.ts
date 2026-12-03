// Dock module: glass dock on the primary monitor's edge (struts unless auto-hide); items come from the core's dock.state.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { DockState } from '../../gen/api.js';
import { Genie } from './dock-genie.js';
import { DockRow } from './dock-row.js';
import { dockSelfTest } from './dock-selftest.js';

export const SURFACE = 'dock';
const MARGIN = 8;
const HIDE_DELAY_MS = 700;
const EDGE_PX = 2;
/** DOCKPLUS_DOCK_TRACE=1 logs every placement (e2e checks the dock fits the screen). */
const TRACE = GLib.getenv('DOCKPLUS_DOCK_TRACE') !== null;

export class DockModule {
    private readonly actor: St.Widget;
    private readonly row: DockRow;
    private readonly genie: Genie;
    private readonly edge: St.Widget;
    private readonly offs: (() => void)[] = [];
    private readonly sigs: [{ disconnect(id: number): void }, number][] = [];
    private state: DockState | null = null;
    private chromed = false;
    private hidden = false;
    private hideId = 0;
    private placeId = 0;

    constructor(private readonly core: CoreClient) {
        this.row = new DockRow(core);
        this.genie = new Genie(w => this.row.iconRect(w), () => (this.state?.settings.position ?? 'bottom') as 'bottom' | 'left' | 'right');
        this.actor = new St.Widget({ style_class: 'dp-dock', reactive: true, track_hover: true, layout_manager: new Clutter.BinLayout() });
        this.actor.add_child(this.row.actor);
        // Thin strip on the edge that brings an auto-hidden dock back.
        this.edge = new St.Widget({ reactive: true, track_hover: true, visible: false });
        Main.layoutManager.addTopChrome(this.edge);
        this.edge.connect('notify::hover', () => { if (this.edge.hover) this.reveal(); });
        this.actor.connect('notify::hover', () => this.onHover());
        // Re-place after layout, not during it: place() may rebuild the row at a smaller icon size.
        this.row.actor.connect('notify::allocation', () => this.placeSoon());

        // The overview's dash does the same job; it comes back on disable.
        Main.overview.dash.hide();
        this.sigs.push([Main.layoutManager, Main.layoutManager.connect('monitors-changed', () => this.place())]);
        this.offs.push(
            core.on('dock.state', s => this.apply(s)),
            core.onPresence(up => {
                if (!up) return;
                core.api.surfaceVisible({ surface: SURFACE, visible: true }).catch(logError);
                core.api.dockState().then(s => this.apply(s)).catch(logError);
            }),
        );
    }

    private apply(s: DockState): void {
        if (!s.apps_seeded) {
            // First run: the user's GNOME favourites become the pinned apps, in front of the defaults.
            const favs = AppFavorites.getAppFavorites().getFavorites().map(a => ({ kind: 'app', id: a.get_id() }));
            this.core.api.dockSetItems({ items: [...favs, ...s.items] }).catch(logError);
            return;
        }
        const first = !this.state;
        this.state = s;
        this.row.apply(s);
        this.genie.on = s.settings.animation === 'genie';
        if (first && GLib.getenv('DOCKPLUS_E2E_TABS')) dockSelfTest(this.core, this.row, s);
        this.actor.style_class = `dp-dock dp-dock-${s.settings.position}`;
        this.setChrome(!s.settings.autohide);
        this.place();
        if (!s.settings.autohide) this.reveal();
    }

    /** Struts only when the dock always shows; an auto-hiding dock floats over windows. */
    private setChrome(struts: boolean): void {
        if (this.chromed) Main.layoutManager.removeChrome(this.actor);
        Main.layoutManager.addChrome(this.actor, { affectsStruts: struts, trackFullscreen: true });
        this.chromed = true;
        this.edge.visible = !struts;
    }

    private placeSoon(): void {
        if (this.placeId) return;
        this.placeId = GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            this.placeId = 0;
            this.place();
            return GLib.SOURCE_REMOVE;
        });
    }

    private place(): void {
        const mon = Main.layoutManager.primaryMonitor;
        if (!mon || !this.state) return;
        const pos = this.state.settings.position;
        // Measure the content, not the size we fixed last time (a fixed size is what Clutter would report back).
        this.actor.set_size(-1, -1);
        let [, natW] = this.actor.get_preferred_width(-1);
        let [, natH] = this.actor.get_preferred_height(natW);
        // Too many icons for the screen: shrink them (and grow back when there is room) instead of running off the edge.
        const avail = pos === 'bottom' ? mon.width - 2 * MARGIN : mon.height - Main.panel.height - 2 * MARGIN;
        if (this.row.fitTo(avail, pos === 'bottom' ? natW : natH)) {
            [, natW] = this.actor.get_preferred_width(-1);
            [, natH] = this.actor.get_preferred_height(natW);
        }
        let x: number, y: number;
        if (pos === 'bottom') {
            x = mon.x + (mon.width - natW) / 2;
            y = mon.y + mon.height - natH - MARGIN;
            this.edge.set_position(mon.x, mon.y + mon.height - EDGE_PX);
            this.edge.set_size(mon.width, EDGE_PX);
        } else {
            x = pos === 'left' ? mon.x + MARGIN : mon.x + mon.width - natW - MARGIN;
            y = mon.y + Main.panel.height + (mon.height - Main.panel.height - natH) / 2;
            this.edge.set_position(pos === 'left' ? mon.x : mon.x + mon.width - EDGE_PX, mon.y);
            this.edge.set_size(EDGE_PX, mon.height);
        }
        this.actor.set_position(Math.round(x), Math.round(y));
        this.actor.set_size(natW, natH);
        if (TRACE) console.log(`DockPlus dock: placed ${pos} ${Math.round(natW)}x${Math.round(natH)} icon ${this.row.iconSize} room ${Math.round(avail)} pages ${this.row.pages}`);
        if (this.hidden) this.slide(true);
    }

    private onHover(): void {
        if (!this.state?.settings.autohide) return;
        if (this.actor.hover || this.row.busy) {
            if (this.hideId) GLib.source_remove(this.hideId);
            this.hideId = 0;
        } else if (!this.hideId) {
            this.hideId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, HIDE_DELAY_MS, () => {
                this.hideId = 0;
                if (!this.actor.hover && !this.row.busy) this.slide(true);
                return GLib.SOURCE_REMOVE;
            });
        }
    }

    private reveal(): void {
        this.slide(false);
        this.onHover();
    }

    private slide(hide: boolean): void {
        this.hidden = hide;
        const pos = this.state?.settings.position ?? 'bottom';
        const d = hide ? (pos === 'bottom' ? this.actor.height : this.actor.width) + MARGIN : 0;
        const target = pos === 'bottom' ? { translation_x: 0, translation_y: d } : { translation_y: 0, translation_x: pos === 'left' ? -d : d };
        (this.actor as unknown as { ease(p: object): void }).ease({ ...target, duration: 200, mode: Clutter.AnimationMode.EASE_OUT_QUAD });
    }

    destroy(): void {
        this.genie.destroy();
        if (this.hideId) GLib.source_remove(this.hideId);
        if (this.placeId) GLib.source_remove(this.placeId);
        this.offs.splice(0).forEach(off => off());
        this.sigs.splice(0).forEach(([o, id]) => o.disconnect(id));
        if (this.core.up) this.core.api.surfaceVisible({ surface: SURFACE, visible: false }).catch(() => {});
        Main.overview.dash.show();
        if (TRACE) console.log(`DockPlus dock: gone, GNOME dash visible ${Main.overview.dash.visible}`);
        this.row.destroy();
        if (this.chromed) Main.layoutManager.removeChrome(this.actor);
        Main.layoutManager.removeChrome(this.edge);
        this.edge.destroy();
        this.actor.destroy();
    }
}

export function logError(e: unknown): void {
    console.error(`DockPlus dock: ${e}`);
}
