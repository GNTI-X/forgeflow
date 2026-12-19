use crate::config::ProjectConfig;
use crate::EMBEDDED_ASSETS;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackerEvent {
    pub id: String,
    pub title: String,
    pub phase: String,  // scope | architect | develop | verify | done
    pub status: String, // open | in_progress | blocked | accepted | done
    pub agent: String,
    pub spec_path: Option<String>,
    pub notes: Option<String>,
    pub updated_at: DateTime<Utc>,
}

pub fn tracker_log_path(root: &Path) -> PathBuf {
    root.join(".workflow").join("tracker.jsonl")
}

pub fn active_md_path(root: &Path) -> PathBuf {
    root.join(".workflow").join("ACTIVE.md")
}

pub fn plans_dir(root: &Path) -> PathBuf {
    root.join(".workflow").join("plans")
}

const WORKFLOW_IGNORE_HEADER: &str =
    "# ForgeFlow local runtime state and private findings — never commit";
/// Files under `.workflow/` that must stay local. In particular, security audit
/// reports, baselines, and review findings must never be published with the repo.
pub const WORKFLOW_IGNORE_ENTRIES: &[&str] = &[
    "index.db",
    "index.db-*",
    "board-data.js",
    "comments.json",
    "security/",
    "reviews/",
    "HANDOFF.md",
];

/// Ensure `.workflow/.gitignore` protects private findings and generated runtime
/// files without modifying the repository's root `.gitignore` or clobbering
/// user-authored lines. Idempotent.
pub fn ensure_workflow_gitignore(root: &Path) -> Result<PathBuf> {
    let wf = root.join(".workflow");
    fs::create_dir_all(&wf)?;
    let path = wf.join(".gitignore");
    let existing = if path.exists() {
        fs::read_to_string(&path)?
    } else {
        String::new()
    };

    let present: Vec<&str> = existing.lines().map(str::trim).collect();
    let missing: Vec<&str> = WORKFLOW_IGNORE_ENTRIES
        .iter()
        .copied()
        .filter(|entry| !present.contains(entry))
        .collect();
    if missing.is_empty() {
        return Ok(path);
    }

    let mut updated = existing.trim_end().to_string();
    if !updated.is_empty() {
        updated.push_str("\n\n");
    }
    if !existing.contains(WORKFLOW_IGNORE_HEADER) {
        updated.push_str(WORKFLOW_IGNORE_HEADER);
        updated.push('\n');
    }
    for entry in missing {
        updated.push_str(entry);
        updated.push('\n');
    }
    fs::write(&path, updated)?;
    Ok(path)
}

pub fn init_workflow_dirs(root: &Path) -> Result<()> {
    let wf = root.join(".workflow");
    fs::create_dir_all(wf.join("scope"))?;
    fs::create_dir_all(wf.join("plans"))?;
    fs::create_dir_all(wf.join("reviews"))?;
    fs::create_dir_all(wf.join("security"))?;
    fs::create_dir_all(wf.join("releases"))?;
    ensure_workflow_gitignore(root)?;

    let plan_tpl = wf.join("plans").join("template.md");
    if !plan_tpl.exists() {
        if let Some(f) = EMBEDDED_ASSETS.get_file("templates/PLAN.template.md") {
            fs::write(&plan_tpl, f.contents())?;
        }
    }

    let design_md = wf.join("design.md");
    if !design_md.exists() {
        if let Some(f) = EMBEDDED_ASSETS.get_file("templates/DESIGN.template.md") {
            fs::write(&design_md, f.contents())?;
        }
    }

    let log = tracker_log_path(root);
    if !log.exists() {
        fs::write(&log, "")?;
    }

    Ok(())
}

