// Clipboard module: capture copies into the core, open the window on the shortcut (Ctrl+Super+V) or a double-tap of Super.

import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { Capture } from './capture.js';
import { ClipWindow } from './clip-window.js';
import { PasteBack } from './paste-back.js';

const SHORTCUT_KEY = 'clipboard-open';
const DOUBLE_TAP_KEY = 'clipboard-double-tap';
const DOUBLE_TAP_MS = 400;

export class ClipboardModule {
    private readonly capture: Capture;
    private readonly pasteBack: PasteBack;
    private readonly window: ClipWindow;
    private readonly overlayId: number;
    private lastTap = 0;

    constructor(core: CoreClient, private readonly settings: Gio.Settings) {
        this.capture = new Capture(core);
        this.pasteBack = new PasteBack(this.capture);
        this.window = new ClipWindow(core, this.pasteBack);
        Main.wm.addKeybinding(SHORTCUT_KEY, settings, Meta.KeyBindingFlags.NONE,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW, () => this.window.toggle());
        // Super alone toggles the overview (shell handler runs first); a second tap within the window
        // has toggled it back, so we only hide it for sure and open the clipboard instead.
        this.overlayId = global.display.connect('overlay-key', () => this.onSuperTap());
    }

    private onSuperTap(): void {
        if (!this.settings.get_boolean(DOUBLE_TAP_KEY)) return;
        const now = Date.now();
        if (now - this.lastTap < DOUBLE_TAP_MS) {
            this.lastTap = 0;
            Main.overview.hide();
            this.window.open();
        } else {
            this.lastTap = now;
        }
    }

    destroy(): void {
        global.display.disconnect(this.overlayId);
        Main.wm.removeKeybinding(SHORTCUT_KEY);
        this.window.close();
        this.pasteBack.destroy();
        this.capture.destroy();
    }
}
