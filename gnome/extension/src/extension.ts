// Extension entry: connects to dockplusd and runs the modules the core reports as on; on the lock screen only Unlock runs; disable() undoes everything.

import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from './core-client.js';
import { ClipboardModule } from './modules/clipboard/clipboard.js';
import { DockModule } from './modules/dock/dock.js';
import { IslandModule } from './modules/island/island.js';
import { MenuBarModule } from './modules/menubar/menubar.js';
import { TilesModule } from './modules/tiles/tiles.js';
import { UnlockModule } from './modules/unlock/unlock.js';
import { WelcomeDialog } from './welcome-dialog.js';
import { WidgetsModule } from './modules/widgets/widgets.js';

type Module = { destroy(): void };

/** Modules built so far, by catalog/modules.toml id. */
const MODULES: Record<string, (core: CoreClient, ext: Extension) => Module> = {
    menubar: core => new MenuBarModule(core),
    clipboard: (core, ext) => new ClipboardModule(core, ext.getSettings()),
    island: core => new IslandModule(core),
    dock: core => new DockModule(core),
    widgets: core => new WidgetsModule(core),
    tiles: (core, ext) => new TilesModule(core, ext.getSettings('org.gnome.shell.extensions.dockplus.tiles')),
    unlock: core => new UnlockModule(core),
};

/** The only module allowed while the screen is locked (session mode unlock-dialog). */
const LOCKED_OK = new Set(['unlock']);

export default class DockPlusExtension extends Extension {
    private core: CoreClient | null = null;
    private readonly running = new Map<string, Module>();
    private offs: (() => void)[] = [];
    private modeId = 0;
    private welcome: WelcomeDialog | null = null;
    /** Last on/off the core reported, so modules come back after unlocking. */
    private readonly wanted = new Map<string, boolean>();

    enable(): void {
        this.modeId = Main.sessionMode.connect('updated', () => this.applyMode());
        const core = (this.core = new CoreClient());
        this.welcome = new WelcomeDialog(core);
        core.start();
        // Menu bar first, before the core answers, so the Timers item can say the core is missing.
        this.set('menubar', true);
        this.offs = [
            core.on('module.changed', m => this.set(m.id, m.on)),
            core.onPresence(up => {
                if (!up) return;
                this.welcome?.maybeOpen();
                core.api.moduleList()
                    .then(list => list.forEach(m => this.set(m.id, m.on)))
                    .catch(e => console.error(`DockPlus: module list: ${e}`));
            }),
        ];
    }

    disable(): void {
        if (this.modeId) Main.sessionMode.disconnect(this.modeId);
        this.modeId = 0;
        this.wanted.clear();
        this.offs.splice(0).forEach(off => off());
        this.welcome?.destroy();
        this.welcome = null;
        for (const m of this.running.values()) m.destroy();
        this.running.clear();
        this.core?.stop();
        this.core = null;
    }

    /** Locked: stop everything but Unlock (nothing of the desktop shows over the lock screen). Unlocked: restore. */
    private applyMode(): void {
        for (const [id, on] of this.wanted) this.set(id, on);
    }

    private set(id: string, wantOn: boolean): void {
        this.wanted.set(id, wantOn);
        const on = wantOn && (!Main.sessionMode.isLocked || LOCKED_OK.has(id));
        const build = MODULES[id];
        if (!build || !this.core) return;
        const cur = this.running.get(id);
        if (on && !cur) this.running.set(id, build(this.core, this));
        if (!on && cur) {
            cur.destroy();
            this.running.delete(id);
        }
    }
}
