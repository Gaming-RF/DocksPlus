// Tiles snap areas: while a window is dragged, a glass preview names the target ("Left half"); letting go there snaps it. Ctrl skips.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { TilePlace, TileRect, TileZone } from '../../gen/api.js';
import { alive, forget, logError, place, preSnap, rectOf, screens, snappedPre, tileable, workAreas } from './tiles-window.js';

const POLL_MS = 40;
const PREVIEW_MS = 140;

function inRect(x: number, y: number, r: TileRect): boolean {
    return x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
}

export class TilesSnap {
    private readonly preview: St.Widget;
    private readonly label: St.Label;
    private readonly sigs: number[] = [];
    private zones: TileZone[][] = [];
    private pollId = 0;
    private win: Meta.Window | null = null;
    private from: TileRect | null = null;
    private key = '';
    private target: TilePlace | null = null;
    private seq = 0;
    /** Pre-snap size of a snapped window being dragged off (restored when it lands elsewhere). */
    private away: TileRect | null = null;
    private startRect: TileRect | null = null;

    constructor(private readonly core: CoreClient, private readonly on: () => boolean) {
        this.label = new St.Label({ style_class: 'dp-tiles-preview-label', x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER });
        this.preview = new St.Widget({ style_class: 'dp-tiles-preview', visible: false, layout_manager: new Clutter.BinLayout() });
        this.preview.add_child(this.label);
        Main.layoutManager.uiGroup.add_child(this.preview);
        this.sigs.push(
            global.display.connect('grab-op-begin', (_d, win, op) => this.begin(win, op)),
            global.display.connect('grab-op-end', () => this.end()),
        );
    }

    private begin(win: Meta.Window, op: Meta.GrabOp): void {
        if (!this.on() || !tileable(win) || (op !== Meta.GrabOp.MOVING && op !== Meta.GrabOp.MOVING_UNCONSTRAINED)) return;
        this.win = win;
        this.from = preSnap(win) ?? rectOf(win.get_frame_rect());
        this.away = snappedPre(win);
        this.startRect = rectOf(win.get_frame_rect());
        this.key = '';
        this.target = null;
        const work = workAreas(win);
        const scr = screens();
        Promise.all(work.map((w, i) => this.core.api.tilesZones({ work: w, screen: scr[i] })))
            .then(z => { this.zones = z; })
            .catch(logError);
        this.pollId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, POLL_MS, () => {
            this.poll();
            return GLib.SOURCE_CONTINUE;
        });
    }

    private poll(): void {
        const [x, y, mods] = global.get_pointer();
        let key = '';
        let mon = -1;
        let area = '';
        if (!(mods & Clutter.ModifierType.CONTROL_MASK)) {
            for (const [i, zs] of this.zones.entries()) {
                const z = zs.find(z => inRect(x, y, z.rect));
                if (z) { mon = i; area = z.area; key = `${i}:${z.area}`; break; }
            }
        }
        if (key === this.key) return;
        this.key = key;
        this.target = null;
        const seq = ++this.seq;
        if (!key || !this.win) { this.hide(); return; }
        const window = rectOf(this.win.get_frame_rect());
        this.core.api.tilesPlace({ action: '', area, window, monitors: workAreas(this.win), monitor: mon, pre_snap: this.from, previous: null })
            .then(p => {
                if (seq !== this.seq) return; // pointer moved on
                this.target = p;
                if (p) this.show(p);
                else this.hide();
            })
            .catch(logError);
    }

    private show(p: TilePlace): void {
        this.label.text = p.name;
        const r = p.rect;
        if (!this.preview.visible) {
            this.preview.set_position(r.x + r.w / 4, r.y + r.h / 4);
            this.preview.set_size(r.w / 2, r.h / 2);
            this.preview.opacity = 0;
            this.preview.show();
        }
        Main.layoutManager.uiGroup.set_child_above_sibling(this.preview, null);
        (this.preview as any).ease({ x: r.x, y: r.y, width: r.w, height: r.h, opacity: 255, duration: PREVIEW_MS, mode: Clutter.AnimationMode.EASE_OUT_QUAD });
    }

    private hide(): void {
        if (!this.preview.visible) return;
        (this.preview as any).ease({ opacity: 0, duration: PREVIEW_MS, mode: Clutter.AnimationMode.EASE_OUT_QUAD, onComplete: () => this.preview.hide() });
    }

    private end(): void {
        if (this.pollId) GLib.source_remove(this.pollId);
        this.pollId = 0;
        this.seq++;
        const { win, target, from, away, startRect } = this;
        this.win = null;
        this.target = null;
        this.away = null;
        this.key = '';
        this.hide();
        // Mutter finishes the drag first; then the window snaps, or a snapped one dragged off gets its old size back.
        if (win && target && from) GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            if (alive(win)) place(win, target, from);
            return GLib.SOURCE_REMOVE;
        });
        else if (win && away && startRect) GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            if (!alive(win)) return GLib.SOURCE_REMOVE;
            const r = rectOf(win.get_frame_rect());
            if (Math.abs(r.x - startRect.x) + Math.abs(r.y - startRect.y) < 24) return GLib.SOURCE_REMOVE; // barely moved
            const [px] = global.get_pointer();
            const x = Math.round(px - (px - r.x) * away.w / Math.max(1, r.w));
            forget(win);
            win.move_resize_frame(true, x, r.y, away.w, away.h);
            return GLib.SOURCE_REMOVE;
        });
    }

    destroy(): void {
        this.end();
        this.sigs.splice(0).forEach(id => global.display.disconnect(id));
        this.preview.destroy();
    }
}
