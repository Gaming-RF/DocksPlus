// Island Terminal and Mirror tabs: one button that opens the popup window under the island (closing the panel).

import Clutter from 'gi://Clutter';
import St from 'gi://St';

import { ICONS } from '../../../gen/catalog.js';
import { togglePopup } from '../popup-window.js';
import { Tab, TabHost, label } from './tab.js';

const TEXT = {
    terminal: { button: 'Open terminal', about: 'Your shell in a window under the island. Ctrl+Shift+W or exit closes it.', icon: 'terminal' },
    mirror: { button: 'Open mirror', about: 'The camera in a window under the island; it is on only while the window is open. Esc closes it.', icon: 'mirror' },
};

export class PopupTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-awake', x_expand: true, y_align: Clutter.ActorAlign.CENTER });

    constructor(mode: 'terminal' | 'mirror', host: TabHost) {
        const t = TEXT[mode];
        const b = new St.Button({
            style_class: 'dp-island-awake-button', can_focus: false, accessible_name: t.button, x_align: Clutter.ActorAlign.CENTER,
            child: new St.Icon({ icon_name: ICONS[t.icon], style_class: 'dp-island-awake-icon' }),
        });
        b.connect('clicked', () => {
            host.close();
            togglePopup(mode);
        });
        const name = label(t.button, 'dp-island-media-title');
        const about = label(t.about, 'dp-island-date');
        name.x_align = about.x_align = Clutter.ActorAlign.CENTER;
        this.actor.add_child(b);
        this.actor.add_child(name);
        this.actor.add_child(about);
    }

    destroy(): void {
        this.actor.destroy();
    }
}
