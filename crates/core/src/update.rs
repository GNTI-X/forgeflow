//! Cached update checks and agent-facing update notices.
//!
//! ForgeFlow never updates itself silently. `forgeflow status --compact`
//! (run by the Claude Code SessionStart hook), the MCP `initialize`
//! instructions, and the MCP `project_status` tool all surface a short
//! notice telling the coding agent to ask the user whether to update.
//! When the user agrees, `forgeflow update` performs the verified download.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_UPDATE_FEED: &str =
    "https://api.github.com/repos/GNTI-X/forgeflow/releases/latest";
pub const UPDATE_FEED_ENV: &str = "FORGEFLOW_UPDATE_FEED";
pub const DISABLE_UPDATE_CHECK_ENV: &str = "FORGEFLOW_DISABLE_UPDATE_CHECK";
pub const CACHE_DIR_ENV: &str = "FORGEFLOW_CACHE_DIR";
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;
pub const FAILURE_RETRY_SECS: u64 = 60 * 60;
pub const RELEASES_PAGE: &str = "https://github.com/GNTI-X/forgeflow/releases";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub latest_version: String,
    pub release_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct UpdateCache {
    checked_at: u64,
    latest_version: Option<String>,
    release_url: Option<String>,
}

/// Root cache directory used for update-check state (honors `FORGEFLOW_CACHE_DIR`).
pub fn forgeflow_cache_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os(CACHE_DIR_ENV).filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    if let Some(dir) = dirs::cache_dir() {
        return Some(dir.join("forgeflow"));
    }
    dirs::home_dir().map(|home| home.join(".cache").join("forgeflow"))
}

fn update_check_disabled() -> bool {
    env::var(DISABLE_UPDATE_CHECK_ENV)
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Check for a newer release using the cache (refreshing it when stale) and
/// environment configuration. Network errors are swallowed; None means the
/// latest version could not be determined.
pub fn check_for_update(current: &str) -> Option<UpdateInfo> {
    if update_check_disabled() {
        return None;
    }
    let cache_dir = forgeflow_cache_dir()?;
    let feed_url = env::var(UPDATE_FEED_ENV).unwrap_or_else(|_| DEFAULT_UPDATE_FEED.to_string());
    check_for_update_with(current, &cache_dir, &feed_url, now_secs(), false)
}

/// Like [`check_for_update`], but ignores the cache freshness window. Used by
/// `forgeflow update` after the user explicitly asked for an update check.
pub fn check_for_update_force(current: &str) -> Option<UpdateInfo> {
    let cache_dir = forgeflow_cache_dir()?;
    let feed_url = env::var(UPDATE_FEED_ENV).unwrap_or_else(|_| DEFAULT_UPDATE_FEED.to_string());
    check_for_update_with(current, &cache_dir, &feed_url, now_secs(), true)
}

/// Read the cached update result without any network access.
pub fn cached_update_info(current: &str) -> Option<UpdateInfo> {
    if update_check_disabled() {
        return None;
    }
    let cache_dir = forgeflow_cache_dir()?;
    let cache = read_cache(&cache_dir)?;
    info_from_cache(current, &cache)
}

/// Testable core of the update check.
pub fn check_for_update_with(
    current: &str,
    cache_dir: &Path,
    feed_url: &str,
    now: u64,
    force: bool,
) -> Option<UpdateInfo> {
    let cached = read_cache(cache_dir);
    let fresh = cached
        .as_ref()
        .map(|cache| {
            let ttl = if cache.latest_version.is_some() {
                CHECK_INTERVAL_SECS
            } else {
                FAILURE_RETRY_SECS
            };
            now >= cache.checked_at && now - cache.checked_at < ttl
        })
        .unwrap_or(false);

    let cache = if fresh && !force {
        cached?
    } else {
        match fetch_latest_release_quick(feed_url) {
            Ok(release) => {
                let entry = UpdateCache {
                    checked_at: now,
                    latest_version: Some(release.latest_version),
                    release_url: Some(release.release_url),
                };
                write_cache(cache_dir, &entry);
                entry
            }
            Err(_) => {
                let mut entry = cached.unwrap_or_default();
                entry.checked_at = now;
                write_cache(cache_dir, &entry);
                entry
            }
        }
    };

    info_from_cache(current, &cache)
}

fn info_from_cache(current: &str, cache: &UpdateCache) -> Option<UpdateInfo> {
    let latest_version = cache.latest_version.clone()?;
    let current_norm = normalize_version(current).ok()?;
    let release_url = cache
        .release_url
        .clone()
        .unwrap_or_else(|| default_release_url(&latest_version));
    Some(UpdateInfo {
        current_version: current_norm.clone(),
        update_available: version_is_newer(&latest_version, &current_norm),
        latest_version,
        release_url,
    })
}

/// Agent-facing instruction. Always tells the agent to ask the user first.
pub fn update_notice(info: &UpdateInfo) -> String {
    format!(
        "ForgeFlow v{} is available (you are on v{}). Tell the user a newer ForgeFlow release is available and ask whether they want to update. Only if the user explicitly agrees, run `forgeflow update` (then `forgeflow upgrade` to refresh project skills). Never update without the user's approval. Release notes: {}",
        info.latest_version, info.current_version, info.release_url
    )
}

/// Default release page URL for a normalized version string.
pub fn default_release_url(version: &str) -> String {
    format!("https://github.com/GNTI-X/forgeflow/releases/tag/v{version}")
}

/// Fetch the latest release from a JSON feed (GitHub Releases API, npm
/// registry `latest` endpoint) or a plain-text version body.
pub fn fetch_latest_release(feed_url: &str) -> Result<ReleaseInfo> {
    fetch_release_with_timeout(feed_url, 5, 15)
}

fn fetch_latest_release_quick(feed_url: &str) -> Result<ReleaseInfo> {
    fetch_release_with_timeout(feed_url, 1, 2)
}

fn fetch_release_with_timeout(
    feed_url: &str,
    connect_timeout: u32,
    max_time: u32,
) -> Result<ReleaseInfo> {
    let connect = connect_timeout.to_string();
    let max = max_time.to_string();
    let output = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--connect-timeout",
            &connect,
            "--max-time",
            &max,
            "-H",
            "User-Agent: forgeflow",
            "-H",
            "Accept: application/json",
            feed_url,
        ])
        .output()
        .context("Failed to run `curl` for the update check")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("Update feed request failed: {}", stderr.trim());
    }
    let body = String::from_utf8_lossy(&output.stdout);
    parse_release_payload(&body)
}

