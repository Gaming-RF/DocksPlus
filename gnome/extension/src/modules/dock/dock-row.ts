// Dock row: builds icons for the core's items (apps, recents, folders, widget tiles, separators) and magnifies near the pointer.

import Clutter from 'gi://Clutter';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { DockItem, DockState } from '../../gen/api.js';
import { AppIcon } from './app-icon.js';
import { DropHost, acceptApps, dragApp } from './dock-dnd.js';
import { Pager } from './dock-pages.js';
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

export class DockRow implements DropHost {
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
        acceptApps(this);
        this.pager = new Pager(this.actor);
    }

    private readonly pager: Pager;

    /** How many pages the row is cut into (1 = it all fits). */
    get pages(): number {
        return this.pager.count;
    }

    get vertical(): boolean {
        return this.actor.vertical;
    }

    /** The pinned app icons, in order. */
    private pinnedIcons(): AppIcon[] {
        return this.slots.filter((s): s is AppIcon => s instanceof AppIcon && s.pinned);
    }

    /** A window's dock icon on screen, for Genie; null when its app has no icon on the dock. */
    iconRect(win: Meta.Window): { x: number; y: number; w: number; h: number } | null {
        const app = Shell.WindowTracker.get_default().get_window_app(win);
        const icon = app && this.slots.find((s): s is AppIcon => s instanceof AppIcon && s.app.get_id() === app.get_id());
        if (!icon || !icon.actor.mapped) return null;
        const [x, y] = icon.actor.get_transformed_position();
        const [w, h] = icon.actor.get_transformed_size();
        return { x, y, w, h };
    }

    isPinned(appId: string): boolean {
        return this.state?.items.some(i => i.kind === 'app' && i.id === appId) ?? false;
    }

    dropIndex(x: number, y: number, appId: string): number {
        const at = this.vertical ? y : x;
        return this.pinnedIcons()
            .filter(i => i.app.get_id() !== appId)
            .filter(i => (this.vertical ? i.actor.y + i.actor.height / 2 : i.actor.x + i.actor.width / 2) < at).length;
    }

    gap(index: number): void {
        const shift = index < 0 ? 0 : this.iconSize / 2;
        this.pinnedIcons().forEach((icon, i) => {
            const d = i >= index ? shift : 0;
            icon.actor.set_translation(this.vertical ? 0 : d, this.vertical ? d : 0, 0);
        });
    }

    /** Pinned apps first (the dropped one at `index`), then the dock's other items unchanged. */
    pin(appId: string, index: number): void {
        const s = this.state;
        if (!s) return;
        const apps = s.items.filter(i => i.kind === 'app' && i.id !== appId);
        const rest = s.items.filter(i => i.kind !== 'app');
        apps.splice(Math.max(0, Math.min(index, apps.length)), 0, { kind: 'app', id: appId });
        this.core.api.dockSetItems({ items: [...apps, ...rest] }).catch(e => console.error(`DockPlus dock: ${e}`));
    }

    unpin(appId: string): void {
        const s = this.state;
        if (!s) return;
        const items = s.items.filter(i => !(i.kind === 'app' && i.id === appId));
        this.core.api.dockSetItems({ items }).catch(e => console.error(`DockPlus dock: ${e}`));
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
        if (this.pager.cutAlready(avail)) return false;
        if (this.pager.paged) {
            this.rebuild(); // the room changed: measure the whole row again
            return true;
        }
        const cur = this.iconSize;
        const overhead = nat - n * cur;
        // Even the smallest icons don't fit: pages, turned with a chevron or the scroll wheel.
        if (cur === MIN_SIZE && nat > avail) {
            this.pager.cut(this.slots.map(x => x.actor), avail);
            return this.pager.paged;
        }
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
        this.pager.reset();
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
                if (!app) return null;
                const icon = new AppIcon(this.core, app, size, pinned, s);
                dragApp(icon.actor, app, size, this);
                return icon;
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
