//! Read-only adapters for local coding-agent session stores.
//!
//! ForgeFlow never copies transcripts into the repository. This module reads the
//! local stores that installed harnesses already keep on disk, normalizes the latest
//! user request / assistant stopping point / resume hint, and leaves the raw data
//! where it is. Missing stores, locked databases, and unknown schema revisions are
//! skipped gracefully so `forgeflow handoff` works on any machine.

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Canonical harness identifiers in display order.
pub const HARNESSES: &[&str] = &[
    "opencode",
    "claude-code",
    "codex",
    "antigravity",
    "antigravity-cli",
    "copilot",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HarnessSession {
    pub harness: String,
    pub session_id: String,
    pub title: String,
    pub cwd: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub step_count: Option<u64>,
    pub last_user: Option<String>,
    pub last_assistant: Option<String>,
    pub resume: String,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default)]
    pub source_path: Option<String>,
}

/// Resolve a CLI/MCP harness filter into canonical harness names.
/// Accepts comma-separated aliases; `None` means an unknown token was supplied.
pub fn parse_harness_filter(filter: &str) -> Option<Vec<&'static str>> {
    let trimmed = filter.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "all" {
        return Some(HARNESSES.to_vec());
    }
    let mut wanted: HashSet<&'static str> = HashSet::new();
    for raw in trimmed.split(',') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        match token {
            "opencode" => {
                wanted.insert("opencode");
            }
            "claude" | "claude-code" | "claudecode" | "claude_code" => {
                wanted.insert("claude-code");
            }
            "codex" => {
                wanted.insert("codex");
            }
            "antigravity" | "agy" => {
                wanted.insert("antigravity");
                wanted.insert("antigravity-cli");
            }
            "antigravity-cli" | "antigravity_cli" | "agy-cli" => {
                wanted.insert("antigravity-cli");
            }
            "copilot" | "github-copilot" | "github_copilot" | "gh-copilot" => {
                wanted.insert("copilot");
            }
            _ => return None,
        }
    }
    if wanted.is_empty() {
        return None;
    }
    Some(
        HARNESSES
            .iter()
            .copied()
            .filter(|h| wanted.contains(h))
            .collect(),
    )
}

/// Collect recent sessions from every requested harness under `home`.
/// Adapters bound their own scans to `scan_limit` candidates and never mutate stores.
pub fn discover_sessions(home: &Path, scan_limit: usize, targets: &[&str]) -> Vec<HarnessSession> {
    let limit = scan_limit.max(1);
    let mut sessions = Vec::new();
    for harness in HARNESSES {
        if !targets.contains(harness) {
            continue;
        }
        let mut found = match *harness {
            "opencode" => scan_opencode(home, limit),
            "claude-code" => scan_claude(home, limit),
            "codex" => scan_codex(home, limit),
            "antigravity" => scan_antigravity(
                home,
                "antigravity",
                &home.join(".gemini/antigravity"),
                limit,
            ),
            "antigravity-cli" => scan_antigravity(
                home,
                "antigravity-cli",
                &home.join(".gemini/antigravity-cli"),
                limit,
            ),
            "copilot" => scan_copilot(home, limit),
            _ => Vec::new(),
        };
        found.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        found.truncate(limit);
        sessions.extend(found);
    }
    sessions
}

fn open_ro(path: &Path) -> Option<Connection> {
    if !path.is_file() {
        return None;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags).ok()?;
    let _ = conn.busy_timeout(Duration::from_millis(300));
    Some(conn)
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalize a snippet for one-line markdown output and cap its length.
pub fn clean_snippet(s: &str, max_chars: usize) -> String {
    let collapsed = collapse_ws(s);
    truncate_chars(&collapsed, max_chars)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn nonempty(snippet: String) -> Option<String> {
    if snippet.is_empty() {
        None
    } else {
        Some(snippet)
    }
}

fn file_mtime(path: &Path) -> DateTime<Utc> {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).unwrap())
}

fn ms_to_utc(ms: i64) -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).unwrap())
}

