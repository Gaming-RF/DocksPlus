// Island AI Usage tab: tokens and replies today and in the last 5 hours per AI coding tool (read from local logs).

import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { AiTool } from '../../../gen/api.js';
import { age } from '../../clipboard/clip-rows.js';
import { Subs, Tab, label, logError, scrollList } from './tab.js';

const SURFACE = 'island.ai_usage';

/** 1_234_567 -> "1.2M"; 45_300 -> "45k". */
export function tokens(n: number): string {
    if (n >= 1e9) return `${(n / 1e9).toFixed(1)}B`;
    if (n >= 1e6) return `${(n / 1e6).toFixed(1)}M`;
    if (n >= 1e3) return `${Math.round(n / 1e3)}k`;
    return String(n);
}

export class AiUsageTab implements Tab {
    readonly actor: St.ScrollView;
    private readonly list: St.BoxLayout;
    private readonly subs = new Subs();

    constructor(private readonly core: CoreClient) {
        const { scroll, list } = scrollList('dp-island-ai');
        this.actor = scroll;
        this.list = list;
        this.list.add_child(label('Reading usage…', 'dp-island-muted'));
        this.subs.add(core.on('provider.ai_usage', s => this.show(s.tools)));
        core.api.providerWatch({ provider: 'ai_usage', surface: SURFACE, on: true }).catch(logError);
    }

    private show(tools: AiTool[]): void {
        this.list.destroy_all_children();
        const now = Date.now();
        for (const t of tools) {
            const box = new St.BoxLayout({ vertical: true, style_class: 'dp-island-ai-tool' });
            const head = new St.BoxLayout({ style_class: 'dp-island-row' });
            const name = label(t.name, 'dp-island-media-title');
            name.x_expand = true;
            head.add_child(name);
            head.add_child(label(t.last_used_ms ? `${age(t.last_used_ms, now)} ago`.replace('now ago', 'just now') : 'not used today', 'dp-island-row-detail'));
            box.add_child(head);
            box.add_child(label(`Today ${tokens(t.today_tokens)} tokens · ${t.today_messages} replies`, 'dp-island-row-title'));
            box.add_child(label(`Last 5 hours ${tokens(t.window_tokens)} tokens${t.model ? ` · ${t.model}` : ''}`, 'dp-island-date'));
            this.list.add_child(box);
        }
        if (!tools.length) this.list.add_child(label('No AI coding tools found (Claude Code and Codex logs are read)', 'dp-island-muted'));
    }

    destroy(): void {
        this.subs.clear();
        if (this.core.up) this.core.api.providerWatch({ provider: 'ai_usage', surface: SURFACE, on: false }).catch(() => {});
        this.actor.destroy();
    }
}
