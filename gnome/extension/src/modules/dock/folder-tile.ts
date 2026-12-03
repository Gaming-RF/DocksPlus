// Dock folder tile (Downloads or any folder): newest file as the face, a ring while downloading, one hop when done; card lists files by day.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { FileEntry } from '../../gen/api.js';
import { bytes } from '../../units.js';
import { CardContent, DockCard } from './dock-card.js';

const REFRESH_MS = 300;
const CARD_LIMIT = 60;

export function folderPath(id: string): string {
    return id === 'downloads' ? GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_DOWNLOAD) ?? GLib.build_filenamev([GLib.get_home_dir(), 'Downloads']) : id;
}

/** Thumbnail for images, else the theme icon for the file's type. */
export function fileIcon(e: { path: string; name: string; kind: string; bytes: number }, size: number): St.Icon {
    const file = Gio.File.new_for_path(e.path);
    let gicon: Gio.Icon;
    if (e.kind === 'folder') gicon = Gio.ThemedIcon.new('folder');
    else if (e.kind === 'image' && e.bytes < 20_000_000) gicon = Gio.FileIcon.new(file);
    else gicon = Gio.content_type_get_icon(Gio.content_type_guess(e.name, null)[0]);
    return new St.Icon({ gicon, icon_size: size, style_class: 'dp-dock-file-icon' });
}

function dayOf(ms: number): string {
    const d = GLib.DateTime.new_from_unix_local(Math.floor(ms / 1000));
    const today = GLib.DateTime.new_now_local();
    const diff = today.get_day_of_year() - d.get_day_of_year() + 365 * (today.get_year() - d.get_year());
    return diff === 0 ? 'Today' : diff === 1 ? 'Yesterday' : d.format('%A %-d %B') ?? '';
}

export class FolderTile {
    readonly actor: St.Widget;
    private readonly faceBin = new St.Bin({ x_expand: true, y_expand: true });
    private readonly ring = new St.Widget({ style_class: 'dp-dock-ring', visible: false });
    private readonly monitor: Gio.FileMonitor | null;
    private readonly monitorId: number;
    private readonly path: string;
    private refreshId = 0;
    private downloading = false;
    /** Set on destroy: a reply that lands later must not touch the dead actors. */
    private gone = false;

    constructor(private readonly core: CoreClient, private readonly id: string, private readonly size: number, private readonly card: DockCard) {
        this.path = folderPath(id);
        const name = GLib.path_get_basename(this.path);
        this.actor = new St.Widget({
            style_class: 'dp-dock-item dp-dock-folder', reactive: true, track_hover: true, accessible_name: name,
            width: size, height: size, layout_manager: new Clutter.BinLayout(),
        });
        this.actor.add_child(this.faceBin);
        this.actor.add_child(this.ring);
        this.actor.connect('button-release-event', () => { this.openCard(name); return Clutter.EVENT_STOP; });
        // Changes in the folder (not polling) refresh the face.
        try {
            this.monitor = Gio.File.new_for_path(this.path).monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, null);
            this.monitorId = this.monitor.connect('changed', () => this.refreshSoon());
        } catch (e) {
            console.error(`DockPlus dock: cannot watch ${this.path}: ${e}`);
            this.monitor = null;
            this.monitorId = 0;
        }
        this.refresh();
    }

    private refreshSoon(): void {
        if (this.refreshId) return;
        this.refreshId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, REFRESH_MS, () => {
            this.refreshId = 0;
            this.refresh();
            return GLib.SOURCE_REMOVE;
        });
    }

    private refresh(): void {
        if (!this.core.up) return this.showFace(null);
        this.core.api.folderRecent({ path: this.id, query: '', limit: 5 })
            .then(list => {
                if (this.gone) return;
                const active = list.some(e => e.partial);
                if (this.downloading && !active) this.hop();
                this.downloading = active;
                this.ring.visible = active;
                this.showFace(list.find(e => !e.partial) ?? list[0] ?? null);
            })
            .catch(() => { if (!this.gone) this.showFace(null); });
    }

    private showFace(e: FileEntry | null): void {
        this.faceBin.set_child(e ? fileIcon(e, Math.round(this.size * 0.8))
            : new St.Icon({ icon_name: 'folder-download-symbolic', icon_size: Math.round(this.size * 0.6) }));
    }

    /** The signature "hop": one small bounce when a download finishes. */
    private hop(): void {
        const a = this.actor as unknown as { ease(p: object): void };
        a.ease({
            translation_y: -this.size * 0.25, duration: 150, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            onComplete: () => a.ease({ translation_y: 0, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_BOUNCE }),
        });
    }

    private openCard(name: string): void {
        this.card.open(this.actor, name, host => new FolderCard(this.core, this.id, this.path, () => this.card.close(), host));
    }

    destroy(): void {
        this.gone = true;
        if (this.refreshId) GLib.source_remove(this.refreshId);
        if (this.monitor) {
            this.monitor.disconnect(this.monitorId);
            this.monitor.cancel();
        }
        this.actor.destroy();
    }
}