/// Parse the timestamp formats found across harness stores (RFC 3339, SQLite
/// datetime with space + Z, nanoseconds, and naive timestamps treated as UTC).
pub fn parse_timestamp_flexible(raw: &str) -> Option<DateTime<Utc>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let iso = trimmed.replacen(' ', "T", 1);
    if let Ok(dt) = DateTime::parse_from_rfc3339(&iso) {
        return Some(dt.with_timezone(&Utc));
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%.f%:z",
        "%Y-%m-%dT%H:%M:%S%.fZ",
        "%Y-%m-%dT%H:%M:%S%:z",
        "%Y-%m-%dT%H:%M:%SZ",
    ] {
        if let Ok(dt) = DateTime::parse_from_str(&iso, fmt) {
            return Some(dt.with_timezone(&Utc));
        }
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(&iso, fmt) {
            return Some(Utc.from_utc_datetime(&naive));
        }
    }
    None
}

fn truncate_title(s: &str) -> String {
    clean_snippet(s, 72)
}

// ---------------------------------------------------------------------------
// OpenCode
// ---------------------------------------------------------------------------

fn scan_opencode(home: &Path, limit: usize) -> Vec<HarnessSession> {
    let db_path = home.join(".local/share/opencode/opencode.db");
    let Some(conn) = open_ro(&db_path) else {
        return Vec::new();
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT id, COALESCE(title, ''), directory, CAST(time_updated AS INTEGER), \
         CAST(time_created AS INTEGER) FROM session_v2 ORDER BY time_updated DESC LIMIT ?1",
    ) else {
        return Vec::new();
    };
    let rows: Vec<(String, String, Option<String>, i64, i64)> = stmt
        .query_map([limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<i64>>(3)?.unwrap_or(0),
                row.get::<_, Option<i64>>(4)?.unwrap_or(0),
            ))
        })
        .map(|it| it.filter_map(Result::ok).collect())
        .unwrap_or_default();

    let mut out = Vec::new();
    for (id, raw_title, directory, updated_ms, created_ms) in rows {
        let mut last_user: Option<String> = None;
        if let Ok(data) = conn.query_row(
            "SELECT data FROM session_message WHERE session_id = ?1 AND type = 'user' \
             ORDER BY seq DESC LIMIT 1",
            [&id],
            |row| row.get::<_, String>(0),
        ) {
            if let Ok(v) = serde_json::from_str::<Value>(&data) {
                let raw = v
                    .pointer("/metadata/displayText")
                    .and_then(Value::as_str)
                    .or_else(|| v.get("text").and_then(Value::as_str))
                    .unwrap_or("");
                last_user = nonempty(clean_snippet(raw, 600));
            }
        }

        let mut last_assistant: Option<String> = None;
        if let Ok(data) = conn.query_row(
            "SELECT p.data FROM session_message m \
             JOIN session_part p ON p.message_id = m.id \
             WHERE m.session_id = ?1 AND m.type = 'assistant' AND p.type = 'text' \
             ORDER BY m.seq DESC, p.ordinal DESC LIMIT 1",
            [&id],
            |row| row.get::<_, String>(0),
        ) {
            if let Ok(v) = serde_json::from_str::<Value>(&data) {
                let raw = v.get("text").and_then(Value::as_str).unwrap_or("");
                last_assistant = nonempty(clean_snippet(raw, 600));
            }
        }

        let step_count: Option<u64> = conn
            .query_row(
                "SELECT COUNT(*) FROM session_message \
                 WHERE session_id = ?1 AND type IN ('user', 'assistant')",
                [&id],
                |row| row.get::<_, i64>(0),
            )
            .ok()
            .and_then(|n| u64::try_from(n).ok());

        let ts_ms = if updated_ms > 0 {
            updated_ms
        } else {
            created_ms
        };
        let updated_at = if ts_ms > 0 {
            ms_to_utc(ts_ms)
        } else {
            file_mtime(&db_path)
        };
        let title = if raw_title.trim().is_empty() {
            last_user
                .as_deref()
                .map(truncate_title)
                .unwrap_or_else(|| format!("Session {}", truncate_chars(&id, 12)))
        } else {
            raw_title.trim().to_string()
        };
        out.push(HarnessSession {
            harness: "opencode".to_string(),
            resume: format!("opencode --session {id}"),
            session_id: id,
            title,
            cwd: directory.filter(|d| !d.trim().is_empty()),
            updated_at,
            step_count,
            last_user,
            last_assistant,
            artifacts: Vec::new(),
            source_path: Some(db_path.display().to_string()),
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Claude Code (JSONL under ~/.claude/projects/<slug>/<session>.jsonl)
// ---------------------------------------------------------------------------

fn scan_claude(home: &Path, limit: usize) -> Vec<HarnessSession> {
    let projects = home.join(".claude/projects");
    if !projects.is_dir() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(&projects) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            if let Ok(files_in) = fs::read_dir(&dir) {
                for file in files_in.flatten() {
                    let p = file.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                        files.push(p);
                    }
                }
            }
        }
    }
    files.sort_by_key(|p| std::cmp::Reverse(file_mtime(p)));
    files.truncate(limit);
    files
        .into_iter()
        .filter_map(|path| parse_claude_file(&path))
        .collect()
}

