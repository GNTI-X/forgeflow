use crate::config::ProjectConfig;
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Serialize)]
pub struct BrowserLaunch {
    pub url: String,
    pub program: String,
    pub args: Vec<String>,
    pub pid: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct LiveBoard {
    pub url: String,
    pub started: bool,
}

/// Start the live Notice Board server in the background if it is not already
/// running for `port`. Returns the URL agents and humans can open.
pub fn ensure_live_board(root: &Path, port: u16) -> Result<LiveBoard> {
    if port == 0 {
        bail!("Port must be between 1 and 65535");
    }
    let cfg = ProjectConfig::load(root)?;
    let _ = crate::registry::ProjectRegistry::register_project(root, &cfg);
    if let Some(project) = live_board_project(port) {
        if project == cfg.project_name {
            return Ok(LiveBoard {
                url: board_url(port),
                started: false,
            });
        }
        return Ok(LiveBoard {
            url: format!(
                "{}?project={}",
                board_url(port),
                percent_encode_component(&cfg.project_name)
            ),
            started: false,
        });
    }
    if port_is_listening(port) {
        bail!(
            "Port {port} is already in use by another service. Pass --port <port> to pick another port."
        );
    }

    let exe = env::current_exe().context("Could not resolve the forgeflow executable")?;
    let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut cmd = Command::new(&exe);
    cmd.arg("--dir")
        .arg(&root)
        .arg("board")
        .arg("--serve")
        .arg("--port")
        .arg(port.to_string());
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        cmd.creation_flags(0x0000_0008 | 0x0000_0200);
    }

    cmd.spawn().with_context(|| {
        format!(
            "Failed to start the live Notice Board server using {}",
            exe.display()
        )
    })?;

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(project) = live_board_project(port) {
            if project != cfg.project_name {
                bail!(
                    "Port {port} became occupied by ForgeFlow project `{project}`, not `{}`. Pass --port <port>.",
                    cfg.project_name
                );
            }
            return Ok(LiveBoard {
                url: board_url(port),
                started: true,
            });
        }
        thread::sleep(Duration::from_millis(100));
    }
    bail!(
        "The live Notice Board server did not become ready on port {port}. Try running `forgeflow board --serve --port {port}` to see the error."
    )
}

/// Open `url` in the user's default browser. `FORGEFLOW_BROWSER` can override
/// the browser executable (for example `FORGEFLOW_BROWSER=firefox`).
pub fn open_in_browser(url: &str) -> Result<BrowserLaunch> {
    let candidates = if let Ok(custom) = env::var("FORGEFLOW_BROWSER") {
        let custom = custom.trim();
        if custom.is_empty() {
            platform_browser_candidates(env::consts::OS, url)
        } else {
            vec![(custom.to_string(), vec![url.to_string()])]
        }
    } else {
        platform_browser_candidates(env::consts::OS, url)
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    if env::var_os("FORGEFLOW_BROWSER")
        .map(|v| v.is_empty())
        .unwrap_or(true)
        && env::var_os("DISPLAY").is_none()
        && env::var_os("WAYLAND_DISPLAY").is_none()
        && env::var_os("WSL_DISTRO_NAME").is_none()
    {
        bail!(
            "No graphical display detected. Open this URL manually: {url} (or set FORGEFLOW_BROWSER to force a browser launcher)"
        );
    }

    let mut last_error = None;
    for (program, args) in &candidates {
        match Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                return Ok(BrowserLaunch {
                    url: url.to_string(),
                    program: program.clone(),
                    args: args.clone(),
                    pid: Some(child.id()),
                });
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                last_error = Some(err);
            }
            Err(err) => {
                return Err(err)
                    .with_context(|| format!("Failed to launch browser via `{program}`"));
            }
        }
    }

    let tried = candidates
        .iter()
        .map(|(p, _)| p.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    Err(anyhow!(
        "Could not find a browser launcher (tried: {tried}). Open this URL manually: {url}{}",
        last_error.map(|e| format!(" ({e})")).unwrap_or_default()
    ))
}

pub fn board_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/")
}