pub fn append_event(root: &Path, event: &TrackerEvent) -> Result<()> {
    let path = tracker_log_path(root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    let line = serde_json::to_string(event)?;
    writeln!(file, "{line}")?;
    Ok(())
}

pub fn load_projected_items(root: &Path) -> Result<Vec<TrackerEvent>> {
    let path = tracker_log_path(root);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let file = fs::File::open(&path)?;
    let reader = BufReader::new(file);
    let mut latest: BTreeMap<String, TrackerEvent> = BTreeMap::new();

    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(ev) = serde_json::from_str::<TrackerEvent>(trimmed) {
            latest.insert(ev.id.clone(), ev);
        }
    }

    let mut items: Vec<TrackerEvent> = latest.into_values().collect();
    items.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(items)
}

pub fn next_feature_id(root: &Path) -> Result<String> {
    let items = load_projected_items(root)?;
    let max_num = items
        .iter()
        .filter_map(|i| i.id.strip_prefix("F-").and_then(|n| n.parse::<u32>().ok()))
        .max()
        .unwrap_or(0);
    Ok(format!("F-{:03}", max_num + 1))
}

pub fn create_plan_file(root: &Path, id: &str, title: &str, depth: &str) -> Result<PathBuf> {
    let slug: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");

    let filename = format!(
        "{}-{}.md",
        id.to_lowercase(),
        if slug.is_empty() { "feature" } else { &slug }
    );
    let out_path = plans_dir(root).join(filename);
    let tpl = EMBEDDED_ASSETS
        .get_file("templates/PLAN.template.md")
        .context("Missing PLAN.template.md")?
        .contents_utf8()
        .context("Invalid UTF-8 in embedded template")?;

    let today = Utc::now().format("%Y-%m-%d").to_string();
    let rendered = tpl
        .replace("# NNN — Feature Title", &format!("# {id} — {title}"))
        .replace("Alpha", depth)
        .replace("YYYY-MM-DD", &today);

    fs::create_dir_all(plans_dir(root))?;
    fs::write(&out_path, rendered)?;
    Ok(out_path)
}

