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
    pub status: String, // open | in_progress | blocked | deferred | accepted | done
    pub agent: String,
    pub spec_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    pub notes: Option<String>,
    pub updated_at: DateTime<Utc>,
}

pub const TRACKER_MARKER_START: &str = "<!-- forgeflow:tracker-start -->";
pub const TRACKER_MARKER_END: &str = "<!-- forgeflow:tracker-end -->";

pub fn tracker_log_path(root: &Path) -> PathBuf {
    root.join(".workflow").join("tracker.jsonl")
}

pub fn active_md_path(root: &Path) -> PathBuf {
    root.join(".workflow").join("ACTIVE.md")
}

pub fn plans_dir(root: &Path) -> PathBuf {
    root.join(".workflow").join("plans")
}

/// Resolve the active `build-plan.md` location: `<context_dir>/build-plan.md`
/// when a context directory is configured or detected, otherwise `.workflow/build-plan.md`.
pub fn build_plan_path(root: &Path, cfg: &ProjectConfig) -> PathBuf {
    if let Some(dir) = cfg.resolved_context_dir(root) {
        root.join(dir).join("build-plan.md")
    } else {
        root.join(".workflow").join("build-plan.md")
    }
}

/// Resolve the active `progress-tracker.md` location: `<context_dir>/progress-tracker.md`
/// when a context directory is configured or detected, otherwise `.workflow/progress-tracker.md`.
pub fn progress_tracker_path(root: &Path, cfg: &ProjectConfig) -> PathBuf {
    if let Some(dir) = cfg.resolved_context_dir(root) {
        root.join(dir).join("progress-tracker.md")
    } else {
        root.join(".workflow").join("progress-tracker.md")
    }
}

/// Scaffold `build-plan.md` from the embedded template only if it does not already exist.
pub fn ensure_build_plan(root: &Path, cfg: &ProjectConfig) -> Result<PathBuf> {
    let path = build_plan_path(root, cfg);
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        if let Some(f) = EMBEDDED_ASSETS.get_file("templates/BUILD_PLAN.template.md") {
            fs::write(&path, f.contents())?;
        }
    }
    Ok(path)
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
    let bp = build_plan_path(root, cfg);
    if bp.is_file() {
        let bp_rel = bp
            .strip_prefix(root)
            .unwrap_or(&bp)
            .to_string_lossy()
            .replace('\\', "/");
        lines.push(format!("> Build Plan: `{bp_rel}`"));
    }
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

fn milestone_label_for(item: &TrackerEvent) -> &str {
    item.milestone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("General Milestones")
}

fn is_item_done(item: &TrackerEvent) -> bool {
    item.phase.eq_ignore_ascii_case("done") || item.status.eq_ignore_ascii_case("done")
}

fn is_item_deferred(item: &TrackerEvent) -> bool {
    item.status.eq_ignore_ascii_case("deferred")
}

/// Group projected tracker items by milestone in first-seen order.
pub fn group_items_by_milestone(items: &[TrackerEvent]) -> Vec<(String, Vec<TrackerEvent>)> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, Vec<TrackerEvent>> = BTreeMap::new();
    for item in items {
        let key = milestone_label_for(item).to_string();
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(item.clone());
    }
    order
        .into_iter()
        .filter_map(|k| groups.remove(&k).map(|v| (k, v)))
        .collect()
}

fn managed_tracker_block_range(content: &str) -> Option<(usize, usize)> {
    let mut start: Option<usize> = None;
    let mut offset = 0usize;
    for line in content.split_inclusive('\n') {
        let trimmed = line.trim();
        if start.is_none() && trimmed == TRACKER_MARKER_START {
            start = Some(offset);
        } else if start.is_some() && trimmed == TRACKER_MARKER_END {
            return Some((start.unwrap(), offset + line.len()));
        }
        offset += line.len();
    }
    None
}

