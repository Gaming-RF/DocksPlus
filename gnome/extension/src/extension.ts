// Extension entry: connects to dockplusd and starts the enabled modules; disable() undoes everything.

import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

import { CoreClient } from './core-client.js';
import { MenuBarModule } from './modules/menubar/menubar.js';

export default class DockPlusExtension extends Extension {
    private core: CoreClient | null = null;
    private modules: { destroy(): void }[] = [];

    enable(): void {
        this.core = new CoreClient();
        this.core.start();
        this.modules = [new MenuBarModule(this.core)];
    }

    disable(): void {
        this.modules.splice(0).forEach(m => m.destroy());
        this.core?.stop();
        this.core = null;
    }
}
