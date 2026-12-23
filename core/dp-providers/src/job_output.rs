//! Job output: runs one command with a time limit and returns its exit code and (capped) output; never waits on
//! processes it left running in the background.

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long to wait for the pipes to close once the command itself is done. They only stay open when it left
/// something in the background that still holds them.
const PIPE_GRACE: Duration = Duration::from_millis(300);

struct Pipe {
    text: Arc<Mutex<Vec<u8>>>,
    closed: Receiver<()>,
}

/// Reads `from` on a thread, keeping the first `cap` bytes. It reads on past the cap, and after `text` stopped waiting,
/// so whoever still writes is neither blocked by a full pipe nor killed by a closed one.
fn follow(mut from: impl Read + Send + 'static, cap: usize) -> Pipe {
    let text = Arc::new(Mutex::new(vec![]));
    let (tx, closed) = channel();
    let kept = text.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            match from.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let mut t = kept.lock().unwrap();
                    let room = cap.saturating_sub(t.len()).min(n);
                    t.extend_from_slice(&buf[..room]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = tx.send(());
    });
    Pipe { text, closed }
}

impl Pipe {
    /// What arrived by the time the pipe closed, or by `until`.
    fn text(self, until: Instant) -> String {
        let left = until.saturating_duration_since(Instant::now());
        let _ = self.closed.recv_timeout(left);
        let t = self.text.lock().unwrap();
        String::from_utf8_lossy(&t).into_owned()
    }
}

/// Output of a command: (exit code, stdout, stderr). After `limit` it is killed with everything it started.
pub(crate) fn output(cmd: &mut Command, limit: Duration) -> Result<(i32, String, String), String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0) // its own group, so the time limit reaches its children too
        .spawn()
        .map_err(|e| e.to_string())?;
    let out = follow(child.stdout.take().expect("piped"), 256 * 1024);
    let err = follow(child.stderr.take().expect("piped"), 64 * 1024);
    let start = Instant::now();
    let code = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st.code().unwrap_or(-1);
        }
        if start.elapsed() > limit {
            // Not reaped yet, so the id is still this child's (and its group's).
            unsafe { libc::killpg(child.id() as libc::pid_t, libc::SIGKILL) };
            child.wait().ok();
            return Err(format!("took longer than {} s", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let until = Instant::now() + PIPE_GRACE;
    Ok((code, out.text(until), err.text(until)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(cmd: &str, limit: Duration) -> Result<(i32, String, String), String> {
        output(Command::new("sh").args(["-c", cmd]), limit)
    }

    #[test]
    fn a_background_process_does_not_hold_the_job() {
        let start = Instant::now();
        let r = sh("sleep 20 & echo started $!", Duration::from_secs(10)).unwrap();
        assert!(start.elapsed() < Duration::from_secs(5));
        assert_eq!(r.0, 0);
        let pid: i32 =
            r.1.trim()
                .strip_prefix("started ")
                .unwrap()
                .parse()
                .unwrap();
        // The user asked for it to run in the background: it is still there.
        assert_eq!(unsafe { libc::kill(pid, libc::SIGKILL) }, 0);
    }

    #[test]
    fn the_time_limit_reaches_children() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("late");
        let cmd = format!("(sleep 1; touch '{}') & wait", f.display());
        let r = sh(&cmd, Duration::from_millis(200));
        assert!(r.unwrap_err().starts_with("took longer"));
        std::thread::sleep(Duration::from_millis(1300));
        assert!(!f.exists(), "the child outlived the limit");
    }

    #[test]
    fn long_and_odd_output_is_capped_not_fatal() {
        let cmd = "head -c 600000 /dev/zero | tr '\\0' x; printf '\\377' >&2; exit 4";
        let (code, out, err) = sh(cmd, Duration::from_secs(10)).unwrap();
        assert_eq!((code, out.len()), (4, 256 * 1024));
        assert_eq!(err, "\u{fffd}");
    }
}
