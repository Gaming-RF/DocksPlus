// Menu rows shared by the system items: label/value rows, level-bar rows and a top-processes list.

import St from 'gi://St';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import { Proc } from '../../gen/api.js';
import { bytes } from '../../units.js';
import { Levels } from './graph.js';

type Section = PopupMenu.PopupMenu | PopupMenu.PopupMenuSection;

/** "Label ........ value" (value in tabular figures). */
export class InfoRow {
    readonly item: PopupMenu.PopupBaseMenuItem;
    private readonly key: St.Label;
    private readonly value: St.Label;

    constructor(section: Section, label: string) {
        this.item = new PopupMenu.PopupBaseMenuItem({ reactive: false });
        this.key = new St.Label({ text: label, x_expand: true });
        this.value = new St.Label({ text: '…', style_class: 'dp-figure' });
        this.item.add_child(this.key);
        this.item.add_child(this.value);
        section.addMenuItem(this.item);
    }

    set(value: string, label?: string): void {
        this.value.text = value;
        if (label !== undefined) this.key.text = label;
    }
}

/** Caption above a horizontal level bar (0–1). */
export class BarRow {
    readonly item: PopupMenu.PopupBaseMenuItem;
    private readonly caption: St.Label;
    private readonly level = new Levels(false, 220, 6);

    constructor(section: Section) {
        this.item = new PopupMenu.PopupBaseMenuItem({ reactive: false });
        const box = new St.BoxLayout({ vertical: true, x_expand: true, style_class: 'dp-bar-row' });
        this.caption = new St.Label({ text: '…' });
        box.add_child(this.caption);
        box.add_child(this.level.actor);
        this.item.add_child(box);
        section.addMenuItem(this.item);
    }

    set(caption: string, fill: number): void {
        this.caption.text = caption;
        this.level.set([fill]);
    }
}

/** Heading + five reused rows: name and CPU % or memory. */
export class ProcList {
    private readonly rows: InfoRow[] = [];

    constructor(section: Section, title: string, private readonly byCpu: boolean) {
        section.addMenuItem(new PopupMenu.PopupSeparatorMenuItem(title));
        for (let i = 0; i < 5; i++) this.rows.push(new InfoRow(section, ''));
        this.set([]);
    }

    set(list: Proc[]): void {
        this.rows.forEach((row, i) => {
            const p = list[i];
            row.item.visible = !!p || i === 0;
            if (p) row.set(this.byCpu ? `${p.cpu.toFixed(1)}%` : bytes(p.memory_bytes), p.name);
            else if (i === 0) row.set('', '…');
        });
    }
}
