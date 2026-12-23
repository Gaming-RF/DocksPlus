# ADR 0008: Spicy Lyrics with the user's own key

Status: accepted (2026-12-23)

Spicy Lyrics (api.spicylyrics.org) has better timing than LRCLIB for many songs, but every request needs a key:

- A client key (`sl_pk_`) only works through their browser SDK, which checks the site and the visitor. dockplusd has no
  browser.
- A secret key (`sl_sk_`) must never ship inside an app: anyone could read it out.

So DockPlus ships no key. A user who has their own Server app can give its secret key (Settings → Island → Lyrics, or
`dockplus lyrics key`). LRCLIB stays the default and is the fallback for everything Spicy Lyrics does not answer.

- The key lives in the Secret Service keyring only. Without a keyring it is not kept; there is no plain-file fallback.
  settings.toml only notes that there is one (`island.spicy_lyrics`), so nobody else's keyring is ever touched.
- It is sent to api.spicylyrics.org only (redirects are not followed). No API call returns it, no error repeats it.
- A search hit counts only when its tier is `exact`: another version of a song has other timings.
- `Lyrics.credit` names the source and uploader; every surface that draws lyrics must show it.
- Lyrics are kept in memory for the current track only.
- Refused key: left alone for an hour. 429 / 503: `Retry-After`.

Word timings (`Syllable`) are not used yet. The macOS app has no key store yet, so `lyrics.set_key` fails there.
