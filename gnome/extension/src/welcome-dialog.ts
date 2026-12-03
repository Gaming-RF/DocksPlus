// First run: a welcome dialog to pick a persona preset (or keep the defaults); shown once, never on the lock screen.

import St from 'gi://St';
import { gettext as _ } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as ModalDialog from 'resource:///org/gnome/shell/ui/modalDialog.js';

import { CoreClient } from './core-client.js';
import { PresetState } from './gen/api.js';

/** The preset names and blurbs come from catalog/presets (English for now; po/ covers this dialog's own words). */
export class WelcomeDialog {
    private dialog: ModalDialog.ModalDialog | null = null;

    private readonly off: () => void;

    constructor(private readonly core: CoreClient) {
        // Chosen elsewhere (CLI, another shell): close.
        this.off = core.on('preset.state', s => { if (!s.first_run) this.close(); });
    }

    /** Opens if the core says first run; safe to call on every reconnect. */
    maybeOpen(): void {
        if (this.dialog || Main.sessionMode.isLocked) return;
        this.core.api.presetState()
            .then(s => { if (s.first_run && !this.dialog && !Main.sessionMode.isLocked) this.open(s); })
            .catch(e => console.error(`DockPlus welcome: ${e}`));
    }

    private open(s: PresetState): void {
        const d = (this.dialog = new ModalDialog.ModalDialog({ styleClass: 'dp-welcome' }));
        const title = new St.Label({ text: _('Welcome to DockPlus'), style_class: 'dp-welcome-title' });
        const sub = new St.Label({ text: _('Pick a starting setup. You can change everything later.'), style_class: 'dp-welcome-sub' });
        d.contentLayout.add_child(title);
        d.contentLayout.add_child(sub);
        const grid = new St.BoxLayout({ vertical: true, style_class: 'dp-welcome-list' });
        for (const p of s.presets) {
            const box = new St.BoxLayout({ vertical: true });
            box.add_child(new St.Label({ text: p.name, style_class: 'dp-welcome-name' }));
            box.add_child(new St.Label({ text: p.blurb, style_class: 'dp-welcome-blurb' }));
            const b = new St.Button({ child: box, style_class: 'dp-welcome-choice', can_focus: true, x_expand: true, accessible_name: `${p.name}: ${p.blurb}` });
            b.connect('clicked', () => this.choose(p.id));
            grid.add_child(b);
        }
        d.contentLayout.add_child(grid);
        d.setButtons([{ label: _('Keep Defaults'), action: () => this.choose('keep'), key: 0xff1b /* Escape */ }]);
        d.connect('closed', () => { this.dialog = null; });
        d.open();
    }

    private choose(id: string): void {
        this.core.api.presetApply({ id }).catch(e => console.error(`DockPlus preset: ${e}`));
        this.close();
    }

    close(): void {
        this.dialog?.close();
        this.dialog = null;
    }

    destroy(): void {
        this.off();
        this.close();
    }
}
