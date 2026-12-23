#!/bin/sh
# Lyrics part of the GNOME e2e, sourced by e2e-gnome-inner.sh (uses its fail and E2E_T): words light up in turn.
# Word-by-word lyrics: the self-test plays one line; each syllable lights up in turn, escaped, then the next line comes.
for _ in 1 2 3 4 5; do grep -q 'lyrics: now Next' "$E2E_T/shell.log" && break; sleep 1; done
WORDS=$(grep -o 'lyrics: now [^♪]*Rock.*\|lyrics: now Next.*' "$E2E_T/shell.log" | sed 's/lyrics: now //')
WANT='Rock <span alpha="40%">&amp; roll</span>
Rock &amp; <span alpha="40%">roll</span>
Rock &amp; roll
Next'
[ "$WORDS" = "$WANT" ] || fail "lyrics: words lit up as: $WORDS"
echo "island: lyrics light up word by word"
