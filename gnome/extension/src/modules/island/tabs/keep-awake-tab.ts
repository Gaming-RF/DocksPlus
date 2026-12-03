// Island Keep Awake tab: one big switch; while on, the daemon holds an idle + suspend inhibitor.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { AwakeState } from '../../../gen/api.js';
import { ICONS } from '../../../gen/catalog.js';
import { Subs, Tab, label, logError } from './tab.js';

export class KeepAwakeTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-awake', x_expand: true, y_align: Clutter.ActorAlign.CENTER });
    private readonly button: St.Button;
    private readonly title = label('', 'dp-island-media-title');
    private readonly detail = label('', 'dp-island-date');
    private readonly subs = new Subs();
    private on = false;

    constructor(private readonly core: CoreClient) {
        this.button = new St.Button({
            style_class: 'dp-island-awake-button', can_focus: false, accessible_name: 'Keep awake', x_align: Clutter.ActorAlign.CENTER,
            child: new St.Icon({ icon_name: ICONS.keep_awake, style_class: 'dp-island-awake-icon' }),
        });
        this.button.connect('clicked', () => core.api.awakeSet({ on: !this.on }).then(this.subs.guard(s => this.show(s))).catch(logError));
        this.title.x_align = this.detail.x_align = Clutter.ActorAlign.CENTER;
        this.actor.add_child(this.button);
        this.actor.add_child(this.title);
        this.actor.add_child(this.detail);
        this.subs.add(core.on('awake.state', s => this.show(s)));
        core.api.awakeState().then(this.subs.guard(s => this.show(s))).catch(logError);
        this.show({ on: false, since_ms: null });
    }

    private show(s: AwakeState): void {
        this.on = s.on;
        if (s.on) this.button.add_style_pseudo_class('checked');
        else this.button.remove_style_pseudo_class('checked');
        this.title.text = s.on ? 'Staying awake' : 'Keep Awake is off';
        const since = s.since_ms ? GLib.DateTime.new_from_unix_local(Math.floor(s.since_ms / 1000)).format('%H:%M') : null;
        this.detail.text = s.on ? `No sleep or screen blanking since ${since}. Click to turn off.` : 'Click to stop the screen blanking and the computer sleeping.';
    }

    destroy(): void {
        this.subs.clear();
        this.actor.destroy();
    }
}
