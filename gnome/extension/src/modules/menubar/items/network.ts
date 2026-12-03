// MenuBar "network" item: down/up speed in the bar; each physical interface in the menu.

import St from 'gi://St';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { CoreClient } from '../../../core-client.js';
import { NetSample } from '../../../gen/api.js';
import { rate, short } from '../../../units.js';
import { InfoRow } from '../menu-rows.js';
import { StatItem } from '../stat-item.js';

export class NetworkItem extends StatItem {
    private readonly label = new St.Label({ text: '…', style_class: 'dp-stat-label dp-net-label', y_align: 2 });
    private readonly ifaces = new PopupMenu.PopupMenuSection();
    private rows = new Map<string, InfoRow>();

    constructor(core: CoreClient, position: number) {
        super(core, { id: 'network', icon: 'network-transmit-receive-symbolic', watch: ['net'] }, position);
        this.bar.add_child(this.label);
        this.menu.addMenuItem(this.ifaces);
        this.on('provider.net', n => this.show(n));
        this.start();
    }

    private show(n: NetSample): void {
        this.label.text = `↓${short(n.rx_bps)} ↑${short(n.tx_bps)}`;
        const names = n.interfaces.map(i => i.name).join();
        if ([...this.rows.keys()].join() !== names) {
            this.ifaces.removeAll();
            this.rows = new Map(n.interfaces.map(i => [i.name, new InfoRow(this.ifaces, i.name)]));
        }
        for (const i of n.interfaces)
            this.rows.get(i.name)?.set(`↓ ${rate(i.rx_bps)}  ↑ ${rate(i.tx_bps)}`);
    }
}
