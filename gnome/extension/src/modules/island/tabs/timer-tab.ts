// Island Timer tab: shared timers (same as the menu bar's) with pause / resume / cancel, and quick presets.

import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { Timer } from '../../../gen/api.js';
import { ICONS } from '../../../gen/catalog.js';
import { formatRemaining } from '../../../timer-format.js';
import { SURFACE } from '../island.js';
import { Subs, Tab, iconButton, label, logError } from './tab.js';

const PRESETS_MIN = [1, 5, 10, 25, 45];

export class TimerTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-timers', x_expand: true });
    private readonly list = new St.BoxLayout({ vertical: true, style_class: 'dp-island-list' });
    private readonly timers = new Map<string, Timer>();
    private readonly subs = new Subs();

    constructor(private readonly core: CoreClient) {
        const presets = new St.BoxLayout({ style_class: 'dp-island-presets' });
        for (const min of PRESETS_MIN) {
            const b = new St.Button({ label: `${min} min`, style_class: 'dp-island-chip', can_focus: false });
            b.connect('clicked', () =>
                core.api.timerStart({ label: `${min} min`, duration_ms: min * 60_000, surface: SURFACE }).catch(logError));
            presets.add_child(b);
        }
        this.actor.add_child(this.list);
        this.actor.add_child(presets);

        const put = (t: Timer) => { this.timers.set(t.id, t); this.draw(); };
        this.subs.add(core.on('timer.changed', put));
        this.subs.add(core.on('timer.finished', put));
        this.subs.add(core.on('timer.removed', ({ id }) => { this.timers.delete(id); this.draw(); }));
        core.api.timerList().then(this.subs.guard(l => { l.forEach(t => this.timers.set(t.id, t)); this.draw(); })).catch(logError);
        const id = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => { this.draw(); return GLib.SOURCE_CONTINUE; });
        this.subs.add(() => GLib.source_remove(id));
        this.draw();
    }

    private draw(): void {
        this.list.destroy_all_children();
        const now = Date.now();
        const sorted = [...this.timers.values()].sort((a, b) => (a.ends_at_ms ?? Infinity) - (b.ends_at_ms ?? Infinity));
        for (const t of sorted) {
            const row = new St.BoxLayout({ style_class: 'dp-island-row' });
            const name = label(t.label || 'Timer', 'dp-island-row-title');
            name.x_expand = true;
            row.add_child(name);
            row.add_child(label(t.state === 'finished' ? 'Done' : formatRemaining(t, now), 'dp-island-timer-left'));
            const api = this.core.api;
            if (t.state === 'running') row.add_child(iconButton(ICONS.pause, 'Pause', () => api.timerPause({ id: t.id }).catch(logError)));
            if (t.state === 'paused') row.add_child(iconButton(ICONS.play, 'Resume', () => api.timerResume({ id: t.id }).catch(logError)));
            const end = t.state === 'finished'
                ? () => api.timerDismiss({ id: t.id }).catch(logError)
                : () => api.timerCancel({ id: t.id }).catch(logError);
            row.add_child(iconButton('window-close-symbolic', t.state === 'finished' ? 'Dismiss' : 'Cancel', end));
            this.list.add_child(row);
        }
        if (!sorted.length) this.list.add_child(label('No timers. Start one:', 'dp-island-muted'));
    }

    destroy(): void {
        this.subs.clear();
        this.actor.destroy();
    }
}
