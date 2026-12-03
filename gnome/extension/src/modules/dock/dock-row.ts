// Dock row: builds icons for the core's items (apps, recents, folders, widget tiles, separators) and magnifies near the pointer.

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { DockItem, DockState } from '../../gen/api.js';
import { AppIcon } from './app-icon.js';
import { DockCard } from './dock-card.js';
import { FolderTile } from './folder-tile.js';
import { buildTile } from './tiles.js';

/** Anything in the row: its actor, and an optional teardown. */
export interface Slot {
    readonly actor: St.Widget;
    /** Separators keep their size when the row shrinks to fit. */
    readonly separator?: boolean;
    destroy(): void;
}

/** How far (in icon widths) magnification reaches either side of the pointer. */
const REACH = 2.5;
/** Smallest icon size the row shrinks to when it doesn't fit the screen. */
const MIN_SIZE = 24;

export class DockRow {
    readonly actor = new St.BoxLayout({ style_class: 'dp-dock-row', reactive: true });
    readonly card: DockCard;
    private slots: Slot[] = [];
    private state: DockState | null = null;
    private readonly appSys = Shell.AppSystem.get_default();
    private readonly appSig: number;
    private readonly focusSig: number;
    private key = '';
    /** Icon size that fits the screen (0 = the user's size). */
    private fit = 0;

    constructor(private readonly core: CoreClient) {
        this.card = new DockCard();
        // Running apps change the recents section; rebuild only when the set really changes.
        this.appSig = this.appSys.connect('app-state-changed', () => this.rebuildIfChanged());
        const tracker = Shell.WindowTracker.get_default();
        this.focusSig = tracker.connect('notify::focus-app', () => {
            const app = tracker.focus_app;
            if (app && core.up) core.api.dockAppOpened({ app: app.get_id() }).catch(() => {});
        });
        this.actor.connect('motion-event', (_a: unknown, ev: Clutter.Event) => this.magnify(ev));
        this.actor.connect('leave-event', () => this.unmagnify());
    }

    /** True while a card or menu is open (keeps an auto-hidden dock out). */
    get busy(): boolean {
        return this.card.isOpen || this.slots.some(s => (s as Partial<AppIcon>).menuOpen === true);
    }

    apply(s: DockState): void {
        this.state = s;
        this.actor.vertical = s.settings.position !== 'bottom';
        this.rebuild();
    }

    /** Pinned apps, then running / recent unpinned apps, then the rest of the items. */
    private plan(s: DockState): DockItem[] {
        const pinned = new Set(s.items.filter(i => i.kind === 'app').map(i => i.id));
        const firstOther = s.items.findIndex(i => i.kind !== 'app');
        const apps = firstOther < 0 ? s.items : s.items.slice(0, firstOther);
        const rest = firstOther < 0 ? [] : s.items.slice(firstOther);
        const extra: DockItem[] = [];
        for (const app of this.appSys.get_running()) {
            if (!pinned.has(app.get_id())) extra.push({ kind: 'app', id: app.get_id() });
        }
        if (s.settings.recents) {
            let added = 0;
            for (const id of s.recents) {
                if (added >= s.settings.recent_count) break;
                if (pinned.has(id) || extra.some(e => e.id === id) || !this.appSys.lookup_app(id)) continue;
                extra.push({ kind: 'app', id });
                added++;
            }
        }
        const sep: DockItem[] = extra.length ? [{ kind: 'separator', id: 'recent' }] : [];
        return [...apps, ...sep, ...extra, ...rest];
    }

    /** The icon size in use: the user's size, shrunk to fit. */
    get iconSize(): number {
        const want = this.state?.settings.size ?? 48;
        return this.fit ? Math.min(want, this.fit) : want;
    }

    /**
     * Fit the row into `avail` px along its axis, given its natural length `nat` now.
     * Each icon is its size plus fixed padding, so length = overhead + count * size: solve for size.
     * Returns true when it rebuilt at a new size (measure again).
     */
    fitTo(avail: number, nat: number): boolean {
        const s = this.state;
        const n = this.slots.filter(x => !x.separator).length;
        if (!s || !n) return false;
        const cur = this.iconSize;
        const overhead = nat - n * cur;
        const want = Math.max(MIN_SIZE, Math.min(s.settings.size, Math.floor((avail - overhead) / n)));
        if (want === cur) return false;
        this.fit = want;
        this.rebuild();
        return true;
    }

    private rebuildIfChanged(): void {
        if (this.state && JSON.stringify(this.plan(this.state)) !== this.key) this.rebuild();
        else this.slots.forEach(s => (s as Partial<AppIcon>).sync?.());
    }

    private rebuild(): void {
        const s = this.state;
        if (!s) return;
        const items = this.plan(s);
        this.key = JSON.stringify(items);
        this.slots.forEach(x => x.destroy());
        this.slots = [];
        const size = this.iconSize;
        const pinned = new Set(s.items.filter(i => i.kind === 'app').map(i => i.id));
        for (const it of items) {
            const slot = this.build(it, size, pinned.has(it.id), s);
            if (slot) {
                this.slots.push(slot);
                this.actor.add_child(slot.actor);
            }
        }
    }

    private build(it: DockItem, size: number, pinned: boolean, s: DockState): Slot | null {
        switch (it.kind) {
            case 'app': {
                const app = this.appSys.lookup_app(it.id);
                return app ? new AppIcon(this.core, app, size, pinned, s) : null;
            }
            case 'separator':
                return {
                    actor: new St.Widget({ style_class: this.actor.vertical ? 'dp-dock-sep dp-dock-sep-h' : 'dp-dock-sep' }),
                    separator: true,
                    destroy() { this.actor.destroy(); },
                };
            case 'folder':
                return new FolderTile(this.core, it.id, size, this.card);
            case 'widget':
                return buildTile(this.core, it.id, size, this.card);
            default:
                return null;
        }
    }

    /** Scale icons by distance to the pointer (cosine falloff); no work at all while the pointer is away. */
    private magnify(ev: Clutter.Event): boolean {
        // Reduce motion (GNOME Accessibility > "Reduce Animation") turns magnification off; ease() already skips animations.
        const max = St.Settings.get().enable_animations ? this.state?.settings.magnify ?? 1 : 1;
        if (max <= 1.01 || this.card.isOpen) return Clutter.EVENT_PROPAGATE;
        const [px, py] = ev.get_coords();
        const vertical = this.actor.vertical;
        const size = this.iconSize;
        for (const s of this.slots) {
            const [x, y] = s.actor.get_transformed_position();
            const [w, h] = s.actor.get_transformed_size();
            const d = vertical ? Math.abs(py - (y + h / 2)) : Math.abs(px - (x + w / 2));
            const t = Math.min(1, d / (size * REACH));
            const scale = 1 + (max - 1) * (Math.cos(t * Math.PI) + 1) / 2;
            s.actor.set_pivot_point(vertical ? (this.state!.settings.position === 'left' ? 0 : 1) : 0.5, vertical ? 0.5 : 1);
            s.actor.set_scale(scale, scale);
        }
        return Clutter.EVENT_PROPAGATE;
    }

    private unmagnify(): void {
        for (const s of this.slots)
            (s.actor as unknown as { ease(p: object): void }).ease({ scale_x: 1, scale_y: 1, duration: 150, mode: Clutter.AnimationMode.EASE_OUT_QUAD });
    }

    destroy(): void {
        this.appSys.disconnect(this.appSig);
        Shell.WindowTracker.get_default().disconnect(this.focusSig);
        this.slots.forEach(s => s.destroy());
        this.slots = [];
        this.card.destroy();
        this.actor.destroy();
    }
}
