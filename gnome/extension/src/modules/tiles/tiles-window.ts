// Tiles window moves: asks the core where the focused window goes (tiles.place) and moves it; remembers pre-snap sizes.

import Meta from 'gi://Meta';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { TilePlace, TileRect } from '../../gen/api.js';

/** Per window: its size before Tiles first moved it, and the last action (repeats cycle). */
interface Memory { pre: TileRect; last: string; placed: TileRect }
const memory = new WeakMap<Meta.Window, Memory>();
/** A repeat only cycles while the window still sits roughly where Tiles put it (apps may round sizes). */
const SLACK = 48;

export function logError(e: unknown): void {
    console.error(`DockPlus tiles: ${e}`);
}

export function rectOf(r: { x: number; y: number; width: number; height: number }): TileRect {
    return { x: r.x, y: r.y, w: r.width, h: r.height };
}

/** Todo mode narrows the work area for every window but its own. */
let narrow: ((areas: TileRect[], win: Meta.Window) => TileRect[]) | null = null;
export function setNarrow(fn: typeof narrow): void {
    narrow = fn;
}

/** Work areas per monitor; for a window being placed, without Todo mode's strip. */
export function workAreas(win: Meta.Window | null = null): TileRect[] {
    const areas = Main.layoutManager.monitors.map((_, i) => rectOf(Main.layoutManager.getWorkAreaForMonitor(i)));
    return win && narrow ? narrow(areas, win) : areas;
}

export function screens(): TileRect[] {
    return Main.layoutManager.monitors.map(m => ({ x: m.x, y: m.y, w: m.width, h: m.height }));
}

/** Still on screen (a window closed mid-request has no actor). */
export function alive(win: Meta.Window): boolean {
    return !!win.get_compositor_private();
}

/** Windows Tiles may move: normal, movable ones. */
export function tileable(win: Meta.Window | null): win is Meta.Window {
    return !!win && win.get_window_type() === Meta.WindowType.NORMAL && win.allows_move() && !win.is_skip_taskbar();
}

function near(a: TileRect, b: TileRect): boolean {
    return Math.abs(a.x - b.x) <= SLACK && Math.abs(a.y - b.y) <= SLACK && Math.abs(a.w - b.w) <= SLACK && Math.abs(a.h - b.h) <= SLACK;
}

/** Puts a window at rect on monitor (leaving maximise / full screen first). */
export function moveTo(win: Meta.Window, rect: TileRect, monitor: number): void {
    if (win.is_fullscreen()) win.unmake_fullscreen();
    if (win.get_maximized()) win.unmaximize(Meta.MaximizeFlags.BOTH);
    if (win.get_monitor() !== monitor) win.move_to_monitor(monitor);
    win.move_resize_frame(true, rect.x, rect.y, rect.w, rect.h);
}

/** Records the move, so "restore" and cycling work, then moves. */
export function place(win: Meta.Window, p: TilePlace, from: TileRect): void {
    const mem = memory.get(win);
    if (p.action === 'restore') memory.delete(win);
    else memory.set(win, { pre: mem?.pre ?? from, last: p.action, placed: p.rect });
    moveTo(win, p.rect, p.monitor);
}

/** A keyboard action on the focused window. */
export async function act(core: CoreClient, action: string): Promise<void> {
    const win = global.display.focus_window;
    if (!tileable(win)) return;
    const window = rectOf(win.get_frame_rect());
    const mem = memory.get(win);
    const previous = mem && near(window, mem.placed) ? mem.last : null;
    const p = await core.api.tilesPlace({
        action, area: null, window, monitors: workAreas(win), monitor: win.get_monitor(),
        pre_snap: mem?.pre ?? null, previous,
    });
    if (p && alive(win)) place(win, p, window);
}

/** A window Tiles placed that still sits there: its pre-snap size (drag-away restores it). */
export function snappedPre(win: Meta.Window): TileRect | null {
    const mem = memory.get(win);
    return mem && near(rectOf(win.get_frame_rect()), mem.placed) ? mem.pre : null;
}

export function forget(win: Meta.Window): void {
    memory.delete(win);
}

/** The pre-snap size of a window Tiles moved (for drag snaps). */
export function preSnap(win: Meta.Window): TileRect | null {
    return memory.get(win)?.pre ?? null;
}
