// Dock widget tiles: hand-made ones (clock, timer, now playing, figures); tools and face tiles cover the rest.

import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { Timer } from '../../gen/api.js';
import { ICONS } from '../../gen/catalog.js';
import { soonest } from '../../timer-format.js';
import { pct, rate, short } from '../../units.js';
import { clock as countdown } from '../island/island-format.js';
import { BatteryTab } from '../island/tabs/battery-tab.js';
import { HomeTab } from '../island/tabs/home-tab.js';
import { NotesTab } from '../island/tabs/notes-tab.js';
import { NowPlayingTab } from '../island/tabs/now-playing-tab.js';
import { StatsTab } from '../island/tabs/stats-tab.js';
import { TabHost } from '../island/tabs/tab.js';
import { TimerTab } from '../island/tabs/timer-tab.js';
import { DockCard } from './dock-card.js';
import { SURFACE } from './dock.js';
import { FaceTile } from './face-tile.js';
import { Tile, faceLabel } from './tile.js';
import { buildToolTile } from './tool-tiles.js';

function icon(logical: string, size: number): St.Icon {
    return new St.Icon({ icon_name: ICONS[logical] ?? logical, icon_size: Math.round(size * 0.42), style_class: 'dp-dock-tile-icon' });
}

class ClockTile extends Tile {
    private readonly time = faceLabel('', 'dp-dock-tile-big');
    private readonly day = faceLabel('');

    constructor(core: CoreClient, size: number, card: DockCard) {
        super(core, 'clock', 'Clock', size, card);
        this.face.add_child(this.time);
        this.face.add_child(this.day);
        this.draw();
        // Redraw on the minute, not every second.
        const tick = () => {
            this.draw();
            const id = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 60 - GLib.DateTime.new_now_local().get_second(), () => { tick(); return GLib.SOURCE_REMOVE; });
            this.current = id;
        };
        tick();
        this.later(() => GLib.source_remove(this.current));
    }

    private current = 0;

    private draw(): void {
        const now = GLib.DateTime.new_now_local();
        this.time.text = now.format('%H:%M') ?? '';
        this.day.text = now.format('%a %-d') ?? '';
    }

    protected quick(): void {
        const dateMenu = (Main.panel.statusArea as unknown as Record<string, { menu: { toggle(): void } }>).dateMenu;
        dateMenu?.menu.toggle();
    }

    protected cardContent() {
        return new HomeTab(this.core);
    }
}

class TimerTile extends Tile {
    private readonly text = faceLabel('');
    private readonly timers = new Map<string, Timer>();
    private tickId = 0;

    constructor(core: CoreClient, size: number, card: DockCard) {
        super(core, 'timer', 'Timer', size, card);
        this.face.add_child(icon('timer', size));
        this.face.add_child(this.text);
        const put = (t: Timer) => { this.timers.set(t.id, t); this.draw(); };
        this.on('timer.changed', put);
        this.on('timer.finished', put);
        this.on('timer.removed', ({ id }) => { this.timers.delete(id); this.draw(); });
        this.later(core.onPresence(up => {
            if (up) core.api.timerList().then(l => { if (this.gone) return; this.timers.clear(); l.forEach(put); }).catch(() => {});
        }));
        this.later(() => { if (this.tickId) GLib.source_remove(this.tickId); });
    }

    private draw(): void {
        const t = soonest([...this.timers.values()]);
        const running = t?.state === 'running' && t.ends_at_ms !== null;
        this.text.text = !t ? '' : running ? countdown(t.ends_at_ms! - Date.now()) : t.state === 'paused' ? 'Paused' : 'Done';
        if (running && !this.tickId) {
            this.tickId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => { this.draw(); return GLib.SOURCE_CONTINUE; });
        } else if (!running && this.tickId) {
            GLib.source_remove(this.tickId);
            this.tickId = 0;
        }
    }

    /** Pause / resume the soonest timer, or start 5 minutes when there is none. */
    protected quick(): void {
        const t = soonest([...this.timers.values()].filter(x => x.state !== 'finished'));
        const api = this.core.api;
        const p = !t ? api.timerStart({ label: '5 min', duration_ms: 300_000, surface: SURFACE })
            : t.state === 'running' ? api.timerPause({ id: t.id }) : api.timerResume({ id: t.id });
        p.catch(e => console.error(`DockPlus dock: ${e}`));
    }

    protected cardContent() {
        return new TimerTab(this.core);
    }
}

