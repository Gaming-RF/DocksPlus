// Clipboard window: floating glass search panel (search, filter pills, list, preview) with keyboard paste-back.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import { ensureActorVisibleInScrollView } from 'resource:///org/gnome/shell/misc/animationUtils.js';

import { CoreClient } from '../../core-client.js';
import { ClipItem, Transform } from '../../gen/api.js';
import { ClipRow, dayGroup, header, todayStart } from './clip-rows.js';
import { Preview } from './clip-preview.js';
import { PasteBack } from './paste-back.js';

const PILLS: [string, string][] = [
    ['all', 'All'], ['pinned', 'Pinned'], ['text', 'Text'], ['link', 'Links'],
    ['image', 'Images'], ['file', 'Files'], ['colour', 'Colours'], ['code', 'Code'],
];
const PAGE = 60;
const WIDTH = 760;
const SEARCH_DELAY_MS = 60;
/** e2e: log how long open() takes to the first frame with the list drawn. */
const TRACE = GLib.getenv('DOCKPLUS_E2E_TABS') !== null;
const HINTS = 'Return paste · Ctrl+1–9 · Ctrl+K transform · Ctrl+P pin · Ctrl+C copy · Ctrl+Del forget · Tab filter';

export class ClipWindow {
    private backdrop: St.Widget | null = null;
    private grab: unknown = null;
    private entry!: St.Entry;
    private list!: St.BoxLayout;
    private scroll!: St.ScrollView;
    private count!: St.Label;
    private readonly pills = new Map<string, St.Button>();
    private readonly preview: Preview;
    private items: ClipItem[] = [];
    private rows: ClipRow[] = [];
    private openedAt = 0;
    private sel = 0;
    private filter = 'all';
    private searchId = 0;
    private transforms: Transform[] | null = null;
    private tSel = 0;
    private offs: (() => void)[] = [];

    constructor(private readonly core: CoreClient, private readonly paste: PasteBack) {
        this.preview = new Preview(core);
    }

    get isOpen(): boolean {
        return this.backdrop !== null;
    }

    toggle(): void {
        if (this.isOpen) this.close();
        else this.open();
    }

    open(): void {
        if (this.isOpen || !this.core.up) return;
        if (TRACE) this.openedAt = GLib.get_monotonic_time();
        const mon = Main.layoutManager.primaryMonitor!;
        const backdrop = new St.Widget({ reactive: true, x: 0, y: 0, width: global.stage.width, height: global.stage.height });
        backdrop.connect('button-press-event', (_a: unknown, ev: Clutter.Event) => {
            if ((global.stage as Clutter.Stage).get_event_actor(ev) === backdrop) this.close();
            return Clutter.EVENT_STOP;
        });
        const panel = new St.BoxLayout({ vertical: true, style_class: 'dp-clip', width: WIDTH });
        panel.set_position(Math.round(mon.x + (mon.width - WIDTH) / 2), Math.round(mon.y + mon.height * 0.16));
        backdrop.add_child(panel);

        this.entry = new St.Entry({ hint_text: 'Search everything you copied…', style_class: 'dp-clip-search', can_focus: true, x_expand: true });
        panel.add_child(this.entry);
        panel.add_child(this.buildPills());
        const body = new St.BoxLayout({ style_class: 'dp-clip-body', y_expand: true });
        this.list = new St.BoxLayout({ vertical: true, style_class: 'dp-clip-list' });
        this.scroll = new St.ScrollView({ style_class: 'dp-clip-scroll', hscrollbar_policy: St.PolicyType.NEVER, child: this.list });
        body.add_child(this.scroll);
        body.add_child(this.preview.actor);
        panel.add_child(body);
        panel.add_child(new St.Label({ text: HINTS, style_class: 'dp-clip-hints' }));

        Main.uiGroup.add_child(backdrop);
        this.backdrop = backdrop;
        this.grab = Main.pushModal(backdrop, { actionMode: Shell.ActionMode.POPUP });
        this.entry.grab_key_focus();
        this.entry.clutter_text.connect('key-press-event', (_a: unknown, ev: Clutter.Event) => this.onKey(ev));
        this.entry.clutter_text.connect('text-changed', () => this.searchSoon());
        // Batched: a burst of events (many copies, a clean-up) must not rebuild the list once per item.
        const soon = () => { if (!this.searchId) this.searchSoon(); };
        this.offs = ['clipboard.added', 'clipboard.changed', 'clipboard.removed', 'clipboard.cleared']
            .map(t => this.core.on(t as 'clipboard.added', soon));
        this.reload();
    }

