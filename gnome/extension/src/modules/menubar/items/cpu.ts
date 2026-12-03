// MenuBar "cpu" item: load figure + 1-minute graph in the bar; per-core bars and top processes in the menu.

import St from 'gi://St';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { CoreClient } from '../../../core-client.js';
import { pct } from '../../../units.js';
import { Levels, Sparkline } from '../graph.js';
import { InfoRow, ProcList } from '../menu-rows.js';
import { StatItem } from '../stat-item.js';

export class CpuItem extends StatItem {
    private readonly label = new St.Label({ text: '…', style_class: 'dp-stat-label', y_align: 2 });
    private readonly graph = new Sparkline(28);
    private readonly usage: InfoRow;
    private readonly load: InfoRow;
    private readonly cores = new Levels(true, 220, 36);
    private readonly procs: ProcList;

    constructor(core: CoreClient, position: number) {
        super(core, { id: 'cpu', icon: 'utilities-system-monitor-symbolic', watch: ['cpu'], menuWatch: ['processes'] }, position);
        this.bar.add_child(this.graph.actor);
        this.bar.add_child(this.label);
        this.usage = new InfoRow(this.menu, 'Usage');
        this.load = new InfoRow(this.menu, 'Load (1 min)');
        const coresItem = new PopupMenu.PopupBaseMenuItem({ reactive: false });
        coresItem.add_child(this.cores.actor);
        this.menu.addMenuItem(coresItem);
        this.procs = new ProcList(this.menu, 'Top processes', true);
        this.on('provider.cpu', s => {
            this.label.text = pct(s.usage);
            this.graph.push(s.usage / 100);
            this.usage.set(`${s.usage.toFixed(1)}%`);
            this.load.set(s.load1.toFixed(2));
            this.cores.set(s.cores.map(c => c / 100));
        });
        this.on('provider.processes', p => this.procs.set(p.top_cpu));
        this.start();
    }

    protected onPresence(up: boolean): void {
        if (!up) {
            this.label.text = '…';
            this.graph.clear();
        }
    }
}
