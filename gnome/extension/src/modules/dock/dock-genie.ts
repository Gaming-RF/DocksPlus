// Dock minimize effect (GNOME): Genie pours the window into its dock icon (a Clutter deform mesh) and back out on restore.
// The shell's own minimize / unminimize handlers are blocked only while Genie is on; other windows fall back to them.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const DURATION_MS = 420;
/** How far the near edge leads the far edge (0 = the whole window moves at once). */
const LAG = 1.2;
const TILES = 24;
const TRACE = GLib.getenv('DOCKPLUS_DOCK_TRACE') !== null;
/** The headless e2e shell has animations off; it still runs Genie so the effect is exercised. */
const FORCE = GLib.getenv('DOCKPLUS_E2E_TABS') !== null;

type Side = 'bottom' | 'left' | 'right';
type Rect = { x: number; y: number; w: number; h: number };

const clamp = (v: number) => Math.max(0, Math.min(1, v));
const smooth = (t: number) => t * t * (3 - 2 * t);
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

const GenieEffect = GObject.registerClass(
    class GenieEffect extends Clutter.DeformEffect {
        progress = 0;
        /** The icon, in the actor's own coordinates. */
        icon: Rect = { x: 0, y: 0, w: 0, h: 0 };
        side: Side = 'bottom';

        vfunc_deform_vertex(w: number, h: number, v: { x: number; y: number }): void {
            const i = this.icon;
            // b: how near this vertex is to the dock (1 = the edge facing it); it starts moving first.
            const b = this.side === 'bottom' ? v.y / h : this.side === 'left' ? 1 - v.x / w : v.x / w;
            const p = clamp(this.progress * (1 + LAG) - LAG * (1 - b));
            const squeeze = smooth(clamp(this.progress * 1.8 - 0.4 * (1 - b)));
            const travel = smooth(p);
            if (this.side === 'bottom') {
                v.x = lerp(v.x, i.x + (v.x / w) * i.w, squeeze);
                v.y = lerp(v.y, i.y + b * i.h, travel);
            } else {
                v.y = lerp(v.y, i.y + (v.y / h) * i.h, squeeze);
                v.x = lerp(v.x, i.x + (v.x / w) * i.w, travel);
            }
        }
    });

/** Finds a window's dock icon on screen (stage coordinates), or null when the app has none. */
export type IconFinder = (win: Meta.Window) => Rect | null;

export class Genie {
    private readonly wm = (Main.wm as unknown as { _shellwm: Shell.WM })._shellwm;
    private blocked: number[] = [];
    private sigs: number[] = [];
    private running = new Map<Meta.WindowActor, { id: number; minimize: boolean }>();

    constructor(private readonly find: IconFinder, private readonly side: () => Side) {}

    /** On: our handlers run and the shell's are blocked. Off: back to the shell's. */
    set on(on: boolean) {
        if (on === this.sigs.length > 0) return;
        if (on) {
            for (const sig of ['minimize', 'unminimize']) {
                // The shell connected its handler first, so it is the first match.
                const id = Number(GObject.signal_handler_find(this.wm, { signalId: sig } as unknown as GObject.SignalMatch) ?? 0);
                if (id) { GObject.signal_handler_block(this.wm, id); this.blocked.push(id); }
            }
            this.sigs = [
                this.wm.connect('minimize', (_w: Shell.WM, a: Meta.WindowActor) => this.run(a, true)),
                this.wm.connect('unminimize', (_w: Shell.WM, a: Meta.WindowActor) => this.run(a, false)),
            ];
        } else {
            [...this.running].forEach(([a, r]) => this.finish(a, r.minimize));
            this.sigs.forEach(id => this.wm.disconnect(id));
            this.blocked.forEach(id => GObject.signal_handler_unblock(this.wm, id));
            this.sigs = [];
            this.blocked = [];
        }
    }

    private shellFallback(actor: Meta.WindowActor, minimize: boolean): void {
        const wm = Main.wm as unknown as Record<string, (wm: Shell.WM, a: Meta.WindowActor) => void>;
        wm[minimize ? '_minimizeWindow' : '_unminimizeWindow'].call(Main.wm, this.wm, actor);
    }

    private run(actor: Meta.WindowActor, minimize: boolean): void {
        const win = actor.meta_window;
        const icon = win && win.get_window_type() === Meta.WindowType.NORMAL && !win.is_monitor_sized() ? this.find(win) : null;
        if (!icon || !(St.Settings.get().enable_animations || FORCE) || this.running.has(actor)) {
            if (TRACE) console.log(`DockPlus dock: genie falls back (icon ${!!icon}, animations ${St.Settings.get().enable_animations})`);
            this.shellFallback(actor, minimize);
            return;
        }
        if (TRACE) console.log(`DockPlus dock: genie ${minimize ? 'minimize' : 'unminimize'} ${Shell.WindowTracker.get_default().get_window_app(win!)?.get_id()}`);
        const effect = new GenieEffect();
        effect.set_n_tiles(TILES, TILES);
        effect.side = this.side();
        const [ax, ay] = actor.get_transformed_position();
        effect.icon = { x: icon.x - ax, y: icon.y - ay, w: icon.w, h: icon.h };
        effect.progress = minimize ? 0 : 1;
        actor.add_effect_with_name('dp-genie', effect);
        actor.show();
        const start = GLib.get_monotonic_time();
        const id = GLib.timeout_add(GLib.PRIORITY_HIGH, 16, () => {
            const t = clamp((GLib.get_monotonic_time() - start) / 1000 / DURATION_MS);
            effect.progress = minimize ? t : 1 - t;
            actor.opacity = Math.round(255 * (minimize ? 1 - t * t : 1 - (1 - t) * (1 - t)));
            effect.invalidate();
            if (t < 1) return GLib.SOURCE_CONTINUE;
            this.running.delete(actor); // the source ends itself
            this.finish(actor, minimize);
            return GLib.SOURCE_REMOVE;
        });
        this.running.set(actor, { id, minimize });
    }

    private finish(actor: Meta.WindowActor, minimize: boolean): void {
        const r = this.running.get(actor);
        if (r) GLib.source_remove(r.id);
        this.running.delete(actor);
        actor.remove_effect_by_name('dp-genie');
        actor.opacity = 255;
        if (minimize) this.wm.completed_minimize(actor);
        else this.wm.completed_unminimize(actor);
        // e2e: Wayland clients can't unminimize themselves, so the shell brings the window back (as a dock click would).
        if (FORCE && minimize) {
            const win = actor.meta_window;
            GLib.timeout_add(GLib.PRIORITY_DEFAULT, 300, () => { win?.unminimize(); return GLib.SOURCE_REMOVE; });
        }
    }

    destroy(): void {
        this.on = false;
    }
}
