// Island little signs: volume / brightness (replaces the GNOME OSD while on) and Caps Lock, shown briefly in the pill.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { Compact } from './compact.js';

type OsdShow = (...args: unknown[]) => void;
interface OsdManager {
    show: OsdShow;
    showAll?: OsdShow;
}

/** icon may be a GIcon or a name; returns the name to show. */
function iconName(icon: unknown): string {
    if (icon instanceof Gio.ThemedIcon) return icon.get_names()[0] ?? 'audio-volume-high-symbolic';
    return typeof icon === 'string' ? icon : 'audio-volume-high-symbolic';
}

export class Signs {
    private on = new Set<string>();
    private readonly osd = Main.osdWindowManager as unknown as OsdManager;
    private readonly origShow: OsdShow;
    private readonly origShowAll: OsdShow | undefined;
    private readonly keymap: Clutter.Keymap;
    private readonly keymapId: number;
    private caps: boolean;

    constructor(private readonly compact: Compact) {
        this.origShow = this.osd.show;
        this.origShowAll = this.osd.showAll;
        // GNOME 46: show(monitor, icon, label, level, max); 47+: also showAll(icon, label, level, max).
        const self = this;
        this.osd.show = function (this: unknown, ...args: unknown[]) {
            if (!self.osdSign(args.slice(1))) self.origShow.apply(this, args);
        };
        if (this.origShowAll) {
            this.osd.showAll = function (this: unknown, ...args: unknown[]) {
                if (!self.osdSign(args)) self.origShowAll!.apply(this, args);
            };
        }
        const seat = Clutter.get_default_backend().get_default_seat();
        this.keymap = seat.get_keymap();
        this.caps = this.keymap.get_caps_lock_state();
        this.keymapId = this.keymap.connect('state-changed', () => this.onKeymap());
    }

    setOn(signs: string[]): void {
        this.on = new Set(signs);
    }

    /** [icon, label, level, maxLevel] from the OSD; true when the island showed it instead. */
    private osdSign([icon, label, level, max]: unknown[]): boolean {
        if (!this.on.has('volume')) return false;
        const lvl = typeof level === 'number' ? level / (typeof max === 'number' && max > 0 ? max : 1) : null;
        this.compact.showSign(iconName(icon), typeof label === 'string' ? label : '', lvl);
        return true;
    }

    private onKeymap(): void {
        const caps = this.keymap.get_caps_lock_state();
        if (caps === this.caps) return;
        this.caps = caps;
        if (this.on.has('caps_lock')) this.compact.showSign('caps_lock', caps ? 'Caps Lock on' : 'Caps Lock off', null);
    }

    destroy(): void {
        this.osd.show = this.origShow;
        if (this.origShowAll) this.osd.showAll = this.origShowAll;
        this.keymap.disconnect(this.keymapId);
    }
}
