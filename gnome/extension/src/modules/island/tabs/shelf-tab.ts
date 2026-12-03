// Island Shelf tab: files held for later (same shelf as the Dock and Files). Add what is on the clipboard or the newest download.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { ShelfItem } from '../../../gen/api.js';
import { fileIcon } from '../../dock/folder-tile.js';
import { Subs, Tab, TabHost, chip, iconButton, label, logError, scrollList } from './tab.js';

const CB = St.ClipboardType.CLIPBOARD;

/** Paths from a text/uri-list (or plain text holding absolute paths / file:// URIs). */
export function pathsFrom(text: string): string[] {
    return text.split(/\r?\n/).map(l => l.trim()).filter(l => l && !l.startsWith('#')).flatMap(l => {
        if (l.startsWith('file://')) {
            const p = Gio.File.new_for_uri(l).get_path();
            return p ? [p] : [];
        }
        return l.startsWith('/') ? [l] : [];
    });
}

export class ShelfTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-shelf', x_expand: true });
    private readonly list: St.BoxLayout;
    private readonly subs = new Subs();
    private items: ShelfItem[] = [];

    constructor(private readonly core: CoreClient, private readonly host: TabHost) {
        const top = new St.BoxLayout({ style_class: 'dp-island-presets' });
        top.add_child(chip('Add from clipboard', () => this.addFromClipboard()));
        top.add_child(chip('Add newest download', () => this.addDownload()));
        top.add_child(new St.Widget({ x_expand: true }));
        top.add_child(chip('Copy all', () => this.copy(this.items.map(i => i.path))));
        top.add_child(chip('Clear', () => core.api.shelfClear().catch(logError)));
        const { scroll, list } = scrollList();
        this.list = list;
        this.actor.add_child(top);
        this.actor.add_child(scroll);
        this.subs.add(core.on('shelf.changed', ({ items }) => this.show(items)));
        core.api.shelfList().then(this.subs.guard(l => this.show(l))).catch(logError);
    }

    private show(items: ShelfItem[]): void {
        this.items = items;
        this.list.destroy_all_children();
        for (const it of items) {
            const row = new St.BoxLayout({ style_class: 'dp-island-row' });
            row.add_child(fileIcon({ ...it, bytes: 0 }, 24));
            const name = label(it.name, 'dp-island-row-title');
            name.x_expand = true;
            name.clutter_text.ellipsize = 2; // middle
            const open = new St.Button({ child: name, can_focus: false, x_expand: true, accessible_name: `Open ${it.name}`, style_class: 'dp-island-note-item' });
            open.connect('clicked', () => {
                Gio.AppInfo.launch_default_for_uri_async(Gio.File.new_for_path(it.path).get_uri(), null, null, null);
                this.host.close();
            });
            row.add_child(open);
            row.add_child(iconButton('edit-copy-symbolic', `Copy ${it.name}`, () => this.copy([it.path])));
            row.add_child(iconButton('window-close-symbolic', `Take ${it.name} off the shelf`, () => this.core.api.shelfRemove({ path: it.path }).catch(logError)));
            row.y_align = Clutter.ActorAlign.START;
            this.list.add_child(row);
        }
        if (!items.length)
            this.list.add_child(label('Copy files in Files, then "Add from clipboard". Paste them anywhere later with "Copy".', 'dp-island-muted'));
    }

    private addFromClipboard(): void {
        const clip = St.Clipboard.get_default();
        clip.get_content(CB, 'text/uri-list', (_c, bytes) => {
            const data = bytes?.get_data();
            const text = data ? new TextDecoder().decode(data) : '';
            if (text) return this.add(pathsFrom(text));
            clip.get_text(CB, (_c2, t) => this.add(pathsFrom(t ?? '')));
        });
    }

    private addDownload(): void {
        this.core.api.folderRecent({ path: 'downloads', query: '', limit: 5 })
            .then(l => this.add(l.filter(e => !e.partial).slice(0, 1).map(e => e.path)))
            .catch(logError);
    }

    private add(paths: string[]): void {
        if (paths.length) this.core.api.shelfAdd({ paths }).catch(logError);
    }

    /** Files on the clipboard as a uri-list: paste them in Files or any app. */
    private copy(paths: string[]): void {
        if (!paths.length) return;
        const uris = paths.map(p => Gio.File.new_for_path(p).get_uri()).join('\r\n');
        St.Clipboard.get_default().set_content(CB, 'text/uri-list', new GLib.Bytes(new TextEncoder().encode(uris)));
    }

    destroy(): void {
        this.subs.clear();
        this.actor.destroy();
    }
}
