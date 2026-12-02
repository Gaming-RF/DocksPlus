// Timer display helpers shared by every GNOME surface: remaining time, h:mm:ss text, which timer to show.

import { Timer } from './gen/api.js';

export function remainingMs(t: Timer, now: number): number {
    if (t.state === 'running' && t.ends_at_ms !== null) return Math.max(0, t.ends_at_ms - now);
    return t.state === 'finished' ? 0 : t.remaining_ms;
}

/** "4:05", "1:02:03"; seconds round up so a fresh 5 min timer shows 5:00, not 4:59. */
export function formatRemaining(t: Timer, now: number): string {
    const s = Math.ceil(remainingMs(t, now) / 1000);
    const h = Math.floor(s / 3600);
    const m = Math.floor(s / 60) % 60;
    const ss = String(s % 60).padStart(2, '0');
    return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
}

/** Bar shows: soonest running, else most recent finished, else first paused. */
export function soonest(list: Timer[]): Timer | undefined {
    const running = list.filter(t => t.state === 'running')
        .sort((a, b) => (a.ends_at_ms ?? 0) - (b.ends_at_ms ?? 0));
    if (running.length) return running[0];
    const finished = list.filter(t => t.state === 'finished')
        .sort((a, b) => b.created_at_ms - a.created_at_ms);
    return finished[0] ?? list.find(t => t.state === 'paused');
}