    close(): void {
        if (!this.backdrop) return;
        this.offs.splice(0).forEach(off => off());
        if (this.searchId) GLib.source_remove(this.searchId);
        this.searchId = 0;
        if (this.grab) Main.popModal(this.grab);
        this.grab = null;
        // The preview lives as long as the window object: keep it out of the destroy, or the next open adds a dead actor.
        this.preview.actor.get_parent()?.remove_child(this.preview.actor);
        this.backdrop.destroy();
        this.backdrop = null;
        this.transforms = null;
        this.pills.clear();
        this.rows = [];
    }

    private buildPills(): St.BoxLayout {
        const row = new St.BoxLayout({ style_class: 'dp-clip-pills' });
        for (const [id, name] of PILLS) {
            const b = new St.Button({ label: name, style_class: 'dp-clip-pill', can_focus: false });
            b.connect('clicked', () => {
                this.setFilter(id);
                return false;
            });
            row.add_child(b);
            this.pills.set(id, b);
        }
        this.count = new St.Label({ style_class: 'dp-clip-count', x_expand: true, x_align: Clutter.ActorAlign.END, y_align: Clutter.ActorAlign.CENTER });
        row.add_child(this.count);
        this.setFilter(this.filter, false);
        return row;
    }

    private setFilter(id: string, reload = true): void {
        this.filter = id;
        for (const [k, b] of this.pills) {
            if (k === id) b.add_style_pseudo_class('checked');
            else b.remove_style_pseudo_class('checked');
        }
        if (reload) this.reload();
    }

