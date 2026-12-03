// Island Now Playing tab: artwork, title, artist, scrubber (click to seek), previous / play-pause / next.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { NowPlaying } from '../../../gen/api.js';
import { ICONS } from '../../../gen/catalog.js';
import { trackTime } from '../island-format.js';
import { Subs, Tab, iconButton, label, logError } from './tab.js';

export class NowPlayingTab implements Tab {
    readonly actor = new St.BoxLayout({ style_class: 'dp-island-media', x_expand: true });
    private readonly art = new St.Icon({ style_class: 'dp-island-art', icon_size: 96 });
    private readonly title = label('', 'dp-island-media-title');
    private readonly artist = label('', 'dp-island-media-artist');
    private readonly scrub = new St.Widget({ style_class: 'dp-island-scrub', reactive: true, x_expand: true });
    private readonly fill = new St.Widget({ style_class: 'dp-island-scrub-fill' });
    private readonly pos = label('', 'dp-island-media-time');
    private readonly len = label('', 'dp-island-media-time');
    private readonly toggle: St.Button;
    private readonly prev: St.Button;
    private readonly next: St.Button;
    private readonly subs = new Subs();
    private now: NowPlaying | null = null;
    private tickId = 0;

    constructor(private readonly core: CoreClient) {
        const ctl = (action: string) => core.api.mediaControl({ action, position_ms: null }).catch(logError);
        this.prev = iconButton(ICONS.prev, 'Previous', () => ctl('prev'));
        this.toggle = iconButton(ICONS.play, 'Play or pause', () => ctl('toggle'));
        this.next = iconButton(ICONS.next, 'Next', () => ctl('next'));
        this.scrub.add_child(this.fill);
        this.scrub.connect('button-press-event', (_a: unknown, ev: Clutter.Event) => this.seek(ev));

        const info = new St.BoxLayout({ vertical: true, x_expand: true, style_class: 'dp-island-media-info' });
        info.add_child(this.title);
        info.add_child(this.artist);
        const times = new St.BoxLayout({ style_class: 'dp-island-media-times' });
        times.add_child(this.pos);
        times.add_child(this.scrub);
        times.add_child(this.len);
        info.add_child(times);
        const buttons = new St.BoxLayout({ style_class: 'dp-island-media-buttons', x_align: Clutter.ActorAlign.CENTER });
        [this.prev, this.toggle, this.next].forEach(b => buttons.add_child(b));
        info.add_child(buttons);
        this.actor.add_child(this.art);
        this.actor.add_child(info);
        for (const l of [this.title, this.artist]) l.clutter_text.ellipsize = 3;

        this.subs.add(core.on('media.changed', ({ now }) => this.show(now)));
        core.api.mediaNow().then(this.subs.guard(n => this.show(n))).catch(logError);
        this.show(null);
    }

    private show(n: NowPlaying | null): void {
        this.now = n;
        this.title.text = n?.title ?? 'Nothing playing';
        this.artist.text = n ? [n.artist, n.app].filter(s => s).join(' · ') : 'Start music in any player';
        this.art.gicon = n?.art_path ? Gio.FileIcon.new(Gio.File.new_for_path(n.art_path)) : null;
        if (!n?.art_path) this.art.icon_name = ICONS.music;
        (this.toggle.child as St.Icon).icon_name = n?.playing ? ICONS.pause : ICONS.play;
        this.toggle.reactive = n !== null;
        this.prev.reactive = !!n?.can_prev;
        this.next.reactive = !!n?.can_next;
        this.prev.opacity = n?.can_prev ? 255 : 90;
        this.next.opacity = n?.can_next ? 255 : 90;
        this.len.text = n?.length_ms ? trackTime(n.length_ms) : '';
        this.drawPosition();
        const tick = !!n?.playing && n.length_ms > 0;
        if (tick && !this.tickId) {
            this.tickId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => { this.drawPosition(); return GLib.SOURCE_CONTINUE; });
        } else if (!tick && this.tickId) {
            GLib.source_remove(this.tickId);
            this.tickId = 0;
        }
    }

    /** Players report position at a moment; while playing we extrapolate (no polling). */
    private position(): number {
        const n = this.now;
        if (!n) return 0;
        const p = n.position_ms + (n.playing ? Date.now() - n.position_at_ms : 0);
        return n.length_ms ? Math.min(p, n.length_ms) : p;
    }

    private drawPosition(): void {
        const n = this.now;
        this.scrub.visible = this.pos.visible = !!n?.length_ms;
        if (!n?.length_ms) return;
        const p = this.position();
        this.pos.text = trackTime(p);
        this.fill.width = Math.round((this.scrub.width || 0) * (p / n.length_ms));
    }

    private seek(ev: Clutter.Event): boolean {
        const n = this.now;
        if (!n?.can_seek || !n.length_ms) return Clutter.EVENT_STOP;
        const [x] = ev.get_coords();
        const [sx] = this.scrub.get_transformed_position();
        const frac = Math.min(1, Math.max(0, (x - sx) / (this.scrub.width || 1)));
        this.core.api.mediaControl({ action: 'seek', position_ms: Math.round(frac * n.length_ms) }).catch(logError);
        return Clutter.EVENT_STOP;
    }

    destroy(): void {
        this.subs.clear();
        if (this.tickId) GLib.source_remove(this.tickId);
        this.tickId = 0;
        this.actor.destroy();
    }
}
