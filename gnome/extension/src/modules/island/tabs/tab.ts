// Island tab contract: one actor, built when the tab opens and destroyed when it closes (listeners go with it).

import Clutter from 'gi://Clutter';
import St from 'gi://St';

export interface Tab {
    readonly actor: St.Widget;
    destroy(): void;
}

export interface TabHost {
    /** A text field was clicked: let it have the keyboard (no-op for tabs without focus in the catalog). */
    takeKeyboard(field: Clutter.Actor): void;
    releaseKeyboard(): void;
}

/** Collects unsubscribe functions and GLib sources; call `clear()` in destroy(). */
export class Subs {
    private readonly offs: (() => void)[] = [];
    add(off: () => void): void {
        this.offs.push(off);
    }
    clear(): void {
        this.offs.splice(0).forEach(off => off());
    }
}

export function logError(e: unknown): void {
    console.error(`DockPlus island: ${e}`);
}

export function label(text: string, style: string): St.Label {
    return new St.Label({ text, style_class: style, y_align: Clutter.ActorAlign.CENTER });
}

/** Round icon button that never takes focus. */
export function iconButton(icon: string, name: string, onClick: () => void): St.Button {
    const b = new St.Button({
        style_class: 'dp-island-button', can_focus: false, accessible_name: name,
        child: new St.Icon({ icon_name: icon, style_class: 'dp-island-button-icon' }),
    });
    b.connect('clicked', () => onClick());
    return b;
}
