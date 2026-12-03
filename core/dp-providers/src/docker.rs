//! Containers provider: running and stopped containers from the Docker or Podman API socket (read-only GET).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;

use crate::Provider;

/// Matches `type.Container`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Container {
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
}

/// Candidate sockets: $DOCKER_HOST (unix://), Docker's, then rootless Podman's.
fn sockets() -> Vec<PathBuf> {
    let mut out = vec![];
    if let Some(h) = std::env::var("DOCKER_HOST")
        .ok()
        .and_then(|h| h.strip_prefix("unix://").map(PathBuf::from))
    {
        out.push(h);
    }
    out.push("/var/run/docker.sock".into());
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") {
        out.push(PathBuf::from(&run).join("docker.sock"));
        out.push(PathBuf::from(run).join("podman/podman.sock"));
    }
    out
}

/// HTTP/1.0 response -> JSON body.
pub fn body(resp: &str) -> Option<serde_json::Value> {
    let (head, body) = resp.split_once("\r\n\r\n")?;
    head.starts_with("HTTP/1.").then_some(())?;
    head.split_whitespace().nth(1).filter(|c| *c == "200")?;
    serde_json::from_str(body).ok()
}

/// The API's container list -> ours (names without the leading "/").
pub fn parse(list: &serde_json::Value) -> Vec<Container> {
    let s = |c: &serde_json::Value, k: &str| c[k].as_str().unwrap_or_default().to_string();
    list.as_array()
        .into_iter()
        .flatten()
        .map(|c| Container {
            name: c["Names"][0]
                .as_str()
                .unwrap_or_default()
                .trim_start_matches('/')
                .to_string(),
            image: s(c, "Image"),
            state: s(c, "State"),
            status: s(c, "Status"),
        })
        .collect()
}

fn list() -> Option<Vec<Container>> {
    for sock in sockets() {
        let Ok(mut s) = UnixStream::connect(&sock) else {
            continue;
        };
        s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        s.write_all(b"GET /containers/json?all=1 HTTP/1.0\r\nHost: localhost\r\n\r\n")
            .ok()?;
        let mut resp = String::new();
        s.read_to_string(&mut resp).ok()?;
        return body(&resp).map(|v| parse(&v));
    }
    None
}

pub struct Docker;

impl Provider for Docker {
    fn id(&self) -> &'static str {
        "docker"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let got = list();
        Some(
            serde_json::json!({ "available": got.is_some(), "containers": got.unwrap_or_default() }),
        )
    }

    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn http_and_list() {
        let r = "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n[{\"Names\":[\"/web\"],\"Image\":\"nginx\",\"State\":\"running\",\"Status\":\"Up 2 hours\"}]";
        let c = super::parse(&super::body(r).unwrap());
        assert_eq!(
            (c[0].name.as_str(), c[0].state.as_str()),
            ("web", "running")
        );
        assert!(super::body("HTTP/1.0 500 Oops\r\n\r\n[]").is_none());
    }
}
