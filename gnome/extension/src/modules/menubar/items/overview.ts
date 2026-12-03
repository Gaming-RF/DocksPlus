// MenuBar "overview" item: CPU, memory and disk as three small bars in the bar; a summary in the menu.

import { CoreClient } from '../../../core-client.js';
import { bytes, share } from '../../../units.js';
import { Levels } from '../graph.js';
import { BarRow } from '../menu-rows.js';
import { StatItem } from '../stat-item.js';

export class OverviewItem extends StatItem {
    private readonly levels = new Levels(false, 18, 0);
    private readonly values = [0, 0, 0];
    private readonly cpu: BarRow;
    private readonly mem: BarRow;
    private readonly disk: BarRow;

    constructor(core: CoreClient, position: number) {
        super(core, { id: 'overview', icon: 'view-grid-symbolic', watch: ['cpu', 'memory', 'disk'] }, position);
        this.bar.add_child(this.levels.actor);
        this.cpu = new BarRow(this.menu);
        this.mem = new BarRow(this.menu);
        this.disk = new BarRow(this.menu);
        this.on('provider.cpu', s => {
            this.cpu.set(`CPU ${s.usage.toFixed(0)}%`, s.usage / 100);
            this.update(0, s.usage);
        });
        this.on('provider.memory', m => {
            const p = share(m.used_bytes, m.total_bytes);
            this.mem.set(`Memory ${bytes(m.used_bytes)} of ${bytes(m.total_bytes)}`, p / 100);
            this.update(1, p);
        });
        this.on('provider.disk', d => {
            const v = d.volumes[0];
            if (!v) return;
            const p = share(v.total_bytes - v.free_bytes, v.total_bytes);
            this.disk.set(`Disk ${bytes(v.free_bytes)} free on ${v.mount}`, p / 100);
            this.update(2, p);
        });
        this.start();
    }

    private update(i: number, percent: number): void {
        this.values[i] = percent / 100;
        this.levels.set(this.values);
    }
}
