// Dock card: one glass card at a time, grown out of the tile that opened it; click outside or Esc closes it.

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { TabHost } from '../island/tabs/tab.js';

export interface CardContent {
    readonly actor: St.Widget;
    destroy(): void;
}

const WIDTH = 420;
const GAP = 10;

export class DockCard implements TabHost {
    private backdrop: St.Widget | null = null;
    private content: CardContent | null = null;
    private grab: unknown = null;

    get isOpen(): boolean {
        return this.backdrop !== null;
    }

    /** Opens `build()` above (or beside) `from`; the card takes the keyboard (the user asked for it by holding). */
    open(from: Clutter.Actor, title: string, build: (host: TabHost) => CardContent): void {
        this.close();
        const stage = global.stage;
        const backdrop = new St.Widget({ reactive: true, width: stage.width, height: stage.height });
        backdrop.connect('button-press-event', (_a: unknown, ev: Clutter.Event) => {
            if ((stage as Clutter.Stage).get_event_actor(ev) === backdrop) this.close();
            return Clutter.EVENT_STOP;
        });
        backdrop.connect('key-press-event', (_a: unknown, ev: Clutter.Event) => {
            if (ev.get_key_symbol() !== Clutter.KEY_Escape) return Clutter.EVENT_PROPAGATE;
            this.close();
            return Clutter.EVENT_STOP;
        });
        const card = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-card', width: WIDTH });
        card.add_child(new St.Label({ text: title, style_class: 'dp-dock-card-title' }));
        this.content = build(this);
        card.add_child(this.content.actor);
        backdrop.add_child(card);
        Main.uiGroup.add_child(backdrop);
        this.backdrop = backdrop;
        this.grab = Main.pushModal(backdrop, { actionMode: Shell.ActionMode.POPUP });

        // Place next to the tile, inside the monitor, then grow out of it.
        const [tx, ty] = from.get_transformed_position();
        const [tw, th] = from.get_transformed_size();
        const mon = Main.layoutManager.primaryMonitor!;
        const [, h] = card.get_preferred_height(WIDTH);
        const below = ty + th / 2 > mon.y + mon.height / 2;
        const sideways = th > tw * 1.5 ? false : tx < mon.x + mon.width * 0.1 || tx > mon.x + mon.width * 0.9;
        let x = tx + tw / 2 - WIDTH / 2;
        let y = below ? ty - h - GAP : ty + th + GAP;
        if (sideways) {
            x = tx < mon.x + mon.width / 2 ? tx + tw + GAP : tx - WIDTH - GAP;
            y = ty + th / 2 - h / 2;
        }
        x = Math.min(Math.max(mon.x + GAP, x), mon.x + mon.width - WIDTH - GAP);
        y = Math.min(Math.max(mon.y + GAP, y), mon.y + mon.height - h - GAP);
        card.set_position(Math.round(x), Math.round(y));
        card.set_pivot_point(Math.min(1, Math.max(0, (tx + tw / 2 - x) / WIDTH)), below ? 1 : 0);
        card.set({ scale_x: 0.2, scale_y: 0.2, opacity: 0 });
        (card as unknown as { ease(p: object): void }).ease({
            scale_x: 1, scale_y: 1, opacity: 255, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_BACK,
        });
        backdrop.grab_key_focus();
    }

    close(): void {
        if (!this.backdrop) return;
        this.content?.destroy();
        this.content = null;
        if (this.grab) Main.popModal(this.grab);
        this.grab = null;
        this.backdrop.destroy();
        this.backdrop = null;
    }

    // TabHost: the card already holds the keyboard, so a clicked field just takes focus.
    takeKeyboard(field: Clutter.Actor): void {
        field.grab_key_focus();
    }

    releaseKeyboard(): void {}

    destroy(): void {
        this.close();
    }
}
