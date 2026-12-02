# ADR 0001: one generic call + one event channel

Status: accepted (2026-12-02)

The D-Bus interface is `Call(method s, args_json s) -> s` and signal `Event(topic s, payload s)`.
UniFFI exposes the same two (`call`, `subscribe`). Typed clients are generated from `api/dockplus.api.toml`.

Why: adding a method never changes the D-Bus or FFI surface, so the extension, daemon and Swift
bindings stay in step. Typing comes from codegen, and `contract.rs` checks dispatch against the API file.
Cost: JSON encoding per call. That's fine at UI rates.
