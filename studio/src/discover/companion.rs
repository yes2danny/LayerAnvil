//! Optional Bambuddy handoff. Only the fixed local review container is eligible.
//! The studio never receives browser cookies, account credentials or printer keys.
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::mpsc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub(super) enum Status {
    #[default]
    Offline,
    Setup,
    Configured,
    Unknown,
}

const CONTAINER: &str = "layeranvil-bridge-review-1";
const IMAGE: &str = "layeranvil-bambuddy:08m";
const FORMAT: &str = r#"{{.Id}} {{.State.Status}} {{.Config.Image}} {{index .Config.Labels "com.docker.compose.project"}} {{index .Config.Labels "com.docker.compose.service"}} {{.HostConfig.NetworkMode}} {{json .HostConfig.PortBindings}}"#;

// No DNS, redirects, proxy, stored session or caller-selected host. Send HTTP/1.0
// with Connection: close so responses from the local server need no persistent
// connection. Limit header and payload sizes even if another app holds this port.
fn request(path: &str) -> Result<Vec<u8>> {
    let timeout = Duration::from_secs(1);
    let deadline = Instant::now() + timeout;
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], 18483)), timeout)?;
    stream.set_write_timeout(Some(timeout))?;
    write!(
        stream,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:18483\r\nConnection: close\r\n\r\n"
    )?;
    let mut response = Vec::new();
    let mut block = [0u8; 2048];
    while response.len() < 18 * 1024 {
        let remaining = deadline.saturating_duration_since(Instant::now());
        ensure!(!remaining.is_zero(), "Local connection timed out.");
        stream.set_read_timeout(Some(remaining))?;
        let count = stream.read(&mut block)?;
        if count == 0 {
            break;
        }
        response.extend_from_slice(&block[..count]);
        if path == "/health" && response.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    Ok(response)
}

fn response(data: &[u8]) -> Option<(&str, &[u8])> {
    let end = data.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&data[..end]).ok()?;
    let mut status = head.lines().next()?.split_ascii_whitespace();
    if !matches!(status.next()?, "HTTP/1.0" | "HTTP/1.1") || status.next()? != "200" {
        return None;
    }
    Some((head, &data[end + 4..]))
}

fn marker(raw: &[u8]) -> bool {
    let Some((head, _)) = response(raw) else {
        return false;
    };
    let mut headers = head
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case("X-LayerAnvil-Handoff"))
        .map(|(_, v)| v.trim());
    headers.next() == Some("1") && headers.next().is_none()
}

fn check(get: impl Fn(&str) -> Result<Vec<u8>>) -> Status {
    if !get("/health").is_ok_and(|v| marker(&v)) {
        return Status::Offline;
    }
    let Some(raw) = get("/api/v1/auth/status").ok() else {
        return Status::Unknown;
    };
    let Some((_, data)) = response(&raw) else {
        return Status::Unknown;
    };
    if data.len() > 2048 {
        return Status::Unknown;
    }
    match serde_json::from_slice::<Value>(data)
        .ok()
        .and_then(|v| v["requires_setup"].as_bool())
    {
        Some(true) => Status::Setup,
        Some(false) => Status::Configured,
        None => Status::Unknown,
    }
}
pub(super) fn status() -> Status {
    check(request)
}

