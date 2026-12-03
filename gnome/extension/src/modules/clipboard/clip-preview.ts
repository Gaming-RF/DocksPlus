// Clipboard preview pane: by kind (text counts, code, link with tracking struck out, colour notations, image, files) or the transforms list.

import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { ClipItem, Transform } from '../../gen/api.js';
import { TRACKING_PARAMS } from '../../gen/catalog.js';
import { bytes } from '../../units.js';
import { displayTitle } from './clip-rows.js';

const MAX_PREVIEW_CHARS = 3000;
const COLOUR_FORMS = ['colour_hex', 'colour_rgb', 'colour_hsl', 'colour_oklch'];

function isTracking(param: string): boolean {
    const p = param.toLowerCase();
    return TRACKING_PARAMS.some(t => (t.endsWith('_') ? p.startsWith(t) : p === t));
}

/** Link as Pango markup with tracking params struck through. */
export function linkMarkup(url: string): string {
    const esc = (s: string) => GLib.markup_escape_text(s, -1);
    const q = url.indexOf('?');
    if (q < 0) return esc(url);
    const hash = url.indexOf('#', q);
    const query = url.slice(q + 1, hash < 0 ? undefined : hash);
    const parts = query.split('&').map(kv => (isTracking(kv.split('=')[0]) ? `<s>${esc(kv)}</s>` : esc(kv)));
    return `${esc(url.slice(0, q + 1))}${parts.join('&amp;')}${hash < 0 ? '' : esc(url.slice(hash))}`;
}

export class Preview {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-clip-preview', x_expand: true, y_expand: true });
    private token = 0;

    constructor(private readonly core: CoreClient) {}

    private add(text: string, style = 'dp-clip-preview-text', markup = false): St.Label {
        const l = new St.Label({ style_class: style });
        l.clutter_text.line_wrap = true;
        if (markup) l.clutter_text.set_markup(text);
        else l.text = text;
        this.actor.add_child(l);
        return l;
    }

    show(item: ClipItem | null, now: number): void {
        this.actor.destroy_all_children();
        const token = ++this.token;
        if (!item) {
            this.add('Nothing copied yet', 'dp-clip-meta');
            return;
        }
        if (item.secret) {
            this.add(displayTitle(item, now));
            this.add('Hidden. Paste it with Return; it is forgotten on its own.', 'dp-clip-meta');
            return;
        }
        switch (item.kind) {
        case 'image': {
            const scale = Math.min(1, 300 / Math.max(1, item.width), 220 / Math.max(1, item.height));
            const uri = GLib.filename_to_uri(item.blob ?? '', null);
            this.actor.add_child(new St.Widget({
                style_class: 'dp-clip-image',
                width: Math.round(item.width * scale),
                height: Math.round(item.height * scale),
                style: `background-image: url("${uri}"); background-size: contain;`,
            }));
            this.add(`${item.width} × ${item.height} px · ${bytes(item.bytes)}`, 'dp-clip-meta');
            break;
        }
        case 'file':
            item.files.forEach(f => this.add(f));
            break;
        case 'link':
            this.add(linkMarkup(item.text), 'dp-clip-preview-text', true);
            break;
        case 'colour': {
            const swatch = new St.Widget({ style_class: 'dp-clip-swatch' });
            this.actor.add_child(swatch);
            const rows = COLOUR_FORMS.map(() => this.add('…', 'dp-clip-preview-text dp-figure'));
            COLOUR_FORMS.forEach((t, i) => {
                this.core.api.clipboardTransform({ id: item.id, transform: t })
                    .then(s => {
                        if (token !== this.token) return;
                        rows[i].text = s;
                        // Only the core's normalised HEX goes into CSS, never the copied text itself.
                        if (t === 'colour_hex' && /^#[0-9a-f]{6}([0-9a-f]{2})?$/.test(s)) swatch.style = `background-color: ${s};`;
                    })
                    .catch(() => { if (token === this.token) rows[i].text = ''; });
            });
            break;
        }
        default: {
            const text = item.text.length > MAX_PREVIEW_CHARS ? `${item.text.slice(0, MAX_PREVIEW_CHARS)}…` : item.text;
            this.add(text, item.kind === 'code' ? 'dp-clip-preview-text dp-clip-code' : 'dp-clip-preview-text');
            const words = item.text.split(/\s+/).filter(w => w).length;
            const lines = item.text.split('\n').length;
            this.add(`${item.text.length} characters · ${words} words · ${lines} lines`, 'dp-clip-meta');
        }
        }
    }

    /** ⌘K / Ctrl+K: the transforms that apply, with the selected one highlighted. */
    showTransforms(list: Transform[], selected: number): void {
        this.actor.destroy_all_children();
        this.token++;
        this.add('Transform, then paste (Return)', 'dp-clip-meta');
        list.forEach((t, i) => {
            const l = this.add(t.name, 'dp-clip-transform');
            if (i === selected) l.add_style_pseudo_class('selected');
        });
        if (!list.length) this.add('No transforms for this item', 'dp-clip-meta');
    }
}
