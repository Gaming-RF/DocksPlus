// Clipboard list rows: kind icon, title (secrets masked), source app + age, Ctrl+1–9 badge; plus day group headers.

import St from 'gi://St';

import { ClipItem } from '../../gen/api.js';

const DAY = 86_400_000;

const KIND_ICON: Record<string, string> = {
    text: 'text-x-generic-symbolic',
    link: 'insert-link-symbolic',
    image: 'image-x-generic-symbolic',
    file: 'folder-documents-symbolic',
    colour: 'color-select-symbolic',
    code: 'emblem-documents-symbolic',
};

const SECRET_NAME: Record<string, string> = {
    otp: 'One-time code',
    card: 'Card number',
    key: 'Private key',
    token: 'Access token',
};

/** "One-time code •••••• · forgets in 8 min" for secrets, else the title. */
export function displayTitle(c: ClipItem, now: number): string {
    if (!c.secret) return c.title || '(empty)';
    const left = c.expires_at_ms ? Math.max(1, Math.ceil((c.expires_at_ms - now) / 60_000)) : 0;
    return `${SECRET_NAME[c.secret] ?? 'Secret'} •••••• · forgets in ${left} min`;
}

export function age(ms: number, now: number): string {
    const s = Math.max(0, Math.round((now - ms) / 1000));
    if (s < 60) return 'now';
    if (s < 3600) return `${Math.floor(s / 60)} min`;
    if (s < 86_400) return `${Math.floor(s / 3600)} h`;
    return `${Math.floor(s / 86_400)} d`;
}

export function dayGroup(ms: number, todayStart: number): string {
    if (ms >= todayStart) return 'Today';
    if (ms >= todayStart - DAY) return 'Yesterday';
    return 'Earlier';
}

export function todayStart(now: number): number {
    const d = new Date(now);
    d.setHours(0, 0, 0, 0);
    return d.getTime();
}

export function header(text: string): St.Label {
    return new St.Label({ text, style_class: 'dp-clip-group' });
}

export class ClipRow {
    readonly actor: St.Button;

    constructor(readonly item: ClipItem, badge: number | null, now: number, onClick: () => void) {
        const box = new St.BoxLayout({ style_class: 'dp-clip-row-box', x_expand: true });
        const icon = item.secret ? 'dialog-password-symbolic' : KIND_ICON[item.kind] ?? KIND_ICON.text;
        box.add_child(new St.Icon({ icon_name: icon, icon_size: 16, style_class: 'dp-clip-kind' }));
        const text = new St.BoxLayout({ vertical: true, x_expand: true });
        const title = new St.Label({ text: displayTitle(item, now).replace(/\s+/g, ' '), style_class: 'dp-clip-title' });
        title.clutter_text.ellipsize = 3; // Pango.EllipsizeMode.END
        text.add_child(title);
        const pin = item.pinboard ? '📌 ' : '';
        text.add_child(new St.Label({ text: `${pin}${item.source_app || 'unknown app'} · ${age(item.copied_at_ms, now)}`, style_class: 'dp-clip-meta' }));
        box.add_child(text);
        if (badge !== null) box.add_child(new St.Label({ text: `Ctrl ${badge}`, style_class: 'dp-clip-badge', y_align: 2 }));
        this.actor = new St.Button({ child: box, style_class: 'dp-clip-row', x_expand: true, can_focus: false });
        this.actor.connect('clicked', () => {
            onClick();
            return false;
        });
    }

    setSelected(on: boolean): void {
        if (on) this.actor.add_style_pseudo_class('selected');
        else this.actor.remove_style_pseudo_class('selected');
    }
}
