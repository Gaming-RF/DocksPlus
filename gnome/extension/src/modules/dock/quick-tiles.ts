// Dock quick-tool cards (Calculator, Converter, Timestamp, Generator, Text Tools, QR Code, Emoji, Dictionary): type, see answers, click copies.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../core-client.js';
import { ToolOutput } from '../../gen/api.js';
import { CardContent } from './dock-card.js';

export const QUICK: Record<string, { name: string; icon: string; hint: string }> = {
    calculator: { name: 'Calculator', icon: 'accessories-calculator-symbolic', hint: '2 * (3 + 4), sqrt 2, 15% of… ' },
    converter: { name: 'Converter', icon: 'view-refresh-symbolic', hint: '5 km in mi · 100 f to c · 2 gib' },
    timestamp: { name: 'Timestamp', icon: 'preferences-system-time-symbolic', hint: 'Unix time or 2026-12-03 10:30 (empty = now)' },
    generator: { name: 'Generator', icon: 'dialog-password-symbolic', hint: 'password 24 · pin 6 · uuid' },
    text_tools: { name: 'Text Tools', icon: 'format-text-bold-symbolic', hint: 'Type or paste text' },
    qr_code: { name: 'QR Code', icon: 'view-grid-symbolic', hint: 'Text or a link to encode' },
    emoji: { name: 'Emoji', icon: 'face-smile-symbolic', hint: 'Search: heart, rocket, thumbs…' },
    dictionary: { name: 'Dictionary', icon: 'accessories-dictionary-symbolic', hint: 'Check a spelling (offline word list)' },
};

const QR_PX = 220;

function offsetMin(): number {
    return Math.round(Number(GLib.DateTime.new_now_local().get_utc_offset()) / 60_000_000);
}

function copy(text: string): void {
    St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
}

/** Draws QR modules ('#' rows) with a quiet zone, black on white so phones read it in any theme. */
function qrArea(rows: string[]): St.DrawingArea {
    const area = new St.DrawingArea({ width: QR_PX, height: QR_PX, x_align: Clutter.ActorAlign.CENTER });
    area.connect('repaint', () => {
        const cr = area.get_context();
        const n = rows.length + 8;
        const m = QR_PX / n;
        cr.setSourceRGB(1, 1, 1);
        cr.rectangle(0, 0, QR_PX, QR_PX);
        cr.fill();
        cr.setSourceRGB(0, 0, 0);
        rows.forEach((row, y) => [...row].forEach((c, x) => { if (c === '#') cr.rectangle((x + 4) * m, (y + 4) * m, m + 0.5, m + 0.5); }));
        cr.fill();
        cr.$dispose();
    });
    return area;
}

export class QuickCard implements CardContent {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-dock-quick' });
    private readonly entry: St.Entry;
    private readonly out = new St.BoxLayout({ vertical: true });
    private readonly note = new St.Label({ text: '', style_class: 'dp-dock-quick-note' });
    private runId = 0;
    private seq = 0;
    private gone = false;

    constructor(private readonly core: CoreClient, private readonly tool: string, initial = '') {
        this.entry = new St.Entry({ hint_text: QUICK[tool]?.hint ?? '', can_focus: true, x_expand: true, text: initial, style_class: 'dp-dock-quick-entry' });
        this.actor.add_child(this.entry);
        const scroll = new St.ScrollView({ style_class: 'dp-dock-quick-scroll', hscrollbar_policy: St.PolicyType.NEVER, vscrollbar_policy: St.PolicyType.AUTOMATIC });
        scroll.set_child(this.out);
        this.actor.add_child(scroll);
        this.actor.add_child(this.note);
        this.entry.clutter_text.connect('text-changed', () => this.later());
        this.entry.clutter_text.connect('activate', () => {
            const first = this.first;
            if (first) this.copied(first);
        });
        this.run();
        // The card is in the stage after open(): take the keyboard then.
        GLib.idle_add(GLib.PRIORITY_DEFAULT, () => { if (!this.gone) this.entry.grab_key_focus(); return GLib.SOURCE_REMOVE; });
    }

    private first = '';

    private later(): void {
        if (this.runId) GLib.source_remove(this.runId);
        this.runId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 120, () => { this.runId = 0; this.run(); return GLib.SOURCE_REMOVE; });
    }

    private run(): void {
        const n = ++this.seq;
        this.core.api.toolsRun({ tool: this.tool, input: this.entry.text ?? '', utc_offset_min: offsetMin() })
            .then(o => { if (!this.gone && n === this.seq) this.draw(o); })
            .catch(e => { if (!this.gone) this.note.text = String(e); });
    }

    private copied(text: string): void {
        copy(text);
        this.note.text = `Copied ${text.length > 30 ? `${text.slice(0, 29)}…` : text}`;
    }

    private draw(o: ToolOutput): void {
        this.out.destroy_all_children();
        this.note.text = o.error;
        this.first = o.lines[0]?.value ?? '';
        if (o.qr.length) this.out.add_child(qrArea(o.qr));
        const grid = this.tool === 'emoji';
        let row: St.BoxLayout | null = null;
        o.lines.forEach((l, i) => {
            const b = new St.Button({ style_class: grid ? 'dp-dock-quick-emoji' : 'dp-dock-quick-line', can_focus: true, x_expand: !grid });
            if (grid) {
                b.label = l.value;
                b.accessible_name = l.label;
            } else {
                const box = new St.BoxLayout({ x_expand: true });
                box.add_child(new St.Label({ text: l.label, style_class: 'dp-dock-quick-label', y_align: Clutter.ActorAlign.CENTER }));
                box.add_child(new St.Label({ text: l.value, x_expand: true, x_align: Clutter.ActorAlign.END, y_align: Clutter.ActorAlign.CENTER }));
                b.set_child(box);
            }
            b.connect('clicked', () => this.copied(l.value));
            if (grid) {
                if (i % 8 === 0) { row = new St.BoxLayout(); this.out.add_child(row); }
                row!.add_child(b);
            } else {
                this.out.add_child(b);
            }
        });
        if (o.qr.length) this.first = this.entry.text ?? '';
    }

    destroy(): void {
        this.gone = true;
        if (this.runId) GLib.source_remove(this.runId);
        this.actor.destroy();
    }
}
