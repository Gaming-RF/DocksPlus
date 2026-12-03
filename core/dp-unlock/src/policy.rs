//! Unlock policy: off by default; after a reboot, 3 failed looks or a password change, face is off until the password is typed.

use serde::{Deserialize, Serialize};

pub const MAX_FAILURES: u32 = 3;

/// What the gate remembers per user (root-only file; see gate.rs).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateState {
    /// Boot the password was last typed in; face works only in that boot.
    pub armed_boot: Option<String>,
    pub failures: u32,
    /// Fingerprint of the password hash when it was last typed (a change disarms face).
    pub password_stamp: Option<u64>,
}

/// Facts read fresh at every attempt.
#[derive(Debug, Clone)]
pub struct Now {
    pub boot_id: String,
    /// None when it cannot be read: fails closed.
    pub password_stamp: Option<u64>,
    /// Howdy installed with an IR camera (Linux) / the helper ready (macOS).
    pub matcher_ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    Off,
    NoMatcher,
    FirstPassword,
    Reboot,
    Failures,
    PasswordChanged,
    Unknown,
}

impl Blocked {
    pub fn id(self) -> &'static str {
        match self {
            Blocked::Off => "off",
            Blocked::NoMatcher => "no_matcher",
            Blocked::FirstPassword => "first_password",
            Blocked::Reboot => "reboot",
            Blocked::Failures => "failures",
            Blocked::PasswordChanged => "password_changed",
            Blocked::Unknown => "unknown",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Blocked::Off => "Face unlock is off",
            Blocked::NoMatcher => "Needs Howdy with an infrared camera",
            Blocked::FirstPassword => "Type your password once to turn on face unlock",
            Blocked::Reboot => "Type your password once after restarting",
            Blocked::Failures => "Not recognised 3 times: type your password",
            Blocked::PasswordChanged => "Your password changed: type it once",
            Blocked::Unknown => "Cannot check your password status: type your password",
        }
    }
}

/// UI text for a blocked id (Blocked::id), plus "setup" (gate or helper not installed yet).
pub fn text_for(id: &str) -> &'static str {
    const ALL: [Blocked; 7] = [
        Blocked::Off,
        Blocked::NoMatcher,
        Blocked::FirstPassword,
        Blocked::Reboot,
        Blocked::Failures,
        Blocked::PasswordChanged,
        Blocked::Unknown,
    ];
    match ALL.iter().find(|b| b.id() == id) {
        Some(b) => b.text(),
        None if id == "setup" => "Finish setup: add the DockPlus gate to the lock screen",
        None => "",
    }
}

/// May the face be tried now? Every unknown is a no.
pub fn may_try(enabled: bool, st: &GateState, now: &Now) -> Result<(), Blocked> {
    if !enabled {
        return Err(Blocked::Off);
    }
    if !now.matcher_ready {
        return Err(Blocked::NoMatcher);
    }
    let Some(armed) = &st.armed_boot else {
        return Err(Blocked::FirstPassword);
    };
    if *armed != now.boot_id || now.boot_id.is_empty() {
        return Err(Blocked::Reboot);
    }
    if st.failures >= MAX_FAILURES {
        return Err(Blocked::Failures);
    }
    match (now.password_stamp, st.password_stamp) {
        (None, _) | (_, None) => Err(Blocked::Unknown),
        (Some(a), Some(b)) if a != b => Err(Blocked::PasswordChanged),
        _ => Ok(()),
    }
}

/// A look that did not match.
pub fn failed(st: &mut GateState) {
    st.failures = st.failures.saturating_add(1);
}

/// The password was typed and accepted: arm face for this boot and this password.
pub fn password_ok(st: &mut GateState, now: &Now) {
    st.armed_boot = Some(now.boot_id.clone()).filter(|b| !b.is_empty());
    st.failures = 0;
    st.password_stamp = now.password_stamp;
}

/// FNV-1a 64: a change detector for the password hash (never leaves the root-only state file).
pub fn stamp(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(boot: &str, pw: &str) -> Now {
        Now {
            boot_id: boot.into(),
            password_stamp: Some(stamp(pw)),
            matcher_ready: true,
        }
    }

    #[test]
    fn off_by_default_then_armed_by_password() {
        let mut st = GateState::default();
        let n = now("boot1", "hash1");
        assert_eq!(may_try(false, &st, &n), Err(Blocked::Off));
        assert_eq!(may_try(true, &st, &n), Err(Blocked::FirstPassword));
        password_ok(&mut st, &n);
        assert_eq!(may_try(true, &st, &n), Ok(()));
        assert_eq!(
            may_try(
                true,
                &st,
                &Now {
                    matcher_ready: false,
                    ..n.clone()
                }
            ),
            Err(Blocked::NoMatcher)
        );
    }

    #[test]
    fn reboot_failures_and_password_change_disarm() {
        let mut st = GateState::default();
        password_ok(&mut st, &now("boot1", "hash1"));
        assert_eq!(
            may_try(true, &st, &now("boot2", "hash1")),
            Err(Blocked::Reboot)
        );
        for _ in 0..2 {
            failed(&mut st);
        }
        assert_eq!(may_try(true, &st, &now("boot1", "hash1")), Ok(()));
        failed(&mut st);
        assert_eq!(
            may_try(true, &st, &now("boot1", "hash1")),
            Err(Blocked::Failures)
        );
        password_ok(&mut st, &now("boot1", "hash1"));
        assert_eq!(
            may_try(true, &st, &now("boot1", "hash2")),
            Err(Blocked::PasswordChanged)
        );
        let unknown = Now {
            password_stamp: None,
            ..now("boot1", "hash1")
        };
        assert_eq!(may_try(true, &st, &unknown), Err(Blocked::Unknown));
        password_ok(&mut st, &now("", "hash1"));
        assert_eq!(
            may_try(true, &st, &now("", "hash1")),
            Err(Blocked::FirstPassword),
            "no boot id = never armed"
        );
    }
}
