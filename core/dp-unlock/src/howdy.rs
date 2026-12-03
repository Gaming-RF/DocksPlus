//! Howdy doctor (Linux): installed? infrared camera? PAM lines for the lock screen, gate before Howdy? Paths under a root for tests.

use std::path::{Path, PathBuf};

use serde::Serialize;

const BINARIES: [&str; 2] = ["usr/bin/howdy", "usr/local/bin/howdy"];
const CONFIGS: [&str; 4] = [
    "etc/howdy/config.ini",
    "lib/security/howdy/config.ini",
    "usr/lib/security/howdy/config.ini",
    "usr/local/etc/howdy/config.ini",
];
/// Lock-screen PAM services DockPlus supports (face is never offered to sudo, ssh, polkit...).
pub const SERVICES: [&str; 2] = ["gdm-password", "cosmic-greeter"];
pub const GATES: [&str; 2] = [
    "usr/libexec/dockplus-unlock-gate",
    "usr/local/libexec/dockplus-unlock-gate",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

fn under(root: &Path, rel: &str) -> PathBuf {
    root.join(rel.trim_start_matches('/'))
}

pub fn config(root: &Path) -> Option<PathBuf> {
    CONFIGS.iter().map(|c| under(root, c)).find(|p| p.is_file())
}

/// `key = value` from an ini (first match, any section).
pub fn ini_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key && !l.trim_start().starts_with(['#', ';'])).then(|| v.trim().to_string())
    })
}

pub fn is_ir_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("infrared")
        || n.contains("ir camera")
        || n.split(|c: char| !c.is_alphanumeric()).any(|w| w == "ir")
}

/// The camera Howdy uses, if it is an infrared one: (ok, what it is).
pub fn ir_camera(root: &Path) -> (bool, String) {
    let Some(cfg) = config(root) else {
        return (false, "no Howdy config".into());
    };
    let text = std::fs::read_to_string(&cfg).unwrap_or_default();
    let Some(dev) = ini_value(&text, "device_path").filter(|d| !d.is_empty() && d != "none") else {
        return (false, "Howdy has no camera set (device_path)".into());
    };
    let mut p = under(root, &dev);
    for _ in 0..8 {
        match std::fs::read_link(&p) {
            Ok(t) if t.is_absolute() => p = under(root, &t.to_string_lossy()),
            Ok(t) => p = p.parent().unwrap_or(root).join(t),
            Err(_) => break,
        }
    }
    let node = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = std::fs::read_to_string(under(root, &format!("sys/class/video4linux/{node}/name")))
        .unwrap_or_default();
    let name = name.trim();
    if name.is_empty() {
        return (false, format!("{dev}: camera not found"));
    }
    (is_ir_name(name), format!("{dev}: {name}"))
}

/// A PAM service file with its @include files expanded (one level).
fn pam_text(root: &Path, service: &str) -> Option<String> {
    let text = std::fs::read_to_string(under(root, &format!("etc/pam.d/{service}"))).ok()?;
    Some(
        text.lines()
            .map(|l| match l.trim().strip_prefix("@include") {
                Some(inc) => {
                    std::fs::read_to_string(under(root, &format!("etc/pam.d/{}", inc.trim())))
                        .unwrap_or_default()
                }
                None => l.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

fn live_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && !l.is_empty())
}

/// Services whose auth stack runs Howdy, and those that also run the gate before it.
pub fn pam(root: &Path) -> (Vec<&'static str>, Vec<&'static str>) {
    let (mut howdy, mut gated) = (vec![], vec![]);
    for s in SERVICES {
        let Some(text) = pam_text(root, s) else {
            continue;
        };
        let lines: Vec<&str> = live_lines(&text)
            .filter(|l| l.starts_with("auth"))
            .collect();
        let h = lines.iter().position(|l| l.contains("howdy"));
        let g = lines
            .iter()
            .position(|l| l.contains("dockplus-unlock-gate") && l.contains(" check"));
        if let Some(h) = h {
            howdy.push(s);
            if g.is_some_and(|g| g < h) {
                gated.push(s);
            }
        }
    }
    (howdy, gated)
}

pub fn installed(root: &Path) -> bool {
    BINARIES.iter().any(|b| under(root, b).is_file()) && config(root).is_some()
}

/// Ready to try faces: Howdy installed with an infrared camera.
pub fn matcher_ready(root: &Path) -> bool {
    installed(root) && ir_camera(root).0
}

pub fn doctor(root: &Path) -> Vec<Check> {
    let inst = installed(root);
    let (ir, cam) = ir_camera(root);
    let (howdy, gated) = pam(root);
    let gate = GATES.iter().any(|g| under(root, g).is_file());
    vec![
        Check {
            id: "howdy",
            name: "Howdy installed",
            ok: inst,
            detail: if inst {
                "found".into()
            } else {
                "install Howdy (github.com/boltgolt/howdy)".into()
            },
        },
        Check {
            id: "ir_camera",
            name: "Infrared camera",
            ok: ir,
            detail: if ir {
                cam
            } else {
                format!("{cam}; a normal camera can be fooled by a photo")
            },
        },
        Check {
            id: "pam_howdy",
            name: "Howdy on the lock screen",
            ok: !howdy.is_empty(),
            detail: if howdy.is_empty() {
                format!("no Howdy line in /etc/pam.d/{}", SERVICES.join(" or "))
            } else {
                howdy.join(", ")
            },
        },
        Check {
            id: "gate",
            name: "DockPlus gate before Howdy",
            ok: gate && !gated.is_empty() && gated.len() == howdy.len(),
            detail: if !gate {
                "dockplus-unlock-gate not installed (packaging/linux/pam/README.md)".into()
            } else if gated.len() < howdy.len() || gated.is_empty() {
                "add the gate lines from packaging/linux/pam/README.md".into()
            } else {
                gated.join(", ")
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn doctor_reads_a_fake_root() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        assert!(doctor(r).iter().all(|c| !c.ok));
        put(r, "usr/bin/howdy", "");
        put(
            r,
            "etc/howdy/config.ini",
            "[video]\n# device_path = /dev/video0\ndevice_path = /dev/video2\n",
        );
        put(
            r,
            "sys/class/video4linux/video2/name",
            "Integrated Camera: Integrated I\n",
        );
        assert!(
            !matcher_ready(r),
            "\"Integrated I\" is a cut-off name, not IR"
        );
        put(
            r,
            "sys/class/video4linux/video2/name",
            "Integrated IR Camera\n",
        );
        assert!(matcher_ready(r));
        put(
            r,
            "etc/pam.d/common-auth",
            "auth [success=1 default=ignore] pam_unix.so nullok\n",
        );
        put(
            r,
            "etc/pam.d/gdm-password",
            "auth sufficient pam_python.so /lib/security/howdy/pam.py\n@include common-auth\n",
        );
        assert_eq!(pam(r), (vec!["gdm-password"], vec![]));
        put(r, "usr/libexec/dockplus-unlock-gate", "");
        put(
            r,
            "etc/pam.d/gdm-password",
            "auth [success=ignore default=2] pam_exec.so quiet /usr/libexec/dockplus-unlock-gate check\nauth sufficient pam_howdy.so\n@include common-auth\n",
        );
        assert!(doctor(r).iter().all(|c| c.ok), "{:?}", doctor(r));
        assert!(is_ir_name("USB2.0 IR UVC WebCam") && !is_ir_name("HD Webcam (Mirror)"));
    }
}