fn parse_claude_file(path: &Path) -> Option<HarnessSession> {
    let file = File::open(path).ok()?;
    let reader = BufReader::new(file);
    let mut session_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let mut cwd: Option<String> = None;
    let mut updated_at = file_mtime(path);
    let mut summary_title: Option<String> = None;
    let mut first_user: Option<String> = None;
    let mut last_user: Option<String> = None;
    let mut last_assistant: Option<String> = None;
    let mut step_count: u64 = 0;
    let mut saw_message = false;

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(ts) = v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_timestamp_flexible)
        {
            if ts > updated_at {
                updated_at = ts;
            }
        }
        if let Some(sid) = v.get("sessionId").and_then(Value::as_str) {
            if !sid.trim().is_empty() {
                session_id = sid.to_string();
            }
        }
        if let Some(c) = v.get("cwd").and_then(Value::as_str) {
            if !c.trim().is_empty() {
                cwd = Some(c.to_string());
            }
        }
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "summary" => {
                if let Some(s) = v.get("summary").and_then(Value::as_str) {
                    if let Some(clean) = nonempty(truncate_title(s)) {
                        summary_title = Some(clean);
                    }
                }
            }
            "user" => {
                if v.get("isSidechain").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                saw_message = true;
                step_count += 1;
                let raw = v
                    .pointer("/message/content")
                    .and_then(extract_text_blocks)
                    .unwrap_or_default();
                if let Some(text) = filter_claude_user_text(&raw) {
                    if first_user.is_none() {
                        first_user = Some(text.clone());
                    }
                    last_user = Some(text);
                }
            }
            "assistant" => {
                if v.get("isSidechain").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                saw_message = true;
                step_count += 1;
                if let Some(raw) = v
                    .pointer("/message/content")
                    .and_then(extract_text_blocks)
                    .and_then(|t| nonempty(clean_snippet(&t, 600)))
                {
                    last_assistant = Some(raw);
                }
            }
            _ => {}
        }
    }
    if !saw_message || session_id.trim().is_empty() {
        return None;
    }
    let title = summary_title
        .or_else(|| first_user.as_deref().map(truncate_title))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("Session {}", truncate_chars(&session_id, 12)));
    Some(HarnessSession {
        harness: "claude-code".to_string(),
        resume: format!("claude --resume {session_id}"),
        session_id,
        title,
        cwd,
        updated_at,
        step_count: Some(step_count),
        last_user,
        last_assistant,
        artifacts: Vec::new(),
        source_path: Some(path.display().to_string()),
    })
}

fn extract_text_blocks(content: &Value) -> Option<String> {
    match content {
        Value::String(s) => nonempty(clean_snippet(s, 600)),
        Value::Array(blocks) => {
            let mut parts = Vec::new();
            for block in blocks {
                if let Some(kind) = block.get("type").and_then(Value::as_str) {
                    if kind != "text" && kind != "input_text" && kind != "output_text" {
                        continue;
                    }
                }
                if let Some(t) = block.get("text").and_then(Value::as_str) {
                    if let Some(clean) = nonempty(clean_snippet(t, 600)) {
                        parts.push(clean);
                    }
                }
            }
            if parts.is_empty() {
                None
            } else {
                nonempty(clean_snippet(&parts.join(" "), 600))
            }
        }
        _ => None,
    }
}

fn filter_claude_user_text(raw: &str) -> Option<String> {
    let cleaned = clean_snippet(raw, 600);
    let t = cleaned.trim();
    if t.is_empty()
        || t.starts_with("<command-")
        || t.starts_with("<local-command-")
        || t.starts_with("[Request interrupted")
    {
        return None;
    }
    Some(cleaned)
}

// ---------------------------------------------------------------------------
// Codex (JSONL under ~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl)
// ---------------------------------------------------------------------------

