//! Highlight-to-agent comment backlog stored locally in `.workflow/comments.json`.
//!
//! The Notice Board and desktop app let people highlight a passage in any context
//! file and leave a note for agents. Agents read and answer that inbox through MCP
//! (`comments_list`, `comments_reply`) and can resolve comments once addressed.
//! The file is gitignored so private review notes stay local.

use crate::context::read_context_file;
use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const COMMENTS_MAX_COUNT: usize = 500;
pub const COMMENT_BODY_MAX_CHARS: usize = 8000;
pub const COMMENT_AUTHOR_MAX_CHARS: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommentReply {
    pub id: String,
    pub author: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentComment {
    pub id: String,
    /// Repository-relative path of the context file the highlight came from.
    pub file: String,
    /// Verbatim highlighted passage the comment is anchored to.
    pub quote: String,
    /// The note for the agent (or a general backlog comment when quote is empty).
    pub body: String,
    /// `user` for people, harness/agent name for agent replies.
    pub author: String,
    /// `open` (still in the agent backlog) or `resolved`.
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub replies: Vec<CommentReply>,
}

pub fn comments_path(root: &Path) -> PathBuf {
    root.join(".workflow").join("comments.json")
}

pub fn load_comments(root: &Path) -> Result<Vec<AgentComment>> {
    let path = comments_path(root);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw =
        fs::read_to_string(&path).with_context(|| format!("Failed to read {}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let comments: Vec<AgentComment> = serde_json::from_str(&raw)
        .with_context(|| format!("Failed to parse {}", path.display()))?;
    Ok(comments)
}

pub fn save_comments(root: &Path, comments: &[AgentComment]) -> Result<()> {
    let path = comments_path(root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_string_pretty(comments)? + "\n";
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, body)?;
    if let Err(err) = fs::rename(&tmp, &path) {
        // Windows cannot rename over an existing file; fall back to a direct write.
        let bytes = fs::read(&tmp).unwrap_or_default();
        let _ = fs::remove_file(&tmp);
        fs::write(&path, bytes)
            .with_context(|| format!("Failed to save {} (rename failed: {err})", path.display()))?;
    }
    Ok(())
}

fn clean_field<'a>(value: &'a str, field: &str, max_chars: usize) -> Result<&'a str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        bail!("{field} is required");
    }
    if trimmed.chars().count() > max_chars {
        bail!("{field} is too long (maximum {max_chars} characters)");
    }
    Ok(trimmed)
}

fn clean_author(author: Option<&str>, default: &str) -> String {
    author
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| a.chars().take(COMMENT_AUTHOR_MAX_CHARS).collect())
        .unwrap_or_else(|| default.to_string())
}

fn next_numbered_id(prefix: &str, existing: impl IntoIterator<Item = String>) -> String {
    let mut max = 0usize;
    for id in existing {
        if let Some(rest) = id.strip_prefix(prefix) {
            if let Ok(n) = rest.parse::<usize>() {
                max = max.max(n);
            }
        }
    }
    format!("{prefix}{:03}", max + 1)
}

pub fn validate_status(status: &str) -> Result<String> {
    match status.trim().to_ascii_lowercase().as_str() {
        "open" | "backlog" => Ok("open".to_string()),
        "resolved" | "done" | "closed" => Ok("resolved".to_string()),
        other => bail!("Unknown comment status: {other} (expected open|resolved)"),
    }
}

