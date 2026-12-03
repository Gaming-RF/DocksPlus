// One desktop widget on GNOME: a glass card drawing a core WidgetFace by kind; clocks tick on their own between face updates.

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';

import { WidgetAction, WidgetFace } from '../../gen/api.js';
import { tokens } from '../../gen/tokens.js';
import * as paint from './widget-paint.js';

const PAD = tokens.space.l;
const DIGITAL = new Set(['digital', 'flip', 'modular']);

export function sizePx(size: string): [number, number] {
    const s = (tokens.widget_size as unknown as Record<string, readonly number[]>)[size] ?? tokens.widget_size.S;
    return [s[0], s[1]];
}

function label(text: string, style: string, fg: string): St.Label {
    const l = new St.Label({ text, style_class: style, style: `color: ${fg};`, x_expand: true });
    l.clutter_text.ellipsize = 3; // END
    return l;
}

export class WidgetCard {
    readonly actor: St.Widget;
    private readonly body: St.BoxLayout;
    private face: WidgetFace | null = null;
    private fetchedAt = 0;
    private ticking: St.DrawingArea | null = null;
    private digital: St.Label | null = null;
    private blur: Clutter.Effect | null = null;

    constructor(readonly id: string) {
        this.actor = new St.Widget({ style_class: 'dp-widget', reactive: true, layout_manager: new Clutter.BinLayout() });
        this.body = new St.BoxLayout({ vertical: true, x_expand: true, y_expand: true } as Partial<St.BoxLayout.ConstructorProps>);
        this.actor.add_child(this.body);
    }

    /** Seconds since local midnight now, from the face's moment plus time since. */
    private secs(): number {
        const p = this.face?.progress ?? 0;
        return p * 86400 + (Date.now() - this.fetchedAt) / 1000;
    }

    /** Called every second by the module: only clocks repaint. */
    tick(): void {
        this.ticking?.queue_repaint();
        if (this.digital) {
            const s = Math.floor(this.secs()) % 86400;
            this.digital.text = `${String(Math.floor(s / 3600)).padStart(2, '0')}:${String(Math.floor(s / 60) % 60).padStart(2, '0')}`;
        }
    }

    get actions(): WidgetAction[] {
        return this.face?.actions ?? [];
    }

    get isClock(): boolean {
        return this.face?.kind === 'clock';
    }

    set(face: WidgetFace): void {
        // A clock's progress (time of day) moves on every fetch; the 1 s tick draws it, so only the rest decides a rebuild.
        const key = (f: WidgetFace | null) => JSON.stringify(f && f.kind === 'clock' ? { ...f, progress: 0 } : f);
        const same = key(face) === key(this.face);
        this.fetchedAt = Date.now();
        this.face = face;
        if (same) return;
        const [w, h] = sizePx(face.size);
        this.actor.set_size(w, h);
        const p = face.palette;
        const bg = p?.bg ?? 'rgba(30,30,32,0.9)';
        this.actor.style = `background-color: ${bg}; border-radius: ${tokens.radius.card}px; padding: ${PAD}px;`;
        this.setBlur(!!p?.blur);
        this.body.destroy_all_children();
        this.ticking = null;
        this.digital = null;
        this.build(face, w - 2 * PAD, h - 2 * PAD);
    }

    private setBlur(on: boolean): void {
        if (on && !this.blur) {
            const e = new Shell.BlurEffect({ mode: Shell.BlurMode.BACKGROUND }) as any;
            if ('radius' in e) e.radius = 30;
            else e.sigma = 15;
            this.blur = e;
            this.actor.add_effect(e);
        } else if (!on && this.blur) {
            this.actor.remove_effect(this.blur);
            this.blur = null;
        }
    }