/// Percent-encode a single URL query component.
pub fn percent_encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Build a live-board URL that deep-links to a tab, a specific context file,
/// or a tracker item drawer (e.g. `?tab=context&file=docs/ARCH.md`).
pub fn board_deep_url(
    port: u16,
    tab: Option<&str>,
    file: Option<&str>,
    item: Option<&str>,
) -> String {
    let mut params: Vec<String> = Vec::new();
    if let Some(tab) = tab.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(format!("tab={}", percent_encode_component(tab)));
    }
    if let Some(file) = file.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(format!("file={}", percent_encode_component(file)));
    }
    if let Some(item) = item.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(format!("item={}", percent_encode_component(item)));
    }
    let base = board_url(port);
    if params.is_empty() {
        base
    } else {
        format!("{base}?{}", params.join("&"))
    }
}

fn platform_browser_candidates(platform: &str, url: &str) -> Vec<(String, Vec<String>)> {
    match platform {
        "macos" => vec![("open".to_string(), vec![url.to_string()])],
        "windows" => vec![(
            "cmd".to_string(),
            vec![
                "/C".to_string(),
                "start".to_string(),
                String::new(),
                url.to_string(),
            ],
        )],
        _ => vec![
            ("xdg-open".to_string(), vec![url.to_string()]),
            ("gio".to_string(), vec!["open".to_string(), url.to_string()]),
            ("wslview".to_string(), vec![url.to_string()]),
        ],
    }
}

fn port_is_listening(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok()
}

fn live_board_project(port: u16) -> Option<String> {
    let response = http_get(port, "/api/state").ok()?;
    let (headers, body) = response.split_once("\r\n\r\n")?;
    let status = headers.lines().next()?.to_ascii_lowercase();
    if !(status.starts_with("http/1.0 200") || status.starts_with("http/1.1 200")) {
        return None;
    }
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    json.get("updated_at")?;
    json.get("project")?.as_str().map(str::to_string)
}

fn http_get(port: u16, path: &str) -> Result<String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300))?;
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    stream.set_write_timeout(Some(Duration::from_millis(500)))?;
    write!(
        stream,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    )?;
    stream.flush()?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            // A peer that closes right after writing can surface as a reset on
            // some platforms; keep whatever complete response already arrived.
            Err(err) if !buf.is_empty() && err.kind() == std::io::ErrorKind::ConnectionReset => {
                break;
            }
            Err(err) => return Err(err.into()),
        }
    }
    String::from_utf8(buf).context("HTTP response was not valid UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_url_is_loopback() {
        assert_eq!(board_url(4321), "http://127.0.0.1:4321/");
        assert_eq!(percent_encode_component("docs/A B.md"), "docs%2FA%20B.md");
        assert_eq!(
            board_deep_url(4321, Some("context"), Some("docs/ARCH.md"), None),
            "http://127.0.0.1:4321/?tab=context&file=docs%2FARCH.md"
        );
        assert_eq!(
            board_deep_url(4321, Some("board"), None, Some("F-001")),
            "http://127.0.0.1:4321/?tab=board&item=F-001"
        );
        assert_eq!(
            board_deep_url(4321, None, None, None),
            "http://127.0.0.1:4321/"
        );
    }

    #[test]
    fn browser_candidates_cover_platforms() {
        let url = "http://127.0.0.1:4321/";

        let mac = platform_browser_candidates("macos", url);
        assert_eq!(mac[0].0, "open");
        assert_eq!(mac[0].1, vec![url]);

        let win = platform_browser_candidates("windows", url);
        assert_eq!(win[0].0, "cmd");
        assert_eq!(win[0].1, vec!["/C", "start", "", url]);

        let linux = platform_browser_candidates("linux", url);
        assert_eq!(linux[0].0, "xdg-open");
        assert_eq!(linux[0].1, vec![url]);
        assert!(linux.iter().any(|(p, _)| p == "wslview"));
    }

    #[test]
    fn detects_forgeflow_board_api() {
        use std::io::{Read, Write};
        use std::net::{Shutdown, TcpListener};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut req = Vec::new();
            let mut chunk = [0u8; 256];
            while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut chunk).unwrap();
                if n == 0 {
                    break;
                }
                req.extend_from_slice(&chunk[..n]);
            }
            let body = r#"{"project":"demo","updated_at":"now"}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.flush().unwrap();
            let _ = stream.shutdown(Shutdown::Write);
        });

        assert_eq!(live_board_project(port).as_deref(), Some("demo"));
        handle.join().unwrap();
    }
}