fn scan_codex(home: &Path, limit: usize) -> Vec<HarnessSession> {
    let root = home.join(".codex/sessions");
    if !root.is_dir() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = Vec::new();
    collect_files_recursive(&root, "jsonl", 6, &mut files);
    files.sort_by_key(|p| std::cmp::Reverse(file_mtime(p)));
    files.truncate(limit);
    files
        .into_iter()
        .filter_map(|path| parse_codex_file(&path))
        .collect()
}

fn collect_files_recursive(root: &Path, ext: &str, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            collect_files_recursive(&path, ext, depth - 1, out);
        } else if ft.is_file() && path.extension().and_then(|e| e.to_str()) == Some(ext) {
            out.push(path);
        }
    }
}

fn looks_like_codex_instructions(raw: &str) -> bool {
    let t = raw.trim_start();
    t.starts_with("# AGENTS.md instructions")
        || t.starts_with("<environment_context>")
        || t.starts_with("<user_instructions>")
        || t.starts_with("<permissions instructions>")
        || t.starts_with("<INSTRUCTIONS>")
        || t.starts_with("<external_codex_apps_")
        || t.starts_with("<turn_aborted>")
}

fn parse_codex_file(path: &Path) -> Option<HarnessSession> {
    let file = File::open(path).ok()?;
    let reader = BufReader::new(file);
    let mut session_id = String::new();
    let mut cwd: Option<String> = None;
    let mut updated_at = file_mtime(path);
    let mut first_user: Option<String> = None;
    let mut last_user: Option<String> = None;
    let mut last_assistant: Option<String> = None;
    let mut step_count: u64 = 0;
    let mut saw_meta = false;

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(ts) = v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_timestamp_flexible)
        {
            if ts > updated_at {
                updated_at = ts;
            }
        }
        let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = v.get("payload").cloned().unwrap_or(Value::Null);
        match kind {
            "session_meta" => {
                saw_meta = true;
                if let Some(id) = payload
                    .get("id")
                    .or_else(|| payload.get("session_id"))
                    .and_then(Value::as_str)
                {
                    session_id = id.to_string();
                }
                if let Some(c) = payload.get("cwd").and_then(Value::as_str) {
                    if !c.trim().is_empty() {
                        cwd = Some(c.to_string());
                    }
                }
                if let Some(ts) = payload
                    .get("timestamp")
                    .and_then(Value::as_str)
                    .and_then(parse_timestamp_flexible)
                {
                    if ts > updated_at {
                        updated_at = ts;
                    }
                }
            }
            "response_item" => {
                if payload.get("type").and_then(Value::as_str) != Some("message") {
                    continue;
                }
                let role = payload.get("role").and_then(Value::as_str).unwrap_or("");
                let text = payload
                    .get("content")
                    .and_then(extract_text_blocks)
                    .map(|t| clean_snippet(&t, 600));
                match role {
                    "user" => {
                        if let Some(text) = text {
                            if !looks_like_codex_instructions(&text) {
                                step_count += 1;
                                if first_user.is_none() {
                                    first_user = Some(text.clone());
                                }
                                last_user = Some(text);
                            }
                        }
                    }
                    "assistant" => {
                        if let Some(text) = text {
                            step_count += 1;
                            last_assistant = Some(text);
                        }
                    }
                    _ => {}
                }
            }
            "event_msg" => match payload.get("type").and_then(Value::as_str).unwrap_or("") {
                "user_message" => {
                    if let Some(raw) = payload.get("message").and_then(Value::as_str) {
                        let text = clean_snippet(raw, 600);
                        if !text.is_empty()
                            && !looks_like_codex_instructions(&text)
                            && last_user.as_deref() != Some(text.as_str())
                        {
                            if first_user.is_none() {
                                first_user = Some(text.clone());
                            }
                            last_user = Some(text);
                        }
                    }
                }
                "agent_message" => {
                    if let Some(raw) = payload.get("message").and_then(Value::as_str) {
                        if let Some(text) = nonempty(clean_snippet(raw, 600)) {
                            last_assistant = Some(text);
                        }
                    }
                }
                "task_complete" => {
                    if let Some(raw) = payload.get("last_agent_message").and_then(Value::as_str) {
                        if let Some(text) = nonempty(clean_snippet(raw, 600)) {
                            last_assistant = Some(text);
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    if !saw_meta && session_id.is_empty() {
        // Fall back to the rollout filename's UUID if metadata was absent.
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if let Some(idx) = stem.rfind('T') {
                let tail = &stem[idx..];
                if let Some(dash) = tail.find('-') {
                    let candidate = &tail[dash + 1..];
                    if candidate.len() >= 36 {
                        session_id = candidate[..36].to_string();
                    }
                }
            }
        }
    }
    if session_id.is_empty() {
        return None;
    }
    let title = first_user
        .as_deref()
        .map(truncate_title)
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("Session {}", truncate_chars(&session_id, 12)));
    Some(HarnessSession {
        harness: "codex".to_string(),
        resume: format!("codex resume {session_id}"),
        session_id,
        title,
        cwd,
        updated_at,
        step_count: Some(step_count),
        last_user,
        last_assistant,
        artifacts: Vec::new(),
        source_path: Some(path.display().to_string()),
    })
}

// ---------------------------------------------------------------------------
// Antigravity desktop + CLI (conversation_summaries.db + per-conversation DBs)
// ---------------------------------------------------------------------------

fn scan_antigravity(home: &Path, harness: &str, base: &Path, limit: usize) -> Vec<HarnessSession> {
    let conversations = base.join("conversations");
    if !conversations.is_dir() {
        return Vec::new();
    }
    let summaries_path = base.join("conversation_summaries.db");

    #[derive(Clone)]
    struct SummaryRow {
        id: String,
        title: String,
        preview: String,
        step_count: Option<u64>,
        updated_at: Option<DateTime<Utc>>,
        workspace_uris: String,
    }

    let mut rows: Vec<SummaryRow> = Vec::new();
    if let Some(conn) = open_ro(&summaries_path) {
        if let Ok(mut stmt) = conn.prepare(
            "SELECT conversation_id, COALESCE(title, ''), COALESCE(preview, ''), \
             CAST(step_count AS INTEGER), COALESCE(last_modified_time, ''), \
             COALESCE(workspace_uris, '') \
             FROM conversation_summaries ORDER BY last_modified_time DESC LIMIT ?1",
        ) {
            let mapped = stmt.query_map([limit as i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<i64>>(3)?
                        .and_then(|n| u64::try_from(n).ok()),
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            });
            if let Ok(iter) = mapped {
                for row in iter.filter_map(Result::ok) {
                    let (id, title, preview, step_count, ts_raw, workspace_uris) = row;
                    rows.push(SummaryRow {
                        id,
                        title,
                        preview,
                        step_count,
                        updated_at: parse_timestamp_flexible(&ts_raw),
                        workspace_uris,
                    });
                }
            }
        }
    }

    if rows.is_empty() {
        // Fallback when no summaries DB exists: newest conversation DB files.
        let Ok(entries) = fs::read_dir(&conversations) else {
            return Vec::new();
        };
        let mut dbs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("db"))
            .collect();
        dbs.sort_by_key(|p| std::cmp::Reverse(file_mtime(p)));
        dbs.truncate(limit);
        for path in dbs {
            let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
            else {
                continue;
            };
            rows.push(SummaryRow {
                id,
                title: String::new(),
                preview: String::new(),
                step_count: None,
                updated_at: None,
                workspace_uris: String::new(),
            });
        }
    }

    let mut out = Vec::new();
    for row in rows.into_iter().take(limit) {
        let db_path = conversations.join(format!("{}.db", row.id));
        let Some(conn) = open_ro(&db_path) else {
            continue;
        };
        let last_user = antigravity_last_user(&conn);
        let last_assistant = antigravity_last_assistant(&conn);
        let cwd = parse_workspace_uris(&row.workspace_uris);
        let title = if !row.title.trim().is_empty() {
            row.title.trim().to_string()
        } else if !row.preview.trim().is_empty() {
            truncate_title(&row.preview)
        } else if let Some(user) = &last_user {
            truncate_title(user)
        } else {
            format!("Session {}", truncate_chars(&row.id, 12))
        };
        let updated_at = row.updated_at.unwrap_or_else(|| file_mtime(&db_path));
        let artifacts = list_brain_artifacts(&base.join("brain").join(&row.id));
        out.push(HarnessSession {
            harness: harness.to_string(),
            resume: if harness == "antigravity-cli" {
                format!("Open Antigravity CLI conversation {}", row.id)
            } else {
                format!("Open Antigravity conversation {}", row.id)
            },
            session_id: row.id,
            title,
            cwd,
            updated_at,
            step_count: row.step_count,
            last_user,
            last_assistant,
            artifacts,
            source_path: Some(db_path.display().to_string()),
        });
    }
    let _ = home;
    out
}

fn parse_workspace_uris(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let uris: Vec<String> =
        serde_json::from_str(trimmed).unwrap_or_else(|_| vec![trimmed.to_string()]);
    let first = uris
        .into_iter()
        .map(|u| normalize_file_uri(u.trim()))
        .find(|u| !u.trim().is_empty())?;
    Some(first)
}

fn normalize_file_uri(raw: &str) -> String {
    let decoded = raw.replace("%20", " ").replace('\\', "/");
    let Some(rest) = decoded.strip_prefix("file://") else {
        return decoded;
    };
    // file:///C:/Users/dev -> C:/Users/dev; file:///home/dev stays /home/dev.
    let bytes = rest.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        return rest[1..].to_string();
    }
    rest.to_string()
}

