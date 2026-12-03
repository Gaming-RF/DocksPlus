// Tiles module: 42 window actions on Ctrl+Alt shortcuts, edge/corner drag snaps and saved layouts; GNOME's own tiling comes back on disable.

import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../core-client.js';
import { TILES_ACTIONS } from '../../gen/catalog.js';
import { watchLayouts } from './tiles-layouts.js';
import { TilesSnap } from './tiles-snap.js';
import { Saved, giveBack, takeOver } from './tiles-system.js';
import { act, logError } from './tiles-window.js';

export class TilesModule {
    private readonly snap: TilesSnap;
    private readonly offs: (() => void)[] = [];
    private readonly bound: string[] = [];
    private snapOn = true;
    private readonly saved: Saved | null;

    constructor(private readonly core: CoreClient, private readonly settings: Gio.Settings) {
        this.saved = takeOver(settings);
        for (const a of TILES_ACTIONS) {
            const r = Main.wm.addKeybinding(a.setting, settings, Meta.KeyBindingFlags.NONE, Shell.ActionMode.NORMAL,
                () => { act(core, a.id).catch(logError); });
            if (r === Meta.KeyBindingAction.NONE && settings.get_strv(a.setting).length)
                console.warn(`DockPlus tiles: ${a.setting} is taken by something else`);
            this.bound.push(a.setting);
        }
        this.snap = new TilesSnap(core, () => this.snapOn);
        this.offs.push(
            ...watchLayouts(core),
            core.on('tiles.state', s => { this.snapOn = s.snap; }),
            core.onPresence(up => {
                if (up) core.api.tilesState().then(s => { this.snapOn = s.snap; }).catch(logError);
            }),
        );
    }

    destroy(): void {
        this.offs.splice(0).forEach(off => off());
        this.bound.splice(0).forEach(k => Main.wm.removeKeybinding(k));
        this.snap.destroy();
        giveBack(this.settings, this.saved);
    }
}
