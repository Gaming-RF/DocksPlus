//! PAM gate (runs as root from pam_exec on the lock screen): `check` before Howdy, `failed` after it, `password-ok` after the password.
//!
//! State: /var/lib/dockplus-unlock/<user>.json (root only) + <user>.status (readable: what the UI shows).
//! Every error means "do not try the face"; the password path is never blocked.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::policy::{self, Blocked, GateState, Now};
use crate::{howdy, Strictness};

pub const STATE_DIR: &str = "var/lib/dockplus-unlock";
const MAX_SETTINGS: u64 = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub uid: u32,
    pub home: PathBuf,
}

/// The user's line in /etc/passwd.
pub fn user(root: &Path, name: &str) -> Option<User> {
    let text = std::fs::read_to_string(root.join("etc/passwd")).ok()?;
    text.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        if f.len() < 7 || f[0] != name {
            return None;
        }
        Some(User {
            name: name.into(),
            uid: f[2].parse().ok()?,
            home: PathBuf::from(f[5]),
        })
    })
}

/// Fingerprint of the user's password hash in /etc/shadow (None if unreadable or locked).
pub fn password_stamp(root: &Path, name: &str) -> Option<u64> {
    let text = std::fs::read_to_string(root.join("etc/shadow")).ok()?;
    text.lines().find_map(|l| {
        let mut f = l.split(':');
        (f.next()? == name).then(|| f.next().map(policy::stamp))?
    })
}