class NowPlayingTile extends Tile {
    private readonly state: St.Icon;

    constructor(core: CoreClient, size: number, card: DockCard) {
        super(core, 'now_playing', 'Now Playing', size, card);
        this.state = icon('music', size);
        this.face.add_child(this.state);
        this.on('media.changed', ({ now }) => this.draw(now?.playing ?? null));
        this.later(core.onPresence(up => { if (up) core.api.mediaNow().then(n => { if (!this.gone) this.draw(n?.playing ?? null); }).catch(() => {}); }));
    }

    private draw(playing: boolean | null): void {
        this.state.icon_name = ICONS[playing === null ? 'music' : playing ? 'pause' : 'play'];
    }

    protected quick(): void {
        this.core.api.mediaControl({ action: 'toggle', position_ms: null }).catch(() => this.openCard());
    }

    protected cardContent() {
        return new NowPlayingTab(this.core);
    }
}

/** A tile whose face is one figure from a provider, and whose card is a tab view. */
class FigureTile extends Tile {
    constructor(core: CoreClient, id: string, name: string, size: number, card: DockCard, logical: string,
        providers: string[], bind: (tile: FigureTile, set: (t: string) => void) => void,
        private readonly card_: (core: CoreClient, host: TabHost) => { actor: St.Widget; destroy(): void },
        private readonly job?: () => void) {
        super(core, id, name, size, card);
        const label = faceLabel('–');
        this.face.add_child(icon(logical, size));
        this.face.add_child(label);
        bind(this, t => { label.text = t; });
        this.watch(providers);
    }

    listen: Tile['on'] = (topic, fn) => this.on(topic, fn);

    protected quick(): void {
        if (this.job) this.job();
        else this.openCard();
    }

    protected cardContent(host: TabHost) {
        return this.card_(this.core, host);
    }
}

function launch(appId: string): () => void {
    return () => Shell.AppSystem.get_default().lookup_app(appId)?.activate();
}

type Builder = (core: CoreClient, size: number, card: DockCard) => Tile;

const TILES: Record<string, Builder> = {
    clock: (c, s, k) => new ClockTile(c, s, k),
    timer: (c, s, k) => new TimerTile(c, s, k),
    now_playing: (c, s, k) => new NowPlayingTile(c, s, k),
    battery: (c, s, k) => new FigureTile(c, 'battery', 'Battery', s, k, 'battery', ['battery'],
        (t, set) => t.listen('provider.battery', b => set(b.present ? `${Math.round(b.percent)}%` : 'AC')), co => new BatteryTab(co)),
    note: (c, s, k) => new FigureTile(c, 'note', 'Note', s, k, 'note', [], () => {}, (co, h) => new NotesTab(co, h)),
    activity: (c, s, k) => new FigureTile(c, 'activity', 'Activity', s, k, 'cpu', ['cpu'],
        (t, set) => t.listen('provider.cpu', x => set(pct(x.usage))), co => new StatsTab(co), launch('org.gnome.SystemMonitor.desktop')),
    storage: (c, s, k) => new FigureTile(c, 'storage', 'Storage', s, k, 'disk', ['disk'],
        (t, set) => t.listen('provider.disk', x => set(x.volumes[0] ? short(x.volumes[0].free_bytes) : '–')), co => new StatsTab(co)),
    network: (c, s, k) => new FigureTile(c, 'network', 'Network', s, k, 'net_speed', ['net'],
        (t, set) => t.listen('provider.net', x => set(rate(x.rx_bps))), co => new StatsTab(co)),
};

/** Hand-made tiles first, then tool tiles, then a face tile (it hides itself when the core has no face). */
export function buildTile(core: CoreClient, id: string, size: number, card: DockCard): Tile | null {
    return TILES[id]?.(core, size, card) ?? buildToolTile(core, id, size, card) ?? new FaceTile(core, id, size, card);
}
