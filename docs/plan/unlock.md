# Module: Unlock

Face recognition at the lock screen. Riskiest module: ships last, off by default, described as a
convenience, not a security lock. Policy code: `core/dp-unlock`.

## Flow
1. Setup: head turns slowly while camera captures angles; account password entered once.
2. Wake: on screen wake / key / trackpad, island opens on lock screen and looks up to 5 s (adj. 10); camera light on.
3. Match: camera off, unlock, island shows blue ring + tick.
4. No match: nothing happens; dimmed eye "Not recognised"; hover to look again.

Options: extra looks (glasses on/off; rename/disable/delete); when to look (on return, on Space,
both; never right after locking); strictness Relaxed/Standard/Strict (Strict adds head-turn);
camera per display or Automatic.

## Safety rules (non-negotiable)
- Liveness: motion parallax (photo moves as one plane) + screen cues (moiré, glare, bezel). Strict adds challenge.
- Encrypted embeddings only, never images; local only (Keychain / root-only file); never synced or sent.
- 3 failed matches → face off until password typed.
- Off after reboot until first password login; off after password change until re-entered.

## macOS
No public API. Helper types the stored password: helper-owned Keychain item (not
`WhenUnlockedThisDeviceOnly`), CGEvent keystrokes from privileged helper, re-check
`CGSessionCopyCurrentDictionary` every few keystrokes, stop after two refused tries.
Lock-screen UI at `CGShieldingWindowLevel`. **Unknown #1 — spike in Phase 1.**
Face model: Vision landmarks for alignment + small Core ML embedding model.

## GNOME
Howdy via PAM for matching; DockPlus provides setup UI, settings, lock-screen visuals. Extension
declares `session-modes: ["user", "unlock-dialog"]`; never handles the password. Own PAM module: not v1.

## Gate (phase 8)
Fails closed on every tested spoof (printed photo, phone screen, video); off by default.

**COSMIC:** Howdy via PAM only; see `cosmic.md`.

## Status (phase 8, 2026-12-02)
- `core/dp-unlock`: policy (off by default; off after reboot, 3 failures, password change; every unknown = no),
  liveness (flat-picture test by homography fit, screen cues, IR, head-turn challenge), Howdy doctor, PAM gate.
- Gate test (`cargo test -p dp-unlock --test spoofs`): synthetic 3D head through a pinhole camera.
  Printed photo (waved, or tilted in time with every prompt), phone screen (with and without cues, IR) and a
  replayed video of the owner all fail closed at every strictness; a real head gets in (IR, or RGB + challenge).
  A replayed video on a perfect screen in front of a plain camera can only pass by guessing all three turn
  directions and their moments: 3 of 300 random challenges in the test, and 3 failed looks turn face unlock off.
- Linux: Howdy matches; `dockplus-unlock-gate` (pam_exec, before Howdy, lock-screen services only) applies the
  policy and refuses non-IR cameras. Steps: `packaging/linux/pam/README.md`. `dockplus unlock` = doctor.
- API: `unlock.state` / `unlock.set` (strictness) / `unlock.liveness`; on/off = `module.set unlock`.
- GNOME: extension runs in `unlock-dialog` too; while locked every module but Unlock is stopped and comes back
  on unlock; Unlock shows a pill on the lock screen ("Look at the camera" or why not).
- Not yet: macOS (needs the phase-1 spike: helper, Vision landmarks, Core ML embedding), setup UI (Howdy's
  `howdy add` for now), "look again" hover, COSMIC greeter pill (cosmic-greeter has no plugin API; PAM works).
- Synthetic spoofs only: real printed photos / phones / videos against a real IR camera still to be tried.