/** Files by day with search and Open folder; the island's Downloads tab shows it without search. */
export class FolderCard implements CardContent {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-folder-card' });
    private readonly search = new St.Entry({ hint_text: 'Search…', style_class: 'dp-dock-search', can_focus: true });
    private readonly list = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-file-list' });
    private gone = false;

    constructor(private readonly core: CoreClient, private readonly id: string, private readonly path: string, private readonly done: () => void,
        host: { takeKeyboard(a: Clutter.Actor): void }, withSearch = true) {
        const scroll = new St.ScrollView({ style_class: 'dp-dock-file-scroll', hscrollbar_policy: St.PolicyType.NEVER, child: this.list });
        const open = new St.Button({ label: 'Open folder', style_class: 'dp-dock-chip', can_focus: false });
        open.connect('clicked', () => this.launch(this.path));
        const top = new St.BoxLayout({ style_class: 'dp-dock-card-row' });
        this.search.x_expand = true;
        top.add_child(this.search);
        top.add_child(open);
        this.actor.add_child(top);
        this.actor.add_child(scroll);
        this.search.clutter_text.connect('text-changed', () => this.load());
        this.search.visible = withSearch;
        if (withSearch) host.takeKeyboard(this.search.clutter_text);
        else top.insert_child_at_index(new St.Widget({ x_expand: true }), 0);
        this.load();
    }

    private load(): void {
        this.core.api.folderRecent({ path: this.id, query: this.search.text, limit: CARD_LIMIT })
            .then(l => { if (!this.gone) this.draw(l); })
            .catch(e => { if (!this.gone) this.draw([], String(e)); });
    }

    private draw(list: FileEntry[], error = ''): void {
        this.list.destroy_all_children();
        let day = '';
        for (const e of list) {
            const d = dayOf(e.modified_ms);
            if (d !== day) this.list.add_child(new St.Label({ text: (day = d), style_class: 'dp-dock-day' }));
            const row = new St.BoxLayout({ style_class: 'dp-dock-file-row' });
            row.add_child(fileIcon(e, 28));
            const name = new St.Label({ text: e.name, style_class: 'dp-dock-file-name', x_expand: true, y_align: Clutter.ActorAlign.CENTER });
            name.clutter_text.ellipsize = 2; // middle
            row.add_child(name);
            const when = GLib.DateTime.new_from_unix_local(Math.floor(e.modified_ms / 1000)).format('%H:%M') ?? '';
            const meta = e.partial ? 'downloading…' : `${e.kind === 'folder' ? '' : bytes(e.bytes) + ' · '}${when}`;
            row.add_child(new St.Label({ text: meta, style_class: 'dp-dock-file-meta', y_align: Clutter.ActorAlign.CENTER }));
            const b = new St.Button({ child: row, style_class: 'dp-dock-file', accessible_name: e.name, can_focus: false, x_expand: true });
            b.connect('clicked', () => this.launch(e.path));
            this.list.add_child(b);
        }
        if (!list.length) this.list.add_child(new St.Label({ text: error || 'Nothing here', style_class: 'dp-dock-day' }));
    }

    private launch(path: string): void {
        Gio.AppInfo.launch_default_for_uri_async(Gio.File.new_for_path(path).get_uri(), null, null, null);
        this.done();
    }

    destroy(): void {
        this.gone = true;
        this.actor.destroy();
    }
}
