// Widgets module: desktop widgets under the windows (background group); faces from the core every 2 s (live) or each minute.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { WidgetDef, WidgetInstance, WidgetsState } from '../../gen/api.js';
import { sizePx, WidgetCard } from './widget-card.js';
import { addDesktopItems, asksText, CardMenu, logError, runAction } from './widgets-menu.js';
import { ScreenTime } from './screen-time.js';

export const SURFACE = 'gnome-widgets';
const LIVE_MS = 2000;
const IDLE_MS = 60_000;
const CLICK_PX = 4; // a press that moves less is a click, not a drag

interface Placed { card: WidgetCard; menu: CardMenu; inst: WidgetInstance }

export class WidgetsModule {
    private readonly placed = new Map<string, Placed>();
    private readonly offs: (() => void)[] = [];
    private readonly sigs: [{ disconnect(id: number): void }, number][] = [];
    private readonly iface = new Gio.Settings({ schema_id: 'org.gnome.desktop.interface' });
    private gallery: WidgetDef[] = [];
    private watched = new Set<string>();
    private refreshId = 0;
    private tickId = 0;
    private removeMenus: (() => void) | null = null;
    private readonly screenTime: ScreenTime;

    constructor(private readonly core: CoreClient) {
        this.screenTime = new ScreenTime(core);
        this.offs.push(
            core.on('widgets.state', s => this.sync(s)),
            // Shared objects a face shows: redraw soon after any surface changes them.
            core.on('stopwatch.state', () => this.soon()),
            core.on('todo.list', () => this.soon()),
            core.on('widgets.data', () => this.soon()),
            core.on('timer.changed', () => this.soon()),
            core.on('timer.removed', () => this.soon()),
            core.onPresence(up => { if (up) { this.screenTime.resend(); this.start(); } }),
        );
        this.sigs.push([Main.layoutManager, Main.layoutManager.connect('monitors-changed', () => this.relayout())]);
        this.sigs.push([this.iface, this.iface.connect('changed::color-scheme', () => this.refresh())]);
        this.tickId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => {
            for (const p of this.placed.values()) if (p.card.isClock) p.card.tick();
            return GLib.SOURCE_CONTINUE;
        });
    }

    private start(): void {
        this.core.api.surfaceVisible({ surface: SURFACE, visible: true }).catch(logError);
        this.core.api.widgetsGallery().then(g => { this.gallery = g; this.relayout(); }).catch(logError);
        this.core.api.widgetsState().then(s => this.sync(s)).catch(logError);
    }

    /** Re-adds menu items and keeps cards above the wallpaper (the shell rebuilds both on monitor changes). */
    private relayout(): void {
        this.removeMenus?.();
        this.removeMenus = addDesktopItems(this.core, this.gallery, d => this.add(d));
        for (const p of this.placed.values()) this.position(p);
    }

    private add(def: WidgetDef): void {
        const mon = Main.layoutManager.primaryIndex;
        const n = this.placed.size;
        this.core.api.widgetsAdd({ widget: def.id, size: def.sizes[0], monitor: mon, x: 48 + 24 * n, y: 64 + 24 * n }).catch(logError);
    }

    private sync(s: WidgetsState): void {
        const ids = new Set(s.instances.map(i => i.id));
        for (const [id, p] of this.placed) {
            if (ids.has(id)) continue;
            p.menu.destroy();
            p.card.destroy();
            this.placed.delete(id);
        }
        for (const inst of s.instances) {
            let p = this.placed.get(inst.id);
            if (!p) p = this.create(inst);
            p.inst = inst;
            this.position(p);
        }
        this.refresh();
    }

    private create(inst: WidgetInstance): Placed {
        const card = new WidgetCard(inst.id);
        const sizes = this.gallery.find(g => g.id === inst.widget)?.sizes ?? [inst.size];
        const p: Placed = { card, inst, menu: null as unknown as CardMenu };
        p.menu = new CardMenu(card.actor, this.core, () => this.placed.get(inst.id)?.inst ?? null, sizes);
        const [w, h] = sizePx(inst.size);
        card.actor.set_size(w, h);
        (Main.layoutManager as any)._backgroundGroup.add_child(card.actor);
        card.actor.connect('button-press-event', (_a: Clutter.Actor, ev: Clutter.Event) => {
            if (ev.get_button() === 3) { p.menu.open(); return Clutter.EVENT_STOP; }
            if (ev.get_button() === 1) { this.drag(p, ev); return Clutter.EVENT_STOP; }
            return Clutter.EVENT_PROPAGATE;
        });
        this.placed.set(inst.id, p);
        return p;
    }

    private position(p: Placed): void {
        const m = Main.layoutManager.monitors[p.inst.monitor] ?? Main.layoutManager.primaryMonitor;
        if (!m) return;
        const [w, h] = sizePx(p.inst.size);
        const x = Math.min(Math.max(0, p.inst.x), m.width - w);
        const y = Math.min(Math.max(0, p.inst.y), m.height - h);
        p.card.actor.set_position(m.x + x, m.y + y);
        p.card.actor.get_parent()?.set_child_above_sibling(p.card.actor, null);
    }

    /** Drag with the left button; the new place is saved in the core on release. */
    private drag(p: Placed, ev: Clutter.Event): void {
        const [px, py] = ev.get_coords();
        const [ax, ay] = p.card.actor.get_position();
        const grab = (global.stage as unknown as { grab(a: Clutter.Actor): { dismiss(): void } }).grab(p.card.actor);
        const motion = p.card.actor.connect('motion-event', (_a: Clutter.Actor, e: Clutter.Event) => {
            const [x, y] = e.get_coords();
            p.card.actor.set_position(ax + x - px, ay + y - py);
            return Clutter.EVENT_STOP;
        });
        const release = p.card.actor.connect('button-release-event', (_a: Clutter.Actor, e: Clutter.Event) => {
            p.card.actor.disconnect(motion);
            p.card.actor.disconnect(release);
            grab.dismiss();
            const [rx, ry] = e.get_coords();
            if (Math.abs(rx - px) < CLICK_PX && Math.abs(ry - py) < CLICK_PX) {
                p.card.actor.set_position(ax, ay);
                const first = p.card.actions[0];
                if (first && asksText(first)) p.menu.open();
                else if (first) runAction(this.core, first);
                return Clutter.EVENT_STOP;
            }
            const [x, y] = p.card.actor.get_position();
            const [cx, cy] = [x + p.card.actor.width / 2, y + p.card.actor.height / 2];
            const mons = Main.layoutManager.monitors;
            const mi = Math.max(0, mons.findIndex(m => cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height));
            const m = mons[mi];
            const inst = { ...p.inst, monitor: mi, x: Math.round(x - m.x), y: Math.round(y - m.y) };
            this.core.api.widgetsUpdate({ instance: inst }).catch(logError);
            return Clutter.EVENT_STOP;
        });
    }

    /** Fetches faces, watches the providers they need, and schedules the next fetch. */
    private refresh(): void {
        if (this.refreshId) GLib.source_remove(this.refreshId);
        this.refreshId = 0;
        if (!this.placed.size) { this.watch(new Set()); return; }
        const dark = this.iface.get_string('color-scheme') === 'prefer-dark';
        const offset = Math.round(Number(GLib.DateTime.new_now_local().get_utc_offset()) / 60_000_000);
        this.core.api.widgetsFaces({ dark, utc_offset_min: offset }).then(faces => {
            let live = false;
            const needs = new Set<string>();
            for (const f of faces) {
                const p = this.placed.get(f.id);
                p?.card.set(f);
                p?.menu.setActions(f.actions);
                live ||= f.live;
                f.needs.forEach(n => needs.add(n));
            }
            this.watch(needs);
            this.schedule(live ? LIVE_MS : IDLE_MS - (Date.now() % 60_000) + 50);
        }).catch(e => { logError(e); this.schedule(IDLE_MS); });
    }

    /** Redraw shortly (several events can arrive together). */
    private soon(): void {
        if (this.placed.size) this.schedule(80);
    }

    private schedule(ms: number): void {
        if (this.refreshId) GLib.source_remove(this.refreshId);
        this.refreshId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this.refreshId = 0;
            this.refresh();
            return GLib.SOURCE_REMOVE;
        });
    }

    private watch(needs: Set<string>): void {
        for (const p of needs) if (!this.watched.has(p)) this.core.api.providerWatch({ provider: p, surface: SURFACE, on: true }).catch(logError);
        for (const p of this.watched) if (!needs.has(p)) this.core.api.providerWatch({ provider: p, surface: SURFACE, on: false }).catch(logError);
        this.watched = needs;
    }

    destroy(): void {
        this.screenTime.destroy();
        this.offs.splice(0).forEach(off => off());
        this.sigs.splice(0).forEach(([o, id]) => o.disconnect(id));
        if (this.refreshId) GLib.source_remove(this.refreshId);
        if (this.tickId) GLib.source_remove(this.tickId);
        this.watch(new Set());
        this.core.api.surfaceVisible({ surface: SURFACE, visible: false }).catch(logError);
        this.removeMenus?.();
        for (const p of this.placed.values()) { p.menu.destroy(); p.card.destroy(); }
        this.placed.clear();
    }
}
