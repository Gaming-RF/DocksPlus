// Unlock module: on the lock screen, a small pill says whether face unlock (Howdy via PAM) will look, or why not. Never touches the password.

import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { UnlockState } from '../../gen/api.js';

export class UnlockModule {
    private pill: St.BoxLayout | null = null;
    private label: St.Label | null = null;
    private readonly offs: (() => void)[] = [];
    private modeId = 0;

    constructor(private readonly core: CoreClient) {
        this.offs.push(
            core.on('unlock.state', s => this.show(s)),
            core.onPresence(up => { if (up) this.refresh(); }),
        );
        this.modeId = Main.sessionMode.connect('updated', () => this.refresh());
        this.refresh();
    }

    private refresh(): void {
        if (!Main.sessionMode.isLocked) {
            this.hide();
            return;
        }
        this.core.api.unlockState()
            .then(s => this.show(s))
            .catch(e => console.error(`DockPlus unlock: ${e}`));
    }

    private show(s: UnlockState): void {
        if (!Main.sessionMode.isLocked || !s.on) {
            this.hide();
            return;
        }
        if (!this.pill) {
            this.pill = new St.BoxLayout({ style_class: 'dp-unlock-pill', reactive: false });
            this.pill.add_child(new St.Icon({ icon_name: 'camera-web-symbolic', style_class: 'dp-unlock-icon' }));
            this.label = new St.Label({ y_align: 2 /* Clutter.ActorAlign.CENTER */ });
            this.pill.add_child(this.label);
            Main.layoutManager.screenShieldGroup.add_child(this.pill);
        }
        this.label!.text = s.ready ? 'Look at the camera to unlock' : s.blocked_text;
        this.pill.opacity = s.ready ? 255 : 170;
        const m = Main.layoutManager.primaryMonitor;
        if (m) {
            const [, w] = this.pill.get_preferred_width(-1);
            this.pill.set_position(m.x + Math.round((m.width - w) / 2), m.y + 16);
        }
    }

    private hide(): void {
        this.pill?.destroy();
        this.pill = null;
        this.label = null;
    }

    destroy(): void {
        this.offs.splice(0).forEach(off => off());
        if (this.modeId) Main.sessionMode.disconnect(this.modeId);
        this.modeId = 0;
        this.hide();
    }
}
