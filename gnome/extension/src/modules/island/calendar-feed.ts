// Calendar feed: reads the next two weeks of events from GNOME's date menu event source and reports them to the core.
// Uses the range the date menu already loads (the shown month), so it never changes what the calendar asks for.

import GLib from 'gi://GLib';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { CalEvent } from '../../gen/api.js';

const AHEAD_MS = 14 * 86_400_000; // Up Next needs hours, Birthdays a fortnight
const REFRESH_S = 15 * 60; // the window rolls forward even when nothing changes

interface ShellEvent {
    id: string;
    date: Date;
    end: Date;
    summary: string;
}

/** GNOME's events carry no all-day flag: midnight to midnight, whole days long, is one. */
export function isAllDay(start: Date, end: Date): boolean {
    const midnight = (d: Date) => d.getHours() === 0 && d.getMinutes() === 0 && d.getSeconds() === 0;
    return midnight(start) && midnight(end) && end.getTime() - start.getTime() >= 23 * 3600_000;
}
interface EventSource {
    getEvents(begin: Date, end: Date): ShellEvent[];
    connect(signal: string, cb: () => void): number;
    disconnect(id: number): void;
}

function source(): EventSource | null {
    const menu = (Main.panel.statusArea as unknown as Record<string, { _eventSource?: EventSource }>).dateMenu;
    return menu?._eventSource ?? null;
}

export class CalendarFeed {
    private src: EventSource | null = source();
    private changedId = 0;
    private refreshId = 0;
    private last = '';

    constructor(private readonly core: CoreClient) {
        if (!this.src) return; // no date menu (or a future shell renamed it): Up Next just stays empty
        this.changedId = this.src.connect('changed', () => this.send());
        this.refreshId = GLib.timeout_add_seconds(GLib.PRIORITY_LOW, REFRESH_S, () => { this.send(); return GLib.SOURCE_CONTINUE; });
    }

    /** Core (re)appeared: it forgot the events, send them again. */
    resend(): void {
        this.last = '';
        this.send();
    }

    private send(): void {
        if (!this.src || !this.core.up) return;
        const now = Date.now();
        let events: CalEvent[];
        try {
            events = this.src.getEvents(new Date(now), new Date(now + AHEAD_MS)).map(e => ({
                id: String(e.id), title: e.summary ?? '', start_ms: e.date.getTime(), end_ms: e.end.getTime(),
                all_day: isAllDay(e.date, e.end), url: null,
            }));
        } catch (e) {
            console.error(`DockPlus calendar: ${e}`);
            return;
        }
        const key = JSON.stringify(events);
        if (key === this.last) return;
        this.last = key;
        this.core.api.calendarSetEvents({ events }).catch(e => console.error(`DockPlus calendar: ${e}`));
    }

    destroy(): void {
        if (this.changedId && this.src) this.src.disconnect(this.changedId);
        if (this.refreshId) GLib.source_remove(this.refreshId);
        this.changedId = this.refreshId = 0;
        this.src = null;
    }
}
