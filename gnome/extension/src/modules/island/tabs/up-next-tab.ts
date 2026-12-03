// Island Up Next tab: the next event with a countdown and Join, then the rest of today and tomorrow (from GNOME's calendar).

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { CalEvent } from '../../../gen/api.js';
import { Subs, Tab, TabHost, chip, label, logError, scrollList } from './tab.js';

function when(e: CalEvent): string {
    if (e.all_day) return 'All day';
    const t = (ms: number) => GLib.DateTime.new_from_unix_local(Math.floor(ms / 1000)).format('%H:%M') ?? '';
    const day = GLib.DateTime.new_from_unix_local(Math.floor(e.start_ms / 1000));
    const today = GLib.DateTime.new_now_local();
    const prefix = day.get_day_of_year() === today.get_day_of_year() ? '' : `${day.format('%a')} `;
    return `${prefix}${t(e.start_ms)}–${t(e.end_ms)}`;
}

/** "in 12 min", "in 2 h 5 min", "now". */
export function countdown(startMs: number, now: number): string {
    const m = Math.ceil((startMs - now) / 60_000);
    if (m <= 0) return 'now';
    if (m < 60) return `in ${m} min`;
    return `in ${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ''}`;
}

export class UpNextTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-upnext', x_expand: true });
    private readonly head = new St.BoxLayout({ style_class: 'dp-island-row' });
    private readonly rest: St.BoxLayout;
    private readonly subs = new Subs();
    private events: CalEvent[] = [];

    constructor(private readonly core: CoreClient, private readonly host: TabHost) {
        const { scroll, list } = scrollList();
        this.rest = list;
        this.actor.add_child(this.head);
        this.actor.add_child(scroll);
        this.subs.add(core.on('calendar.changed', () => this.load()));
        // The countdown moves by minutes: redraw twice a minute while the tab is open.
        const id = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 30, () => { this.draw(); return GLib.SOURCE_CONTINUE; });
        this.subs.add(() => GLib.source_remove(id));
        this.load();
    }

    private load(): void {
        this.core.api.calendarUpcoming({ limit: 12 }).then(this.subs.guard(l => { this.events = l; this.draw(); })).catch(logError);
    }

    private draw(): void {
        this.head.destroy_all_children();
        this.rest.destroy_all_children();
        const now = Date.now();
        const timed = this.events.filter(e => !e.all_day);
        const next = timed[0];
        if (!next) {
            this.head.add_child(label('Nothing coming up', 'dp-island-media-title'));
            this.rest.add_child(label('Events from GNOME Calendar (and the accounts in Online Accounts) show here.', 'dp-island-muted'));
        } else {
            const info = new St.BoxLayout({ vertical: true, x_expand: true });
            const title = label(next.title || 'Untitled event', 'dp-island-media-title');
            title.clutter_text.ellipsize = 3;
            info.add_child(title);
            info.add_child(label(`${when(next)} · ${countdown(next.start_ms, now)}`, 'dp-island-date'));
            this.head.add_child(info);
            if (next.url) this.head.add_child(chip('Join', () => this.open(next.url!)));
        }
        for (const e of this.events.filter(e => e !== next)) {
            const row = new St.BoxLayout({ style_class: 'dp-island-row' });
            const t = label(e.title || 'Untitled event', 'dp-island-row-title');
            t.x_expand = true;
            t.clutter_text.ellipsize = 3;
            row.add_child(t);
            row.add_child(label(when(e), 'dp-island-row-detail'));
            if (e.url) row.add_child(chip('Join', () => this.open(e.url!)));
            row.y_align = Clutter.ActorAlign.START;
            this.rest.add_child(row);
        }
    }

    private open(url: string): void {
        Gio.AppInfo.launch_default_for_uri_async(url, null, null, null);
        this.host.close();
    }

    destroy(): void {
        this.subs.clear();
        this.actor.destroy();
    }
}