fn list_brain_artifacts(dir: &Path) -> Vec<String> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut files = Vec::new();
    collect_files_recursive(dir, "md", 2, &mut files);
    collect_files_recursive(dir, "plan", 2, &mut files);
    let mut names: Vec<String> = files
        .into_iter()
        .filter_map(|p| {
            p.strip_prefix(dir)
                .ok()
                .map(|rel| rel.display().to_string().replace('\\', "/"))
        })
        .collect();
    names.sort();
    names.dedup();
    names.truncate(8);
    names
}

fn antigravity_last_user(conn: &Connection) -> Option<String> {
    let mut stmt = conn
        .prepare("SELECT step_payload FROM steps WHERE step_type = 14 ORDER BY idx DESC LIMIT 8")
        .ok()?;
    let payloads: Vec<Vec<u8>> = stmt
        .query_map([], |row| row.get::<_, Vec<u8>>(0))
        .ok()?
        .filter_map(Result::ok)
        .collect();
    for payload in payloads {
        // User prompt lives in outer field 19 -> subfield 2 (some builds use 20 -> 2).
        if let Some(text) = antigravity_text(&payload, &[19, 20], &[2]) {
            return Some(text);
        }
    }
    None
}

fn antigravity_last_assistant(conn: &Connection) -> Option<String> {
    let mut stmt = conn
        .prepare("SELECT step_payload FROM steps WHERE step_type = 15 ORDER BY idx DESC LIMIT 60")
        .ok()?;
    let payloads: Vec<Vec<u8>> = stmt
        .query_map([], |row| row.get::<_, Vec<u8>>(0))
        .ok()?
        .filter_map(Result::ok)
        .collect();
    for payload in payloads {
        // Assistant response text lives in outer field 20 -> subfield 1 (8 is a duplicate).
        if let Some(text) = antigravity_text(&payload, &[20], &[1, 8]) {
            return Some(text);
        }
    }
    None
}