type Docker = fn(&[&str], u64) -> Result<String>;
#[cfg(windows)]
fn docker(args: &[&str], timeout: u64) -> Result<String> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    let base = std::env::var_os("ProgramFiles").context("Docker Desktop not found.")?;
    let path = std::path::PathBuf::from(base).join("Docker/Docker/resources/bin/docker.exe");
    ensure!(
        path.is_absolute() && path.is_file(),
        "Docker Desktop not found."
    );
    let mut child = Command::new(path)
        .args([
            "--host",
            "npipe:////./pipe/dockerDesktopLinuxEngine",
            "container",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(timeout);
    loop {
        if let Some(exit) = child.try_wait()? {
            ensure!(
                exit.success(),
                "Check Docker Desktop and the local review container."
            );
            let mut out = String::new();
            child
                .stdout
                .take()
                .context("Missing Docker output.")?
                .take(4097)
                .read_to_string(&mut out)?;
            ensure!(out.len() <= 4096, "Unexpected Docker response.");
            return Ok(out.trim().to_owned());
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Docker Desktop timed out.");
        }
        thread::sleep(Duration::from_millis(40));
    }
}

#[cfg(not(windows))]
fn docker(_args: &[&str], _timeout: u64) -> Result<String> {
    bail!("Automatic companion startup requires Windows Docker Desktop.")
}

fn inspect(run: &impl Fn(&[&str], u64) -> Result<String>) -> Result<(String, String)> {
    let raw = run(&["inspect", "--format", FORMAT, CONTAINER], 10)?;
    let fields = raw.splitn(7, ' ').collect::<Vec<_>>();
    let [id, state, image, project, service, network, ports] = fields.as_slice() else {
        bail!("Invalid companion configuration.")
    };
    ensure!(
        id.len() == 64
            && id.bytes().all(|c| c.is_ascii_hexdigit())
            && *image == IMAGE
            && *project == "layeranvil-bridge"
            && *service == "review"
            && *network == "layeranvil-bridge_default"
            && serde_json::from_str::<Value>(ports)?
                == json!({"8000/tcp":[{"HostIp":"127.0.0.1","HostPort":"18483"}]}),
        "Unexpected companion configuration."
    );
    Ok((id.to_string(), state.to_string()))
}

fn start(run: &impl Fn(&[&str], u64) -> Result<String>) -> Result<Option<String>> {
    let (id, state) = inspect(run)?;
    match state.as_str() {
        "running" => Ok(None),
        "created" | "exited" => {
            run(&["start", &id], 60)?;
            Ok(Some(id))
        }
        _ => bail!("Companion is unavailable."),
    }
}

fn stop_if(run: &impl Fn(&[&str], u64) -> Result<String>, owner: Option<&str>) -> Result<()> {
    let (id, state) = inspect(run)?;
    ensure!(
        owner.is_none_or(|s| s == id),
        "The companion changed since startup."
    );
    if state == "running" {
        run(&["stop", "--time", "30", &id], 45)?;
    }
    Ok(())
}

pub fn stop() -> Result<()> {
    stop_if(&(docker as Docker), None)
}

/// Only stop an instance started by this guard. Initial inspection and startup
/// run off the UI thread. Closing the window during startup still cleans up.
pub struct Guard {
    cancel: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.cancel.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn companion() -> Result<Guard> {
    let (cancel, rx) = mpsc::channel();
    let worker = thread::Builder::new()
        .name("Local review companion".into())
        .spawn(move || {
            let run = docker as Docker;
            let Ok(Some(id)) = start(&run) else {
                return;
            };
            // The Discover view checks readiness independently and remains usable offline.
            let _ = rx.recv();
            if stop_if(&run, Some(&id)).is_err() {
                eprintln!("Could not stop the companion. Check Docker Desktop.");
            }
        })?;
    Ok(Guard {
        cancel,
        worker: Some(worker),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn require_handoff_marker_and_boolean_setup() {
        assert_eq!(
            check(|path| {
                assert_eq!(path, "/health");
                Ok(b"HTTP/1.1 200 OK\r\n\r\n".to_vec())
            }),
            Status::Offline
        );
        assert!(!marker(
            b"HTTP/1.1 302 Found\r\nX-LayerAnvil-Handoff: 1\r\n\r\n"
        ));
        for (body, expected) in [
            ("true", Status::Setup),
            ("false", Status::Configured),
            ("\"false\"", Status::Unknown),
        ] {
            let state = check(|path| {
                Ok(if path == "/health" {
                    b"HTTP/1.1 200 OK\r\nX-LayerAnvil-Handoff: 1\r\n\r\n".to_vec()
                } else {
                    assert_eq!(path, "/api/v1/auth/status");
                    format!("HTTP/1.1 200 OK\r\n\r\n{{\"requires_setup\":{body}}}").into_bytes()
                })
            });
            assert_eq!(state, expected);
        }
    }

    fn metadata(id: &str, state: &str) -> String {
        format!(
            "{id} {state} {IMAGE} layeranvil-bridge review layeranvil-bridge_default {}",
            json!({"8000/tcp":[{"HostIp":"127.0.0.1","HostPort":"18483"}]})
        )
    }

    #[test]
    fn only_verified_owned_instance_is_stopped() -> Result<()> {
        let id = "a".repeat(64);
        let calls = RefCell::new(Vec::new());
        let config = RefCell::new(metadata(&id, "exited"));
        let run = |args: &[&str], timeout: u64| {
            calls.borrow_mut().push((args.join(" "), timeout));
            Ok(config.borrow().clone())
        };
        assert_eq!(start(&run)?, Some(id.clone()));
        assert_eq!(calls.borrow().last().unwrap(), &(format!("start {id}"), 60));
        *config.borrow_mut() = metadata(&id, "running");
        assert!(start(&run)?.is_none());
        assert!(stop_if(&run, Some(&"b".repeat(64))).is_err());
        assert!(calls.borrow().last().unwrap().0.starts_with("inspect "));
        stop_if(&run, Some(&id))?;
        assert_eq!(
            calls.borrow().last().unwrap(),
            &(format!("stop --time 30 {id}"), 45)
        );
        for (from, to) in [
            ("127.0.0.1", "0.0.0.0"),
            (IMAGE, "other"),
            ("bridge_default", "bridge_host"),
            (" review ", " proxy "),
        ] {
            *config.borrow_mut() = metadata(&id, "exited").replace(from, to);
            assert!(start(&run).is_err());
            assert!(stop_if(&run, None).is_err());
            assert!(calls.borrow().last().unwrap().0.starts_with("inspect "));
        }
        Ok(())
    }
}
