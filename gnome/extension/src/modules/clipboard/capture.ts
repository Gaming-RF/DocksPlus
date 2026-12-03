// Clipboard capture: on each new clipboard owner, read text (+ HTML) / files / PNG and hand it to the core (which decides what to keep).

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import { CoreClient } from '../../core-client.js';
import { CONCEALED_TYPES, PASSWORD_MANAGERS } from '../../gen/catalog.js';

const TEXT_TYPES = ['text/plain;charset=utf-8', 'UTF8_STRING', 'text/plain', 'STRING'];
const MAX_IMAGE = 20 * 1024 * 1024;

/** The app that owns keyboard focus: desktop id without ".desktop", else the window class. */
export function focusedApp(): string {
    const id = Shell.WindowTracker.get_default().focus_app?.get_id();
    if (id) return id.replace(/\.desktop$/, '');
    return global.display.focus_window?.get_wm_class() ?? '';
}

export class Capture {
    private readonly selection = global.display.get_selection();
    private readonly signalId: number;
    private ignoreUntil = 0;

    constructor(private readonly core: CoreClient) {
        this.signalId = this.selection.connect('owner-changed', (_s: unknown, type: Meta.SelectionType) => {
            if (type === Meta.SelectionType.SELECTION_CLIPBOARD)
                this.read().catch(e => console.error(`DockPlus clipboard: ${e}`));
        });
    }

    destroy(): void {
        this.selection.disconnect(this.signalId);
    }

    /** Our own paste-back is about to set the clipboard: don't record it as a new copy. */
    skipNext(): void {
        this.ignoreUntil = Date.now() + 1000;
    }

    private async read(): Promise<void> {
        if (Date.now() < this.ignoreUntil) return;
        const types = this.selection.get_mimetypes(Meta.SelectionType.SELECTION_CLIPBOARD);
        const app = focusedApp();
        // Never even read a password manager's copy or one it marked secret.
        const lower = app.toLowerCase();
        if (PASSWORD_MANAGERS.some(p => lower.includes(p))) return;
        if (types.some(t => CONCEALED_TYPES.some(c => c.toLowerCase() === t.toLowerCase()))) return;

        let text: string | null = null;
        let files: string[] = [];
        let image: string | null = null;
        if (types.includes('text/uri-list')) {
            files = decode(await this.transfer('text/uri-list'))
                .split(/\r?\n/)
                .filter(u => u.startsWith('file://'))
                .map(u => Gio.File.new_for_uri(u).get_path() ?? '')
                .filter(p => p);
        }
        if (!files.length && types.includes('image/png')) {
            const png = await this.transfer('image/png');
            if (png.length <= MAX_IMAGE) image = GLib.base64_encode(png);
        }
        const textType = TEXT_TYPES.find(t => types.includes(t));
        if (textType && !image) text = decode(await this.transfer(textType));
        // Rich text rides along with the plain text (copied again with both).
        const html = text !== null && types.includes('text/html') ? decode(await this.transfer('text/html')) : null;
        if (text === null && !files.length && !image) return;
        await this.core.api.clipboardAdd({ text, files, image_png_b64: image, html, types, source_app: app });
    }

    transfer(mime: string): Promise<Uint8Array> {
        return new Promise((resolve, reject) => {
            const out = Gio.MemoryOutputStream.new_resizable();
            this.selection.transfer_async(Meta.SelectionType.SELECTION_CLIPBOARD, mime, -1, out, null,
                (sel: Meta.Selection | null, res: Gio.AsyncResult) => {
                    try {
                        sel!.transfer_finish(res);
                        out.close(null);
                        resolve(out.steal_as_bytes().toArray());
                    } catch (e) {
                        reject(e);
                    }
                });
        });
    }
}

function decode(b: Uint8Array): string {
    return new TextDecoder().decode(b).replace(/\0+$/, '');
}
