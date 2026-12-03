# ADR 0007: album art from the web is opt-in

Status: accepted (2026-12-03)

Players often give now-playing art as an https URL (Spotify, browsers). DockPlus only shows local
files by default and makes no request for art. The Island setting "Album art from the web"
(`island.set_remote_art`, `settings.island.remote_art`) lets dockplusd download each URL once (https
only, image types only, 8 MB cap, 10 s timeout) into `~/.cache/dockplus/art/`, keeping the newest 64
files, and fill `NowPlaying.art_path` from that cache. `NowPlaying.art_url` carries the link so the core
can tell when the answer is for the track still playing.

Why: the rule "no network calls except user-configured ones and lyrics" holds. The user switches it on,
the request goes only to the host the player named, and turning it off stops all requests.
