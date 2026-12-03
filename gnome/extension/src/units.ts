// Number formatting shared by GNOME surfaces: bytes, rates, percentages (fixed width where drawn in the bar).

const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];

function scale(b: number): [number, number] {
    let v = b;
    let i = 0;
    while (v >= 1024 && i < UNITS.length - 1) {
        v /= 1024;
        i++;
    }
    return [v, i];
}

/** "512 MB", "1.4 GB" (one decimal below 10). */
export function bytes(b: number): string {
    const [v, i] = scale(b);
    return i === 0 || v >= 10 ? `${Math.round(v)} ${UNITS[i]}` : `${v.toFixed(1)} ${UNITS[i]}`;
}

/** "1.2 MB/s". */
export function rate(bps: number): string {
    return `${bytes(bps)}/s`;
}

/** Compact bar form, 4 chars: "1.4T", " 12M", "  0B". */
export function short(b: number): string {
    const [v, i] = scale(b);
    const unit = UNITS[i][0];
    return i > 0 && v < 10 ? `${v.toFixed(1)}${unit}` : `${String(Math.round(v)).padStart(3)}${unit}`;
}

/** " 7%", "42%" (at least 3 chars so the bar does not jitter). */
export function pct(p: number): string {
    return `${String(Math.round(Math.min(100, Math.max(0, p)))).padStart(2)}%`;
}

export function share(part: number, total: number): number {
    return total > 0 ? (part * 100) / total : 0;
}
