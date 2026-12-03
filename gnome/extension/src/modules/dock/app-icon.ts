// Dock app icon: launch / focus on click, new window on middle click, running dots, right-click menu (pin, new window, quit).

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { CoreClient } from '../../core-client.js';
import { DockItem, DockState } from '../../gen/api.js';
import { logError } from './dock.js';

const MAX_DOTS = 3;

export class AppIcon {
    readonly actor: St.Button;
    private readonly dots = new St.BoxLayout({ style_class: 'dp-dock-dots', x_align: Clutter.ActorAlign.CENTER });
    private menu: PopupMenu.PopupMenu | null = null;
    private manager: PopupMenu.PopupMenuManager | null = null;

    constructor(
        private readonly core: CoreClient,
        private readonly app: Shell.App,
        size: number,
        private readonly pinned: boolean,
        private readonly state: DockState,
    ) {
        const box = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-app-box' });
        box.add_child(app.create_icon_texture(size) as St.Widget);
        box.add_child(this.dots);
        this.actor = new St.Button({
            style_class: 'dp-dock-item', child: box, can_focus: false, accessible_name: app.get_name(),
            button_mask: St.ButtonMask.ONE | St.ButtonMask.TWO | St.ButtonMask.THREE,
        });
        this.actor.connect('clicked', (_b: unknown, button: number) => this.onClick(button));
        this.sync();
    }

    get menuOpen(): boolean {
        return this.menu?.isOpen ?? false;
    }

    /** Running dots (one per window, up to three) when indicators are on. */
    sync(): void {
        this.dots.destroy_all_children();
        if (!this.state.settings.indicators || this.app.state !== Shell.AppState.RUNNING) return;
        const n = Math.max(1, Math.min(MAX_DOTS, this.app.get_n_windows()));
        for (let i = 0; i < n; i++) this.dots.add_child(new St.Widget({ style_class: 'dp-dock-dot' }));
    }

    private onClick(button: number): void {
        if (button === Clutter.BUTTON_SECONDARY) return this.openMenu();
        if (button === Clutter.BUTTON_MIDDLE || this.app.state !== Shell.AppState.RUNNING) {
            this.bounce();
            this.app.open_new_window(-1);
        } else {
            this.app.activate();
        }
        Main.overview.hide();
        this.core.api.dockAppOpened({ app: this.app.get_id() }).catch(logError);
    }

    /** "scale" (default) gives the icon a little hop when it launches; "none" doesn't. */
    private bounce(): void {
        if (this.state.settings.animation === 'none') return;
        const a = this.actor as unknown as { ease(p: object): void };
        this.actor.set_pivot_point(0.5, 1);
        a.ease({
            scale_x: 1.15, scale_y: 1.15, duration: 120, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            onComplete: () => a.ease({ scale_x: 1, scale_y: 1, duration: 180, mode: Clutter.AnimationMode.EASE_OUT_BOUNCE }),
        });
    }

    private openMenu(): void {
        if (!this.menu) {
            const side = { bottom: St.Side.BOTTOM, left: St.Side.LEFT, right: St.Side.RIGHT }[this.state.settings.position] ?? St.Side.BOTTOM;
            this.menu = new PopupMenu.PopupMenu(this.actor, 0.5, side);
            Main.uiGroup.add_child(this.menu.actor);
            this.menu.actor.hide();
            this.manager = new PopupMenu.PopupMenuManager(this.actor);
            this.manager.addMenu(this.menu, 0);
        }
        this.menu.removeAll();
        const add = (label: string, fn: () => void) => this.menu!.addAction(label, fn);
        add('New Window', () => this.app.open_new_window(-1));
        add(this.pinned ? 'Unpin from Dock' : 'Pin to Dock', () => this.togglePin());
        if (this.app.state === Shell.AppState.RUNNING) add('Quit', () => this.app.request_quit());
        this.menu.open(true);
    }

    private togglePin(): void {
        const id = this.app.get_id();
        let items: DockItem[] = this.state.items.filter(i => !(i.kind === 'app' && i.id === id));
        if (!this.pinned) {
            // New pins go after the last pinned app.
            const at = items.findIndex(i => i.kind !== 'app');
            const pos = at < 0 ? items.length : at;
            items = [...items.slice(0, pos), { kind: 'app', id }, ...items.slice(pos)];
        }
        this.core.api.dockSetItems({ items }).catch(logError);
    }

    destroy(): void {
        this.menu?.destroy();
        this.menu = null;
        this.actor.destroy();
    }
}
