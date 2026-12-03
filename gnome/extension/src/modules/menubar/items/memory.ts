// MenuBar "memory" item: used share in the bar; breakdown, swap, pressure and top processes in the menu.

import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { bytes, pct, share } from '../../../units.js';
import { BarRow, InfoRow, ProcList } from '../menu-rows.js';
import { StatItem } from '../stat-item.js';

export class MemoryItem extends StatItem {
    private readonly label = new St.Label({ text: '…', style_class: 'dp-stat-label', y_align: 2 });
    private readonly used: BarRow;
    private readonly available: InfoRow;
    private readonly swap: InfoRow;
    private readonly pressure: InfoRow;
    private readonly procs: ProcList;

    constructor(core: CoreClient, position: number) {
        super(core, { id: 'memory', icon: 'media-flash-symbolic', watch: ['memory'], menuWatch: ['processes'] }, position);
        this.bar.add_child(this.label);
        this.used = new BarRow(this.menu);
        this.available = new InfoRow(this.menu, 'Available');
        this.swap = new InfoRow(this.menu, 'Swap');
        this.pressure = new InfoRow(this.menu, 'Pressure (10 s)');
        this.procs = new ProcList(this.menu, 'Top processes', false);
        this.on('provider.memory', m => {
            const p = share(m.used_bytes, m.total_bytes);
            this.label.text = pct(p);
            this.used.set(`Used ${bytes(m.used_bytes)} of ${bytes(m.total_bytes)}`, p / 100);
            this.available.set(bytes(m.available_bytes));
            this.swap.item.visible = m.swap_total_bytes > 0;
            this.swap.set(`${bytes(m.swap_used_bytes)} of ${bytes(m.swap_total_bytes)}`);
            this.pressure.item.visible = m.pressure !== null;
            this.pressure.set(`${(m.pressure ?? 0).toFixed(1)}%`);
        });
        this.on('provider.processes', p => this.procs.set(p.top_memory));
        this.start();
    }

    protected onPresence(up: boolean): void {
        if (!up) this.label.text = '…';
    }
}
