// Island Lyrics tab: synced lyrics, the current line lit up word by word when the timing is known, or plain lyrics to scroll; credits below.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { Lyrics, NowPlaying } from '../../../gen/api.js';
import { nextWordAt, wordMarkup } from './lyrics-words.js';
import { Subs, Tab, label, logError, scrollList } from './tab.js';

const TRACE = GLib.getenv('DOCKPLUS_E2E_TABS') !== null;

/** Index of the line being sung at `pos` (last line whose stamp has passed); -1 before the first. */
export function currentLine(l: Lyrics, pos: number): number {
    let i = -1;
    for (let k = 0; k < l.lines.length && l.lines[k].at_ms <= pos; k++) i = k;
    return i;
}

export class LyricsTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-lyrics', x_expand: true });
    private readonly synced = new St.BoxLayout({ vertical: true, style_class: 'dp-island-lyrics-synced', x_expand: true, y_align: Clutter.ActorAlign.CENTER });
    private readonly lines = [label('', 'dp-island-lyric-dim'), label('', 'dp-island-lyric-now'), label('', 'dp-island-lyric-dim')];
    private readonly plain: St.ScrollView;
    private readonly plainList: St.BoxLayout;
    /** Names the source (and who synced it) wherever its lyrics show; click opens their page. */
    private readonly credit = new St.Button({ style_class: 'dp-island-lyric-credit', x_align: Clutter.ActorAlign.CENTER, visible: false });
    private readonly subs = new Subs();
    private lyrics: Lyrics | null = null;
    private now: NowPlaying | null = null;
    private tickId = 0;
    private shown = -2;
    private markup = '';

    constructor(private readonly core: CoreClient) {
        for (const l of this.lines) {
            l.clutter_text.line_wrap = true;
            l.x_align = Clutter.ActorAlign.CENTER;
            this.synced.add_child(l);
        }
        const { scroll, list } = scrollList();
        this.plain = scroll;
        this.plainList = list;
        this.actor.add_child(this.synced);
        this.actor.add_child(this.plain);
        this.credit.connect('clicked', () => {
            const url = this.lyrics?.credit_url;
            if (url) Gio.AppInfo.launch_default_for_uri_async(url, null, null, null);
        });
        this.actor.add_child(this.credit);
        this.subs.add(core.on('lyrics.changed', l => this.show(l)));
        this.subs.add(core.on('media.changed', ({ now }) => { this.now = now; this.load(); }));
        this.subs.add(() => this.stopTick());
        core.api.mediaNow().then(this.subs.guard(n => { this.now = n; this.load(); })).catch(logError);
    }

    private load(): void {
        this.core.api.lyricsNow().then(this.subs.guard(l => {
            // A quick answer (lyrics.changed) can overtake this reply, which then still says "fetching": keep the answer.
            const got = this.lyrics;
            this.show(l.state === 'fetching' && got?.track === l.track ? got : l);
        })).catch(logError);
    }

    private show(l: Lyrics): void {
        this.lyrics = l;
        this.shown = -2;
        this.credit.label = l.credit;
        this.credit.visible = l.credit !== '';
        this.credit.reactive = this.credit.can_focus = l.credit_url !== null;
        const say = (text: string) => {
            this.lines[0].text = this.lines[2].text = '';
            this.setNow(GLib.markup_escape_text(text, -1));
        };
        this.synced.visible = l.state !== 'found' || l.synced;
        this.plain.visible = l.state === 'found' && !l.synced;
        this.stopTick();
        if (l.state === 'off') return say('Nothing playing');
        if (l.state === 'fetching') return say('Looking for lyrics…');
        if (l.state === 'none') return say('No lyrics for this song');
        if (l.synced) return this.drawSynced();
        this.plainList.destroy_all_children();
        for (const line of l.lines) this.plainList.add_child(label(line.text || ' ', 'dp-island-lyric-plain'));
    }

    /** The middle line. Always as markup: plain text equal to what is shown would keep the old words' dimming. */
    private setNow(markup: string): void {
        if (markup === this.markup) return;
        this.markup = markup;
        this.lines[1].clutter_text.set_markup(markup);
        if (TRACE) console.log(`DockPlus lyrics: now ${markup}`);
    }

    private position(): number {
        const n = this.now;
        if (!n) return 0;
        return n.position_ms + (n.playing ? Date.now() - n.position_at_ms : 0);
    }

    private drawSynced(): void {
        const l = this.lyrics;
        if (!l?.synced) return;
        const pos = this.position();
        const i = currentLine(l, pos);
        const line = l.lines[i];
        // No polling: wake exactly when the next word or line starts (only while playing).
        this.stopTick();
        const next = Math.min(l.lines[i + 1]?.at_ms ?? Infinity, line ? nextWordAt(line, pos) : Infinity);
        if (next < Infinity && this.now?.playing) {
            this.tickId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, Math.max(16, next - pos), () => {
                this.tickId = 0;
                this.drawSynced();
                return GLib.SOURCE_REMOVE;
            });
        }
        this.setNow(line?.text ? wordMarkup(line, pos) : '♪');
        if (i === this.shown) return;
        this.shown = i;
        const at = (k: number) => (k >= 0 && k < l.lines.length ? l.lines[k].text || '♪' : '');
        this.lines[0].text = at(i - 1);
        this.lines[2].text = at(i + 1);
    }

    private stopTick(): void {
        if (this.tickId) GLib.source_remove(this.tickId);
        this.tickId = 0;
    }

    destroy(): void {
        this.subs.clear();
        this.actor.destroy();
    }
}
