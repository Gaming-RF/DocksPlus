// Dock overflow: when even the smallest icons don't fit, the row splits into pages; a chevron (or the scroll wheel) turns them.

import Clutter from 'gi://Clutter';
import St from 'gi://St';

export class Pager {
    /** Index of the first slot on each page; empty = not paged. */
    private starts: number[] = [];
    private page = 0;
    private slots: St.Widget[] = [];
    private more: St.Button | null = null;
    /** The room the pages were cut for (-1 = none). */
    private cutFor = -1;

    constructor(private readonly row: St.BoxLayout) {
        row.connect('scroll-event', (_a: unknown, ev: Clutter.Event) => {
            if (!this.starts.length) return Clutter.EVENT_PROPAGATE;
            const d = ev.get_scroll_direction();
            if (d === Clutter.ScrollDirection.UP || d === Clutter.ScrollDirection.LEFT) this.turn(-1);
            else if (d === Clutter.ScrollDirection.DOWN || d === Clutter.ScrollDirection.RIGHT) this.turn(1);
            return Clutter.EVENT_STOP;
        });
    }

    get count(): number {
        return Math.max(1, this.starts.length);
    }

    get paged(): boolean {
        return this.starts.length > 0;
    }

    /** True when pages were already cut for this much room (nothing to do). */
    cutAlready(avail: number): boolean {
        return this.paged && this.cutFor === avail;
    }

    /** Forget the pages (the row was rebuilt). */
    reset(): void {
        this.starts = [];
        this.page = 0;
        this.cutFor = -1;
        this.more?.destroy();
        this.more = null;
    }

    /** Cuts `slots` into pages that fit `avail` px along the row, with room for the chevron. */
    cut(slots: St.Widget[], avail: number): void {
        this.reset();
        this.slots = slots;
        const vertical = this.row.vertical;
        const len = (a: St.Widget) => (vertical ? a.get_preferred_height(-1)[1] : a.get_preferred_width(-1)[1]);
        this.more = new St.Button({
            style_class: 'dp-dock-item dp-dock-more', can_focus: true, accessible_name: 'More',
            child: new St.Icon({ icon_name: vertical ? 'go-down-symbolic' : 'go-next-symbolic', icon_size: 16 }),
        });
        this.more.connect('clicked', () => this.turn(1));
        this.row.add_child(this.more);
        const spacing = (this.row.get_theme_node().get_length('spacing') || 0);
        const room = avail - len(this.more) - spacing - 24; // 24: the row's own padding, roughly
        let used = 0;
        this.starts = [0];
        slots.forEach((s, i) => {
            const l = len(s) + spacing;
            if (used + l > room && used > 0) { this.starts.push(i); used = 0; }
            used += l;
        });
        if (this.starts.length < 2) { this.reset(); return; }
        this.cutFor = avail;
        this.show();
    }

    private turn(by: number): void {
        const n = this.starts.length;
        this.page = (this.page + by + n) % n;
        this.show();
    }

    private show(): void {
        const from = this.starts[this.page];
        const to = this.starts[this.page + 1] ?? this.slots.length;
        this.slots.forEach((s, i) => { s.visible = i >= from && i < to; });
        if (this.more) this.more.accessible_name = `Page ${this.page + 1} of ${this.starts.length}`;
    }
}
