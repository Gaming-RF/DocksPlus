# ADR 0006: Linux face unlock = Howdy behind a DockPlus PAM gate

Status: accepted (phase 8, 2026-12-02)

## Context
GNOME and COSMIC have no API for an extension to unlock the session, and an extension must never handle the
password. Howdy already matches faces in PAM. But on its own, Howdy works after a reboot, keeps trying after
failures, ignores password changes, accepts plain webcams (beaten by a photo), and is often added to
common-auth, which puts the face on sudo too.

## Decision
- Howdy matches. A root helper `dockplus-unlock-gate`, called by `pam_exec` in the lock-screen services only,
  runs before Howdy (`check`), after a Howdy failure (`failed`) and after a password success (`password-ok`).
  It applies `dp_unlock::policy` and needs an IR camera. Its state is root-only; a readable `.status` file
  tells the UI why the face is or is not tried.
- The user's on/off and strictness come from their settings.toml (owned by them, plain file); the attacker at
  a lock screen cannot write it.
- The extension runs in `unlock-dialog` mode only to show the status pill; it does no authentication.
- Our own liveness (`dp_unlock::liveness`) is for macOS, where we match faces ourselves.

## Consequences
- Installing needs root and a PAM edit, done by hand from `packaging/linux/pam/README.md`; DockPlus never
  edits PAM. Packages may ship the gate, but must not edit PAM files.
- A broken gate only skips the face; the password path is untouched.
