use crate::agents_md::count_agents_md_lines;
use crate::config::ProjectConfig;
use crate::tracker::{active_md_path, load_projected_items, TrackerEvent};
use crate::EMBEDDED_ASSETS;
use anyhow::{Context, Result};
use chrono::Utc;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct BoardState {
    pub project: String,
    pub depth: String,
    pub agents_md_lines: usize,
    pub agents_md_budget: usize,
    pub indexer_mode: String,
    pub items: Vec<TrackerEvent>,
    pub active_md: String,
    pub updated_at: String,
}

pub fn build_board_state(root: &Path, cfg: &ProjectConfig) -> Result<BoardState> {
    let items = load_projected_items(root)?;
    let active_md = fs::read_to_string(active_md_path(root)).unwrap_or_default();
    Ok(BoardState {
        project: cfg.project_name.clone(),
        depth: cfg.depth.as_str().to_string(),
        agents_md_lines: count_agents_md_lines(root),
        agents_md_budget: cfg.agents_md_budget,
        indexer_mode: cfg.indexer_mode.as_str().to_string(),
        items,
        active_md,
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