    private searchSoon(): void {
        if (this.searchId) GLib.source_remove(this.searchId);
        this.searchId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SEARCH_DELAY_MS, () => {
            this.searchId = 0;
            this.reload();
            return GLib.SOURCE_REMOVE;
        });
    }

    private reload(): void {
        const query = this.entry.text;
        this.core.api.clipboardList({ query, filter: this.filter, limit: PAGE })
            .then(list => {
                if (!this.isOpen) return;
                const got = GLib.get_monotonic_time();
                const keep = this.items[this.sel]?.id;
                this.items = list;
                this.render(query !== '');
                this.select(Math.max(0, list.findIndex(i => i.id === keep)));
                if (this.openedAt) this.traceShown(list.length, got, GLib.get_monotonic_time());
            })
            .catch(logError);
        this.core.api.clipboardState()
            .then(s => {
                if (!this.isOpen) return;
                const paused = s.paused_until_ms ? ' · paused' : '';
                this.count.text = `${s.count} item${s.count === 1 ? '' : 's'}${paused}`;
            })
            .catch(logError);
    }

    private traceShown(rows: number, got: number, drawn: number): void {
        const t0 = this.openedAt;
        this.openedAt = 0;
        const stage = global.stage as Clutter.Stage;
        const id = stage.connect('after-paint', () => {
            stage.disconnect(id);
            const ms = (t: number) => ((t - t0) / 1000).toFixed(1);
            console.log(`DockPlus clipboard: window shown with ${rows} rows in ${ms(GLib.get_monotonic_time())} ms (list ${ms(got)}, rows built ${ms(drawn)})`);
        });
        stage.queue_redraw();
    }

    private render(searching: boolean): void {
        this.list.destroy_all_children();
        const now = Date.now();
        const today = todayStart(now);
        let group = '';
        this.rows = this.items.map((item, i) => {
            const g = dayGroup(item.copied_at_ms, today);
            if (!searching && g !== group) this.list.add_child(header((group = g)));
            const row = new ClipRow(item, i < 9 ? i + 1 : null, now, () => this.activate(i));
            this.list.add_child(row.actor);
            return row;
        });
        if (!this.items.length)
            this.list.add_child(header(searching ? 'No matches' : 'Copy something and it shows up here'));
    }

    private select(i: number): void {
        this.rows[this.sel]?.setSelected(false);
        this.sel = Math.min(Math.max(0, i), Math.max(0, this.items.length - 1));
        const row = this.rows[this.sel];
        row?.setSelected(true);
        if (row) ensureActorVisibleInScrollView(this.scroll, row.actor);
        this.preview.show(this.items[this.sel] ?? null, Date.now());
    }

    /** Paste the item (or transformed text) into the app that had focus. */
    private activate(i: number, text?: string): void {
        const item = this.items[i];
        if (!item) return;
        this.close();
        this.core.api.clipboardUse({ id: item.id }).catch(logError);
        this.paste.paste(item, text);
    }

    private current(): ClipItem | undefined {
        return this.items[this.sel];
    }

    private onKey(ev: Clutter.Event): boolean {
        const sym = ev.get_key_symbol();
        const ctrl = (ev.get_state() & Clutter.ModifierType.CONTROL_MASK) !== 0;
        if (this.transforms) return this.onTransformKey(sym);
        const item = this.current();
        if (sym === Clutter.KEY_Escape) this.close();
        else if (sym === Clutter.KEY_Down) this.select(this.sel + 1);
        else if (sym === Clutter.KEY_Up) this.select(this.sel - 1);
        else if (sym === Clutter.KEY_Return || sym === Clutter.KEY_KP_Enter) this.activate(this.sel);
        else if (sym === Clutter.KEY_Tab || sym === Clutter.KEY_ISO_Left_Tab) this.cycleFilter(sym === Clutter.KEY_Tab ? 1 : -1);
        else if (ctrl && sym >= Clutter.KEY_1 && sym <= Clutter.KEY_9) this.activate(sym - Clutter.KEY_1);
        else if (ctrl && sym === Clutter.KEY_k && item) this.openTransforms(item);
        else if (ctrl && sym === Clutter.KEY_p && item)
            this.core.api.clipboardPin({ id: item.id, pinboard: item.pinboard ? null : 'pinned' }).catch(logError);
        else if (ctrl && sym === Clutter.KEY_Delete && item)
            this.core.api.clipboardForget({ id: item.id }).catch(logError);
        else if (ctrl && sym === Clutter.KEY_c && item && !this.entry.clutter_text.get_selection()) {
            this.close();
            this.core.api.clipboardUse({ id: item.id }).catch(logError);
            this.paste.copy(item);
        } else return Clutter.EVENT_PROPAGATE;
        return Clutter.EVENT_STOP;
    }

    private cycleFilter(step: number): void {
        const i = PILLS.findIndex(([id]) => id === this.filter);
        this.setFilter(PILLS[(i + step + PILLS.length) % PILLS.length][0]);
    }

    private openTransforms(item: ClipItem): void {
        this.core.api.clipboardTransforms({ id: item.id })
            .then(list => {
                if (!this.isOpen) return;
                this.transforms = list;
                this.tSel = 0;
                this.preview.showTransforms(list, 0);
            })
            .catch(logError);
    }

    private onTransformKey(sym: number): boolean {
        const list = this.transforms!;
        const item = this.current();
        if (sym === Clutter.KEY_Escape) {
            this.transforms = null;
            this.preview.show(item ?? null, Date.now());
        } else if (sym === Clutter.KEY_Down || sym === Clutter.KEY_Up) {
            this.tSel = (this.tSel + (sym === Clutter.KEY_Down ? 1 : -1) + list.length) % Math.max(1, list.length);
            this.preview.showTransforms(list, this.tSel);
        } else if ((sym === Clutter.KEY_Return || sym === Clutter.KEY_KP_Enter) && item && list[this.tSel]) {
            const i = this.sel;
            this.core.api.clipboardTransform({ id: item.id, transform: list[this.tSel].id })
                .then(text => this.activate(i, text))
                .catch(e => {
                    logError(e);
                    this.preview.showTransforms(list, this.tSel);
                });
        }
        return Clutter.EVENT_STOP;
    }
}

function logError(e: unknown): void {
    console.error(`DockPlus clipboard: ${e}`);
}
