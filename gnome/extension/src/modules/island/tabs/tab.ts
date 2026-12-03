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
    /** Close the panel or card (after an action that leaves it, like opening a file). */
    close(): void;
}

/** Collects unsubscribe functions and GLib sources; call `clear()` in destroy(). */
export class Subs {
    private readonly offs: (() => void)[] = [];
    private alive = true;
    add(off: () => void): void {
        this.offs.push(off);
    }
    /** Wraps a reply handler so it does nothing once the tab is gone (replies can land after destroy). */
    guard<T>(f: (v: T) => void): (v: T) => void {
        return v => {
            if (this.alive) f(v);
        };
    }
    clear(): void {
        this.alive = false;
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

/** Vertical list in a scroll view that fills the tab body. */
export function scrollList(style = 'dp-island-list'): { scroll: St.ScrollView; list: St.BoxLayout } {
    const list = new St.BoxLayout({ vertical: true, style_class: style, x_expand: true });
    const scroll = new St.ScrollView({ hscrollbar_policy: St.PolicyType.NEVER, x_expand: true, y_expand: true, child: list });
    return { scroll, list };
}

/** Small round button with text (St.Button with the chip look). */
export function chip(text: string, onClick: () => void): St.Button {
    const b = new St.Button({ label: text, style_class: 'dp-island-chip', can_focus: false });
    b.connect('clicked', () => onClick());
    return b;
}