/// Non-destructively project `.workflow/tracker.jsonl` into `progress-tracker.md`
/// grouped by milestone with checkboxes and status badges.
///
/// If the target file already contains hand-authored prose without ForgeFlow
/// markers, the managed block is appended without modifying a single existing line.
pub fn sync_progress_tracker_md(root: &Path, cfg: &ProjectConfig) -> Result<PathBuf> {
    let items = load_projected_items(root)?;
    let path = progress_tracker_path(root, cfg);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let groups = group_items_by_milestone(&items);
    let mut block_lines: Vec<String> = Vec::new();
    block_lines.push(TRACKER_MARKER_START.to_string());
    block_lines.push("## Tracked Milestones".to_string());
    block_lines.push(String::new());
    block_lines.push(format!(
        "> Auto-projected from `.workflow/tracker.jsonl` ({} items). Do not edit inside these markers.",
        items.len()
    ));
    block_lines.push(String::new());

    if groups.is_empty() {
        block_lines.push(
            "- No tracked milestones yet. Add one with `forgeflow track add \"Title\" --milestone \"Phase 1\"`."
                .to_string(),
        );
    } else {
        for (idx, (milestone, group_items)) in groups.iter().enumerate() {
            let done_count = group_items.iter().filter(|i| is_item_done(i)).count();
            let deferred_count = group_items.iter().filter(|i| is_item_deferred(i)).count();
            let total = group_items.len();
            let badge = if total > 0 && done_count == total {
                "Completed ✅"
            } else if total > 0 && deferred_count == total {
                "Deferred ⏸️"
            } else {
                "In Progress"
            };
            block_lines.push(format!(
                "### {}. {} ({badge} — {done_count}/{total})",
                idx + 1,
                milestone
            ));
            block_lines.push(String::new());
            for item in group_items {
                let done = is_item_done(item);
                let deferred = is_item_deferred(item);
                let check = if done { "x" } else { " " };
                let suffix = if deferred { " *(Deferred)*" } else { "" };
                let spec = item
                    .spec_path
                    .as_deref()
                    .map(|p| format!(" — spec: `{p}`"))
                    .unwrap_or_default();
                let notes = item
                    .notes
                    .as_deref()
                    .map(|n| format!(" — {}", n.replace('\n', " ")))
                    .unwrap_or_default();
                block_lines.push(format!(
                    "- [{check}] **{}**: {}{suffix}{spec}{notes} _({} / {})_",
                    item.id, item.title, item.phase, item.agent
                ));
            }
            block_lines.push(String::new());
        }
    }
    block_lines.push(TRACKER_MARKER_END.to_string());
    let block = block_lines.join("\n") + "\n";

    let updated = if path.exists() {
        let existing = fs::read_to_string(&path)?;
        if let Some((start, end)) = managed_tracker_block_range(&existing) {
            let mut out = String::with_capacity(existing.len() + block.len());
            out.push_str(&existing[..start]);
            out.push_str(&block);
            out.push_str(&existing[end..]);
            out
        } else {
            let mut out = existing;
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&block);
            out
        }
    } else {
        format!(
            "# Progress Tracker — {}\n\nLiving roadmap grouped by milestone. For compact agent context, read `.workflow/ACTIVE.md` (<=120 lines) or search with `forgeflow search`.\n\n{block}",
            cfg.project_name
        )
    };

    fs::write(&path, updated)?;
    Ok(path)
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
                    milestone: None,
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

    #[test]
    fn sync_progress_tracker_preserves_hand_authored_prose_and_groups_milestones() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("context")).unwrap();
        let existing = "# Hand-Authored Progress Tracker\n\nImportant historical narrative.\n";
        fs::write(root.join("context/progress-tracker.md"), existing).unwrap();

        let cfg = ProjectConfig::new("hybrid", true);
        assert_eq!(
            progress_tracker_path(root, &cfg),
            root.join("context/progress-tracker.md")
        );

        append_event(
            root,
            &TrackerEvent {
                id: "F-001".to_string(),
                title: "Core engine".to_string(),
                phase: "done".to_string(),
                status: "done".to_string(),
                agent: "antigravity".to_string(),
                spec_path: None,
                milestone: Some("Phase 1 — Core".to_string()),
                notes: None,
                updated_at: Utc::now(),
            },
        )
        .unwrap();
        append_event(
            root,
            &TrackerEvent {
                id: "F-002".to_string(),
                title: "Later audit".to_string(),
                phase: "scope".to_string(),
                status: "deferred".to_string(),
                agent: "human".to_string(),
                spec_path: None,
                milestone: Some("Phase 2 — Governance".to_string()),
                notes: None,
                updated_at: Utc::now(),
            },
        )
        .unwrap();

        sync_progress_tracker_md(root, &cfg).unwrap();
        let first = fs::read_to_string(root.join("context/progress-tracker.md")).unwrap();
        assert!(first.starts_with(existing));
        assert!(first.contains("Phase 1 — Core (Completed ✅ — 1/1)"));
        assert!(first.contains("- [x] **F-001**: Core engine"));
        assert!(first.contains("Phase 2 — Governance (Deferred ⏸️ — 0/1)"));
        assert!(first.contains("*(Deferred)*"));

        // Re-running must be idempotent and never duplicate the managed block.
        sync_progress_tracker_md(root, &cfg).unwrap();
        let second = fs::read_to_string(root.join("context/progress-tracker.md")).unwrap();
        assert_eq!(first, second);
        assert_eq!(second.matches(TRACKER_MARKER_START).count(), 1);
    }
}
