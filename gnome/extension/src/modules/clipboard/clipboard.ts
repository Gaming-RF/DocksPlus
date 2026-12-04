// Clipboard module: capture copies into the core, open the window on the shortcut (Ctrl+Super+V) or a double-tap of Super.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { Capture } from './capture.js';
import { ClipWindow } from './clip-window.js';
import { PasteBack } from './paste-back.js';

const SHORTCUT_KEY = 'clipboard-open';
const DOUBLE_TAP_KEY = 'clipboard-double-tap';
const DOUBLE_TAP_MS = 300;

export class ClipboardModule {
    private readonly capture: Capture;
    private readonly pasteBack: PasteBack;
    private readonly window: ClipWindow;
    private readonly overlayId: number;
    private readonly settingId: number;
    /** The shell's own Super handler, blocked while double-tap is on (so one tap never flashes the overview). */
    private shellOverlay = 0;
    private tapId = 0;
    private readonly selfTest: number[] = [];

    constructor(core: CoreClient, private readonly settings: Gio.Settings) {
        this.capture = new Capture(core);
        this.pasteBack = new PasteBack(this.capture);
        this.window = new ClipWindow(core, this.pasteBack);
        Main.wm.addKeybinding(SHORTCUT_KEY, settings, Meta.KeyBindingFlags.NONE,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW, () => this.window.toggle());
        // The shell connected its overlay-key handler first, so it is the first match. While double-tap is on we
        // block it: one tap waits DOUBLE_TAP_MS, then toggles the overview; a second tap opens the clipboard instead.
        this.shellOverlay = Number(GObject.signal_handler_find(global.display, { signalId: 'overlay-key' } as unknown as GObject.SignalMatch) ?? 0);
        this.overlayId = global.display.connect('overlay-key', () => this.onSuperTap());
        this.settingId = settings.connect(`changed::${DOUBLE_TAP_KEY}`, () => this.syncBlock());
        this.syncBlock();
        // e2e: open the window twice (each logs how long it took to show: first use, then warm) and close it.
        if (GLib.getenv('DOCKPLUS_E2E_TABS')) {
            const at = (ms: number, f: () => void) =>
                this.selfTest.push(GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => (f(), GLib.SOURCE_REMOVE)));
            for (const t of [1000, 6000, 11000]) {
                at(t, () => this.window.open());
                at(t + 4000, () => this.window.close());
            }
        }
    }

    private blocked = false;

    private syncBlock(): void {
        const want = this.settings.get_boolean(DOUBLE_TAP_KEY) && this.shellOverlay > 0;
        if (want === this.blocked) return;
        if (want) GObject.signal_handler_block(global.display, this.shellOverlay);
        else GObject.signal_handler_unblock(global.display, this.shellOverlay);
        this.blocked = want;
        if (GLib.getenv('DOCKPLUS_E2E_TABS')) console.log(`DockPlus clipboard: shell Super handler ${want ? 'held' : 'free'} (${this.shellOverlay})`);
    }

    private onSuperTap(): void {
        if (!this.blocked) return; // double-tap off (or the shell's handler not found): the shell does its thing
        if (this.tapId) {
            GLib.source_remove(this.tapId);
            this.tapId = 0;
            this.window.open();
            return;
        }
        this.tapId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, DOUBLE_TAP_MS, () => {
            this.tapId = 0;
            Main.overview.toggle();
            return GLib.SOURCE_REMOVE;
        });
    }

    destroy(): void {
        global.display.disconnect(this.overlayId);
        this.settings.disconnect(this.settingId);
        if (this.tapId) GLib.source_remove(this.tapId);
        this.selfTest.splice(0).forEach(id => GLib.source_remove(id));
        if (this.blocked) GObject.signal_handler_unblock(global.display, this.shellOverlay);
        this.blocked = false;
        Main.wm.removeKeybinding(SHORTCUT_KEY);
        this.window.close();
        this.pasteBack.destroy();
        this.capture.destroy();
    }
}
