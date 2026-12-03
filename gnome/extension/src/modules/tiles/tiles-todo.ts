// Tiles Todo mode (Ctrl+Alt+B): one window lives in a side strip; other snaps use the rest. Ctrl+Alt+N puts it back.

import Meta from 'gi://Meta';

import { CoreClient } from '../../core-client.js';
import { TileRect } from '../../gen/api.js';
import { alive, logError, moveTo, rectOf, setNarrow, tileable, workAreas } from './tiles-window.js';

function overlaps(a: TileRect, b: TileRect): boolean {
    return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

export class TodoMode {
    private win: Meta.Window | null = null;
    private gone = 0;
    private split: { monitor: number; strip: TileRect; rest: TileRect } | null = null;

    constructor(private readonly core: CoreClient) {
        setNarrow((areas, w) => {
            const s = this.split;
            if (!s || w === this.win || !areas[s.monitor]) return areas;
            return areas.map((a, i) => (i === s.monitor ? s.rest : a));
        });
    }

    /** The focused window becomes the strip; on the strip window it turns Todo mode off. */
    toggle(): void {
        const win = global.display.focus_window;
        if (!tileable(win)) return;
        if (win === this.win) { this.off(); return; }
        this.off();
        this.win = win;
        this.gone = win.connect('unmanaged', () => this.off());
        this.refit();
    }

    /** Strip window back into the strip; windows over the strip on that screen shrink into the rest. */
    refit(): void {
        const win = this.win;
        if (!win || !alive(win)) return;
        const monitor = win.get_monitor();
        const work = workAreas()[monitor];
        this.core.api.tilesTodoSplit({ work }).then(({ strip, rest }) => {
            if (!alive(win) || win !== this.win) return;
            this.split = { monitor, strip, rest };
            moveTo(win, strip, monitor);
            for (const a of global.get_window_actors()) {
                const w = a.meta_window;
                if (w === win || !tileable(w) || w.get_monitor() !== monitor || w.minimized) continue;
                const r = rectOf(w.get_frame_rect());
                if (!overlaps(r, strip)) continue;
                const x = Math.max(rest.x, Math.min(r.x, rest.x + rest.w - Math.min(r.w, rest.w)));
                const width = Math.min(r.w, rest.x + rest.w - x);
                moveTo(w, { x, y: r.y, w: width, h: r.h }, monitor);
            }
        }).catch(logError);
    }

    off(): void {
        if (this.win && this.gone) this.win.disconnect(this.gone);
        this.win = null;
        this.gone = 0;
        this.split = null;
    }

    destroy(): void {
        this.off();
        setNarrow(null);
    }
}
