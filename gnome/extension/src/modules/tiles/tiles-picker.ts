// Tiles size picker (Ctrl+Alt+Space): a glass grid over the screen; arrows move, Shift+arrows resize, drag picks, Enter places.

import Clutter from 'gi://Clutter';
import St from 'gi://St';
import Meta from 'gi://Meta';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { TileRect } from '../../gen/api.js';
import { alive, logError, place, rectOf, tileable, workAreas } from './tiles-window.js';

type Cell = [number, number];

export class SizePicker {
    private actor: St.Widget | null = null;
    private cells: St.Widget[] = [];
    private win: Meta.Window | null = null;
    private work: TileRect = { x: 0, y: 0, w: 0, h: 0 };
    private cols = 6;
    private rows = 4;
    private a: Cell = [0, 0];
    private b: Cell = [0, 0];
    private dragging = false;
    private grab: { dismiss(): void } | null = null;

    constructor(private readonly core: CoreClient, private readonly grid: () => [number, number]) {}

    get open(): boolean {
        return !!this.actor;
    }

    show(): void {
        const win = global.display.focus_window;
        if (this.actor || !tileable(win)) return;
        this.win = win;
        const mon = win.get_monitor();
        this.work = workAreas(win)[mon];
        [this.cols, this.rows] = this.grid();
        const r = rectOf(win.get_frame_rect());
        this.a = this.cellAt(r.x + 1, r.y + 1);
        this.b = this.cellAt(r.x + r.w - 2, r.y + r.h - 2);
        const w = this.work;
        const actor = new St.Widget({ style_class: 'dp-tiles-picker', reactive: true, can_focus: true, x: w.x, y: w.y, width: w.w, height: w.h });
        this.cells = [];
        for (let row = 0; row < this.rows; row++) {
            for (let col = 0; col < this.cols; col++) {
                const c = new St.Widget({ style_class: 'dp-tiles-picker-cell' });
                c.set_position(Math.round(col * w.w / this.cols) + 3, Math.round(row * w.h / this.rows) + 3);
                c.set_size(Math.round(w.w / this.cols) - 6, Math.round(w.h / this.rows) - 6);
                actor.add_child(c);
                this.cells.push(c);
            }
        }
        actor.connect('key-press-event', (_a: Clutter.Actor, e: Clutter.Event) => this.key(e));
        actor.connect('button-press-event', (_a: Clutter.Actor, e: Clutter.Event) => {
            const [x, y] = e.get_coords();
            this.a = this.b = this.cellAt(x, y);
            this.dragging = true;
            this.paint();
            return Clutter.EVENT_STOP;
        });
        actor.connect('motion-event', (_a: Clutter.Actor, e: Clutter.Event) => {
            if (!this.dragging) return Clutter.EVENT_PROPAGATE;
            const [x, y] = e.get_coords();
            this.b = this.cellAt(x, y);
            this.paint();
            return Clutter.EVENT_STOP;
        });
        actor.connect('button-release-event', () => {
            if (this.dragging) this.apply();
            return Clutter.EVENT_STOP;
        });
        Main.layoutManager.uiGroup.add_child(actor);
        this.actor = actor;
        this.grab = Main.pushModal(actor) as unknown as { dismiss(): void };
        actor.grab_key_focus();
        this.paint();
    }

    private cellAt(x: number, y: number): Cell {
        const w = this.work;
        const col = Math.floor((x - w.x) * this.cols / w.w);
        const row = Math.floor((y - w.y) * this.rows / w.h);
        return [Math.min(this.cols - 1, Math.max(0, col)), Math.min(this.rows - 1, Math.max(0, row))];
    }

    private paint(): void {
        const [c0, c1] = [Math.min(this.a[0], this.b[0]), Math.max(this.a[0], this.b[0])];
        const [r0, r1] = [Math.min(this.a[1], this.b[1]), Math.max(this.a[1], this.b[1])];
        this.cells.forEach((c, i) => {
            const col = i % this.cols;
            const row = Math.floor(i / this.cols);
            if (col >= c0 && col <= c1 && row >= r0 && row <= r1) c.add_style_pseudo_class('checked');
            else c.remove_style_pseudo_class('checked');
        });
    }

    private key(e: Clutter.Event): boolean {
        const sym = e.get_key_symbol();
        const shift = (e.get_state() & Clutter.ModifierType.SHIFT_MASK) !== 0;
        const step: Record<number, Cell> = {
            [Clutter.KEY_Left]: [-1, 0], [Clutter.KEY_Right]: [1, 0], [Clutter.KEY_Up]: [0, -1], [Clutter.KEY_Down]: [0, 1],
        };
        if (sym === Clutter.KEY_Escape) { this.close(); return Clutter.EVENT_STOP; }
        if (sym === Clutter.KEY_Return || sym === Clutter.KEY_KP_Enter || sym === Clutter.KEY_space) { this.apply(); return Clutter.EVENT_STOP; }
        const d = step[sym];
        if (!d) return Clutter.EVENT_STOP;
        const clampC = (c: Cell): Cell => [Math.min(this.cols - 1, Math.max(0, c[0])), Math.min(this.rows - 1, Math.max(0, c[1]))];
        if (shift) {
            this.b = clampC([this.b[0] + d[0], this.b[1] + d[1]]);
        } else {
            // Move the whole selection while it fits.
            const na = clampC([this.a[0] + d[0], this.a[1] + d[1]]);
            const nb = clampC([this.b[0] + d[0], this.b[1] + d[1]]);
            if (na[0] - this.a[0] === nb[0] - this.b[0] && na[1] - this.a[1] === nb[1] - this.b[1]) { this.a = na; this.b = nb; }
        }
        this.paint();
        return Clutter.EVENT_STOP;
    }

    private apply(): void {
        const win = this.win;
        const work = this.work;
        const [a, b] = [this.a, this.b];
        this.close();
        if (!win || !alive(win)) return;
        const from = rectOf(win.get_frame_rect());
        this.core.api.tilesGrid({ work, from_col: a[0], from_row: a[1], to_col: b[0], to_row: b[1] })
            .then(rect => {
                if (alive(win)) place(win, { action: 'size_picker', name: 'Size picker', rect, monitor: win.get_monitor() }, from);
            })
            .catch(logError);
    }

    close(): void {
        this.dragging = false;
        if (this.grab) Main.popModal(this.grab as any);
        this.grab = null;
        this.actor?.destroy();
        this.actor = null;
        this.cells = [];
        this.win = null;
    }
}
