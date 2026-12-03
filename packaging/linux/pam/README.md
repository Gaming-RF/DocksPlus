# Face unlock on Linux: Howdy + the DockPlus gate (PAM)

DockPlus does not match faces on Linux: [Howdy](https://github.com/boltgolt/howdy) does, through PAM,
on the lock screen only. DockPlus adds a small gate (`dockplus-unlock-gate`) in front of Howdy so the rules in
`docs/plan/unlock.md` hold even though matching is not ours:

- off unless `dockplus module on unlock`; never for sudo, ssh, polkit or a TTY (only `gdm-password`, `cosmic-greeter`);
- off after a reboot until the password is typed once; off after 3 failed looks; off after a password change;
- off when Howdy's camera is not an infrared one (a normal webcam can be fooled by a photo).

The gate never sees the password (pam_exec without `expose_authtok`). If the gate fails, is missing or crashes,
the face is skipped and the password works as always.

## Install (needs root; do it in a second terminal and keep a root shell open until you have tested unlocking)

1. Install Howdy with an IR camera and check `sudo howdy test`.
2. `just unlock-gate`, then `sudo install -Dm755 target/release/dockplus-unlock-gate /usr/libexec/dockplus-unlock-gate`
3. In `/etc/pam.d/gdm-password` (GNOME) or `/etc/pam.d/cosmic-greeter` (COSMIC), replace Howdy's line with these,
   above `@include common-auth` (or the first `auth` line):

```
auth [success=ignore default=2] pam_exec.so quiet /usr/libexec/dockplus-unlock-gate check
auth [success=done default=ignore] pam_howdy.so
auth optional pam_exec.so quiet /usr/libexec/dockplus-unlock-gate failed
```

   (Howdy 2.x: `pam_python.so /lib/security/howdy/pam.py` instead of `pam_howdy.so`.) After the include add:

```
auth optional pam_exec.so quiet /usr/libexec/dockplus-unlock-gate password-ok
```

4. Lock, type your password once (this arms face unlock for this boot), lock again and look at the camera.
5. `dockplus unlock` shows every check and why the lock screen will or will not look.

State lives in `/var/lib/dockplus-unlock/<user>.json` (root only) and `<user>.status` (what the UI reads).
The gate reads `~/.local/share/dockplus/settings.toml` (only if owned by you and a plain file).

## Remove
Put Howdy's original line back (or delete the three gate lines and the `password-ok` line), then
`sudo rm /usr/libexec/dockplus-unlock-gate /var/lib/dockplus-unlock -r`.
