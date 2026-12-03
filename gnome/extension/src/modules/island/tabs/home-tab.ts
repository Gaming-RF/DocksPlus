// Island Home tab: time, week strip, battery and what is live right now.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { Activity, BatterySample } from '../../../gen/api.js';
import { ICONS } from '../../../gen/catalog.js';
import { clock } from '../island-format.js';
import { Subs, Tab, label, logError } from './tab.js';

const SURFACE = 'island.home';

export class HomeTab implements Tab {
    readonly actor = new St.BoxLayout({ style_class: 'dp-island-home', x_expand: true });
    private readonly time = label('', 'dp-island-time');
    private readonly date = label('', 'dp-island-date');
    private readonly week = new St.BoxLayout({ style_class: 'dp-island-week' });
    private readonly side = new St.BoxLayout({ vertical: true, style_class: 'dp-island-home-side', x_expand: true });
    private readonly subs = new Subs();
    private battery: BatterySample | null = null;
    private live: Activity[] = [];
    private minute = -1;

    constructor(private readonly core: CoreClient) {
        const left = new St.BoxLayout({ vertical: true, style_class: 'dp-island-home-clock' });
        left.add_child(this.time);
        left.add_child(this.date);
        left.add_child(this.week);
        this.actor.add_child(left);
        this.actor.add_child(this.side);

        this.subs.add(core.on('provider.battery', b => { this.battery = b; this.drawSide(); }));
        this.subs.add(core.on('island.activities', ({ activities }) => { this.live = activities; this.drawSide(); }));
        core.api.providerWatch({ provider: 'battery', surface: SURFACE, on: true }).catch(logError);
        core.api.islandActivities().then(this.subs.guard(a => { this.live = a; this.drawSide(); })).catch(logError);
        const id = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => { this.tick(); return GLib.SOURCE_CONTINUE; });
        this.subs.add(() => GLib.source_remove(id));
        this.tick();
        this.drawSide();
    }

    private tick(): void {
        const now = GLib.DateTime.new_now_local();
        if (now.get_minute() !== this.minute) {
            this.minute = now.get_minute();
            this.time.text = now.format('%H:%M') ?? '';
            this.date.text = now.format('%A %-d %B') ?? '';
            this.drawWeek(now);
        }
        if (this.live.some(a => a.ends_at_ms !== null)) this.drawSide();
    }

    private drawWeek(now: GLib.DateTime): void {
        this.week.destroy_all_children();
        const monday = now.add_days(1 - now.get_day_of_week());
        for (let i = 0; i < 7; i++) {
            const d = monday!.add_days(i)!;
            const today = d.get_day_of_year() === now.get_day_of_year();
            const cell = new St.BoxLayout({ vertical: true, style_class: today ? 'dp-island-day dp-island-today' : 'dp-island-day' });
            cell.add_child(label((d.format('%a') ?? '').slice(0, 2), 'dp-island-day-name'));
            cell.add_child(label(String(d.get_day_of_month()), 'dp-island-day-num'));
            this.week.add_child(cell);
        }
    }

    private drawSide(): void {
        this.side.destroy_all_children();
        const now = Date.now();
        const b = this.battery;
        if (b?.present) {
            const icon = b.state === 'charging' ? 'charging' : 'battery';
            this.side.add_child(row(icon, `${Math.round(b.percent)}%`, b.state === 'charging' ? 'Charging' : ''));
        }
        for (const a of this.live.slice(0, 3)) {
            const right = a.ends_at_ms !== null ? clock(Math.max(0, a.ends_at_ms - now)) : a.detail;
            this.side.add_child(row(a.icon, a.title, right));
        }
        if (!this.side.get_n_children())
            this.side.add_child(label('Nothing live right now', 'dp-island-muted'));
    }

    destroy(): void {
        this.subs.clear();
        if (this.core.up) this.core.api.providerWatch({ provider: 'battery', surface: SURFACE, on: false }).catch(() => {});
        this.actor.destroy();
    }
}

function row(icon: string, title: string, detail: string): St.BoxLayout {
    const r = new St.BoxLayout({ style_class: 'dp-island-row' });
    r.add_child(new St.Icon({ icon_name: ICONS[icon] ?? icon, style_class: 'dp-island-row-icon' }));
    const t = label(title, 'dp-island-row-title');
    t.x_expand = true;
    t.clutter_text.ellipsize = 3; // Pango.EllipsizeMode.END
    r.add_child(t);
    if (detail) r.add_child(label(detail, 'dp-island-row-detail'));
    r.y_align = Clutter.ActorAlign.START;
    return r;
}
