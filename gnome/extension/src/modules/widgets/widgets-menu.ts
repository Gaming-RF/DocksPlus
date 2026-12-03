// Widget menus on GNOME: "Add Widget" + "Widget Look" in the desktop right-click menu, and a card's own menu (actions, size, options, remove).

import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { CoreClient } from '../../core-client.js';
import { WidgetAction, WidgetDef, WidgetInstance } from '../../gen/api.js';

const GROUPS: Record<string, string> = {
    time: 'Time', clocks: 'Clocks', day: 'Your Day', focus: 'Focus', screentime: 'Screen Time',
    media: 'Media', system: 'Your Computer', dev: 'Developer', tools: 'Tools',
};
const LOOKS = [['auto', 'Follow System'], ['light', 'Light'], ['dark', 'Dark'], ['clear', 'Clear'], ['tinted', 'Tinted']];

export function logError(e: unknown): void {
    console.error(`DockPlus widgets: ${e}`);
}

interface BgMenu { addMenuItem(item: PopupMenu.PopupBaseMenuItem | PopupMenu.PopupSeparatorMenuItem, pos?: number): void }

/** The desktop right-click menus of every monitor (rebuilt by the shell when monitors change). */
function bgMenus(): BgMenu[] {
    const managers = (Main.layoutManager as any)._bgManagers as { backgroundActor: { _backgroundMenu?: BgMenu } }[] | undefined;
    return (managers ?? []).map(m => m.backgroundActor._backgroundMenu).filter((m): m is BgMenu => !!m);
}

/** Adds our items to the desktop menus; returns a remover. */
export function addDesktopItems(core: CoreClient, gallery: WidgetDef[], place: (def: WidgetDef) => void): () => void {
    const items: PopupMenu.PopupBaseMenuItem[] = [];
    for (const menu of bgMenus()) {
        const sep = new PopupMenu.PopupSeparatorMenuItem();
        const add = new PopupMenu.PopupSubMenuMenuItem('Add Widget');
        for (const [group, name] of Object.entries(GROUPS)) {
            const defs = gallery.filter(d => d.group === group);
            if (!defs.length) continue;
            add.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem(name));
            for (const d of defs) add.menu.addAction(d.name, () => place(d));
        }
        const look = new PopupMenu.PopupSubMenuMenuItem('Widget Look');
        for (const [id, name] of LOOKS)
            look.menu.addAction(name, () => { core.api.widgetsSetAppearance({ appearance: id }).catch(logError); });
        menu.addMenuItem(sep);
        menu.addMenuItem(add);
        menu.addMenuItem(look);
        items.push(sep as unknown as PopupMenu.PopupBaseMenuItem, add, look);
    }
    return () => items.forEach(i => i.destroy());
}

/** A card's right-click menu: its sizes and Remove. */
/** Runs a face action; "{text}" in its args is replaced by what the user typed. */
export function runAction(core: CoreClient, a: WidgetAction, text = ''): void {
    const args = a.args.replace('"{text}"', JSON.stringify(text));
    core.run(a.method, args).catch(logError);
}

export function asksText(a: WidgetAction): boolean {
    return a.args.includes('"{text}"');
}

/** Opens the DockPlus Settings app on a page (its binary takes the page name). */
export function openSettings(page: string): void {
    try {
        const bin = GLib.find_program_in_path('dockplus-settings') ?? `${GLib.get_home_dir()}/.local/bin/dockplus-settings`;
        if (GLib.file_test(bin, GLib.FileTest.IS_EXECUTABLE)) {
            GLib.spawn_async(null, [bin, page], null, GLib.SpawnFlags.DEFAULT, null);
            return;
        }
        Shell.AppSystem.get_default().lookup_app('io.github.gaming_rf.DockPlus.Settings.desktop')?.activate();
    } catch (e) {
        logError(e);
    }
}

export class CardMenu {
    private readonly menu: PopupMenu.PopupMenu;
    private readonly manager: PopupMenu.PopupMenuManager;
    private readonly acts = new PopupMenu.PopupMenuSection();
    private shown = '';
    private entry: St.Entry | null = null;

    constructor(source: St.Widget, private readonly core: CoreClient, get: () => WidgetInstance | null, sizes: string[]) {
        this.menu = new PopupMenu.PopupMenu(source, 0.5, St.Side.TOP);
        this.manager = new PopupMenu.PopupMenuManager(source);
        this.manager.addMenu(this.menu, 0);
        Main.uiGroup.add_child(this.menu.actor);
        this.menu.actor.hide();
        this.menu.addMenuItem(this.acts);
        for (const s of sizes) {
            this.menu.addAction(`Size ${s}`, () => {
                const w = get();
                if (w && w.size !== s) core.api.widgetsUpdate({ instance: { ...w, size: s } }).catch(logError);
            });
        }
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.menu.addAction('Options…', () => openSettings('widgets'));
        this.menu.addAction('Remove Widget', () => {
            const w = get();
            if (w) core.api.widgetsRemove({ id: w.id }).catch(logError);
        });
    }

    /** The face's actions on top of the menu (rebuilt only when they change). */
    setActions(actions: WidgetAction[]): void {
        const key = JSON.stringify(actions);
        if (key === this.shown) return;
        this.shown = key;
        this.acts.removeAll();
        this.entry = null;
        for (const a of actions) {
            if (asksText(a)) {
                const item = new PopupMenu.PopupBaseMenuItem({ activate: false, can_focus: false });
                const entry = new St.Entry({ hint_text: a.label, can_focus: true, x_expand: true, style_class: 'dp-widget-entry' });
                entry.clutter_text.connect('activate', () => {
                    const t = entry.get_text().trim();
                    if (t) runAction(this.core, a, t);
                    entry.set_text('');
                    this.menu.close(true);
                });
                item.add_child(entry);
                this.entry = entry;
                this.acts.addMenuItem(item);
            } else this.acts.addAction(a.label, () => runAction(this.core, a));
        }
        if (actions.length) this.acts.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
    }

    open(): void {
        this.menu.open(true);
        this.entry?.grab_key_focus();
    }

    destroy(): void {
        this.menu.destroy();
    }
}
