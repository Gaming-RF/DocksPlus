//! API: unlock.* (face unlock state + Howdy doctor via core/dp-unlock, strictness, liveness for the macOS matcher). Never sees a password.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{parse, Outcome};
use crate::core::State;
use crate::error::Error;
use dp_unlock::liveness::{self, Challenge, Frame, Turn, Verdict};
use dp_unlock::{howdy, policy, Strictness};

#[derive(Deserialize)]
struct Set {
    strictness: String,
}

#[derive(Deserialize)]
struct FrameArg {
    t_ms: u64,
    points: Vec<f64>,
    ir_face: Option<bool>,
    moire: f64,
    glare: f64,
    bezel: bool,
}

#[derive(Deserialize)]
struct Step {
    turn: String,
    shown_ms: u64,
}

#[derive(Deserialize)]
struct Liveness {
    frames: Vec<FrameArg>,
    strictness: String,
    steps: Vec<Step>,
}

/// The file system the doctor reads ("/"; tests point DOCKPLUS_ROOT at a fake one).
fn root() -> std::path::PathBuf {
    std::env::var_os("DOCKPLUS_ROOT")
        .map(Into::into)
        .unwrap_or_else(|| "/".into())
}

pub(crate) fn state(st: &State) -> Value {
    let on = st.settings.modules.get("unlock").copied().unwrap_or(false);
    let r = root();
    let checks: Vec<howdy::Check> = if cfg!(target_os = "linux") {
        howdy::doctor(&r)
    } else {
        vec![]
    };
    let user = std::env::var("USER").unwrap_or_default();
    let ok = |id: &str| checks.iter().any(|c| c.id == id && c.ok);
    let (ready, blocked) = if !on {
        (false, "off".to_string())
    } else if !(ok("howdy") && ok("ir_camera")) {
        (false, "no_matcher".into())
    } else if !(ok("pam_howdy") && ok("gate")) {
        (false, "setup".into())
    } else {
        // The gate (root) writes what the lock screen may do; no file yet = it has not run: password first.
        dp_unlock::gate::status(&r, &user).unwrap_or((false, "first_password".into()))
    };
    json!({
        "on": on,
        "strictness": st.settings.unlock.strictness,
        "ready": ready && on,
        "blocked": if ready { "" } else { blocked.as_str() },
        "blocked_text": if ready { "" } else { policy::text_for(&blocked) },
        "checks": checks,
    })
}

fn verdict(v: &Verdict) -> Value {
    let (kind, reason) = match v {
        Verdict::Live => ("live", ""),
        Verdict::Spoof(r) => ("spoof", *r),
        Verdict::Unsure(r) => ("unsure", *r),
    };
    json!({ "live": v.may_unlock(), "verdict": kind, "reason": reason })
}

pub(crate) fn dispatch(st: &mut State, method: &str, args: Value) -> Result<Outcome, Error> {
    Ok(match method {
        "unlock.state" => Outcome::reply(state(st)),
        "unlock.set" => {
            let a: Set = parse(args)?;
            if Strictness::parse(&a.strictness).is_none() {
                return Err(Error::BadArgs(format!(
                    "strictness is relaxed, standard or strict, not {}",
                    a.strictness
                )));
            }
            st.settings.unlock.strictness = a.strictness;
            st.save_settings()?;
            let v = state(st);
            Outcome::with(v.clone(), vec![("unlock.state", v)])
        }
        "unlock.liveness" => {
            let a: Liveness = parse(args)?;
            let strict = Strictness::parse(&a.strictness)
                .ok_or_else(|| Error::BadArgs("strictness".into()))?;
            let frames: Vec<Frame> = a
                .frames
                .into_iter()
                .map(|f| Frame {
                    t_ms: f.t_ms,
                    points: f
                        .points
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&[x, y]| (x, y))
                        .collect(),
                    ir_face: f.ir_face,
                    moire: f.moire,
                    glare: f.glare,
                    bezel: f.bezel,
                })
                .collect();
            let mut steps = vec![];
            for s in a.steps {
                let turn = match s.turn.as_str() {
                    "left" => Turn::Left,
                    "right" => Turn::Right,
                    t => return Err(Error::BadArgs(format!("turn is left or right, not {t}"))),
                };
                steps.push((turn, s.shown_ms));
            }
            let ch = Challenge { steps };
            let v = liveness::check(&frames, strict, (!ch.steps.is_empty()).then_some(&ch));
            Outcome::reply(verdict(&v))
        }
        _ => return Err(Error::UnknownMethod(method.into())),
    })
}