/// Create a highlight-to-agent comment in the local backlog inbox.
pub fn add_comment(
    root: &Path,
    file: &str,
    quote: &str,
    body: &str,
    author: Option<&str>,
) -> Result<AgentComment> {
    let target = read_context_file(root, file)?;
    let quote = quote.trim();
    if quote.is_empty() {
        bail!("Highlighted text is required — select a passage in the context file first");
    }
    if quote.chars().count() > crate::context::CONTEXT_QUOTE_MAX_CHARS {
        bail!(
            "Highlighted text is too long (maximum {} characters)",
            crate::context::CONTEXT_QUOTE_MAX_CHARS
        );
    }
    let body = clean_field(body, "Comment body", COMMENT_BODY_MAX_CHARS)?;
    let author = clean_author(author, "user");

    let mut comments = load_comments(root)?;
    if comments.len() >= COMMENTS_MAX_COUNT {
        bail!("Comment inbox is full ({COMMENTS_MAX_COUNT} comments); resolve or remove old entries first");
    }
    let now = Utc::now();
    let id = next_numbered_id("c-", comments.iter().map(|c| c.id.clone()));
    let comment = AgentComment {
        id,
        file: target.info.path,
        quote: quote.to_string(),
        body: body.to_string(),
        author,
        status: "open".to_string(),
        created_at: now,
        updated_at: now,
        replies: Vec::new(),
    };
    comments.push(comment.clone());
    save_comments(root, &comments)?;
    Ok(comment)
}

/// Append an agent (or user) reply to an existing comment and optionally resolve it.
pub fn reply_to_comment(
    root: &Path,
    id: &str,
    body: &str,
    author: Option<&str>,
    resolve: Option<bool>,
) -> Result<AgentComment> {
    let id = id.trim();
    if id.is_empty() {
        bail!("Comment id is required");
    }
    let body = clean_field(body, "Reply body", COMMENT_BODY_MAX_CHARS)?;
    let author = clean_author(author, "agent");

    let mut comments = load_comments(root)?;
    let Some(comment) = comments.iter_mut().find(|c| c.id == id) else {
        bail!("Unknown comment id: {id}");
    };
    let now = Utc::now();
    let reply_id = next_numbered_id(
        "r-",
        comment
            .replies
            .iter()
            .map(|r| r.id.trim_start_matches(&format!("{id}-")).to_string()),
    );
    comment.replies.push(CommentReply {
        id: format!("{id}-{reply_id}"),
        author,
        body: body.to_string(),
        created_at: now,
    });
    comment.updated_at = now;
    if let Some(resolve) = resolve {
        comment.status = if resolve { "resolved" } else { "open" }.to_string();
    }
    let updated = comment.clone();
    save_comments(root, &comments)?;
    Ok(updated)
}

/// Move a comment between `open` and `resolved`.
pub fn set_comment_status(root: &Path, id: &str, status: &str) -> Result<AgentComment> {
    let id = id.trim();
    if id.is_empty() {
        bail!("Comment id is required");
    }
    let status = validate_status(status)?;
    let mut comments = load_comments(root)?;
    let Some(comment) = comments.iter_mut().find(|c| c.id == id) else {
        bail!("Unknown comment id: {id}");
    };
    comment.status = status;
    comment.updated_at = Utc::now();
    let updated = comment.clone();
    save_comments(root, &comments)?;
    Ok(updated)
}

/// List comments, newest activity first with open items before resolved ones.
///
/// `status`: `open` | `resolved` | `all` (default all). `file`: optional exact
/// context-file path filter.
pub fn list_comments(
    root: &Path,
    status: Option<&str>,
    file: Option<&str>,
    limit: Option<usize>,
) -> Result<Vec<AgentComment>> {
    let status_filter = match status.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(validate_status(s).or_else(|err| {
            if s.eq_ignore_ascii_case("all") || s.eq_ignore_ascii_case("any") {
                Ok("all".to_string())
            } else {
                Err(err)
            }
        })?),
        None => None,
    };
    let file_filter = match file.map(str::trim).filter(|s| !s.is_empty()) {
        Some(f) => Some(crate::context::normalize_rel_path(f)?),
        None => None,
    };

    let mut comments = load_comments(root)?;
    if let Some(status) = &status_filter {
        if status != "all" {
            comments.retain(|c| c.status == *status);
        }
    }
    if let Some(file) = &file_filter {
        comments.retain(|c| c.file == *file);
    }
    comments.sort_by(|a, b| {
        let rank = |c: &AgentComment| if c.status == "open" { 0 } else { 1 };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });
    if let Some(limit) = limit {
        comments.truncate(limit);
    }
    Ok(comments)
}

