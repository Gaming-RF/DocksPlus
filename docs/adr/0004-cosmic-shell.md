# ADR 0004: COSMIC as a third shell, built from libcosmic clients

Status: accepted (2026-12-02)

COSMIC has no extension API, so DockPlus runs its own libcosmic processes there: panel applets for
MenuBar items, and layer-shell surfaces for Island, Dock and Widgets. They talk to the same
`dockplusd` through `dp-client`, a Rust client generated from `api/dockplus.api.toml`.

Why: no core changes are needed, it's Rust end to end, and the D-Bus contract and ring ownership
are reused. `cosmic/` is its own Cargo workspace so the libcosmic build (iced, wgpu) never slows
core work. libcosmic is pinned by git rev.
Cost: Tiles can't ship on COSMIC v1 (no protocol to move other windows). Clipboard and Dock depend
on cosmic-comp exposing data-control and toplevel-management protocols, which each need a spike.
