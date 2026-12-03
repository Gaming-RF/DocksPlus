// Dock e2e self-test (DOCKPLUS_E2E_TABS only): builds every tool card once, and drops an app at the front of the dock.

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';

import { CoreClient } from '../../core-client.js';
import { DockState } from '../../gen/api.js';
import { DockRow } from './dock-row.js';
import { toolCards } from './tool-tiles.js';

type Delegate = { acceptDrop(source: unknown, actor: Clutter.Actor, x: number, y: number): boolean };

export function dockSelfTest(core: CoreClient, row: DockRow, s: DockState): void {
    let ok = 0;
    const cards = toolCards();
    for (const [id, build] of cards) {
        try {
            build(core, row.card).destroy();
            ok++;
        } catch (e) {
            console.error(`DockPlus dock: self-test card ${id} failed: ${e}`);
        }
    }
    console.log(`DockPlus dock: self-test built ${ok} of ${cards.length} cards`);
    // The same path a drop from the app grid takes: the row's delegate with a source carrying a Shell.App.
    // The last pinned app that is installed, else any installed app (a drop from the app grid).
    const sys = Shell.AppSystem.get_default();
    const pinned = s.items.filter(i => i.kind === 'app').map(i => sys.lookup_app(i.id)).filter(a => a !== null);
    const last = pinned.length > 1 ? pinned[pinned.length - 1] : sys.get_installed().map(i => sys.lookup_app(i.get_id() ?? '')).find(a => a) ?? null;
    if (!last) { console.error('DockPlus dock: self-test found no app to drop'); return; }
    const delegate = (row.actor as unknown as { _delegate: Delegate })._delegate;
    if (delegate.acceptDrop({ app: last }, row.actor, 0, 0))
        console.log(`DockPlus dock: self-test dropped ${last.get_id()} at the front`);
}
