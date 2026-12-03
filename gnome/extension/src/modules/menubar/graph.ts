// Small Cairo drawings for the top bar and menus: a sparkline of recent values and a row of level bars.

import St from 'gi://St';

type Rgb = [number, number, number];

function fg(a: St.DrawingArea): Rgb {
    const c = a.get_theme_node().get_foreground_color();
    return [c.red / 255, c.green / 255, c.blue / 255];
}

/** Filled sparkline of the last `max` values (0–1), newest on the right. */
export class Sparkline {
    readonly actor: St.DrawingArea;
    private readonly values: number[] = [];

    constructor(width: number, private readonly max = 30) {
        this.actor = new St.DrawingArea({ style_class: 'dp-graph', width, y_expand: true });
        this.actor.connect('repaint', (a: St.DrawingArea) => this.paint(a));
    }

    push(v: number): void {
        this.values.push(Math.min(1, Math.max(0, v)));
        if (this.values.length > this.max) this.values.shift();
        this.actor.queue_repaint();
    }

    clear(): void {
        this.values.length = 0;
        this.actor.queue_repaint();
    }

    private paint(a: St.DrawingArea): void {
        const cr = a.get_context();
        const [w, h] = a.get_surface_size();
        const [r, g, b] = fg(a);
        const step = w / (this.max - 1);
        const n = this.values.length;
        if (n > 1) {
            cr.setSourceRGBA(r, g, b, 0.85);
            cr.moveTo(w - (n - 1) * step, h);
            this.values.forEach((v, i) => cr.lineTo(w - (n - 1 - i) * step, h - v * (h - 1)));
            cr.lineTo(w, h);
            cr.closePath();
            cr.fill();
        }
        cr.$dispose();
    }
}

/** Level bars (0–1): vertical side by side (per-core) or horizontal stacked (overview). */
export class Levels {
    readonly actor: St.DrawingArea;
    private values: number[] = [];

    constructor(private readonly vertical: boolean, width: number, height: number) {
        this.actor = new St.DrawingArea({ style_class: 'dp-levels', width, height, y_expand: height <= 0 });
        this.actor.connect('repaint', (a: St.DrawingArea) => this.paint(a));
    }

    set(values: number[]): void {
        this.values = values.map(v => Math.min(1, Math.max(0, v)));
        this.actor.queue_repaint();
    }

    private paint(a: St.DrawingArea): void {
        const cr = a.get_context();
        const [w, h] = a.get_surface_size();
        const [r, g, b] = fg(a);
        const n = this.values.length;
        const gap = 2;
        this.values.forEach((v, i) => {
            if (this.vertical) {
                const bw = Math.max(1, (w - gap * (n - 1)) / n);
                const x = i * (bw + gap);
                cr.setSourceRGBA(r, g, b, 0.2);
                cr.rectangle(x, 0, bw, h);
                cr.fill();
                cr.setSourceRGBA(r, g, b, 0.9);
                cr.rectangle(x, h - v * h, bw, v * h);
                cr.fill();
            } else {
                const bh = Math.max(1, (h - gap * (n - 1)) / n);
                const y = i * (bh + gap);
                cr.setSourceRGBA(r, g, b, 0.25);
                cr.rectangle(0, y, w, bh);
                cr.fill();
                cr.setSourceRGBA(r, g, b, 0.95);
                cr.rectangle(0, y, v * w, bh);
                cr.fill();
            }
        });
        cr.$dispose();
    }
}
