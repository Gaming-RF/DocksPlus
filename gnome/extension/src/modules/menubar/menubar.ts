// MenuBar module: creates the enabled top-bar items (catalog/menubar.toml); phase 1 has Timers only.

import { CoreClient } from '../../core-client.js';
import { TimersItem } from './items/timers.js';

export class MenuBarModule {
    private readonly items: { destroy(): void }[] = [];

    constructor(core: CoreClient) {
        this.items.push(new TimersItem(core));
    }

    destroy(): void {
        this.items.splice(0).forEach(i => i.destroy());
    }
}
