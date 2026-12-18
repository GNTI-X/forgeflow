//! Cross-harness handoff briefs.
//!
//! Combines ForgeFlow's own project state (tracker, ACTIVE.md, git) with read-only
//! digests of local coding-agent session stores so an agent in one harness can see
//! where an agent in another harness stopped and continue the work.

use crate::config::ProjectConfig;
use crate::sessions::{
    clean_snippet, discover_sessions, parse_harness_filter, HarnessSession, HARNESSES,
};
use crate::tracker::{
    active_md_path, ensure_workflow_gitignore, load_projected_items, TrackerEvent,
};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct HandoffOptions {
    /// Max sessions to show per harness.
    pub limit: usize,
    /// Comma-separated harness filter (opencode, claude-code, codex, antigravity, copilot).
    pub harness: Option<String>,
    /// Include recent sessions from other projects, not only ones matching this project.
    pub all_projects: bool,
    /// Override home directory (used by tests).
    pub home: Option<PathBuf>,
}

impl Default for HandoffOptions {
    fn default() -> Self {
        Self {
            limit: 3,
            harness: None,
            all_projects: false,
            home: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffSession {
    #[serde(flatten)]
    pub session: HarnessSession,
    pub project_match: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GitSummary {
    pub available: bool,
    pub branch: Option<String>,
    pub dirty_files: usize,
    pub recent_commits: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffBrief {
    pub generated_at: DateTime<Utc>,
    pub project: String,
    pub project_root: String,
    pub depth: String,
    pub git: GitSummary,
    pub open_items: usize,
    pub shipped_items: usize,
    pub tasks: Vec<TrackerEvent>,
    pub sessions: Vec<HandoffSession>,
    pub any_project_match: bool,
    pub next_steps: Vec<String>,
    pub markdown: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written_path: Option<String>,
}

fn normalize_path(path: &Path) -> String {
    let mut raw = path.to_string_lossy().replace('\\', "/");
    // Windows canonicalize() returns verbatim paths (`//?/C:/...`, `//?/UNC/server/share`).
    if let Some(rest) = raw.strip_prefix("//?/UNC/") {
        raw = format!("//{rest}");
    } else if let Some(rest) = raw.strip_prefix("//?/") {
        raw = rest.to_string();
    }
    raw.trim_end_matches('/').to_string()
}

fn canonical_norm(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    normalize_path(&resolved)
}

fn path_is_within(cwd: &str, root: &str) -> bool {
    if cwd.is_empty() || root.is_empty() {
        return false;
    }
    if cfg!(windows) || cfg!(target_os = "macos") {
        let cwd = cwd.to_lowercase();
        let root = root.to_lowercase();
        cwd == root || cwd.starts_with(&format!("{root}/"))
    } else {
        cwd == root || cwd.starts_with(&format!("{root}/"))
    }
}

fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn matches_project_aliases(session: &HarnessSession, root: &Path, aliases: &[String]) -> bool {
    let root_norm = canonical_norm(root);
    if let Some(cwd) = &session.cwd {
        let cwd_norm = canonical_norm(Path::new(cwd));
        if path_is_within(&cwd_norm, &root_norm) {
            return true;
        }
    }
    let names: Vec<String> = aliases
        .iter()
        .map(|a| normalize_name(a))
        .filter(|a| a.chars().count() >= 3)
        .collect();
    if names.is_empty() {
        return false;
    }
    let mut haystack = String::new();
    haystack.push_str(&normalize_name(&session.title));
    if let Some(cwd) = &session.cwd {
        haystack.push_str(&normalize_name(cwd));
    }
    if let Some(user) = &session.last_user {
        haystack.push_str(&normalize_name(user));
    }
    if let Some(assistant) = &session.last_assistant {
        haystack.push_str(&normalize_name(assistant));
    }
    names.iter().any(|name| haystack.contains(name))
}

/// A session matches the project when its workspace is inside the project root or
/// when its title/prompts mention the project directory name (e.g. "Forge Flow"
/// matches `forgeflow`). This keeps sessions started from a parent directory visible.
pub fn session_matches_project(session: &HarnessSession, root: &Path) -> bool {
    let root_abs = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let name = root_abs
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    matches_project_aliases(session, &root_abs, &[name])
}

fn harness_label(harness: &str) -> &'static str {
    match harness {
        "opencode" => "OpenCode",
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        "antigravity" => "Antigravity (desktop)",
        "antigravity-cli" => "Antigravity CLI",
        "copilot" => "GitHub Copilot",
        _ => "Agent",
    }
}

fn status_rank(status: &str) -> u8 {
    match status {
        "in_progress" => 0,
        "blocked" => 1,
        "accepted" => 2,
        "open" => 3,
        _ => 4,
    }
}

fn run_git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn git_summary(root: &Path) -> GitSummary {
    if !root.join(".git").exists() {
        return GitSummary::default();
    }
    let branch = run_git(root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .filter(|b| !b.is_empty() && b != "HEAD");
    let dirty_files = run_git(root, &["status", "--porcelain"])
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    let recent_commits = run_git(root, &["log", "-3", "--pretty=format:%h %s"])
        .map(|s| {
            s.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| clean_snippet(l, 120))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    GitSummary {
        available: branch.is_some()
            || dirty_files > 0
            || !recent_commits.is_empty()
            || root.join(".git").exists(),
        branch,
        dirty_files,
        recent_commits,
    }
}

fn select_sessions(
    root: &Path,
    opts: &HandoffOptions,
    targets: &[&'static str],
    aliases: &[String],
) -> Vec<HandoffSession> {
    let Some(home) = opts.home.clone().or_else(dirs::home_dir) else {
        return Vec::new();
    };
    let limit = opts.limit.max(1);
    let scan_limit = (limit * 8).clamp(16, 60);
    let all = discover_sessions(&home, scan_limit, targets);
    let explicit = opts
        .harness
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());

    let mut selected: Vec<HandoffSession> = Vec::new();
    for harness in targets {
        let mut harness_sessions: Vec<HarnessSession> = all
            .iter()
            .filter(|s| s.harness == **harness)
            .cloned()
            .collect();
        harness_sessions.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        let matched: Vec<HarnessSession> = harness_sessions
            .iter()
            .filter(|s| matches_project_aliases(s, root, aliases))
            .cloned()
            .collect();
        if opts.all_projects {
            for session in harness_sessions.into_iter().take(limit) {
                let project_match = matches_project_aliases(&session, root, aliases);
                selected.push(HandoffSession {
                    session,
                    project_match,
                });
            }
        } else if !matched.is_empty() {
            for session in matched.into_iter().take(limit) {
                selected.push(HandoffSession {
                    session,
                    project_match: true,
                });
            }
        } else if explicit && !harness_sessions.is_empty() {
            // User asked about a specific harness: surface its latest activity even
            // when no session explicitly names this project.
            for session in harness_sessions.into_iter().take(limit) {
                let project_match = matches_project_aliases(&session, root, aliases);
                selected.push(HandoffSession {
                    session,
                    project_match,
                });
            }
        }
    }

    if selected.is_empty() && !explicit && !opts.all_projects {
        let mut recent: Vec<HarnessSession> = all;
        recent.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        for session in recent.into_iter().take(limit.clamp(1, 3) * 2) {
            let project_match = matches_project_aliases(&session, root, aliases);
            selected.push(HandoffSession {
                session,
                project_match,
            });
        }
    }
    selected
}

/// Build the handoff brief (markdown + structured fields) without writing files.
pub fn build_handoff_brief(root: &Path, opts: &HandoffOptions) -> Result<HandoffBrief> {
    let root_abs = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let cfg = ProjectConfig::load(&root_abs).unwrap_or_else(|_| {
        let name = root_abs
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project");
        ProjectConfig::new(name, false)
    });
    let items = load_projected_items(&root_abs).unwrap_or_default();
    let shipped_items = items
        .iter()
        .filter(|i| i.phase == "done" || i.status == "done")
        .count();
    let open_items = items.len().saturating_sub(shipped_items);
    let mut tasks: Vec<TrackerEvent> = items
        .into_iter()
        .filter(|i| i.phase != "done" && i.status != "done")
        .collect();
    tasks.sort_by(|a, b| {
        status_rank(&a.status)
            .cmp(&status_rank(&b.status))
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });
    tasks.truncate(8);

    let targets: Vec<&'static str> = match opts.harness.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() => parse_harness_filter(raw)
            .ok_or_else(|| anyhow::anyhow!("Unknown harness filter: {raw}"))?,
        _ => HARNESSES.to_vec(),
    };
    let mut aliases: Vec<String> = Vec::new();
    if let Some(dir_name) = root_abs.file_name().and_then(|n| n.to_str()) {
        aliases.push(dir_name.to_string());
    }
    if !cfg.project_name.trim().is_empty() && !aliases.contains(&cfg.project_name) {
        aliases.push(cfg.project_name.clone());
    }
    let sessions = select_sessions(&root_abs, opts, &targets, &aliases);
    let any_project_match = sessions.iter().any(|s| s.project_match);
    let git = git_summary(&root_abs);

    let mut next_steps = Vec::new();
    if let Some(task) = tasks.first() {
        next_steps.push(format!(
            "Continue **{}** — {} ({}/{}; agent: {}) and update the tracker when its state changes.",
            task.id, task.title, task.phase, task.status, task.agent
        ));
    }
    if let Some(first) = sessions.first() {
        next_steps.push(format!(
            "Resume where another harness stopped: {} session \"{}\" (`{}`), or read its full conversation locally.",
            harness_label(&first.session.harness),
            first.session.title,
            first.session.session_id
        ));
    }
    next_steps.push(
        "Read `.workflow/ACTIVE.md` (and the active plan) plus `forgeflow status` before editing."
            .to_string(),
    );
    if !any_project_match {
        next_steps.push(
            "No session directly named this project; use `forgeflow handoff --all-projects` or `--harness <name>` if the work happened elsewhere."
                .to_string(),
        );
    }
    next_steps.push(
        "When you stop, update the tracker (`forgeflow track update <id> --notes \"next: ...\"`) and run `forgeflow handoff --write` so the next harness picks up cleanly."
            .to_string(),
    );

    let generated_at = Utc::now();
    let mut brief = HandoffBrief {
        generated_at,
        project: cfg.project_name.clone(),
        project_root: root_abs.display().to_string(),
        depth: cfg.depth.as_str().to_string(),
        git,
        open_items,
        shipped_items,
        tasks,
        sessions,
        any_project_match,
        next_steps,
        markdown: String::new(),
        written_path: None,
    };
    brief.markdown = render_handoff_markdown(&brief, &root_abs, opts);
    Ok(brief)
}

fn render_handoff_markdown(brief: &HandoffBrief, root: &Path, opts: &HandoffOptions) -> String {
    let mut out = String::new();
    out.push_str("# ForgeFlow Handoff Brief\n\n");
    out.push_str(&format!(
        "Generated: {}  \nProject: **{}** (`{}`) · depth `{}`\n",
        brief.generated_at.format("%Y-%m-%d %H:%M UTC"),
        brief.project,
        brief.project_root,
        brief.depth
    ));
    if brief.git.available {
        let branch = brief.git.branch.as_deref().unwrap_or("detached HEAD");
        out.push_str(&format!(
            "Git: branch `{}` · uncommitted files: {}",
            branch, brief.git.dirty_files
        ));
        if let Some(latest) = brief.git.recent_commits.first() {
            out.push_str(&format!(" · latest commit: `{}`", latest));
        }
        out.push('\n');
    } else {
        out.push_str("Git: not a git repository (or git unavailable)\n");
    }
    out.push_str("\n## Tracker snapshot\n\n");
    out.push_str(&format!(
        "- {} open / {} shipped ({} total)\n",
        brief.open_items,
        brief.shipped_items,
        brief.open_items + brief.shipped_items
    ));
    if brief.tasks.is_empty() {
        out.push_str("- No open tracker items.\n");
    } else {
        out.push_str("- Priority items:\n");
        for task in &brief.tasks {
            let mut line = format!(
                "  - **{}** `{}` / `{}` — {} (agent: {}",
                task.id, task.phase, task.status, task.title, task.agent
            );
            if let Some(notes) = task.notes.as_deref().map(|n| clean_snippet(n, 180)) {
                if !notes.is_empty() {
                    line.push_str(&format!("; note: {notes}"));
                }
            }
            line.push_str(")\n");
            out.push_str(&line);
        }
    }
    let active_rel = active_md_path(root)
        .strip_prefix(root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| ".workflow/ACTIVE.md".to_string());
    out.push_str(&format!("- Rolling context window: `{}`\n\n", active_rel));

    out.push_str("## Where other agents stopped\n\n");
    if brief.sessions.is_empty() {
        out.push_str(
            "No local coding-agent session stores were found or readable (looked for OpenCode, Claude Code, Codex, Antigravity desktop/CLI, and GitHub Copilot).\n\n",
        );
    } else {
        let matched = brief.sessions.iter().filter(|s| s.project_match).count();
        let explicit = opts
            .harness
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());
        if matched == 0 {
            if explicit {
                out.push_str(
                    "No session from the selected harness matched this project; showing its most recent local sessions.\n\n",
                );
            } else {
                out.push_str(
                    "No local session matched this project's path or name; showing the most recent sessions found on this machine.\n\n",
                );
            }
        } else {
            out.push_str(&format!(
                "{matched} local session(s) matched this project (newest first per harness).\n\n"
            ));
        }

        let target_order: Vec<&str> = if explicit {
            targets_for_markdown(opts)
        } else {
            HARNESSES.to_vec()
        };
        for harness in target_order {
            let group: Vec<&HandoffSession> = brief
                .sessions
                .iter()
                .filter(|s| s.session.harness == harness)
                .collect();
            if group.is_empty() {
                continue;
            }
            out.push_str(&format!("### {}\n\n", harness_label(harness)));
            for item in group {
                let s = &item.session;
                let title = if s.title.trim().is_empty() {
                    "(untitled session)"
                } else {
                    s.title.trim()
                };
                if item.project_match {
                    out.push_str(&format!("#### {}\n", title));
                } else {
                    out.push_str(&format!("#### {} _(other project)_\n", title));
                }
                let mut meta = format!(
                    "- **Session**: `{}` · updated {}",
                    s.session_id,
                    s.updated_at.format("%Y-%m-%d %H:%M UTC")
                );
                if let Some(steps) = s.step_count {
                    meta.push_str(&format!(" · {steps} steps"));
                }
                out.push_str(&meta);
                out.push('\n');
                if let Some(cwd) = &s.cwd {
                    out.push_str(&format!("- **Workspace**: `{cwd}`\n"));
                }
                match &s.last_user {
                    Some(user) if !user.is_empty() => {
                        out.push_str(&format!(
                            "- **Last user request**: \"{}\"\n",
                            clean_snippet(user, 340)
                        ));
                    }
                    _ => {
                        out.push_str(
                            "- **Last user request**: _(not captured in the local store)_\n",
                        );
                    }
                }
                match &s.last_assistant {
                    Some(assistant) if !assistant.is_empty() => {
                        out.push_str(&format!(
                            "- **Stopping point**: \"{}\"\n",
                            clean_snippet(assistant, 520)
                        ));
                    }
                    _ => {
                        out.push_str("- **Stopping point**: _(no assistant response captured)_\n");
                    }
                }
                out.push_str(&format!("- **Resume**: {}\n", s.resume));
                if !s.artifacts.is_empty() {
                    out.push_str(&format!(
                        "- **Local artifacts**: {}\n",
                        s.artifacts
                            .iter()
                            .map(|a| format!("`{a}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                out.push('\n');
            }
        }
    }

    out.push_str("## Suggested next steps\n\n");
    for (idx, step) in brief.next_steps.iter().enumerate() {
        out.push_str(&format!("{}. {}\n", idx + 1, step));
    }
    out.push_str(
        "\n> Handoff briefs stay local: `.workflow/HANDOFF.md` is gitignored. Never paste transcripts or private security findings into committed files.\n",
    );
    out
}

fn targets_for_markdown(opts: &HandoffOptions) -> Vec<&'static str> {
    match opts.harness.as_deref().and_then(parse_harness_filter) {
        Some(targets) => targets,
        None => HARNESSES.to_vec(),
    }
}

/// Write the handoff brief to `.workflow/HANDOFF.md` (gitignored) and return its path.
pub fn write_handoff_md(root: &Path, markdown: &str) -> Result<PathBuf> {
    ensure_workflow_gitignore(root)?;
    let path = root.join(".workflow").join("HANDOFF.md");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, markdown)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::{discover_sessions, parse_timestamp_flexible};
    use rusqlite::{params, Connection};
    use tempfile::tempdir;

    fn encode_varint(mut value: u64, out: &mut Vec<u8>) {
        loop {
            let mut byte = (value & 0x7f) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            out.push(byte);
            if value == 0 {
                break;
            }
        }
    }

    fn encode_field_bytes(field: u64, payload: &[u8], out: &mut Vec<u8>) {
        encode_varint((field << 3) | 2, out);
        encode_varint(payload.len() as u64, out);
        out.extend_from_slice(payload);
    }

    fn antigravity_user_payload(text: &str) -> Vec<u8> {
        let mut inner = Vec::new();
        encode_field_bytes(2, text.as_bytes(), &mut inner);
        let mut outer = Vec::new();
        encode_field_bytes(19, &inner, &mut outer);
        outer
    }

    fn antigravity_assistant_payload(text: &str) -> Vec<u8> {
        let mut inner = Vec::new();
        encode_field_bytes(1, text.as_bytes(), &mut inner);
        let mut outer = Vec::new();
        encode_field_bytes(20, &inner, &mut outer);
        outer
    }

    fn workspace_uris_json(project_root: &Path) -> String {
        // Build a valid file URI and let serde_json escape it (Windows paths contain
        // backslashes and drive letters, so string interpolation alone breaks JSON).
        let slash = project_root.display().to_string().replace('\\', "/");
        let uri = if slash.starts_with('/') {
            format!("file://{slash}")
        } else {
            format!("file:///{slash}")
        };
        serde_json::to_string(&vec![uri]).unwrap()
    }

    fn seed_fixture_home(home: &Path, project_root: &Path) {
        // --- OpenCode SQLite
        let oc_dir = home.join(".local/share/opencode");
        fs::create_dir_all(&oc_dir).unwrap();
        let oc = Connection::open(oc_dir.join("opencode.db")).unwrap();
        oc.execute_batch(
            "CREATE TABLE session_v2 (id TEXT PRIMARY KEY, title TEXT, directory TEXT, time_updated INTEGER, time_created INTEGER);
             CREATE TABLE session_message (id TEXT PRIMARY KEY, session_id TEXT, type TEXT, seq INTEGER, time_created INTEGER, data TEXT);
             CREATE TABLE session_part (message_id TEXT, session_id TEXT, ordinal INTEGER, type TEXT, data TEXT);",
        )
        .unwrap();
        oc.execute(
            "INSERT INTO session_v2 VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                "ses_test_oc",
                "ForgeFlow cross-harness check",
                project_root.display().to_string(),
                1_797_600_000_000i64,
                1_797_599_000_000i64
            ],
        )
        .unwrap();
        let user_data = serde_json::json!({
            "text": "check where antigravity stopped",
            "metadata": {"displayText": "check where antigravity stopped"}
        })
        .to_string();
        oc.execute(
            "INSERT INTO session_message VALUES (?1, ?2, 'user', 1, 0, ?3)",
            params!["msg_u", "ses_test_oc", user_data],
        )
        .unwrap();
        let assistant_data = serde_json::json!({
            "time": {"created": 1},
            "content": []
        })
        .to_string();
        oc.execute(
            "INSERT INTO session_message VALUES (?1, ?2, 'assistant', 2, 0, ?3)",
            params!["msg_a", "ses_test_oc", assistant_data],
        )
        .unwrap();
        let part_data = serde_json::json!({"type": "text", "text": "Finished the API wiring; next step is the settings page."}).to_string();
        oc.execute(
            "INSERT INTO session_part VALUES (?1, ?2, 1, 'text', ?3)",
            params!["msg_a", "ses_test_oc", part_data],
        )
        .unwrap();

        // --- Claude Code JSONL
        let claude_dir = home.join(".claude/projects/-fixture-project");
        fs::create_dir_all(&claude_dir).unwrap();
        let claude_lines = [
            serde_json::json!({"type":"user","sessionId":"11111111-1111-1111-1111-111111111111","cwd":project_root,"timestamp":"2026-12-17T10:00:00Z","message":{"role":"user","content":"Add the handoff command"}}),
            serde_json::json!({"type":"assistant","sessionId":"11111111-1111-1111-1111-111111111111","cwd":project_root,"timestamp":"2026-12-17T10:01:00Z","message":{"role":"assistant","content":[{"type":"thinking","thinking":"hmm"},{"type":"text","text":"Handoff command implemented and ready for tests."}]}}),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n");
        fs::write(
            claude_dir.join("11111111-1111-1111-1111-111111111111.jsonl"),
            claude_lines,
        )
        .unwrap();

        // --- Codex JSONL
        let codex_dir = home.join(".codex/sessions/2026/12/17");
        fs::create_dir_all(&codex_dir).unwrap();
        let codex_lines = [
            serde_json::json!({"timestamp":"2026-12-17T11:00:00Z","type":"session_meta","payload":{"id":"22222222-2222-2222-2222-222222222222","cwd":project_root,"timestamp":"2026-12-17T11:00:00Z"}}),
            serde_json::json!({"timestamp":"2026-12-17T11:00:01Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for fixture\nIgnore me"}]}}),
            serde_json::json!({"timestamp":"2026-12-17T11:00:02Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Fix the release checksum step"}]}}),
            serde_json::json!({"timestamp":"2026-12-17T11:00:03Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Checksum step fixed in release.yml; waiting on CI."}]}}),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n");
        fs::write(
            codex_dir
                .join("rollout-2026-12-17T11-00-00-22222222-2222-2222-2222-222222222222.jsonl"),
            codex_lines,
        )
        .unwrap();

