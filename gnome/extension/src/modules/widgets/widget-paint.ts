// Cairo drawings for desktop widget faces: rings, moon, clock styles, bar rows, year dots. Colours come from the face palette.

import St from 'gi://St';

import { WidgetCell } from '../../gen/api.js';

export type Rgba = [number, number, number, number];

/** "#rrggbb" or "rgba(r,g,b,a)" -> 0-1 channels. */
export function rgba(css: string): Rgba {
    if (css.startsWith('#')) {
        const v = (i: number) => parseInt(css.slice(i, i + 2), 16) / 255;
        return [v(1), v(3), v(5), 1];
    }
    const n = css.replace(/^rgba?\(|\)$/g, '').split(',').map(Number);
    return [n[0] / 255, n[1] / 255, n[2] / 255, n[3] ?? 1];
}

type Cr = ReturnType<St.DrawingArea['get_context']>;

function set(cr: Cr, c: Rgba, alpha = 1): void {
    cr.setSourceRGBA(c[0], c[1], c[2], c[3] * alpha);
}

/** A drawing area that calls paint(cr, w, h) on repaint. */
export function area(w: number, h: number, paint: (cr: Cr, w: number, h: number) => void): St.DrawingArea {
    const a = new St.DrawingArea({ width: w, height: h });
    a.connect('repaint', (d: St.DrawingArea) => {
        const cr = d.get_context();
        const [sw, sh] = d.get_surface_size();
        paint(cr, sw, sh);
        cr.$dispose();
    });
    return a;
}

export function ring(cr: Cr, w: number, h: number, p: number, fg: Rgba, accent: Rgba): void {
    const r = Math.min(w, h) / 2 - 6;
    cr.setLineWidth(8);
    set(cr, fg, 0.15);
    cr.arc(w / 2, h / 2, r, 0, 2 * Math.PI);
    cr.stroke();
    set(cr, accent);
    cr.arc(w / 2, h / 2, r, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * Math.min(1, Math.max(0, p)));
    cr.stroke();
}

/** Moon disc lit by phase (0 new, 0.5 full): terminator drawn as an ellipse. */
export function moon(cr: Cr, w: number, h: number, phase: number, fg: Rgba): void {
    const r = Math.min(w, h) / 2 - 4;
    const [cx, cy] = [w / 2, h / 2];
    set(cr, fg, 0.15);
    cr.arc(cx, cy, r, 0, 2 * Math.PI);
    cr.fill();
    const waxing = phase < 0.5;
    const gibbous = phase > 0.25 && phase < 0.75;
    const H = Math.PI / 2;
    set(cr, fg, 0.95);
    cr.save();
    cr.translate(cx, cy);
    // Lit half (right while waxing), then back along the terminator: an ellipse squeezed by |cos|.
    if (waxing) cr.arc(0, 0, r, -H, H);
    else cr.arc(0, 0, r, H, 3 * H);
    cr.scale(Math.max(0.001, Math.abs(Math.cos(phase * 2 * Math.PI))), 1);
    if (waxing) {
        if (gibbous) cr.arc(0, 0, r, H, 3 * H);
        else cr.arcNegative(0, 0, r, H, -H);
    } else if (gibbous) cr.arc(0, 0, r, -H, H);
    else cr.arcNegative(0, 0, r, 3 * H, H);
    cr.restore();
    cr.fill();
}

/** Clock face for a style; secs = seconds since local midnight. */
export function clock(cr: Cr, w: number, h: number, style: string, secs: number, fg: Rgba, accent: Rgba): void {
    const r = Math.min(w, h) / 2 - 4;
    const [cx, cy] = [w / 2, h / 2];
    const day = (secs % 86400) / 86400;
    if (style === 'sky' || style === 'day_night') {
        // Sky: a 24 h dial, light from 06 to 18, the sun / moon dot on the hour.
        set(cr, [0.1, 0.15, 0.35, 1]);
        cr.arc(cx, cy, r, 0, 2 * Math.PI);
        cr.fill();
        set(cr, [0.55, 0.75, 1, 1]);
        cr.moveTo(cx, cy);
        cr.arc(cx, cy, r, 0, Math.PI);
        cr.fill();
        const a = day * 2 * Math.PI + Math.PI / 2;
        set(cr, day > 0.25 && day < 0.75 ? [1, 0.85, 0.3, 1] : [0.95, 0.95, 1, 1]);
        cr.arc(cx + Math.cos(a) * r * 0.75, cy + Math.sin(a) * r * 0.75, r * 0.12, 0, 2 * Math.PI);
        cr.fill();
        return;
    }
    if (style !== 'minimal') {
        for (let i = 0; i < 12; i++) {
            const a = (i / 12) * 2 * Math.PI;
            set(cr, fg, i % 3 === 0 ? 0.9 : 0.4);
            if (style === 'numerals') continue;
            cr.setLineWidth(i % 3 === 0 ? 3 : 1.5);
            cr.moveTo(cx + Math.sin(a) * r * 0.85, cy - Math.cos(a) * r * 0.85);
            cr.lineTo(cx + Math.sin(a) * r * 0.95, cy - Math.cos(a) * r * 0.95);
            cr.stroke();
        }
    }
    const hand = (frac: number, len: number, width: number, c: Rgba) => {
        const a = frac * 2 * Math.PI;
        set(cr, c);
        cr.setLineWidth(width);
        cr.setLineCap(1); // round
        cr.moveTo(cx, cy);
        cr.lineTo(cx + Math.sin(a) * r * len, cy - Math.cos(a) * r * len);
        cr.stroke();
    };
    hand(((secs / 3600) % 12) / 12, 0.5, 5, fg);
    hand(((secs / 60) % 60) / 60, 0.75, 3.5, fg);
    if (style !== 'minimal') hand((secs % 60) / 60, 0.85, 1.5, accent);
    set(cr, accent);
    cr.arc(cx, cy, 3.5, 0, 2 * Math.PI);
    cr.fill();
}

/** Grid of dots (year in dots); mark 3 filled, 2 accent, else faint. */
export function dots(cr: Cr, w: number, h: number, cells: WidgetCell[], cols: number, fg: Rgba, accent: Rgba): void {
    const rowsN = Math.ceil(cells.length / cols);
    const step = Math.min(w / cols, h / rowsN);
    const rad = Math.max(1, step * 0.32);
    cells.forEach((c, i) => {
        const x = (i % cols) * step + step / 2;
        const y = Math.floor(i / cols) * step + step / 2;
        if (c.mark === 2) set(cr, accent);
        else set(cr, fg, c.mark === 3 ? 0.85 : 0.2);
        cr.arc(x, y, rad, 0, 2 * Math.PI);
        cr.fill();
    });
}

/** One horizontal level bar. */
export function bar(cr: Cr, w: number, h: number, v: number, fg: Rgba, accent: Rgba): void {
    set(cr, fg, 0.15);
    cr.rectangle(0, 0, w, h);
    cr.fill();
    set(cr, accent);
    cr.rectangle(0, 0, w * Math.min(1, Math.max(0, v)), h);
    cr.fill();
}
