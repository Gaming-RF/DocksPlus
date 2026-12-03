// System little signs: mic / camera / screen-recording dots (while in use), connection lost and back, Do Not Disturb changes.

import Gio from 'gi://Gio';
import Gvc from 'gi://Gvc';
import Meta from 'gi://Meta';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Volume from 'resource:///org/gnome/shell/ui/status/volume.js';

import { Compact } from './compact.js';

/** Recording apps that only show levels (the volume control itself): not "in use". */
const LEVEL_METERS = ['org.gnome.VolumeControl', 'org.PulseAudio.pavucontrol', 'org.gnome.Settings'];

type Handle = Meta.RemoteAccessHandle & { is_recording?: boolean };

export class SystemSigns {
    private on = new Set<string>();
    private readonly offs: (() => void)[] = [];
    private readonly handles = new Set<Handle>();
    private online: boolean;
    private dnd: boolean;
    private readonly notif = new Gio.Settings({ schema_id: 'org.gnome.desktop.notifications' });
    private mic = false;
    private camera = false;
    private recording = false;

    constructor(private readonly compact: Compact) {
        // Microphone: any app recording from a source (the shell's own level meters excluded).
        const mixer = Volume.getMixerControl();
        const micCheck = () => this.setMic(mixer);
        for (const sig of ['stream-added', 'stream-removed', 'state-changed']) {
            const id = mixer.connect(sig, micCheck);
            this.offs.push(() => mixer.disconnect(id));
        }
        // Camera: GNOME 47+ has a camera indicator in quick settings; follow it when it is there.
        const qs = (Main.panel.statusArea as unknown as Record<string, Record<string, unknown>>).quickSettings;
        const cam = (qs?._camera as { _indicator?: { visible: boolean; connect(s: string, f: () => void): number; disconnect(id: number): void } })?._indicator;
        if (cam) {
            const id = cam.connect('notify::visible', () => { this.camera = cam.visible; this.drawDots(); });
            this.offs.push(() => cam.disconnect(id));
            this.camera = cam.visible;
        }
        // Screen recording and sharing: mutter's remote access handles (GNOME's recorder makes one too).
        const rac = global.backend.get_remote_access_controller();
        const racId = rac.connect('new-handle', (_c: unknown, h: Handle) => this.addHandle(h));
        this.offs.push(() => rac.disconnect(racId));
        // Connectivity.
        const net = Gio.NetworkMonitor.get_default();
        this.online = net.network_available;
        const netId = net.connect('network-changed', (_m: unknown, available: boolean) => this.setOnline(available));
        this.offs.push(() => net.disconnect(netId));
        // Do Not Disturb = banners off.
        this.dnd = !this.notif.get_boolean('show-banners');
        const dndId = this.notif.connect('changed::show-banners', () => this.setDnd(!this.notif.get_boolean('show-banners')));
        this.offs.push(() => this.notif.disconnect(dndId));
        micCheck();
    }

    setOn(signs: string[]): void {
        this.on = new Set(signs);
        this.drawDots();
    }

    private setMic(mixer: Gvc.MixerControl): void {
        if (mixer.get_state() !== Gvc.MixerControlState.READY) return;
        const busy = mixer.get_source_outputs().some(o => !LEVEL_METERS.includes(o.get_application_id() ?? ''));
        if (busy === this.mic) return;
        this.mic = busy;
        this.drawDots();
    }

    private addHandle(h: Handle): void {
        this.handles.add(h);
        const id = h.connect('stopped', () => {
            h.disconnect(id);
            this.handles.delete(h);
            this.setRecording();
        });
        this.setRecording();
    }

    private setRecording(): void {
        // Older mutter has no is-recording: count any remote access (sharing the screen) as recording.
        const busy = [...this.handles].some(h => h.is_recording ?? true);
        if (busy === this.recording) return;
        this.recording = busy;
        if (this.on.has('screen_recording')) this.compact.showSign('recording', busy ? 'Screen is being recorded' : 'Recording stopped', null);
        this.drawDots();
    }

    private setOnline(available: boolean): void {
        if (available === this.online) return;
        this.online = available;
        if (this.on.has('connectivity')) this.compact.showSign(available ? 'online' : 'offline', available ? 'Back online' : 'Connection lost', null);
    }

    private setDnd(on: boolean): void {
        if (on === this.dnd) return;
        this.dnd = on;
        if (this.on.has('focus')) this.compact.showSign(on ? 'focus' : 'focus_off', on ? 'Do Not Disturb on' : 'Do Not Disturb off', null);
    }

    /** mic_camera is always on (catalog: always = true); the recording dot follows its sign switch. */
    private drawDots(): void {
        this.compact.setDots({ mic: this.mic, camera: this.camera, recording: this.recording && this.on.has('screen_recording') });
    }

    destroy(): void {
        this.offs.splice(0).forEach(off => off());
        this.handles.clear();
        this.compact.setDots({ mic: false, camera: false, recording: false });
    }
}
