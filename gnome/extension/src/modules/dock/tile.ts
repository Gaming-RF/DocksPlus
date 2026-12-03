// Dock widget tile base: a square face; click runs the quick job, press-and-hold (350 ms) grows it into its card.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { Events } from '../../gen/api.js';
import { CardContent, DockCard } from './dock-card.js';
import { TabHost } from '../island/tabs/tab.js';

const HOLD_MS = 350;

export abstract class Tile {
    readonly actor: St.Widget;
    protected readonly face: St.BoxLayout;
    private readonly offs: (() => void)[] = [];
    /** Set on destroy: replies that land later must not draw on dead actors. */
    protected gone = false;
    private holdId = 0;
    private held = false;
    private readonly surface: string;

    constructor(protected readonly core: CoreClient, readonly id: string, protected readonly name: string, size: number, private readonly card: DockCard) {
        this.surface = `dock.${id}`;
        this.face = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-tile-face', x_expand: true, y_expand: true, y_align: Clutter.ActorAlign.CENTER });
        this.actor = new St.Widget({
            style_class: 'dp-dock-item dp-dock-tile', reactive: true, track_hover: true, accessible_name: name,
            width: size, height: size, layout_manager: new Clutter.BinLayout(),
        });
        this.actor.add_child(this.face);
        this.actor.connect('button-press-event', (_a: unknown, ev: Clutter.Event) => this.press(ev));
        this.actor.connect('button-release-event', (_a: unknown, ev: Clutter.Event) => this.release(ev));
        this.actor.connect('leave-event', () => this.cancelHold());
    }

    /** Click: the tile's one job (default: open the card). */
    protected quick(): void {
        this.openCard();
    }

    /** The card's content; null = no card. */
    protected abstract cardContent(host: TabHost): CardContent | null;

    protected openCard(): void {
        if (!this.cardContent) return;
        this.card.open(this.actor, this.name, host => this.cardContent(host) ?? { actor: new St.Label({ text: '' }), destroy() {} });
    }

    protected on<K extends keyof Events>(topic: K, fn: (p: Events[K]) => void): void {
        this.offs.push(this.core.on(topic, fn));
    }

    protected later(off: () => void): void {
        this.offs.push(off);
    }

    /** Watch providers for the face, as surface dock.<id>, again after a daemon restart. */
    protected watch(providers: string[]): void {
        this.offs.push(this.core.onPresence(up => {
            if (!up) return;
            for (const provider of providers)
                this.core.api.providerWatch({ provider, surface: this.surface, on: true }).catch(e => console.error(`DockPlus dock: ${e}`));
        }));
    }

    private press(ev: Clutter.Event): boolean {
        if (ev.get_button() !== Clutter.BUTTON_PRIMARY) return Clutter.EVENT_PROPAGATE;
        this.held = false;
        this.cancelHold();
        this.holdId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, HOLD_MS, () => {
            this.holdId = 0;
            this.held = true;
            this.openCard();
            return GLib.SOURCE_REMOVE;
        });
        return Clutter.EVENT_STOP;
    }

    private release(ev: Clutter.Event): boolean {
        if (ev.get_button() !== Clutter.BUTTON_PRIMARY) return Clutter.EVENT_PROPAGATE;
        const wasHold = this.held || !this.holdId;
        this.cancelHold();
        if (!wasHold) this.quick();
        return Clutter.EVENT_STOP;
    }

    private cancelHold(): void {
        if (this.holdId) GLib.source_remove(this.holdId);
        this.holdId = 0;
    }

    destroy(): void {
        this.gone = true;
        this.cancelHold();
        this.offs.splice(0).forEach(off => off());
        if (this.core.up) this.core.api.surfaceVisible({ surface: this.surface, visible: false }).catch(() => {});
        this.actor.destroy();
    }
}

export function faceLabel(text: string, style = 'dp-dock-tile-text'): St.Label {
    return new St.Label({ text, style_class: style, x_align: Clutter.ActorAlign.CENTER });
}