/// Parse a GitHub Releases JSON payload, npm `latest` JSON payload, or a bare
/// version string into normalized release info.
pub fn parse_release_payload(body: &str) -> Result<ReleaseInfo> {
    let trimmed = body.trim();
    if trimmed.starts_with('{') {
        let value: serde_json::Value =
            serde_json::from_str(trimmed).context("Update feed returned invalid JSON")?;
        let raw = value
            .get("tag_name")
            .or_else(|| value.get("version"))
            .and_then(|value| value.as_str())
            .context("Update feed JSON has no `tag_name` or `version` field")?;
        let latest_version = normalize_version(raw)?;
        let release_url = value
            .get("html_url")
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|url| url.starts_with("https://"))
            .map(str::to_string)
            .unwrap_or_else(|| default_release_url(&latest_version));
        Ok(ReleaseInfo {
            latest_version,
            release_url,
        })
    } else {
        let latest_version = normalize_version(trimmed)?;
        Ok(ReleaseInfo {
            release_url: default_release_url(&latest_version),
            latest_version,
        })
    }
}

fn cache_file(cache_dir: &Path) -> PathBuf {
    cache_dir.join("update-check.json")
}

fn read_cache(cache_dir: &Path) -> Option<UpdateCache> {
    let raw = fs::read(cache_file(cache_dir)).ok()?;
    serde_json::from_slice(&raw).ok()
}

fn write_cache(cache_dir: &Path, cache: &UpdateCache) {
    if fs::create_dir_all(cache_dir).is_err() {
        return;
    }
    if let Ok(json) = serde_json::to_vec(cache) {
        let _ = fs::write(cache_file(cache_dir), json);
    }
}

