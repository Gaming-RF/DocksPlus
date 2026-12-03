// Colour picker overlay: crosshair over the whole screen, a live swatch by the pointer; click picks, Esc cancels.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const PREVIEW_MS = 50; // at most 20 previews a second, and only while the pointer moves

function hex(c: { red: number; green: number; blue: number }): string {
    return '#' + [c.red, c.green, c.blue].map(v => Math.round(v).toString(16).padStart(2, '0')).join('');
}

export class ColourPick {
    private overlay: St.Widget | null = null;
    private swatch: St.Label | null = null;
    private grab: unknown = null;
    private readonly shot = new Shell.Screenshot();
    private previewId = 0;
    private pending: [number, number] | null = null;

    get active(): boolean {
        return this.overlay !== null;
    }

    /** Start picking; `done` gets "#rrggbb", or null when cancelled. */
    start(done: (hex: string | null) => void): void {
        if (this.overlay) return;
        const stage = global.stage;
        const overlay = new St.Widget({ reactive: true, x: 0, y: 0, width: stage.width, height: stage.height });
        const swatch = new St.Label({ style_class: 'dp-colour-swatch', text: '' });
        overlay.add_child(swatch);
        Main.uiGroup.add_child(overlay);
        this.overlay = overlay;
        this.swatch = swatch;
        this.grab = Main.pushModal(overlay, { actionMode: Shell.ActionMode.POPUP });
        global.display.set_cursor(Meta.Cursor.CROSSHAIR);

        const finish = (value: string | null) => {
            this.stop();
            done(value);
        };
        overlay.connect('motion-event', (_a: unknown, ev: Clutter.Event) => {
            const [x, y] = ev.get_coords();
            swatch.set_position(Math.round(x + 18), Math.round(y + 18));
            this.pending = [x, y];
            if (!this.previewId) this.previewId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, PREVIEW_MS, () => {
                this.previewId = 0;
                if (this.pending) this.pick(...this.pending, h => this.preview(h));
                return GLib.SOURCE_REMOVE;
            });
            return Clutter.EVENT_STOP;
        });
        overlay.connect('button-press-event', (_a: unknown, ev: Clutter.Event) => {
            if (ev.get_button() !== Clutter.BUTTON_PRIMARY) {
                finish(null);
                return Clutter.EVENT_STOP;
            }
            const [x, y] = ev.get_coords();
            this.pick(x, y, h => finish(h));
            return Clutter.EVENT_STOP;
        });
        overlay.connect('key-press-event', (_a: unknown, ev: Clutter.Event) => {
            if (ev.get_key_symbol() === Clutter.KEY_Escape) finish(null);
            return Clutter.EVENT_STOP;
        });
    }

    private pick(x: number, y: number, then: (hex: string | null) => void): void {
        this.shot.pick_color(Math.round(x), Math.round(y), (_s: unknown, res: unknown) => {
            try {
                const [ok, colour] = this.shot.pick_color_finish(res as never);
                then(ok ? hex(colour) : null);
            } catch (e) {
                console.error(`DockPlus colour picker: ${e}`);
                then(null);
            }
        });
    }

    private preview(h: string | null): void {
        if (!this.swatch || !h) return;
        this.swatch.text = h;
        this.swatch.style = `background-color: ${h}; color: ${luma(h) > 140 ? '#000' : '#fff'};`;
    }

    stop(): void {
        if (this.previewId) GLib.source_remove(this.previewId);
        this.previewId = 0;
        this.pending = null;
        if (this.grab) Main.popModal(this.grab);
        this.grab = null;
        if (this.overlay) {
            global.display.set_cursor(Meta.Cursor.DEFAULT);
            this.overlay.destroy();
        }
        this.overlay = this.swatch = null;
    }
}

/** Perceived brightness 0..255 of "#rrggbb". */
export function luma(h: string): number {
    const n = parseInt(h.slice(1), 16);
    return 0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255);
}
