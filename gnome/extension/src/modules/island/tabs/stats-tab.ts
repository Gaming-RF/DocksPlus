// Island Stats tab: CPU, memory, disk and network at a glance (providers watched only while the tab is open).

import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { ICONS } from '../../../gen/catalog.js';
import { bytes, pct, rate, share } from '../../../units.js';
import { Subs, Tab, label, logError } from './tab.js';

const SURFACE = 'island.stats';
const PROVIDERS = ['cpu', 'memory', 'disk', 'net'];

class Stat {
    readonly actor = new St.BoxLayout({ vertical: true, style_class: 'dp-island-stat', x_expand: true });
    private readonly value = label('–', 'dp-island-stat-value');
    private readonly detail = label('', 'dp-island-stat-detail');

    constructor(icon: string, name: string) {
        const head = new St.BoxLayout({ style_class: 'dp-island-row' });
        head.add_child(new St.Icon({ icon_name: ICONS[icon], style_class: 'dp-island-row-icon' }));
        head.add_child(label(name, 'dp-island-stat-name'));
        this.actor.add_child(head);
        this.actor.add_child(this.value);
        this.actor.add_child(this.detail);
    }

    set(value: string, detail: string): void {
        this.value.text = value;
        this.detail.text = detail;
    }
}

export class StatsTab implements Tab {
    readonly actor = new St.BoxLayout({ style_class: 'dp-island-stats', x_expand: true });
    private readonly subs = new Subs();

    constructor(private readonly core: CoreClient) {
        const cpu = new Stat('cpu', 'CPU');
        const mem = new Stat('memory', 'Memory');
        const disk = new Stat('disk', 'Disk');
        const net = new Stat('net_speed', 'Network');
        [cpu, mem, disk, net].forEach(s => this.actor.add_child(s.actor));

        this.subs.add(core.on('provider.cpu', s => cpu.set(pct(s.usage), `load ${s.load1.toFixed(2)}`)));
        this.subs.add(core.on('provider.memory', s =>
            mem.set(pct(share(s.used_bytes, s.total_bytes)), `${bytes(s.used_bytes)} of ${bytes(s.total_bytes)}`)));
        this.subs.add(core.on('provider.disk', s => {
            const root = s.volumes[0];
            disk.set(root ? `${bytes(root.free_bytes)} free` : '–', `↓ ${rate(s.read_bps)}  ↑ ${rate(s.write_bps)}`);
        }));
        this.subs.add(core.on('provider.net', s => net.set(`↓ ${rate(s.rx_bps)}`, `↑ ${rate(s.tx_bps)}`)));
        for (const provider of PROVIDERS)
            core.api.providerWatch({ provider, surface: SURFACE, on: true }).catch(logError);
    }

    destroy(): void {
        this.subs.clear();
        // Dropping the surface stops all four watches at once.
        if (this.core.up) this.core.api.surfaceVisible({ surface: SURFACE, visible: false }).catch(() => {});
        this.actor.destroy();
    }
}
