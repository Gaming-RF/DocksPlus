// MenuBar "timers" item: soonest countdown in the top bar (fixed width), timer list + presets in the menu.

import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { CoreClient } from '../../../core-client.js';
import { Timer } from '../../../gen/api.js';
import { formatRemaining, soonest } from '../../../timer-format.js';

const SURFACE = 'menubar';
const PRESETS_MIN = [1, 5, 25];

export class TimersItem {
    private readonly button: PanelMenu.Button;
    private readonly label: St.Label;
    private readonly timers = new Map<string, Timer>();
    private readonly offs: (() => void)[] = [];
    private tickId = 0;

    constructor(private readonly core: CoreClient, position = 0) {
        this.button = new PanelMenu.Button(0.0, 'DockPlus Timers', false);
        const box = new St.BoxLayout({ style_class: 'panel-status-menu-box' });
        box.add_child(new St.Icon({ icon_name: 'alarm-symbolic', style_class: 'system-status-icon' }));
        this.label = new St.Label({ style_class: 'dp-timers-label', y_align: 2 /* Clutter.ActorAlign.CENTER */ });
        box.add_child(this.label);
        this.button.add_child(box);
        Main.panel.addToStatusArea('dockplus-timers', this.button, position, 'right');

        const put = (t: Timer) => { this.timers.set(t.id, t); this.refresh(); };
        this.offs.push(
            core.on('timer.changed', put),
            core.on('timer.removed', ({ id }) => { this.timers.delete(id); this.refresh(); }),
            core.on('timer.finished', t => this.ring(t)),
            core.onPresence(up => this.onPresence(up)),
        );
        this.refresh();
    }

    destroy(): void {
        this.offs.forEach(off => off());
        this.stopTick();
        if (this.core.up) this.core.api.surfaceVisible({ surface: SURFACE, visible: false }).catch(() => {});
        this.button.destroy();
    }

    private onPresence(up: boolean): void {
        this.timers.clear();
        if (up) {
            this.core.api.surfaceVisible({ surface: SURFACE, visible: true }).catch(logError);
            this.core.api.timerList()
                .then(list => { list.forEach(t => this.timers.set(t.id, t)); this.refresh(); })
                .catch(logError);
        }
        this.refresh();
    }

    /** Only the ring owner makes a sound; everyone else just shows the finished state. */
    private ring(t: Timer): void {
        this.timers.set(t.id, t);
        this.refresh();
        if (t.ring_owner !== SURFACE) return;
        Main.notify('Timer finished', t.label);
        global.display.get_sound_player().play_from_theme('complete', 'Timer finished', null);
    }

    private refresh(): void {
        const list = [...this.timers.values()];
        const top = soonest(list);
        this.label.visible = !!top;
        this.label.text = top ? formatRemaining(top, Date.now()) : '';
        // Tick once a second only while something is counting.
        if (list.some(t => t.state === 'running')) this.startTick(); else this.stopTick();
        this.rebuildMenu(list);
    }

    private startTick(): void {
        if (this.tickId) return;
        this.tickId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => {
            const top = soonest([...this.timers.values()]);
            this.label.text = top ? formatRemaining(top, Date.now()) : '';
            this.updateMenuTimes();
            return GLib.SOURCE_CONTINUE;
        });
    }

    private stopTick(): void {
        if (this.tickId) GLib.source_remove(this.tickId);
        this.tickId = 0;
    }

    private readonly rows = new Map<string, PopupMenu.PopupMenuItem>();

    private rebuildMenu(list: Timer[]): void {
        const menu = this.button.menu as PopupMenu.PopupMenu;
        menu.removeAll();
        this.rows.clear();
        if (!this.core.up) {
            const item = new PopupMenu.PopupMenuItem('DockPlus core is not running', { reactive: false });
            menu.addMenuItem(item);
            return;
        }
        for (const t of list) {
            const row = new PopupMenu.PopupMenuItem(rowText(t));
            const act = actionFor(t);
            row.add_child(iconButton(act.icon, act.name, () => act.run(this.core, t)));
            if (t.state !== 'finished')
                row.add_child(iconButton('window-close-symbolic', 'Cancel timer', () => this.core.api.timerCancel({ id: t.id }).catch(logError)));
            row.connect('activate', () => act.run(this.core, t));
            menu.addMenuItem(row);
            this.rows.set(t.id, row);
        }
        if (list.length) menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        for (const min of PRESETS_MIN) {
            menu.addAction(`Start ${min} min`, () =>
                this.core.api.timerStart({ label: `${min} min`, duration_ms: min * 60_000, surface: SURFACE }).catch(logError));
        }
    }

    private updateMenuTimes(): void {
        for (const [id, row] of this.rows) {
            const t = this.timers.get(id);
            if (t) row.label.text = rowText(t);
        }
    }
}

function rowText(t: Timer): string {
    const left = t.state === 'finished' ? 'done' : formatRemaining(t, Date.now());
    return `${t.label}  ${left}${t.state === 'paused' ? ' (paused)' : ''}`;
}

function actionFor(t: Timer): { icon: string; name: string; run: (c: CoreClient, t: Timer) => void } {
    switch (t.state) {
    case 'running': return { icon: 'media-playback-pause-symbolic', name: 'Pause', run: (c, x) => void c.api.timerPause({ id: x.id }).catch(logError) };
    case 'paused': return { icon: 'media-playback-start-symbolic', name: 'Resume', run: (c, x) => void c.api.timerResume({ id: x.id }).catch(logError) };
    default: return { icon: 'object-select-symbolic', name: 'Dismiss', run: (c, x) => void c.api.timerDismiss({ id: x.id }).catch(logError) };
    }
}

/** Icon-only button; `name` is what screen readers say. */
function iconButton(icon: string, name: string, onClick: () => void): St.Button {
    const b = new St.Button({ style_class: 'dp-icon-button', accessible_name: name, child: new St.Icon({ icon_name: icon, icon_size: 14 }) });
    b.connect('clicked', () => { onClick(); return false; });
    return b;
}

function logError(e: unknown): void {
    console.error(`DockPlus timers: ${e}`);
}
