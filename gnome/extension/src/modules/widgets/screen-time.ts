// Screen time feed: tells the core which app has focus; none while idle (5 min), locked or nothing is focused.

import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { logError } from './widgets-menu.js';

const IDLE_MS = 5 * 60_000;

interface IdleMonitor {
    add_idle_watch(ms: number, cb: () => void): number;
    add_user_active_watch(cb: () => void): number;
    remove_watch(id: number): void;
}

export class ScreenTime {
    private readonly tracker = Shell.WindowTracker.get_default();
    private readonly idle: IdleMonitor = (global as any).backend.get_core_idle_monitor();
    private readonly focusId: number;
    private readonly modeId: number;
    private idleWatch = 0;
    private activeWatch = 0;
    private away = false;
    private last = '\u0000';

    constructor(private readonly core: CoreClient) {
        this.focusId = this.tracker.connect('notify::focus-app', () => this.send());
        this.modeId = Main.sessionMode.connect('updated', () => this.send());
        this.idleWatch = this.idle.add_idle_watch(IDLE_MS, () => {
            this.away = true;
            this.send();
            // A user-active watch fires once: re-armed every time we go idle.
            this.activeWatch = this.idle.add_user_active_watch(() => {
                this.activeWatch = 0;
                this.away = false;
                this.send();
            });
        });
        this.send();
    }

    /** Re-sends after the core restarts (it forgets the open stretch). */
    resend(): void {
        this.last = '\u0000';
        this.send();
    }

    private send(): void {
        const app = this.away || Main.sessionMode.isLocked ? null : this.tracker.focus_app;
        const id = app?.get_id() ?? '';
        if (id === this.last) return;
        this.last = id;
        const info = app?.get_app_info() as unknown as { get_categories?(): string | null } | null;
        this.core.api.screentimeFocus({
            app_id: id,
            name: app?.get_name() ?? '',
            categories: info?.get_categories?.() ?? '',
        }).catch(logError);
    }

    destroy(): void {
        this.tracker.disconnect(this.focusId);
        Main.sessionMode.disconnect(this.modeId);
        if (this.idleWatch) this.idle.remove_watch(this.idleWatch);
        if (this.activeWatch) this.idle.remove_watch(this.activeWatch);
        this.core.api.screentimeFocus({ app_id: '', name: '', categories: '' }).catch(logError);
    }
}
