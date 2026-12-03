// Island compact view: the first two live activities (left, right), or a brief little sign (volume, Caps Lock…).

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { Activity } from '../../gen/api.js';
import { ICONS } from '../../gen/catalog.js';
import { clock } from './island-format.js';

const SIGN_MS = 1500;

class Slot {
    readonly actor = new St.BoxLayout({ style_class: 'dp-island-slot', visible: false });
    private readonly icon = new St.Icon({ style_class: 'dp-island-icon' });
    private readonly label = new St.Label({ style_class: 'dp-island-text', y_align: Clutter.ActorAlign.CENTER });
    activity: Activity | null = null;

    constructor() {
        this.actor.add_child(this.icon);
        this.actor.add_child(this.label);
    }

    set(a: Activity | null, now: number): void {
        this.activity = a;
        this.actor.visible = a !== null;
        if (!a) return;
        this.icon.icon_name = ICONS[a.icon] ?? 'emblem-default-symbolic';
        this.label.text = text(a, now);
    }

    tick(now: number): void {
        if (this.activity) this.label.text = text(this.activity, now);
    }
}

/** Short text for one activity in the pill. */
function text(a: Activity, now: number): string {
    if (a.kind === 'timer') return a.ends_at_ms !== null ? clock(Math.max(0, a.ends_at_ms - now)) : a.detail;
    if (a.kind === 'charging') return a.percent !== null ? `${Math.round(a.percent)}%` : '';
    if (a.kind === 'up_next' && a.ends_at_ms !== null) return `in ${Math.max(1, Math.ceil((a.ends_at_ms - now) / 60_000))} min`;
    if (a.kind === 'headphones' && a.percent !== null) return `${a.title} ${Math.round(a.percent)}%`;
    return a.title;
}

export class Compact {
    readonly actor = new St.BoxLayout({ style_class: 'dp-island-compact' });
    private readonly left = new Slot();
    private readonly right = new Slot();
    private readonly sign = new St.BoxLayout({ style_class: 'dp-island-sign', visible: false });
    private readonly signIcon = new St.Icon({ style_class: 'dp-island-icon' });
    private readonly signLabel = new St.Label({ style_class: 'dp-island-text', y_align: Clutter.ActorAlign.CENTER });
    private readonly signBar = new St.Widget({ style_class: 'dp-island-level' });
    private readonly signFill = new St.Widget({ style_class: 'dp-island-level-fill' });
    private readonly dots = new St.BoxLayout({ style_class: 'dp-island-dots', y_align: Clutter.ActorAlign.CENTER });
    private readonly dot: Record<string, St.Widget> = {};
    private activities: Activity[] = [];
    private tickId = 0;
    private signId = 0;
    private readonly off: () => void;
    /** Called whenever live activities appear or go (floating pills show only while something is live). */
    onLive: ((live: boolean) => void) | null = null;

    get live(): boolean {
        return this.activities.length > 0;
    }

    constructor(private readonly core: CoreClient) {
        this.right.actor.x_align = Clutter.ActorAlign.END;
        this.actor.add_child(this.left.actor);
        this.actor.add_child(new St.Widget({ x_expand: true, style_class: 'dp-island-gap' }));
        this.actor.add_child(this.right.actor);
        this.signBar.add_child(this.signFill);
        this.sign.add_child(this.signIcon);
        this.sign.add_child(this.signLabel);
        this.sign.add_child(this.signBar);
        this.actor.add_child(this.sign);
        // Privacy dots stay at the end while something uses the mic, camera or records the screen.
        for (const k of ['mic', 'camera', 'recording']) {
            this.dot[k] = new St.Widget({ style_class: `dp-island-dot dp-island-dot-${k}`, visible: false, accessible_name: `${k} in use` });
            this.dots.add_child(this.dot[k]);
        }
        this.actor.add_child(this.dots);
        this.off = core.on('island.activities', ({ activities }) => this.show(activities));
    }

    setUp(up: boolean): void {
        if (!up) this.show([]);
    }

    reload(): void {
        this.core.api.islandActivities().then(a => this.show(a)).catch(e => console.error(`DockPlus island: ${e}`));
    }

    private show(list: Activity[]): void {
        this.activities = list;
        const now = Date.now();
        this.left.set(list[0] ?? null, now);
        this.right.set(list[1] ?? null, now);
        this.actor.style_class = list.length ? 'dp-island-compact dp-island-live' : 'dp-island-compact';
        this.onLive?.(list.length > 0);
        // Tick once a second only while a running timer is on screen.
        const counting = list.slice(0, 2).some(a => (a.kind === 'timer' || a.kind === 'up_next') && a.ends_at_ms !== null);
        if (counting && !this.tickId) {
            this.tickId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => {
                const t = Date.now();
                this.left.tick(t);
                this.right.tick(t);
                return GLib.SOURCE_CONTINUE;
            });
        } else if (!counting && this.tickId) {
            GLib.source_remove(this.tickId);
            this.tickId = 0;
        }
    }

    setDots(on: { mic: boolean; camera: boolean; recording: boolean }): void {
        for (const [k, v] of Object.entries(on)) if (this.dot[k]) this.dot[k].visible = v;
    }

    /** Briefly replace the activities with a sign; level in 0..1 draws a bar. */
    showSign(icon: string, label: string, level: number | null): void {
        this.signIcon.icon_name = ICONS[icon] ?? icon;
        this.signLabel.text = label;
        this.signLabel.visible = label !== '';
        this.signBar.visible = level !== null;
        if (level !== null) {
            const w = this.signBar.width || 80;
            this.signFill.width = Math.round(w * Math.min(1, Math.max(0, level)));
        }
        this.left.actor.visible = this.right.actor.visible = false;
        this.sign.visible = true;
        if (this.signId) GLib.source_remove(this.signId);
        this.signId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SIGN_MS, () => {
            this.signId = 0;
            this.sign.visible = false;
            this.show(this.activities);
            return GLib.SOURCE_REMOVE;
        });
    }

    destroy(): void {
        this.off();
        if (this.tickId) GLib.source_remove(this.tickId);
        if (this.signId) GLib.source_remove(this.signId);
        this.tickId = this.signId = 0;
        this.actor.destroy();
    }
}