fn antigravity_text(payload: &[u8], outer_fields: &[u64], inner_fields: &[u64]) -> Option<String> {
    for outer in outer_fields {
        let Some(inner) = wire_bytes(payload, *outer) else {
            continue;
        };
        for field in inner_fields {
            if let Some(text) = wire_string(inner, *field) {
                if let Some(clean) = nonempty(clean_snippet(&text, 600)) {
                    return Some(clean);
                }
            }
        }
    }
    None
}

// Minimal protobuf wire-format decoder for Antigravity step payloads.
enum WireValue<'a> {
    Bytes(&'a [u8]),
    Scalar,
}

fn read_varint(buf: &[u8], i: &mut usize) -> Option<u64> {
    let mut value: u64 = 0;
    let mut shift: u32 = 0;
    while *i < buf.len() && shift < 64 {
        let byte = buf[*i];
        *i += 1;
        value |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
    }
    None
}

fn wire_fields(buf: &[u8]) -> Vec<(u64, WireValue<'_>)> {
    let mut i = 0;
    let mut out = Vec::new();
    while i < buf.len() {
        let Some(key) = read_varint(buf, &mut i) else {
            break;
        };
        let field = key >> 3;
        let wire = (key & 7) as u8;
        if field == 0 {
            break;
        }
        match wire {
            0 => {
                if read_varint(buf, &mut i).is_none() {
                    break;
                }
                out.push((field, WireValue::Scalar));
            }
            1 => {
                if i + 8 > buf.len() {
                    break;
                }
                i += 8;
                out.push((field, WireValue::Scalar));
            }
            2 => {
                let Some(len) = read_varint(buf, &mut i) else {
                    break;
                };
                let len = len as usize;
                if len > buf.len().saturating_sub(i) {
                    break;
                }
                out.push((field, WireValue::Bytes(&buf[i..i + len])));
                i += len;
            }
            5 => {
                if i + 4 > buf.len() {
                    break;
                }
                i += 4;
                out.push((field, WireValue::Scalar));
            }
            _ => break,
        }
    }
    out
}

