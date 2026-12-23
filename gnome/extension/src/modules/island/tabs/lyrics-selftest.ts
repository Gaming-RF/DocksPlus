// Lyrics e2e self-test (DOCKPLUS_E2E_TABS only): plays a made-up line with word times in a Lyrics tab; the tab logs each step.
// The lyrics come by event before the reply that says "fetching", as they do when the source answers at once.

import GLib from 'gi://GLib';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import { CoreClient } from '../../../core-client.js';
import { Lyrics, NowPlaying } from '../../../gen/api.js';
import { LyricsTab } from './lyrics-tab.js';

// One second apart: a shell still busy starting up must not skip a step.
const word = (at_ms: number, text: string) => ({ at_ms, text });
const LYRICS: Lyrics = {
    track: 'Self-test', state: 'found', synced: true, credit: 'Self-test', credit_url: null,
    lines: [
        { at_ms: 0, text: 'Rock & roll', words: [word(0, 'Rock '), word(1000, '& '), word(2000, 'roll')] },
        { at_ms: 3000, text: 'Next', words: [] },
    ],
};

export function lyricsSelfTest(): void {
    const now = { playing: true, position_ms: 0, position_at_ms: Date.now() } as NowPlaying;
    let changed: (l: Lyrics) => void = () => undefined;
    const core = {
        on: (topic: string, fn: (l: Lyrics) => void) => {
            if (topic === 'lyrics.changed') changed = fn;
            return () => undefined;
        },
        api: {
            mediaNow: () => Promise.resolve(now),
            lyricsNow: () => {
                changed(LYRICS);
                return Promise.resolve({ ...LYRICS, state: 'fetching', synced: false, lines: [] });
            },
        },
    } as unknown as CoreClient;
    const tab = new LyricsTab(core);
    Main.uiGroup.add_child(tab.actor);
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, 4500, () => {
        tab.destroy();
        return GLib.SOURCE_REMOVE;
    });
}