/// Count of open items currently waiting in the agent backlog inbox.
pub fn open_comment_count(root: &Path) -> usize {
    load_comments(root)
        .map(|c| c.iter().filter(|c| c.status == "open").count())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn project_with_context() -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".workflow")).unwrap();
        fs::create_dir_all(dir.path().join("docs")).unwrap();
        fs::write(
            dir.path().join("docs/ARCHITECTURE.md"),
            "# Architecture\n\n- Event sourcing for every billing mutation.\n",
        )
        .unwrap();
        fs::write(dir.path().join("AGENTS.md"), "# Agents\n").unwrap();
        dir
    }

    #[test]
    fn adds_lists_replies_and_resolves_highlight_comments() {
        let dir = project_with_context();
        let root = dir.path();

        let c1 = add_comment(
            root,
            "docs/ARCHITECTURE.md",
            "Event sourcing for every billing mutation.",
            "Should this cover refunds too?",
            None,
        )
        .unwrap();
        assert_eq!(c1.id, "c-001");
        assert_eq!(c1.file, "docs/ARCHITECTURE.md");
        assert_eq!(c1.author, "user");
        assert_eq!(c1.status, "open");
        assert!(c1.replies.is_empty());

        let c2 = add_comment(
            root,
            "./AGENTS.md",
            "Agents",
            "Keep this short.",
            Some("alice"),
        )
        .unwrap();
        assert_eq!(c2.id, "c-002");
        assert_eq!(c2.file, "AGENTS.md");
        assert_eq!(c2.author, "alice");

        let open = list_comments(root, Some("open"), None, None).unwrap();
        assert_eq!(open.len(), 2);
        assert_eq!(open[0].id, "c-002");

        let only_doc =
            list_comments(root, Some("all"), Some("docs/ARCHITECTURE.md"), None).unwrap();
        assert_eq!(only_doc.len(), 1);
        assert_eq!(only_doc[0].id, "c-001");

        let replied = reply_to_comment(
            root,
            "c-001",
            "Yes — added a refunds section to the plan.",
            Some("opencode"),
            Some(true),
        )
        .unwrap();
        assert_eq!(replied.status, "resolved");
        assert_eq!(replied.replies.len(), 1);
        assert_eq!(replied.replies[0].author, "opencode");
        assert_eq!(replied.replies[0].id, "c-001-r-001");

        let replied2 =
            reply_to_comment(root, "c-001", "Also covers partial refunds.", None, None).unwrap();
        assert_eq!(replied2.replies.len(), 2);
        assert_eq!(replied2.replies[1].author, "agent");
        assert_eq!(replied2.replies[1].id, "c-001-r-002");

        assert_eq!(open_comment_count(root), 1);
        let resolved = list_comments(root, Some("resolved"), None, None).unwrap();
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].id, "c-001");

        let reopened = set_comment_status(root, "c-001", "open").unwrap();
        assert_eq!(reopened.status, "open");
        assert_eq!(open_comment_count(root), 2);

        // Persisted on disk as readable JSON and reloadable.
        let raw = fs::read_to_string(comments_path(root)).unwrap();
        assert!(raw.contains("\"quote\": \"Event sourcing for every billing mutation.\""));
        assert_eq!(load_comments(root).unwrap().len(), 2);
    }

    #[test]
    fn rejects_invalid_comments_and_targets() {
        let dir = project_with_context();
        let root = dir.path();

        assert!(add_comment(root, "docs/ARCHITECTURE.md", "", "note", None).is_err());
        assert!(add_comment(root, "docs/ARCHITECTURE.md", "quote", "   ", None).is_err());
        assert!(add_comment(root, "Cargo.toml", "quote", "note", None).is_err());
        assert!(add_comment(root, "../outside.md", "quote", "note", None).is_err());

        let c = add_comment(root, "docs/ARCHITECTURE.md", "Event sourcing", "ok", None).unwrap();
        assert!(reply_to_comment(root, "missing", "body", None, None).is_err());
        assert!(reply_to_comment(root, &c.id, "", None, None).is_err());
        assert!(set_comment_status(root, &c.id, "maybe").is_err());
        assert!(list_comments(root, Some("bogus"), None, None).is_err());
    }
}