fn wire_bytes(buf: &[u8], wanted: u64) -> Option<&[u8]> {
    wire_fields(buf)
        .into_iter()
        .find_map(|(field, value)| match value {
            WireValue::Bytes(b) if field == wanted => Some(b),
            _ => None,
        })
}

fn wire_string(buf: &[u8], wanted: u64) -> Option<String> {
    let bytes = wire_bytes(buf, wanted)?;
    let text = std::str::from_utf8(bytes).ok()?;
    if text.is_empty() {
        return None;
    }
    if text
        .chars()
        .all(|c| !c.is_control() || c == '\n' || c == '\r' || c == '\t')
    {
        Some(text.to_string())
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// GitHub Copilot (session-store.db)
// ---------------------------------------------------------------------------

fn scan_copilot(home: &Path, limit: usize) -> Vec<HarnessSession> {
    let db_path = home.join(".copilot/session-store.db");
    let Some(conn) = open_ro(&db_path) else {
        return Vec::new();
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT id, COALESCE(cwd, ''), COALESCE(summary, ''), COALESCE(updated_at, '') \
         FROM sessions ORDER BY updated_at DESC LIMIT ?1",
    ) else {
        return Vec::new();
    };
    let rows: Vec<(String, String, String, String)> = stmt
        .query_map([limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map(|it| it.filter_map(Result::ok).collect())
        .unwrap_or_default();

    let mut out = Vec::new();
    for (id, cwd, summary, updated_raw) in rows {
        let mut last_user = None;
        let mut last_assistant = None;
        if let Ok(mut turn_stmt) = conn.prepare(
            "SELECT COALESCE(user_message, ''), COALESCE(assistant_response, '') \
             FROM turns WHERE session_id = ?1 ORDER BY turn_index DESC LIMIT 1",
        ) {
            if let Ok((u, a)) = turn_stmt.query_row([&id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }) {
                last_user = nonempty(clean_snippet(&u, 600));
                last_assistant = nonempty(clean_snippet(&a, 600));
            }
        }
        let step_count = conn
            .query_row(
                "SELECT COUNT(*) FROM turns WHERE session_id = ?1",
                [&id],
                |row| row.get::<_, i64>(0),
            )
            .ok()
            .and_then(|n| u64::try_from(n).ok());
        let updated_at =
            parse_timestamp_flexible(&updated_raw).unwrap_or_else(|| file_mtime(&db_path));
        let title = if !summary.trim().is_empty() {
            truncate_title(&summary)
        } else if let Some(user) = &last_user {
            truncate_title(user)
        } else {
            format!("Session {}", truncate_chars(&id, 12))
        };
        out.push(HarnessSession {
            harness: "copilot".to_string(),
            resume: format!("Open GitHub Copilot session {id}"),
            session_id: id,
            title,
            cwd: (!cwd.trim().is_empty()).then_some(cwd),
            updated_at,
            step_count,
            last_user,
            last_assistant,
            artifacts: Vec::new(),
            source_path: Some(db_path.display().to_string()),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uri_normalization_handles_unix_windows_and_percent_encoding() {
        assert_eq!(
            normalize_file_uri("file:///home/dev/My%20Project"),
            "/home/dev/My Project"
        );
        assert_eq!(
            normalize_file_uri("file:///C:/Users/dev/My%20Project"),
            "C:/Users/dev/My Project"
        );
        assert_eq!(
            normalize_file_uri("file://server/share/project"),
            "server/share/project"
        );
        assert_eq!(normalize_file_uri("/plain/path"), "/plain/path");
    }

    #[test]
    fn workspace_uris_use_the_first_non_empty_entry() {
        let parsed = parse_workspace_uris(r#"["", "file:///home/dev/work"]"#).unwrap();
        assert_eq!(parsed, "/home/dev/work");
        assert_eq!(parse_workspace_uris(""), None);
    }
}