pub fn boot_id(root: &Path) -> String {
    std::fs::read_to_string(root.join("proc/sys/kernel/random/boot_id"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

#[derive(Deserialize, Default)]
struct UnlockToml {
    #[serde(default)]
    strictness: Option<String>,
}

#[derive(Deserialize, Default)]
struct ModulesToml {
    #[serde(default)]
    unlock: bool,
}

/// The parts of dp-core's settings.toml the gate reads: `modules.unlock` and `unlock.strictness`.
#[derive(Deserialize, Default)]
struct SettingsToml {
    #[serde(default)]
    modules: ModulesToml,
    #[serde(default)]
    unlock: UnlockToml,
}

/// The user's choice in ~/.local/share/dockplus/settings.toml. Read as root, so: owned by the user, a plain
/// file, small. Anything odd = off.
pub fn enabled(root: &Path, u: &User) -> (bool, Strictness) {
    let p = root
        .join(u.home.strip_prefix("/").unwrap_or(&u.home))
        .join(".local/share/dockplus/settings.toml");
    let Ok(m) = std::fs::symlink_metadata(&p) else {
        return (false, Strictness::default());
    };
    if !m.is_file() || m.uid() != u.uid || m.len() > MAX_SETTINGS {
        return (false, Strictness::default());
    }
    let s: SettingsToml = std::fs::read_to_string(&p)
        .ok()
        .and_then(|t| toml::from_str(&t).ok())
        .unwrap_or_default();
    (
        s.modules.unlock,
        s.unlock
            .strictness
            .as_deref()
            .and_then(Strictness::parse)
            .unwrap_or_default(),
    )
}

fn files(root: &Path, name: &str) -> (PathBuf, PathBuf) {
    let d = root.join(STATE_DIR);
    (
        d.join(format!("{name}.json")),
        d.join(format!("{name}.status")),
    )
}

pub fn load(root: &Path, name: &str) -> GateState {
    std::fs::read_to_string(files(root, name).0)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write(path: &Path, text: &str, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&tmp)?;
    std::io::Write::write_all(&mut f, text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(tmp, path)
}

fn save(
    root: &Path,
    name: &str,
    st: &GateState,
    status: Result<(), Blocked>,
) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = root.join(STATE_DIR);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(&dir)?;
    let (state, public) = files(root, name);
    write(
        &state,
        &serde_json::to_string(st).unwrap_or_default(),
        0o600,
    )?;
    let (ready, reason) = match status {
        Ok(()) => (true, String::new()),
        Err(b) => (false, b.id().to_string()),
    };
    write(
        &public,
        &serde_json::json!({ "ready": ready, "blocked": reason }).to_string(),
        0o644,
    )
}

/// What the lock screen may do now, as the UI sees it (the readable .status file).
pub fn status(root: &Path, name: &str) -> Option<(bool, String)> {
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(files(root, name).1).ok()?).ok()?;
    Some((v["ready"].as_bool()?, v["blocked"].as_str()?.to_string()))
}

/// Runs one gate command; the exit code for pam_exec (0 = go on to Howdy, 1 = skip it).
pub fn run(root: &Path, cmd: &str, name: &str, service: &str) -> i32 {
    if !howdy::SERVICES.contains(&service) {
        return 1; // never the face for sudo, ssh, polkit, login on a tty...
    }
    let Some(u) = user(root, name) else { return 1 };
    let now = Now {
        boot_id: boot_id(root),
        password_stamp: password_stamp(root, name),
        matcher_ready: howdy::matcher_ready(root),
    };
    let (on, _) = enabled(root, &u);
    let mut st = load(root, name);
    match cmd {
        "check" => {
            let r = policy::may_try(on, &st, &now);
            let _ = save(root, name, &st, r);
            i32::from(r.is_err())
        }
        "failed" => {
            policy::failed(&mut st);
            let _ = save(root, name, &st, policy::may_try(on, &st, &now));
            0
        }
        "password-ok" => {
            policy::password_ok(&mut st, &now);
            let _ = save(root, name, &st, policy::may_try(on, &st, &now));
            0
        }
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_end_to_end_on_a_fake_root() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let me = std::fs::metadata(r).unwrap().uid();
        let put = |rel: &str, t: &str| {
            let p = r.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        put(
            "etc/passwd",
            &format!("root:x:0:0::/root:/bin/sh\nana:x:{me}:{me}::/home/ana:/bin/sh\n"),
        );
        put("etc/shadow", "ana:$y$salt$hash1:19000:0:99999:7:::\n");
        put("proc/sys/kernel/random/boot_id", "boot-a\n");
        put("usr/bin/howdy", "");
        put("etc/howdy/config.ini", "device_path = /dev/video2\n");
        put("sys/class/video4linux/video2/name", "IR Camera\n");
        let gdm = "gdm-password";
        assert_eq!(
            run(r, "check", "ana", gdm),
            1,
            "off by default (no settings)"
        );
        put(
            "home/ana/.local/share/dockplus/settings.toml",
            "[modules]\nunlock = true\n[unlock]\nstrictness = \"strict\"\n",
        );
        assert_eq!(run(r, "check", "ana", gdm), 1, "needs the password once");
        assert_eq!(status(r, "ana"), Some((false, "first_password".into())));
        run(r, "password-ok", "ana", gdm);
        assert_eq!(run(r, "check", "ana", gdm), 0);
        assert_eq!(run(r, "check", "ana", "sudo"), 1, "never for sudo");
        for _ in 0..3 {
            run(r, "failed", "ana", gdm);
        }
        assert_eq!(run(r, "check", "ana", gdm), 1, "3 failures");
        run(r, "password-ok", "ana", gdm);
        assert_eq!(run(r, "check", "ana", gdm), 0);
        put("proc/sys/kernel/random/boot_id", "boot-b\n");
        assert_eq!(run(r, "check", "ana", gdm), 1, "rebooted");
        run(r, "password-ok", "ana", gdm);
        put("etc/shadow", "ana:$y$salt$hash2:19001:0:99999:7:::\n");
        assert_eq!(run(r, "check", "ana", gdm), 1, "password changed");
        run(r, "password-ok", "ana", gdm);
        put("sys/class/video4linux/video2/name", "HD Webcam\n");
        assert_eq!(run(r, "check", "ana", gdm), 1, "not an IR camera");
        assert_eq!(status(r, "ana"), Some((false, "no_matcher".into())));
        assert_eq!(run(r, "check", "nobody", gdm), 1);
        let mode = std::fs::metadata(r.join(STATE_DIR).join("ana.json"))
            .unwrap()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}
