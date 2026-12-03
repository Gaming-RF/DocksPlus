// Paste-back: puts an item (or transformed text) on the clipboard, then types Ctrl+V into the app that had focus.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { ClipItem } from '../../gen/api.js';
import { TERMINALS } from '../../gen/catalog.js';
import { Capture, focusedApp } from './capture.js';

/** Focus goes back to the previous window after our modal closes; give it a moment. */
const FOCUS_DELAY_MS = 80;

/** Puts an item (or `text` instead) on the clipboard: text, PNG image or a file list. */
export function setClipboard(item: ClipItem, text?: string): void {
    const clip = St.Clipboard.get_default();
    const type = St.ClipboardType.CLIPBOARD;
    // Plain text only: an extension cannot offer text and text/html together (GJS has no async vfuncs for a
    // Meta.SelectionSource), and text/html alone would paste nothing into plain-text apps.
    if (text !== undefined || (item.kind !== 'image' && item.kind !== 'file')) {
        clip.set_text(type, text ?? item.text);
    } else if (item.kind === 'image' && item.blob) {
        const [ok, bytes] = Gio.File.new_for_path(item.blob).load_contents(null);
        if (ok) clip.set_content(type, 'image/png', new GLib.Bytes(bytes));
    } else {
        const uris = item.files.map(p => Gio.File.new_for_path(p).get_uri()).join('\r\n');
        clip.set_content(type, 'text/uri-list', new GLib.Bytes(new TextEncoder().encode(uris)));
    }
}

export class PasteBack {
    private keyboard: Clutter.VirtualInputDevice | null = null;
    private timeoutId = 0;

    constructor(private readonly capture: Capture) {}

    destroy(): void {
        if (this.timeoutId) GLib.source_remove(this.timeoutId);
        this.timeoutId = 0;
        this.keyboard = null;
    }

    /** Copy only (no paste): for "Copy" and for transforms saved as new items. */
    copy(item: ClipItem, text?: string): void {
        this.capture.skipNext();
        setClipboard(item, text);
    }

    paste(item: ClipItem, text?: string): void {
        this.copy(item, text);
        if (this.timeoutId) GLib.source_remove(this.timeoutId);
        this.timeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, FOCUS_DELAY_MS, () => {
            this.timeoutId = 0;
            this.pressPaste();
            return GLib.SOURCE_REMOVE;
        });
    }

    private pressPaste(): void {
        if (!this.keyboard) {
            const seat = Clutter.get_default_backend().get_default_seat();
            this.keyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        }
        const app = focusedApp().toLowerCase();
        const terminal = TERMINALS.some(t => app.includes(t));
        const keys = [Clutter.KEY_Control_L, ...(terminal ? [Clutter.KEY_Shift_L] : []), Clutter.KEY_v];
        const t = GLib.get_monotonic_time();
        for (const k of keys) this.keyboard.notify_keyval(t, k, Clutter.KeyState.PRESSED);
        for (const k of keys.reverse()) this.keyboard.notify_keyval(t, k, Clutter.KeyState.RELEASED);
    }
}
