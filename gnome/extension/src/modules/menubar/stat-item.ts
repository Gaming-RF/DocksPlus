// Base for system menu bar items: a top-bar button that watches providers while shown (and extra ones while its menu is open).

import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { CoreClient } from '../../core-client.js';
import { MENUBAR_ITEMS } from '../../gen/catalog.js';
import { Events } from '../../gen/api.js';

export interface ItemSpec {
    /** Catalog id (catalog/menubar.toml). */
    id: string;
    icon: string;
    /** Providers watched while the item is in the bar. */
    watch: string[];
    /** Providers watched only while the menu is open (e.g. processes). */
    menuWatch?: string[];
}

export abstract class StatItem {
    protected readonly button: PanelMenu.Button;
    protected readonly bar: St.BoxLayout;
    protected readonly menu: PopupMenu.PopupMenu;
    private readonly offs: (() => void)[] = [];
    private readonly surface: string;

    constructor(protected readonly core: CoreClient, private readonly spec: ItemSpec, position: number) {
        this.surface = `menubar.${spec.id}`;
        const name = MENUBAR_ITEMS.find(i => i.id === spec.id)?.name ?? spec.id;
        this.button = new PanelMenu.Button(0.0, `DockPlus ${name}`, false);
        this.bar = new St.BoxLayout({ style_class: 'panel-status-menu-box dp-stat' });
        this.bar.add_child(new St.Icon({ icon_name: spec.icon, style_class: 'system-status-icon' }));
        this.button.add_child(this.bar);
        this.menu = this.button.menu as PopupMenu.PopupMenu;
        Main.panel.addToStatusArea(`dockplus-${spec.id}`, this.button, position, 'right');
    }

    /** Subclasses call this last in their constructor, once their widgets exist. */
    protected start(): void {
        // PopupMenu's JS signals are not in the typings.
        const menu = this.menu as unknown as { connect(s: string, f: (m: unknown, open: boolean) => void): number };
        menu.connect('open-state-changed', (_m, open) => this.watch(this.spec.menuWatch ?? [], `${this.surface}.menu`, open));
        this.offs.push(this.core.onPresence(up => {
            if (up) this.watch(this.spec.watch, this.surface, true);
            this.onPresence(up);
        }));
    }

    protected on<K extends keyof Events>(topic: K, fn: (payload: Events[K]) => void): void {
        this.offs.push(this.core.on(topic, fn));
    }

    /** Daemon came or went; default: nothing to refetch (samples arrive on their own). */
    protected onPresence(_up: boolean): void {}

    private watch(providers: string[], surface: string, on: boolean): void {
        if (!this.core.up) return;
        for (const provider of providers)
            this.core.api.providerWatch({ provider, surface, on }).catch(logError);
    }

    destroy(): void {
        this.offs.splice(0).forEach(off => off());
        this.watch(this.spec.watch, this.surface, false);
        this.watch(this.spec.menuWatch ?? [], `${this.surface}.menu`, false);
        this.button.destroy();
    }
}

export function logError(e: unknown): void {
    console.error(`DockPlus menubar: ${e}`);
}
