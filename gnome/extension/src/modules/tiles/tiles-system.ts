// Tiles system settings: mutter edge tiling off, right-button resize on (Super+right-drag), clashing shortcuts freed; all put back on disable or after a crash.

import Gio from 'gi://Gio';

import { TILES_ACTIONS } from '../../gen/catalog.js';
import { logError } from './tiles-window.js';

const SAVED = 'saved-system';
/** Schemas whose shortcuts may clash with Tiles (Ctrl+Alt+arrows switch workspaces by default). */
const KEY_SCHEMAS = ['org.gnome.desktop.wm.keybindings', 'org.gnome.mutter.keybindings'];

export interface Saved { edge_tiling: boolean; right_resize?: boolean; keys: Record<string, Record<string, string[]>> }

const WM = 'org.gnome.desktop.wm.preferences';

/** "<Primary><Alt>Left" and "<Alt><Control>left" are the same shortcut. */
export function norm(accel: string): string {
    const mods = [...accel.matchAll(/<([^>]+)>/g)].map(m => m[1].toLowerCase().replace(/^(primary|ctrl)$/, 'control')).sort();
    return `${mods.map(m => `<${m}>`).join('')}${accel.replace(/<[^>]+>/g, '').toLowerCase()}`;
}

function ours(tiles: Gio.Settings): Set<string> {
    return new Set(TILES_ACTIONS.flatMap(a => tiles.get_strv(a.setting)).map(norm));
}

/**
 * Applies Tiles' system changes; the originals are written to our own settings first, so a crash keeps them.
 * Returns the originals so giveBack() can use them without reading the setting back.
 */
export function takeOver(tiles: Gio.Settings): Saved | null {
    try {
        const mutter = new Gio.Settings({ schema_id: 'org.gnome.mutter' });
        const mine = ours(tiles);
        let saved: Saved | null = null;
        try { saved = JSON.parse(tiles.get_string(SAVED)) as Saved; } catch { saved = null; }
        if (!saved) {
            saved = { edge_tiling: mutter.get_boolean('edge-tiling'), right_resize: new Gio.Settings({ schema_id: WM }).get_boolean('resize-with-right-button'), keys: {} };
            for (const id of KEY_SCHEMAS) {
                const s = new Gio.Settings({ schema_id: id });
                for (const key of s.settings_schema.list_keys()) {
                    if (s.settings_schema.get_key(key).get_value_type().dup_string() !== 'as') continue;
                    const v = s.get_strv(key);
                    if (v.some(a => mine.has(norm(a)))) (saved.keys[id] ??= {})[key] = v;
                }
            }
            tiles.set_string(SAVED, JSON.stringify(saved));
        }
        mutter.set_boolean('edge-tiling', false);
        // GNOME moves with Super+drag already; Super+right-drag resizes from the nearest corner.
        new Gio.Settings({ schema_id: WM }).set_boolean('resize-with-right-button', true);
        for (const [id, keys] of Object.entries(saved.keys)) {
            const s = new Gio.Settings({ schema_id: id });
            for (const [key, v] of Object.entries(keys)) s.set_strv(key, v.filter(a => !mine.has(norm(a))));
        }
        return saved;
    } catch (e) {
        logError(e);
        return null;
    }
}

/** Puts back exactly what takeOver changed: `known` from this run, else the copy in settings (after a crash). */
export function giveBack(tiles: Gio.Settings, known: Saved | null = null): void {
    try {
        const saved = known ?? JSON.parse(tiles.get_string(SAVED) || 'null') as Saved | null;
        if (!saved) return;
        new Gio.Settings({ schema_id: 'org.gnome.mutter' }).set_boolean('edge-tiling', saved.edge_tiling);
        if (saved.right_resize !== undefined) new Gio.Settings({ schema_id: WM }).set_boolean('resize-with-right-button', saved.right_resize);
        for (const [id, keys] of Object.entries(saved.keys)) {
            const s = new Gio.Settings({ schema_id: id });
            for (const [key, v] of Object.entries(keys)) s.set_strv(key, v);
        }
        tiles.set_string(SAVED, '');
    } catch (e) {
        logError(e);
    }
}
