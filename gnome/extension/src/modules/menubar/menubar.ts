// MenuBar module: shows the items the core lists (menubar.items, catalog/menubar.toml ids) in that order; rebuilds on change.

import { CoreClient } from '../../core-client.js';
import { CpuItem } from './items/cpu.js';
import { DiskItem } from './items/disk.js';
import { MemoryItem } from './items/memory.js';
import { NetworkItem } from './items/network.js';
import { OverviewItem } from './items/overview.js';
import { TimersItem } from './items/timers.js';

type Item = { destroy(): void };

/** Items built so far; other catalog ids are skipped until their phase. */
const BUILDERS: Record<string, (core: CoreClient, position: number) => Item> = {
    overview: (c, p) => new OverviewItem(c, p),
    cpu: (c, p) => new CpuItem(c, p),
    memory: (c, p) => new MemoryItem(c, p),
    disk: (c, p) => new DiskItem(c, p),
    network: (c, p) => new NetworkItem(c, p),
    timers: (c, p) => new TimersItem(c, p),
};

export class MenuBarModule {
    private items: Item[] = [];
    private ids = '';
    private readonly offs: (() => void)[] = [];

    constructor(private readonly core: CoreClient) {
        this.offs.push(
            core.on('menubar.items', ({ items }) => this.build(items)),
            core.onPresence(up => {
                if (up) core.api.menubarItems().then(ids => this.build(ids)).catch(logError);
            }),
        );
        if (!core.up) this.build(['timers']); // shows "core is not running" until the daemon answers
    }

    private build(ids: string[]): void {
        const known = ids.filter(id => id in BUILDERS);
        if (known.join() === this.ids) return;
        this.clear();
        this.ids = known.join();
        // The panel's right box fills right to left from position 0: add in order at increasing positions.
        this.items = known.map((id, i) => BUILDERS[id](this.core, i));
    }

    private clear(): void {
        this.items.splice(0).forEach(i => i.destroy());
        this.ids = '';
    }

    destroy(): void {
        this.offs.splice(0).forEach(off => off());
        this.clear();
    }
}

function logError(e: unknown): void {
    console.error(`DockPlus menubar: ${e}`);
}