        // --- Antigravity CLI summaries + conversation DB
        let ag_dir = home.join(".gemini/antigravity-cli");
        fs::create_dir_all(ag_dir.join("conversations")).unwrap();
        fs::create_dir_all(ag_dir.join("brain/33333333-3333-3333-3333-333333333333")).unwrap();
        fs::write(
            ag_dir.join("brain/33333333-3333-3333-3333-333333333333/walkthrough.md"),
            "# Walkthrough\n",
        )
        .unwrap();
        let sums = Connection::open(ag_dir.join("conversation_summaries.db")).unwrap();
        sums.execute_batch(
            "CREATE TABLE conversation_summaries (
                conversation_id TEXT PRIMARY KEY, title TEXT, preview TEXT, step_count INTEGER,
                last_modified_time TEXT, workspace_uris TEXT
            );",
        )
        .unwrap();
        sums.execute(
            "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                "33333333-3333-3333-3333-333333333333",
                "Fixture Project Redesign",
                "",
                42,
                "2026-12-18 08:47:30.889342093+00:00",
                workspace_uris_json(project_root)
            ],
        )
        .unwrap();
        let ag =
            Connection::open(ag_dir.join("conversations/33333333-3333-3333-3333-333333333333.db"))
                .unwrap();
        ag.execute_batch(
            "CREATE TABLE steps (idx INTEGER PRIMARY KEY, step_type INTEGER, step_payload BLOB);",
        )
        .unwrap();
        ag.execute(
            "INSERT INTO steps VALUES (1, 14, ?1)",
            params![antigravity_user_payload("Finish the desktop layout")],
        )
        .unwrap();
        ag.execute(
            "INSERT INTO steps VALUES (2, 15, ?1)",
            params![antigravity_assistant_payload(
                "Desktop layout done through the context tab; remaining: verify mobile."
            )],
        )
        .unwrap();

        // --- Antigravity desktop summaries + conversation DB
        let agd_dir = home.join(".gemini/antigravity");
        fs::create_dir_all(agd_dir.join("conversations")).unwrap();
        let sums_d = Connection::open(agd_dir.join("conversation_summaries.db")).unwrap();
        sums_d
            .execute_batch(
                "CREATE TABLE conversation_summaries (
                    conversation_id TEXT PRIMARY KEY, title TEXT, preview TEXT, step_count INTEGER,
                    last_modified_time TEXT, workspace_uris TEXT
                );",
            )
            .unwrap();
        sums_d
            .execute(
                "INSERT INTO conversation_summaries VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    "44444444-4444-4444-4444-444444444444",
                    "Desktop Antigravity Check",
                    "",
                    12,
                    "2026-12-18 09:00:00.123456789+00:00",
                    workspace_uris_json(project_root)
                ],
            )
            .unwrap();
        let agd =
            Connection::open(agd_dir.join("conversations/44444444-4444-4444-4444-444444444444.db"))
                .unwrap();
        agd.execute_batch(
            "CREATE TABLE steps (idx INTEGER PRIMARY KEY, step_type INTEGER, step_payload BLOB);",
        )
        .unwrap();
        agd.execute(
            "INSERT INTO steps VALUES (1, 14, ?1)",
            params![antigravity_user_payload("Check the desktop board")],
        )
        .unwrap();
        agd.execute(
            "INSERT INTO steps VALUES (2, 15, ?1)",
            params![antigravity_assistant_payload(
                "Desktop board checked; the filter pill needs a contrast fix."
            )],
        )
        .unwrap();

        // --- Copilot session store
        let cop_dir = home.join(".copilot");
        fs::create_dir_all(&cop_dir).unwrap();
        let cop = Connection::open(cop_dir.join("session-store.db")).unwrap();
        cop.execute_batch(
            "CREATE TABLE sessions (id TEXT PRIMARY KEY, cwd TEXT, repository TEXT, host_type TEXT, branch TEXT, summary TEXT, created_at TEXT, updated_at TEXT);
             CREATE TABLE turns (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT, turn_index INTEGER, user_message TEXT, assistant_response TEXT, timestamp TEXT);",
        )
        .unwrap();
        cop.execute(
            "INSERT INTO sessions VALUES (?1, ?2, NULL, NULL, NULL, ?3, ?4, ?5)",
            params![
                "cop-test",
                project_root.display().to_string(),
                "Document the installer flags",
                "2026-12-16T09:00:00Z",
                "2026-12-16T09:05:00Z"
            ],
        )
        .unwrap();
        cop.execute(
            "INSERT INTO turns (session_id, turn_index, user_message, assistant_response, timestamp) VALUES ('cop-test', 1, 'Document the installer flags', 'Installer flags documented in README; installers still need a check.', '2026-12-16T09:05:00Z')",
            [],
        )
        .unwrap();
    }

    #[test]
    fn adapters_extract_latest_requests_and_stopping_points() {
        let home = tempdir().unwrap();
        let project = tempdir().unwrap();
        seed_fixture_home(home.path(), project.path());

        let sessions = discover_sessions(home.path(), 10, HARNESSES);
        let names: Vec<&str> = sessions.iter().map(|s| s.harness.as_str()).collect();
        for expected in HARNESSES {
            assert!(names.contains(expected), "missing harness {expected}");
        }

        let oc = sessions.iter().find(|s| s.harness == "opencode").unwrap();
        assert_eq!(oc.session_id, "ses_test_oc");
        assert_eq!(
            oc.last_user.as_deref(),
            Some("check where antigravity stopped")
        );
        assert_eq!(
            oc.last_assistant.as_deref(),
            Some("Finished the API wiring; next step is the settings page.")
        );
        assert_eq!(oc.resume, "opencode --session ses_test_oc");

        let claude = sessions
            .iter()
            .find(|s| s.harness == "claude-code")
            .unwrap();
        assert_eq!(claude.title, "Add the handoff command");
        assert_eq!(
            claude.last_assistant.as_deref(),
            Some("Handoff command implemented and ready for tests.")
        );
        assert_eq!(
            claude.resume,
            "claude --resume 11111111-1111-1111-1111-111111111111"
        );

        let codex = sessions.iter().find(|s| s.harness == "codex").unwrap();
        assert_eq!(
            codex.last_user.as_deref(),
            Some("Fix the release checksum step")
        );
        assert_eq!(
            codex.last_assistant.as_deref(),
            Some("Checksum step fixed in release.yml; waiting on CI.")
        );
        assert!(codex.resume.starts_with("codex resume 22222222"));

        let ag_desktop = sessions
            .iter()
            .find(|s| s.harness == "antigravity")
            .unwrap();
        assert_eq!(ag_desktop.title, "Desktop Antigravity Check");
        assert_eq!(
            ag_desktop.last_assistant.as_deref(),
            Some("Desktop board checked; the filter pill needs a contrast fix.")
        );

        let ag = sessions
            .iter()
            .find(|s| s.harness == "antigravity-cli")
            .unwrap();
        assert_eq!(ag.title, "Fixture Project Redesign");
        assert_eq!(ag.last_user.as_deref(), Some("Finish the desktop layout"));
        assert_eq!(
            ag.last_assistant.as_deref(),
            Some("Desktop layout done through the context tab; remaining: verify mobile.")
        );
        assert_eq!(ag.step_count, Some(42));
        assert!(ag.artifacts.iter().any(|a| a == "walkthrough.md"));
        let ag_cwd = ag.cwd.as_deref().unwrap();
        assert_eq!(
            fs::canonicalize(ag_cwd).unwrap(),
            fs::canonicalize(project.path()).unwrap()
        );

        let cop = sessions.iter().find(|s| s.harness == "copilot").unwrap();
        assert_eq!(cop.title, "Document the installer flags");
        assert_eq!(
            cop.last_assistant.as_deref(),
            Some("Installer flags documented in README; installers still need a check.")
        );
    }

    #[test]
    fn missing_home_lists_every_harness_gracefully() {
        let home = tempdir().unwrap();
        let sessions = discover_sessions(home.path(), 5, HARNESSES);
        assert!(sessions.is_empty());
    }

    #[test]
    fn timestamp_parser_handles_nanoseconds_and_sqlite_z() {
        let ns = parse_timestamp_flexible("2026-12-18 08:47:30.889342093+00:00").unwrap();
        assert_eq!(
            ns.format("%Y-%m-%d %H:%M:%S").to_string(),
            "2026-12-18 08:47:30"
        );
        let z = parse_timestamp_flexible("2026-11-18T14:13:23.034Z").unwrap();
        assert_eq!(z.format("%Y-%m-%d").to_string(), "2026-11-18");
    }

    #[test]
    fn brief_selects_matching_sessions_and_hides_unrelated_projects() {
        let home = tempdir().unwrap();
        let project = tempdir().unwrap();
        seed_fixture_home(home.path(), project.path());
        fs::create_dir_all(project.path().join(".workflow")).unwrap();
        fs::write(project.path().join(".workflow/tracker.jsonl"), "").unwrap();

        let opts = HandoffOptions {
            home: Some(home.path().to_path_buf()),
            ..Default::default()
        };
        let brief = build_handoff_brief(project.path(), &opts).unwrap();
        assert!(brief.any_project_match);
        assert_eq!(brief.sessions.len(), 6);
        assert!(brief.sessions.iter().all(|s| s.project_match));
        for needle in [
            "OpenCode",
            "Claude Code",
            "Codex",
            "Antigravity (desktop)",
            "Antigravity CLI",
            "GitHub Copilot",
            "Last user request",
            "Stopping point",
            "Suggested next steps",
            "HANDOFF.md",
        ] {
            assert!(brief.markdown.contains(needle), "missing {needle}");
        }

        // Explicit harness filter surfaces recent activity even without a project match.
        let other = tempdir().unwrap();
        let filtered = build_handoff_brief(
            other.path(),
            &HandoffOptions {
                home: Some(home.path().to_path_buf()),
                harness: Some("antigravity-cli".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(filtered.sessions.len(), 1);
        assert!(!filtered.sessions[0].project_match);
        assert!(filtered.markdown.contains("other project"));

        // Without a filter, a non-matching project falls back to recent sessions.
        let unmatched = build_handoff_brief(
            other.path(),
            &HandoffOptions {
                home: Some(home.path().to_path_buf()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!unmatched.any_project_match);
        assert!(!unmatched.sessions.is_empty());
        assert!(unmatched
            .markdown
            .contains("No local session matched this project"));
    }

    #[test]
    fn write_handoff_md_gitignores_local_brief() {
        let home = tempdir().unwrap();
        let project = tempdir().unwrap();
        seed_fixture_home(home.path(), project.path());
        fs::create_dir_all(project.path().join(".workflow")).unwrap();
        fs::write(project.path().join(".workflow/tracker.jsonl"), "").unwrap();

        let brief = build_handoff_brief(
            project.path(),
            &HandoffOptions {
                home: Some(home.path().to_path_buf()),
                ..Default::default()
            },
        )
        .unwrap();
        let path = write_handoff_md(project.path(), &brief.markdown).unwrap();
        assert_eq!(path, project.path().join(".workflow/HANDOFF.md"));
        assert!(path.is_file());
        let ignore = fs::read_to_string(project.path().join(".workflow/.gitignore")).unwrap();
        assert!(ignore.lines().any(|l| l.trim() == "HANDOFF.md"));
    }

    #[test]
    fn session_matching_handles_named_project_and_relative_workspace() {
        let parent = tempdir().unwrap();
        let project = parent.path().join("forgeflow");
        let nested = project.join("src");
        fs::create_dir_all(&nested).unwrap();
        let mut session = HarnessSession {
            harness: "opencode".into(),
            session_id: "s".into(),
            title: "Forge Flow setup".into(),
            cwd: Some("/".into()),
            updated_at: Utc::now(),
            step_count: None,
            last_user: None,
            last_assistant: None,
            resume: "opencode --session s".into(),
            artifacts: Vec::new(),
            source_path: None,
        };
        assert!(session_matches_project(&session, &project));
        session.title = "Unrelated work".into();
        assert!(!session_matches_project(&session, &project));
        session.cwd = Some(nested.display().to_string());
        assert!(session_matches_project(&session, &project));
    }
}