pub fn sync_active_md(root: &Path, cfg: &ProjectConfig) -> Result<String> {
    let items = load_projected_items(root)?;
    let total = items.len();
    let done_items: Vec<&TrackerEvent> = items
        .iter()
        .filter(|i| i.phase == "done" || i.status == "done")
        .collect();
    let active_items: Vec<&TrackerEvent> = items
        .iter()
        .filter(|i| i.phase != "done" && i.status != "done")
        .collect();

    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "# Active Engineering Window — {}",
        cfg.project_name
    ));
    lines.push(String::new());
    lines.push(format!(
        "> Auto-generated rolling summary (capped at {} lines). Full history: `.workflow/tracker.jsonl` ({total} total items, {} shipped).",
        cfg.active_md_max_lines,
        done_items.len()
    ));
    lines.push(format!(
        "> Workflow Depth: **{}** | Indexer: **{}** | Updated: `{}`",
        cfg.depth.as_str(),
        cfg.indexer_mode.as_str(),
        Utc::now().format("%Y-%m-%d %H:%M UTC")
    ));
    lines.push(String::new());

    if cfg.brownfield && total == 0 {
        lines.push("## Next Step (Brownfield Codebase)".to_string());
        lines.push("- Run `/onboard` first so `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `.workflow/design.md`, and `.workflow/scope/scope.md` capture your real codebase (infer from repo evidence, ask only what code cannot answer), then `/scope` your next slice. Run `forgeflow onboard` for a recon and readiness check.".to_string());
        lines.push(String::new());
    }

    lines.push(format!("## Active & In-Progress ({})", active_items.len()));
    if active_items.is_empty() {
        lines.push(
            "- No active items yet. Run `/scope` or `forgeflow track add \"Feature title\"`."
                .to_string(),
        );
    } else {
        let max_active = cfg.active_md_max_lines.saturating_sub(35).max(10);
        for item in active_items.iter().take(max_active) {
            let spec = item
                .spec_path
                .as_deref()
                .map(|p| format!(" (`{p}`)"))
                .unwrap_or_default();
            let notes = item
                .notes
                .as_deref()
                .map(|n| format!(" — {n}"))
                .unwrap_or_default();
            lines.push(format!(
                "- **{}** [{} / {}] {}{}{} _({})_",
                item.id, item.phase, item.status, item.title, spec, notes, item.agent
            ));
        }
        if active_items.len() > max_active {
            lines.push(format!(
                "- _...and {} more active items. Query with `forgeflow track list` or `forgeflow search`._",
                active_items.len() - max_active
            ));
        }
    }

    lines.push(String::new());
    lines.push("## Recently Shipped (Last 8)".to_string());
    if done_items.is_empty() {
        lines.push("- None shipped yet.".to_string());
    } else {
        for item in done_items.iter().rev().take(8) {
            lines.push(format!(
                "- **{}** {} _(shipped {})_",
                item.id,
                item.title,
                item.updated_at.format("%Y-%m-%d")
            ));
        }
    }

    if lines.len() > cfg.active_md_max_lines {
        lines.truncate(cfg.active_md_max_lines - 1);
        lines.push(
            "_Truncated to active line budget. Use `forgeflow search` for archived history._"
                .to_string(),
        );
    }

    let content = lines.join("\n") + "\n";
    fs::write(active_md_path(root), &content)?;
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn workflow_gitignore_protects_private_findings_and_preserves_user_lines() {
        let dir = tempdir().unwrap();
        init_workflow_dirs(dir.path()).unwrap();

        assert!(dir.path().join(".workflow/security").is_dir());
        assert!(dir.path().join(".workflow/reviews").is_dir());
        let ignore_path = dir.path().join(".workflow/.gitignore");
        let first = fs::read_to_string(&ignore_path).unwrap();
        for entry in [
            "index.db",
            "board-data.js",
            "security/",
            "reviews/",
            "HANDOFF.md",
        ] {
            assert!(
                first.lines().any(|line| line.trim() == entry),
                "missing {entry}"
            );
        }

        // Re-running is idempotent.
        ensure_workflow_gitignore(dir.path()).unwrap();
        assert_eq!(fs::read_to_string(&ignore_path).unwrap(), first);

        // Existing user-authored lines survive and missing protections are appended once.
        let custom_dir = tempdir().unwrap();
        fs::create_dir_all(custom_dir.path().join(".workflow")).unwrap();
        fs::write(
            custom_dir.path().join(".workflow/.gitignore"),
            "custom.tmp\n",
        )
        .unwrap();
        ensure_workflow_gitignore(custom_dir.path()).unwrap();
        let merged = fs::read_to_string(custom_dir.path().join(".workflow/.gitignore")).unwrap();
        assert!(merged.starts_with("custom.tmp\n"));
        assert_eq!(merged.matches("\nsecurity/\n").count(), 1);
        ensure_workflow_gitignore(custom_dir.path()).unwrap();
        assert_eq!(
            fs::read_to_string(custom_dir.path().join(".workflow/.gitignore")).unwrap(),
            merged
        );
    }

    #[test]
    fn active_md_stays_capped_with_thousands_of_tracker_events() {
        let dir = tempdir().unwrap();
        init_workflow_dirs(dir.path()).unwrap();
        let cfg = ProjectConfig::new("mega-repo", false);

        for i in 1..=1500 {
            let phase = if i <= 1200 { "done" } else { "develop" };
            let status = if i <= 1200 { "done" } else { "in_progress" };
            append_event(
                dir.path(),
                &TrackerEvent {
                    id: format!("F-{i:04}"),
                    title: format!("Feature number {i}"),
                    phase: phase.to_string(),
                    status: status.to_string(),
                    agent: "opencode".to_string(),
                    spec_path: None,
                    notes: None,
                    updated_at: Utc::now(),
                },
            )
            .unwrap();
        }

        let active = sync_active_md(dir.path(), &cfg).unwrap();
        assert!(active.lines().count() <= cfg.active_md_max_lines);
        assert!(active.contains("1500 total items, 1200 shipped"));
    }
}
