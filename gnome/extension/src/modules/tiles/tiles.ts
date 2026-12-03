// Tiles module: 42 window actions on Ctrl+Alt shortcuts, edge/corner drag snaps, size picker, Todo mode and saved layouts; GNOME's own tiling comes back on disable.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { TilesState } from '../../gen/api.js';
import { TILES_ACTIONS } from '../../gen/catalog.js';
import { displayKeys, restore, watchLayouts } from './tiles-layouts.js';
import { SizePicker } from './tiles-picker.js';
import { TilesSnap } from './tiles-snap.js';
import { Saved, giveBack, takeOver } from './tiles-system.js';
import { TodoMode } from './tiles-todo.js';
import { act, logError } from './tiles-window.js';

/** After displays change, wait for them to settle before restoring a layout. */
const SETTLE_MS = 1500;

export class TilesModule {
    private readonly snap: TilesSnap;
    private readonly picker: SizePicker;
    private readonly todo: TodoMode;
    private readonly offs: (() => void)[] = [];
    private readonly bound: string[] = [];
    private state: TilesState | null = null;
    private readonly saved: Saved | null;
    private monitorsId = 0;
    private settleId = 0;
    private screens = Main.layoutManager.monitors.length;

    constructor(private readonly core: CoreClient, private readonly settings: Gio.Settings) {
        this.saved = takeOver(settings);
        this.picker = new SizePicker(core, () => [this.state?.grid_cols ?? 6, this.state?.grid_rows ?? 4]);
        this.todo = new TodoMode(core);
        for (const a of TILES_ACTIONS) {
            const r = Main.wm.addKeybinding(a.setting, settings, Meta.KeyBindingFlags.NONE, Shell.ActionMode.NORMAL,
                () => this.run(a.id, a.group));
            if (r === Meta.KeyBindingAction.NONE && settings.get_strv(a.setting).length)
                console.warn(`DockPlus tiles: ${a.setting} is taken by something else`);
            this.bound.push(a.setting);
        }
        this.snap = new TilesSnap(core, () => this.state?.snap ?? true);
        this.monitorsId = Main.layoutManager.connect('monitors-changed', () => this.displaysChanged());
        this.offs.push(
            ...watchLayouts(core),
            core.on('tiles.state', s => { this.state = s; }),
            core.onPresence(up => {
                if (up) core.api.tilesState().then(s => { this.state = s; }).catch(logError);
            }),
        );
    }

    private run(id: string, group: string): void {
        if (group !== 'tools') { act(this.core, id).catch(logError); return; }
        if (id === 'size_picker') this.picker.show();
        else if (id === 'todo') this.todo.toggle();
        else if (id === 'todo_refit') this.todo.refit();
        else if (id.startsWith('layout_')) {
            const layout = this.state?.layouts[Number(id.slice(7)) - 1];
            if (layout) restore(this.core, layout.name).catch(logError);
        }
    }

    /** A display was plugged in: restore the first layout saved on exactly these displays. */
    private displaysChanged(): void {
        const now = Main.layoutManager.monitors.length;
        const more = now > this.screens;
        this.screens = now;
        if (!more) return;
        if (this.settleId) GLib.source_remove(this.settleId);
        this.settleId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SETTLE_MS, () => {
            this.settleId = 0;
            const keys = displayKeys();
            const fits = this.state?.layouts.find(l => {
                const used = new Set(l.windows.map(w => w.monitor));
                return used.size === keys.size && [...used].every(k => keys.has(k));
            });
            if (fits) restore(this.core, fits.name).catch(logError);
            this.todo.refit();
            return GLib.SOURCE_REMOVE;
        });
    }

    destroy(): void {
        this.offs.splice(0).forEach(off => off());
        this.bound.splice(0).forEach(k => Main.wm.removeKeybinding(k));
        if (this.monitorsId) Main.layoutManager.disconnect(this.monitorsId);
        if (this.settleId) GLib.source_remove(this.settleId);
        this.picker.close();
        this.todo.destroy();
        this.snap.destroy();
        giveBack(this.settings, this.saved);
    }
}
