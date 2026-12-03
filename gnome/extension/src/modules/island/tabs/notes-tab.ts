// Island Notes tab: recent notes + an editor saved as you type; takes the keyboard only when the text is clicked.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { CoreClient } from '../../../core-client.js';
import { Note } from '../../../gen/api.js';
import { Subs, Tab, TabHost, iconButton, label, logError } from './tab.js';

const SAVE_DELAY_MS = 400;
const SHOWN = 6;

function titleOf(n: Note): string {
    return n.body.split('\n').find(l => l.trim())?.replace(/^#+\s*/, '').trim() || 'Empty note';
}

export class NotesTab implements Tab {
    readonly actor = new St.BoxLayout({ style_class: 'dp-island-notes', x_expand: true });
    private readonly list = new St.BoxLayout({ vertical: true, style_class: 'dp-island-note-list' });
    private readonly editor = new St.Entry({ style_class: 'dp-island-note-editor', hint_text: 'Click to write…', can_focus: false, x_expand: true, y_expand: true });
    private readonly subs = new Subs();
    private notes: Note[] = [];
    private current: string | null = null;
    private saveId = 0;
    private loading = false;

    constructor(private readonly core: CoreClient, private readonly host: TabHost) {
        const text = this.editor.clutter_text;
        text.set_single_line_mode(false);
        text.set_activatable(false);
        text.set_line_wrap(true);
        // Keyboard only on a click in the text: never by hovering or opening the tab.
        text.connect('button-press-event', () => {
            host.takeKeyboard(text);
            return Clutter.EVENT_PROPAGATE;
        });
        text.connect('text-changed', () => this.saveSoon());

        const side = new St.BoxLayout({ vertical: true, style_class: 'dp-island-note-side' });
        const actions = new St.BoxLayout({ style_class: 'dp-island-presets' });
        actions.add_child(iconButton('list-add-symbolic', 'New note', () => this.create()));
        actions.add_child(iconButton('user-trash-symbolic', 'Delete note', () => this.remove()));
        side.add_child(actions);
        side.add_child(this.list);
        this.actor.add_child(side);
        this.actor.add_child(this.editor);

        this.subs.add(core.on('note.changed', n => this.put(n)));
        this.subs.add(core.on('note.removed', ({ id }) => {
            this.notes = this.notes.filter(n => n.id !== id);
            if (this.current === id) this.open(this.notes[0] ?? null);
            this.drawList();
        }));
        core.api.noteList().then(this.subs.guard(l => {
            this.notes = l;
            this.open(l[0] ?? null);
            this.drawList();
        })).catch(logError);
    }

    private put(n: Note): void {
        this.notes = [n, ...this.notes.filter(x => x.id !== n.id)].sort((a, b) => b.updated_at_ms - a.updated_at_ms);
        // Another surface edited the open note: take its text unless we have unsaved typing.
        if (n.id === this.current && !this.saveId && this.editor.text !== n.body) this.setText(n.body);
        this.drawList();
    }

    private open(n: Note | null): void {
        this.flush();
        this.current = n?.id ?? null;
        this.setText(n?.body ?? '');
        this.drawList();
    }

    private setText(t: string): void {
        this.loading = true;
        this.editor.text = t;
        this.loading = false;
    }

    private drawList(): void {
        this.list.destroy_all_children();
        for (const n of this.notes.slice(0, SHOWN)) {
            const b = new St.Button({ style_class: 'dp-island-note-item', can_focus: false, x_expand: true, child: label(titleOf(n), 'dp-island-note-title') });
            if (n.id === this.current) b.add_style_pseudo_class('checked');
            b.connect('clicked', () => this.open(n));
            this.list.add_child(b);
        }
        if (!this.notes.length) this.list.add_child(label('No notes yet', 'dp-island-muted'));
    }

    private create(): void {
        this.flush();
        this.core.api.noteCreate({ body: '' }).then(this.subs.guard(n => { this.put(n); this.open(n); })).catch(logError);
    }

    private remove(): void {
        const id = this.current;
        if (!id) return;
        this.cancelSave();
        this.core.api.noteDelete({ id }).catch(logError);
    }

    private saveSoon(): void {
        if (this.loading) return;
        this.cancelSave();
        this.saveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SAVE_DELAY_MS, () => {
            this.saveId = 0;
            this.save();
            return GLib.SOURCE_REMOVE;
        });
    }

    private save(): void {
        const body = this.editor.text;
        if (this.current) {
            this.core.api.noteUpdate({ id: this.current, body }).catch(logError);
        } else if (body.trim()) {
            // Typing with no note open makes one.
            this.core.api.noteCreate({ body }).then(this.subs.guard(n => { this.current = n.id; this.put(n); })).catch(logError);
        }
    }

    /** Save pending typing now (switching notes or closing). */
    private flush(): void {
        if (!this.saveId) return;
        this.cancelSave();
        this.save();
    }

    private cancelSave(): void {
        if (this.saveId) GLib.source_remove(this.saveId);
        this.saveId = 0;
    }

    destroy(): void {
        this.flush();
        this.subs.clear();
        this.host.releaseKeyboard();
        this.actor.destroy();
    }
}
