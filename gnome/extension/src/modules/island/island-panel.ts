// Island expanded panel: black card under the pill with a tab row; tabs live only while it is open.

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { ICONS, ISLAND_TABS } from '../../gen/catalog.js';
import { AiUsageTab } from './tabs/ai-usage-tab.js';
import { BatteryTab } from './tabs/battery-tab.js';
import { ClipboardTab } from './tabs/clipboard-tab.js';
import { ColourPickerTab } from './tabs/colour-picker-tab.js';
import { DevicesTab } from './tabs/devices-tab.js';
import { DownloadsTab } from './tabs/downloads-tab.js';
import { HomeTab } from './tabs/home-tab.js';
import { KeepAwakeTab } from './tabs/keep-awake-tab.js';
import { LyricsTab } from './tabs/lyrics-tab.js';
import { lyricsSelfTest } from './tabs/lyrics-selftest.js';
import { NotesTab } from './tabs/notes-tab.js';
import { NowPlayingTab } from './tabs/now-playing-tab.js';
import { PopupTab } from './tabs/popup-tab.js';
import { ShelfTab } from './tabs/shelf-tab.js';
import { StatsTab } from './tabs/stats-tab.js';
import { Tab, TabHost } from './tabs/tab.js';
import { TimerTab } from './tabs/timer-tab.js';
import { UpNextTab } from './tabs/up-next-tab.js';

const WIDTH = 580;
const OPEN_MS = 180;

/** Tabs built so far (catalog/island-tabs.toml id -> builder + logical icon). */
const BUILT: Record<string, { icon: string; build: (core: CoreClient, host: TabHost) => Tab }> = {
    home: { icon: 'home', build: c => new HomeTab(c) },
    now_playing: { icon: 'music', build: c => new NowPlayingTab(c) },
    lyrics: { icon: 'lyrics', build: c => new LyricsTab(c) },
    timer: { icon: 'timer', build: c => new TimerTab(c) },
    battery: { icon: 'battery', build: c => new BatteryTab(c) },
    up_next: { icon: 'up_next', build: (c, h) => new UpNextTab(c, h) },
    shelf: { icon: 'shelf', build: (c, h) => new ShelfTab(c, h) },
    clipboard: { icon: 'clipboard', build: (c, h) => new ClipboardTab(c, h) },
    notes: { icon: 'note', build: (c, h) => new NotesTab(c, h) },
    color_picker: { icon: 'colour', build: (c, h) => new ColourPickerTab(c, h) },
    terminal: { icon: 'terminal', build: (_c, h) => new PopupTab('terminal', h) },
    ai_usage: { icon: 'ai_usage', build: c => new AiUsageTab(c) },
    keep_awake: { icon: 'keep_awake', build: c => new KeepAwakeTab(c) },
    mirror: { icon: 'mirror', build: (_c, h) => new PopupTab('mirror', h) },
    downloads: { icon: 'download', build: (c, h) => new DownloadsTab(c, h) },
    devices: { icon: 'devices', build: c => new DevicesTab(c) },
    stats: { icon: 'cpu', build: c => new StatsTab(c) },
};

export class IslandPanel implements TabHost {
    readonly actor: St.BoxLayout;
    private readonly row: St.BoxLayout;
    private readonly body: St.Bin;
    private tabs: string[] = ['home'];
    private current = 'home';
    private tab: Tab | null = null;
    private grab: unknown = null;
    private stageId = 0;

    constructor(private readonly core: CoreClient, private readonly onLeave: () => void) {
        this.actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-panel', reactive: true, track_hover: true, visible: false, width: WIDTH });
        this.row = new St.BoxLayout({ style_class: 'dp-island-tabs' });
        this.body = new St.Bin({ style_class: 'dp-island-body', x_expand: true, y_expand: true, x_align: Clutter.ActorAlign.FILL });
        this.actor.add_child(this.row);
        this.actor.add_child(this.body);
        Main.layoutManager.addTopChrome(this.actor, { affectsInputRegion: true });
        this.actor.connect('key-press-event', (_a: unknown, ev: Clutter.Event) => {
            if (ev.get_key_symbol() !== Clutter.KEY_Escape) return Clutter.EVENT_PROPAGATE;
            this.releaseKeyboard();
            return Clutter.EVENT_STOP;
        });
    }

    get isOpen(): boolean {
        return this.actor.visible;
    }

    /** True while a text field holds the keyboard (the island then stays open). */
    get typing(): boolean {
        return this.grab !== null;
    }

    setTabs(ids: string[]): void {
        const shown = ISLAND_TABS.map(t => t.id).filter(id => ids.includes(id) && BUILT[id]);
        this.tabs = shown.length ? shown : ['home'];
        if (!this.tabs.includes(this.current)) this.current = this.tabs[0];
        if (this.isOpen) this.render();
    }

