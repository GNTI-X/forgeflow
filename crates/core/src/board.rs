use crate::agents_md::count_agents_md_lines;
use crate::comments::{list_comments, open_comment_count, AgentComment};
use crate::config::ProjectConfig;
use crate::context::{load_context_files, ContextFile};
use crate::tracker::{
    active_md_path, build_plan_path, group_items_by_milestone, load_projected_items,
    progress_tracker_path, TrackerEvent,
};
use crate::EMBEDDED_ASSETS;
use anyhow::{Context, Result};
use chrono::Utc;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct MilestoneSummary {
    pub name: String,
    pub total: usize,
    pub done: usize,
    pub active: usize,
    pub deferred: usize,
    pub items: Vec<TrackerEvent>,
}

#[derive(Debug, Serialize)]
pub struct BoardState {
    pub project: String,
    pub depth: String,
    pub agents_md_lines: usize,
    pub agents_md_budget: usize,
    pub indexer_mode: String,
    pub items: Vec<TrackerEvent>,
    pub active_md: String,
    /// Repository-relative path to `build-plan.md` when present.
    pub build_plan_path: Option<String>,
    /// Loaded content of `build-plan.md` (capped at 64 KiB) when present.
    pub build_plan_md: Option<String>,
    /// Repository-relative path to `progress-tracker.md` when present.
    pub progress_tracker_path: Option<String>,
    /// Tracker items grouped by milestone with progress counts.
    pub milestones: Vec<MilestoneSummary>,
    /// Every discoverable project context file (bounded/truncated for snapshot safety).
    pub context_files: Vec<ContextFile>,
    /// Local highlight-to-agent comment backlog (newest activity first).
    pub comments: Vec<AgentComment>,
    pub open_comments: usize,
    pub updated_at: String,
}

fn rel_string(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

pub fn build_milestones(items: &[TrackerEvent]) -> Vec<MilestoneSummary> {
    group_items_by_milestone(items)
        .into_iter()
        .map(|(name, group_items)| {
            let total = group_items.len();
            let done = group_items
                .iter()
                .filter(|i| {
                    i.phase.eq_ignore_ascii_case("done") || i.status.eq_ignore_ascii_case("done")
                })
                .count();
            let deferred = group_items
                .iter()
                .filter(|i| i.status.eq_ignore_ascii_case("deferred"))
                .count();
            let active = total.saturating_sub(done + deferred);
            MilestoneSummary {
                name,
                total,
                done,
                active,
                deferred,
                items: group_items,
            }
        })
        .collect()
}

pub fn build_board_state(root: &Path, cfg: &ProjectConfig) -> Result<BoardState> {
    let items = load_projected_items(root)?;
    let active_md = fs::read_to_string(active_md_path(root)).unwrap_or_default();
    let bp_file = build_plan_path(root, cfg);
    let (build_plan_path, build_plan_md) = if bp_file.is_file() {
        let rel = rel_string(root, &bp_file);
        let raw = fs::read(&bp_file).unwrap_or_default();
        let cap = crate::context::CONTEXT_FILE_MAX_BYTES;
        let slice = if raw.len() > cap { &raw[..cap] } else { &raw };
        (Some(rel), Some(String::from_utf8_lossy(slice).into_owned()))
    } else {
        (None, None)
    };
    let pt_file = progress_tracker_path(root, cfg);
    let progress_tracker_path = if pt_file.is_file() {
        Some(rel_string(root, &pt_file))
    } else {
        None
    };
    let milestones = build_milestones(&items);
    let context_files = load_context_files(root).unwrap_or_default();
    let comments = list_comments(root, Some("all"), None, None).unwrap_or_default();
    let open_comments = open_comment_count(root);
    Ok(BoardState {
        project: cfg.project_name.clone(),
        depth: cfg.depth.as_str().to_string(),
        agents_md_lines: count_agents_md_lines(root),
        agents_md_budget: cfg.agents_md_budget,
        indexer_mode: cfg.indexer_mode.as_str().to_string(),
        items,
        active_md,
        build_plan_path,
        build_plan_md,
        progress_tracker_path,
        milestones,
        context_files,
        comments,
        open_comments,
        updated_at: Utc::now().to_rfc3339(),
    })
}

pub fn write_static_board(root: &Path, cfg: &ProjectConfig) -> Result<PathBuf> {
    let wf = root.join(".workflow");
    fs::create_dir_all(&wf)?;

    let html_file = EMBEDDED_ASSETS
        .get_file("board.html")
        .context("Missing embedded board.html")?;
    let html_path = wf.join("board.html");
    fs::write(&html_path, html_file.contents())?;

    let state = build_board_state(root, cfg)?;
    let json = serde_json::to_string(&state)?;
    let js_path = wf.join("board-data.js");
    fs::write(&js_path, format!("window.__FORGEFLOW_DATA__ = {json};\n"))?;

    Ok(html_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comments::add_comment;
    use tempfile::tempdir;

    #[test]
    fn board_state_includes_context_files_and_comment_inbox() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        crate::tracker::init_workflow_dirs(root).unwrap();
        fs::write(root.join("AGENTS.md"), "# Agents\n\nBe concise.\n").unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs/ARCH.md"), "# Arch\n\nEvent sourced.\n").unwrap();
        add_comment(
            root,
            "docs/ARCH.md",
            "Event sourced.",
            "Does this cover billing?",
            None,
        )
        .unwrap();

        let cfg = ProjectConfig::new("demo", false);
        let state = build_board_state(root, &cfg).unwrap();
        assert_eq!(state.open_comments, 1);
        assert_eq!(state.comments.len(), 1);
        assert_eq!(state.comments[0].file, "docs/ARCH.md");
        let paths: Vec<&str> = state
            .context_files
            .iter()
            .map(|f| f.info.path.as_str())
            .collect();
        assert!(paths.contains(&"AGENTS.md"));
        assert!(paths.contains(&"docs/ARCH.md"));
        let active = state
            .context_files
            .iter()
            .find(|f| f.info.path == "docs/ARCH.md")
            .unwrap();
        assert_eq!(active.content, "# Arch\n\nEvent sourced.\n");
    }
}
