// Island text helpers: countdown clock, track time, battery duration. Pure.

/** 65_000 -> "1:05"; 3_725_000 -> "1:02:05". Rounds up so a timer never shows 0:00 early. */
export function clock(ms: number): string {
    const s = Math.ceil(ms / 1000);
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const ss = String(s % 60).padStart(2, '0');
    return h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
}

/** Track position, rounded down: 65_400 -> "1:05". */
export function trackTime(ms: number): string {
    return clock(Math.floor(ms / 1000) * 1000);
}

/** 5400 s -> "1 h 30 min". */
export function duration(s: number): string {
    const h = Math.floor(s / 3600);
    const m = Math.round((s % 3600) / 60);
    if (!h) return `${m} min`;
    return m ? `${h} h ${m} min` : `${h} h`;
}
