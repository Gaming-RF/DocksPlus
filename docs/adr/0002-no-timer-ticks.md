# ADR 0002: timers do not tick over IPC

Status: accepted (2026-12-02)

A running timer carries `ends_at_ms`; shells draw `ends_at - now` themselves (`Text(timerInterval:)`
on Mac, a 1 s GLib timeout on GNOME only while something is counting). The core sends only
`timer.changed`, `timer.removed` and `timer.finished`. The master plan's `timer.tick` event is dropped.

Why: no per-second wake-ups crossing processes (battery budget), and widgets count without refreshes.
The plan's `started_at`/`paused_at` fields became `ends_at_ms`/`remaining_ms`.
