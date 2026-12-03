// Island Devices tab: accessory batteries (mouse, keyboard, headset…) from the devices provider.

import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { DeviceBattery } from '../../../gen/api.js';
import { Subs, Tab, label, logError, scrollList } from './tab.js';

const SURFACE = 'island.devices';
const KIND_ICON: Record<string, string> = {
    mouse: 'input-mouse-symbolic', keyboard: 'input-keyboard-symbolic', headset: 'audio-headset-symbolic',
    headphones: 'audio-headphones-symbolic', speaker: 'audio-speakers-symbolic', phone: 'phone-symbolic',
    tablet: 'input-tablet-symbolic', gamepad: 'input-gaming-symbolic', pen: 'input-tablet-symbolic',
};

export class DevicesTab implements Tab {
    readonly actor: St.ScrollView;
    private readonly list: St.BoxLayout;
    private readonly subs = new Subs();

    constructor(private readonly core: CoreClient) {
        const { scroll, list } = scrollList();
        this.actor = scroll;
        this.list = list;
        this.list.add_child(label('Looking for devices…', 'dp-island-muted'));
        this.subs.add(core.on('provider.devices', s => this.show(s.devices)));
        core.api.providerWatch({ provider: 'devices', surface: SURFACE, on: true }).catch(logError);
    }

    private show(devices: DeviceBattery[]): void {
        this.list.destroy_all_children();
        for (const d of devices) {
            const row = new St.BoxLayout({ style_class: 'dp-island-row' });
            row.add_child(new St.Icon({ icon_name: KIND_ICON[d.kind] ?? 'battery-symbolic', style_class: 'dp-island-row-icon' }));
            const name = label(d.name, 'dp-island-row-title');
            name.x_expand = true;
            name.clutter_text.ellipsize = 3;
            row.add_child(name);
            const bar = new St.Widget({ style_class: 'dp-island-level' });
            bar.add_child(new St.Widget({ style_class: 'dp-island-level-fill', width: Math.round(80 * d.percent / 100) }));
            row.add_child(bar);
            row.add_child(label(`${Math.round(d.percent)}%${d.charging ? ' ⚡' : ''}`, 'dp-island-row-detail'));
            this.list.add_child(row);
        }
        if (!devices.length)
            this.list.add_child(label('No accessories with a battery are connected', 'dp-island-muted'));
    }

    destroy(): void {
        this.subs.clear();
        if (this.core.up) this.core.api.providerWatch({ provider: 'devices', surface: SURFACE, on: false }).catch(() => {});
        this.actor.destroy();
    }
}