    private build(f: WidgetFace, w: number, h: number): void {
        const fgCss = f.palette?.fg ?? '#ffffff';
        const dimCss = f.palette?.dim ?? '#aaaaaa';
        const fg = paint.rgba(fgCss);
        const accent = paint.rgba(f.palette?.accent ?? '#0A84FF');
        const add = (a: Clutter.Actor) => this.body.add_child(a);
        const text = (t: string, cls: string, c = fgCss) => { if (t) add(label(t, cls, c)); };
        const lines = () => f.lines.forEach(l => text(l, 'dp-widget-line', dimCss));
        const small = f.size === 'S';
        if (!(f.kind === 'clock' && small)) text(f.title, 'dp-widget-title', dimCss);
        switch (f.kind) {
        case 'clock':
            if (DIGITAL.has(f.style)) {
                this.digital = label(f.value, f.style === 'flip' ? 'dp-widget-flip' : 'dp-widget-huge', fgCss);
                add(this.digital);
            } else {
                const side = Math.min(w, h - (small ? 0 : 40));
                this.ticking = paint.area(side, side, (cr, cw, ch) => paint.clock(cr, cw, ch, f.style, this.secs(), fg, accent));
                this.ticking.x_align = Clutter.ActorAlign.CENTER;
                add(this.ticking);
            }
            text(f.detail, 'dp-widget-detail', dimCss);
            break;
        case 'ring': {
            const side = Math.min(h - 40, small ? 90 : 120);
            const box = new St.Widget({ layout_manager: new Clutter.BinLayout(), x_align: Clutter.ActorAlign.CENTER });
            box.add_child(f.style === 'moon'
                ? paint.area(side, side, (cr, cw, ch) => paint.moon(cr, cw, ch, f.progress ?? 0, fg))
                : paint.area(side, side, (cr, cw, ch) => paint.ring(cr, cw, ch, f.progress ?? 0, fg, accent)));
            if (f.style !== 'moon') {
                const v = label(f.value, 'dp-widget-value', fgCss);
                v.x_align = v.y_align = Clutter.ActorAlign.CENTER;
                box.add_child(v);
            } else text(f.value, 'dp-widget-value');
            add(box);
            text(f.detail, 'dp-widget-detail', dimCss);
            if (!small) lines();
            break;
        }
        case 'bars':
            text(f.value, 'dp-widget-value');
            f.bars.forEach((v, i) => {
                if (f.lines[i]) text(f.lines[i], 'dp-widget-line', dimCss);
                add(paint.area(w, 6, (cr, cw, ch) => paint.bar(cr, cw, ch, v, fg, accent)));
            });
            if (f.bars.length < f.lines.length) f.lines.slice(f.bars.length).forEach(l => text(l, 'dp-widget-line', dimCss));
            break;
        case 'grid':
            if (f.cells.some(c => c.label)) this.calendar(f, fgCss, dimCss, f.palette?.accent ?? '#0A84FF');
            else {
                text(f.value, 'dp-widget-value');
                add(paint.area(w, Math.max(20, h - 70), (cr, cw, ch) => paint.dots(cr, cw, ch, f.cells, f.cols, fg, accent)));
            }
            text(f.detail, 'dp-widget-detail', dimCss);
            break;
        case 'image':
            if (f.image) {
                const img = new St.Widget({ x_expand: true, y_expand: true });
                img.style = `background-image: url("file://${f.image}"); background-size: cover; border-radius: ${tokens.radius.tile}px;`;
                add(img);
            }
            break;
        case 'unavailable':
            text(f.detail, 'dp-widget-detail', dimCss);
            break;
        default: // figure | text | list
            text(f.value, f.kind === 'figure' ? 'dp-widget-big' : 'dp-widget-value');
            text(f.detail, 'dp-widget-detail', dimCss);
            lines();
            if (f.progress !== null && f.kind === 'figure') add(paint.area(w, 4, (cr, cw, ch) => paint.bar(cr, cw, ch, f.progress ?? 0, fg, accent)));
        }
    }

    private calendar(f: WidgetFace, fg: string, dim: string, accent: string): void {
        const grid = new Clutter.GridLayout();
        const box = new St.Widget({ layout_manager: grid, x_expand: true });
        f.cells.forEach((c, i) => {
            const colour = c.mark === 1 ? dim : fg;
            const style = c.mark === 2 ? `color: white; background-color: ${accent}; border-radius: 99px;` : `color: ${colour};`;
            const l = new St.Label({ text: c.label, style_class: 'dp-widget-cell', style, x_expand: true });
            l.clutter_text.x_align = Clutter.ActorAlign.CENTER;
            grid.attach(l, i % f.cols, Math.floor(i / f.cols), 1, 1);
        });
        this.body.add_child(box);
    }

    destroy(): void {
        this.actor.destroy();
    }
}