    open(centreX: number, top: number): void {
        // The monitor under the pill that opened it (floating pills live on other monitors too).
        const mons = Main.layoutManager.monitors;
        const mon = mons.find(m => centreX >= m.x && centreX < m.x + m.width && top >= m.y && top < m.y + m.height) ?? Main.layoutManager.primaryMonitor!;
        const x = Math.min(Math.max(mon.x + 8, centreX - WIDTH / 2), mon.x + mon.width - WIDTH - 8);
        this.actor.set_position(Math.round(x), Math.round(top + 6));
        this.actor.visible = true;
        this.render();
        // The signature move: grow out of the pill.
        this.actor.set_pivot_point(0.5, 0);
        this.actor.set({ scale_x: 0.4, scale_y: 0.6, opacity: 0 });
        // ease() is added to every actor by the shell (environment.js); not in the typings.
        (this.actor as unknown as { ease(p: object): void })
            .ease({ scale_x: 1, scale_y: 1, opacity: 255, duration: OPEN_MS, mode: Clutter.AnimationMode.EASE_OUT_QUAD });
    }

    close(): void {
        if (!this.isOpen) return;
        this.releaseKeyboard();
        this.tab?.destroy();
        this.tab = null;
        this.actor.visible = false;
    }

    private render(): void {
        this.row.destroy_all_children();
        for (const id of this.tabs) {
            const def = ISLAND_TABS.find(t => t.id === id)!;
            const b = new St.Button({
                style_class: 'dp-island-tab', can_focus: false, accessible_name: def.name,
                child: new St.Icon({ icon_name: ICONS[BUILT[id].icon], style_class: 'dp-island-tab-icon' }),
            });
            if (id === this.current) b.add_style_pseudo_class('checked');
            b.connect('clicked', () => this.select(id));
            this.row.add_child(b);
        }
        this.row.add_child(new St.Widget({ x_expand: true }));
        const name = ISLAND_TABS.find(t => t.id === this.current)?.name ?? '';
        this.row.add_child(new St.Label({ text: name, style_class: 'dp-island-tab-name', y_align: Clutter.ActorAlign.CENTER }));
        if (!this.tab) this.showTab();
    }

    private select(id: string): void {
        if (id === this.current) return;
        this.releaseKeyboard();
        this.current = id;
        this.tab?.destroy();
        this.tab = null;
        this.render();
    }

    private showTab(): void {
        this.tab = BUILT[this.current].build(this.core, this);
        this.body.set_child(this.tab.actor);
    }

    /** e2e only (DOCKPLUS_E2E_TABS): build and drop every built tab once, logging how many came up. */
    selfTest(centreX: number, top: number): void {
        this.open(centreX, top);
        let ok = 0;
        for (const id of Object.keys(BUILT)) {
            try {
                this.current = id;
                this.tab?.destroy();
                this.tab = null;
                this.render();
                ok++;
            } catch (e) {
                console.error(`DockPlus island: self-test tab ${id} failed: ${e}`);
            }
        }
        this.close();
        console.log(`DockPlus island: self-test built ${ok} of ${Object.keys(BUILT).length} tabs`);
        lyricsSelfTest();
    }

    /** Called by a tab when the user clicks one of its text fields (only tabs with focus = true do). */
    takeKeyboard(field: Clutter.Actor): void {
        const def = ISLAND_TABS.find(t => t.id === this.current);
        if (!def?.focus) return;
        if (!this.grab) {
            this.grab = Main.pushModal(this.actor, { actionMode: Shell.ActionMode.POPUP });
            // A click anywhere outside gives the keyboard back (and closes, like leaving).
            this.stageId = global.stage.connect('captured-event', (_s: unknown, ev: Clutter.Event) => {
                if (ev.type() !== Clutter.EventType.BUTTON_PRESS) return Clutter.EVENT_PROPAGATE;
                const target = (global.stage as Clutter.Stage).get_event_actor(ev);
                if (target && this.actor.contains(target)) return Clutter.EVENT_PROPAGATE;
                this.releaseKeyboard();
                this.onLeave();
                return Clutter.EVENT_PROPAGATE;
            });
        }
        field.grab_key_focus();
    }

    releaseKeyboard(): void {
        if (this.stageId) global.stage.disconnect(this.stageId);
        this.stageId = 0;
        if (this.grab) Main.popModal(this.grab);
        this.grab = null;
    }

    destroy(): void {
        this.close();
        Main.layoutManager.removeChrome(this.actor);
        this.actor.destroy();
    }
}
