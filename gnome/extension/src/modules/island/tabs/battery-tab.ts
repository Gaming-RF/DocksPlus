// Island Battery tab: level bar, state and time left / to full; says so plainly on machines without a battery.

import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { BatterySample } from '../../../gen/api.js';
import { ICONS } from '../../../gen/catalog.js';
import { duration } from '../island-format.js';
import { Subs, Tab, label, logError } from './tab.js';

const SURFACE = 'island.battery';
const STATES: Record<string, string> = {
    charging: 'Charging', discharging: 'On battery', full: 'Fully charged', not_charging: 'Plugged in, not charging', unknown: '',
};

export class BatteryTab implements Tab {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-battery', x_expand: true });
    private readonly big = label('…', 'dp-island-time');
    private readonly state = label('', 'dp-island-date');
    private readonly bar = new St.Widget({ style_class: 'dp-island-level dp-island-level-big', x_expand: true });
    private readonly fill = new St.Widget({ style_class: 'dp-island-level-fill' });
    private readonly icon = new St.Icon({ style_class: 'dp-island-row-icon', icon_name: ICONS.battery });
    private readonly subs = new Subs();

    constructor(private readonly core: CoreClient) {
        const top = new St.BoxLayout({ style_class: 'dp-island-row' });
        top.add_child(this.icon);
        top.add_child(this.big);
        this.bar.add_child(this.fill);
        this.actor.add_child(top);
        this.actor.add_child(this.bar);
        this.actor.add_child(this.state);
        this.subs.add(core.on('provider.battery', b => this.show(b)));
        core.api.providerWatch({ provider: 'battery', surface: SURFACE, on: true }).catch(logError);
    }

    private show(b: BatterySample): void {
        if (!b.present) {
            this.big.text = 'No battery';
            this.state.text = b.on_ac ? 'This computer runs on mains power' : '';
            this.bar.visible = false;
            return;
        }
        this.bar.visible = true;
        this.big.text = `${Math.round(b.percent)}%`;
        this.icon.icon_name = b.state === 'charging' ? ICONS.charging : ICONS.battery;
        const left = b.time_to_empty_s ? `${duration(b.time_to_empty_s)} left`
            : b.time_to_full_s ? `full in ${duration(b.time_to_full_s)}` : '';
        this.state.text = [STATES[b.state] ?? '', left].filter(s => s).join(' · ');
        const w = this.bar.width || 400;
        this.fill.width = Math.round(w * b.percent / 100);
    }

    destroy(): void {
        this.subs.clear();
        if (this.core.up) this.core.api.providerWatch({ provider: 'battery', surface: SURFACE, on: false }).catch(() => {});
        this.actor.destroy();
    }
}
