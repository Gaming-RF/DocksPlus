// MenuBar "disk" item: free space on / in the bar; every drive and read/write speed in the menu.

import St from 'gi://St';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { CoreClient } from '../../../core-client.js';
import { DiskSample } from '../../../gen/api.js';
import { bytes, rate, share, short } from '../../../units.js';
import { BarRow, InfoRow } from '../menu-rows.js';
import { StatItem } from '../stat-item.js';

export class DiskItem extends StatItem {
    private readonly label = new St.Label({ text: '…', style_class: 'dp-stat-label', y_align: 2 });
    private readonly volumes = new PopupMenu.PopupMenuSection();
    private rows: BarRow[] = [];
    private readonly read: InfoRow;
    private readonly write: InfoRow;

    constructor(core: CoreClient, position: number) {
        super(core, { id: 'disk', icon: 'drive-harddisk-symbolic', watch: ['disk'] }, position);
        this.bar.add_child(this.label);
        this.menu.addMenuItem(this.volumes);
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.read = new InfoRow(this.menu, 'Read');
        this.write = new InfoRow(this.menu, 'Write');
        this.on('provider.disk', d => this.show(d));
        this.start();
    }

    private show(d: DiskSample): void {
        const root = d.volumes[0];
        this.label.text = root ? short(root.free_bytes) : '…';
        if (this.rows.length !== d.volumes.length) {
            this.volumes.removeAll();
            this.rows = d.volumes.map(() => new BarRow(this.volumes));
        }
        d.volumes.forEach((v, i) => {
            const used = share(v.total_bytes - v.free_bytes, v.total_bytes);
            this.rows[i].set(`${v.mount}  ${bytes(v.free_bytes)} free of ${bytes(v.total_bytes)}`, used / 100);
        });
        this.read.set(rate(d.read_bps));
        this.write.set(rate(d.write_bps));
    }
}
