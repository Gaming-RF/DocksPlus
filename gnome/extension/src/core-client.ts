// D-Bus client for dockplusd (org.dockplus.Core1): typed Api, event fan-out, daemon (re)appearing.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import { Api, Events } from './gen/api.js';

const BUS = 'org.dockplus.Core1';
const PATH = '/org/dockplus/Core1';
const IFACE = 'org.dockplus.Core1';

type Listener = (payload: unknown) => void;

export class CoreClient {
    readonly api: Api;
    private readonly listeners = new Map<string, Set<Listener>>();
    private readonly presence = new Set<(up: boolean) => void>();
    private signalId = 0;
    private watchId = 0;
    up = false;

    constructor() {
        this.api = new Api((method, args) => this.call(method, args));
    }

    start(): void {
        this.signalId = Gio.DBus.session.signal_subscribe(
            BUS, IFACE, 'Event', PATH, null, Gio.DBusSignalFlags.NONE,
            (_conn, _sender, _path, _iface, _signal, params) => {
                const [topic, payload] = params.deepUnpack() as [string, string];
                this.dispatch(topic, payload);
            });
        // Calls auto-start the daemon through D-Bus activation; this only tracks it coming and going.
        this.watchId = Gio.bus_watch_name(
            Gio.BusType.SESSION, BUS, Gio.BusNameWatcherFlags.AUTO_START,
            () => this.setUp(true),
            () => this.setUp(false));
    }

    stop(): void {
        if (this.signalId) Gio.DBus.session.signal_unsubscribe(this.signalId);
        if (this.watchId) Gio.bus_unwatch_name(this.watchId);
        this.signalId = this.watchId = 0;
        this.listeners.clear();
        this.presence.clear();
    }

    /** Subscribe to one event topic; returns an unsubscribe function. */
    on<K extends keyof Events>(topic: K, fn: (payload: Events[K]) => void): () => void {
        let set = this.listeners.get(topic);
        if (!set) this.listeners.set(topic, (set = new Set()));
        set.add(fn as Listener);
        return () => set!.delete(fn as Listener);
    }

    /** Called with true when the daemon appears (also immediately if it is already up), false when it goes. */
    onPresence(fn: (up: boolean) => void): () => void {
        this.presence.add(fn);
        if (this.up) fn(true);
        return () => this.presence.delete(fn);
    }

    private setUp(up: boolean): void {
        this.up = up;
        for (const fn of this.presence) fn(up);
    }

    private dispatch(topic: string, payload: string): void {
        const set = this.listeners.get(topic);
        if (!set?.size) return;
        let value: unknown;
        try {
            value = JSON.parse(payload);
        } catch (e) {
            console.error(`DockPlus: bad payload for ${topic}: ${e}`);
            return;
        }
        for (const fn of set) fn(value);
    }

    /** Runs a command a core face handed over (WidgetAction); args are its JSON. */
    run(method: string, argsJson: string): Promise<unknown> {
        return this.call(method, JSON.parse(argsJson) as object);
    }

    private call(method: string, args: object): Promise<unknown> {
        return new Promise((resolve, reject) => {
            Gio.DBus.session.call(
                BUS, PATH, IFACE, 'Call',
                new GLib.Variant('(ss)', [method, JSON.stringify(args)]),
                new GLib.VariantType('(s)'), Gio.DBusCallFlags.NONE, 5000, null,
                (conn, res) => {
                    try {
                        const [reply] = conn!.call_finish(res).deepUnpack() as [string];
                        resolve(JSON.parse(reply));
                    } catch (e) {
                        reject(e);
                    }
                });
        });
    }
}
