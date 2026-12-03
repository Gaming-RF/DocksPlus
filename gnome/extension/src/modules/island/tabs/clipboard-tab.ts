// Island Clipboard tab: searchable history with pins (the search field takes the keyboard only when clicked); click copies.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { ClipItem } from '../../../gen/api.js';
import { ClipRow } from '../../clipboard/clip-rows.js';
import { setClipboard } from '../../clipboard/paste-back.js';
import { Subs, Tab, TabHost, label, logError, scrollList } from './tab.js';

const LIMIT = 30;
const SEARCH_DELAY_MS = 120;

export class ClipboardTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-clipboard', x_expand: true });
    private readonly entry = new St.Entry({ hint_text: 'Search clipboard…', style_class: 'dp-island-search', can_focus: true, x_expand: true });
    private readonly list: St.BoxLayout;
    private readonly subs = new Subs();
    private searchId = 0;
    private items: ClipItem[] = [];

    constructor(private readonly core: CoreClient, private readonly host: TabHost) {
        const { scroll, list } = scrollList();
        this.list = list;
        this.actor.add_child(this.entry);
        this.actor.add_child(scroll);
        // Keyboard only after a click in the field (catalog: clipboard has focus = true).
        this.entry.connect('button-press-event', () => { host.takeKeyboard(this.entry.clutter_text); return Clutter.EVENT_PROPAGATE; });
        this.entry.clutter_text.connect('text-changed', () => this.searchSoon());
        this.entry.clutter_text.connect('activate', () => this.copyFirst());
        for (const t of ['clipboard.added', 'clipboard.removed', 'clipboard.cleared', 'clipboard.changed'] as const)
            this.subs.add(core.on(t, () => this.searchSoon()));
        this.subs.add(() => { if (this.searchId) GLib.source_remove(this.searchId); });
        this.load();
    }

    private searchSoon(): void {
        if (this.searchId) GLib.source_remove(this.searchId);
        this.searchId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SEARCH_DELAY_MS, () => {
            this.searchId = 0;
            this.load();
            return GLib.SOURCE_REMOVE;
        });
    }

    private load(): void {
        this.core.api.clipboardList({ query: this.entry.text, filter: 'all', limit: LIMIT })
            .then(this.subs.guard(l => this.show(l)))
            .catch(e => { this.show([]); logError(e); });
    }

    private show(items: ClipItem[]): void {
        this.items = items;
        this.list.destroy_all_children();
        const now = Date.now();
        items.forEach(it => this.list.add_child(new ClipRow(it, null, now, () => this.copy(it)).actor));
        if (!items.length)
            this.list.add_child(label(this.entry.text ? 'No matches' : 'Nothing copied yet (or Clipboard is off in Settings)', 'dp-island-muted'));
    }

    private copyFirst(): void {
        if (this.items[0]) this.copy(this.items[0]);
    }

    private copy(it: ClipItem): void {
        this.core.api.clipboardUse({ id: it.id }).catch(logError);
        setClipboard(it);
        this.host.close();
    }

    destroy(): void {
        this.subs.clear();
        this.actor.destroy();
    }
}
