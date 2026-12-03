// Island Color Picker tab: pick any pixel on screen (copied as #rrggbb), plus the shared recent colours.

import Clutter from 'gi://Clutter';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { ICONS } from '../../../gen/catalog.js';
import { ColourPick, luma } from '../colour-pick.js';
import { Subs, Tab, TabHost, label, logError } from './tab.js';

const CB = St.ClipboardType.CLIPBOARD;
let picker: ColourPick | null = null;

/** Shared by the tab and anything else that picks; lives until the extension stops (see stopPicker). */
export function startPicking(core: CoreClient): void {
    picker ??= new ColourPick();
    picker.start(hex => {
        if (!hex) return;
        St.Clipboard.get_default().set_text(CB, hex);
        core.api.colourAdd({ hex }).catch(logError);
    });
}

export function stopPicker(): void {
    picker?.stop();
    picker = null;
}

export class ColourPickerTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-colours', x_expand: true });
    private readonly grid = new St.BoxLayout({ style_class: 'dp-island-swatches' });
    private readonly subs = new Subs();

    constructor(private readonly core: CoreClient, private readonly host: TabHost) {
        const top = new St.BoxLayout({ style_class: 'dp-island-row' });
        const pick = new St.Button({
            style_class: 'dp-island-chip', can_focus: false, accessible_name: 'Pick a colour from the screen',
            child: new St.BoxLayout({ style_class: 'dp-island-row' }),
        });
        (pick.child as St.BoxLayout).add_child(new St.Icon({ icon_name: ICONS.colour, style_class: 'dp-island-button-icon' }));
        (pick.child as St.BoxLayout).add_child(label('Pick from screen', ''));
        pick.connect('clicked', () => {
            this.host.close();
            startPicking(this.core);
        });
        top.add_child(pick);
        top.add_child(label('The colour is copied as #rrggbb', 'dp-island-muted'));
        this.actor.add_child(top);
        this.actor.add_child(label('Recent', 'dp-island-tab-name'));
        this.actor.add_child(this.grid);
        this.subs.add(core.on('colour.recent', ({ colours }) => this.show(colours)));
        core.api.colourRecent().then(this.subs.guard(c => this.show(c))).catch(logError);
    }

    private show(colours: string[]): void {
        this.grid.destroy_all_children();
        for (const c of colours) {
            const b = new St.Button({
                style_class: 'dp-island-swatch', can_focus: false, accessible_name: `Copy ${c}`,
                style: `background-color: ${c}; color: ${luma(c) > 140 ? '#000' : '#fff'};`, label: c,
                y_align: Clutter.ActorAlign.START,
            });
            b.connect('clicked', () => {
                St.Clipboard.get_default().set_text(CB, c);
                this.core.api.colourAdd({ hex: c }).catch(logError);
            });
            this.grid.add_child(b);
        }
        if (!colours.length) this.grid.add_child(label('Colours you pick show here', 'dp-island-muted'));
    }

    destroy(): void {
        this.subs.clear();
        this.actor.destroy();
    }
}
