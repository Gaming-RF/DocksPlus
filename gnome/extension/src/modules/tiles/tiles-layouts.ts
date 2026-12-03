// Tiles layouts: on the core's tiles.capture saves every window's place; on tiles.restore puts open windows back (never launches apps).

import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { TileMonitor, TileWindow } from '../../gen/api.js';
import { logError, moveTo, rectOf, tileable, workAreas } from './tiles-window.js';

/** Display key: its size and place (GNOME's JS API has no connector name). */
function monitors(): TileMonitor[] {
    const work = workAreas();
    return Main.layoutManager.monitors.map((m, i) => ({ key: `${m.width}x${m.height}@${m.x},${m.y}`, work: work[i] }));
}

/** Keys of the displays there are now. */
export function displayKeys(): Set<string> {
    return new Set(monitors().map(m => m.key));
}

function windows(): Meta.Window[] {
    return global.get_window_actors().map(a => a.meta_window).filter(tileable);
}

function appOf(win: Meta.Window): string {
    return Shell.WindowTracker.get_default().get_window_app(win)?.get_id() ?? win.get_wm_class() ?? '';
}

export async function capture(core: CoreClient, name: string): Promise<void> {
    const mons = monitors();
    const list: TileWindow[] = windows().map(w => {
        const m = mons[w.get_monitor()] ?? mons[0];
        return { app: appOf(w), title: w.get_title() ?? '', rect: rectOf(w.get_frame_rect()), monitor: m.key, work: m.work };
    });
    await core.api.tilesSaveLayout({ layout: { name, windows: list } });
}

export async function restore(core: CoreClient, name: string): Promise<void> {
    const mons = monitors();
    const places = await core.api.tilesLayoutPlaces({ name, monitors: mons });
    const open = windows();
    const used = new Set<Meta.Window>();
    for (const p of places) {
        const same = open.filter(w => !used.has(w) && appOf(w) === p.app);
        // Same title first (two editor windows), else any window of that app.
        const win = same.find(w => w.get_title() === p.title) ?? same[0];
        if (!win) continue; // app closed: skipped, never launched
        used.add(win);
        moveTo(win, p.rect, Math.max(0, mons.findIndex(m => m.key === p.monitor)));
    }
}

export function watchLayouts(core: CoreClient): (() => void)[] {
    return [
        core.on('tiles.capture', e => { capture(core, e.name).catch(logError); }),
        core.on('tiles.restore', e => { restore(core, e.name).catch(logError); }),
    ];
}
