// Dock face tile: any widget the core draws a face for (Up Next, Git, Stopwatch…): its value on the tile, its card on hold.

import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { WidgetFace } from '../../gen/api.js';
import { ICONS } from '../../gen/catalog.js';
import { WidgetCard } from '../widgets/widget-card.js';
import { asksText, runAction } from '../widgets/widgets-menu.js';
import { DockCard } from './dock-card.js';
import { Tile, faceLabel } from './tile.js';

const LIVE_S = 2;
const IDLE_S = 60;

function offsetMin(): number {
    return Math.round(Number(GLib.DateTime.new_now_local().get_utc_offset()) / 60_000_000);
}

function dark(): boolean {
    return new Gio.Settings({ schema_id: 'org.gnome.desktop.interface' }).get_string('color-scheme') === 'prefer-dark';
}

/** The face's headline, short enough for a tile. */
function short(f: WidgetFace): string {
    const v = f.value || f.detail;
    return v.length > 9 ? `${v.slice(0, 8)}…` : v;
}

export class FaceTile extends Tile {
    private readonly label = faceLabel('–');
    private face_: WidgetFace | null = null;
    private timerId = 0;
    private watched = new Set<string>();
    private open: WidgetCard | null = null;

    constructor(core: CoreClient, id: string, size: number, card: DockCard) {
        super(core, id, id.replace(/_/g, ' '), size, card);
        this.face.add_child(new St.Icon({ icon_name: ICONS[id] ?? ICONS.widget, icon_size: Math.round(size * 0.42), style_class: 'dp-dock-tile-icon' }));
        this.face.add_child(this.label);
        for (const topic of ['widgets.data', 'stopwatch.state', 'todo.list', 'timer.changed', 'media.changed', 'calendar.changed'] as const)
            this.on(topic, () => this.soon());
        this.later(core.onPresence(up => { if (up) this.refresh(); }));
        this.later(() => { if (this.timerId) GLib.source_remove(this.timerId); });
    }

    private soon(): void {
        this.schedule(0.1);
    }

    private schedule(s: number): void {
        if (this.timerId) GLib.source_remove(this.timerId);
        this.timerId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, Math.round(s * 1000), () => {
            this.timerId = 0;
            this.refresh();
            return GLib.SOURCE_REMOVE;
        });
    }

    private refresh(): void {
        const args = { widget: this.id, size: 'M', dark: dark(), utc_offset_min: offsetMin() };
        this.core.api.widgetsFace(args).then(f => {
            if (this.gone) return;
            this.face_ = f;
            if (!f) { this.actor.hide(); return; } // no face for this widget here: not shown
            this.actor.show();
            this.actor.accessible_name = f.title;
            this.label.text = short(f);
            this.open?.set(f);
            for (const p of f.needs) {
                if (this.watched.has(p)) continue;
                this.watched.add(p);
                this.core.api.providerWatch({ provider: p, surface: `dock.${this.id}`, on: true }).catch(() => {});
            }
            this.schedule(f.live ? LIVE_S : IDLE_S);
        }).catch(e => { console.error(`DockPlus dock: ${e}`); this.schedule(IDLE_S); });
    }

    /** Click runs the face's first action (a typed one opens the card instead). */
    protected quick(): void {
        const a = this.face_?.actions[0];
        if (a && !asksText(a)) runAction(this.core, a);
        else this.openCard();
    }

    protected cardContent() {
        const f = this.face_;
        if (!f) return null;
        const wc = new WidgetCard(`dock.${this.id}`);
        wc.set(f);
        this.open = wc;
        const box = new St.BoxLayout({ vertical: true });
        box.add_child(wc.actor);
        for (const a of f.actions.filter(x => !asksText(x)).slice(0, 4)) {
            const b = new St.Button({ label: a.label, style_class: 'dp-island-button', can_focus: true });
            b.connect('clicked', () => runAction(this.core, a));
            box.add_child(b);
        }
        return { actor: box, destroy: () => { this.open = null; wc.destroy(); box.destroy(); } };
    }
}