/// Normalize a version string: trim, strip a leading `v`, reject non-semver.
pub fn normalize_version(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    parse_version(stripped)?;
    Ok(stripped.to_string())
}

fn parse_version(raw: &str) -> Result<Version> {
    let raw = raw.trim();
    let core_and_pre = raw.split('+').next().unwrap_or(raw);
    let (core, pre) = match core_and_pre.split_once('-') {
        Some((core, pre)) => (core, Some(pre.to_string())),
        None => (core_and_pre, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        bail!("`{raw}` is not a major.minor.patch version");
    }
    let parse_num = |part: &str| -> Result<u64> {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            bail!("`{raw}` has a non-numeric version component");
        }
        part.parse::<u64>()
            .with_context(|| format!("`{raw}` has an out-of-range version component"))
    };
    let mut nums = [0u64; 3];
    for (index, part) in parts.iter().enumerate() {
        nums[index] = parse_num(part)?;
    }
    if let Some(pre) = &pre {
        if pre.is_empty()
            || pre.split('.').any(|id| {
                id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
        {
            bail!("`{raw}` has an invalid pre-release identifier");
        }
    }
    Ok(Version {
        major: nums[0],
        minor: nums[1],
        patch: nums[2],
        pre,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<String>,
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| compare_prerelease(self.pre.as_deref(), other.pre.as_deref()))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(left), Some(right)) => {
            let left_ids: Vec<&str> = left.split('.').collect();
            let right_ids: Vec<&str> = right.split('.').collect();
            for (a, b) in left_ids.iter().zip(right_ids.iter()) {
                let a_num = a.chars().all(|c| c.is_ascii_digit());
                let b_num = b.chars().all(|c| c.is_ascii_digit());
                let ord = match (a_num, b_num) {
                    (true, true) => {
                        let a_val = a.trim_start_matches('0');
                        let b_val = b.trim_start_matches('0');
                        a_val.len().cmp(&b_val.len()).then_with(|| a_val.cmp(b_val))
                    }
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    (false, false) => a.cmp(b),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            left_ids.len().cmp(&right_ids.len())
        }
    }
}

/// True when `latest` is a strictly newer SemVer than `current`.
pub fn version_is_newer(latest: &str, current: &str) -> bool {
    let Ok(latest) = parse_version(&normalize_version(latest).unwrap_or_default()) else {
        return false;
    };
    let Ok(current) = parse_version(&normalize_version(current).unwrap_or_default()) else {
        return false;
    };
    latest > current
}

/// Release target triple for the current platform/architecture.
pub fn release_target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => Some("aarch64-unknown-linux-gnu"),
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        ("macos", "x86_64") => Some("x86_64-apple-darwin"),
        ("windows", "x86_64") => Some("x86_64-pc-windows-msvc"),
        _ => None,
    }
}

/// Whether the release publishes a prebuilt ONNX asset for `target`.
///
/// `ort-sys` 2.0.0-rc.13 ships ONNX Runtime binaries for Linux x86_64 and
/// aarch64, macOS arm64 (CoreML), and Windows x64 (DirectML) only; there is
/// no `x86_64-apple-darwin` distribution.
pub fn target_has_onnx_prebuilt(target: &str) -> bool {
    matches!(
        target,
        "x86_64-unknown-linux-gnu"
            | "aarch64-unknown-linux-gnu"
            | "aarch64-apple-darwin"
            | "x86_64-pc-windows-msvc"
    )
}

/// Asset filename for a CLI build (`forgeflow-<target>` or
/// `forgeflow-onnx-<target>`, with `.exe` on Windows). Returns `None` when
/// the running build has no published asset for its platform.
pub fn cli_asset_name(onnx: bool) -> Option<String> {
    let target = release_target()?;
    let stem = if onnx {
        if !target_has_onnx_prebuilt(target) {
            return None;
        }
        format!("forgeflow-onnx-{target}")
    } else {
        format!("forgeflow-{target}")
    };
    Some(format!("{stem}{}", env::consts::EXE_SUFFIX))
}

/// Filename of the companion runtime DLL published alongside the ONNX CLI on
/// Windows. `ort-sys` statically links ONNX Runtime, but its DirectML build
/// imports `DirectML.dll` at load time, so the DLL has to sit next to
/// `forgeflow.exe` (or `forgeflow-onnx.exe`) to be found.
pub fn onnx_companion_asset_name(target: &str) -> Option<String> {
    (target == "x86_64-pc-windows-msvc")
        .then(|| "forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll".to_string())
}

/// Download filename and install filename of the companion runtime DLL for
/// the current platform, or `None` when this platform's ONNX binary is
/// self-contained.
pub fn onnx_companion_runtime() -> Option<(String, &'static str)> {
    let target = release_target()?;
    onnx_companion_asset_name(target).map(|asset| (asset, "DirectML.dll"))
}

/// Asset filename for the desktop Mission Control build.
pub fn desktop_asset_name() -> Option<String> {
    let target = release_target()?;
    Some(format!(
        "forgeflow-desktop-{target}{}",
        env::consts::EXE_SUFFIX
    ))
}

/// URL of a release asset for `version` (normalized, without leading `v`).
pub fn release_asset_url(version: &str, asset: &str) -> String {
    format!("https://github.com/GNTI-X/forgeflow/releases/download/v{version}/{asset}")
}

/// URL of the checksum manifest published alongside release assets.
pub fn release_checksums_url(version: &str) -> String {
    format!("https://github.com/GNTI-X/forgeflow/releases/download/v{version}/SHA256SUMS")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;
    use tempfile::tempdir;

    fn serve_once(body: &'static str) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://{addr}/latest"), handle)
    }

    fn curl_available() -> bool {
        Command::new("curl")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    #[test]
    fn compares_versions_with_semver_rules() {
        assert!(version_is_newer("0.1.3", "0.1.2"));
        assert!(version_is_newer("v0.2.0", "0.1.9"));
        assert!(version_is_newer("1.0.0", "0.99.99"));
        assert!(!version_is_newer("0.1.2", "0.1.2"));
        assert!(!version_is_newer("0.1.1", "0.1.2"));
        assert!(version_is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(!version_is_newer("1.0.0-rc.1", "1.0.0"));
        assert!(version_is_newer("1.0.0-rc.2", "1.0.0-rc.1"));
        assert!(version_is_newer("1.0.0-rc.10", "1.0.0-rc.2"));
        assert!(version_is_newer("1.0.0-alpha.1", "1.0.0-alpha"));
        assert!(!version_is_newer("not-a-version", "0.1.2"));
    }

    #[test]
    fn parses_github_npm_and_plain_payloads() {
        let github = parse_release_payload(
            r#"{"tag_name":"v0.2.0","html_url":"https://github.com/GNTI-X/forgeflow/releases/tag/v0.2.0"}"#,
        )
        .unwrap();
        assert_eq!(github.latest_version, "0.2.0");
        assert_eq!(
            github.release_url,
            "https://github.com/GNTI-X/forgeflow/releases/tag/v0.2.0"
        );

        let npm = parse_release_payload(r#"{"version":"0.3.0"}"#).unwrap();
        assert_eq!(npm.latest_version, "0.3.0");
        assert_eq!(npm.release_url, default_release_url("0.3.0"));

        let plain = parse_release_payload(" v0.4.0\n").unwrap();
        assert_eq!(plain.latest_version, "0.4.0");

        let bad = parse_release_payload(r#"{"name":"no version"}"#).unwrap_err();
        assert!(bad.to_string().contains("tag_name"));
        assert!(parse_release_payload("banana").is_err());
    }

    #[test]
    fn fetches_caches_and_reuses_update_info() {
        if !curl_available() {
            return;
        }
        let dir = tempdir().unwrap();
        let (url, handle) =
            serve_once(r#"{"tag_name":"v9.9.9","html_url":"https://example.test/release"}"#);
        let info = check_for_update_with("0.1.2", dir.path(), &url, 1_000, false).unwrap();
        handle.join().unwrap();
        assert_eq!(info.current_version, "0.1.2");
        assert_eq!(info.latest_version, "9.9.9");
        assert!(info.update_available);
        assert_eq!(info.release_url, "https://example.test/release");

        let cached = read_cache(dir.path()).unwrap();
        assert_eq!(cached.checked_at, 1_000);
        assert_eq!(cached.latest_version.as_deref(), Some("9.9.9"));

        // A fresh cache must be reused without touching the (now closed) feed.
        let reused = check_for_update_with("0.1.2", dir.path(), &url, 1_100, false).unwrap();
        assert!(reused.update_available);
        assert_eq!(reused.latest_version, "9.9.9");

        let notice = update_notice(&info);
        assert!(notice.contains("v9.9.9"));
        assert!(notice.contains("v0.1.2"));
        assert!(notice.contains("ask whether they want to update"));
        assert!(notice.contains("Never update without the user's approval"));
    }

    #[test]
    fn refreshes_stale_cache_and_handles_unavailable_latest() {
        if !curl_available() {
            return;
        }
        let dir = tempdir().unwrap();
        let (url, handle) = serve_once(r#"{"tag_name":"v0.1.2"}"#);
        let info = check_for_update_with("0.1.2", dir.path(), &url, 5_000, false).unwrap();
        handle.join().unwrap();
        assert!(!info.update_available);
        assert_eq!(info.latest_version, "0.1.2");

        let dir2 = tempdir().unwrap();
        let (url2, handle2) = serve_once(r#"{"tag_name":"v0.2.0"}"#);
        let info2 = check_for_update_with("0.1.2", dir2.path(), &url2, 100, false).unwrap();
        handle2.join().unwrap();
        assert!(info2.update_available);

        // Force bypasses the fresh cache and keeps the last known version if the feed fails.
        let fallback =
            check_for_update_with("0.1.2", dir2.path(), "http://127.0.0.1:1/nope", 200, true)
                .unwrap();
        assert!(fallback.update_available);
        assert_eq!(fallback.latest_version, "0.2.0");
        assert_eq!(read_cache(dir2.path()).unwrap().checked_at, 200);
    }

    #[test]
    fn failed_fetch_without_cache_returns_none_and_short_ttl() {
        let dir = tempdir().unwrap();
        let info = check_for_update_with("0.1.2", dir.path(), "not a url", 42, false);
        assert!(info.is_none());
        let cache = read_cache(dir.path()).unwrap();
        assert_eq!(cache.checked_at, 42);
        assert!(cache.latest_version.is_none());
    }

    #[test]
    fn asset_names_include_platform_and_onnx_variants() {
        if let Some(target) = release_target() {
            let suffix = env::consts::EXE_SUFFIX;
            assert_eq!(
                cli_asset_name(false).unwrap(),
                format!("forgeflow-{target}{suffix}")
            );
            if target_has_onnx_prebuilt(target) {
                assert_eq!(
                    cli_asset_name(true).unwrap(),
                    format!("forgeflow-onnx-{target}{suffix}")
                );
            } else {
                assert!(cli_asset_name(true).is_none());
            }
            assert_eq!(
                desktop_asset_name().unwrap(),
                format!("forgeflow-desktop-{target}{suffix}")
            );
        }
        assert!(target_has_onnx_prebuilt("x86_64-unknown-linux-gnu"));
        assert!(target_has_onnx_prebuilt("aarch64-unknown-linux-gnu"));
        assert!(target_has_onnx_prebuilt("aarch64-apple-darwin"));
        assert!(target_has_onnx_prebuilt("x86_64-pc-windows-msvc"));
        assert!(!target_has_onnx_prebuilt("x86_64-apple-darwin"));
        assert_eq!(
            onnx_companion_asset_name("x86_64-pc-windows-msvc").as_deref(),
            Some("forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll")
        );
        assert!(onnx_companion_asset_name("x86_64-unknown-linux-gnu").is_none());
        assert!(onnx_companion_asset_name("aarch64-apple-darwin").is_none());
        if let Some(target) = release_target() {
            let expected = onnx_companion_asset_name(target).map(|asset| (asset, "DirectML.dll"));
            assert_eq!(onnx_companion_runtime(), expected);
        }
        assert!(release_asset_url("0.1.2", "forgeflow-x").ends_with("/v0.1.2/forgeflow-x"));
        assert!(release_checksums_url("0.1.2").ends_with("/v0.1.2/SHA256SUMS"));
    }
}
