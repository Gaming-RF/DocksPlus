// Word-by-word lyrics: which words of a line are sung at a position, as Pango markup (words still to come are dimmed).

import GLib from 'gi://GLib';

import { LyricLine } from '../../../gen/api.js';

/** When the next word of the line starts; Infinity when none is left. */
export function nextWordAt(line: LyricLine, pos: number): number {
    return Math.min(Infinity, ...line.words.map(w => w.at_ms).filter(t => t > pos));
}

/** The line's text; a line without word times is lit as a whole. */
export function wordMarkup(line: LyricLine, pos: number): string {
    const esc = (s: string) => GLib.markup_escape_text(s, -1);
    if (!line.words.length) return esc(line.text);
    // Runs, not single words: background vocals overlap the lead, so what is sung need not be the first n words.
    const runs: { sung: boolean; text: string }[] = [];
    for (const w of line.words) {
        const sung = w.at_ms <= pos;
        const last = runs[runs.length - 1];
        if (last?.sung === sung) last.text += w.text;
        else runs.push({ sung, text: w.text });
    }
    return runs.map(r => (r.sung ? esc(r.text) : `<span alpha="40%">${esc(r.text)}</span>`)).join('');
}
