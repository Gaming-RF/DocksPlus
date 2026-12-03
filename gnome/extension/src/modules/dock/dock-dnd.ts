// Dock drag and drop (GNOME): drag apps from the app grid onto the dock to pin, drag dock icons to reorder, drag off to unpin.
// Files from other apps can't be dropped on Shell actors on Wayland, so file drops stay with macOS and COSMIC.

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as DND from 'resource:///org/gnome/shell/ui/dnd.js';

/** What the row offers the drag code. */
export interface DropHost {
    readonly actor: St.Widget;
    readonly vertical: boolean;
    /** Where among the pinned apps a drop at row-local (x, y) lands (the dragged app itself not counted). */
    dropIndex(x: number, y: number, appId: string): number;
    pin(appId: string, index: number): void;
    unpin(appId: string): void;
    isPinned(appId: string): boolean;
    /** Shows (index >= 0) or hides (-1) the drop gap. */
    gap(index: number): void;
}

/** How far outside the dock (px) an icon must be dropped to come off it. */
const OFF_PX = 48;

type AppSource = { app?: Shell.App };

function appOf(source: unknown): Shell.App | null {
    const app = (source as AppSource | null)?.app;
    return app && typeof app.get_id === 'function' ? app : null;
}

/** Makes the row a drop target for anything carrying a Shell.App (app grid, search results, our icons). */
export function acceptApps(host: DropHost): void {
    (host.actor as unknown as { _delegate: object })._delegate = {
        handleDragOver(source: unknown, _actor: Clutter.Actor, x: number, y: number) {
            const app = appOf(source);
            if (!app) return DND.DragMotionResult.NO_DROP;
            host.gap(host.dropIndex(x, y, app.get_id()));
            return host.isPinned(app.get_id()) ? DND.DragMotionResult.MOVE_DROP : DND.DragMotionResult.COPY_DROP;
        },
        acceptDrop(source: unknown, _actor: Clutter.Actor, x: number, y: number) {
            const app = appOf(source);
            host.gap(-1);
            if (!app) return false;
            host.pin(app.get_id(), host.dropIndex(x, y, app.get_id()));
            return true;
        },
    };
    // Leaving the row mid-drag hides the gap.
    host.actor.connect('leave-event', () => host.gap(-1));
}

/** Lets a dock app icon be dragged: onto the row to move it, far off the dock to unpin it. */
export function dragApp(actor: St.Widget, app: Shell.App, size: number, host: DropHost): void {
    (actor as unknown as { _delegate: object })._delegate = {
        app,
        getDragActor: () => app.create_icon_texture(size),
        getDragActorSource: () => actor,
    };
    const drag = DND.makeDraggable(actor, { timeoutThreshold: 200 });
    drag.connect('drag-begin', () => { actor.set_opacity(90); return undefined; });
    drag.connect('drag-end', (_d: unknown, _time: number, accepted: boolean) => {
        actor.set_opacity(255);
        host.gap(-1);
        if (accepted || !host.isPinned(app.get_id())) return undefined;
        const [px, py] = global.get_pointer();
        const [x, y] = host.actor.get_transformed_position();
        const [w, h] = host.actor.get_transformed_size();
        const away = host.vertical
            ? px < x - OFF_PX || px > x + w + OFF_PX
            : py < y - OFF_PX || py > y + h + OFF_PX;
        if (away) host.unpin(app.get_id());
        return undefined;
    });
}
